//! The English texts of `src/subprogram.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("subprogram.subprograms_written_out_often", "the subprograms, written out as often as they run, are larger than {max_program_bytes} MiB, the most that is read: not simulated from here on"),
    ("subprogram.program_ends_inside_no", "the program ends inside {target}: it has no return"),
    ("subprogram.runs_next_program_no", "{target} runs on to the next program: it has no return"),
    ("subprogram.main_program_runs_into", "the main program runs on into O{n}: there is no M30 or M2 before it"),
    ("subprogram.codes_block_subprogram_call", "G codes in the block of a subprogram call are taken to hold in the subprogram: no fact confirms that yet"),
    ("subprogram.call_not_run", "the call is not run: {error}"),
    ("subprogram.m73_subprogram_modes_come", "M73 in a subprogram (the modes come back at its end) not simulated: later moves may be wrong"),
    ("subprogram.m2_m30_inside_no", "M2 or M30 inside {target}: it has no return, and what comes after the call is not run"),
    ("subprogram.m99_word_jump_count", "M99 with a P, L or Q word (a jump or a count) not simulated: taken as a plain return"),
    ("subprogram.m99_inside_two_styles", "M99 inside {target}: the two styles do not mix"),
    ("subprogram.m99_main_program_control", "M99 in the main program: the control may run it again without end; it is simulated once"),
    ("subprogram.comment_word_line_linuxcnc", "a comment on an O-word line: LinuxCNC does not define what it does (p.989)"),
    ("subprogram.inside_not_allowed", "{target} inside {outer}: not allowed"),
    ("subprogram.endsub_return_no_subroutine", "endsub or return with no subroutine of that name open"),
    ("subprogram.subprogram_call", "a subprogram call"),
    ("subprogram.m98_calls_program_own", "M98 calls a program of its own on Haas (96-8210 p.261): the {target} in this program was run, check that the control has the same one"),
    ("subprogram.program_not_read_subprograms", "the program was not read for its subprograms"),
    ("subprogram.m98_program_word_subroutines", "M98 in a program with O-word subroutines: the two styles do not mix"),
    ("subprogram.not_program_file_own", "{target} is not in this program (a file of its own is not read)"),
    ("subprogram.lines_start", "{count} lines start {target}"),
    ("subprogram.calls_itself_would_not", "{target} calls itself, and that would not end"),
    ("subprogram.not_below_call_control", "{target} is not below the call, as the control needs"),
    ("subprogram.not_before_call_control", "{target} is not before the call, as the control needs"),
    ("subprogram.more_subprograms_open_time", "more than {depth} subprograms open at one time"),
    ("subprogram.return_subprogram", "the return of a subprogram"),
];
