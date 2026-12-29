//! The English texts of `src/tools.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("tools.tool_what", "tool T{tool}: {what}"),
    ("tools.diameter_must_above", "the diameter must be above 0"),
    ("tools.corner_radius_must_between", "the corner radius must be between 0 and the tool radius"),
    ("tools.included_angle_must_between", "the included angle must be between 0 and 180 degrees"),
    ("tools.tip_must_between", "the flat tip (tip=) must be 0 or more and below the diameter"),
    ("tools.tip_is_for_chamfer", "`tip=` is the flat end of a chamfer tool only"),
    ("tools.pitch_must_above_fit", "the pitch must be above 0 and fit the diameter"),
    ("tools.tool_table", "the tool table"),
    ("tools.table_line_error", "tool table line {line}: {error}"),
    ("tools.units_takes_inch", "`units` takes `mm` or `inch`"),
    ("tools.expected_kind_diameter_angle", "expected `<T> <kind> <diameter> [r=..] [angle=..] [tip=..]`"),
    ("tools.bad_tool_number", "bad tool number `{given}`"),
    ("tools.bad_number", "bad number `{given}`"),
    ("tools.give_comp_wear_once", "give `comp=` or `wear=` once, not both"),
    ("tools.unknown_field", "unknown field `{kv}`"),
    ("tools.compensation_radius_must_more", "`{kv}`: the compensation radius must be 0 or more"),
    ("tools.needs_angle_deg", "a {kind} needs angle=<deg>"),
    ("tools.needs_pitch_pitch_tpi", "a {kind} needs pitch=<pitch> or tpi=<number>"),
    ("tools.bull_tool_needs_corner", "a bull tool needs r=<corner>"),
    ("tools.unknown_kind_flat_ball", "unknown kind `{kind}` (flat, ball, bull, drill, chamfer, tap, threadmill)"),
    ("tools.table_line", "tool table line {line}"),
    ("tools.program_comment_line", "program comment line {line}"),
];
