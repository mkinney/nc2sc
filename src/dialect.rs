//! The control dialects of gcode-sim: the few control differences that change what a program
//! cuts, each with the manual page that gives it, and the codes a control knows from ncfacts.
//! Provenance: ncfacts claims (data/ncfacts/*.jsonl, page-checked), in our own words.

use std::collections::BTreeSet;
use std::path::Path;

use nc_lint::token::{Code, parse_code};

use crate::{grbl, mach, mazak};

/// A control that gcode-sim reads programs for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Control {
    LinuxCnc,
    Tormach,
    Fanuc,
    Centroid,
    Haas,
    Grbl,
    GrblHal,
    Mach3,
    Mach4,
    Mazak,
    /// Okuma OSP for machining centers, read by its own closed reader (`okuma.rs`, #8).
    Okuma,
    /// Siemens SINUMERIK 828D, read by its own closed reader (`sinumerik.rs`, #5).
    Sinumerik,
}

/// What one control does with the words that change the cut.
#[derive(Debug, Clone, PartialEq)]
pub struct Dialect {
    pub control: Control,
    /// The name on the command line.
    pub name: &'static str,
    /// The ncfacts control id (file stem in data/ncfacts).
    pub facts_id: &'static str,
    /// The control has G90.1 / G91.1 (absolute or incremental arc centres).
    pub arc_centre_modes: bool,
    /// G98 returns to the higher of the start level and R (not to the start level alone).
    pub g98_higher_of_initial_and_r: bool,
    /// The control refuses an arc whose start and end radii differ by more than this rule.
    pub arc_radius_rule: Option<RadiusRule>,
    /// A number without a decimal point is in the smallest unit, or may be by a parameter.
    pub whole_number_is_smallest_unit: bool,
    /// Where each of the facts above comes from (document and page), for the report.
    pub sources: Vec<String>,
}

/// LinuxCNC's arc radius check: an error above `max_mm`, or above both `abs_mm` and `rel`
/// times the radius. `inch_mm`, when given, replaces both limits in an inch (G20) program, for a
/// control whose manual gives the limit in the program's unit.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RadiusRule {
    pub max_mm: f64,
    pub abs_mm: f64,
    pub rel: f64,
    pub inch_mm: Option<f64>,
}

/// The limits of LinuxCNC, also taken for a control whose facts give no number.
pub(crate) const LCNC_RADIUS: RadiusRule = RadiusRule {
    max_mm: 0.5,
    abs_mm: 0.005,
    rel: 0.001,
    inch_mm: None,
};

/// The float rounding allowance of the arc radius check, as a part of the limit (#51).
const ALLOW_PER_LIMIT: f64 = 1e-6;

impl RadiusRule {
    /// The difference of the two radii (mm) is an error on the control; `inch` is G20. The arc's
    /// start, end and centre must be within [`crate::motion::MAX_COORD_MM`] (the caller checks).
    pub fn refuses(&self, r_start: f64, r_end: f64, inch: bool) -> bool {
        let (max, abs) = match self.inch_mm {
            Some(l) if inch => (l, l),
            _ => (self.max_mm, self.abs_mm),
        };
        // The rule is "more than" the limit, so a difference of exactly the limit passes. The
        // program's decimals are not exact in binary, so `diff` carries float error (#51). The
        // allowance is fixed, a millionth of the smallest limit (2e-9 mm on Tormach, metric):
        // no coordinate or centre makes it grow. The positions checked here also carry the
        // rounding of earlier G91 moves, which nothing takes off, so the total slack is the
        // allowance plus that carried rounding: an arc over the limit by that much can pass.
        // Measured near the 1e6 mm cap: 1.6e-9 mm after the 32 moves of the #52 review, 3.7e-9 mm
        // after 1,000 random moves; under 6e-10 mm per move and axis. That stays several
        // orders of magnitude under a 0.001 mm programming step. Sizes and sources:
        // docs/decisions/51-arc-radius-rounding.md.
        let diff = (r_start - r_end).abs() - abs * ALLOW_PER_LIMIT;
        diff > max || (diff > abs && diff > self.rel * r_start.max(r_end))
    }
}

