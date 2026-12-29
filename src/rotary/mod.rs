//! A bar in a rotary axis along X (#13), indexed: the program turns A with G0 while the tool is clear
//! and then cuts at that angle. A feed move that turns A is an error. This file has what the user
//! gives (the bar, the line of A, the chuck, the tailstock) and the way that A turns.
//! Provenance: our own geometry; the one direction that a manual gives is named at [`Setup::side`].

mod before;
mod compare;
mod height;
mod mesh;
mod run;
mod shape;
mod solid;
pub(crate) mod source;
mod stand;
mod turner;
mod views;
pub(crate) mod words;

pub use before::{BeforeReport, MAX_BEFORE};
pub use run::{BarReport, Indexed, ViewReport, run_indexed, run_indexed_after};
pub use shape::Bar;
pub(crate) use turner::Turner;

use serde::Serialize;

use crate::catalog::{t, tr};
use crate::comments::quote;
use crate::dialect::{Control, Dialect};
use crate::motion::in_range;

/// The side of the bar that is on top after a turn from A0 to A90. The front is the side toward Y-.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Side {
    Front,
    Back,
}

impl Side {
    pub fn parse(s: &str) -> Result<Side, String> {
        match s {
            "front" => Ok(Side::Front),
            "back" => Ok(Side::Back),
            _ => Err(tr!("rotary.side_use", given = quote(s))),
        }
    }

    /// The bar turns about X by this many degrees for each degree of A, by the right-hand rule.
    pub(crate) fn sign(self) -> f64 {
        match self {
            // The front, at Y-1, comes to Z+1.
            Side::Front => -1.0,
            Side::Back => 1.0,
        }
    }
}

/// A chuck or a tailstock: a cylinder about the line of A, from its face away from the bar.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Round {
    pub diameter_mm: f64,
    /// The X of the face that looks at the bar.
    pub face_x_mm: f64,
}

impl Round {
    /// `diameter,X`.
    pub fn parse(s: &str) -> Result<Round, String> {
        match numbers(s)?[..] {
            [d, x] if d > 0.0 => Ok(Round {
                diameter_mm: d,
                face_x_mm: x,
            }),
            _ => Err(tr!("rotary.round_takes", given = quote(s))),
        }
    }
}

/// What the user says about the bar and what holds it, in mm and in work coordinates at A0.
#[derive(Debug, Clone, PartialEq)]
pub struct Setup {
    pub bar: Bar,
    /// The X of the two ends of the bar outside of the chuck, the lower one first.
    pub ends: [f64; 2],
    /// The line that A turns about: its Y and Z.
    pub line: [f64; 2],
    pub chuck: Option<Round>,
    pub tailstock: Option<Round>,
    /// `None`: only a control whose facts give it can be read.
    pub a90_top: Option<Side>,
    /// The diameter of the spindle nose above the holders.
    pub nose: Option<f64>,
    /// How far a tool may come out below the bar (a hole that goes through).
    pub through: f64,
    /// The X where the part is sawn off the bar later, at most one at each end of it (#208). What is
    /// past it is not compared with the model.
    pub cut_off: Vec<f64>,
}

/// Numbers with commas between them.
pub fn numbers(s: &str) -> Result<Vec<f64>, String> {
    let read = |v: &str| v.trim().parse::<f64>().ok().filter(|v| in_range(*v));
    let all: Option<Vec<f64>> = s.split(',').map(read).collect();
    all.ok_or_else(|| tr!("rotary.bad_numbers", given = quote(s)))
}

/// The controls whose A word is read. Grbl has no A in its facts, and the readers of Mazak, Okuma and
/// SINUMERIK take only the words that their selection of facts names.
const CONTROLS: &[Control] = &[
    Control::LinuxCnc,
    Control::Tormach,
    Control::Fanuc,
    Control::Centroid,
    Control::Haas,
    Control::GrblHal,
    Control::Mach3,
    Control::Mach4,
];

impl Setup {
    /// A bar of this shape between the X of its two ends, about Y0 Z0.
    pub fn new(bar: Bar, ends: [f64; 2]) -> Setup {
        Setup {
            bar,
            ends: [ends[0].min(ends[1]), ends[0].max(ends[1])],
            line: [0.0; 2],
            chuck: None,
            tailstock: None,
            a90_top: None,
            nose: None,
            through: 0.0,
            cut_off: Vec::new(),
        }
    }

    /// What fits together; a setup that would check nothing is refused.
    pub fn check(&self) -> Result<(), String> {
        let [a, b] = self.ends;
        if !(self.bar.size() > 0.0 && b > a) {
            return Err(t("rotary.bar_size").into());
        }
        if self.nose.is_some_and(|d| d.is_nan() || d <= 0.0) || self.through.is_nan() {
            return Err(t("rotary.above_zero").into());
        }
        if self.through < 0.0 {
            return Err(t("rotary.above_zero").into());
        }
        if self.cut_off.len() > 2 || self.cut_off.iter().any(|x| !(*x > a && *x < b)) {
            return Err(tr!("rotary.cut_off_in_bar", from = a, to = b));
        }
        // Each is beyond the end of the bar that is nearer to it, so the bar is not inside it.
        for (what, round) in [
            (t("rotary.chuck"), self.chuck),
            (t("rotary.tailstock"), self.tailstock),
        ] {
            let Some(r) = round else { continue };
            if r.face_x_mm > a + 1e-9 && r.face_x_mm < b - 1e-9 {
                let text = tr!("rotary.face_in_bar", what = what, x = r.face_x_mm);
                return Err(text);
            }
        }
        match (self.chuck, self.tailstock) {
            (Some(c), Some(e)) if self.on_left(c) == self.on_left(e) => {
                Err(t("rotary.same_end").into())
            }
            _ => Ok(()),
        }
    }

