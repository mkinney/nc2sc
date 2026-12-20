//! The tool table and the tool comments. Provenance: our own tests.

use super::*;

const NONE: AssumedAngles = AssumedAngles {
    drill: None,
    spot: None,
};
const USUAL: AssumedAngles = AssumedAngles {
    drill: Some(118.0),
    spot: Some(90.0),
};

#[test]
fn table_reads_all_kinds() {
    let t = parse_table(
        "# test\nunits mm\n1 flat 6\n2 ball 6\nT3 bull 10 r=1\n4 drill 5 angle=118\nunits inch\n5 chamfer 0.25 angle=90\n",
    )
    .unwrap();
    assert_eq!(t.len(), 5);
    assert_eq!(t[&3].shape, Shape::Bull(1.0));
    assert!((t[&5].diameter - 6.35).abs() < 1e-12);
    assert!(parse_table("1 bull 6").is_err());
    assert!(parse_table("1 drill 6").is_err());
    assert!(parse_table("1 bull 6 r=4").is_err());
}

#[test]
fn profiles() {
    let ball = Tool {
        number: 1,
        shape: Shape::Ball,
        diameter: 10.0,
        origin: String::new(),
        assumed: None,
    };
    assert_eq!(ball.profile(0.0), Some(0.0));
    assert!((ball.profile(5.0).unwrap() - 5.0).abs() < 1e-12);
    assert_eq!(ball.profile(5.1), None);
    let v = Tool {
        shape: Shape::Chamfer(90.0),
        ..ball.clone()
    };
    assert!((v.profile(2.0).unwrap() - 2.0).abs() < 1e-9);
    let bull = Tool {
        shape: Shape::Bull(1.0),
        ..ball
    };
    assert_eq!(bull.profile(3.9), Some(0.0));
    assert!((bull.profile(5.0).unwrap() - 1.0).abs() < 1e-12);
}

#[test]
fn camcraft_comments() {
    let t = from_comment(
        "(T31 T31 LSC 1/4 3FL CR.003 - BULL-NOSE D0.25 R0.003)",
        7,
        25.4,
        &NONE,
    )
    .unwrap();
    assert_eq!(t.number, 31);
    assert!((t.diameter - 6.35).abs() < 1e-9);
    let f = from_comment(
        "(T205 T205 1/8 3FL flat - FLAT END MILL D0.125)",
        1,
        1.0,
        &NONE,
    )
    .unwrap();
    assert_eq!(f.shape, Shape::Flat);
    let c = from_comment(
        "(T16 T16 3/16 90deg chamfer - CHAMFER MILL D0.1875)",
        1,
        1.0,
        &NONE,
    )
    .unwrap();
    assert_eq!(c.shape, Shape::Chamfer(90.0));
    assert!(from_comment("(T7 T7 1/4in 118 drill - DRILL D0.25)", 1, 1.0, &NONE).is_none());
    assert!(from_comment("(OPERATION: 01 Face)", 1, 1.0, &NONE).is_none());
}

#[test]
fn a_drill_without_an_angle_takes_the_assumed_drill_angle() {
    let c = "(T4 T4 0.201 drill - DRILL D0.201)";
    assert!(from_comment(c, 9, 25.4, &NONE).is_none(), "strict: no tool");
    let t = from_comment(c, 9, 25.4, &USUAL).unwrap();
    assert_eq!(t.shape, Shape::Drill(118.0));
    assert_eq!(t.assumed, Some("drill"));
    let only_spot = AssumedAngles {
        drill: None,
        ..USUAL
    };
    assert!(from_comment(c, 9, 25.4, &only_spot).is_none());
}

#[test]
fn a_spot_drill_without_an_angle_takes_the_assumed_spot_angle() {
    let c = "(T231 T231 1/4 spot drill - DRILL D0.25)";
    let t = from_comment(c, 9, 25.4, &USUAL).unwrap();
    assert_eq!(t.shape, Shape::Drill(90.0));
    assert_eq!(t.assumed, Some("spot drill"));
    let only_drill = AssumedAngles {
        spot: None,
        ..USUAL
    };
    assert!(from_comment(c, 9, 25.4, &only_drill).is_none());
}

#[test]
fn an_angle_in_the_comment_wins_over_an_assumed_one() {
    let t = from_comment("(T7 T7 1/4 135deg drill - DRILL D0.25)", 1, 1.0, &USUAL).unwrap();
    assert_eq!(t.shape, Shape::Drill(135.0));
    assert_eq!(t.assumed, None);
}

#[test]
fn an_angle_that_is_not_read_is_not_replaced_by_an_assumed_one() {
    for c in [
        "(T7 T7 1/4 135° drill - DRILL D0.25)",
        "(T7 T7 1/4 135 deg drill - DRILL D0.25)",
        "(T7 T7 1/4 135DEG. spot drill - DRILL D0.25)",
    ] {
        assert!(from_comment(c, 1, 1.0, &USUAL).is_none(), "{c}");
    }
}

#[test]
fn no_angle_is_assumed_for_a_drill_that_names_a_tap_or_a_thread() {
    for c in [
        "(T8 T8 M6x1 tap - DRILL D6)",
        "(T8 T8 TAP - DRILL D6)",
        "(T4 T4 1/4-20 tap drill - DRILL D0.201)",
    ] {
        assert!(from_comment(c, 1, 1.0, &USUAL).is_none(), "{c}");
    }
    // A given angle is still read, and a word that only starts with "tap" is not a tap.
    let t = from_comment("(T4 T4 M6x1 tap drill 118deg - DRILL D5)", 1, 1.0, &USUAL).unwrap();
    assert_eq!(t.shape, Shape::Drill(118.0));
    assert!(from_comment("(T4 T4 tapered drill - DRILL D5)", 1, 1.0, &USUAL).is_some());
}

#[test]
fn only_the_word_spot_makes_a_spot_drill() {
    assert!(is_spot("T231 1/4 spot drill - DRILL D0.25"));
    assert!(is_spot("T2 SPOT-DRILL - DRILL D6"));
    assert!(is_spot("T2 - SPOT DRILL D6"));
    assert!(!is_spot("T4 0.201 drill - DRILL D0.201"));
    assert!(!is_spot("T5 drill"));
    assert!(!is_spot("T6 spotface - DRILL D0.5"));
    assert!(!is_spot("T7 spotdrill - DRILL D0.25"), "not clear: a drill");
}

#[test]
fn an_angle_option_is_above_0_and_below_180() {
    assert_eq!(angle("drill", 118.0), Ok(118.0));
    for bad in [0.0, -5.0, 180.0, 200.0, f64::NAN, f64::INFINITY] {
        assert!(angle("drill", bad).is_err(), "{bad}");
    }
}

#[test]
fn a_tap_needs_a_known_thread_or_a_tap_drill() {
    let t = from_comment("(T51 T51 1/4-20 tap - TAP D0.25)", 3, 25.4, &NONE).unwrap();
    assert_eq!(t.shape, Shape::Tap(0.201 * 25.4));
    assert!(t.origin.contains("1/4-20"));
    assert!(from_comment("(T51 T51 1/4 tap - TAP D0.25)", 3, 25.4, &NONE).is_none());
    let table = parse_table("units inch\n51 tap 0.25 drill=0.201\n").unwrap();
    assert_eq!(table[&51].shape, Shape::Tap(0.201 * 25.4));
    assert!(parse_table("51 tap 6").is_err());
    assert!(parse_table("51 tap 6 drill=6.5").is_err());
}
