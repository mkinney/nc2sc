//! Prints the plugin's `plugin.json` (package.sh). Provenance: our own code.

use std::io::Write as _;

fn main() -> std::io::Result<()> {
    let text = serde_json::to_string_pretty(&nc2sc_plugin::manifest::manifest())?;
    writeln!(std::io::stdout(), "{text}")
}
