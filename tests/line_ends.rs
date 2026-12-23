//! A program with Windows line ends (CR LF), or with LF CR CR, reads the same as with LF, on every
//! control, and a carriage return in the middle of a line is refused (#131). Provenance: our own code.

mod common;

use std::path::{Path, PathBuf};

use common::{TABLE, config};
use gcode_sim::dialect::{Dialect, NAMES};
use gcode_sim::interp::{Options, interpret};
use gcode_sim::tools;

const CUT: &str = "G21 G90 G17\nT1 M6\nS5000 M3\nG0 X0 Y0 Z5\n";

/// Every file under `dir` with this extension.
fn files(dir: &Path, ext: &str, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            files(&path, ext, out);
        } else if path.extension().is_some_and(|e| e == ext) {
            out.push(path);
        }
    }
}

/// The stored programs of the repository, with their text.
fn programs() -> Vec<(PathBuf, String)> {
    let mut found = Vec::new();
    for dir in ["examples", "tests/fixtures", "tools"] {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join(dir);
        files(&dir, "nc", &mut found);
    }
    assert!(found.len() >= 15, "{found:?}");
    let read = |p: PathBuf| {
        let text = std::fs::read_to_string(&p).unwrap();
        (p, text)
    };
    found.into_iter().map(read).collect()
}

fn crlf(text: &str) -> String {
    text.replace('\n', "\r\n")
}

#[test]
fn the_stored_programs_have_lf_line_ends_in_the_work_tree() {
    // `.gitattributes` keeps them so, also in a clone with core.autocrlf=true.
    for (path, text) in programs() {
        assert!(!text.contains('\r'), "{}", path.display());
    }
}

#[test]
fn every_stored_program_reads_the_same_with_other_line_ends_on_every_control() {
    let o = Options {
        tools: tools::parse_table(TABLE).unwrap(),
        ..Options::default()
    };
    for (path, text) in programs() {
        // LF CR CR is a line end that a control can write (the review of PR #135).
        let ends = ["\r\n", "\n\r\r"];
        for (name, end) in NAMES.split(", ").flat_map(|n| ends.map(|e| (n, e))) {
            let d = Dialect::by_name(name).unwrap();
            let other = text.replace('\n', end);
            let (a, b) = (interpret(&text, &d, &o), interpret(&other, &d, &o));
            let at = format!("{} on {name} with {end:?}", path.display());
            assert_eq!(a.issues, b.issues, "{at}");
            assert!(a.moves == b.moves, "{at}: the moves differ");
            assert_eq!(a.units, b.units, "{at}");
            let tools = |p: &gcode_sim::interp::Program| format!("{:?}", p.comment_tools);
            assert_eq!(tools(&a), tools(&b), "{at}");
        }
    }
}

#[test]
fn a_tool_table_reads_the_same_with_crlf() {
    let tools = |t: &str| format!("{:?}", tools::parse_table(t).unwrap());
    assert_eq!(tools(TABLE), tools(&crlf(TABLE)));
    assert_eq!(tools(TABLE), tools(&TABLE.replace('\n', "\n\r\r")));
}

#[test]
fn a_carriage_return_inside_a_line_of_a_tool_table_is_refused() {
    // The unit would be a part of the comment: the tool would be 0.25 mm wide, not 0.25 in.
    let table = "units mm\n# now inch\runits inch\nT1 flat 0.25\n";
    let e = tools::parse_table(table).unwrap_err();
    assert!(e.contains("line 2 of the tool table has a carriage"), "{e}");
}

#[test]
fn a_long_program_with_cr_line_ends_is_refused_for_its_line_ends() {
    // It is one line, longer than the longest that is read; the message names the cause.
    let program = format!("{CUT}{}M30\n", "G1 Z-1 F300\n".repeat(6000)).replace('\n', "\r");
    let e = gcode_sim::run(&program, "test.nc", None, &config("linuxcnc"));
    let e = e.err().unwrap();
    assert!(e.contains("carriage return"), "{e}");
    let d = Dialect::by_name("linuxcnc").unwrap();
    let p = interpret(&program, &d, &Options::default());
    assert_eq!(p.issues[0].rule, "line-ends");
}

#[test]
fn a_line_that_starts_with_carriage_returns_reads_the_same() {
    // The characters that count at the start of a line: %, / and a comment.
    for text in [
        format!("%\n{CUT}/G1 Z-1 F300\n;note\n(note)\nG1 X5\nM30\n%\n"),
        format!("%a note G1 Z-9\n{CUT}//a note\nN10 G1 Z-1 F300\nM30\n"),
    ] {
        for name in NAMES.split(", ") {
            let d = Dialect::by_name(name).unwrap();
            let read = |t: &str| interpret(t, &d, &Options::default());
            let (a, b) = (read(&text), read(&text.replace('\n', "\n\r\r")));
            assert_eq!(a.issues, b.issues, "{name}: {text}");
            assert!(a.moves == b.moves, "{name}: {text}");
        }
    }
}

#[test]
fn a_carriage_return_inside_a_line_is_refused() {
    // The reader ends a line at LF only, so the cut would be a part of the comment: lost.
    for program in [
        format!("{CUT};a note\rG1 Z-1 F300\nM30\n"),
        format!("{CUT}(a note\rG1 Z-1 F300)\nM30\n"),
        // A whole program with old Mac line ends is one line.
        format!("{CUT}G1 Z-1 F300\nM30\n").replace('\n', "\r"),
    ] {
        for name in NAMES.split(", ") {
            let e = gcode_sim::run(&program, "test.nc", None, &config(name));
            let e = e.err().unwrap_or_else(|| panic!("{name}: {program:?}"));
            assert!(e.contains("carriage return"), "{name}: {e}");
            let d = Dialect::by_name(name).unwrap();
            let p = interpret(&program, &d, &Options::default());
            assert!(p.moves.is_empty() && p.issues.len() == 1, "{name}");
        }
    }
}

#[test]
fn carriage_returns_beside_the_end_of_a_line_are_read() {
    // CR CR LF is what a Windows program in text mode makes of CR LF; the last line has no LF.
    let text = format!("{CUT}G1 Z-1 F300 ;cut\nM30");
    for end in ["\r\n", "\r\r\n", "\n\r\r", "\n\r"] {
        let program = format!("{}\r", text.replace('\n', end));
        let o = common::run("linuxcnc", &program, None);
        assert_eq!(o.report.errors, 0, "{:?}", o.report.issues);
        assert_eq!(o.dexel.h, common::run("linuxcnc", &text, None).dexel.h);
    }
}
