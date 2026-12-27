//! An indexed A axis (#13): what a program that turns a bar with G0 between its cuts leaves of the
//! bar, against hand calculations, and the comparison with a STEP model in the bar's own frame.
//! The programs are written by hand here.

mod common;

use std::f64::consts::PI;

use common::bar::{START, found, go, metal, part, setup};
use gcode_sim::rotary::{Bar, Setup, Side};

/// Faces the bar down to `z` from its end to X-33, over the whole width, at the angle of the moment.
fn flat(z: f64) -> String {
    let mut p = format!("G0 X-30. Y-22.\nG0 Z{z:?}\n");
    for k in 0..12 {
        let y = -20.0 + 4.0 * f64::from(k);
        let x = if k % 2 == 0 { 5.0 } else { -30.0 };
        p += &format!("G1 Y{y:?} F500.\nG1 X{x:?}\n");
    }
    p + &format!("G0 Z30.\nG0 X-30. Y-22.\nG0 Z{z:?}\nG1 Y22.\nG0 Z30.\n")
}

fn turned(angles: &[f64], z: f64) -> String {
    let one = |a: &f64| format!("G0 A{a:?}\n{}", flat(z));
    format!(
        "{START}{}M5\nM30\n",
        angles.iter().map(one).collect::<String>()
    )
}

#[test]
fn six_flats_have_the_width_and_the_volume_of_a_hexagon() {
    let p = turned(&[0.0, 60.0, 120.0, 180.0, 240.0, 300.0], 11.035);
    let o = go("haas", &p, &setup(Bar::Round(28.0)), None);
    assert_eq!(found(&o), []);
    // By hand: a hexagon 22.07 across flats has 2 sqrt(3) 11.035^2 mm2; 33 mm of the bar are cut.
    let hexagon = 2.0 * 3f64.sqrt() * 11.035 * 11.035;
    let removed = (PI * 14.0 * 14.0 - hexagon) * 33.0;
    let got = o.report.run.removed_mm3;
    assert!((got / removed - 1.0).abs() < 0.002, "{got} {removed}");
    let part = o.part();
    for deg in [0.0, 60.0, 120.0] {
        let (s, c) = f64::to_radians(deg).sin_cos();
        let cut = part.v.iter().filter(|p| p[0] > -30.0);
        let across: Vec<f64> = cut.map(|p| p[1] * s + p[2] * c).collect();
        let width = across.iter().copied().fold(f64::MIN, f64::max)
            - across.iter().copied().fold(f64::MAX, f64::min);
        assert!((width - 22.07).abs() < 0.01, "{deg}: {width}");
    }
}

/// The volume of a hole of radius `r` from the outside of a round bar to its middle.
fn hole_to_the_middle(r: f64, bar: f64) -> f64 {
    let n = 2000;
    let strip = |k: i32| {
        let y = r * (2.0 * (f64::from(k) + 0.5) / f64::from(n) - 1.0);
        2.0 * (r * r - y * y).sqrt() * (bar * bar - y * y).sqrt() * 2.0 * r / f64::from(n)
    };
    (0..n).map(strip).sum()
}

#[test]
fn two_holes_that_meet_take_their_common_part_once() {
    let hole = "G0 X-20. Y0.\nG0 Z15.\nG1 Z0. F200.\nG0 Z30.\n";
    let p = format!("{START}{hole}G0 A90.\n{hole}M30\n");
    let o = go("haas", &p, &setup(Bar::Round(28.0)), None);
    // Both go to the middle: a quarter of the common part of two crossing cylinders, 16 r^3 / 3.
    let common = 16.0 * 27.0 / 3.0 / 4.0;
    let want = 2.0 * hole_to_the_middle(3.0, 14.0) - common;
    let got = o.report.run.removed_mm3;
    assert!((got / want - 1.0).abs() < 0.005, "{got} {want}");
    // Down to the middle from the top and from the front; metal at the back and below.
    let places = [
        [-20.0, 0.0, 7.0],
        [-20.0, -7.0, 0.0],
        [-20.0, 7.0, 0.0],
        [-20.0, 0.0, -7.0],
        [-20.0, -2.0, 2.5],
        [-20.0, -4.0, 4.0],
    ];
    assert_eq!(
        metal(&part(&o), &places),
        [false, false, true, true, false, true]
    );
}

