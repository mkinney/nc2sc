//! The English texts of `src/transform.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("transform.axis_word_may_move", "an axis word that may be a move"),
    ("transform.words_arc", "the words of an arc"),
    ("transform.no_transform", "no transform"),
    ("transform.rotation_g68", "rotation (G68)"),
    ("transform.scaling_g51", "scaling (G51)"),
    ("transform.polar_coordinates_g16", "polar coordinates (G16)"),
    ("transform.give_move_after_g51", "give Z in a move after G51 or G50, before the cycle"),
    ("transform.cycle_scaled_g51_no", "a cycle with Z scaled (G51): no fact gives its levels"),
    ("transform.g91_after_rotation_mirror", "{axis} in G91 after a rotation, mirror or scaling started or ended: the control may go on from another {axis}, so an incremental zero may move it too; give {axis} in a G90 move first"),
    ("transform.incremental_first_move_after", "incremental {axis} in the first move after a rotation, mirror or scaling started or ended: write it in G90"),
    ("transform.axis_open", "after a rotation, mirror or scaling started or ended, it is not known where {axis} is: the control may go on from the {axis} that the program wrote before that, or from the {axis} that gives the place of the tool after it. So this line may go to another place than the one simulated, and an incremental zero may move it too. Before this line, give {axis} in a move in G90: G90 G0 {axis}... with your own value"),
    ("transform.first_move_after_g68", "the first move after G68 needs both X and Y"),
    ("transform.not_first_move_after", "{axis} is not in the first move after a rotation, mirror or scaling started or ended: it is taken to stay where it is"),
    ("transform.no_axis_from_unknown", "with no {axis}, from a position that is not known"),
    ("transform.no_axis_right_after", "with no {axis}, right after a rotation, mirror or scaling ended: no fact says which {axis} the control takes; give {axis}, or move there in G90 first"),
    ("transform.no_axis_while_open", "with no {axis}, whose place is not known since a rotation, mirror or scaling started or ended: no fact says which {axis} the control takes; give {axis} in this block, or before it in a move in G90: G90 G0 {axis}... with your own value"),
    ("transform.no_axis_from_other_offset", "with no {axis}, from a position of another work offset: its centre is not known"),
    ("transform.polar_coordinates_g16_g91", "polar coordinates (G16) in G91 are not simulated"),
    ("transform.first_move_after_g16", "the first move after G16 needs a radius (X) and an angle (Y)"),
    ("transform.arc_first_move_after", "an arc as the first move after a rotation, mirror or scaling started or ended"),
    ("transform.arc_polar_coordinates_g16", "an arc in polar coordinates (G16) needs R, and no I, J or K"),
    ("transform.arc_uneven_scaling_g51", "an arc with uneven scaling (G51) is not simulated"),
    ("transform.mirror", "mirror"),
    ("transform.no_centre_setting_control", "without both X and Y (the centre is then a setting of the control, parameter 2)"),
    ("transform.no_axis_setting_control", "with no {axis} for its centre (it is then work zero or the position of the tool, by a setting of the control, parameter 2): write {axis}"),
];
