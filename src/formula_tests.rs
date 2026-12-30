//! Tests of `formula.rs`.

use super::*;
use crate::dialect::Control;
use crate::variables::rules;

/// The value of a formula in brackets, with #1 = 10 and #2 = 1.
fn eval(c: Control, text: &str) -> Result<f64, String> {
    let r = rules(c).unwrap();
    let mut vars = Variables::default();
    vars.set(&r, 1, 10.0);
    vars.set(&r, 2, 1.0);
    let mut t = Reader::new(text, &r, &vars);
    let v = t.value(0)?;
    if t.peek().is_some() {
        Err(t.stop())
    } else {
        Ok(v)
    }
}

const ALL: [Control; 5] = [
    Control::LinuxCnc,
    Control::Tormach,
    Control::Fanuc,
    Control::Haas,
    Control::Centroid,
];

#[test]
fn what_every_control_reads() {
    for c in ALL {
        for (text, v) in [
            ("#1", 10.0),
            ("[#1]", 10.0),
            ("[ #1 / 4 ]", 2.5),
            ("[#1-[#2*3]]", 7.0),
            ("[[#1+2]*[#1-2]]", 96.0),
            ("[-3+#1]", 7.0),
            ("[#1*-2]", -20.0),
            ("[.5+1.]", 1.5),
            ("[1+2+3-4]", 2.0),
        ] {
            assert_eq!(eval(c, text), Ok(v), "{c:?} {text}");
        }
    }
}

#[test]
fn what_no_control_reads() {
    for c in ALL {
        for text in [
            "#3",
            "#0",
            "#5221",
            "#<depth>",
            "#",
            "[#1/0]",
            "[#1/[#2-1]]",
            "[#1**2]",
            "[SINE[#1]]",
            "SIN #1",
            "SIN",
            "-SIN[#1]",
            "SIN[]",
            "SIN[#3]",
            "SQRT[-1]",
            "ATAN[#1]/2",
            "[#1 SIN[3]]",
            "POW[#1,2]",
            "[#1 MOD 3]",
            "[#1 EQ 3]",
            "[#1+2",
            "[#1+]",
            "[]",
            "[(1+2)*3]",
            "[1 2]",
            "[1.2.3]",
            "#1+2",
            "+#1",
            "[--1]",
            "#99999999999",
        ] {
            assert!(eval(c, text).is_err(), "{c:?} {text}");
        }
        for deep in ["[", "#", "#[", "-[", "[-", "SIN[", "SIN", "ATAN[1]/["] {
            assert!(eval(c, &deep.repeat(20_000)).is_err(), "{c:?} {deep}");
        }
    }
}

#[test]
fn an_order_that_no_page_gives_needs_brackets() {
    for c in ALL {
        let mixed = eval(c, "[#1+#2*3]");
        let known = !matches!(c, Control::Haas | Control::Centroid);
        assert_eq!(mixed.ok(), known.then_some(13.0), "{c:?}");
        for (text, v) in [("[#1-3-2]", 5.0), ("[#1/2*5]", 25.0), ("[#1-3+2]", 9.0)] {
            let known = matches!(c, Control::LinuxCnc | Control::Tormach);
            assert_eq!(eval(c, text).ok(), known.then_some(v), "{c:?} {text}");
        }
    }
    assert_eq!(eval(Control::Fanuc, "[#1-#2*3]"), Ok(7.0));
    assert_eq!(eval(Control::LinuxCnc, "[8/4-6/3*2]"), Ok(-2.0));
}

#[test]
fn signs_and_computed_numbers_only_where_a_page_gives_them() {
    for c in ALL {
        let haas = c == Control::Haas;
        for (text, v) in [("-#1", -10.0), ("-[#1+2]", -12.0), ("[-#1+2]", -8.0)] {
            assert_eq!(eval(c, text).ok(), haas.then_some(v), "{c:?} {text}");
        }
        let indirect = c != Control::Centroid;
        assert_eq!(eval(c, "#[#2+1]").ok(), indirect.then_some(1.0), "{c:?}");
        assert_eq!(eval(c, "#[#2]").ok(), indirect.then_some(10.0), "{c:?}");
        assert!(eval(c, "#[#2/2]").is_err(), "{c:?}");
        let double = matches!(c, Control::LinuxCnc | Control::Tormach);
        assert_eq!(eval(c, "##2").ok(), double.then_some(10.0), "{c:?}");
    }
}

/// #1 = 10 and #2 = 1.
#[test]
fn functions_on_the_controls_that_have_pages_for_them() {
    use Control::{Fanuc, Haas};
    for c in ALL {
        for (text, v, on) in [
            ("[2*sin [#1*3]]", 1.0, &[Fanuc, Haas][..]),
            ("SQRT[[#1*#1]-[6*6]]", 8.0, &[Fanuc, Haas]),
            ("FIX[#1/4]", 2.0, &[Fanuc, Haas]),
            ("ABS[#2-3]", 2.0, &[Fanuc, Haas]),
            ("ATAN[#2]", 45.0, &[Fanuc, Haas]),
            ("[ATAN[#2]]", 45.0, &[Fanuc, Haas]),
            ("#[FIX[#1/9]]", 10.0, &[Fanuc, Haas]),
            ("FUP[#1/4]", 3.0, &[Fanuc]),
            ("SQR[4]", 2.0, &[Fanuc]),
            ("ATAN[#2]/[0-#2]", 135.0, &[Fanuc]),
            ("ATAN[0-#2]", -45.0, &[Fanuc]),
            ("[[ATAN[#2]]/3]", 15.0, &[Fanuc, Haas]),
            ("ASIN[0-0.5]", 0.0, &[]),
            ("ATAN[0-#2]/[#2]", 0.0, &[]),
        ] {
            let found = eval(c, text);
            let right = match &found {
                Ok(f) => on.contains(&c) && (f - v).abs() < 1e-9,
                Err(_) => !on.contains(&c),
            };
            assert!(right, "{c:?} {text}: {found:?}");
        }
    }
}

#[test]
fn round_is_read_in_a_statement_only() {
    let r = rules(Control::Haas).unwrap();
    let vars = Variables::default();
    assert_eq!(Reader::statement("ROUND[1.6]", &r, &vars).value(0), Ok(2.0));
    assert!(Reader::new("ROUND[1.6]", &r, &vars).value(0).is_err());
}

#[test]
fn a_function_uses_a_level_of_brackets_on_fanuc() {
    assert_eq!(eval(Control::Fanuc, "ABS[[[[[#1]]]]]"), Ok(10.0));
    assert!(eval(Control::Fanuc, "ABS[[[[[[#1]]]]]]").is_err());
}

#[test]
fn fanuc_has_five_levels_of_brackets() {
    let nest = |n: usize| format!("{}#1{}", "[".repeat(n), "]".repeat(n));
    assert_eq!(eval(Control::Fanuc, &nest(5)), Ok(10.0));
    assert!(eval(Control::Fanuc, &nest(6)).is_err());
    assert_eq!(eval(Control::LinuxCnc, &nest(6)), Ok(10.0));
}
