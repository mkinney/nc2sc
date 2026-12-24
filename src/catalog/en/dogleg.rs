//! The English texts of `src/dogleg.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("dogleg.setting", "a setting of the control decides if a rapid in more than one axis is a straight line"),
    ("dogleg.not_known", "no fact says if this control makes a rapid in more than one axis in a straight line"),
    ("dogleg.z_apart", "this control moves Z apart from X and Y (p.241), and no fact says if X and Y go in a straight line together"),
    ("dogleg.stock", "T{tool} goes {depth} mm deep into the stock at X{x} Y{y} Z{z}"),
    ("dogleg.limit", "a rapid in two or three axes, on a control that may not go in a straight line, is checked along the straight line and along the path with the same rate on each axis; the machine may have other rates, and rapids of G28, G30 and G53 and from a place that is not known are checked along the straight line only"),
    ("dogleg.bent", "the straight rapid is clear, but {why}. At 45 degrees first and then along one axis: {what}. Go up first, or move one axis at a time"),
];
