//! The English texts of `src/rotary/mod.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("rotary.side_use", "`{given}`: use front (the side toward Y-) or back (the side toward Y+)"),
    ("rotary.round_takes", "`{given}`: give the diameter and the X of the front face, such as 80,-110 (mm)"),
    ("rotary.bad_numbers", "`{given}`: give numbers in mm with a comma between them"),
    ("rotary.bar_size", "the bar must have a size above 0 and two different ends"),
    ("rotary.above_zero", "--spindle-nose must be above 0 and --through must not be below 0"),
    ("rotary.bar", "bar"),
    ("rotary.chuck", "chuck"),
    ("rotary.tailstock", "tailstock"),
    ("rotary.cut_off_in_bar", "--cut-off takes an X between the two ends of the bar (X{from} and X{to}), and at most two of them: one at each end of the part"),
    ("rotary.face_in_bar", "the front face of the {what} (X{x}) is between the two ends of the bar: give --bar-x only for the part of the bar that is outside of the chuck and the tailstock"),
    ("rotary.same_end", "the chuck and the tailstock are at the same end of the bar"),
    ("rotary.control_not_read", "a program with an A axis is not read for --control {control} yet"),
    ("rotary.side_needed", "no manual page that we have says which way A turns on {control}, so say it with --a90-top front or --a90-top back. To find out: with the tool far away, turn A from 0 to 90 at the machine and look which side of the bar comes on top, the one that was at the front (toward you, Y-) or the one at the back (Y+)"),
    ("rotary.from_you", "from --a90-top"),
    ("rotary.from_haas", "Haas Rotary/Tailstock Operator's Manual 96-8260 p.29; Setting 48 (mirror, 96-8210 p.514) or a parameter of the rotary can turn it round, then give --a90-top"),
];
