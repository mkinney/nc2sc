//! The options of a conversion, read from JSON. Every option has a default; without a stock, the
//! stock is a guess. Provenance: our own code.

use std::collections::BTreeMap;

use gcode_sim::catalog::{t, tr};
use gcode_sim::cycle_time::Machine;
use gcode_sim::dexel::Stock;
use gcode_sim::issue::Units;
use gcode_sim::tools::{self, AssumedAngles, Tool};
use serde_json::Value;

use crate::Refusal;

/// The controls, first the default. FANUC's dialect is the common ISO one.
pub const CONTROLS: [&str; 12] = [
    "fanuc",
    "haas",
    "linuxcnc",
    "tormach",
    "centroid",
    "grbl",
    "grblhal",
    "mach3",
    "mach4",
    "mazak",
    "okuma",
    "sinumerik",
];
/// The grid cell asked for by default (mm), the command line's default.
pub const DEFAULT_CELL_MM: f64 = 0.1;
const MIN_CELL_MM: f64 = 0.01;
const MAX_CELL_MM: f64 = 10.0;

/// The options of one conversion.
#[derive(Debug, Clone, PartialEq)]
pub struct ImportOptions {
    pub control: String,
    /// The unit before G20/G21; `None` refuses to guess (an error in the report).
    pub units: Option<Units>,
    /// `None`: a guess from the tool paths.
    pub stock: Option<Stock>,
    pub cell_mm: f64,
    /// The tool table; tools it does not list come from the program's tool comments.
    pub tools: BTreeMap<u32, Tool>,
    /// The point angles of drills and spot drills that the program names without one; `None`
    /// (the default, and an empty field on the page) assumes nothing (#54).
    pub assumed: AssumedAngles,
    /// The machine times for the cycle time; `None` in it takes an assumed one (#21).
    pub machine: Machine,
}

impl Default for ImportOptions {
    fn default() -> Self {
        ImportOptions {
            control: CONTROLS[0].into(),
            units: None,
            stock: None,
            cell_mm: DEFAULT_CELL_MM,
            tools: BTreeMap::new(),
            assumed: AssumedAngles::default(),
            machine: Machine::default(),
        }
    }
}

fn text<'a>(v: &'a Value, key: &str) -> Result<Option<&'a str>, Refusal> {
    match v.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) => Ok(Some(s.as_str())),
        Some(_) => Err(Refusal::invalid(key, t("convert.options.must_text"))),
    }
}

/// Reads the options; what is left out has its default.
pub fn parse(v: &Value) -> Result<ImportOptions, Refusal> {
    let mut o = ImportOptions::default();
    if !(v.is_object() || v.is_null()) {
        return Err(Refusal::invalid(
            "options",
            t("convert.options.must_object"),
        ));
    }
    if let Some(c) = text(v, "control")? {
        let c = c.to_ascii_lowercase();
        if !CONTROLS.contains(&c.as_str()) {
            let all = CONTROLS.join(", ");
            return Err(Refusal::invalid(
                "control",
                tr!("convert.options.unknown_control", given = c, all = all),
            ));
        }
        o.control = c;
    }
    o.units = match text(v, "units")? {
        None | Some("program") => None,
        Some("mm") => Some(Units::Mm),
        Some("inch") => Some(Units::Inch),
        Some(u) => {
            return Err(Refusal::invalid(
                "units",
                tr!("convert.options.use_program_inch", given = u),
            ));
        }
    };
    if let Some(s) = text(v, "stock")? {
        o.stock = stock(s)?;
    }
    match v.get("cell_mm") {
        None | Some(Value::Null) => {}
        Some(n) => {
            let c = n
                .as_f64()
                .ok_or_else(|| Refusal::invalid("cell_mm", t("convert.options.must_number")))?;
            if !(MIN_CELL_MM..=MAX_CELL_MM).contains(&c) {
                let why = tr!(
                    "convert.options.must_from",
                    min_cell_mm = MIN_CELL_MM,
                    max_cell_mm = MAX_CELL_MM
                );
                return Err(Refusal::invalid("cell_mm", why));
            }
            o.cell_mm = c;
        }
    }
    o.assumed.drill = angle(v, "drill_angle")?;
    o.assumed.spot = angle(v, "spot_angle")?;
    if let Some(r) = text(v, "rapid")?.filter(|r| !r.trim().is_empty()) {
        (o.machine.set_rapid(r)).map_err(|e| Refusal::invalid("rapid", e))?;
    }
    match v.get("tool_change_s") {
        None | Some(Value::Null) => {}
        Some(n) => {
            let bad = |e: String| Refusal::invalid("tool_change_s", e);
            let s = n
                .as_f64()
                .ok_or_else(|| bad(t("convert.options.must_number").into()))?;
            o.machine.set_tool_change(s).map_err(bad)?;
        }
    }
    if let Some(t) = text(v, "tools")? {
        o.tools =
            tools::parse_table(&t.replace(';', "\n")).map_err(|e| Refusal::invalid("tools", e))?;
    }
    Ok(o)
}

