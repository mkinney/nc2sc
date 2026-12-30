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
fn table_reads_the_compensation_radius_of_a_d_number() {
    // #1: half the diameter by default, half of `comp=`, or half the diameter plus `wear=`.
    let t = parse_table(
        "1 flat 6\n2 flat 6 comp=6.1\n3 flat 6 wear=-0.02\n4 bull 10 r=1 wear=0.05\nunits inch\n5 flat 0.5 comp=0.51\n6 flat 0.5 wear=0.001\n7 flat 0.5 wear=-0.25\n",
    )
    .unwrap();
    let radius = |n: u32| t[&n].comp_radius();
    assert_eq!((t[&1].comp, radius(1)), (None, 3.0));
    assert!((radius(2) - 3.05).abs() < 1e-12);
    assert!((radius(3) - 2.98).abs() < 1e-12);
    assert!((radius(4) - 5.05).abs() < 1e-12);
    assert!((radius(5) - 0.255 * 25.4).abs() < 1e-12);
    assert!((radius(6) - 0.251 * 25.4).abs() < 1e-12);
    assert_eq!(radius(7), 0.0);
    // The cut keeps the tool's own diameter.
    assert_eq!((t[&2].diameter, t[&2].radius()), (6.0, 3.0));
    for bad in [
        "1 flat 6 comp=6 wear=0.1",
        "1 flat 6 wear=0.1 wear=0.1",
        "1 flat 6 comp=-1",
        "1 flat 6 wear=-3.5",
        "1 flat 6 comp=x",
        "1 flat 6 wear=inf",
        "1 flat 6 comp",
    ] {
        assert!(parse_table(bad).is_err(), "{bad}");
    }
}

