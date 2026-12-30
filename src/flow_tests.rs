//! Tests of `flow.rs`: the statements as written, and the conditions.

use nc_lint::token::tokenize;

use super::*;
use crate::variables::{Variables, rules};

fn dialect(name: &str) -> Dialect {
    Dialect::by_name(name).unwrap()
}

#[test]
fn the_statements_as_written() {
    use Statement::*;
    for control in ["fanuc", "haas"] {
        let d = dialect(control);
        for (line, wanted) in [
            ("GOTO 10", Goto(10)),
            ("goto0010 (on)", Goto(10)),
            ("N5 GOTO99999999", Goto(99_999_999)),
            ("IF[#1GT2]GOTO10", IfGoto("#1GT2", 10)),
            (
                "N5 IF [#[#1+1] LT [2]] GOTO 10 ; on",
                IfGoto("#[#1+1] LT [2]", 10),
            ),
            (
                "if [#1 eq 2] then #1=[#1+1]",
                IfThen("#1 eq 2", Ok("#1=[#1+1]")),
            ),
            ("WHILE [#1 LE 5] DO1", Do(Some("#1 LE 5"), 1)),
            ("DO 3", Do(None, 3)),
            ("N7 END2", End(2)),
        ] {
            let block = &tokenize(line)[0];
            assert_eq!(statement(block, &d), Some(Ok(wanted)), "{control}: {line}");
        }
    }
    let block = &tokenize("WH [#1 LT 2] DO1")[0];
    let found = statement(block, &dialect("haas"));
    assert_eq!(found, Some(Ok(Do(Some("#1 LT 2"), 1))));
    assert_eq!(statement(block, &dialect("fanuc")), None);
}

#[test]
fn what_is_not_read_says_why() {
    for (line, why) in [
        ("/GOTO 10", "starts with /"),
        ("(on) GOTO 10", "put the comment after it"),
        ("GOTO #1", "digits only"),
        ("GOTO [10]", "digits only"),
        ("GOTO 0", "digits only"),
        ("GOTO 100000000", "digits only"),
        ("GOTO 10 G0 X1.", "digits only"),
        ("GOTO N10", "digits only"),
        ("DO4", "1, 2 or 3"),
        ("END", "1, 2 or 3"),
        ("END1 #1=2", "1, 2 or 3"),
        ("IF #1 GT 2 GOTO 10", "in brackets"),
        ("IF [#1 GT 2 GOTO 10", "in brackets"),
        ("IF [#1 GT 2] M99", "GOTO or THEN"),
        ("IF [#1 GT 2]", "GOTO or THEN"),
        ("WHILE [#1 GT 2] GOTO 10", "DO1, DO2 or DO3"),
    ] {
        for control in ["fanuc", "haas"] {
            let block = &tokenize(line)[0];
            let found = statement(block, &dialect(control));
            let text = found.unwrap().unwrap_err();
            assert!(text.contains(why), "{control} {line}: {text}");
        }
    }
}

#[test]
fn other_lines_and_controls_have_no_statement() {
    for line in ["G1 X#1", "#1=2", "G0 X1.", "DPRNT[X]", "G0 X#1 GOTO 10"] {
        assert_eq!(statement(&tokenize(line)[0], &dialect("fanuc")), None);
    }
    for control in ["linuxcnc", "tormach", "centroid", "mach3", "grblhal"] {
        let block = &tokenize("GOTO 10")[0];
        assert_eq!(statement(block, &dialect(control)), None, "{control}");
    }
}

/// The condition with #1 = 10 and #2 = 0.1 + 0.2.
fn check(text: &str) -> Result<bool, String> {
    let r = rules(Control::Fanuc).unwrap();
    let mut vars = Variables::default();
    vars.set(&r, 1, 10.0);
    vars.set(&r, 2, 0.1 + 0.2);
    holds(Reader::new(text, &r, &vars)).map(|found| found.0)
}

#[test]
fn the_six_comparisons() {
    for (word, wanted) in [
        ("EQ", [false, true, false]),
        ("NE", [true, false, true]),
        ("GT", [false, false, true]),
        ("GE", [false, true, true]),
        ("LT", [true, false, false]),
        ("le", [true, true, false]),
    ] {
        for (left, wanted) in ["9.", "#1", "[#1+1]"].into_iter().zip(wanted) {
            let text = format!("{left} {word} 10");
            assert_eq!(check(&text), Ok(wanted), "{text}");
        }
    }
    assert_eq!(check("#1GT-10."), Ok(true));
}

#[test]
fn a_condition_in_doubt_is_an_error() {
    for (text, why) in [
        ("#1", "two values"),
        ("#1+1 GT 2", "two values"),
        ("#1 GT 2+1", "two values"),
        ("#1 GT 2 AND #1 LT 5", "two values"),
        ("#1 = 2", "two values"),
        ("#3 EQ 1", "#3 has no value"),
        ("#1 EQ #0", "for free use"),
        ("", "ends too early"),
        // The computer has 0.30000000000000004 for #2.
        ("#2 GT 0.3", "other way"),
        ("#2 EQ 0.3", "other way"),
    ] {
        let found = check(text).unwrap_err();
        assert!(found.contains(why), "{text}: {found}");
    }
}
