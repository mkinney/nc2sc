//! The English texts of `src/dialect.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("dialect.p_934_arc_start_end", "{lcnc_doc} p.934: arc start and end radii may differ by at most 0.5 mm, or by 0.005 mm and 0.1 % of the radius"),
    ("dialect.p_933_follow_g90_1_absolute", "{lcnc_doc} p.933: I/J/K follow G90.1 (absolute) or G91.1 (incremental)"),
    ("dialect.p_976_g98_returns_higher", "{lcnc_doc} p.976: G98 returns to the higher of the start level and R"),
    ("dialect.p_937_arc_cannot_full", "{lcnc_doc} p.937: an R arc cannot be a full circle"),
    ("dialect.p_950_g41_g42_without", "{lcnc_doc} p.950-951: G41/G42 without D take the loaded tool; D is a tool of the tool table; not while compensation is on; the lead-in is at least the tool radius long, and the straight move after G40 at least the tool diameter"),
    ("dialect.p_7_follow_g90_1_absolute", "{tormach_kb} p.7: I/J/K follow G90.1 (absolute) or G91.1 (incremental)"),
    ("dialect.p_173_error_when_start", "{tormach_24r} p.173: an error when the start and end radii differ by more than 0.002 mm in a metric program, or 0.0002 in in an inch program"),
    ("dialect.p_183_g98_returns_start", "{tormach_24r} p.183: G98 returns to the start level if it is above R, else to R"),
    ("dialect.p_12_g41_g42_without", "{tormach_kb} p.12: G41/G42 without D take the loaded tool; D0, or G41/G42 while compensation is on, is an alarm; the move after G40 is straight and at least twice the tool radius long"),
    ("dialect.p_133_always_incremental_from", "{fanuc_doc} p.133: I, J and K are always incremental from the arc start"),
    ("dialect.p_42_canned_cycle_measured", "{fanuc_0if} p.42: in a canned cycle, R is measured from the initial level in G91"),
    ("dialect.p_40_g98_returns_initial", "{fanuc_0if} p.40: G98 returns to the initial level after the hole"),
    ("dialect.p_77_g84_2_rigid_tapping", "{fanuc_0if} p.77: G84.2 is a rigid tapping cycle in the Series 15 format, and G84.3 the left-hand one (p.40); each is run as one hole to Z"),
    ("dialect.p_128_g41_g42_start","{fanuc_0if} p.128-129: G41/G42 start and G40 ends on a straight move; only a D that is not zero starts the offset"),
    ("dialect.p_256_parameter_bit_sets", "{fanuc_handbook} p.256: parameter 3401 bit 0 sets if a number without a decimal point is in mm or in the least input increment"),
    ("dialect.p_242_incremental_from_start", "{centroid_doc} p.242: I/J/K are incremental from the start; a negative R is the larger arc; a full circle needs I/J/K"),
    ("dialect.p_274_g98_returns_initial", "{centroid_doc} p.274: G98 returns to the initial level, G99 to R; G98 is the power-on default"),
    ("dialect.p_246_g28_raises_before", "{centroid_doc} p.246: G28 raises Z before it moves X and Y"),
    ("dialect.p_247_g41_g42_offset", "{centroid_doc} p.247: G41/G42 offset by half the diameter of the D number"),
    ("dialect.p_359_signed_incremental_distances", "{haas_doc} p.359: I/J/K are signed incremental distances from the start; R cannot cut a full circle"),
    ("dialect.p_259_g98_returns_level", "{haas_doc} p.259: G98 returns Z to the level before the cycle"),
    ("dialect.p_371_g28_no_axis", "{haas_doc} p.371: G28 with no axis word moves all axes together"),
    ("dialect.p_249_g41_g42_need", "{haas_doc} p.249-252: G41/G42 need D; D0 is no offset"),
    ("dialect.p_78_row_of_holes", "{haas_workbook} p.78: a row of holes, G91 X or Y with L after a G90 cycle, is drilled at the Z and R of that cycle"),
    ("dialect.p_34_last_digit_without","{haas_workbook} p.34: the last digit of X, Y or Z without a decimal point is 0.001 mm or 0.0001 inch (gcode-sim takes I, J, K and R the same way; no fact confirms that yet)"),
    ("dialect.unknown_control_use", "unknown control `{other}`; use one of: {names}"),
];
