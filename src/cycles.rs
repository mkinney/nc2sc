//! Canned drilling cycles (G73, G74, G76, G81 to G89) in the XY plane: the hole positions, the
//! R level and the bottom in absolute or incremental mode, sticky Z and R, G98/G99 return.
//! The pecks and dwells change no material, so each hole is cut as one feed to the bottom; the
//! holes of a tapping cycle are also noted as threads (`threads.rs`).
//! A control may run fewer of them ([`crate::dialect::Dialect::runs_cycle`]).
//! Provenance: RS-274/NGC canned cycles (NIST RS274NGC v3, public) and the dialect facts.

use nc_lint::token::Block;

use crate::dialect::{self, Control};
use crate::interp::{Interp, MoveKind, fmt_code};
use crate::issue::Severity;

/// Most holes one cycle block may repeat (a bound on the run time, not a control limit).
const MAX_REPEATS: usize = 10_000;

/// The words of the cycle in force.
#[derive(Debug, Clone, Default)]
pub(crate) struct CycleState {
    /// Z before the first hole of the cycle (`Some(None)`: above the stock, not known).
    pub initial: Option<Option<f64>>,
    pub z: Option<f64>,
    pub r: Option<f64>,
    /// Z and R were given in G90. Not kept for Mazak, which has its own check (`mazak.rs`).
    pub absolute: [bool; 2],
    /// The cycle code that the words are of, its peck Q and its dwell P. Kept for grblHAL only.
    pub code: Option<i64>,
    pub q: Option<f64>,
    pub p: Option<f64>,
}

