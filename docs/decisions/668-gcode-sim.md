## CamCraftLabs#668 - gcode-sim: simulate a G-code program and compare with the model (level 1)

**Decided.** A new crate `crates/gcode-sim` (library and CLI) does the following:
- Reads a 3-axis milling program for one of five controls (LinuxCNC, Tormach PathPilot, FANUC, Centroid CNC12, Haas NGC) with its own small interpreter.
- Removes material from a box of stock with a Z-dexel grid (one material column for each XY cell) for flat, ball, bull-nose, drill and chamfer tools.
- Reports three kinds of move: a rapid that removes stock (error), a cut with the spindle stopped (error), and a feed move steeper than 45° that plunges into stock with a tool that is not a drill (warning).
- Writes the machined part as STL and 3MF.
- Compares the part with an STL model (STEP with the optional `step` feature). The deviation is the signed distance from the top of each column's material to the model surface: negative inside the model (over-cut), positive outside it (material left). The report gives the worst over-cut and the worst material left with the program line that last cut each, a per-line list of the worst lines, pass or fail at `--tol`, and a colour map as PLY and 3MF with a colour on each vertex.
- Fails the run (an error) on each block that it skips and that can change the cut: macro statements, subprogram calls, probing, a G code that it does not interpret, a malformed word, a repeat on an arc, axis words with no motion mode, and a Z below the stock top at an unknown XY. M72 on LinuxCNC and PathPilot is one too, because it restores units and modes (LinuxCNC doc p.985).
- Fails the run on two more kinds of block whose path on the machine may not be the simulated one:
  - X or Y going to a machine position (G28, G30, G53) while Z is known and below the stock top. Centroid's G28 is free of it when Z goes home too, because it raises Z first.
  - On FANUC and Haas, a length other than 0 without a decimal point (X, Y, Z, R, and I, J, K on an arc).
- Fails the run when the model reaches out of the stock by more than the tolerance on any side, because only the columns of the stock are compared.
- Reads a tool comment in the unit that the program sets, also when the comment comes before G20/G21.
- Gives no unit when none is set: without G20/G21 and without `--units`, the run reports an error and takes mm.

The dialect rules that change what a program cuts are each tied to a page-checked ncfacts claim, written in our own words in `dialect.rs` and in the report:

| Rule | LinuxCNC | Tormach | FANUC | Centroid | Haas |
|---|---|---|---|---|---|
| I/J/K mode | G90.1/G91.1 (LinuxCNC doc p.933) | G90.1/G91.1 (Tormach KB 1100MX p.7) | incremental (FANUC America p.133) | incremental (CNC12 mill p.242) | incremental (NGC 96-8210 p.359) |
| G98 level | higher of start and R (p.976) | start if above R, else R (24R manual p.183) | initial level (0i-F Plus MC p.40) | initial level (p.274) | level before the cycle (p.259) |
| Cycle repeat word | L (p.966) | L (no fact in ncfacts yet) | K (0i-F Plus MC p.48) | L (no fact in ncfacts yet) | L (p.412); K on G83 is a peck depth |
| Arc radius check | error above 0.5 mm, or above 0.005 mm and 0.1 % of r (p.934) | error above 0.002 mm (24R manual p.173) | parameter, not in our facts: no check | no check | no check |
| Number without a decimal point | whole unit | whole unit | parameter 3401 bit 0: mm or the least input increment (0i-F Plus handbook B-64697EN/01 p.256) | whole unit (no fact in ncfacts yet) | X, Y, Z in 0.001 mm or 0.0001 inch (Programming Workbook 2015 p.34) |
| G28 for all axes | together | together | together | Z up first (p.246) | together (p.371) |
| X in a G4 block | a move | a move | the dwell time (0i-D, `fanuc-0id` G04) | the dwell time (`centroid-cnc12` G04) | taken as a move (the facts name only P) |

