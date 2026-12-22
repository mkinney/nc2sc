//! The Okuma OSP reader for machining centers (#8). It is closed: it runs only the words and codes
//! listed here, each with a fact, and refuses every other block with an error. On OSP, G15 selects
//! the work offset and G56 is the tool length offset of Z, so no FANUC meaning is taken over.
//! Provenance: ncfacts `okuma-osp-p300` and `okuma-osp-p200m` (page-checked claims, in our own
//! words; the pages are in [`sources`]) and our own code.

use nc_lint::token::Block;

use crate::comments::quote;
use crate::dialect::tapping_codes;
use crate::interp::{CycleState, Interp, fmt_code};
use crate::issue::{Severity, Units};
use crate::words::{blocks, has_axis, has_centre, inexact_code};

/// The G codes that are run, by modal group (tenths, as `Code`); two of one group in a block are
/// refused.
const G_GROUPS: &[&[i64]] = &[
    &[0, 10, 20, 30],
    &[150, 160],
    &[170, 180, 190],
    &[200, 210],
    &[400, 410, 420],
    &[530, 560],
    &[900, 910],
    &[940, 950],
    &[610, 640],
    &[40],
    &[300],
    &[430],
    &[500],
    &[800],
];

/// The M codes that are run: spindle, tool change, end; then stops, coolant, air and gears, which
/// move nothing.
const M_SPINDLE: &[i64] = &[30, 40, 50, 190];
const M_OTHER: &[i64] = &[
    0, 10, 20, 300, 60, 70, 80, 90, 120, 400, 410, 420, 430, 500, 510, 590,
];

const PROGRAMMING: &str =
    "Okuma OSP-P200M/P200MA/P20M Programming Manual, 5228-E-R9 (ME33-018-R10)";
const POCKETBOOK: &str = "Okuma OSP-P300M/P300S Operator's Pocketbook, ME30-004-R1";
const ALARMS: &str = "Okuma OSP-P300S/P300L Alarm & Error List, 5921-E (LE37-006-R1)";

/// Where the rules of this reader come from, for the report.
pub(crate) fn sources() -> Vec<String> {
    [
        (PROGRAMMING, "p.50-51: I, J and K are always incremental from the arc start, 0 when left out, and never with R; with no end point, I/J/K cut a full circle"),
        (PROGRAMMING, "p.51: an arc is an alarm when its start and end radii differ by the parameter's value or more"),
        (ALARMS, "p.317: that value is 0.020 mm as standard (a parameter: the machine's own may differ)"),
        (POCKETBOOK, "p.76: the tolerance of an R arc is 0 as standard (a parameter)"),
        (PROGRAMMING, "p.52: a helix is less than one turn"),
        (PROGRAMMING, "p.56: G15 Hn selects work offset n for the blocks after it, G16 Hn for its own block; H0 is the machine coordinate system; the move after G15 is absolute"),
        (POCKETBOOK, "p.16, p.32: G56 Hn is the tool length offset of Z, and G53 cancels it"),
        (PROGRAMMING, "p.68: length offset H0 is zero, and an NC reset selects it"),
        (POCKETBOOK, "p.31: G20 and G21 only confirm the unit that the control is set to"),
        (PROGRAMMING, "p.36: a parameter selects G90 or G91 at power-on"),
        (POCKETBOOK, "p.44: M3 and M4 start with the axis move; M5, M6 and M19 come after it"),
        (PROGRAMMING, "p.29: a number without a decimal point is in whole units, or in the smallest unit by a parameter"),
    ]
    .map(|(doc, what)| format!("{doc} {what}"))
    .to_vec()
}

/// What the reader keeps besides the shared state.
#[derive(Default)]
pub(crate) struct Modes {
    /// A block with words was read, so an O name after it starts another program.
    started: bool,
    pub distance_set: bool,
    pub plane_set: bool,
    pub offset_set: bool,
    /// G15 H0: positions are machine coordinates.
    pub machine: bool,
    /// G15 was given and no axis has moved since.
    pub after_offset: bool,
    /// G56 with an H above 0 is in force, given after the last tool change.
    pub length: bool,
}

