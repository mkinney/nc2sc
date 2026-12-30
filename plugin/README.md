# The SolidCraft plugin

Opens a 3-axis milling program (`.nc`, `.tap`, `.ngc`) in SolidCraft as the part that it cuts ([#22](https://github.com/mkinney/nc2sc/issues/22)). It uses the converter of the [web page](../docs/web-page.md) (`../convert`), so both make the same design:

- the machined part as one mesh body;
- the toolpath as sketches, a colour for each tool, rapids in red;
- a timeline group for each operation;
- an import report with everything that nc2sc found wrong or assumed, each with its line.

![Part 4 of the examples with its toolpath, a colour for each tool](docs/images/02-toolpath-by-tool.png)

A render of the opened design, not SolidCraft's window. More: [a program as a part](docs/images/01-program-as-part.png), [a fault and its message](docs/images/03-fault-and-message.png).

Its releases are in [mkinney/solidcraft-nc2sc](https://github.com/mkinney/solidcraft-nc2sc). It needs SolidCraft 0.77.0 or later and asks for no permission. It is tested with that version, the newest stable release when this plugin version was made ([#233](https://github.com/mkinney/nc2sc/issues/233)). With an older SolidCraft, update SolidCraft first.

**It is not a safety check.** A program without a finding can still be wrong. The report says so after every import.

## What it asks

| Field | |
|---|---|
| Control | Must be chosen; there is no default. The same G-code can cut differently on another control. A script that gives none is refused. |
| Unit before G20 or G21 | Used only when the program moves before it gives its unit. "Not known" reads mm and reports an error. |
| Stock in mm | `X,Y,Z`, or two corners. Empty: a guess from the toolpath, and the report says so. |
| Tools | Those that the program's comments do not describe, for example `T2 flat 6; T3 ball 10`. The form is that of [`--tools`](../docs/usage.md), with `;` between tools. A tool without a shape cuts nothing, and that is an error. |
| Drill and spot drill angle | 118 and 90 degrees, as on the web page, only for a plain drill whose comment gives none; the report lists each. 0 assumes nothing. |
| Grid cell | 0.1 mm. For a large stock it is made larger, and the report says so. |

## Limits

A program over 16 MiB is refused with a message before it is read. After 1,000,000 moves the program is cut short, and the report says at which line. A program of that size opens: where SolidCraft could not open all of it, the design shows the part on a coarser grid (at most about 700,000 triangles) and the path with fewer points, and the report says which. The simulation and the checks use every move and the full grid ([why](../docs/decisions/151-design-size.md)). The other limits, and what is not simulated: [docs/web-page.md](../docs/web-page.md), [README](../README.md#what-the-converter-does-not-do-not-bugs).

## Build and test

```sh
rustup target add wasm32-unknown-unknown
sh plugin/ci/install-wasm-tools.sh <folder>                    # Linux x86_64; put it on PATH
sh tools/gcode-rebuild/install-solidcraft.sh <folder>
sh plugin/package.sh target/plugin/nc2sc
solidcraft-cli plugin check target/plugin/nc2sc
solidcraft-cli plugin test target/plugin/nc2sc --require-cases
cargo test -p nc2sc-plugin                                     # the same cases without SolidCraft
```

[The cases](package-tests/README.md) are the repository's examples and eleven programs of our own; `package.sh` adds two at the limits, `ci/surface.sh` and `ci/pecks.sh`. `.github/workflows/plugin.yml` runs all of this, with SolidCraft 0.77.0 and with its newest release, and draws the pictures in `docs/`.

## Where the files come from

| File | Source | Licence |
|---|---|---|
| `src/`, `ci/`, `package.sh`, `tests/`, `icons/nc2sc.svg` | our own | Apache-2.0 (this repository) |
| `wit/plugin.wit` | SolidCraft's plugin interface, v0.67.0, cut to the importer's part (its header says from where) | MIT OR Apache-2.0 (SolidCraft) |
| `package-tests/` | [its README](package-tests/README.md) | Apache-2.0 (this repository) |
| `docs/cover.png`, `docs/images/*.png` | `ci/pictures.py`: renders by `solidcraft-cli snapshot` of the designs that the plugin made from `examples/part4`, `examples/lost-model` and `examples/planted-mistakes` | Apache-2.0 (this repository); part 4 as in [examples/README.md](../examples/README.md#where-the-files-come-from) |
