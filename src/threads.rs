//! Threads as the program gives them (#16): each hole of a tapping cycle (G74, G84, FANUC G84.2 and G84.3) or of LinuxCNC
//! G33.1 rigid tapping, with its pitch from F and S (or the lead word), and each helix in the XY
//! plane, which a thread mill cuts. `thread_check.rs` compares them with the tool and the hole.
//! Provenance: our own code; the control facts are ncfacts claims, cited where they are used.

use std::f64::consts::TAU;
use std::ops::Range;

use nc_lint::token::Block;

use crate::cycles::CycleState;
use crate::dialect::Control;
use crate::interp::{Interp, MoveKind};
use crate::issue::{Severity, Units};
use crate::spindle::Spindle;
use crate::words::has_axis;

/// A pitch is the tool's when it differs by at most this part of the tool's pitch: our own bound,
/// wide enough for an F rounded to a whole number at usual speeds.
pub const PITCH_TOL: f64 = 0.01;
/// Arcs with centres and radii this near (mm) are one helix: posts round I and J.
pub(crate) const SAME_AXIS_MM: f64 = 0.01;

/// One hole that a tapping code threads. All lengths in mm.
#[derive(Debug, Clone, PartialEq)]
pub struct Tapped {
    pub line: usize,
    /// `G74`, `G84`, `G84.2`, `G84.3` or `G33.1`.
    pub code: &'static str,
    pub at: [f64; 2],
    /// Where the synchronized feed starts, and its bottom.
    pub top: f64,
    pub bottom: f64,
    /// `None` when the program does not give it (no F or no S in force, G93 or G96).
    pub pitch: Option<f64>,
    /// The feed down and the feed up, in `Program::moves`.
    pub moves: Range<usize>,
}

/// One arc of a helix.
#[derive(Debug, Clone, PartialEq)]
pub struct Arc {
    pub line: usize,
    /// Both without a sign.
    pub turn: f64,
    pub rise: f64,
    /// The end of its moves, in `Program::moves`.
    pub end: usize,
}

/// One helix in the XY plane, its arcs joined. They can differ in pitch, and can be flat. All lengths in mm.
#[derive(Debug, Clone, PartialEq)]
pub struct Helix {
    pub line: usize,
    pub tool: Option<u32>,
    pub centre: [f64; 2],
    pub radius: f64,
    /// Z at its start and at its end.
    pub z: [f64; 2],
    /// The angle it turns through (radians), positive counter-clockwise.
    pub turn: f64,
    pub moves: Range<usize>,
    pub arcs: Vec<Arc>,
    /// How far a rise can be off because the program rounds Z: one unit of the third decimal in mm,
    /// of the fourth in inch.
    pub round: f64,
}

impl Helix {
    /// The mean pitch of the arcs that are not flat (0 when all are).
    pub fn pitch(&self) -> f64 {
        let turn = self.rising_turn();
        if turn > 0.0 {
            (self.z[1] - self.z[0]).abs() * TAU / turn
        } else {
            0.0
        }
    }

    /// The angle (radians) that the arcs turn through while they move in Z.
    pub fn rising_turn(&self) -> f64 {
        let rising = self.arcs.iter().filter(|a| a.rise > 0.0);
        rising.map(|a| a.turn).sum()
    }

    /// It makes a full turn while it moves in Z.
    pub(crate) fn full(&self) -> bool {
        self.rising_turn() >= TAU - 1e-6
    }

    /// `next` goes on where this helix ends, about the same axis and not back in Z. The pitch may
    /// change: each arc is checked by itself.
    fn goes_on(&self, next: &Helix) -> bool {
        let near = |a: f64, b: f64| (a - b).abs() <= SAME_AXIS_MM;
        self.tool == next.tool
            && self.moves.end == next.moves.start
            && near(self.centre[0], next.centre[0])
            && near(self.centre[1], next.centre[1])
            && near(self.radius, next.radius)
            && self.turn.signum() == next.turn.signum()
            && (self.z[1] - self.z[0]) * (next.z[1] - next.z[0]) >= 0.0
    }
}

