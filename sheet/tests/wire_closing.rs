//! Wire EDM programs (#28): where a contour closes on its own lead, what is beside a start hole, and
//! openings that are all kerf.
//! Provenance: our own programs; the codes from data/ncfacts/sodick-edm.jsonl.

mod wire_common;

use nc2sc_sheet::pieces::Kind;
use nc2sc_sheet::{Config, Report};
use wire_common::*;

/// A punch of 20 by 20 mm at X0 Y0 from a hole at X`x` Y`y`, with a straight lead from there.
fn slanted(x: f64, y: f64, out: &str) -> String {
    format!(
        "G00 X{x:.3} Y{y:.3}\nT91\nC001\nG41 H001\nG01 X0. Y10.\nY20.\nX20.\nY0.\nX0.\nY10.\nG40 {out}\n"
    )
}

fn quiet(r: &Report, what: &str) {
    let all = (errors(r), warnings(r));
    assert_eq!(all, (vec![], vec![]), "{what}: {:?}", r.issues);
}

/// The last cut meets the slit of the lead-in a little before the end of the path.
#[test]
fn a_punch_with_a_slanted_lead_is_right() {
    for (offset, res) in [
        (0.13, None),
        (0.165, Some(0.05)),
        (0.2, None),
        (0.2, Some(0.05)),
    ] {
        {
            let mut cfg = config();
            cfg.resolution = res;
            cfg.wire.offsets = [(1, offset)].into();
            for angle in [5.0_f64, 10.0, 15.0, 22.0, 27.0, 40.0, 60.0] {
                let (s, c) = angle.to_radians().sin_cos();
                let (x, y) = (-5.4 * s, 10.0 - 5.4 * c);
                let r = go_with(&slanted(x, y, &format!("X{x:.3} Y{y:.3}")), &cfg);
                quiet(&r, &format!("{angle} {offset} {res:?}"));
                let part = pieces(&r, Kind::Part);
                assert_eq!(part.len(), 1);
                near(part[0].area_mm2, 400.0, 1.0);
            }
        }
    }
    clean(&go(&slanted(-2.0, 5.0, "X-3.")));
}

#[test]
fn a_punch_with_a_slanted_lead_and_a_tab_is_right() {
    // The tab is cut after a stop, in the same pass, and after a new threading.
    let same = slanted(-2.0, 5.0, "X-2. Y5.").replace("X0.\nY10.\nG40", "X0.\nY8.\nM00\nY10.\nG40");
    let new = "G00 X-2. Y5.\nT91\nC001\nG41 H001\nG01 X0. Y10.\nY20.\nX20.\nY0.\nX0.\nY3.\n\
               G40 X-5.\nT90\nM00\nG00 X-5. Y1.\nT91\nG41 H001\nG01 X0. Y2.9\nY10.\nG40 X-5.\n";
    for text in [&same, new] {
        let r = go(text);
        clean(&r);
        assert_eq!(pieces(&r, Kind::Part).len(), 1);
    }
}

/// Arc leads that touch the contour, from a hole behind them and from one between them.
#[test]
fn a_punch_with_arc_leads_is_right() {
    for r in [1.0, 2.0, 3.0, 4.0, 5.0] {
        for hole in [r + 1.0, 2.0 * r] {
            let (low, high) = (10.0 - r, 10.0 + r);
            let lead_in = format!("G01 X-{r:.1} Y{low:.1}\nG03 X0. Y10. I0. J{r:.1}\n");
            let lead_out =
                format!("G03 X-{r:.1} Y{high:.1} I-{r:.1} J0.\nG40 G01 X-{hole:.1} Y10.\n");
            let run = go(&format!(
                "G00 X-{hole:.1} Y10.\nT91\nC001\nG41 H001\n{lead_in}G01 Y20.\nX20.\nY0.\nX0.\nY10.\n{lead_out}"
            ));
            quiet(&run, &format!("radius {r}, hole {hole}"));
            assert_eq!(pieces(&run, Kind::Part).len(), 1);
        }
    }
}

/// The same place on the side of the slug: a lead at a small angle to the wall.
#[test]
fn a_die_with_a_slanted_lead_is_right() {
    for (x, y) in [("4.", "-4."), ("4.3", "-4."), ("3.", "-3.")] {
        let r = go(&format!(
            "G00 X{x} Y{y}\nT91\nC001\nG41 H001\nG01 X5. Y0.\nY5.\nX-5.\nY-5.\nX5.\nY0.\nG40 X{x} Y{y}\n"
        ));
        quiet(&r, x);
        assert_eq!(pieces(&r, Kind::Part).len(), 0);
    }
}

