//! The moves of the head: lines, arcs and G28 or G30.
//! Provenance: RS-274/NGC moves and arcs (NIST RS274NGC v3, public).

use nc_lint::token::Block;

use super::{Item, MAX_MM, Reader};
use crate::geom::{Centre, Elem, P, arc, dist};

impl Reader<'_> {
    /// G28 and G30: the head goes to a place that only the control knows.
    pub(super) fn home(&mut self, b: &Block) {
        if self.comp.is_some() {
            let text = "G28 or G30 with the kerf offset on is an alarm on the control";
            self.error(b.line, "kerf-offset", text);
        }
        if self.lit {
            let text = "G28 or G30 with the cutting on: the head cuts to a place that is not known";
            self.error(b.line, "rapid-with-head-on", text);
        }
        let all = !(b.has('X') || b.has('Y') || b.has('Z'));
        for (k, l) in ['X', 'Y'].into_iter().enumerate() {
            if all || b.has(l) {
                self.pos[k] = None;
            }
        }
        if all || b.has('Z') {
            self.z = None;
        }
    }

    pub(super) fn motion(&mut self, b: &Block) {
        let scale = self.scale(b.line);
        let Some(m) = self.motion else {
            self.error(b.line, "no-motion-code", "axis words with no motion code");
            self.pos = [None; 2];
            return;
        };
        let (mut z_moves, mut z_known) = (false, true);
        if let Some(z) = self.word(b, 'Z') {
            let old = self.z;
            self.z = if self.absolute {
                Some(z * scale)
            } else {
                old.map(|old| old + z * scale)
            };
            z_moves = old.is_none() || self.z != old;
            // A step in G91 is known also from a height that is not.
            z_known = old.is_some() || !self.absolute;
            if old.is_none() && !self.absolute {
                z_moves = z != 0.0;
            }
            if self.lit && self.z_on_sheet && self.z.is_some_and(|z| z < 0.0) {
                let text =
                    "Z is below the top of the sheet with the cutting on: the head hits the sheet";
                self.error(b.line, "head-in-sheet", text);
            }
            self.jet_height(b.line);
        }
        let arc_move = m >= 20;
        if !(b.has('X') || b.has('Y') || arc_move) {
            self.z_only(b.line, z_moves, z_known);
            return;
        }
        let from = self.pos;
        let mut to = from;
        for (k, l) in ['X', 'Y'].into_iter().enumerate() {
            if let Some(v) = self.word(b, l) {
                to[k] = if self.absolute {
                    Some(v * scale)
                } else {
                    from[k].map(|p| p + v * scale)
                };
            }
        }
        if to.iter().flatten().any(|v| v.abs() > MAX_MM) {
            self.error(b.line, "out-of-range", "more than 1 km from zero");
            self.pos = [None; 2];
            return;
        }
        self.pos = to;
        let ([Some(x), Some(y)], [Some(u), Some(v)]) = (from, to) else {
            if let [Some(u), Some(v)] = to {
                self.out.items.push(Item::Jump { to: [u, v] });
            }
            if m != 0 || self.lit || self.comp.is_some() || to.contains(&None) {
                let text = "a move from or to a position that is not known";
                self.error(b.line, "position", text);
            }
            return;
        };
        let (s, e) = ([x, y], [u, v]);
        let elem = if arc_move {
            match self.arc(b, s, e, m == 30, scale) {
                Ok(a) => a,
                Err(text) => {
                    self.error(b.line, "arc", text);
                    self.pos = [None; 2];
                    return;
                }
            }
        } else {
            Elem::Line { a: s, b: e }
        };
        if !arc_move && dist(s, e) < 1e-9 {
            self.z_only(b.line, z_moves, z_known);
            return;
        }
        let rapid = m == 0 || self.beam_dark(b.line);
        if !rapid {
            self.jet_move(b.line);
        }
        self.open.moved = true;
        self.beam.dark_dwell = None;
        self.out.items.push(Item::Move {
            line: b.line,
            rapid,
            elem,
            comp: self.comp,
        });
    }

    /// A move in Z only is not in the path of the cuts, so its rapid is checked here (`cuts` checks
    /// the others).
    fn z_only(&mut self, line: usize, z_moves: bool, z_known: bool) {
        if z_moves && self.lit && self.is_laser() {
            self.beam_in_z(line, z_known);
        }
        if z_moves && self.lit && self.is_waterjet() && self.motion != Some(0) {
            self.jet_in_z(line, z_known);
        }
        if z_moves && self.lit && self.motion == Some(0) {
            let text = "a rapid in Z with the cutting on: the head leaves its cut height";
            self.error(line, "rapid-with-head-on", text);
        }
    }

    fn arc(&mut self, b: &Block, s: P, e: P, ccw: bool, scale: f64) -> Result<Elem, String> {
        if b.has('P') || b.has('L') || b.has('K') {
            return Err("an arc with a P, L or K word is not interpreted".into());
        }
        if self.t.arc_needs_end && !(b.has('X') || b.has('Y')) {
            return Err("an arc with neither X nor Y: the control refuses it".into());
        }
        let ij = [self.word(b, 'I'), self.word(b, 'J')];
        let centre = match (self.word(b, 'R'), ij) {
            (Some(r), [None, None]) => Centre::R(r * scale),
            (Some(_), _) => {
                return Err(
                    "an arc with R and also I or J: which of them holds is not known".into(),
                );
            }
            (None, [None, None]) => return Err("an arc with no I, J or R".into()),
            (None, _) => {
                let mut c = s;
                for k in 0..2 {
                    if let Some(v) = ij[k] {
                        c[k] = v * scale + if self.centre_absolute { 0.0 } else { s[k] };
                    }
                }
                Centre::At(c)
            }
        };
        let a = arc(s, e, centre, ccw)?;
        if let (Elem::Arc { c, r0, r1, .. }, Some(rule)) = (a, self.t.arc_radius_rule) {
            if c.iter().any(|v| v.abs() > MAX_MM) {
                return Err("the centre is more than 1 km from zero".into());
            }
            if rule.refuses(r0, r1, scale > 1.0) {
                let text = format!(
                    "the start and end radii differ by {:.4} mm: the control refuses the arc",
                    (r0 - r1).abs()
                );
                self.error(b.line, "arc-radius", text);
            }
        }
        Ok(a)
    }
}
