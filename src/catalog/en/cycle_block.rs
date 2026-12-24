//! The English texts of `src/cycle_block.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("cycle_block.cancels", "G{m} cancels the cycle on FANUC (B-64694EN-2/01 p.{page})"),
    ("cycle_block.may_cancel", "no fact says if G{m} cancels the cycle"),
    ("cycle_block.beside", "G{a} beside G{b}: {why}; the motion of the block is not run"),
    ("cycle_block.r_not_used", "R of G{code} in a block that does not run it (G4, G28, G30 or G53): no fact says how it is read, and it is not used"),
    ("cycle_block.g53_needs", "G53 needs G0 or G1 (LinuxCNC p.954, PathPilot KB 1100MX p.13)"),
    ("cycle_block.whose_axes", "no fact says which of them takes the axis words"),
    ("cycle_block.no_linear", "neither G0 nor G1 is in force: {needs}"),
    ("cycle_block.if_5162", ", if parameter 5162 bit 0 is set (p.296)"),
    ("cycle_block.home_alarm", "G{g} with G{m} in force: alarm PS0044 on FANUC (B-64697EN/01 p.412){set}; write G80 first"),
    ("cycle_block.home_unknown", "G{g} with G{m} in force: no fact says what the control does; write G80 first"),
    ("cycle_block.group_0", "both are in group 0 (KB 1100MX p.4), and PathPilot allows one code of a group in a block (KB 15L p.4)"),
    ("cycle_block.drilled_here", "{code} with no X or Y: {why}; gcode-sim drilled there"),
    ("cycle_block.setting_28", "Haas drills at the present XY only with Setting 28 on (96-8210 p.510)"),
    ("cycle_block.error_linuxcnc", "LinuxCNC gives an error (p.963)"),
    ("cycle_block.error_pathpilot", "PathPilot gives an error (KB 1100MX p.16)"),
    ("cycle_block.may_drill", "no fact says if the control drills on it"),
    ("cycle_block.beside_dwell", "beside G4, with no position for the hole"),
    ("cycle_block.no_xyz", "in a block with no X, Y or Z"),
    ("cycle_block.no_hole", "{code} {no_axis}: {why}; no hole is simulated"),
];
