//! Metal that a cut leaves in a notch of a part (#182): the text that names it and the place that it
//! offers for `--may-stay`, more forms of the notch, and leads beside its mouth. The option itself is in
//! may_stay.rs. Provenance: our own programs; the first two are those of #155 and #165.

mod common;

use common::*;
use gcode_sim::issue::Severity;
use nc2sc_sheet::field::Sheet;
use nc2sc_sheet::pieces::Kind;
use nc2sc_sheet::{Config, Report};

fn check(cuts: &[String], places: &[[f64; 2]]) -> Report {
    let mut cfg = Config {
        offset_path: true,
        sheet: Some(Sheet {
            min: [-30.0, -30.0],
            max: [230.0, 110.0],
        }),
        ..config()
    };
    cfg.process.may_stay = places.to_vec();
    go_with(cuts, &cfg).report
}

/// A right part of 60 by 40 mm in two cuts, with a notch that is wider inside. The first cut starts in
/// the neck, from X26 to X`right`, and the tongue in the notch stays on the sheet.
fn notched(right: f64, down: f64) -> [String; 2] {
    let (lead, y) = (right - 3.0, 40.0 - down);
    let first = format!(
        "G1 X{right:.1} Y{y:.1} F1000.\nY28.\nX40.\nY18.\nX20.\nY28.\nX26.\nY40.\nX0.\nY0.\nX-5. Y-3."
    );
    let end = right - 2.0;
    let rest = format!("G1 X0. Y0. F1000.\nX60.\nY40.\nX{right:.1}\nY{y:.1}\nX{end:.1}");
    [
        cut(&format!("X{lead:.1} Y39."), &first),
        cut("X-4. Y-5.", &rest),
    ]
}

/// A wanted piece of 10 by 30 mm at X`x` that fills a notch and is missed at the mouth, and the plate of
/// 60 by 40 mm round it in the same cut. Its last side is `gap` mm short.
fn filled(x: f64, gap: f64) -> [String; 2] {
    let [l, a, b, r] = [0.0, 25.0, 35.0, 60.0].map(|v| v + x);
    let start = a + gap;
    let first = format!(
        "G1 Y40. F1000.\nX{b:.1}\nY10.\nX{a:.1}\nY40.\nX{l:.1}\nY0.\nX{:.1} Y-3.",
        l - 5.0
    );
    let rest = format!("G1 X{l:.1} Y0. F1000.\nX{r:.1}\nY40.\nX{b:.1}");
    [
        cut(&format!("X{start:.1} Y46."), &first),
        cut(&format!("X{:.1} Y-5.", l - 4.0), &rest),
    ]
}

/// The place that the text gives for the option.
fn offered(text: &str) -> [f64; 2] {
    let place = text.split("--may-stay ").nth(1).unwrap();
    let mut both = place.split(',').map(|v| v.parse().unwrap());
    [both.next().unwrap(), both.next().unwrap()]
}

#[test]
fn a_piece_missed_at_the_mouth_of_a_notch_is_an_error() {
    for gap in [2.0, 3.0, 4.5] {
        let r = check(&filled(0.0, gap), &[]);
        assert_eq!(rules(&r), ["not-closed"], "{gap}: {:?}", r.issues);
        assert!(!r.pass);
        let parts = of(&r, Kind::Part);
        assert_eq!((parts.len(), parts[0].freed_by_cut), (1, Some(2)));
    }
    let r = check(&filled(0.0, 2.0), &[]);
    let text = &r.issues[0].text;
    // What is left behind, and where.
    for said in [
        "cut 1 ",
        "between X25.000 Y10.000 and X35.000 Y40.000",
        "held by the 2.000 mm at X26.000 Y40.000",
        "does not come out",
        "--may-stay 30.000,",
    ] {
        assert!(text.contains(said), "{said}: {text}");
    }
}

#[test]
fn the_tongue_of_a_right_part_needs_the_option() {
    for (right, down) in [
        (31.0, 2.0),
        (31.0, 6.0),
        (32.0, 4.0),
        (34.0, 4.0),
        (34.0, 6.0),
    ] {
        let cuts = notched(right, down);
        let r = check(&cuts, &[]);
        assert_eq!(rules(&r), ["not-closed"], "{right} {down}: {:?}", r.issues);
        assert!(!r.pass);
        // With the place that the text offers, the right part passes with a warning.
        let place = offered(&r.issues[0].text);
        let r = check(&cuts, &[place]);
        assert_eq!(rules(&r), ["open-cut"], "{right} {down}: {:?}", r.issues);
        assert_eq!(r.issues[0].severity, Severity::Warning);
        assert!(r.pass);
        assert_eq!(of(&r, Kind::Part).len(), 1);
    }
    // A neck that is wider than five kerfs at each end of the cut was never an error.
    let r = check(&notched(38.0, 4.0), &[]);
    assert_eq!(rules(&r), ["open-cut"], "{:?}", r.issues);
    let r = check(&notched(34.0, 4.0), &[[30.0, 23.0]]);
    let text = &r.issues[0].text;
    assert!(text.contains("held by the 5.000 mm at X"), "{text}");
    assert!(text.contains("--may-stay says that it may"), "{text}");
}

#[test]
fn the_option_is_for_one_place_and_not_for_the_plate() {
    // Two plates, each with a piece that stays in its notch.
    let cuts = [filled(0.0, 2.0), filled(100.0, 2.0)].concat();
    let r = check(&cuts, &[]);
    assert_eq!(rules(&r), ["not-closed"; 2], "{:?}", r.issues);
    let places = [0, 1].map(|k| offered(&r.issues[k].text));
    for place in places {
        let r = check(&cuts, &[place]);
        assert_eq!(rules(&r), ["not-closed", "open-cut"], "{:?}", r.issues);
        assert!(!r.pass);
    }
    let r = check(&cuts, &places);
    assert_eq!(rules(&r), ["open-cut"; 2], "{:?}", r.issues);
    assert!(r.pass);
}