const LCNC_DOC: &str = "LinuxCNC Documentation (PDF)";
const TORMACH_KB: &str = "Tormach Knowledge Base: Programming - 1100MX";
const TORMACH_24R: &str = "Tormach UM10564 24R Operator's Manual";
const CENTROID_DOC: &str = "Centroid CNC12 Milling Machine Operators Manual";
const HAAS_DOC: &str = "Haas Mill Operator's Manual, Next Generation Control, 96-8210";
const HAAS_WORKBOOK: &str = "Haas Mill Programming Workbook (2015)";
const FANUC_HANDBOOK: &str =
    "FANUC Series 0i-MODEL F Plus Operation and Maintenance Handbook, B-64697EN/01";
const FANUC_DOC: &str = "FANUC America Setup, Programming and Machining D74F-0210-PB11/02.1";
const FANUC_0IF: &str =
    "FANUC Series 0i-MODEL F Plus For Machining Center System Operator's Manual, B-64694EN-2/01";

/// The names that `--control` accepts.
pub const NAMES: &str = "linuxcnc, tormach, fanuc, centroid, haas, grbl, grblhal, mach3, mach4, \
                         mazak, okuma, sinumerik";

impl Dialect {
    /// LinuxCNC, and PathPilot, which is built on it.
    pub fn linuxcnc_family(&self) -> bool {
        matches!(self.control, Control::LinuxCnc | Control::Tormach)
    }

    /// G5.1 is a spline and M72 restores the modes, as on LinuxCNC (grblHAL documentation p.5 and
    /// p.21).
    pub fn linuxcnc_codes(&self) -> bool {
        self.linuxcnc_family() || self.control == Control::GrblHal
    }

    /// The canned cycle (times ten) is one that gcode-sim runs for this control. On grblHAL those
    /// whose words the facts give (p.12): G76 is a lathe thread there, and G74, G84, G87 and G88
    /// have no fact that says what they do. Grbl has no cycle, and the Okuma reader runs none. On
    /// Mazak not the synchronous tapping codes G84.2 and G84.3 (H740PB0041E p.222-223): they are not
    /// in what #7 reads. On Mach3 and Mach4 those of the facts (p.129 to p.134, and p.59 to p.75),
    /// but not G87, back boring, which cuts upwards (p.133, p.72). Mach4 has more: G74, and the
    /// rigid tapping of G84.2 and G84.3. Its G76 moves the tool aside before it goes up (p.68),
    /// which is not simulated.
    /// On the others only the codes that their facts give as a cycle of a mill (#103). LinuxCNC: G76
    /// is a lathe thread (p.960), G87 and G88 are not implemented (p.930). PathPilot: no G74 or G87
    /// on a mill (KB, PathPilot Post Processor Guidelines p.1), G76 on a lathe only (p.5). Centroid:
    /// p.239-240. FANUC: also G84.2 and G84.3 (p.29, p.40). Haas: p.21-23 and p.353-354.
    pub fn runs_cycle(&self, g: i64) -> bool {
        match self.control {
            Control::Grbl | Control::Okuma | Control::Sinumerik => false,
            Control::LinuxCnc => {
                matches!(g, 730 | 740 | 810 | 820 | 830 | 840 | 850 | 860 | 890)
            }
            Control::Tormach => {
                matches!(g, 730 | 810 | 820 | 830 | 840 | 850 | 860 | 880 | 890)
            }
            Control::Centroid => {
                matches!(g, 730 | 740 | 760 | 810 | 820 | 830 | 840 | 850 | 890)
            }
            Control::Fanuc if matches!(g, 842 | 843) => true,
            Control::Fanuc | Control::Haas => {
                g % 10 == 0 && matches!(g, 730 | 740 | 760 | 810..=890)
            }
            Control::GrblHal => matches!(g, 730 | 810 | 820 | 830 | 850 | 860 | 890),
            Control::Mach4 if matches!(g, 740 | 842 | 843) => true,
            Control::Mach3 | Control::Mach4 => {
                matches!(g, 730 | 810 | 820 | 830 | 840 | 850 | 860 | 880 | 890)
            }
            Control::Mazak => !matches!(g, 842 | 843),
        }
    }

