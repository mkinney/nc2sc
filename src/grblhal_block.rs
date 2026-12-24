//! The checks that gcode-sim makes on a whole grblHAL block before it runs any of it (#3): two codes
//! of one modal group, a word twice, a code without a word that it needs or with a value that the
//! word cannot have, an arc with no end, and a feed move with no feed rate. And a cycle, or the words
//! of one, in a block that drills nothing.
//! Provenance: ncfacts claims (data/ncfacts/grblhal.jsonl, page-checked; the pages are named below),
//! and for one code of a group and one word of a letter in a block NIST RS274NGC v3 (public), in our
//! own words.

use crate::catalog::{t, tr};
use nc_lint::token::Block;

use crate::dialect::Control;
use crate::grbl_block::{group_fault, word_twice};
use crate::interp::{Interp, fmt_code};
use crate::issue::Severity;
use crate::words::{has_axis, has_centre};

/// The motion group (p.2). G73 and G76 are not in the list of p.2; they are cycles as the others.
pub(crate) const MOTION: &[i64] = &[
    0, 10, 20, 30, 50, 51, 330, 331, 382, 383, 384, 385, 730, 760, 800, 810, 820, 830, 840, 850,
    860, 870, 880, 890,
];
/// The modal groups of p.2, times ten. G43.2 (p.10) and G90.1 (p.25) are with the codes that they
/// replace.
const G_GROUPS: &[&[i64]] = &[
    &[40, 100, 280, 281, 300, 301, 530, 920, 921, 922, 923],
    MOTION,
    &[170, 180, 190],
    &[900, 910],
    &[901, 911],
    &[930, 940, 950],
    &[200, 210],
    &[400, 410, 411, 420, 421],
    &[430, 431, 432, 490],
    &[980, 990],
    &[500, 510],
    &[540, 550, 560, 570, 580, 590, 591, 592, 593],
    &[650, 660, 670],
];
/// As [`G_GROUPS`]. M48 is with M49 in RS274NGC v3.
const M_GROUPS: &[&[i64]] = &[
    &[0, 10, 20, 300, 990],
    &[620, 630, 640, 650, 660, 670, 680],
    &[60],
    &[30, 40, 50],
    &[70, 80, 90],
    &[480, 490, 500, 510, 530, 560],
];

impl Interp<'_> {
    /// Reports why grblHAL refuses the block. True: gcode-sim runs nothing of it, not even its unit
    /// (the control stays in the error, p.2). The caller reports a macro and a malformed word.
    pub(crate) fn hal_refuses(&mut self, b: &Block) -> bool {
        if self.d.control != Control::GrblHal || b.is_macro || b.is_percent {
            return false;
        }
        let fault = group_fault(b, G_GROUPS, M_GROUPS)
            .or_else(|| word_twice(b))
            .or_else(|| wrong_word(b))
            .or_else(|| self.hal_arc_fault(b))
            .or_else(|| self.hal_feed_fault(b));
        let Some(fault) = fault else {
            self.note_feed(b);
            return false;
        };
        let text = tr!("grblhal_block.error_grblhal_runs_nothing", fault = fault);
        self.issue(b.line, Severity::Error, "block-refused", text);
        true
    }

    /// R or P of an arc (p.4) in a block with no end and no centre word: there is no arc to cut. The
    /// P may be that of a dwell (p.4), of M56 or of an input or output (p.19, p.20).
    fn hal_arc_fault(&self, b: &Block) -> Option<String> {
        let named = b.codes('G').map(|c| c.1).find(|g| MOTION.contains(g));
        let arc = matches!(named.or(self.st.motion), Some(20 | 30));
        if !arc || has_axis(b) || has_centre(b) {
            return None;
        }
        let other_p = b.has_code(('G', 40))
            || b.codes('M')
                .any(|c| matches!(c.1, 560 | 620 | 630 | 640 | 650 | 660));
        (b.has('R') || (b.has('P') && !other_p))
            .then(|| t("grblhal_block.arc_no_end_centre").into())
    }

    /// G1 needs a feed rate in force, or in its block (p.3), and F is the speed of G2 and G3 too
    /// (p.2).
    fn hal_feed_fault(&self, b: &Block) -> Option<String> {
        let named = b.codes('G').map(|c| c.1).find(|g| MOTION.contains(g));
        let feeds = match named.or(self.st.motion) {
            Some(10) => self.moves_axes(b),
            Some(20 | 30) => self.moves_axes(b) || has_centre(b),
            _ => false,
        };
        (feeds && !self.st.feed.holds(b)).then(|| t("grblhal_block.feed_move_no_feed").into())
    }

    /// The axis words of the block are for its motion code: no offset, home or machine code takes
    /// them.
    fn moves_axes(&self, b: &Block) -> bool {
        has_axis(b) && !self.sets_offset(b) && !b.codes('G').any(|c| matches!(c.1, 280 | 300))
    }

    /// Reports what no fact settles in a block that names or keeps a cycle and drills no hole: its
    /// cycle words (L is uncertain, p.12; nothing says if the others are kept), and axis words
    /// beside G80. A block that drills is checked by [`Self::cycle`].
    pub(crate) fn check_hal_cycle_words(&mut self, b: &Block) {
        let named = b.codes('G').map(|c| c.1).find(|g| MOTION.contains(g));
        let moves = self.moves_axes(b) && !b.has_code(('G', 530));
        if named == Some(800) && moves {
            let text = t("grblhal_block.axis_words_block_g80");
            self.issue(b.line, Severity::Error, "not-simulated", text.into());
        }
        // An arc needs the axis words that the way home takes (p.8): no fact gives them to one (#104).
        let home = b.codes('G').map(|c| c.1).find(|g| matches!(g, 280 | 300));
        if let (Some(g @ (20 | 30)), Some(home)) = (named, home) {
            let text = tr!(
                "cycle_block.beside",
                a = fmt_code(g),
                b = fmt_code(home),
                why = t("cycle_block.whose_axes")
            );
            self.issue(b.line, Severity::Error, "motion-codes", text);
        }
        let Some(m) = named.or(self.st.motion).filter(|m| self.d.runs_cycle(*m)) else {
            return;
        };
        // A cycle that starts without its axis words is reported already (`check_hal_codes`).
        if named.is_some() && self.st.cycle.code != Some(m) && !has_axis(b) {
            return;
        }
        // The axis words are an offset (p.10) or the point on the way home (p.8), not the hole.
        let taken = self.sets_offset(b) || b.codes('G').any(|c| matches!(c.1, 280 | 300));
        if named.is_some() && taken {
            let text = tr!("grblhal_block.block_code_takes_axis", code = fmt_code(m));
            self.issue(b.line, Severity::Error, "cycle", text);
            return;
        }
        // These take many words, and gcode-sim reports each of them (p.6, p.12 and p.21).
        let other = b.codes('G').any(|c| matches!(c.1, 100 | 650 | 660)) || b.has_code(('M', 980));
        if moves || (named.is_none() && other) {
            return;
        }
        // Without a cycle code in the block, its words may be those of a dwell (p.4), of M56 (p.19)
        // or of an input or output (p.19, p.20).
        let has_m = |codes: &[i64]| b.codes('M').any(|c| codes.contains(&c.1));
        let of_other = |l: char| match l {
            'L' => has_m(&[660]),
            'Q' => has_m(&[660, 670, 680]),
            'P' => b.has_code(('G', 40)) || has_m(&[560, 620, 630, 640, 650, 660]),
            _ => false,
        };
        let stray = b.words.iter().find(|w| {
            matches!(w.letter, 'L' | 'P' | 'Q' | 'R')
                && !(w.letter == 'L' && w.value == Some(1.0))
                && (named.is_some() || !of_other(w.letter))
        });
        if let Some(w) = stray {
            let text = tr!(
                "grblhal_block.word_block_drills_no",
                letter = w.letter,
                code = fmt_code(m)
            );
            self.issue(b.line, Severity::Error, "cycle", text);
        }
    }
}