impl Interp<'_> {
    pub(crate) fn cycle(&mut self, b: &Block, m: i64) {
        if self.st.plane != 17 {
            self.issue(
                b.line,
                Severity::Error,
                "cycle",
                format!("G{} outside the XY plane not simulated", fmt_code(m)),
            );
            return;
        }
        if self.mach_refuses_cycle(b, m) {
            return;
        }
        let scale = self.scale(b.line);
        let before = self.st.transform;
        let polar = match self
            .settle_loose(b, true, false)
            .and_then(|()| self.polar_xy(b, scale))
        {
            Ok(xy) => xy,
            Err(e) => {
                self.issue(b.line, Severity::Error, "cycle", e);
                (0..3).for_each(|axis| self.forget(axis));
                return;
            }
        };
        let word = |l: char| b.word(l).and_then(|w| w.value);
        if let Some(fault) = self.hal_cycle_fault(b, m) {
            self.issue(b.line, Severity::Error, "cycle", fault);
            self.unknown_axes(b);
            return;
        }
        if let Some(z) = word('Z') {
            self.st.cycle.z = Some(z * scale);
            self.st.cycle.absolute[0] = self.st.absolute;
        }
        if let Some(r) = word('R') {
            self.st.cycle.r = Some(r * scale);
            self.st.cycle.absolute[1] = self.st.absolute;
        }
        let (Some(zw), Some(rw)) = (self.st.cycle.z, self.st.cycle.r) else {
            self.issue(
                b.line,
                Severity::Error,
                "cycle",
                format!("G{} without Z or R (none in force)", fmt_code(m)),
            );
            return;
        };
        let modes = self.st.cycle.absolute;
        // A G91 block with neither Z nor R drills at the levels of the G90 cycle in force: the
        // example of the Haas Mill Programming Workbook p.78 (a row of holes with G91 X and L).
        let kept = self.d.control == Control::Haas && modes == [true; 2] && !b.has_code(('G', m));
        let levels = self.st.absolute || kept;
        if self.d.control != Control::Mazak && modes != [levels; 2] {
            let text = "Z or R kept from a block in the other of G90 and G91: no fact says how it is read; give both again";
            self.issue(b.line, Severity::Error, "cycle", text.into());
            self.unknown_axes(b);
            return;
        }
        self.start_cycle();
        let initial = self.st.cycle.initial.flatten();
        // The repeat count is K on FANUC (0i-F Plus MC manual p.48), L on the others
        // (LinuxCNC p.966, Haas NGC p.412, Mazak MATRIX EIA/ISO p.202, Mach3 p.130, Mach4 p.59; no fact yet for Tormach and Centroid); Haas K on G83
        // is a peck depth.
        let rep = if self.d.control == Control::Fanuc {
            word('K').or(word('L'))
        } else {
            word('L')
        };
        // grblHAL's own document marks its L as uncertain (p.12).
        if self.d.control == Control::GrblHal && rep.is_some_and(|l| l != 1.0) {
            let text =
                "L (repeat) in a cycle not simulated: the grblHAL document is not sure of it";
            self.issue(b.line, Severity::Error, "cycle", text.into());
            self.unknown_axes(b);
            return;
        }
        let repeats = match rep {
            Some(l) if l >= 0.0 => l.round() as usize,
            Some(_) => 0,
            None => 1,
        };
        if repeats > MAX_REPEATS {
            self.issue(
                b.line,
                Severity::Error,
                "cycle",
                format!("a repeat count of {repeats} is more than gcode-sim runs ({MAX_REPEATS})"),
            );
            return;
        }
        if repeats > 1 && self.st.absolute {
            self.issue(
                b.line,
                Severity::Warning,
                "cycle",
                "a repeat count in absolute mode drills the same hole again".into(),
            );
        }
        // R and the bottom: absolute levels, or R from the start level and Z from R (G91).
        let (r, bottom) = if levels {
            (rw, zw)
        } else {
            let Some(init) = initial else {
                self.issue(
                    b.line,
                    Severity::Error,
                    "cycle",
                    "incremental cycle from a Z that is not known".into(),
                );
                return;
            };
            (init + rw, init + rw + zw)
        };
        if bottom > r {
            self.issue(
                b.line,
                Severity::Error,
                "cycle",
                format!("the bottom ({bottom:.4} mm) is above R ({r:.4} mm)"),
            );
            return;
        }
        if repeats == 0 {
            // Nothing moves, so the next move is still the first one after a transform.
            self.st.transform = before;
            return;
        }
        let tapping = dialect::tapping_codes(self.d.control).contains(&m);
        // Rigid tapping (G84.2, G84.3) gears Z to the spindle (Mach4 p.67), so it feeds out too.
        let feed_out = matches!(m, 740 | 840 | 842 | 843 | 850 | 890);
        for _ in 0..repeats {
            let mut xy = [self.st.pos[0], self.st.pos[1]];
            for (i, l) in ['X', 'Y'].into_iter().enumerate() {
                if let Some(p) = polar {
                    xy[i] = Some(p[i]);
                } else if let Some(v) = word(l) {
                    xy[i] = if self.st.absolute {
                        Some(v * scale)
                    } else {
                        xy[i].map(|p| p + v * scale)
                    };
                }
            }
            let (Some(x), Some(y)) = (xy[0], xy[1]) else {
                self.issue(
                    b.line,
                    Severity::Error,
                    "cycle",
                    "hole at an XY that is not known".into(),
                );
                return;
            };
            // Below R: first up to R (RS-274/NGC preliminary move).
            if let Some(z) = self.st.pos[2]
                && z < r
            {
                if self.d.control == Control::Mazak {
                    let text = "the cycle starts below R: no fact says that this control first goes up to R";
                    self.once(b.line, Severity::Error, "cycle", text.into());
                }
                self.reach_levels(initial, levels);
                self.emit(
                    b.line,
                    MoveKind::Rapid,
                    [self.st.pos[0], self.st.pos[1], Some(r)],
                    true,
                );
            }
            if self.st.absolute {
                for (axis, l) in ['X', 'Y'].into_iter().enumerate() {
                    // In polar coordinates X or Y gives both.
                    if polar.is_some() || b.has(l) {
                        self.reach.written(axis, self.st.tool);
                    }
                }
            }
            let z_now = self.st.pos[2];
            self.emit(b.line, MoveKind::Rapid, [Some(x), Some(y), z_now], true);
            self.reach_levels(initial, levels);
            self.emit(b.line, MoveKind::Rapid, [Some(x), Some(y), Some(r)], true);
            if tapping {
                self.tap_cycle(b, m, [x, y], r, bottom);
            } else {
                let kind = if feed_out {
                    MoveKind::Feed
                } else {
                    MoveKind::Rapid
                };
                let down = [Some(x), Some(y), Some(bottom)];
                self.emit(b.line, MoveKind::Feed, down, true);
                self.emit(b.line, kind, [Some(x), Some(y), Some(r)], true);
            }
            let back = if self.st.retract_r {
                Some(r)
            } else if self.d.g98_higher_of_initial_and_r {
                initial.map(|i| i.max(r))
            } else {
                initial
            };
            if levels
                && !self.st.retract_r
                && let Some(back) = back
            {
                let higher = self.d.g98_higher_of_initial_and_r;
                let (r, back) = (self.placed_z(r), self.placed_z(back));
                self.reach.returns(r, back, higher);
            }
            if back != Some(r) {
                self.emit(b.line, MoveKind::Rapid, [Some(x), Some(y), back], true);
            } else {
                // The same number, but it can be one of another work offset.
                let at = self.st.transform.apply([Some(x), Some(y), back]);
                self.reach.see(b.line, at);
            }
        }
    }

    /// Keeps the Z that the cycle in force starts from, when none is kept yet.
    pub(crate) fn start_cycle(&mut self) {
        if self.st.cycle.initial.is_none() {
            self.st.cycle.initial = Some(self.st.pos[2]);
            let placed = self.st.transform.apply(self.st.pos);
            self.reach.cycle_starts(placed[2]);
        }
    }

    /// Where the transform in force puts a programmed Z: the travel check has places only.
    fn placed_z(&self, z: f64) -> f64 {
        let at = self.st.transform.apply([None, None, Some(z)]);
        at[2].unwrap_or(z)
    }

    /// The travel check takes R and the bottom as levels of the work offset in force, or (`levels` is
    /// false, G91) as distances from the Z that the cycle started from.
    fn reach_levels(&mut self, initial: Option<f64>, levels: bool) {
        if levels {
            self.reach.written(2, self.st.tool);
        } else if let Some(z) = initial {
            let z = self.placed_z(z);
            self.reach.count_from_initial(z);
        }
    }
}
