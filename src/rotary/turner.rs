//! The run with a rotary axis: before each move it turns the bar as the program does, with a look at
//! the room that the tool leaves, and it looks at each move for what a 3-axis run does not have: the
//! chuck, the tailstock and the far side of the bar. The cut itself is the 3-axis one (`sim.rs`).
//! Provenance: our own checks.

use std::collections::BTreeMap;

use super::solid::{Lying, parts};
use super::views::{Views, same};
use super::words::Turn;
use super::{Round, Setup, one_turn};
use crate::body::Part;
use crate::catalog::{f3, names, t, tr};
use crate::collision::Hit;
use crate::dexel::Dexel;
use crate::found::Findings;
use crate::interp::{Move, Program};
use crate::issue::Severity;
use crate::sim::TOUCH_MM;
use crate::tools::Tool;

/// Longer than any X that a program can have.
const FAR: f64 = 1e9;

/// A does not move: only the rounding of added G91 steps is less than this (degrees).
const STILL_DEG: f64 = 1e-9;

/// What a part of the tool goes into, by line, map, tool, part and thing.
type Hits = BTreeMap<(usize, usize, u32, &'static str, &'static str), Hit>;

pub(crate) struct Turner<'a> {
    pub views: Views,
    turns: &'a [Turn],
    next: usize,
    /// The last angle that is known, as the program writes it.
    angle: f64,
    /// The angle of A is known.
    known: bool,
    /// The error that it is not is said for this stretch.
    told: bool,
    /// The first line that cuts before the program has given A an angle.
    unset: Option<usize>,
    hits: Hits,
    /// The lines whose tool comes out below the bar, by line and map: the tool and how far.
    past: BTreeMap<(usize, usize), (u32, f64)>,
    /// The least room of a turn so far, with its line.
    pub closest: Option<(f64, usize)>,
    issues: Findings,
}

/// An angle as the program writes it.
pub(crate) fn a(deg: f64) -> String {
    let rounded = (deg * 1000.0).round() / 1000.0;
    format!("A{}", rounded + 0.0)
}

impl<'a> Turner<'a> {
    pub fn new(views: Views, prog: &'a Program) -> Turner<'a> {
        Turner {
            views,
            turns: &prog.turns,
            next: 0,
            angle: 0.0,
            known: true,
            told: false,
            unset: None,
            hits: BTreeMap::new(),
            past: BTreeMap::new(),
            closest: None,
            issues: Findings::default(),
        }
    }

    fn lying(&self, r: Round) -> Lying {
        let x = r.face_x_mm;
        Lying {
            x: if self.views.setup.on_left(r) {
                [-FAR, x]
            } else {
                [x, FAR]
            },
            line: self.views.setup.line,
            radius: r.diameter_mm / 2.0,
        }
    }

    /// What a turn sweeps, with its name.
    fn swept(&self) -> impl Iterator<Item = (&'static str, Lying)> {
        let Setup {
            bar, ends, line, ..
        } = self.views.setup;
        let bar = Lying {
            x: ends,
            line,
            radius: bar.swept(),
        };
        let chuck = self.views.setup.chuck.map(|c| self.lying(c));
        let chuck = chuck.map(|c| (t("rotary.chuck"), c));
        [(t("rotary.bar"), bar)].into_iter().chain(chuck)
    }

    /// The room to the nearest thing that turns, with its name and the part of the tool.
    fn room(
        &self,
        parts: &[Part],
        [x, y]: [[f64; 2]; 2],
        low: f64,
    ) -> Option<(f64, &'static str, &'static str, Lying)> {
        let all = self.swept().filter_map(|(name, thing)| {
            let (room, part) = thing.room(parts, x, y, low)?;
            Some((room, name, part, thing))
        });
        all.min_by(|a, b| a.0.total_cmp(&b.0))
    }

    /// The turns before move `i`.
    fn due(&self, i: usize) -> &'a [Turn] {
        let rest = &self.turns[self.next..];
        &rest[..rest.iter().take_while(|t| t.at <= i).count()]
    }

    /// The bar is at another angle from move `i` on, so the run needs another map.
    pub fn leaves(&self, i: usize) -> bool {
        let last = self.due(i).last().and_then(|t| t.to);
        last.is_some_and(|deg| !same(deg, self.views.list[self.views.now].deg))
    }

    /// Turns the bar as the program does before move `i`, with the map of the new angle in `dex`.
    pub fn turn(&mut self, i: usize, prog: &Program, tools: &BTreeMap<u32, Tool>, dex: &mut Dexel) {
        let due = self.due(i);
        for turn in due {
            self.next += 1;
            let from = self.angle;
            // The first A word may turn the bar from any angle. A whole turn ends at the same map, but
            // it sweeps the circle: the angles count here as they are written, not modulo 360.
            let still = |to: f64| (to - from).abs() < STILL_DEG;
            let stays = self.known && self.next > 1 && turn.to.is_some_and(still);
            if !stays {
                self.check_room(turn, from, prog, tools);
            }
            self.known = turn.to.is_some();
            self.told = false;
            self.angle = turn.to.unwrap_or(from);
        }
        // Only the last angle before a move needs its map; after the last move none does.
        let Some(turn) = due.last().filter(|_| self.known && i < prog.moves.len()) else {
            return;
        };
        if let Err(e) = self.views.enter(self.angle, dex) {
            self.issues
                .add("a-too-many-angles", Severity::Error, turn.line, e);
            (self.known, self.told) = (false, true);
        }
    }

