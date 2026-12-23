//! The English texts of `src/cycles.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("cycles.kept_from_block_other", "Z or R kept from a block in the other of G90 and G91: no fact says how it is read; give both again"),
    ("cycles.outside_xy_plane_not","G{code} outside the XY plane not simulated"),
    ("cycles.without_none_force", "G{code} without Z or R (none in force)"),
    ("cycles.repeat_cycle_not_simulated", "L (repeat) in a cycle not simulated: the grblHAL document is not sure of it"),
    ("cycles.repeat_count_more_runs", "a repeat count of {repeats} is more than gcode-sim runs ({max_repeats})"),
    ("cycles.repeat_count_absolute_mode", "a repeat count in absolute mode drills the same hole again"),
    ("cycles.incremental_cycle_from_not", "incremental cycle from a Z that is not known"),
    ("cycles.bottom_above", "the bottom ({bottom} mm) is above R ({r} mm)"),
    ("cycles.hole_xy_not_known", "hole at an XY that is not known"),
    ("cycles.cycle_starts_below_no", "the cycle starts below R: no fact says that this control first goes up to R"),
];
