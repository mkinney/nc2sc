//! The English texts of `src/transform_codes.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("transform_codes.canned_cycle_force", "with a canned cycle in force"),
    ("transform_codes.not_simulated_later_moves", "{text}: not simulated, later moves may be wrong"),
    ("transform_codes.with_what", "G{code} with {what}"),
    ("transform_codes.g50_canned_cycle_force", "G50 with a canned cycle in force"),
    ("transform_codes.with_code_in_block", "G{code} with G{other} in its block"),
    ("transform_codes.under", "G{code} under {transform}"),
    ("transform_codes.another_code_block", "G{code} with another G code in its block"),
    ("transform_codes.no_cancel", "G{code} with no X or Y to cancel"),
    ("transform_codes.transform_starts_while_compensation", "a transform starts while compensation is on, or before the move after G40"),
    ("transform_codes.ai_contour_control_under", "AI contour control under polar coordinates (G16)"),
    ("transform_codes.with_code", "with G{code} in its block"),
    ("transform_codes.while_ai_contour_control", "while AI contour control is on (G5.1 or G8)"),
    ("transform_codes.in_g91", "in G91"),
    ("transform_codes.while_force_time", "while {transform} is in force (one at a time)"),
    ("transform_codes.outside_xy_plane_g17", "outside the XY plane (G17)"),
    ("transform_codes.centre_more_from_zero", "with {axis} of its centre more than {max_coord_mm} mm from zero"),
    ("transform_codes.rotation_space", "with Z, I, J or K (a rotation in space)"),
    ("transform_codes.no_angle_setting_control", "with no R (the angle is then a setting of the control)"),
    ("transform_codes.angle_over_degrees", "with an angle over {most} degrees"),
    ("transform_codes.factors", "with P (the factors are I, J and K)"),
    ("transform_codes.their_meaning_setting_control", "with I, J or K (their meaning is a setting of the control)"),
    ("transform_codes.no_factor_setting_control", "with no P (the factor is then a setting of the control)"),
    ("transform_codes.no_decimal_point_unit", "with no decimal point in P (its unit is then not known)"),
    ("transform_codes.factor_outside_only_can", "with a factor outside 0.001 to 999.999 (only X and Y can be negative)"),
    ("transform_codes.without_all_no_fact", "without all of X, Y and Z (no fact gives the centre)"),
    ("transform_codes.g51_all_taken_scaled", "G51: X, Y and Z are all taken to be scaled; a parameter of the control (5401) sets it for each axis"),
    ("transform_codes.with_z_or_no_xy", "with Z, or with no X or Y"),
    ("transform_codes.mirrored_already", "for {axis}, which is mirrored already"),
    ("transform_codes.not_zero_manual_gives", "with {axis} not zero (the manual gives the value as the mirror point on p.261, and work zero as the mirror point on p.423)"),
];
