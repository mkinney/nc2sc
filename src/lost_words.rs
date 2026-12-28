//! E, P, Q, D and H words that nothing in their block takes (#170), and four things in the text of a
//! program that would pass in silence (#173): an E that was meant as an exponent, a comment that is
//! not closed, an old end-of-file mark, and no M2 or M30.
//! Provenance: ncfacts claims and the public RS-274 standard, in our own words. E: LinuxCNC takes it
//! in G70 and G76 (p.960) and M66 to M68 (p.982 to p.984) only; it is no word of NIST RS274NGC v3
//! (Table 3, p.16), which refuses what it does not allow (p.15), or of Mach3Mill (p.113). On Centroid
//! E1 to E18 select a work offset (p.192). Haas has it for G0 (96-8210 p.356), G187 and engraving
//! (Workbook p.31). PathPilot has it for M59 (KB G64/M59 Guide p.1). No fact gives an arc an E. The P
//! of G54.1 is the number of the work offset: Mazak H740PB0041E p.316, PathPilot KB 1100MX p.13.

use nc_lint::token::Block;

use crate::catalog::{t, tr};
use crate::comments::quote;
use crate::dialect::Control;
use crate::interp::Interp;
use crate::issue::Severity;
use crate::second_block::semicolon_is_known;

const RULE: &str = "word-not-read";

/// The code takes none of these words (times ten), so a P, a Q or an E of the block is not its own.
fn takes_nothing(c: Control, g: i64) -> bool {
    match g {
        0 | 10 | 170..=210 | 400 | 490 | 800 | 900..=911 | 930..=950 | 980 | 990 => true,
        540..=593 => !matches!(
            c,
            Control::Fanuc | Control::Centroid | Control::Mach3 | Control::Mach4
        ),
        _ => false,
    }
}

/// The P of the block is the number of a work offset. LinuxCNC has no G54.1.
fn offset_number(b: &Block, c: Control) -> bool {
    c != Control::LinuxCnc && b.has_code(('G', 541))
}

/// The block has an M code, or a G code that may take the word.
fn may_be_taken(b: &Block, c: Control) -> bool {
    b.codes('M').next().is_some() || b.codes('G').any(|g| !takes_nothing(c, g.1))
}

/// The block has a G2 or G3, and else no code that may take a word.
fn only_an_arc(b: &Block, c: Control) -> bool {
    let arc = |g: i64| matches!(g, 20 | 30);
    b.codes('M').next().is_none() && b.codes('G').all(|g| arc(g.1) || takes_nothing(c, g.1))
}

