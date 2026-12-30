//! The moves of a program in their order, from the list that the interpreter keeps, or from a program
//! that is read again and hands each move over as it is made (#19). A run needs what only the end of a
//! program settles (the tools of its comments, its threads, whether it has an end), so the program is
//! read once for that ([`Again::survey`]), and once more for each walk. That takes time, so the moves of
//! a program with few of them stay in memory.
//! Provenance: our own code.

use crate::dialect::Dialect;
use crate::interp::{Interp, Move, Options, Program};
use crate::interp_run::read;
use crate::travel::Travel;

/// Takes a move and its number, from 0; false ends the walk.
pub(crate) type Hand<'a> = &'a mut (dyn FnMut(usize, &Move) -> bool + 'a);

/// The moves of a program.
#[derive(Debug, Clone, Copy)]
pub enum Moves<'a> {
    /// All of them in memory, about 100 bytes each.
    Kept(&'a [Move]),
    /// Made again for each walk, where there are too many to keep.
    Again(&'a Again<'a>),
}

impl Moves<'_> {
    pub fn len(&self) -> usize {
        match self {
            Moves::Kept(list) => list.len(),
            Moves::Again(a) => a.total,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Gives every move and its number to `f`, in order, until `f` says false.
    pub fn each(&self, f: &mut dyn FnMut(usize, &Move) -> bool) {
        match self {
            Moves::Kept(list) => {
                let _ = list.iter().enumerate().all(|(i, m)| f(i, m));
            }
            Moves::Again(a) => a.each(f),
        }
    }
}

/// A program whose moves are made again when they are needed.
#[derive(Debug, Clone)]
pub struct Again<'a> {
    text: &'a str,
    dialect: Dialect,
    options: Options,
    max_moves: usize,
    travel: Option<Travel>,
    total: usize,
    /// The tool of the moves before the first T of a Grbl program, which only its end settles.
    first_tool: Option<u32>,
    /// The tool in the spindle of Grbl for the travel check, so that a walk need not look for it.
    loaded: u32,
    /// All moves as they were made, when there are few.
    few: Option<Vec<Move>>,
}

impl<'a> Again<'a> {
    /// Reads the program as [`crate::interp::interpret_on`] does, but its moves are not in it. At most
    /// `keep` moves stay in memory; of a program with more, none does.
    pub fn survey(
        text: &'a str,
        dialect: &Dialect,
        options: &Options,
        max_moves: usize,
        travel: Option<&Travel>,
        keep: usize,
    ) -> (Program, Again<'a>) {
        let mut few = Some(Vec::new());
        let mut pass = |i: usize, m: &Move| {
            match few.as_mut() {
                Some(list) if i < keep => list.push(m.clone()),
                _ => few = None,
            }
            true
        };
        let hand: Hand = &mut pass;
        let check = (travel, None);
        let (prog, made) = read(text, dialect, options, max_moves, check, None, Some(hand));
        let again = Again {
            text,
            dialect: dialect.clone(),
            options: options.clone(),
            max_moves,
            travel: travel.cloned(),
            total: made.moves,
            first_tool: made.first_tool,
            loaded: made.loaded,
            few,
        };
        (prog, again)
    }

    fn each(&self, f: &mut dyn FnMut(usize, &Move) -> bool) {
        if self.total == 0 {
            return;
        }
        let mut give = |i: usize, m: &Move| match (m.tool, self.first_tool) {
            (None, Some(_)) => f(
                i,
                &Move {
                    tool: self.first_tool,
                    ..m.clone()
                },
            ),
            _ => f(i, m),
        };
        if let Some(list) = &self.few {
            let _ = list.iter().enumerate().all(|(i, m)| give(i, m));
            return;
        }
        let (d, o) = (&self.dialect, &self.options);
        let travel = (self.travel.as_ref(), Some(self.loaded));
        let hand: Hand = &mut give;
        read(self.text, d, o, self.max_moves, travel, None, Some(hand));
    }
}

/// What a reading made beside the program.
pub(crate) struct Made {
    pub moves: usize,
    pub first_tool: Option<u32>,
    /// The tool in the spindle of Grbl, 0 where nothing asked for it.
    pub loaded: u32,
}

impl Interp<'_> {
    /// How many moves were made so far, handed over or not.
    pub(crate) fn made(&self) -> usize {
        self.gone + self.out.moves.len()
    }

    /// The moves from number `first` on, which are those of the line at hand.
    pub(crate) fn since(&self, first: usize) -> &[Move] {
        let from = first.saturating_sub(self.gone);
        self.out.moves.get(from..).unwrap_or_default()
    }

    /// Hands over the moves made so far. At the start of a block, and before a move of another line:
    /// what looks back at a move (a tapped hole, an arc, a bore) looks at those of its own block only.
    pub(crate) fn hand_over(&mut self) {
        let Some(hand) = self.hand.as_mut() else {
            return;
        };
        let first = self.gone;
        let mut moves = self.out.moves.iter().enumerate();
        let goes_on = moves.all(|(k, m)| hand(first + k, m));
        self.gone += self.out.moves.len();
        self.out.moves.clear();
        if !goes_on {
            // The walk is over: no more moves are wanted, and the reading ends.
            self.hand = None;
            self.full = true;
        }
    }
}

#[cfg(test)]
#[path = "moves_tests.rs"]
mod tests;
