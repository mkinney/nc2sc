//! The English texts of `src/okuma_sources.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("okuma_sources.p_50_always_incremental_from", "p.50-51: I, J and K are always incremental from the arc start, 0 when left out, and never with R; with no end point, I/J/K cut a full circle"),
    ("okuma_sources.p_51_arc_alarm_when", "p.51: an arc is an alarm when its start and end radii differ by the parameter's value or more"),
    ("okuma_sources.p_317_value_standard_parameter", "p.317: that value is 0.020 mm as standard (a parameter: the machine's own may differ)"),
    ("okuma_sources.p_76_tolerance_arc_standard", "p.76: the tolerance of an R arc is 0 as standard (a parameter)"),
    ("okuma_sources.p_52_helix_less_turn", "p.52: a helix is less than one turn"),
    ("okuma_sources.p_53_g4_needs_time", "p.53: G4 needs its time, in F or P; the longest is 99999.999 s, and a parameter selects its unit"),
    ("okuma_sources.p_313_time_g4_counted", "p.313: the time of G4 F is counted in 0.01 s, more than 0 and at most 99999999; gcode-sim takes the lower limit of the two manuals"),
    ("okuma_sources.p_56_g15_hn_selects", "p.56: G15 Hn selects work offset n for its own block and the blocks after it, G16 Hn for its own block; H0 is the machine coordinate system; the move after G15 is absolute"),
    ("okuma_sources.p_16_p_32_g56_hn", "p.16, p.32: G56 Hn is the tool length offset of Z, and G53 cancels it"),
    ("okuma_sources.p_68_length_offset_h0", "p.68: length offset H0 is zero, and an NC reset selects it"),
    ("okuma_sources.p_31_g20_g21_only", "p.31: G20 and G21 only confirm the unit that the control is set to"),
    ("okuma_sources.p_36_parameter_selects_g90", "p.36: a parameter selects G90 or G91 at power-on"),
    ("okuma_sources.p_44_m3_m4_start", "p.44: M3 and M4 start with the axis move; M0, M1, M5, M6 and M19 come after it; M0 and M1 stop the spindle by a parameter"),
    ("okuma_sources.p_29_number_without_decimal", "p.29: a number without a decimal point is in whole units, or in the smallest unit by a parameter"),
];
