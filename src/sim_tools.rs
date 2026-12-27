//! What a run says of its tools: the point angles that were assumed (#54), the holders and flutes that
//! were not given (#17), and the tools that have no shape. Provenance: our own checks.

use std::collections::BTreeMap;

use serde::Serialize;

use crate::catalog::{names, t, tr};
use crate::fixture::Fixture;
use crate::found::Findings;
use crate::interp::Program;
use crate::issue::{Issue, Severity};
use crate::sim::RunSummary;
use crate::tools::{Shape, Tool};

/// The rule of a tool whose comments do not all say the same tool (#54).
const DISAGREE: &str = "tool-comments-disagree";
/// Most tools named one by one under [`DISAGREE`]; the rest are one more line (#54). A bound of
/// the report's size, not of the check: every such tool is an error. With the last line it fits the
/// converter's 20 items of one rule, so that line is not cut there.
pub const MAX_DISAGREE: usize = 19;

/// A tool that takes an assumed point angle (#54).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct AssumedAngle {
    pub tool: u32,
    /// `drill` or `spot drill`.
    pub kind: &'static str,
    pub angle_deg: f64,
}

/// Every tool with an assumed angle, used or not: each tool of the table (`Config::tools`) and each
/// tool of the program's comments that the table does not name, by its effective number: the key
/// it is used under (the table's key, which [`crate::run`] checks is the tool's own number). The
/// fact is the tool's own ([`Tool::assumed`]), so a tool made with an assumed angle
/// (`tools::from_comment`) and given in the table is reported too.
pub fn assumed_angles(prog: &Program, table: &BTreeMap<u32, Tool>) -> Vec<AssumedAngle> {
    let from_comments = (prog.comment_tools.iter()).filter(|(n, _)| !table.contains_key(n));
    let mut all: Vec<(&u32, &Tool)> = table.iter().chain(from_comments).collect();
    all.sort_by_key(|(n, _)| **n);
    let assumed = all
        .into_iter()
        .filter_map(|(&n, t)| match (t.assumed, t.shape) {
            (Some(kind), Shape::Drill(angle_deg)) => Some(AssumedAngle {
                tool: n,
                kind,
                angle_deg,
            }),
            _ => None,
        });
    assumed.collect()
}

/// One warning that names every tool with an assumed angle, grouped by kind and angle.
fn assumed_issue(all: &[AssumedAngle]) -> Option<Issue> {
    let mut groups: BTreeMap<(&str, String), Vec<String>> = BTreeMap::new();
    for a in all {
        let key = (a.kind, format!("{}", a.angle_deg));
        groups.entry(key).or_default().push(format!("T{}", a.tool));
    }
    let said: Vec<String> = (groups.iter())
        .map(|((kind, a), tools)| {
            tr!(
                "sim.degrees",
                kind = names::drill(kind),
                angle = a,
                tools = tools.join(", ")
            )
        })
        .collect();
    (!said.is_empty()).then(|| Issue {
        line: 0,
        severity: Severity::Warning,
        rule: "assumed-angle",
        text: tr!(
            "sim.assumed_point_angle_not",
            tools_take = match all.len() {
                1 => t("sim.tool_takes").to_string(),
                n => tr!("sim.tools_take", count = n),
            },
            angles = said.join("; ")
        ),
    })
}

/// What was not checked, once the user gave a holder, a flute length or a fixture (#17): a used
/// tool without them must not look checked.
pub(crate) fn unchecked(
    prog: &Program,
    table: &BTreeMap<u32, Tool>,
    fixtures: &[Fixture],
    used: &BTreeMap<u32, String>,
    asked: bool,
) -> Vec<Issue> {
    if !asked && fixtures.is_empty() && table.values().all(|t| t.body == Default::default()) {
        return Vec::new();
    }
    let without = |has: fn(&Tool) -> bool| {
        let tools = used.keys().filter(|n| {
            let tool = table.get(n).or_else(|| prog.comment_tools.get(n));
            !tool.is_some_and(has)
        });
        tools.map(|n| format!("T{n}")).collect::<Vec<_>>()
    };
    let holder = without(|t| !t.body.holder.is_empty());
    let flute = without(|t| t.body.flute.is_some());
    [
        (
            "holder-not-checked",
            t("sim.holder_stickout_holder"),
            holder,
        ),
        ("shank-not-checked", t("sim.flute_length_flute"), flute),
    ]
    .into_iter()
    .filter(|(_, _, tools)| !tools.is_empty())
    .map(|(rule, what, tools)| Issue {
        line: 0,
        severity: Severity::Note,
        rule,
        text: tr!(
            "sim.tools_list_gives_no",
            what = what,
            tools = tools.join(", ")
        ),
    })
    .collect()
}

/// The assumed angles, and every tool that has no shape.
pub(crate) fn tools_without_shape(
    prog: &Program,
    table: &BTreeMap<u32, Tool>,
    sum: &RunSummary,
    mut missing: BTreeMap<Option<u32>, usize>,
    issues: &mut Findings,
) {
    issues.extend(assumed_issue(&sum.assumed_angles));
    // A tool with no shape that is in a cycle or a tapping code is an error even when it made no
    // move (a G84 alone): the facts do not all say that such a block moves nothing (#63). So is a
    // cycle with no tool loaded, as the moves before the first tool change are.
    for &t in &prog.cycled_tools {
        let shaped =
            t.is_some_and(|t| table.contains_key(&t) || prog.comment_tools.contains_key(&t));
        if !shaped {
            missing.entry(t).or_insert(0);
        }
    }
    // A tool with no shape from its comments, and why: each finding, when the tool moves or is in
    // a cycle (also a code that made no move: G84 alone, G33.1, G174...). The tools list wins over
    // every comment. At most MAX_DISAGREE tools are named one by one, then one line for the rest.
    let refused = (prog.refused_tools.iter()).filter(|(t, _)| !table.contains_key(t));
    let mut more = Vec::new();
    let mut disagree = 0;
    for (t, r) in refused {
        let n = missing.remove(&Some(*t));
        if n.is_none() && !r.in_cycle {
            continue;
        }
        let n = n.unwrap_or(0);
        for (rule, why) in &r.findings {
            if *rule == DISAGREE {
                disagree += 1;
                if disagree > MAX_DISAGREE {
                    more.push(format!("T{t}"));
                    continue;
                }
            }
            let text = tr!(
                "sim.moves_not_simulated_give",
                why = why,
                moves = n,
                tool = t
            );
            issues.add(rule, Severity::Error, 0, text);
        }
    }
    if !more.is_empty() {
        let text = tr!(
            "sim.more_tools_whose_comments",
            count = more.len(),
            tools = more.join(", ")
        );
        issues.add(DISAGREE, Severity::Error, 0, text);
    }
    for (t, n) in missing {
        let text = match t {
            Some(t) => tr!("sim.no_shape_no_tool", tool = t, moves = n),
            None => tr!("sim.moves_before_first_tool", moves = n),
        };
        issues.add("tool-unknown", Severity::Error, 0, text);
    }
}