    /// The tool is out of the circle that the bar and the chuck sweep, on its whole way in the block.
    fn check_room(&mut self, turn: &Turn, from: f64, prog: &Program, tools: &BTreeMap<u32, Tool>) {
        let tool = turn.tool.and_then(|n| {
            let listed = tools.get(&n);
            listed.or_else(|| prog.comment_tools.get(&n))
        });
        let low = turn.path.iter().filter_map(|p| p[2]);
        let low = low.fold(f64::INFINITY, f64::min);
        if low == f64::INFINITY {
            return; // above the stock, as after a tool change or G28 (`assume-high`)
        }
        let bare = Part {
            what: "cutter",
            radius: 0.0,
            up: 0.0,
        };
        let parts = tool.map_or_else(|| vec![bare], parts);
        let span = |k: usize| match [turn.path[0][k], turn.path[1][k]] {
            [Some(a), Some(b)] => [a.min(b), a.max(b)],
            _ => [-FAR, FAR],
        };
        let Some((room, thing, part, lying)) = self.room(&parts, [span(0), span(1)], low) else {
            return;
        };
        if self.closest.is_none_or(|c| room < c.0) {
            self.closest = Some((room, turn.line));
        }
        if room >= -1e-6 {
            return;
        }
        let to = turn.to.map_or(t("rotary.turner.zero").to_string(), a);
        let text = tr!(
            "rotary.turner.turns_low",
            from = if self.known { a(from) } else { "A?".into() },
            to = to,
            what = names::part(part),
            thing = thing,
            by = f3(-room),
            low = f3(low),
            safe = f3(lying.line[1] + lying.radius)
        );
        self.issues
            .add("a-turns-low", Severity::Error, turn.line, text);
    }

    /// Looks at a move before it cuts. False: A is not known, so the move is not cut.
    pub fn sees(&mut self, m: &Move, from: [f64; 3], tool: &Tool, dex: &Dexel) -> bool {
        let parts = parts(tool);
        let span = |k: usize| [from[k].min(m.to[k]), from[k].max(m.to[k])];
        let low = from[2].min(m.to[2]);
        if !self.known || (self.next == 0 && self.unset.is_none()) {
            let inside = self.room(&parts, [span(0), span(1)], low);
            let inside = inside.is_some_and(|r| r.0 < -TOUCH_MM);
            if self.known {
                self.unset = inside.then_some(m.line);
            } else {
                if inside && !self.told {
                    self.told = true;
                    let text = t("rotary.turner.not_known").into();
                    self.issues
                        .add("a-not-known", Severity::Error, m.line, text);
                }
                return false;
            }
        }
        let now = self.views.now;
        for (name, round) in [
            ("chuck", self.views.setup.chuck),
            ("tailstock", self.views.setup.tailstock),
        ] {
            let Some(round) = round else { continue };
            for hit in self.lying(round).hits(tool, &parts, from, m.to) {
                let key = (m.line, now, tool.number, hit.what, name);
                let old = self.hits.entry(key).or_insert(hit);
                if hit.depth > old.depth {
                    *old = hit;
                }
            }
        }
        self.look_below(m, from, tool, dex);
        true
    }

    /// The tip goes lower than the bar's lowest place while the tool is over or beside the bar.
    fn look_below(&mut self, m: &Move, from: [f64; 3], tool: &Tool, dex: &Dexel) {
        let Setup {
            bar, line, through, ..
        } = self.views.setup;
        let deg = self.views.list[self.views.now].deg;
        let far = line[1] - bar.reach(deg);
        if from[2].min(m.to[2]) >= far - through - TOUCH_MM {
            return;
        }
        let Some((s0, s1)) = dex.over_stock(from, m.to, tool.radius()) else {
            return;
        };
        let z = |s: f64| from[2] + (m.to[2] - from[2]) * s;
        let out = far - z(s0).min(z(s1));
        if out > through + TOUCH_MM {
            let old = self.past.entry((m.line, self.views.now));
            let old = old.or_insert((tool.number, out));
            old.1 = old.1.max(out);
        }
    }

    /// How a finding of the 3-axis run says at which angle it is.
    pub fn tail(&self) -> String {
        format!(" ({})", a(self.views.list[self.views.now].deg))
    }

    /// The findings, with how many lines hit the chuck and the tailstock.
    pub fn finish(mut self) -> (Findings, Views, [usize; 2], Option<(f64, usize)>) {
        let mut count = [0, 0];
        let deg = |k: usize| a(one_turn(self.views.list[k].deg));
        for ((line, view, tool, _, name), hit) in &self.hits {
            let chuck = *name == "chuck";
            count[usize::from(!chuck)] += 1;
            let (rule, thing) = if chuck {
                ("chuck-hit", t("rotary.chuck"))
            } else {
                ("tailstock-hit", t("rotary.tailstock"))
            };
            let text = tr!(
                "rotary.turner.hits",
                tool = tool,
                what = names::part(hit.what),
                thing = thing,
                depth = f3(hit.depth),
                x = f3(hit.at[0]),
                y = f3(hit.at[1]),
                z = f3(hit.at[2]),
                angle = deg(*view)
            );
            self.issues.add(rule, Severity::Error, *line, text);
        }
        for ((line, view), (tool, out)) in &self.past {
            let text = tr!(
                "rotary.turner.past_far_side",
                tool = tool,
                out = f3(out),
                angle = deg(*view),
                need = f3((out * 100.0).ceil() / 100.0)
            );
            self.issues
                .add("past-far-side", Severity::Error, *line, text);
        }
        if let Some(line) = self.unset {
            let text = t("rotary.turner.not_set").into();
            self.issues.add("a-not-set", Severity::Warning, line, text);
        }
        (self.issues, self.views, count, self.closest)
    }
}
