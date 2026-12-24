//! The English texts of `src/sim.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("sim.degrees", "{kind} {angle} degrees: {tools}"),
    ("sim.assumed_point_angle_not", "{tools_take} an assumed point angle (not one that the program or the tools list states; set the angle in the tools list if it is different). {angles}."),
    ("sim.holder_stickout_holder", "holder (stickout= and holder=)"),
    ("sim.flute_length_flute", "flute length (flute=)"),
    ("sim.tools_list_gives_no", "the tools list gives no {what}, so it is not checked, for: {tools}"),
    ("sim.removes_mm3_up_deep", "T{tool} removes {volume} mm3, up to {depth} mm deep at X{x} Y{y} Z{z} (mm)"),
    ("sim.rapid_move_cuts_stock", "rapid move cuts stock: {what}"),
    ("sim.cut_spindle_stopped", "cut with the spindle stopped{why}: {what}"),
    ("sim.feed_plunge_steeper_degrees", "feed plunge (steeper than 45 degrees) into stock: {what}"),
    ("sim.fixture_top", "fixture top"),
    ("sim.stock_top", "stock top"),
    ("sim.below_xy_not_known", "Z{z} (below the {top}) at an XY that is not known (after G28, G30, G53 or a cycle with a repeat count of zero): not simulated"),
    ("sim.from_xy_not_known", "a move at Z{z} (below the top of the stock and the fixtures) from an XY that is not known: no fact says if the tool goes to the X and Y of a cycle with a repeat count of zero; not simulated"),
    ("sim.goes_machine_position_g28", "X or Y goes to a machine position (G28, G30 or G53) with Z at {z}, below the {top}: the tool may go through the part; raise Z in a block before it"),
    ("sim.moves_not_simulated_give", "{why} Its {moves} moves are not simulated. Give T{tool} in the tools list."),
    ("sim.more_tools_whose_comments", "and {count} more tools whose comments cannot all be read as the same tool, none simulated: {tools}."),
    ("sim.no_shape_no_tool", "T{tool} has no shape (no tool table entry and no usable tool comment): its {moves} moves are not simulated"),
    ("sim.moves_before_first_tool", "{moves} moves before the first tool change are not simulated"),
    ("sim.tool_takes", "1 tool takes"),
    ("sim.tools_take", "{count} tools take"),
];
