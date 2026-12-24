//! A path that nearly closes between its leads, and how exact an arc is in a fine grid (#121).
//! Provenance: our own programs; the first two and the disc are from the issue.

mod common;

use common::*;
use nc2sc_sheet::field::Sheet;
use nc2sc_sheet::pieces::Kind;
use nc2sc_sheet::{Config, Report};

fn moved() -> Config {
    Config {
        offset_path: true,
        ..config()
    }
}

fn check(cuts: &[String]) -> Report {
    go_with(cuts, &moved()).report
}

/// An outline of 40 by 30 mm whose last side stops at X18, 2 mm before its start.
const SIDES: &str = "G1 Y30. F1000.\nX40.\nY0.\nX0.\nY30.\nX18.";

#[test]
fn a_lead_out_does_not_hide_a_path_that_does_not_close() {
    for lead in ["", "\nX10. Y40.", "\nY40.", "\nG3 X8. Y40. I-10. J0."] {
        let r = check(&[cut("X20. Y40.", &format!("{SIDES}{lead}"))]);
        assert_eq!(rules(&r), ["not-closed"], "{lead}: {:?}", r.issues);
        assert!(!r.pass && of(&r, Kind::Part).is_empty());
        let text = &r.issues[0].text;
        assert!(text.contains("2.000 mm"), "{text}");
    }
    // A cut of its own takes the bridge away, before or after: the piece comes out.
    let rest = cut("X19. Y36.", "G1 Y24. F1000.");
    let sides = cut("X20. Y40.", &format!("{SIDES}\nX10. Y40."));
    for cuts in [[rest.clone(), sides.clone()], [sides, rest]] {
        let r = check(&cuts);
        assert!(!rules(&r).contains(&"not-closed"), "{:?}", r.issues);
        assert_eq!(of(&r, Kind::Part).len(), 1);
    }
}

#[test]
fn leads_near_each_other_and_slots_on_purpose_are_no_errors() {
    // The leads of a closed outline end 2 mm from each other.
    let r = check(&[cut(
        "X20. Y40.",
        "G1 Y30. F1000.\nX40.\nY0.\nX0.\nY30.\nX20.\nX22. Y40.",
    )]);
    assert_eq!(rules(&r), Vec::<&str>::new(), "{:?}", r.issues);
    for (name, at, blocks) in [
        (
            "a U",
            "X-9. Y-9.",
            "G1 X0. Y0. F1000.\nX60.\nY3.\nX0.\nX-9. Y12.",
        ),
        (
            "a U with a tongue that is wider at its tip",
            "X-9. Y-9.",
            "G1 X0. Y0. F1000.\nX50. Y-2.\nY5.\nX0. Y3.\nX-9. Y12.",
        ),
        (
            "a zigzag",
            "X-9. Y-9.",
            "G1 X0. Y0. F1000.\nX60.\nY3.\nX0.\nY6.\nX60.\nY9.\nX0.\nX-9. Y18.",
        ),
        (
            "a side left open",
            "X-9. Y-9.",
            "G1 X0. Y0. F1000.\nX60.\nY40.\nX0.\nX-9. Y49.",
        ),
        // Half circles, each 3 mm further out than the one a turn before it.
        (
            "a spiral",
            "X25. Y0.",
            "G1 X40. F1000.\nG3 X9.5 Y0. I-15.25 J0.\nX43. I16.75\nX6.5 I-18.25\nX46. I19.75\nX3.5 I-21.25\nG1 X-9.",
        ),
    ] {
        let r = check(&[cut(at, blocks)]);
        assert_eq!(rules(&r), ["open-cut"], "{name}: {:?}", r.issues);
        assert!(r.pass);
    }
}

/// A T slot (neck 3 mm wide) at the top of a 60 by 40 mm part, and the rest of the outline.
const T_SLOT: &str = "G1 Y40. F1000.\nX28.5\nY30.\nX20.\nY20.\nX40.\nY30.\nX31.5\nY40.\nX50.\nY46.";
const REST: &str = "G1 Y40. F1000.\nX60.\nY0.\nX0.\nY40.\nX10.\nY46.";

