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

/// Grid points on the edge of the kerf are not cut a second time, wherever the grid is.
#[test]
fn an_overlap_is_the_same_on_each_grid() {
    for by in [0.0, 0.013] {
        for res in [None, Some(0.04), Some(0.037)] {
            for past in [13, 14, 16] {
                let x = |v: f64| format!("X{:.3}", v + by);
                let text = format!(
                    "G00 {0} Y10.\nT91\nC001\nG41 H001\nG01 {1} Y10.\nY20.\n{2}\nY0.\n{1}\nY{past}.\nG40 {0} Y{past}.\n",
                    x(-5.0),
                    x(0.0),
                    x(20.0)
                );
                let mut cfg = config();
                cfg.resolution = res;
                let r = go_with(&text, &cfg);
                clean(&r);
                assert_eq!(has(&r, "overlap"), 1, "{by} {res:?} {past}: {:?}", r.issues);
            }
        }
    }
}

/// On a large part a quarter of the outline is long: the warning comes before the error.
#[test]
fn a_long_overlap_is_a_warning_before_it_is_a_second_lap() {
    let mut cfg = config();
    cfg.sheet = Some(nc2sc_sheet::field::Sheet {
        min: [-20.0, -20.0],
        max: [120.0, 120.0],
    });
    let with = |past: f64| {
        go_with(
            &format!(
                "G00 X-5. Y10.\nT91\nC001\nG41 H001\nG01 X0. Y10.\nY100.\nX100.\nY0.\nX0.\nY{past:.1}\nG40 X-5.\n"
            ),
            &cfg,
        )
    };
    clean(&with(19.0));
    let r = with(55.0);
    assert_eq!((errors(&r), warnings(&r)), (vec![], vec!["overlap"]));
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
        // The wire goes through the block from one opening to the next: a slit in what stays.
        let slit = "lead-out-in-part";
        assert_eq!(warnings(&r), [slit, "slug-drop"], "{two}: {:?}", r.issues);
        let r = go_with(&format!("{start}{one}M00\n{two}"), &moved());
        assert_eq!(errors(&r), Vec::<&str>::new(), "{:?}", r.issues);
        assert_eq!(warnings(&r), [slit], "{two}: {:?}", r.issues);
    }
    // Twice round the opening: the slug is loose in the second lap.
    let twice = format!("{start}{0}{0}", square[0]);
    let r = go_with(&twice, &moved());
    assert_eq!(warnings(&r), ["slug-drop"], "{:?}", r.issues);
    let out = twice.replacen("\nX0.\n", "\nM00\nX0.\n", 1);
    clean(&go_with(&out, &moved()));
}

/// The slug is loose, the wire goes back to its start hole, and then cuts new material in the slug.
#[test]
fn a_cut_into_the_slug_of_the_same_pass_is_an_error() {
    let start = "G00 X0. Y0.\nT91\nC001\nG01 X5. Y0.\nY5.\nX-5.\nY-5.\nX5.\nY0.\nX0.\n";
    let with = |stop: &str, more: &str| go_with(&format!("{start}{stop}{more}"), &moved());
    for more in ["Y4.\nX3.\nY-3.\nX0.\nY0.\n", "Y4.\nY0.\n"] {
        let r = with("", more);
        assert_eq!(errors(&r), ["cut-after-drop"], "{more}: {:?}", r.issues);
        // The condition changes nothing.
        let r = with("C002\n", more);
        assert_eq!(errors(&r), ["cut-after-drop"], "{more}: {:?}", r.issues);
        clean(&with("M00\n", more));
        let r = with("M01\n", more);
        assert_eq!((errors(&r), warnings(&r)), (vec![], vec!["optional-stop"]));
        clean(&with("M01\nM00\n", more));
        clean(&go_with(&format!("FLAG2D1\n{start}M01\n{more}"), &moved()));
    }
}

/// An M01 inside a pass can be switched off as one between two passes can.
#[test]
fn an_optional_stop_inside_a_pass_is_a_warning() {
    let r = punched(&format!("M01\n{LAP}X-5.\n"));
    assert_eq!(errors(&r), Vec::<&str>::new(), "{:?}", r.issues);
    assert_eq!(warnings(&r), ["cut-after-drop", "optional-stop"]);
    // Only the lead-out comes after it.
    clean(&punched("M01\nX-5.\n"));
    let start = "G00 X0. Y0.\nT91\nC001\nG01 X5. Y0.\nY5.\nX-5.\nY-5.\nX5.\nY0.\n";
    clean(&go_with(&format!("{start}M01\nX0.\n"), &moved()));
    let two = "X0.\nM01\nX15.\nY5.\nX25.\nY-5.\nX15.\nY0.\nX18.\n";
    let r = go_with(&format!("{start}{two}"), &moved());
    assert_eq!(errors(&r), Vec::<&str>::new(), "{:?}", r.issues);
    assert!(warnings(&r).contains(&"optional-stop"), "{:?}", r.issues);
}

/// Round punches with arcs for leads: the path has no corner where one is let go.
#[test]
fn round_punches_in_one_pass_need_a_stop_after_the_lead_out() {
    let punch = |x: i32| {
        let (l, r) = (x - 2, x + 2);
        format!(
            "G01 X{l}. Y-7.\nG03 X{x}. Y-5. I0. J2.\nG02 X{x}. Y5. I0. J5.\nX{x}. Y-5. I0. J-5.\nG03 X{r}. Y-7. I2. J0.\nG01 X{r}. Y-10.\n"
        )
    };
    let two = |stop: &str| {
        let text = format!("G00 X-2. Y-10.\nT91\nC001\n{}{stop}{}", punch(0), punch(12));
        go_with(&text, &moved())
    };
    let r = two("M00\n");
    clean(&r);
    assert_eq!(pieces(&r, Kind::Part).len(), 2);
    assert_eq!(warnings(&two("")), ["slug-drop"]);
}

#[test]
fn a_cut_into_a_part_after_a_stop_in_the_pass_is_a_warning() {
    let with = |stop: &str| {
        go(&format!(
            "G00 X-5. Y10.\nT91\nC001\nG41 H001\nG01 X0. Y10.\n{LAP}{stop}G40 X10. Y10.\nG01 X-5.\n"
        ))
    };
    assert_eq!(errors(&with("")), ["cut-after-drop"]);
    // The stop makes the cut in the loose part possible; the lead is in the part all the same.
    let r = with("M00\n");
    assert_eq!(errors(&r), ["lead-out-in-part"], "{:?}", r.issues);
    assert_eq!(warnings(&r), ["cut-after-drop"], "{:?}", r.issues);
    // The stop is before the punch came free.
    let early = format!(
        "G00 X-5. Y10.\nT91\nC001\nG41 H001\nG01 X0. Y10.\n{}G40 X10. Y10.\nG01 X-5.\n",
        LAP.replace("Y10.", "Y7.\nM00\nY10.")
    );
    let r = go(&early);
    assert_eq!(errors(&r), ["cut-after-drop"], "{:?}", r.issues);
}
