//! Rebuilds the cut part as features (CamCraftLabs#668, level 2): each flat floor is a region with
//! an exact outline from the tool paths, each drill plunge is a hole, and equal holes in a row, a
//! grid or a bolt circle are a pattern of one hole. The features are then checked
//! against the simulation, so what they leave out (3D surfaces, chamfers) is reported.
//! Provenance: our own method.

pub mod buckets;
pub mod check;
pub mod holes;
pub mod outline;
pub mod path;
pub mod patterns;
pub mod script;
pub mod sides;
pub mod trace;

use crate::catalog::{f1, t, tr};
use serde::Serialize;

use crate::dexel::{Dexel, Stock};
use crate::interp::{Move, Program};
use crate::sim::{TOUCH_MM, start};
use crate::tools::{Shape, Tool};
use crate::{Config, Outcome};

use check::Check;
use holes::Hole;
use outline::{Piece, outline};
use path::{Area, Curve, Cutter, P, Path};
use patterns::Pattern;
use trace::{Regions, Side};

/// Floors at most this far apart in Z are one floor (mm): rounding of an inch program.
const SAME_Z: f64 = 1e-3;
/// Float noise of a programmed level (mm).
const NOISE: f64 = 1e-6;
/// A floor needs at least this many cells.
const MIN_CELLS: usize = 4;
/// Most steps of the search for the floors, over all levels (#96): 500 levels that each take the
/// whole of the largest grid. A step is one cell looked at, about 12 ns, so this is about 4
/// minutes. A bound of the run time, not of the result.
pub const MAX_STEPS: u64 = 20_000_000_000;
/// The steps that one tool path costs at each level, and at each edge point that it is near to.
const PATH_STEPS: u64 = 20;
const EDGE_STEPS: u64 = 10;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// The whole top of the stock.
    Face,
    /// Reaches a side of the stock.
    Step,
    Pocket,
    /// A pocket with one full circle as its outline.
    Bore,
}

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Kind::Face => t("rebuild.face"),
            Kind::Step => t("rebuild.step"),
            Kind::Pocket => t("rebuild.pocket"),
            Kind::Bore => t("rebuild.bore"),
        }
    }
}

/// Material removed from the stock top down to one flat floor.
#[derive(Debug, Clone, Serialize)]
pub struct Floor {
    pub kind: Kind,
    /// The floor (mm).
    pub z: f64,
    /// The floor is at or under the stock bottom.
    pub through: bool,
    pub outline: Vec<Piece>,
    /// What stays standing inside the outline.
    pub islands: Vec<Vec<Piece>>,
    /// A point inside the region and outside its islands.
    pub inside: P,
    /// The first and the last program line that cut the floor.
    pub lines: [u32; 2],
}

/// The rebuilt part.
#[derive(Debug, Clone, Serialize)]
pub struct Rebuilt {
    /// Every column of the features is the simulated one, to the tolerance in Z and one cell in X
    /// and Y.
    pub matches: bool,
    pub floors: Vec<Floor>,
    pub holes: Vec<Hole>,
    /// The holes that are copies of one hole.
    pub patterns: Vec<Pattern>,
    pub check: Check,
}

impl Rebuilt {
    /// The line of the brief output.
    pub fn brief(&self) -> String {
        let c = &self.check;
        let mut s = tr!(
            "rebuild.rebuilt_model_floors_holes",
            floors = self.floors.len(),
            holes = self.holes.len(),
            rebuilt_mm3 = f1(c.rebuilt_mm3),
            simulated_mm3 = f1(c.simulated_mm3),
            verdict = if self.matches {
                t("rebuild.matches")
            } else {
                t("rebuild.differs")
            }
        );
        for p in &self.patterns {
            s.push_str(&tr!("rebuild.pattern", name = p.name()));
        }
        for n in &c.not_rebuilt {
            s.push_str(&tr!("rebuild.not_rebuilt", what = n));
        }
        for n in &c.not_compared {
            s.push_str(&tr!("rebuild.not_compared", what = n));
        }
        s
    }
}

/// What a move does for the rebuilt model.
enum Role {
    /// A flat or bull-nose tool: it makes floors and walls.
    Mill,
    /// A drill or a cone straight down: it makes a hole.
    Hole,
    /// Anything else leaves no flat floor.
    Other,
}

fn role(tool: &Tool, from: [f64; 3], to: [f64; 3]) -> Role {
    match tool.shape {
        Shape::Flat | Shape::Bull(_) => Role::Mill,
        // Not with a flat tip: a hole of the rebuilt model ends in a point.
        Shape::Drill(_) | Shape::Chamfer(_, 0.0)
            if (to[0] - from[0]).hypot(to[1] - from[1]) < NOISE =>
        {
            Role::Hole
        }
        _ => Role::Other,
    }
}

