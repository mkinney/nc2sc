//! The cut bar against the model, in the bar's own frame (#13). The bar and the model are turned
//! together to each angle that the program cuts at, and to each quarter turn, and compared from above
//! there (`deviation.rs`). A face that was cut at another angle is judged at that angle, where it is a
//! floor; from here it is a wall, known to half a cell. Provenance: our own method.

use std::collections::BTreeMap;

use super::views::{Views, same};
use super::{Setup, ViewReport};
use crate::catalog::tr;
use crate::deviation::{ByLine, Column, Deviation, Region, Worst, compare_columns, worst_lines};
use crate::found::Findings;
use crate::issue::Severity;
use crate::model::Model;

/// The model turned to `deg` of A.
fn turned(v: &Views, model: &Model, deg: f64) -> Result<Model, String> {
    let turn = |t: &[[f64; 3]; 3]| t.map(|p| v.at_angle(deg, p));
    Model::new(model.tris.iter().map(turn).collect())
}

/// How far the model at A0 is out of the bar (mm), at most.
pub(crate) fn outside_bar(v: &Views, model: &Model) -> f64 {
    let ([yc, zc], [a, b]) = (v.setup.line, v.setup.ends);
    let out = |p: &[f64; 3]| {
        let across = v.setup.bar.outside(p[1] - yc, p[2] - zc);
        across.max(a - p[0]).max(p[0] - b)
    };
    let all = model.tris.iter().flatten().map(out);
    all.fold(f64::NEG_INFINITY, f64::max)
}

/// The X between which the part is once the bar is sawn off (#208), and each cut that goes through the
/// model: such a one counts for nothing. The model says on which side of a cut the part is.
fn kept(setup: &Setup, model: &Model, tol: f64) -> ([f64; 2], Vec<f64>) {
    let (mut keep, mut through) = (setup.ends, Vec::new());
    for &x in &setup.cut_off {
        if model.max[0] <= x + tol {
            keep[1] = keep[1].min(x);
        } else if model.min[0] >= x - tol {
            keep[0] = keep[0].max(x);
        } else {
            through.push(x);
        }
    }
    (keep, through)
}

/// [`kept`], with the findings of the X that count for nothing and of what is compared.
pub(crate) fn keep(setup: &Setup, model: &Model, tol: f64, issues: &mut Findings) -> [f64; 2] {
    let (keep, through) = kept(setup, model, tol);
    for x in &through {
        let text = tr!("rotary.run.cut_off_through", x = x);
        issues.add("cut-off-in-part", Severity::Error, 0, text);
    }
    for x in setup
        .cut_off
        .iter()
        .filter(|x| !keep.contains(x) && !through.contains(x))
    {
        let text = tr!("rotary.run.cut_off_unused", x = x);
        issues.add("cut-off-not-used", Severity::Warning, 0, text);
    }
    if keep != setup.ends {
        let text = tr!("rotary.run.compared", from = keep[0], to = keep[1]);
        issues.add("cut-off", Severity::Note, 0, text);
    }
    keep
}

/// Compares from every angle, between the two X of `keep`. A region of another setup counts by its X
/// only: its Y is that of one angle.
pub(crate) fn compare(
    v: &Views,
    model: &Model,
    tol: f64,
    other_setup: &[Region],
    keep: [f64; 2],
) -> Result<(Deviation, Vec<ViewReport>), String> {
    let mut angles: Vec<f64> = v.list.iter().map(|view| view.deg).collect();
    for quarter in [0.0, 90.0, 180.0, 270.0] {
        if !angles.iter().any(|a| same(*a, quarter)) {
            angles.push(quarter);
        }
    }
    angles.sort_by(f64::total_cmp);
    let across = |r: &Region| Region {
        min: [r.min[0], f64::NEG_INFINITY],
        max: [r.max[0], f64::INFINITY],
    };
    let regions: Vec<Region> = other_setup.iter().map(across).collect();
    let mut all = Deviation {
        tolerance_mm: tol,
        resolution_mm: v.cell,
        other_setup: other_setup.to_vec(),
        pass: true,
        ..Deviation::default()
    };
    let (mut over, mut under) = (BTreeMap::new(), BTreeMap::new());
    let mut views = Vec::new();
    for deg in angles {
        let (dex, elsewhere) = v.seen(deg)?;
        let model = turned(v, model, deg)?;
        let how = |k: usize| {
            let x = dex.centre(k % dex.nx, 0).0;
            match (elsewhere[k], dex.line[k]) {
                _ if x < keep[0] || x > keep[1] => Column::Skip,
                (false, _) => Column::Whole,
                (true, 0) => Column::Skip,
                (true, _) => Column::GoneOnly,
            }
        };
        let d = compare_columns(&dex, &model, tol, &regions, how)?;
        let back = |w: &Worst| Worst {
            at_mm: v.at_zero(deg, w.at_mm),
            ..w.clone()
        };
        for (worst, new) in [
            (&mut all.max_overcut, &d.max_overcut),
            (&mut all.max_undercut, &d.max_undercut),
            (&mut all.max_stock_left_uncut, &d.max_stock_left_uncut),
        ] {
            if new.amount_mm > worst.amount_mm {
                *worst = back(new);
            }
        }
        all.columns += d.columns;
        all.overcut_columns += d.overcut_columns;
        all.undercut_columns += d.undercut_columns;
        all.uncut_columns_over_tol += d.uncut_columns_over_tol;
        all.uncut_columns_excluded += d.uncut_columns_excluded;
        all.pass &= d.pass;
        add(&mut over, &d.overcut_by_line);
        add(&mut under, &d.undercut_by_line);
        views.push(ViewReport {
            a_deg: deg,
            cut: dex.line.iter().any(|l| *l != 0),
            max_overcut_mm: d.max_overcut.amount_mm,
            max_undercut_mm: d.max_undercut.amount_mm,
            max_stock_left_uncut_mm: d.max_stock_left_uncut.amount_mm,
            pass: d.pass,
        });
    }
    all.overcut_by_line = worst_lines(over);
    all.undercut_by_line = worst_lines(under);
    Ok((all, views))
}

/// The same cuts pass also when A turns the other way (#208): a level is where the tool was, with metal
/// there or not, so the maps hold for both ways.
pub(crate) fn other_way_passes(
    v: &mut Views,
    model: &Model,
    tol: f64,
    other_setup: &[Region],
    keep: [f64; 2],
) -> Result<bool, String> {
    v.sign = -v.sign;
    let compared = compare(v, model, tol, other_setup, keep);
    v.sign = -v.sign;
    compared.map(|(d, _)| d.pass)
}

fn add(to: &mut BTreeMap<u32, ByLine>, from: &[ByLine]) {
    for b in from {
        let e = to.entry(b.line).or_insert(ByLine {
            line: b.line,
            ..ByLine::default()
        });
        e.columns += b.columns;
        e.max_mm = e.max_mm.max(b.max_mm);
    }
}
