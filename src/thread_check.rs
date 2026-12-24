//! Checks each thread against the hole that is cut so far (#16). A tap or a thread mill removes
//! nothing here: the thread is not drawn. Its core (the thread's minor diameter) must find no metal,
//! and its full diameter must find some (`thread_hole.rs`).
//! Provenance: our own checks.

use std::collections::BTreeMap;

use crate::catalog::{f3, f4, t, tr};
use serde::Serialize;

use crate::dexel::{Cut, Dexel};
use crate::found::Findings;
use crate::interp::{Move, MoveKind, Program};
use crate::issue::{Issue, Severity};
use crate::sim::{RunSummary, TOUCH_MM};
use crate::spindle::{self, Doubts};
use crate::thread_hole::{hole_fits, meets, metal_text};
use crate::thread_mill::Mill;
use crate::threads::{Tapped, same_pitch};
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

/// The checks of one run, fed with the moves in order.
pub(crate) struct Checks<'a> {
    pub prog: &'a Program,
    next_tapped: usize,
    pub mill: Mill,
    /// The threads of each threading tool.
    pub uses: BTreeMap<u32, usize>,
    /// Tools of another kind in a tapping code, with the first line and code.
    not_taps: BTreeMap<u32, (usize, &'static str)>,
    pub issues: Findings,
    doubts: Doubts,
}

impl<'a> Checks<'a> {
    pub fn new(prog: &'a Program) -> Checks<'a> {
        Checks {
            prog,
            next_tapped: 0,
            mill: Mill::default(),
            uses: BTreeMap::new(),
            not_taps: BTreeMap::new(),
            issues: Findings::default(),
            doubts: Doubts::default(),
        }
    }

    pub fn error(&mut self, line: usize, rule: &'static str, text: String) {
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
        self.leave_pass(m);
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
            // The control refuses G33.1 then, whatever the tool and also in air (LinuxCNC p.948).
            // A tap needs no such look: it is an error of its own when it meets no metal.
            if t.code == "G33.1"
                && let Some(why) = stopped(m)
            {
                let text = tr!("thread_check.g33_1_spindle_stopped_needs", why = why);
                self.error(t.line, "rigid-tap", text);
            }
            self.not_taps.entry(tool.number).or_insert((t.line, t.code));
            return;
        }
        let name = tr!(
            "thread_check.tool_at",
            tool = tool.number,
            x = f3(t.at[0]),
            y = f3(t.at[1])
        );
        *self.uses.entry(tool.number).or_default() += 1;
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
        match given {
            Some(p) if same_pitch(p, want) => {}
            Some(p) => self.wrong_pitch(line, name, p, want),
            None => {
                let text = tr!(
                    "thread_check.program_does_not_give",
                    name = name,
                    want = f4(want)
                );
                self.error(line, "thread-pitch", text);
            }
        }
    }

    pub fn wrong_pitch(&mut self, line: usize, name: &str, given: f64, want: f64) {
        let text = tr!(
            "thread_check.program_moves_each_turn",
            name = name,
            given = f4(given),
            want = f4(want)
        );
        self.error(line, "thread-pitch", text);
    }

    pub fn check_spindle(&mut self, m: &Move, tool: &Tool, metal: &Cut, sum: &mut RunSummary) {
        let Some(why) = stopped(m) else {
            return self.unsure(m, &metal_text(tool, metal));
        };
        sum.cut_with_spindle_off += 1;
        let text = tr!(
            "thread_check.cut_spindle_stopped",
            why = why,
            metal = metal_text(tool, metal)
        );
        self.error(m.line, "cut-spindle-off", text);
    }

    /// A cut in which the spindle may stand still: a warning, once for each cause.
    pub fn unsure(&mut self, m: &Move, what: &str) {
        self.issues.extend(self.doubts.see(m, what));
    }

    /// Metal that a threading tool meets at rapid. True when it is one.
    pub fn rapid(&mut self, m: &Move, tool: &Tool, metal: &Cut, sum: &mut RunSummary) -> bool {
        if m.kind != MoveKind::Rapid {
            return false;
        }
        sum.rapid_into_stock += 1;
        let text = tr!(
            "thread_check.rapid_move_cuts_stock",
            metal = metal_text(tool, metal)
        );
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
        let text = tr!(
            "thread_check.tap_feeds_into_metal",
            metal = metal_text(tool, &metal)
        );
        self.error(m.line, "tap-no-cycle", text);
    }

    /// The findings that are one for each tool.
    pub fn finish(mut self) -> Findings {
        self.finish_mills();
        for (n, threads) in std::mem::take(&mut self.uses) {
            self.issues.push(Issue {
                line: 0,
                severity: Severity::Warning,
                rule: "thread-not-shown",
                text: tr!(
                    "thread_check.threads_checked_but_not",
                    tool = n,
                    threads = threads
                ),
            });
        }
        for (n, (line, code)) in std::mem::take(&mut self.not_taps) {
            self.issues.push(Issue {
                line,
                severity: Severity::Warning,
                rule: "tapping-tool",
                text: tr!(
                    "thread_check.tapping_cycle_shape_not",
                    tool = n,
                    code = code
                ),
            });
        }
        self.issues
    }
}

/// Why the spindle stands still in this move, for the end of a message. `None`: it turns.
fn stopped(m: &Move) -> Option<&'static str> {
    if !m.spindle_on {
        Some("")
    } else if m.after_change {
        Some(t("thread_check.no_m3_m4_since"))
    } else if !m.has_speed {
        Some(t("thread_check.no_above_force"))
    } else {
        spindle::stopped(m)
    }
}

pub(crate) fn list(sum: &mut RunSummary, t: Thread) {
    sum.threads_count += 1;
    if sum.threads.len() < MAX_THREADS {
        sum.threads.push(t);
    }
}
