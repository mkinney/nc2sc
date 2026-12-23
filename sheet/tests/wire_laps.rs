//! Wire EDM programs (#28): what one pass does after a piece came free in it.
//! Provenance: our own programs; the codes from data/ncfacts/sodick-edm.jsonl.

mod wire_common;

use nc2sc_sheet::pieces::Kind;
use nc2sc_sheet::{Config, Report};
use wire_common::*;

const LAP: &str = "Y20.\nX20.\nY0.\nX0.\nY10.\n";

fn moved() -> Config {
    Config {
        kerf: Some(0.4),
        offset_path: true,
        ..config()
    }
}

fn punched(after: &str) -> Report {
    let text = format!("G00 X-5. Y10.\nT91\nC001\nG01 X0. Y10.\n{LAP}{after}");
    go_with(&text, &moved())
}

fn has(r: &Report, rule: &str) -> usize {
    r.issues.iter().filter(|i| i.rule == rule).count()
}

#[test]
fn a_second_lap_round_a_loose_punch_is_an_error() {
    clean(&punched("X-5.\n"));
    let r = punched(&format!("{LAP}X-5.\n"));
    assert_eq!(errors(&r), ["cut-after-drop"], "{:?}", r.issues);
    assert_eq!(pieces(&r, Kind::Part)[0].freed_by_cut, Some(1));
    // A stop where the first lap ends: the operator can fix the punch.
    let r = punched(&format!("M00\n{LAP}X-5.\n"));
    assert_eq!(errors(&r), Vec::<&str>::new(), "{:?}", r.issues);
    assert_eq!(warnings(&r), ["cut-after-drop"]);
    // A stop before the punch came free, or after the second lap, changes nothing.
    let early = format!("G00 X-5. Y10.\nT91\nC001\nG01 X0. Y10.\n{LAP}{LAP}M00\nX-5.\n");
    for text in [early.clone(), early.replacen("X20.\n", "X20.\nM00\n", 1)] {
        let r = go_with(&text, &moved());
        assert_eq!(errors(&r), ["cut-after-drop"], "{text}: {:?}", r.issues);
    }
    // A little past the start is the ordinary way to end a contour.
    let r = punched("Y13.\nX-5. Y10.\n");
    clean(&r);
    assert_eq!(has(&r, "overlap"), 1, "{:?}", r.issues);
}

#[test]
fn a_second_opening_in_the_same_pass_needs_a_stop_before_it() {
    // The second opening begins at its near side, so its slug stays whole.
    let square = [
        "G01 X5. Y0.\nY5.\nX-5.\nY-5.\nX5.\nY0.\nX0.\n",
        "G01 X15. Y0.\nY5.\nX25.\nY-5.\nX15.\nY0.\nX18.\n",
    ];
    let circle = [
        "G01 X5. Y0.\nG03 X-5. Y0. I-5. J0.\nX5. Y0. I5. J0.\nG01 X0.\n",
        "G01 X15. Y0.\nG02 X25. Y0. I5. J0.\nX15. Y0. I-5. J0.\nG01 X18.\n",
    ];
    let start = "G00 X0. Y0.\nT91\nC001\n";
    for [one, two] in [square, circle] {
        // The lead-out goes back in the slit of the lead-in: no overlap.
        let r = go_with(&format!("{start}{one}"), &moved());
        clean(&r);
        assert_eq!(has(&r, "overlap"), 0, "{:?}", r.issues);
        assert_eq!(has(&go(&opening(0.0, "G41")), "overlap"), 0);
        let r = go_with(&format!("{start}{one}{two}"), &moved());
        assert_eq!(pieces(&r, Kind::Scrap).len(), 2);
        assert_eq!(warnings(&r), ["slug-drop"], "{two}: {:?}", r.issues);
        clean(&go_with(&format!("{start}{one}M00\n{two}"), &moved()));
    }
    // Twice round the opening: the slug is loose in the second lap.
    let twice = format!("{start}{0}{0}", square[0]);
    let r = go_with(&twice, &moved());
    assert_eq!(warnings(&r), ["slug-drop"], "{:?}", r.issues);
    let out = twice.replacen("\nX0.\n", "\nM00\nX0.\n", 1);
    clean(&go_with(&out, &moved()));
}

#[test]
fn a_cut_into_a_part_after_a_stop_in_the_pass_is_a_warning() {
    let with = |stop: &str| {
        go(&format!(
            "G00 X-5. Y10.\nT91\nC001\nG41 H001\nG01 X0. Y10.\n{LAP}{stop}G40 X10. Y10.\nG01 X-5.\n"
        ))
    };
    assert_eq!(errors(&with("")), ["cut-after-drop"]);
    let r = with("M00\n");
    assert_eq!(errors(&r), Vec::<&str>::new(), "{:?}", r.issues);
    assert_eq!(warnings(&r), ["cut-after-drop"], "{:?}", r.issues);
    // The stop is before the punch came free.
    let early = format!(
        "G00 X-5. Y10.\nT91\nC001\nG41 H001\nG01 X0. Y10.\n{}G40 X10. Y10.\nG01 X-5.\n",
        LAP.replace("Y10.", "Y7.\nM00\nY10.")
    );
    let r = go(&early);
    assert_eq!(errors(&r), ["cut-after-drop"], "{:?}", r.issues);
}
