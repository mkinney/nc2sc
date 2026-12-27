//! The English texts of `convert/src/report.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("convert.report.errors_program", "Errors in the program"),
    ("convert.report.warnings_about_program", "Warnings about the program"),
    ("convert.report.simulation_assumed", "What the simulation assumed"),
    ("convert.report.whole_program", "whole program"),
    ("convert.report.line", "line {line}"),
    ("convert.report.findings_rule_first_listed", "{count} findings of this rule; the first {per_rule} are listed"),
    ("convert.report.findings_rule_deepest_listed", "{count} findings of this rule; the {per_rule} deepest are listed"),
    ("convert.report.findings_not_listed", "Findings not listed"),
];
