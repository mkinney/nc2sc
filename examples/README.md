# Demos

**What can I do with my old G-code?**

1. [lost-model](lost-model/README.md): the model is gone, get the part and its sizes from the program
2. [job-library](job-library/README.md): a folder of programs as one page of pictures
3. [before-you-rerun](before-you-rerun/README.md): an old program, other stock, another control
4. [part4](part4/README.md): a real 26-operation job, from its program alone

**What does it catch?**

5. [compare-with-model](compare-with-model/README.md): a posted program against its model
6. [caught-it](caught-it/README.md): a pass that cuts nothing
7. [planted-mistakes](planted-mistakes/README.md): three mistakes, three lines
8. [two-controls](two-controls/README.md): one arc, two answers

[job-card](job-card/) is the small program that makes the pages and the pictures. It uses the same library as `gcode-sim` and opens no window. `sh examples/run-all.sh` makes every page again (it needs Python 3 for one model). [tests/demos.rs](../tests/demos.rs) checks the numbers in these READMEs. [tests/part4_demo.rs](../tests/part4_demo.rs) checks part 4's README line and makes its page again, which must be the committed one. That program is 16,700 lines, so the test is skipped by a plain `cargo test`; CI runs it with `cargo test --release --test part4_demo -- --ignored`.

**Do not cut metal with these programs.** They are examples, and one is wrong on purpose.

## Where the files come from

Nothing here is, or was made from, output of Autodesk software ([the rule](../AGENTS.md#clean-room-the-same-as-camcraft-and-camcraftlabs)).

| File | Source | Licence |
|---|---|---|
| `lost-model/bracket.nc`, `before-you-rerun/cover.nc`, `caught-it/*.nc`, `planted-mistakes/planted.nc`, `two-controls/arc.nc`, all `tools.txt` | written by hand for these demos | Apache-2.0 (this repository) |
| `compare-with-model/first-part.nc`, `job-library/programs/hole-work.nc`, `job-library/programs/slots.nc` | CamCraft output: `examples/catalog/2d/` of [NeoTech/Camcraft](https://github.com/NeoTech/Camcraft) at commit `3e682947d0569a8a66b420e56846e9e2b77e20a3`, unchanged | Apache-2.0 (NeoTech/Camcraft) |
| `compare-with-model/first-part.stl` | written by `make_model.py`, our own | Apache-2.0 (this repository) |
| `part4/part4-cut.nc`, `part4/part4.step` | test part 4, our own: the program posted by CamCraft (NeoTech/Camcraft `main` at `3e682947d0569a8a66b420e56846e9e2b77e20a3`, built-in Tormach PathPilot post) and the model written by SolidCraft, both unchanged, published with [the owner's permission](https://github.com/mkinney/nc2sc/pull/34#issuecomment-7869868928) ([details](part4/README.md#where-the-files-come-from)) | Apache-2.0 (this repository) |
| everything in an `out` folder | made by `job-card` from the files above | Apache-2.0 (this repository) |

The spindle speeds and feeds in the hand-written programs are those that CamCraft posted for the same tools in `first-part.nc`, converted to inch where needed. They are there to make the programs complete. They are not a recommendation.
