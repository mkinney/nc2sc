//! The options of a bar in an A axis on the command line (#13). The program is written by hand here.

use std::path::PathBuf;
use std::process::{Command, Output};

const FLAT: &str = "G21 G90 G17 G54\nT1 M6\nS5000 M3\nG0 Z30.\nG0 A90.\nG0 X-10. Y-20.\nG0 Z8.\n\
                    G1 Y20. F300.\nG0 Z30.\nM30\n";

struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Folder {
        let dir = std::env::temp_dir().join(format!("gcode-sim-bar-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let tools = "1 flat 6 flute=20 stickout=40 holder=30x40\n";
        std::fs::write(dir.join("tools.txt"), tools).unwrap();
        std::fs::write(dir.join("flat.nc"), FLAT).unwrap();
        Folder(dir)
    }

    fn run(&self, args: &str) -> Output {
        let mut c = Command::new(env!("CARGO_BIN_EXE_gcode-sim"));
        c.current_dir(&self.0)
            .args(["flat.nc", "--tools", "tools.txt", "--out", "out"]);
        c.args(args.split_whitespace()).output().unwrap()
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
fn a_bar_is_simulated_and_the_way_a_turns_comes_first() {
    let f = Folder::new("good");
    let all = "--control linuxcnc --bar round,28 --bar-x 0,-60 --a90-top back --a-line 1,-2 \
               --chuck 60,-60 --tailstock 10,0 --spindle-nose 50 --through 1 --res 0.2";
    let o = f.run(&format!("{all} --format brief"));
    let text = said(&o.stdout);
    assert_eq!(o.status.code(), Some(0), "{text}{}", said(&o.stderr));
    let first = text.lines().nth(1).unwrap();
    let want = "at A90 the side that was at the back (Y+) is on top (from --a90-top)";
    assert!(first.contains(want), "{text}");
    for file in ["flat.part.stl", "flat.part.3mf", "flat.report.json"] {
        assert!(f.0.join("out").join(file).exists(), "{file}");
    }
    let json: serde_json::Value = serde_json::from_slice(&f.run(all).stdout).unwrap();
    let bar = &json["bar"];
    assert_eq!(bar["bar"]["shape"], "round");
    assert_eq!(bar["ends_x_mm"], serde_json::json!([-60.0, 0.0]));
    assert_eq!(bar["a_line_yz_mm"], serde_json::json!([1.0, -2.0]));
    assert_eq!(bar["a90_top"], "back");
    assert_eq!(bar["through_mm"], 1.0);
}

#[test]
fn a_program_before_is_read_named_and_not_replaced() {
    let f = Folder::new("before");
    // The first program goes down at rapid in the bar.
    let bad = FLAT.replace("G0 X-10. Y-20.", "G0 X-10. Y0.");
    std::fs::write(f.0.join("first.nc"), &bad).unwrap();
    let all = "--control linuxcnc --bar round,28 --bar-x 0,-60 --a90-top back --before first.nc";
    let o = f.run(&format!("{all} --format brief"));
    let text = said(&o.stdout);
    assert_eq!(o.status.code(), Some(1), "{text}{}", said(&o.stderr));
    assert!(text.contains("(in first.nc)"), "{text}");
    assert_eq!(std::fs::read_to_string(f.0.join("first.nc")).unwrap(), bad);
    // One that is not there is refused.
    let o = f.run(&all.replace("first.nc", "none.nc"));
    assert_eq!(o.status.code(), Some(2));
    assert!(said(&o.stderr).contains("none.nc"));
}

#[test]
fn options_that_do_not_fit_are_refused() {
    let f = Folder::new("bad");
    for (args, want) in [
        ("--bar round,28 --bar-x 0,-60", "--a90-top"),
        ("--bar round,28 --a90-top back", "--bar-x"),
        ("--bar hex,28 --bar-x 0,-60 --a90-top back", "round,28"),
        (
            "--bar round,28 --bar-x 0 --a90-top back",
            "--bar-x: give two",
        ),
        ("--bar round,28 --bar-x 0,-60 --a90-top top", "front"),
        ("--chuck 60,-60 --stock 20,20,20", "--chuck is for a bar"),
        (
            "--bar round,28 --bar-x 0,-60 --a90-top back --stock 9,9,9",
            "--stock cannot",
        ),
        (
            "--bar round,28 --bar-x 0,-60 --a90-top back --rebuild",
            "--rebuild cannot",
        ),
        (
            "--bar round,28 --bar-x 0,-60 --a90-top back --probe 0,0",
            "--probe cannot",
        ),
        (
            "--bar round,28 --bar-x 0,-60 --a90-top back --chuck 60,-30",
            "front face",
        ),
        ("--before first.nc --stock 20,20,20", "--before"),
        ("--cut-off -20 --stock 20,20,20", "--cut-off"),
        (
            "--bar round,28 --bar-x 0,-60 --a90-top back --cut-off -20",
            "--model",
        ),
        (
            "--bar round,28 --bar-x 0,-60 --a90-top back --before flat.nc",
            "flat.nc",
        ),
    ] {
        let o = f.run(&format!("--control linuxcnc {args}"));
        let text = said(&o.stderr);
        let first = text.lines().next().unwrap_or_default();
        assert_eq!(o.status.code(), Some(2), "{args}");
        assert!(first.contains(want), "{args}: {first}");
    }
}
