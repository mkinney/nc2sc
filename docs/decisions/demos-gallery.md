## Demos in `examples/`: what is published

There is no issue for this PR, so the file has no number.

**Decided.**
- The demos hold only programs that we wrote by hand and CamCraft output that is already public: three programs of the example catalogue of NeoTech/Camcraft, unchanged, with their commit in [examples/README.md](../../examples/README.md#where-the-files-come-from).
- No private test part of the maintainer is in them now. [AGENTS.md](../../AGENTS.md#private-data) forbids it. The owner allows one exception: the program and the model of test part 4 may be published in `examples/`, after personal metadata, paths and machine connection details are removed ([owner's answer, 2026-12-19](https://github.com/mkinney/nc2sc/pull/34#issuecomment-7869868928)). This covers part 4 only. Adding it is follow-up work.
- The pages and pictures come from `examples/job-card`, a Cargo example that uses the public API of the library. `src/` and the JSON report do not change, and there is no new dependency: the PNG writer is our own.

**Why.** The gallery must be reproducible by anyone, from files that we may publish.

**Dropped.** A new output of `gcode-sim` itself for the sizes, the tool list and the passes that cut nothing. The report is a format that others depend on; this can move there when the plugin (#22) shows what it needs.

**Cost to change.** Test part 4 can join the demos: one folder, one line in `jobs.txt`, one row in the table of sources.
