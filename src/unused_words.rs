//! Words that nothing in their block uses (#113): I, J, K or L beside a code that takes only axis
//! words or a time, L on a straight move, and the centre word of an arc across its plane. A lost
//! word is an error, because the program asks for something that the part does not show.
//! Provenance: the ncfacts claims named below (page-checked), in our own words; our own code.

use nc_lint::token::Block;

use crate::comments::quote;
use crate::dialect::Control;
use crate::interp::{Interp, fmt_code};
use crate::issue::Severity;
use crate::transform_codes::takes_axes;
use crate::words::{has_axis, has_centre};

/// The rule id, as the Okuma reader has it.
const RULE: &str = "word-not-read";

/// G4, G28, G30, G53 and G50.1.
fn takes_no_centre(g: i64) -> bool {
    matches!(g, 40 | 280 | 300 | 530 | 501)
}

/// The block has a code that takes an L, or may: G10, G41.1 and G42.1 (LinuxCNC p.951), G65, G66,
/// a canned cycle, M66 (LinuxCNC p.982), or a call (M97, M98, M198).
fn takes_l(b: &Block) -> bool {
    let g = |c: i64| matches!(c, 100 | 411 | 421 | 650..=661 | 730 | 740 | 760 | 810..=890);
    b.codes('G').any(|c| g(c.1)) || b.codes('M').any(|c| matches!(c.1, 660 | 970 | 980 | 1980))
}

impl Interp<'_> {
    fn not_read(&mut self, b: &Block, letter: char, place: &str) {
        let raw = b.word(letter).map(|w| w.raw.as_str()).unwrap_or_default();
        let text = format!(
            "nothing uses `{}` {place}: gcode-sim leaves it out, and the control may refuse it or do something else",
            quote(raw)
        );
        self.issue(b.line, Severity::Error, RULE, text);
    }

    /// Reports I, J, K and L beside G4, G28, G30, G53 and G50.1. True: the block makes no move and
    /// no arc in the motion mode in force.
    pub(crate) fn unused_words(&mut self, b: &Block, gs: &[i64]) -> bool {
        // A G4 leaves the axis words to the other code.
        let mut found = gs.iter().filter(|g| takes_no_centre(**g));
        let Some(&g) = found.clone().find(|g| **g != 40).or(found.next()) else {
            return false;
        };
        let place = format!("beside G{}", fmt_code(g));
        // On Centroid it is a feed for this block only (CNC12 mill manual p.226). On Mazak an L
        // while a cycle is in force is an error of its own (`mazak_moves`).
        let l_is_read = match self.d.control {
            Control::Centroid => matches!(g, 280 | 300 | 530),
            Control::Mazak => matches!(self.st.motion, Some(730 | 740 | 760 | 810..=890)),
            _ => false,
        };
        if b.has('L') && !l_is_read && !takes_l(b) {
            self.not_read(b, 'L', &place);
        }
        // K and I are words of G33.1, which reports the other code itself (`rigid_tap_clash`), as
        // grblHAL does for a G53 with no G0 or G1.
        let told = gs.contains(&331)
            || (self.d.control == Control::GrblHal
                && g == 530
                && !(has_axis(b) && gs.iter().any(|g| matches!(g, 0 | 10))));
        let centre = ['I', 'J', 'K'].into_iter().find(|l| !told && b.has(*l));
        if g == 40 {
            // A G4 takes no axis word, so a block that names an end point, or G2 or G3, is the arc.
            let motion = gs.iter().any(|g| matches!(g, 20 | 30)) || has_axis(b);
            if motion && !self.x_is_dwell_time(b) {
                let straight = matches!(self.st.motion, Some(0 | 10));
                if let Some(l) = centre.filter(|_| straight) {
                    self.not_read(b, l, "on a straight move beside G4");
                }
                return false;
            }
            if let Some(l) = centre {
                self.not_read(b, l, &place);
            }
            return centre.is_some();
        }
        // FANUC mirrors with G50.1, and reports these words itself in G2 and G3
        // (`transform_codes.rs`). Mach refuses its axis words (`mach_lost_motion`).
        let mirrors = g == 501 && takes_axes(self.d.control, g);
        let arc = matches!(self.st.motion, Some(20 | 30));
        let axes = g == 501 && has_axis(b) && !mirrors;
        if axes && !self.mach() {
            let text = "X, Y or Z beside G50.1 (mirror off): no fact says that it is a move on this control; not run";
            self.issue(b.line, Severity::Error, "not-simulated", text.into());
        } else if let Some(l) = centre.filter(|_| !axes && !(mirrors && arc)) {
            self.not_read(b, l, &place);
        }
        axes || (g == 501 && has_centre(b))
    }

    /// L on a G0 or G1 move: no fact gives it a meaning there.
    pub(crate) fn unused_repeat(&mut self, b: &Block) {
        if b.has('L') && !takes_l(b) && !b.codes('G').any(|c| takes_no_centre(c.1)) {
            self.not_read(b, 'L', "on a straight move");
        }
    }

    /// The centre word of the axis across the plane of an arc. Centroid ignores it (CNC12 mill
    /// manual p.274), and grblHAL uses only the two of the plane (p.4). Mazak ignores all three
    /// beside an R (p.52). Haas allows only the two of the plane (Workbook p.41); on the others no
    /// fact covers it. A zero changes nothing if it is ignored, so it is only a warning.
    pub(crate) fn unused_centre(&mut self, b: &Block) {
        let plane = self.st.plane;
        let letter = match plane {
            17 => 'K',
            18 => 'J',
            _ => 'I',
        };
        let Some(w) = b.word(letter) else {
            return;
        };
        let zero = w.value == Some(0.0);
        match self.d.control {
            Control::Mazak if b.has('R') => {}
            Control::Centroid | Control::GrblHal => {
                let text =
                    format!("{letter} on an arc in G{plane} is not used: the control ignores it");
                self.note_once(b.line, RULE, text);
            }
            _ if zero => {
                let text = format!(
                    "{letter}0 on an arc in G{plane}: it is not a centre word of the plane, and the control may refuse it"
                );
                self.once(b.line, Severity::Warning, RULE, text);
            }
            _ => self.not_read(b, letter, &format!("on an arc in G{plane}")),
        }
    }
}
