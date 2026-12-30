## #151 - The size of the SolidCraft design

**Changed since** by [233-release-0.3.0.md](233-release-0.3.0.md): the plugin's minimum, and the SolidCraft that CI pins, is 0.77.0; the step with 0.68 and 0.70 is gone. The format stays 95.

**Decided.**

- **The design takes at most 128 MiB of SolidCraft's memory while it is updated**, half of the 256 MiB that SolidCraft allows. `convert/src/budget.rs` counts it as SolidCraft does. The part's mesh gets at most 96 MiB (about 700,000 triangles), the toolpath what is left.
- **The stock is cut once, on the finest grid allowed, with every move. All checks are from that run.** Where the mesh is too large, the part to show is made from the result on a coarser grid. The cell of that grid is chosen to divide the sides of the stock as well as it can, so that the part is not shown larger than the stock (a 0.353 mm cell shows 100 mm as 100.25 mm). Before, the whole simulation, with its checks, was run again on a coarser grid.
- **The path** is shown without the points that lie within 0.001 mm of the line between their neighbours. If it still does not fit, one point in N is shown (each run of cuts or rapids keeps its ends and at least 10 points), and then one run in N. The report says each of these but the first, which changes nothing that can be seen; the counts are in `details.design`.
- **Format `solidcraft/95`**, the newest that SolidCraft 0.67.0 reads. The plugin's minimum stays 0.67.0.
- **CI runs the package's cases with SolidCraft 0.67.0 (pinned) and with its newest release**, which the workflow finds, with the SHA-256 that GitHub lists. The same for the web page's design.

**Why.** A SolidCraft that is newer than a design's format holds the whole design as JSON values to update it, and refuses one that takes more than 256 MiB. For the long surface of `plugin/ci/surface.sh` (240,003 moves) we wrote 59.7 MB of text, which needs 458 MiB. The part was 384 MiB of it, so a smaller path alone could not have helped.

| | Before | Now |
|---|---|---|
| `surface.sh`: text | 59.7 MB | 24.6 MB |
| `surface.sh`: memory to update it | 458 MiB | 114 MiB |
| of it the part | 384 MiB (cell 0.221 mm) | 96 MiB (cell 0.334 mm) |
| its path | 240,004 points | 57,456 points, none more than 0.001 mm off |
| its checks | on a 0.221 mm grid | on the 0.1 mm grid asked for |
| `pecks.sh` (250,000 moves, 125,000 runs): memory | | 116 MiB, one run in 4 shown |

Since #221 `pecks.sh` has 1,000,000 moves in 500,000 runs: 109 MiB, one run in 10 shown.

The count is that of SolidCraft's `crates/doc/src/json_budget.rs` (MIT OR Apache-2.0), read at v0.68.0 and v0.71.0, where it is the same: 32 bytes for each place of a list, whose room doubles, and 640 and 96 bytes for the keys of an object. A test applies it to the whole design.

**What stays open.** SolidCraft 0.67.1 and later still update our design when they open it, because each writes a newer format (0.70.0 writes 99, 0.71.0 writes 100). To have nothing updated there, the plugin's minimum would have to be that version, and 0.67 to 0.69 could not use it. That is the owner's choice.

**What it can pass.** The shown part of a large program is coarser than the checked one: a thin wall can be missing from the picture. The report names both grids. The newest SolidCraft in CI is not pinned: its digest comes from the same place as the file, so it shows a changed download, not who made it. It runs with a token that can only read this repository, and the token is not given to it.

**Dropped.**

- To refuse a large design: every program that nc2sc reads can be shown.
- Format 99 or 100: SolidCraft 0.67 would open it only as a design of a newer version, with a warning.
- To split the part into several meshes: it would be several bodies, and no longer one solid.

**Cost to change.** The shares are three numbers in `budget.rs`. A new minimum version is `FORMAT` in `design.rs`, `MIN_HOST_VERSION` in the manifest and the pinned release in the scripts; a test compares the last two.