#[test]
fn the_second_hole_cuts_no_metal_where_the_first_one_was() {
    // A slot from the top through the middle, then a rapid at A90 through that slot.
    let slot = "G0 X-30. Y0.\nG0 Z20.\nG1 Z-6. F200.\nG1 X-10.\nG0 Z30.\n";
    let hole = "G0 X-20. Y0.\nG0 Z15.\nG1 Z2. F200.\nG0 Z-2.\nG1 Z-8.\nG0 Z30.\n";
    let o = go(
        "haas",
        &format!("{START}{slot}G0 A90.\n{hole}M30\n"),
        &setup(Bar::Round(28.0)),
        None,
    );
    assert_eq!(o.report.run.rapid_into_stock, 0, "{:?}", o.report.issues);
    // A rapid 2 mm further goes into the metal behind the slot, and the finding says at which angle.
    let deep = hole.replace("G0 Z-2.", "G0 Z-5.");
    let o = go(
        "haas",
        &format!("{START}{slot}G0 A90.\n{deep}M30\n"),
        &setup(Bar::Round(28.0)),
        None,
    );
    assert_eq!(o.report.run.rapid_into_stock, 1);
    let said = common::bar::text(&o, "rapid-into-stock");
    assert!(
        said.ends_with("(A90)") && said.contains("2.000 mm deep"),
        "{said}"
    );
}

/// An L, 1 mm deep: 10 mm along X and 6 mm across, whose foot is toward Y+ at each angle.
const LETTER: &str = "G0 X-30. Y0.\nG0 Z12.\nG1 Z9. F200.\nG1 X-20.\nG1 Y6.\nG0 Z30.\n";

/// The middle of the foot of the L at A0, A90 and A180 (deg), 0.5 mm under the face.
fn feet(front: bool) -> [[f64; 3]; 3] {
    // The front on top at A90: what is at Y+ there is on the upper side of the bar's front.
    let s = if front { 1.0 } else { -1.0 };
    [
        [-20.0, 5.0, 9.5],
        [-20.0, -9.5 * s, 5.0 * s],
        [-20.0, -5.0, -9.5],
    ]
}

#[test]
fn a_letter_on_three_sides_is_on_the_right_sides() {
    let p = format!("{START}{LETTER}G0 A90.\n{LETTER}G0 A180.\n{LETTER}M30\n")
        .replace("T1 M6", "T3 M6");
    for (side, front) in [(Side::Front, true), (Side::Back, false)] {
        let given = Setup {
            a90_top: Some(side),
            ..setup(Bar::Square(20.0))
        };
        let o = go("linuxcnc", &p, &given, None);
        let plunges = [8, 15, 22].map(|line| ("feed-plunge", line));
        assert_eq!(found(&o), plunges, "{side:?}");
        let part = part(&o);
        assert_eq!(metal(&part, &feet(front)), [false; 3], "{side:?}");
        assert_eq!(
            metal(&part, &feet(!front)),
            [false, true, false],
            "{side:?}"
        );
        let word = if front { "front (Y-)" } else { "back (Y+)" };
        let said = common::bar::text(&o, "a-direction");
        assert!(said.contains(&format!("at A90 the side that was at the {word} is on top")));
    }
}

#[test]
fn a_program_with_no_a_cuts_the_same_as_with_a_block() {
    let p = format!("{}{}M30\n", START.replace("G0 A0.\n", ""), flat(7.0));
    let bar = go("haas", &p, &setup(Bar::Square(20.0)), None);
    let mut cfg = common::config("haas");
    cfg.tools = gcode_sim::tools::parse_table(common::bar::TOOLS).unwrap();
    cfg.stock = gcode_sim::StockSpec::Box(gcode_sim::dexel::Stock {
        min: [-50.0, -10.0, -10.0],
        max: [0.0, 10.0, 10.0],
    });
    let block = gcode_sim::run(&p, "bar.nc", None, &cfg).unwrap();
    let (a, b) = (&bar.report.run, &block.report.run);
    assert!((a.removed_mm3 - b.removed_mm3).abs() < 1e-6 * b.removed_mm3);
    assert_eq!(a.cutting_moves, b.cutting_moves);
    assert_eq!(block.report.errors + block.report.warnings, 0);
    // Only the angle that the program does not say.
    assert_eq!(
        found(&bar).iter().map(|f| f.0).collect::<Vec<_>>(),
        ["a-not-set"]
    );
    // And without a bar the JSON report has no word of one.
    let json = serde_json::to_value(&block.report).unwrap();
    assert!(json.get("bar").is_none());
}

#[cfg(feature = "step")]
mod model {
    use super::*;
    use common::bar::prism_step;
    use gcode_sim::model::{Model, read_step, step_deflection};
    use gcode_sim::rotary::Indexed;

    /// A square bar of 20 mm whose front is milled 3 mm down from the end to X-33.
    fn model() -> Model {
        let step = prism_step(
            &[[-7.0, -10.0], [10.0, -10.0], [10.0, 10.0], [-7.0, 10.0]],
            [-33.0, 0.0],
        );
        read_step(&step, step_deflection(0.05)).unwrap()
    }

