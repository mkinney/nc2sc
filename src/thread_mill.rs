//! Checks what a thread mill cuts (#16): each arc in metal must rise at the tool's pitch, the
//! thread must be wholly inside the stock, and between two retracts the tool must make a full turn
//! in metal.
//! Provenance: our own checks.

use std::collections::BTreeSet;
use std::f64::consts::TAU;

use crate::dexel::{Cut, Dexel};
use crate::interp::{Move, MoveKind};
use crate::sim::{RunSummary, TOUCH_MM};
use crate::thread_check::{Checks, Thread, list};
use crate::thread_hole::{
    DEPTH_PER_PITCH, Turn, WayOut, coarse_text, meets, metal_text, too_coarse,
};
use crate::threads::{Helix, SAME_AXIS_MM, rises_at};
use crate::tools::Tool;

/// An arc in metal that does not rise at the tool's pitch.
#[derive(Debug, Clone, Copy)]
struct Wrong {
    line: usize,
    tool: u32,
    centre: [f64; 2],
    /// What the program gives, and what the tool has (mm).
    given: f64,
    want: f64,
}

/// The cut in progress: from its first metal to the next rapid, tool change, move out of the
/// stock's top, whole helix that meets no metal, or place where a straight move or a lead arc is out
/// of metal.
#[derive(Debug)]
struct Pass {
    line: usize,
    tool: u32,
    /// A helix in it makes a full turn from its first metal to its last ([`Turn`]).
    full_turn: bool,
    /// Out of the hole of that helix; `None` before it, and for a boss.
    out: Option<WayOut>,
    /// The helices that cut in it, in `Program::helices`.
    helices: Vec<usize>,
}

/// What the checks of thread mills hold between moves.
#[derive(Debug, Default)]
pub(crate) struct Mill {
    next_helix: usize,
    /// The helix in progress makes a full turn while it moves in Z. Found once, at its start: it
    /// takes a look at every arc.
    full: bool,
    /// Of the helix in progress: its arc, whether that arc cuts, and the turn and the rise of its
    /// arcs that did.
    arc: usize,
    arc_cuts: bool,
    cut_turn: f64,
    cut_rise: f64,
    /// Of the helix in progress: its turn in metal, flat arcs left out.
    turn: Turn,
    /// Of the helix in progress: the first arc at a wrong pitch.
    wrong: Option<Wrong>,
    /// Of the helix in progress: the highest metal that it cuts, and whether that is inside the
    /// tool's path (a boss, not a hole).
    top: Option<(f64, bool)>,
    coarse: bool,
    /// The last line with a `thread-hole` error: an arc is many moves.
    hole_line: Option<usize>,
    pass: Option<Pass>,
    /// The axes with a helix of a full turn, by tool, in cells of [`SAME_AXIS_MM`].
    axes: BTreeSet<(u32, i64, i64)>,
    /// Wrong arcs of helices of less than a full turn. They are errors about an axis in `axes`; a
    /// lead-in or a lead-out has an axis of its own.
    partial: Vec<Wrong>,
    /// As `axes`, of the helices that make a full turn in metal.
    whole: BTreeSet<(u32, i64, i64)>,
    /// The helices that cut in a pass with a full turn: each is about an axis in `whole`, or a lead.
    cut: Vec<usize>,
}

fn cell([x, y]: [f64; 2]) -> (i64, i64) {
    let at = |v: f64| (v / SAME_AXIS_MM).round() as i64;
    (at(x), at(y))
}

fn has_axis(axes: &BTreeSet<(u32, i64, i64)>, tool: u32, centre: [f64; 2]) -> bool {
    let (x, y) = cell(centre);
    (x - 1..=x + 1).any(|x| axes.range((tool, x, y - 1)..=(tool, x, y + 1)).count() > 0)
}

