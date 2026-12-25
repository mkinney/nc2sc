//! An outline with a side missing, and the scrap in a notch that is meant to stay (#155).
//! Provenance: our own programs; the first of each test is from the issue.

mod common;

use common::*;
use nc2sc_sheet::field::Sheet;
use nc2sc_sheet::pieces::Kind;
use nc2sc_sheet::process::ProcessOptions;
use nc2sc_sheet::{Config, Report};

fn check(cuts: &[String]) -> Report {
    check_with(cuts, &[])
}

fn check_with(cuts: &[String], may_stay: &[[f64; 2]]) -> Report {
    let cfg = Config {
        offset_path: true,
        sheet: Some(Sheet {
            min: [-30.0, -30.0],
            max: [130.0, 110.0],
        }),
        process: ProcessOptions {
            may_stay: may_stay.to_vec(),
            ..ProcessOptions::default()
        },
        ..config()
    };
    go_with(cuts, &cfg).report
}

#[test]
fn a_missing_side_is_named_when_a_lead_ends_beside_a_side() {
    for (sides, end) in [
        // The bottom side is forgotten, and the lead-out turns up beside the last side.
        ("X0. Y0. F1000.\nY30.\nX40.\nY0.", "X41. Y0.8\nY3."),
        ("X0. Y0. F1000.\nY30.\nX40.\nY0.", "X40.5 Y2.\nY14."),
        // The other way round the part.
        ("X0. Y30. F1000.\nY0.\nX40.\nY30.", "X41. Y29.2\nY27."),
    ] {
        let r = check(&[cut("X-5. Y-5.", &format!("G1 {sides}\n{end}"))]);
        assert_eq!(rules(&r), ["open-cut"], "{end}: {:?}", r.issues);
        assert!(r.issues[0].text.contains("A side can be missing"));
        assert!(of(&r, Kind::Part).is_empty());
    }
}

#[test]
fn an_outline_that_closes_is_not_called_open() {
    // A circle that is all kerf, with and without leads, and an outline with the same lead-out.
    let dot = cut("X10. Y10.", "G1 X10.6 F1000.\nG3 I-0.6 J0.\nG1 X10.");
    let bare = cut("X10.6 Y10.", "G3 I-0.6 J0. F1000.");
    let whole = cut(
        "X-5. Y-5.",
        "G1 X0. Y0. F1000.\nY30.\nX40.\nY0.\nX0.\nX-1. Y0.8\nY3.",
    );
    for (cuts, parts) in [([dot], 0), ([bare], 0), ([whole], 1)] {
        let r = check(&cuts);
        assert!(!rules(&r).contains(&"open-cut"), "{cuts:?}: {:?}", r.issues);
        assert_eq!(of(&r, Kind::Part).len(), parts);
    }
}

/// A part of 60 by 40 mm in two cuts, with a notch that is wider inside. The first cut starts in the
/// neck, from X26 to X`right`, and the tongue in the notch stays on the sheet.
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

#[test]
fn the_tongue_in_the_notch_of_a_part_can_stay_when_the_user_says_so() {
    let mut refused = 0;
    for right in [31.0, 32.0, 34.0, 38.0] {
        for down in [2.0, 4.0, 6.0] {
            let cuts = notched(right, down);
            // Refused without the user's word, as in 0.2.0. Where the mouth is wider than five
            // kerfs it is an open cut, and no word is needed.
            let mut r = check(&cuts);
            if !r.pass {
                assert_eq!(rules(&r), ["not-closed"], "{right} {down}: {:?}", r.issues);
                r = check_with(&cuts, &[[30.0, 23.0]]);
                refused += 1;
            }
            assert_eq!(rules(&r), ["open-cut"], "{right} {down}: {:?}", r.issues);
            assert!(r.pass);
            let parts = of(&r, Kind::Part);
            assert_eq!((parts.len(), parts[0].freed_by_cut), (1, Some(2)));
        }
    }
    assert_eq!(refused, 8, "of 12");
    let r = check_with(&notched(34.0, 4.0), &[[30.0, 23.0]]);
    let text = &r.issues[0].text;
    assert!(text.contains("held by the 5.000 mm"), "{text}");
}

