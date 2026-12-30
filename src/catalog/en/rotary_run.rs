//! The English texts of `src/rotary/run.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("rotary.run.nose_needs_holder", "--spindle-nose needs a tool with stickout= and holder= in the tools list: the nose is above the holder"),
    ("rotary.run.direction", "at A90 the side that was at the {side} is on top ({source}). Before the first run, turn A to 90 with the tool far away and look: if the other side is on top, this report is for another part"),
    ("rotary.run.fits_both_ways", "the model does not prove which way A turns: with A turning the other way, the part passes the comparison too. Only the look at the machine shows whether --a90-top is right"),
    ("rotary.run.front", "front (Y-)"),
    ("rotary.run.back", "back (Y+)"),
    ("rotary.run.no_chuck", "the chuck was not checked, because it was not given (--chuck <diameter>,<X of its front face>): the tool or the holder can hit it"),
    ("rotary.run.no_nose", "the spindle nose was not checked, because it was not given (--spindle-nose <diameter>)"),
    ("rotary.run.offsets", "the program uses more than one work offset ({offsets}): the line of A is given for one, so the sides would not fit together. Not simulated yet"),
    ("rotary.run.model_outside", "the model at A0 is up to {by} mm outside of the bar: check --bar, --bar-x, --a-line and --model-offset"),
    ("rotary.run.in_program", " (in {program})"),
    ("rotary.run.cut_off_needs_model", "--cut-off needs --model: it says which part of the bar is compared with the model, and changes nothing else"),
    ("rotary.run.cut_off_through", "the model is on both sides of X{x} (--cut-off): the saw would go through the part, so this X is not used. Check --cut-off and --model-offset"),
    ("rotary.run.cut_off_idle", "X{x} (--cut-off) changes nothing: the other X is on the same side of the model, and not further from it. Two of them are for a part between two saw cuts: check --cut-off and --model-offset"),
    ("rotary.run.compared", "the model is compared from X{from} to X{to} only: you said that the bar is sawn off there later (--cut-off). The chuck, the holder and the rapids are checked on the whole bar"),
    ("rotary.run.axes", "3 axes and an A axis that only turns between cuts, with an upright tool: one height map for each angle, so no undercut at an angle, no T-slot or side cutter. A feed move that turns A, and B, C, U, V, W, are errors"),
    ("rotary.run.walls", "a face that was cut at another angle is known to within half a cell: a rapid nearer to it than that can be reported, or missed"),
    ("rotary.run.ends", "the end faces of the bar are compared only where they are seen from above, and the model with the bar from the angles of the program and from A0, A90, A180 and A270"),
    ("rotary.run.heights", "the height of the tool at each turn of A is worked out from the program, and at a machine position from --travel, --work-offset and --tool-length; where it is not known, the turn is the warning a-turn-not-judged. When no program on the bar has a G43, a tool is taken as set by hand, until a second tool comes in its program"),
    ("rotary.run.turning", "the time of the turns is not in the cycle time; the brake of A, its play, and a bar that runs out or bends are not checked"),
    ("rotary.run.round_chuck", "the chuck and the tailstock are cylinders about the line of A: jaws that stand out further must be in the diameter that you give"),
];
