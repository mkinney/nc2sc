//! The words of a block: the end point of a move, numbers without a decimal point, the X word of
//! a dwell, the unit, the tool that M61 names, and the codes that the control's facts do not name.
//! Provenance: RS-274/NGC distance modes (NIST RS274NGC v3, public) and the ncfacts claims named
//! below, in our own words.

use nc_lint::token::{Block, Code, tokenize};

use crate::comments::quote;
use crate::dialect::{Control, Dialect};
use crate::interp::{Interp, fmt_code};
use crate::issue::{Severity, Units};
use crate::mach::plain_comments;

/// Codes that change nothing that gcode-sim models (dwell, exact stop, path mode, tool length,
/// feed mode, spindle speed mode, smoothing). Any other code that is not interpreted is an error:
/// it may move the tool (a pocket cycle, a macro call), so the run would prove nothing.
/// The numbers are the code times ten (`G61.1` is 611).
pub(crate) const NO_GEOMETRY: &[i64] = &[
    40, 80, 90, 150, 400, 430, 431, 490, 500, 501, 610, 611, 640, 690, 930, 940, 950, 960, 970,
    1030, 1870,
];

/// The blocks of a program, one line at a time: the words of a whole program take many times the
/// memory of its text (#39).
pub(crate) fn blocks(text: &str, d: &Dialect) -> impl Iterator<Item = Block> {
    text.lines().enumerate().flat_map(|(i, line)| {
        let numbered = move |b| Block { line: i + 1, ..b };
        tokenize(&plain_comments(d, line)).into_iter().map(numbered)
    })
}