#[test]
fn each_notch_of_one_cut_needs_its_own_place() {
    // Pieces of 10 by 30 mm at X45 and X10. The first one is missed at the start of the cut, 2 mm wide,
    // and the second one at its end.
    let first = "G1 Y40. F1000.\nX55.\nY10.\nX45.\nY40.\nX20.\nY10.\nX10.\nY40.\nX18.\nY46.";
    let rest = "G1 X10. Y40. F1000.\nX0.\nY0.\nX60.\nY40.\nX55.";
    let cuts = [cut("X47. Y46.", first), cut("X10. Y46.", rest)];
    let r = check(&cuts, &[]);
    assert_eq!(rules(&r), ["not-closed"; 2], "{:?}", r.issues);
    let one = check(&cuts, &[[50.0, 20.0]]);
    assert_eq!(rules(&one), ["not-closed", "open-cut"], "{:?}", one.issues);
    assert!(!one.pass);
    let both = check(&cuts, &[[50.0, 20.0], [15.0, 25.0]]);
    assert_eq!(rules(&both), ["open-cut"; 2], "{:?}", both.issues);
    assert!(both.pass);
}

#[test]
fn a_place_that_is_in_no_such_metal_changes_nothing() {
    // In the plate, in the kerf, in the skeleton, and off the sheet.
    for place in [[10.0, 20.0], [25.0, 20.0], [30.0, 60.0], [900.0, 20.0]] {
        let r = check(&filled(0.0, 2.0), &[place]);
        assert_eq!(
            rules(&r),
            ["not-closed", "may-stay"],
            "{place:?}: {:?}",
            r.issues
        );
        assert!(!r.pass);
    }
    // One place is right and the other one is not.
    let r = check(&filled(0.0, 2.0), &[[30.0, 20.0], [10.0, 20.0]]);
    assert_eq!(rules(&r), ["may-stay", "open-cut"], "{:?}", r.issues);
    assert!(r.issues[0].text.contains("--may-stay 10.000,20.000"));
}

#[test]
fn the_option_excuses_no_other_missed_end() {
    // A part whose last side stops 3 mm short, alone on the sheet.
    let sides = "G1 X30. Y40. F1000.\nX60.\nY0.\nX0.\nY40.\nX27.\nX22. Y46.";
    let r = check(&[cut("X36. Y46.", sides)], &[[30.0, 20.0]]);
    assert_eq!(rules(&r), ["not-closed", "may-stay"], "{:?}", r.issues);
    assert!(!r.pass);
    // The second cut is forgotten: no part came out round the tongue.
    let [first, _] = notched(34.0, 4.0);
    let r = check(&[first], &[[30.0, 23.0]]);
    assert_eq!(rules(&r), ["not-closed", "may-stay"], "{:?}", r.issues);
    assert!(!r.pass);
}

#[test]
fn a_lead_out_beside_the_mouth_of_the_same_notch_needs_no_place_of_its_own() {
    // The last side of the piece stops 3 mm short, and the lead-out ends 4.3 mm from the same corner.
    let first = "G1 X0. Y0. F1000.\nY40.\nX25.\nY10.\nX35.\nY40.\nX28.\nX27.5 Y43.5";
    let rest = "G1 X35. Y40. F1000.\nX60.\nY0.\nX0.\nX-5. Y-1.";
    let cuts = [cut("X-4. Y-5.", first), cut("X35. Y46.", rest)];
    let r = check(&cuts, &[]);
    assert_eq!(rules(&r), ["not-closed"], "{:?}", r.issues);
    let r = check(&cuts, &[offered(&r.issues[0].text)]);
    assert_eq!(rules(&r), ["open-cut"], "{:?}", r.issues);
    assert!(r.pass);
}

#[test]
fn a_lead_that_closes_does_not_hide_the_missed_piece() {
    let with = |out: &str| filled(0.0, 2.0).map(|c| c.replace("X-5.0 Y-3.\n", out));
    // The lead-out comes back beside the last side: no piece, then a slug of its own.
    for (out, pass) in [("X-0.9\nY3.5\n", false), ("X-5.\nY8.\nX0.\n", true)] {
        let cuts = with(out);
        let r = check(&cuts, &[]);
        assert_eq!(rules(&r), ["not-closed"], "{out}: {:?}", r.issues);
        assert_eq!(r.pass, pass, "{out}");
        let text = &r.issues[0].text;
        assert!(text.contains("between X25.000 Y10.000"), "{text}");
        let r = check(&cuts, &[offered(text)]);
        assert_eq!(rules(&r), ["open-cut"], "{out}: {:?}", r.issues);
        assert!(r.pass);
    }
}

#[test]
fn a_tab_in_the_mouth_of_a_notch_is_allowed_with_its_own_option() {
    let mut cfg = Config {
        offset_path: true,
        ..config()
    };
    let cuts = filled(0.0, 2.0);
    let r = go_with(&cuts, &cfg).report;
    assert_eq!(rules(&r), ["not-closed"], "{:?}", r.issues);
    assert!(r.issues[0].text.contains("--tabs <mm>"));
    cfg.process.tabs = Some(1.0);
    let r = go_with(&cuts, &cfg).report;
    assert!(r.pass && rules(&r).is_empty(), "{:?}", r.issues);
}
