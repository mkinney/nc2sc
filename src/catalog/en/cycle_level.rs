//! The English texts of `src/cycle_level.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("cycle_level.r_not_sure", "R in G91, in a block that does not start at the Z before the first hole: no fact says if {control} counts R from that Z or from where the tool is now. It is counted from the Z before the first hole, so the depth of these holes is not sure; give Z and R in G90"),
    ("cycle_level.why_r", "no fact says if this control counts R in G91 from the Z before the first hole or from where the tool is"),
    ("cycle_level.why_fanuc", "the shift by Q at the bottom of the hole, in the direction that parameter 5148 has"),
    ("cycle_level.why_haas", "the shift by Q (or by I and J) at the bottom of the hole; Setting 27 has the direction of Q"),
    ("cycle_level.why_centroid", "the shift by Q at the bottom of the hole, in the direction that parameter 136 has"),
    ("cycle_level.why_bore", "Q in a boring cycle can be a shift at the bottom of the hole, and no fact says its direction on this control"),
    ("cycle_level.why_no_point", "the shift at the bottom of the hole, if the control reads a Q, I or J without a decimal point in whole units and not in its smallest unit; write the decimal point"),
    ("cycle_level.why_old_q", "the shift by the Q of an earlier block, and no fact says if it still counts beside I and J; give Q, or I and J, in each block"),
    ("cycle_level.why_k0", "the shift by the Q of a block with K0, and the manual leaves open if the control keeps it; give Q in a block that drills"),
    ("cycle_level.setting_52", "G{code} on Haas goes above R by Setting 52 to clear the chips; the program does not show that setting, so the travel check leaves it out"),
];