#[test]
fn profiles() {
    let ball = Tool {
        number: 1,
        shape: Shape::Ball,
        diameter: 10.0,
        origin: String::new(),
        assumed: None,
        body: Body::default(),
        comp: None,
        tap_feed: None,
    };
    assert_eq!(ball.profile(0.0), Some(0.0));
    assert!((ball.profile(5.0).unwrap() - 5.0).abs() < 1e-12);
    assert_eq!(ball.profile(5.1), None);
    let v = Tool {
        shape: Shape::Chamfer(90.0, 0.0),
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
fn a_chamfer_tool_can_have_a_flat_tip() {
    // #208: an engraver of 60 degrees with a tip of 0.1 mm. By hand: flat out to 0.05 mm, then up by
    // 1 / tan(30 degrees) = 1.7320508 for each mm.
    let table = "1 chamfer 3 angle=60 tip=0.1\n2 chamfer 3 angle=60\nunits inch\n\
                 3 chamfer 0.125 tip=0.005 angle=30\n";
    let t = parse_table(table).unwrap();
    let up = |n: u32, d: f64| t[&n].profile(d).unwrap();
    assert_eq!((up(1, 0.0), up(1, 0.05)), (0.0, 0.0));
    assert!((up(1, 1.05) - 1.732_050_8).abs() < 1e-6);
    assert!((up(2, 1.05) - 1.05 * 1.732_050_8).abs() < 1e-6);
    let Shape::Chamfer(_, tip) = t[&3].shape else {
        panic!("{:?}", t[&3]);
    };
    assert!((tip - 0.127).abs() < 1e-12);
    for (bad, why) in [
        ("1 chamfer 3 angle=60 tip=-0.1", "flat tip"),
        ("1 chamfer 3 angle=60 tip=3", "flat tip"),
        ("1 chamfer 3 angle=60 tip=nan", "flat tip"),
        ("1 chamfer 3 tip=0.1", "angle=<deg>"),
        ("1 flat 3 tip=0.1", "chamfer tool only"),
        ("1 drill 3 angle=118 tip=0.1", "chamfer tool only"),
    ] {
        let said = parse_table(bad).unwrap_err();
        assert!(said.contains(why), "{bad}: {said}");
    }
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
    assert_eq!(c.shape, Shape::Chamfer(90.0, 0.0));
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
        "(T4 T4 1/4-20 drill - DRILL D0.201)",
    ] {
        assert!(from_comment(c, 1, 1.0, &USUAL).is_none(), "{c}");
    }
    // A given angle is still read as before #54, and a word that is not in the grammar, such as
    // "tapered", assumes nothing.
    let t = from_comment("(T4 T4 M6x1 tap drill 118deg - DRILL D5)", 1, 1.0, &USUAL).unwrap();
    assert_eq!(t.shape, Shape::Drill(118.0));
    assert!(from_comment("(T4 T4 tapered drill - DRILL D5)", 1, 1.0, &USUAL).is_none());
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
fn a_tap_with_no_thread_has_no_shape() {
    // With the thread in full it has one (#59): `tap_comment.rs`.
    let c = "(T51 T51 1/4 tap - TAP D0.25)";
    assert_eq!(read_comment(c, 25.4), Some((51, Said::Unread)));
    assert!(from_comment(c, 3, 25.4, &USUAL).is_none());
    assert!(parse_table("51 tap 6").is_err());
}

fn said(c: &str) -> Said {
    read_comment(c, 1.0).unwrap().1
}

#[test]
fn each_comment_says_one_of_three_things() {
    let no_angle = said("(T1 drill - DRILL D5)");
    assert_eq!(
        no_angle,
        Said::NoAngle {
            d: 5.0,
            spot: false
        }
    );
    let spot = said("(T1 spot drill - DRILL D5)");
    assert_eq!(spot, Said::NoAngle { d: 5.0, spot: true });
    let given = said("(T1 118deg drill - DRILL D5)");
    let shape = Shape::Drill(118.0);
    assert_eq!(
        given,
        Said::Tool {
            shape,
            d: 5.0,
            spot: false
        }
    );
    for c in [
        "(T1 180deg drill - DRILL D5)",
        "(T1 0deg drill - DRILL D5)",
        "(T1 135° drill - DRILL D5)",
        "(T1 M6x1 drill - DRILL D5)",
        "(T1 M6 tap - TAP D6)",
        "(T1 drill - DRILL)",
        "(T1 probe - PROBE D2)",
    ] {
        assert_eq!(said(c), Said::Unread, "{c}");
    }
    assert_eq!(read_comment("(OPERATION: 01 Face)", 1.0), None);
}

#[test]
fn two_comments_say_the_same_tool_only_when_kind_diameter_and_angle_agree() {
    let a = said("(T1 T1 5mm drill - DRILL D5)");
    assert!(a.agrees(&said("(T1 T1 drill - DRILL D5.0)")));
    for other in [
        "(T1 118deg drill - DRILL D5)",
        "(T1 spot drill - DRILL D5)",
        "(T1 drill - DRILL D6)",
        "(T1 flat - FLAT END MILL D5)",
        "(T1 180deg drill - DRILL D5)",
        "(T1 M6 tap - TAP D6)",
    ] {
        assert!(!a.agrees(&said(other)), "{other}");
    }
    let spot_given = said("(T8 spot drill 90deg - DRILL D6)");
    assert!(!spot_given.agrees(&said("(T8 90deg drill - DRILL D6)")));
    let a118 = said("(T8 118deg drill - DRILL D6)");
    assert!(!a118.agrees(&said("(T8 135deg drill - DRILL D6)")));
}

#[test]
fn comments_that_differ_below_the_rounding_are_one_value_in_any_order() {
    // The review of dbba8eb, finding 3: each value is rounded once, so agreement is transitive.
    let d = |v: &str| said(&format!("(T8 drill - DRILL D{v})"));
    let all = [d("6"), d("5.9999991"), d("6.0000009")];
    for a in &all {
        for b in &all {
            assert_eq!(a.agrees(b), std::ptr::eq(a, b), "{a:?} {b:?}");
        }
    }
    assert!(d("6").agrees(&d("6.0000004")));
    assert_eq!(round(5.9999996), 6.0);
}

#[test]
fn the_numbers_are_kept_and_checked_as_written() {
    // The review of ea10f3a, finding 2: a corner radius above the tool radius by less than the
    // rounding is refused, as on main; only the copies compared for agreement are rounded.
    let over = "(T8 mill - BULL-NOSE D6 R3.0000004)";
    assert_eq!(said(over), Said::Unread);
    assert!(from_comment(over, 1, 1.0, &NONE).is_none());
    let max = from_comment("(T8 mill - BULL-NOSE D6 R3)", 1, 1.0, &NONE).unwrap();
    assert_eq!(max.shape, Shape::Bull(3.0));
    // 0.1875 in is 4.7625 mm as main has it (a float a little below), not rounded up.
    let c = "(T16 T16 3/16 90deg chamfer - CHAMFER MILL D0.1875)";
    assert_eq!(
        from_comment(c, 1, 25.4, &NONE).unwrap().diameter,
        0.1875 * 25.4
    );
    let d = "(T4 T4 0.201 drill - DRILL D0.201)";
    let t = from_comment(d, 1, 25.4, &USUAL).unwrap();
    assert_eq!(t.diameter, 0.201 * 25.4);
    assert!(said(d).agrees(&said("(T4 drill - DRILL D0.2010000001)")));
    assert!(!said(d).agrees(&said("(T4 drill - DRILL D0.2011)")));
}

#[test]
fn an_assumed_angle_out_of_range_gives_no_tool() {
    // The review of dbba8eb, finding 4, at the lowest level: the engine refuses it first.
    for bad in [0.0, 180.0, 200.0, f64::NAN] {
        let a = AssumedAngles {
            drill: Some(bad),
            spot: Some(bad),
        };
        assert!(a.check().is_err(), "{bad}");
        assert!(from_comment("(T8 drill - DRILL D6)", 1, 1.0, &a).is_none());
    }
    assert_eq!(USUAL.check(), Ok(()));
    assert_eq!(NONE.check(), Ok(()));
}