/// The cuts of a hole round X0 Y0, and then the outline of a part 51 mm square.
fn round_a_hole(cuts: &[String]) -> Report {
    let square = "G1 X-26. F1000.\nY26.\nX26.\nY-26.\nX-26.\nY0.\nX-30. Y-4.";
    let cfg = Config {
        sheet: Some(Sheet {
            min: [-35.0; 2],
            max: [35.0; 2],
        }),
        ..moved()
    };
    go_with(&[cuts, &[cut("X-30. Y0.", square)]].concat(), &cfg).report
}

#[test]
fn a_loose_slug_on_both_sides_of_its_leads_is_not_held() {
    // Missed by 4 mm, and a second cut takes the rest. The block `Y3.` changes nothing.
    let split = "G1 X14. Y8. F1000.\nY15.\nX-15.\nY-15.\nX15.\nY3.\nY4.\nX12. Y-5.";
    let rest = cut("X12. Y0.", "G1 X15. Y4. F1000.\nX14. Y8.\nX10. Y11.");
    for blocks in [split, split.replace("Y3.\n", "").as_str()] {
        let missed = cut("X9. Y2.", blocks);
        let r = round_a_hole(&[missed.clone(), rest.clone()]);
        assert_eq!(rules(&r), ["open-cut"], "{:?}", r.issues);
        let slug = of(&r, Kind::Scrap)[0];
        assert_eq!(slug.freed_by_cut, Some(2));
        assert!((slug.area_mm2 - 808.0).abs() < 1.0, "{slug:?}");
        // Without the second cut the slug stays in the loose part: still an error.
        let r = round_a_hole(&[missed]);
        assert_eq!(rules(&r), ["not-closed"], "{:?}", r.issues);
        assert!(!r.pass);
    }
    // A round hole that closes exactly, with both leads in its slug.
    let round = cut("X5. Y-4.", "G1 X13. Y0. F1000.\nG3 I-13. J0.\nG1 X2. Y0.");
    let r = round_a_hole(&[round]);
    assert_eq!(rules(&r), Vec::<&str>::new(), "{:?}", r.issues);
    assert_eq!(of(&r, Kind::Scrap)[0].freed_by_cut, Some(1));
}

/// Two squares of 20 mm in one cut, and a third up to its last side.
const CHAIN: &str = "G1 X0. Y0. F1000.\nY20.\nX20.\nY0.\nX0.\nY-8.\nX30.\nY0.\nY20.\nX50.\nY0.\nX30.\nY-8.\nX60.\nY0.\nY20.\nX80.\nY0.";

#[test]
fn a_missed_part_in_a_chain_of_parts_is_named() {
    for (last, parts, wanted) in [
        ("X62.\nY-15.", 2, vec!["not-closed"]),
        ("X60.\nY-15.", 3, vec![]),
    ] {
        let r = check(&[cut("X-10. Y-10.", &format!("{CHAIN}\n{last}"))]);
        assert_eq!(rules(&r), wanted, "{last}: {:?}", r.issues);
        assert_eq!(of(&r, Kind::Part).len(), parts);
    }
}

#[test]
fn the_way_from_part_to_part_does_not_hide_a_missed_one() {
    // Two rows of squares in one cut, the ways between them in the gaps. In the first program the
    // second square stops 2 mm short, and a longer way round it comes near itself too. In the other
    // one each part comes out, and only a strip of the skeleton is left between the ways.
    let missed = "G1 X0. Y0. F1000.\nX20.\nY20.\nX0.\nY0.\nY-1.6\nX23.\nY0.\nY20.\nX43.\nY0.\nX25.3\nY-1.6\nX46.\nY0.\nX66.\nY20.\nX46.\nY0.\nY21.6\nX0.\nY23.\nY43.\nX20.\nY23.\nX0.\nX-3. Y21.6";
    let right = "G1 X0. Y0. F1000.\nY16.\nX16.\nY0.\nX0.\nY-4.\nX24.\nY0.\nX40.\nY16.\nX24.\nY0.\nY20.\nX0.\nY24.\nY40.\nX16.\nY24.\nX0.\nX-3. Y20.";
    for (blocks, wanted) in [(missed, vec!["not-closed"]), (right, vec![])] {
        let r = check(&[cut("X-10. Y-10.", blocks)]);
        assert_eq!(rules(&r), wanted, "{:?}", r.issues);
        assert_eq!(of(&r, Kind::Part).len(), 3);
    }
}

