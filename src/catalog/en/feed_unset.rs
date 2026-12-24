//! The English texts of `src/feed_unset.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("feed_unset.none_given", "a feed move, and the program has given no F"),
    ("feed_unset.not_above_zero", "a feed move with an F that is not above 0"),
    ("feed_unset.mode_changed", "a feed move with no F since the feed mode changed (G93, G94 or G95)"),
    ("feed_unset.error", "{why}: {name} stops with an error ({page})"),
    ("feed_unset.not_known", "{why}: the feed on {name} is not known, it can be one from before; write an F"),
];