impl Checks<'_> {
    pub(crate) fn mill_move(
        &mut self,
        i: usize,
        path: [[f64; 3]; 2],
        tool: &Tool,
        dex: &mut Dexel,
        sum: &mut RunSummary,
    ) {
        let m = &self.prog.moves[i];
        let metal = meets(dex, tool, tool.radius(), path);
        let cuts = metal.depth > TOUCH_MM;
        if cuts {
            sum.cutting_moves += 1;
            if !self.rapid(m, tool, &metal, sum) {
                self.check_spindle(m, tool, &metal, sum);
                self.mill_core(m, path, tool, dex);
                self.mill_entries(i, path, tool, dex);
                let [p, q] = path;
                if p[0] == q[0] && p[1] == q[1] && p[2] != q[2] {
                    let text = format!(
                        "a thread mill moves straight along Z in metal, which cuts across the thread: {}",
                        metal_text(tool, &metal)
                    );
                    self.error(m.line, "thread-pitch", text);
                }
            }
        }
        let in_air = self.mill_helix(i, path, tool, &metal, dex, sum);
        if in_air || path[1][2] >= dex.top {
            self.end_pass();
        }
    }

    /// Opens the cut in progress at its first metal. A straight move, or an arc of a helix of less
    /// than a full turn, is looked at in short pieces, and with the tool standing at their ends: one
    /// that leaves the metal and goes into it again ends one cut and opens the next.
    fn mill_entries(&mut self, i: usize, [p, q]: [[f64; 3]; 2], tool: &Tool, dex: &mut Dexel) {
        let (prog, line) = (self.prog, self.prog.moves[i].line);
        let mut later = prog.helices.iter().skip(self.mill.next_helix);
        let helix = (later.find(|h| h.moves.end > i)).filter(|h| h.moves.contains(&i));
        // `full` is of this helix after its first move.
        let threads = helix.is_some_and(|h| match i == h.moves.start {
            true => h.full(),
            false => self.mill.full,
        });
        let long = (q[0] - p[0]).hypot(q[1] - p[1]);
        let n = if threads {
            1
        } else {
            ((long / (tool.radius() / 16.0)).ceil() as usize).max(1)
        };
        let at = |k: usize| [0, 1, 2].map(|a| p[a] + (q[a] - p[a]) * k as f64 / n as f64);
        let mut free = |a, b| meets(dex, tool, tool.radius(), [a, b]).depth <= TOUCH_MM;
        for k in 0..n {
            let out = self.mill.pass.as_mut().and_then(|p| p.out.as_mut());
            let back = !threads && out.is_some_and(|o| o.turns_back(at(k + 1)));
            // Standing at the start of the piece, the tool can be free though the piece is not.
            if back || !threads && free(at(k), at(k)) {
                self.end_pass();
            }
            if threads || !free(at(k), at(k + 1)) {
                self.mill.pass.get_or_insert(Pass {
                    line,
                    tool: tool.number,
                    full_turn: false,
                    out: None,
                    helices: Vec::new(),
                });
            }
        }
        // The next move of an arc looks at its own start.
        if helix.is_none() && free(q, q) {
            self.end_pass();
        }
    }

    /// No metal may be deeper than the thread.
    fn mill_core(&mut self, m: &Move, path: [[f64; 3]; 2], tool: &Tool, dex: &mut Dexel) {
        let core = tool.core_radius();
        if too_coarse(core, dex) {
            if !std::mem::replace(&mut self.mill.coarse, true) {
                self.error(m.line, "thread-hole", coarse_text(tool, dex));
            }
            return;
        }
        let inner = meets(dex, tool, core, path);
        if inner.depth > TOUCH_MM && self.mill.hole_line.replace(m.line) != Some(m.line) {
            let text = format!(
                "a thread mill meets metal deeper than its thread: the hole is missing, too small or too shallow (or the boss too large): {}",
                metal_text(tool, &inner)
            );
            self.error(m.line, "thread-hole", text);
        }
    }

    /// Follows the helix that move `i` is in, arc by arc. True when `i` is a straight move that meets
    /// no metal, or ends a helix that met none.
    fn mill_helix(
        &mut self,
        i: usize,
        path: [[f64; 3]; 2],
        tool: &Tool,
        metal: &Cut,
        dex: &Dexel,
        sum: &mut RunSummary,
    ) -> bool {
        let prog = self.prog;
        let mill = &mut self.mill;
        // The helices of every tool are in order; only those of thread mills are threads.
        while (prog.helices.get(mill.next_helix)).is_some_and(|h| h.moves.end <= i) {
            mill.next_helix += 1;
        }
        let Some(h) = (prog.helices.get(mill.next_helix)).filter(|h| h.moves.contains(&i)) else {
            return metal.depth <= TOUCH_MM;
        };
        if i == h.moves.start {
            (mill.arc, mill.arc_cuts) = (0, false);
            (mill.cut_turn, mill.cut_rise) = (0.0, 0.0);
            (mill.wrong, mill.top) = (None, None);
            mill.turn = Turn::default();
            mill.full = h.full();
        }
        let want = tool.pitch().unwrap_or(0.0);
        if let Some(arc) = h.arcs.get(mill.arc).filter(|a| a.rise > 0.0) {
            let first = (mill.arc.checked_sub(1)).map_or(h.moves.start, |n| h.arcs[n].end);
            let chord = arc.turn / (arc.end - first) as f64;
            let rise = (path[1][2] - path[0][2]).abs();
            mill.turn.chord(chord, rise, metal.depth);
        }
        if metal.depth > TOUCH_MM {
            mill.arc_cuts = true;
            let top = metal.at[2] + metal.depth;
            if mill.top.is_none_or(|(t, _)| top > t) {
                let [x, y, _] = metal.at;
                let inside = (x - h.centre[0]).hypot(y - h.centre[1]) < h.radius;
                mill.top = Some((top, inside));
            }
            if let Some(p) = mill.pass.as_mut() {
                if p.helices.last() != Some(&mill.next_helix) {
                    p.helices.push(mill.next_helix);
                }
                if mill.turn.is_full(want) {
                    p.full_turn = true;
                    let boss = mill.top.is_some_and(|t| t.1);
                    p.out = (!boss).then(|| WayOut::new(h.centre, h.radius));
                    let (x, y) = cell(h.centre);
                    mill.whole.insert((tool.number, x, y));
                }
            }
        }
        let wrong = |line, rise: f64, turn: f64| Wrong {
            line,
            tool: tool.number,
            centre: h.centre,
            given: rise * TAU / turn,
            want,
        };
        let Some(arc) = h.arcs.get(mill.arc).filter(|a| i + 1 >= a.end) else {
            return false;
        };
        mill.arc += 1;
        if std::mem::take(&mut mill.arc_cuts) {
            mill.cut_turn += arc.turn;
            mill.cut_rise += arc.rise;
            if !rises_at(want, arc.rise, arc.turn, h.round) {
                (mill.wrong).get_or_insert(wrong(arc.line, arc.rise, arc.turn));
            }
        }
        if i + 1 < h.moves.end {
            return false;
        }
        let in_air = mill.top.is_none();
        // Each arc is right within its rounding, so together they must be too.
        let (rise, turn) = (mill.cut_rise, mill.cut_turn);
        if mill.wrong.is_none() && turn > 0.0 && !rises_at(want, rise, turn, h.round) {
            mill.wrong = Some(wrong(h.line, rise, turn));
        }
        if mill.full {
            self.milled(h, tool, dex, sum);
        } else if let Some(w) = mill.wrong.take() {
            mill.partial.push(w);
        }
        in_air
    }

    /// A helix of a full turn or more of a thread mill, at its end.
    fn milled(&mut self, h: &Helix, tool: &Tool, dex: &Dexel, sum: &mut RunSummary) {
        let bottom = h.z[0].min(h.z[1]);
        let top = self.mill.top;
        let boss = top.is_some_and(|t| t.1);
        let given = if self.mill.cut_turn > 0.0 {
            self.mill.cut_rise * TAU / self.mill.cut_turn
        } else {
            h.pitch()
        };
        let outer = h.radius + tool.radius();
        list(
            sum,
            Thread {
                line: h.line,
                tool: h.tool,
                code: "helix",
                x_mm: h.centre[0],
                y_mm: h.centre[1],
                bottom_z_mm: bottom,
                depth_mm: top.map(|t| t.0 - bottom.max(dex.bottom)),
                pitch_mm: Some(given),
                diameter_mm: (!boss).then_some(2.0 * outer),
            },
        );
        *self.uses.entry(tool.number).or_default() += 1;
        let (x, y) = cell(h.centre);
        self.mill.axes.insert((tool.number, x, y));
        if let Some(w) = self.mill.wrong.take() {
            self.wrong_arc(w);
        }
        let name = mill_name(tool.number, h.centre);
        if top.is_none() {
            let text = format!("{name}: the thread mill meets no metal, so it cuts no thread");
            self.error(h.line, "thread-no-metal", text);
            return;
        }
        // The crest of a boss is as far out as its thread is deep.
        let major = if boss {
            h.radius - tool.radius() + DEPTH_PER_PITCH * tool.pitch().unwrap_or(0.0)
        } else {
            outer
        };
        if !dex.holds(h.centre, major) {
            let text = format!(
                "{name}: the thread ({:.3} mm across) is not wholly inside the stock",
                2.0 * major
            );
            self.error(h.line, "thread-hole", text);
        }
    }

    fn wrong_arc(&mut self, w: Wrong) {
        let name = mill_name(w.tool, w.centre);
        self.wrong_pitch(w.line, &name, w.given, w.want);
    }

    /// Ends the cut in progress. One with no full turn is no thread that can be checked.
    pub(crate) fn end_pass(&mut self) {
        let Some(mut p) = self.mill.pass.take() else {
            return;
        };
        if p.full_turn {
            self.mill.cut.append(&mut p.helices);
            return;
        }
        let text = format!(
            "thread mill T{} cuts metal, but no helix in the XY plane makes a full turn in the metal before it leaves (turns in air do not count): it is not a whole thread",
            p.tool
        );
        self.error(p.line, "thread-pitch", text);
    }

    /// The helix joins, with no move between, one about the axis of a whole thread: a lead-in or a
    /// lead-out.
    fn is_lead(&self, n: usize) -> bool {
        let all = &self.prog.helices;
        let whole = |h: &Helix| {
            h.tool
                .is_some_and(|t| has_axis(&self.mill.whole, t, h.centre))
        };
        let before = n.checked_sub(1).and_then(|k| all.get(k));
        let Some(h) = all.get(n) else {
            return false;
        };
        before.is_some_and(|b| b.moves.end == h.moves.start && whole(b))
            || (all.get(n + 1)).is_some_and(|a| h.moves.end == a.moves.start && whole(a))
    }

    /// Ends the cut in progress when move `m` is not part of it.
    pub(crate) fn leave_pass(&mut self, m: &Move) {
        let pass = self.mill.pass.as_ref();
        if pass.is_some_and(|p| m.kind == MoveKind::Rapid || m.tool != Some(p.tool)) {
            self.end_pass();
        }
    }

    /// After the last move.
    pub(crate) fn finish_mills(&mut self) {
        self.end_pass();
        for w in std::mem::take(&mut self.mill.partial) {
            if has_axis(&self.mill.axes, w.tool, w.centre) {
                self.wrong_arc(w);
            }
        }
        for n in std::mem::take(&mut self.mill.cut) {
            let Some((h, tool)) = (self.prog.helices.get(n)).and_then(|h| Some((h, h.tool?)))
            else {
                continue;
            };
            if !has_axis(&self.mill.whole, tool, h.centre) && !self.is_lead(n) {
                let text = format!(
                    "{}: the arcs cut metal and make no full turn in it, and they do not join a whole thread as a lead-in or a lead-out: it is not a whole thread",
                    mill_name(tool, h.centre)
                );
                self.error(h.line, "thread-pitch", text);
            }
        }
    }
}

fn mill_name(tool: u32, [x, y]: [f64; 2]) -> String {
    format!("T{tool} around X{x:.3} Y{y:.3}")
}