#[test]
fn a_part_that_a_later_cut_lets_go_is_no_error() {
    let slot = [cut("X10. Y46.", T_SLOT), cut("X50. Y46.", REST)];
    // The end missed by 4 mm, and a second cut that goes round the bridge, not through its middle.
    let sides = cut("X22. Y40.", &format!("{SIDES}\nX10. Y40."));
    let round = "G1 X18. Y30. F1000.\nX20. Y25.\nX22. Y30.\nX24. Y34.";
    for (cuts, area) in [(slot, 2034.2), ([sides, cut("X16. Y34.", round)], 1117.7)] {
        let r = check(&cuts);
        assert_eq!(rules(&r), ["open-cut"], "{:?}", r.issues);
        let parts = of(&r, Kind::Part);
        assert_eq!((parts.len(), parts[0].freed_by_cut), (1, Some(2)));
        assert!((parts[0].area_mm2 - area).abs() < 1.0, "{parts:?}");
    }
}

#[test]
fn a_later_cut_that_leaves_the_bridge_does_not_hide_it() {
    let missed = cut("X20. Y40.", &format!("{SIDES}\nX10. Y40."));
    // Round the whole of it: what is missed is a hole, and its slug stays in a loose part.
    let round = cut(
        "X-20. Y50.",
        "G1 X-10. F1000.\nX50.\nY-10.\nX-10.\nY50.\nX-20.",
    );
    // Across it: the lower half comes out, the upper half does not.
    let across = cut("X-5. Y12.", "G1 X45. F1000.");
    for second in [round, across] {
        let r = check(&[missed.clone(), second]);
        assert!(rules(&r).contains(&"not-closed"), "{:?}", r.issues);
        assert!(!r.pass);
        assert_eq!(of(&r, Kind::Part).len(), 1);
    }
}

#[test]
fn a_loop_at_a_corner_does_not_hide_the_missed_end() {
    // The loop is lost in the kerf, or its slug comes out: then the cut parts something.
    for (corner, pass) in [
        ("X41.2\nY31.2\nX40.\nY0.", false),
        ("X44.\nY34.\nX40.\nY0.", true),
    ] {
        let sides = SIDES.replace("X40.\nY0.", corner);
        let r = check(&[cut("X20. Y40.", &format!("{sides}\nX10. Y40."))]);
        assert_eq!(rules(&r), ["not-closed"], "{corner}: {:?}", r.issues);
        assert_eq!(r.pass, pass);
        assert!(r.issues[0].text.contains("2.000 mm"), "{:?}", r.issues);
    }
}

#[test]
fn dust_beside_a_lead_out_does_not_hide_the_missed_end() {
    // A disc that is 2.6 mm short of closed. Its lead-out goes back beside the edge, and the dust
    // between the two counted as a piece that the cut parts: no error and no warning.
    let r = check(&[cut(
        "X10.7757 Y33.9843",
        "G1 X15.5469 Y35.1977 F1000.\nG3 X17.17 Y40.1863 I24.4531 J-5.1977\nG1 X16.2255 Y37.7248\nX16.7931 Y39.8382",
    )]);
    assert_eq!(rules(&r), ["not-closed"], "{:?}", r.issues);
    assert!(!r.pass && of(&r, Kind::Part).is_empty());
}

