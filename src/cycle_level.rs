//! Where a canned cycle takes the tool beside its hole (#120): the level that an incremental R
//! counts from, and the shift off the wall at the bottom of a bore (G76, G87). What a setting of
//! the control or a missing fact leaves open goes to the travel check as a place that the tool can
//! reach. Provenance: ncfacts claims (data/ncfacts, page-checked; the pages are named below), in our
//! own words; our own code.

use nc_lint::token::Block;

use crate::catalog::{t, tr};
use crate::dialect::Control;
use crate::interp::{Interp, fmt_code};
use crate::issue::Severity;
use crate::reach::Sure;
use crate::transform::Kind;
use crate::words::has_axis;

/// The Z that the R of a cycle in G91 is a distance from.
#[derive(Debug, Clone, Copy, PartialEq)]
enum CountsFrom {
    /// The Z before the first hole: FANUC (B-64694EN-2/01 p.42 to p.64; G99 does not change that
    /// level, p.40), Centroid (CNC12 mill manual p.260) and Mazak (MATRIX EIA/ISO p.202).
    Initial,
    /// The Z at the start of the block, so after G99, or after a G98 to an R above the first Z, each
    /// block goes on from the R before it: LinuxCNC (p.962) and PathPilot (KB 1100MX p.16). It
    /// stays the same during the repeats of one block (LinuxCNC G-code page, Canned Cycles).
    Current,
    /// No fact says it (Haas, grblHAL). Mach3 and Mach4 cycles are not run in G91.
    Unknown,
}

fn counts_from(c: Control) -> CountsFrom {
    match c {
        Control::Fanuc | Control::Centroid | Control::Mazak => CountsFrom::Initial,
        Control::LinuxCnc | Control::Tormach => CountsFrom::Current,
        _ => CountsFrom::Unknown,
    }
}

/// A shift at the bottom of a bore (mm).
#[derive(Debug, Clone, Copy)]
enum Off {
    /// Q, in a direction that the control has in a setting.
    Any(f64),
    /// I and J on Haas, with their signs.
    To([f64; 2]),
}

impl Off {
    fn size(self) -> f64 {
        match self {
            Off::Any(q) => q.abs(),
            Off::To([i, j]) => i.hypot(j),
        }
    }
}

/// The shift in force, kept while a cycle is.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Shift {
    /// By the words of the program. A number without a decimal point is in the smallest unit here,
    /// where the control may read it so.
    sure: Option<Off>,
    /// The size of the same words in whole units, when one has no decimal point.
    whole: Option<f64>,
    /// The size of a Q that may be in force too, and why.
    other: Option<(f64, &'static str)>,
}

impl Shift {
    fn largest(&self) -> f64 {
        let sure = self.sure.map_or(0.0, Off::size);
        sure.max(self.whole.unwrap_or(0.0))
    }
}

/// A word in both readings of a number without a decimal point (mm): the smallest unit, and whole
/// units. They are the same number when the point is there, or when the control has one reading.
#[derive(Debug, Clone, Copy, Default)]
struct Length {
    small: f64,
    whole: f64,
}

