//! The metal in a notch of a part that came out: an error, unless the user says with `--may-stay` that
//! it may stay there (#155). Provenance: our own programs.

mod common;

use common::*;
use gcode_sim::issue::{Issue, Severity};
use nc2sc_sheet::field::Sheet;
use nc2sc_sheet::pieces::Kind;
use nc2sc_sheet::process::ProcessOptions;
use nc2sc_sheet::{Config, Report};

fn with(cuts: &[String], places: &[[f64; 2]]) -> Report {
    let cfg = Config {
        offset_path: true,
        sheet: Some(Sheet {
            min: [-30.0, -30.0],
            max: [130.0, 110.0],
        }),
        process: ProcessOptions {
            may_stay: places.to_vec(),
            ..ProcessOptions::default()
        },
        ..config()
    };
    go_with(cuts, &cfg).report
}

fn all<'a>(r: &'a Report, rule: &str) -> Vec<&'a Issue> {
    r.issues.iter().filter(|i| i.rule == rule).collect()
}

/// A wanted piece of 10 by 30 mm in the notch of a plate, 2 mm short at the mouth, and the plate round
/// it in two cuts.
fn missed() -> [String; 2] {
    [
        cut(
            "X27. Y46.",
            "G1 Y40. F1000.\nX35.\nY10.\nX25.\nY40.\nX0.\nY0.\nX-5. Y-3.",
        ),
        cut("X-4. Y-5.", "G1 X0. Y0. F1000.\nX60.\nY40.\nX35."),
    ]
}

/// The plate of #155: its notch has a tongue that is scrap, held by 5 mm.
fn plate() -> [String; 2] {
    [
        cut(
            "X31. Y39.",
            "G1 X34. Y36. F1000.\nY28.\nX40.\nY18.\nX20.\nY28.\nX26.\nY40.\nX0.\nY0.\nX-5. Y-3.",
        ),
        cut(
            "X-4. Y-5.",
            "G1 X0. Y0. F1000.\nX60.\nY40.\nX34.\nY36.\nX32.",
        ),
    ]
}

#[test]
fn a_piece_missed_at_the_mouth_of_a_notch_is_an_error() {
    let r = with(&missed(), &[]);
    assert_eq!(rules(&r), ["not-closed"], "{:?}", r.issues);
    assert!(!r.pass);
    // What is left behind, and where.
    let text = &r.issues[0].text;
    for part in [
        "leaves metal in a notch of the part round it: the piece between X25.000 Y10.000 and X35.000 Y40.000",
        "held by the 2.000 mm at X26.000 Y40.000",
        "--may-stay 30.000,",
        "--tabs <mm>",
    ] {
        assert!(text.contains(part), "{part}: {text}");
    }
    // The right part has the same metal, so it is the same error.
    let r = with(&plate(), &[]);
    assert_eq!(rules(&r), ["not-closed"], "{:?}", r.issues);
    assert!(!r.pass);
}

#[test]
fn metal_that_the_user_lets_stay_is_a_warning() {
    for (cuts, place, width) in [
        (plate(), [30.0, 23.0], "5.000"),
        (missed(), [30.0, 20.0], "2.000"),
    ] {
        let r = with(&cuts, &[place]);
        assert_eq!(rules(&r), ["open-cut"], "{:?}", r.issues);
        assert!(r.pass);
        let text = &r.issues[0].text;
        assert!(text.contains(&format!("held by the {width} mm")), "{text}");
        assert!(text.contains("--may-stay says that it may"), "{text}");
        assert_eq!(of(&r, Kind::Part).len(), 1);
    }
}

#[test]
fn a_place_elsewhere_lets_nothing_stay() {
    // On the plate, on the sheet beside it, off the sheet, in the kerf of the notch, and just past
    // the mouth.
    for place in [
        [10.0, 20.0],
        [-20.0, -20.0],
        [500.0, 500.0],
        [25.0, 20.0],
        [30.0, 42.0],
    ] {
        let r = with(&missed(), &[place]);
        assert_eq!(all(&r, "not-closed").len(), 1, "{place:?}: {:?}", r.issues);
        assert_eq!(all(&r, "may-stay").len(), 1, "{place:?}: {:?}", r.issues);
        assert!(!r.pass);
    }
    // A program with nothing to let stay.
    let r = with(&[outline()], &[[20.0, 15.0]]);
    let slip = all(&r, "may-stay");
    assert_eq!(slip.len(), 1);
    assert_eq!(slip[0].severity, Severity::Warning);
}

