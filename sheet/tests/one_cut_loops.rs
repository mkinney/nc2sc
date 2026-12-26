//! Corner loops at the lips of an open notch and leads over its mouth, in one single cut round the part:
//! no error for a right part, and one for a missed piece (#186).
//! Provenance: our own programs.

mod common;

use common::*;
use nc2sc_sheet::codes::Jet;
use nc2sc_sheet::field::Sheet;
use nc2sc_sheet::pieces::Kind;
use nc2sc_sheet::process::ProcessOptions;
use nc2sc_sheet::{Config, Report, run};

const NONE: [&str; 0] = [];

#[derive(Debug, Clone, Copy, PartialEq)]
enum Shape {
    Square,
    Triangle,
    Round,
}

const SHAPES: [Shape; 3] = [Shape::Square, Shape::Triangle, Shape::Round];

/// The control, the codes that start and end the cut, and the kerf.
type Way = (&'static str, &'static str, &'static str, f64);

const PLASMA: Way = ("tormach-plasma", "G15\nG16", "M205", 1.0);
const WIDE_PLASMA: Way = ("tormach-plasma", "G15\nG16", "M205", 1.5);
const LASER: Way = ("grbl-laser", "M3 S1000", "M5", 0.2);
const JET: Way = ("waterjet-iso", "M10\nM12\nG4 P1.", "M13\nM11", 1.0);

fn config_of((control, _, _, kerf): Way) -> Config {
    let jet = control == "waterjet-iso";
    Config {
        control: control.into(),
        sheet: Some(Sheet {
            min: [-6.0, -6.0],
            max: [66.0, 58.0],
        }),
        kerf: Some(kerf),
        resolution: None,
        offset_path: true,
        process: ProcessOptions {
            jet: Jet {
                water: jet.then_some([10, 11]),
                abrasive: jet.then_some([12, 13]),
            },
            ..ProcessOptions::default()
        },
        ..config()
    }
}

/// `blocks` is the cut after its pierce.
fn go_way((_, on, off, _): Way, pierce: &str, blocks: &str, cfg: &Config) -> Report {
    let text = format!("G21 G90 G94 G17 G40\nG0 {pierce}\n{on}\n{blocks}\n{off}\nM30\n");
    run(&text, "loops.nc", cfg).unwrap().report
}

/// A plate of 60 by 40 mm with an open notch of `wide` mm at X30, 30 mm deep, and a loop of `size` mm
/// in the scrap at each of its lips. `sign` is -1 for the plate mirrored at X0.
fn looped(wide: f64, size: f64, shape: Shape, sign: f64) -> String {
    let (a, b, top) = (30.0 - wide / 2.0, 30.0 + wide / 2.0, 40.0 + size);
    let x = |v: f64| format!("X{:.3}", sign * v);
    let (from, to) = (x(b - size), x(a + size));
    let (left, right) = (x(a), x(b));
    let arc = if sign > 0.0 { "G2" } else { "G3" };
    let [first, second] = match shape {
        Shape::Square => [
            format!("G1 Y{top:.3}\n{right}"),
            format!("G1 {to}\nG1 Y40."),
        ],
        Shape::Triangle => [format!("G1 {right} Y{top:.3}"), format!("G1 {to} Y40.")],
        Shape::Round => [
            format!("{arc} {right} Y{top:.3} I0. J{size:.3}"),
            format!("{arc} {to} Y40. I{:.3} J0.", sign * size),
        ],
    };
    let (zero, far, lead) = (x(0.0), x(60.0), x(10.0));
    format!(
        "G1 Y40. F1000.\n{zero}\nY0.\n{far}\nY40.\n{from}\n{first}\nG1 Y10.\n{left}\nY{top:.3}\n{second}\nG1 {lead}"
    )
}

/// The plates that come out; the slug of a loop is a small piece of its own.
fn plates(r: &Report) -> usize {
    let parts = of(r, Kind::Part);
    parts.iter().filter(|p| size(p)[0] > 50.0).count()
}

fn is_right(way: Way, blocks: &str, what: &str) {
    let r = go_way(way, "X10. Y46.", blocks, &config_of(way));
    assert_eq!(rules(&r), NONE, "{what}: {:?}", r.issues);
    assert_eq!(plates(&r), 1, "{what}");
}

#[test]
fn an_open_notch_with_loops_at_its_lips_has_no_finding() {
    for wide in [6.0, 8.0, 10.0, 12.0, 15.0] {
        for size in [1.5, 2.0, 3.0, 4.0, 5.0] {
            for shape in SHAPES {
                // Loops that meet in the middle let the scrap go before the cut ends. A round one is
                // twice as wide.
                let loops = if shape == Shape::Round { 4.0 } else { 2.0 };
                if loops * size >= wide - 1.0 {
                    continue;
                }
                let what = format!("{wide}, {size}, {shape:?}");
                is_right(PLASMA, &looped(wide, size, shape, 1.0), &what);
            }
        }
    }
}

#[test]
fn loops_in_other_processes_and_kerfs_have_no_finding() {
    for (way, wide, size, round) in [
        (WIDE_PLASMA, 15.0, 5.0, 3.0),
        (LASER, 2.0, 0.8, 0.4),
        (LASER, 3.0, 1.2, 0.6),
        (JET, 8.0, 3.0, 1.5),
    ] {
        for shape in SHAPES {
            let size = if shape == Shape::Round { round } else { size };
            let what = format!("{way:?}, {wide}, {size}, {shape:?}");
            is_right(way, &looped(wide, size, shape, 1.0), &what);
        }
    }
}

#[test]
fn loops_with_the_offset_in_the_program_have_no_finding() {
    // The path is the edge of the part, so the notch in it is a kerf wider. Mirrored, the part is on
    // the other side of the path.
    for (shape, size) in [
        (Shape::Square, 3.0),
        (Shape::Triangle, 3.0),
        (Shape::Round, 1.5),
    ] {
        for (code, pierce, sign) in [
            ("G42.1 D1.", "X10. Y46.", 1.0),
            ("G41.1 D1.", "X-10. Y46.", -1.0),
        ] {
            let cfg = Config {
                offset_path: false,
                sheet: None,
                ..config_of(PLASMA)
            };
            let blocks = format!("{code}\n{}", looped(9.0, size, shape, sign));
            let r = go_way(PLASMA, pierce, &blocks, &cfg);
            assert_eq!(rules(&r), NONE, "{code}, {shape:?}: {:?}", r.issues);
            assert_eq!(plates(&r), 1, "{code}, {shape:?}");
        }
    }
}

#[test]
fn flat_and_steep_loops_have_no_finding() {
    // Where the slug of such a loop is narrow, the look to the side goes over it: what is there is not
    // the metal at the inside of the path.
    for degrees in [6.0_f64, 10.0, 15.0, 25.0, 60.0, 70.0] {
        for (wide, size) in [(8.0, 3.0), (12.0, 5.0), (16.0, 3.0)] {
            let high = 40.0 + size * degrees.to_radians().tan();
            let (a, b) = (30.0 - wide / 2.0, 30.0 + wide / 2.0);
            let (from, to) = (b - size, a + size);
            let blocks = format!(
                "G1 Y40. F1000.\nX0.\nY0.\nX60.\nY40.\nX{from:.3}\nX{b:.3} Y{high:.3}\nY10.\nX{a:.3}\nY{high:.3}\nX{to:.3} Y40.\nX10."
            );
            is_right(PLASMA, &blocks, &format!("{degrees}, {wide}, {size}"));
        }
    }
}

#[test]
fn a_flat_lead_over_an_open_notch_is_a_warning() {
    // The lead goes over the mouth of a slot to its far lip: a line, or an arc.
    for (pierce, lead, near, far) in [
        ("X24. Y46.", "G1 X32. Y40. F1000.", "X28.", "X32."),
        ("X25. Y48.", "G3 X33. Y40. I8. J0. F1000.", "X27.", "X33."),
    ] {
        let blocks = format!("{lead}\nG1 Y10.\n{near}\nY40.\nX0.\nY0.\nX60.\nY40.\n{far}");
        let r = go_way(PLASMA, pierce, &blocks, &config_of(PLASMA));
        assert_eq!(rules(&r), ["open-cut"], "{lead}: {:?}", r.issues);
        assert!(r.pass, "{lead}");
    }
    // Straight down to the same lip.
    let blocks = "G1 Y40. F1000.\nY10.\nX28.\nY40.\nX0.\nY0.\nX60.\nY40.\nX32.";
    let r = go_way(PLASMA, "X32. Y46.", blocks, &config_of(PLASMA));
    assert_eq!(rules(&r), NONE, "{:?}", r.issues);
}

#[test]
fn a_missed_piece_with_another_lead_is_an_error_still() {
    // A slant and an arc to the mouth line, 2 and 3 mm from the near lip, and a start on that line.
    let rest = "G1 X35.\nY10.\nX25.\nY40.\nX0.\nY0.\nX60.\nY40.\nX35.";
    for (pierce, lead) in [
        ("X20. Y46.", "G1 X27. Y40. F1000."),
        ("X26. Y42.", "G3 X28. Y40. I2. J0. F1000."),
        ("X27. Y40.", "G1 F1000."),
    ] {
        let r = go_way(
            PLASMA,
            pierce,
            &format!("{lead}\n{rest}"),
            &config_of(PLASMA),
        );
        assert!(rules(&r).contains(&"not-closed"), "{lead}: {:?}", r.issues);
        assert!(!r.pass, "{lead}");
    }
}
