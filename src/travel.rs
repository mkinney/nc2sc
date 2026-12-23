//! What the caller knows of the machine (#18): its travel, the machine position of each work
//! offset and the tool lengths. No machine is built in: the numbers come from the machine's own
//! manual or its offset pages. Provenance: our own code.

use std::collections::BTreeMap;

use serde::Serialize;

use crate::dialect::Control;

/// The travel of X, Y and Z (mm).
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Machine {
    /// How far each axis can go. Where machine zero is, is not known.
    Size([f64; 3]),
    /// The lowest and highest machine position of each axis.
    Limits { min: [f64; 3], max: [f64; 3] },
}

impl Machine {
    /// The length of the travel of an axis (0 to 2).
    pub fn length(&self, axis: usize) -> f64 {
        match self {
            Machine::Size(s) => s[axis],
            Machine::Limits { min, max } => max[axis] - min[axis],
        }
    }
}

/// The travel, and what is needed to place the program on the machine.
#[derive(Debug, Clone, PartialEq)]
pub struct Travel {
    machine: Machine,
    /// The machine position (mm) of the program zero of each work offset, by its code (`G54`,
    /// `G54.1 P3`). Without a Z, Z is compared by size only.
    offsets: BTreeMap<String, [Option<f64>; 3]>,
    /// The length offset of each tool (mm); tool 0 is what is in the spindle before the first
    /// tool change.
    lengths: BTreeMap<u32, f64>,
}

impl Travel {
    /// Reads the options as the command line has them: the travel (`X,Y,Z` or
    /// `xmin,ymin,zmin,xmax,ymax,zmax`), work offsets (`G54=X,Y[,Z]`) and tool lengths (`T1=100`),
    /// all in mm. `None` without a travel.
    pub fn parse(
        travel: Option<&str>,
        offsets: &[String],
        lengths: &[String],
    ) -> Result<Option<Travel>, String> {
        let Some(travel) = travel else {
            return if offsets.is_empty() && lengths.is_empty() {
                Ok(None)
            } else {
                Err("--work-offset and --tool-length need --travel".into())
            };
        };
        let machine = match numbers(travel)?[..] {
            [x, y, z] => Machine::Size([x, y, z]),
            [a, b, c, d, e, f] => Machine::Limits {
                min: [a, b, c],
                max: [d, e, f],
            },
            _ => {
                return Err(
                    "--travel takes 3 numbers (the length of X, Y and Z) or 6 (the lowest and the highest machine positions)"
                        .into(),
                );
            }
        };
        if (0..3).any(|k| machine.length(k) <= 0.0) {
            return Err(format!(
                "--travel {travel}: each axis needs a travel above 0"
            ));
        }
        let mut t = Travel {
            machine,
            offsets: BTreeMap::new(),
            lengths: BTreeMap::new(),
        };
        for s in offsets {
            let (name, at) = s
                .split_once('=')
                .ok_or(format!("--work-offset `{s}`: write G54=X,Y,Z"))?;
            let at = match numbers(at)?[..] {
                [x, y] => [Some(x), Some(y), None],
                [x, y, z] => [Some(x), Some(y), Some(z)],
                _ => return Err(format!("--work-offset `{s}`: write G54=X,Y,Z or G54=X,Y")),
            };
            if t.offsets.insert(offset_name(name)?, at).is_some() {
                return Err(format!("--work-offset {name} is given twice"));
            }
        }
        for s in lengths {
            let bad = || format!("--tool-length `{s}`: write T1=100");
            let (tool, length) = s.split_once('=').ok_or_else(bad)?;
            let tool = tool.trim().trim_start_matches(['T', 't']);
            let tool: u32 = tool.parse().map_err(|_| bad())?;
            let [length] = numbers(length)?[..] else {
                return Err(bad());
            };
            if t.lengths.insert(tool, length).is_some() {
                return Err(format!("--tool-length T{tool} is given twice"));
            }
        }
        if !t.offsets.is_empty() && matches!(machine, Machine::Size(_)) {
            return Err(
                "--work-offset needs --travel with 6 numbers: from the length alone, it is not known where machine zero is"
                    .into(),
            );
        }
        if !t.lengths.is_empty() && t.offsets.values().all(|o| o[2].is_none()) {
            return Err("--tool-length needs a --work-offset with a Z".into());
        }
        Ok(Some(t))
    }

