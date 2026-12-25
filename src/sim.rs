//! Runs the interpreted moves over the dexel stock with their tools and reports the moves that
//! cut where they must not: a rapid that removes stock, a cut with the spindle stopped, and a
//! steep feed plunge into stock with a tool that is not a drill, and the tools whose point angle
//! was assumed (#54). The shank, the holder and the fixtures are in collision.rs. Provenance: our own checks.

use std::collections::BTreeMap;

use crate::catalog::{f3, names, t, tr};
use serde::Serialize;

use crate::coarse::Coarse;
use crate::collision::Checker;
use crate::dexel::Dexel;
use crate::fixture::Fixture;
use crate::found::Findings;
use crate::interp::{Move, MoveKind, Program};
use crate::issue::{Issue, Severity};
use crate::thread_check::{Checks, Thread};
use crate::tools::{Shape, Tool};
use crate::work::Watch;
pub use crate::work::run_with_fixtures;

/// A cut shallower than this (mm) is taken as touching, not cutting (float noise of the levels).
pub const TOUCH_MM: f64 = 0.001;

/// The rule of a tool whose comments do not all say the same tool (#54).
const DISAGREE: &str = "tool-comments-disagree";
/// Most tools named one by one under [`DISAGREE`]; the rest are one more line (#54). A bound of
/// the report's size, not of the check: every such tool is an error. With the last line it fits the
/// converter's 20 items of one rule, so that line is not cut there.
pub const MAX_DISAGREE: usize = 19;

/// What the run removed and found.
#[derive(Debug, Clone, Default, Serialize)]
pub struct RunSummary {
    pub moves: usize,
    pub cutting_moves: usize,
    pub removed_mm3: f64,
    pub rapid_into_stock: usize,
    pub feed_plunges: usize,
    pub cut_with_spindle_off: usize,
    /// Program lines where the shank or the holder of a tool goes into stock, or any part of it
    /// into a fixture (#17), once for each tool, part and fixture.
    pub shank_into_stock: usize,
    pub holder_into_stock: usize,
    pub fixture_hits: usize,
    /// Tools the program used, with where their shape came from.
    pub tools: BTreeMap<u32, String>,
    /// Moves not simulated because their tool has no shape.
    pub moves_without_tool: usize,
    /// Every tool with an assumed point angle (#54), in full: the issue lists are cut, this is not.
    pub assumed_angles: Vec<AssumedAngle>,
    /// The threads of the program (#16), the first [`crate::thread_check::MAX_THREADS`] of them.
    pub threads: Vec<Thread>,
    pub threads_count: usize,
    /// What each move of the program met (#21).
    #[serde(skip)]
    pub met: Vec<Met>,
}

