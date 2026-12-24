//! The checks that Grbl v1.1 makes on a whole block before it runs any of it (#3): one wrong word,
//! and nothing of the block runs, not even its unit or its modes.
//! Provenance: ncfacts claims (data/ncfacts/grbl.jsonl, page-checked; the errors are on p.27), and
//! for the modal groups and one word per letter NIST RS274NGC v3 (public), in our own words.

use crate::catalog::{t, tr};
use nc_lint::token::Block;

use crate::comments::quote;
use crate::interp::{Interp, fmt_code};
use crate::words::has_axis;

/// The modal groups of Grbl's codes, times ten: a block has at most one code of each (error 21).
const G_GROUPS: &[&[i64]] = &[
    &[40, 100, 280, 281, 300, 301, 530, 920, 921],
    &[0, 10, 20, 30, 382, 383, 384, 385, 800],
    &[170, 180, 190],
    &[900, 910],
    &[911],
    &[930, 940],
    &[200, 210],
    &[400],
    &[431, 490],
    &[540, 550, 560, 570, 580, 590],
    &[610],
];
const M_GROUPS: &[&[i64]] = &[&[0, 10, 20, 300], &[30, 40, 50], &[70, 80, 90]];

/// The codes, besides the motion codes, that take the axis words of their block (error 24).
const TAKES_AXES: &[i64] = &[100, 280, 300, 431, 490, 920];
const MOTION: &[i64] = &[0, 10, 20, 30, 382, 383, 384, 385];
/// The largest line number (error 27).
const MAX_N: f64 = 9_999_999.0;

/// The feed that Grbl and grblHAL hold from block to block.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Feed {
    /// An F is in force.
    set: bool,
    /// G93: each feed move needs its own F.
    inverse: bool,
}

impl Feed {
    /// A feed rate is in force for a feed move of the block.
    pub(crate) fn holds(self, b: &Block) -> bool {
        self.after(b).set
    }

    /// The feed after the words of a block. F does not carry over from G93 to G94 or G95, or back.
    fn after(self, b: &Block) -> Feed {
        let other = b.codes('G').any(|c| matches!(c.1, 940 | 950));
        let inverse = b.has_code(('G', 930)) || (self.inverse && !other);
        let set = match b.word('F').and_then(|w| w.value) {
            Some(f) => f > 0.0,
            None => self.set && !inverse && !self.inverse,
        };
        Feed { set, inverse }
    }
}

