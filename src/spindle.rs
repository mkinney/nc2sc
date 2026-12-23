//! Whether the spindle turns in a move: after M0 and M1 (#105), with S0 or no S (#106) and after a
//! tool change (#107). M3, M4 and M5 themselves are `State::spindle_on`. Where a fact says that the
//! spindle stands still, a cut is an error; where no fact says it, or a setting decides, a warning.
//! Provenance: ncfacts claims (data/ncfacts, page-checked; the pages are named below), in our own
//! words, and our own code.

use std::collections::BTreeSet;

use crate::dialect::Control;
use crate::interp::{Interp, Move};
use crate::issue::{Issue, Severity};
use crate::sinumerik_lex::{Line, Value};

/// What is known of the spindle in a move, besides M3, M4 and M5.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Turning {
    #[default]
    Yes,
    /// It stands still; the reason ends a message.
    No(&'static str),
    /// It may stand still, since this line (0: the whole program) and for this reason.
    Unsure(usize, &'static str),
}

const NO_SPEED: &str = " (no S above 0 is in force)";
const CLEARED: &str = " (the end of rigid tapping sets S to 0, and no new S came)";
const CHANGED: &str = " (no M3 or M4 since the tool change)";
const HALTED: &str = " (no M3 or M4 since M0 or M1, which stops the spindle)";

const MAY_CHANGE: &str =
    "no M3 or M4 came after the tool change, and no fact says that it turns on this control";
const MAY_HALT: &str =
    "no M3 or M4 came after M0 or M1, and no fact says that it turns on this control";
const MAY_CYCLE: &str = "no M3 or M4 came after the tool change, M0 or M1, and the facts do not say if the cycle starts it";
const SPEED_UNSET: &str = "the program gives no S before it, so the speed is not known";

#[derive(Debug, Clone, Copy, Default, PartialEq)]
enum Speed {
    #[default]
    Unset,
    Given(f64),
    /// FANUC sets S to 0 when rigid tapping is cancelled (B-64694EN-2/01 p.79, p.83, p.87, p.89).
    Cleared,
}

/// What stopped the spindle, or may have, since the last M3 or M4.
#[derive(Debug, Clone, Copy)]
struct Stop {
    line: usize,
    /// A tool change, not a program stop.
    change: bool,
    sure: bool,
}

/// The spindle as the blocks so far leave it.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Spindle {
    speed: Speed,
    stop: Option<Stop>,
}

impl Spindle {
    /// M3, M4, or a cycle that turns the spindle itself.
    pub(crate) fn start(&mut self) {
        self.stop = None;
    }

    /// The end of FANUC rigid tapping. An S in the block comes after it.
    pub(crate) fn clear_speed(&mut self) {
        self.speed = Speed::Cleared;
    }

    /// The first stop is the one to name, but one that is sure wins.
    fn halt(&mut self, stop: Stop) {
        if self.stop.is_none_or(|old| stop.sure && !old.sure) {
            self.stop = Some(stop);
        }
    }

    /// The S, M6 and M3 or M4 of a block, before its moves. In one block the tool change comes
    /// before M3 and M4 (LinuxCNC p.927). G96 and G97 leave the S alone: the spindle turns on.
    pub(crate) fn note(
        &mut self,
        control: Control,
        line: usize,
        s: Option<f64>,
        change: bool,
        start: bool,
    ) {
        if let Some(s) = s {
            self.speed = Speed::Given(s);
        }
        if change {
            self.halt(Stop {
                line,
                change,
                sure: change_stops(control),
            });
        }
        if start {
            self.start();
        }
    }
}

/// A fact says that M6 stops the spindle: LinuxCNC p.606 and p.979, Haas 96-8210 Rev V p.471,
/// PathPilot 1100MX programming p.20 (without a tool changer). On grblHAL a setting decides (core
/// wiki p.12: some modes start it again), and the facts of the other controls do not say.
fn change_stops(c: Control) -> bool {
    matches!(c, Control::LinuxCnc | Control::Tormach | Control::Haas)
}

/// M0 and M1 stop the spindle: Haas 96-8210 Rev V p.470, Mach4 p.82, and Okuma (Pocketbook p.44, by
/// a parameter; `okuma.rs` takes it as stopped). `None`: they leave it on, grblHAL p.16. On Mazak
/// the machine decides (H740PB0041E p.117), on LinuxCNC (p.583) and Centroid (p.278) M0 can be
/// changed, and the facts of the others do not say.
fn program_stop_stops(c: Control) -> Option<bool> {
    match c {
        Control::GrblHal => None,
        Control::Haas | Control::Mach4 | Control::Okuma => Some(true),
        _ => Some(false),
    }
}

