//! Reads the control facts (data/ncfacts) with gcode-sim's own reader and writes the G and M codes
//! that each control's facts name as a Rust table, so that the converter carries the codes and not
//! 3 MB of facts. Provenance: our own code; the data's provenance is in data/ncfacts/README.md.

use std::error::Error;
use std::fmt::Write as _;
use std::path::PathBuf;

use gcode_sim::dialect::{Dialect, NAMES, known_codes};

fn main() -> Result<(), Box<dyn Error>> {
    let dir = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR")?).join("../data/ncfacts");
    println!("cargo::rerun-if-changed=build.rs");
    println!("cargo::rerun-if-changed={}", dir.display());
    let mut table = String::from("&[\n");
    for name in NAMES.split(", ") {
        let dialect = Dialect::by_name(name)?;
        let codes = known_codes(&dir, &dialect)?;
        writeln!(table, "({:?}, &{:?}),", dialect.name, Vec::from_iter(codes))?;
    }
    table.push(']');
    let out = PathBuf::from(std::env::var("OUT_DIR")?).join("codes.rs");
    std::fs::write(out, table)?;
    Ok(())
}
