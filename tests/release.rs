//! The numbered version (#142): the program says it, every crate has the same one, and CHANGELOG.md
//! has a part for it, which becomes the text of the release.

use std::process::Command;

const VERSION: &str = env!("CARGO_PKG_VERSION");

fn text(path: &str) -> String {
    std::fs::read_to_string(format!("{}/{path}", env!("CARGO_MANIFEST_DIR"))).unwrap()
}

fn gcode_sim(args: &[&str]) -> (Option<i32>, String) {
    let run = Command::new(env!("CARGO_BIN_EXE_gcode-sim"))
        .args(args)
        .output()
        .unwrap();
    (run.status.code(), String::from_utf8(run.stdout).unwrap())
}

#[test]
fn the_program_says_its_version_only_when_that_is_all_it_is_asked() {
    let said = format!("gcode-sim {VERSION}\n");
    assert_eq!(gcode_sim(&["--version"]), (Some(0), said));
    // Beside a program it is no option: the run must not end with status 0 and nothing checked.
    assert_eq!(
        gcode_sim(&["part.nc", "--version"]),
        (Some(2), String::new())
    );
}

#[test]
fn every_crate_has_the_same_version() {
    for manifest in ["convert", "plugin", "sheet", "web"] {
        let line = format!("\nversion = \"{VERSION}\"\n");
        let path = format!("{manifest}/Cargo.toml");
        assert!(text(&path).contains(&line), "{path} is not {VERSION}");
    }
}

#[test]
fn the_changelog_has_a_part_for_this_version() {
    let changes = text("CHANGELOG.md");
    let head = format!("\n## {VERSION}\n");
    let (_, part) = changes
        .split_once(&head)
        .expect("a heading for this version");
    let part = part.split("\n## ").next().unwrap();
    for words in [
        "Controls",
        "What is checked",
        "What is not checked",
        "A pass is not a safety certificate",
    ] {
        assert!(part.contains(words), "{words}");
    }
}
