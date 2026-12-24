//! The Mach3 and Mach4 mill dialects (#4): their facts, and an error for each thing that a setting
//! of the control decides and the program does not say, or that no fact covers.
//! Provenance: ncfacts claims (data/ncfacts/mach3.jsonl and mach4.jsonl, page-checked), in our own
//! words.

use std::borrow::Cow;

use crate::catalog::{t, tr};
use nc_lint::token::Block;

use crate::dialect::{Control, Dialect, LCNC_RADIUS};
use crate::interp::{Interp, fmt_code};
use crate::issue::{Severity, Units};
use crate::words::has_centre;

const MACH3_DOC: &str = "Using Mach3Mill (ArtSoft, Release 1.84)";
const MACH4_DOC: &str =
    "Mach4 CNC Controller Mill Programming Guide (Newfangled Solutions, Version 1.1)";
const RADIUS_CHOICE: &str = "mach.no_fact_gives_number";

/// Codes whose axis words are an offset, a scale or a centre, not a move, times ten: G10, G51, G52,
/// G68 and G92. The interpreter reports each of them.
pub(crate) const NO_MOVE: &[i64] = &[100, 510, 520, 680, 920];
/// Codes that move the tool in a way that gcode-sim does not run, for their own block only: G28.1,
/// the probe moves G31 to G31.3, G32, G65 and G66.
pub(crate) const OTHER_MOVE: &[i64] = &[281, 310, 311, 312, 313, 320, 650, 660];
/// The circular pockets G12 and G13, which end where they start (Mach3 p.123). They are motion
/// codes on Mach4 (p.11), so a later block with no code is not run as the motion before them.
const POCKETS: &[i64] = &[120, 130];

/// What the program has said about the settings that gcode-sim cannot know.
#[derive(Debug, Clone, Default)]
pub(crate) struct Said {
    arc_mode: bool,
    return_level: bool,
    /// A T in a block without M6, on Mach4: from there on, the T beside an M6 can be the next tool
    /// (p.83), and then the M6 loads the tool selected before it, also when that is the loaded one.
    tool_alone: bool,
    /// The Q in force for G73 or G83, in the program's unit: only its sign is used.
    peck: Option<f64>,
    /// G93 is in force.
    pub(crate) inverse_time: bool,
    /// The motion code in the last block with a G80 (`block_codes.rs`).
    pub(crate) ended: Option<i64>,
}

/// Mach3Mill.
pub(crate) fn mach3() -> Dialect {
    Dialect {
        control: Control::Mach3,
        name: "mach3",
        facts_id: "mach3",
        arc_centre_modes: true,
        g98_higher_of_initial_and_r: true,
        arc_radius_rule: Some(LCNC_RADIUS),
        whole_number_is_smallest_unit: false,
        sources: vec![
            tr!("mach.p_134_follow_g90_1_absolute", mach3_doc = MACH3_DOC),
            tr!("mach.p_121_full_circle_needs", mach3_doc = MACH3_DOC),
            tr!("mach.p_128_g70_inch_g71", mach3_doc = MACH3_DOC),
            tr!("mach.p_129_p_134_g73_g81", mach3_doc = MACH3_DOC),
            tr!("mach.p_136_g98_returns_higher", mach3_doc = MACH3_DOC),
            tr!("mach.p_116_starts_comment_does", mach3_doc = MACH3_DOC),
            format!("{MACH3_DOC}: {}", t(RADIUS_CHOICE)),
        ],
    }
}

/// Mach4 Mill.
pub(crate) fn mach4() -> Dialect {
    Dialect {
        control: Control::Mach4,
        name: "mach4",
        facts_id: "mach4",
        arc_centre_modes: true,
        g98_higher_of_initial_and_r: false,
        arc_radius_rule: Some(LCNC_RADIUS),
        whole_number_is_smallest_unit: false,
        sources: vec![
            tr!("mach.p_52_follow_g90_1_absolute", mach4_doc = MACH4_DOC),
            tr!("mach.p_15_arc_both_end", mach4_doc = MACH4_DOC),
            tr!("mach.p_17_g4_time_g4", mach4_doc = MACH4_DOC),
            tr!("mach.p_55_g98_returns_initial", mach4_doc = MACH4_DOC),
            tr!("mach.p_59_p_75_canned_cycles", mach4_doc = MACH4_DOC),
            tr!("mach.p_83_setting_decides_if", mach4_doc = MACH4_DOC),
            format!("{MACH4_DOC}: {}", t(RADIUS_CHOICE)),
        ],
    }
}

