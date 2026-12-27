//! The English texts of `src/words.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("words.unit_assumed", "no {codes} before the first move: {units} assumed (--units)"),
    ("words.mm_assumed", "no {codes} before the first move and no --units: mm assumed"),
    ("words.not_simulated", "{what} in `{raw}`: not simulated"),
    ("words.axis_word_not_simulated", "{letter} axis word `{raw}` is not simulated (3 axes only)"),
    ("words.a_axis_word", "A axis word `{raw}` is not simulated in a run with 3 axes. A bar that A turns between cuts is simulated on the command line with --bar; the web page and the plugin cannot do that yet"),
    ("words.may_work_offset_dwell", "the P may be of the work offset or of the dwell, cycle, call, scaling (G51), contour control (G8) or smoothing (G64) in the same block, so the travel is not checked for sure: write the work offset in a block of its own"),
    ("words.subprogram_call_return_m97", "subprogram call or return (M97/M98/M99/M198) not simulated"),
    ("words.m72_restore_modal_state", "M72 (restore modal state) not simulated: later moves may be wrong"),
    ("words.incremental_from_unknown_position", "incremental {axis} from an unknown position"),
    ("words.not_ncfacts", "{letter}{code} is not in the ncfacts of {facts_id}"),
    ("words.arc_starts_another_work", "the arc starts at a {axis} of another work offset, so its path is not known and its travel is not checked: move {axis} in the new work offset before the arc"),
    ("words.no_decimal_point_may", "no decimal point in {words}: {control} may read it in the smallest unit (0.001 mm or 0.0001 inch), gcode-sim took whole units; write the decimal point"),
    ("words.dwell_block_g4_not", "Y or Z in a dwell block (G4): not simulated, it may move the tool"),
    ("words.g4_another_code_block", "G4 with another G code in its block: mach4 does not allow it (p.17), and gcode-sim runs no move of it"),
];
