//! A tap cuts nothing (#16), but its holder still meets the stock and the fixtures (#17).
//! Provenance: our own programs.

mod common;

use common::config;
use gcode_sim::fixture::Fixture;
use gcode_sim::issue::Severity;
use gcode_sim::{Outcome, StockSpec, run_with_fixtures, tools};

/// A 5 mm hole to Z-10 at X0 Y0, then tap T8 (`tap`, M6x1) with G84 to Z-6, on a 60 x 60 x 30
/// stock with its top at Z0.
fn go(tap: &str, fixtures: &[Fixture]) -> Outcome {
    let mut cfg = config("linuxcnc");
    cfg.stock = StockSpec::Size([60.0, 60.0, 30.0]);
    cfg.resolution = 0.2;
    cfg.tools = tools::parse_table(&format!("4 drill 5 angle=118\n{tap}\n")).unwrap();
    let text = "G21 G90 G17 G94\nT4 M6\nS2000 M3\nG0 X0 Y0 Z30\nG81 X0 Y0 Z-10 R1 F100\nG80\nT8 M6\nS500 M3\nG0 X0 Y0 Z30\nG84 X0 Y0 Z-6 R1 F500\nG80\nG0 Z30\nM30\n";
    run_with_fixtures(text, "t.nc", None, &cfg, fixtures).unwrap()
}

fn errors(o: &Outcome) -> Vec<&'static str> {
    (o.report.issues.iter())
        .filter(|i| i.severity == Severity::Error)
        .map(|i| i.rule)
        .collect()
}

#[test]
fn a_tap_holder_is_checked_against_stock_and_fixtures() {
    // The holder's lower face stays 2 mm above the stock top at the bottom of the hole.
    let long = "8 tap 6 pitch=1 stickout=8 holder=30x20";
    let o = go(long, &[]);
    assert!(o.report.pass, "{:?}", o.report.issues);
    // A clamp within the holder's radius.
    let clamp = Fixture::new([10.0, -5.0, 0.0], [20.0, 5.0, 5.0]).unwrap();
    let o = go(long, &[clamp]);
    assert!(errors(&o).contains(&"fixture-hit"), "{:?}", o.report.issues);
    // A short stick-out puts the holder 2 mm into the stock.
    let o = go("8 tap 6 pitch=1 stickout=4 holder=30x20", &[]);
    assert!(
        errors(&o).contains(&"holder-into-stock"),
        "{:?}",
        o.report.issues
    );
}
