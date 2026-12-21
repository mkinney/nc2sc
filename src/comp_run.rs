//! Cutter compensation in the interpreter (G40, G41 and G42 in G17): the D word, the lead-in, one
//! move of lookahead, the lead-out, and one error for each case that is not followed.
//! Provenance: what the controls do, from ncfacts in our own words (the manual page is beside each
//! rule; the manuals are named in `dialect.rs`); the geometry is `comp.rs`. Our own code (#1).

use nc_lint::token::Block;

use crate::comp::{Joint, P2, Path, Side, dist, joint};
use crate::dialect::Control;
use crate::interp::{Interp, MoveKind};
use crate::issue::Severity;
use crate::motion::{MAX_COORD_MM, chords};
use crate::words::{has_axis, has_centre};

type Pos = [Option<f64>; 3];

/// The compensation state of a run.
#[derive(Debug, Clone, Default)]
pub(crate) struct CompState {
    mode: Mode,
    /// The number that the D word of G41/G42 named (or the loaded tool).
    d: u32,
    /// After G40: where the tool centre is, and the radius it was offset by, until the next move
    /// (the lead-out) starts there.
    leaving: Option<(Pos, f64)>,
}

#[derive(Debug, Clone, Default)]
enum Mode {
    #[default]
    Off,
    /// On with a radius of zero: the tool follows the programmed path.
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
    /// The spindle state and the tool of its own block: it is cut after later blocks are read.
    spindle_on: bool,
    tool: Option<u32>,
}

/// The smallest part of an offset element (as its parameter) that the tool must still travel.
const LEFT: f64 = 1e-9;

