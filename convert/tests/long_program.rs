//! A program with more moves than are kept (#221): the converter reads it again, and holds no list of
//! them. One test program of its own, because it counts every allocation of the process. Also the
//! measurement of docs/decisions/221-long-programs.md:
//! `cargo test --release -p nc2sc-convert --test long_program -- --ignored --nocapture`.
//! Provenance: our own programs.

mod common;

use std::alloc::{GlobalAlloc, Layout, System};
use std::fmt::Write as _;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

use common::{mib, pecks};
use gcode_sim::limits::KEPT_MOVES;
use gcode_sim::moves::Moves;
use nc2sc_convert::limits::{MAX_MOVES, MAX_PROGRAM_BYTES};
use nc2sc_convert::{Cut, MemoryHost, cut_with_moves, options};
use serde_json::{Value, json};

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

/// Cuts `text` and gives the most bytes that this held at once beside the text.
fn measured(text: &str, tools: &str, cell_mm: f64) -> (Cut, usize, usize) {
    let params = json!({
        "control": "linuxcnc", "stock": "100,100,20", "tools": tools, "cell_mm": cell_mm
    });
    let opts = options::parse(&params).unwrap();
    let before = NOW.load(Relaxed);
    MOST.store(before, Relaxed);
    let (done, again) = cut_with_moves(text, "a.nc", &opts, &mut MemoryHost::default()).unwrap();
    let most = MOST.load(Relaxed) - before;
    (done, Moves::Again(&again).len(), most)
}

/// Whether the report has a finding of `rule`.
fn has(report: &Value, rule: &str) -> bool {
    let all = report["items"].as_array().unwrap().iter();
    all.into_iter().any(|i| i["code"] == rule)
}

/// Past the moves that are kept, and past the 250,000 that were the limit before.
#[test]
fn a_program_past_the_kept_moves_is_cut_to_its_end() {
    let _one = ONE.lock().unwrap();
    let strokes = KEPT_MOVES as u32 / 4 + 100;
    let (done, moves, _) = measured(&pecks(strokes), "T1 drill 0.3 angle=118", 1.0);
    let run = &done.report["details"]["run"];
    assert_eq!(moves, 4 * strokes as usize);
    assert_eq!(run["moves"], moves);
    assert!(!has(&done.report, "too-many-moves"));
    assert_eq!((done.ops.len(), done.ops[0].moves.clone()), (1, 0..moves));
    // Each stroke is one feed of 2 mm at 500 mm/min.
    let time = &done.report["details"]["time"]["total"];
    let feed: f64 = ["cutting_s", "air_s"]
        .iter()
        .filter_map(|k| time[k].as_f64())
        .sum();
    assert!((feed - f64::from(strokes) * 0.24).abs() < 1.0, "{time}");
}

/// Feeds on a zigzag, each with an inverse time of its own: the most that is kept for a move.
fn paces(moves: usize) -> String {
    let mut p = String::from("G21 G90 G17\nG54\nT1 M6\nS9 M3\nG0 X0 Y0 Z5\nG1 Z-1 F500\nG93\n");
    for k in 0..moves {
        let (row, x) = (k / 50, k % 50);
        let x = if row % 2 == 0 { x } else { 49 - x };
        writeln!(p, "X{x}Y{}F{}", row % 50, 1 + k % 9).unwrap();
    }
    p + "G94\nG0 Z9\nM5\nM30\n"
}

/// At the limit of moves the memory stays far below what the plugin's cases allow (256 MiB), also with
/// the text. One more move is an error, as before.
#[test]
#[ignore = "1,000,000 moves: for a release build (cargo test --release -- --ignored)"]
fn the_most_moves_stay_in_the_memory() {
    let _one = ONE.lock().unwrap();
    let programs = [
        (
            "strokes",
            pecks(MAX_MOVES as u32 / 4),
            "T1 drill 0.3 angle=118",
        ),
        ("G93", paces(MAX_MOVES - 4), "T1 flat 3"),
    ];
    for (name, text, tools) in programs {
        assert!(text.len() <= MAX_PROGRAM_BYTES, "{name}: {}", text.len());
        let start = Instant::now();
        let (done, moves, most) = measured(&text, tools, 0.1);
        println!(
            "{name}: {moves} moves, text {:.1} MiB, {:.1} MiB beside it, {:.1} s",
            mib(text.len()),
            mib(most),
            start.elapsed().as_secs_f64()
        );
        assert!(moves > MAX_MOVES - 10, "{name}: {moves}");
        assert!(!has(&done.report, "too-many-moves"), "{name}");
        // A list of the moves alone would be 188 MB (docs/decisions/19-stream-moves.md).
        assert!(most + text.len() < 160 << 20, "{name}");
    }
    let (done, moves, _) = measured(
        &pecks(MAX_MOVES as u32 / 4 + 1),
        "T1 drill 0.3 angle=118",
        1.0,
    );
    assert_eq!(moves, MAX_MOVES);
    assert!(has(&done.report, "too-many-moves"));
}
