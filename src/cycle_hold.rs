//! The repeat count of a canned cycle (K or L), and the X and Y of a cycle block that drills nothing
//! because its count is 0 (#117).
//! Provenance: ncfacts claims, in our own words, with their pages at each function; our own code.

use nc_lint::token::{Block, Word};

use crate::dialect::Control;
use crate::interp::{Interp, MoveKind, fmt_code};
use crate::issue::Severity;
use crate::mazak_words::whole;
use crate::transform::Kind;

const AXES: [char; 2] = ['X', 'Y'];

impl Interp<'_> {
    /// How many times the block runs the cycle `m`; `Err` when the control refuses the count, or no
    /// fact explains it. The word is K on FANUC (0i-F Plus MC manual p.48 and p.207) and Centroid
    /// (CNC12 mill manual p.259), and L on the others (LinuxCNC p.966, PathPilot KB 1100MX p.17, Haas
    /// NGC p.412, Mazak MATRIX EIA/ISO p.202, Mach3 p.130, Mach4 p.59). FANUC has L in its Series 15
    /// format only (p.207), which G84.2 and G84.3 are of (p.77). Haas K on G83 is a peck depth, and
    /// Centroid L on G83 a dwell (p.267). LinuxCNC (p.963) and PathPilot (KB 1100MX p.16) refuse 0.
    pub(crate) fn repeat_count(&self, b: &Block, m: i64) -> Result<usize, String> {
        let c = self.d.control;
        // The word of the count, and one that is no count on this control.
        let (l, other) = match c {
            Control::Fanuc if matches!(m, 842 | 843) => ('L', Some('K')),
            Control::Fanuc => ('K', Some('L')),
            Control::Centroid => ('K', (m != 830).then_some('L')),
            _ => ('L', None),
        };
        let is_one = |w: &Word| w.value == Some(1.0) && whole(&w.raw);
        // grblHAL's own document marks its L as uncertain (p.12).
        if c == Control::GrblHal && b.word(l).is_some_and(|w| !is_one(w)) {
            return Err(
                "L (repeat) in a cycle not simulated: the grblHAL document is not sure of it"
                    .into(),
            );
        }
        if let Some(o) = other
            && b.word(o).is_some_and(|w| !is_one(w))
        {
            return Err(format!(
                "{o} in G{}: no fact says what it does on this control, whose repeat count is {l}",
                fmt_code(m)
            ));
        }
        // The text is read too: L1.00000000000000001 is 1 as a floating-point number.
        let written = b.word(l);
        let count = written.and_then(|w| w.value).unwrap_or(1.0);
        if count < 0.0 || count.fract() != 0.0 || written.is_some_and(|w| !whole(&w.raw)) {
            return Err(format!(
                "the repeat count {l} is not a whole number from zero up"
            ));
        }
        if count == 0.0 {
            match c {
                Control::LinuxCnc | Control::Tormach => {
                    return Err(format!(
                        "a repeat count of 0 ({l}0): {} does not allow it",
                        self.d.name
                    ));
                }
                Control::Centroid => {
                    return Err("K0 in a cycle: no fact says what it does on this control".into());
                }
                _ => {}
            }
        }
        Ok(count as usize)
    }

    /// X and Y of a cycle block; `polar` when polar coordinates give them.
    pub(crate) fn cycle_xy(
        &self,
        b: &Block,
        polar: Option<[f64; 2]>,
        scale: f64,
    ) -> [Option<f64>; 2] {
        if let Some([x, y]) = polar {
            return [Some(x), Some(y)];
        }
        std::array::from_fn(|i| match b.word(AXES[i]).and_then(|w| w.value) {
            Some(v) if self.st.absolute => Some(v * scale),
            Some(v) => self.st.pos[i].map(|p| p + v * scale),
            None => self.st.pos[i],
        })
    }

    /// Tells the travel check which of X and Y are of the work offset in force.
    pub(crate) fn cycle_xy_written(&mut self, b: &Block, polar: bool) {
        if !self.st.absolute {
            return;
        }
        for (axis, l) in AXES.into_iter().enumerate() {
            // In polar coordinates X or Y gives both.
            if polar || b.has(l) {
                self.reach.written(axis, self.st.tool);
            }
        }
    }

    /// Haas: X and Y in a block with L0 move the tool there, with no Z operation, and the cycle stays
    /// in force (96-8210 Rev V p.465). The move is a rapid, as between two holes (p.462), at the Z
    /// where the tool is. False: the block does not move.
    pub(crate) fn l0_move(&mut self, b: &Block, polar: Option<[f64; 2]>, scale: f64) -> bool {
        if self.d.control != Control::Haas || !AXES.into_iter().any(|l| b.has(l)) {
            return false;
        }
        let [x, y] = self.cycle_xy(b, polar, scale);
        for (l, to) in AXES.into_iter().zip([x, y]) {
            if b.has(l) && to.is_none() {
                let text = format!("incremental {l} from an unknown position");
                self.issue(b.line, Severity::Error, "cycle", text);
            }
        }
        self.cycle_xy_written(b, polar.is_some());
        self.emit(b.line, MoveKind::Rapid, [x, y, self.st.pos[2]], true);
        true
    }

    /// Notes the X and Y of a block that drills nothing, when they are not where the next hole is
    /// taken to be without them. FANUC K0 stores the cycle and drills nothing (D74F-0210-PB11/02.1
    /// p.180); neither that page nor a Mach page says if the control keeps the X or Y for the next
    /// hole. The same number in another work offset is another place. `before` is the transform before
    /// the block: polar coordinates keep a radius and an angle in it.
    pub(crate) fn hold_xy(&mut self, b: &Block, scale: f64, before: Kind) {
        for (i, l) in AXES.into_iter().enumerate() {
            let Some(v) = b.word(l).and_then(|w| w.value) else {
                continue;
            };
            let same = |old: Option<f64>, new: f64| old.is_some_and(|o| (o - new).abs() < 1e-9);
            let stays = match before {
                Kind::Polar { radius, .. } if i == 0 => same(radius, v * scale),
                Kind::Polar { angle, .. } => same(angle, v),
                _ if self.st.absolute => same(self.st.pos[i], v * scale),
                // An incremental zero says nothing about a word that an earlier block gave.
                _ if v == 0.0 => continue,
                _ => false,
            };
            self.st.cycle.held[i] = !stays || self.reach.in_other_offset(i);
        }
    }

    /// True: the hole needs an X or Y that only a block with a repeat count of 0 gave, because it
    /// leaves the axis out or is incremental on it. An error, and the hole is not drilled.
    pub(crate) fn held_xy_fault(&mut self, b: &Block) -> bool {
        let held = std::mem::take(&mut self.st.cycle.held);
        let absolute = self.st.absolute;
        let lost = (AXES.into_iter().zip(held)).find(|&(l, held)| held && !(absolute && b.has(l)));
        let Some((l, _)) = lost else {
            return false;
        };
        let what = if b.has(l) {
            format!("the {l} of this hole is incremental")
        } else {
            format!("this hole has no {l}")
        };
        let text = format!(
            "{what}, and the {l} before it is in a block with a repeat count of 0: no fact says if the control keeps it; give {l} in this block, in G90"
        );
        self.issue(b.line, Severity::Error, "cycle", text);
        (0..2).for_each(|axis| self.forget(axis));
        true
    }
}
