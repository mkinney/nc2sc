//! What `examples/part4/` says stays true: test part 4's program is simulated again with the
//! settings of its README, and the numbers of the README and of `out/part4-cut.md` are compared.
//! Provenance: our own code.

#[allow(dead_code)]
#[path = "../examples/job-card/card.rs"]
mod card;
#[allow(dead_code)]
#[path = "../examples/job-card/measure.rs"]
mod measure;
#[allow(dead_code)]
#[path = "../examples/job-card/passes.rs"]
mod passes;

use std::path::PathBuf;

use gcode_sim::dexel::{Dexel, Stock};
use gcode_sim::dialect::Dialect;
use gcode_sim::interp::{Options, interpret};
use gcode_sim::issue::Severity;
use gcode_sim::{Config, StockSpec};

fn path(p: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(p)
}

fn text(p: &str) -> String {
    std::fs::read_to_string(path(p)).unwrap()
}

/// The page, made as `job-card` makes it with the command of `examples/part4/README.md`.
fn card() -> card::Card {
    let program = text("examples/part4/part4-cut.nc");
    let stock = Stock {
        min: [-50.8, -31.75, -19.05],
        max: [50.8, 31.75, 0.0],
    };
    let cfg = Config {
        control: "tormach".into(),
        stock: StockSpec::Box(stock),
        resolution: 0.1,
        tools: Default::default(),
        units: None,
        facts_dir: Some(path("data/ncfacts")),
        tolerance: 0.05,
        chord: 0.002,
        other_setup: Vec::new(),
    };
    let opts = Options {
        default_units: None,
        chord_mm: 0.002,
        known_codes: None,
    };
    let prog = interpret(&program, &Dialect::by_name("tormach").unwrap(), &opts);
    let tools = passes::tools(&prog, &cfg.tools);
    let run = gcode_sim::run(&program, "part4-cut.nc", None, &cfg).unwrap();
    let mut again = Dexel::new(&stock, cfg.resolution).unwrap();
    let passes = passes::passes(&prog, &tools, &mut again);
    let mut d = run.dexel;
    let offcuts = measure::drop_offcuts(&mut d);
    card::Card {
        stem: "part4-cut".into(),
        title: "Test part 4, from its program".into(),
        guessed_stock: false,
        length_words: passes::length_words(&program),
        regions: measure::regions(&d),
        outline: measure::outline(&d),
        part_volume: measure::volume(&d),
        report: run.report,
        tools,
        passes,
        offcuts,
        others: Vec::new(),
    }
}

#[test]
#[ignore = "2.5 min in a debug build; CI runs it with --release -- --ignored (15 s)"]
fn part4_says_what_its_readme_says() {
    let c = card();
    // The line that the README prints.
    let line = format!(
        "{}: {} errors, {} warnings, {} passes that cut nothing, {} tool length questions",
        c.report.program,
        c.report.errors,
        c.report.warnings,
        c.passes.air.len(),
        c.length_words.len()
    );
    let readme = text("examples/part4/README.md");
    assert_eq!(
        line,
        "part4-cut.nc: 3 errors, 30 warnings, 15 passes that cut nothing, 0 tool length questions"
    );
    assert!(readme.contains(&line), "the README does not print {line}");
    // The 3 errors are the drill, the tap and the spot drill, with no shape.
    let mut no_shape: Vec<&str> = (c.report.issues.iter())
        .filter(|i| i.severity == Severity::Error)
        .map(|i| i.rule)
        .collect();
    no_shape.dedup();
    assert_eq!(no_shape, vec!["tool-unknown"]);
    // The 30 warnings are feed plunges.
    let warnings = c
        .report
        .issues
        .iter()
        .filter(|i| i.severity == Severity::Warning);
    assert!(warnings.clone().all(|i| i.rule == "feed-plunge"));
    assert_eq!(warnings.count(), 30);
    // The faced top is 0.020 in down, the deck at 0.370 in, the bore 0.312 in and through.
    let near = |a: f64, b: f64| (a - b).abs() <= 0.05;
    assert!(c.regions.iter().any(|r| near(r.z, -0.020 * 25.4)));
    assert!(c.regions.iter().any(|r| near(r.z, -0.370 * 25.4)));
    let bore = |r: &&measure::Region| r.through && r.round.is_some_and(|d| near(d, 0.3125 * 25.4));
    assert!(c.regions.iter().any(|r| bore(&r)));
    // Every number on the page: the page is made again and must be the committed one.
    let page = text("examples/part4/out/part4-cut.md");
    assert!(
        c.page() == page,
        "examples/part4/out/part4-cut.md is not what job-card makes now: run examples/run-all.sh"
    );
}
