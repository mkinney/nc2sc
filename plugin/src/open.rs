//! Opens one program: refuses what is too large before it is read, reads the rest in pieces of at
//! most 1 MiB (#19), runs the conversion and gives SolidCraft the import report.
//! Provenance: our own code on nc2sc-convert.

use gcode_sim::catalog::{t, tr};
use nc2sc_convert::limits::MAX_PROGRAM_BYTES;
use nc2sc_convert::options::{self, ImportOptions};
use nc2sc_convert::report::item;
use nc2sc_convert::{Host, Refusal, cut};
use serde_json::{Value, json};

/// The most bytes that SolidCraft gives for one read of the file.
pub const READ_BYTES: u32 = 1 << 20;

/// Where the program comes from, on top of where the design goes.
pub trait Files: Host {
    /// At most `len` bytes of the program from `offset`; empty at its end.
    fn read(&mut self, offset: u64, len: u32) -> Result<Vec<u8>, Refusal>;
    /// The memory of this import so far (MiB), where it is known.
    fn memory_mib(&self) -> Option<usize> {
        None
    }
}

/// The options of the dialog. The control has no default: the wrong one reads a program wrongly, and
/// a script or an agent that opens a file sees no dialog.
fn read_options(text: &str) -> Result<ImportOptions, Refusal> {
    let mut v: Value = match text.trim() {
        "" => json!({}),
        text => serde_json::from_str(text).map_err(|e| Refusal::invalid("options", e))?,
    };
    let given = v.get("control").and_then(Value::as_str).unwrap_or("");
    if given.trim().is_empty() {
        return Err(Refusal::invalid("control", t("plugin.open.no_control")));
    }
    // The form has no empty number field for "assume no angle": 0 says it.
    if let Some(o) = v.as_object_mut() {
        for key in ["drill_angle", "spot_angle"] {
            if o.get(key).and_then(Value::as_f64) == Some(0.0) {
                o.remove(key);
            }
        }
    }
    options::parse(&v)
}

fn read_program(files: &mut dyn Files, size: u64) -> Result<String, Refusal> {
    let too_large = || {
        Refusal::Unsupported(tr!(
            "convert.cut.program_larger_mib",
            max_program_bytes = MAX_PROGRAM_BYTES >> 20
        ))
    };
    if size > MAX_PROGRAM_BYTES as u64 {
        return Err(too_large());
    }
    let mut bytes = Vec::with_capacity(size as usize);
    loop {
        if files.cancelled() {
            return Err(Refusal::Cancelled);
        }
        let piece = files.read(bytes.len() as u64, READ_BYTES)?;
        if piece.is_empty() {
            break;
        }
        bytes.extend_from_slice(&piece);
        if bytes.len() > MAX_PROGRAM_BYTES {
            return Err(too_large());
        }
    }
    // A part of a program must not pass for the whole one.
    if (bytes.len() as u64) < size {
        return Err(Refusal::invalid("file", t("plugin.open.file_ended_early")));
    }
    // Old programs have comments in other encodings; only the comments can be affected.
    Ok(match String::from_utf8(bytes) {
        Ok(text) => text,
        Err(e) => String::from_utf8_lossy(e.as_bytes()).into_owned(),
    })
}

/// Converts the program `name` of `size` bytes; the design goes to `files`. Returns the import
/// report, as JSON text.
pub fn open(
    files: &mut dyn Files,
    name: &str,
    size: u64,
    options: &str,
) -> Result<String, Refusal> {
    let opts = read_options(options)?;
    let text = read_program(files, size)?;
    let done = cut(&text, name, &opts, as_host(files))?;
    drop(text);
    done.write_design(as_host(files))?;
    let mut report = done.report;
    // Also after a run with no finding: that proves no program safe (#23, "No false comfort").
    if let Some(items) = report["items"].as_array_mut() {
        items.push(item(
            "info",
            t("plugin.open.not_safety_check"),
            t("plugin.open.this_import"),
            t("plugin.open.check_on_control"),
            "not-a-safety-check",
        ));
    }
    report["details"]["not_simulated"] = json!(gcode_sim::limits_text());
    if let Some(mib) = files.memory_mib() {
        report["details"]["memory_mib"] = json!(mib);
    }
    Ok(report.to_string())
}

fn as_host(files: &mut dyn Files) -> &mut dyn Host {
    files
}
