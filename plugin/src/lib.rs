//! nc2sc as a SolidCraft importer plugin (#22): opens a `.nc`, `.tap` or `.ngc` program as a design.
//! `open.rs` reads the file and runs the shared conversion (nc2sc-convert, the same as the web
//! page's), `manifest.rs` makes `plugin.json`, and `component.rs` is the glue to SolidCraft, in the
//! WebAssembly build only.
//! Provenance: our own code against SolidCraft's plugin interface (MIT OR Apache-2.0), v0.67.0.

pub mod manifest;
pub mod open;

#[cfg(target_arch = "wasm32")]
mod component;
