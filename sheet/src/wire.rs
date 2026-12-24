//! Wire EDM programs in two axes (#28): the wire's path with the offset of G41 or G42, the start
//! holes, the passes, and what falls out. The grid, the pieces and the offset are the ones of the
//! other 2D cutting programs; the reader and the checks are here, since a wire is threaded and not
//! switched on, and the workpiece round an opening can be the part.
//! Provenance: our own code; the control facts are in codes.rs.

mod again;
pub mod check;
pub mod closing;
pub mod codes;
pub mod corner;
pub mod drawn;
mod drops;
mod laps;
pub mod look;
pub mod marks;
mod moves;
pub mod notch;
mod plain;
pub mod read;
pub(crate) mod run;
mod skims;
mod slits;
pub mod sort;
pub mod stops;
mod whole;

use std::collections::BTreeMap;

use gcode_sim::catalog::{t, tr};
use gcode_sim::issue::Units;

use crate::geom::P;

/// What a wire program needs besides itself. Lengths are in mm.
#[derive(Debug, Clone, Default)]
pub struct Options {
    /// The value of each offset register: `H001` is 1.
    pub offsets: BTreeMap<u32, f64>,
    /// The kerf width of each cutting condition: `C001` is 1.
    pub kerfs: BTreeMap<u32, f64>,
    /// The unit that the control is set to, when the program does not say it.
    pub units: Option<Units>,
}

impl Options {
    pub fn is_empty(&self) -> bool {
        self.offsets.is_empty() && self.kerfs.is_empty() && self.units.is_none()
    }

    /// Reads `H001=0.165,H002=0.145` (`letter` H) or `C001=0.33` (`letter` C).
    pub fn list(arg: &str, letter: char, text: &str) -> Result<BTreeMap<u32, f64>, String> {
        let bad = || {
            tr!(
                "sheet.wire.bad_list",
                option = arg,
                letter = letter,
                given = text
            )
        };
        let mut out = BTreeMap::new();
        for one in text.split(',') {
            let (name, value) = one.split_once('=').ok_or_else(bad)?;
            let number = name
                .trim()
                .strip_prefix([letter, letter.to_ascii_lowercase()])
                .filter(|n| n.chars().all(|c| c.is_ascii_digit()))
                .and_then(|n| n.parse().ok())
                .ok_or_else(bad)?;
            let value: f64 = value.trim().parse().map_err(|_| bad())?;
            if letter == 'H' && value < 0.0 {
                return Err(tr!("sheet.wire.negative_offset", given = one.trim()));
            }
            if !value.is_finite() || (letter == 'C' && value <= 0.0) {
                return Err(bad());
            }
            if out.insert(number, value).is_some() {
                return Err(bad());
            }
        }
        Ok(out)
    }

    pub fn unit(text: &str) -> Result<Units, String> {
        match text {
            "mm" => Ok(Units::Mm),
            "inch" => Ok(Units::Inch),
            _ => Err(tr!("sheet.wire.bad_unit", given = text)),
        }
    }
}

/// One run of the wire with the power on, in the order of the cuts.
#[derive(Debug, Clone, PartialEq)]
pub struct Pass {
    pub line: usize,
    /// Which threading of the wire it belongs to.
    pub thread: usize,
    /// Passes of one chain follow each other with no rapid between them.
    pub chain: usize,
    /// The first pass after the wire was threaded.
    pub fresh: bool,
    /// Where the wire was threaded.
    pub start: P,
    /// The number of stops (M00, M01) before it.
    pub stops: usize,
    pub condition: Option<u32>,
    pub register: Option<u32>,
    /// The size of the offset (mm), 0 with none.
    pub offset: f64,
    /// The kerf width is twice the offset: nobody gave it.
    pub derived: bool,
    /// Its programmed contour does not close: the end and the start of the contour.
    pub open: Option<[P; 2]>,
}

/// A rapid while the wire is threaded.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rapid {
    pub line: usize,
    /// The number of passes and of stops before it.
    pub after: usize,
    pub stops: usize,
    /// The operator can have threaded the wire after it, at an M01 that a setting switches.
    pub perhaps: bool,
    /// Only an M01 before it lets the operator cut a wire that was threaded by hand.
    pub kept: bool,
    pub from: P,
    pub to: P,
}

/// What the reader found besides the moves.
#[derive(Debug, Clone, Default)]
pub struct Wired {
    pub passes: Vec<Pass>,
    pub rapids: Vec<Rapid>,
    pub stops: Vec<stops::Stop>,
    /// The contours with G41 or G42, as they are programmed.
    pub drawn: Vec<drawn::Drawn>,
}

/// What the run does not model for a wire.
pub const LIMITS: &[&str] = &[
    "sheet.wire.limit_upright",
    "sheet.lib.straight_edges_arcs_placed",
    "sheet.wire.limit_approach",
    "sheet.wire.limit_slug",
    "sheet.wire.limit_hole",
    "sheet.wire.limit_values",
    "sheet.lib.all_work_offsets_taken",
];

/// The options for a wire are given for a control that has none.
pub fn not_a_wire(control: &str) -> String {
    tr!(
        "sheet.wire.options_for_wire_only",
        options = t("sheet.wire.option_names"),
        control = control
    )
}
