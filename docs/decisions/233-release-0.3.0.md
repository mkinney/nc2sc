## #233 - What the release 0.3.0 holds, and the SolidCraft that the plugin asks for

**Decided.**

- The release is made as in [142-release.md](142-release.md) and [162-release-0.2.0.md](162-release-0.2.0.md): the same four downloads of `gcode-sim`, unsigned, without the STEP reader and without `sheet-sim`. A tag publishes, and no pull request does. Every crate, with the plugin, is 0.3.0.
- **The changelog starts with what 0.2.0 passes.** Twelve kinds of wrong program, numbered, each with its issue and its program: six in `gcode-sim`, the plugin and the web page, six in `sheet-sim`. Each was run with a build of 0.2.0 and of 0.3.0; the outputs are in the pull request. Then what is new, in groups, in short lines, each with a link to the docs that hold its details.
- **The plugin asks for SolidCraft 0.77.0 or later** (`MIN_HOST_VERSION`), the newest stable release on 2026-12-29, and CI pins that release. Before, it asked for 0.67.0. The three scripts that pin SolidCraft (`tools/gcode-rebuild/install-solidcraft.sh`, `web/tests/solidcraft.sh`, `sheet/tests/solidcraft.sh`) move together, and `plugin/tests/manifest.rs` now checks all three against the manifest. CI still runs the cases with the newest release that it finds, so that a newer one that differs is seen. A higher minimum is the owner's choice ([151-design-size.md](151-design-size.md)). The owner said on 2026-12-27, for all our plugins: "We should only be testing latest sc versions". The minimum follows from that: a plugin promises only what it is tested with.
- **The step with SolidCraft 0.68 and 0.70 is gone** from `plugin.yml`: those releases are below the minimum.
- **The design format stays `solidcraft/95`**, the newest that 0.67.0 reads. The web page writes the same design, and an older SolidCraft would open a newer format only as a design of a newer version, with a warning.

**Why.** A plugin should promise only the SolidCraft that it was tested with; CamCraftLabs decided the same for its own plugins ([CamCraftLabs 1338-one-solidcraft.md](https://github.com/mkinney/CamCraftLabs/blob/main/docs/decisions/1338-one-solidcraft.md)). SolidCraft brings out releases often, so a table of tested versions would not stay true. The user of 0.2.0 needs first what 0.2.0 missed: that is what makes them check a program again.

**What it can pass.** The plugin's cases run in 0.77.0 in CI. Whether SolidCraft 0.77.0 brings the design up to its own format on opening, and in how much memory, was measured for 0.68 to 0.71 (`convert/src/budget.rs`), not for 0.77.0; the long-program cases in CI are the check.

**Dropped.** A format that 0.77.0 writes: it changes the web page's design too, and it is a change of its own. Keeping 0.67.0 as the minimum: the versions between it and the newest stay untested, and it promises them.

**Cost to change.** A newer SolidCraft: the version and SHA-256 in the three scripts and `MIN_HOST_VERSION`; the test names a script that differs. Back to an older minimum: the constant, the scripts, and a CI step on that version.
