//! The Mazak EIA/ISO control (#7): its dialect, and the rules that a block must pass before the
//! shared reader runs it. The code list is closed: a G or M code that is not in it is an error.
//! MAZATROL conversational programs are not read. Provenance: ncfacts claims (page-checked) from
//! the Mazak programming manuals H740PB0041E and H735PB0013E, in our own words.

use std::borrow::Cow;

use crate::catalog::{names, t, tr};
use nc_lint::token::Block;

use crate::block_codes::{after_g80, is_path};
use crate::comments::quote;
use crate::dialect::{Control, Dialect, LCNC_RADIUS};
use crate::interp::Interp;
use crate::issue::Severity;
use crate::mazak_words::whole;
use crate::words::{has_axis, has_centre, has_comma};

const MATRIX: &str = "Mazak Programming Manual for MAZATROL MATRIX, EIA/ISO Program, H740PB0041E";
const FUSION: &str = "Mazak MAZATROL FUSION 640M Programming Manual EIA/ISO, H735PB0013E";

/// The facts of the M codes 3 to 9 and 19, which the main facts file does not name.
pub(crate) const FACTS_640M: &str = "mazak-eia-iso-640m";

/// The modes that a parameter sets at power-on, and that the program has set since.
#[derive(Debug, Clone, Default)]
pub(crate) struct Seen {
    distance: bool,
    plane: bool,
    /// The Z and the R that the cycle keeps were given in G90.
    data_absolute: [bool; 2],
    /// This block is a cycle block that is not run, and it may drill on the machine: its tool is in
    /// the cycle (`Interp::runs_kept_cycle`), although the block has lost its words.
    pub held_cycle: bool,
    /// The one P of this block can be of G54.1 or of another code (`block_words.rs`, #104).
    pub shared_p: bool,
}

pub(crate) fn dialect() -> Dialect {
    Dialect {
        control: Control::Mazak,
        name: "mazak",
        facts_id: "mazak-eia-iso",
        arc_centre_modes: false,
        g98_higher_of_initial_and_r: false,
        arc_radius_rule: Some(LCNC_RADIUS),
        whole_number_is_smallest_unit: true,
        sources: vec![
            tr!("mazak.p_48_always_incremental_from", matrix = MATRIX),
            tr!("mazak.p_52_used_when_block", matrix = MATRIX),
            tr!("mazak.p_51_parameter_f19_sets", matrix = MATRIX),
            tr!("mazak.p_40_parameter_f91_bit", matrix = MATRIX),
            tr!("mazak.p_32_p_38_parameters_set", matrix = MATRIX),
            tr!("mazak.p_202_cycle_number_repeats", matrix = MATRIX),
            tr!("mazak.p_204_g98_power_state", matrix = MATRIX),
            tr!("mazak.p_316_g54_1_p1_p300", matrix = MATRIX),
            tr!("mazak.p_303_g53_g91_incremental", matrix = MATRIX),
            tr!("mazak.p_113_g4_block_dwell", matrix = MATRIX),
            tr!("mazak.p_121_digit_tool_offset", matrix = MATRIX),
            tr!("mazak.p_103_digit_tool_number", fusion = FUSION),
            tr!("mazak.p_33_m3_m4_m5", fusion = FUSION),
        ],
    }
}

pub(crate) fn is_cycle(g: i64) -> bool {
    matches!(g, 730 | 740 | 760 | 810..=890)
}

/// The motion of a block with these codes, after `before`.
pub(crate) fn motion_after(before: Option<i64>, gs: &[i64]) -> Option<i64> {
    gs.iter().fold(before, |m, &g| match g {
        800 => after_g80(Control::Mazak, gs, before.filter(|&g| is_path(g))),
        g if is_motion(g) => Some(g),
        _ => m,
    })
}

pub(crate) fn is_motion(g: i64) -> bool {
    is_cycle(g) || matches!(g, 0 | 10 | 20 | 30)
}

fn value(b: &Block, letter: char) -> Option<f64> {
    b.word(letter).and_then(|w| w.value)
}