    /// The chuck or tailstock is at the X- end of the bar.
    pub(crate) fn on_left(&self, r: Round) -> bool {
        r.face_x_mm <= self.ends[0] + 1e-9
    }

    /// The side that is on top at A90, and where that is from. Haas: the right-hand rule along X+
    /// gives the positive direction of the tool, and the table turns the other way (Haas Rotary/
    /// Tailstock Operator's Manual 96-8260 p.29): at A90 the tool looks at the front. No fact of the
    /// other controls settles it. Mach3 p.108 counts anticlockwise "from the workpiece", which can be
    /// read as the turn of the tool or of the bar, and on a kit the wiring of the motor decides.
    pub fn side(&self, d: &Dialect) -> Result<(Side, String), String> {
        if !CONTROLS.contains(&d.control) {
            return Err(tr!("rotary.control_not_read", control = d.name));
        }
        match self.a90_top {
            Some(s) => Ok((s, t("rotary.from_you").into())),
            None if d.control == Control::Haas => {
                Ok((Side::Front, t("rotary.from_haas").to_string()))
            }
            None => Err(tr!("rotary.side_needed", control = d.name)),
        }
    }
}

/// The sine and the cosine of an angle in degrees, exact at each quarter turn.
pub(crate) fn sin_cos(deg: f64) -> (f64, f64) {
    let d = deg.rem_euclid(360.0);
    for (at, exact) in [
        (0.0, (0.0, 1.0)),
        (90.0, (1.0, 0.0)),
        (180.0, (0.0, -1.0)),
        (270.0, (-1.0, 0.0)),
        (360.0, (0.0, 1.0)),
    ] {
        if (d - at).abs() < SAME_DEG {
            return exact;
        }
    }
    d.to_radians().sin_cos()
}

/// Two angles this near to each other (degrees) are the same.
pub(crate) const SAME_DEG: f64 = 1e-6;

/// The angle from 0 up to 360.
pub(crate) fn one_turn(deg: f64) -> f64 {
    let d = deg.rem_euclid(360.0);
    if 360.0 - d < SAME_DEG { 0.0 } else { d }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_quarter_turn_is_exact_and_a_full_turn_is_none() {
        assert_eq!(sin_cos(-90.0), (-1.0, 0.0));
        assert_eq!(sin_cos(540.0), (0.0, -1.0));
        assert_eq!(one_turn(-300.0), 60.0);
        assert_eq!(one_turn(720.0 - 1e-9), 0.0);
    }

    #[test]
    fn a_setup_that_does_not_fit_is_refused() {
        let round = |d: f64, x: f64| Round {
            diameter_mm: d,
            face_x_mm: x,
        };
        let good = Setup {
            chuck: Some(round(80.0, -110.0)),
            tailstock: Some(round(20.0, 0.0)),
            ..Setup::new(Bar::Round(28.0), [0.0, -110.0])
        };
        assert_eq!(good.ends, [-110.0, 0.0]);
        assert_eq!(good.check(), Ok(()));
        for bad in [
            Setup::new(Bar::Round(0.0), [0.0, 10.0]),
            Setup::new(Bar::Round(28.0), [5.0, 5.0]),
            Setup {
                chuck: Some(round(80.0, -50.0)),
                ..good.clone()
            },
            Setup {
                tailstock: Some(round(20.0, -110.0)),
                ..good.clone()
            },
            Setup {
                through: -1.0,
                ..good.clone()
            },
            Setup {
                cut_off: vec![-110.0],
                ..good.clone()
            },
            Setup {
                cut_off: vec![-90.0, -50.0, -10.0],
                ..good.clone()
            },
            Setup {
                nose: Some(0.0),
                ..good
            },
        ] {
            assert!(bad.check().is_err(), "{bad:?}");
        }
    }

    #[test]
    fn only_haas_gives_the_direction() {
        let setup = Setup::new(Bar::Round(28.0), [0.0, 10.0]);
        for name in crate::dialect::NAMES.split(", ") {
            let d = Dialect::by_name(name.trim()).unwrap();
            let side = setup.side(&d).map(|s| s.0);
            assert_eq!(side.is_ok(), name.trim() == "haas", "{name}");
            let given = Setup {
                a90_top: Some(Side::Back),
                ..setup.clone()
            };
            let read = CONTROLS.contains(&d.control);
            assert_eq!(given.side(&d).is_ok(), read, "{name}");
        }
    }
}
