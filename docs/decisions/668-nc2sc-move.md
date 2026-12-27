## CamCraftLabs#668 - gcode-sim moves from CamCraftLabs to its own public repository

**Decided.**
- `crates/gcode-sim` of CamCraftLabs moved here with its history (`git subtree split --prefix=crates/gcode-sim` at CamCraftLabs commit `290a96c359582db597227cd9b3f6ef08a7147450`). The crate is at the root of this repository, which is a one-member Cargo workspace with the same `[workspace.package]` and `[workspace.dependencies]` entries that CamCraftLabs and CamCraft use.
- Licence Apache-2.0, the same as CamCraftLabs and CamCraft, so the later fold-in into CamCraft needs no licence change. The `LICENSE` file is CamCraftLabs' file, unchanged. CamCraftLabs has no `NOTICE` file, so none is added.
- CamCraftLabs PR #703 (the STEP mesh at a tenth of the tolerance, merge `46bbe82a`) merged after that split. A second split at `d026dabd6b08cdb663280bbdb535befd0ff83b30` gives the same first three commits and the one commit of that PR that changed `crates/gcode-sim` (`a8ad1934`); its review fix changed `machinability-web` and the decision file, and comes with the pin below. The split is merged here, with its test part copied to `tests/fixtures/thin_tube.step`.
- The three CamCraftLabs crates that gcode-sim uses (`nc-lint`, `ncfacts`, and `machinability-web` behind the `step` feature) are **git dependencies pinned to one commit**, then `d026dabd` (PR #703 changed `machinability-web`), not copies; #75 moved the pin again ([75-rebuild-port.md](75-rebuild-port.md)). The copied data files are the same at `290a96c3` and `d026dabd`. Since #47 the pin is `c581e596` (CamCraftLabs PR #940: the STEP reader finds the tip of a cone); the copied data files did not move with it. Since #140 it is `50b9f7a8` ([140-step-pin.md](140-step-pin.md)).
- The data that the tests and `--facts` read is copied unchanged, with its origin beside it: five ncfacts files ([data/ncfacts/README.md](../../data/ncfacts/README.md)) and three CamCraft-posted test-part programs with their manifest ([tests/README.md](../../tests/README.md)). The test paths changed from `../../data/ncfacts` and `../../support/testpart/reference` to `data/ncfacts` and `tests/fixtures/testpart`; nothing else in `src/` or `tests/` changed.
- The reporting rules, issue form and fixture rule of CamCraftLabs PR #712 are ported here ([668-nc2sc-reporting.md](668-nc2sc-reporting.md)).
- `Cargo.lock` starts from CamCraftLabs' lock at the same commit, so the external crates keep the versions that CamCraftLabs tested.

**Why.** The converter gets its own issues, reports and releases. A pinned git dependency keeps one copy of the tokenizer and the facts loader, and a change to them is a deliberate move of the `rev`. The copied data is small (five files) and changes rarely, and a copy lets the tests run with no CamCraftLabs checkout.

**Dropped.**
- Copying `nc-lint` and `ncfacts` into this repository: two copies of the same code would drift, and `nc-lint` brings `findings` with it.
- Publishing those crates to crates.io first: they are not published, and publishing them is a decision for CamCraftLabs.
- A path dependency on a CamCraftLabs checkout: the repository would not build alone.
- Rewriting the history (for example to change `#668` in the old commit messages to `CamCraftLabs#668`): the commits stay as they were in CamCraftLabs; the README and AGENTS.md say what `#668` means there.

**Cost to change.** To move the CamCraftLabs crates, change the `rev` of all three in `Cargo.toml` together and run the tests. To vendor them instead, copy the crates at a commit with their provenance and drop the git dependencies.