    /// The dialect of a control by its command-line name.
    pub fn by_name(name: &str) -> Result<Dialect, String> {
        let mut d = match name.to_ascii_lowercase().as_str() {
            "linuxcnc" => Dialect {
                control: Control::LinuxCnc,
                name: "linuxcnc",
                facts_id: "linuxcnc",
                arc_centre_modes: true,
                g98_higher_of_initial_and_r: true,
                arc_radius_rule: Some(LCNC_RADIUS),
                whole_number_is_smallest_unit: false,
                sources: vec![
                    format!(
                        "{LCNC_DOC} p.934: arc start and end radii may differ by at most 0.5 mm, or by 0.005 mm and 0.1 % of the radius"
                    ),
                    format!(
                        "{LCNC_DOC} p.933: I/J/K follow G90.1 (absolute) or G91.1 (incremental)"
                    ),
                    format!("{LCNC_DOC} p.976: G98 returns to the higher of the start level and R"),
                    format!("{LCNC_DOC} p.937: an R arc cannot be a full circle"),
                    format!(
                        "{LCNC_DOC} p.950-951: G41/G42 without D take the loaded tool; D is a tool of the tool table; not while compensation is on; the lead-in is at least the tool radius long, and the straight move after G40 at least the tool diameter"
                    ),
                ],
            },
            "tormach" | "pathpilot" => Dialect {
                control: Control::Tormach,
                name: "tormach",
                facts_id: "tormach-pathpilot",
                arc_centre_modes: true,
                g98_higher_of_initial_and_r: true,
                arc_radius_rule: Some(RadiusRule {
                    max_mm: 0.002,
                    abs_mm: 0.002,
                    rel: 0.0,
                    // 0.0002 in.
                    inch_mm: Some(0.00508),
                }),
                whole_number_is_smallest_unit: false,
                sources: vec![
                    format!(
                        "{TORMACH_KB} p.7: I/J/K follow G90.1 (absolute) or G91.1 (incremental)"
                    ),
                    format!(
                        "{TORMACH_24R} p.173: an error when the start and end radii differ by more than 0.002 mm in a metric program, or 0.0002 in in an inch program"
                    ),
                    format!(
                        "{TORMACH_24R} p.183: G98 returns to the start level if it is above R, else to R"
                    ),
                    format!(
                        "{TORMACH_KB} p.12: G41/G42 without D take the loaded tool; D0, or G41/G42 while compensation is on, is an alarm; the move after G40 is straight and at least twice the tool radius long"
                    ),
                ],
            },
            "fanuc" => Dialect {
                control: Control::Fanuc,
                name: "fanuc",
                facts_id: "fanuc-0if-mc",
                arc_centre_modes: false,
                g98_higher_of_initial_and_r: false,
                arc_radius_rule: None,
                whole_number_is_smallest_unit: true,
                sources: vec![
                    format!(
                        "{FANUC_DOC} p.133: I, J and K are always incremental from the arc start"
                    ),
                    format!(
                        "{FANUC_0IF} p.42: in a canned cycle, R is measured from the initial level in G91"
                    ),
                    format!("{FANUC_0IF} p.40: G98 returns to the initial level after the hole"),
                    format!(
                        "{FANUC_0IF} p.77: G84.2 is a rigid tapping cycle in the Series 15 format, and G84.3 the left-hand one (p.40); each is run as one hole to Z"
                    ),
                    format!(
                        "{FANUC_0IF} p.128-129: G41/G42 start and G40 ends on a straight move; only a D that is not zero starts the offset"
                    ),
                    format!(
                        "{FANUC_HANDBOOK} p.256: parameter 3401 bit 0 sets if a number without a decimal point is in mm or in the least input increment"
                    ),
                ],
            },
            "centroid" | "cnc12" => Dialect {
                control: Control::Centroid,
                name: "centroid",
                facts_id: "centroid-cnc12",
                arc_centre_modes: false,
                g98_higher_of_initial_and_r: false,
                arc_radius_rule: None,
                whole_number_is_smallest_unit: false,
                sources: vec![
                    format!(
                        "{CENTROID_DOC} p.242: I/J/K are incremental from the start; a negative R is the larger arc; a full circle needs I/J/K"
                    ),
                    format!(
                        "{CENTROID_DOC} p.274: G98 returns to the initial level, G99 to R; G98 is the power-on default"
                    ),
                    format!("{CENTROID_DOC} p.246: G28 raises Z before it moves X and Y"),
                    format!(
                        "{CENTROID_DOC} p.247: G41/G42 offset by half the diameter of the D number"
                    ),
                ],
            },
            "haas" => Dialect {
                control: Control::Haas,
                name: "haas",
                facts_id: "haas-ngc-mill",
                arc_centre_modes: false,
                g98_higher_of_initial_and_r: false,
                arc_radius_rule: None,
                whole_number_is_smallest_unit: true,
                sources: vec![
                    format!(
                        "{HAAS_DOC} p.359: I/J/K are signed incremental distances from the start; R cannot cut a full circle"
                    ),
                    format!("{HAAS_DOC} p.259: G98 returns Z to the level before the cycle"),
                    format!("{HAAS_DOC} p.371: G28 with no axis word moves all axes together"),
                    format!("{HAAS_DOC} p.249-252: G41/G42 need D; D0 is no offset"),
                    format!(
                        "{HAAS_WORKBOOK} p.78: a row of holes, G91 X or Y with L after a G90 cycle, is drilled at the Z and R of that cycle"
                    ),
                    format!(
                        "{HAAS_WORKBOOK} p.34: the last digit of X, Y or Z without a decimal point is 0.001 mm or 0.0001 inch (gcode-sim takes I, J, K and R the same way; no fact confirms that yet)"
                    ),
                ],
            },
            "grbl" => grbl::grbl(),
            "grblhal" => grbl::grblhal(),
            "mach3" => mach::mach3(),
            "mach4" => mach::mach4(),
            "mazak" => mazak::dialect(),
            "okuma" | "osp" => Dialect {
                control: Control::Okuma,
                name: "okuma",
                facts_id: "okuma-osp-p300",
                arc_centre_modes: false,
                g98_higher_of_initial_and_r: false,
                arc_radius_rule: Some(crate::okuma_motion::ARC_RULE),
                whole_number_is_smallest_unit: true,
                sources: crate::okuma_sources::sources(),
            },
            "sinumerik" | "828d" | "840d" => crate::sinumerik::dialect(),
            other => return Err(format!("unknown control `{other}`; use one of: {NAMES}")),
        };
        let calls = crate::calls::rules(d.control);
        d.sources.extend(calls.map(|r| r.source.to_string()));
        Ok(d)
    }
}

