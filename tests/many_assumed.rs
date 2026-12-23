//! No assumed angle drops out of a report that is cut (#54, the review of dbba8eb, finding 5):
//! 101 plain drills, each in the one `assumed-angle` warning, in the report's `assumed_angles`
//! and on the job card. Provenance: our own program and checks.

#[allow(dead_code)]
#[path = "../examples/job-card/card.rs"]
mod card;
mod common;
#[allow(dead_code)]
#[path = "../examples/job-card/measure.rs"]
mod measure;
#[allow(dead_code)]
#[path = "../examples/job-card/passes.rs"]
mod passes;

use common::config;
use gcode_sim::dexel::Dexel;
use gcode_sim::dialect::{Control, Dialect};
use gcode_sim::interp::{Options, interpret};
use gcode_sim::tools::AssumedAngles;
use gcode_sim::{Config, StockSpec};

const USUAL: AssumedAngles = AssumedAngles {
    drill: Some(118.0),
    spot: Some(90.0),
};

/// T1 to T101, each a 1 mm drill named without an angle, each making one hole.
fn program() -> String {
    let mut p: String = (1..=101)
        .map(|n| format!("(T{n} drill - DRILL D1)\n"))
        .collect();
    p.push_str("G21 G90 G17\n");
    for n in 1..=101 {
        let (x, y) = (-18.0 + (n % 11) as f64 * 3.5, -18.0 + (n / 11) as f64 * 3.5);
        p.push_str(&format!(
            "T{n} M6\nS2000 M3\nG0 X{x} Y{y} Z5\nG81 X{x} Y{y} Z-2 R1 F100\nG80\n"
        ));
    }
    p.push_str("M30\n");
    p
}

#[test]
fn every_one_of_101_assumed_angles_is_in_the_report_and_on_the_job_card() {
    let text = program();
    let cfg = Config {
        tools: Default::default(),
        stock: StockSpec::Size([40.0, 40.0, 10.0]),
        assumed: USUAL,
        ..config("linuxcnc")
    };
    let run = gcode_sim::run(&text, "many.nc", None, &cfg).unwrap();
    let r = &run.report;
    assert_eq!(r.errors, 0, "{:?}", r.issues);
    let listed: Vec<u32> = r.run.assumed_angles.iter().map(|a| a.tool).collect();
    assert_eq!(listed, (1..=101).collect::<Vec<u32>>());
    let warned: Vec<&str> = (r.issues.iter())
        .filter(|i| i.rule == "assumed-angle")
        .map(|i| i.text.as_str())
        .collect();
    assert_eq!(warned.len(), 1);
    assert!(warned[0].starts_with("101 tools take an assumed point angle"));
    let named = format!(
        "drill 118 degrees: {}.",
        (1..=101)
            .map(|n| format!("T{n}"))
            .collect::<Vec<_>>()
            .join(", ")
    );
    assert!(warned[0].ends_with(&named), "{}", warned[0]);
    // The JSON report.
    let json = serde_json::to_value(r).unwrap();
    let field = json["run"]["assumed_angles"].as_array().unwrap();
    assert_eq!(field.len(), 101);
    assert_eq!(field[100]["tool"], 101);
    assert_eq!(field[100]["kind"], "drill");
    assert_eq!(field[100]["angle_deg"], 118.0);
    // The job card.
    let opts = Options {
        default_units: None,
        chord_mm: 0.002,
        known_codes: None,
        assumed: USUAL,
        tools: cfg.tools.clone(),
    };
    let prog = interpret(&text, &Dialect::by_name("linuxcnc").unwrap(), &opts);
    let tools = passes::tools(&prog, &cfg.tools);
    let stock = gcode_sim::dexel::Stock {
        min: [-20.0, -20.0, -10.0],
        max: [20.0, 20.0, 0.0],
    };
    let mut again = Dexel::new(&stock, cfg.resolution).unwrap();
    let passes = passes::passes(&prog, &tools, &mut again);
    let mut d = run.dexel;
    let offcuts = measure::drop_offcuts(&mut d);
    let c = card::Card {
        stem: "many".into(),
        title: "101 drills".into(),
        guessed_stock: false,
        length_words: passes::length_words(&text, Control::LinuxCnc),
        regions: measure::regions(&d),
        outline: measure::outline(&d),
        part_volume: measure::volume(&d),
        report: run.report,
        tools,
        passes,
        offcuts,
        others: Vec::new(),
    };
    let page = c.page();
    assert!(
        page.contains(&named),
        "the job card does not name every tool"
    );
}
