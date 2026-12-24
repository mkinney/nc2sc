//! What gcode-sim reports about a program: a line, a severity, a rule id and the text.
//! Provenance: our own types.

use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    /// The program would cut wrong or crash, the control would refuse it, or the simulation
    /// skipped something that can change the cut (so a pass would prove nothing).
    Error,
    /// Worth a look: the program may be fine, or the simulation is less sure here.
    Warning,
    /// An assumption that the simulation made.
    Note,
}

/// One finding, at a line of the program (0 when it is about the whole run).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Issue {
    pub line: usize,
    pub severity: Severity,
    pub rule: &'static str,
    pub text: String,
}

/// The program's moves are in these units.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Units {
    Mm,
    Inch,
}

impl Units {
    /// Millimetres per program unit.
    pub fn scale(self) -> f64 {
        match self {
            Units::Mm => 1.0,
            Units::Inch => 25.4,
        }
    }
}

impl crate::interp::Interp<'_> {
    pub(crate) fn issue(
        &mut self,
        line: usize,
        severity: Severity,
        rule: &'static str,
        text: String,
    ) {
        self.out.issues.push(Issue {
            line,
            severity,
            rule,
            text,
        });
        self.stop_after(line, crate::found::MAX_ERRORS);
    }

    /// Reports `rule` once per run (keyed by rule and text).
    pub(crate) fn note_once(&mut self, line: usize, rule: &'static str, text: String) {
        self.once(line, Severity::Note, rule, text);
    }

    pub(crate) fn once(&mut self, line: usize, sev: Severity, rule: &'static str, text: String) {
        if self.said.insert(format!("{rule}:{text}")) {
            self.issue(line, sev, rule, text);
        }
    }
}
