//! The English texts of `sheet/src/codes/waterjet.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("sheet.codes.waterjet.g_m_codes", "{nist} p.22 and p.38: the G and M codes"),
    ("sheet.codes.waterjet.arc_limits", "{nist} p.24: an arc needs X or Y; its radii may differ by 0.002 mm, or 0.0002 in"),
    ("sheet.codes.waterjet.dwell", "{nist} p.25: G4 stops the head for P, which is not below zero"),
    ("sheet.codes.waterjet.options_for_waterjet", "--water and --abrasive are for a waterjet, not for {control}"),
    ("sheet.codes.waterjet.needs_water_codes", "a waterjet needs --water <on>,<off>: the M codes of its water valve, which no standard fixes"),
    ("sheet.codes.waterjet.water", "water"),
    ("sheet.codes.waterjet.abrasive", "abrasive"),
    ("sheet.codes.waterjet.other_meaning", "M{n} has another meaning: it cannot be the {what}"),
    ("sheet.codes.waterjet.given_twice", "M{n} is given twice for the water and the abrasive"),
    ("sheet.codes.waterjet.users_option", "the user's option: M{on} turns the {what} on, M{off} off"),
];
