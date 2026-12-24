//! What the cycle time (#21) takes for granted or leaves out, in words: nothing that has no time is
//! left out in silence. Provenance: our own code.

use crate::catalog::{t, tr};
use crate::pace::{Clock, Seen};

/// `no_pace` are the feed moves with no feed, `blind` the moves from a place that is not known, and
/// `errors` the errors of the run.
pub(crate) fn notes(clock: &Clock, no_pace: Seen, blind: usize, errors: usize) -> Vec<String> {
    let mut out = Vec::new();
    if errors > 0 {
        out.push(tr!("cycle_time_notes.errors", errors = errors));
    }
    let mut say = |s: Seen, text: fn(usize, usize) -> String| {
        if s.count > 0 {
            out.push(text(s.count, s.first));
        }
    };
    say(no_pace, |count, first| {
        tr!("cycle_time_notes.no_feed", count = count, first = first)
    });
    say(clock.unread_dwells, |count, first| {
        tr!(
            "cycle_time_notes.unread_dwells",
            count = count,
            first = first
        )
    });
    say(clock.whole_feeds, |count, first| {
        tr!("cycle_time_notes.whole_feeds", count = count, first = first)
    });
    say(clock.whole_dwells, |count, first| {
        tr!(
            "cycle_time_notes.whole_dwells",
            count = count,
            first = first
        )
    });
    say(clock.tap_out_open, |count, first| {
        tr!(
            "cycle_time_notes.tap_out_open",
            count = count,
            first = first
        )
    });
    say(clock.pecked, |count, first| {
        tr!("cycle_time_notes.pecked", count = count, first = first)
    });
    say(clock.program_stops, |count, first| {
        tr!(
            "cycle_time_notes.program_stops",
            count = count,
            first = first
        )
    });
    say(clock.same_tool, |count, first| {
        tr!("cycle_time_notes.same_tool", count = count, first = first)
    });
    say(clock.homes, |count, first| {
        tr!("cycle_time_notes.homes", count = count, first = first)
    });
    say(clock.mode_assumed, |count, first| {
        tr!(
            "cycle_time_notes.mode_assumed",
            count = count,
            first = first
        )
    });
    say(clock.unit_assumed, |count, first| {
        tr!(
            "cycle_time_notes.unit_assumed",
            count = count,
            first = first
        )
    });
    if blind > 0 {
        out.push(tr!("cycle_time_notes.blind", count = blind));
    }
    out.push(t("cycle_time_notes.usually_slower").into());
    out
}
