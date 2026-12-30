//! What `--format brief` prints. Provenance: our own code.

use std::fmt::Display;

use gcode_sim::Report;
use gcode_sim::catalog::{f3, f4, names, t, tr};
use gcode_sim::cycle_time_text;
use gcode_sim::found::STOPS;
use gcode_sim::issue::Issue;
use gcode_sim::plunges::ToolPlunges;
use gcode_sim::rotary::{BarReport, ViewReport};
use gcode_sim::sim::RunSummary;

/// The whole run passes: the simulation, and the rebuilt model when one was asked for.
pub fn passes(r: &Report) -> bool {
    r.pass && r.rebuild.as_ref().is_none_or(|b| b.matches)
}

/// The run's verdict for the brief output: PASS only when the whole run passes, else what failed
/// it (#43). With `--rebuild`, a model that is not the whole cut fails the run too (#75).
fn verdict(r: &Report) -> String {
    if passes(r) {
        return with_turns(r, t("main.pass").into());
    }
    let mut why = Vec::new();
    match r.errors {
        0 => {}
        1 => why.push(t("main.error").to_string()),
        n => why.push(tr!("main.errors", count = n)),
    }
    if r.deviation.as_ref().is_some_and(|d| !d.pass) {
        why.push(t("main.out_tolerance").into());
    }
    if r.rebuild.as_ref().is_some_and(|b| !b.matches) {
        why.push(t("main.rebuilt_model_differs").into());
    }
    let said = if why.is_empty() {
        t("main.fail_only").into()
    } else {
        tr!("main.fail", why = why.join(", "))
    };
    with_turns(r, said)
}

/// The verdict of a bar names the turns of A whose room was not judged (#207).
fn with_turns(r: &Report, verdict: String) -> String {
    match &r.bar {
        Some(b) if b.turns_not_judged > 0 => tr!(
            "main_brief.turns_not_judged",
            verdict = verdict,
            count = b.turns_not_judged,
            turns = b.turns
        ),
        _ => verdict,
    }
}

/// A line, with its program when that is an earlier one on the bar (#208).
fn line_of(line: impl Display, program: &Option<String>) -> String {
    match program {
        Some(p) => tr!("main_brief.line_of", line = line, program = p),
        None => line.to_string(),
    }
}

/// The counts of each program on the bar before this one, and those of this one alone (#208).
fn before(r: &Report) -> (String, usize, usize) {
    let (mut out, mut errors, mut warnings) = (String::new(), r.errors, r.warnings);
    for b in r.bar.iter().flat_map(|b| &b.before) {
        out += &counts(&b.program, b.errors, b.warnings, &b.run);
        errors -= b.errors;
        warnings -= b.warnings;
    }
    (out, errors, warnings)
}

fn counts(program: &str, errors: usize, warnings: usize, run: &RunSummary) -> String {
    tr!(
        "main.counts",
        program = program,
        errors = errors,
        warnings = warnings,
        rapid_into_stock = run.rapid_into_stock,
        feed_plunges = run.feed_plunges
    ) + "\n"
}

/// The turns of A, and the least room at one.
fn turns(b: &BarReport) -> String {
    let judged = b.turns - b.turns_not_judged;
    let room = match (b.least_turn_room_mm, b.least_turn_room_line) {
        (Some(room), Some(line)) => tr!(
            "main_brief.least_room",
            room = f3(room),
            line = line_of(line, &b.least_turn_room_program)
        ),
        _ => String::new(),
    };
    tr!(
        "main_brief.turns",
        turns = b.turns,
        judged = judged,
        room = room
    )
}

/// The comparison by angle (#208).
fn by_angle(b: &BarReport) -> String {
    let row = |v: &ViewReport| {
        tr!(
            "main_brief.angle",
            angle = v.a_deg,
            cut = if v.cut {
                t("main_brief.cut")
            } else {
                t("main_brief.not_cut")
            },
            over = f4(v.max_overcut_mm),
            under = f4(v.max_undercut_mm),
            left = f4(v.max_stock_left_uncut_mm),
            result = if v.pass {
                t("main.within_tolerance")
            } else {
                t("main.out_tolerance")
            }
        ) + "\n"
    };
    b.views.iter().map(row).collect()
}

/// The findings, with one for the feed plunges of each tool (#208).
fn findings(r: &Report) -> Vec<Issue> {
    let others = r.issues.iter().filter(|i| i.rule != "feed-plunge");
    let plunges = r.run.plunges.iter().map(ToolPlunges::issue);
    let mut all: Vec<Issue> = others.cloned().chain(plunges).collect();
    // The notes of a cut list stay at its end.
    all.sort_by_key(|i| (i.severity, i.line));
    all
}

/// The counts, the deviation, the time when `time` asks for it, the first findings and the verdict.
pub fn text(r: &Report, time: bool) -> String {
    let (mut out, errors, warnings) = before(r);
    out += &counts(&r.program, errors, warnings, &r.run);
    if let Some(d) = &r.deviation {
        out += &tr!(
            "main.deviation_line",
            tolerance_mm = d.tolerance_mm,
            resolution_mm = d.resolution_mm,
            over = f4(d.max_overcut.amount_mm),
            over_line = line_of(d.max_overcut.line, &d.max_overcut.program),
            under = f4(d.max_undercut.amount_mm),
            under_line = line_of(d.max_undercut.line, &d.max_undercut.program),
            left = f4(d.max_stock_left_uncut.amount_mm),
            uncut_columns_over_tol = d.uncut_columns_over_tol,
            uncut_columns_excluded = d.uncut_columns_excluded,
            result = if d.pass {
                t("main.within_tolerance")
            } else {
                t("main.out_tolerance")
            }
        );
        out.push('\n');
    }
    if let Some(b) = &r.bar {
        out += &by_angle(b);
    }
    if let Some(b) = &r.rebuild {
        out += &b.brief();
        out.push('\n');
    }
    if let Some(t) = r.time.as_ref().filter(|_| time) {
        out += &cycle_time_text::text(t);
    }
    // An assumed angle is never cut (#54), nor is the error of a run that ended early: they come
    // first, then the first 20 other findings.
    // So do the way that A turns and a chuck that was not checked (#13).
    const FIRST: [&str; 5] = [
        "assumed-angle",
        "a-direction",
        "a-direction-not-proven",
        "chuck-not-checked",
        "cut-off",
    ];
    let always = |i: &&Issue| FIRST.contains(&i.rule) || STOPS.contains(&i.rule);
    let all = findings(r);
    let (first, rest): (Vec<_>, Vec<_>) = all.iter().partition(always);
    for i in first.into_iter().chain(rest.into_iter().take(20)) {
        out += &tr!(
            "main.issue_line",
            line = i.line,
            severity = names::severity(i.severity),
            rule = i.rule,
            text = i.text
        );
        out.push('\n');
    }
    if let Some(b) = &r.bar {
        out += &turns(b);
        out.push('\n');
    }
    out += &tr!("main.verdict", verdict = verdict(r));
    out.push('\n');
    out
}
