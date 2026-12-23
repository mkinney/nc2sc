//! The English texts: the catalog that every other language falls back to (catalog.rs, #33). One
//! line for each text. `{name}` is replaced by a value and must stay in a translation; it may move.
//! G, M and T codes, `--options`, words in backquotes, file names and units (mm, in) stay as they
//! are.
//!
//! Each source file has its own fragment in en/ (`src/reach/cycle.rs` would have
//! `en/reach_cycle.rs`, `sheet/src/checks.rs` has `en/sheet_checks.rs`), so that two changes meet
//! only when they change the same file. An id starts with the name of that file, then some words
//! of the text. build.rs collects the fragments, and they are sorted when the crate is compiled: a
//! new line can go anywhere in its fragment, and a new fragment needs no other line.
//! Provenance: our own wording; the manuals that a text names are the sources of the facts.

use findings::catalog::{Entries, count, join};

include!(concat!(env!("OUT_DIR"), "/catalog_parts.rs"));
static ALL: [(&str, &str); count(PARTS)] = super::order::sorted(join(PARTS));
pub const ENTRIES: Entries = &ALL;
