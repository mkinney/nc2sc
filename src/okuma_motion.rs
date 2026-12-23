//! The moves of the Okuma OSP reader (#8): what must be in force before a move, moves to machine
//! positions, and the words of an arc. Provenance: ncfacts `okuma-osp-p300` and `okuma-osp-p200m`
//! (the pages are in [`crate::okuma_sources`]) and our own code.

use nc_lint::token::Block;

use crate::dialect::RadiusRule;
use crate::interp::Interp;
use crate::issue::Severity;
use crate::okuma::{Modes, Refusal, refusal, whole};
use crate::words::has_centre;

/// The control refuses an arc whose radii differ by the limit or more; the limit is a parameter,
/// 0.020 mm as standard. [`RadiusRule`] refuses only above its limit, so it stands just under.
pub(crate) const ARC_RULE: RadiusRule = RadiusRule {
    max_mm: 0.019_999_9,
    abs_mm: 0.019_999_9,
    rel: 0.0,
    inch_mm: None,
};

/// How far (mm) an R may be under half the chord: float rounding of coordinates up to `size` only.
/// The control's own tolerance is a parameter, 0 as standard. In steps of 0.001 mm, half a chord that
/// is over R is so by at least 0.00000025 / chord mm, which is over 1e-10 up to a chord of 2.5 m.
fn r_rounding(size: f64) -> f64 {
    (8.0 * f64::EPSILON * size).max(1e-10)
}

/// Whether the end of an arc lies in the direction of its start, both seen from the centre. The end
/// radius may differ a little ([`ARC_RULE`]), so such an end need not be the start itself. How far
/// (mm) the end may be off that line is float rounding only: in steps of 0.001 mm, an end that is
/// off it is so by at least 0.000001 / radius mm (#114). A turn under 1e-12 radians is a full one for
/// [`Interp::arc_path`], so it is one here too.
fn same_direction(start: [f64; 2], end: [f64; 2], size: f64) -> bool {
    let radius = start[0].hypot(start[1]);
    let cross = start[0] * end[1] - start[1] * end[0];
    let dot = start[0] * end[0] + start[1] * end[1];
    dot > 0.0 && cross.abs() < r_rounding(size).max(2e-12 * radius) * radius
}

