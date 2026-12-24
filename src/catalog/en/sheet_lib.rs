//! The English texts of `sheet/src/lib.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("sheet.lib.must_above", "{name} must be above 0"),
    ("sheet.lib.issues_rule_first_listed", "{count} issues of this rule; the first {list_max} are listed"),
    ("sheet.lib.thickness", "the thickness"),
    ("sheet.lib.kerf", "the kerf"),
    ("sheet.lib.resolution", "the resolution"),
    ("sheet.lib.program_more_cuts_more", "the program has more than {max_cuts} cuts, or more than {max_points} points in them"),
    ("sheet.lib.program_cuts_nothing", "the program cuts nothing"),
    ("sheet.lib.no_sheet_given_taken", "no --sheet given: taken as X{x_min} to {x_max}, Y{y_min} to {y_max} mm, a margin round the cuts"),
    ("sheet.lib.resolution_must_most_third", "the resolution must be at most a third of the kerf ({thin} mm)"),
    ("sheet.lib.pieces_smaller_mm2_left", "{slivers} pieces smaller than {dust} mm2 are left out"),
    ("sheet.lib.kerf_slot_width_upright", "the kerf is a slot of one width with upright walls: no taper, no wider pierce hole, no rounding of the path by the control (G64)"),
    ("sheet.lib.straight_edges_arcs_placed", "straight edges are placed to within a twentieth of the resolution, sharp corners to within one step of it, and an arc whose edge has a radius of at least 12 times the resolution to within an eighth of it; a tighter arc is less exact"),
    ("sheet.lib.piece_part_scrap_comes", "which piece is a part and which is scrap comes from how the pieces lie in each other, not from the program"),
    ("sheet.lib.feeds_power_gas_heights", "feeds, power, gas, heights and pierce values are listed, not checked"),
    ("sheet.lib.all_work_offsets_taken", "all work offsets are taken as one zero (the program's work coordinates)"),
    ("sheet.lib.power_not_computed", "what a laser's power or a jet does to the material is not computed: each cut goes through the sheet, but for a laser under --cut-power"),
];
