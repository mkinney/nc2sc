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
use gcode_sim::dialect::{Control, Dialect};
use gcode_sim::interp::{Options, interpret};
use gcode_sim::issue::Severity;
use gcode_sim::model::{Model, read_step, step_deflection};
use gcode_sim::tools::AssumedAngles;
use gcode_sim::{Config, StockSpec};

fn path(p: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(p)
}

fn text(p: &str) -> String {
    std::fs::read_to_string(path(p)).unwrap()
}

/// The angles of the README's first command and of the web page (#54).
const USUAL: AssumedAngles = AssumedAngles {
    drill: Some(118.0),
    spot: Some(90.0),
};

/// The raw stock of the README's commands.
const STOCK: Stock = Stock {
    min: [-50.8, -31.75, -19.05],
    max: [50.8, 31.75, 0.0],
};

/// The settings of the README's commands.
fn config(assumed: AssumedAngles) -> Config {
    Config {
        control: "tormach".into(),
        stock: StockSpec::Box(STOCK),
        resolution: 0.1,
        tools: Default::default(),
        units: None,
        facts_dir: Some(path("data/ncfacts")),
        tolerance: 0.05,
        chord: 0.002,
        other_setup: Vec::new(),
        travel: None,
        assumed,
    }
}

/// The part's model, read as `gcode-sim` reads it at the default tolerance, in its own place.
fn model() -> Model {
    read_step(&text("examples/part4/part4.step"), step_deflection(0.05)).unwrap()
}