/// An angle option: absent or null assumes nothing; else a number above 0 and below 180.
fn angle(v: &Value, key: &str) -> Result<Option<f64>, Refusal> {
    match v.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(n) => {
            let a = n
                .as_f64()
                .ok_or_else(|| Refusal::invalid(key, t("convert.options.must_number")))?;
            tools::angle(key, a)
                .map(Some)
                .map_err(|_| Refusal::invalid(key, t("convert.options.must_above_below_degrees")))
        }
    }
}

/// The stock option: empty, a size (3 numbers) or two corners (6 numbers), in mm.
fn stock(s: &str) -> Result<Option<Stock>, Refusal> {
    if s.trim().is_empty() {
        return Ok(None);
    }
    let nums: Vec<f64> = s
        .split(',')
        .map(|v| v.trim().parse::<f64>())
        .collect::<Result<_, _>>()
        .map_err(|_| {
            Refusal::invalid(
                "stock",
                tr!("convert.options.numbers_separated_commas", given = s),
            )
        })?;
    let stock = match nums[..] {
        [x, y, z] => Stock {
            min: [-x / 2.0, -y / 2.0, -z],
            max: [x / 2.0, y / 2.0, 0.0],
        },
        [a, b, c, d, e, f] => Stock {
            min: [a, b, c],
            max: [d, e, f],
        },
        _ => {
            let why = t("convert.options.numbers_size_corners");
            return Err(Refusal::invalid("stock", why));
        }
    };
    let ok = (0..3).all(|k| stock.min[k].is_finite() && stock.max[k] > stock.min[k]);
    if !ok {
        return Err(Refusal::invalid(
            "stock",
            t("convert.options.must_size_above"),
        ));
    }
    Ok(Some(stock))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn defaults_when_nothing_is_given() {
        assert_eq!(parse(&json!({})).unwrap(), ImportOptions::default());
        assert_eq!(parse(&Value::Null).unwrap(), ImportOptions::default());
    }

    #[test]
    fn reads_every_option() {
        let o = parse(
            &json!({"control": "LinuxCNC", "units": "inch", "stock": "60,40,10",
            "cell_mm": 0.2, "tools": "T2 flat 6; T1 drill 6 angle=118",
            "drill_angle": 135, "spot_angle": 90, "rapid": "9000,8000,5000", "tool_change_s": 4}),
        )
        .unwrap();
        assert_eq!(o.control, "linuxcnc");
        assert_eq!(o.units, Some(Units::Inch));
        assert_eq!(o.stock.unwrap().min, [-30.0, -20.0, -10.0]);
        assert_eq!(o.cell_mm, 0.2);
        assert_eq!(o.tools.len(), 2);
        assert_eq!(o.machine.rapid_mm_min, Some([9000.0, 8000.0, 5000.0]));
        assert_eq!(o.machine.tool_change_s, Some(4.0));
        assert_eq!((o.assumed.drill, o.assumed.spot), (Some(135.0), Some(90.0)));
    }

    #[test]
    fn refuses_bad_options_by_field() {
        for (v, field) in [
            (json!({"control": "heidenhain"}), "control"),
            (json!({"units": "cm"}), "units"),
            (json!({"stock": "1,2"}), "stock"),
            (json!({"stock": "10,10,-1"}), "stock"),
            (json!({"cell_mm": 0.0}), "cell_mm"),
            (json!({"tools": "T1 spoon 3"}), "tools"),
            (json!({"tools": 3}), "tools"),
            (json!({"drill_angle": 0}), "drill_angle"),
            (json!({"drill_angle": 180}), "drill_angle"),
            (json!({"spot_angle": -90}), "spot_angle"),
            (json!({"spot_angle": "90"}), "spot_angle"),
            (json!({"rapid": "0"}), "rapid"),
            (json!({"rapid": "1,2"}), "rapid"),
            (json!({"rapid": 9000}), "rapid"),
            (json!({"tool_change_s": -1}), "tool_change_s"),
            (json!({"tool_change_s": "4"}), "tool_change_s"),
        ] {
            match parse(&v) {
                Err(Refusal::Invalid { field: f, .. }) => assert_eq!(f, field, "{v}"),
                other => panic!("{v}: {other:?}"),
            }
        }
    }
}
