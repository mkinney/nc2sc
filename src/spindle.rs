//! Whether the spindle turns in a move: after M0 and M1 (#105), with S0 or no S (#106), after a
//! tool change (#107), and after M19, Haas M89 and Centroid G76. M3, M4 and M5 themselves are
//! `State::spindle_on`. Where a fact says that the spindle stands still, a cut is an error; where no
//! fact says it, or a setting decides, a warning.
//! Provenance: ncfacts claims (data/ncfacts, page-checked; the pages are named below), in our own
//! words, and our own code.

use std::collections::BTreeSet;

use nc_lint::token::Block;

use crate::catalog::{t, tr};
use crate::dialect::Control;
use crate::interp::{Interp, Move};
use crate::issue::{Issue, Severity};
use crate::sinumerik_lex::{Line, Value};

/// What is known of the spindle in a move, besides M3, M4 and M5.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Turning {
    #[default]
    Yes,
    /// It stands still; the id of the reason, which ends a message.
    No(&'static str),
    /// It may stand still.
    Unsure(Doubt),
}

const NO_SPEED: &str = "spindle.no_speed";
const CLEARED: &str = "spindle.cleared";
const LATE: &str = "spindle.late";
const SPEED_UNSET: &str = "spindle.speed_unset";
const MAY_CYCLE: &str = "spindle.may_cycle";

/// For each [`Cause`]: the end of an error, and the reason in a warning.
const WHY: [(&str, &str); CAUSES] = [
    ("spindle.since_change", "spindle.after_change"),
    ("spindle.since_halt", "spindle.after_halt"),
    ("spindle.since_orient", "spindle.after_orient"),
    ("spindle.since_coolant_off", "spindle.after_coolant_off"),
    ("spindle.since_bore", "spindle.after_bore"),
];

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
enum Cause {
    /// M6.
    Change,
    /// M0, M1 and M60, and Centroid M200 and M201.
    Halt,
    /// M19.
    Orient,
    /// Haas M89.
    CoolantOff,
    /// Centroid G76.
    Bore,
}
const CAUSES: usize = 5;

#[derive(Debug, Clone, Copy)]
struct Stop {
    line: u32,
    sure: bool,
}

/// Why the spindle may stand still: the line of the last stop of each cause (0: none), no S so far,
/// and a cycle that may start it. Small, because each move holds one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Doubt {
    since: [u32; CAUSES],
    unset: bool,
    cycle: bool,
}

/// The spindle as the blocks so far leave it. Each cause is kept by itself: one does not hide
/// another.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Spindle {
    speed: Speed,
    stops: [Option<Stop>; CAUSES],
    /// The M3 or M4 of a Haas block, which comes after its moves: the spindle was on before it.
    late: Option<bool>,
}

impl Spindle {
    /// M3, M4, or a cycle that turns the spindle itself.
    pub(crate) fn start(&mut self) {
        self.stops = [None; CAUSES];
    }

    /// The end of FANUC rigid tapping. An S in the block comes after it.
    pub(crate) fn clear_speed(&mut self) {
        self.speed = Speed::Cleared;
    }

