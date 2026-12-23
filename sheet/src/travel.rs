//! Feed moves with the cutting off. Most are a cut that was forgotten, an error. A laser program can
//! also go to the next contour with G1 under M5: it is slow, and nothing is wrong with the parts.
//! Provenance: our own rules, from how sheet cutting works in general.

use gcode_sim::issue::{Issue, Severity};

use crate::cuts::Cut;
use crate::held::Held;
use crate::join::Effect;

/// Feed moves in a row with the cutting off.
#[derive(Debug, Clone, PartialEq)]
pub struct Dry {
    /// The first and the last program line.
    pub lines: [usize; 2],
    pub moves: usize,
    /// One of the moves is an arc.
    pub arc: bool,
    /// The cuts just before and just after them, with no rapid between.
    pub beside: [Option<usize>; 2],
}

impl Dry {
    /// One or two straight moves to or from a contour that is whole: no side of a contour is
    /// missing there, and two moves go round nothing.
    fn is_travel(&self, whole: impl Fn(usize) -> bool) -> bool {
        let mut beside = self.beside.iter().flatten().peekable();
        self.moves <= 2 && !self.arc && beside.peek().is_some() && beside.all(|k| whole(*k))
    }
}

/// The lines `first` to `last`, as text.
fn span([first, last]: [usize; 2]) -> String {
    if first == last {
        format!("line {first}")
    } else {
        format!("lines {first} to {last}")
    }
}

/// An issue for each of the runs. `laser`: a way to another contour is only a warning.
pub fn check(
    dry: &[Dry],
    cuts: &[Cut],
    effects: &[Effect],
    held: &Held,
    laser: bool,
) -> Vec<Issue> {
    let whole = |k: usize| {
        effects.get(k).is_some_and(|e| e.parts)
            || cuts.get(k).is_some_and(|c| c.values.mark)
            || held.own.contains_key(&k)
            || held.linked.contains(&k)
    };
    let issue = |d: &Dry| {
        let (severity, end) = if laser && d.is_travel(whole) {
            (
                Severity::Warning,
                "taken as a slow way to or from a contour (G0 is faster)",
            )
        } else {
            (Severity::Error, "nothing is cut")
        };
        Issue {
            line: d.lines[0],
            severity,
            rule: "feed-with-head-off",
            text: format!("feed moves with the cutting off ({}): {end}", span(d.lines)),
        }
    };
    dry.iter().map(issue).collect()
}
