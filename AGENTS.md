# AGENTS.md

Rules for each contributor, human or agent. Adapted from [CamCraftLabs' AGENTS.md](https://github.com/mkinney/CamCraftLabs/blob/main/AGENTS.md), where this code started. The goal is the same: code that can move into [NeoTech/Camcraft](https://github.com/NeoTech/Camcraft) without a rewrite.

## Clean room (the same as CamCraft and CamCraftLabs)

- Do not read, decompile or trace HSMWorks or Fusion 360 binaries, posts (`.cps` from Autodesk) or their G-code output. Copy none of their text. This includes Inventor CAM and output pasted into an issue (see [docs/REPORTING.md](docs/REPORTING.md#for-maintainers-and-agents-triaging)).
- Do not use Renishaw or Fanuc probing macro code.
- Allowed sources: public G-code standards (RS-274, ISO 6983), machine-tool handbooks, control manuals (for behaviour only), published technical literature, and our own notes.
- Control facts are written in our own words, with the manual and the page. Never commit manual text or the manuals themselves.
- GPL and LGPL tools (for example LinuxCNC `rs274`, CAMotics, OpenCAMLib) are called as external programs in tests and harnesses only, inside their own containers. Do not vendor GPL or LGPL code, and do not link it into this crate.
- Each module has a one-line provenance comment: what it implements, and from which public source.
- Each test fixture has its source and licence in [tests/README.md](tests/README.md), and each data file copied from elsewhere has its origin in a README beside it.

## Code (CamCraft conventions)

- Rust edition 2024, MSRV 1.95. `cargo fmt`, `cargo clippy --all-targets --all-features -- -D warnings` and `cargo test` pass.
- No `unwrap()`, `expect()` or `panic!()` outside tests. Errors are returned, with a clear message.
- Few dependencies. Each new dependency is named and justified in its PR (CamCraft's maintainer decides each one at fold-in). The CamCraftLabs crates are pinned to one commit; move them together.
- Files stay under 400 lines.

## Private data

Commit no secrets, keys, hostnames, private paths, personal data or the maintainer's private project files (their test parts and models included). This repository is public.

## Work

Work goes through issues and pull requests. Each PR gets a review by someone who did not write it. `main` stays green.

Each new issue gets exactly one kind label (`bug`, `enhancement` or `documentation`), so agents pick it up.

A PR that completes an issue has `Fixes #N` in its body, so the merge closes the issue. A PR that does only part of an issue has `Refs #N`, and its body says what remains.

**Issue numbers.** `#N` is an issue of this repository. Write a CamCraftLabs issue as `CamCraftLabs#N` and a CamCraft issue as `NeoTech/Camcraft#N`. The first commits of this repository were made in CamCraftLabs: their `#668` is CamCraftLabs#668.

**Decisions: critical ones only.** A PR writes `docs/decisions/<issue>-<slug>.md` (see [docs/decisions/README.md](docs/decisions/README.md)) only when it decides something critical:
- safety of machine output (what G-code is accepted or refused; a check that can pass a bad program),
- clean room or licence (a source, a GPL boundary, a dependency),
- private data or publishing (what goes public, where),
- a data format that others depend on (the JSON report),
- anything the owner or CamCraft's maintainer decided.

Everything else needs no decision file. If unsure whether it is critical, write the file.

## Fold-in to CamCraft

A piece moves into CamCraft through a normal CamCraft PR, under CamCraft's AGENTS.md. Its CamCraft issue links back here. The plan is in [docs/decisions/668-gcode-sim.md](docs/decisions/668-gcode-sim.md).