/// The tapping cycles of a control, in tenths (G84.2 is 842), from `data/ncfacts` (#54): a tool
/// used in one of them takes no assumed angle. G74 and G84 are in every list but Grbl's, which has
/// no cycle: the interpreter runs them as cycles on the other controls but grblHAL. The facts:
/// - LinuxCNC (LinuxCNC Documentation 2.9.7): G84 floating-chuck tapping p.972, G33.1 rigid
///   tapping p.948, G74 p.958-959 (a floating-chuck cycle that feeds to Z, stops the spindle,
///   starts it clockwise and feeds out; its P is the dwell of the tapping cycle).
/// - PathPilot: G84 (Tormach KB, Programming - 1100MX p.18), G33.1 rigid tapping (Tormach KB,
///   PathPilot Post Processor Guidelines p.3). G74, the left-hand tapping cycle, is not supported
///   on mills or routers (same guidelines, p.1): listed anyway, it can only refuse more.
/// - FANUC 0i-F Plus MC (B-64694EN-2/01): G74 and G84 p.37, G84.2 and G84.3 rigid tapping p.40.
/// - Centroid CNC12 mill (V5.42+): G74 p.262, G84 p.268 (rigid with Q, p.259).
/// - Haas NGC mill (96-8210 Rev V): G84 p.258, G74 p.259, G174 and G184 rigid tapping p.447;
///   G155 and G164 (Haas Mill Programming Workbook 2015 p.23).
/// - grblHAL: G33.1 and G84 are motion modes (documentation p.2); no fact says what they do, and
///   none names G74. All three are listed anyway, they can only refuse more.
/// - Mach3 (Using Mach3Mill): G84 p.132. No fact names G74: listed anyway, it can only refuse more.
/// - Mach4 (Mill Programming Guide): G84 p.65, G74 p.66, G84.2 and G84.3 rigid tapping p.67.
/// - Mazak EIA/ISO (H740PB0041E): G74 p.33, G84 p.34, the tapping mode G63 p.107, synchronous
///   tapping G84.2 p.222 and G84.3 p.223.
/// - SINUMERIK 828D (A5E48764001B AH): G33 p.229, G63 p.253, G331 and G332 p.249. The other codes
///   are not cycles there (G74 is a reference move, p.360); its reader is `sinumerik.rs`.
/// - Okuma OSP-P300M (Pocketbook ME30-004-R1): G74 and G84 p.33, G272 to G274 and G282 to G284
///   (deep-hole and synchronized tapping) p.36; and thread cutting, G33 p.31, G178 and G179 p.35.
pub fn tapping_codes(c: Control) -> &'static [i64] {
    match c {
        Control::LinuxCnc | Control::Tormach | Control::GrblHal => &[740, 840, 331],
        Control::Grbl => &[],
        Control::Fanuc | Control::Mach4 => &[740, 840, 842, 843],
        Control::Centroid | Control::Mach3 => &[740, 840],
        Control::Haas => &[740, 840, 1740, 1840, 1550, 1640],
        Control::Mazak => &[740, 840, 842, 843, 630],
        Control::Sinumerik => &[330, 630, 3310, 3320],
        Control::Okuma => &[
            740, 840, 330, 1780, 1790, 2720, 2730, 2740, 2820, 2830, 2840,
        ],
    }
}

