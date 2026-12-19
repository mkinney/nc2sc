## CamCraftLabs#668 - gcode-sim meshes a STEP model to a tenth of the tolerance

Copied from CamCraftLabs `docs/decisions/668-step-mesh.md` (CamCraftLabs PR #703, merged in `46bbe82a`), except that the step limit below now also names cones, spheres and tori, as the review of that PR found, and gives no number (256 is only the limit of the refinement). Paths below are CamCraftLabs paths: `crates/gcode-sim/tests/step_model.rs` is `tests/step_model.rs` here, the part is `tests/fixtures/thin_tube.step`, and `crates/machinability-web` stays in CamCraftLabs.

**Decided.** gcode-sim reads a STEP model with a chord error of at most `--tol` / 10 (0.005 mm at the default tolerance). `machinability-web` has `step::read_within(text, deflection)` for it. `step::read`, which the web pages and the plugins use, keeps its 0.1 mm and 0.3 rad and gives the same mesh as before. This replaces the STEP paragraph under "Can pass a bad program" in [668-gcode-sim.md](668-gcode-sim.md).

**Why.** The fixed mesh was coarser than the tolerance that the part was judged at. On `data/machinability/parts/thin_tube.step` (outside radius 8 mm, 21 facets, 0.09 mm inside the round at their middles), both errors happened:
- a correct program failed at 0.05 mm;
- a 0.17 mm gouge in the outside round, at the middle of a facet, passed at 0.1 mm.

`crates/gcode-sim/tests/step_model.rs` has both cases, with the old mesh beside the new one.

A smaller chord error alone was not enough (found in review). On a narrow cone that another face cuts across, for example a sprue that meets a runner, the Delaunay triangles ran across the cone: up to 0.84 mm off at a limit of 0.005 mm. Two things cure it, for a mesh finer than the default one only:
- u and v are scaled so that a cell of the grid is square, so near points are neighbours in the grid (`chart.rs`, `layout`);
- each step uses at most 0.6 of the limit, because a triangle can be longer than a step (`step.rs`, `FINE_MARGIN`).

The tests in `crates/machinability-web/tests` measure the result, not the steps:
- `fine_round.rs`: each cone, sphere and torus of `data/mold/{make,test-parts,solidcraft}` against the exact surface in its STEP file, at 0.005 mm;
- `fine_mesh.rs`: the cylinders of the machinability and mold test parts at 0.005 mm, and that each mesh closes;
- `fine_freeform.rs`: samples of three freeform parts at 0.02 mm, against a ten times finer mesh.

How far an edge of the file may lie off its face stays at 0.1 mm, so a finer mesh does not refuse a file that the default mesh reads.

**Can still pass a bad program.**
- The number of mesh steps each way is limited on a freeform, cone, sphere or torus face. A very large one can be further off than a tenth of the tolerance, and the report does not say so.
- An STL model is compared as it is. Its chord error is not known, so the tool page asks for a fine export.

**Dropped.**
- A finer mesh, or the square cells, for every caller: the pages and plugins have pinned results and a triangle limit. Their cones keep the fault above; a fix there needs its own check of those results.
- A separate option for the mesh: a user who forgets it gets the wrong verdict. The tolerance already says what is needed.
- Exact distances to cylinders and planes instead of a mesh: two kinds of model in the deviation code for an error that is already a tenth of the tolerance.

**Tests.** gcode-sim has itself as a dev-dependency with the `step` feature. CI did not build that feature before; now `cargo test` covers it, and the default build still leaves the STEP reader out. No new external crate.

**Cost to change.** One number, `model::step_deflection`. A finer mesh costs time and memory in proportion to its triangles.
