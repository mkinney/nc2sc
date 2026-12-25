//! What the cuts of a plasma, a laser or a waterjet program do to the pieces, and the checks of them;
//! a wire EDM program has its own in `wire/run.rs`. Provenance: our own code.

use gcode_sim::catalog::{f3, tr};
use gcode_sim::issue::{Issue, Severity};

use crate::Config;
use crate::beside;
use crate::checks;
use crate::cuts::Cut;
use crate::field::Field;
use crate::held::{self, Held};
use crate::join::{Effect, Join};
use crate::pieces::{self, Kind, Piece};
use crate::travel::{self, Dry};

/// The parts among the pieces, as the join knows them.
pub(crate) fn parts(pieces: &[Piece]) -> Vec<u32> {
    let parts = pieces.iter().filter(|p| p.kind == Kind::Part);
    parts.map(|p| p.root).collect()
}

/// Notes with each piece the cut that let it go.
pub(crate) fn note_freed(pieces: &mut [Piece], effects: &[Effect]) {
    for (k, e) in effects.iter().enumerate() {
        for p in pieces.iter_mut().filter(|p| p.kind != Kind::Sheet) {
            if e.frees.contains(&p.root) {
                p.freed_by_cut = Some(k + 1);
            }
        }
    }
}

/// What each cut of a plasma, a laser or a waterjet does, and what is wrong with it. `dust`: a
/// smaller area (mm2) is no piece; `points` is the same in points of the grid.
pub(crate) fn judge(
    field: &Field,
    mut join: Join,
    pieces: &mut [Piece],
    (cuts, dry): (&[Cut], &[Dry]),
    (cfg, laser): (&Config, bool),
    dust: f64,
    points: u32,
) -> Result<(Vec<Effect>, Vec<Issue>), String> {
    let roots: Vec<u32> = pieces.iter().map(|p| p.root).collect();
    let undo = |join: Join, parts: &[u32]| join.undo(field, cuts, &roots, parts, points);
    let mut effects = undo(join.clone(), &parts(pieces));
    let places = &cfg.process.may_stay[..];
    let mut beside = beside::look(field, &mut join, pieces, cuts, &effects, places);
    let mut held = Held::default();
    if let Some(tab) = cfg.process.tabs
        && let Some(mut c) = held::close(field, cuts, &effects, tab, (dust, points))?
    {
        beside = beside::look(&c.field, &mut c.join, &c.pieces, cuts, &c.effects, places);
        if c.sort(pieces) {
            effects = undo(Join::new(field), &parts(pieces));
            pieces::name(pieces);
        }
        held = c.held;
    }
    note_freed(pieces, &effects);
    let mut issues = travel::check(dry, cuts, &effects, &held, laser);
    issues.extend(checks::check(
        cuts,
        &beside,
        &effects,
        pieces,
        field,
        (cfg.offset_path, places),
        &held,
    ));
    // A place that lets nothing stay is a slip: a wrong coordinate, or a program that changed.
    for (k, p) in places.iter().enumerate() {
        if beside.iter().all(|b| !b.scrap.contains_key(&k)) {
            let [x, y] = p.map(f3);
            issues.push(Issue {
                line: 0,
                severity: Severity::Warning,
                rule: "may-stay",
                text: tr!("sheet.judge.may_stay_unused", x = x, y = y),
            });
        }
    }
    Ok((effects, issues))
}
