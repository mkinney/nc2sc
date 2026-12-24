//! What the pages in `examples/` say stays true: each demo program is read and simulated again, and
//! its sizes and findings are compared with the numbers that we programmed.

#[allow(dead_code)]
#[path = "../examples/job-card/card.rs"]
mod card;
#[allow(dead_code)]
#[path = "../examples/job-card/measure.rs"]
mod measure;
#[allow(dead_code)]
#[path = "../examples/job-card/passes.rs"]
mod passes;
#[path = "../examples/job-card/png.rs"]
mod png;

use std::path::PathBuf;

use gcode_sim::dexel::{Dexel, Stock};
use gcode_sim::dialect::{Control, Dialect};
use gcode_sim::interp::{Options, interpret};
use gcode_sim::issue::{Severity, Units};
use gcode_sim::model::read_stl;
use gcode_sim::{Config, Outcome, StockSpec, tools};

fn path(p: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(p)
}

fn text(p: &str) -> String {
    std::fs::read_to_string(path(p)).unwrap()
}

struct Demo {
    program: String,
    cfg: Config,
}

fn demo(program: &str, table: Option<&str>, control: &str, stock: [f64; 6]) -> Demo {
    let [a, b, c, d, e, f] = stock;
    Demo {
        program: text(program),
        cfg: Config {
            control: control.into(),
            stock: StockSpec::Box(Stock {
                min: [a, b, c],
                max: [d, e, f],
            }),
            resolution: 0.2,
            tools: table.map_or_else(Default::default, |t| tools::parse_table(&text(t)).unwrap()),
            units: None,
            facts_dir: Some(path("data/ncfacts")),
            tolerance: 0.1,
            chord: 0.002,
            other_setup: Vec::new(),
            travel: None,
            assumed: Default::default(),
        },
    }
}

impl Demo {
    fn run(&self) -> Outcome {
        gcode_sim::run(&self.program, "demo.nc", None, &self.cfg).unwrap()
    }

    /// The errors and warnings: rule and line.
    fn found(&self) -> Vec<(&'static str, usize)> {
        let o = self.run();
        let issues = o.report.issues.iter();
        issues
            .filter(|i| i.severity != Severity::Note)
            .map(|i| (i.rule, i.line))
            .collect()
    }

    fn passes(&self) -> passes::Passes {
        let o = Options {
            default_units: self.cfg.units,
            chord_mm: 0.002,
            known_codes: None,
            assumed: Default::default(),
            tools: self.cfg.tools.clone(),
        };
        let d = Dialect::by_name(&self.cfg.control).unwrap();
        let prog = interpret(&self.program, &d, &o);
        let StockSpec::Box(stock) = &self.cfg.stock else {
            panic!("a box");
        };
        let mut dex = Dexel::new(stock, self.cfg.resolution).unwrap();
        passes::passes(&prog, &passes::tools(&prog, &self.cfg.tools), &mut dex)
    }

    fn air(&self) -> Vec<(usize, usize)> {
        let air = self.passes().air;
        air.iter().map(|a| (a.first_line, a.last_line)).collect()
    }
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() <= 0.25
}

#[test]
fn the_lost_model_comes_back_with_its_sizes() {
    let d = demo(
        "examples/lost-model/bracket.nc",
        Some("examples/lost-model/tools.txt"),
        "fanuc",
        [-60.0, -42.0, -12.0, 60.0, 42.0, 0.0],
    );
    assert_eq!(d.found(), vec![]);
    let mut dex = d.run().dexel;
    assert_eq!(measure::drop_offcuts(&mut dex), 4);
    let (lo, hi, free) = measure::outline(&dex).unwrap();
    assert!(free && near(hi[0] - lo[0], 100.0) && near(hi[1] - lo[1], 64.0));
    let regions = measure::regions(&dex);
    let pocket = regions.iter().find(|r| near(r.z, -6.0)).unwrap();
    assert!(near(pocket.size()[0], 40.0) && near(pocket.size()[1], 24.0));
    assert!(near(pocket.centre()[0], -20.0) && near(pocket.centre()[1], 0.0));
    let bore = |r: &&measure::Region| r.through && r.round.is_some_and(|d| near(d, 20.0));
    let bore = regions.iter().find(bore).unwrap();
    assert!(near(bore.centre()[0], 25.0) && near(bore.centre()[1], 0.0));
    let holes = d.passes().holes;
    assert_eq!(holes.len(), 4);
    for h in &holes {
        assert_eq!([h.at[0].abs(), h.at[1].abs()], [42.0, 24.0]);
        assert!(h.diameter == 6.0 && h.full < -12.0);
    }
}

#[test]
fn the_stock_guess_holds_the_part() {
    let o = Options {
        default_units: None,
        chord_mm: 0.002,
        known_codes: None,
        assumed: Default::default(),
        tools: Default::default(),
    };
    let p = text("examples/lost-model/bracket.nc");
    let prog = interpret(&p, &Dialect::by_name("fanuc").unwrap(), &o);
    let table = tools::parse_table(&text("examples/lost-model/tools.txt")).unwrap();
    let s = passes::guess_stock(&prog, &passes::tools(&prog, &table)).unwrap();
    assert_eq!((s.min[2], s.max[2]), (-12.5, 0.0));
    assert!(s.min[0] <= -60.0 && s.max[0] >= 60.0 && s.min[1] <= -42.0 && s.max[1] >= 42.0);
}

