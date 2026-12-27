//! Tests of `macro_call.rs`: the words of a G65 line on each control.
//! Provenance: our own short lines; the letters are those of the pages named there.

use super::{MacroCall, called, macro_call};
use crate::calls::Target;
use crate::dialect::Dialect;
use nc_lint::token::tokenize;

fn found(control: &str, line: &str) -> Option<Result<MacroCall, String>> {
    let d = Dialect::by_name(control).unwrap();
    macro_call(&tokenize(line)[0], &d)
}

#[test]
fn each_letter_sets_its_variable() {
    let line = "N5 G65 P9100 L2 A1. B2. C3. I4. J5. K6. D7. E8. F9. H11. Q17. R18. S19. T20. U21. \
                V22. W23. X24. Y25. Z26. (all)";
    for control in ["fanuc", "haas", "centroid"] {
        let c = found(control, line).unwrap().unwrap();
        assert_eq!(c.call.target, Target::Program(9100));
        assert_eq!(c.call.repeats, 2);
        assert_eq!(c.arguments.len(), 20);
        for a in &c.arguments {
            assert_eq!(a.value, format!("{}.", a.variable), "{control}: {a:?}");
        }
    }
    let c = found("fanuc", "G65P9100M13.").unwrap().unwrap();
    assert_eq!(c.arguments[0].variable, 13);
}

#[test]
fn a_value_goes_to_the_next_letter_outside_brackets() {
    let c = found("fanuc", "/g065 p9100 x[#1*[2.+#3]] (X9.) z-#4 ; Y1.");
    let c = c.unwrap().unwrap();
    let read: Vec<_> = c.arguments.iter().map(|a| (a.letter, &*a.value)).collect();
    assert_eq!(read, [('X', "[#1*[2.+#3]]"), ('Z', "-#4")]);
}

#[test]
fn what_no_fact_covers_is_refused() {
    for (control, line, why) in [
        ("fanuc", "G65 X1.", "no P"),
        ("fanuc", "G65 P#1", "digits only"),
        ("fanuc", "G65 P9100.", "digits only"),
        ("fanuc", "G65 P9100 L#1", "digits only"),
        ("fanuc", "G65 P9100 L0", "repeat count of 0"),
        ("haas", "G65 P9100 L0", "repeat count of 0"),
        ("haas", "G65 P9100 L10000", "repeat count of 10000"),
        ("fanuc", "G65 P10000", "P10000"),
        ("fanuc", "G65 P0", "P0"),
        ("centroid", "G65 P100", "P100"),
        ("fanuc", "G90 G65 P9100", "not the first word"),
        ("haas", "M8 G65 P9100", "not the first word"),
        ("fanuc", "X#1 G65 P9100", "not the first word"),
        ("fanuc", "N10 #100=-9. G65 P9100", "block number"),
        ("fanuc", "N#5221 G65 P9100", "block number"),
        ("haas", "N1.2.3 G65 P9100", "block number"),
        ("haas", "N[#1+1] G65 P9100", "block number"),
        ("centroid", "N-5 G65 P9100", "block number"),
        ("centroid", "N1.5 G65 P9100", "block number"),
        ("fanuc", "N1234567890 G65 P9100", "block number"),
        ("fanuc", "N1 N2 G65 P9100", "not the first word"),
        ("fanuc", "G65 G90 P9100", "G cannot"),
        ("fanuc", "G65 P9100 N5", "N cannot"),
        ("haas", "G65 P9100 M8", "M in a G65 line"),
        ("fanuc", "G65 P9100 P9200", "P is twice"),
        ("fanuc", "G65 P9100 X1. X2.", "X is twice"),
        ("haas", "G65 P9100 I1. J2. I3.", "I is twice"),
        ("haas", "G65 P9100 J1. X3. I3.", "not in this order"),
        ("fanuc", "G65 P9100 K1. I2.", "not in this order"),
        ("fanuc", "G65 P9100 X", "cannot be read"),
        ("fanuc", "/2 G65 P9100", "cannot be read"),
        ("haas", "G65 (/Memory/a.nc) A1.", "no P"),
    ] {
        let why_not = found(control, line).expect(line).unwrap_err();
        assert!(why_not.contains(why), "{control}: {line}: {why_not}");
    }
}

#[test]
fn another_line_or_control_has_no_macro_call() {
    for (control, line) in [
        ("linuxcnc", "G65 P9100"),
        ("tormach", "G65 P9100"),
        ("mazak", "G65 P9100"),
        ("mach3", "G65 P9100"),
        ("fanuc", "G66 P9100 X1."),
        ("fanuc", "G1 X#1 Y65."),
        ("fanuc", "#1=65."),
        ("fanuc", "IF [#1 GT 0] G65 P9100"),
        ("fanuc", "G1 X#1 (G65 P9100)"),
    ] {
        assert_eq!(found(control, line), None, "{control}: {line}");
    }
    let d = Dialect::by_name("fanuc").unwrap();
    let target = |line: &str| called(&tokenize(line)[0], &d);
    assert_eq!(target("M98 P100"), Some(Target::Program(100)));
    assert_eq!(target("G65 P200 X#1"), Some(Target::Program(200)));
    assert_eq!(target("G65 X#1"), None);
}
