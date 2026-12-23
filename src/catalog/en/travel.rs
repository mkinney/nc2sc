//! The English texts of `src/travel.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("travel.work_offset_tool_length", "--work-offset and --tool-length need --travel"),
    ("travel.travel_takes_numbers_length", "--travel takes 3 numbers (the length of X, Y and Z) or 6 (the lowest and the highest machine positions)"),
    ("travel.travel_each_axis_needs", "--travel {travel}: each axis needs a travel above 0"),
    ("travel.work_offset_form", "--work-offset `{given}`: write G54=X,Y,Z"),
    ("travel.work_offset_numbers", "--work-offset `{given}`: write G54=X,Y,Z or G54=X,Y"),
    ("travel.work_offset_given_twice", "--work-offset {name} is given twice"),
    ("travel.tool_length_write_t1", "--tool-length `{given}`: write T1=100"),
    ("travel.tool_length_given_twice", "--tool-length T{tool} is given twice"),
    ("travel.work_offset_needs_travel", "--work-offset needs --travel with 6 numbers: from the length alone, it is not known where machine zero is"),
    ("travel.tool_length_needs_work", "--tool-length needs a --work-offset with a Z"),
    ("travel.bad_number", "bad number `{number}` in `{given}`"),
    ("travel.offset_before_first_g15", "the offset before the first G15"),
    ("travel.write_g15_h1_higher", "write G15 H1 or higher before the first move: the control keeps the offset used last"),
    ("travel.give_work_offset", "give --work-offset \"{name}=X,Y,Z\""),
    ("travel.work_offset_use_g54", "work offset `{given}`: use G54 to G59, G59.1 to G59.3, or G54.1 P1 and up (G54 P1 where the control has it); on Okuma G15 H1 to G15 H200"),
];
