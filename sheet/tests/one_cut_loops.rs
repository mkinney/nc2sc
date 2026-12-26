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
    // A slant and an arc to the mouth line, 2 and 3 mm from the near lip.
    let rest = "G1 X35.\nY10.\nX25.\nY40.\nX0.\nY0.\nX60.\nY40.\nX35.";
    for (pierce, lead) in [
        ("X20. Y46.", "G1 X27. Y40. F1000."),
        ("X26. Y42.", "G3 X28. Y40. I2. J0. F1000."),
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

/// A plate of 60 by 40 with an open notch of `wide` at X30, 30 deep, all of it `scale` times as large.
/// The contour starts at the right side of the notch, `deep` below its mouth, with a `lead` from the
/// scrap: its places from the start of the contour. Gives the pierce and the blocks.
fn led(wide: f64, deep: f64, lead: &[[f64; 2]], out: bool, scale: f64) -> (String, String) {
    let (a, b, y) = (30.0 - wide / 2.0, 30.0 + wide / 2.0, 40.0 - deep);
    let mut path: Vec<[f64; 2]> = lead.iter().map(|p| [b + p[0], y + p[1]]).collect();
    path.extend([[b, y], [b, 10.0], [a, 10.0], [a, 40.0], [0.0, 40.0]]);
    path.extend([[0.0, 0.0], [60.0, 0.0], [60.0, 40.0], [b, 40.0]]);
    if deep > 0.0 {
        path.push([b, y]);
    }
    if out {
        path.push([b - 1.5, y - 1.5]);
    }
    let word = |p: &[f64; 2]| format!("X{:.4} Y{:.4}", scale * p[0], scale * p[1]);
    let blocks = path[1..].iter().map(|p| format!("G1 {} F1000.\n", word(p)));
    (word(&path[0]), blocks.collect())
}

/// A quarter of a circle of radius `r` that ends along the side of the notch, as chords.
fn quarter(r: f64) -> Vec<[f64; 2]> {
    let angles = (0..12).map(|k| (f64::from(k) * 7.5).to_radians());
    angles
        .map(|t| [-r * (1.0 - t.sin()), r * t.cos()])
        .collect()
}

#[test]
fn a_square_lead_from_an_open_notch_is_a_warning() {
    // A notch of 10 mm, and a lead of 5 mm, 15 mm below its mouth.
    let (pierce, blocks) = led(10.0, 15.0, &[[-5.0, 0.0]], false, 1.0);
    let r = go_way(PLASMA, &pierce, &blocks, &config_of(PLASMA));
    assert_eq!(rules(&r), ["open-cut"], "{:?}", r.issues);
    assert!(r.pass);
    assert_eq!(plates(&r), 1);
}

#[test]
fn a_lead_from_the_scrap_of_an_open_notch_is_no_error() {
    let mut wrong = Vec::new();
    for way in [PLASMA, LASER, JET] {
        for (wide, long) in [
            (6.0, 3.0),
            (8.0, 4.0),
            (10.0, 6.0),
            (12.0, 8.0),
            (20.0, 16.0),
        ] {
            for (name, lead, depths) in [
                ("square", vec![[-long, 0.0]], &[0.0, 3.0, 10.0][..]),
                ("slant", vec![[-long, long]], &[0.0, 3.0, 10.0]),
                ("arc", quarter(long), &[0.0, 10.0]),
                ("two lines", vec![[-long, 3.0], [-long, 0.0]], &[3.0, 10.0]),
            ] {
                for deep in depths {
                    for out in [false, true] {
                        let (pierce, blocks) = led(wide, *deep, &lead, out, way.3);
                        let cfg = Config {
                            sheet: None,
                            ..config_of(way)
                        };
                        let r = go_way(way, &pierce, &blocks, &cfg);
                        // Near a corner, a flat arc is `cut-after-drop` on its own (#156); see the test below.
                        let other = name == "arc" && !rules(&r).contains(&"not-closed");
                        if !r.pass && !other {
                            let what = format!("{way:?}, {wide}, {name}, {deep}, {out}");
                            wrong.push(format!("{what}: {:?}", r.issues));
                        }
                    }
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{}:\n{}", wrong.len(), wrong.join("\n"));
}

#[test]
fn a_flat_arc_from_the_scrap_of_an_open_notch_passes() {
    // The doubt at the mouth is a warning, and does not take away the note for a flat lead-in (#156).
    // In kerfs: a line before the arc, the arc's radius, and a notch of 10 with the arc's end 9 below it.
    for way in [PLASMA, LASER, JET] {
        for (line, r) in [(0.0, 5.0), (0.0, 6.0), (0.0, 8.0), (1.5, 6.0)] {
            // With the laser so short an arc has no note, on `main` too.
            if way == LASER && r < 6.0 {
                continue;
            }
            let at = |x: f64, y: f64| format!("X{:.3} Y{:.3}", way.3 * x, way.3 * y);
            let from = at(45.0 - r, 41.0 + r);
            let mut blocks = format!("G1 {from} F1000.\n");
            blocks += &format!("G2 {} I0. J{:.3}\nG1", at(45.0, 41.0), -way.3 * r);
            let xs = [45.0, 35.0, 35.0, 0.0, 0.0, 80.0, 80.0, 45.0, 45.0];
            let ys = [20.0, 20.0, 50.0, 50.0, 0.0, 0.0, 50.0, 50.0, 41.0];
            for (x, y) in xs.into_iter().zip(ys) {
                blocks += &format!(" {}\n", at(x, y));
            }
            let cfg = Config {
                sheet: None,
                ..config_of(way)
            };
            let got = go_way(way, &at(45.0 - r - line, 41.0 + r), &blocks, &cfg);
            let what = format!("{way:?}, {line}, {r}: {:?}", got.issues);
            assert!(got.pass, "{what}");
            assert!(
                got.issues.iter().any(|i| i.rule == "flat-lead-in"),
                "{what}"
            );
            assert!(got.issues.iter().any(|i| i.rule == "open-cut"), "{what}");
        }
    }
}

#[test]
fn a_lead_from_the_notch_with_the_offset_in_the_program_is_no_error() {
    for (code, sign) in [("G42.1 D1.", 1.0), ("G41.1 D1.", -1.0)] {
        let x = |v: f64| format!("X{:.1}", sign * v);
        let blocks = format!(
            "{code}\nG1 {} F1000.\nY10.\n{}\nY40.\n{}\nY0.\n{}\nY40.\n{}\nY25.",
            x(35.0),
            x(25.0),
            x(0.0),
            x(60.0),
            x(35.0)
        );
        let cfg = Config {
            offset_path: false,
            sheet: None,
            ..config_of(PLASMA)
        };
        let r = go_way(PLASMA, &format!("{} Y25.", x(30.0)), &blocks, &cfg);
        assert!(r.pass, "{code}: {:?}", r.issues);
        assert_eq!(plates(&r), 1, "{code}");
    }
}

#[test]
fn a_missed_piece_that_starts_on_the_mouth_line_is_a_warning() {
    // A right plate with an open notch and a lead of 8 mm at its mouth has the same path.
    let blocks = "G1 X35. F1000.\nY10.\nX25.\nY40.\nX0.\nY0.\nX60.\nY40.\nX35.";
    let r = go_way(PLASMA, "X27. Y40.", blocks, &config_of(PLASMA));
    assert!(rules(&r).contains(&"open-cut"), "{:?}", r.issues);
    assert!(r.pass, "{:?}", r.issues);
}

#[test]
fn a_piece_missed_before_a_round_lip_is_an_error() {
    // The lip at the left of the notch is a quarter of a circle, of 1 or 4 mm.
    for r in [1.0, 4.0] {
        let blocks = format!(
            "G1 Y40. F1000.\nX35.\nY10.\nX25.\nY{:.1}\nG3 X{:.1} Y40. I-{r:.1} J0.\nG1 X0.\nY0.\nX60.\nY40.\nX35.",
            40.0 - r,
            25.0 - r
        );
        let got = go_way(PLASMA, "X26.5 Y46.", &blocks, &config_of(PLASMA));
        assert!(rules(&got).contains(&"not-closed"), "{r}: {:?}", got.issues);
        assert!(!got.pass, "{r}");
    }
}

#[test]
fn a_piece_missed_before_a_loop_at_the_lip_is_an_error() {
    let blocks = "G1 Y40. F1000.\nX35.\nY10.\nX25.\nY42.\nX23.\nY40.\nX0.\nY0.\nX60.\nY40.\nX35.";
    let r = go_way(PLASMA, "X27. Y46.", blocks, &config_of(PLASMA));
    assert!(rules(&r).contains(&"not-closed"), "{:?}", r.issues);
    assert!(!r.pass);
}

#[test]
fn a_tab_in_one_notch_does_not_hide_the_doubt_in_the_other() {
    // Two flat pieces of 24 by 5 mm, with gaps of 4.2 and 4.9 mm. The first one is a tab.
    let blocks = "G1 Y40. F1000.\nX34.\nY35.\nX10.\nY40.\nX0.\nY0.\nX90.\nY40.\nX74.\nY35.\nX50.\nY40.\nX34.\nX50.\nX69.1\nY46.";
    let base = config_of(PLASMA);
    let cfg = Config {
        sheet: None,
        process: ProcessOptions {
            tabs: Some(3.3),
            ..base.process.clone()
        },
        ..base
    };
    let r = go_way(PLASMA, "X14.2 Y46.", blocks, &cfg);
    assert_eq!(rules(&r), ["open-cut"], "{:?}", r.issues);
    assert!(r.issues.iter().any(|i| i.rule == "tab"), "{:?}", r.issues);
    let doubt = r.issues.iter().find(|i| i.rule == "open-cut");
    assert!(doubt.is_some_and(|i| i.text.contains("4.900 mm")));
}
