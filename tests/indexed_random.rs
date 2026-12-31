//! An indexed A axis (#13): random cuts at random angles, against the plain answer: a place of the bar
//! is gone when the tool passed over it, at any angle. Also the measurement of
//! docs/decisions/13-indexed-axis.md, which runs only when it is asked for:
//! `cargo test --release --test indexed_random -- --ignored --nocapture`.

mod common;

use std::fmt::Write as _;
use std::time::Instant;

use common::bar::{START, go, metal, part, setup};
use gcode_sim::rotary::{Bar, run_indexed};

/// A small generator of numbers from 0 to 1 (xorshift), so that each run is the same.
struct Dice(u64);

impl Dice {
    fn next(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }

    fn within(&mut self, lo: f64, hi: f64) -> f64 {
        ((lo + (hi - lo) * self.next()) * 100.0).round() / 100.0
    }
}

struct Pass {
    deg: f64,
    from: [f64; 2],
    to: [f64; 2],
    z: f64,
}

impl Pass {
    /// The place is gone for a tool that is `more` mm larger and lower (or smaller and higher).
    fn takes(&self, [x, y, z]: [f64; 3], more: f64) -> bool {
        // The front (Y-) comes on top at A90.
        let (s, c) = self.deg.to_radians().sin_cos();
        let (u, w) = (y * c + z * s, z * c - y * s);
        let way = [self.to[0] - self.from[0], self.to[1] - self.from[1]];
        let at = [x - self.from[0], u - self.from[1]];
        let long = way[0] * way[0] + way[1] * way[1];
        let t = ((at[0] * way[0] + at[1] * way[1]) / long).clamp(0.0, 1.0);
        let off = (at[0] - t * way[0]).hypot(at[1] - t * way[1]);
        w > self.z - more && off < 3.0 + more
    }
}

#[test]
fn random_cuts_leave_what_a_plain_test_of_each_place_leaves() {
    for (seed, bar) in [
        (11, Bar::Round(28.0)),
        (12, Bar::Square(20.0)),
        (13, Bar::Square(20.0)),
    ] {
        let mut dice = Dice(0x9E37_79B9_7F4A_7C15_u64.wrapping_mul(seed));
        let angles: Vec<f64> = (0..6).map(|_| dice.within(0.0, 359.0)).collect();
        let mut passes = Vec::new();
        let mut p = String::from(START);
        for k in 0..18 {
            let pass = Pass {
                // Each angle comes again after the others.
                deg: angles[k % 6],
                from: [dice.within(-40.0, 0.0), dice.within(-14.0, 14.0)],
                to: [dice.within(-40.0, 0.0), dice.within(-14.0, 14.0)],
                z: dice.within(-4.0, 9.0),
            };
            let ([x0, y0], [x1, y1]) = (pass.from, pass.to);
            write!(p, "G0 A{:?}\nG0 X{x0:?} Y{y0:?}\nG0 Z16.\n", pass.deg).unwrap();
            write!(p, "G1 Z{:?} F200.\nG1 X{x1:?} Y{y1:?}\nG0 Z30.\n", pass.z).unwrap();
            passes.push(pass);
        }
        let o = go("haas", &(p + "M30\n"), &setup(bar), None);
        let (mut places, mut want) = (Vec::new(), Vec::new());
        while places.len() < 20_000 {
            let at = [
                dice.within(-49.0, -0.5),
                dice.within(-13.0, 13.0),
                dice.within(-13.0, 13.0),
            ];
            let out = match bar {
                Bar::Round(d) => at[1].hypot(at[2]) - d / 2.0,
                Bar::Square(s) => at[1].abs().max(at[2].abs()) - s / 2.0,
            };
            // Half a cell at a wall, and the step of the mesh at a corner: not nearer than 0.3 mm.
            let gone = |more: f64| passes.iter().any(|p| p.takes(at, more));
            if out > -0.3 || gone(0.3) != gone(-0.3) {
                continue;
            }
            places.push(at);
            want.push(!gone(0.0));
        }
        let got = metal(&part(&o), &places);
        let wrong = (0..places.len()).filter(|k| got[*k] != want[*k]);
        let wrong: Vec<_> = wrong.map(|k| (places[k], want[k])).collect();
        assert!(
            wrong.is_empty(),
            "{seed}: {} {:?}",
            wrong.len(),
            &wrong[..wrong.len().min(5)]
        );
        assert!(want.iter().any(|w| *w) && want.iter().any(|w| !*w));
    }
}