impl Interp<'_> {
    /// Millimetres per program unit; a program that moves before G20/G21 takes the default.
    pub(crate) fn scale(&mut self, line: usize) -> f64 {
        if let Some(u) = self.st.units {
            return u.scale();
        }
        let (u, sev, text) = match self.o.default_units {
            Some(u) => (
                u,
                Severity::Note,
                format!("no G20/G21 before the first move: {u:?} assumed (--units)"),
            ),
            None => (
                Units::Mm,
                Severity::Error,
                "no G20/G21 before the first move and no --units: mm assumed".to_string(),
            ),
        };
        self.set_units(u);
        self.once(line, sev, "units-unset", text);
        u.scale()
    }

    /// M61 names the tool in the spindle; nothing moves (LinuxCNC p.982, PathPilot KB 1100MX p.21).
    pub(crate) fn name_loaded_tool(&mut self, b: &Block, ms: &[i64]) {
        if self.d.linuxcnc_family() && ms.contains(&610) {
            let q = b.word('Q').and_then(|w| w.value);
            let q = q.filter(|q| *q >= 0.0 && q.fract() == 0.0);
            self.st.tool = q.map(|q| q as u32);
        }
    }

    /// The end point of a move: the given words in the distance mode, the others unchanged.
    pub(crate) fn target(&mut self, b: &Block) -> Result<[Option<f64>; 3], String> {
        self.end_point(b, false)
    }

    /// The intermediate point of G28 and G30. An incremental zero moves nothing, so there it is
    /// also good for an axis whose position is not known (`G91 G28 Z0.` as a safe start).
    pub(crate) fn home_target(&mut self, b: &Block) -> Result<[Option<f64>; 3], String> {
        self.end_point(b, true)
    }

    fn end_point(&mut self, b: &Block, zero_stays: bool) -> Result<[Option<f64>; 3], String> {
        let scale = self.scale(b.line);
        let mut t = self.st.pos;
        for (i, l) in ['X', 'Y', 'Z'].into_iter().enumerate() {
            let Some(v) = b.word(l).and_then(|w| w.value) else {
                continue;
            };
            t[i] = if self.st.absolute {
                Some(v * scale)
            } else {
                match self.st.pos[i] {
                    Some(p) => Some(p + v * scale),
                    None if zero_stays && v == 0.0 => None,
                    None => return Err(format!("incremental {l} from an unknown position")),
                }
            };
        }
        Ok(t)
    }

    /// An error for each malformed word and for each axis that gcode-sim does not have. The U of a
    /// Mach4 dwell is a time.
    pub(crate) fn check_words(&mut self, b: &Block) {
        for (what, raw) in &b.format_issues {
            self.issue(
                b.line,
                Severity::Error,
                "word-format",
                format!("{what:?} in `{}`: not simulated", quote(raw)),
            );
        }
        for w in &b.words {
            let time = w.letter == 'U' && self.mach4_dwell(b);
            if is_other_axis(w.letter) && !time {
                self.issue(
                    b.line,
                    Severity::Error,
                    "axis-not-simulated",
                    format!(
                        "{} axis word `{}` is not simulated (3 axes only)",
                        w.letter,
                        quote(&w.raw)
                    ),
                );
            }
        }
    }

    /// A warning, once, for each G or M code that the control's facts do not name.
    pub(crate) fn check_known(&mut self, b: &Block) {
        let Some(known) = &self.o.known_codes else {
            return;
        };
        let missing: Vec<Code> = b
            .codes('G')
            .chain(b.codes('M'))
            .filter(|c| !known.contains(c))
            .collect();
        for (l, n) in missing {
            let text = format!(
                "{l}{} is not in the ncfacts of {}",
                fmt_code(n),
                self.d.facts_id
            );
            self.once(b.line, Severity::Warning, "code-not-in-facts", text);
        }
    }

    pub(crate) fn unknown_axes(&mut self, b: &Block) {
        for (i, l) in ['X', 'Y', 'Z'].into_iter().enumerate() {
            if b.has(l) {
                self.st.pos[i] = None;
            }
        }
    }

    /// FANUC and Haas may read `Z-5` as 5 of the smallest unit (0.005 mm), not as 5 mm. The
    /// simulation takes whole units, so its path may not be the path of the machine: an error.
    pub(crate) fn check_whole_numbers(&mut self, b: &Block) {
        if !self.d.whole_number_is_smallest_unit {
            return;
        }
        // K is a repeat count or a peck depth in a cycle; I, J and K are lengths on an arc only.
        let arc = matches!(self.st.motion, Some(20 | 30));
        let bad: Vec<&str> = b
            .words
            .iter()
            .filter(|w| {
                matches!(w.letter, 'X' | 'Y' | 'Z' | 'R')
                    || (arc && matches!(w.letter, 'I' | 'J' | 'K'))
            })
            .filter(|w| !w.has_decimal && w.value.is_some_and(|v| v != 0.0))
            .map(|w| w.raw.as_str())
            .collect();
        if !bad.is_empty() {
            let text = format!(
                "no decimal point in {}: {} may read it in the smallest unit (0.001 mm or 0.0001 inch), gcode-sim took whole units; write the decimal point",
                quote(&bad.join(" ")),
                self.d.name
            );
            self.issue(b.line, Severity::Error, "no-decimal-point", text);
        }
    }

    /// G4 on a control where its X is the dwell time, not a move: FANUC (ncfacts `fanuc-0id` and
    /// `fanuc-0if-mc`, G04), Centroid (ncfacts `centroid-cnc12`, G04) and Mach4 (ncfacts
    /// `mach4`, G04).
    pub(crate) fn x_is_dwell_time(&self, b: &Block) -> bool {
        b.codes('G').any(|c| c.1 == 40)
            && matches!(
                self.d.control,
                Control::Fanuc | Control::Centroid | Control::Mach4
            )
    }

    /// Whether a block, by its own words, runs the cycle kept from an earlier block (#63). X, Y or Z
    /// does, but not the X of a dwell, and not in a G28, G30 or G53 block: its axes go to a machine
    /// position (`home_or_machine`), and the interpreter does not run the cycle there. Nor in a
    /// Grbl or grblHAL block whose axes are an offset ([`Self::sets_offset`]). R does too:
    /// FANUC drills on it (B-64694EN-2/01 p.48), and on any control counting it can only report
    /// more. Not the R of FANUC G05.1 (a level, B-64694EN-2/01 p.208) or of PathPilot G64 (a path
    /// deviation, Tormach KB, G64/M59 Guide p.1).
    pub(crate) fn runs_kept_cycle(&self, b: &Block) -> bool {
        let code = |n: i64| b.codes('G').any(|c| c.1 == n);
        let moves = if self.x_is_dwell_time(b) {
            b.has('Y') || b.has('Z')
        } else {
            has_axis(b) && ![280, 300, 530].into_iter().any(code) && !self.sets_offset(b)
        };
        let other_r = match self.d.control {
            Control::Fanuc => code(51),
            Control::Tormach => code(640),
            _ => false,
        };
        moves || (b.has('R') && !other_r)
    }

    /// As [`Self::x_is_dwell_time`], and Y or Z in such a block is an error.
    pub(crate) fn dwell_with_x(&mut self, b: &Block) -> bool {
        let dwell = self.x_is_dwell_time(b);
        if dwell && (b.has('Y') || b.has('Z')) {
            let text = "Y or Z in a dwell block (G4): not simulated, it may move the tool".into();
            self.issue(b.line, Severity::Error, "not-simulated", text);
            self.unknown_axes(b);
        } else if self.mach4_dwell(b) && b.codes('G').count() > 1 {
            let text = "G4 with another G code in its block: mach4 does not allow it (p.17), and gcode-sim runs no move of it";
            self.issue(b.line, Severity::Error, "not-simulated", text.into());
            self.unknown_axes(b);
        }
        dwell
    }
}

/// A rotary or second linear axis, which gcode-sim does not have.
pub(crate) fn is_other_axis(letter: char) -> bool {
    matches!(letter, 'A' | 'B' | 'C' | 'U' | 'V' | 'W')
}

pub(crate) fn has_axis(b: &Block) -> bool {
    b.has('X') || b.has('Y') || b.has('Z')
}

pub(crate) fn has_centre(b: &Block) -> bool {
    b.has('I') || b.has('J') || b.has('K')
}
