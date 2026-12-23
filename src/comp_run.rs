//! Cutter compensation in the interpreter (G40, G41 and G42 in G17): the lead-in, one move of
//! lookahead, the lead-out, and one error for each case that is not followed.
//! Provenance: what the controls do, from ncfacts in our own words (the manual page is beside each
//! rule; the manuals are named in `dialect.rs`); the geometry is `comp.rs`. Our own code (#1).

use nc_lint::token::Block;

use crate::comp::{Joint, P2, Path, Side, dist, joint};
use crate::comp_words::{NO_MOVE, Own, VECTOR, short};
use crate::dialect::Control;
use crate::interp::{Interp, MoveKind};
use crate::issue::Severity;
use crate::motion::MAX_COORD_MM;
use crate::reach::Frame;
use crate::words::has_centre;

type Pos = [Option<f64>; 3];

/// The compensation state of a run.
#[derive(Debug, Clone, Default)]
pub(crate) struct CompState {
    mode: Mode,
    /// The number that the D word of G41/G42 named (or the loaded tool).
    d: u32,
    /// After G40: where the tool centre is, and the radius it was offset by, until the next move
    /// (the lead-out) starts there. With what the programmed end was written with.
    leaving: Option<(Pos, f64, Frame)>,
}

impl CompState {
    /// On or refused, or before the move after G40.
    pub fn engaged(&self) -> bool {
        !matches!(self.mode, Mode::Off) || self.leaving.is_some()
    }
}

#[derive(Debug, Clone, Default)]
enum Mode {
    #[default]
    Off,
    /// `D0`, where no offset starts at all (Haas p.252, FANUC p.129): the tool follows the
    /// programmed path, and no rule of an offset holds. A D whose radius is zero is `On` instead.
    Zero,
    /// On, and refused with an error: the path is simulated as programmed until G40.
    Failed,
    On(Box<Active>),
}

#[derive(Debug, Clone)]
struct Active {
    side: Side,
    r: f64,
    /// Where the tool centre is. `Interp::st.pos` stays the programmed position.
    tool: Pos,
    /// The last move: it is cut when the next one shows where it ends.
    held: Option<Held>,
}

#[derive(Debug, Clone)]
struct Held {
    line: usize,
    kind: MoveKind,
    /// The move as programmed.
    path: Path,
    /// Its offset and the parameter where the tool enters it; `None` for the lead-in.
    off: Option<(Path, f64)>,
    /// The programmed Z at its end.
    z: Option<f64>,
    own: Own,
}

/// The smallest part of an offset element (as its parameter) that the tool must still travel.
const LEFT: f64 = 1e-9;

