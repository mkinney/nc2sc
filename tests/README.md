# Test fixtures of gcode-sim

Ported from CamCraftLabs PR #712 (`crates/gcode-sim/tests/README.md`), with the paths of this repository.

## The rule

Every fixture (a G-code program, tool table, model or expected output that a test reads or holds) has its **source** and its **licence** recorded here, in the same PR that adds it.

A fixture may be only:

- G-code or a model that we wrote,
- CamCraft output, or
- output of an open-source CAM program with a licence compatible with this repository's Apache-2.0. A GPL or LGPL program is run only as an external program; its code is not copied here ([AGENTS.md](../AGENTS.md#clean-room-the-same-as-camcraft-and-camcraftlabs)).

The third kind is still an open question: CamCraftLabs#668 says to develop and test only on G-code from CamCraft's posts and on examples written from control manuals. No such fixture exists, and none is added until the owner has said which rule holds (the ASK in CamCraftLabs PR #712).

Never add G-code or post files from Autodesk Fusion, HSMWorks or Inventor CAM, probing macros, or a user's file whose source or licence is not known. Problem reports follow [docs/REPORTING.md](../docs/REPORTING.md).

## Fixtures

| Fixture | Source | Licence |
|---|---|---|
| Programs, tool table and box models written in the `.rs` files of this folder | written by us for these tests | Apache-2.0 (this repository) |
| `fixtures/testpart/{linuxcnc,haas,fanuc}/*.nc` | CamCraft output: its posts at the commit in [manifest.toml](fixtures/testpart/manifest.toml), test part LABS-TP1, made by CamCraftLabs `support/testpart/make.py`. Copied unchanged from CamCraftLabs `support/testpart/reference/` at commit `290a96c359582db597227cd9b3f6ef08a7147450`; `manifest.toml` holds the SHA-256 of each program | Apache-2.0 (NeoTech/Camcraft) |
| `fixtures/thin_tube.step` (read by `step_model.rs`) | CamCraftLabs test part `data/machinability/parts/thin_tube.step`, written by its own generator (`make_parts_plain`); copied unchanged at CamCraftLabs commit `d026dabd6b08cdb663280bbdb535befd0ff83b30` | Apache-2.0 (CamCraftLabs) |
| `fixtures/testpart/manifest.toml` | CamCraftLabs `support/testpart/reference/manifest.toml`, same commit, unchanged | Apache-2.0 (CamCraftLabs) |
| `../data/ncfacts/*.jsonl` (read by `cutting.rs`) | see [data/ncfacts/README.md](../data/ncfacts/README.md) | Apache-2.0 (CamCraftLabs) |