impl Interp<'_> {
    /// The move of a block with an axis word, or of an arc block with only a centre or an R.
    pub(crate) fn okuma_move(
        &mut self,
        b: &Block,
        gs: &[i64],
        modes: &mut Modes,
    ) -> Result<(), Refusal> {
        let Some(motion) = self.st.motion else {
            return refusal(
                "no-motion-mode",
                "axis words with no G0, G1, G2 or G3 in force: a parameter decides the move",
            );
        };
        if !matches!(motion, 0 | 10 | 20 | 30) {
            // Under a tapping code that is not run: already an error.
            self.st.pos = [None; 3];
            return Ok(());
        }
        if !modes.distance_set {
            let text = "no G90 or G91 before the first move: a parameter decides, G90 taken";
            self.once(b.line, Severity::Error, "distance-unset", text.into());
        }
        let one_shot = gs.contains(&160);
        let machine = if one_shot {
            whole(b, 'H', 0, 0).is_some()
        } else {
            modes.machine
        };
        let first = std::mem::take(&mut modes.after_offset);
        if (first || one_shot || machine) && !self.st.absolute {
            return refusal(
                "work-offset",
                "an incremental move right after G15, with G16 or in machine coordinates",
            );
        }
        if machine {
            if motion != 0 {
                return refusal(
                    "work-offset",
                    "a feed move or an arc in machine coordinates (H0): its path is not known",
                );
            }
            self.home_or_machine(b, 530);
            return Ok(());
        }
        if !one_shot && !modes.offset_set {
            let text = "no G15 before the first move: the control keeps the offset used last";
            self.once(b.line, Severity::Warning, "work-offset-unset", text.into());
        }
        // An arc in G18 or G19 moves Z with no Z word too (a full circle).
        let moves_z = b.has('Z') || (motion >= 20 && self.st.plane != 17);
        if moves_z && modes.length.is_none() {
            let tool = self.st.tool.map_or("the tool".into(), |t| format!("T{t}"));
            let text = format!(
                "{tool} moves in Z with no tool length offset (G56 H1 or higher) since the start, G53 or its tool change"
            );
            self.once(b.line, Severity::Error, "tool-length", text);
        }
        // G16 Hn is work offset n for its own block only (Programming Manual p.56).
        let before = self.reach.now;
        if let Some(h) = whole(b, 'H', 1, 200).filter(|_| one_shot) {
            self.reach.select(&format!("G15 H{h}"));
        }
        let moved = self.okuma_path(b, motion, modes);
        self.reach.now = before;
        if b.has('Z') {
            modes.z_length = modes.length;
        }
        moved
    }

    /// The path of a move in a work offset.
    fn okuma_path(&mut self, b: &Block, motion: i64, modes: &Modes) -> Result<(), Refusal> {
        if motion < 20 {
            self.linear(b, motion);
            return Ok(());
        }
        if !modes.plane_set {
            let text = "no G17, G18 or G19 before the first arc: a parameter decides, G17 taken";
            self.once(b.line, Severity::Error, "plane-unset", text.into());
        }
        // Before the words are read: that takes the end as one of the work offset in force.
        if let Err(text) = self.check_arc_start(b) {
            return refusal("arc", text);
        }
        if let Err(text) = self.okuma_arc_words(b, modes) {
            return refusal("arc", text);
        }
        // False is for Grbl only: here an arc that is refused is an error already.
        self.arc(b, motion == 30);
        Ok(())
    }

    /// The words of an arc are ones whose meaning does not depend on a parameter.
    fn okuma_arc_words(&mut self, b: &Block, modes: &Modes) -> Result<(), String> {
        // The two axes of the plane, the axis across it, and its centre word.
        let (u, v, across, across_centre) = match self.st.plane {
            17 => (0, 1, 'Z', 'K'),
            18 => (2, 0, 'Y', 'J'),
            _ => (1, 2, 'X', 'I'),
        };
        let axes = ['X', 'Y', 'Z'];
        if b.has('R') && has_centre(b) {
            return Err("R together with I, J or K: the control refuses it".into());
        }
        if b.has(across_centre) {
            return Err(format!("{across_centre} is not in the plane of the arc"));
        }
        if b.has(axes[u]) != b.has(axes[v]) {
            return Err(format!(
                "only one of {} and {} is given: a parameter decides if the control keeps or computes the other",
                axes[u], axes[v]
            ));
        }
        let n = 3 - u - v;
        // The same number is another place in another work offset, and for Z also with another tool
        // length offset. `target` takes the end as one of the offset in force, so this comes first.
        let shifted = (self.st.absolute && self.reach.in_other_offset(n))
            || (n == 2 && modes.length != modes.z_length);
        let scale = self.scale(b.line);
        let end = self.target(b)?;
        let (Some(u0), Some(v0), Some(u1), Some(v1)) =
            (self.st.pos[u], self.st.pos[v], end[u], end[v])
        else {
            return Err("arc from or to a position that is not known".into());
        };
        if b.word('R').is_some_and(|w| w.value == Some(0.0)) {
            return Err("R0: an arc has no zero radius".into());
        }
        let chord = (u1 - u0).hypot(v1 - v0);
        let size = [u0, v0, u1, v1]
            .into_iter()
            .fold(0.0, |m: f64, c| c.abs().max(m));
        // A word that leaves the third axis where it is makes no helix (#114).
        let same = matches!((self.st.pos[n], end[n]), (Some(p), Some(q)) if (p - q).abs() < 1e-9);
        let still = same && !shifted;
        if has_centre(b) && b.has(across) && !still {
            // The start and the end from the centre; I, J and K are incremental, 0 when left out.
            let centre = [u, v].map(|i| {
                let word = b.word(['I', 'J', 'K'][i]).and_then(|w| w.value);
                word.unwrap_or(0.0) * scale
            });
            let start = [-centre[0], -centre[1]];
            let end = [u1 - u0 - centre[0], v1 - v0 - centre[1]];
            if same_direction(start, end, size) {
                if same {
                    return Err(format!(
                        "a full turn with {across}, whose number was written with another work offset or tool length offset: it may be a helix, which must be less than one turn; move {across} in a block before the arc"
                    ));
                }
                return Err(format!(
                    "a full turn with {across}: a helix must be less than one turn"
                ));
            }
        }
        if let Some(r) = b.word('R').and_then(|w| w.value) {
            let short = chord / 2.0 - r.abs() * scale;
            if short > r_rounding(size) {
                return Err(format!(
                    "R is {short:.2e} mm less than half the distance to the end point"
                ));
            }
        }
        Ok(())
    }
}
