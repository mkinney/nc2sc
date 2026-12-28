//! Known limits of the rule for a missed piece, with one plate alone in its cut (#196): a piece that stays
//! on the sheet with no message at all (#220), and a right plate that gets the warning `open-cut`.
//! Provenance: our own programs; both are from the review of #217.

mod common;

use common::*;
use nc2sc_sheet::pieces::Kind;
use nc2sc_sheet::{Config, Report, run};

const NONE: [&str; 0] = [];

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
fn a_lead_out_over_the_lead_in_of_a_plate_alone_has_no_message() {
    // The notch goes from X25 to X35. The top stops 2 mm short of X25, so the piece in the notch stays on
    // the sheet, and the lead-out at Y46 crosses the lead-in at X35. No contour closes: no `leads-cross`.
    let program = |out: &str| {
        plain(&format!(
            "G21 G90 G94 G17 G40\nG0 X35. Y50.\nG15\nG16\nG1 Y10. F1000.\nX25.\nY40.\nX0.\nY0.\nX60.\n\
             Y40.\nX27.\nY46.\n{out}\nM205\nM30\n"
        ))
    };
    let r = program("X41.");
    assert_eq!(rules(&r), NONE, "{:?}", r.issues);
    assert!(r.pass);
    // What comes off is the plate and the slug between the leads, and not the piece of 9 by 29 mm.
    let parts = of(&r, Kind::Part);
    assert_eq!(parts.len(), 2);
    let slug = parts.iter().filter(|p| p.area_mm2 < 50.0);
    assert_eq!(slug.count(), 1);
    // The lead-out that ends before the lead-in cuts no slug off, and the piece is named.
    let r = program("X30.");
    assert_eq!(rules(&r), ["open-cut"], "{:?}", r.issues);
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
