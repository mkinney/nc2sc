//! A word that a block gives twice, and one P that two codes of a block can take (#104). The reader
//! takes the first word of a letter, so the second would be lost.
//! Provenance: ncfacts claims (data/ncfacts, page-checked; the pages are named below), in our own
//! words.

use std::borrow::Cow;

use nc_lint::token::Block;

use crate::catalog::{t, tr};
use crate::dialect::Control;
use crate::interp::{Interp, fmt_code};
use crate::issue::Severity;
use crate::mazak::{is_cycle, motion_after};

/// The id of what the facts of the control say about a letter that is given twice.
fn twice_fact(c: Control) -> &'static str {
    match c {
        Control::LinuxCnc => "block_words.once_linuxcnc",
        Control::Tormach => "block_words.once_pathpilot",
        Control::Mach3 => "block_words.once_mach3",
        Control::Mach4 => "block_words.once_mach4",
        Control::Fanuc => "block_words.once_fanuc",
        _ => "block_words.once_unknown",
    }
}

/// The block has this letter after a comma, outside a comment: `,R2.`. The tokenizer skips the
/// comma, so the word reads as a second R.
fn corner_word(text: &str, letter: char) -> bool {
    let mut comment = false;
    let mut comma = false;
    for c in text.chars() {
        match c {
            '(' => comment = true,
            ')' => comment = false,
            _ if comment || c.is_whitespace() => {}
            ';' => return false,
            _ if comma && c.eq_ignore_ascii_case(&letter) => return true,
            _ => comma = c == ',',
        }
    }
    false
}

impl Interp<'_> {
    /// An error for each block that gives a word twice (G and M may be given more than once). With
    /// such a word of the path, nothing of the path is run, and the axes that it names are not known
    /// afterwards. With two T words, the tool is not known.
    pub(crate) fn words_checked<'b>(&mut self, b: &'b Block) -> Cow<'b, Block> {
        if self.d.control != Control::Mazak {
            self.seen.held_cycle = false; // the Mazak check has set its own
        }
        // G65 and G66 take sets of I, J and K (Haas 96-8210 p.305, Centroid p.255). A call reports
        // its own words (`calls.rs`), and `speed_word` a second S (`spindle.rs`).
        let macro_call = b.codes('G').any(|c| matches!(c.1, 650 | 660));
        let call = b.codes('M').any(|c| matches!(c.1, 970 | 980));
        let own = |l: char| match l {
            'G' | 'M' | 'S' => true,
            'I' | 'J' | 'K' => macro_call,
            'P' | 'L' | 'O' | 'Q' => call,
            _ => false,
        };
        let count = |l: char| b.words.iter().filter(|w| w.letter == l).count();
        let twice: Vec<char> = ('A'..='Z').filter(|&l| !own(l) && count(l) > 1).collect();
        if twice.is_empty() {
            return Cow::Borrowed(b);
        }
        let names: Vec<String> = twice.iter().map(char::to_string).collect();
        let path = twice.iter().any(|l| "XYZIJKRL".contains(*l));
        let run = if path {
            t("block_words.motion_not_run")
        } else if twice == ['T'] {
            t("block_words.tool_not_known")
        } else {
            t("block_words.first_used")
        };
        // The R of an arc and a `,R` are two different words.
        let corner =
            |l: &char| matches!(l, 'R' | 'C') && count(*l) == 2 && corner_word(&b.text, *l);
        if twice.iter().all(corner) {
            let text = tr!("block_words.comma_word", run = run);
            self.issue(b.line, Severity::Error, "not-simulated", text);
        } else {
            let text = tr!(
                "block_words.word_twice",
                words = names.join(", "),
                fact = t(twice_fact(self.d.control)),
                run = run
            );
            self.issue(b.line, Severity::Error, "word-twice", text);
        }
        let mut out = b.clone();
        if path {
            let gs: Vec<i64> = b.codes('G').map(|c| c.1).collect();
            self.seen.held_cycle |= motion_after(self.st.motion, &gs).is_some_and(is_cycle);
            self.drop_move(&mut out);
            out.words
                .retain(|w| w.letter != 'L' && !matches!(w.code(), Some(('G', 280 | 300 | 530))));
        }
        if twice.contains(&'T') {
            self.st.tool_sel = None;
            out.words.retain(|w| w.letter != 'T');
        }
        Cow::Owned(out)
    }

    /// One P beside G54.1 and a G4, a G30 or a cycle that dwells, which take a P too (a time, a
    /// reference point): no fact says whose it is, so it is an error, and the report names no number
    /// for the work offset. The P of G76, G82, G88 and G89 is their dwell (FANUC B-64694EN-2/01
    /// p.46, p.49, p.64, p.66). A dwell with its time in X leaves the P to G54.1. An M code can take the
    /// P too (`shared_p.rs`), and on Mach the P of G59 is the number of an offset (Mach3 p.128, Mach4
    /// p.45).
    pub(crate) fn check_shared_p(&mut self, b: &Block) {
        let ps = b.words.iter().filter(|w| w.letter == 'P').count();
        let timed = self.x_is_dwell_time(b) && b.has('X');
        let takes_p = |g: i64| match g {
            40 => !timed,
            80 => self.d.control == Control::Fanuc, // D74F-0210-PB11/02.1 p.145
            _ => matches!(g, 300 | 760 | 820 | 880 | 890),
        };
        let other = b.codes('G').find(|c| takes_p(c.1));
        let other = other.map(|c| format!("G{}", fmt_code(c.1)));
        let own = [541, 590].into_iter().find(|&g| b.has_code(('G', g)));
        let own = own.filter(|&g| g == 541 || self.mach());
        self.seen.shared_p = false;
        // Grbl and grblHAL have no G54.1, and Mach4 refuses any code beside G4: reported elsewhere.
        let alone = self.mach4_dwell(b) && b.codes('G').count() > 1;
        if self.d.is_grbl_family() || alone || ps != 1 {
            return;
        }
        if let (Some(own), Some(code)) = (own, other.or_else(|| self.m_with_p(b))) {
            self.seen.shared_p = true;
            let text = tr!(
                "block_words.one_p_for_two",
                own = fmt_code(own),
                code = code
            );
            self.issue(b.line, Severity::Error, "work-offset", text);
        }
    }
}