#[test]
fn a_spiral_of_little_more_than_a_turn_is_no_error() {
    // 12 mm radius at the start and 3 mm more each turn, with a lead-in from its middle.
    for turns in [1.0, 1.05, 1.15, 1.25] {
        let mut blocks = String::from("G1 F1000.");
        for k in 0..=200 {
            let part = turns * f64::from(k) / 200.0;
            let (s, c) = (std::f64::consts::TAU * part).sin_cos();
            let r = 12.0 + 3.0 * part;
            blocks += &format!("\nX{:.4} Y{:.4}", r * c, r * s);
        }
        let r = check(&[cut("X0. Y0.", &format!("{blocks}\nX30. Y30."))]);
        assert_eq!(rules(&r), ["open-cut"], "{turns}: {:?}", r.issues);
    }
}

#[test]
fn a_lead_in_near_a_different_side_of_a_closed_path_says_nothing() {
    // In the notch of an L, 4 mm from both of its sides.
    let notch = cut(
        "X24. Y24.",
        "G1 X20. F1000.\nY40.\nX0.\nY0.\nX40.\nY20.\nX20.\nY26.",
    );
    // In a narrow hole, 4 mm from each side, and then the outline.
    let hole = cut(
        "X14. Y14.",
        "G1 Y18. F1000.\nX10.\nY10.\nX35.\nY18.\nX14.\nX12.5",
    );
    let outline = cut("X20. Y40.", &format!("{SIDES}\nX20.\nX25. Y40."));
    for cuts in [vec![notch], vec![hole, outline]] {
        let r = check(&cuts);
        assert_eq!(rules(&r), Vec::<&str>::new(), "{cuts:?}: {:?}", r.issues);
        assert_eq!(of(&r, Kind::Part).len(), 1);
    }
}

/// How far the outline of a disc, its sides too, is from the circle at most, and the grid step.
fn disc(radius: f64, kerf: f64, resolution: Option<f64>, at: [f64; 2]) -> [f64; 2] {
    let cfg = Config {
        sheet: None,
        kerf: Some(kerf),
        resolution,
        ..moved()
    };
    let [x, y] = at;
    let circle = cut(
        &format!("X{:.4} Y{y:.4}", x + radius + 1.0),
        &format!("G1 X{:.4} F500.\nG3 I-{radius:.4} J0.", x + radius),
    );
    let r = go_with(&[circle], &cfg).report;
    let outer = &of(&r, Kind::Part)[0].outer;
    let mut worst: f64 = 0.0;
    for (k, a) in outer.iter().enumerate() {
        let b = outer[(k + 1) % outer.len()];
        for i in 0..=20 {
            let p = [0, 1].map(|n| a[n] + (b[n] - a[n]) * f64::from(i) / 20.0 - at[n]);
            worst = worst.max((p[0].hypot(p[1]) - (radius - kerf / 2.0)).abs());
        }
    }
    [worst, r.resolution_mm]
}

/// `docs/sheet.md`: an arc whose edge has a radius of 12 steps or more is placed to within an eighth
/// of a step, between the points of the outline too. The report says it.
#[test]
fn an_arc_is_as_exact_as_the_limits_say_at_each_kerf() {
    for kerf in [0.1, 0.4, 1.5] {
        for part in [10.0, 4.0] {
            for steps in [12.0, 25.0, 100.0] {
                let step = kerf / part;
                let radius: f64 = steps * step + kerf / 2.0;
                for shift in [0.0, 0.3, 0.7] {
                    let at = [shift * step, 0.4 * shift * step];
                    let [off, step] = disc(radius.max(kerf), kerf, Some(step), at);
                    let said = format!("kerf {kerf}, step {step}, R{radius}: {off}");
                    assert!(off <= step / 8.0, "{said}");
                }
            }
        }
    }
    // The disc of the issue, 0.0023 mm off before.
    assert!(disc(2.0, 0.1, None, [0.0; 2])[0] <= 0.01 / 8.0);
    // Tighter arcs, for which only "less exact" is said: more than a twentieth of a step.
    for (radius, resolution) in [(0.13, None), (0.12, Some(0.03))] {
        let [off, step] = disc(radius, 0.1, resolution, [0.0; 2]);
        assert!((step / 20.0..step / 4.0).contains(&off), "{off}, {step}");
    }
    let limits = check(&[]).limits.join("\n");
    assert!(limits.contains("at least 12 times"), "{limits}");
}
