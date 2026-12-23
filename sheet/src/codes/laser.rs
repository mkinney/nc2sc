//! Laser cutters: Grbl v1.1 in laser mode (#25).
//! Provenance: ncfacts claims (`data/ncfacts/grbl.jsonl`, page-checked) and the page "Grbl v1.1
//! Laser Mode" of the public wiki of github.com/gnea/grbl; the order of the items of a block from
//! NIST RS274NGC v3 (NISTIR 6556, public). In our own words.

use gcode_sim::dialect::Dialect;

use super::{Act, Process, Table};

const WIKI: &str = "Grbl v1.1 wiki (github.com/gnea/grbl)";

pub(super) fn grbl() -> Result<Table, String> {
    let grbl = Dialect::by_name("grbl")?;
    let mut sources = vec![
        format!("{WIKI} p.43: the laser burns only in G1, G2 and G3; G0 puts it out and keeps M and S"),
        format!(
            "{WIKI} page Laser Mode: M3 burns also where the head stands; S0 puts the laser out"
        ),
        format!("{WIKI} p.43: M4 burns only while the head moves"),
        format!("{WIKI} p.31: M2 and M30 set the modes back to their defaults (M5, p.2)"),
        "NIST RS274NGC v3 (NISTIR 6556) p.41: S, then M3 to M5, then the dwell, then the move of a block; our choice, the Grbl pages give no order".into(),
        "laser mode ($32=1, p.17) is taken as on: the program does not show it".into(),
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