impl Interp<'_> {
    /// Keeps the feed of a block that Grbl or grblHAL runs.
    pub(crate) fn note_feed(&mut self, b: &Block) {
        self.st.feed = self.st.feed.after(b);
    }

    /// Why Grbl refuses the block, whose codes and letters it all has. `None`: it runs.
    pub(crate) fn grbl_fault(&self, b: &Block) -> Option<String> {
        word_fault(b).or_else(|| self.motion_fault(b))
    }

    /// The axis, centre, P, L, R and F words against the code that takes them.
    fn motion_fault(&self, b: &Block) -> Option<String> {
        let has = |g: i64| b.has_code(('G', g));
        let axis = has_axis(b);
        let motion_code = MOTION.iter().copied().find(|g| has(*g));
        let taker = TAKES_AXES.iter().copied().find(|g| has(*g));
        let takers = TAKES_AXES.iter().chain(MOTION).filter(|g| has(**g));
        let takers: Vec<String> = takers.map(|g| format!("G{}", fmt_code(*g))).collect();
        if takers.len() > 1 {
            let codes = takers.join(t("grbl_block.and"));
            return Some(tr!("grbl_block.both_take_axis_words", codes = codes));
        }
        if let Some(g) = taker {
            if matches!(g, 100 | 431 | 920) && !axis {
                return Some(tr!("grbl_block.no_axis_word_error", code = fmt_code(g)));
            }
            if g == 431 && (b.has('X') || b.has('Y')) {
                return Some(t("grbl_block.g43_1_takes_only_error").into());
            }
            if g == 490 && axis {
                return Some(t("grbl_block.g49_takes_no_axis").into());
            }
        }
        if (has(40) || has(100)) && !b.has('P') || has(100) && !b.has('L') {
            return Some(t("grbl_block.word_missing_error").into());
        }
        let motion = match motion_code {
            None if has(800) => None,
            None => self.st.motion,
            some => some,
        };
        if axis && taker.is_none() && motion.is_none() {
            return Some(t("grbl_block.axis_words_no_motion").into());
        }
        if has(530) && !matches!(motion, Some(0 | 10)) {
            return Some(t("grbl_block.g53_needs_g0_g1").into());
        }
        // The block commands a motion: a motion code, or axis words that no other code takes.
        let runs = motion_code.is_some() || (axis && taker.is_none());
        let arc = runs && matches!(motion, Some(20 | 30));
        if runs && matches!(motion, Some(10 | 20 | 30)) && !self.st.feed.holds(b) {
            return Some(t("grbl_block.feed_move_no_feed").into());
        }
        if arc && let Some(fault) = self.arc_fault(b) {
            return Some(fault);
        }
        let unused = |l: char| match l {
            'P' => !has(40) && !has(100),
            'L' => !has(100),
            'R' => !arc,
            'I'..='K' => !arc || b.has('R'),
            _ => false,
        };
        let word = b.words.iter().find(|w| unused(w.letter))?;
        let l = word.letter;
        Some(tr!("grbl_block.no_code_block_uses", letter = l))
    }

    /// An arc needs an end word in its plane, and R or a centre word in its plane.
    fn arc_fault(&self, b: &Block) -> Option<String> {
        let plane = b.codes('G').map(|c| c.1 / 10);
        let plane = plane.filter(|g| matches!(g, 17..=19)).last();
        let (ends, centres) = match plane.unwrap_or(i64::from(self.st.plane)) {
            17 => (['X', 'Y'], ['I', 'J']),
            18 => (['X', 'Z'], ['I', 'K']),
            _ => (['Y', 'Z'], ['J', 'K']),
        };
        if !ends.iter().any(|l| b.has(*l)) {
            let [a, c] = ends;
            return Some(tr!("grbl_block.arc_no_end_plane", first = a, second = c));
        }
        if !b.has('R') && !centres.iter().any(|l| b.has(*l)) {
            let [a, c] = centres;
            return Some(tr!("grbl_block.arc_no_no_error", first = a, second = c));
        }
        None
    }
}

/// The faults that need no modal state: codes of one group, repeated words, and numbers that the
/// word cannot have.
fn word_fault(b: &Block) -> Option<String> {
    for w in &b.words {
        let Some(v) = w.value else { continue };
        let tenths = v * 10.0;
        if matches!(w.letter, 'G' | 'M') && (tenths - tenths.round()).abs() > 1e-6 {
            return Some(tr!("grbl_block.not_code_error", raw = quote(&w.raw)));
        }
        if matches!(w.letter, 'F' | 'N' | 'P' | 'S' | 'T') && v < 0.0 {
            return Some(tr!("grbl_block.negative_error", raw = quote(&w.raw)));
        }
        if w.letter == 'N' && v > MAX_N {
            return Some(tr!("grbl_block.too_large_error", raw = quote(&w.raw)));
        }
    }
    if let Some(fault) = group_fault(b, G_GROUPS, M_GROUPS) {
        return Some(tr!("grbl_block.fault_error_21", fault = fault));
    }
    word_twice(b)
}

/// A letter other than G and M that is in the block twice (RS274NGC v3: one word of each letter).
pub(crate) fn word_twice(b: &Block) -> Option<String> {
    let twice = b.words.iter().enumerate().find(|(i, w)| {
        !matches!(w.letter, 'G' | 'M') && b.words[..*i].iter().any(|o| o.letter == w.letter)
    });
    twice.map(|(_, w)| tr!("grbl_block.word_twice", letter = w.letter))
}

/// Two codes of the block that are of one modal group of the control.
pub(crate) fn group_fault(b: &Block, g: &[&[i64]], m: &[&[i64]]) -> Option<String> {
    for (letter, groups) in [('G', g), ('M', m)] {
        for group in groups {
            let named = b.codes(letter).filter(|c| group.contains(&c.1));
            let named: Vec<String> = named
                .map(|c| format!("{letter}{}", fmt_code(c.1)))
                .collect();
            if named.len() > 1 {
                return Some(tr!(
                    "grbl_block.modal_group",
                    named = named.join(t("grbl_block.and"))
                ));
            }
        }
    }
    None
}
