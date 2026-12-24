//! Wire EDM programs (#28): what is loose at a stop, a wire that is in the work before a rapid, and
//! values that can be wrong by a power of ten.
//! Provenance: our own programs; the codes from data/ncfacts/sodick-edm.jsonl.

mod wire_common;

use nc2sc_sheet::pieces::Kind;
use nc2sc_sheet::{Report, run};
use wire_common::*;

/// Skims of the opening round X0 Y0: back along the rough pass, and from another side.
const BACK: &str = "C002\nG42 H002\nG01 X5. Y0.\nY-5.\nX-5.\nY5.\nX5.\nY0.\nG40 X0.\n";
const SIDE: &str = "C002\nG41 H002\nG01 X0. Y5.\nX-5.\nY-5.\nX5.\nY5.\nX0.\nG40 Y0.\n";
const SAME: &str = "C002\nG41 H002\nG01 X5. Y0.\nY5.\nX-5.\nY-5.\nX5.\nY0.\nG40 X0.\n";

fn die(after: &str) -> Report {
    go(&format!("{}{after}", opening(0.0, "G41")))
}

/// One slug of its whole size, let go by the first pass.
fn one_slug(r: &Report) {
    assert!(pieces(r, Kind::Part).is_empty());
    let slugs = pieces(r, Kind::Scrap);
    assert_eq!((slugs.len(), slugs[0].freed_by_cut), (1, Some(1)));
    near(size(slugs[0])[0], 9.2, 0.05);
    near(size(slugs[0])[1], 9.2, 0.05);
}

#[test]
fn a_slug_is_out_after_a_stop() {
    for skim in [BACK, SIDE, SAME] {
        for stop in ["M00\n", "T90\nM00\nT91\n", "M00\nT90\nT91\n"] {
            let r = die(&format!("{stop}{skim}"));
            clean(&r);
            one_slug(&r);
        }
    }
    // The wire goes through the open place, also from a hole that is no start hole any more.
    clean(&die("M00\nG00 X-2. Y2.\n"));
    let moved = SIDE.replace("G40 Y0.", "G40 Y2.");
    clean(&die(&format!("T90\nM00\nG00 X-2. Y2.\nT91\n{moved}")));
    // Before the stop, or past the opening, the rapid goes through material.
    for rapid in ["G00 X-2. Y2.\nM00\n", "M00\nG00 X-12. Y2.\n"] {
        let r = die(rapid);
        assert_eq!(errors(&r), ["rapid-with-wire"], "{rapid}: {:?}", r.issues);
    }
}

#[test]
fn a_skim_through_a_loose_slug_is_an_error() {
    for before in ["", "T90\nT91\n"] {
        let r = die(&format!("{before}{SIDE}"));
        let e = errors(&r);
        let all = !e.is_empty() && e.iter().all(|e| *e == "cut-after-drop");
        assert!(all, "{before}: {:?}", r.issues);
        assert_eq!(warnings(&r), ["slug-drop"], "{before}: {:?}", r.issues);
    }
    // The lead of the first pass goes through the kerf: the slug is only a risk.
    let r = die(SAME);
    assert_eq!(errors(&r), Vec::<&str>::new(), "{:?}", r.issues);
    assert_eq!(warnings(&r), ["slug-drop"]);
}

#[test]
fn a_stop_inside_a_pass_counts_from_its_place() {
    let stopped = |at: &str| {
        let rough = opening(0.0, "G41");
        assert!(rough.contains("\nY0.\nG40"));
        rough.replace("\nY0.\nG40", at)
    };
    // Before the last 2 mm: the slug drops after the stop.
    let early = stopped("\nY-2.\nM00\nY0.\nG40");
    let r = go(&format!("{early}{SAME}"));
    assert_eq!(warnings(&r), ["slug-drop"], "{:?}", r.issues);
    clean(&go(&format!("{early}M00\n{SAME}")));
    // Between the last cut and the lead-out: the slug is loose there.
    clean(&go(&format!("{}{SIDE}", stopped("\nY0.\nM00\nG40"))));

    let tab = punch().replace("\nY10.\nG40", "\nY7.\nM00\nY10.\nG40");
    let skim = format!("C002\n{}", punch_pass("H002"));
    let r = go(&format!("{tab}{skim}"));
    assert_eq!(errors(&r), ["cut-after-drop"], "{:?}", r.issues);
    let r = go(&format!("{tab}M00\n{skim}"));
    assert_eq!(errors(&r), Vec::<&str>::new(), "{:?}", r.issues);
    assert_eq!(warnings(&r), ["cut-after-drop"]);
}

/// The ordinary way with a large slug: a tab, a stop to hold it, the tab, a stop to take it out.
#[test]
fn a_slug_on_a_tab_is_cut_off_and_taken_out() {
    let rough = opening(0.0, "G41").replace("\nY0.\nG40 X0.", "\nY-2.\nG40 X4.");
    let last = "M00\nG41 H001\nG01 X5. Y-2.\nY0.\nG40 X0.\n";
    let r = go(&format!("{rough}{last}M00\n{SAME}"));
    assert_eq!(errors(&r), Vec::<&str>::new(), "{:?}", r.issues);
    assert!(!warnings(&r).contains(&"slug-drop"), "{:?}", r.issues);
    let r = go(&format!("{rough}{last}{SAME}"));
    assert!(warnings(&r).contains(&"slug-drop"), "{:?}", r.issues);
}