/// Where a `//` outside round brackets and `;` comments starts.
fn slashes(line: &str) -> Option<usize> {
    let mut bracket = false;
    for (i, c) in line.char_indices() {
        match c {
            '(' => bracket = true,
            ')' => bracket = false,
            ';' if !bracket => return None,
            '/' if !bracket && line[i..].starts_with("//") => return Some(i),
            _ => {}
        }
    }
    None
}

/// A line as the tokenizer reads it: on Mach3 a comment after `//`, or on a line that starts with %
/// (p.116), becomes one after `;`, so the readers of tool comments see it too.
pub(crate) fn plain_comments<'a>(d: &Dialect, line: &'a str) -> Cow<'a, str> {
    if d.control != Control::Mach3 {
        return line.into();
    }
    let text = line.trim();
    if let Some(rest) = text.strip_prefix('%').filter(|r| !r.is_empty()) {
        return format!(";{rest}").into();
    }
    match slashes(line) {
        Some(i) => format!("{};{}", &line[..i], &line[i + 2..]).into(),
        None => line.into(),
    }
}

/// The end point words and the centre words of an arc in the plane.
fn plane_words(plane: u8) -> ([char; 2], [char; 2]) {
    match plane {
        17 => (['X', 'Y'], ['I', 'J']),
        18 => (['X', 'Z'], ['I', 'K']),
        _ => (['Y', 'Z'], ['J', 'K']),
    }
}

