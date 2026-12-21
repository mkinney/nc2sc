//! Checks each thread against the hole that is cut so far (#16). A tap or a thread mill removes
//! nothing here: the thread is not drawn. Its core (the thread's minor diameter) must find no metal,
//! and its full diameter must find some (`thread_hole.rs`).
//! Provenance: our own checks.

use std::collections::BTreeMap;
use std::f64::consts::TAU;

use serde::Serialize;

use crate::dexel::{Cut, Dexel};
use crate::interp::{Move, MoveKind, Program};
use crate::issue::{Issue, Severity};
use crate::sim::{RunSummary, TOUCH_MM};
use crate::thread_hole::{coarse_text, hole_fits, meets, metal_text, too_coarse};
use crate::threads::{Helix, Tapped, same_pitch};
use crate::tools::{Shape, Tool};

/// Most threads listed in the report; `threads_count` has them all.
pub const MAX_THREADS: usize = 1000;

/// One thread of the program, in mm.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Thread {
    pub line: usize,
    pub tool: Option<u32>,
    /// `G74`, `G84`, `G33.1`, or `helix` for a thread mill.
    pub code: &'static str,
    pub x_mm: f64,
    pub y_mm: f64,
    /// Z of the tool's tip at the bottom.
    pub bottom_z_mm: f64,
    /// From the top of the metal around the hole to the bottom (or the stock bottom). `None` when
    /// the tool has no shape or meets no metal.
    pub depth_mm: Option<f64>,
    /// As the program gives it, not the tool list.
    pub pitch_mm: Option<f64>,
    /// The major diameter: the tap's, or the helix's with its thread mill in a hole. `None` for
    /// any other tool, and for a thread around a boss.
    pub diameter_mm: Option<f64>,
}

/// What one threading tool did.
#[derive(Debug, Default)]
struct Use {
    threads: usize,
    cut_line: Option<usize>,
}

/// The checks of one run, fed with the moves in order.
pub(crate) struct Checks<'a> {
    prog: &'a Program,
    next_tapped: usize,
    next_helix: usize,
    /// Of the helix in progress: the highest metal that its thread cuts.
    helix_top: Option<f64>,
    uses: BTreeMap<u32, Use>,
    /// Tools of another kind in a tapping code, with the first line and code.
    not_taps: BTreeMap<u32, (usize, &'static str)>,
    coarse: bool,
    /// The last line with a `thread-hole` error of a thread mill: an arc is many moves.
    hole_line: Option<usize>,
    pub issues: Vec<Issue>,
}

