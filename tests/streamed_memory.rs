//! The memory of a long program (#19): what a run holds at once does not grow by the moves. One test
//! program of its own, because it counts every allocation of the process. Also the measurement of
//! docs/decisions/19-stream-moves.md:
//! `cargo test --release --test streamed_memory -- --ignored --nocapture`.
//! Provenance: our own programs; the surface is a formula of ours.

mod common;

use std::alloc::{GlobalAlloc, Layout, System};
use std::fmt::Write as _;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

use gcode_sim::cycle_time::Machine;
use gcode_sim::{run_streamed, run_with_fixtures};

/// The system's allocator, with the bytes in use and the most that there were.
struct Counted;

static NOW: AtomicUsize = AtomicUsize::new(0);
static MOST: AtomicUsize = AtomicUsize::new(0);

// SAFETY: each call goes to the system's allocator as it came; only counters are added.
unsafe impl GlobalAlloc for Counted {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        let p = unsafe { System.alloc(l) };
        if !p.is_null() {
            let now = NOW.fetch_add(l.size(), Relaxed) + l.size();
            MOST.fetch_max(now, Relaxed);
        }
        p
    }

    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        unsafe { System.dealloc(p, l) };
        NOW.fetch_sub(l.size(), Relaxed);
    }
}

#[global_allocator]
static COUNTED: Counted = Counted;

/// One measurement at a time.
static ONE: Mutex<()> = Mutex::new(());

/// The most bytes that `f` held at once, above those in use before it.
fn most(f: impl FnOnce()) -> usize {
    let before = NOW.load(Relaxed);
    MOST.store(before, Relaxed);
    f();
    MOST.load(Relaxed) - before
}

/// `moves` short feed moves of a 6 mm ball over a wavy surface, in rows of 400.
fn surface(moves: u32) -> String {
    let mut p =
        String::from("G21 G90 G17 G40 G49 G80 G94\nT2 M6\nS8000 M3\nG0 X-18. Y-18.\nG0 Z5.\n");
    let rows = moves.div_ceil(400);
    for n in 0..moves {
        let (r, k) = (n / 400, n % 400);
        let k = if r % 2 == 0 { k } else { 399 - k };
        let x = -18.0 + 36.0 * f64::from(k) / 399.0;
        let y = -18.0 + 36.0 * f64::from(r) / f64::from(rows);
        let z = -2.0 + (x / 4.0).sin() * (y / 5.0).cos();
        writeln!(p, "G1 X{x:.3} Y{y:.3} Z{z:.3} F900.").unwrap();
    }
    p + "G0 Z5.\nM30\n"
}

fn config() -> gcode_sim::Config {
    let mut cfg = common::config("haas");
    cfg.resolution = 0.5;
    cfg
}

/// The bytes that both ways held at once, for a program of `moves` moves.
fn both(moves: u32) -> [usize; 2] {
    let (text, cfg) = (surface(moves), config());
    let mut stock = Vec::new();
    let list = most(|| {
        let out = run_with_fixtures(&text, "t.nc", None, &cfg, &[]).unwrap();
        assert!(out.program.moves.len() > moves as usize);
        assert_eq!(out.report.errors, 0);
        stock = out.dexel.h;
    });
    let made = most(|| {
        let (out, _) =
            run_streamed(&text, "t.nc", None, &cfg, &[], (0, &Machine::default())).unwrap();
        assert_eq!(out.report.errors, 0);
        assert!(out.dexel.h == stock, "another stock");
    });
    [list, made]
}

/// The stated limit: with the moves handed over, 16 bytes for each move beside the program text and
/// the grid. A kept move is about 100 bytes.
#[test]
fn a_long_program_takes_at_most_16_bytes_for_each_move() {
    let _one = ONE.lock().unwrap();
    let (short, long) = (5_000, 45_000);
    let (a, b) = (both(short), both(long));
    let each = |k: usize| b[k].saturating_sub(a[k]) as f64 / f64::from(long - short);
    println!(
        "bytes for each move: list {:.1}, handed over {:.1}",
        each(0),
        each(1)
    );
    assert!(each(1) <= 16.0, "handed over: {:.1} bytes a move", each(1));
    assert!(each(0) >= 80.0, "the list: {:.1} bytes a move", each(0));
}

/// Each move of a loop with one line that cuts has the same line number, and is let go too.
#[test]
fn a_loop_of_one_line_does_not_keep_its_moves() {
    let _one = ONE.lock().unwrap();
    let text = "O1\nG21 G90 G17 G40 G49 G80 G94\nT2 M6\nS8000 M3\nG0 X-18. Y0. Z5.\nG1 Z-1. F900.\n\
                #100=0.\nWHILE[#100LT20000.]DO1\nG91 G1 X0.001\n#100=[#100+1.]\nEND1\nG90 G0 Z5.\nM30\n";
    let bytes = most(|| {
        let (out, again) =
            run_streamed(text, "t.nc", None, &config(), &[], (0, &Machine::default())).unwrap();
        assert_eq!(out.report.errors, 0, "{:?}", out.report.issues);
        assert!(gcode_sim::moves::Moves::Again(&again).len() > 20_000);
    });
    println!("a loop of one line: {bytes} bytes");
    assert!(bytes < 1_000_000, "{bytes}");
}

#[test]
#[ignore = "by hand: a measurement, for docs/decisions/19-stream-moves.md"]
fn measure() {
    let _one = ONE.lock().unwrap();
    for moves in [100_000, 250_000, 1_000_000] {
        let (text, cfg) = (surface(moves), config());
        let mb = |b: usize| b as f64 / 1e6;
        let t = Instant::now();
        let list = most(|| drop(run_with_fixtures(&text, "t.nc", None, &cfg, &[]).unwrap()));
        let list_s = t.elapsed().as_secs_f64();
        let t = Instant::now();
        let made = most(|| {
            drop(run_streamed(&text, "t.nc", None, &cfg, &[], (0, &Machine::default())).unwrap())
        });
        println!(
            "{moves} moves, text {:.1} MB: list {:.1} MB in {list_s:.2} s, handed over {:.1} MB in {:.2} s",
            mb(text.len()),
            mb(list),
            mb(made),
            t.elapsed().as_secs_f64()
        );
    }
}