impl Interp<'_> {
    pub(crate) fn mach(&self) -> bool {
        matches!(self.d.control, Control::Mach3 | Control::Mach4)
    }

    /// The block is a dwell of Mach4: its P, X or U is the time (p.17).
    pub(crate) fn mach4_dwell(&self, b: &Block) -> bool {
        self.d.control == Control::Mach4 && b.has_code(('G', 40))
    }

    /// The unit that the block sets: G20 and G21, and on Mach3 also G70 and G71 (p.128).
    pub(crate) fn block_unit(&self, b: &Block) -> Option<Units> {
        let mach3 = self.d.control == Control::Mach3;
        let unit = |(_, g)| match g {
            200 => Some(Units::Inch),
            210 => Some(Units::Mm),
            700 if mach3 => Some(Units::Inch),
            710 if mach3 => Some(Units::Mm),
            _ => None,
        };
        b.codes('G').filter_map(unit).last()
    }

    /// The checks of a Mach block before it runs, with the tool selected by the blocks before it.
    pub(crate) fn mach_checks(&mut self, b: &Block) {
        if !self.mach() {
            return;
        }
        let name = self.d.name;
        for (_, g) in b.codes('G') {
            match g {
                901 | 911 => self.st.said.arc_mode = true,
                980 | 990 => self.st.said.return_level = true,
                // Z and R are kept for the blocks of one cycle (Mach3 p.129); no fact keeps them
                // for another one.
                730 | 740 | 760 | 810..=890 if self.st.motion != Some(g) => {
                    self.st.cycle.z = None;
                    self.st.cycle.r = None;
                }
                540..=599 => self.mach_work_offset(b, g),
                930 => self.st.said.inverse_time = true,
                940 | 950 => self.st.said.inverse_time = false,
                _ => {}
            }
        }
        if b.has_code(('M', 470)) {
            let text = t("mach.m47_run_program_again");
            self.issue(b.line, Severity::Error, "subprogram", text.into());
        }
        self.note_peck(b);
        let mach4 = self.d.control == Control::Mach4;
        // Mach3 p.122, Mach4 p.17.
        let time = b.has('P') || (mach4 && (b.has('X') || b.has('U')));
        if b.has_code(('G', 40)) && !time {
            let words = if mach4 { t("mach.p_x_or_u") } else { "P" };
            let text = tr!("mach.g4_without_time_needs", name = name, words = words);
            self.issue(b.line, Severity::Error, "word-format", text);
        }
        if !mach4 {
            return;
        }
        if slashes(&b.text).is_some() {
            let text = t("mach.block_no_fact_says");
            self.issue(b.line, Severity::Error, "word-format", text.into());
        }
        let before = self.st.tool_sel.filter(|_| self.st.said.tool_alone);
        let beside = b.word('T').and_then(|w| w.value).map(|t| t as u32);
        if !b.has_code(('M', 60)) {
            self.st.said.tool_alone |= beside.is_some();
        } else if let (Some(before), Some(t)) = (before, beside)
            && before != t
        {
            let text = tr!(
                "mach.selected_beside_m6_setting",
                before = before,
                tool = t,
                name = name
            );
            self.issue(b.line, Severity::Error, "tool-change", text);
        }
    }

    /// Keeps the Q of G73 and G83: that of the block with the code (none: no Q), then each later one
    /// while the cycle is in force. The Q of M66 is a time (Mach4 p.85).
    fn note_peck(&mut self, b: &Block) {
        let code = b.has_code(('G', 730)) || b.has_code(('G', 830));
        let kept = matches!(self.st.motion, Some(730 | 830)) && b.has('Q');
        if code || (kept && !b.has_code(('M', 660))) {
            self.st.said.peck = b.word('Q').and_then(|w| w.value);
        }
    }

    /// On Mach, true for a block whose axis words are not run as a move of the motion in force.
    /// The interpreter has reported its code.
    pub(crate) fn mach_no_move(&mut self, b: &Block, gs: &[i64]) -> bool {
        if !self.mach() {
            return false;
        }
        if gs.iter().any(|g| NO_MOVE.contains(g)) {
            return true;
        }
        if let Some(&g) = gs.iter().find(|g| POCKETS.contains(g)) {
            self.st.motion = Some(g);
            return true;
        }
        let other = gs.iter().any(|g| OTHER_MOVE.contains(g));
        if other {
            self.unknown_axes(b);
        }
        other
    }

    /// Refuses an arc that Mach refuses, or that can be read in two ways.
    pub(crate) fn mach_arc(&mut self, b: &Block) -> Result<(), String> {
        if !self.mach() {
            return Ok(());
        }
        let (ends, centres) = plane_words(self.st.plane);
        let name = self.d.name;
        if self.d.control == Control::Mach4 && !ends.iter().all(|l| b.has(*l)) {
            return Err(tr!(
                "mach.arc_without_both_needs",
                first = ends[0],
                second = ends[1],
                name = name
            ));
        }
        if !has_centre(b) {
            return Ok(());
        }
        if b.has('R') {
            return Err(tr!("mach.arc_takes_other", name = name));
        }
        if !self.st.said.arc_mode {
            let text = tr!("mach.arc_before_g90_1_g91_1", name = name);
            self.once(b.line, Severity::Error, "arc-centre-mode", text);
        }
        if self.st.arc_absolute && !centres.iter().all(|l| b.has(*l)) {
            return Err(tr!(
                "mach.g90_1_arc_without_both",
                first = centres[0],
                second = centres[1],
                name = name
            ));
        }
        Ok(())
    }

    /// True: the canned cycle `m` is not run on Mach, with the reason reported. A cycle before any
    /// G98 or G99 is run as G98, with a warning.
    pub(crate) fn mach_refuses_cycle(&mut self, b: &Block, m: i64) -> bool {
        if !self.mach() {
            return false;
        }
        let name = self.d.name;
        let cycle = format!("G{}", fmt_code(m));
        // Q is positive (Mach3 p.129 and p.131, Mach4 p.57), and Mach3 needs it.
        let no_peck = matches!(m, 730 | 830)
            && match self.st.said.peck {
                Some(q) => q <= 0.0,
                None => self.d.control == Control::Mach3,
            };
        let refused = if !self.st.absolute {
            Some(tr!("mach.g91_not_simulated_no", cycle = cycle, name = name))
        } else if b.has_code(('M', 660)) && (b.has('L') || b.has('Q')) {
            Some(tr!("mach.m66_block_they_can", cycle = cycle))
        } else if b
            .word('L')
            .and_then(|w| w.value)
            .is_some_and(|l| l < 0.0 || l.fract() != 0.0)
        {
            Some(tr!("mach.not_whole_number_from", cycle = cycle))
        } else if no_peck {
            let text = t("mach.without_positive_peck_depth");
            Some(format!("{cycle} {text} {name}"))
        } else if self.st.said.inverse_time && self.d.control == Control::Mach3 {
            Some(tr!("mach.g93_runs_no_canned", cycle = cycle, name = name))
        } else {
            None
        };
        if let Some(text) = refused {
            self.issue(b.line, Severity::Error, "cycle", text);
            self.unknown_axes(b);
            return true;
        }
        if !self.st.said.return_level {
            let text = tr!("mach.cycle_before_g98_g99", name = name);
            self.once(b.line, Severity::Warning, "cycle", text);
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mach3_comments_become_semicolon_comments() {
        let (m3, m4) = (mach3(), mach4());
        for (line, want) in [
            ("G0 X1 // Z-5", "G0 X1 ; Z-5"),
            ("//G1 X5", ";G1 X5"),
            ("% G1 X5", "; G1 X5"),
            ("%", "%"),
            ("/G1 X5", "/G1 X5"),
            ("G1 (a//b) X5", "G1 (a//b) X5"),
            ("G1 ; a//b", "G1 ; a//b"),
        ] {
            assert_eq!(plain_comments(&m3, line), want);
            assert_eq!(plain_comments(&m4, line), line);
        }
    }
}
