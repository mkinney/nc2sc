//! The moves of the wire: rapids with the power off, cuts in lines and arcs, and G92.
//! Provenance: ncfacts claims (`data/ncfacts/sodick-edm.jsonl`: `G00`, `G01`, `G02 I`, `G92`), in
//! our own words; arcs as RS-274 (NIST RS274NGC v3, public).

use gcode_sim::catalog::{f4, t, tr};
use gcode_sim::issue::Severity;
use nc_lint::token::Block;

use super::Rapid;
use super::read::Reader;
use crate::geom::{Centre, Elem, P, arc, dist};
use crate::read::Item;

const MAX_MM: f64 = gcode_sim::motion::MAX_COORD_MM;

impl Reader<'_> {
    pub(super) fn here(&self) -> Option<P> {
        match self.pos {
            [Some(x), Some(y)] => Some([x, y]),
            _ => None,
        }
    }

    /// The wire has cut, or it was in the work in a rapid.
    pub(super) fn moved(&self) -> bool {
        let rapids = !self.wired.rapids.is_empty() || !self.by_hand.is_empty();
        rapids || !self.wired.passes.is_empty()
    }

    /// G92: the wire stays where it is, and that place gets the coordinates of the block.
    pub(super) fn place(&mut self, b: &Block) {
        let scale = self.scale(b.line);
        if self.moved() {
            self.error(
                b.line,
                "work-offsets",
                t("sheet.wire.moves.zero_moves_later"),
            );
        }
        for (k, l) in ['X', 'Y'].into_iter().enumerate() {
            if let Some(v) = self.word(b, l) {
                self.pos[k] = Some(v * scale);
            }
        }
        self.start = self.here();
        if let Some(to) = self.here() {
            self.out.items.push(Item::Jump { to });
        }
    }

    pub(super) fn moves(&mut self, b: &Block) {
        let scale = self.scale(b.line);
        let Some(m) = self.motion else {
            self.error(
                b.line,
                "no-motion-code",
                t("sheet.read.moves.axis_words_no_motion"),
            );
            self.pos = [None; 2];
            return;
        };
        let absolute = match self.absolute {
            Some(a) => a,
            None => {
                let text = t("sheet.wire.moves.no_g90").into();
                self.once(b.line, Severity::Warning, "no-g90", text);
                true
            }
        };
        let from = self.here();
        let mut to = self.pos;
        for (k, l) in ['X', 'Y'].into_iter().enumerate() {
            if let Some(v) = self.word(b, l) {
                to[k] = if absolute {
                    Some(v * scale)
                } else {
                    self.pos[k].map(|p| p + v * scale)
                };
            }
        }
        if to.iter().flatten().any(|v| v.abs() > MAX_MM) {
            let text = t("sheet.read.moves.more_km_from_zero");
            self.error(b.line, "out-of-range", text);
            self.pos = [None; 2];
            return;
        }
        self.pos = to;
        let (Some(s), Some(e)) = (from, self.here()) else {
            if let Some(to) = self.here() {
                self.out.items.push(Item::Jump { to });
            }
            // A rapid can go to X first and to Y in the next block, with no wire in the work.
            if m == 0 && self.wire == Some(true) {
                let text = t("sheet.wire.moves.threaded_nowhere").into();
                self.once(b.line, Severity::Error, "position", text);
            } else if m != 0 || !absolute {
                self.error(b.line, "position", t("sheet.wire.moves.start_not_known"));
            }
            return;
        };
        if m == 0 {
            self.rapid(b.line, s, e);
            return;
        }
        let elem = if m == 1 {
            if dist(s, e) < 1e-9 {
                return;
            }
            Elem::Line { a: s, b: e }
        } else {
            match self.round(b, s, e, m == 3, scale) {
                Ok(a) => a,
                Err(text) => {
                    self.error(b.line, "arc", text);
                    self.pos = [None; 2];
                    return;
                }
            }
        };
        self.cutting(b.line, s);
        self.out.items.push(Item::Move {
            line: b.line,
            rapid: false,
            elem,
            comp: self.comp,
        });
    }

    /// The power is off in a rapid, but a wire that is threaded goes through the work.
    fn rapid(&mut self, line: usize, from: P, to: P) {
        if dist(from, to) < 1e-9 {
            return;
        }
        if self.comp.take().is_some() {
            self.error(line, "wire-offset", t("sheet.wire.moves.rapid_with_offset"));
        }
        self.new_chain(line);
        let rapid = Rapid {
            line,
            after: self.wired.passes.len(),
            stops: self.wired.stops.len(),
            perhaps: false,
            kept: self.hand == Some(false),
            from,
            to,
        };
        match self.wire {
            Some(true) => {
                self.start.get_or_insert(from);
                self.wired.rapids.push(rapid);
            }
            // Threaded by hand: before this rapid, or at a stop after it.
            None => {
                // After a cut the same wire can go on; `cutting` knows more.
                if self.hand.is_none() {
                    self.start = None;
                }
                self.by_hand.push(rapid);
            }
            Some(false) => self.start = None,
        }
        // Not a move of `cuts`: the wire's place is the start of the next pass.
        self.out.items.push(Item::Jump { to });
    }

    fn round(&mut self, b: &Block, s: P, e: P, ccw: bool, scale: f64) -> Result<Elem, String> {
        let ij = [self.word(b, 'I'), self.word(b, 'J')];
        if ij == [None, None] {
            return Err(t("sheet.wire.moves.arc_needs_centre").into());
        }
        let c = [0, 1].map(|k| s[k] + ij[k].unwrap_or(0.0) * scale);
        if c.iter().any(|v| v.abs() > MAX_MM) {
            return Err(t("sheet.read.moves.centre_more_km_from").into());
        }
        let a = arc(s, e, Centre::At(c), ccw)?;
        if dist(s, e) < 1e-9 {
            let text = t("sheet.wire.moves.full_circle").into();
            self.once(b.line, Severity::Warning, "full-circle", text);
        }
        if let (Elem::Arc { r0, r1, .. }, Some(rule)) = (a, self.rule)
            && rule.refuses(r0, r1, scale > 1.0)
        {
            let text = tr!("sheet.wire.moves.radii_differ", by = f4((r0 - r1).abs()));
            self.error(b.line, "arc-radius", text);
        }
        Ok(a)
    }
}
