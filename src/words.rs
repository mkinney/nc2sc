//! The words of a block: the end point of a move, numbers without a decimal point, the X word of
//! a dwell, the unit, the tool that M61 names, and the codes that the control's facts do not name.
//! Provenance: RS-274/NGC distance modes (NIST RS274NGC v3, public) and the ncfacts claims named
//! below, in our own words.

use nc_lint::token::{Block, Code, Word};

use crate::comments::quote;
use crate::dialect::Control;
use crate::interp::Interp;
use crate::issue::{Severity, Units};
use crate::transform_codes::{runs, takes_axes};

/// Codes that change nothing that gcode-sim models (dwell, exact stop, path mode, tool length,
/// feed mode, spindle speed mode, smoothing). Any other code that is not interpreted is an error:
/// it may move the tool (a pocket cycle, a macro call), so the run would prove nothing.
/// The numbers are the code times ten (`G61.1` is 611).
pub(crate) const NO_GEOMETRY: &[i64] = &[
    40, 80, 90, 150, 400, 430, 431, 490, 500, 501, 610, 611, 640, 690, 930, 940, 950, 960, 970,
    1030, 1870,
];

impl Interp<'_> {
    /// Millimetres per program unit; a program that moves before it sets a unit takes the default.
    pub(crate) fn scale(&mut self, line: usize) -> f64 {
        if let Some(u) = self.st.units {
            return u.scale();
        }
        let codes = match self.d.control {
            Control::Sinumerik => "G70/G71/G700/G710",
            _ => "G20/G21",
        };
        let (u, sev, text) = match self.o.default_units {
            Some(u) => (
                u,
                Severity::Note,
                format!("no {codes} before the first move: {u:?} assumed (--units)"),
            ),
            None => (
                Units::Mm,
                Severity::Error,
                format!("no {codes} before the first move and no --units: mm assumed"),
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

    /// Reports the words that cannot be read, and the axes past Z. The U of a Mach4 dwell is a time.
    pub(crate) fn report_words(&mut self, b: &Block) {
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

    /// G54 to G59.3. G54 with a P is a different offset on Centroid (ncfacts `centroid-cnc12`,
    /// G54). On FANUC the facts do not say what it does, so it is kept apart there too: at worst
    /// an error asks for its position. A P that may belong to a dwell, a cycle, a call, a G51 or a G8 in the
    /// same block, or to a cycle kept from an earlier block that this one runs, is not taken, and is
    /// an error with a travel to check when it can be the number of an offset. G80 runs no cycle,
    /// so a P beside it is of G54.
    pub(crate) fn work_offset(&mut self, b: &Block, g: i64) {
        let with_p = g == 540 && matches!(self.d.control, Control::Centroid | Control::Fanuc);
        let cycle = |n: i64| matches!(n, 730..=790 | 810..=890);
        // G0 to G3 and G80 end the kept cycle, also when they come after G54 in the block.
        let ends = b.codes('G').any(|c| matches!(c.1, 0 | 10 | 20 | 30 | 800));
        let kept = !ends && self.st.motion.is_some_and(cycle) && self.runs_kept_cycle(b);
        // The P of a G51 is its factor, and the P of G8 sets AI contour control (#11).
        let scaled = b.has_code(('G', 510)) && runs(self.d.control, 510);
        let other = kept
            || scaled
            || b.codes('G').any(|c| matches!(c.1, 40 | 80) || cycle(c.1))
            || b.codes('M').any(|c| matches!(c.1, 970 | 980 | 1980));
        // G59 P on Mach3 and Mach4 (ncfacts `mach3` and `mach4`, G59).
        let extended = g == 541 || (g == 590 && self.mach()) || (with_p && !other);
        let whole = |p: f64| p >= 1.0 && p.fract() == 0.0;
        let mut ps = b.words.iter().filter(|w| w.letter == 'P');
        let shared = (with_p && other) || (g == 541 && scaled);
        if shared && self.reach.is_on() && ps.any(|w| w.value.is_some_and(whole)) {
            let text = "the P may be of the work offset or of the dwell, cycle, call, scaling (G51) or contour control (G8) in the same block, so the travel is not checked for sure: write the work offset in a block of its own";
            self.issue(b.line, Severity::Error, "travel-work-offset", text.into());
        }
        if extended {
            self.check_offset_number(b);
        }
        let p = match b.word('P').and_then(|w| w.value) {
            Some(p) if extended => format!(" P{p}"),
            _ => String::new(),
        };
        let name = format!("G{}{p}", fmt_code(g));
        self.reach.select(&name);
        self.out.work_offsets.insert(name);
    }

    /// The M codes that may move the tool or change the modes, and that are not run.
    pub(crate) fn report_not_run(&mut self, b: &Block, ms: &[i64]) {
        // M97, M98 and M99 are in `subprogram.rs`, but for a control with no rules; M198 calls a file.
        let no_rules = crate::calls::rules(self.d.control).is_none();
        if ms.contains(&1980) || no_rules && ms.iter().any(|m| matches!(m, 970 | 980 | 990)) {
            let text = "subprogram call or return (M97/M98/M99/M198) not simulated".into();
            self.issue(b.line, Severity::Error, "subprogram", text);
        }
        // M72 restores the units and modes that M70 saved (LinuxCNC p.985).
        if self.d.linuxcnc_codes() && ms.contains(&720) {
            self.issue(
                b.line,
                Severity::Error,
                "not-simulated",
                "M72 (restore modal state) not simulated: later moves may be wrong".into(),
            );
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
        self.settle_loose(b, false, zero_stays)?;
        let mut t = self.st.pos;
        let polar = self.polar_xy(b, scale)?;
        if let Some([x, y]) = polar {
            (t[0], t[1]) = (Some(x), Some(y));
            // Both are of the work offset in force, also when the block names only one of them.
            (0..2).for_each(|axis| self.reach.written(axis, self.st.tool));
        }
        for (i, l) in ['X', 'Y', 'Z'].into_iter().enumerate() {
            if polar.is_some() && i < 2 {
                continue;
            }
            let Some(v) = b.word(l).and_then(|w| w.value) else {
                continue;
            };
            t[i] = if self.st.absolute {
                self.reach.written(i, self.st.tool);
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

    /// The machine positions of a G53 block, for the travel check. The unit is asked for only when a
    /// number is checked and is not zero: a program can go to `G53 Z0` before its G20 or G21.
    pub(crate) fn see_g53(&mut self, b: &Block) {
        for (axis, l) in ['X', 'Y', 'Z'].into_iter().enumerate() {
            let Some(v) = b.word(l).and_then(|w| w.value) else {
                continue;
            };
            let needs_unit = v != 0.0 && self.reach.has_limits();
            let scale = if needs_unit { self.scale(b.line) } else { 1.0 };
            self.reach.see_machine(b.line, axis, v * scale);
        }
    }

    /// With a travel to check, an arc cannot start at a number of one work offset and take its end
    /// or its centre from another: the shape of the arc is not known from the two.
    pub(crate) fn check_arc_start(&self, b: &Block) -> Result<(), String> {
        for (axis, (l, centre)) in [('X', 'I'), ('Y', 'J'), ('Z', 'K')].into_iter().enumerate() {
            let named = (self.st.absolute && b.has(l)) || (self.st.arc_absolute && b.has(centre));
            let known = self.st.pos[axis].is_some();
            if named && known && self.reach.of_another(axis, self.st.tool) {
                return Err(format!(
                    "the arc starts at a {l} of another work offset, so its path is not known and its travel is not checked: move {l} in the new work offset before the arc"
                ));
            }
        }
        Ok(())
    }

    pub(crate) fn unknown_axes(&mut self, b: &Block) {
        for (i, l) in ['X', 'Y', 'Z'].into_iter().enumerate() {
            if b.has(l) {
                self.forget(i);
            }
        }
    }

    /// The position of the axis is not known from here on.
    pub(crate) fn forget(&mut self, axis: usize) {
        self.st.pos[axis] = None;
        self.reach.left(axis);
    }

    /// FANUC, Haas, Mazak and Okuma may read `Z-5` as 5 of the smallest unit (0.005 mm), not as 5 mm.
    /// The simulation takes whole units, so its path may not be the path of the machine: an error.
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
    /// `fanuc-0if-mc`, G04), Centroid (ncfacts `centroid-cnc12`, G04), Mazak (ncfacts
    /// `mazak-eia-iso`, G04, p.113) and Mach4 (ncfacts `mach4`, G04).
    pub(crate) fn x_is_dwell_time(&self, b: &Block) -> bool {
        b.codes('G').any(|c| c.1 == 40)
            && matches!(
                self.d.control,
                Control::Fanuc | Control::Centroid | Control::Mazak | Control::Mach4
            )
    }

    /// Whether a block, by its own words, runs the cycle kept from an earlier block (#63). X, Y or Z
    /// does, but not the X of a dwell, and not in a G28, G30 or G53 block: its axes go to a machine
    /// position (`home_or_machine`), and the interpreter does not run the cycle there. Nor in a
    /// Grbl or grblHAL block whose axes are an offset ([`Self::sets_offset`]). R does too:
    /// FANUC drills on it (B-64694EN-2/01 p.48), and on any control counting it can only report
    /// more. Not the R of FANUC G05.1 (a level, B-64694EN-2/01 p.208) or of PathPilot G64 (a path
    /// deviation, Tormach KB, G64/M59 Guide p.1). Nor the words of a transform code that the control
    /// runs (#11): the axes of a rotation, mirror or scaling, and the R of G68 (its angle). A cycle
    /// block that the Mazak check holds back counts too (#7): it has lost these words, and the
    /// machine may drill on it.
    pub(crate) fn runs_kept_cycle(&self, b: &Block) -> bool {
        let code = |n: i64| b.codes('G').any(|c| c.1 == n);
        let control = self.d.control;
        // On Okuma, G53 cancels the length offset (ncfacts `okuma-osp-p300`): its axes still move.
        let machine = code(280) || code(300) || (code(530) && control != Control::Okuma);
        let moves = if self.x_is_dwell_time(b) {
            b.has('Y') || b.has('Z')
        } else {
            has_axis(b)
                && !machine
                && !self.sets_offset(b)
                && !b.codes('G').any(|c| takes_axes(control, c.1))
        };
        let other_r = match control {
            Control::Fanuc => code(51) || code(680),
            Control::Haas => code(680),
            Control::Tormach => code(640),
            _ => false,
        };
        moves || (b.has('R') && !other_r) || self.seen.held_cycle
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

/// The first G or M word that is not a code to one decimal: `G1.01` and `M2.04`, which `Word::code`
/// rounds to G1 and M2, and a signed one (`G-0`).
pub(crate) fn inexact_code(b: &Block) -> Option<&Word> {
    b.words.iter().find(|w| {
        let past = |(_, digits): (&str, &str)| digits.chars().skip(1).any(|c| c != '0');
        matches!(w.letter, 'G' | 'M')
            && (w.raw.contains(['+', '-']) || w.raw.split_once('.').is_some_and(past))
    })
}

/// `G43.4` from 434, `G1` from 10.
pub(crate) fn fmt_code(n: i64) -> String {
    if n % 10 == 0 {
        format!("{}", n / 10)
    } else {
        format!("{}.{}", n / 10, n % 10)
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

/// The block has a comma outside a comment. The tokenizer skips it, so `,R5.` would read as a plain
/// R word.
pub(crate) fn has_comma(text: &str) -> bool {
    let mut comment = false;
    for c in text.chars() {
        match c {
            '(' => comment = true,
            ')' => comment = false,
            ';' if !comment => return false,
            ',' if !comment => return true,
            _ => {}
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::has_comma;

    #[test]
    fn a_comma_counts_only_outside_comments() {
        assert!(has_comma("G1 X10.,R5."));
        assert!(has_comma("(a) G1 X10. ,C2. (b)"));
        for text in ["G1 X10. (a, b)", "G1 X10. ; a, b", "G1 X10. R5.", "(a, b"] {
            assert!(!has_comma(text), "{text}");
        }
    }
}
