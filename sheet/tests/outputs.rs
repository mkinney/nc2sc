//! The files that sheet-sim writes (#175), and that a text of the program is printed as text.
//! Provenance: our own programs.

use std::path::PathBuf;
use std::process::{Command, Output};

const SQUARE: &str = "G21 G90\nG0 X0 Y0\nM3 S500\nG1 X20 F1000\nG1 Y20\nG1 X0\nG1 Y0\nM5\nM30\n";

struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Folder {
        let dir = std::env::temp_dir().join(format!("sheet-sim-out-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Folder(dir)
    }

    fn put(&self, name: &str, text: &str) {
        std::fs::write(self.0.join(name), text).unwrap();
    }

    fn run(&self, args: &[&str]) -> Output {
        let mut c = Command::new(env!("CARGO_BIN_EXE_sheet-sim"));
        c.current_dir(&self.0).args(args);
        c.args(["--control", "grbl-laser", "--thickness", "1"]);
        c.args(["--kerf", "0.2", "--offset-path", "--format", "brief"]);
        c.output().unwrap()
    }

    fn names(&self) -> Vec<String> {
        let all = std::fs::read_dir(&self.0).unwrap();
        let mut all: Vec<String> = all
            .map(|e| e.unwrap().file_name().into_string().unwrap())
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

#[test]
fn an_output_is_not_written_over_the_program() {
    let f = Folder::new("input");
    f.put("x.svg", SQUARE);
    let o = f.run(&["x.svg"]);
    assert_eq!(o.status.code(), Some(2));
    let error = String::from_utf8(o.stderr).unwrap();
    assert!(error.contains("x.svg is an input"), "{error}");
    assert_eq!(f.names(), ["x.svg"]);
    assert_eq!(std::fs::read_to_string(f.0.join("x.svg")).unwrap(), SQUARE);
    // Another folder is right.
    assert_eq!(f.run(&["x.svg", "--out", "out"]).status.code(), Some(0));
}

#[test]
fn the_script_has_a_name_of_its_own_and_a_failed_run_leaves_no_file() {
    let f = Folder::new("names");
    f.put("p.nc", SQUARE);
    // What `gcode-sim --rebuild` writes for a program of this name.
    f.put("p.solidcraft.json", "of gcode-sim");
    assert_eq!(f.run(&["p.nc"]).status.code(), Some(0));
    let kept = ["p.nc", "p.solidcraft.json"];
    let made = ["p.sheet.json", "p.sheet.solidcraft.json", "p.svg"];
    let mut all = [&kept[..], &made[..]].concat();
    all.sort_unstable();
    assert_eq!(f.names(), all);
    let script = std::fs::read_to_string(f.0.join("p.solidcraft.json")).unwrap();
    assert_eq!(script, "of gcode-sim");
    f.put("p.nc", &SQUARE.replace("G1 Y20", "G1\rY20"));
    assert_eq!(f.run(&["p.nc"]).status.code(), Some(2));
    assert_eq!(f.names(), kept);
}

#[test]
fn control_characters_of_a_program_are_printed_as_text() {
    let f = Folder::new("shown");
    f.put("p.nc", &SQUARE.replace("M5", "Q\u{1b}[2Jx\nM5"));
    let o = f.run(&["p.nc"]);
    assert_eq!(o.status.code(), Some(1));
    let out = String::from_utf8(o.stdout).unwrap();
    assert!(
        !out.contains(|c: char| c.is_control() && c != '\n'),
        "{out:?}"
    );
    assert!(out.contains("\\x1b[2J"), "{out}");
}

/// Each refused block counts, also past the ones that are kept.
#[test]
fn many_refused_blocks_are_said() {
    let f = Folder::new("many");
    f.put(
        "p.nc",
        &SQUARE.replace("M5", &("G81 X1\n".repeat(3000) + "M5")),
    );
    let o = f.run(&["p.nc"]);
    assert_eq!(o.status.code(), Some(1));
    let out = String::from_utf8(o.stdout).unwrap();
    assert!(out.contains("Grbl refuses 1001 more blocks"), "{out}");
}

#[test]
fn a_place_that_may_stay_is_two_numbers() {
    let f = Folder::new("stay");
    f.put("p.nc", SQUARE);
    for (place, said) in [
        ("5", "--may-stay takes one place"),
        ("5,6,7", "--may-stay takes one place"),
        ("5,x", "bad number"),
    ] {
        let o = f.run(&["p.nc", "--may-stay", place]);
        assert_eq!(o.status.code(), Some(2), "{place}");
        let error = String::from_utf8(o.stderr).unwrap();
        assert!(error.contains(said), "{error}");
    }
    let o = f.run(&["p.nc", "--may-stay", "-5,6", "--may-stay", "5,6.5"]);
    assert_eq!(o.status.code(), Some(0));
    let out = String::from_utf8(o.stdout).unwrap();
    for place in ["--may-stay -5.000,6.000:", "--may-stay 5.000,6.500:"] {
        assert!(out.contains(place), "{out}");
    }
}
