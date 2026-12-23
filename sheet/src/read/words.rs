//! Which words of a block are read, and which make it an error.
//! Provenance: RS-274/NGC words (NIST RS274NGC v3, public); the dwell from ncfacts claims
//! (`data/ncfacts/tormach-pathpilot.jsonl`, qualifier `plasma`, Tormach UM10770 p.128).

use gcode_sim::catalog::{t, tr};
use nc_lint::token::{Block, Code};

use super::Reader;
use crate::codes::Act;

/// A G or M word with more than one decimal, such as G1.01. The tokenizer rounds a code to one
/// decimal, so it would run as another code.
pub(super) fn rounded(b: &Block) -> Option<&str> {
    b.words
        .iter()
        .filter(|w| matches!(w.letter, 'G' | 'M'))
        .find(|w| {
            w.value.is_some_and(|v| {
                let tenths = v * 10.0;
                (tenths - tenths.round()).abs() > 1e-6
            })
        })
        .map(|w| w.raw.as_str())
}

impl Reader<'_> {
    /// Each word that no code of the block takes is an error. `arc`: the block
    /// moves in an arc; G2 or G3 in force is not enough.
    pub(super) fn unread(&mut self, b: &Block, codes: &[Code], arc: bool) {
        let takes_p = codes.iter().any(|c| {
            matches!(c, ('G', 40 | 640))
                || matches!(self.t.act(*c), Some(Act::Set(..) | Act::Nothing))
        });
        let any = |list: &[i64]| codes.iter().any(|c| c.0 == 'G' && list.contains(&c.1));
        for w in &b.words {
            let read = match w.letter {
                'G' | 'M' | 'N' | 'O' | 'X' | 'Y' | 'Z' | 'F' | 'S' | 'T' => true,
                'I' | 'J' | 'K' | 'L' | 'R' => arc,
                // On an arc, `arc` refuses it with its own text.
                'P' => takes_p || arc,
                'D' => any(&[410, 420, 411, 421]),
                'H' => any(&[430]),
                'Q' => any(&[640]),
                _ => false,
            };
            if !read {
                let text = tr!(
                    "sheet.read.words.word_not_interpreted_block",
                    letter = w.letter
                );
                self.error(b.line, "not-interpreted", text);
            }
        }
    }

    /// G4: it stops the head for a time and moves nothing, so the rest of its block is read.
    pub(super) fn dwell(&mut self, b: &Block) {
        match self.word(b, 'P') {
            None => self.error(b.line, "missing-word", t("sheet.read.words.g4_needs_word")),
            Some(p) if p < 0.0 => {
                self.error(
                    b.line,
                    "bad-word",
                    t("sheet.read.words.g4_below_zero_alarm"),
                );
            }
            Some(_) => {}
        }
    }
}
