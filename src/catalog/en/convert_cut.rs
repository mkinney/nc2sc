//! The English texts of `convert/src/cut.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("convert.cut.bull", "bull r{radius}"),
    ("convert.cut.drill_assumed", "drill {angle}° assumed"),
    ("convert.cut.drill", "drill {angle}°"),
    ("convert.cut.chamfer", "chamfer {angle}°"),
    ("convert.cut.chamfer_tip", "chamfer {angle}° with a {tip} mm flat tip,"),
    ("convert.cut.tap_pitch", "tap pitch {pitch}"),
    ("convert.cut.thread_mill_pitch", "thread mill pitch {pitch}"),
    ("convert.cut.tool_name", "T{tool} {shape} {diameter} mm"),
    ("convert.cut.size", "{x} x {y} x {z} mm"),
    ("convert.cut.cutting_stock", "Cutting the stock"),
    ("convert.cut.program_larger_mib", "the program is larger than {max_program_bytes} MiB"),
    ("convert.cut.reading_program", "Reading the program"),
    ("convert.cut.no_tool_moves_converter", "{file_name} has no tool moves that the converter can show"),
    ("convert.cut.no_cut_known_tool", "there is no cut with a known tool shape to guess the stock from: give the stock, and a tool table if the program does not describe its tools"),
    ("convert.cut.guess_note", " (guessed)"),
    ("convert.cut.opened_nc2sc_from_read", "Opened by nc2sc {version} from {file_name}, read for a {dialect} control: the cut result simulated on a {stock} stock{guess_note} with a {cell} mm grid, and the toolpath. {errors} errors. A simulation, not a model: check it before you cut."),
    ("convert.cut.cut_short_summary", "Cut short. "),
    ("convert.cut.more_than", "more than "),
    ("convert.cut.operations_moves_errors_warnings", "{short}{file_name} on {dialect}: {more}{operations} operations, {moves} moves, {errors} errors, {warnings} warnings. Simulated on a {stock} stock{guess_note}."),
    ("convert.cut.flat", "flat"),
    ("convert.cut.ball", "ball"),
];
