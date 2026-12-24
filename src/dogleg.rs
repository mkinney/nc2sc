//! A rapid in two or three axes that does not go in a straight line (#168): with the same rate on
//! each axis the tool goes at 45 degrees until the shorter distances are done, and then along the
//! axis that is left. That path is looked at beside the straight one, and removes nothing.
//! Provenance: ncfacts and manuals, in our own words; our own geometry. Haas: the axes run on their
//! own (96-8210 p.356, Workbook p.36), and Setting 335 selects straight rapids (p.551). FANUC:
//! parameter 1401 bit 1 (D74F-0210 p.129). A straight or coordinated line: LinuxCNC p.931, PathPilot
//! (KB 1100MX p.5), Mach3Mill p.120. Centroid moves Z apart, up before X and Y and down after them
//! (CNC12 mill manual p.241). The facts of the others do not say.

use std::collections::BTreeSet;

use crate::catalog::{f3, t, tr};
use crate::collision::Checker;
use crate::dexel::Dexel;
use crate::dialect::Control;
use crate::fixture::Fixture;
use crate::interp::Move;
use crate::issue::{Issue, Severity};
use crate::motion::MoveKind;
use crate::sim::{RunSummary, TOUCH_MM};
use crate::tools::Tool;

/// The way of a rapid in more than one axis.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum RapidPath {
    Straight,
    /// A setting of the control decides.
    Setting,
    /// Z goes up before X and Y, and down after them. How X and Y go together is not known.
    ZApart,
    #[default]
    NotKnown,
}

pub(crate) fn rapid_path(c: Control) -> RapidPath {
    match c {
        Control::LinuxCnc | Control::Tormach | Control::Mach3 => RapidPath::Straight,
        Control::Haas | Control::Fanuc => RapidPath::Setting,
        Control::Centroid => RapidPath::ZApart,
        _ => RapidPath::NotKnown,
    }
}

/// The corners of the path from `p0` to `p1` with one rate for all axes, both ends included.
fn corners(p0: [f64; 3], p1: [f64; 3]) -> Vec<[f64; 3]> {
    let d = [0, 1, 2].map(|k| p1[k] - p0[k]);
    let far = d.iter().map(|d| d.abs()).filter(|d| *d > TOUCH_MM);
    let mut done: Vec<f64> = far.collect();
    done.sort_by(f64::total_cmp);
    done.dedup_by(|a, b| *a - *b < TOUCH_MM);
    done.pop();
    let at = |s: f64| [0, 1, 2].map(|k| p0[k] + d[k].signum() * d[k].abs().min(s));
    let mut path = vec![p0];
    path.extend(done.into_iter().map(at));
    path.push(p1);
    path
}

/// As [`corners`], with X and Y at the higher Z of the two ends. With no bend in X and Y there is
/// nothing to look at: this path is never lower than the straight line that is checked already.
fn corners_z_apart(p0: [f64; 3], p1: [f64; 3]) -> Vec<[f64; 3]> {
    let top = p0[2].max(p1[2]);
    let mut path = corners([p0[0], p0[1], top], [p1[0], p1[1], top]);
    if path.len() > 2 {
        path.insert(0, p0);
        path.push(p1);
    }
    path
}

/// The look at the bent rapids of a run.
pub(crate) struct Doglegs<'a> {
    path: RapidPath,
    fixtures: &'a [Fixture],
    /// Below this height something can be in the way.
    above: f64,
    checker: Checker<'a>,
    stock: Vec<Issue>,
    /// The lines that `stock` has.
    lines: BTreeSet<usize>,
}

impl<'a> Doglegs<'a> {
    pub fn new(path: RapidPath, dex: &Dexel, fixtures: &'a [Fixture], above: f64) -> Self {
        Doglegs {
            path,
            fixtures,
            above,
            checker: Checker::new(dex, fixtures),
            stock: Vec::new(),
            lines: BTreeSet::new(),
        }
    }

