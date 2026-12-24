//! Canned drilling cycles (G73, G74, G76, G81 to G89) in the XY plane: the hole positions, the
//! R level and the bottom in absolute or incremental mode, sticky Z and R, G98/G99 return.
//! The pecks and dwells change no material, so each hole is cut as one feed to the bottom; the
//! holes of a tapping cycle are also noted as threads (`threads.rs`).
//! A control may run fewer of them ([`crate::dialect::Dialect::runs_cycle`]).
//! Provenance: RS-274/NGC canned cycles (NIST RS274NGC v3, public) and the dialect facts.

use crate::catalog::{f4, t, tr};
use nc_lint::token::Block;

use crate::cycle_level::Shift;
use crate::dialect::{self, Control};
use crate::interp::{Interp, MoveKind, fmt_code};
use crate::issue::Severity;
use crate::modal_groups::haas_one_shot;
use crate::reach::Frame;
use crate::words::has_axis;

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
    /// The cycle code that the words are of, its peck Q and its dwell P. Kept for grblHAL; on Haas
    /// the code only, of the last cycle that ran, until a motion or cycle code is given again
    /// ([`Interp::cycle_code`]).
    pub code: Option<i64>,
    pub q: Option<f64>,
    pub p: Option<f64>,
    /// The P word in force, which is the dwell of some cycles (#21).
    pub dwell: Option<nc_lint::token::Word>,
    /// The J in force of a tapping cycle: the speed of the way out (#21).
    pub tap_out: Option<f64>,
    /// X and Y that a block with a repeat count of 0 named and no hole used (`cycle_hold.rs`).
    pub held: [bool; 2],
    /// Where Z is in the other reading of an incremental R (`cycle_level.rs`).
    pub other: Option<f64>,
    pub shift: Shift,
}

