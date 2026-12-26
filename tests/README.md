# Test fixtures of gcode-sim

Ported from CamCraftLabs PR #712 (`crates/gcode-sim/tests/README.md`), with the paths of this repository.

## The rule

Every fixture (a G-code program, tool table, model or expected output that a test reads or holds) has its **source** and its **licence** recorded here, in the same PR that adds it.

For now, a G-code fixture is **our own hand-written G-code or CamCraft output only**. No output of an open-source CAM program ([owner's answer](https://github.com/mkinney/nc2sc/pull/32#issuecomment-7869935443)). Tool tables and models are our own or CamCraft's too.

Never add G-code or post files from Autodesk Fusion, HSMWorks or Inventor CAM, probing macros, or a user's file. Problem reports follow [docs/REPORTING.md](../docs/REPORTING.md).

## Fixtures

Each file under `fixtures/` also has its own row in [fixtures/PROVENANCE.md](fixtures/PROVENANCE.md); `provenance.rs` fails if one does not.

| Fixture | Source | Licence |
|---|---|---|
| Programs, tool table and box models written in the `.rs` files of this folder | written by us for these tests | Apache-2.0 (this repository) |
| `fixtures/testpart/{linuxcnc,haas,fanuc}/*.nc` | CamCraft output: its posts at the commit in [manifest.toml](fixtures/testpart/manifest.toml), test part LABS-TP1, made by CamCraftLabs `support/testpart/make.py`. Copied unchanged from CamCraftLabs `support/testpart/reference/` at commit `290a96c359582db597227cd9b3f6ef08a7147450`; `manifest.toml` holds the SHA-256 of each program | Apache-2.0 (NeoTech/Camcraft) |
| `fixtures/plasma/*.nc` (read by `../sheet/tests/`) | CamCraft output: its Tormach plasma post, copied unchanged from its golden files; commit and SHA-256 of each in [PROVENANCE.md](fixtures/PROVENANCE.md) | Apache-2.0 (NeoTech/Camcraft) |
| `fixtures/wire/*.nc` (read by `../sheet/tests/`) | CamCraft output: its two Sodick wire EDM posts, copied unchanged from its golden files; commit and SHA-256 of each in [PROVENANCE.md](fixtures/PROVENANCE.md) | Apache-2.0 (NeoTech/Camcraft) |
| `fixtures/laser/*.nc`, `fixtures/waterjet/*.nc` (read by `../sheet/tests/`) | CamCraft output: its Grbl laser and generic waterjet posts, copied unchanged from its golden files; commit and SHA-256 of each in [PROVENANCE.md](fixtures/PROVENANCE.md) | Apache-2.0 (NeoTech/Camcraft) |
| Programs written in the `.rs` files of `../sheet/tests/` | written by us for these tests | Apache-2.0 (this repository) |
| `fixtures/thin_tube.step` (read by `step_model.rs`) | CamCraftLabs test part `data/machinability/parts/thin_tube.step`, written by its own generator (`make_parts_plain`); copied unchanged at CamCraftLabs commit `d026dabd6b08cdb663280bbdb535befd0ff83b30` | Apache-2.0 (CamCraftLabs) |
| `fixtures/drill_points.nc` and `drill_points.step` (read by `step_model.rs`) | written by hand for #140; the STEP file is the plate that SolidCraft makes from the program ([how](fixtures/PROVENANCE.md)) | Apache-2.0 (this repository) |
| `fixtures/testpart/manifest.toml` | CamCraftLabs `support/testpart/reference/manifest.toml`, same commit, unchanged | Apache-2.0 (CamCraftLabs) |
| `../tools/gcode-rebuild/plate.nc` and `plate.tools` (read by `rebuild.rs` and the SolidCraft lane) | written by hand for the rebuild; copied unchanged from CamCraftLabs `tools/gcode-rebuild/` at commit `e20f4fc7` | Apache-2.0 (CamCraftLabs) |
| `../plugin/package-tests/*` (read by `../plugin/tests/cases.rs` and SolidCraft's `plugin test`) | written by us for these tests: see [plugin/package-tests/README.md](../plugin/package-tests/README.md) | Apache-2.0 (this repository) |
| `../tools/gcode-rebuild/holes.nc` (read by `rebuild_patterns.rs` and the SolidCraft lane) | written by hand for the patterns of holes (#30) | Apache-2.0 (this repository) |
| `../data/ncfacts/*.jsonl` (read by `cutting.rs`) | see [data/ncfacts/README.md](../data/ncfacts/README.md) | Apache-2.0 (CamCraftLabs) |
| `../examples/**/*.nc`, `tools.txt` and `compare-with-model/first-part.stl` (read by `demos.rs`) | written by us, or CamCraft output: see [examples/README.md](../examples/README.md#where-the-files-come-from) | Apache-2.0 (this repository; NeoTech/Camcraft for its output) |
| `../examples/part4/part4-cut.nc`, `README.md` and `out/part4-cut.md` (read by `part4_demo.rs`) | test part 4: see [examples/README.md](../examples/README.md#where-the-files-come-from) | as in [examples/README.md](../examples/README.md#where-the-files-come-from) |
