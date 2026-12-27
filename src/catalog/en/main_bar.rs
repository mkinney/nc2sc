//! The English texts of `src/main/bar.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("main_bar.takes_two", "give two numbers in mm, such as -110,0"),
    ("main_bar.takes_one", "give one number in mm"),
    ("main_bar.needs_bar", "{arg} is for a bar in an A axis: give the bar too, such as --bar round,28"),
    ("main_bar.not_with_bar", "{arg} cannot be used with --bar"),
    ("main_bar.needs_ends", "--bar needs --bar-x: the X of the two ends of the part of the bar that is outside of the chuck, such as --bar-x -110,0"),
];