    fn halt(&mut self, cause: Cause, line: usize, sure: bool) {
        let line = u32::try_from(line).unwrap_or(u32::MAX);
        self.stops[cause as usize] = Some(Stop { line, sure });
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
            self.halt(Cause::Change, line, change_stops(control));
        }
        if start && control != Control::Haas {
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
/// the machine decides (H740PB0041E p.117), on LinuxCNC (p.583, M60 too) and Centroid (p.278) M0 can
/// be changed, and the facts of the others do not say. Centroid M200 and M201 stop for the operator as
/// M0 does (p.297, p.298).
fn program_stop_stops(c: Control) -> Option<bool> {
    match c {
        Control::GrblHal => None,
        Control::Haas | Control::Mach4 | Control::Okuma => Some(true),
        _ => Some(false),
    }
}

/// M19 turns the spindle to an angle and stops it there: LinuxCNC p.980 (locked until M3, M4 or
/// M5), PathPilot (Post Processor Guidelines p.7), Haas 96-8210 Rev V p.473. On Centroid a macro
/// decides (p.281), and the facts of the others give no more than its name, or not that.
fn orient_stops(c: Control) -> bool {
    matches!(c, Control::LinuxCnc | Control::Tormach | Control::Haas)
}

/// With no S the spindle does not turn: Haas needs one for M3 and M4 (Mill Programming Workbook 2015
/// p.25). An S from before the program stays there too (p.24, p.124), but there is none at power-on
/// (p.24). On Grbl S is 0 at the start (wiki p.2), which is off (p.17). Elsewhere an S from before
/// the program may be in force (Mach4 p.83 says so).
fn needs_speed(c: Control) -> bool {
    matches!(c, Control::Haas | Control::Grbl)
}

impl Interp<'_> {
    /// An S below 0, also when nothing is cut with it (#160). An error on LinuxCNC (p.996) and
    /// PathPilot (KB 1100MX p.22), and on Haas, where S is a number with no sign (Workbook p.33). No
    /// fact of the others says what they do. Grbl refuses the block (`grbl_block.rs`).
    pub(crate) fn speed_sign(&mut self, line: usize, s: Option<f64>) {
        let page = match self.d.control {
            _ if s.is_none_or(|s| s >= 0.0) => return,
            Control::Grbl => return,
            Control::LinuxCnc => "p.996",
            Control::Tormach => "KB 1100MX p.22",
            Control::Haas => "Haas Mill Programming Workbook 2015 p.33",
            _ => {
                let text = tr!("spindle.below_zero_unsure", name = self.d.name);
                return self.once(line, Severity::Warning, "speed-below-zero", text);
            }
        };
        let text = tr!("spindle.below_zero", name = self.d.name, page = page);
        self.once(line, Severity::Error, "speed-below-zero", text);
    }

    /// The S of a block. Two of them are an error: LinuxCNC (p.920) allows one, and FANUC takes the
    /// last or gives an alarm, by a parameter (B-64697EN/01 p.257). So the last one is kept.
    pub(crate) fn speed_word(&mut self, b: &Block) -> Option<f64> {
        let mut all = b.words.iter().filter(|w| w.letter == 'S');
        let first = all.next()?;
        let Some(last) = all.next_back() else {
            self.speed_sign(b.line, first.value);
            return first.value;
        };
        self.speed_sign(b.line, last.value);
        let text = t("spindle.word_twice");
        self.issue(b.line, Severity::Error, "word-twice", text.into());
        last.value
    }

    /// M19 of a block, before its moves. Haas runs its M codes, M3 and M4 too, after the moves
    /// (96-8210 Rev V p.467, Workbook p.122): [`Self::program_stop`]. `start`: M3 or M4 is there.
    pub(crate) fn spindle_order(&mut self, b: &Block, start: bool) {
        let (c, on) = (self.d.control, self.st.spindle_on);
        let spindle = &mut self.st.rates.spindle;
        if c == Control::Haas {
            spindle.late = start.then_some(on);
        } else if b.has_code(('M', 190)) {
            spindle.halt(Cause::Orient, b.line, orient_stops(c));
        }
    }

    /// What stops the spindle at the end of a block, after its moves and its M3 or M4: M0 and M1,
    /// M60 of LinuxCNC (p.924, p.978) and PathPilot (1100MX programming p.4), a hole of Centroid's
    /// G76 (p.258: it ends with M5), and M19 and M89 on Haas, which runs M codes last (96-8210 Rev V
    /// p.467). M89 stops the spindle and does not start it again (p.483); M88 does (Workbook p.129).
    pub(crate) fn program_stop(&mut self, line: usize, ms: &[i64]) {
        let c = self.d.control;
        let (haas, family) = (c == Control::Haas, self.d.linuxcnc_family());
        let last = self.out.moves.last();
        let bored = c == Control::Centroid
            && self.st.motion == Some(760)
            && last.is_some_and(|m| m.cycle && m.line == line);
        let message = |m: i64| c == Control::Centroid && matches!(m, 2000 | 2010);
        let halts =
            (ms.iter()).any(|m| matches!(m, 0 | 10) || (*m == 600 && family) || message(*m));
        let spindle = &mut self.st.rates.spindle;
        if spindle.late.take().is_some() {
            spindle.start();
        }
        if halts && let Some(sure) = program_stop_stops(c) {
            spindle.halt(Cause::Halt, line, sure);
        }
        if haas && ms.contains(&190) {
            spindle.halt(Cause::Orient, line, orient_stops(c));
        }
        if haas && ms.contains(&890) {
            spindle.halt(Cause::CoolantOff, line, true);
        }
        if bored {
            spindle.halt(Cause::Bore, line, true);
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
        self.speed_sign(line, s);
        let start = ms.iter().any(|m| matches!(m, 3 | 4));
        let spindle = &mut self.st.rates.spindle;
        spindle.note(self.d.control, line, s, ms.contains(&6), start);
    }

    /// What is known of the spindle for a move that is pushed now.
    pub(crate) fn turning(&self, cycle: bool) -> Turning {
        let control = self.d.control;
        let Spindle {
            speed,
            mut stops,
            late,
        } = self.st.rates.spindle;
        if late == Some(false) && !cycle {
            return Turning::No(LATE);
        }
        // Haas: G84 and G74 start the spindle (workbook p.88 and p.89). The other cycles take the
        // last M3, M4 or M5, and else M3 (96-8210 Rev V p.409, p.411, p.417, p.418).
        let haas_cycle = cycle && control == Control::Haas;
        if haas_cycle && matches!(self.st.motion, Some(740 | 840)) {
            stops = [None; CAUSES];
        }
        // No fact says if the next hole of Centroid's G76 starts the spindle again.
        if let Some(bore) = &mut stops[Cause::Bore as usize] {
            bore.sure = !(cycle && self.st.motion == Some(760));
        }
        let sure = |s: &Option<Stop>| s.is_some_and(|s| s.sure);
        if !haas_cycle && let Some(cause) = stops.iter().position(sure) {
            return Turning::No(WHY[cause].0);
        }
        match speed {
            Speed::Given(s) if s <= 0.0 => return Turning::No(NO_SPEED),
            Speed::Cleared => return Turning::No(CLEARED),
            Speed::Unset if needs_speed(control) => return Turning::No(NO_SPEED),
            _ => {}
        }
        let doubt = Doubt {
            since: stops.map(|s| s.map_or(0, |s| s.line)),
            unset: speed == Speed::Unset,
            cycle: haas_cycle,
        };
        if doubt.unset || doubt.since != [0; CAUSES] {
            Turning::Unsure(doubt)
        } else {
            Turning::Yes
        }
    }
}

/// Why the spindle stands still in this move, for the end of a message. `None`: no fact says so.
pub(crate) fn stopped(m: &Move) -> Option<&'static str> {
    match m.turning {
        _ if !m.spindle_on => Some(""),
        Turning::No(why) => Some(t(why)),
        _ => None,
    }
}

impl Doubt {
    /// Each cause: its line (0: the whole program) and the id of the reason.
    fn causes(&self) -> Vec<(u32, &'static str)> {
        let stops = self.since.iter().zip(WHY).filter(|(line, _)| **line > 0);
        let mut all: Vec<_> = stops.map(|(line, why)| (*line, why.1)).collect();
        if self.cycle {
            let last = all.iter().map(|c| c.0).max();
            all = last.map(|line| (line, MAY_CYCLE)).into_iter().collect();
        }
        all.extend(self.unset.then_some((0, SPEED_UNSET)));
        all
    }
}

/// The doubts that are reported: one warning for each cause, at the first cut after it.
#[derive(Debug, Default)]
pub(crate) struct Doubts(BTreeSet<(u32, &'static str)>);

impl Doubts {
    /// The warnings for a cut that the spindle may not turn in; `what` is the cut.
    pub(crate) fn see(&mut self, m: &Move, what: &str) -> Vec<Issue> {
        let Turning::Unsure(doubt) = m.turning else {
            return Vec::new();
        };
        let mut causes = doubt.causes();
        causes.retain(|c| self.0.insert(*c));
        let warning = |(since, why): (u32, &'static str)| {
            let from = match since {
                0 => String::new(),
                n => tr!("spindle.from_line", n = n),
            };
            Issue {
                line: m.line,
                severity: Severity::Warning,
                rule: "spindle-unsure",
                text: tr!(
                    "spindle.may_stand_still",
                    why = t(why),
                    from = from,
                    what = what
                ),
            }
        };
        causes.into_iter().map(warning).collect()
    }
}