/// A plate with two notches in its upper side, the first cut round both, each 2 mm short at its mouth.
fn two_notches() -> [String; 2] {
    [
        cut(
            "X57. Y46.",
            "G1 Y40. F1000.\nX65.\nY10.\nX55.\nY40.\nX35.\nY10.\nX25.\nY40.\nX33.\nX25.\nX0.\nY0.\nX-5. Y-3.",
        ),
        cut("X-4. Y-5.", "G1 X0. Y0. F1000.\nX90.\nY40.\nX65."),
    ]
}

#[test]
fn a_place_is_for_one_notch_and_not_for_the_plate() {
    // Two plates, each with a notch: the place in one says nothing of the other one.
    let there = |c: String| {
        let words = c.split_inclusive([' ', '\n']).map(|w| {
            let x = w.trim().strip_prefix('X').and_then(|x| x.parse().ok());
            x.map_or(w.to_string(), |x: f64| {
                format!("X{:.1}{}", x + 65.0, &w[w.len() - 1..])
            })
        });
        words.collect::<String>()
    };
    let two = [missed().to_vec(), missed().map(there).to_vec()].concat();
    for (places, errors, warnings) in [
        (vec![], 2, 0),
        (vec![[30.0, 20.0]], 1, 1),
        (vec![[95.0, 20.0]], 1, 1),
        (vec![[30.0, 20.0], [95.0, 20.0]], 0, 2),
    ] {
        let r = with(&two, &places);
        let found = [all(&r, "not-closed").len(), all(&r, "open-cut").len()];
        assert_eq!(found, [errors, warnings], "{places:?}: {:?}", r.issues);
        assert_eq!(r.pass, errors == 0);
    }
}

#[test]
fn a_second_notch_of_the_same_cut_stays_an_error() {
    assert!(!with(&two_notches(), &[]).pass);
    for place in [[60.0, 20.0], [30.0, 20.0]] {
        let r = with(&two_notches(), &[place]);
        assert_eq!(all(&r, "not-closed").len(), 1, "{place:?}: {:?}", r.issues);
        assert!(!r.pass, "{place:?}");
    }
    let r = with(&two_notches(), &[[60.0, 20.0], [30.0, 20.0]]);
    assert_eq!(rules(&r), ["open-cut", "open-cut"], "{:?}", r.issues);
    assert!(r.pass);
}

#[test]
fn a_part_that_is_not_in_a_notch_cannot_be_let_stay() {
    // An outline that stops 2 mm short, and the plate whose second cut is forgotten.
    let short = cut(
        "X20. Y46.",
        "G1 Y40. F1000.\nX60.\nY0.\nX0.\nY40.\nX18.\nX10. Y46.",
    );
    let [first, _] = missed();
    for (cuts, place) in [([short], [30.0, 20.0]), ([first], [30.0, 20.0])] {
        let r = with(&cuts, &[place]);
        assert_eq!(all(&r, "not-closed").len(), 1, "{:?}", r.issues);
        assert_eq!(all(&r, "may-stay").len(), 1, "{:?}", r.issues);
        assert!(!r.pass);
    }
}

#[test]
fn the_command_line_takes_one_place_for_each_option() {
    let dir = std::env::temp_dir().join(format!("nc2sc-may-stay-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("notch.nc");
    std::fs::write(&file, program(&missed())).unwrap();
    let go = |control: &str, more: &[&str]| {
        let mut c = std::process::Command::new(env!("CARGO_BIN_EXE_sheet-sim"));
        c.arg(&file)
            .args(["--control", control, "--thickness", "3"]);
        c.args(["--kerf", "1", "--offset-path", "--format", "brief", "--out"]);
        let out = c.arg(&dir).args(more).output().unwrap();
        let text = [out.stdout, out.stderr].concat();
        (
            out.status.code(),
            String::from_utf8_lossy(&text).into_owned(),
        )
    };
    let plasma = "tormach-plasma";
    assert_eq!(go(plasma, &[]).0, Some(1));
    assert_eq!(go(plasma, &["--may-stay", "30,20"]).0, Some(0));
    let (code, text) = go(plasma, &["--may-stay", "30,20", "--may-stay", "-3,9"]);
    assert_eq!(code, Some(0));
    assert!(text.contains("--may-stay -3.000,9.000"), "{text}");
    for bad in ["30", "30,20,40,30", "30,x", "nan,2"] {
        assert_eq!(go(plasma, &["--may-stay", bad]).0, Some(2), "{bad}");
    }
    let (code, text) = go("sodick-mark25", &["--may-stay", "30,20"]);
    assert_eq!(code, Some(2));
    assert!(text.contains("not read for a wire EDM control"), "{text}");
    std::fs::remove_dir_all(&dir).unwrap();
}
