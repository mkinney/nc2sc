//! The A word of a program for a bar (#13). It is read in a G0 block only, with codes that make no
//! other use of it; anywhere else it is an error, as without a bar. G28, G30 and G53 send A to a
//! place that the program does not say, so A is not known until the next `G0 A`.
//! Provenance: ncfacts claims (data/ncfacts, page-checked; the pages are named below), in our own
//! words.

use nc_lint::token::Block;

use super::source::{Source, Sources};
use crate::catalog::{t, tr};
use crate::comments::quote;
use crate::dialect::Control;
use crate::interp::{Interp, MoveKind, fmt_code};
use crate::issue::Severity;
use crate::limits::MAX_TURNS;
use crate::motion::in_range;
use crate::words::has_axis;

/// A turn of the bar.
#[derive(Debug, Clone, PartialEq)]
pub struct Turn {
    /// It comes before this move of [`crate::interp::Program::moves`].
    pub at: usize,
    pub line: usize,
    /// The angle after it (degrees), or `None`: at a machine position.
    pub to: Option<f64>,
    /// Where the tool is before the block, at the point that a G28 or G30 goes through, and after it.
    pub(crate) path: Vec<Point>,
    pub tool: Option<u32>,
    /// It is in a feed move, an arc or a cycle: one error for all of them, and no more of it.
    pub(crate) feed: bool,
}

/// A place of the tool.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Point {
    /// In work coordinates (mm); `None` is not known there.
    pub at: [Option<f64>; 3],
    pub from: [Source; 3],
    /// How often the length offset had changed ([`super::source::Sources`]).
    pub changes: usize,
}

/// A, while a program is read.
#[derive(Debug, Clone, Default)]
pub(crate) struct Words {
    /// There is a bar, so A is read.
    pub on: bool,
    angle: Option<f64>,
    /// The turn of this block has no end yet.
    open: bool,
    pub sources: Sources,
    /// The first A word in a feed move, with its line, and how many blocks have one.
    fed: Option<(usize, String, usize)>,
}

/// The G codes (times ten) that can be in the block of a turn: they set modes, and the block still
/// makes one rapid move. G43 and G49 take no A.
const BESIDE: &[i64] = &[
    0, 170, 180, 190, 200, 210, 400, 430, 490, 540, 550, 560, 570, 580, 590, 610, 640, 800, 900,
    910, 940, 980, 990,
];

/// How the feed is counted (G93, G94, G95): beside a feed move it says no more than that.
const RATES: &[i64] = &[930, 940, 950];

const RULE: &str = "axis-not-simulated";

/// A motion that cuts: G1, an arc or a cycle.
fn cuts(g: i64) -> bool {
    matches!(g, 10 | 20 | 30 | 730 | 740 | 760 | 810..=890)
}

fn calls(ms: &[i64]) -> bool {
    ms.iter().any(|m| matches!(m, 970 | 980 | 990 | 1980))
}

impl Words {
    pub fn read(on: bool) -> Words {
        Words {
            on,
            ..Words::default()
        }
    }
}