    fn against(angle: f64, z: f64, top: Side) -> Indexed {
        let given = Setup {
            a90_top: Some(top),
            // Only the part that the model has.
            ends: [-33.0, 0.0],
            ..setup(Bar::Square(20.0))
        };
        go("linuxcnc", &turned(&[angle], z), &given, Some(&model()))
    }

    #[test]
    fn the_right_program_passes() {
        let o = against(90.0, 7.0, Side::Front);
        let d = o.report.deviation.as_ref().unwrap();
        assert!(
            d.pass && o.report.pass,
            "{:?} {:?}",
            found(&o),
            o.report.bar
        );
        assert!(d.max_overcut.amount_mm < 0.05 && d.max_undercut.amount_mm < 1e-6);
        // A270 with the other side on top is the same place.
        assert!(against(270.0, 7.0, Side::Back).report.pass);
        assert!(against(-270.0, 7.0, Side::Front).report.pass);
    }

    #[test]
    fn a_wrong_direction_or_angle_or_depth_fails() {
        for (angle, z, top, over, left) in [
            (90.0, 7.0, Side::Back, 3.0, 3.0),
            (0.0, 7.0, Side::Front, 3.0, 3.0),
            (180.0, 7.0, Side::Front, 3.0, 3.0),
            // 2 degrees: 10 mm from the middle that is 0.35 mm.
            (92.0, 7.0, Side::Front, 0.25, 0.25),
            (90.0, 6.8, Side::Front, 0.2, 0.0),
            (90.0, 7.2, Side::Front, 0.0, 0.2),
        ] {
            let o = against(angle, z, top);
            let d = o.report.deviation.as_ref().unwrap();
            assert!(!d.pass && !o.report.pass, "{angle} {z} {top:?}");
            let more = d
                .max_undercut
                .amount_mm
                .max(d.max_stock_left_uncut.amount_mm);
            let near = |got: f64, want: f64| got > want - 0.02 && got < want + 0.5;
            assert!(
                near(d.max_overcut.amount_mm, over),
                "{angle} {z}: {:?}",
                d.max_overcut
            );
            assert!(near(more, left), "{angle} {z}: {d:?} {:?}", o.report.bar);
        }
    }

    #[test]
    fn a_part_that_is_the_same_both_ways_does_not_prove_the_direction() {
        let told = |o: &Indexed| {
            let own = |i: &&gcode_sim::issue::Issue| i.rule == "a-direction-not-proven";
            let said = o.report.issues.iter().find(own).is_some();
            (o.report.bar.as_ref().unwrap().model_fits_both_ways, said)
        };
        // One flat at A90 is on the other side when A turns the other way; a wrong one says nothing.
        assert_eq!(told(&against(90.0, 7.0, Side::Front)), (Some(false), false));
        assert_eq!(told(&against(90.0, 7.0, Side::Back)), (None, false));
        // Four equal flats look the same.
        let step = prism_step(
            &[[-7.0, -7.0], [7.0, -7.0], [7.0, 7.0], [-7.0, 7.0]],
            [-33.0, 0.0],
        );
        let four = read_step(&step, step_deflection(0.05)).unwrap();
        for side in [Side::Front, Side::Back] {
            let given = Setup {
                a90_top: Some(side),
                ends: [-33.0, 0.0],
                ..setup(Bar::Square(20.0))
            };
            let p = turned(&[0.0, 90.0, 180.0, 270.0], 7.0);
            let o = go("linuxcnc", &p, &given, Some(&four));
            assert!(o.report.pass, "{:?} {:?}", found(&o), o.report.bar);
            assert_eq!(told(&o), (Some(true), true));
        }
    }

    #[test]
    fn the_worst_place_is_told_in_the_frame_of_the_bar() {
        // 0.5 mm too deep at A90: the face at the front, Y-7, is at Y-6.5.
        let o = against(90.0, 6.5, Side::Front);
        let d = o.report.deviation.as_ref().unwrap();
        let [_, y, z] = d.max_overcut.at_mm;
        assert!(
            (y + 6.5).abs() < 0.3 && z.abs() <= 10.0,
            "{:?}",
            d.max_overcut
        );
        assert!(d.max_overcut.line > 0);
    }

    #[test]
    fn a_model_that_the_bar_cannot_hold_is_an_error() {
        let given = setup(Bar::Round(20.0));
        let o = go("linuxcnc", &turned(&[90.0], 7.0), &given, Some(&model()));
        assert!(found(&o).contains(&("model-outside-stock", 0)));
        // By hand: the corner is 14.142 mm from the middle, the bar 10 mm.
        assert!(common::bar::text(&o, "model-outside-stock").contains("4.142 mm"));
    }
}
