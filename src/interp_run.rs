//! The start and the end of the interpreter's run over a whole program: its first state, the reader of
//! the control, and what is settled after the last block. The blocks are read in `interp.rs`.
//! Provenance: our own code; the control facts are named where they are used.

use std::collections::{BTreeMap, BTreeSet};

use crate::catalog::t;
use crate::comments::Reading;
use crate::cycles::CycleState;
use crate::dialect::{Control, Dialect};
use crate::grbl_block::Feed;
use crate::interp::{Interp, Move, Options, Program, State};
use crate::issue::{Issue, Severity};
use crate::length_carry::Others;
use crate::limits::MAX_MOVES;
use crate::mazak::Seen;
use crate::moves::{Hand, Made};
use crate::reach::Reach;
use crate::rotary::words::Words;
use crate::threads::Rates;
use crate::transform::Transform;
use crate::travel::Travel;

/// Reads a program for the dialect. More than [`MAX_MOVES`] moves is an error, and ends the run.
pub fn interpret(text: &str, d: &Dialect, o: &Options) -> Program {
    interpret_up_to(text, d, o, MAX_MOVES)
}

/// [`interpret`] with a lower cap on the moves, for a caller with less memory (the web page, #23).
/// A program over the [`crate::limits`] is not read: one error and no moves (#39).
pub fn interpret_up_to(text: &str, d: &Dialect, o: &Options, max_moves: usize) -> Program {
    interpret_on(text, d, o, max_moves, None)
}

/// [`interpret_up_to`] that also checks the moves against the travel of a machine (#18).
pub fn interpret_on(
    text: &str,
    d: &Dialect,
    o: &Options,
    max_moves: usize,
    travel: Option<&Travel>,
) -> Program {
    read(text, d, o, max_moves, (travel, None), None, None).0
}

/// [`interpret_on`] for a bar in a rotary axis: A is read (#13). `others`: what the
/// other programs on the bar do with the tool length offset (#208).
pub(crate) fn interpret_bar(
    text: &str,
    d: &Dialect,
    o: &Options,
    travel: Option<&Travel>,
    others: &Others,
) -> Program {
    read(text, d, o, MAX_MOVES, (travel, None), Some(others), None).0
}

/// Reads the program; with a `hand` its moves go there as they are made, and none is kept (#19). With the
/// travel comes the tool that Grbl has in the spindle, when a reading before found it ([`Made::loaded`]).
pub(crate) fn read<'a>(
    text: &str,
    d: &'a Dialect,
    o: &'a Options,
    max_moves: usize,
    (travel, loaded): (Option<&Travel>, Option<u32>),
    bar: Option<&Others>,
    hand: Option<Hand<'a>>,
) -> (Program, Made) {
    if let Some(refused) = crate::limits::refuse_program(text) {
        let made = Made {
            moves: 0,
            first_tool: None,
            loaded: 0,
        };
        return (refused, made);
    }
    // Grbl changes no tool, and names the one in the spindle only at its first T: a first run finds
    // it, because the travel check needs the length of the moves before that T too.
    let reach = |t, loaded| Reach::new(t, loaded, crate::travel::start(d.control));
    let mut pass = |_: usize, _: &Move| true;
    let none: Hand = &mut pass;
    let loaded = loaded.unwrap_or_else(|| {
        if travel.is_none() || d.control != Control::Grbl {
            return 0;
        }
        let first = run(text, d, o, max_moves, reach(None, 0), bar, Some(none));
        first.st.tool.unwrap_or(0)
    });
    // The SINUMERIK reader (#5) does not tell the travel check its work offsets: no check, an error.
    let unchecked = travel.is_some() && d.control == Control::Sinumerik;
    let travel = travel.filter(|_| !unchecked);
    let mut it = run(text, d, o, max_moves, reach(travel, loaded), bar, hand);
    let (travel, found) = it.reach.finish();
    it.out.travel = travel;
    it.out.issues.extend(found);
    if unchecked {
        it.out.issues.push(Issue {
            line: 0,
            severity: Severity::Error,
            rule: "travel",
            text: t("interp.travel_machine_not_checked").into(),
        });
    }
    let made = Made {
        moves: it.made(),
        first_tool: it.first_tool.filter(|_| d.control == Control::Grbl),
        loaded,
    };
    (it.out, made)
}