impl Interp<'_> {
    /// The A word of a block, after its modes and before its move. `home` is its G28, G30 or G53.
    pub(crate) fn turn_word(&mut self, b: &Block, gs: &[i64], ms: &[i64], home: Option<i64>) {
        if !self.turns.on {
            return;
        }
        if ms.contains(&60) && self.d.control == Control::Haas {
            // Setting 296 (96-8210 p.543).
            self.note_once(
                b.line,
                "a-tool-change",
                t("rotary.words.setting_296").into(),
            );
        }
        if let Some(g) = home {
            let bare = g != 530 && !has_axis(b) && !b.has('A');
            if b.has('A') || bare {
                self.turn_home(b, g, bare);
            }
            return;
        }
        if !b.has('A') {
            return;
        }
        if self.feeds(gs, ms) {
            let first = || {
                let raw = b.word('A').map(|w| quote(&w.raw)).unwrap_or_default();
                (b.line, raw, 0)
            };
            self.turns.fed.get_or_insert_with(first).2 += 1;
            return self.turn(b.line, None, true);
        }
        match self.angle_word(b, gs, ms) {
            Ok(deg) => {
                if ms.contains(&60) {
                    let text = t("rotary.words.with_tool_change").into();
                    self.issue(b.line, Severity::Warning, "a-tool-change", text);
                }
                self.turn(b.line, Some(deg), false);
            }
            Err(why) => {
                let raw = b.word('A').map(|w| quote(&w.raw)).unwrap_or_default();
                let text = tr!("rotary.words.not_read", raw = raw, why = why);
                self.issue(b.line, Severity::Error, RULE, text);
                self.turn(b.line, None, false);
            }
        }
    }

    /// The block turns A while the tool feeds.
    fn feeds(&self, gs: &[i64], ms: &[i64]) -> bool {
        let known = |g: &i64| BESIDE.contains(g) || RATES.contains(g);
        let goes_on = gs.iter().all(known) && !gs.contains(&0) && !calls(ms);
        gs.iter().any(|g| cuts(*g)) || (goes_on && self.st.motion.is_some_and(|m| m != 0))
    }

    /// One error for all A words in feed moves, at the first (#208): a program for 4 axes at once
    /// has one in each line.
    pub(crate) fn settle_fed_turns(&mut self) {
        let Some((line, raw, count)) = self.turns.fed.take() else {
            return;
        };
        let text = match count {
            1 => tr!("rotary.words.feed_one", raw = raw),
            n => tr!("rotary.words.feed_many", raw = raw, count = n),
        };
        self.issue(line, Severity::Error, RULE, text);
    }

    /// The angle that the block turns to, or why it is not read.
    fn angle_word(&mut self, b: &Block, gs: &[i64], ms: &[i64]) -> Result<f64, String> {
        if let Some(g) = gs.iter().find(|g| !BESIDE.contains(g)) {
            return Err(tr!("rotary.words.beside", code = fmt_code(*g)));
        }
        if calls(ms) {
            return Err(t("rotary.words.call").into());
        }
        if self.st.motion != Some(0) {
            return Err(t("rotary.words.no_motion").into());
        }
        if self.comp.engaged() {
            return Err(t("rotary.words.compensation").into());
        }
        let word = b.word('A');
        let v = word.and_then(|w| w.value).filter(|v| in_range(*v));
        let (Some(w), Some(v)) = (word, v) else {
            return Err(t("rotary.words.no_number").into());
        };
        // Haas takes the last digit as 0.001 degree then (Workbook p.30), as FANUC may (`dialect.rs`).
        if self.d.whole_number_is_smallest_unit && !w.has_decimal && v != 0.0 {
            return Err(t("rotary.words.no_point").into());
        }
        if !self.st.absolute {
            let from = self.turns.angle;
            return from
                .map(|a| a + v)
                .ok_or_else(|| t("rotary.words.from_unknown").into());
        }
        // Parameter 1008 bit 1 (B-64697EN/01 p.212): the sign can be the direction of the turn.
        if v < 0.0 && self.d.control == Control::Fanuc {
            return Err(t("rotary.words.sign_is_direction").into());
        }
        Ok(v)
    }

    /// G28, G30 or G53 with an A, or a bare G28 or G30, which moves all axes.
    fn turn_home(&mut self, b: &Block, g: i64, bare: bool) {
        let code = fmt_code(g);
        let (severity, text) = if bare {
            let text = tr!("rotary.words.bare_home", code = code);
            (Severity::Warning, text)
        } else {
            let text = tr!("rotary.words.home", code = code);
            (Severity::Note, text)
        };
        self.issue(b.line, severity, "a-goes-home", text);
        self.turn(b.line, None, false);
    }

    fn turn(&mut self, line: usize, to: Option<f64>, feed: bool) {
        // No more than the moves, for a caller with less memory.
        let most = self.max_moves.min(MAX_TURNS);
        let over = self.out.turns.len() >= most;
        if over && !self.full {
            self.full = true;
            let text = tr!("rotary.words.too_many", most = most);
            self.issue(line, Severity::Error, "too-large", text);
        }
        // After the last turn that is kept, nothing is cut or checked: as after one in a feed move.
        let (to, feed) = (to.filter(|_| !over), feed || over);
        self.turns.angle = to;
        self.turns.open = true;
        // Most turns have two places. A list that grows by itself takes room for four.
        let mut path = Vec::with_capacity(2);
        path.extend([self.here()]);
        self.out.turns.push(Turn {
            at: self.out.moves.len(),
            line,
            to,
            path,
            tool: self.st.tool,
            feed,
        });
    }

    /// The program cuts before it names its first work offset: that offset counts as one more.
    pub(crate) fn offset_before(&mut self) {
        let cuts = |i: &Interp| i.out.moves.iter().any(|m| m.kind != MoveKind::Rapid);
        if self.turns.on && self.out.work_offsets.is_empty() && cuts(self) {
            let start = t("rotary.words.offset_at_start").to_string();
            self.out.work_offsets.insert(start);
        }
    }

    fn here(&self) -> Point {
        let s = &self.turns.sources;
        Point {
            at: self.st.transform.apply(self.st.pos),
            from: s.axes,
            changes: s.changes,
        }
    }

    /// The tool is at a point on the way of the turn of this block.
    pub(crate) fn turn_passes(&mut self) {
        let here = self.here();
        if self.turns.open
            && let Some(turn) = self.out.turns.last_mut()
        {
            turn.path.push(here);
        }
    }

    /// After the move of the block: where the tool is when the turn has ended.
    pub(crate) fn turn_ends(&mut self) {
        self.turn_passes();
        self.turns.open = false;
    }
}