/// The rule and the text of an error that stops a block.
pub(crate) type Refusal = (&'static str, String);

pub(crate) fn refusal<T>(rule: &'static str, text: impl Into<String>) -> Result<T, Refusal> {
    Err((rule, text.into()))
}

/// The line without its `( )` comments; `None` when a comment is not closed.
fn without_comments(line: &str) -> Option<String> {
    let mut out = String::new();
    let mut rest = line;
    while let Some((before, after)) = rest.split_once('(') {
        out.push_str(before);
        out.push(' ');
        rest = after.split_once(')')?.1;
    }
    out.push_str(rest);
    Some(out)
}

/// `O` and 1 to 4 letters or digits, alone in its block.
fn is_program_name(line: &str) -> bool {
    line.strip_prefix(['O', 'o']).is_some_and(|name| {
        (1..=4).contains(&name.len()) && name.bytes().all(|b| b.is_ascii_alphanumeric())
    })
}

/// A whole number from `min` to `max`.
pub(crate) fn whole(b: &Block, letter: char, min: u32, max: u32) -> Option<u32> {
    let v = b.word(letter)?.value?;
    (v.fract() == 0.0 && v >= f64::from(min) && v <= f64::from(max)).then_some(v as u32)
}

/// The text of the block has a form that is read: plain words, each letter once.
fn check_form(b: &Block, bare: &str) -> Result<(), Refusal> {
    let line = quote(&b.text);
    if b.is_macro {
        return refusal(
            "macro",
            format!(
                "not simulated: a subprogram call, a jump, a variable or a word that is not read: `{line}`"
            ),
        );
    }
    if !b.format_issues.is_empty() || bare.contains([';', ',']) || bare.matches('/').count() > 1 {
        return refusal("word-format", format!("not a plain block: `{line}`"));
    }
    for (i, w) in b.words.iter().enumerate() {
        let again = b.words[..i].iter().any(|o| o.letter == w.letter);
        if again && !matches!(w.letter, 'G' | 'M') {
            let text = format!("{} is given twice in `{line}`", w.letter);
            return refusal("word-format", text);
        }
    }
    Ok(())
}

/// Every word of the block has a meaning here, given its codes.
fn check_words(b: &Block, gs: &[i64], arc: bool) -> Result<(), Refusal> {
    let any = |codes: &[i64]| gs.iter().any(|g| codes.contains(g));
    for w in &b.words {
        let read = match w.letter {
            'N' | 'G' | 'M' | 'X' | 'Y' | 'Z' | 'F' | 'S' | 'T' => true,
            'I' | 'J' | 'K' | 'R' => arc,
            'H' => any(&[150, 160]) != any(&[560]),
            'P' => any(&[40, 300]),
            'D' => any(&[410, 420]),
            _ => false,
        };
        if !read {
            let rule = match w.letter {
                'A' | 'B' | 'C' | 'U' | 'V' | 'W' => "axis-not-simulated",
                _ => "word-not-read",
            };
            let text = format!(
                "`{}` has no meaning that gcode-sim reads in `{}`: it may change the move",
                quote(&w.raw),
                quote(&b.text)
            );
            return refusal(rule, text);
        }
    }
    if any(&[150, 160]) && whole(b, 'H', 0, 200).is_none() {
        return refusal("work-offset", "G15 and G16 need H, a whole number 0 to 200");
    }
    if any(&[560]) && whole(b, 'H', 0, 300).is_none() {
        return refusal("tool-length", "G56 needs H, a whole number 0 to 300");
    }
    if any(&[300]) && (whole(b, 'P', 1, 32).is_none() || has_axis(b)) {
        return refusal("home", "G30 needs P1 to P32 and no axis word");
    }
    if any(&[40]) && has_axis(b) {
        return refusal("dwell", "an axis word in a dwell block (G4)");
    }
    if b.has('T') && whole(b, 'T', 1, 9999).is_none() {
        return refusal("tool-number", "T needs a whole number 1 to 9999");
    }
    Ok(())
}

/// Two codes of one group in a block.
fn check_groups(b: &Block, gs: &[i64], ms: &[i64]) -> Result<(), Refusal> {
    let many = |all: &[i64], group: &[i64]| all.iter().filter(|c| group.contains(c)).count() > 1;
    if G_GROUPS.iter().any(|g| many(gs, g)) || many(ms, M_SPINDLE) || many(ms, &[60]) {
        let text = format!("two codes of one group in `{}`", quote(&b.text));
        return refusal("codes-conflict", text);
    }
    if gs.contains(&300) && gs.iter().any(|g| matches!(g, 0..=30 | 40 | 150 | 160)) {
        let text = "G30 with another motion, dwell or work offset code";
        return refusal("codes-conflict", text);
    }
    Ok(())
}

impl Interp<'_> {
    /// Reads the whole program.
    pub(crate) fn run_okuma(&mut self, text: &str) {
        let mut modes = Modes::default();
        for b in blocks(text) {
            if !self.okuma_block(&b, &mut modes) || self.full {
                break;
            }
        }
    }

    /// A block that is not run may move the tool or change any mode: nothing is known after it.
    fn okuma_refuse(&mut self, line: usize, (rule, text): Refusal) {
        self.issue(line, Severity::Error, rule, text);
        self.st.pos = [None; 3];
        self.st.motion = None;
        self.st.cycle = CycleState::default();
    }

    /// One block; false ends the run (M2, M30).
    fn okuma_block(&mut self, b: &Block, modes: &mut Modes) -> bool {
        let gs: Vec<i64> = b.codes('G').map(|c| c.1).collect();
        let ms: Vec<i64> = b.codes('M').map(|c| c.1).collect();
        if let Some(w) = inexact_code(b) {
            modes.started = true;
            self.read_comments(b);
            self.note_cycle(b, &gs);
            let text = format!("`{}` is not a code of {}", quote(&w.raw), self.d.name);
            self.okuma_refuse(b.line, ("code-not-interpreted", text));
            return true;
        }
        // The unit comes first: it holds for the comments of its own block too.
        let unit = gs.iter().rev().find_map(|g| match g {
            200 => Some(Units::Inch),
            210 => Some(Units::Mm),
            _ => None,
        });
        let other_unit = unit.is_some() && self.st.units.is_some() && unit != self.st.units;
        if let (Some(u), None) = (unit, self.st.units) {
            self.set_units(u);
        }
        self.read_comments(b);
        let Some(bare) = without_comments(&b.text) else {
            let text = format!("a comment is not closed: `{}`", quote(&b.text));
            self.okuma_refuse(b.line, ("word-format", text));
            return true;
        };
        let bare = bare.trim();
        if bare.is_empty() || bare == "%" || (is_program_name(bare) && !modes.started) {
            return true;
        }
        modes.started = true;
        if let Err(r) = check_form(b, bare) {
            self.okuma_refuse(b.line, r);
            return true;
        }
        if other_unit {
            let text = "G20 and G21 only confirm the control's unit, and the program names both";
            self.okuma_refuse(b.line, ("units-conflict", text.into()));
            return true;
        }
        if !self.okuma_codes(b, &gs, &ms) {
            return true;
        }
        if let Some(&g) = gs.iter().find(|g| matches!(g, 0 | 10 | 20 | 30)) {
            self.st.motion = Some(g);
        }
        let arc = matches!(self.st.motion, Some(20 | 30));
        let arc_words = arc && !gs.iter().any(|g| matches!(g, 40 | 300));
        if let Err(r) = check_groups(b, &gs, &ms).and_then(|()| check_words(b, &gs, arc_words)) {
            self.okuma_refuse(b.line, r);
            return true;
        }
        if bare.starts_with('/') {
            let text = "a block with / is taken as run; the BLOCK SKIP switch can skip it";
            self.once(b.line, Severity::Warning, "block-skip", text.into());
        }
        self.okuma_modes(b, &gs, modes);
        self.note_cycle(b, &gs);
        if let Some(t) = whole(b, 'T', 1, 9999) {
            self.st.tool_sel = Some(t);
        }
        // M3 and M4 come with the move; M5, M19 and M6 after it.
        if ms.iter().any(|m| matches!(m, 30 | 40)) {
            self.st.spindle_on = true;
        }
        if gs.contains(&300) {
            self.home_or_machine(b, 300);
        } else if has_axis(b) || (arc && (has_centre(b) || b.has('R'))) {
            self.check_whole_numbers(b);
            if let Err(r) = self.okuma_move(b, &gs, modes) {
                self.okuma_refuse(b.line, r);
            }
        }
        if ms.iter().any(|m| matches!(m, 50 | 190)) {
            self.st.spindle_on = false;
        }
        if ms.contains(&60) {
            self.st.tool = self.st.tool_sel;
            self.st.pos[2] = None;
            modes.length = false;
        }
        !ms.iter().any(|m| matches!(m, 20 | 300))
    }

    /// Every G and M code of the block is one that is run; else the block is refused.
    fn okuma_codes(&mut self, b: &Block, gs: &[i64], ms: &[i64]) -> bool {
        let mut unread = Vec::new();
        for &g in gs {
            if tapping_codes(self.d.control).contains(&g) {
                // It stays in force, so that the tools used under it are known to tap (#54).
                self.tapping_not_run(b.line, g);
                self.note_cycle(b, gs);
                self.st.pos = [None; 3];
                return false;
            }
            if !G_GROUPS.iter().any(|group| group.contains(&g)) {
                unread.push(format!("G{}", fmt_code(g)));
            }
        }
        let ms = ms.iter();
        let ms = ms.filter(|m| !M_SPINDLE.contains(m) && !M_OTHER.contains(m));
        unread.extend(ms.map(|&m| format!("M{}", fmt_code(m))));
        if unread.is_empty() {
            return true;
        }
        self.note_cycle(b, gs);
        let text = format!(
            "{} is not run for {}: it may move the tool or shift later moves",
            unread.join(" "),
            self.d.name
        );
        self.okuma_refuse(b.line, ("code-not-interpreted", text));
        false
    }

    /// The modes that the block sets before it moves.
    fn okuma_modes(&mut self, b: &Block, gs: &[i64], modes: &mut Modes) {
        for &g in gs {
            match g {
                170 | 180 | 190 => {
                    self.st.plane = (g / 10) as u8;
                    modes.plane_set = true;
                }
                900 | 910 => {
                    self.st.absolute = g == 900;
                    modes.distance_set = true;
                }
                410 | 420 => self.issue(b.line, Severity::Error, "cutter-comp", "cutter compensation (G41/G42) is not applied: the path is simulated as programmed".into()),
                800 => {
                    self.st.cycle = CycleState::default();
                    if !matches!(self.st.motion, Some(0 | 10 | 20 | 30)) {
                        self.st.motion = None;
                    }
                }
                530 => modes.length = false,
                560 => modes.length = whole(b, 'H', 1, 300).is_some(),
                150 | 160 => {
                    let h = whole(b, 'H', 0, 200).unwrap_or(0);
                    self.out.work_offsets.insert(format!("G{} H{h}", g / 10));
                    if g == 150 {
                        modes.machine = h == 0;
                        modes.offset_set = true;
                        modes.after_offset = true;
                    }
                }
                _ => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dialect::{Dialect, known_codes};

    #[test]
    fn every_code_that_is_run_is_in_the_facts() {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/data/ncfacts");
        let d = Dialect::by_name("okuma").unwrap();
        let known = known_codes(dir.as_ref(), &d).unwrap();
        let gs = G_GROUPS.iter().copied().flatten();
        for &g in gs.chain(tapping_codes(d.control)) {
            assert!(known.contains(&('G', g)), "G{}", fmt_code(g));
        }
        for &m in M_SPINDLE.iter().chain(M_OTHER) {
            assert!(known.contains(&('M', m)), "M{}", fmt_code(m));
        }
    }

    #[test]
    fn comments_and_program_names() {
        assert_eq!(without_comments("G0 (a) X1").as_deref(), Some("G0   X1"));
        assert_eq!(without_comments("G0 (a X1"), None);
        for ok in ["O1000", "OABC", "o1"] {
            assert!(is_program_name(ok), "{ok}");
        }
        for no in ["O", "O12345", "O1 G0", "O1-2", "N1"] {
            assert!(!is_program_name(no), "{no}");
        }
    }
}
