//! The documents and pages behind the Okuma OSP reader (#8), for the report. Provenance: ncfacts
//! `okuma-osp-p300` and `okuma-osp-p200m` (page-checked claims), in our own words.

const PROGRAMMING: &str =
    "Okuma OSP-P200M/P200MA/P20M Programming Manual, 5228-E-R9 (ME33-018-R10)";
const POCKETBOOK: &str = "Okuma OSP-P300M/P300S Operator's Pocketbook, ME30-004-R1";
const ALARMS: &str = "Okuma OSP-P300S/P300L Alarm & Error List, 5921-E (LE37-006-R1)";

/// Where the rules of this reader come from, for the report.
pub(crate) fn sources() -> Vec<String> {
    [
        (PROGRAMMING, "p.50-51: I, J and K are always incremental from the arc start, 0 when left out, and never with R; with no end point, I/J/K cut a full circle"),
        (PROGRAMMING, "p.51: an arc is an alarm when its start and end radii differ by the parameter's value or more"),
        (ALARMS, "p.317: that value is 0.020 mm as standard (a parameter: the machine's own may differ)"),
        (POCKETBOOK, "p.76: the tolerance of an R arc is 0 as standard (a parameter)"),
        (PROGRAMMING, "p.52: a helix is less than one turn"),
        (PROGRAMMING, "p.53: G4 needs its time, in F or P; the longest is 99999.999 s, and a parameter selects its unit"),
        (ALARMS, "p.313: the time of G4 F is counted in 0.01 s, more than 0 and at most 99999999; gcode-sim takes the lower limit of the two manuals"),
        (PROGRAMMING, "p.56: G15 Hn selects work offset n for its own block and the blocks after it, G16 Hn for its own block; H0 is the machine coordinate system; the move after G15 is absolute"),
        (POCKETBOOK, "p.16, p.32: G56 Hn is the tool length offset of Z, and G53 cancels it"),
        (PROGRAMMING, "p.68: length offset H0 is zero, and an NC reset selects it"),
        (POCKETBOOK, "p.31: G20 and G21 only confirm the unit that the control is set to"),
        (PROGRAMMING, "p.36: a parameter selects G90 or G91 at power-on"),
        (POCKETBOOK, "p.44: M3 and M4 start with the axis move; M0, M1, M5, M6 and M19 come after it; M0 and M1 stop the spindle by a parameter"),
        (PROGRAMMING, "p.29: a number without a decimal point is in whole units, or in the smallest unit by a parameter"),
    ]
    .map(|(doc, what)| format!("{doc} {what}"))
    .to_vec()
}
