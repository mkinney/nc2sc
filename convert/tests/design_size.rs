//! The design stays small enough for SolidCraft to update it to its own format (#151): at most half of
//! the memory that it allows for this, also for a program at the converter's limit of moves.
//! Provenance: our own code and programs.

mod common;

use common::{design, memory, mib, pecks, surface};
use serde_json::{Value, json};

/// SolidCraft refuses a design of an older format that takes more (`MAX_VALUE_MEMORY_BYTES`, v0.71.0).
const SOLIDCRAFT: usize = 256 << 20;

/// The memory of the design, which the report also tells, without the 8 MiB for all but the part and
/// the path.
fn told(name: &str, v: &Value, bytes: usize, report: &Value) -> usize {
    let all = memory(v);
    let mesh = memory(&v["features"][0]);
    println!(
        "{name}: {:.1} MB of text, {:.1} MiB to update, {:.1} MiB of it the part",
        bytes as f64 / 1e6,
        mib(all),
        mib(mesh)
    );
    if let Some(kib) = process_peak() {
        println!("{name}: {} MiB at most in this process", kib / 1024);
    }
    let said = report["details"]["design"]["update_mib"].as_f64().unwrap();
    assert!(said <= mib(all) + 0.1 && mib(all) <= said + 8.0, "{said}");
    all
}

/// The most memory that this process has had, in KiB, with the tests beside this one. Linux tells it.
fn process_peak() -> Option<u64> {
    let status = std::fs::read_to_string("/proc/self/status").ok()?;
    let line = status.lines().find_map(|l| l.strip_prefix("VmHWM:"))?;
    line.split_whitespace().next()?.parse().ok()
}

/// The items of a rule, as text.
fn items(report: &Value, code: &str) -> Vec<String> {
    let all = report["items"].as_array().unwrap().iter();
    let of_code = all.filter(|i| i["code"] == code);
    (of_code.map(|i| i["message"].as_str().unwrap().to_string())).collect()
}

#[test]
#[ignore = "240,000 moves: for a release build (cargo test --release -- --ignored)"]
fn a_long_surface_takes_at_most_half_of_the_memory() {
    let options = json!({"control": "linuxcnc", "stock": "100,100,20", "tools": "T1 ball 3"});
    let (done, v, bytes) = design(&surface(400), options);
    assert!(told("surface", &v, bytes, &done.report) <= SOLIDCRAFT / 2);
    println!("{}", done.report["details"]["design"]);
    is_as_large_as_the_stock(&v);
    // Cut and checked on the grid asked for, with every move; only what is shown is less.
    assert_eq!(done.report["details"]["cell_mm"], 0.1);
    assert_eq!(done.report["details"]["run"]["moves"], 240_003);
    // Without the points on a line all of it fits.
    let design = &done.report["details"]["design"];
    assert!(
        design["path_points_shown"].as_u64().unwrap() < 80_000,
        "{design}"
    );
    assert!(items(&done.report, "path-thinned").is_empty());
    let part = items(&done.report, "part-coarsened");
    assert!(
        part[0].contains("cut and checked on a 0.1 mm grid"),
        "{part:?}"
    );
}

#[test]
#[ignore = "1,000,000 moves: for a release build (cargo test --release -- --ignored)"]
fn the_most_moves_in_the_most_pieces_take_at_most_half_of_the_memory() {
    let options =
        json!({"control": "linuxcnc", "stock": "100,100,20", "tools": "T1 drill 0.3 angle=118"});
    let (done, v, bytes) = design(&pecks(250_000), options);
    println!("{}", done.report["summary"]);
    assert_eq!(done.report["details"]["run"]["moves"], 1_000_000);
    assert!(told("pecks", &v, bytes, &done.report) <= SOLIDCRAFT / 2);
    println!("{}", done.report["details"]["design"]);
    let path = items(&done.report, "path-thinned");
    assert!(
        path[0].contains("one run of cuts or rapids in "),
        "{path:?}"
    );
}

/// The part shown for a stock of 100 mm by 100 mm around the origin is no larger than it.
fn is_as_large_as_the_stock(v: &Value) {
    let all = v["features"][0]["meshes"][0]["positions"]
        .as_array()
        .unwrap();
    for (k, x) in all.iter().enumerate().filter(|(k, _)| k % 3 < 2) {
        let x = x.as_f64().unwrap();
        assert!(x.abs() <= 50.002, "number {k}: {x}");
    }
}

/// The volume of the design's part (mm3).
fn volume(v: &Value) -> f64 {
    let m = &v["features"][0]["meshes"][0];
    let numbers = |key: &str| -> Vec<f64> {
        let all = m[key].as_array().unwrap().iter();
        all.map(|x| x.as_f64().unwrap()).collect()
    };
    let (p, t) = (numbers("positions"), numbers("triangles"));
    let at = |i: f64| [0, 1, 2].map(|k| p[3 * i as usize + k]);
    let of = |t: &[f64]| {
        let [a, b, c] = [at(t[0]), at(t[1]), at(t[2])];
        a[0] * (b[1] * c[2] - b[2] * c[1])
            + a[1] * (b[2] * c[0] - b[0] * c[2])
            + a[2] * (b[0] * c[1] - b[1] * c[0])
    };
    t.chunks(3).map(of).sum::<f64>() / 6.0
}

/// A part shown on a coarser grid is still the part that was cut: its volume is the stock's without
/// what the moves removed. An ordinary program is shown as it was cut, with nothing said.
#[test]
fn a_coarser_part_has_the_volume_that_was_cut() {
    let options = json!({"control": "linuxcnc", "stock": "100,100,20", "tools": "T1 ball 3"});
    let (done, v, _) = design(&surface(12), options);
    let details = &done.report["details"];
    let left = 200_000.0 - details["run"]["removed_mm3"].as_f64().unwrap();
    let shown = volume(&v);
    println!("{left} {shown} {}", details["design"]);
    assert!((shown - left).abs() < 1e-3 * left, "{shown} {left}");
    is_as_large_as_the_stock(&v);

    let slot = "G21 G90\nT1 M6\nS900 M3\nG0 X0. Y0. Z5.\nG1 Z-1. F100.\nX5.\nX10.\nG0 Z5.\nM30\n";
    let options = json!({"control": "haas", "tools": "1 flat 4", "stock": "40,40,10"});
    let (done, _, _) = design(slot, options);
    let shown = &done.report["details"]["design"];
    assert_eq!(
        (
            &shown["part_cell_mm"],
            &shown["path_point_step"],
            &shown["path_piece_step"]
        ),
        (&json!(0.1), &json!(1), &json!(1))
    );
    // X5 lies on the line from X0 to X10.
    let points = [&shown["path_points"], &shown["path_points_shown"]].map(|n| n.as_u64().unwrap());
    assert_eq!(points[0] - points[1], 1, "{shown}");
    for code in ["path-thinned", "part-coarsened", "cell-coarsened"] {
        assert!(items(&done.report, code).is_empty(), "{code}");
    }
}
