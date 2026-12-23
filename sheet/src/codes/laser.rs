//! Laser cutters: Grbl v1.1 in laser mode (#25).
//! Provenance: ncfacts claims (`data/ncfacts/grbl.jsonl`, page-checked) and the page "Grbl v1.1
//! Laser Mode" of the public wiki of github.com/gnea/grbl; the order of the items of a block from
//! NIST RS274NGC v3 (NISTIR 6556, public). In our own words.

use gcode_sim::catalog::{t, tr};
use gcode_sim::dialect::Dialect;

use super::{Act, Process, Table};

const WIKI: &str = "Grbl v1.1 wiki (github.com/gnea/grbl)";

pub(super) fn grbl() -> Result<Table, String> {
    let grbl = Dialect::by_name("grbl")?;
    let mut sources = vec![
        tr!("sheet.codes.laser.g0_puts_out", wiki = WIKI),
        tr!("sheet.codes.laser.m3_burns_standing", wiki = WIKI),
        tr!("sheet.codes.laser.m4_burns_moving", wiki = WIKI),
        tr!("sheet.codes.laser.m2_m30_defaults", wiki = WIKI),
        t("sheet.codes.laser.order_of_block").into(),
        t("sheet.codes.laser.mode_taken_on").into(),
    ];
    sources.extend(grbl.sources);
    Ok(Table {
        name: "grbl-laser",
        process: Process::Laser,
        acts: &[
            (('M', 30), Act::BeamSteady),
            (('M', 40), Act::BeamMoving),
            (('M', 50), Act::BeamOff),
        ],
        stated: Vec::new(),
        // Grbl's own list of codes is checked block by block (`read/beam.rs`).
        lacks: &[],
        arc_needs_end: true,
        arc_radius_rule: grbl.arc_radius_rule,
        sources,
    })
}
