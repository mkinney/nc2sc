//! The English texts of `sheet/src/codes/laser.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("sheet.codes.laser.g0_puts_out", "{wiki} p.43: the laser burns only in G1, G2 and G3; G0 puts it out and keeps M and S"),
    ("sheet.codes.laser.m3_burns_standing", "{wiki} page Laser Mode: M3 burns also where the head stands; S0 puts the laser out"),
    ("sheet.codes.laser.m4_burns_moving", "{wiki} p.43: M4 burns only while the head moves"),
    ("sheet.codes.laser.m2_m30_defaults", "{wiki} p.31: M2 and M30 set the modes back to their defaults (M5, p.2)"),
    ("sheet.codes.laser.order_of_block", "NIST RS274NGC v3 (NISTIR 6556) p.41: S, then M3 to M5, then the dwell, then the move of a block; our choice, the Grbl pages give no order"),
    ("sheet.codes.laser.mode_taken_on", "laser mode ($32=1, p.17) is taken as on: the program does not show it"),
];