#[test]
fn the_rerun_is_stopped_by_thicker_stock_and_by_the_other_control() {
    let mut d = demo(
        "examples/before-you-rerun/cover.nc",
        Some("examples/before-you-rerun/tools.txt"),
        "tormach",
        [-38.1, -25.4, 0.0, 38.1, 25.4, 12.7],
    );
    assert_eq!(d.found(), vec![], "the old job on its old stock");
    assert_eq!(d.run().report.units, Some(Units::Inch));
    d.cfg.control = "haas".into();
    let no_point = [10, 28, 33, 41].map(|l| ("no-decimal-point", l));
    assert_eq!(d.found(), no_point);
    d.cfg.control = "tormach".into();
    d.cfg.stock = StockSpec::Box(Stock {
        min: [-38.1, -25.4, 0.0],
        max: [38.1, 25.4, 15.875],
    });
    let found = d.found();
    for line in [13, 36, 37, 38, 39] {
        assert!(found.contains(&("rapid-into-stock", line)), "{found:?}");
    }
}

#[test]
fn the_catalogue_part_leaves_its_corners() {
    let d = demo(
        "examples/compare-with-model/first-part.nc",
        Some("examples/compare-with-model/tools.txt"),
        "fanuc",
        [-50.0, -30.0, 0.0, 50.0, 30.0, 20.0],
    );
    let stl = std::fs::read(path("examples/compare-with-model/first-part.stl")).unwrap();
    let model = read_stl(&stl).unwrap();
    let mut cfg = d.cfg.clone();
    cfg.resolution = 0.1;
    let o = gcode_sim::run(&d.program, "first-part.nc", Some(&model), &cfg).unwrap();
    let dev = o.deviation.unwrap();
    assert!(dev.max_overcut.amount_mm <= 0.1);
    assert!((dev.max_undercut.amount_mm - 5.0).abs() < 0.01 && !dev.pass);
    // Every column over the tolerance is at a corner of the plate.
    for (c, v) in dev.field.iter().enumerate().filter(|(_, v)| **v > 0.1) {
        let (x, y) = o.dexel.centre(c % o.dexel.nx, c / o.dexel.nx);
        assert!(x.abs() > 47.0 && y.abs() > 27.0, "{v} at X{x} Y{y}");
    }
}

#[test]
fn the_verdict_names_each_thing_that_fails_it() {
    let stl = std::fs::read(path("examples/compare-with-model/first-part.stl")).unwrap();
    let model = read_stl(&stl).unwrap();
    let mut d = demo(
        "examples/compare-with-model/first-part.nc",
        Some("examples/compare-with-model/tools.txt"),
        "fanuc",
        [-50.0, -30.0, 0.0, 50.0, 30.0, 20.0],
    );
    let verdict = |d: &Demo| {
        let o = gcode_sim::run(&d.program, "demo.nc", Some(&model), &d.cfg).unwrap();
        (card::verdict(&o.report).unwrap(), o.report)
    };
    // Within the tolerance: a pass, until the program has an error.
    d.cfg.tolerance = 6.0;
    let (text, r) = verdict(&d);
    assert!(r.pass && text.starts_with("PASS at 6 mm"), "{text}");
    d.program = d.program.replace("M30", "G52 X1.\nM30");
    let (text, r) = verdict(&d);
    assert!(r.deviation.unwrap().pass && !r.pass);
    assert!(
        text.starts_with("FAIL") && !text.contains(" 0 errors"),
        "{text}"
    );
    // A program that cuts nothing: only the stock that it never cut fails it.
    d.program = "G21 G90\nM30\n".into();
    d.cfg.tolerance = 0.1;
    let (text, _) = verdict(&d);
    assert!(
        text.starts_with("FAIL") && text.contains("never cut 10.000 mm"),
        "{text}"
    );
}

#[test]
fn the_wasted_pass_is_found_and_then_gone() {
    let stock = [-50.0, -30.0, 0.0, 50.0, 30.0, 20.0];
    let table = Some("examples/caught-it/tools.txt");
    let before = demo("examples/caught-it/before.nc", table, "fanuc", stock);
    assert_eq!(before.air(), vec![(56, 65)]);
    assert_eq!(before.found(), vec![("feed-plunge", 66)]);
    let after = demo("examples/caught-it/after.nc", table, "fanuc", stock);
    assert_eq!(after.air(), vec![]);
    assert_eq!(after.found(), vec![]);
    assert_eq!(before.run().dexel.h, after.run().dexel.h, "the same part");
    // The same pattern in a program that CamCraft posted.
    let posted = demo(
        "tests/fixtures/testpart/haas/haas.nc",
        None,
        "haas",
        [0.0, 0.0, -9.525, 50.8, 38.1, 0.0],
    );
    assert_eq!(posted.air(), vec![(53, 63)]);
    assert_eq!(posted.found(), vec![("feed-plunge", 67)]);
}

