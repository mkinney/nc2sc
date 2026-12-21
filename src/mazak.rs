//! The Mazak EIA/ISO control (#7): its dialect, and the rules that a block must pass before the
//! shared reader runs it. The code list is closed: a G or M code that is not in it is an error.
//! MAZATROL conversational programs are not read. Provenance: ncfacts claims (page-checked) from
//! the Mazak programming manuals H740PB0041E and H735PB0013E, in our own words.

use nc_lint::token::{Block, Word};

use crate::comments::quote;
use crate::dialect::{Control, Dialect, LCNC_RADIUS};
use crate::interp::{Interp, fmt_code};
use crate::issue::Severity;
use crate::words::{has_axis, has_centre, has_comma};

const MATRIX: &str = "Mazak Programming Manual for MAZATROL MATRIX, EIA/ISO Program, H740PB0041E";
const FUSION: &str = "Mazak MAZATROL FUSION 640M Programming Manual EIA/ISO, H735PB0013E";

/// The facts of the M codes 3 to 9 and 19, which the main facts file does not name.
pub(crate) const FACTS_640M: &str = "mazak-eia-iso-640m";

/// The G codes that go on to the shared reader, times ten. Some are errors there: G41 and G42, and
/// the tapping codes G63, G84.2 and G84.3.
const READ_G: &[i64] = &[
    0, 10, 20, 30, 40, 170, 180, 190, 200, 210, 280, 300, 400, 410, 420, 430, 490, 500, 501, 530,
    540, 541, 550, 560, 570, 580, 590, 610, 611, 630, 640, 690, 730, 740, 760, 800, 810, 820, 830,
    840, 842, 843, 850, 860, 880, 890, 900, 910, 930, 940, 950, 980, 990,
];

/// The M codes that go on to the shared reader, times ten. M98 and M99 are errors there.
const READ_M: &[i64] = &[0, 10, 20, 30, 40, 50, 60, 70, 80, 90, 190, 300, 980, 990];

/// Refused G codes that the facts put outside groups 01 and 09, so the motion in force stays. After
/// every other refused code the motion is not known.
const KEEPS_MOTION: &[i64] = &[
    50, 51, 70, 100, 110, 220, 230, 270, 290, 310, 350, 360, 370, 440, 450, 460, 470, 480, 510,
    511, 520, 542, 600, 620, 650, 670, 680, 920,
];

/// The motion after a refused motion code: the reader runs no block in it, and the axes that a
/// block names are then not known.
const NOT_RUN: i64 = -10;

/// The highest number of an additional work offset, G54.1 P300 (p.316).
const MAX_OFFSET: f64 = 300.0;

/// The modes that a parameter sets at power-on, and that the program has set since.
#[derive(Debug, Clone, Default)]
pub(crate) struct Seen {
    distance: bool,
    plane: bool,
}

pub(crate) fn dialect() -> Dialect {
    Dialect {
        control: Control::Mazak,
        name: "mazak",
        facts_id: "mazak-eia-iso",
        arc_centre_modes: false,
        g98_higher_of_initial_and_r: false,
        arc_radius_rule: Some(LCNC_RADIUS),
        whole_number_is_smallest_unit: true,
        sources: vec![
            format!("{MATRIX} p.48: I, J and K are always incremental from the arc start"),
            format!(
                "{MATRIX} p.52: R is used when a block has R and I/J/K; a negative R is an arc over 180 degrees; R cannot make a full circle"
            ),
            format!(
                "{MATRIX} p.51: parameter F19 sets how far the start and end radii may differ; no fact gives a number, so gcode-sim takes the limits of LinuxCNC (0.5 mm, or 0.005 mm and 0.1 % of the radius)"
            ),
            format!(
                "{MATRIX} p.40: parameter F91 bit 5 sets if a number without a decimal point is in the smallest unit or in whole units"
            ),
            format!(
                "{MATRIX} p.32, p.38: parameters set the plane and G90 or G91 at power-on; each axis word follows the G90 or G91 before it in the block"
            ),
            format!(
                "{MATRIX} p.202: in a cycle, L is the number of repeats and L0 only stores the data; in G91, R is from the initial point and Z from R"
            ),
            format!(
                "{MATRIX} p.204: G98 (the power-on state) returns to the initial point, G99 to R"
            ),
            format!("{MATRIX} p.316: G54.1 P1 to P300 are more work offsets; no P, or P0, is P1"),
            format!("{MATRIX} p.303: G53 in G91 is an incremental move"),
            format!("{MATRIX} p.113: X in a G4 block is the dwell time"),
            format!(
                "{MATRIX} p.121: a 4-digit T is a tool and an offset, an 8-digit T a tool or a group"
            ),
            format!("{FUSION} p.103: a 3-digit T is a tool number"),
            format!("{FUSION} p.33: M3, M4, M5, M6 and M19"),
        ],
    }
}

