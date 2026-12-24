//! The steps of a run that a wire EDM program has for itself: its reader, and what its passes do.
//! Provenance: our own code.

use gcode_sim::issue::Issue;

use super::codes::Codes;
use super::{Wired, check, closing, look, not_a_wire, sort};
use crate::Config;
use crate::codes::Table;
use crate::cuts::Cut;
use crate::field::Field;
use crate::held::Held;
use crate::join::{Effect, Join};
use crate::judge::{note_freed, parts};
use crate::pieces::Piece;
use crate::read::Read;
use crate::travel::{self, Dry};

/// Reads the program with the reader of its control.
pub(crate) fn read(
    program: &str,
    table: &Table,
    cfg: &Config,
) -> Result<(Read, Option<Wired>), String> {
    if let Some(w) = Codes::by_name(table.name) {
        let rule = table.arc_radius_rule;
        let (read, wired) = super::read::read(program, w, rule, &cfg.wire, cfg.kerf);
        return Ok((read, Some(wired)));
    }
    if !cfg.wire.is_empty() {
        return Err(not_a_wire(table.name));
    }
    let read = crate::read::read(program, table, cfg.kerf, cfg.process.cut_power);
    Ok((read, None))
}

/// What each pass does, and what is wrong with it. `fits`: the offset could be put on each path.
/// `points`: a piece of fewer points of the grid is dust.
pub(crate) fn judge(
    field: &Field,
    mut join: Join,
    pieces: &mut Vec<Piece>,
    (cuts, dry): (&[Cut], &[Dry]),
    wired: &Wired,
    (cfg, fits): (&Config, bool),
    points: u32,
) -> (Vec<Effect>, Vec<Issue>) {
    sort::sort(field, &mut join, pieces, cuts, wired);
    let loose_at = look::loose_at(field, &mut join, pieces);
    let loose_at: Vec<_> = loose_at.iter().map(|m| m.map(|m| m.stop)).collect();
    let seen = look::look(field, &mut join, pieces, cuts, wired);
    let roots: Vec<u32> = pieces.iter().map(|p| p.root).collect();
    let mut effects = join.undo(field, cuts, &roots, &parts(pieces), points);
    closing::settle(&mut effects, cuts, field.cell(), points);
    note_freed(pieces, &effects);
    let mut issues = travel::check(dry, cuts, &effects, &Held::default(), false);
    issues.extend(check::check(
        field,
        &check::Case {
            cuts,
            wired,
            seen: &seen,
            effects: &effects,
            pieces,
            loose_at: &loose_at,
            fresh: &field.marks.fresh,
            sheet: &field.sheet,
            sheet_given: cfg.sheet.is_some(),
            offset_path: cfg.offset_path,
            fits,
        },
    ));
    (effects, issues)
}