    pub fn machine(&self) -> &Machine {
        &self.machine
    }

    /// Whether work offsets are given: then each one that the program uses must be.
    pub(crate) fn places(&self) -> bool {
        !self.offsets.is_empty()
    }

    pub(crate) fn has_offset(&self, name: &str) -> bool {
        self.offsets.contains_key(name)
    }

    /// The machine position of the program zero of a work offset, if it is given.
    pub(crate) fn zero(&self, name: &str, axis: usize) -> Option<f64> {
        self.offsets.get(name)?[axis]
    }

    /// The machine position of Z0 of a work offset with a tool, to compare two levels. A length that
    /// is not given counts as 0 here: it is an error of its own.
    pub(crate) fn level(&self, name: &str, tool: u32) -> Option<f64> {
        Some(self.zero(name, 2)? + self.lengths.get(&tool).unwrap_or(&0.0))
    }

    /// What to add to a program position for the machine position, when all of it is given. In Z
    /// that is the work offset and the length of the tool.
    pub(crate) fn shift(&self, name: &str, axis: usize, tool: u32) -> Option<f64> {
        let zero = self.zero(name, axis)?;
        if axis == 2 {
            Some(zero + self.lengths.get(&tool)?)
        } else {
            Some(zero)
        }
    }
}

fn numbers(s: &str) -> Result<Vec<f64>, String> {
    s.split(',')
        .map(|v| match v.trim().parse::<f64>() {
            Ok(n) if n.is_finite() => Ok(n),
            _ => Err(format!("bad number `{v}` in `{s}`")),
        })
        .collect()
}

/// The work offset of the moves before the first G15 on Okuma: the control keeps the one used last
/// (ncfacts `okuma-osp-p200m`, G15), so it cannot be given.
pub(crate) const BEFORE_G15: &str = "the offset before the first G15";

/// The work offset in force at the start of a program.
pub(crate) fn start(c: Control) -> &'static str {
    match c {
        Control::Okuma => BEFORE_G15,
        _ => "G54",
    }
}

/// How to give the machine position of a work offset that is not given.
pub(crate) fn to_give(name: &str) -> String {
    if name == BEFORE_G15 {
        "write G15 H1 or higher before the first move: the control keeps the offset used last"
            .into()
    } else {
        format!("give --work-offset \"{name}=X,Y,Z\"")
    }
}

