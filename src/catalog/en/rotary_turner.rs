//! The English texts of `src/rotary/turner.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("rotary.turner.zero", "the machine zero of A"),
    ("rotary.turner.turns_low", "A turns from {from} to {to} while the tool is too low (Z{low}): the {what} is {by} mm inside the circle that the {thing} sweeps. Go up to Z{safe} or more before A turns"),
    ("rotary.turner.not_known", "the tool goes to the bar, and the angle of A is not known here: write G0 with the angle, such as G0 A0., before it. The moves up to the next angle are not checked"),
    ("rotary.turner.not_set", "the program cuts before it gives A an angle: A0 is assumed. If A is at another angle when you press start, the cut goes into the wrong side: write G0 A0. before the first cut"),
    ("rotary.turner.not_set_after", "the program cuts before it gives A an angle, and the program before it did not leave the bar at A0: this cut goes into another side than the one shown. Write G0 A0. before the first cut"),
    ("rotary.turner.hits", "T{tool}: the {what} goes into the {thing}, {depth} mm deep at X{x} Y{y} Z{z} (mm, {angle})"),
    ("rotary.turner.past_far_side", "T{tool}: the tip comes out {out} mm below the bar ({angle}), where the chuck, a support or the table can be. If the hole must go through and there is room, allow it with --through {need}"),
];