impl Interp<'_> {
    /// An incremental cycle counts R from the Z where the tool is now.
    pub(crate) fn r_from_here(&self) -> bool {
        counts_from(self.d.control) == CountsFrom::Current
    }

    /// The Z that the R `r` of an incremental cycle block counts from; `initial` is the one before
    /// the first hole. Where no fact says it, that one is taken, the other reading is followed too
    /// (its level goes to `cycle.other`), and a block where the two differ is a warning.
    pub(crate) fn r_base(&mut self, line: usize, initial: Option<f64>, r: f64) -> Option<f64> {
        let here = self.st.pos[2];
        match counts_from(self.d.control) {
            CountsFrom::Initial => initial,
            CountsFrom::Current => here,
            CountsFrom::Unknown => {
                let first = initial?;
                let here = self.st.cycle.other.or(here)?;
                if (here - first).abs() > 1e-9 {
                    let text = tr!("cycle_level.r_not_sure", control = self.d.name);
                    self.once(line, Severity::Warning, "cycle", text);
                }
                self.st.cycle.other = Some(here + r);
                Some(first)
            }
        }
    }

    /// The levels of the holes of a block in the other reading of an incremental R, for the travel
    /// check; `z` is the distance from R to the bottom. Then the level that this reading ends at.
    pub(crate) fn other_levels(&mut self, line: usize, initial: Option<f64>, z: f64) {
        let Some(r) = self.st.cycle.other else {
            return;
        };
        for level in [r, r + z] {
            let at = self.st.transform.apply([None, None, Some(level)])[2];
            let why = t("cycle_level.why_r");
            self.reach
                .may_go(line, 2, at.unwrap_or(level), Sure::No, why);
        }
        if !self.st.retract_r {
            let higher = self.d.g98_higher_of_initial_and_r;
            self.st.cycle.other = initial.map(|i| if higher { i.max(r) } else { i });
        }
    }

    /// The smallest unit is 0.001 mm or 0.0001 inch (as in `check_whole_numbers`).
    fn length(&self, b: &Block, letter: char, scale: f64) -> Option<Length> {
        let w = b.word(letter)?;
        let whole = w.value? * scale;
        let point = w.has_decimal || !self.d.whole_number_is_smallest_unit;
        let unit = match (point, scale == 1.0) {
            (true, _) => 1.0,
            (false, true) => 0.001,
            (false, false) => 0.0001,
        };
        let small = whole * unit;
        Some(Length { small, whole })
    }

    /// Keeps the Q, and on Haas the I and J, of a cycle block. The Q is one word for all cycles
    /// (FANUC B-64694EN-2/01 p.47). I and J count only when there is no Q (Haas 96-8210 p.406); no
    /// fact says if a Q of an earlier block still counts then, so it is kept as a doubt.
    pub(crate) fn keep_shift(&mut self, b: &Block, m: i64, scale: f64) {
        let [q, i, j] = ['Q', 'I', 'J'].map(|l| self.length(b, l, scale));
        if let Some(q) = q {
            self.st.cycle.shift = Shift {
                sure: Some(Off::Any(q.small)),
                whole: (q.small != q.whole).then_some(q.whole.abs()),
                other: None,
            };
        } else if self.d.control == Control::Haas && m == 760 && (i.is_some() || j.is_some()) {
            let (i, j) = (i.unwrap_or_default(), j.unwrap_or_default());
            let (small, whole) = ([i.small, j.small], [i.whole, j.whole]);
            let old = self.st.cycle.shift;
            let other = match old.sure {
                Some(Off::Any(_)) => Some((old.largest(), t("cycle_level.why_old_q"))),
                _ => old.other,
            };
            self.st.cycle.shift = Shift {
                sure: Some(Off::To(small)),
                whole: (small != whole).then_some(Off::To(whole).size()),
                other,
            };
        }
    }

    /// A FANUC block with K0 drills nothing. Its data is stored (B-64694EN-2/01 p.40), but a Q only
    /// in a block that drills (p.47): the shift `before` it is in force, and its Q is a doubt.
    pub(crate) fn shift_of_k0(&mut self, b: &Block, before: Shift) {
        if self.d.control == Control::Fanuc && b.has('Q') {
            let other = Some((self.st.cycle.shift.largest(), t("cycle_level.why_k0")));
            self.st.cycle.shift = Shift { other, ..before };
        }
    }

    /// A Q, or on Haas an I or J, in a block with no axis word while a cycle is in force. FANUC does
    /// not store it (B-64694EN-2/01 p.47) and Mazak does (MATRIX EIA/ISO p.204). On the others no
    /// fact says it, so the larger of the two shifts counts.
    pub(crate) fn lone_shift(&mut self, b: &Block) {
        let haas = self.d.control == Control::Haas;
        let named = b.has('Q') || (haas && (b.has('I') || b.has('J')));
        if self.d.control == Control::Fanuc || has_axis(b) || !named {
            return;
        }
        let scale = self.scale(b.line);
        let [q, i, j] = ['Q', 'I', 'J'].map(|l| self.length(b, l, scale).unwrap_or_default());
        let side = |i: f64, j: f64| if haas { i.hypot(j) } else { 0.0 };
        let small = q.small.abs().max(side(i.small, j.small));
        let whole = q.whole.abs().max(side(i.whole, j.whole));
        if whole > 0.0 {
            let old = self.st.cycle.shift;
            let doubt = old.whole.is_some() || small != whole;
            self.st.cycle.shift = Shift {
                sure: Some(Off::Any(old.sure.map_or(0.0, Off::size).max(small))),
                whole: doubt.then_some(old.largest().max(whole)),
                other: old.other,
            };
        }
    }

    /// The tool moves off the wall at the bottom of a bore, by Q or by I and J, before it goes up:
    /// G76 on FANUC (p.46), Haas (96-8210 p.405, p.406), Centroid (p.258) and Mazak, whose facts
    /// give Q no meaning, and G87 on FANUC (p.62). The direction of Q is in a setting: parameter 5148
    /// (p.47, p.63), Setting 27 (p.406) or parameter 136 (p.263), so each one is checked. The cut
    /// does not show the shift. `hole` is programmed; a rotation, mirror or scaling leaves the
    /// direction of I and J open too.
    pub(crate) fn bore_shift(&mut self, line: usize, m: i64, hole: [f64; 2]) {
        let shifts = m == 760 || (m == 870 && self.d.control == Control::Fanuc);
        let at = self
            .st
            .transform
            .apply([Some(hole[0]), Some(hole[1]), None]);
        let [Some(x), Some(y), _] = at else {
            return;
        };
        if !shifts {
            return;
        }
        let Shift { sure, whole, other } = self.st.cycle.shift;
        let plain = matches!(self.st.transform.kind, Kind::Off | Kind::Polar { .. });
        let why = match self.d.control {
            Control::Fanuc => t("cycle_level.why_fanuc"),
            Control::Haas => t("cycle_level.why_haas"),
            Control::Centroid => t("cycle_level.why_centroid"),
            _ => t("cycle_level.why_bore"),
        };
        match sure {
            Some(Off::To([i, j])) if plain => {
                let z = self.st.pos[2];
                self.reach.see(line, [Some(x + i), Some(y + j), z]);
                self.reach.see(line, [Some(x), Some(y), z]);
            }
            Some(off) => self.each_side(line, [x, y], off.size(), Sure::Yes, why),
            None => {}
        }
        if let Some(by) = whole {
            let why = t("cycle_level.why_no_point");
            self.each_side(line, [x, y], by, Sure::No, why);
        }
        if let Some((by, why)) = other {
            self.each_side(line, [x, y], by, Sure::No, why);
        }
    }

    fn each_side(&mut self, line: usize, at: [f64; 2], by: f64, sure: Sure, why: &'static str) {
        let size = self.st.transform.factors();
        for (axis, at) in at.into_iter().enumerate() {
            let by = by * size[axis].max(1.0);
            self.reach.may_go(line, axis, at - by, sure, why);
            self.reach.may_go(line, axis, at + by, sure, why);
        }
    }

    /// Haas goes above R by Setting 52 to clear the chips, in G83 (96-8210 p.413) and in G73 with K
    /// and Q (Workbook p.98). No program shows how far, so with a travel a note says it.
    pub(crate) fn chip_clearing(&mut self, b: &Block, m: i64) {
        let clears = m == 830 || (m == 730 && b.has('K') && b.has('Q'));
        if self.reach.is_on() && self.d.control == Control::Haas && clears {
            let text = tr!("cycle_level.setting_52", code = fmt_code(m));
            self.note_once(b.line, "travel-setting", text);
        }
    }
}
