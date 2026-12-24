//! The brief output of the command line: it says PASS only when the whole run passes (#43).

use std::path::PathBuf;
use std::process::Command;

/// A closed box from `min` to `max` as ASCII STL.
fn box_stl(min: [f64; 3], max: [f64; 3]) -> String {
    let c = |i: usize| {
        [
            if i & 1 == 0 { min[0] } else { max[0] },
            if i & 2 == 0 { min[1] } else { max[1] },
            if i & 4 == 0 { min[2] } else { max[2] },
        ]
    };
    let quads = [
        [0, 2, 3, 1],
        [4, 5, 7, 6],
        [0, 1, 5, 4],
        [2, 6, 7, 3],
        [0, 4, 6, 2],
        [1, 3, 7, 5],
    ];
    let mut s = String::from("solid box\n");
    for q in quads {
        for t in [[q[0], q[1], q[2]], [q[0], q[2], q[3]]] {
            s.push_str("facet normal 0 0 0\nouter loop\n");
            for v in t {
                let [x, y, z] = c(v);
                s.push_str(&format!("vertex {x} {y} {z}\n"));
            }
            s.push_str("endloop\nendfacet\n");
        }
    }
    s.push_str("endsolid box\n");
    s
}

/// Runs the command line on `program` against a 40 x 40 x 10 box that is also the stock.
fn brief(name: &str, program: &str) -> (String, Option<i32>) {
    brief_with(name, program, &[])
}

fn brief_with(name: &str, program: &str, extra: &[&str]) -> (String, Option<i32>) {
    let dir: PathBuf =
        std::env::temp_dir().join(format!("gcode-sim-brief-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let nc = dir.join("p.nc");
    let stl = dir.join("box.stl");
    std::fs::write(&nc, program).unwrap();
    std::fs::write(&stl, box_stl([0.0, 0.0, -10.0], [40.0, 40.0, 0.0])).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_gcode-sim"))
        .arg(&nc)
        .args([
            "--control",
            "linuxcnc",
            "--stock",
            "model",
            "--format",
            "brief",
        ])
        .arg("--model")
        .arg(&stl)
        .arg("--out")
        .arg(&dir)
        .args(extra)
        .output()
        .unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    (String::from_utf8(out.stdout).unwrap(), out.status.code())
}

#[test]
fn a_run_with_errors_does_not_print_pass() {
    // Nothing is cut, so the stock matches the model, but the out-of-range move is an error.
    let (text, code) = brief("error", "G21 G90\nG0 Z2000000\nM30\n");
    assert_eq!(code, Some(1), "{text}");
    assert!(!text.contains("PASS"), "{text}");
    let last = text.lines().find(|l| l.starts_with("verdict:")).unwrap();
    assert_eq!(last, "verdict: FAIL (1 error)", "{text}");
    let dev = text.lines().find(|l| l.starts_with("deviation")).unwrap();
    assert!(dev.ends_with(": within tolerance"), "{text}");
}

#[test]
fn a_clean_run_prints_pass() {
    let (text, code) = brief("clean", "G21 G90\nG0 Z5\nM30\n");
    assert_eq!(code, Some(0), "{text}");
    let last = text.lines().find(|l| l.starts_with("verdict:")).unwrap();
    assert_eq!(last, "verdict: PASS", "{text}");
}

/// #75: the brief output and the exit status agree on a rebuilt model that is not the whole cut.
#[test]
fn a_rebuilt_model_that_differs_does_not_print_pass() {
    // No model, so only the rebuild can fail. A ramp that stays in the part is a slope: it has no
    // flat floor, so it is not rebuilt. Milled flat afterwards, the same slot is.
    let ramp = "G21 G90 G17\nT1 M6\nS500 M3\nG0 X10 Y20 Z5\nG1 Z0 F100\nG1 X30 Z-2\n";
    let run = |name: &str, end: &str, rebuild: bool| {
        let dir: PathBuf =
            std::env::temp_dir().join(format!("gcode-sim-rebuild-{}-{name}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("p.nc"), format!("{ramp}{end}G0 Z5\nM30\n")).unwrap();
        std::fs::write(dir.join("t.tools"), "units mm\n1 flat 6\n").unwrap();
        let mut c = Command::new(env!("CARGO_BIN_EXE_gcode-sim"));
        c.arg(dir.join("p.nc"))
            .args(["--control", "linuxcnc", "--stock", "0,0,-10,40,40,0"])
            .args(["--format", "brief", "--tools"])
            .arg(dir.join("t.tools"))
            .arg("--out")
            .arg(&dir);
        if rebuild {
            c.arg("--rebuild");
        }
        let out = c.output().unwrap();
        let script = dir.join("p.solidcraft.json").exists();
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(script, rebuild);
        let text = String::from_utf8(out.stdout).unwrap();
        let last = text.lines().find(|l| l.starts_with("verdict:")).unwrap();
        (last.to_string(), out.status.code())
    };
    let pass = ("verdict: PASS".to_string(), Some(0));
    assert_eq!(run("off", "", false), pass);
    assert_eq!(run("flat", "G1 X10\n", true), pass);
    let fail = "verdict: FAIL (the rebuilt model differs)".to_string();
    assert_eq!(run("ramp", "", true), (fail, Some(1)));
}

#[test]
fn an_assumed_angle_is_printed_after_twenty_other_findings() {
    // The review of ea10f3a, finding 3: 20 cutter compensation errors come before the drill.
    let mut p = String::from("(T8 drill - DRILL D6)\nG21 G90 G17\nT8 M6\nS500 M3\nG0 X20 Y20 Z5\n");
    for i in 1..=20 {
        p.push_str(&format!("G41 D1 X{} Y20\nG40\n", 10 + i));
    }
    p.push_str("G0 X20 Y20 Z5\nG81 X20 Y20 Z-5 R1 F100\nG80\nM30\n");
    let (text, _) = brief_with("assumed", &p, &["--drill-angle", "118"]);
    let shown: Vec<&str> = text.lines().filter(|l| l.starts_with("  line")).collect();
    assert_eq!(shown.len(), 21, "{text}");
    let others = shown.iter().filter(|l| l.contains("cutter-comp")).count();
    assert_eq!(others, 20, "{text}");
    let assumed = shown.iter().find(|l| l.contains("Warning assumed-angle:"));
    assert!(assumed.is_some_and(|l| l.contains("T8")), "{text}");
}

/// #21: `--time` prints the table, with the machine times that were given or assumed.
#[test]
fn the_time_is_printed_when_it_is_asked_for() {
    let program = "G21 G90 G94\nG0 X0 Y0 Z5\nG1 X100 F600\nM30\n";
    let (text, _) = brief("no-time", program);
    assert!(!text.contains("estimated time"), "{text}");
    let (text, code) = brief_with("time", program, &["--time", "--tool-change", "7"]);
    assert_eq!(code, brief("same", program).1, "{text}");
    let first = text.lines().find(|l| l.starts_with("estimated time"));
    assert_eq!(
        first,
        Some(
            "estimated time: 10.0 s, with rapids at 10000 mm/min (assumed, --rapid) and 7 s for a tool change (given, --tool-change)"
        )
    );
    assert!(text.contains("line 3, no tool yet"), "{text}");
    let (text, code) = brief_with("bad-time", program, &["--rapid", "0"]);
    assert_eq!((text.as_str(), code), ("", Some(2)));
}
