//! The work of a cut is limited: a run that stops at the limit fails and says so, and the programs of
//! this repository are far below it.
//! Provenance: our own programs.

use std::collections::BTreeMap;

use gcode_sim::dexel::{Dexel, Stock};
use gcode_sim::dialect::Dialect;
use gcode_sim::found::Findings;
use gcode_sim::interp::{Options, Program, interpret};
use gcode_sim::issue::Severity;
use gcode_sim::moves::Moves;
use gcode_sim::sim::{Met, RunSummary, run_moves, run_watched};
use gcode_sim::tools::{self, Tool};
use gcode_sim::work::{MAX_WORK, Watch};

const STOCK: Stock = Stock {
    min: [-50.0, -30.0, 0.0],
    max: [50.0, 30.0, 20.0],
};

/// 200 passes of a wide tool, each a little deeper.
fn passes() -> (Program, BTreeMap<u32, Tool>) {
    let mut text =
        String::from("G21 G90 G17 G94\nT1 M6\nS1000 M3\nG0 X0. Y0. Z25.\nG1 Z19.9 F500.\n");
    for k in 1..=200 {
        text += &format!("G1 X{}. Z{:.3}\n", k % 2, 19.9 - 0.001 * f64::from(k));
    }
    let d = Dialect::by_name("fanuc").unwrap();
    let p = interpret(&(text + "M30\n"), &d, &Options::default());
    assert_eq!(p.issues.count(Severity::Error), 0);
    (p, tools::parse_table("1 flat 90\n").unwrap())
}

fn run(max: u64, goes_on: &mut dyn FnMut(f64) -> bool) -> (RunSummary, Findings, Dexel) {
    let (p, table) = passes();
    let mut dex = Dexel::new(&STOCK, 0.25).unwrap();
    let (sum, found) = run_watched(&p, &table, &[], &mut dex, Watch::new(max, goes_on));
    (sum, found, dex)
}

#[test]
fn a_run_past_the_limit_is_an_error_with_its_line() {
    let (whole, found, dex) = run(MAX_WORK, &mut |_| true);
    assert_eq!(
        (found.count(Severity::Error), whole.cutting_moves),
        (0, 201)
    );
    let work = dex.work();
    // About 101,000 columns under the tool for each move, less those outside the stock.
    assert!(work > 200 * 90_000, "{work}");
    let (part, found, _) = run(work / 2, &mut |_| true);
    assert_eq!(found.count(Severity::Error), 1);
    let stop = found.iter().find(|i| i.rule == "too-much-work").unwrap();
    assert!((60..150).contains(&stop.line), "{stop:?}");
    assert!(stop.text.contains("moves are not simulated"), "{stop:?}");
    assert!(part.cutting_moves < whole.cutting_moves);
}

#[test]
fn the_caller_can_end_a_run_and_it_does_not_pass() {
    let mut asked = Vec::new();
    let (part, found, _) = run(MAX_WORK, &mut |done| {
        asked.push(done);
        asked.len() < 2
    });
    assert_eq!(asked.len(), 2);
    assert!(
        asked[0] > 0.0 && asked[0] < asked[1] && asked[1] < 1.0,
        "{asked:?}"
    );
    assert!(part.cutting_moves < 201);
    assert_eq!(found.count_of("stopped"), 1);
    assert_eq!(found.count(Severity::Error), 1);
}

/// A run that ends early still gives the moves that it did not cut, as air, so that the operations and
/// the time are of the whole program (#221); a caller that needs no more of them ends that too.
#[test]
fn what_follows_the_cut_sees_every_move() {
    let (p, table) = passes();
    let work = {
        let (_, _, dex) = run(MAX_WORK, &mut |_| true);
        dex.work() / 2
    };
    for most in [usize::MAX, 150] {
        let mut dex = Dexel::new(&STOCK, 0.25).unwrap();
        let mut seen = Vec::new();
        let mut after = |i: usize, _: &_, met: Met| {
            assert_eq!(i, seen.len());
            seen.push(met);
            seen.len() < most
        };
        let (sum, found) = run_moves(
            &p,
            &Moves::Kept(&p.moves),
            &table,
            &[],
            &mut dex,
            Watch::new(work, &mut |_| true),
            Some(&mut after),
        );
        assert_eq!(found.count_of("too-much-work"), 1);
        assert_eq!(seen.len(), p.moves.len().min(most));
        assert!(seen[..] == sum.met[..seen.len()]);
        let cut = seen.iter().filter(|m| **m == Met::Stock).count();
        assert!(cut == sum.cutting_moves && cut < 150, "{cut}");
        assert!(seen[149] == Met::Air);
    }
}

/// The margin of the limit: no program of this repository comes near it, also on a grid that is four
/// times as fine as here (sixteen times the columns).
#[test]
fn the_programs_of_this_repository_are_far_below_the_limit() {
    let read = |p: &str| {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        std::fs::read_to_string(root.join(p)).unwrap()
    };
    for (program, table) in [
        ("examples/job-library/programs/slots.nc", None),
        (
            "examples/compare-with-model/first-part.nc",
            Some("examples/compare-with-model/tools.txt"),
        ),
    ] {
        let d = Dialect::by_name("fanuc").unwrap();
        let p = interpret(&read(program), &d, &Options::default());
        let table = table.map_or_else(BTreeMap::new, |t| tools::parse_table(&read(t)).unwrap());
        let mut dex = Dexel::new(&STOCK, 0.2).unwrap();
        let (_, found) = run_watched(
            &p,
            &table,
            &[],
            &mut dex,
            Watch::new(MAX_WORK, &mut |_| true),
        );
        assert_eq!(found.count_of("too-much-work"), 0);
        assert!(
            dex.work() * 16 * 100 < MAX_WORK,
            "{program}: {}",
            dex.work()
        );
    }
}
