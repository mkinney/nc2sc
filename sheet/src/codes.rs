//! What the codes of one 2D cutting control do: cutting on and off, the pierce and height values.
//! The reader and the checks are the same for each process; a process is one table here.
//! Provenance: ncfacts claims (`data/ncfacts/tormach-pathpilot.jsonl`, qualifier `plasma`,
//! page-checked), in our own words.

use gcode_sim::dialect::{Dialect, RadiusRule};
use nc_lint::token::Code;

mod laser;
mod waterjet;

pub use waterjet::Jet;

/// How the sheet is cut.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Process {
    Plasma,
    Laser,
    Waterjet,
}

impl Process {
    pub fn name(self) -> &'static str {
        match self {
            Process::Plasma => "plasma",
            Process::Laser => "laser",
            Process::Waterjet => "waterjet",
        }
    }
}

/// What one code of the control does to the cut.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Act {
    /// The cutting starts (with the pierce, when the control has one).
    On,
    /// The cutting stops.
    Off,
    /// The head finds the sheet, and Z is zero on it from then on.
    Probe,
    /// Sets a value of the next cut from P; the name is the one in the report.
    Set(&'static str, Unit),
    /// Takes the values of the next cut from the control's own table.
    FromTable,
    /// Changes nothing that this program models.
    Nothing,
    /// A laser beam in the feed moves, with S as its power; it burns also where the head stands.
    BeamSteady,
    /// The same, but it burns only while the head moves.
    BeamMoving,
    BeamOff,
    /// The abrasive starts to flow into the water jet, or stops.
    AbrasiveOn,
    AbrasiveOff,
}

/// The unit of a value set with P.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unit {
    /// The program's length unit; in mm in the report.
    Length,
    /// As written.
    Plain,
}

/// A 2D cutting control.
#[derive(Debug, Clone)]
pub struct Table {
    /// The name on the command line.
    pub name: &'static str,
    pub process: Process,
    /// The codes that this table reads before the common ones.
    pub acts: &'static [(Code, Act)],
    /// Codes that the user states, for a control whose document leaves their numbers open.
    pub stated: Vec<(Code, Act)>,
    /// Codes that the reader shares between the tables and that this control does not have.
    pub lacks: &'static [Code],
    /// A G2 or G3 with neither X nor Y is an error on the control, not a full circle.
    pub arc_needs_end: bool,
    /// The control refuses an arc whose start and end radii differ by more than this.
    pub arc_radius_rule: Option<RadiusRule>,
    /// Where the facts above come from (document and page), for the report.
    pub sources: Vec<String>,
}

/// The names that `--control` accepts.
pub const NAMES: &str = "tormach-plasma, grbl-laser, waterjet-iso";

const UM10770: &str = "Tormach UM10770 PathPilot User Guide for Plasma (1223A)";

/// The Tormach 1300PL. M3 and M4 start a spindle on PathPilot (p.145), and no fact says that they
/// fire the torch, so they are not here: each is an error.
const TORMACH_PLASMA: &[(Code, Act)] = &[
    (('G', 150), Act::Probe),
    (('G', 160), Act::On),
    (('M', 2030), Act::On),
    (('M', 2050), Act::Off),
    (('M', 2000), Act::FromTable),
    (('M', 2070), Act::Set("pierce_height_mm", Unit::Length)),
    (('M', 2080), Act::Set("cut_height_mm", Unit::Length)),
    (('M', 2090), Act::Set("pierce_delay_s", Unit::Plain)),
    (('M', 2100), Act::Set("arc_volts", Unit::Plain)),
    (('M', 2110), Act::Set("amps", Unit::Plain)),
    (('M', 2120), Act::Nothing),
    (('M', 2130), Act::Nothing),
];

impl Table {
    pub fn by_name(name: &str) -> Result<Table, String> {
        match name.to_ascii_lowercase().as_str() {
            "tormach-plasma" => Ok(Table {
                name: "tormach-plasma",
                process: Process::Plasma,
                acts: TORMACH_PLASMA,
                stated: Vec::new(),
                lacks: &[],
                arc_needs_end: false,
                arc_radius_rule: Dialect::by_name("tormach")?.arc_radius_rule,
                sources: vec![
                    format!("{UM10770} p.130: G15 finds the sheet and makes it Z zero"),
                    format!("{UM10770} p.130: G16 pierces and starts the cut"),
                    format!("{UM10770} p.148: M203 starts the torch, M205 stops it"),
                    format!(
                        "{UM10770} p.99: M200 looks the cutting values up; M207 to M211 set them"
                    ),
                    format!(
                        "{UM10770} p.135: G41.1 and G42.1 offset the path to its left or right by half of D"
                    ),
                    format!("{UM10770} p.135: the first offset move is at least the offset long"),
                    format!("{UM10770} p.131: G28 and G30 with the offset on are an alarm"),
                ],
            }),
            "grbl-laser" => laser::grbl(),
            "waterjet-iso" => Ok(waterjet::iso()),
            other => Err(format!("unknown control `{other}`; use one of: {NAMES}")),
        }
    }

    pub fn act(&self, c: Code) -> Option<Act> {
        let mut all = self.stated.iter().chain(self.acts);
        all.find(|(k, _)| *k == c).map(|(_, a)| *a)
    }
}