impl Interp<'_> {
    /// The block as it is for every other control, and as [`Self::mazak_block`] leaves it here.
    pub(crate) fn mazak_checked<'b>(&mut self, b: &'b Block) -> Cow<'b, Block> {
        if self.d.control == Control::Mazak {
            Cow::Owned(self.mazak_block(b))
        } else {
            Cow::Borrowed(b)
        }
    }

    /// The block as the shared reader may run it: what this control does not allow, or what no fact
    /// covers, is reported and taken out.
    fn mazak_block(&mut self, b: &Block) -> Block {
        let mut out = b.clone();
        self.seen.held_cycle = false;
        if b.is_percent {
            return out;
        }
        // `,R` rounds a corner (p.299) and `,C` cuts a chamfer (p.297).
        if has_comma(&b.text) {
            self.mazak_error(
                b.line,
                "not-simulated",
                t("mazak.comma_word_corner_rounding"),
            );
        }
        self.mazak_codes(&mut out);
        self.mazak_tool(&mut out);
        self.mazak_offset(&mut out);
        self.mazak_twice(&mut out);
        self.mazak_moves(&mut out);
        if out.words.is_empty() {
            // The shared reader skips a block with no words, and with it a line of bare numbers.
            for (what, raw) in &b.format_issues {
                let text = tr!(
                    "mazak.not_simulated",
                    what = names::format_issue(*what),
                    raw = quote(raw)
                );
                self.mazak_error(b.line, "word-format", &text);
            }
            if self.seen.held_cycle {
                self.note_cycle(&out, &[]);
            }
        }
        out
    }

    pub(crate) fn mazak_error(&mut self, line: usize, rule: &'static str, text: &str) {
        self.issue(line, Severity::Error, rule, text.to_string());
    }

    /// Takes the move out of the block: the axes that it names are not known afterwards.
    pub(crate) fn drop_move(&mut self, b: &mut Block) {
        self.unknown_axes(b);
        b.words
            .retain(|w| !matches!(w.letter, 'X' | 'Y' | 'Z' | 'I' | 'J' | 'K' | 'R'));
    }

    /// The rules of the axis words: which mode they are in, and what the block does with them.
    fn mazak_moves(&mut self, b: &mut Block) {
        let line = b.line;
        let gs: Vec<i64> = b.codes('G').map(|c| c.1).collect();
        let has = |g: i64| gs.contains(&g);
        let motion = motion_after(self.st.motion, &gs);
        let cycle = motion.is_some_and(is_cycle);
        let other = [40, 280, 300, 501, 530].into_iter().any(has);
        self.mazak_distance(b, cycle && !other);
        if gs.iter().any(|g| matches!(g, 170 | 180 | 190)) {
            self.seen.plane = true;
        }
        if has(490) {
            let text = t("mazak.g49_moves_down_tool");
            self.once(line, Severity::Warning, "length-cancel", text.into());
        }
        let mut motions: Vec<i64> = gs.iter().copied().filter(|&g| is_motion(g)).collect();
        motions.dedup();
        let shots = [280, 300, 530].into_iter().filter(|&g| has(g)).count();
        let one_shot = shots > 0;
        let moves = one_shot || has(501) || !motions.is_empty();
        if cycle && other && ['R', 'D', 'K', 'L'].into_iter().any(|l| b.has(l)) {
            let text = t("mazak.cycle_block_does_not");
            self.mazak_error(line, "cycle", text);
        }
        if has(40) && !moves {
            return; // the X of a dwell is a time
        }
        if has(40)
            || shots > 1
            || (one_shot && motions.iter().any(|g| !matches!(g, 0 | 10)))
            || motions.len() > 1
            || (has(501) && has_axis(b) && (one_shot || !motions.is_empty()))
        {
            self.mazak_error(line, "motion-codes", t("mazak.two_codes_block_use"));
            self.drop_move(b);
            b.words
                .retain(|w| !matches!(w.code(), Some(('G', 280 | 300 | 530))));
            return;
        }
        if has(501) {
            // The axis words only say which mirror is cancelled (p.238): not a move.
            b.words.retain(|w| !matches!(w.letter, 'X' | 'Y' | 'Z'));
            return;
        }
        if one_shot {
            let g91 = gs.iter().rfind(|g| matches!(g, 900 | 910));
            let incremental = g91.map_or(!self.st.absolute, |&g| g == 910);
            if has(530) && incremental {
                let text = t("mazak.g53_g91_incremental_move");
                self.mazak_error(line, "machine-move", text);
            }
            if !has(530) && !has_axis(b) {
                let text = t("mazak.g28_g30_no_axis");
                self.mazak_error(line, "machine-move", text);
            }
            return;
        }
        let arc = matches!(motion, Some(20 | 30));
        let in_plane = (cycle && has_axis(b)) || (arc && (has_axis(b) || has_centre(b)));
        if in_plane && !self.seen.plane {
            self.seen.plane = true;
            let text = t("mazak.arc_cycle_before_g17");
            self.mazak_error(line, "plane-unset", text);
        }
        if cycle {
            self.mazak_cycle(b);
        }
    }

    /// Each axis word follows the G90 or G91 before it (p.38), or the power-on state; the reader has
    /// one mode for a block. In a `cycle` block R is a level or a distance too (p.202); on an arc it
    /// is a radius. The X of a dwell and the axes of a mirror cancel are no positions.
    fn mazak_distance(&mut self, b: &mut Block, cycle: bool) {
        let no_position = b.has_code(('G', 40)) || b.has_code(('G', 501));
        let mut mode = self.st.absolute;
        let mut modes: Vec<bool> = Vec::new();
        let mut unset = false;
        for w in &b.words {
            match w.code() {
                Some(('G', g @ (900 | 910))) => {
                    mode = g == 900;
                    self.seen.distance = true;
                }
                Some(('X' | 'Y' | 'Z', _)) if !no_position => {
                    unset |= !self.seen.distance;
                    modes.push(mode);
                }
                Some(('R', _)) if cycle => {
                    unset |= !self.seen.distance;
                    modes.push(mode);
                }
                _ => {}
            }
        }
        if unset {
            self.seen.distance = true;
            let text = t("mazak.axis_words_cycle_before");
            self.mazak_error(b.line, "distance-unset", text);
        }
        if modes.iter().any(|&m| m != mode) {
            self.mazak_error(b.line, "distance-mixed", t("mazak.axis_words_cycle_g90"));
            self.seen.held_cycle = cycle;
            self.drop_move(b);
        }
    }

    /// A block in a canned cycle. What the facts leave open is an error, and drills no hole.
    fn mazak_cycle(&mut self, b: &mut Block) {
        let position = b.has('X') || b.has('Y');
        let data = b.has('Z') || b.has('R');
        let repeats = value(b, 'L');
        let stop = b.has_code(('M', 0)) || b.has_code(('M', 10));
        let mode = b.codes('G').filter(|c| matches!(c.1, 900 | 910)).last();
        let absolute = mode.map_or(self.st.absolute, |c| c.1 == 900);
        let kept = [self.st.cycle.z, self.st.cycle.r];
        let mut other_mode = false;
        for (i, l) in ['Z', 'R'].into_iter().enumerate() {
            if b.has(l) {
                self.seen.data_absolute[i] = absolute;
            } else if kept[i].is_some() {
                other_mode |= self.seen.data_absolute[i] != absolute;
            }
        }
        let why = if b.has('D') || b.has('K') {
            t("mazak.cycle_more_levels_tool")
        } else if stop && (position || data) {
            t("mazak.m0_m1_cycle_block")
        } else if (b.word('L')).is_some_and(|w| !whole(&w.raw) || w.value.is_none_or(|l| l < 0.0)) {
            t("mazak.repeat_count_not_whole")
        } else if repeats == Some(0.0) {
            if position {
                t("mazak.l0_no_fact_says")
            } else {
                "" // stores Z and R, and drills nothing (p.202)
            }
        } else if data && !position {
            t("mazak.cycle_z_or_r_alone")
        } else if position && other_mode {
            t("mazak.kept_from_block_other")
        } else {
            return;
        };
        if !why.is_empty() {
            self.mazak_error(b.line, "cycle", why);
        }
        if !data && !position {
            return;
        }
        self.seen.held_cycle = !why.is_empty();
        self.check_whole_numbers(b);
        let scale = self.scale(b.line);
        self.start_cycle();
        let cycle = &mut self.st.cycle;
        cycle.z = value(b, 'Z').map(|v| v * scale).or(cycle.z);
        cycle.r = value(b, 'R').map(|v| v * scale).or(cycle.r);
        for (i, l) in ['X', 'Y'].into_iter().enumerate() {
            if b.has(l) {
                self.forget(i);
            }
        }
        b.words
            .retain(|w| !matches!(w.letter, 'X' | 'Y' | 'Z' | 'R'));
    }
}