    /// The work of the shank, the holder and the fixtures, in the units of work.rs; that of the cutter
    /// is in the stock's own.
    pub fn work(&self) -> u64 {
        self.checker.work
    }

    /// Looks at a move before the stock is cut by it. From a place that is not known there is no bent
    /// path to follow, and where the straight line hits already, that is the finding.
    pub fn look(&mut self, m: &Move, tool: &Tool, dex: &mut Dexel) {
        let [Some(x), Some(y), Some(z)] = m.from else {
            return;
        };
        let (p0, p1) = ([x, y, z], m.to);
        if self.path == RapidPath::Straight
            || m.kind != MoveKind::Rapid
            || z.min(p1[2]) >= self.above - TOUCH_MM
        {
            return;
        }
        let path = match self.path {
            RapidPath::ZApart => corners_z_apart(p0, p1),
            _ => corners(p0, p1),
        };
        if path.len() < 3 {
            return;
        }
        let parts = tool.body.parts(tool.radius());
        let hit = |f: &Fixture| !f.hits(tool, &parts, p0, p1).is_empty();
        if dex.meets(tool, p0, p1).depth > TOUCH_MM || self.fixtures.iter().any(hit) {
            return;
        }
        for (q0, q1) in path.iter().zip(&path[1..]) {
            let cut = dex.meets(tool, *q0, *q1);
            if cut.depth > TOUCH_MM && self.lines.insert(m.line) {
                let what = tr!(
                    "dogleg.stock",
                    tool = tool.number,
                    depth = f3(cut.depth),
                    x = f3(cut.at[0]),
                    y = f3(cut.at[1]),
                    z = f3(cut.at[2])
                );
                self.stock.push(issue(self.path, m.line, &what));
            }
            self.checker.pass(dex, tool, *q0, *q1, m.line);
        }
    }

    /// The findings: one for each line and thing in the way.
    pub fn finish(self) -> Vec<Issue> {
        let path = self.path;
        let hits = self.checker.finish(&mut RunSummary::default());
        let hits = hits.into_iter().map(|i| issue(path, i.line, &i.text));
        self.stock.into_iter().chain(hits).collect()
    }
}

fn issue(path: RapidPath, line: usize, what: &str) -> Issue {
    let (severity, why) = match path {
        RapidPath::Setting => (Severity::Error, t("dogleg.setting")),
        RapidPath::ZApart => (Severity::Warning, t("dogleg.z_apart")),
        _ => (Severity::Warning, t("dogleg.not_known")),
    };
    Issue {
        line,
        severity,
        rule: "rapid-dogleg",
        text: tr!("dogleg.bent", why = why, what = what),
    }
}

#[cfg(test)]
mod tests {
    use super::{corners, corners_z_apart};

    #[test]
    fn the_axes_with_the_shorter_way_are_done_first() {
        let z = [0.0; 3];
        assert_eq!(corners(z, [40.0, -20.0, 0.0])[1], [20.0, -20.0, 0.0]);
        let three = corners(z, [40.0, -20.0, 5.0]);
        assert_eq!(three[1..3], [[5.0, -5.0, 5.0], [20.0, -20.0, 5.0]]);
        for straight in [[9.0, 0.0, 0.0], [9.0, -9.0, 0.0], [0.0; 3]] {
            assert_eq!(corners(z, straight).len(), 2, "{straight:?}");
        }
    }

    #[test]
    fn z_apart_goes_up_first_and_down_last() {
        let (low, high) = ([0.0; 3], [40.0, -20.0, 5.0]);
        let up = corners_z_apart(low, high);
        assert_eq!(up[1..3], [[0.0, 0.0, 5.0], [20.0, -20.0, 5.0]]);
        let down = corners_z_apart(high, low);
        assert_eq!(down[2..4], [[20.0, 0.0, 5.0], [0.0, 0.0, 5.0]]);
        assert_eq!(corners_z_apart(low, [40.0, 0.0, 5.0]).len(), 2);
    }
}