/// The page, made as `job-card` makes it with a command of `examples/part4/README.md`.
fn card(assumed: AssumedAngles) -> card::Card {
    let program = text("examples/part4/part4-cut.nc");
    let stock = STOCK;
    let cfg = config(assumed);
    let opts = Options {
        default_units: None,
        chord_mm: 0.002,
        known_codes: None,
        assumed,
        tools: cfg.tools.clone(),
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
        length_words: passes::length_words(&program, Control::Tormach),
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

/// The line that `job-card` prints.
fn line(c: &card::Card) -> String {
    format!(
        "{}: {} errors, {} warnings, {} passes that cut nothing, {} tool length questions",
        c.report.program,
        c.report.errors,
        c.report.warnings,
        c.passes.air.len(),
        c.length_words.len()
    )
}

/// The rules of the findings of one severity, each once.
fn rules(c: &card::Card, severity: Severity) -> Vec<&'static str> {
    let of = c.report.issues.iter().filter(|i| i.severity == severity);
    let mut rules: Vec<&str> = of.map(|i| i.rule).collect();
    rules.sort();
    rules.dedup();
    rules
}

#[test]
#[ignore = "2.5 min in a debug build; CI runs it with --release -- --ignored (15 s)"]
fn part4_says_what_its_readme_says() {
    let c = card(USUAL);
    let line = line(&c);
    let readme = text("examples/part4/README.md");
    assert_eq!(
        line,
        "part4-cut.nc: 0 errors, 32 warnings, 15 passes that cut nothing, 0 tool length questions"
    );
    assert!(readme.contains(&line), "the README does not print {line}");
    // The 32 warnings: 30 feed plunges, one that names the drill and the spot drill with an
    // assumed angle, and one for the tap, whose thread is not shown (#59).
    let count = |rule: &str| c.report.issues.iter().filter(|i| i.rule == rule).count();
    assert_eq!(count("assumed-angle"), 1);
    let assumed: Vec<(u32, &str, f64)> = (c.report.run.assumed_angles.iter())
        .map(|a| (a.tool, a.kind, a.angle_deg))
        .collect();
    assert_eq!(assumed, [(4, "drill", 118.0), (231, "spot drill", 90.0)]);
    assert_eq!(count("feed-plunge"), 30);
    assert_eq!(
        rules(&c, Severity::Warning),
        vec!["assumed-angle", "feed-plunge", "thread-not-shown"]
    );
    // The tap (T51) is checked against its hole and pitch: 1/4-20.
    assert!(rules(&c, Severity::Error).is_empty());
    let threads = &c.report.run.threads;
    assert_eq!((threads.len(), threads[0].tool), (1, Some(51)));
    assert!((threads[0].pitch_mm.unwrap() - 1.27).abs() < 1e-9);
    // The drill's three holes and the spot drill's three spots are cut.
    let drilled = |d: f64| {
        let holes = c.passes.holes.iter();
        holes
            .filter(|h| (h.diameter - d * 25.4).abs() < 1e-6)
            .count()
    };
    assert_eq!((drilled(0.201), drilled(0.25)), (3, 3));
    // The faced top is 0.020 in down, the deck at 0.370 in, the bore 0.312 in and through.
    let near = |a: f64, b: f64| (a - b).abs() <= 0.05;
    assert!(c.regions.iter().any(|r| near(r.z, -0.020 * 25.4)));
    assert!(c.regions.iter().any(|r| near(r.z, -0.370 * 25.4)));
    let bore = |r: &&measure::Region| r.through && r.round.is_some_and(|d| near(d, 0.3125 * 25.4));
    assert!(c.regions.iter().any(|r| bore(&r)));
    // Every number on the page: the page is made again and must be the committed one.
    let page = text("examples/part4/out/part4-cut.md");
    // The other tools keep the sizes as written, as on main (the review of ea10f3a, finding 2).
    assert!(page.contains("| T16 | chamfer mill, 0.187 in (4.76 mm), 90 degrees |"));
    assert!(
        c.page() == page,
        "examples/part4/out/part4-cut.md is not what job-card makes now: run examples/run-all.sh"
    );
}

/// The model has three drill points and a spot cone, whose tips are boundary points: the STEP
/// reader refused it for the first of them, face 110 (#47).
#[test]
fn the_step_model_is_read() {
    let m = model();
    // 4.000 x 2.500 in, 0.020 in below the raw stock's 0.750 in, with the bottom at Z0.
    let size = [101.6, 63.5, 18.542];
    for (k, want) in size.into_iter().enumerate() {
        let got = m.max[k] - m.min[k];
        assert!((got - want).abs() < 0.01, "axis {k}: {got} for {want}");
    }
    assert!(m.min[2].abs() < 1e-6, "{:?}", m.min);
}

/// The README's comparison: no gouge, and the blind hole whose drill point stops at the depth
/// where the model's hole still has its full diameter.
#[test]
#[ignore = "slow in a debug build; CI runs it with --release -- --ignored"]
fn part4_against_its_model_says_what_its_readme_says() {
    let mut m = model();
    m.place(1.0, [0.0, 0.0, -19.05]);
    let program = text("examples/part4/part4-cut.nc");
    let run = gcode_sim::run(&program, "part4-cut.nc", Some(&m), &config(USUAL)).unwrap();
    let d = run.deviation.unwrap();
    assert_eq!((d.overcut_columns, d.uncut_columns_over_tol), (0, 0));
    assert!(d.max_overcut.amount_mm < 0.005, "{:?}", d.max_overcut);
    // The point of a 0.201 in drill at 118 degrees: its radius times tan(31 degrees).
    let point = 0.201 * 25.4 / 2.0 * 31.0_f64.to_radians().tan();
    let under = &d.max_undercut;
    assert_eq!(under.line, 16235);
    assert!((under.amount_mm - point).abs() < 0.01, "{under:?}");
    // The program has no error, but the part is out of tolerance, so the run does not pass.
    assert_eq!(run.report.errors, 0);
    assert!(!run.report.pass && !d.pass);
    let line = format!(
        "max over-cut {:.4} mm (line {}), max under-cut {:.4} mm (line {})",
        d.max_overcut.amount_mm, d.max_overcut.line, under.amount_mm, under.line
    );
    let readme = text("examples/part4/README.md");
    assert!(readme.contains(&line), "the README does not print {line}");
}

#[test]
#[ignore = "2.5 min in a debug build; CI runs it with --release -- --ignored (15 s)"]
fn part4_strict_says_what_its_readme_says() {
    let c = card(AssumedAngles::default());
    let line = line(&c);
    assert_eq!(
        line,
        "part4-cut.nc: 3 errors, 31 warnings, 15 passes that cut nothing, 0 tool length questions"
    );
    assert!(text("examples/part4/README.md").contains(&line));
    // The drill and the spot drill have no shape, so there is no hole under the tap.
    assert_eq!(
        rules(&c, Severity::Error),
        vec!["thread-hole", "tool-unknown"]
    );
    assert_eq!(
        rules(&c, Severity::Warning),
        vec!["feed-plunge", "thread-not-shown"]
    );
}