impl Interp<'_> {
    pub(crate) fn cycle(&mut self, b: &Block, m: i64) {
        if self.st.plane != 17 {
            self.issue(
                b.line,
                Severity::Error,
                "cycle",
                tr!("cycles.outside_xy_plane_not", code = fmt_code(m)),
            );
            return;
        }
        if self.mach_refuses_cycle(b, m) {
            return;
        }
        self.unused_in_cycle(b, m);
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
        if let Some(p) = b.word('P') {
            self.st.cycle.dwell = Some(p.clone());
        }
        self.keep_tap_out(b, m);
        let shift = self.st.cycle.shift;
        self.keep_shift(b, m, scale);
        self.chip_clearing(b, m);
        let (Some(zw), Some(rw)) = (self.st.cycle.z, self.st.cycle.r) else {
            self.issue(
                b.line,
                Severity::Error,
                "cycle",
                tr!("cycles.without_none_force", code = fmt_code(m)),
            );
            return;
        };
        let modes = self.st.cycle.absolute;
        // A G91 block with neither Z nor R drills at the levels of the G90 cycle in force: the
        // example of the Haas Mill Programming Workbook p.78 (a row of holes with G91 X and L).
        // It has no cycle code after the first hole, in the block or in one before it with no hole.
        let haas = self.d.control == Control::Haas;
        let kept = haas && modes == [true; 2] && self.st.cycle.code == Some(m);
        let levels = self.st.absolute || kept;
        let mixed = self.d.control != Control::Mazak && modes != [levels; 2];
        if haas && !mixed {
            self.st.cycle.code = Some(m);
        }
        self.start_cycle();
        let initial = self.st.cycle.initial.flatten();
        if let Err(e) = self.m66_words(b, m) {
            self.issue(b.line, Severity::Error, "cycle", e);
            self.unknown_axes(b);
            return;
        }
        let repeats = match self.repeat_count(b, m) {
            Ok(n) => n,
            Err(e) => {
                self.issue(b.line, Severity::Error, "cycle", e);
                self.unknown_axes(b);
                return;
            }
        };
        // Nothing is drilled, so the levels are not checked: the next hole can give others.
        if repeats == 0 {
            self.shift_of_k0(b, shift);
            if self.l0_move(b, polar, scale) {
                return;
            }
            self.zero_count(b, scale, polar, before);
            return;
        }
        if mixed {
            let text = t("cycles.kept_from_block_other");
            self.issue(b.line, Severity::Error, "cycle", text.into());
            self.unknown_axes(b);
            return;
        }
        if repeats > MAX_REPEATS {
            self.issue(
                b.line,
                Severity::Error,
                "cycle",
                tr!(
                    "cycles.repeat_count_more_runs",
                    repeats = repeats,
                    max_repeats = MAX_REPEATS
                ),
            );
            return;
        }
        if repeats > 1 && self.st.absolute {
            self.issue(
                b.line,
                Severity::Warning,
                "cycle",
                t("cycles.repeat_count_absolute_mode").into(),
            );
        }
        // In G91 R counts from where the tool is, in this frame, or from the first Z.
        let here = (!levels && self.r_from_here()).then_some(self.reach.at);
        // R and the bottom: absolute levels, or R from a start level and Z from R (G91).
        let (r, bottom) = if levels {
            self.st.cycle.other = None;
            (rw, zw)
        } else {
            let Some(init) = self.r_base(b.line, initial, rw) else {
                self.issue(
                    b.line,
                    Severity::Error,
                    "cycle",
                    t("cycles.incremental_cycle_from_not").into(),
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
                tr!("cycles.bottom_above", bottom = f4(bottom), r = f4(r)),
            );
            return;
        }
        if self.held_xy_fault(b) {
            return;
        }
        self.zero_place_open();
        let tapping = dialect::tapping_codes(self.d.control).contains(&m);
        // Rigid tapping (G84.2, G84.3) gears Z to the spindle (Mach4 p.67), so it feeds out too.
        let feed_out = matches!(m, 740 | 840 | 842 | 843 | 850 | 890);
        for _ in 0..repeats {
            let xy = self.cycle_xy(b, polar, scale);
            let (Some(x), Some(y)) = (xy[0], xy[1]) else {
                self.issue(
                    b.line,
                    Severity::Error,
                    "cycle",
                    t("cycles.hole_xy_not_known").into(),
                );
                return;
            };
            // Below R: first up to R (RS-274/NGC preliminary move).
            if let Some(z) = self.st.pos[2]
                && z < r
            {
                if self.d.control == Control::Mazak {
                    let text = t("cycles.cycle_starts_below_no");
                    self.once(b.line, Severity::Error, "cycle", text.into());
                }
                self.reach_levels(initial, levels, here.as_ref());
                self.emit(
                    b.line,
                    MoveKind::Rapid,
                    [self.st.pos[0], self.st.pos[1], Some(r)],
                    true,
                );
            }
            self.cycle_xy_written(b, polar.is_some());
            let z_now = self.st.pos[2];
            self.emit(b.line, MoveKind::Rapid, [Some(x), Some(y), z_now], true);
            self.reach_levels(initial, levels, here.as_ref());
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
            self.note_hole(b.line, m);
            self.bore_shift(b.line, m, [x, y]);
            let back = if self.st.retract_r {
                Some(r)
            } else if self.d.g98_higher_of_initial_and_r {
                initial.map(|i| i.max(r))
            } else {
                initial
            };
            if (levels || here.is_some())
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
        self.other_levels(b.line, initial, zw);
    }

    /// A cycle code is given: on Haas a hole in G91 then needs its own Z and R.
    pub(crate) fn cycle_code(&mut self, g: i64) {
        self.st.motion = Some(g);
        if self.d.control == Control::Haas {
            self.st.cycle.code = None;
        }
    }

    /// An R in a Haas block that drills no hole is the R of the next holes, in the mode that it is
    /// given in, and the row of the Workbook (p.78) ends there. The R of G68 and of M19 is an angle;
    /// beside a one-shot code no fact says whose it is, so it only ends the row.
    pub(crate) fn haas_lone_r(&mut self, b: &Block, gs: &[i64]) {
        let one_shot = haas_one_shot(gs);
        let angle = gs.contains(&680) || b.has_code(('M', 190));
        if self.d.control != Control::Haas || angle || (has_axis(b) && !one_shot) {
            return;
        }
        let Some(r) = b.word('R').and_then(|w| w.value) else {
            return;
        };
        self.st.cycle.code = None;
        if !one_shot && self.st.cycle.r.is_some() {
            self.st.cycle.r = Some(r * self.scale(b.line));
            self.st.cycle.absolute[1] = self.st.absolute;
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
    /// false, G91) as distances from where the tool was (`here`) or from the Z that the cycle
    /// started from.
    fn reach_levels(&mut self, initial: Option<f64>, levels: bool, here: Option<&Frame>) {
        if levels {
            self.reach.written(2, self.st.tool);
        } else if let Some(start) = here {
            self.reach.count_from(start);
        } else if let Some(z) = initial {
            let z = self.placed_z(z);
            self.reach.count_from_initial(z);
        }
    }
}
