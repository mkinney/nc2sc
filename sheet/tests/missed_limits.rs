//! The rule for a missed piece with one plate alone in its cut: a piece under crossing leads is named
//! (#220), and a known limit, a right plate that gets the warning `open-cut` (#196).
//! Provenance: our own programs; the first ones are from the review of #217.

mod common;

use common::*;
use nc2sc_sheet::pieces::Kind;
use nc2sc_sheet::{Config, Report, run};

const NONE: [&str; 0] = [];

/// The plate of the issue, 60 by 40 mm, with a notch from X25 to X35 that is cut first. The top comes from
/// the right along Y40, and goes on along `out`. The lead-in starts at Y`lead`.
fn plate(lead: f64, out: &[[f64; 2]]) -> Vec<[f64; 2]> {
    let mut path = vec![
        [35.0, lead],
        [35.0, 10.0],
        [25.0, 10.0],
        [25.0, 40.0],
        [0.0, 40.0],
        [0.0, 0.0],
        [60.0, 0.0],
        [60.0, 40.0],
    ];
    path.extend(out);
    path
}

/// The path, the same the other way round, and its mirror image.
fn ways(path: Vec<[f64; 2]>) -> [Vec<[f64; 2]>; 3] {
    let back = path.iter().rev().copied().collect();
    let mirrored = path.iter().map(|[x, y]| [-x, *y]).collect();
    [path, back, mirrored]
}

fn plain(text: &str) -> Report {
    let cfg = Config {
        offset_path: true,
        sheet: None,
        ..config()
    };
    run(text, "test.nc", &cfg).unwrap().report
}

/// One cut along `path`, the middle of the kerf.
fn one_cut(path: &[[f64; 2]]) -> Report {
    let word = |p: &[f64; 2]| format!("X{:.3} Y{:.3}", p[0], p[1]);
    let blocks = path[1..].iter().map(|p| format!("G1 {} F1000.\n", word(p)));
    let blocks: String = blocks.collect();
    plain(&program(&[cut(&word(&path[0]), blocks.trim_end())]))
}

#[test]
fn a_piece_under_a_lead_out_that_crosses_the_lead_in_is_named() {
    // The notch goes from X25 to X35. The top stops 2 mm short of X25, so the piece in the notch stays on
    // the sheet, and the lead-out at Y46 crosses the lead-in at X35 and cuts a slug off there.
    let program = |out: &str| {
        plain(&format!(
            "G21 G90 G94 G17 G40\nG0 X35. Y50.\nG15\nG16\nG1 Y10. F1000.\nX25.\nY40.\nX0.\nY0.\nX60.\n\
             Y40.\nX27.\nY46.\n{out}\nM205\nM30\n"
        ))
    };
    let r = program("X41.");
    assert_eq!(rules(&r), ["open-cut"], "{:?}", r.issues);
    assert!(r.pass);
    let text = r.issues[0].text.clone();
    for part in [
        "between X25.000 Y10.000 and X35.000 Y40.000 (mm) stays on the sheet",
        "held by the 2.000 mm at X26.000 Y40.000",
    ] {
        assert!(text.contains(part), "{part}: {text}");
    }
    // What comes off is the plate and the slug between the leads, and not the piece of 9 by 29 mm.
    let parts = of(&r, Kind::Part);
    assert_eq!(parts.len(), 2);
    let slug = parts.iter().filter(|p| p.area_mm2 < 50.0);
    assert_eq!(slug.count(), 1);
    // The lead-out that ends before the lead-in cuts no slug off, and the text is the same.
    let r = program("X30.");
    assert_eq!(rules(&r), ["open-cut"], "{:?}", r.issues);
    assert_eq!(r.issues[0].text, text);
}

#[test]
fn the_height_and_the_shape_of_the_crossing_do_not_hide_the_piece() {
    // From a slug that is hardly more than kerf to one of 20 mm. The last lead-out is one slanted line.
    let mut outs: Vec<Vec<[f64; 2]>> = [41.2, 42.0, 46.0, 60.0]
        .map(|high| vec![[27.0, 40.0], [27.0, high], [41.0, high]])
        .to_vec();
    outs.push(vec![[27.0, 40.0], [41.0, 48.0]]);
    for out in outs {
        for path in ways(plate(66.0, &out)) {
            let r = one_cut(&path);
            assert_eq!(rules(&r), ["open-cut"], "{out:?}: {:?}", r.issues);
            assert!(r.pass, "{out:?}");
        }
    }
}

#[test]
fn right_plates_with_leads_that_cross_have_no_missed_piece() {
    // The slug between the leads can have its own warning, `leads-cross`.
    // The piece comes out.
    let closes = plate(50.0, &[[25.0, 40.0], [25.0, 46.0], [41.0, 46.0]]);
    // An open notch: the top stops at the lip, or a lead of 3 mm over the mouth goes up and crosses.
    let open = plate(50.0, &[[35.0, 40.0]]);
    let lead = plate(50.0, &[[32.0, 40.0], [32.0, 46.0], [41.0, 46.0]]);
    for path in [closes, open, lead] {
        let r = one_cut(&path);
        assert!(!rules(&r).contains(&"open-cut"), "{path:?}: {:?}", r.issues);
        assert!(r.pass, "{path:?}");
    }
    // A plate with no notch.
    let full = [
        [30.0, 50.0],
        [30.0, 40.0],
        [60.0, 40.0],
        [60.0, 0.0],
        [0.0, 0.0],
        [0.0, 40.0],
        [33.0, 40.0],
        [33.0, 46.0],
        [26.0, 46.0],
    ];
    for path in ways(full.to_vec()) {
        let r = one_cut(&path);
        assert!(!rules(&r).contains(&"open-cut"), "{:?}", r.issues);
        assert!(r.pass, "{:?}", r.issues);
    }
}

#[test]
fn a_lead_out_that_ends_on_the_lead_in_hides_the_piece() {
    // A known limit: a loop at the lip of a right, open notch ends on the lead-in too.
    let r = one_cut(&plate(66.0, &[[27.0, 40.0], [27.0, 46.0], [35.0, 46.0]]));
    assert_eq!(rules(&r), NONE, "{:?}", r.issues);
    assert!(r.pass);
}

#[test]
fn a_loop_at_a_corner_close_under_the_plates_own_lead_gets_the_warning() {
    // The plate has no notch, but a square loop at its corner X0 Y40. The lead goes `up` mm above the loop.
    for (side, up) in [(3.0, 3.0), (3.0, 5.0), (10.0, 5.0), (3.0, 6.0), (10.0, 6.0)] {
        let high = 40.0 + side + up;
        let mut path = vec![
            [-30.0, high],
            [30.0, high],
            [30.0, 40.0],
            [60.0, 40.0],
            [60.0, 0.0],
            [0.0, 0.0],
            [0.0, 40.0 + side],
            [-side, 40.0 + side],
            [-side, 40.0],
            [30.0, 40.0],
            [30.0, 41.0],
        ];
        // A long lead-in, and the other way round a long lead-out.
        for _ in 0..2 {
            let r = one_cut(&path);
            let found = usize::from(up <= 5.0);
            assert_eq!(
                rules(&r),
                vec!["open-cut"; found],
                "{side}, {up}: {:?}",
                r.issues
            );
            assert!(r.pass, "{side}, {up}");
            path.reverse();
        }
    }
}