impl Interp<'_> {
    /// An E word in any block. An arc takes none.
    pub(crate) fn e_word(&mut self, b: &Block) {
        let Some(w) = b.word('E') else {
            return;
        };
        let (c, control) = (self.d.control, self.d.name);
        let has = |l: char, codes: &[i64]| b.codes(l).any(|c| codes.contains(&c.1));
        let raw = quote(&w.raw);
        let (severity, text) = match c {
            // Their own readers report it.
            Control::Grbl | Control::Okuma | Control::Sinumerik => return,
            Control::LinuxCnc | Control::Tormach
                if has('G', &[700, 760]) || has('M', &[660, 670, 680]) =>
            {
                return;
            }
            Control::Tormach if has('M', &[590]) => return,
            Control::LinuxCnc | Control::Tormach | Control::Mach3 => (
                Severity::Error,
                tr!("lost_words.e_refused", raw = raw, control = control),
            ),
            Control::Centroid => (Severity::Error, tr!("lost_words.e_offset", raw = raw)),
            // The motion of the blocks before is still the one in force here.
            Control::Haas if has('G', &[0]) => return,
            Control::Haas if self.st.motion == Some(0) && !has('G', &[10, 20, 30]) => return,
            _ if may_be_taken(b, c) && !only_an_arc(b, c) => return,
            _ => (
                Severity::Warning,
                tr!("lost_words.nothing_takes", raw = raw, control = control),
            ),
        };
        self.issue(b.line, severity, RULE, text);
    }

    /// P, Q, D and H on a G0 or G1. On FANUC, Haas, Centroid and Mazak a D or an H alone selects an
    /// offset for later, so it is not lost (`length_offsets.rs` has the facts for H).
    pub(crate) fn lost_on_line(&mut self, b: &Block) {
        let c = self.d.control;
        // Okuma's own reader refuses each word that its block does not take, and G15, G16 and G56
        // take an H there (`okuma.rs`).
        if c == Control::Okuma || may_be_taken(b, c) {
            return;
        }
        let selects = matches!(
            c,
            Control::Fanuc | Control::Haas | Control::Centroid | Control::Mazak
        );
        let number = offset_number(b, c);
        let lost = |l: char| match l {
            'P' => !number,
            'Q' => true,
            _ => !selects && matches!(l, 'D' | 'H'),
        };
        let words = b.words.iter().filter(|w| lost(w.letter));
        let words: Vec<&str> = words.map(|w| w.raw.as_str()).collect();
        if words.is_empty() {
            return;
        }
        let raw = quote(&words.join(" "));
        let text = tr!("lost_words.nothing_takes", raw = raw, control = self.d.name);
        self.issue(b.line, Severity::Warning, RULE, text);
    }

    /// What the tokenizer passes over in a line: a comment that is not closed, and a line with only
    /// the old end-of-file mark (0x1A). `rest` is the program after the line.
    pub(crate) fn odd_text(&mut self, b: &Block, rest: &str) {
        // On Mach3 the `;` of the block may be its own `//` (`mach.rs`).
        let c = self.d.control;
        // On FANUC `open_comments` has looked at the line.
        if c != Control::Fanuc
            && open_comment(&b.text, semicolon_is_known(c) || c == Control::Mach3)
        {
            // LinuxCNC p.909, NIST RS274NGC v3 p.18, Mach3Mill p.116.
            let refuses = self.d.linuxcnc_family() || c == Control::Mach3;
            let (severity, text) = if refuses {
                let text = tr!("lost_words.comment_refused", control = self.d.name);
                (Severity::Error, text)
            } else {
                (Severity::Warning, t("lost_words.comment_open").into())
            };
            self.issue(b.line, severity, "comment-open", text);
        }
        let mark = b.words.is_empty() && b.text.contains('\u{1a}');
        if mark && rest.contains(|c: char| c.is_ascii_alphanumeric()) {
            let text = t("lost_words.end_mark");
            self.once(b.line, Severity::Warning, "end-of-file-mark", text.into());
        }
    }

    /// On FANUC a comment goes on over the end of the block, up to a `)` (B-62684EN/02 p.59, #204). So
    /// each line of the program is looked at, also one that is not run: the target of the jump that
    /// goes past it can be in the comment (#211).
    pub(crate) fn open_comments(&mut self, program: &str) {
        if self.d.control != Control::Fanuc {
            return;
        }
        for (i, raw) in program.lines().enumerate() {
            if open_comment(raw, false) {
                let text = t("lost_words.comment_goes_on");
                self.issue(i + 1, Severity::Error, "comment-open", text.into());
            }
        }
    }

    /// The text ran out with no M2, M30 or closing `%`: `line` is its last line. RS-274 takes a `%`
    /// in place of an M2 (NIST RS274NGC v3 p.12, LinuxCNC p.908).
    pub(crate) fn no_program_end(&mut self, line: usize) {
        let text = t("lost_words.no_end");
        self.issue(line, Severity::Warning, "no-program-end", text.into());
    }
}

/// The line has a `(` with no `)` after it. `semicolon`: a `;` starts a comment, and a `(` in that
/// opens none.
fn open_comment(text: &str, semicolon: bool) -> bool {
    let mut open = false;
    for c in text.chars() {
        match c {
            '(' => open = true,
            ')' => open = false,
            ';' if !open && semicolon => return false,
            _ => {}
        }
    }
    open
}

#[cfg(test)]
mod tests {
    use super::open_comment;

    #[test]
    fn a_comment_is_open_only_with_no_bracket_after_it() {
        for text in ["(a G1 X20. Y0.", "G1 X1. (a) (b", "(a ; b"] {
            assert!(open_comment(text, true), "{text}");
        }
        for text in ["(a) G1", "G1 ; (a", "(a (b)", "G1 X1.", "(a;b)"] {
            assert!(!open_comment(text, true), "{text}");
        }
    }
}
