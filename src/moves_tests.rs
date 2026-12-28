//! Tests of `moves.rs`: a walk that makes the moves again gives the moves of the list.
//! Provenance: our own programs.

use super::*;
use crate::interp::interpret_up_to;

/// The moves of a list, and those that a walk makes again; the rest of the program is the same.
fn both(text: &str, control: &str, max: usize) -> (Vec<Move>, Vec<Move>) {
    let d = Dialect::by_name(control).unwrap();
    let o = Options::default();
    let whole = interpret_up_to(text, &d, &o, max);
    let (rest, again) = Again::survey(text, &d, &o, max, None, 0);
    assert!(rest.moves.is_empty());
    let kept = Program {
        moves: Vec::new(),
        ..whole.clone()
    };
    assert_eq!(format!("{rest:?}"), format!("{kept:?}"), "{control}");
    assert!(again.few.is_none() || whole.moves.is_empty());
    let made = walk(&again);
    // One less than all is too few to keep them, and then none is kept.
    let all = whole.moves.len();
    for keep in [all.saturating_sub(1), all] {
        let (_, again) = Again::survey(text, &d, &o, max, None, keep);
        assert_eq!(again.few.is_some(), keep == all, "{control}");
        assert_eq!(walk(&again), made, "{control}");
    }
    (whole.moves, made)
}

fn walk(again: &Again) -> Vec<Move> {
    let (moves, mut made) = (Moves::Again(again), Vec::new());
    moves.each(&mut |i, m| {
        assert_eq!(i, made.len());
        made.push(m.clone());
        true
    });
    assert_eq!(moves.len(), made.len());
    made
}

/// Taps, bores, joined arcs, a subprogram that is called twice, and a feed for each block.
#[test]
fn what_looks_back_at_a_move_finds_it() {
    let text = "O1\nG21 G90 G17 G40 G49 G80 G94 G98\nT1 M6\nS1000 M3\nG0 X0. Y0. Z5.\nG1 Z-1. F100.\n\
                G3 X0. Y0. Z-2. I5. J0.\nG3 X0. Y0. Z-3. I5. J0.\nG0 Z5.\nM98 P9\nM98 P9\n\
                T2 M6\nS500 M3\nG0 X9. Y9. Z5.\nG84 X9. Y9. Z-5. R2. F500.\nX12.\nG80\n\
                G93 G1 X1. F2.\nX2. Y2. F3.\nG94\nM30\nO9\nG91 G1 X1. F80.\nG90 M99\n";
    for control in ["fanuc", "haas", "centroid", "linuxcnc", "mazak"] {
        let (kept, made) = both(text, control, 1_000_000);
        assert!(kept.len() > 50, "{control}: {}", kept.len());
        assert_eq!(kept, made, "{control}");
    }
}

/// Grbl names its tool only at the first T, so the moves before it get it at the end.
#[test]
fn the_moves_before_the_first_tool_of_grbl_have_it() {
    for text in [
        "G21 G90\nM3 S1000\nG0 X0 Y0 Z5\nG1 Z-1 F100\nX5\nT3\nG1 X9\nM30\n",
        "G21 G90\nM3 S1000\nG0 X0 Y0 Z5\nG1 Z-1 F100\nM30\n",
    ] {
        let (kept, made) = both(text, "grbl", 1000);
        assert!(!kept.is_empty() && kept.iter().all(|m| m.tool.is_some()));
        assert_eq!(kept, made);
    }
}

#[test]
fn the_cap_and_a_walk_that_ends_early() {
    let text = "G21 G90\nT1 M6\nG0 X0. Y0. Z5.\nG1 Z-1. F100.\nX1.\nX2.\nX3.\nX4.\nM30\n";
    for max in 0..9 {
        let (kept, made) = both(text, "haas", max);
        assert_eq!(kept.len(), max.min(6));
        assert_eq!(kept, made);
    }
    let (d, o) = (Dialect::by_name("haas").unwrap(), Options::default());
    for (last, keep) in (0..12).map(|k| (k / 2, k % 2 * 100)) {
        let (_, again) = Again::survey(text, &d, &o, 100, None, keep);
        let mut seen = Vec::new();
        Moves::Again(&again).each(&mut |i, _| {
            seen.push(i);
            i < last
        });
        assert_eq!(seen, (0..=last).collect::<Vec<_>>());
    }
}