/// One floor level: its lowest and its highest programmed Z.
type Level = [f64; 2];

/// Stops the search for the floors after `max` steps.
struct Budget {
    left: u64,
    max: u64,
}

impl Budget {
    fn take(&mut self, count: u64, each: u64) -> Result<(), String> {
        let steps = count.saturating_mul(each);
        self.left = self
            .left
            .checked_sub(steps)
            .ok_or_else(|| tr!("rebuild.stops_too_many_steps", max = self.max))?;
        Ok(())
    }
}

struct Job<'a> {
    stock: &'a Stock,
    /// The stock after the flat and bull-nose tools only.
    mill: Dexel,
    cutters: Vec<Cutter>,
    fit: f64,
}

/// Runs the flat tools alone and keeps their paths; arcs stay whole.
fn mill(prog: &Program, cfg: &Config, stock: &Stock) -> Result<(Dexel, Vec<Cutter>), String> {
    let mut dex = Dexel::new(stock, cfg.resolution)?;
    let mut cutters = Vec::new();
    let mut arcs = prog.arcs.iter().peekable();
    for (n, m) in prog.moves.iter().enumerate() {
        while arcs.next_if(|a| a.moves.end <= n).is_some() {}
        let arc = arcs.peek().filter(|a| a.moves.contains(&n));
        let Some(tool) = prog.tool_of(m, &cfg.tools) else {
            continue;
        };
        let from = start(m, stock.max[2]);
        if !matches!(role(tool, from, m.to), Role::Mill) {
            continue;
        }
        let flat = Tool {
            shape: Shape::Flat,
            ..tool.clone()
        };
        dex.sweep(&flat, from, m.to, m.line as u32);
        let end = |m: &Move| m.to[2];
        let (path, z1) = match arc {
            Some(a) if a.moves.start == n => (
                Path::Arc {
                    c: a.centre,
                    r: a.radius,
                    start: a.start,
                    sweep: a.sweep,
                },
                prog.moves.get(a.moves.end - 1).map_or(m.to[2], end),
            ),
            Some(_) => continue,
            None => (
                Path::Seg {
                    a: [from[0], from[1]],
                    b: [m.to[0], m.to[1]],
                },
                m.to[2],
            ),
        };
        if from[2].min(z1) < stock.max[2] {
            cutters.push(Cutter {
                path,
                radius: tool.radius(),
                z: [from[2], z1],
            });
        }
    }
    Ok((dex, cutters))
}

