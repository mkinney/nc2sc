//! The English texts of `src/flow_index.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("flow_index.no_end", "DO{id} on line {line} has no END{id} in its program, so no jump or loop is run"),
    ("flow_index.no_do", "END{id} on line {line} does not end the loop that is open there, so no jump or loop is run"),
    ("flow_index.same_number", "DO{id} on line {line} is inside another loop with the number {id}, so no jump or loop is run"),
    ("flow_index.loop_not_read", "line {line} has a DO or an END that is not read, so no jump or loop is run"),
    ("flow_index.other_program", "line {line} may start another program in a form that is not read, so it is not known where this one ends, and no jump or loop is run: write the O number on a line of its own"),
    ("flow_index.too_many", "the program has more than {most} jumps or loops, the most that are read"),
    ("flow_index.no_block", "no block N{n} is in this program"),
    ("flow_index.twice", "{count} blocks of this program have the number N{n}, so it is not known where the jump goes"),
    ("flow_index.not_first", "N{n} is not the first word of line {line}, or a / stands before it"),
    ("flow_index.into_a_loop", "the jump goes into a loop from outside, which the control does not allow"),
];
