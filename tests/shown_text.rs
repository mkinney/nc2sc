//! No finding has a character that acts on the screen, whatever the program has.
//! Provenance: our own programs.

use gcode_sim::dialect::{Control, Dialect};
use gcode_sim::interp::{Options, interpret};
use gcode_sim::operations::operations;
use gcode_sim::shown::hides;

/// Every control, by the name that the command line takes.
const CONTROLS: &[&str] = &[
    "linuxcnc",
    "tormach",
    "fanuc",
    "centroid",
    "haas",
    "grbl",
    "grblhal",
    "mach3",
    "mach4",
    "mazak",
    "okuma",
    "sinumerik",
];

/// A program with `c` in each place that a message can quote.
fn program(c: char) -> String {
    let lines = [
        "G21 G90",
        "(T1 a? - DRILL D?5)",
        "(OPERATION: a?b)",
        "T1? M6",
        "S100 M3",
        "Q?1",
        "G1 X?1 F100",
        "G1 X1?",
        "G1.? X1",
        "N?1 G1 X2",
        "G1 X[?]",
        "#1=?",
        "#?=1",
        "o<a?> call",
        "M98 P?2",
        "M98 <a?.nc>",
        "?",
        "/? G1 X1",
        "G1 X=?",
        "L?A",
        "CYCLE81(?)",
        "M30",
        "?after",
    ];
    lines.join("\n").replace('?', &c.to_string()) + "\n"
}

#[test]
fn no_finding_has_a_control_character() {
    let ascii = (0..0x20u8).chain([0x7f]).map(char::from);
    let more = [
        '\u{85}', '\u{9b}', '\u{200f}', '\u{2028}', '\u{202e}', '\u{2066}',
    ];
    let mut found = 0;
    for c in ascii.chain(more).filter(|c| *c != '\n') {
        let text = program(c);
        for name in CONTROLS {
            let d = Dialect::by_name(name).unwrap();
            let p = interpret(&text, &d, &Options::default());
            for i in p.issues.iter() {
                assert!(!i.text.contains(hides), "{name} {c:?}: {:?}", i.text);
                found += 1;
            }
            let (ops, _) = operations(&text, &p, usize::MAX);
            assert!(ops.iter().all(|o| !o.name.contains(hides)), "{name} {c:?}");
        }
    }
    assert!(found > 1000, "{found}");
}

#[test]
fn an_ordinary_text_is_quoted_as_it_is() {
    let d = Dialect::by_name("fanuc").unwrap();
    assert_eq!(d.control, Control::Fanuc);
    let p = interpret("G21 G90\nQ<é 漢>\nM30\n", &d, &Options::default());
    assert!(
        p.issues.iter().any(|i| i.text.contains("`<é 漢>`")),
        "{:?}",
        p.issues
    );
}