impl Job<'_> {
    /// The floor levels, the highest first: the ends of the cuts that some columns end at, with
    /// these columns.
    fn levels(&self) -> Vec<(Level, Vec<u32>)> {
        let (bottom, top) = (self.mill.bottom, self.mill.top);
        let mut z: Vec<f64> = self
            .cutters
            .iter()
            .map(|c| c.z[0].min(c.z[1]).max(bottom))
            .filter(|z| *z < top - TOUCH_MM)
            .collect();
        z.sort_by(|a, b| b.total_cmp(a));
        let mut out: Vec<(Level, Vec<u32>)> = Vec::new();
        for z in z {
            match out.last_mut() {
                Some((l, _)) if l[1] - z <= SAME_Z => l[0] = z,
                _ => out.push(([z, z], Vec::new())),
            }
        }
        for (k, h) in self.mill.h.iter().enumerate() {
            // The first level whose lowest Z is at or under the column.
            let n = out.partition_point(|(l, _)| l[0] > h + NOISE);
            if let Some((l, cells)) = out.get_mut(n)
                && *h <= l[1] + NOISE
            {
                cells.push(k as u32);
            }
        }
        out.retain(|(_, cells)| cells.len() >= MIN_CELLS);
        out
    }

    /// The edge point of one side of a cell, with its curve.
    fn edge(&self, area: &Area, r: &Regions, s: Side) -> Option<(P, Curve)> {
        let c = self.mill.centre(s.i, s.j);
        let inside = [c.0, c.1];
        if let Some((i, j)) = r.step(s.i, s.j, s.dir) {
            let o = self.mill.centre(i, j);
            return area.edge(inside, [o.0, o.1]);
        }
        let (lo, hi) = (self.stock.min, self.stock.max);
        let (p, d) = match s.dir {
            0 => ([0.0, lo[1]], [1.0, 0.0]),
            1 => ([hi[0], 0.0], [0.0, 1.0]),
            2 => ([0.0, hi[1]], [1.0, 0.0]),
            _ => ([lo[0], 0.0], [0.0, 1.0]),
        };
        let side = Curve::Line { p, d };
        Some((side.project(inside), side))
    }

    /// The floors of one level, whose own columns are `cells`. `deeper` is what the next level
    /// covers: its feature cuts that part from the top, so a region with no floor of its own
    /// outside it is left out.
    fn floors(
        &self,
        (level, mut cells): (Level, Vec<u32>),
        area: &Area,
        deeper: Option<&Area>,
        regions: &mut Regions,
        budget: &mut Budget,
    ) -> Result<Vec<Floor>, String> {
        let m = &self.mill;
        let centre = |k: usize| -> P { m.centre(k % m.nx, k / m.nx).into() };
        if let Some(d) = deeper {
            let tries = cells.iter().map(|k| d.load(centre(*k as usize)) as u64);
            budget.take(tries.sum(), 1)?;
            cells.retain(|k| !d.covers(centre(*k as usize), self.fit));
        }
        regions.find(&cells, |k| m.h[k] <= level[1] + NOISE);
        budget.take(regions.size() as u64, 1)?;
        let count = regions.runs.len();
        let mut own = vec![0usize; count];
        let mut lines = vec![[u32::MAX, 0u32]; count];
        for k in cells.into_iter().map(|k| k as usize) {
            if let Some(n) = regions.of(k) {
                own[n] += 1;
                lines[n] = [lines[n][0].min(m.line[k]), lines[n][1].max(m.line[k])];
            }
        }
        let mut out = Vec::new();
        for n in (0..count).filter(|n| own[*n] >= MIN_CELLS) {
            let loops = regions.loops(n);
            let tries = loops.iter().flatten();
            let tries = tries.map(|s| area.load(m.centre(s.i, s.j).into()) as u64);
            budget.take(tries.sum(), EDGE_STEPS)?;
            let mut rings = Vec::new();
            let mut sides = 0u8;
            for (at, l) in loops.iter().enumerate() {
                let points: Vec<(P, Curve)> = l
                    .iter()
                    .filter_map(|s| self.edge(area, regions, *s))
                    .collect();
                if at == 0 {
                    for s in l.iter().filter(|s| regions.step(s.i, s.j, s.dir).is_none()) {
                        sides |= 1 << s.dir;
                    }
                }
                rings.push(outline(&points, m.cell, self.fit));
            }
            // The scan meets a region first on its lowest row, so its first loop is the outer one.
            let mut rings = rings.into_iter();
            let Some(outer) = rings.next().flatten() else {
                continue;
            };
            let islands: Vec<Vec<Piece>> = rings.flatten().collect();
            let kind = match (&outer[..], sides) {
                (_, 15) if islands.is_empty() && outer.len() == 4 => Kind::Face,
                ([Piece::Circle { .. }], 0) if islands.is_empty() => Kind::Bore,
                (_, 0) => Kind::Pocket,
                _ => Kind::Step,
            };
            out.push(Floor {
                kind,
                z: level[0],
                through: level[0] <= m.bottom + NOISE,
                outline: outer,
                islands,
                inside: centre(regions.middle(n)),
                lines: lines[n],
            });
        }
        Ok(out)
    }
}

/// Rebuilds the part of a run as features and checks them against its simulation.
pub fn rebuild(out: &Outcome, cfg: &Config) -> Result<Rebuilt, String> {
    rebuild_up_to(out, cfg, MAX_STEPS)
}

/// [`rebuild`] with at most `max` steps of the search for the floors; more is an error.
pub fn rebuild_up_to(out: &Outcome, cfg: &Config, max: u64) -> Result<Rebuilt, String> {
    check::same_grid(&out.dexel, cfg)?;
    let stock = &out.report.stock_mm;
    let (mill, cutters) = mill(&out.program, cfg, stock)?;
    let job = Job {
        stock,
        mill,
        cutters,
        // Curves this near each other are one: well inside the tolerance, with the sum of two.
        fit: 0.4 * cfg.tolerance,
    };
    let margin = 1.5 * cfg.resolution + job.fit;
    let mut floors = Vec::new();
    let mut deeper: Option<Area> = None;
    let mut regions = Regions::new(job.mill.nx, job.mill.ny);
    let mut budget = Budget { left: max, max };
    for level in job.levels().into_iter().rev() {
        budget.take(job.cutters.len() as u64, PATH_STEPS)?;
        let z = level.0[1] + NOISE;
        let area = Area::new(&job.cutters, z, stock, margin, |n| budget.take(n, 1))?;
        floors.extend(job.floors(level, &area, deeper.as_ref(), &mut regions, &mut budget)?);
        deeper = Some(area);
    }
    floors.reverse();
    let holes = holes::find(&out.program, cfg, &job.mill);
    let patterns = patterns::find(&holes, cfg);
    // The check cuts each copy where its pattern puts it, as the script does.
    let placed = patterns::placed(&holes, &patterns);
    let check = check::compare(out, cfg, &floors, &placed)?;
    Ok(Rebuilt {
        matches: check.columns_off == 0,
        floors,
        holes,
        patterns,
        check,
    })
}
