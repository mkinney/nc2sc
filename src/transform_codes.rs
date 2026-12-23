//! The G codes that start and end a coordinate transform (`transform.rs`), what each control needs
//! on them, and what is refused while one is in force.
//! Provenance: our own code; the control facts are ncfacts claims, with their pages in
//! `transform.rs`.

use nc_lint::token::Block;

use crate::block_codes::{own_motion, start_fault};
use crate::dialect::Control;
use crate::interp::{Interp, fmt_code};
use crate::issue::Severity;
use crate::motion::{MAX_COORD_MM, in_range};
use crate::transform::{Kind, Transform, lost_move, sin_cos};

/// The codes of a control that this module runs. Any other transform code is an error, as before.
/// G15, G50, G50.1 and G69 are not here: with nothing in force they change nothing on any control.
pub(crate) fn runs(c: Control, g: i64) -> bool {
    match c {
        Control::Fanuc => matches!(g, 160 | 510 | 511 | 680),
        Control::Haas => matches!(g, 510 | 680 | 1000 | 1010),
        Control::Centroid => g == 510,
        _ => false,
    }
}

/// The code takes the X and Y of its block (a centre, or the axes to mirror), so they are no move.
pub(crate) fn takes_axes(c: Control, g: i64) -> bool {
    (runs(c, g) && g != 160) || (c == Control::Fanuc && g == 501)
}

/// Another code of the block that takes its axis words or its P, or moves the tool: G4, G28, G30, G53.
fn takes_words(gs: &[i64]) -> Option<i64> {
    let found = gs.iter().find(|g| matches!(g, 40 | 280 | 300 | 530));
    found.copied()
}

fn is_cycle(g: i64) -> bool {
    matches!(g, 730 | 740 | 760 | 810..=890)
}

const IN_CYCLE: &str = "with a canned cycle in force";