impl Interp<'_> {
    /// G41 (`left`) or G42.
    pub(crate) fn comp_on(&mut self, b: &Block, left: bool) {
        // An alarm on LinuxCNC (p.951) and PathPilot (KB 1100MX p.12). FANUC moves the tool
        // (B-64694EN-2/01 p.138) and Centroid changes side (p.247): not followed.
        if !matches!(self.comp.mode, Mode::Off) || self.comp.leaving.is_some() {
            let why = "G41 or G42 while compensation is on, or before the move after G40";
            return self.comp_fail(b.line, why.into());
        }
        let side = if left { Side::Left } else { Side::Right };
        match self.comp_radius(b) {
            Ok((d, 0.0)) => (self.comp.d, self.comp.mode) = (d, Mode::Zero),
            Ok((d, r)) => {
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

    /// The number of the D word of the block, and the radius of that tool of the tool table.
    fn comp_radius(&self, b: &Block) -> Result<(u32, f64), String> {
        // LinuxCNC refuses G19 (p.951) and Haas takes arcs in G17 only (p.371); G18 is not
        // followed here.
        if self.st.plane != 17 {
            return Err("compensation is followed in G17 only, not in G18 or G19".into());
        }
        let family = self.d.linuxcnc_family();
        let zero_is_off = matches!(self.d.control, Control::Haas | Control::Fanuc);
        let n = match b.word('D').map(|w| w.value) {
            // LinuxCNC p.950, PathPilot KB 1100MX p.12: without D, the tool in the spindle.
            None if family => self.st.tool.ok_or("no D word and no tool loaded")?,
            // Haas needs D (p.249); on FANUC (p.131) and Centroid (p.192) it is modal, and the
            // number of an earlier block is not kept here.
            None => return Err("no D word in the G41/G42 block".into()),
            // Haas: D0 is no offset (p.252). FANUC: only a D that is not zero starts the offset
            // (p.129).
            Some(Some(v)) if v == 0.0 && zero_is_off => return Ok((0, 0.0)),
            // LinuxCNC: D0 depends on the tool changer (p.950). PathPilot: an alarm (p.12).
            Some(Some(0.0)) => {
                return Err(format!("D0 is not followed for {}", self.d.name));
            }
            Some(Some(v)) if v > 0.0 && v.fract() == 0.0 && v <= f64::from(u32::MAX) => v as u32,
            Some(_) => return Err("the D word is not a tool number".into()),
        };
        // LinuxCNC p.951: D is a tool of the tool table.
        match self.o.tools.get(&n) {
            Some(tool) => Ok((n, tool.comp_radius())),
            None => Err(format!(
                "D{n} is not a tool of the tool table (--tools), so its radius is not known"
            )),
        }
    }

    /// The error `cutter-comp`. What waits is moved as programmed, and so is the path until G40.
    fn comp_fail(&mut self, line: usize, why: String) {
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
        if let Some((at, _)) = self.comp.leaving.take() {
            // From the tool centre to the programmed point.
            let to = std::mem::replace(&mut self.st.pos, at);
            self.emit(line, MoveKind::Feed, to, false);
        }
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
                self.comp.leaving = Some((act.tool, act.r));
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
        let moves = matches!(self.st.motion, Some(0 | 10 | 20 | 30));
        let what = if ms.contains(&60) {
            "a tool change"
        } else if gs.iter().any(|g| matches!(g, 180 | 190)) {
            // An alarm on FANUC (p.129), also when G17 is back before the next move.
            "a change from G17 to G18 or G19"
        } else if home && axes {
            "G28, G30 or G53"
        } else if axes && has_axis(b) && !moves {
            "a move that is not G0, G1, G2 or G3"
        } else {
            return;
        };
        let why = format!("{what} while compensation is on, or as the move after G40");
        self.comp_fail(b.line, why);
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
        if let Some((at, r)) = self.comp.leaving {
            let length = travel.map_or(0.0, |(p, q)| dist(p, q));
            // LinuxCNC p.950, PathPilot KB 1100MX p.12, FANUC p.129: an arc there is an alarm.
            // The first two also stop when the move is shorter than the tool diameter.
            let why = if arc.is_some() {
                "the move after G40 is an arc"
            } else if length < 1e-9 {
                "the move after G40 has no travel in X or Y"
            } else if self.d.linuxcnc_family() && length < 2.0 * r - 1e-9 {
                "the move after G40 is shorter than the tool diameter, and the control stops"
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
            // A Z move before the lead-in: as programmed.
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
        let (spindle_on, tool) = (self.st.spindle_on, self.st.tool);
        let Some(h) = act.held.take() else {
            // The lead-in. FANUC p.129 and PathPilot (KB Post Processor Guidelines p.1): an arc
            // there is an alarm. LinuxCNC p.951: so is a move shorter than the tool radius.
            if matches!(path, Path::Arc { .. }) {
                return Err("compensation is engaged on an arc".into());
            }
            if self.d.linuxcnc_family() && path.length() < r - 1e-9 {
                return Err("the lead-in move is shorter than the tool radius".into());
            }
            act.tool = self.st.pos;
            let off = None;
            act.held = Some(Held {
                line,
                kind,
                path,
                off,
                z,
                spindle_on,
                tool,
            });
            return Ok(());
        };
        act.held = Some(h.clone());
        let off = path.offset(side, r)?;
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
            spindle_on,
            tool,
        });
        Ok(())
    }

    /// Moves the tool centre along `path` from the parameter `span.0` to `span.1`, to end at
    /// `end` and at the Z of `h`. An arc goes as chords, like a programmed arc.
    fn comp_go(&mut self, act: &mut Active, h: &Held, path: &Path, span: (f64, f64), end: P2) {
        let count = match *path {
            Path::Line { .. } => 1,
            Path::Arc { r0, r1, sweep, .. } => {
                let turned = sweep.abs() * (span.1 - span.0);
                chords(turned, r0.max(r1), self.o.chord_mm)
            }
        };
        let z0 = act.tool[2];
        let programmed = std::mem::replace(&mut self.st.pos, act.tool);
        let now = (self.st.spindle_on, self.st.tool);
        (self.st.spindle_on, self.st.tool) = (h.spindle_on, h.tool);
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
        (self.st.spindle_on, self.st.tool) = now;
        act.tool = std::mem::replace(&mut self.st.pos, programmed);
    }
}

fn short(r: f64) -> String {
    format!(
        "a move is too short for the compensation radius {r:.4} mm at an inside corner: the tool would gouge"
    )
}
