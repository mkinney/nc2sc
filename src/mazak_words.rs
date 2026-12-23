//! The words of a Mazak EIA/ISO block that are checked one by one (#7): the closed lists of G and M
//! codes, the tool number, the number of a work offset, and a word given twice. Provenance: as for `mazak.rs`.

use nc_lint::token::{Block, Word};

use crate::comments::quote;
use crate::interp::{Interp, fmt_code};
use crate::issue::Severity;
use crate::mazak::{is_cycle, is_motion, motion_after};

/// The code is written with one decimal at most, zeros after it aside. The text is read, not the
/// number: the reader rounds a code to one decimal, so G1.04 would run as G1.
fn exact(raw: &str) -> bool {
    let number = raw.get(1..).unwrap_or_default();
    let (whole, rest) = number.split_once('.').unwrap_or((number, ""));
    whole.bytes().all(|c| c.is_ascii_digit()) && rest.bytes().skip(1).all(|c| c == b'0')
}

/// The number of a word is written whole: nothing but zeros after the point. The text is read here
/// too, because P300.00000000000000001 is 300 as a floating-point number.
pub(crate) fn whole(raw: &str) -> bool {
    let rest = raw.split_once('.').map_or("", |(_, rest)| rest);
    rest.bytes().all(|c| c == b'0')
}

/// The G codes that go on to the shared reader, times ten. Some are errors there: G41 and G42, and
/// the tapping codes G63, G84.2 and G84.3.
const READ_G: &[i64] = &[
    0, 10, 20, 30, 40, 170, 180, 190, 200, 210, 280, 300, 400, 410, 420, 430, 490, 500, 501, 530,
    540, 541, 550, 560, 570, 580, 590, 610, 611, 630, 640, 690, 730, 740, 760, 800, 810, 820, 830,
    840, 842, 843, 850, 860, 880, 890, 900, 910, 930, 940, 950, 980, 990,
];

/// The M codes that go on to the shared reader, times ten. M98 and M99 are errors there.
const READ_M: &[i64] = &[0, 10, 20, 30, 40, 50, 60, 70, 80, 90, 190, 300, 980, 990];

/// Refused G codes that the facts put outside groups 01 and 09, so the motion in force stays. After
/// every other refused code the motion is not known.
const KEEPS_MOTION: &[i64] = &[
    50, 51, 70, 100, 110, 220, 230, 270, 290, 310, 350, 360, 370, 440, 450, 460, 470, 480, 510,
    511, 520, 542, 600, 620, 650, 670, 680, 920,
];

/// The motion after a refused motion code: the reader runs no block in it, and the axes that a
/// block names are then not known.
pub(crate) const NOT_RUN: i64 = -10;

/// The highest number of an additional work offset, G54.1 P300 (p.316).
const MAX_OFFSET: f64 = 300.0;