/// The name of a work offset as the interpreter writes it: `G54` to `G59`, `G59.1` to `G59.3`,
/// `G54.1 P3`, `G54 P3`, and on Okuma `G15 H3` (G16 H3 is the same offset for one block; H1 to
/// H200 as the Okuma reader takes them, H0 is machine positions).
fn offset_name(s: &str) -> Result<String, String> {
    let bad = || {
        format!(
            "work offset `{s}`: use G54 to G59, G59.1 to G59.3, or G54.1 P1 and up (G54 P1 where the control has it); on Okuma G15 H1 to G15 H200"
        )
    };
    let s: String = s.split_whitespace().collect();
    let s = s.to_ascii_uppercase();
    if let Some(h) = s.strip_prefix("G15H") {
        return match h.parse::<u32>() {
            Ok(h) if (1..=200).contains(&h) => Ok(format!("G15 H{h}")),
            _ => Err(bad()),
        };
    }
    let (code, p) = match s.split_once('P') {
        Some((code, p)) => (code, Some(p.parse::<u32>().map_err(|_| bad())?)),
        None => (s.as_str(), None),
    };
    match (code, p) {
        ("G54" | "G54.1", Some(p)) if p > 0 => Ok(format!("{code} P{p}")),
        ("G54" | "G55" | "G56" | "G57" | "G58" | "G59" | "G59.1" | "G59.2" | "G59.3", None) => {
            Ok(s)
        }
        _ => Err(bad()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(travel: &str, offsets: &[&str], lengths: &[&str]) -> Result<Option<Travel>, String> {
        let own = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        Travel::parse(Some(travel), &own(offsets), &own(lengths))
    }

    const LIMITS: &str = "-762,-406,-508,0,0,0";

    #[test]
    fn reads_the_travel_the_offsets_and_the_lengths() {
        let t = parse("762,406,508", &[], &[]).unwrap().unwrap();
        assert_eq!(t.machine(), &Machine::Size([762.0, 406.0, 508.0]));
        let t = parse(
            LIMITS,
            &["g54=-300,-200,-400", "G54.1p3=-1,-2", "g15 h200=-5,-6"],
            &["T1=100", "2=50"],
        );
        let t = t.unwrap().unwrap();
        assert_eq!(t.machine().length(1), 406.0);
        assert_eq!(t.shift("G54", 0, 9), Some(-300.0));
        assert_eq!(t.shift("G54", 2, 1), Some(-300.0));
        assert_eq!(t.shift("G54", 2, 9), None);
        assert_eq!(t.shift("G54.1 P3", 1, 1), Some(-2.0));
        assert_eq!(t.shift("G54.1 P3", 2, 1), None);
        assert_eq!(t.shift("G15 H200", 0, 1), Some(-5.0));
        assert!(!t.has_offset(BEFORE_G15));
        assert_eq!(Travel::parse(None, &[], &[]), Ok(None));
    }

    #[test]
    fn refuses_what_it_cannot_use() {
        let before = format!("{BEFORE_G15}=1,2,3");
        for (travel, offsets, lengths) in [
            ("1,2", vec![], vec![]),
            ("1,2,0", vec![], vec![]),
            ("1,2,nan", vec![], vec![]),
            ("1,2,inf", vec![], vec![]),
            ("0,0,0,1,1,-1", vec![], vec![]),
            // Where machine zero is, is not known from a length.
            ("762,406,508", vec!["G54=0,0,0"], vec![]),
            (LIMITS, vec!["G54"], vec![]),
            (LIMITS, vec!["G54=1"], vec![]),
            (LIMITS, vec!["G53=1,2,3"], vec![]),
            (LIMITS, vec!["G54.1=1,2,3"], vec![]),
            (LIMITS, vec!["G55 P1=1,2,3"], vec![]),
            // H0 is machine positions; the Okuma reader takes H up to 200; G16 is for one block.
            (LIMITS, vec!["G15 H0=1,2,3"], vec![]),
            (LIMITS, vec!["G15 H201=1,2,3"], vec![]),
            (LIMITS, vec!["G15=1,2,3"], vec![]),
            (LIMITS, vec!["G16 H1=1,2,3"], vec![]),
            (LIMITS, vec![before.as_str()], vec![]),
            (LIMITS, vec!["G54=1,2,3", "g54=1,2,3"], vec![]),
            (LIMITS, vec!["G54=1,2,3"], vec!["T1"]),
            (LIMITS, vec!["G54=1,2,3"], vec!["Tx=1"]),
            (LIMITS, vec!["G54=1,2,3"], vec!["T1=1", "T1=2"]),
            (LIMITS, vec!["G54=1,2"], vec!["T1=1"]),
            (LIMITS, vec![], vec!["T1=1"]),
        ] {
            let r = parse(travel, &offsets, &lengths);
            assert!(r.is_err(), "{travel} {offsets:?} {lengths:?}: {r:?}");
        }
        assert!(Travel::parse(None, &["G54=1,2,3".into()], &[]).is_err());
    }
}
