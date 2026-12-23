//! The English texts of `plugin/src/open.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("plugin.open.no_control", "it is required. Choose the control that the program is for. The same G-code can cut differently on another control, so nc2sc does not guess it."),
    ("plugin.open.file_ended_early", "the file ended before its full size was read. Try to open it again."),
    ("plugin.open.not_safety_check", "Not a safety check"),
    ("plugin.open.this_import", "this import"),
    ("plugin.open.check_on_control", "A program without a finding here can still be wrong. Check it with the control's own graphics and an air cut before you cut a part."),
];