impl Interp<'_> {
    /// The closed lists of G and M codes.
    pub(crate) fn mazak_codes(&mut self, b: &mut Block) {
        let line = b.line;
        let odd = |w: &Word| matches!(w.letter, 'G' | 'M') && !exact(&w.raw);
        let raws: Vec<String> = (b.words.iter())
            .filter(|w| odd(w))
            .map(|w| w.raw.clone())
            .collect();
        if !raws.is_empty() {
            for raw in raws {
                let text = format!(
                    "`{}` is not read for this control: its block is not run, and later moves may be wrong",
                    quote(&raw)
                );
                self.once(line, Severity::Error, "code-not-interpreted", text);
            }
            self.st.motion = Some(NOT_RUN);
            self.drop_move(b);
            b.words
                .retain(|w| !odd(w) && !matches!(w.code(), Some(('G', g)) if is_motion(g)));
        }
        let refused = |l: char, read: &[i64]| -> Vec<i64> {
            let codes = b.codes(l).map(|c| c.1);
            codes.filter(|n| !read.contains(n)).collect()
        };
        let (gs, ms) = (refused('G', READ_G), refused('M', READ_M));
        for &m in &ms {
            let text = format!(
                "M{} is not read for this control: it may move the tool",
                fmt_code(m)
            );
            self.once(b.line, Severity::Error, "code-not-interpreted", text);
        }
        for &g in &gs {
            let text = format!(
                "G{} is not read for this control: its block is not run, and later moves may be wrong",
                fmt_code(g)
            );
            self.once(b.line, Severity::Error, "code-not-interpreted", text);
        }
        let lost = gs.iter().any(|g| !KEEPS_MOTION.contains(g));
        if lost {
            self.st.motion = Some(NOT_RUN);
        }
        if !gs.is_empty() {
            self.drop_move(b);
        }
        b.words.retain(|w| match w.code() {
            Some(('G', g)) => !(gs.contains(&g) || lost && is_motion(g)),
            Some(('M', m)) => !ms.contains(&m),
            _ => true,
        });
    }

    /// One T word of one to three digits is a tool number (640M p.103). More digits hold an offset
    /// or a group (p.121), and which one depends on the machine.
    pub(crate) fn mazak_tool(&mut self, b: &mut Block) {
        let ts: Vec<&str> = (b.words.iter())
            .filter(|w| w.letter == 'T')
            .map(|w| w.raw.as_str())
            .collect();
        let text = match ts[..] {
            [] => return,
            [t] => {
                let digits = &t[1..];
                if (1..=3).contains(&digits.len()) && digits.bytes().all(|c| c.is_ascii_digit()) {
                    return;
                }
                format!(
                    "`{}` is not a tool number of 1 to 3 digits: with more digits it may be a tool and an offset, or a group; the tool is not known",
                    quote(t)
                )
            }
            _ => "more than one T word in a block: the tool is not known".to_string(),
        };
        self.mazak_error(b.line, "tool-word", &text);
        self.st.tool_sel = None;
        b.words.retain(|w| w.letter != 'T');
    }

    /// G54.1 P1 to P300; no P, or P0, is P1 (p.316). The report names the offset that is used.
    pub(crate) fn mazak_offset(&mut self, b: &mut Block) {
        if !b.has_code(('G', 541)) {
            return;
        }
        let ps: Vec<Option<f64>> = (b.words.iter())
            .filter(|w| w.letter == 'P')
            .map(|w| w.value.filter(|_| whole(&w.raw)))
            .collect();
        let p = match ps[..] {
            [] => Some(0.0),
            [p] => p,
            _ => None,
        };
        let good = p.filter(|p| (0.0..=MAX_OFFSET).contains(p));
        b.words.retain(|w| w.letter != 'P');
        let Some(p) = good else {
            self.mazak_error(
                b.line,
                "work-offset",
                "G54.1 needs one whole P from 0 to 300: the work offset is not known",
            );
            return;
        };
        let p = p.max(1.0);
        b.words.push(Word {
            letter: 'P',
            value: Some(p),
            has_decimal: false,
            raw: format!("P{p}"),
            param: None,
        });
    }

    /// A word of the path that is given twice: the reader takes the first and loses the second, and
    /// no fact says which one the control uses.
    pub(crate) fn mazak_twice(&mut self, b: &mut Block) {
        let count = |l: char| b.words.iter().filter(|w| w.letter == l).count();
        let Some(l) = "XYZIJKRL".chars().find(|&l| count(l) > 1) else {
            return;
        };
        let text = format!("the word {l} is in the block twice: the block is not run");
        self.mazak_error(b.line, "word-twice", &text);
        let gs: Vec<i64> = b.codes('G').map(|c| c.1).collect();
        self.seen.held_cycle = motion_after(self.st.motion, &gs).is_some_and(is_cycle);
        self.drop_move(b);
        b.words.retain(|w| w.letter != 'L');
    }
}

#[cfg(test)]
mod tests {
    use super::{KEEPS_MOTION, READ_G, is_motion};

    #[test]
    fn a_refused_code_that_keeps_the_motion_is_not_read_and_is_no_motion() {
        for g in KEEPS_MOTION {
            assert!(!READ_G.contains(g) && !is_motion(*g), "{g}");
        }
    }
}
