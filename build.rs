//! Collects the English catalog fragments (`src/catalog/en/*.rs`, #33), so that a new one needs no
//! line in a list. Provenance: our own code, after CamCraftLabs `crates/mold/build_catalog.rs`
//! (Apache-2.0).

use std::error::Error;
use std::fmt::Write as _;
use std::path::PathBuf;

fn main() -> Result<(), Box<dyn Error>> {
    let dir = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR")?).join("src/catalog/en");
    println!("cargo::rerun-if-changed=build.rs");
    println!("cargo::rerun-if-changed={}", dir.display());
    let mut paths = std::fs::read_dir(&dir)?
        .map(|entry| entry.map(|e| e.path()))
        .collect::<Result<Vec<_>, _>>()?;
    paths.sort();
    let (mut text, mut parts) = (String::new(), Vec::new());
    for (i, path) in paths.iter().enumerate() {
        if path.extension().and_then(|e| e.to_str()) != Some("rs") {
            return Err(format!("{}: expected a Rust catalog fragment", path.display()).into());
        }
        writeln!(text, "#[path = {path:?}]\nmod part_{i};")?;
        parts.push(format!("part_{i}::ENTRIES"));
    }
    writeln!(text, "const PARTS: &[Entries] = &[{}];", parts.join(", "))?;
    let out = PathBuf::from(std::env::var("OUT_DIR")?).join("catalog_parts.rs");
    std::fs::write(out, text)?;
    Ok(())
}