#[test]
fn each_planted_mistake_is_flagged_at_its_line() {
    let mut d = demo(
        "examples/planted-mistakes/planted.nc",
        Some("examples/planted-mistakes/tools.txt"),
        "haas",
        [-38.1, -25.4, -12.7, 38.1, 25.4, 0.0],
    );
    // The grid of the page. At 0.2 mm, a cell centre lies on the radius of the tool, and the
    // retract on line 17 seems to cut it.
    d.cfg.resolution = 0.1;
    assert_eq!(
        d.found(),
        vec![("units-unset", 8), ("rapid-into-stock", 15)]
    );
    d.cfg.units = Some(Units::Inch);
    assert_eq!(d.found(), vec![("rapid-into-stock", 15)]);
    let words = passes::length_words(&d.program, Control::Fanuc);
    assert_eq!(words.len(), 1);
    assert_eq!(words[0].0, 23);
}

#[test]
fn one_control_refuses_the_arc() {
    let mut d = demo(
        "examples/two-controls/arc.nc",
        Some("examples/two-controls/tools.txt"),
        "fanuc",
        [-30.0, -20.0, -10.0, 30.0, 20.0, 0.0],
    );
    // On FANUC a warning, because a parameter sets the limit (#172).
    let severity = |d: &Demo| {
        let o = d.run();
        let arc = o.report.issues.iter().find(|i| i.rule == "arc-radius");
        arc.map(|i| (i.severity, i.line))
    };
    assert_eq!(severity(&d), Some((Severity::Warning, 18)));
    d.cfg.control = "linuxcnc".into();
    assert_eq!(severity(&d), Some((Severity::Error, 18)));
    // The page of the two shows the error of LinuxCNC, and nothing more the other way round.
    let there = d.run().report.issues;
    d.cfg.control = "fanuc".into();
    let here = d.run().report.issues;
    let only: Vec<_> = passes::only_there(&here, there.clone());
    assert_eq!(only.len(), 1, "{only:?}");
    assert_eq!(only[0].rule, "arc-radius");
    assert!(passes::only_there(&there, here).is_empty());
}

#[test]
fn the_length_word_check_takes_a_good_program() {
    for p in ["lost-model/bracket", "caught-it/before", "two-controls/arc"] {
        let t = text(&format!("examples/{p}.nc"));
        assert_eq!(passes::length_words(&t, Control::Fanuc), vec![], "{p}");
    }
    let none = passes::length_words("T5 M6\nG0 X1.\nG0 Z1.\n", Control::Fanuc);
    assert_eq!(none.first().map(|w| w.0), Some(3));
}

#[test]
fn the_length_word_of_okuma_is_g56() {
    let lines = |t: &str| {
        let words = passes::length_words(t, Control::Okuma);
        words.iter().map(|w| w.0).collect::<Vec<_>>()
    };
    assert!(lines("T5 M6\nG16 H0 Z300.\nG56 H5 Z1.\n").is_empty());
    assert_eq!(lines("T5 M6\nG56 H4 Z1.\n"), vec![2]);
    // G43 and G53 do not set the length or go to a machine position there.
    assert_eq!(lines("T5 M6\nG43 H5\nG53 Z1.\n"), vec![3]);
    // G15 H0 holds until the next G15, also from before the tool change; G16 is for its block.
    assert!(lines("T5 M6\nG15 H0\nG0 Z300.\nG15 H1\nG56 H5 Z1.\n").is_empty());
    assert!(lines("G15 H0\nT5 M6\nG0 Z300.\n").is_empty());
    assert_eq!(lines("T5 M6\nG15 H0\nG15 H1\nG0 Z1.\n"), vec![4]);
    assert_eq!(lines("T5 M6\nG15 H0\nG16 H2 Z1.\n"), vec![3]);
    // M6 comes after the move and the G56 of its block: they belong to the tool before it.
    assert!(lines("T1 M6\nG56 H1 Z5.\nG0 Z20. T2 M6\nG56 H2 Z5.\n").is_empty());
    assert_eq!(lines("T1 M6\nG56 H1 Z5.\nG0 Z20. T2 M6\nZ5.\n"), vec![4]);
    assert_eq!(lines("T1 M6\nG56 H2 Z5. T2 M6\nZ1.\n"), vec![2, 3]);
    assert_eq!(lines("T1 M6\nG0 Z20. T2 M6\nT3 Z5.\n"), vec![2, 3]);
}

#[test]
fn the_pictures_are_png_files() {
    let row: Vec<[u8; 3]> = (0..400u32).map(|k| [k as u8, (k / 7) as u8, 9]).collect();
    let p = png::encode(20, &row);
    assert_eq!(&p[..8], b"\x89PNG\r\n\x1a\n");
    assert_eq!(&p[16..24], &[0, 0, 0, 20, 0, 0, 0, 20]);
    assert_eq!(&p[p.len() - 8..p.len() - 4], b"IEND");
}
