//! The moves of a SINUMERIK block (#5): straight moves and arcs with a centre (`I=AC()` too), `CR=`
//! or `TURN=`, and the moves to a machine position. What no fact covers is an error, not a guess.
//! Provenance: ncfacts claims (data/ncfacts/sinumerik-828d-mill.jsonl, page-checked), in our own
//! words; the pages are in `sinumerik.rs`.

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
        if !has_arc_word(b) && !AXES.iter().any(|a| b.has(a)) {
            return true;
        }
        let arc = matches!(self.st.motion, Some(20 | 30));
        let incremental = AXES.iter().any(|a| match b.get(a) {
            Some(Value::Plain(_)) => !self.st.absolute,
            v => matches!(v, Some(Value::Ic(_))),
        });
        let refused = if does.dwell {
            let text = "axis or centre words in a dwell block (G4)";
            Some(("not-simulated", text))
        } else if does.tool_change {
            let text = "axis or centre words beside M6: no fact gives their order";
            Some(("tool-change", text))
        } else if self.st.motion.is_none() {
            Some(("no-motion-mode", "axis words with no motion mode in force"))
        } else if has_arc_word(b) && !arc {
            Some(("arc", "I, J, K, CR or TURN outside an arc"))
        } else if does.machine && (arc || incremental) {
            let text = "an arc or an incremental move with G53, G153 or SUPA";
            Some(("not-simulated", text))
        } else {
            None
        };
        if let Some((rule, text)) = refused {
            self.error(line, rule, format!("{text}: the move is not simulated"));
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
                        let text = format!("the end is more than {MAX_COORD_MM} mm from zero: the block is not simulated");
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
                let text = "program text after M2, M17 or M30: not run";
                return self.error(i + 1, "after-end", text.into());
            }
        }
    }

    /// Reports a mode in which the tool tip is not at the programmed place. The move is run.
    fn shifted(&mut self, modes: &Modes, line: usize) {
        for (on, text) in [
            (
                modes.no_length,
                "a move after D0: the tool length is not applied, so the tool tip is not at the programmed place",
            ),
            (
                modes.no_offset,
                "a move after G500: no work offset is applied, so the tool is not at the programmed place of the part",
            ),
            (
                self.st.plane != 17,
                "a move in G18 (the plane at power-on) or G19: the control applies the tool length along Y or X there, unless a setting keeps it along Z; gcode-sim took Z",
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
        for (axis, at) in AXES.iter().zip(&mut to) {
            *at = match b.get(axis) {
                None => continue,
                Some(Value::Plain(v)) if self.st.absolute => Some(v * scale),
                Some(Value::Ac(v)) => Some(v * scale),
                Some(Value::Plain(v) | Value::Ic(v)) => {
                    let from = at.ok_or(format!("incremental {axis} from an unknown position"))?;
                    Some(from + v * scale)
                }
            };
        }
        Ok(to)
    }

    fn sinumerik_arc(&mut self, line: usize, b: &Line, ccw: bool) -> Result<(), String> {
        let scale = self.scale(line);
        let to = self.sinumerik_target(line, b)?;
        let ([Some(sx), Some(sy), Some(sz)], [Some(ex), Some(ey), Some(ez)]) = (self.st.pos, to)
        else {
            return Err("arc from or to a position that is not known".into());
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
                .ok_or("TURN is not a whole number from 0 to 999")?,
        };
        if let Some(Value::Plain(r)) = b.get("CR") {
            if b.has("TURN") || CENTRES.iter().any(|c| b.has(c)) {
                return Err("CR with I, J, K or TURN in one arc: no fact covers it".into());
            }
            return self.sinumerik_cut(line, ccw, start, end, ArcBy::Radius(r * scale), 0.0);
        }
        if b.has(CENTRES[normal]) {
            return Err(format!(
                "{} is not a centre word of G{}",
                CENTRES[normal], self.st.plane
            ));
        }
        if !CENTRES.iter().any(|c| b.has(c)) {
            return Err("arc with neither CR nor a centre word".into());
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
            return Err(
                "TURN on an arc that ends where it starts: no fact says if the last circle is added"
                    .into(),
            );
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
