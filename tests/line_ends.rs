//! A program with Windows line ends (CR LF) reads the same as with LF, on every control, and a
//! carriage return in the middle of a line is refused (#131). Provenance: our own code.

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
fn every_stored_program_reads_the_same_with_crlf_on_every_control() {
    let o = Options {
        tools: tools::parse_table(TABLE).unwrap(),
        ..Options::default()
    };
    for (path, text) in programs() {
        let windows = crlf(&text);
        for name in NAMES.split(", ") {
            let d = Dialect::by_name(name).unwrap();
            let (a, b) = (interpret(&text, &d, &o), interpret(&windows, &d, &o));
            let at = format!("{} on {name}", path.display());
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
fn carriage_returns_at_the_end_of_a_line_are_read() {
    // CR CR LF is what a Windows program in text mode makes of CR LF; the last line has no LF.
    let text = format!("{CUT}G1 Z-1 F300 ;cut\nM30");
    for end in ["\r\n", "\r\r\n"] {
        let program = format!("{}\r", text.replace('\n', end));
        let o = common::run("linuxcnc", &program, None);
        assert_eq!(o.report.errors, 0, "{:?}", o.report.issues);
        assert_eq!(o.dexel.h, common::run("linuxcnc", &text, None).dexel.h);
    }
}
