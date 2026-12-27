//! The exact test of the shank and the holder against a plain simulation in very small steps, on
//! random moves. Provenance: our own tests.

use super::*;
use crate::body::Body;
use crate::dexel::Stock;
use crate::tools::Shape;

/// The step of the plain simulation (mm).
const STEP: f64 = 0.01;

/// A repeatable random number in [lo, hi).
fn random(seed: &mut u64, lo: f64, hi: f64) -> f64 {
    *seed = seed
        .wrapping_mul(6364136223846793005)
        .wrapping_add(1442695040888963407);
    lo + (hi - lo) * ((*seed >> 33) as f64 / (1u64 << 31) as f64)
}

fn new_stock() -> Dexel {
    let stock = Stock {
        min: [0.0, 0.0, -20.0],
        max: [14.0, 14.0, 0.0],
    };
    Dexel::new(&stock, 0.9).unwrap()
}

/// The deepest that a part goes into the stock, looking at each step before the cutter cuts there.
fn stepped(dex: &mut Dexel, tool: &Tool, p0: [f64; 3], p1: [f64; 3]) -> f64 {
    let parts = tool.body.parts(tool.radius());
    let len = (0..3).map(|k| (p1[k] - p0[k]).powi(2)).sum::<f64>().sqrt();
    let n = (len / STEP).ceil().max(1.0) as usize;
    let mut worst = 0.0f64;
    for s in 0..=n {
        let p = [0, 1, 2].map(|k| p0[k] + (p1[k] - p0[k]) * s as f64 / n as f64);
        for j in 0..dex.ny {
            for i in 0..dex.nx {
                let (x, y) = dex.centre(i, j);
                let d = (x - p[0]).hypot(y - p[1]);
                let h = &mut dex.h[j * dex.nx + i];
                for part in parts.iter().filter(|q| d <= side(q.radius)) {
                    worst = worst.max(*h - (p[2] + part.up));
                }
                if let Some(f) = tool.profile(d) {
                    *h = h.min(p[2] + f).max(dex.bottom);
                }
            }
        }
    }
    worst
}

/// Random tools and moves from one seed, so that the seeds run at the same time.
fn agrees(mut seed: u64) {
    let (mut hit, mut clear) = (0, 0);
    for run in 0..15 {
        let r = &mut seed;
        let diameter = random(r, 2.0, 4.0);
        // The flutes end above the point, by more than one step; the parts are wider than the
        // cutter, because the steps do not see what the flutes leave above them.
        let flute = random(r, 2.5, 7.0);
        let tool = Tool {
            number: 1,
            shape: [Shape::Flat, Shape::Ball, Shape::Drill(118.0)][run % 3],
            diameter,
            origin: String::new(),
            assumed: None,
            comp: None,
            tap_feed: None,
            body: Body {
                flute: Some(flute),
                shank: Some(diameter + random(r, 0.1, 2.0)),
                stickout: Some(flute + random(r, 0.0, 4.0)),
                holder: vec![(random(r, 5.0, 12.0), 5.0)],
                nose: None,
            },
        };
        let (mut exact, mut plain) = (new_stock(), new_stock());
        let mut checker = Checker::new(&exact, &[]);
        let mut p0 = [random(r, 0.0, 14.0), random(r, 0.0, 14.0), 1.0];
        for line in 1..=8 {
            let mut p1 = [
                random(r, -3.0, 17.0),
                random(r, -3.0, 17.0),
                random(r, -9.0, 1.0),
            ];
            match line % 4 {
                0 => (p1[0], p1[1]) = (p0[0], p0[1]),
                1 => p1[2] = p0[2],
                _ => {}
            }
            checker.sweep(&mut exact, &tool, p0, p1, line);
            let steps = stepped(&mut plain, &tool, p0, p1);
            let found = checker.hits.range((line, 0, "", 0)..);
            let found = found.map(|(_, h)| h.depth).fold(0.0, f64::max);
            // The steps see a column up to one step after the cutter reached it, with the tip up
            // to one step lower, so they can read that much deeper. They can also read less: a
            // column near the side of a part can be passed between two steps.
            assert!(found > steps - STEP, "{run}/{line}: {found} < {steps}");
            assert!(found < steps + 0.1, "{run}/{line}: {found} > {steps}");
            if found > 0.0 {
                hit += 1;
            } else {
                clear += 1;
            }
            // Both start the next move from the same stock.
            plain.h.clone_from(&exact.h);
            p0 = p1;
        }
    }
    assert!(hit > 15 && clear > 15, "{hit} hits, {clear} clear");
}

#[test]
fn the_exact_test_agrees_with_very_small_steps_1() {
    agrees(17);
}

#[test]
fn the_exact_test_agrees_with_very_small_steps_2() {
    agrees(1_700_000);
}

#[test]
fn the_exact_test_agrees_with_very_small_steps_3() {
    agrees(29);
}

#[test]
fn the_exact_test_agrees_with_very_small_steps_4() {
    agrees(2_900_000);
}
