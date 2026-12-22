//! The checks that gcode-sim makes on a whole grblHAL block before it runs any of it (#3): two codes
//! of one modal group, a word twice, a code without a word that it needs, and a feed move with no
//! feed rate. And the words of a cycle in a block that drills nothing.
//! Provenance: ncfacts claims (data/ncfacts/grblhal.jsonl, page-checked; the pages are named below),
//! and for one code of a group and one word of a letter in a block NIST RS274NGC v3 (public), in our
//! own words.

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
            .or_else(|| missing_word(b))
            .or_else(|| self.hal_feed_fault(b));
        let Some(fault) = fault else {
            self.note_feed(b);
            return false;
        };
        let text = format!("{fault}: an error on grblHAL, and gcode-sim runs nothing of the block");
        self.issue(b.line, Severity::Error, "block-refused", text);
        true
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
        (feeds && !self.st.feed.holds(b)).then(|| "a feed move with no feed rate F".into())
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
            let text = "axis words in the block of G80: no grblHAL fact says if they move the tool";
            self.issue(b.line, Severity::Error, "not-simulated", text.into());
        }
        let Some(m) = named.or(self.st.motion).filter(|m| self.d.runs_cycle(*m)) else {
            return;
        };
        // Without a cycle code in the block, its words may be those of another code (p.6, p.12,
        // p.20 and p.21), and P is that of a G4.
        let other = b.codes('G').any(|c| matches!(c.1, 100 | 650 | 660))
            || b.codes('M').any(|c| matches!(c.1, 660 | 670 | 680 | 980));
        if moves || (named.is_none() && other) {
            return;
        }
        let stray = b.words.iter().find(|w| match w.letter {
            'L' => w.value != Some(1.0),
            'R' | 'Q' => true,
            'P' => named.is_some(),
            _ => false,
        });
        // A cycle that starts without its axis words is reported already (`check_hal_codes`).
        let starts = named.is_some() && self.st.cycle.code != Some(m) && !has_axis(b);
        if let Some(w) = stray.filter(|_| !starts) {
            let text = format!(
                "the word {} of G{} in a block that drills no hole: the grblHAL document does not say what it does",
                w.letter,
                fmt_code(m)
            );
            self.issue(b.line, Severity::Error, "cycle", text);
        }
    }
}

/// A code of the block without a word that it needs. gcode-sim reports the other codes that need
/// one (G10, G51, G65, G92, M98) in any case.
fn missing_word(b: &Block) -> Option<String> {
    let g4 = b.has_code(('G', 40)).then_some(('G', 40));
    let m = b.codes('M').filter(|c| matches!(c.1, 560 | 620..=680));
    for (letter, n) in g4.into_iter().chain(m) {
        let value = |l: char| b.word(l).and_then(|w| w.value);
        let need = match n {
            // The dwell time (p.4), M56 (p.19), and the pin of a digital output (p.19).
            40 | 560 | 620 | 630 | 640 | 650 if !b.has('P') => "P",
            // An analog input takes only L0; a wait needs its time (p.20).
            660 if !b.has('P') && !b.has('E') => "P or E",
            660 if b.has('E') && value('L').is_some_and(|l| l != 0.0) => "L0 with E",
            660 if value('L').is_some_and(|l| l > 0.0) && !value('Q').is_some_and(|q| q > 0.0) => {
                "a Q above zero with this L"
            }
            // The pin and value of an analog output (p.20).
            670 | 680 if !b.has('E') || !b.has('Q') => "E and Q",
            _ => continue,
        };
        return Some(format!("{letter}{} needs {need}", fmt_code(n)));
    }
    None
}