Where the table says "together" for G28 without a page, it is the careful reading, not a cited fact. Haas I, J, K and R without a decimal point are taken like X, Y and Z; no fact confirms that yet.

With `--facts`, a G or M code that the control's ncfacts file does not name is a warning.

The thresholds are our own choices, not control facts:
- A cut shallower than 0.001 mm is a touch, not a cut (float noise of programmed levels).
- A plunge is a feed move that goes down more than it goes sideways, outside a canned cycle.
- An arc's chords are within 0.002 mm of the arc.
- Over-cut and material left are measured against `--tol` (0.05 mm by default, the example in the issue).

Two conventions too: the tool is taken to be above the stock at the start and after G53, G28, G30 and M6, which the report states. Cycle pecks and dwells are not modelled, because the hole they cut is the hole of one feed to the bottom.

**Why.**
- *Own interpreter, not nc-sim.* Labs' `nc-sim` (CamCraftLabs#46) is a control simulator: it refuses or does not simulate what the facts do not cover, for example sticky cycle Z and R. It needs a machine file and records no tool shape. A material simulation must go on through such blocks and report them. Its tokenizer is reused: `nc-lint::token`, a path dependency in this workspace.
- *Own dexel, not CamCraft's.* CamCraft's `crates/gcode` and `crates/sim` are Apache-2.0, the same licence as Labs, so copying would be allowed with provenance. But `camcraft-sim` is about 50,000 lines tied to `camcraft-cl`, `camcraft-geometry` and `camcraft-tools`, and level 1 needs a small part of it. An independent implementation is also worth more as a cross-check of CamCraft's own verify than a copy of it.
- *Z-dexel.* A 3-axis program with a vertical tool leaves a height field, so one column per cell is exact for it. The sweep is exact for flat tools and level moves. For ball, bull and cone tools on a sloped move, the lowest point of the tool over a column is a convex function along the move, found by golden-section search.
- *Deviation at the column tops.* A column whose centre was cut wrongly has its top within half a cell of the true wall, so walls are measured to half a cell and floors exactly. The vertical ray through the model gives inside or outside, and an XY bucket grid gives the nearest surface. Synthetic tests check a 0.5 mm gouge (found to 1e-6 mm, on its line) and a wall 0.25 mm off (found to within 0.05 mm).
- *Model material gone above the top.* The top alone is not enough: a slot through almost the whole block has its floor near the underside, and a cut that removes an upper slab can end exactly on a lower one. So each vertical piece of the model above the top is measured too, at its middle. Beside a correct wall the middle is as near to the wall as the top is, so a correct part gets no new over-cut. A whole layer of the model that is gone counts with its thickness, because its middle is only half of that from the surface.
- *An error, not a scaled value, for a missing decimal point.* On FANUC the unit depends on a parameter that the program does not show. On Haas the value could be scaled, but such a program is wrong in practice, and the fix (write the point) is the same for both.
- *Pass or fail.* Material left where the program never cut fails the run. It can be raw stock for another setup, but a missing operation looks the same, so the caller must say so: `--other-setup` names a rectangle in X and Y, and the report lists it with the number of columns it excused. The rectangle excuses only columns that this program never cut. (The first version ignored all uncut stock; the review of PR #670 showed that an empty program then passed.)
- *Errors, not warnings, for skipped blocks.* A warning does not change `pass`, so a skipped plunge could pass. An "incomplete" state beside pass and fail would be a third result for each caller to handle, for the same exit status.

**Dependencies.** No new external crate.
- `nc-lint`, `ncfacts` and `machinability-web` are crates of this workspace. `machinability-web` is only behind the optional `step` feature: it brings monstertruck-io and spade, decided in [97-step-reader.md](https://github.com/mkinney/CamCraftLabs/blob/main/docs/decisions/97-step-reader.md).
- `serde` and `serde_json` are workspace dependencies already.
- The zip writer for 3MF is copied from `crates/plugin-release/src/zip.rs` (this repository, Apache-2.0), with the provenance in the file.

**Clean room.** The inputs are programs that CamCraft's own posts wrote, synthetic programs written for the tests, and models that SolidCraft exported. No Fusion, HSMWorks or Autodesk program or post was read. CAMotics and LinuxCNC were not run; a cross-check in a container is still open.

**Dropped.**
- A tri-dexel or voxel grid: it would cover undercuts that a 3-axis vertical tool cannot make. Level 2 or 5-axis work can add it.
- Reading STEP in the default build: it is too heavy a dependency for the default, so STL comes first and STEP is a feature.
- A smooth (vertex) height-field mesh: the stair-step mesh is the exact dexel volume, and the merged rectangles keep 2.5D parts small (49,830 triangles for the owner's 4 x 3 in test plate at 0.1 mm).
- Using `nc-sim` as the motion source, for the reasons above.

**Can pass a bad program.** These are not checked, and each is in the report's `limits`:
- cutter compensation (G41/G42 is an error that says the path was taken as programmed);
- G10, G52, G92, subprograms, macros and probing (each is an error where it appears, so the run does not pass; G68, scaling, mirror and polar coordinates: [11-transforms.md](11-transforms.md));
- stock in an `--other-setup` rectangle that no other setup removes;
- different work offsets (all are taken as one zero);
- holder, shank and flute length;
- feeds and speeds, and machine travel unless it is given (#18 of this repository, [18-machine-travel.md](18-machine-travel.md));
- the stock bottom and the sides below the cut.

A STEP model read with the `step` feature has its curved faces meshed with chords of up to 0.3 rad (`machinability-web` `mesh::ANGLE`). A hole then reads 1.12 % of its radius too small: on the owner's test plate, 0.085 mm on a 7.62 mm wall radius and 0.062 mm on a 5.56 mm one, the same ratio. So the cause is the model's mesh, not the program. Use a fine STL for tight walls.

**Open question for the owner.** The Tormach 24R operator's manual (p.173) says the control stops when the start and end radii of an arc differ by more than 0.002 mm (0.0002 in). CamCraft's Tormach post writes I/J to 4 places in inch, and on small helical ramps (R about 1.27 mm) the radii differ by 0.0036 mm. gcode-sim reports these as errors: 62 on test part 1, 81 on part 3 and 343 on part 4. Read as LinuxCNC (whose documented rule allows 0.005 mm and 0.1 %), the same arcs pass. Whether PathPilot really stops on them is a question for the owner's machine; this PR does not decide it.

**Cost to change.** The crate is self-contained, so a change of method touches one module:
- interpreter: `interp.rs`, `motion.rs`, `cycles.rs`;
- stock: `dexel.rs`;
- deviation: `deviation.rs`, `grid.rs`;
- output: `mesh.rs`, `write.rs`.
The report is JSON with named fields. A later version can add fields freely, but must keep the meaning of `pass`, `max_overcut` and `max_undercut`.

**Fold-in plan.** Through a normal CamCraft PR under CamCraft's AGENTS.md, with its CamCraft issue linking back here:
1. The motion comes from `camcraft-gcode::parse_with` with its `Dialect` presets instead of our interpreter. The five dialect rules above are checked against CamCraft's presets, and our cycle and arc tests become pinning tests.
2. The stock comes from `camcraft-sim`'s dexel (`stock_sim`). Our hand-worked tests (pocket, arcs, tool profiles, G81/G83, repeats) run against it first; any difference is a finding for one of the two.
3. New in CamCraft: the deviation (`deviation.rs`, `grid.rs`), the per-line report and the colour map. They go into `camcraft-sim` (verify) or a `camcraft-cli` subcommand, and the tools come from `camcraft-tools`.
4. The 3MF zip writer is dropped if CamCraft has one. No new dependency comes with the fold-in.