#[test]
fn an_optional_stop_that_a_loose_piece_needs_is_a_warning() {
    let r = die(&format!("M01\n{SAME}"));
    assert_eq!((errors(&r), warnings(&r)), (vec![], vec!["optional-stop"]));
    clean(&die(&format!("FLAG2D1\nM01\n{SAME}")));
    clean(&die(&format!("M01\nM00\n{SAME}")));
    assert_eq!(
        warnings(&die(&format!("FLAG2D0\nM01\n{SAME}"))),
        ["slug-drop"]
    );
    // Nothing is cut after it.
    clean(&die("M01\n"));
}

#[test]
fn a_wire_that_is_threaded_before_a_rapid_is_in_the_work() {
    let start = |lines: &str| go(&opening(0.0, "G41").replace("G00 X0. Y0.\nT91\n", lines));
    for lines in ["T91\nG00 X0. Y0.\n", "T91\nG00 X0.\nY0.\n"] {
        let r = start(lines);
        assert_eq!(errors(&r), ["position"], "{lines}: {:?}", r.issues);
    }
    clean(&start("T91\nG92 X0. Y0.\n"));
    // By hand: before the program, or at a stop.
    let r = start("G92 X20. Y0.\nG00 X0. Y0.\n");
    assert_eq!(errors(&r), ["rapid-with-wire"], "{:?}", r.issues);
    clean(&start("G92 X20. Y0.\nG00 X0. Y0.\nM00\n"));
    clean(&start("G92 X20. Y0.\nG00 X0. Y0.\nT91\n"));
    clean(&start("G92 X0. Y0.\n"));
    let r = start("G92 X20. Y0.\nG00 X0. Y0.\nM01\n");
    assert_eq!(
        (errors(&r), warnings(&r)),
        (vec![], vec!["rapid-with-wire"])
    );
}

#[test]
fn a_length_with_no_decimal_point_is_an_error() {
    let program = opening(0.0, "G41");
    let arc = "G00 X0. Y0.\nT91\nC001\nG41 H001\nG01 X5. Y0.\nG03 X-5. Y0. I-5. J0.\nX5. Y0. I5. J0.\nG40 G01 X0. Y0.\n";
    clean(&go(arc));
    for (text, from, to) in [
        (program.as_str(), "X5. Y0.", "X5 Y0."),
        (&program, "\nY5.", "\nY5"),
        (&program, "\nX-5.", "\nX-5"),
        (arc, "I-5.", "I-5"),
    ] {
        assert!(text.contains(from));
        let wrong = text.replacen(from, to, 1);
        assert_eq!(errors(&go(&wrong)), ["no-decimal-point"], "{to}");
        let mut cfg = config();
        cfg.control = "sodick-ln2w".into();
        cfg.wire.units = Some(gcode_sim::issue::Units::Mm);
        let r = run(&format!("G90\n{wrong}T90\nM02\n"), "ln", &cfg);
        assert_eq!(errors(&r.unwrap().report), ["no-decimal-point"], "{to}");
    }
    // Zero is zero in each unit, and the time of a dwell is no length.
    clean(&go(&program.replace("Y0.", "Y0")));
    clean(&go(&program.replacen("\nY5.", "\nG04 X3\nG01 Y5.", 1)));
}

#[test]
fn an_offset_far_too_small_for_the_kerf_is_a_warning() {
    let with = |offset: f64, moved: bool| {
        let mut cfg = config();
        cfg.kerf = Some(0.33);
        cfg.offset_path = moved;
        cfg.wire.offsets = [(1, offset)].into();
        warnings(&go_with(&opening(0.0, "G41"), &cfg))
    };
    assert_eq!(with(0.0165, false), ["kerf-width"]);
    assert_eq!(with(0.1, false), ["kerf-width"]);
    assert_eq!(with(0.165, false), Vec::<&str>::new());
    // The CAM moved the path, and the register holds the wear.
    assert_eq!(with(0.0165, true), Vec::<&str>::new());
}

#[test]
fn a_dwell_a_condition_and_the_end_are_told() {
    let program = opening(0.0, "G41");
    for word in ["Y3.", "U0.", "V0.", "Z1."] {
        let r = go(&program.replacen("\nY5.", &format!("\nG04 X5.0 {word}\nG01 Y5."), 1));
        assert_eq!(errors(&r), ["not-interpreted"], "{word}: {:?}", r.issues);
    }
    let has = |r: &Report, rule: &str| r.issues.iter().filter(|i| i.rule == rule).count();
    assert_eq!(has(&go(&program), "no-condition"), 0);
    let r = go(&format!("{}M00\n", program.replace("C001\n", "")));
    clean(&r);
    assert_eq!(has(&r, "no-condition"), 1);

    let r = run(&format!("G21 G90\n{program}T90\n"), "cut short", &config());
    let r = r.unwrap().report;
    assert_eq!((errors(&r), warnings(&r)), (vec![], vec!["no-end"]));
}

/// Each control has the rule of its own manual in the text.
#[test]
fn g40_with_a_rapid_names_the_rule_of_the_control() {
    let program = opening(0.0, "G41").replace("G40 X0.", "G40 G00 X0.");
    let r = go(&program);
    assert_eq!(errors(&r), ["wire-offset"]);
    assert!(r.issues[0].text.contains("asks for a straight cut"));
    let mut cfg = config();
    cfg.control = "sodick-ln2w".into();
    cfg.wire.units = Some(gcode_sim::issue::Units::Mm);
    let r = run(&format!("G90\n{program}T90\nM02\n"), "ln", &cfg);
    let r = r.unwrap().report;
    assert_eq!(errors(&r), ["wire-offset"]);
    assert!(r.issues[0].text.contains("asks for a move"));
}
