//! What the caller of the interpreter decides about a run.
//! Provenance: our own code.

use std::collections::{BTreeMap, BTreeSet};

use nc_lint::token::Code;

use crate::issue::Units;
use crate::tools::{AssumedAngles, Tool};

/// What the caller decides about the run.
#[derive(Debug, Clone)]
pub struct Options {
    /// The unit before the program sets one (a control setting); `None` refuses to guess.
    pub default_units: Option<Units>,
    /// Largest distance between an arc and its chords (mm, above zero).
    pub chord_mm: f64,
    /// The codes that the control's facts name; a code outside it is reported.
    pub known_codes: Option<BTreeSet<Code>>,
    /// The point angles of drills and spot drills whose comments give none (#54).
    pub assumed: AssumedAngles,
    /// The tool table: G41/G42 with D<n> offset by the radius of its tool n (#1).
    pub tools: BTreeMap<u32, Tool>,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            default_units: None,
            chord_mm: 0.002, // as the command line (`--chord`)
            known_codes: None,
            assumed: AssumedAngles::default(),
            tools: BTreeMap::new(),
        }
    }
}