impl Interp<'_> {
    fn no_transform(&mut self, b: &Block, text: String) {
        let text = format!("{text}: not simulated, later moves may be wrong");
        self.issue(b.line, Severity::Error, "not-simulated", text);
    }

    /// Changes the transform; the tool stays where it is.
    fn set_transform(&mut self, kind: Kind) {
        let old = self.st.transform;
        let new = Transform { kind, ..old };
        self.st.pos = new.invert(old.apply(self.st.pos));
        let (was, is) = (old.touches(), new.touches());
        self.st.transform.kind = kind;
        for i in 0..3 {
            self.st.transform.loose[i] |= was[i] || is[i];
            self.st.transform.first |= was[i] || is[i];
        }
    }

    fn in_cycle(&self) -> bool {
        self.st.motion.is_some_and(is_cycle)
    }

    /// The cancel codes of a block, and the codes that the transform in force does not allow.
    /// Runs before the other codes of the block. True: the axis words belong to a cancel code.
    pub(crate) fn transform_off(&mut self, b: &Block, gs: &[i64]) -> bool {
        let mut words_used = false;
        // A cycle takes the X and Y of a mirror cancel too. The motion codes of the block count, and
        // they are not run yet.
        let motion = own_motion(self.d.control, gs, self.st.path);
        let cycle = motion.map_or(self.in_cycle(), is_cycle);
        for &g in gs {
            if takes_axes(self.d.control, g)
                && let Some(what) = lost_move(b, g, motion, self.st.motion)
            {
                self.no_transform(b, format!("G{} with {what}", fmt_code(g)));
            }
            match (g, self.st.transform.kind) {
                (690, Kind::Rotate { .. }) | (150, Kind::Polar { .. }) => {
                    self.set_transform(Kind::Off);
                }
                (
                    500,
                    Kind::Scale {
                        by, mirror: false, ..
                    },
                ) => {
                    if by[2] != 1.0 && cycle {
                        self.no_transform(b, "G50 with a canned cycle in force".into());
                    }
                    self.set_transform(Kind::Off);
                }
                (501, _) if self.d.control == Control::Fanuc => {
                    words_used = true;
                    if let Some(other) = takes_words(gs) {
                        let text =
                            format!("G{} with G{} in its block", fmt_code(g), fmt_code(other));
                        self.no_transform(b, text);
                    }
                    if cycle {
                        self.no_transform(b, format!("G{} {IN_CYCLE}", fmt_code(g)));
                    }
                    self.mirror_off(b, g);
                }
                (1000, _) if self.d.control == Control::Haas => {
                    words_used = true;
                    self.alone(b, gs, g);
                    if cycle {
                        self.no_transform(b, format!("G{} {IN_CYCLE}", fmt_code(g)));
                    }
                    self.mirror_off(b, g);
                }
                _ => {}
            }
        }
        let t = self.st.transform;
        let polar = matches!(t.kind, Kind::Polar { .. });
        for &g in gs {
            let plane = matches!(g, 170 | 180 | 190);
            let refused = match t.kind {
                Kind::Off => false,
                _ if plane => {
                    // FANUC allows no plane code under G68, Haas no change of the plane.
                    let same = g / 10 == i64::from(self.st.plane);
                    let turned = matches!(t.kind, Kind::Rotate { .. });
                    (polar || turned) && !(same && (polar || self.d.control != Control::Fanuc))
                }
                Kind::Polar { .. } => matches!(g, 530 | 280 | 300) && (b.has('X') || b.has('Y')),
                _ => matches!(g, 530 | 280 | 300 | 540..=599),
            };
            if refused {
                self.no_transform(b, format!("G{} under {}", fmt_code(g), t.name()));
            }
        }
        words_used
    }

    /// Haas: G100 and G101 share a block with no other G code (p.423).
    fn alone(&mut self, b: &Block, gs: &[i64], g: i64) {
        if gs.len() > 1 {
            self.no_transform(
                b,
                format!("G{} with another G code in its block", fmt_code(g)),
            );
        }
    }

    fn mirror_off(&mut self, b: &Block, g: i64) {
        let Kind::Scale {
            centre,
            mut by,
            mirror: true,
        } = self.st.transform.kind
        else {
            return;
        };
        if !(b.has('X') || b.has('Y')) {
            self.no_transform(b, format!("G{} with no X or Y to cancel", fmt_code(g)));
            by = [1.0; 3];
        }
        for (i, l) in ['X', 'Y'].into_iter().enumerate() {
            if b.has(l) {
                by[i] = 1.0;
            }
        }
        self.set_transform(if by == [1.0; 3] {
            Kind::Off
        } else {
            Kind::Scale {
                centre,
                by,
                mirror: true,
            }
        });
    }

    /// The start codes of a block, after its other codes. True: its axis words belong to the code
    /// and are not a move.
    pub(crate) fn transform_on(&mut self, b: &Block, gs: &[i64]) -> bool {
        let mut words_used = false;
        self.ai_contour(b, gs);
        for &g in gs {
            if !runs(self.d.control, g) || g == 1000 {
                continue;
            }
            words_used |= g != 160;
            if g == 1010 {
                self.alone(b, gs, g);
            }
            if self.comp.engaged() {
                let why =
                    "a transform starts while compensation is on, or before the move after G40";
                self.comp_fail(b.line, format!("G{}: {why}", fmt_code(g)));
            }
            let clear = start_fault(self.d.control, b, g, gs);
            let started = clear.and_then(|()| self.may_start(g, gs));
            let started = started.and_then(|()| match g {
                680 => self.rotation(b),
                510 => self.scaling(b),
                160 => Ok(Kind::Polar {
                    radius: None,
                    angle: None,
                }),
                _ => self.mirror(b, g),
            });
            match started {
                Ok(kind) => {
                    self.set_transform(kind);
                    self.tell(b, g);
                }
                Err(e) => {
                    words_used = true;
                    self.no_transform(b, format!("G{} {e}", fmt_code(g)));
                }
            }
        }
        words_used
    }

    /// AI contour control of FANUC: G5.1 with Q0 and G8 with P0 end it, any other use starts it.
    /// It cannot be on together with polar coordinates (B-64694EN-2/01 p.36).
    fn ai_contour(&mut self, b: &Block, gs: &[i64]) {
        if self.d.control != Control::Fanuc {
            return;
        }
        for (g, l) in [(51, 'Q'), (80, 'P')] {
            if !gs.contains(&g) {
                continue;
            }
            let on = b.word(l).and_then(|w| w.value) != Some(0.0);
            self.st.transform.ai_contour = on;
            if on && matches!(self.st.transform.kind, Kind::Polar { .. }) {
                let text = "AI contour control under polar coordinates (G16)";
                self.no_transform(b, format!("G{}: {text}", fmt_code(g)));
            }
        }
    }

    fn may_start(&self, g: i64, gs: &[i64]) -> Result<(), String> {
        if let Some(other) = takes_words(gs) {
            return Err(format!("with G{} in its block", fmt_code(other)));
        }
        // The cycle drills on the same words. G16 takes none, so the cycle goes on under it.
        if g != 160 && self.in_cycle() {
            return Err(IN_CYCLE.into());
        }
        if g == 160 && self.st.transform.ai_contour {
            return Err("while AI contour control is on (G5.1 or G8)".into());
        }
        if !self.st.absolute {
            return Err("in G91".into());
        }
        let t = self.st.transform;
        let another_axis =
            matches!(g, 511 | 1010) && matches!(t.kind, Kind::Scale { mirror: true, .. });
        if t.kind != Kind::Off && !another_axis {
            return Err(format!("while {} is in force (one at a time)", t.name()));
        }
        if matches!(g, 160 | 680) && self.st.plane != 17 {
            return Err("outside the XY plane (G17)".into());
        }
        Ok(())
    }

    /// The centre of a G68 or G51: its words, else the position of the tool.
    fn centre(&mut self, b: &Block, axis: usize) -> Result<f64, String> {
        let l = ['X', 'Y', 'Z'][axis];
        let scale = self.scale(b.line);
        let at = match b.word(l).and_then(|w| w.value) {
            Some(v) => v * scale,
            None => self.centre_here(axis, l)?,
        };
        // Far from zero, a turn or a scaling loses the digits of the path.
        if !in_range(at) {
            return Err(format!(
                "with {l} of its centre more than {MAX_COORD_MM} mm from zero"
            ));
        }
        Ok(at)
    }

    fn rotation(&mut self, b: &Block) -> Result<Kind, String> {
        if ['Z', 'I', 'J', 'K'].into_iter().any(|l| b.has(l)) {
            return Err("with Z, I, J or K (a rotation in space)".into());
        }
        let Some(deg) = b.word('R').and_then(|w| w.value) else {
            return Err("with no R (the angle is then a setting of the control)".into());
        };
        let most = if self.d.control == Control::Haas {
            360.0
        } else {
            360_000.0
        };
        if deg.abs() > most {
            return Err(format!("with an angle over {most} degrees"));
        }
        let centre = [self.centre(b, 0)?, self.centre(b, 1)?];
        let (sin, cos) = sin_cos(deg);
        Ok(Kind::Rotate { centre, sin, cos })
    }

    fn scaling(&mut self, b: &Block) -> Result<Kind, String> {
        let mut by = [1.0; 3];
        if self.d.control == Control::Centroid {
            if b.has('P') {
                return Err("with P (the factors are I, J and K)".into());
            }
            for (k, l) in by.iter_mut().zip(['I', 'J', 'K']) {
                *k = b.word(l).and_then(|w| w.value).unwrap_or(1.0);
            }
        } else {
            if ['I', 'J', 'K'].into_iter().any(|l| b.has(l)) {
                return Err("with I, J or K (their meaning is a setting of the control)".into());
            }
            let p = b
                .word('P')
                .ok_or("with no P (the factor is then a setting of the control)")?;
            if !p.has_decimal {
                return Err("with no decimal point in P (its unit is then not known)".into());
            }
            by = [p.value.unwrap_or(0.0); 3];
        }
        if !by.iter().all(|k| (0.001..=999.999).contains(&k.abs())) || by[2] < 0.0 {
            return Err(
                "with a factor outside 0.001 to 999.999 (only X and Y can be negative)".into(),
            );
        }
        let mut centre = [0.0; 3];
        for axis in 0..3 {
            if by[axis] == 1.0 {
                continue;
            }
            if self.d.control == Control::Fanuc && !b.has(['X', 'Y', 'Z'][axis]) {
                return Err("without all of X, Y and Z (no fact gives the centre)".into());
            }
            centre[axis] = self.centre(b, axis)?;
        }
        if self.d.control == Control::Fanuc {
            let text = "G51: X, Y and Z are all taken to be scaled; a parameter of the control (5401) sets it for each axis";
            self.once(b.line, Severity::Warning, "transform", text.into());
        }
        Ok(Kind::Scale {
            centre,
            by,
            mirror: false,
        })
    }

    fn mirror(&mut self, b: &Block, g: i64) -> Result<Kind, String> {
        if b.has('Z') || !(b.has('X') || b.has('Y')) {
            return Err("with Z, or with no X or Y".into());
        }
        let (mut centre, mut by) = match self.st.transform.kind {
            Kind::Scale { centre, by, .. } => (centre, by),
            _ => ([0.0; 3], [1.0; 3]),
        };
        for (i, l) in ['X', 'Y'].into_iter().enumerate() {
            if !b.has(l) {
                continue;
            }
            if by[i] != 1.0 {
                return Err(format!("for {l}, which is mirrored already"));
            }
            centre[i] = self.centre(b, i)?;
            by[i] = -1.0;
            if g == 1010 && centre[i] != 0.0 {
                return Err(format!(
                    "with {l} not zero (the manual gives the value as the mirror point on p.261, and work zero as the mirror point on p.423)"
                ));
            }
        }
        Ok(Kind::Scale {
            centre,
            by,
            mirror: true,
        })
    }

    /// Says in the report what is applied.
    fn tell(&mut self, b: &Block, g: i64) {
        let what = match self.st.transform.kind {
            Kind::Off => return,
            Kind::Rotate { centre, sin, cos } => format!(
                "the path is turned by {:.3} degrees about X{:.4} Y{:.4} mm",
                sin.atan2(cos).to_degrees(),
                centre[0],
                centre[1]
            ),
            Kind::Scale { centre, by, .. } => format!(
                "the path is scaled by {by:?} (X, Y, Z; -1 is a mirror) about {centre:?} mm"
            ),
            Kind::Polar { .. } => "X is a radius from work zero and Y an angle in degrees".into(),
        };
        let text = format!("G{}: {what}", fmt_code(g));
        self.note_once(b.line, "transform", text);
    }
}
