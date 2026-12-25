//! The look at the bent path of a rapid (#168) counts for the limit of a run (#176), with its look at
//! the shank and the holder.
//! Provenance: our own program.

use std::collections::BTreeMap;

use gcode_sim::dexel::{Dexel, Stock};
use gcode_sim::dialect::Dialect;
use gcode_sim::dogleg::RapidPath;
use gcode_sim::interp::{Options, Program, interpret};
use gcode_sim::sim::run_watched;
use gcode_sim::tools::{self, Tool};
use gcode_sim::work::Watch;

const STOCK: Stock = Stock {
    min: [-50.0, -30.0, 0.0],
    max: [50.0, 30.0, 20.0],
};

/// The work of a whole run: of the cuts, and of all that counts for the limit.
fn work(p: &Program, table: &BTreeMap<u32, Tool>) -> (u64, u64) {
    let run = |max: u64| {
        let mut dex = Dexel::new(&STOCK, 1.0).unwrap();
        let (_, found) = run_watched(p, table, &[], &mut dex, Watch::new(max, &mut |_| true));
        (dex.work(), found.count_of("too-much-work") == 0)
    };
    let (mut low, mut high) = (0, 1 << 40);
    let (cuts, whole) = run(high);
    assert!(whole);
    while high - low > 1 {
        let middle = (low + high) / 2;
        if run(middle).1 {
            high = middle;
        } else {
            low = middle;
        }
    }
    (cuts, high)
}

#[test]
fn the_holder_on_the_bent_path_of_a_rapid_counts() {
    // A slot at an angle, and rapids along it: the straight line is clear, the bent path is not.
    let mut text = String::from(
        "G21 G90 G17 G94\nT1 M6\nS1000 M3\nG0 X-40. Y-20. Z30.\nG1 Z18. F500.\nG1 X40. Y20.\n",
    );
    for k in 0..20 {
        let side = if k % 2 == 0 { -1 } else { 1 };
        text += &format!("G0 X{}. Y{}.\n", 40 * side, 20 * side);
    }
    let d = Dialect::by_name("fanuc").unwrap();
    let mut p = interpret(&(text + "G0 Z50.\nM30\n"), &d, &Options::default());
    let table = tools::parse_table("1 flat 6 flute=1 stickout=1.5 holder=30x20\n").unwrap();
    assert_eq!(p.rapids, RapidPath::Setting);
    let bent = work(&p, &table);
    p.rapids = RapidPath::Straight;
    let straight = work(&p, &table);
    let (cuts, all) = (bent.0 - straight.0, bent.1 - straight.1);
    assert!(all > cuts, "the holder does not count: {all}, {cuts}");
}
