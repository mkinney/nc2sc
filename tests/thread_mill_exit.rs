//! The way of a thread mill out of its hole (#16): after a full turn, a move that goes away from
//! the thread's axis again heads for another wall, so the cut ends there.
//! Provenance: our own synthetic programs.

mod common;

use common::config;
use gcode_sim::issue::Severity;
use gcode_sim::{Config, Outcome, tools};

/// A hole of `hole` mm to Z-8, cleared by a flat of 0.6 of its size on one circle, then `lines`
/// with a thread mill of `mill` mm and `pitch`.
fn run(hole: f64, mill: f64, pitch: f64, lines: &str) -> Outcome {
    let d = hole * 0.6;
    let c = Config {
        tools: tools::parse_table(&format!("1 flat {d}\n6 threadmill {mill} pitch={pitch}\n"))
            .unwrap(),
        ..config("linuxcnc")
    };
    let r = (hole - d) / 2.0;
    let text = format!(
        "G21 G90 G17\nT1 M6\nS5000 M3\nG0 X0 Y0 Z5\nG1 Z-8 F200\nG1 X{r}\nG3 I-{r}\nG1 X0\nG0 Z5\nT6 M6\nS3000 M3\nG0 X0 Y0 Z5\n{lines}\nG0 Z5\nM30\n"
    );
    gcode_sim::run(&text, "mill.nc", None, &c).unwrap()
}

fn errors(o: &Outcome) -> Vec<&'static str> {
    (o.report.issues.iter())
        .filter(|i| i.severity == Severity::Error)
        .map(|i| i.rule)
        .collect()
}

/// M10x1.5 with 8 mm in 8.5 mm, M12x1.75 with 10 mm in 10.2 mm, M8x1.25 with 6.7 mm in 6.8 mm.
const FITS: [(f64, f64, f64); 3] = [(8.5, 8.0, 1.5), (10.2, 10.0, 1.75), (6.8, 6.7, 1.25)];

/// One full turn up from Z-6 at the radius that cuts out to the major diameter.
fn turn(hole: f64, mill: f64, pitch: f64) -> (f64, String) {
    let r = (hole + pitch - mill) / 2.0;
    (
        r,
        format!("G1 Z-6 F300\nG1 X{r:.4}\nG3 Z{:.4} I-{r:.4}\n", pitch - 6.0),
    )
}

#[test]
fn a_way_out_across_the_hole_into_the_far_wall_is_an_error() {
    // Straight, beside the axis, into the far wall: the mill never stands free.
    let o = run(
        8.5,
        8.0,
        1.5,
        "G1 Z-6 F300\nG1 X1\nG3 Z-4.5 I-1\nG1 X-0.8 Y0.6\nG1 X0 Y0",
    );
    assert_eq!(errors(&o), ["thread-pitch"], "{:?}", o.report.issues);
    // A lead-out arc across that hole, as near to the axis.
    let o = run(
        8.5,
        8.0,
        1.5,
        "G1 Z-6 F300\nG1 X1\nG3 Z-4.5 I-1\nG3 X-0.8 Y0.6 R2\nG1 X0 Y0",
    );
    assert_eq!(errors(&o), ["thread-pitch"], "{:?}", o.report.issues);
    // Straight through the axis, where the free place lies between the ends of two pieces.
    let (r, t) = turn(10.2, 10.0, 1.75);
    let o = run(10.2, 10.0, 1.75, &format!("{t}G1 X-{r:.4}\nG1 X0"));
    assert_eq!(errors(&o), ["thread-pitch"], "{:?}", o.report.issues);
}

#[test]
fn a_way_out_that_only_comes_nearer_to_the_axis_passes() {
    for (hole, mill, pitch) in FITS {
        let (r, t) = turn(hole, mill, pitch);
        let h = r / 2.0;
        for out in [
            "G1 X0".to_string(),
            // A half circle and a quarter circle into the hole.
            format!("G3 X0 Y0 I-{h:.4}"),
            format!("G3 X{h:.4} Y{h:.4} I-{h:.4}\nG1 X0 Y0"),
        ] {
            let o = run(hole, mill, pitch, &format!("{t}{out}"));
            assert!(o.report.pass, "{hole} {mill}: {out}: {:?}", o.report.issues);
        }
    }
}

#[test]
fn a_feed_out_to_a_second_turn_at_full_radius_passes() {
    // A turn at a smaller radius, a feed out, and a second turn at the full radius.
    for (hole, mill, pitch) in FITS {
        let (r, _) = turn(hole, mill, pitch);
        let s = r / 2.0;
        let lines = format!(
            "G1 Z-6 F300\nG1 X{s:.4}\nG3 Z{:.4} I-{s:.4}\nG1 X{r:.4}\nG3 Z{:.4} I-{r:.4}\nG1 X0",
            pitch - 6.0,
            2.0 * pitch - 6.0
        );
        let o = run(hole, mill, pitch, &lines);
        assert!(o.report.pass, "{hole} {mill}: {:?}", o.report.issues);
    }
}
