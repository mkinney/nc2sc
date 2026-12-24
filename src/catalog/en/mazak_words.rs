//! The English texts of `src/mazak_words.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("mazak_words.word_not_read", "`{raw}` is not read for this control: its block is not run, and later moves may be wrong"),
    ("mazak_words.m_not_read", "M{code} is not read for this control: it may move the tool"),
    ("mazak_words.g_not_read", "G{code} is not read for this control: its block is not run, and later moves may be wrong"),
    ("mazak_words.not_tool_number_digits", "`{word}` is not a tool number of 1 to 3 digits: with more digits it may be a tool and an offset, or a group; the tool is not known"),
    ("mazak_words.more_word_block_tool", "more than one T word in a block: the tool is not known"),
    ("mazak_words.g54_1_needs_whole_from", "G54.1 needs one whole P from 0 to 300: the work offset is not known"),
    ("mazak_words.word_block_twice_block", "the word {letter} is in the block twice: the block is not run"),
];
