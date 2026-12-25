//! The options that only a laser, a waterjet or a cut with tabs needs (#25, #26).
//! Provenance: our own code.

use gcode_sim::catalog::tr;

use crate::codes::{Jet, Process, Table};
use crate::geom::P;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ProcessOptions {
    /// Laser: the lowest S that cuts through the sheet; a lower one marks it. The program does not
    /// say what a power does to the material. Without it, each S above zero cuts through.
    pub cut_power: Option<f64>,
    /// Waterjet: the M codes of the water and the abrasive.
    pub jet: Jet,
    /// The widest tab (micro-joint, mm) that the cuts leave on purpose.
    pub tabs: Option<f64>,
    /// Places in metal that may stay on the sheet in a notch of a part (#183). Each one is for the
    /// metal round it only.
    pub scrap_at: Vec<P>,
}

impl ProcessOptions {
    /// The table of the control with these options, or why they do not fit it.
    pub fn table(&self, control: &str) -> Result<Table, String> {
        let table = Table::by_name(control)?.with_jet(&self.jet)?;
        for (name, v) in [("--cut-power", self.cut_power), ("--tabs", self.tabs)] {
            if v.is_some_and(|v| !(v.is_finite() && v > 0.0)) {
                return Err(tr!("sheet.process.must_be_above", name = name));
            }
        }
        if self.cut_power.is_some() && table.process != Process::Laser {
            return Err(tr!("sheet.process.cut_power_laser", control = control));
        }
        if self.tabs.is_some() && table.process == Process::Wire {
            return Err(tr!("sheet.process.tabs_not_wire", control = control));
        }
        if !self.scrap_at.is_empty() && table.process == Process::Wire {
            return Err(tr!("sheet.process.scrap_at_not_wire", control = control));
        }
        Ok(table)
    }
}

/// `<x>,<y>`: a place (mm).
pub fn place(name: &str, v: &str) -> Result<P, String> {
    let number = |s: &str| s.trim().parse::<f64>().ok().filter(|x| x.is_finite());
    match v.split(',').map(number).collect::<Vec<_>>()[..] {
        [Some(x), Some(y)] => Ok([x, y]),
        _ => Err(tr!("sheet.process.a_place", name = name, given = v)),
    }
}

/// `<on>,<off>`: two M numbers, with or without the letter.
pub fn code_pair(name: &str, v: &str) -> Result<[u16; 2], String> {
    let number = |s: &str| {
        let s = s.trim().trim_start_matches(['M', 'm']);
        s.parse::<u16>().ok().filter(|n| *n <= 999)
    };
    match v.split(',').map(number).collect::<Vec<_>>()[..] {
        [Some(on), Some(off)] => Ok([on, off]),
        _ => Err(tr!("sheet.process.two_m_codes", name = name)),
    }
}
