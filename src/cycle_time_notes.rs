//! What the cycle time (#21) takes for granted or leaves out, in words: nothing that has no time is
//! left out in silence. Provenance: our own code.

use crate::pace::{Clock, Seen};

/// `no_pace` are the feed moves with no feed, `blind` the moves from a place that is not known, and
/// `errors` the errors of the run.
pub(crate) fn notes(clock: &Clock, no_pace: Seen, blind: usize, errors: usize) -> Vec<String> {
    let mut out = Vec::new();
    if errors > 0 {
        out.push(format!(
            "Errors in the program: {errors}. What was not simulated has no time here."
        ));
    }
    let mut say = |s: Seen, what: &str, why: &str| {
        if s.count > 0 {
            let (n, first) = (s.count, s.first);
            out.push(format!("{what}: {n}, the first at line {first}. {why}"));
        }
    };
    let rows = [
        (
            no_pace,
            "Feed moves with no time",
            "The program gives no feed for them, so the real time is longer.",
        ),
        (
            clock.unread_dwells,
            "Dwells with no time",
            "Neither the program nor a fact of the control settles how long they are.",
        ),
        (
            clock.whole_feeds,
            "Feed moves whose F has no decimal point",
            "F is taken in whole units; a setting of the control can read it in a smaller unit, and the real time is then much longer.",
        ),
        (
            clock.whole_dwells,
            "Dwells whose time has no decimal point",
            "It is taken in seconds; a setting of the control can read it in a smaller unit.",
        ),
        (
            clock.tap_out_open,
            "Tapped holes whose way out can be faster",
            "It is timed as the way in, or at the J of an earlier block of the cycle; a setting of the control, or a J that is not read here, can make it faster.",
        ),
        (
            clock.pecked,
            "Holes of G73 or G83",
            "Each is timed as one feed: the way out and back of each peck has no time.",
        ),
        (
            clock.program_stops,
            "Program stops (M0 or M1)",
            "They have no time.",
        ),
        (
            clock.same_tool,
            "M6 for the tool that is in the spindle",
            "No time is counted.",
        ),
        (
            clock.homes,
            "Blocks that go to a machine position (G28, G30 or G53)",
            "That way has no time.",
        ),
        (
            clock.mode_assumed,
            "Feed moves before any G93, G94 or G95",
            "F is taken as a feed for each minute.",
        ),
        (
            clock.unit_assumed,
            "Feed moves on SINUMERIK",
            "F is taken in the unit of the program; under G70 and G71 a setting of the control can give it another one.",
        ),
    ];
    for (seen, what, why) in rows {
        say(seen, what, why);
    }
    if blind > 0 {
        out.push(format!(
                "Moves from a place that is not known (the start, G28, G30, G53 or a tool change): {}. Only the part that is known has a time.",
                blind
            ));
    }
    out.push("Acceleration, corners, the start and stop of the spindle, feed limits and overrides are not in the times: the machine is usually slower.".into());
    out
}
