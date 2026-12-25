//! The command line: what it refuses (#174, #176), which files it writes and leaves (#175), and that
//! a text of the program is printed as text.
//! Provenance: our own programs.

use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

const GOOD: &str =
    "G21 G90 G17 G94\nT1 M6\nS5000 M3\nG0 X-40. Y0. Z5.\nG1 Z-1. F100.\nG1 X40.\nG0 Z5.\nM30\n";
/// A rapid into the stock.
const BAD: &str = "G21 G90 G17 G94\nT1 M6\nS5000 M3\nG0 X0. Y0. Z5.\nG0 Z-9.\nM30\n";

struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Folder {
        let dir =
            std::env::temp_dir().join(format!("gcode-sim-line-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("tools.txt"), "1 flat 6\n").unwrap();
        Folder(dir)
    }

    fn put(&self, name: &str, text: &str) {
        std::fs::write(self.0.join(name), text).unwrap();
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut c = Command::new(env!("CARGO_BIN_EXE_gcode-sim"));
        c.current_dir(&self.0).args(args);
        c.args(["--control", "fanuc", "--tools", "tools.txt"]);
        c.args(["--stock", "50,50,10", "--res", "0.5", "--out", "out"]);
        c
    }

    fn run(&self, args: &[&str]) -> Output {
        self.command(args).output().unwrap()
    }

    fn outputs(&self) -> Vec<String> {
        let Ok(all) = std::fs::read_dir(self.0.join("out")) else {
            return Vec::new();
        };
        let mut all: Vec<String> = all
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        all.sort();
        all
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn said(bytes: &[u8]) -> String {
    String::from_utf8(bytes.to_vec()).unwrap()
}

#[test]
fn a_second_program_is_refused_and_not_dropped() {
    let f = Folder::new("two");
    f.put("a_bad.nc", BAD);
    f.put("b_good.nc", GOOD);
    let o = f.run(&["a_bad.nc", "b_good.nc", "--format", "brief"]);
    assert_eq!((o.status.code(), said(&o.stdout)), (Some(2), String::new()));
    let error = said(&o.stderr);
    assert!(
        error.contains("one program at a time, not also `b_good.nc`"),
        "{error}"
    );
    assert!(f.outputs().is_empty());
    // Each alone gives its own verdict.
    assert_eq!(f.run(&["a_bad.nc"]).status.code(), Some(1));
    assert_eq!(f.run(&["b_good.nc"]).status.code(), Some(0));
}

#[test]
fn a_word_that_is_no_format_or_no_number_is_refused() {
    let f = Folder::new("words");
    f.put("p.nc", GOOD);
    for (args, text) in [
        (["--format", "breif"], "format `breif`: use json or brief"),
        (["--probe", "nan,nan"], "bad number `nan` in `nan,nan`"),
        (["--probe", "1,inf"], "bad number `inf` in `1,inf`"),
        (["--tol", "nan"], "--tol: bad number `nan`"),
    ] {
        let o = f.run(&["p.nc", args[0], args[1]]);
        assert_eq!((o.status.code(), said(&o.stdout)), (Some(2), String::new()));
        let error = said(&o.stderr);
        assert!(error.contains(text), "{args:?}: {error}");
    }
    for args in [
        ["--format", "json"],
        ["--format", "brief"],
        ["--probe", "1,1"],
    ] {
        assert_eq!(f.run(&["p.nc", args[0], args[1]]).status.code(), Some(0));
    }
}

/// `gcode-sim ... | head -c 80`: the reader goes before the text is written.
#[test]
fn a_reader_that_stops_early_is_no_panic_and_the_status_stays() {
    let f = Folder::new("pipe");
    f.put("good.nc", GOOD);
    f.put("bad.nc", BAD);
    for (name, code) in [("good.nc", 0), ("bad.nc", 1)] {
        let mut run = f.command(&[name]);
        let mut run = run
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        drop(run.stdout.take());
        let o = run.wait_with_output().unwrap();
        assert_eq!(
            (o.status.code(), said(&o.stderr)),
            (Some(code), String::new())
        );
    }
}

#[test]
fn a_run_that_fails_leaves_no_report_of_an_earlier_one() {
    let f = Folder::new("stale");
    f.put("p.nc", GOOD);
    f.put("q.nc", GOOD);
    for p in ["p.nc", "q.nc"] {
        assert_eq!(f.run(&[p]).status.code(), Some(0));
    }
    let of = |stem: &str| ["part.3mf", "part.stl", "report.json"].map(|s| format!("{stem}.{s}"));
    assert_eq!(f.outputs(), [of("p"), of("q")].concat());
    // A carriage return in a line is refused before anything is cut.
    f.put("p.nc", &BAD.replace("G0 X0.", "G0\rX0."));
    assert_eq!(f.run(&["p.nc"]).status.code(), Some(2));
    assert_eq!(f.outputs(), of("q"));
    // So is a table that cannot be read.
    f.put("tools.txt", "1 flat\n");
    assert_eq!(f.run(&["q.nc"]).status.code(), Some(2));
    assert!(f.outputs().is_empty());
}

#[test]
fn an_output_is_not_written_over_the_model() {
    let f = Folder::new("model");
    f.put("p.nc", GOOD);
    assert_eq!(f.run(&["p.nc"]).status.code(), Some(0));
    let model = f.0.join("out").join("p.part.stl");
    let before = std::fs::read(&model).unwrap();
    // The part of the last run as the model of this one.
    let o = f.run(&["p.nc", "--model", "out/p.part.stl"]);
    assert_eq!(o.status.code(), Some(2));
    assert!(
        said(&o.stderr).contains("is an input"),
        "{}",
        said(&o.stderr)
    );
    assert_eq!(std::fs::read(&model).unwrap(), before);
    assert_eq!(f.outputs().len(), 3, "nothing is removed either");
}

fn has_control(text: &str) -> bool {
    text.chars().any(|c| c.is_control() && c != '\n')
}

#[test]
fn control_characters_of_a_program_are_printed_as_text() {
    let f = Folder::new("shown");
    let text = BAD
        .replace("T1 M6", "Q\u{1b}[2Jx\nT1 M6")
        .replace("M30", "(OPERATION: a\u{1b}[2Jb)\nG1 X1. F100.\nM30");
    f.put("p.nc", &text);
    let o = f.run(&["p.nc", "--format", "brief", "--time"]);
    let out = said(&o.stdout);
    assert_eq!(o.status.code(), Some(1), "{out}");
    assert!(!has_control(&out), "{out:?}");
    assert!(
        out.contains("`Q\\x1b[2Jx`") && out.contains("a\\x1b[2Jb"),
        "{out}"
    );
    assert!(out.ends_with("errors)\n"), "{out}");
    // In a table, on stderr.
    f.put("tools.txt", "1 \u{1b}[2J 6\n");
    let o = f.run(&["p.nc"]);
    assert_eq!(o.status.code(), Some(2));
    assert!(!has_control(&said(&o.stderr)), "{:?}", said(&o.stderr));
}

#[cfg(unix)]
#[test]
fn a_file_name_is_printed_on_one_line_and_may_be_any_bytes() {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;
    let f = Folder::new("names");
    let run = |name: &OsStr| {
        // Some file systems take only UTF-8 names.
        std::fs::write(f.0.join(name), GOOD).ok()?;
        let mut c = f.command(&["--format", "brief"]);
        Some(c.arg(Path::new(name)).output().unwrap())
    };
    let o = run(OsStr::new("a\u{1b}[2J\nb.nc")).unwrap();
    let first = said(&o.stdout).lines().next().unwrap().to_string();
    assert!(first.starts_with("a\\x1b[2J\\x0ab.nc: 0 errors"), "{first}");
    // Two names that are not UTF-8 do not share their files.
    let bytes: [&[u8]; 2] = [b"x\xff.nc", b"x\xfe.nc"];
    let runs = bytes.map(|b| run(OsStr::from_bytes(b)));
    if runs.iter().all(Option::is_some) {
        let reports = f
            .outputs()
            .iter()
            .filter(|n| n.ends_with("report.json"))
            .count();
        assert_eq!(reports, 3, "{:?}", f.outputs());
    }
}

/// A brief list is short; that the run ended early is never what it leaves out.
#[test]
fn the_error_of_a_run_that_ended_early_is_always_printed() {
    let f = Folder::new("early");
    // Two calls of 999 calls of 600 blocks with an error: over 20 errors have a lower line.
    let blocks = "X\n".repeat(600);
    let text = format!("O1\nG21 G90\nM98 P20002\nM30\nO2\nM98 P9990003\nM99\nO3\n{blocks}M99\n");
    f.put("p.nc", &text);
    let o = f.run(&["p.nc", "--format", "brief"]);
    let out = said(&o.stdout);
    assert_eq!(o.status.code(), Some(1), "{out}");
    assert!(
        out.contains("Error too-many-findings: more than 1000000 findings"),
        "{out}"
    );
}