#[test]
fn what_is_held_is_an_error_when_no_part_came_out_round_it() {
    // The second cut is forgotten.
    let [first, _] = notched(34.0, 4.0);
    let r = check(&[first]);
    assert_eq!(rules(&r), ["not-closed"], "{:?}", r.issues);
    assert!(!r.pass);
    // A wanted part that fills the notch of a different one, 2 to 5 mm short at the mouth. The part
    // round it does come out, but in cuts of its own.
    for end in [33.0, 30.0] {
        let filling = cut(
            "X34. Y46.",
            &format!("G1 X35. Y40. F1000.\nY10.\nX25.\nY40.\nX{end:.0}\nX28. Y45."),
        );
        let round = [
            cut("X25. Y40.", "G1 X0. F1000.\nY0.\nX-5. Y-3."),
            cut("X-5. Y-5.", "G1 X0. Y0. F1000.\nX60.\nY40.\nX35."),
        ];
        let r = check(&[vec![filling], round.to_vec()].concat());
        assert!(rules(&r).contains(&"not-closed"), "{end}: {:?}", r.issues);
        assert!(!r.pass);
        assert_eq!(of(&r, Kind::Part).len(), 1);
    }
}

#[test]
fn the_error_says_how_to_allow_a_tab() {
    // The two ends of the path, and two places between the leads.
    let sides = "G1 Y30. F1000.\nX40.\nY0.\nX0.\nY30.\nX18.";
    for (at, blocks) in [
        ("X20. Y40.", format!("{sides}\nX10. Y40.")),
        (
            "X20. Y30.",
            sides.replace("Y30. F1000.\nX40.", "X40. F1000."),
        ),
    ] {
        let r = check(&[cut(at, &blocks)]);
        assert_eq!(rules(&r), ["not-closed"], "{:?}", r.issues);
        assert!(r.issues[0].text.contains("--tabs <mm>"), "{:?}", r.issues);
    }
}

/// Two squares of 20 mm in one cut, and a third of `size` mm whose last side stops `gap` mm short.
fn chain(size: f64, gap: f64) -> String {
    let (right, end) = (60.0 + size, 60.0 + gap);
    let squares =
        "X0. Y0. F1000.\nY20.\nX20.\nY0.\nX0.\nY-8.\nX30.\nY0.\nY20.\nX50.\nY0.\nX30.\nY-8.";
    cut(
        "X-10. Y-10.",
        &format!("G1 {squares}\nX60.\nY0.\nY{size:.1}\nX{right:.1}\nY0.\nX{end:.1}\nY-15."),
    )
}

#[test]
fn a_missed_part_in_a_chain_is_named_when_its_gap_is_wide_for_it() {
    for (size, gap, wanted) in [
        // Up to the average width of the part, and past it: that said nothing.
        (12.0, 4.5, vec!["not-closed"]),
        (8.0, 4.5, vec!["open-cut"]),
        (7.0, 4.0, vec!["open-cut"]),
        // It closes.
        (8.0, 0.0, vec![]),
        (7.0, 0.0, vec![]),
    ] {
        let r = check(&[chain(size, gap)]);
        assert_eq!(rules(&r), wanted, "{size} {gap}: {:?}", r.issues);
        assert_eq!(of(&r, Kind::Part).len(), if gap > 0.0 { 2 } else { 3 });
        // The program can be right, so it passes.
        assert!(r.pass);
    }
    let text = &check(&[chain(8.0, 4.5)]).issues[0].text;
    assert!(text.contains("comes back to 4.500 mm"), "{text}");
}

#[test]
fn slots_on_purpose_in_a_chain_say_nothing() {
    // A square, and then a U and a zigzag with sides 3 mm apart in the same cut.
    let square = "G1 X0. Y0. F1000.\nY20.\nX20.\nY0.\nX0.\nY-8.\nX40.";
    for slot in [
        "Y0.\nX90.\nY3.\nX40.\nX34. Y9.",
        "Y0.\nX90.\nY3.\nX40.\nY6.\nX90.\nY9.\nX40.\nX34. Y15.",
    ] {
        let r = check(&[cut("X-10. Y-10.", &format!("{square}\n{slot}"))]);
        assert_eq!(rules(&r), Vec::<&str>::new(), "{slot}: {:?}", r.issues);
        assert_eq!(of(&r, Kind::Part).len(), 1);
    }
}