fn run<'a>(
    text: &str,
    d: &'a Dialect,
    o: &'a Options,
    max_moves: usize,
    reach: Reach,
    bar: Option<&Others>,
    hand: Option<Hand<'a>>,
) -> Interp<'a> {
    let mut it = Interp {
        d,
        o,
        st: State {
            units: None,
            absolute: true,
            arc_absolute: false,
            plane: 17,
            // Grbl starts in G0 (wiki p.2).
            motion: (d.control == Control::Grbl).then_some(0),
            path: None,
            pos: [None; 3],
            transform: Transform::default(),
            spindle_on: false,
            tool_sel: None,
            tool: None,
            retract_r: false,
            cycle: CycleState::default(),
            rates: Rates::default(),
            feed: Feed::default(),
            said: crate::mach::Said::default(),
        },
        out: Program::default(),
        said: BTreeSet::new(),
        waiting: Vec::new(),
        comments: Reading::default(),
        tapping: BTreeMap::new(),
        comp: Default::default(),
        seen: Seen::default(),
        max_moves,
        full: false,
        hand,
        gone: 0,
        first_tool: None,
        reach,
        zero: Default::default(),
        lengths: Default::default(),
        vars: Default::default(),
        macro_fault: None,
        turns: Words::read(bar.is_some()),
    };
    if let Some(others) = bar {
        it.carry_in(&others.before);
    }
    it.note_once(0, "assume-high", t("interp.tool_taken_above_stock").into());
    match d.control {
        Control::Okuma => it.run_okuma(text),
        Control::Sinumerik => it.run_sinumerik(text),
        _ => it.run_program(text),
    }
    it.settle_grbl_tool();
    it.comp_off(0);
    it.settle_comment_tools();
    it.settle_fed_turns();
    if let Some(others) = bar {
        it.carry_out(others);
    }
    it.hand_over();
    it.out.units = it.st.units;
    it
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The turns of a bar are bounded (#211), here by the most moves.
    #[test]
    fn a_program_with_too_many_turns_is_not_read_further() {
        let of = |body: &str| {
            let text =
                format!("O1\nG21 G90 G17\nT1 M6\nG0 X0. Y0. Z50. A0.\n{body}G0 X5. A7.\nM30\n");
            let d = Dialect::by_name("haas").unwrap();
            let p = read(
                &text,
                &d,
                &Options::default(),
                10,
                (None, None),
                Some(&Others::default()),
                None,
            )
            .0;
            let errors = p.issues.iter().filter(|i| i.severity == Severity::Error);
            let errors: Vec<_> = errors.map(|i| (i.rule, i.line)).collect();
            (errors, p)
        };
        // Ten turns are read, with the first and the last.
        let (errors, p) = of(&"G0 A20.\n".repeat(8));
        assert_eq!((errors, p.turns.len(), p.moves.len()), (vec![], 10, 2));
        assert_eq!(p.turns.last().unwrap().to, Some(7.0));
        // One more is an error, and the angle is not known then: the move of its block cuts nothing.
        let (errors, p) = of(&"G0 A20.\n".repeat(9));
        assert_eq!(errors, [("too-large", 14)]);
        assert!(!p.unending);
        let last = p.turns.last().unwrap();
        assert_eq!((p.turns.len(), last.to, last.feed), (11, None, true));
        // A loop with no end: the eleventh turn is the first of the fourth run.
        let (errors, p) = of("DO1\nG0 A10.\nG0 A20.\nG0 A30.\nEND1\n");
        assert_eq!((errors, p.turns.len()), (vec![("too-large", 6)], 11));
        assert!(p.unending);
    }
}
