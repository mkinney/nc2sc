//! The cutting on and off, the values of a cut, and the kerf offset on.
//! Provenance: the code tables (`codes.rs`).

use gcode_sim::issue::Severity;
use nc_lint::token::Block;

use super::{Comp, Item, Open, Reader, Values};
use crate::codes::{Act, Unit};

impl Reader<'_> {
    pub(super) fn set(&mut self, b: &Block, a: Act) {
        match a {
            Act::Probe => {
                self.z = Some(0.0);
                self.z_on_sheet = true;
            }
            Act::FromTable => {
                self.values = Values {
                    from_table: true,
                    ..Values::default()
                }
            }
            Act::Set(name, unit) => match self.word(b, 'P') {
                Some(p) => {
                    let k = if unit == Unit::Length {
                        self.scale(b.line)
                    } else {
                        1.0
                    };
                    self.values.set.insert(name, p * k);
                }
                None => self.error(b.line, "missing-word", "the code needs a P word"),
            },
            Act::BeamSteady | Act::BeamMoving | Act::BeamOff => self.beam_mode(a),
            Act::AbrasiveOn | Act::AbrasiveOff => self.abrasive(b.line, a),
            Act::On | Act::Off | Act::Nothing => {}
        }
    }

    pub(super) fn on(&mut self, line: usize) {
        if self.lit {
            self.error(
                line,
                "head-on-twice",
                "the cutting starts while it is on: no stop before it",
            );
            return;
        }
        self.lit = true;
        let at = match self.pos {
            [Some(x), Some(y)] => Some([x, y]),
            _ => {
                self.error(
                    line,
                    "position",
                    "the cutting starts at a position that is not known",
                );
                None
            }
        };
        let kerf = self.kerf(line);
        self.open = Open {
            at: self.out.items.len(),
            ..Open::default()
        };
        self.out.items.push(Item::On {
            line,
            at,
            kerf,
            values: self.values.clone(),
        });
        // The head goes to its cut height, which only the control knows when it is not set here.
        // A laser and a waterjet have no height control here: their Z stays as it is.
        if !self.is_laser() && !self.is_waterjet() {
            self.z = self.values.set.get("cut_height_mm").copied();
        }
        self.jet_height(line);
    }

    pub(super) fn off(&mut self, line: usize) {
        if self.lit {
            self.out.items.push(Item::Off { line });
        }
        self.lit = false;
        if !self.is_laser() && !self.is_waterjet() {
            self.z = None;
        }
    }

    pub(super) fn start_comp(&mut self, b: &Block, side: f64, direct: bool) {
        if self.comp.is_some() {
            self.error(
                b.line,
                "kerf-offset",
                "G41 or G42 while one is on: the control needs G40 first",
            );
        }
        let kerf = self.kerf(b.line);
        let width = if direct {
            let scale = self.scale(b.line);
            self.word(b, 'D').map(|d| d * scale)
        } else {
            if kerf.is_some() {
                let text = "G41 or G42 takes its width from the control's tool table: taken as the kerf width";
                self.issue(b.line, Severity::Warning, "kerf-from-table", text.into());
            }
            kerf
        };
        let Some(w) = width.filter(|w| *w > 0.0) else {
            let text = "the width of the kerf offset is not known (no D, or no kerf width)";
            self.error(b.line, "kerf-offset", text);
            self.comp = None;
            return;
        };
        if direct
            && let Some(k) = kerf
            && (w - k).abs() > 0.02 * k
        {
            let text = format!(
                "D is {w:.3} mm but the kerf is {k:.3} mm: the edge is {:.3} mm off the programmed path",
                (w - k).abs() / 2.0
            );
            self.issue(b.line, Severity::Warning, "kerf-width", text);
        }
        self.comps += 1;
        self.comp = Some(Comp {
            by: side * w / 2.0,
            id: self.comps,
        });
    }
}