/// What a move met on its way.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Met {
    /// No stock, or it only touched it ([`TOUCH_MM`]).
    #[default]
    Air,
    Stock,
    /// Its tool has no shape, so it was not simulated.
    NoShape,
}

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
fn unchecked(
    prog: &Program,
    table: &BTreeMap<u32, Tool>,
    fixtures: &[Fixture],
    used: &BTreeMap<u32, String>,
) -> Vec<Issue> {
    if fixtures.is_empty() && table.values().all(|t| t.body == Default::default()) {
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

impl Program {
    /// The shape of the tool of a move: from the table, or from the program's comments.
    pub fn tool_of<'a>(&'a self, m: &Move, table: &'a BTreeMap<u32, Tool>) -> Option<&'a Tool> {
        let t = m.tool?;
        table.get(&t).or_else(|| self.comment_tools.get(&t))
    }
}

/// Where a move starts: an unknown X or Y is the end's, an unknown Z is above the stock.
pub fn start(m: &Move, top: f64) -> [f64; 3] {
    [
        m.from[0].unwrap_or(m.to[0]),
        m.from[1].unwrap_or(m.to[1]),
        m.from[2].unwrap_or(top.max(m.to[2])),
    ]
}

pub fn run(prog: &Program, table: &BTreeMap<u32, Tool>, dex: &mut Dexel) -> (RunSummary, Findings) {
    run_with_fixtures(prog, table, &[], dex)
}

/// [`run_with_fixtures`], with what can end the run before its last move.
pub fn run_watched(
    prog: &Program,
    table: &BTreeMap<u32, Tool>,
    fixtures: &[Fixture],
    dex: &mut Dexel,
    mut watch: Watch,
) -> (RunSummary, Findings) {
    let mut sum = RunSummary {
        moves: prog.moves.len(),
        met: vec![Met::Air; prog.moves.len()],
        assumed_angles: assumed_angles(prog, table),
        ..RunSummary::default()
    };
    let (mut issues, add) = (Findings::default(), Findings::add);
    let mut missing: BTreeMap<Option<u32>, usize> = BTreeMap::new();
    let mut checker = Checker::new(dex, fixtures);
    // Where a tool of unknown height is taken to be: above the stock and the fixtures.
    let above = fixtures.iter().map(Fixture::top).fold(dex.top, f64::max);
    let mut threads = Checks::new(prog);
    let mut coarse = Coarse::default();
    let mut doglegs = crate::dogleg::Doglegs::new(prog.rapids, dex, fixtures, above);
    for (i, m) in prog.moves.iter().enumerate() {
        let at = (i, prog.moves.len(), m.line);
        let work = dex.work + checker.work + doglegs.work();
        if watch.ends(at, work, &mut issues) {
            break;
        }
        let tool = prog.tool_of(m, table);
        let from = start(m, above);
        let cuts = sum.cutting_moves;
        let threaded = threads.step(i, [from, m.to], tool, dex, &mut sum);
        let Some(tool) = tool else {
            sum.met[i] = Met::NoShape;
            *missing.entry(m.tool).or_insert(0) += 1;
            sum.moves_without_tool += 1;
            continue;
        };
        sum.tools
            .entry(tool.number)
            .or_insert_with(|| tool.origin.clone());
        // Only after a cycle with a repeat count of zero is Z known and X or Y not (`repeat.rs`).
        if let [None, _, Some(z)] | [_, None, Some(z)] = m.from
            && z.min(m.to[2]) < above - TOUCH_MM
        {
            let text = tr!("sim.from_xy_not_known", z = f3(z.min(m.to[2])));
            add(&mut issues, "unknown-xy", Severity::Error, m.line, text);
            continue;
        }
        coarse.see(m.line, [from, m.to], tool, dex);
        doglegs.look(m, tool, dex);
        if threaded {
            // The feed out of a tapped hole follows the feed in, which is the one that counts.
            let out = matches!(tool.shape, Shape::Tap(_))
                && m.cycle
                && i > 0
                && sum.met[i - 1] == Met::Stock;
            if sum.cutting_moves > cuts || (out && m.kind == MoveKind::Feed) {
                sum.met[i] = Met::Stock;
            }
            // A thread removes nothing, but its shank, holder and fixtures are still checked.
            checker.pass(dex, tool, from, m.to, m.line);
            continue;
        }
        dex.proper = m.kind != MoveKind::Rapid && crate::spindle::stopped(m).is_none();
        let (cut, again) = checker.sweep(dex, tool, from, m.to, m.line);
        if cut.depth <= TOUCH_MM {
            sum.removed_mm3 += cut.wall;
            continue;
        }
        sum.met[i] = Met::Stock;
        sum.cutting_moves += 1;
        sum.removed_mm3 += cut.volume - again;
        let what = tr!(
            "sim.removes_mm3_up_deep",
            tool = tool.number,
            volume = f3(cut.volume),
            depth = f3(cut.depth),
            x = f3(cut.at[0]),
            y = f3(cut.at[1]),
            z = f3(cut.at[2])
        );
        if m.kind == MoveKind::Rapid {
            sum.rapid_into_stock += 1;
            add(
                &mut issues,
                "rapid-into-stock",
                Severity::Error,
                m.line,
                tr!("sim.rapid_move_cuts_stock", what = what),
            );
            continue;
        }
        if let Some(why) = crate::spindle::stopped(m) {
            sum.cut_with_spindle_off += 1;
            add(
                &mut issues,
                "cut-spindle-off",
                Severity::Error,
                m.line,
                tr!("sim.cut_spindle_stopped", why = why, what = what),
            );
        } else {
            threads.unsure(m, &what);
        }
        let dz = from[2] - m.to[2];
        let run = (m.to[0] - from[0]).hypot(m.to[1] - from[1]);
        if !m.cycle && !tool.is_drill() && dz > TOUCH_MM && run < dz {
            sum.feed_plunges += 1;
            add(
                &mut issues,
                "feed-plunge",
                Severity::Warning,
                m.line,
                tr!("sim.feed_plunge_steeper_degrees", what = what),
            );
        }
    }
    issues.append(threads.finish());
    issues.extend(coarse.finish(dex.cell));
    issues.extend(doglegs.finish());
    issues.extend(checker.finish(&mut sum));
    issues.extend(unchecked(prog, table, fixtures, &sum.tools));
    let top = if above > dex.top {
        t("sim.fixture_top")
    } else {
        t("sim.stock_top")
    };
    for &(line, z) in &prog.blind_z {
        if z < above {
            let text = tr!("sim.below_xy_not_known", z = f3(z), top = top);
            add(&mut issues, "unknown-xy", Severity::Error, line, text);
        }
    }
    for &(line, z) in &prog.low_home {
        if z < above - TOUCH_MM {
            let text = tr!("sim.goes_machine_position_g28", z = f3(z), top = top);
            add(&mut issues, "low-home-move", Severity::Error, line, text);
        }
    }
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
            add(&mut issues, rule, Severity::Error, 0, text);
        }
    }
    if !more.is_empty() {
        let text = tr!(
            "sim.more_tools_whose_comments",
            count = more.len(),
            tools = more.join(", ")
        );
        add(&mut issues, DISAGREE, Severity::Error, 0, text);
    }
    for (t, n) in missing {
        let text = match t {
            Some(t) => tr!("sim.no_shape_no_tool", tool = t, moves = n),
            None => tr!("sim.moves_before_first_tool", moves = n),
        };
        add(&mut issues, "tool-unknown", Severity::Error, 0, text);
    }
    (sum, issues)
}
