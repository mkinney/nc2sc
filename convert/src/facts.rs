//! The codes that each control's facts name (data/ncfacts, page-checked), compiled in by build.rs,
//! so that the converter reads no file but the program. Provenance: our own code; the data's
//! provenance is in data/ncfacts/README.md.

use std::collections::BTreeSet;

use gcode_sim::catalog::tr;
use gcode_sim::dialect::Dialect;

type Codes = &'static [(char, i64)];

/// Each control's name and codes (the code times ten, as in gcode-sim).
static CODES: &[(&str, Codes)] = include!(concat!(env!("OUT_DIR"), "/codes.rs"));

/// The G and M codes that the dialect's control facts name.
pub fn known_codes(dialect: &Dialect) -> Result<BTreeSet<(char, i64)>, String> {
    CODES
        .iter()
        .find(|(name, _)| *name == dialect.name)
        .map(|(_, codes)| codes.iter().copied().collect())
        .ok_or_else(|| tr!("convert.facts.no_control_facts", dialect = dialect.name))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::options::CONTROLS;

    #[test]
    fn every_control_has_the_codes_of_its_facts() {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../data/ncfacts");
        for name in CONTROLS {
            let d = Dialect::by_name(name).unwrap();
            let codes = known_codes(&d).unwrap();
            assert!(codes.contains(&('G', 10)), "{name}: G1 is not named");
            let read = gcode_sim::dialect::known_codes(dir.as_ref(), &d).unwrap();
            assert_eq!(codes, read, "{name}");
        }
    }
}