/// A cut on into the part is still told, also from a slanted lead.
#[test]
fn a_cut_into_the_loose_part_stays_an_error() {
    let r = go(&slanted(-2.0, 5.0, "X10. Y10.\nX-3."));
    assert!(errors(&r).contains(&"cut-after-drop"), "{:?}", r.issues);
}

/// Slots and round openings that are all kerf: nothing comes free, and nothing has to.
#[test]
fn an_opening_that_leaves_no_slug_is_right() {
    for half in ["25", "3", "35", "4"] {
        let r = go(&format!(
            "G00 X-4. Y0.\nT91\nC001\nG41 H001\nG01 X-4. Y-.{half}\nX5.\nY.{half}\nX-5.\nY-.{half}\nX-4.\nG40 X-4. Y0.\n"
        ));
        quiet(&r, half);
        let said = r.issues.iter().any(|i| i.rule == "no-slug");
        assert!(said, "{:?}", r.issues);
        let wide = 2.0 * format!("0.{half}").parse::<f64>().unwrap();
        near(r.kerf_area_mm2, 10.0 * wide, 0.3);
    }
    for r in ["3", "4", "5", "6"] {
        let run = go(&format!(
            "G00 X0. Y0.\nT91\nC001\nG41 H001\nG01 X.{r} Y0.\nG03 X-.{r} Y0. I-.{r} J0.\nX.{r} Y0. I.{r} J0.\nG40 G01 X0.\n"
        ));
        quiet(&run, r);
    }
}

#[test]
fn a_slot_that_is_not_right_is_told() {
    // A side is missing; the offset is on the other side; one end is 2 mm short.
    for (side, rest) in [
        ("G41", "X5.\nY.3\nG40 X4.\n"),
        ("G42", "X5.\nY.3\nX-5.\nY-.3\nX-4.\nG40 X-4. Y0.\n"),
        ("G41", "X5.\nY.3\nX-2.\nG40 X-1.8 Y.6\n"),
    ] {
        let r = go(&format!(
            "G00 X-4. Y0.\nT91\nC001\n{side} H001\nG01 X-4. Y-.3\n{rest}"
        ));
        let told = errors(&r).len() + warnings(&r).len();
        assert!(told > 0, "{side} {rest}: {:?}", r.issues);
    }
    // Out and back on one line with no offset goes round nothing.
    let cfg = Config {
        kerf: Some(0.4),
        offset_path: true,
        ..config()
    };
    let r = go_with("G00 X0. Y0.\nT91\nC001\nG01 X8. Y0.\nX0.\n", &cfg);
    assert!(errors(&r).len() + warnings(&r).len() > 0, "{:?}", r.issues);
}

/// A hole on the edge of what stays is an error, with an offset and without one.
#[test]
fn a_start_hole_on_the_contour_is_an_error() {
    let die = "X5. Y0.\nY5.\nX-5.\nY-5.\nX5.\nY0.\n";
    let r = go(&format!(
        "G00 X4.9 Y0.\nT91\nC001\nG41 H001\nG01 {die}G40 X4.9\n"
    ));
    assert!(!errors(&r).is_empty(), "{:?}", r.issues);
    // A long lead that runs close to the wall.
    let r = go(&format!(
        "G00 X4.95 Y-3.\nT91\nC001\nG41 H001\nG01 {die}G40 X4.95 Y-3.\n"
    ));
    assert!(
        !errors(&r).is_empty() || !warnings(&r).is_empty(),
        "{:?}",
        r.issues
    );
    let cfg = Config {
        kerf: Some(0.4),
        offset_path: true,
        ..config()
    };
    let r = go_with(&format!("G00 X5. Y0.\nT91\nC001\nG01 {die}"), &cfg);
    assert_eq!(errors(&r), ["start-on-edge"], "{:?}", r.issues);
}

/// Leads from many sides: where the wire meets the contour at an angle its path begins later.
#[test]
fn a_whole_contour_with_any_lead_is_whole() {
    for at in ["X3. Y3.", "X-4. Y4.", "X4. Y2.", "X4.6 Y3."] {
        let r = go(&format!(
            "G00 {at}\nT91\nC001\nG41 H001\nG01 X5. Y0.\nY5.\nX-5.\nY-5.\nX5.\nY0.\nG40 {at}\n"
        ));
        quiet(&r, at);
    }
    for at in ["X-5. Y25.", "X-1. Y20.", "X-10. Y12.", "X-5. Y-5."] {
        let r = go(&format!(
            "G00 {at}\nT91\nC001\nG41 H001\nG01 X0. Y10.\nY20.\nX20.\nY0.\nX0.\nY10.\nG40 {at}\n"
        ));
        quiet(&r, at);
    }
}
