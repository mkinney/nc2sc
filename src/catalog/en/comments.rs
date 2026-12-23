//! The English texts of `src/comments.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("comments.line", "line {line} `{text}`"),
    ("comments.cannot_tell_tool_comment", "T{tool}: gcode-sim cannot tell what tool this comment means: {unread}. So it does not use what it can read: {read}."),
    ("comments.program_comments_do_not", "T{tool}: the program's comments do not all say the same tool (kind, diameter and angle): {comments}. None is used."),
    ("comments.not_interpreted_may_move", "G{code} is not interpreted by gcode-sim: it may move the tool"),
    ("comments.used_tapping_cycle_line", "T{tool} is used in a tapping cycle ({code}, line {line}), and its comments name a {kind} without an angle: no angle is assumed for a tool that taps."),
];