/// The tapping codes that the facts put in group 00, one block only: Haas G174 and G184
/// (Operator's Manual 96-8210 Rev V p.355, Mill Programming Workbook 2015 p.23). Every other code
/// of [`tapping_codes`] stays in force in the interpreter until another motion code or G80, as a
/// canned cycle does; for G33.1 the facts give no group, and keeping it can only refuse more.
/// The axis words of a G174 or G184 block, and the blocks after it, are still run as the motion
/// in force before it, as on main (#61).
pub fn one_block_tapping(c: Control) -> &'static [i64] {
    match c {
        Control::Haas => &[1740, 1840],
        _ => &[],
    }
}

/// The G and M codes that the control's facts name, read from `<dir>/<facts_id>.jsonl`, for Mazak
/// also from the facts of the 640M.
pub fn known_codes(dir: &Path, dialect: &Dialect) -> Result<BTreeSet<Code>, String> {
    let more = (dialect.control == Control::Mazak).then_some(mazak::FACTS_640M);
    let mut codes = BTreeSet::new();
    for id in std::iter::once(dialect.facts_id).chain(more) {
        let path = dir.join(format!("{id}.jsonl"));
        let facts = ncfacts::load_file(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        for f in &facts {
            let s = f.subject.trim();
            let first = s.chars().next().map(|c| c.to_ascii_uppercase());
            if matches!(first, Some('G' | 'M'))
                && let Ok(code) = parse_code(s)
            {
                codes.insert(code);
            }
        }
    }
    Ok(codes)
}

#[cfg(test)]
#[path = "dialect_tests.rs"]
mod tests;
