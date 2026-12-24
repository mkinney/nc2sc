//! Places that the tool can go to, by a setting of the control or a rule that no fact gives (#120):
//! an error when one is past the travel, because the program does not show that it stays inside, or
//! a warning when only a doubtful reading of the program takes the tool there.
//! Provenance: our own checks.

use std::collections::BTreeMap;

use super::past::excess;
use super::{AXES, NOISE_MM, Reach};
use crate::catalog::{f3, tr};
use crate::issue::{Issue, Severity};
use crate::travel::Travel;

/// A place, its line, and why the tool can go there.
type Place = (f64, usize, &'static str);
/// The lowest and the highest place, by work offset, axis and tool, as the spans. The doubtful
/// places are apart, so that one of them never hides a nearer place that is sure.
pub(super) type Might = BTreeMap<((usize, usize, u32), Sure), [Place; 2]>;

/// Whether the control goes to a place by the words of the program.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Sure {
    /// Yes, with a setting on that side: past the travel it is an error.
    Yes,
    /// Only in one of two readings, and no fact says which: a warning.
    No,
}

impl Reach {
    /// The axis can go to `v` too (mm, where the transform in force puts it).
    pub(crate) fn may_go(
        &mut self,
        line: usize,
        axis: usize,
        v: f64,
        sure: Sure,
        why: &'static str,
    ) {
        if self.travel.is_none() {
            return;
        }
        let v = v + self.at.delta[axis];
        let tool = if axis == 2 { self.at.tool } else { 0 };
        let key = ((self.at.offset[axis], axis, tool), sure);
        let place = (v, line, why);
        let [low, high] = self.might.entry(key).or_insert([place; 2]);
        if v < low.0 {
            *low = place;
        }
        if v > high.0 {
            *high = place;
        }
    }

    /// The findings for the places that are past a limit, or too far from the program's own.
    pub(super) fn might_issues(&self, travel: &Travel) -> Vec<Issue> {
        let mut issues = Vec::new();
        for ((key, sure), places) in &self.might {
            // The program itself goes to the hole, so the span is there.
            let Some(span) = self.spans.get(key) else {
                continue;
            };
            let &(offset, axis, tool) = key;
            let shift = travel.shift(&self.names[offset], axis, tool);
            let (letter, length) = (AXES[axis], travel.machine().length(axis));
            let extents = [span.max - places[0].0, places[1].0 - span.min];
            for (&(v, line, why), extent) in places.iter().zip(extents) {
                if v >= span.min - NOISE_MM && v <= span.max + NOISE_MM {
                    continue; // the program goes that far itself
                }
                let text = if let Some(shift) = shift {
                    let Some(p) = excess(travel, axis, v + shift) else {
                        continue;
                    };
                    tr!(
                        "reach_might.past_limit",
                        axis = letter,
                        at = f3(p.at),
                        by = f3(p.by),
                        limit = f3(p.limit),
                        why = why
                    )
                } else if extent > length + NOISE_MM {
                    tr!(
                        "reach_might.too_long",
                        axis = letter,
                        at = f3(v),
                        extent = f3(extent),
                        length = f3(length),
                        why = why
                    )
                } else {
                    continue;
                };
                let (severity, text) = match sure {
                    Sure::Yes => (Severity::Error, text),
                    Sure::No => (Severity::Warning, tr!("reach_might.in_doubt", text = text)),
                };
                issues.push(Issue {
                    line,
                    severity,
                    rule: "travel",
                    text,
                });
            }
        }
        issues
    }
}
