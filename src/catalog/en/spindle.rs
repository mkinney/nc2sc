//! The English texts of `src/spindle.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("spindle.no_speed", " (no S above 0 is in force)"),
    ("spindle.cleared", " (the end of rigid tapping sets S to 0, and no new S came)"),
    ("spindle.late", " (this control runs the M3 or M4 of the block after its move)"),
    ("spindle.speed_unset", "the program gives no S before it, so the speed is not known"),
    ("spindle.may_cycle", "no M3 or M4 came after it stopped, and the facts do not say if the cycle starts it"),
    ("spindle.since_change", " (no M3 or M4 since the tool change)"),
    ("spindle.after_change", "no M3 or M4 came after the tool change, and no fact says that it turns on this control"),
    ("spindle.since_halt", " (no M3 or M4 since M0 or M1, which stops the spindle)"),
    ("spindle.after_halt", "no M3 or M4 came after the program stop (such as M0 or M1), and no fact says that it turns on this control"),
    ("spindle.since_orient", " (no M3 or M4 since M19, which turns the spindle to an angle and stops it there)"),
    ("spindle.after_orient", "no M3 or M4 came after M19, and no fact says that it turns on this control"),
    ("spindle.since_coolant_off", " (no M3 or M4 since M89, which stops the spindle)"),
    ("spindle.after_coolant_off", "no M3 or M4 came after M89"),
    ("spindle.since_bore", " (no M3 or M4 since G76, which ends with M5)"),
    ("spindle.after_bore", "G76 ends with M5, and no fact says that its next hole starts the spindle"),
    ("spindle.below_zero", "an S below 0: {name} takes no negative speed ({page})"),
    ("spindle.below_zero_unsure", "an S below 0: no page read for {name} says what it does with a negative speed; write an S above 0, and M4 to turn the other way"),
    ("spindle.word_twice", "the word S is in the block twice: the control may refuse the block, or use one of the two; write one S"),
    ("spindle.from_line", " (line {n})"),
    ("spindle.may_stand_still", "the spindle may stand still in this cut: {why}{from}: {what}"),
];
