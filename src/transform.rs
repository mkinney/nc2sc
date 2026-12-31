//! Coordinate transforms: rotation (G68), mirror (G51.1, Haas G101), polar coordinates (G16) and
//! scaling (G51), one at a time, in the XY plane. The interpreter keeps programmed coordinates in
//! `State::pos`; [`Transform::apply`] gives the place of the tool for them.
//! Provenance: plane geometry, our own code; the control facts are ncfacts claims, in our own words:
//! - FANUC (B-64694EN-2/01): G68 centre, angle and what is refused under it p.199 to p.201, G16
//!   p.32 to p.36; (D74F-0210-PB11/02.1): G51 p.160, G51.1 and G50.1 p.161.
//! - Haas (96-8210 Rev V): G68 p.397 to p.400, G51 p.387 to p.392, G101 p.261 and p.423.
//! - Centroid (CNC12 mill manual): G51 p.251 and p.252. G68 (#85): M-Series Mill Operators Manual,
//!   CNC12 V4.20, printed p.225: X and Y are the centre in G17, R is in degrees, and the figures
//!   turn counterclockwise for R45. Its p.284: without a centre, a machine parameter decides, for
//!   G51 too (#133; its p.219 names only the position of the tool).

use crate::catalog;
use crate::catalog::tr;
use nc_lint::token::Block;

use crate::dialect::Control;
use crate::interp::Interp;
use crate::issue::Severity;
use crate::motion::Arc;
use crate::words::has_centre;

/// Words that a mirror or scaling code would take from a move of its block, so that the move would be
/// missing with nothing said. `own` is the last motion code of the block, `modal` the one in force.
pub(crate) fn lost_move(
    b: &Block,
    g: i64,
    own: Option<i64>,
    modal: Option<i64>,
) -> Option<&'static str> {
    // G50.1 names its axes with zeros (D74F-0210-PB11/02.1 p.161).
    let moves = |l: char| b.word(l).is_some_and(|w| w.value != Some(0.0));
    let z = b.has('Z') && own.is_some_and(|m| m != 800);
    if g == 501 && (z || ['X', 'Y', 'Z'].into_iter().any(moves)) {
        return Some(catalog::t("transform.axis_word_may_move"));
    }
    // I, J and K on a G51 are its factors, or an error already. The R of a G68 is its angle, and a Haas
    // G100 or G101 block makes no move (96-8210 p.423).
    let arc = match g {
        501 | 511 => b.has('R') || has_centre(b),
        510 => b.has('R'),
        _ => false,
    };
    (arc && matches!(own.or(modal), Some(20 | 30))).then_some(catalog::t("transform.words_arc"))
}

