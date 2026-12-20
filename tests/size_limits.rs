//! Files and lines over the size limits are refused with the limit in the message, and program
//! text in an issue is shortened (#39).

mod common;

use std::fs::File;
use std::path::{Path, PathBuf};
use std::process::Command;

use common::{config, rules, run};
use gcode_sim::limits::{
    MAX_LINE_BYTES, MAX_MODEL_BYTES, MAX_PROGRAM_BYTES, MAX_TABLE_BYTES, read,
};
use gcode_sim::tools;

const CUT: &str = "G21 G90 G17\nT1 M6\nS5000 M3\nG0 X0 Y0 Z5\nG1 Z-1 F300\n";

/// Why the library refuses a program.
fn why(program: &str) -> String {
    let refused = gcode_sim::run(program, "test.nc", None, &config("linuxcnc"));
    refused.err().expect("the program is refused")
}

#[test]
fn one_line_of_50_mb_is_refused() {
    // The two programs of #39: a comment, and a macro statement.
    let fill = "1".repeat(50_000_000);
    for line in [format!("({fill})"), format!("#1={fill}")] {
        let e = why(&format!("G21\n{line}\n"));
        let want = format!("line 2 of the program is longer than {MAX_LINE_BYTES} bytes");
        assert!(e.contains(&want) && e.len() < 200, "{}", e.len());
    }
}

#[test]
fn a_line_at_the_limit_is_read() {
    let comment = format!("({})", "x".repeat(MAX_LINE_BYTES - 2));
    let o = run("linuxcnc", &format!("{CUT}{comment}\nM30\n"), None);
    assert!(o.report.pass, "{:?}", o.report.issues);
}

#[test]
fn a_program_at_the_limit_is_read_and_a_larger_one_is_not() {
    // Blank lines after the end: only the size counts.
    let mut text = format!("{CUT}M30\n");
    text.push_str(&"\n".repeat(MAX_PROGRAM_BYTES - text.len()));
    assert!(run("linuxcnc", &text, None).report.pass);
    text.push('\n');
    assert!(why(&text).contains("the program is larger than 64 MiB"));
}

#[test]
fn interpret_itself_refuses_a_program_over_the_limits() {
    // A library caller that skips `run`: one error, no moves (#39 review).
    use gcode_sim::interp::{Options, interpret};
    let d = gcode_sim::dialect::Dialect::by_name("linuxcnc").unwrap();
    let o = Options::default();
    let long = format!("({})\n{CUT}M30\n", "x".repeat(MAX_LINE_BYTES + 1));
    let mut big = format!("{CUT}M30\n");
    big.push_str(&"\n".repeat(MAX_PROGRAM_BYTES + 1 - big.len()));
    for (text, want) in [
        (long, "line 1 of the program is longer than"),
        (big, "the program is larger than 64 MiB"),
    ] {
        let p = interpret(&text, &d, &o);
        assert!(p.moves.is_empty(), "{want}");
        assert_eq!(p.issues.len(), 1, "{want}");
        assert_eq!(p.issues[0].rule, "too-large");
        assert!(p.issues[0].text.contains(want), "{}", p.issues[0].text);
    }
    assert!(!interpret(&format!("{CUT}M30\n"), &d, &o).moves.is_empty());
}

#[test]
fn a_tool_table_at_the_limit_is_read_and_a_larger_one_is_not() {
    let mut text = String::from("1 flat 6\n#");
    text.push_str(&"x".repeat(MAX_TABLE_BYTES - text.len()));
    assert_eq!(tools::parse_table(&text).unwrap().len(), 1);
    text.push('x');
    let e = tools::parse_table(&text).unwrap_err();
    assert!(e.contains("the tool table is larger than 1 MiB"), "{e}");
}

#[test]
fn program_text_in_an_issue_is_shortened() {
    let long = "1".repeat(60_000);
    for (line, rule) in [
        (format!("#1={long}"), "macro"),
        (format!("G1 X1.{long}.1"), "word-format"),
        (format!("G1 A{long}"), "axis-not-simulated"),
        (format!("G1 X{long}"), "no-decimal-point"),
    ] {
        let o = run("haas", &format!("{CUT}{line}\nM30\n"), None);
        assert!(rules(&o).contains(&(rule, 6)), "{rule}");
        let longest = o.report.issues.iter().map(|i| i.text.len()).max();
        assert!(longest.is_some_and(|n| n < 300), "{rule}: {longest:?}");
    }
    let e = tools::parse_table(&format!("1 flat {long}x\n")).unwrap_err();
    assert!(e.contains("bad number") && e.len() < 200, "{}", e.len());
}

#[test]
fn a_model_over_the_limit_is_refused_by_the_library() {
    // A text STL padded past the limit: refused before it is read, whoever read the file.
    let mut stl = b"solid a\nvertex 0 0 0\nvertex 1 0 0\nvertex 0 1 0\n".to_vec();
    stl.resize(MAX_MODEL_BYTES, b' ');
    assert!(gcode_sim::model::read_stl(&stl).is_ok());
    stl.push(b' ');
    let e = gcode_sim::model::read_stl(&stl).unwrap_err();
    assert!(e.contains("the model is larger than 256 MiB"), "{e}");
}

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("gcode-sim-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A file of `len` zero bytes that takes no room on the disk.
fn zeros(path: &Path, len: usize) {
    File::create(path).unwrap().set_len(len as u64).unwrap();
}

#[test]
fn a_file_is_read_up_to_its_limit() {
    let dir = folder("read");
    let path = dir.join("f");
    zeros(&path, 1 << 20);
    assert_eq!(read(&path, "the file", 1 << 20).unwrap().len(), 1 << 20);
    zeros(&path, (1 << 20) + 1);
    let e = read(&path, "the file", 1 << 20).unwrap_err();
    assert!(e.contains("the file is larger than 1 MiB"), "{e}");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn the_command_line_refuses_each_file_that_is_too_large() {
    let dir = folder("sizes");
    let at = |f: &str| dir.join(f).display().to_string();
    std::fs::write(at("p.nc"), format!("{CUT}M30\n")).unwrap();
    zeros(Path::new(&at("big.nc")), MAX_PROGRAM_BYTES + 1);
    zeros(Path::new(&at("big.txt")), MAX_TABLE_BYTES + 1);
    zeros(Path::new(&at("big.stl")), MAX_MODEL_BYTES + 1);
    let (p, out) = (at("p.nc"), at("out"));
    let (nc, table, stl) = (at("big.nc"), at("big.txt"), at("big.stl"));
    for (args, want) in [
        (vec![&*nc], "the program is larger than 64 MiB"),
        (
            vec![&*p, "--tools", &*table],
            "the tool table is larger than 1 MiB",
        ),
        (
            vec![&*p, "--model", &*stl],
            "the model is larger than 256 MiB",
        ),
    ] {
        let run = Command::new(env!("CARGO_BIN_EXE_gcode-sim"))
            .args(args)
            .args(["--control", "linuxcnc", "--stock", "40,40,10", "--out"])
            .arg(&out)
            .output()
            .unwrap();
        let text = String::from_utf8(run.stderr).unwrap();
        assert!(text.contains(want), "{want}: {text}");
        assert_eq!(run.status.code(), Some(2), "{want}");
    }
    std::fs::remove_dir_all(&dir).unwrap();
}
