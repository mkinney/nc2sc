//! What leaves the pieces in the sheet on purpose: tabs, and laser cuts that only mark (#25, #26).
//! Provenance: our own rules, from how sheet cutting works in general.

use gcode_sim::catalog::{f3, tr};
use gcode_sim::issue::{Issue, Severity};

use crate::cuts::Cut;
use crate::join::Effect;

/// The text for a cut that stops `metal` mm before its own path, within the user's `--tabs`.
pub fn text(cut: usize, metal: f64) -> String {
    tr!(
        "sheet.tabs.leaves_tab",
        cut = cut,
        wide = f3(metal.max(0.0))
    )
}

/// The issues of the cuts that only mark the sheet, and one note for all of them.
pub fn marks(cuts: &[Cut], effects: &[Effect]) -> Vec<Issue> {
    let mut out = Vec::new();
    let mut list = cuts.iter().zip(effects).enumerate();
    let mut first = None;
    let mut count = 0;
    for (k, (c, e)) in list.by_ref().filter(|(_, (c, _))| c.values.mark) {
        let n = k + 1;
        first = first.or(Some(c.lines[0]));
        count += 1;
        if e.in_loose {
            out.push(Issue {
                line: c.lines[0],
                severity: Severity::Error,
                rule: "cut-after-drop",
                text: tr!("sheet.tabs.marks_loose_piece", n = n),
            });
        } else if e.nothing {
            out.push(Issue {
                line: c.lines[0],
                severity: Severity::Warning,
                rule: "cuts-nothing",
                text: tr!("sheet.tabs.marks_nothing", n = n),
            });
        }
    }
    if let Some(line) = first {
        out.push(Issue {
            line,
            severity: Severity::Note,
            rule: "mark",
            text: tr!("sheet.tabs.runs_mark", count = count),
        });
    }
    out
}