fn is_cycle(g: i64) -> bool {
    matches!(g, 730 | 740 | 760 | 810..=890)
}

fn is_motion(g: i64) -> bool {
    is_cycle(g) || matches!(g, 0 | 10 | 20 | 30)
}

fn value(b: &Block, letter: char) -> Option<f64> {
    b.word(letter).and_then(|w| w.value)
}

impl Interp<'_> {
    /// The block as the shared reader may run it: what this control does not allow, or what no fact
    /// covers, is reported and taken out.
    pub(crate) fn mazak_block(&mut self, b: &Block) -> Block {
        let mut out = b.clone();
        if b.is_percent {
            return out;
        }
        // `,R` rounds a corner (p.299) and `,C` cuts a chamfer (p.297).
        if has_comma(&b.text) {
            self.mazak_error(
                b.line,
                "not-simulated",
                "a comma word (corner rounding ,R or chamfer ,C) is not simulated: the corner has another shape",
            );
        }
        self.mazak_codes(&mut out);
        self.mazak_tool(&mut out);
        self.mazak_offset(&mut out);
        self.mazak_moves(&mut out);
        if out.words.is_empty() {
            // The shared reader skips a block with no words, and with it a line of bare numbers.
            for (what, raw) in &b.format_issues {
                let text = format!("{what:?} in `{}`: not simulated", quote(raw));
                self.mazak_error(b.line, "word-format", &text);
            }
        }
        out
    }

    fn mazak_error(&mut self, line: usize, rule: &'static str, text: &str) {
        self.issue(line, Severity::Error, rule, text.to_string());
    }

    /// Takes the move out of the block: the axes that it names are not known afterwards.
    fn drop_move(&mut self, b: &mut Block) {
        self.unknown_axes(b);
        b.words
            .retain(|w| !matches!(w.letter, 'X' | 'Y' | 'Z' | 'I' | 'J' | 'K' | 'R'));
    }

    /// The closed lists of G and M codes.
    fn mazak_codes(&mut self, b: &mut Block) {
        let refused = |l: char, read: &[i64]| -> Vec<i64> {
            let codes = b.codes(l).map(|c| c.1);
            codes.filter(|n| !read.contains(n)).collect()
        };
        let (gs, ms) = (refused('G', READ_G), refused('M', READ_M));
        for &m in &ms {
            let text = format!(
                "M{} is not read for this control: it may move the tool",
                fmt_code(m)
            );
            self.once(b.line, Severity::Error, "code-not-interpreted", text);
        }
        for &g in &gs {
            let text = format!(
                "G{} is not read for this control: its block is not run, and later moves may be wrong",
                fmt_code(g)
            );
            self.once(b.line, Severity::Error, "code-not-interpreted", text);
        }
        let lost = gs.iter().any(|g| !KEEPS_MOTION.contains(g));
        if lost {
            self.st.motion = Some(NOT_RUN);
        }
        if !gs.is_empty() {
            self.drop_move(b);
        }
        b.words.retain(|w| match w.code() {
            Some(('G', g)) => !(gs.contains(&g) || lost && is_motion(g)),
            Some(('M', m)) => !ms.contains(&m),
            _ => true,
        });
    }

    /// One T word of one to three digits is a tool number (640M p.103). More digits hold an offset
    /// or a group (p.121), and which one depends on the machine.
    fn mazak_tool(&mut self, b: &mut Block) {
        let ts: Vec<&str> = (b.words.iter())
            .filter(|w| w.letter == 'T')
            .map(|w| w.raw.as_str())
            .collect();
        let text = match ts[..] {
            [] => return,
            [t] => {
                let digits = &t[1..];
                if (1..=3).contains(&digits.len()) && digits.bytes().all(|c| c.is_ascii_digit()) {
                    return;
                }
                format!(
                    "`{}` is not a tool number of 1 to 3 digits: with more digits it may be a tool and an offset, or a group; the tool is not known",
                    quote(t)
                )
            }
            _ => "more than one T word in a block: the tool is not known".to_string(),
        };
        self.mazak_error(b.line, "tool-word", &text);
        self.st.tool_sel = None;
        b.words.retain(|w| w.letter != 'T');
    }

    /// G54.1 P1 to P300; no P, or P0, is P1 (p.316). The report names the offset that is used.
    fn mazak_offset(&mut self, b: &mut Block) {
        if !b.has_code(('G', 541)) {
            return;
        }
        let p = match b.word('P') {
            None => Some(0.0),
            Some(w) => w.value,
        };
        let good = p.filter(|p| p.fract() == 0.0 && (0.0..=MAX_OFFSET).contains(p));
        b.words.retain(|w| w.letter != 'P');
        let Some(p) = good else {
            self.mazak_error(
                b.line,
                "work-offset",
                "G54.1 needs a whole P from 0 to 300: the work offset is not known",
            );
            return;
        };
        let p = p.max(1.0);
        b.words.push(Word {
            letter: 'P',
            value: Some(p),
            has_decimal: false,
            raw: format!("P{p}"),
            param: None,
        });
    }

    /// The rules of the axis words: which mode they are in, and what the block does with them.
    fn mazak_moves(&mut self, b: &mut Block) {
        let line = b.line;
        self.mazak_distance(b);
        let gs: Vec<i64> = b.codes('G').map(|c| c.1).collect();
        let has = |g: i64| gs.contains(&g);
        if gs.iter().any(|g| matches!(g, 170 | 180 | 190)) {
            self.seen.plane = true;
        }
        if has(490) {
            let text = "G49 moves Z down by the tool length when the control uses MAZATROL tool data (p.128): check the Z level there";
            self.once(line, Severity::Warning, "length-cancel", text.into());
        }
        if has(40) {
            return; // the X of a dwell is a time
        }
        let mut motions: Vec<i64> = gs.iter().copied().filter(|&g| is_motion(g)).collect();
        motions.dedup();
        let one_shot = has(530) || has(280) || has(300);
        if motions.len() > 1 || (has(501) && has_axis(b) && (one_shot || !motions.is_empty())) {
            self.mazak_error(
                line,
                "motion-codes",
                "two codes in the block use its axis words: the block is not run",
            );
            self.drop_move(b);
            return;
        }
        if has(501) {
            // The axis words only say which mirror is cancelled (p.238): not a move.
            b.words.retain(|w| !matches!(w.letter, 'X' | 'Y' | 'Z'));
            return;
        }
        if one_shot {
            let g91 = gs.iter().rfind(|g| matches!(g, 900 | 910));
            let incremental = g91.map_or(!self.st.absolute, |&g| g == 910);
            if has(530) && incremental {
                let text = "G53 in G91 is an incremental move on this control: write G90 G53";
                self.mazak_error(line, "machine-move", text);
            }
            if !has(530) && !has_axis(b) {
                let text = "G28 or G30 with no axis word: no fact says what moves";
                self.mazak_error(line, "machine-move", text);
            }
            return;
        }
        let motion = gs.iter().fold(self.st.motion, |m, &g| match g {
            800 => None,
            g if is_motion(g) => Some(g),
            _ => m,
        });
        let cycle = motion.is_some_and(is_cycle);
        let arc = matches!(motion, Some(20 | 30));
        let in_plane = (cycle && has_axis(b)) || (arc && (has_axis(b) || has_centre(b)));
        if in_plane && !self.seen.plane {
            self.seen.plane = true;
            let text =
                "an arc or a cycle before G17, G18 or G19: a parameter sets the plane, G17 assumed";
            self.mazak_error(line, "plane-unset", text);
        }
        if cycle {
            self.mazak_cycle(b);
        }
    }

    /// Each axis word follows the G90 or G91 before it (p.38), or the power-on state; the reader has
    /// one mode for a block. The X of a dwell and the axes of a mirror cancel are no positions.
    fn mazak_distance(&mut self, b: &mut Block) {
        let no_position = b.has_code(('G', 40)) || b.has_code(('G', 501));
        let mut mode = self.st.absolute;
        let mut modes: Vec<bool> = Vec::new();
        let mut unset = false;
        for w in &b.words {
            match w.code() {
                Some(('G', g @ (900 | 910))) => {
                    mode = g == 900;
                    self.seen.distance = true;
                }
                Some(('X' | 'Y' | 'Z', _)) if !no_position => {
                    unset |= !self.seen.distance;
                    modes.push(mode);
                }
                _ => {}
            }
        }
        if unset {
            self.seen.distance = true;
            let text =
                "axis words before G90 or G91: a parameter sets which one is in force, G90 assumed";
            self.mazak_error(b.line, "distance-unset", text);
        }
        if modes.iter().any(|&m| m != mode) {
            self.mazak_error(
                b.line,
                "distance-mixed",
                "axis words in G90 and in G91 in one block: the block is not run",
            );
            self.drop_move(b);
        }
    }

    /// A block in a canned cycle. What the facts leave open is an error, and drills no hole.
    fn mazak_cycle(&mut self, b: &mut Block) {
        let position = b.has('X') || b.has('Y');
        let data = b.has('Z') || b.has('R');
        let repeats = value(b, 'L');
        let stop = b.has_code(('M', 0)) || b.has_code(('M', 10));
        let why = if b.has('D') || b.has('K') {
            "D or K in a cycle (more levels of the tool, p.202-203) is not simulated"
        } else if stop && (position || data) {
            "M0 or M1 in a cycle block holds back the hole (p.203): not simulated"
        } else if repeats.is_some_and(|l| l < 0.0 || l.fract() != 0.0) {
            "the repeat count L is not a whole number"
        } else if repeats == Some(0.0) {
            if position {
                "L0 with X or Y: no fact says if the tool moves there"
            } else {
                "" // stores Z and R, and drills nothing (p.202)
            }
        } else if data && !position {
            "Z or R with no X or Y in a cycle: the manual says both that it drills (p.203) and that it only stores the data (p.204); add X and Y, or L0"
        } else {
            return;
        };
        if !why.is_empty() {
            self.mazak_error(b.line, "cycle", why);
        }
        if !data && !position {
            return;
        }
        self.check_whole_numbers(b);
        let scale = self.scale(b.line);
        let z = self.st.pos[2];
        let cycle = &mut self.st.cycle;
        cycle.z = value(b, 'Z').map(|v| v * scale).or(cycle.z);
        cycle.r = value(b, 'R').map(|v| v * scale).or(cycle.r);
        cycle.initial.get_or_insert(z);
        for (i, l) in ['X', 'Y'].into_iter().enumerate() {
            if b.has(l) {
                self.st.pos[i] = None;
            }
        }
        b.words
            .retain(|w| !matches!(w.letter, 'X' | 'Y' | 'Z' | 'R'));
    }
}

#[cfg(test)]
mod tests {
    use super::{KEEPS_MOTION, READ_G, is_motion};

    #[test]
    fn a_refused_code_that_keeps_the_motion_is_not_read_and_is_no_motion() {
        for g in KEEPS_MOTION {
            assert!(!READ_G.contains(g) && !is_motion(*g), "{g}");
        }
    }
}