/// A point; an axis that is not known is `None`.
type Point = [Option<f64>; 3];

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(crate) enum Kind {
    #[default]
    Off,
    /// About a point in XY.
    Rotate {
        centre: [f64; 2],
        sin: f64,
        cos: f64,
    },
    /// Each axis about a centre; a mirrored axis has the factor -1.
    Scale {
        centre: [f64; 3],
        by: [f64; 3],
        mirror: bool,
    },
    /// X is a radius (mm) and Y an angle (degrees), kept from block to block.
    Polar {
        radius: Option<f64>,
        angle: Option<f64>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(crate) struct Transform {
    pub kind: Kind,
    /// Axes that the last change of the transform touched and that no absolute word has set since:
    /// the facts do not say from which value the control goes on.
    pub loose: [bool; 3],
    /// Axes whose value the start or the end of a rotation, mirror or scaling changed, and that no
    /// move in G90 has given since (#117, #238). A move that leaves the axis out does not make it
    /// known, as it does for `loose`.
    pub open: [bool; 3],
    /// No move yet since a rotation, mirror or scaling started or ended.
    pub first: bool,
    /// AI contour control is on (FANUC G5.1, G8): no polar coordinates then.
    pub ai_contour: bool,
}

impl Transform {
    /// The place of the tool for a programmed point.
    pub fn apply(&self, p: Point) -> Point {
        match self.kind {
            Kind::Off | Kind::Polar { .. } => p,
            Kind::Rotate { centre, sin, cos } => turn(p, centre, sin, cos),
            Kind::Scale { centre, by, .. } => {
                std::array::from_fn(|i| p[i].map(|v| centre[i] + by[i] * (v - centre[i])))
            }
        }
    }

    /// The programmed point for a place of the tool.
    pub fn invert(&self, p: Point) -> Point {
        match self.kind {
            Kind::Off | Kind::Polar { .. } => p,
            Kind::Rotate { centre, sin, cos } => turn(p, centre, -sin, cos),
            Kind::Scale { centre, by, .. } => {
                std::array::from_fn(|i| p[i].map(|v| centre[i] + (v - centre[i]) / by[i]))
            }
        }
    }

    /// The place of a whole arc in XY, as [`Self::apply`] puts its chords. The factors of X and Y
    /// have one size here ([`Interp::arc_allowed`]); one mirrored axis turns the arc over.
    pub fn arc(&self, a: Arc) -> Arc {
        let (centre, start, sweep, size) = match self.kind {
            Kind::Off | Kind::Polar { .. } => return a,
            Kind::Rotate { centre, sin, cos } => {
                let [x, y] = a.centre;
                let (dx, dy) = (x - centre[0], y - centre[1]);
                let at = [
                    centre[0] + dx * cos - dy * sin,
                    centre[1] + dx * sin + dy * cos,
                ];
                (at, a.start + sin.atan2(cos), a.sweep, 1.0)
            }
            Kind::Scale { centre, by, .. } => {
                let at = std::array::from_fn(|i| centre[i] + by[i] * (a.centre[i] - centre[i]));
                let start = (by[1] * a.start.sin()).atan2(by[0] * a.start.cos());
                (at, start, a.sweep * (by[0] * by[1]).signum(), by[0].abs())
            }
        };
        Arc {
            moves: a.moves,
            centre,
            radius: a.radius * size,
            start,
            sweep,
        }
    }

    pub fn touches(&self) -> [bool; 3] {
        match self.kind {
            Kind::Off | Kind::Polar { .. } => [false; 3],
            Kind::Rotate { .. } => [true, true, false],
            Kind::Scale { by, .. } => by.map(|k| k != 1.0),
        }
    }

    /// The axes that are open when this transform changes to `new`: those that were, and each axis that
    /// one of the two touches and whose value `at` before the change is not the value `now` that gives
    /// the same place after it (#117, #238). No fact says from which of the two the control goes on.
    /// Where they are the same, it is no question.
    pub fn open_after(&self, new: &Self, at: Point, now: Point) -> [bool; 3] {
        let (was, is) = (self.touches(), new.touches());
        std::array::from_fn(|i| {
            let same = matches!((at[i], now[i]), (Some(a), Some(b)) if (a - b).abs() < 1e-6);
            self.open[i] || ((was[i] || is[i]) && !same)
        })
    }

    /// The size of the factor of each axis.
    pub fn factors(&self) -> [f64; 3] {
        match self.kind {
            Kind::Scale { by, .. } => by.map(f64::abs),
            _ => [1.0; 3],
        }
    }

    pub fn name(&self) -> &'static str {
        match self.kind {
            Kind::Off => catalog::t("transform.no_transform"),
            Kind::Rotate { .. } => catalog::t("transform.rotation_g68"),
            Kind::Scale { mirror: true, .. } => catalog::t("transform.mirror"),
            Kind::Scale { .. } => catalog::t("transform.scaling_g51"),
            Kind::Polar { .. } => catalog::t("transform.polar_coordinates_g16"),
        }
    }
}

fn turn(p: Point, c: [f64; 2], sin: f64, cos: f64) -> Point {
    let (Some(x), Some(y)) = (p[0], p[1]) else {
        return [None, None, p[2]];
    };
    let (dx, dy) = (x - c[0], y - c[1]);
    [
        Some(c[0] + dx * cos - dy * sin),
        Some(c[1] + dx * sin + dy * cos),
        p[2],
    ]
}

/// Sine and cosine of an angle in degrees, exact at the quarter turns.
pub(crate) fn sin_cos(deg: f64) -> (f64, f64) {
    match deg.rem_euclid(360.0) {
        0.0 => (0.0, 1.0),
        90.0 => (1.0, 0.0),
        180.0 => (0.0, -1.0),
        270.0 => (-1.0, 0.0),
        d => d.to_radians().sin_cos(),
    }
}

impl Interp<'_> {
    /// Checks a move against the axes that are loose since the last change of the transform. In a
    /// `cycle` the Z word is a depth, not an end point. `zero_stays`: the way to a G28 or G30,
    /// where incremental zeros move nothing, so such a block is not the first move. That holds on
    /// an axis that the transform left alone; a loose axis may move on a zero too. An axis that is
    /// `open` stays so until a move in G90 names it, in this block or a later one.
    pub(crate) fn settle_loose(
        &mut self,
        b: &Block,
        cycle: bool,
        zero_stays: bool,
    ) -> Result<(), String> {
        let t = self.st.transform;
        let word = |l: char| b.word(l).and_then(|w| w.value);
        let still = zero_stays
            && !self.st.absolute
            && ['X', 'Y', 'Z']
                .into_iter()
                .all(|l| word(l).is_none_or(|v| v == 0.0));
        if cycle && t.loose[2] {
            return Err(catalog::t("transform.give_move_after_g51").into());
        }
        if cycle && t.factors()[2] != 1.0 && self.d.control != Control::Haas {
            return Err(catalog::t("transform.cycle_scaled_g51_no").into());
        }
        let named = [b.has('X'), b.has('Y'), b.has('Z') && !cycle];
        let xy = named[0] || named[1];
        for (i, l) in ['X', 'Y', 'Z'].into_iter().enumerate() {
            // The first move is absolute on each axis, also on one that the transform left alone
            // (FANUC B-64694EN-2/01 p.201, for G69).
            if still && b.has(l) && t.loose[i] {
                return Err(tr!("transform.g91_after_rotation_mirror", axis = l));
            }
            if !self.st.absolute && b.has(l) && (t.loose[i] || (t.first && !still)) {
                return Err(tr!("transform.incremental_first_move_after", axis = l));
            }
            // The Z of a cycle is a depth: `cycle_needs_z` looks at an open Z.
            if !self.st.absolute && b.has(l) && t.open[i] && !(cycle && i == 2) {
                return Err(tr!("transform.axis_open", axis = l));
            }
        }
        for (i, l) in ['X', 'Y', 'Z'].into_iter().enumerate() {
            // Named here is named in G90: in G91 an open axis is an error above.
            self.st.transform.open[i] &= !named[i];
            if !t.loose[i] || !(named[i] || xy) {
                continue;
            }
            if named[i] {
                // Absolute, so it is known again.
            } else if i < 2 && matches!(t.kind, Kind::Rotate { .. }) {
                return Err(catalog::t("transform.first_move_after_g68").into());
            } else if self.st.pos[i].is_some() {
                let text = tr!("transform.not_first_move_after", axis = l);
                self.issue(b.line, Severity::Warning, "transform", text);
            }
            self.st.transform.loose[i] = false;
        }
        self.st.transform.first &= still;
        Ok(())
    }

    /// The cycle `m` goes back to the Z that it starts from, so an open Z is an error (#117). A block
    /// with a repeat count of 0 drills nothing: it does not need Z, and Z stays open for the next hole.
    pub(crate) fn cycle_needs_z(&self, b: &Block, m: i64) -> Result<(), String> {
        if self.st.transform.open[2] && self.repeat_count(b, m) != Ok(0) {
            return Err(tr!("transform.axis_open", axis = 'Z'));
        }
        Ok(())
    }

    /// A G68 on Centroid needs both X and Y: bit 4 of machine parameter 2 sets whether a centre that is
    /// not given is zero or the position of the tool (CNC12 V4.20 mill manual p.225 and p.284).
    pub(crate) fn needs_centre(&self, b: &Block) -> Result<(), String> {
        if self.d.control == Control::Centroid && !(b.has('X') && b.has('Y')) {
            return Err(catalog::t("transform.no_centre_setting_control").into());
        }
        Ok(())
    }

    /// The same for one `axis` that a G51 on Centroid scales or mirrors (#133). The G51 section gives
    /// the position of the tool (p.219), the table of parameter 2 zero unless its bit 4 is set (p.284).
    /// On FANUC no fact names the centre of an axis that is not given.
    pub(crate) fn needs_axis_centre(&self, b: &Block, axis: char) -> Result<(), String> {
        match self.d.control {
            Control::Centroid if !b.has(axis) => {
                Err(tr!("transform.no_axis_setting_control", axis = axis))
            }
            Control::Fanuc if !b.has(axis) => {
                Err(catalog::t("transform_codes.without_all_no_fact").into())
            }
            _ => Ok(()),
        }
    }

    /// The position of the tool as the centre of a transform. The travel check keeps the work offsets
    /// apart (#18), and the centre is a place in the one in force.
    pub(crate) fn centre_here(&self, axis: usize, l: char) -> Result<f64, String> {
        match self.st.pos[axis] {
            None => Err(tr!("transform.no_axis_from_unknown", axis = l)),
            // The facts say "current position" and "last commanded position" (Haas 96-8210 p.398 and
            // p.388), not which value that is after a cancel (#117).
            Some(_) if self.st.transform.loose[axis] => {
                Err(tr!("transform.no_axis_right_after", axis = l))
            }
            Some(_) if self.st.transform.open[axis] => {
                Err(tr!("transform.no_axis_while_open", axis = l))
            }
            Some(_) if self.reach.of_another(axis, self.st.tool) => {
                Err(tr!("transform.no_axis_from_other_offset", axis = l))
            }
            Some(v) => Ok(v),
        }
    }

    /// X and Y of a block in polar coordinates; `None` when they are not polar, or not named.
    pub(crate) fn polar_xy(&mut self, b: &Block, scale: f64) -> Result<Option<[f64; 2]>, String> {
        let absolute = self.st.absolute;
        let Kind::Polar { radius, angle } = &mut self.st.transform.kind else {
            return Ok(None);
        };
        let word = |l: char| b.word(l).and_then(|w| w.value);
        if !(b.has('X') || b.has('Y')) {
            return Ok(None);
        }
        if !absolute {
            return Err(catalog::t("transform.polar_coordinates_g16_g91").into());
        }
        *radius = word('X').map(|v| v * scale).or(*radius);
        *angle = word('Y').or(*angle);
        let (Some(r), Some(a)) = (*radius, *angle) else {
            return Err(catalog::t("transform.first_move_after_g16").into());
        };
        let (sin, cos) = sin_cos(a);
        Ok(Some([r * cos, r * sin]))
    }

    /// What the transform in force does not allow on an arc in the plane of axes `a` and `bb`.
    pub(crate) fn arc_allowed(&self, b: &Block, a: usize, bb: usize) -> Result<(), String> {
        let t = self.st.transform;
        if t.first || t.loose[a] || t.loose[bb] {
            return Err(catalog::t("transform.arc_first_move_after").into());
        }
        if let Some(i) = [a, bb].into_iter().find(|i| t.open[*i]) {
            return Err(tr!("transform.axis_open", axis = ['X', 'Y', 'Z'][i]));
        }
        let centre = ['I', 'J', 'K'].into_iter().any(|l| b.has(l));
        if matches!(t.kind, Kind::Polar { .. }) && (centre || !b.has('R')) {
            return Err(catalog::t("transform.arc_polar_coordinates_g16").into());
        }
        let k = t.factors();
        if k[a] != k[bb] {
            return Err(catalog::t("transform.arc_uneven_scaling_g51").into());
        }
        Ok(())
    }
}