/// With no S the spindle does not turn: Haas needs one for M3 and M4 (Mill Programming Workbook 2015
/// p.25), and on Grbl S is 0 at the start (wiki p.2), which is off (p.17). Elsewhere an S from
/// before the program may be in force (Mach4 p.83 says so).
fn needs_speed(c: Control) -> bool {
    matches!(c, Control::Haas | Control::Grbl)
}

impl Interp<'_> {
    /// M0 and M1 of a block, after its moves and its M3 or M4.
    pub(crate) fn program_stop(&mut self, line: usize, ms: &[i64]) {
        if ms.iter().any(|m| matches!(m, 0 | 10))
            && let Some(sure) = program_stop_stops(self.d.control)
        {
            self.st.rates.spindle.halt(Stop {
                line,
                change: false,
                sure,
            });
        }
    }

    /// The S, M3, M4 and M6 of a SINUMERIK block, and the time of its G4. The S of a G4 block is
    /// not taken as a speed.
    pub(crate) fn sinumerik_spindle(&mut self, line: usize, b: &Line, ms: &[i64], dwell: bool) {
        let s = match b.get("S") {
            Some(Value::Plain(s)) if !dwell => Some(s),
            _ => None,
        };
        if dwell {
            self.sinumerik_dwell(line, b);
        }
        let start = ms.iter().any(|m| matches!(m, 3 | 4));
        let spindle = &mut self.st.rates.spindle;
        spindle.note(self.d.control, line, s, ms.contains(&6), start);
    }

    /// What is known of the spindle for a move that is pushed now.
    pub(crate) fn turning(&self, cycle: bool) -> Turning {
        let control = self.d.control;
        let Spindle { speed, stop } = self.st.rates.spindle;
        // Haas: G84 and G74 start the spindle (workbook p.88 and p.89). The other cycles take the
        // last M3, M4 or M5, and else M3 (96-8210 Rev V p.409, p.411, p.417, p.418).
        let haas_cycle = cycle && control == Control::Haas;
        let taps = haas_cycle && matches!(self.st.motion, Some(740 | 840));
        let stop = stop.filter(|_| !taps);
        match (speed, stop) {
            (_, Some(s)) if s.sure && !haas_cycle => {
                return Turning::No(if s.change { CHANGED } else { HALTED });
            }
            (Speed::Given(s), _) if s <= 0.0 => return Turning::No(NO_SPEED),
            (Speed::Cleared, _) => return Turning::No(CLEARED),
            (Speed::Unset, _) if needs_speed(control) => return Turning::No(NO_SPEED),
            _ => {}
        }
        match stop {
            Some(s) if haas_cycle => Turning::Unsure(s.line, MAY_CYCLE),
            Some(s) if s.change => Turning::Unsure(s.line, MAY_CHANGE),
            Some(s) => Turning::Unsure(s.line, MAY_HALT),
            None if speed == Speed::Unset => Turning::Unsure(0, SPEED_UNSET),
            None => Turning::Yes,
        }
    }
}

/// Why the spindle stands still in this move, for the end of a message. `None`: no fact says so.
pub(crate) fn stopped(m: &Move) -> Option<&'static str> {
    match m.turning {
        _ if !m.spindle_on => Some(""),
        Turning::No(why) => Some(why),
        _ => None,
    }
}

/// The doubts that are reported: one warning for each cause, at the first cut after it.
#[derive(Debug, Default)]
pub(crate) struct Doubts(BTreeSet<(usize, &'static str)>);

impl Doubts {
    /// The warning for a cut that the spindle may not turn in; `what` is the cut.
    pub(crate) fn see(&mut self, m: &Move, what: &str) -> Option<Issue> {
        let Turning::Unsure(since, why) = m.turning else {
            return None;
        };
        let from = match since {
            0 => String::new(),
            n => format!(" (line {n})"),
        };
        self.0.insert((since, why)).then(|| Issue {
            line: m.line,
            severity: Severity::Warning,
            rule: "spindle-unsure",
            text: format!("the spindle may stand still in this cut: {why}{from}: {what}"),
        })
    }
}
