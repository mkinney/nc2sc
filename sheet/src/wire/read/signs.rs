//! The signs in a line that are no words: `/`, which switches a block off while G11 is on, and `;`.
//! Provenance: ncfacts claims (`data/ncfacts/sodick-edm.jsonl`: `/`, `G11`, `G12`, `comments`), in our own words.

use gcode_sim::catalog::t;
use gcode_sim::issue::Severity;

use super::super::plain::bare;
use super::Reader;

impl Reader<'_> {
    /// Looks at a line before its words are read.
    pub(super) fn signs(&mut self, line: usize, text: &str) {
        let text = bare(text);
        // Only round brackets make a comment (fact `comments`): what the control does with words after a
        // `;` is in no fact.
        let after = text.split_once(';').map_or("", |s| s.1);
        if after.chars().any(|c| c != ';') {
            let said = t("sheet.wire.read.signs.after_semicolon");
            self.error(line, "not-interpreted", said);
        }
        let on = self.skips;
        for code in codes(&text) {
            match code {
                "G11" | "G011" => self.skips = true,
                "G12" | "G012" => self.skips = false,
                _ => {}
            }
        }
        if !text.contains('/') {
            return;
        }
        if on || self.skips {
            let said = t("sheet.wire.read.signs.switched_off");
            self.error(line, "optional-block", said);
        } else {
            let said = t("sheet.read.block_operator_can_switch").into();
            self.issue(line, Severity::Warning, "optional-block", said);
        }
    }
}

/// The G words of a line with no spaces.
fn codes(text: &str) -> impl Iterator<Item = &str> {
    text.match_indices('G').map(|(at, _)| {
        let word = &text[at..];
        let end = word[1..].find(|c: char| !c.is_ascii_digit() && c != '.');
        &word[..end.map_or(word.len(), |e| e + 1)]
    })
}
