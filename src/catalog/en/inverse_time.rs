//! The English texts of `src/inverse_time.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("inverse_time.runs_no_canned_cycle", "G{code} in G93: {name} runs no canned cycle in inverse time"),
    ("inverse_time.feed_not_known", "a feed move without F in G93: no fact says if {name} keeps the last F, so the feed is not known; write F in each one"),
    ("inverse_time.needs_f_each_one", "a feed move without F in G93: {name} needs it in each one ({page})"),
];
