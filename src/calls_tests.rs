//! Tests of `calls.rs` and `oword.rs`: the words of a call on each control, and the O-word lines.
//! Provenance: our own short lines.

use super::{Call, Keyword, Target, call_of, oword};
use crate::dialect::Dialect;
use nc_lint::token::tokenize;

fn call(control: &str, line: &str) -> Result<Call, String> {
    let d = Dialect::by_name(control).unwrap();
    call_of(&tokenize(line)[0], &d).expect("a call")
}

#[test]
fn a_call_names_its_target_and_its_repeats() {
    for (control, line, target, repeats) in [
        ("fanuc", "M98 P1000", Target::Program(1000), 1),
        ("fanuc", "N5 M98 P0007 L3", Target::Program(7), 3),
        ("fanuc", "M98 P31000", Target::Program(1000), 3),
        ("fanuc", "M98 P00020007", Target::Program(7), 2),
        ("fanuc", "G90 G54 M98 P1000", Target::Program(1000), 1),
        ("haas", "M98 P12345 L99", Target::Program(12345), 99),
        ("haas", "M97 P100 L2", Target::Block(100), 2),
        ("linuxcnc", "M98 P100 L0", Target::Program(100), 0),
        ("tormach", "M98 P100 Q4", Target::Program(100), 4),
        ("tormach", "M98 O100 L10", Target::Program(100), 10),
        ("centroid", "M98 P9100 L0", Target::Program(9100), 0),
    ] {
        assert_eq!(
            call(control, line),
            Ok(Call { target, repeats }),
            "{control}: {line}"
        );
    }
}

#[test]
fn a_call_that_no_fact_covers_is_refused() {
    for (control, line, why) in [
        ("fanuc", "M98", "no P word"),
        ("fanuc", "M98 P1000 L0", "repeat count of 0"),
        ("fanuc", "M98 P31000 L2", "more than four digits"),
        ("fanuc", "M98 P10000", "number to call is 0"),
        ("fanuc", "M98 P1000.", "whole number"),
        ("fanuc", "M98 P1000 P2000", "more than one P"),
        ("fanuc", "G0 X5. M98 P1000", "`X5.`"),
        ("fanuc", "G4 M98 P1000", "`G4`"),
        ("fanuc", "M3 M98 P1000", "another M code"),
        ("fanuc", "M97 P100", "Haas only"),
        ("fanuc", "M98 P1000 Q2", "`Q2`"),
        ("haas", "M98 P1000 L100", "repeat count of 100"),
        ("haas", "M98 (Memory/O01000.nc)", "a file"),
        ("linuxcnc", "G90 M98 P100", "`G90`"),
        ("tormach", "M98 P100 O100", "P and O"),
        ("tormach", "M98 P100 L2 Q2", "L and Q"),
        ("tormach", "M98 P100 L0", "repeat count of 0"),
        ("centroid", "M98 P1000", "9100 to 9999"),
    ] {
        let e = call(control, line).unwrap_err();
        assert!(e.contains(why), "{control}: {line}: {e}");
    }
}

#[test]
fn o_word_lines_are_read_in_any_case_and_spacing() {
    let read = |t: &str| oword(t).map(|w| (w.name, w.keyword, w.comment));
    let k = |n: &str, k, c| Some((n.to_string(), k, c));
    assert_eq!(read("o100 sub"), k("100", Keyword::Sub, false));
    assert_eq!(read("N10 O0100 ENDSUB"), k("100", Keyword::EndSub, false));
    assert_eq!(read("O<My Hole> call"), k("<myhole>", Keyword::Call, false));
    assert_eq!(read("o100call [1.5] [#2]"), k("100", Keyword::Call, false));
    assert_eq!(read("o1 return ; done"), k("1", Keyword::Return, true));
    assert_eq!(read("o1 sub (a)"), k("1", Keyword::Sub, true));
    assert_eq!(read("o1 endsub [-.5]"), k("1", Keyword::EndSub, false));
    assert_eq!(read("o1 call [#<my depth>]"), k("1", Keyword::Call, false));
    let many = |n| format!("o1 call{}", " [1]".repeat(n));
    assert!(read(&many(30)).is_some() && read(&many(31)).is_none());
    for other in [
        "o100 if [#1 gt 2]",
        "o100 repeat [5]",
        "o[#1] call",
        "o100",
        "o100 subs",
        "o1 call [1] G0 Z-9.",
        "o1 call G0 Z-9.",
        "o1 call [1",
        "o1 call []",
        "o1 call [1 G0 Z-9.]",
        "o1 call [1.2.3]",
        "o1 call [inf]",
        "o1 call [[1]]",
        "o1 sub [1]",
        "o1 return [1] [2]",
        "o1 endsub [1] G0 Z-9.",
        "#1=2",
        "o<x sub",
        "(o100 sub)",
    ] {
        assert_eq!(read(other), None, "{other}");
    }
}