impl<'a> Checks<'a> {
    pub fn new(prog: &'a Program) -> Checks<'a> {
        Checks {
            prog,
            next_tapped: 0,
            next_helix: 0,
            helix_top: None,
            uses: BTreeMap::new(),
            not_taps: BTreeMap::new(),
            coarse: false,
            hole_line: None,
            issues: Vec::new(),
        }
    }

    fn error(&mut self, line: usize, rule: &'static str, text: String) {
        self.issues.push(Issue {
            line,
            severity: Severity::Error,
            rule,
            text,
        });
    }

    /// Move `i` of the program, before it cuts. True when the tool is a tap or a thread mill, whose
    /// move is then done; any other tool is left to the sweep.
    pub fn step(
        &mut self,
        i: usize,
        path: [[f64; 3]; 2],
        tool: Option<&Tool>,
        dex: &mut Dexel,
        sum: &mut RunSummary,
    ) -> bool {
        let prog = self.prog;
        let m = &prog.moves[i];
        while prog
            .tapped
            .get(self.next_tapped)
            .is_some_and(|t| t.moves.end <= i)
        {
            self.next_tapped += 1;
        }
        let tapped = (prog.tapped.get(self.next_tapped)).filter(|t| t.moves.contains(&i));
        if let Some(t) = tapped.filter(|t| t.moves.start == i) {
            self.tapped_hole(t, m, tool, dex, sum);
        }
        match tool {
            Some(t) if matches!(t.shape, Shape::Tap(_)) => {
                if tapped.is_none() {
                    self.tap_outside_cycle(m, path, t, dex, sum);
                }
                true
            }
            Some(t) if matches!(t.shape, Shape::ThreadMill(_)) => {
                self.mill_move(i, path, t, dex, sum);
                true
            }
            _ => false,
        }
    }

    fn tapped_hole(
        &mut self,
        t: &Tapped,
        m: &Move,
        tool: Option<&Tool>,
        dex: &mut Dexel,
        sum: &mut RunSummary,
    ) {
        let path = [[t.at[0], t.at[1], t.top], [t.at[0], t.at[1], t.bottom]];
        let metal = tool.map(|tool| meets(dex, tool, tool.radius(), path));
        let is_tap = tool.is_some_and(|t| matches!(t.shape, Shape::Tap(_)));
        let thread = Thread {
            line: t.line,
            tool: m.tool,
            code: t.code,
            x_mm: t.at[0],
            y_mm: t.at[1],
            bottom_z_mm: t.bottom,
            depth_mm: metal.map(|c| c.depth).filter(|d| *d > TOUCH_MM),
            pitch_mm: t.pitch,
            diameter_mm: tool.filter(|_| is_tap).map(|t| t.diameter),
        };
        let cuts = thread.depth_mm.is_some();
        list(sum, thread);
        let (Some(tool), Some(metal)) = (tool, metal) else {
            return; // no shape: already an error of its own
        };
        if !is_tap {
            self.not_taps.entry(tool.number).or_insert((t.line, t.code));
            return;
        }
        let name = format!("T{} at X{:.3} Y{:.3}", tool.number, t.at[0], t.at[1]);
        self.uses.entry(tool.number).or_default().threads += 1;
        self.check_pitch(t.line, &name, tool, t.pitch);
        if cuts {
            sum.cutting_moves += 1;
            self.check_spindle(m, tool, &metal, sum);
        }
        if let Err((rule, why)) = hole_fits(t, tool, dex, path, cuts) {
            self.error(t.line, rule, format!("{name} ({}): {why}", t.code));
        }
    }

    fn check_pitch(&mut self, line: usize, name: &str, tool: &Tool, given: Option<f64>) {
        let want = tool.pitch().unwrap_or(0.0);
        let why = match given {
            Some(p) if same_pitch(p, want) => return,
            Some(p) => format!(
                "the program moves {p:.4} mm for each turn, and the tool's pitch is {want:.4} mm"
            ),
            None => format!(
                "the program does not give the pitch (F and S must be in force), so it is not checked against the tool's {want:.4} mm"
            ),
        };
        self.error(line, "thread-pitch", format!("{name}: {why}"));
    }

    fn check_spindle(&mut self, m: &Move, tool: &Tool, metal: &Cut, sum: &mut RunSummary) {
        if m.spindle_on {
            return;
        }
        sum.cut_with_spindle_off += 1;
        let text = format!("cut with the spindle stopped: {}", metal_text(tool, metal));
        self.error(m.line, "cut-spindle-off", text);
    }

    /// Metal that a threading tool meets at rapid. True when it is one.
    fn rapid(&mut self, m: &Move, tool: &Tool, metal: &Cut, sum: &mut RunSummary) -> bool {
        if m.kind != MoveKind::Rapid {
            return false;
        }
        sum.rapid_into_stock += 1;
        let text = format!("rapid move cuts stock: {}", metal_text(tool, metal));
        self.error(m.line, "rapid-into-stock", text);
        true
    }

    /// A tap that moves without a tapping code must meet no metal: nothing says that such a move is
    /// in step with the spindle, so it is not taken as a thread.
    fn tap_outside_cycle(
        &mut self,
        m: &Move,
        path: [[f64; 3]; 2],
        tool: &Tool,
        dex: &mut Dexel,
        sum: &mut RunSummary,
    ) {
        let metal = meets(dex, tool, tool.radius(), path);
        if metal.depth <= TOUCH_MM {
            return;
        }
        sum.cutting_moves += 1;
        if self.rapid(m, tool, &metal, sum) {
            return;
        }
        self.check_spindle(m, tool, &metal, sum);
        let text = format!(
            "a tap feeds into metal outside a tapping cycle, so its thread is not checked: {}",
            metal_text(tool, &metal)
        );
        self.error(m.line, "tap-no-cycle", text);
    }

    fn mill_move(
        &mut self,
        i: usize,
        path: [[f64; 3]; 2],
        tool: &Tool,
        dex: &mut Dexel,
        sum: &mut RunSummary,
    ) {
        let m = &self.prog.moves[i];
        let use_ = self.uses.entry(tool.number).or_default();
        let metal = meets(dex, tool, tool.radius(), path);
        if metal.depth > TOUCH_MM {
            use_.cut_line.get_or_insert(m.line);
            sum.cutting_moves += 1;
            if !self.rapid(m, tool, &metal, sum) {
                self.check_spindle(m, tool, &metal, sum);
                let core = tool.core_radius();
                let inner = meets(dex, tool, core, path);
                if too_coarse(core, dex) {
                    if !std::mem::replace(&mut self.coarse, true) {
                        self.error(m.line, "thread-hole", coarse_text(tool, dex));
                    }
                } else if inner.depth > TOUCH_MM && self.hole_line.replace(m.line) != Some(m.line) {
                    let text = format!(
                        "a thread mill meets metal deeper than its thread: the hole is missing, too small or too shallow (or the boss too large): {}",
                        metal_text(tool, &inner)
                    );
                    self.error(m.line, "thread-hole", text);
                }
            }
        }
        // The helices of every tool are in order; only those of thread mills are threads.
        let helices = &self.prog.helices;
        while helices
            .get(self.next_helix)
            .is_some_and(|h| h.moves.end <= i)
        {
            self.next_helix += 1;
            self.helix_top = None;
        }
        let Some(h) = (helices.get(self.next_helix)).filter(|h| h.moves.contains(&i)) else {
            return;
        };
        if metal.depth > TOUCH_MM {
            let top = metal.at[2] + metal.depth;
            self.helix_top = Some(self.helix_top.map_or(top, |t| t.max(top)));
        }
        if i + 1 == h.moves.end && h.turn.abs() >= TAU - 1e-6 {
            self.milled(h, tool, dex, sum);
        }
    }

    /// A helix of a full turn or more of a thread mill, at its end.
    fn milled(&mut self, h: &Helix, tool: &Tool, dex: &Dexel, sum: &mut RunSummary) {
        let bottom = h.z[0].min(h.z[1]);
        let boss = dex
            .column(h.centre[0], h.centre[1])
            .is_some_and(|k| dex.h[k] > bottom.max(dex.bottom) + TOUCH_MM);
        list(
            sum,
            Thread {
                line: h.line,
                tool: h.tool,
                code: "helix",
                x_mm: h.centre[0],
                y_mm: h.centre[1],
                bottom_z_mm: bottom,
                depth_mm: self.helix_top.map(|t| t - bottom.max(dex.bottom)),
                pitch_mm: Some(h.pitch()),
                diameter_mm: (!boss).then_some(2.0 * h.radius + tool.diameter),
            },
        );
        self.uses.entry(tool.number).or_default().threads += 1;
        let name = format!(
            "T{} around X{:.3} Y{:.3}",
            tool.number, h.centre[0], h.centre[1]
        );
        self.check_pitch(h.line, &name, tool, Some(h.pitch()));
        if self.helix_top.is_none() {
            let text = format!("{name}: the thread mill meets no metal, so it cuts no thread");
            self.error(h.line, "thread-no-metal", text);
        }
    }

    /// The findings that are one for each tool.
    pub fn finish(mut self) -> Vec<Issue> {
        for (n, u) in std::mem::take(&mut self.uses) {
            if u.threads > 0 {
                self.issues.push(Issue {
                    line: 0,
                    severity: Severity::Warning,
                    rule: "thread-not-shown",
                    text: format!(
                        "T{n}: {} threads are checked but not shown: the metal keeps the size it had before the thread.",
                        u.threads
                    ),
                });
            } else if let Some(line) = u.cut_line {
                let text = format!(
                    "thread mill T{n} cuts metal, but with no helix of a full turn in the XY plane: its thread is not checked"
                );
                self.error(line, "thread-pitch", text);
            }
        }
        for (n, (line, code)) in std::mem::take(&mut self.not_taps) {
            self.issues.push(Issue {
                line,
                severity: Severity::Warning,
                rule: "tapping-tool",
                text: format!(
                    "T{n} is in a tapping cycle ({code}) and its shape is not a tap: it is cut as that shape, and its hole and pitch are not checked. Give it in the tools list as `{n} tap <diameter> pitch=<pitch>`."
                ),
            });
        }
        self.issues
    }
}

fn list(sum: &mut RunSummary, t: Thread) {
    sum.threads_count += 1;
    if sum.threads.len() < MAX_THREADS {
        sum.threads.push(t);
    }
}
