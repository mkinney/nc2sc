//! The moves of a SINUMERIK block (#5): straight moves and arcs with a centre (`I=AC()` too), `CR=`
//! or `TURN=`, and the moves to a machine position. What no fact covers is an error, not a guess.
//! Provenance: ncfacts claims (data/ncfacts/sinumerik-828d-mill.jsonl, page-checked), in our own
//! words; the pages are in `sinumerik.rs`.

use crate::catalog::{t, tr};
use nc_lint::token::{Block, tokenize};

use crate::arc::{ArcBy, more_turns};
use crate::interp::{Interp, MoveKind};
use crate::issue::{Severity, Units};
use crate::motion::{MAX_COORD_MM, in_range};
use crate::sinumerik::{Does, Modes, whole};
use crate::sinumerik_lex::{Line, Value, header, read};

const AXES: [&str; 3] = ["X", "Y", "Z"];
const CENTRES: [&str; 3] = ["I", "J", "K"];

fn has_arc_word(b: &Line) -> bool {
    CENTRES.iter().chain(&["CR", "TURN"]).any(|c| b.has(c))
}

impl Interp<'_> {
    /// The axis and centre words of a block. False: not run, and the reason is reported.
    pub(crate) fn sinumerik_motion(
        &mut self,
        modes: &Modes,
        line: usize,
        b: &Line,
        does: &Does,
    ) -> bool {
        self.sinumerik_times(line, b, does);
        if !has_arc_word(b) && !AXES.iter().any(|a| b.has(a)) {
            return true;
        }
        let arc = matches!(self.st.motion, Some(20 | 30));
        let incremental = AXES.iter().any(|a| match b.get(a) {
            Some(Value::Plain(_)) => !self.st.absolute,
            v => matches!(v, Some(Value::Ic(_))),
        });
        let refused = if does.dwell {
            let text = t("sinumerik_motion.axis_centre_words_dwell");
            Some(("not-simulated", text))
        } else if does.tool_change {
            let text = t("sinumerik_motion.axis_centre_words_beside");
            Some(("tool-change", text))
        } else if self.st.motion.is_none() {
            Some(("no-motion-mode", t("sinumerik_motion.axis_words_no_motion")))
        } else if has_arc_word(b) && !arc {
            Some(("arc", t("sinumerik_motion.cr_turn_outside_arc")))
        } else if does.machine && (arc || incremental) {
            let text = t("sinumerik_motion.arc_incremental_move_g53");
            Some(("not-simulated", text))
        } else {
            None
        };
        if let Some((rule, text)) = refused {
            self.error(
                line,
                rule,
                tr!("sinumerik_motion.move_not_simulated", text = text),
            );
            return false;
        }
        if does.machine {
            let named = AXES.iter().filter(|a| b.has(a));
            let words: String = named.map(|a| format!("{a}0 ")).collect();
            if let Some(block) = tokenize(&words).into_iter().next() {
                self.home_or_machine(&Block { line, ..block }, 530);
            }
            return true;
        }
        self.shifted(modes, line);
        // With no unit in force, the move takes the assumed one. It is settled (`scale`: reported,
        // and the waiting tool comments read) only after the move is run: a refused one keeps none.
        let unset = self.st.units.is_none();
        let assumed = self.o.default_units.unwrap_or(Units::Mm);
        self.st.units = self.st.units.or(Some(assumed));
        let done = match self.st.motion {
            Some(m @ (20 | 30)) => self.sinumerik_arc(line, b, m == 30).map_err(|e| ("arc", e)),
            m => self
                .sinumerik_target(line, b)
                .map_err(|e| ("position", e))
                .and_then(|to| {
                    // Before the move, so that the block is refused like the others (#111).
                    if !to.into_iter().flatten().all(in_range) {
                        let text = tr!("sinumerik_motion.end_too_far", max_coord_mm = MAX_COORD_MM);
                        return Err(("out-of-range", text));
                    }
                    let kind = match m {
                        Some(0) => MoveKind::Rapid,
                        _ => MoveKind::Feed,
                    };
                    self.emit(line, kind, to, false);
                    Ok(())
                }),
        };
        if let Err((rule, text)) = done {
            self.error(line, rule, text);
            return false;
        }
        if unset {
            self.st.units = None;
            self.scale(line);
        }
        true
    }

    /// Program text after the line `end` (M2, M17 or M30) is not run, and that is an error: the
    /// file may hold a subprogram first, and its main program would be dropped in silence.
    pub(crate) fn sinumerik_after_end(&mut self, text: &str, end: usize) {
        for (i, line) in text.lines().enumerate().skip(end) {
            let b = read(line);
            if !header(line) && (!b.words.is_empty() || b.refused.is_some()) {
                let text = t("sinumerik_motion.program_text_after_m2");
                return self.error(i + 1, "after-end", text.into());
            }
        }
    }

    /// Reports a mode in which the tool tip is not at the programmed place. The move is run.
    fn shifted(&mut self, modes: &Modes, line: usize) {
        for (on, text) in [
            (modes.no_length, t("sinumerik_motion.move_after_d0_tool")),
            (modes.no_offset, t("sinumerik_motion.move_after_g500_no")),
            (
                self.st.plane != 17,
                t("sinumerik_motion.move_g18_plane_power"),
            ),
        ] {
            if on {
                self.once(line, Severity::Error, "tool-place", text.into());
            }
        }
    }

    /// The end point of a move: each named axis in its own mode, the others unchanged.
    fn sinumerik_target(&mut self, line: usize, b: &Line) -> Result<[Option<f64>; 3], String> {
        let scale = self.scale(line);
        let mut to = self.st.pos;
        for (i, (axis, at)) in AXES.iter().zip(&mut to).enumerate() {
            if self.sinumerik_absolute(b, axis) {
                self.reach.written(i, self.st.tool);
            }
            *at = match b.get(axis) {
                None => continue,
                Some(Value::Plain(v)) if self.st.absolute => Some(v * scale),
                Some(Value::Ac(v)) => Some(v * scale),
                Some(Value::Plain(v) | Value::Ic(v)) => {
                    let from = at.ok_or(tr!(
                        "sinumerik_motion.incremental_from_unknown_position",
                        axis = axis
                    ))?;
                    Some(from + v * scale)
                }
            };
        }
        Ok(to)
    }

    /// The axis has a number that counts from the zero of the work offset.
    fn sinumerik_absolute(&self, b: &Line, axis: &str) -> bool {
        match b.get(axis) {
            Some(Value::Plain(_)) => self.st.absolute,
            v => matches!(v, Some(Value::Ac(_))),
        }
    }

    fn sinumerik_arc(&mut self, line: usize, b: &Line, ccw: bool) -> Result<(), String> {
        let scale = self.scale(line);
        let from = [0, 1, 2].map(|i| {
            let centre = matches!(b.get(CENTRES[i]), Some(Value::Ac(_)));
            centre || self.sinumerik_absolute(b, AXES[i])
        });
        self.check_arc_offset(line, from)?;
        let to = self.sinumerik_target(line, b)?;
        let ([Some(sx), Some(sy), Some(sz)], [Some(ex), Some(ey), Some(ez)]) = (self.st.pos, to)
        else {
            return Err(t("sinumerik_motion.arc_from_position_not").into());
        };
        let (start, end) = ([sx, sy, sz], [ex, ey, ez]);
        // The axis that is not in the plane.
        let normal = match self.st.plane {
            17 => 2,
            18 => 1,
            _ => 0,
        };
        let turns = match b.get("TURN") {
            None => 0,
            v => whole(v)
                .filter(|t| *t <= 999)
                .ok_or(t("sinumerik_motion.turn_not_whole_number"))?,
        };
        if let Some(Value::Plain(r)) = b.get("CR") {
            if b.has("TURN") || CENTRES.iter().any(|c| b.has(c)) {
                return Err(t("sinumerik_motion.cr_turn_arc_no").into());
            }
            return self.sinumerik_cut(line, ccw, start, end, ArcBy::Radius(r * scale), 0.0);
        }
        if b.has(CENTRES[normal]) {
            return Err(tr!(
                "sinumerik_motion.not_centre_word",
                normal = CENTRES[normal],
                plane = self.st.plane
            ));
        }
        if !CENTRES.iter().any(|c| b.has(c)) {
            return Err(t("sinumerik_motion.arc_neither_cr_nor").into());
        }
        let mut centre = start;
        for (name, at) in CENTRES.iter().zip(&mut centre) {
            match b.get(name) {
                Some(Value::Plain(v) | Value::Ic(v)) => *at += v * scale,
                Some(Value::Ac(v)) => *at = v * scale,
                None => {}
            }
        }
        let closed = (0..3)
            .filter(|i| *i != normal)
            .all(|i| (end[i] - start[i]).abs() < 1e-9);
        if turns > 0 && closed {
            return Err(t("sinumerik_motion.turn_arc_ends_where").into());
        }
        self.sinumerik_cut(line, ccw, start, end, ArcBy::Centre(centre), turns as f64)
    }

    /// Checks and cuts an arc with `turns` full circles more.
    fn sinumerik_cut(
        &mut self,
        line: usize,
        ccw: bool,
        start: [f64; 3],
        end: [f64; 3],
        by: ArcBy,
        turns: f64,
    ) -> Result<(), String> {
        if let Some(mut round) = self.arc_path(line, ccw, start, end, by)? {
            more_turns(&mut round, turns);
            self.arc_cut(line, start, end, &round)?;
        }
        Ok(())
    }
}
