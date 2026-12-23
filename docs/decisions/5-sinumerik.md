## #5 - The SINUMERIK dialect, a first part

**Decided.**

- `--control sinumerik` has its own reader (`src/sinumerik*.rs`), closed by default. The words that it reads are in `docs/usage.md`; every other word, call or expression is an error, its block is not run, and the position is not known after it. Such a block changes no mode, unit, offset or spindle state and does not end the program; no motion code is in force after it, and a tool that it selects or loads, or may (`M=R1`), is not known. A refused move assumes no unit either. G41, G42 and an M code that is not read are errors and the moves go on; so is a D other than D0 and D1. The sweep, the arcs, the tool comments and the report are the shared ones.
- The control is the 828D, the one with page-checked facts. Where the facts say that SINUMERIK controls differ (G58 and G59: a work offset or a shift of the zero), the code is an error.
- Moves that are run, but where the tool tip may not be at the programmed place, are errors: after D0, after G500, and in G18 or G19 (the plane decides the axis of the tool length). The plane at power-on is G18 (p.63), so a program that moves before G17 gets that error. M6 does not end D0, because it takes the offset that D selected.
- M2, M17 and M30 end the run. Program text after that line is not run and is an error (`after-end`), once, at its first line: a file with a subprogram first (it ends with M17) would otherwise pass with its main program missing. Blank lines, comments and a line with only `%` and a name are no error; a `%` line with more text on it is read as a block.
- Where no fact gives the answer, the block is an error: axis words beside M6, `CR=` with a centre or with `TURN=`, `TURN=` on an arc that ends where it starts, incremental words with G53, G153 or SUPA. The arguments of MSG are texts, and those of WORKPIECE texts and numbers; a variable or an expression there is an error.
- An arc that needs more than 100,000 chords for its tolerance is an error on each control, not a coarser arc. An arc that leaves the coordinate range (#35) is refused whole on each control: none of its chords is cut. The chord limit holds for a path of G41 and G42 (#1) too.
- The arc radius check uses LinuxCNC's limits (0.5 mm, or 0.005 mm and 0.1 % of the radius). No fact gives this control's number; the report's sources say so.
- `data/ncfacts/sinumerik-828d-mill.jsonl` is a selection of unchanged lines from CamCraftLabs, not the whole file (2.4 MB).

**Why.** The same code means a different thing here: G70 and G71 are units, G74 is a reference move, `(` starts a parameter list and not a comment. The shared reader would run a canned cycle for G74 and would drop `(Z-3)` as a comment. A program for this control is mostly calls and frames, so a skipped word is a wrong part. The pages are in the dialect's `sources`.

**Dropped.**

- Extending the shared reader with exceptions for this control: each of its rules would need a second look for the other controls.
- No radius check (as for FANUC): an arc with a wrong centre would then pass with no message.
- Assuming G1 when no motion code is in force, and the tool number of `T="NAME"`: both are guesses.
- Frames, cycles and R parameters: the issue leaves them for later.

**Cost to change.** One more code is one arm in `g_code` or `m_code`, its fact lines and a test. Frames need a transform between the program and the moves. The radius limits are one constant, to replace when a fact gives the control's own.
