//! The English texts of `src/calls.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("calls.fanuc_america_setup_programming", "FANUC America Setup, Programming and Machining D74F-0210-PB11/02.1 p.166-167: M98 P with L, or P with the repeat count before a four-digit number; up to 5 levels"),
    ("calls.haas_mill_operator_manual", "Haas Mill Operator's Manual, Next Generation Control, 96-8210 p.486: M97 runs from block N in the same program, M98 a program O; L is 1 to 99 (p.345: 9 levels, given for G65); Haas Mill Programming Workbook p.32: P is up to 99999"),
    ("calls.linuxcnc_documentation_pdf_p_989", "LinuxCNC Documentation (PDF) p.989-991: O-word sub, call and return, up to 10 levels, each number defined once; M98 P L calls a program O below it, L0 skips it; the two styles do not mix"),
    ("calls.tormach_knowledge_base_programming", "Tormach Knowledge Base: Programming - 15L p.17 and PathPilot Post Processor Guidelines p.8: M98 P (or O) with L or Q, before the subprogram, which is an O number or an O-word sub and ends with M99; Programming - 1100MX p.25-26: a label is unique and has up to five digits, 10 levels"),
    ("calls.centroid_cnc12_milling_machine", "Centroid CNC12 Milling Machine Operators Manual p.286: M98 P9100 to P9999, L0 skips the call; T-Series manual p.35: a subprogram in the program is before its call, up to 20 levels"),
    ("calls.more_word", "more than one {letter} word"),
    ("calls.not_whole_number_up", "`{raw}` is not a whole number up to {max_number}"),
    ("calls.calls_not_simulated", "calls are not simulated for {control}"),
    ("calls.m97_call_haas_only", "M97 is a call on Haas only"),
    ("calls.call_file_not_simulated", "a call to a file is not simulated"),
    ("calls.another_code_block_call", "another M code in the block of a call: the order is not known"),
    ("calls.block_call_order_not", "`{raw}` in the block of a call: the order is not known, write it on its own line"),
    ("calls.p_and_o", "P and O"),
    ("calls.l_and_q", "L and Q"),
    ("calls.both_block_call", "both {pair} in the block of a call"),
    ("calls.no_word_number_call", "no P word with the number to call"),
    ("calls.more_four_digits_called", "P has more than four digits and there is an L: what is called depends on the program format of the control"),
    ("calls.number_call", "the number to call is 0"),
    ("calls.more_most_control_takes", "P{n} is more than {haas_max_number}, the most that the control takes"),
    ("calls.repeat_count_not_facts", "a repeat count of {repeats} is not in the facts"),
    ("calls.not_9100_to_9999", "P{n} is not 9100 to 9999"),
    ("calls.program_calls_more_subprograms", "the program calls more than {max_called} subprograms, the most that are read"),
];