/// A code of the block without a word that it needs, or with a value that the word cannot have: a
/// time below zero, a pin that is no whole number from zero up, P of M56 (p.19) or L of M66 (p.20)
/// outside its list. The caller reports a malformed word, and gcode-sim reports the other codes
/// that need a word (G10, G51, G65, G92, M98) in any case.
fn wrong_word(b: &Block) -> Option<String> {
    let g4 = b.has_code(('G', 40)).then_some(('G', 40));
    let m = b.codes('M').filter(|c| matches!(c.1, 560 | 620..=680));
    for (letter, n) in g4.into_iter().chain(m) {
        let value = |l: char| b.word(l).and_then(|w| w.value);
        let whole = |l: char| value(l).is_none_or(|v| v >= 0.0 && v.fract() == 0.0);
        let above = |l: char, max: f64| value(l).is_some_and(|v| v > max);
        let need = match n {
            // The dwell time (p.4), M56 (p.19), and the pin of a digital output (p.19).
            40 | 560 | 620 | 630 | 640 | 650 if !b.has('P') => "P",
            // An analog input takes only L0; a wait needs its time (p.20).
            660 if !b.has('P') && !b.has('E') => t("grblhal_block.p_or_e"),
            660 if b.has('E') && value('L').is_some_and(|l| l != 0.0) => {
                t("grblhal_block.l0_with_e")
            }
            660 if value('L').is_some_and(|l| l > 0.0) && !value('Q').is_some_and(|q| q > 0.0) => {
                t("grblhal_block.above_zero")
            }
            // The pin and value of an analog output (p.20).
            670 | 680 if !b.has('E') || !b.has('Q') => t("grblhal_block.e_and_q"),
            40 if value('P').is_some_and(|p| p < 0.0) => t("grblhal_block.zero_more"),
            560 if !whole('P') || above('P', 1.0) => t("grblhal_block.p0_p1"),
            660 if !whole('L') || above('L', 4.0) => t("grblhal_block.whole_from"),
            620 | 630 | 640 | 650 | 660 if !whole('P') => t("grblhal_block.pin_number_in_p"),
            660 | 670 | 680 if !whole('E') => t("grblhal_block.pin_number_in_e"),
            _ => continue,
        };
        return Some(tr!(
            "grblhal_block.needs",
            letter = letter,
            code = fmt_code(n),
            need = need
        ));
    }
    None
}
