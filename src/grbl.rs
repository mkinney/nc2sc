//! The Grbl v1.1 and grblHAL dialects (#3): their facts, the codes that Grbl accepts, and the tool
//! of a Grbl program, which has no tool change.
//! Provenance: ncfacts claims (data/ncfacts/grbl.jsonl and grblhal.jsonl, page-checked) and the
//! list of supported codes in the README of github.com/gnea/grbl, in our own words.

use nc_lint::token::{Block, Code};

use crate::dialect::{Control, Dialect, LCNC_RADIUS};
use crate::interp::{Interp, fmt_code};
use crate::issue::Severity;
use crate::words::{has_axis, is_other_axis};

const GRBL_WIKI: &str = "Grbl v1.1 wiki (github.com/gnea/grbl)";
const GRBLHAL_DOC: &str = "grblHAL documentation";
const RADIUS_CHOICE: &str = "the facts give no number for the arc radius check; gcode-sim takes LinuxCNC's limits (0.5 mm, or 0.005 mm and 0.1 % of the radius)";

/// Every G code that Grbl v1.1 accepts, times ten (wiki p.1 to p.5; G61 from the README's list).
/// It has no canned cycle: G80 is the only code of that kind.
const GRBL_G: &[i64] = &[
    0, 10, 20, 30, 40, 100, 170, 180, 190, 200, 210, 280, 281, 300, 301, 382, 383, 384, 385, 400,
    431, 490, 530, 540, 550, 560, 570, 580, 590, 610, 800, 900, 910, 911, 920, 921, 930, 940,
];
/// Every M code that Grbl v1.1 accepts, times ten (wiki p.2 and p.9). M6 is not one of them.
const GRBL_M: &[i64] = &[0, 10, 20, 30, 40, 50, 70, 80, 90, 300];
/// The letters that no code of Grbl uses. A to C and U to W are reported as axes.
const GRBL_NO_WORD: &[char] = &['D', 'E', 'H', 'O', 'Q'];

/// Grbl v1.1.
pub(crate) fn grbl() -> Dialect {
    Dialect {
        control: Control::Grbl,
        name: "grbl",
        facts_id: "grbl",
        arc_centre_modes: false,
        g98_higher_of_initial_and_r: false,
        arc_radius_rule: Some(LCNC_RADIUS),
        whole_number_is_smallest_unit: false,
        sources: vec![
            format!(
                "{GRBL_WIKI} p.2: G91.1 (incremental I/J/K) is the only arc centre mode; G40 is the only cutter compensation code"
            ),
            format!(
                "{GRBL_WIKI} p.2 and p.27: a code outside the supported list is an error (error 20); the list has no canned cycle and no M6"
            ),
            format!("{GRBL_WIKI} p.2: T is only the active tool number, 0 after a reset"),
            format!("{GRBL_WIKI} p.27: an arc that cannot be made is an error; {RADIUS_CHOICE}"),
        ],
    }
}

/// grblHAL.
pub(crate) fn grblhal() -> Dialect {
    Dialect {
        control: Control::GrblHal,
        name: "grblhal",
        facts_id: "grblhal",
        arc_centre_modes: true,
        g98_higher_of_initial_and_r: false,
        arc_radius_rule: Some(LCNC_RADIUS),
        whole_number_is_smallest_unit: false,
        sources: vec![
            format!("{GRBLHAL_DOC} p.2 and p.25: I/J/K follow G90.1 (absolute) or G91.1"),
            format!(
                "{GRBLHAL_DOC} p.4: I/J/K are from the arc start, also in G90; a negative R is the larger arc"
            ),
            format!("{GRBLHAL_DOC} p.12 and p.13: G73, G81, G82, G83, G85, G86 and G89"),
            format!("{GRBLHAL_DOC} p.13: G80 goes back to G1"),
            format!("{GRBLHAL_DOC} p.15: G98 returns to the Z before the cycle, G99 to R"),
            format!("{GRBLHAL_DOC} p.17: M6 changes to the tool that T selected"),
            format!("{GRBLHAL_DOC}: {RADIUS_CHOICE}"),
        ],
    }
}

impl Dialect {
    /// Grbl or grblHAL.
    pub(crate) fn is_grbl_family(&self) -> bool {
        matches!(self.control, Control::Grbl | Control::GrblHal)
    }
}

