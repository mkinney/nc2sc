//! The cases of `solidcraft-cli plugin test` (package-tests/*.json), run natively through the same
//! code, so that a wrong expectation is found without SolidCraft. The volumes in the cases of our own
//! programs are worked out by hand (package-tests/README.md), not taken from a run.
//! Provenance: our own code; the form of a case is SolidCraft's (docs/book/src/dev/plugins.md, v0.67.0).

use std::path::{Path, PathBuf};

use nc2sc_convert::{Host, Refusal};
use nc2sc_plugin::open::{Files, READ_BYTES, open};
use serde_json::Value;

/// A file and a design in memory, with SolidCraft's limits on a call.
#[derive(Default)]
struct Memory {
    program: Vec<u8>,
    design: Vec<u8>,
    reads: usize,
}

impl Host for Memory {
    fn write(&mut self, bytes: &[u8]) -> Result<(), Refusal> {
        assert!(bytes.len() <= 1 << 20);
        self.design.extend_from_slice(bytes);
        Ok(())
    }
}

impl Files for Memory {
    fn read(&mut self, offset: u64, len: u32) -> Result<Vec<u8>, Refusal> {
        assert!(len <= READ_BYTES);
        self.reads += 1;
        let from = (offset as usize).min(self.program.len());
        let to = (from + len as usize).min(self.program.len());
        Ok(self.program[from..to].to_vec())
    }
}

fn here() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).into()
}

/// The program of a case: ours, or one of those that package.sh copies beside the cases.
fn program(name: &str) -> Vec<u8> {
    if name == "too-large.nc" {
        return vec![b' '; (16 << 20) + 1];
    }
    let mut dirs = vec![here().join("package-tests")];
    dirs.push(here().join("../examples/job-library/programs"));
    for group in ["../examples", "../tests/fixtures/testpart"] {
        let entries = std::fs::read_dir(here().join(group)).unwrap();
        dirs.extend(entries.map(|e| e.unwrap().path()).filter(|p| p.is_dir()));
    }
    let found = dirs.iter().map(|d| d.join(name)).find(|p| p.is_file());
    std::fs::read(found.unwrap_or_else(|| panic!("no {name}"))).unwrap()
}

/// The volume that the design's mesh encloses (mm3), and its number of features.
fn volume(design: &[u8]) -> (f64, usize) {
    let v: Value = serde_json::from_slice(design).unwrap();
    let features = v["features"].as_array().unwrap();
    let mesh = &features[0]["meshes"][0];
    let p: Vec<f64> = (mesh["positions"].as_array().unwrap().iter())
        .map(|x| x.as_f64().unwrap())
        .collect();
    let t: Vec<usize> = (mesh["triangles"].as_array().unwrap().iter())
        .map(|x| x.as_u64().unwrap() as usize)
        .collect();
    let corner = |i: usize| [p[3 * i], p[3 * i + 1], p[3 * i + 2]];
    let total: f64 = t
        .chunks(3)
        .map(|t| {
            let [a, b, c] = [corner(t[0]), corner(t[1]), corner(t[2])];
            a[0] * (b[1] * c[2] - b[2] * c[1])
                + a[1] * (b[2] * c[0] - b[0] * c[2])
                + a[2] * (b[0] * c[1] - b[1] * c[0])
        })
        .sum();
    (total / 6.0, features.len())
}

/// What `want` lists and `have` does not hold, as SolidCraft compares them.
fn differs(at: &str, want: &Value, have: &Value, tolerance: f64, out: &mut Vec<String>) {
    match (want, have) {
        (Value::Object(w), _) => {
            for (k, v) in w {
                differs(&format!("{at}.{k}"), v, &have[k], tolerance, out);
            }
        }
        (Value::Array(w), Value::Array(h)) if w.len() == h.len() => {
            for (i, (w, h)) in w.iter().zip(h).enumerate() {
                differs(&format!("{at}[{i}]"), w, h, tolerance, out);
            }
        }
        (Value::Number(w), Value::Number(h)) => {
            let (w, h) = (w.as_f64().unwrap(), h.as_f64().unwrap());
            if (w - h).abs() > tolerance * w.abs().max(1.0) {
                out.push(format!("{at}: want {w}, have {h}"));
            }
        }
        _ if want == have => {}
        _ => out.push(format!("{at}: want {want}, have {have}")),
    }
}