/// The pitch `given` is the tool's pitch `want`, within [`PITCH_TOL`] of `want`.
pub fn same_pitch(given: f64, want: f64) -> bool {
    // The last term is for the rounding of F over S, far below any real difference.
    (given - want).abs() <= PITCH_TOL * want + 1e-9
}

/// An arc through `turn` that goes `rise` in Z has the pitch `want`. Less than a full turn may also
/// be off by `round`: its rise is so small that the last decimal of Z can be more than 1% of it.
pub(crate) fn rises_at(want: f64, rise: f64, turn: f64, round: f64) -> bool {
    let expected = want * turn / TAU;
    let slack = if turn >= TAU - 1e-6 { 0.0 } else { round };
    (rise - expected).abs() <= (PITCH_TOL * expected).max(slack) + 1e-9
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
enum FeedMode {
    #[default]
    PerMinute,
    PerTurn,
    InverseTime,
}

/// The feed and the spindle speed in force, for the pitch of a tapped hole.
#[derive(Debug, Clone, Default)]
pub(crate) struct Rates {
    /// F as written, with the unit in force when it was read.
    feed: Option<(f64, Option<Units>)>,
    speed: Option<f64>,
    mode: FeedMode,
    /// G96: S is a surface speed, so the turns per minute are not known.
    surface_speed: bool,
    /// FANUC M29 is in force: G74 and G84 turn the spindle themselves, with no M3 or M4 (FANUC
    /// America D74F-0210-PB11/02.1 p.189).
    rigid: bool,
    /// The G74 or G84 in force began or went on with M29. M5 and M6 do not end it.
    rigid_cycle: bool,
    /// No M3 or M4 since the last M6. M6 stops the spindle (LinuxCNC p.606 and p.979, Haas 96-8210
    /// p.471). The facts of the other controls do not say it, and nothing there says that it turns.
    pub(crate) after_change: bool,
    /// The S and the stops, for every cut (`spindle.rs`).
    pub(crate) spindle: Spindle,
}

impl Rates {
    /// An S above 0 is in force: with S0 the spindle stands still, also after M3 (LinuxCNC p.979 and
    /// p.995, PathPilot 1100MX programming p.20).
    pub(crate) fn has_speed(&self) -> bool {
        self.speed.is_some_and(|s| s > 0.0)
    }
}

impl Interp<'_> {
    /// Notes the F, S and feed mode of a block. A new feed mode needs a new F (LinuxCNC p.975), so
    /// the old one is dropped on every control: the pitch is then not known, never wrong.
    pub(crate) fn note_rates(&mut self, b: &Block) {
        let units = self.st.units;
        let s = self.speed_word(b);
        let r = &mut self.st.rates;
        // G80, or a code of group 01, cancels the cycle, and with rigid tapping its S (FANUC
        // B-64694EN-2/01 p.80 and p.89). So does a cycle that does not tap: it takes the place of the
        // G74 or G84 (group 09, p.29). The next cycle is rigid only with a new M29.
        let ends = |c: (char, i64)| {
            matches!(
                c.1,
                0 | 10 | 20 | 30 | 730 | 760 | 800..=830 | 850..=890
            )
        };
        let taps = matches!(self.st.motion, Some(740 | 840));
        r.rigid_cycle = taps && (r.rigid || r.rigid_cycle);
        if r.rigid_cycle && b.codes('G').any(ends) {
            (r.rigid, r.rigid_cycle) = (false, false);
            r.speed = Some(0.0);
            r.spindle.clear_speed();
        }
        for (_, g) in b.codes('G') {
            let mode = match g {
                930 => FeedMode::InverseTime,
                940 => FeedMode::PerMinute,
                950 => FeedMode::PerTurn,
                960 | 970 => {
                    r.surface_speed = g == 960;
                    r.speed = None;
                    continue;
                }
                800 => {
                    r.rigid = false;
                    continue;
                }
                _ => continue,
            };
            if mode != r.mode {
                r.mode = mode;
                r.feed = None;
            }
        }
        // In one block the tool change comes before M3 and M4 (LinuxCNC p.927).
        if b.codes('M').any(|c| c.1 == 60) {
            (r.after_change, r.rigid) = (true, false);
        }
        for (_, m) in b.codes('M') {
            match m {
                30 | 40 => r.after_change = false,
                290 if self.d.control == Control::Fanuc => r.rigid = true,
                50 => r.rigid = false,
                _ => {}
            }
        }
        if let Some(f) = b.word('F').and_then(|w| w.value) {
            r.feed = Some((f, units));
        }
        if s.is_some() {
            r.speed = s;
        }
        let has = |m: i64| b.has_code(('M', m));
        let start = has(30) || has(40);
        (r.spindle).note(self.d.control, b.line, s, has(60), start);
        self.spindle_order(b, start);
    }

    /// The pitch (mm) that a block of a tapping cycle cuts: F over S in feed per minute (LinuxCNC p.972,
    /// Haas Mill Programming Workbook 2015 p.88 and p.89), F itself in feed per turn (FANUC America
    /// p.187), or on Centroid the thread lead Q of rigid tapping (CNC12 mill manual p.259). On Mazak
    /// F is a feed or the pitch, by H and a parameter (H740PB0041E p.208, p.216, p.220 and p.221), and
    /// a parameter sets G94 or G95 at power-on (p.34). Only after a G95 is F the pitch in each case.
    fn cycle_pitch(&mut self, b: &Block) -> Option<f64> {
        let scale = self.scale(b.line);
        let lead = b.word('Q').and_then(|w| w.value);
        let pitch = if let (Control::Centroid, Some(q)) = (self.d.control, lead) {
            q * scale
        } else {
            let r = &self.st.rates;
            let (f, units) = r.feed?;
            let f = f * units.map_or(scale, |u| u.scale());
            match r.mode {
                FeedMode::PerTurn => f,
                _ if self.d.control == Control::Mazak => return None,
                FeedMode::PerMinute if !r.surface_speed => f / r.speed?,
                _ => return None,
            }
        };
        (pitch.is_finite() && pitch > 0.0).then_some(pitch)
    }

    /// The feed down from `top` to `bottom` and back up, for a hole of a tapping cycle: noted as a
    /// thread when both moves are in the program's moves.
    pub(crate) fn tap_cycle(&mut self, b: &Block, m: i64, at: [f64; 2], top: f64, bottom: f64) {
        let code = match m {
            740 => "G74",
            842 => "G84.2",
            843 => "G84.3",
            _ => "G84",
        };
        let pitch = self.cycle_pitch(b);
        let before = (self.st.spindle_on, self.st.rates.clone());
        if self.st.rates.rigid {
            self.st.rates.spindle.start();
            (self.st.spindle_on, self.st.rates.after_change) = (true, false);
        }
        self.tap(b.line, code, at, [top, bottom], pitch);
        (self.st.spindle_on, self.st.rates) = before;
    }

    fn tap(
        &mut self,
        line: usize,
        code: &'static str,
        at: [f64; 2],
        [top, bottom]: [f64; 2],
        pitch: Option<f64>,
    ) {
        let first = self.out.moves.len();
        for z in [bottom, top] {
            let to = [Some(at[0]), Some(at[1]), Some(z)];
            self.emit(line, MoveKind::Feed, to, true);
        }
        // Where the transform in force puts the hole, as it does the moves.
        if let [down, up] = &self.out.moves[first..] {
            let hole = Tapped {
                line,
                code,
                at: [down.to[0], down.to[1]],
                top: up.to[2],
                bottom: down.to[2],
                pitch,
                moves: first..first + 2,
            };
            self.out.tapped.push(hole);
        }
    }

    /// G33.1, rigid tapping (LinuxCNC p.947 and p.948): a synchronized feed to the end point at the
    /// pitch K, then back to where it started. Only a tap straight down is run. No fact says
    /// whether G33.1 stays in force, so a later block with axis words and no motion code is an
    /// error, not a second tap.
    pub(crate) fn rigid_tap(&mut self, b: &Block) {
        self.st.cycle = CycleState::default();
        if let Err(why) = self.rigid_tap_inner(b) {
            self.issue(b.line, Severity::Error, "rigid-tap", why);
            self.unknown_axes(b);
        }
    }

    /// G33.1 with another motion code, or a move to a machine position, in its block: an error, and
    /// true. A block may hold one G code of a modal group (LinuxCNC p.920, PathPilot 1100MX
    /// programming p.4), and only one of the two motions could be run here.
    pub(crate) fn rigid_tap_clash(&mut self, b: &Block, gs: &[i64]) -> bool {
        let motion = |g: &&i64| {
            matches!(
                **g,
                0 | 10 | 20 | 30 | 280 | 300 | 331 | 530 | 730 | 740 | 760 | 800..=890
            )
        };
        if !self.d.linuxcnc_family() || !gs.contains(&331) || gs.iter().filter(motion).count() < 2 {
            return false;
        }
        self.st.cycle = CycleState::default();
        let text = "G33.1 with another motion code in its block: not simulated; write one of them";
        self.issue(b.line, Severity::Error, "rigid-tap", text.into());
        self.unknown_axes(b);
        true
    }

    fn rigid_tap_inner(&mut self, b: &Block) -> Result<(), String> {
        if !b.codes('G').any(|c| c.1 == 331) {
            return Err(
                "axis words after G33.1 with no motion code: not simulated; write the motion code"
                    .into(),
            );
        }
        if !has_axis(b) {
            return Err("G33.1 with no axis word: the control refuses it".into());
        }
        let scale = self.scale(b.line);
        let pitch = b.word('K').and_then(|w| w.value).map(|k| k * scale);
        let pitch = pitch
            .filter(|k| *k > 0.0)
            .ok_or("G33.1 without a pitch K above 0")?;
        let to = self.target(b)?;
        let ([Some(x), Some(y), Some(top)], [Some(tx), Some(ty), Some(bottom)]) = (self.st.pos, to)
        else {
            return Err("G33.1 from or to a position that is not known".into());
        };
        if (tx - x).abs() > 1e-9 || (ty - y).abs() > 1e-9 {
            return Err(
                "G33.1 with X or Y taps at an angle: not simulated; move X and Y before it".into(),
            );
        }
        if bottom >= top {
            return Err("G33.1 that does not go down: not simulated".into());
        }
        self.tap(b.line, "G33.1", [x, y], [top, bottom], Some(pitch));
        Ok(())
    }

    /// Notes an arc of the XY plane where cutter compensation or a transform puts it: the moves
    /// from `first` on. It is joined to the one before it when it goes on from there.
    pub(crate) fn note_helix(&mut self, first: usize, centre: [f64; 2], radius: f64, turn: f64) {
        let moves = first..self.out.moves.len();
        let (Some(start), Some(end)) = (self.out.moves.get(first), self.out.moves.last()) else {
            return;
        };
        let inch = self.st.units.is_some_and(|u| u.scale() > 1.0);
        let unit = if inch { 0.000_1 * 25.4 } else { 0.001 };
        let mut h = Helix {
            line: start.line,
            tool: start.tool,
            centre,
            radius,
            z: [start.from[2].unwrap_or(end.to[2]), end.to[2]],
            turn,
            moves,
            arcs: Vec::new(),
            round: unit * self.st.transform.factors()[2],
        };
        h.arcs = vec![Arc {
            line: h.line,
            turn: h.turn.abs(),
            rise: (h.z[1] - h.z[0]).abs(),
            end: h.moves.end,
        }];
        match self.out.helices.last_mut() {
            Some(last) if last.goes_on(&h) => {
                last.z[1] = h.z[1];
                last.turn += h.turn;
                last.moves.end = h.moves.end;
                last.arcs.append(&mut h.arcs);
            }
            _ => self.out.helices.push(h),
        }
    }
}