impl Interp<'_> {
    /// On Grbl, reports what is wrong in the block. True: Grbl refuses the block and runs nothing
    /// of it (wiki p.25 and p.27), so gcode-sim does not either, not even its unit. M6 is an error
    /// too, but its tool is taken as changed, so that the report still shows what the tool cuts.
    /// The caller reports a macro, a malformed word and an axis past Z.
    pub(crate) fn grbl_refuses(&mut self, b: &Block) -> bool {
        if self.d.control != Control::Grbl || b.is_percent {
            return false;
        }
        if b.is_macro || !b.format_issues.is_empty() {
            return true;
        }
        let change = b.has_code(('M', 60));
        if change {
            let text = "Grbl has no tool change (M6): it refuses the block; gcode-sim shows the program as if the tool was changed".into();
            self.issue(b.line, Severity::Error, "not-on-control", text);
            self.select_tool(b, true);
        }
        let known = |c: &Code| match c.0 {
            'G' => GRBL_G.contains(&c.1),
            _ => GRBL_M.contains(&c.1) || c.1 == 60,
        };
        let codes = b.codes('G').chain(b.codes('M')).filter(|c| !known(c));
        let mut bad: Vec<String> = codes.map(|(l, n)| format!("{l}{}", fmt_code(n))).collect();
        let words = b.words.iter().filter(|w| GRBL_NO_WORD.contains(&w.letter));
        bad.extend(words.map(|w| format!("the word {}", w.letter)));
        if !bad.is_empty() {
            let text = format!(
                "Grbl does not have {}: it refuses the whole block, and gcode-sim does not run it",
                bad.join(", ")
            );
            self.issue(b.line, Severity::Error, "not-on-control", text);
            return true;
        }
        if change || b.words.iter().any(|w| is_other_axis(w.letter)) {
            return true;
        }
        if let Some(fault) = self.grbl_fault(b) {
            let text =
                format!("{fault}: Grbl refuses the whole block, and gcode-sim does not run it");
            self.issue(b.line, Severity::Error, "block-refused", text);
            return true;
        }
        self.note_feed(b);
        false
    }

    /// On Grbl and grblHAL, the axis words of G10, G43.1, G43.2, G51 and G92 are offsets or scales:
    /// true, the block moves nothing.
    pub(crate) fn sets_offset(&self, b: &Block) -> bool {
        self.d.is_grbl_family()
            && b.codes('G')
                .any(|c| matches!(c.1, 100 | 431 | 432 | 510 | 920))
    }

    /// As [`Self::sets_offset`]. The interpreter reports each of these codes but G43.1, whose
    /// offset is an error here unless it is zero: the later moves may be shifted by it.
    pub(crate) fn only_sets_offset(&mut self, b: &Block, gs: &[i64]) -> bool {
        if !self.sets_offset(b) {
            return false;
        }
        let axes = b.words.iter().filter(|w| matches!(w.letter, 'X'..='Z'));
        let zero = has_axis(b) && axes.into_iter().all(|w| w.value == Some(0.0));
        if gs.contains(&431) && (!zero || gs.iter().any(|g| matches!(g, 0 | 10 | 20 | 30))) {
            let text = "G43.1 sets the tool length offset and moves nothing; gcode-sim takes only an offset of zero, with no motion code in the block: later moves may be shifted".into();
            self.issue(b.line, Severity::Error, "not-simulated", text);
        }
        true
    }

    /// The tool of the block: T selects and M6 (`change`) changes. Grbl changes no tool: the first T
    /// of the program names the one in the spindle, and another T is an error.
    pub(crate) fn select_tool(&mut self, b: &Block, change: bool) {
        let t = b.word('T').and_then(|w| w.value).map(|t| t as u32);
        self.st.tool_sel = t.or(self.st.tool_sel);
        if change {
            self.note_change(b.line, self.st.tool_sel);
            self.st.tool = self.st.tool_sel;
            self.forget(2);
        } else if self.d.control == Control::Grbl
            && let Some(t) = t
        {
            match self.st.tool {
                None => self.st.tool = Some(t),
                Some(old) if old != t => {
                    let text = format!(
                        "T{t} after T{old}: Grbl has no tool change, so T{old} stays in the spindle and cuts on; use one program for each tool"
                    );
                    self.issue(b.line, Severity::Error, "tool-change", text);
                }
                Some(_) => {}
            }
        }
    }

    /// At the end of a Grbl program: the moves before the first T were cut by its tool too, which is
    /// in the spindle from the start. A program with no T cuts with tool 0, the active tool number
    /// after a reset (wiki p.2). Not done at the T itself, whose block may still be refused.
    pub(crate) fn settle_grbl_tool(&mut self) {
        if self.d.control != Control::Grbl {
            return;
        }
        let first = self.out.moves.iter().find_map(|m| m.tool);
        let tool = first.or(self.st.tool).unwrap_or(0);
        self.st.tool = self.st.tool.or(Some(tool));
        for m in self.out.moves.iter_mut().filter(|m| m.tool.is_none()) {
            m.tool = Some(tool);
        }
        for h in &mut self.out.helices {
            h.tool = h.tool.or(Some(tool));
        }
        for s in &mut self.out.clock.stops {
            s.tool = s.tool.or(Some(tool));
        }
    }
}
