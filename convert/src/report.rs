//! The report's items: one for each thing the user should know (a limit that changed the run, a
//! guessed stock, the program's errors and warnings). Their sizes are those SolidCraft allows in an
//! importer's loss report (`craft-plugin` `LossReport`, v0.67). Provenance: our own code.

use gcode_sim::catalog::{t, tr};
use gcode_sim::found::Findings;
use gcode_sim::issue::Severity;
use gcode_sim::shown::hides;
use serde_json::{Value, json};

/// At most this many items of one rule; one more item gives the count.
const PER_RULE: usize = 20;
/// The line that names the rest of the tools whose comments disagree is listed, not cut (#54).
const _: () = assert!(gcode_sim::sim::MAX_DISAGREE < PER_RULE);

/// One item: severity (`info`, `degraded`, `dropped`), title, subject, message, code.
pub fn item(severity: &str, title: &str, subject: &str, message: &str, code: &str) -> Value {
    json!({
        "severity": severity,
        "title": clip(title, 120),
        "subject": clip(subject, 256),
        "message": clip(message, 1024),
        "code": clip(code, 128),
    })
}

/// `s` cut to `max` characters, each character that is not shown as itself made a space.
pub fn clip(s: &str, max: usize) -> String {
    let mut out: String = s
        .chars()
        .map(|c| if hides(c) { ' ' } else { c })
        .take(max)
        .collect();
    if s.chars().count() > max && max > 3 {
        out = out.chars().take(max - 3).collect();
        out.push_str("...");
    }
    out
}

/// The program's issues as items: errors are `degraded` (the cut result may be wrong there),
/// warnings and notes `info`; at most [`PER_RULE`] of a rule.
pub fn issue_items(issues: &Findings) -> Vec<Value> {
    let mut out = Vec::new();
    let (first, more) = issues.first(PER_RULE);
    for i in first {
        let (severity, title) = match i.severity {
            Severity::Error => ("degraded", t("convert.report.errors_program")),
            Severity::Warning => ("info", t("convert.report.warnings_about_program")),
            Severity::Note => ("info", t("convert.report.simulation_assumed")),
        };
        let subject = if i.line == 0 {
            t("convert.report.whole_program").to_string()
        } else {
            tr!("convert.report.line", line = i.line)
        };
        out.push(item(severity, title, &subject, &i.text, i.rule));
    }
    for (rule, n) in more {
        let text = if issues.is_by_depth(rule) {
            tr!(
                "convert.report.findings_rule_deepest_listed",
                count = n,
                per_rule = PER_RULE
            )
        } else {
            tr!(
                "convert.report.findings_rule_first_listed",
                count = n,
                per_rule = PER_RULE
            )
        };
        out.push(item(
            "info",
            t("convert.report.findings_not_listed"),
            rule,
            &text,
            rule,
        ));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use gcode_sim::issue::Issue;

    #[test]
    fn long_text_is_clipped() {
        assert_eq!(clip("abcdef", 5), "ab...");
        assert_eq!(clip("a\nb", 5), "a b");
    }

    #[test]
    fn many_issues_of_a_rule_are_counted() {
        let issues: Vec<Issue> = (1..=30)
            .map(|line| Issue {
                line,
                severity: Severity::Warning,
                rule: "feed-plunge",
                text: "x".into(),
            })
            .collect();
        let items = issue_items(&issues.into());
        assert_eq!(items.len(), PER_RULE + 1);
        assert_eq!(items[PER_RULE]["title"], "Findings not listed");
    }
}
