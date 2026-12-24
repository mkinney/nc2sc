//! The English texts of `src/arc.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("arc.arc_from_position_not", "arc from a position that is not known"),
    ("arc.arc_position_not_known", "arc to a position that is not known"),
    ("arc.arc_neither_nor_centre", "arc with neither R nor a centre word of the plane"),
    ("arc.arc_not_simulated_control", "P on an arc not simulated for this control"),
    ("arc.repeat_arc_not_simulated", "L (repeat) on an arc not simulated"),
    ("arc.arc_cannot_full_circle", "an R arc cannot be a full circle (end equals start)"),
    ("arc.arc_zero_radius", "arc of zero radius"),
    ("arc.smaller_half_chord", "R{r} is smaller than half the chord ({half} mm)"),
    ("arc.arc_centre_end_more", "the arc's centre or end is more than {max_coord_mm} mm from zero: not simulated"),
    ("arc.over_linuxcnc_limits_control", "over LinuxCNC's limits (this control's own are not known)"),
    ("arc.control_refuses_arc", "the control refuses the arc"),
    ("arc.start_end_radii_differ", "start and end radii differ by {by} mm: {who} ({control})"),
    ("arc.arc_goes_more_from", "the arc goes more than {max_coord_mm} mm from zero: not simulated"),
    ("arc.r_beside_centre_word", "R beside a centre word that is not of the plane of the arc"),
    ("arc.grbl_may_refuse_block", "; Grbl may refuse this block, with its work offset and its modes, so the travel of the lines after it is not checked for sure"),
];
