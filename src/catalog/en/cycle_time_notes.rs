//! The English texts of `src/cycle_time_notes.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("cycle_time_notes.errors", "Errors in the program: {errors}. What was not simulated has no time here."),
    ("cycle_time_notes.no_feed", "Feed moves with no time: {count}, the first at line {first}. The program gives no feed for them, so the real time is longer."),
    ("cycle_time_notes.unread_dwells", "Dwells with no time: {count}, the first at line {first}. Neither the program nor a fact of the control settles how long they are."),
    ("cycle_time_notes.whole_feeds", "Feed moves whose F has no decimal point: {count}, the first at line {first}. F is taken in whole units; a setting of the control can read it in a smaller unit, and the real time is then much longer."),
    ("cycle_time_notes.whole_dwells", "Dwells whose time has no decimal point: {count}, the first at line {first}. It is taken in seconds; a setting of the control can read it in a smaller unit."),
    ("cycle_time_notes.tap_out_open", "Tapped holes whose way out can be faster: {count}, the first at line {first}. It is timed as the way in, or at the J of an earlier block of the cycle; a setting of the control, or a J that is not read here, can make it faster."),
    ("cycle_time_notes.pecked", "Holes of G73 or G83: {count}, the first at line {first}. Each is timed as one feed: the way out and back of each peck has no time."),
    ("cycle_time_notes.program_stops", "Program stops (M0 or M1): {count}, the first at line {first}. They have no time."),
    ("cycle_time_notes.same_tool", "M6 for the tool that is in the spindle: {count}, the first at line {first}. No time is counted."),
    ("cycle_time_notes.homes", "Blocks that go to a machine position (G28, G30 or G53): {count}, the first at line {first}. That way has no time."),
    ("cycle_time_notes.mode_assumed", "Feed moves before any G93, G94 or G95: {count}, the first at line {first}. F is taken as a feed for each minute."),
    ("cycle_time_notes.unit_assumed", "Feed moves on SINUMERIK: {count}, the first at line {first}. F is taken in the unit of the program; under G70 and G71 a setting of the control can give it another one."),
    ("cycle_time_notes.blind", "Moves from a place that is not known (the start, G28, G30, G53 or a tool change): {count}. Only the part that is known has a time."),
    ("cycle_time_notes.usually_slower", "Acceleration, corners, the start and stop of the spindle, feed limits and overrides are not in the times: the machine is usually slower."),
];