/// The most memory that this process has had (MB), where the system says it.
fn peak() -> f64 {
    let said = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    let line = said.lines().find(|l| l.starts_with("VmHWM"));
    let kb = line.and_then(|l| l.split_whitespace().nth(1)?.parse::<f64>().ok());
    kb.unwrap_or(f64::NAN) / 1000.0
}

/// The volume inside a closed mesh.
fn volume(m: &gcode_sim::mesh::Mesh) -> f64 {
    let six = |t: &[u32; 3]| {
        let [a, b, c] = t.map(|i| m.v[i as usize]);
        a[0] * (b[1] * c[2] - b[2] * c[1])
            + a[1] * (b[2] * c[0] - b[0] * c[2])
            + a[2] * (b[0] * c[1] - b[1] * c[0])
    };
    m.t.iter().map(six).sum::<f64>() / 6.0
}

/// 60,000 moves of 1 mm: a hexagon 22.07 mm across flats, in six angles.
fn hexagon() -> String {
    let mut p = String::from(START);
    for side in 0..6 {
        write!(p, "G0 Z30.\nG0 A{}.\n", side * 60).unwrap();
        for k in 0..10_000 {
            let (row, i) = (k / 110, k % 110);
            let (layer, y) = (row / 7, -7.5 + 2.5 * f64::from(row % 7));
            let z = (14.0 - 0.25 * f64::from(layer + 1)).max(11.035);
            if i == 0 {
                write!(p, "G0 Z30.\nG0 X-110. Y{y:?}\nG0 Z14.5\nG1 Z{z:?} F500.\n").unwrap();
            }
            writeln!(p, "G1 X{:?}", f64::from(i) - 109.0).unwrap();
        }
    }
    p + "G0 Z30.\nM30\n"
}

/// About 60,000 lines: a groove 2 mm deep all round the bar, cut every 5 degrees.
fn groove() -> String {
    let mut p = String::from(START);
    for step in 0..72 {
        write!(
            p,
            "G0 Z30.\nG0 A{}.\nG0 X-90. Y0.\nG0 Z14.5\nG1 Z12. F200.\n",
            step * 5
        )
        .unwrap();
        for k in 0..830 {
            let there = k % 160;
            let x = if there < 80 { there } else { 160 - there };
            writeln!(p, "G1 X{:?}", f64::from(x) - 90.0).unwrap();
        }
    }
    p + "G0 Z30.\nM30\n"
}

#[test]
#[ignore = "by hand: a measurement, for docs/decisions/13-indexed-axis.md"]
fn measure() {
    let given = gcode_sim::rotary::Setup::new(Bar::Round(28.0), [-110.0, 0.0]);
    for (name, program) in [("hexagon", hexagon()), ("groove", groove())] {
        for cell in [0.2, 0.1, 0.05] {
            let mut cfg = common::config("haas");
            cfg.tools = gcode_sim::tools::parse_table("units mm\n1 flat 6\n").unwrap();
            cfg.resolution = cell;
            let t = Instant::now();
            let o = run_indexed(&program, name, None, &cfg, &[], &given).unwrap();
            let ran = t.elapsed().as_secs_f64();
            let t = Instant::now();
            let mesh = o.part();
            println!(
                "{name} {cell}: {} lines, {ran:.2} s, mesh {:.2} s with {} triangles, {} errors, \
                 left {:.1} mm3 (mesh {:.1}), peak so far {:.0} MB",
                program.lines().count(),
                t.elapsed().as_secs_f64(),
                mesh.t.len(),
                o.report.errors,
                std::f64::consts::PI * 196.0 * 110.0 - o.report.run.removed_mm3,
                volume(&mesh),
                peak()
            );
        }
    }
}
