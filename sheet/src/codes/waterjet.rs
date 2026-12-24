//! Waterjets: the public G-code standard, with the M codes of the water and the abrasive stated by
//! the user (#26). No standard gives them a number, and controls differ: CamCraft's waterjet post
//! turns the water off with M11 unless it is told otherwise, the MatCam manual (p.202) turns its 2D
//! device on with it.
//! Provenance: NIST RS274NGC v3 (NISTIR 6556, public), page by page below; the water and abrasive
//! codes as CamCraft's own waterjet post declares them (options, no fixed numbers).

use gcode_sim::catalog::{t, tr};
use gcode_sim::dialect::RadiusRule;
use nc_lint::token::Code;

use super::{Act, Process, Table};

const NIST: &str = "NIST RS274NGC v3 (NISTIR 6556)";

/// The numbers of the M codes, on and off.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Jet {
    pub water: Option<[u16; 2]>,
    /// None: a machine, or a job, with water only.
    pub abrasive: Option<[u16; 2]>,
}

/// M codes that the standard gives a meaning (p.38), so they cannot be a valve.
const TAKEN: &[u16] = &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 30, 48, 49, 60];

/// Codes that the reader knows from other controls and that the standard does not have (p.22, p.38).
const LACKS: &[Code] = &[
    ('G', 281),
    ('G', 301),
    ('G', 411),
    ('G', 421),
    ('G', 901),
    ('G', 911),
    ('G', 950),
    ('M', 500),
    ('M', 510),
];

pub(super) fn iso() -> Table {
    Table {
        name: "waterjet-iso",
        process: Process::Waterjet,
        acts: &[],
        stated: Vec::new(),
        lacks: LACKS,
        arc_needs_end: true,
        arc_radius_rule: Some(RadiusRule {
            max_mm: 0.002,
            abs_mm: 0.002,
            rel: 0.0,
            // 0.0002 in.
            inch_mm: Some(0.00508),
        }),
        sources: vec![
            tr!("sheet.codes.waterjet.g_m_codes", nist = NIST),
            tr!("sheet.codes.waterjet.arc_limits", nist = NIST),
            tr!("sheet.codes.waterjet.dwell", nist = NIST),
        ],
    }
}

impl Table {
    /// The table with the user's codes for the water and the abrasive.
    pub fn with_jet(mut self, jet: &Jet) -> Result<Table, String> {
        if self.process != Process::Waterjet {
            return match (jet.water, jet.abrasive) {
                (None, None) => Ok(self),
                _ => Err(tr!(
                    "sheet.codes.waterjet.options_for_waterjet",
                    control = self.name
                )),
            };
        }
        let water = jet
            .water
            .ok_or(t("sheet.codes.waterjet.needs_water_codes"))?;
        let pairs = [
            (
                Some(water),
                t("sheet.codes.waterjet.water"),
                [Act::On, Act::Off],
            ),
            (
                jet.abrasive,
                t("sheet.codes.waterjet.abrasive"),
                [Act::AbrasiveOn, Act::AbrasiveOff],
            ),
        ];
        for (codes, what, acts) in pairs {
            let Some(codes) = codes else { continue };
            for (n, act) in codes.into_iter().zip(acts) {
                let code = ('M', i64::from(n) * 10);
                if TAKEN.contains(&n) {
                    return Err(tr!(
                        "sheet.codes.waterjet.other_meaning",
                        n = n,
                        what = what
                    ));
                }
                if self.act(code).is_some() {
                    return Err(tr!("sheet.codes.waterjet.given_twice", n = n));
                }
                self.stated.push((code, act));
            }
            self.sources.push(tr!(
                "sheet.codes.waterjet.users_option",
                what = what,
                on = codes[0],
                off = codes[1]
            ));
        }
        Ok(self)
    }

    /// The program is cut with abrasive.
    pub fn has_abrasive(&self) -> bool {
        self.stated.iter().any(|(_, a)| *a == Act::AbrasiveOn)
    }
}