impl Interp<'_> {
    /// G41 (`left`) or G42.
    pub(crate) fn comp_on(&mut self, b: &Block, left: bool) {
        let never = match self.d.control {
            Control::GrblHal => Some("it needs a plugin on grblHAL"), // p.9
            Control::Mach3 | Control::Mach4 => return self.mach_no_comp(b),
            // No one checked the rules here against the facts of this control (#7).
            Control::Mazak => Some("gcode-sim does not follow it on this control (mazak)"),
            _ => None,
        };
        if let Some(why) = never {
            return self.comp_fail(b.line, why.into());
        }
        // An alarm on LinuxCNC (p.951) and PathPilot (KB 1100MX p.12). FANUC moves the tool
        // (B-64694EN-2/01 p.138) and Centroid changes side (p.247): not followed.
        if self.comp.engaged() {
            let why = "G41 or G42 while compensation is on, or before the move after G40";
            return self.comp_fail(b.line, why.into());
        }
        let side = if left { Side::Left } else { Side::Right };
        match self.comp_radius(b) {
            // D0 only. A tool whose compensation radius is zero does start an offset (FANUC
            // p.129) and keeps every rule: engaging on an arc is PS0034 (B-64697EN/01 p.411).
            Ok(None) => (self.comp.d, self.comp.mode) = (0, Mode::Zero),
            Ok(_) if self.comp_lacks_move(b) => self.comp_fail(b.line, NO_MOVE.into()),
            Ok(Some((d, r))) => {
                self.comp.d = d;
                let (tool, held) = ([None; 3], None);
                self.comp.mode = Mode::On(Box::new(Active {
                    side,
                    r,
                    tool,
                    held,
                }));
            }
            Err(e) => self.comp_fail(b.line, e),
        }
    }

    /// The error `cutter-comp`. What waits is moved as programmed, and so is the path until G40.
    pub(crate) fn comp_fail(&mut self, line: usize, why: String) {
        let text = format!(
            "cutter compensation (G41/G42) is not applied: {why}; the path is simulated as programmed"
        );
        self.issue(line, Severity::Error, "cutter-comp", text);
        match std::mem::take(&mut self.comp.mode) {
            Mode::Off => {}
            Mode::On(mut act) => {
                if let Some(h) = act.held.take() {
                    self.comp_go(&mut act, &h, &h.path, (0.0, 1.0), h.path.end());
                }
                self.comp.mode = Mode::Failed;
            }
            _ => self.comp.mode = Mode::Failed,
        }
        if let Some((at, _, frame)) = self.comp.leaving.take() {
            // From the tool centre to the programmed point.
            let to = std::mem::replace(&mut self.st.pos, at);
            let now = std::mem::replace(&mut self.reach.at, frame);
            self.emit(line, MoveKind::Feed, to, false);
            self.reach.at = now;
        }
    }

    /// G40 in a block.
    pub(crate) fn comp_cancel(&mut self, b: &Block) {
        if matches!(self.comp.mode, Mode::On(_))
            && let Some(why) = self.comp_cancel_fault(b)
        {
            self.comp_fail(b.line, why.into());
        }
        self.comp_off(b.line);
    }

    /// G40, and the end of the program: the last move ends beside its programmed end, at a right
    /// angle to it (FANUC p.140). The next move is the lead-out.
    pub(crate) fn comp_off(&mut self, line: usize) {
        let Mode::On(mut act) = std::mem::take(&mut self.comp.mode) else {
            return;
        };
        let Some(h) = act.held.clone() else {
            return;
        };
        let line = if line == 0 { h.line } else { line };
        match h.off {
            Some((off, t0)) if t0 < 1.0 - LEFT => {
                act.held = None;
                self.comp_go(&mut act, &h, &off, (t0, 1.0), off.end());
                self.comp.leaving = Some((act.tool, act.r, h.own.frame));
            }
            off => {
                let why = match off {
                    Some(_) => short(act.r),
                    None => "G40 or the program end right after the lead-in move".into(),
                };
                self.comp.mode = Mode::On(act);
                self.comp_fail(line, why);
                self.comp.mode = Mode::Off;
            }
        }
    }

    /// A call or a return: no fact says how a control looks ahead through it (#9).
    pub(crate) fn comp_at_call(&mut self, line: usize, what: &str) {
        if matches!(self.comp.mode, Mode::On(_)) {
            self.comp_fail(line, format!("{what} while compensation is on"));
        }
    }

    /// Before the motion of a block: what compensation cannot follow ends it with the error.
    /// `axes` is false when the axis words of the block are no move (a dwell).
    pub(crate) fn comp_gate(&mut self, b: &Block, ms: &[i64], gs: &[i64], home: bool, axes: bool) {
        // FANUC p.131: D is modal, and another D changes the offset. Not followed. That holds
        // for an offset of zero also.
        let same = |v: Option<f64>| v == Some(f64::from(self.comp.d));
        let on = matches!(self.comp.mode, Mode::On(_));
        if (on || matches!(self.comp.mode, Mode::Zero))
            && b.words.iter().any(|w| w.letter == 'D' && !same(w.value))
        {
            return self.comp_fail(b.line, "another D word while compensation is on".into());
        }
        if !on && self.comp.leaving.is_none() {
            return;
        }
        let what = self
            .comp_block_fault(b, ms, gs, home, axes)
            .or_else(|| self.comp_mode_fault(ms, gs).filter(|_| on));
        if let Some(what) = what {
            let why = format!("{what} while compensation is on, or as the move after G40");
            self.comp_fail(b.line, why);
        }
    }

    /// A straight move (`arc` is `None`) or an arc of the XY plane to `to`. True when the move was
    /// taken here: it is cut when the next move is known. False leaves it to the caller, as
    /// programmed from `st.pos` (compensation off or refused, or the lead-out after G40).
    pub(crate) fn comp_move(
        &mut self,
        b: &Block,
        kind: MoveKind,
        arc: Option<Path>,
        to: Pos,
    ) -> bool {
        let from = self.st.pos;
        let travel = match (from, to) {
            ([Some(x0), Some(y0), _], [Some(x1), Some(y1), _]) => Some(([x0, y0], [x1, y1])),
            _ => None,
        };
        if let Some((at, r, _)) = self.comp.leaving {
            let length = travel.map_or(0.0, |(p, q)| dist(p, q));
            // LinuxCNC p.950, PathPilot KB 1100MX p.12, FANUC p.129: an arc there is an alarm.
            let why = if arc.is_some() {
                "the move after G40 is an arc"
            } else if has_centre(b) {
                VECTOR
            } else if length < 1e-9 {
                "the move after G40 has no travel in X or Y"
            } else if let Some(why) = self.comp_lead_out_fault(length, r) {
                why
            } else {
                // The lead-out: from the tool centre to the programmed end.
                self.comp.leaving = None;
                self.st.pos = at;
                return false;
            };
            self.comp_fail(b.line, why.into());
            return false;
        }
        let Mode::On(act) = &self.comp.mode else {
            return false;
        };
        let Some((p, q)) = travel else {
            self.comp_fail(
                b.line,
                "a move from or to an X or Y that is not known".into(),
            );
            return false;
        };
        let path = arc.unwrap_or(Path::Line { a: p, b: q });
        if act.held.is_none() && path.length() < 1e-9 {
            // A move in Z only before the lead-in: the same error as one between two moves.
            let why = if self.d.control == Control::Fanuc {
                NO_MOVE
            } else {
                "a move in Z only while compensation is on, before the lead-in"
            };
            self.comp_fail(b.line, why.into());
            return false;
        }
        let mut act = act.clone();
        // FANUC p.165: I, J or K on G0 or G1 sets the offset vector. Not followed.
        let vector = arc.is_none() && has_centre(b);
        let step = if vector {
            Err("I, J or K on a straight move while compensation is on".into())
        } else {
            self.comp_step(&mut act, b.line, kind, path, to[2])
        };
        match step {
            Ok(()) => {
                self.comp.mode = Mode::On(act);
                self.st.pos = to;
                true
            }
            Err(e) => {
                self.comp_fail(b.line, e);
                false
            }
        }
    }

    /// Takes one programmed element: cuts the held one up to its joint with this one, and holds
    /// this one. Nothing is cut when it is an error.
    fn comp_step(
        &mut self,
        act: &mut Active,
        line: usize,
        kind: MoveKind,
        path: Path,
        z: Option<f64>,
    ) -> Result<(), String> {
        if self.st.plane != 17 {
            return Err("compensation is followed in G17 only, not in G18 or G19".into());
        }
        let (side, r) = (act.side, act.r);
        let own = self.own();
        let Some(h) = act.held.take() else {
            if let Some(why) = self.comp_lead_in_fault(&path, kind, r) {
                return Err(why.into());
            }
            act.tool = self.st.pos;
            let off = None;
            act.held = Some(Held {
                line,
                kind,
                path,
                off,
                z,
                own,
            });
            return Ok(());
        };
        // LinuxCNC p.902: of rapids in a row after G41, only the last is compensated. Not followed
        // (PathPilot is built on it).
        if self.d.linuxcnc_family() && (h.kind, kind) == (MoveKind::Rapid, MoveKind::Rapid) {
            return Err("G0 after G0 while compensation is on".into());
        }
        self.comp_crosses(&h.own.frame, h.z.is_some())?;
        act.held = Some(h.clone());
        let off = path.offset(side, r)?;
        off.chords(1.0, self.o.chord_mm)?;
        if let Path::Arc { c, r0, r1, .. } = off
            && c.iter().any(|v| v.abs() + r0.max(r1) > MAX_COORD_MM)
        {
            return Err(format!(
                "the offset arc goes more than {MAX_COORD_MM} mm from zero"
            ));
        }
        let t0 = match h.off {
            None => {
                // The lead-in ends beside the start of this element, at a right angle to it.
                self.comp_go(act, &h, &h.path, (0.0, 1.0), off.start());
                0.0
            }
            Some((ho, h0)) => match joint(&h.path, &path, side, r, &ho, &off)? {
                Joint::Meet { ta, .. } if ta <= h0 + LEFT => return Err(short(r)),
                Joint::Meet { ta, tb } => {
                    self.comp_go(act, &h, &ho, (h0, ta), ho.point(ta));
                    let next = off.point(tb);
                    if dist(next, ho.point(ta)) > 1e-9 {
                        // A nearly tangent joint: straight to the start of the next offset.
                        let bridge = Path::Line { a: next, b: next };
                        self.comp_go(act, &h, &bridge, (0.0, 1.0), next);
                    }
                    tb
                }
                Joint::Round(_) if h0 >= 1.0 - LEFT => return Err(short(r)),
                Joint::Round(corner) => {
                    corner.chords(1.0, self.o.chord_mm)?;
                    self.comp_go(act, &h, &ho, (h0, 1.0), ho.end());
                    self.comp_go(act, &h, &corner, (0.0, 1.0), off.start());
                    0.0
                }
            },
        };
        let off = Some((off, t0));
        act.held = Some(Held {
            line,
            kind,
            path,
            off,
            z,
            own,
        });
        Ok(())
    }

    /// Moves the tool centre along `path` from the parameter `span.0` to `span.1`, to end at
    /// `end` and at the Z of `h`. An arc goes as chords, like a programmed arc.
    fn comp_go(&mut self, act: &mut Active, h: &Held, path: &Path, span: (f64, f64), end: P2) {
        let count = match path.chords(span.1 - span.0, self.o.chord_mm) {
            Ok(n) => n,
            // Not reached: the whole path is counted before it is held.
            Err(e) => return self.issue(h.line, Severity::Error, "arc", e),
        };
        let z0 = act.tool[2];
        let programmed = std::mem::replace(&mut self.st.pos, act.tool);
        let now = self.own();
        self.set_own(h.own.clone());
        let first = self.out.moves.len();
        for k in 1..=count {
            let f = k as f64 / count as f64;
            let (p, z) = match (z0, h.z) {
                _ if k == count => (end, h.z),
                (Some(z0), Some(z1)) => (path.point(span.0 + (span.1 - span.0) * f), {
                    Some(z0 + (z1 - z0) * f)
                }),
                _ => (path.point(span.0 + (span.1 - span.0) * f), h.z),
            };
            self.emit(h.line, h.kind, [Some(p[0]), Some(p[1]), z], false);
        }
        self.keep_arc(first, path, span);
        self.set_own(now);
        act.tool = std::mem::replace(&mut self.st.pos, programmed);
    }
}
