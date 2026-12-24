//! The glue to SolidCraft's plugin interface: the world `importer-plugin` of wit/plugin.wit. Only the
//! WebAssembly build has it; what it calls is tested natively.
//! Provenance: our own code against SolidCraft's WIT (MIT OR Apache-2.0), v0.67.0.

wit_bindgen::generate!({ path: "wit", world: "importer-plugin" });

use craft::plugin::log::{self, Level};
use craft::plugin::types::{FieldFailure, PluginError};
use craft::plugin::{control, design, source};
use exports::craft::plugin::importer::Guest;
use gcode_sim::catalog::tr;
use nc2sc_convert::{Host, Refusal};

use crate::manifest::ENTRY;
use crate::open::{Files, open};

struct Plugin;

/// SolidCraft's side of one import. An error of SolidCraft's own is kept here and handed back as it is.
struct Import {
    failed: Option<PluginError>,
}

impl Import {
    fn refuse(&mut self, e: PluginError) -> Refusal {
        let said = Refusal::Host(e.to_string());
        self.failed = Some(e);
        said
    }
}

impl Host for Import {
    fn write(&mut self, bytes: &[u8]) -> Result<(), Refusal> {
        design::write(bytes).map_err(|e| self.refuse(e))
    }

    fn progress(&mut self, fraction: f32, message: &str) {
        control::progress(fraction, message);
    }

    fn cancelled(&mut self) -> bool {
        control::cancelled()
    }
}

impl Files for Import {
    fn read(&mut self, offset: u64, len: u32) -> Result<Vec<u8>, Refusal> {
        source::read("", offset, len).map_err(|e| self.refuse(e))
    }

    /// Memory only grows, so its size now is the most that was used (64 KiB a page).
    fn memory_mib(&self) -> Option<usize> {
        Some(core::arch::wasm32::memory_size(0) / 16)
    }
}

fn invalid(field: &str, reason: String) -> PluginError {
    PluginError::InvalidInput(FieldFailure {
        field: field.into(),
        reason,
    })
}

impl Guest for Plugin {
    fn import_file(
        entry: String,
        file: source::FileInfo,
        options: String,
    ) -> Result<String, PluginError> {
        // A stop inside the plugin says where; without this SolidCraft can only say that it stopped.
        std::panic::set_hook(Box::new(|p| log::log(Level::Error, &p.to_string())));
        if entry != ENTRY {
            return Err(invalid("entry", entry));
        }
        let mut import = Import { failed: None };
        let done = open(&mut import, &file.name, file.size, &options);
        if let Some(mib) = import.memory_mib() {
            log::log(Level::Info, &tr!("plugin.component.memory", mib = mib));
        }
        // SolidCraft shows the reason and not the field, so the reason names the field too.
        let said = done.as_ref().err().map(ToString::to_string);
        done.map_err(|refusal| match (import.failed.take(), refusal) {
            (Some(own), _) => own,
            (None, Refusal::Invalid { field, reason }) => invalid(&field, said.unwrap_or(reason)),
            (None, Refusal::Unsupported(why)) => PluginError::Unsupported(why),
            (None, Refusal::Host(why)) => PluginError::Trap(why),
            (None, Refusal::Cancelled) => PluginError::Cancelled,
        })
    }
}

export!(Plugin);
