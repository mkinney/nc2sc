//! What leaves the pieces in the sheet on purpose: tabs, and laser cuts that only mark (#25, #26).
//! Provenance: our own rules, from how sheet cutting works in general.

use gcode_sim::issue::{Issue, Severity};

use crate::cuts::Cut;
use crate::join::Effect;

/// The text for a cut that stops `metal` mm before its own path, within the user's `--tabs`.
pub fn text(cut: usize, metal: f64) -> String {
    format!(
        "cut {cut} leaves a tab of {:.3} mm: the piece stays on the sheet, and is not in the list of parts",
        metal.max(0.0)
    )
}

/// The widest gap (mm) that counts as a path that was meant to close: five kerfs, or five times
/// the user's `--tabs` with the kerf beside it. A wider one is an open cut.
pub fn near(kerf: f64, tab: Option<f64>) -> f64 {
    (5.0 * kerf).max(tab.map_or(0.0, |t| 5.0 * t + kerf))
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
                text: format!(
                    "cut {n} marks a piece that earlier cuts already let go: it may have moved or dropped; mark it first"
                ),
            });
        } else if e.nothing {
            out.push(Issue {
                line: c.lines[0],
                severity: Severity::Warning,
                rule: "cuts-nothing",
                text: format!("cut {n} marks nothing: it is off the sheet or on earlier cuts"),
            });
        }
    }
    if let Some(line) = first {
        out.push(Issue {
            line,
            severity: Severity::Note,
            rule: "mark",
            text: format!(
                "{count} runs of the beam are under --cut-power: they mark the sheet and cut no edge"
            ),
        });
    }
    out
}
