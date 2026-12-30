//! nc2sc's conversion, apart from where it runs: reads a 3-axis milling program for its control,
//! cuts it from the stock and writes a SolidCraft design with the cut result as a mesh body, the
//! toolpath as sketch wires and one timeline group per operation. The web page (#23) uses it, and
//! the SolidCraft importer plugin (#22) is meant to, so that both give the same design.
//! Provenance: our own code on gcode-sim; the design format is SolidCraft's (MIT OR Apache-2.0).

pub mod budget;
pub mod cut;
pub mod design;
pub mod facts;
pub mod json;
mod limit_items;
pub mod limits;
pub mod options;
mod part;
pub mod report;
pub mod shown_path;
pub mod toolpath;

pub use cut::{Cut, cut, cut_with_moves};

/// Why a conversion did not happen.
#[derive(Debug, Clone, PartialEq)]
pub enum Refusal {
    /// The file or an option is broken: the field and why.
    Invalid { field: String, reason: String },
    /// The file is valid but is not converted.
    Unsupported(String),
    /// The design could not be handed over.
    Host(String),
    /// The user pressed Cancel.
    Cancelled,
}

impl Refusal {
    pub fn invalid(field: &str, reason: impl ToString) -> Refusal {
        Refusal::Invalid {
            field: field.into(),
            reason: reason.to_string(),
        }
    }
}

impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Refusal::Invalid { field, reason } => write!(f, "{field}: {reason}"),
            Refusal::Unsupported(why) | Refusal::Host(why) => f.write_str(why),
            Refusal::Cancelled => f.write_str(gcode_sim::catalog::t("convert.cancelled")),
        }
    }
}

/// What the conversion needs from where it runs: where the design goes, progress and Cancel.
pub trait Host {
    /// Takes the next bytes of the design (at most [`limits::WRITE_BYTES`] a call).
    fn write(&mut self, bytes: &[u8]) -> Result<(), Refusal>;
    fn progress(&mut self, _fraction: f32, _message: &str) {}
    fn cancelled(&mut self) -> bool {
        false
    }
}

/// Keeps the design in memory.
#[derive(Debug, Default)]
pub struct MemoryHost {
    pub design: Vec<u8>,
    /// The largest single write.
    pub largest_write: usize,
}

impl Host for MemoryHost {
    fn write(&mut self, bytes: &[u8]) -> Result<(), Refusal> {
        self.largest_write = self.largest_write.max(bytes.len());
        self.design.extend_from_slice(bytes);
        Ok(())
    }
}