fn problems(name: &str, case: &Value) -> Vec<String> {
    let mut out = Vec::new();
    let expect = &case["expect"];
    let mut m = Memory {
        program: program(case["file"].as_str().unwrap()),
        ..Memory::default()
    };
    let size = m.program.len() as u64;
    let options = case["params"].to_string();
    let options = if options == "null" { "{}" } else { &options };
    let done = open(&mut m, case["file"].as_str().unwrap(), size, options);
    match (done, expect["error"].as_str()) {
        (Err(e), Some(kind)) => {
            let have = match &e {
                Refusal::Invalid { .. } => "invalid_input",
                Refusal::Unsupported(_) => "unsupported",
                _ => "other",
            };
            let message = expect["message"].as_str().unwrap();
            if have != kind || !e.to_string().contains(message) {
                out.push(format!("{name}: {have}: {e}"));
            }
            assert!(m.design.is_empty(), "{name}: a refusal hands nothing over");
        }
        (Ok(report), None) => {
            let report: Value = serde_json::from_str(&report).unwrap();
            let tolerance = expect["tolerance"].as_f64().unwrap_or(1e-6);
            let (mm3, features) = volume(&m.design);
            // Seen with --nocapture, and when the test fails.
            println!(
                "{name}: {mm3:.3} mm3, {features} features, {}",
                report["summary"]
            );
            for i in report["items"].as_array().unwrap() {
                println!("    {} {}: {}", i["code"], i["subject"], i["message"]);
            }
            let reply = serde_json::json!({"bodies": 1, "features": features, "errors": 0,
                "loss_report": report});
            let model = serde_json::json!({"body_count": 1, "total": {"volume_mm3": mm3}});
            differs(name, &expect["reply"], &reply, tolerance, &mut out);
            differs(name, &expect["model"], &model, tolerance, &mut out);
        }
        (Ok(_), Some(kind)) => out.push(format!("{name}: opened, want {kind}")),
        (Err(e), None) => out.push(format!("{name}: {e}")),
    }
    out
}

#[test]
fn every_case_holds() {
    let mut cases = 0;
    let mut wrong = Vec::new();
    for entry in std::fs::read_dir(here().join("package-tests")).unwrap() {
        let path = entry.unwrap().path();
        // Part 4 is 16,700 lines: its case is run by SolidCraft, and natively in a release build.
        let slow = path.file_stem().is_some_and(|n| n == "example-part4");
        if path.extension().is_none_or(|e| e != "json") || (slow && cfg!(debug_assertions)) {
            continue;
        }
        let case: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        wrong.extend(problems(path.file_name().unwrap().to_str().unwrap(), &case));
        cases += 1;
    }
    assert!(cases >= 20, "{cases} cases");
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

fn report(program: &[u8], options: &str) -> (Value, Memory) {
    let mut m = Memory {
        program: program.to_vec(),
        ..Memory::default()
    };
    let text = open(&mut m, "a.nc", program.len() as u64, options).unwrap();
    (serde_json::from_str(&text).unwrap(), m)
}

const OPTIONS: &str = r#"{"control":"linuxcnc","stock":"40,40,10","tools":"T1 flat 50"}"#;

/// What nc2sc finds is in the report, with its line; and a clean run does not say that it is safe.
#[test]
fn a_fault_is_named_and_a_clean_run_is_no_promise() {
    let options = r#"{"control":"fanuc","stock":"40,40,10","tools":"T1 flat 10"}"#;
    let (faulty, _) = report(&program("rapid-crash.nc"), options);
    let items = faulty["items"].as_array().unwrap();
    assert_eq!(items[0]["severity"], "degraded", "{items:?}");
    assert!((items.iter()).any(|i| i["code"] == "rapid-into-stock" && i["subject"] == "line 10"));
    let (clean, _) = report(&program("face.ngc"), OPTIONS);
    assert_eq!(clean["details"]["errors"], 0);
    let last = clean["items"].as_array().unwrap().last().unwrap().clone();
    assert_eq!(last["code"], "not-a-safety-check");
    assert!(
        !clean["details"]["not_simulated"]
            .as_array()
            .unwrap()
            .is_empty()
    );
}

#[test]
fn a_long_program_is_read_in_pieces_and_a_short_read_is_refused() {
    let mut long = program("face.ngc");
    let text = String::from_utf8(long.clone()).unwrap();
    let filler = "(A COMMENT THAT FILLS THE FILE)\n".repeat(80_000);
    long = text.replacen("G54\n", &format!("G54\n{filler}"), 1).into();
    let (with, m) = report(&long, OPTIONS);
    // Three pieces of at most 1 MiB, and the empty one at the end.
    assert_eq!(m.reads, 4);
    let (without, short) = report(text.as_bytes(), OPTIONS);
    assert_eq!(with["details"]["run"], without["details"]["run"]);
    assert_eq!(volume(&m.design), volume(&short.design));

    let mut cut = Memory {
        program: long[..1000].to_vec(),
        ..Memory::default()
    };
    let refused = open(&mut cut, "a.nc", long.len() as u64, OPTIONS).unwrap_err();
    assert!(
        refused.to_string().contains("ended before its full size"),
        "{refused}"
    );
}

#[test]
fn a_file_over_the_limit_is_refused_before_it_is_read() {
    let mut m = Memory::default();
    let refused = open(&mut m, "a.nc", (16 << 20) + 1, OPTIONS).unwrap_err();
    assert_eq!(refused.to_string(), "the program is larger than 16 MiB");
    assert_eq!(m.reads, 0);
}

#[test]
fn comments_in_another_encoding_do_not_stop_the_import() {
    let mut old = program("face.ngc");
    old.splice(1..1, [0xc4, 0xd6, b' ']);
    let (r, _) = report(&old, OPTIONS);
    assert_eq!(r["details"]["errors"], 0);
}
