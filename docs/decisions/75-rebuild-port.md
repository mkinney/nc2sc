## #75 - The rebuild feature and the later converter fixes come from CamCraftLabs

**Changed since** by [233-release-0.3.0.md](233-release-0.3.0.md): the lane uses SolidCraft 0.77.0, as the web page's test does.

**Decided.** `gcode-sim --rebuild` (level 2 of CamCraftLabs#668) is here, with its tests, its SolidCraft check lane and the STEP reader fixes, so CamCraftLabs can remove its copy (CamCraftLabs PR #735).

**What CamCraftLabs did after the split.** `git log 290a96c3..origin/main -- crates/gcode-sim` in CamCraftLabs, read at its `main` `990fa8c6`, gives six commits:

| Commit | What | Here |
|---|---|---|
| `a8ad1934` | A STEP model is meshed to a tenth of the tolerance | Already here, from the second split at `d026dabd` ([668-nc2sc-move.md](668-nc2sc-move.md)) |
| `e20f4fc7` | The rebuild module, `--rebuild`, its tests, the lane | Ported |
| `59ff7f19` | A region with islands is picked by a point | Ported |
| `4dfdd74b` | A sliver beside an arc is no circle; the STEP reader takes a drill point that passes its tip | The first part is ported; the second is in `machinability-web` and comes with the pin |
| `c4a075e2` | Columns outside the stock are not in the rebuild check | Ported |
| `87764e4e` | Merge of `main`: one line of the usage text | Nothing to port: the line was here |

Two commits touch only the lane or the documents: `53b2c0e5` moved the lane into the shared `ci.yml` of CamCraftLabs, and `a8976436` moved its decision file to a new format. Neither changes the converter. Each ported commit keeps its author and date and has a `Ported-from: CamCraftLabs@<sha>` line.

**What is different here.**
- *The pin moves* from `d026dabd` to `083ca6a5b5a576200d806c56e81dfeba84f70188`, the first commit on CamCraftLabs `main` with both later STEP reader fixes: the drill point (`4dfdd74b`) and the stop at the triangle cap while a file is meshed (`98d68d7f`). Without the first, the lane cannot read back a design with a drilled hole. No external crate changes its version. #47 later moved the pin to `c581e596` ([668-nc2sc-move.md](668-nc2sc-move.md)), and #140 to `50b9f7a8` ([140-step-pin.md](140-step-pin.md)).
- *The verdict includes the rebuild.* The port alone printed `verdict: PASS` and gave exit status 1 when the rebuilt model was not the whole cut. The line now says `FAIL (the rebuilt model differs)`. The `pass` field of the JSON report is still for the simulation only; the rebuild has its own `rebuild.matches`.
- *The lane uses SolidCraft 0.67.0*, the release that the web page's test uses, not the 0.58.0 of CamCraftLabs: one version in this repository.

**How the rebuild works** (from CamCraftLabs `docs/decisions/668-rebuild.md`).
- *Regions from the simulation, curves from the paths.* The flat and bull-nose tools run alone on a second dexel stock. Each level where columns end is a set of regions. Each edge point of a region is placed on the exact boundary of the tool's swept area, and the line or circle that makes the boundary there is the curve of the outline. The grid only finds the regions, so the sizes do not depend on `--res`.
- *Every cut starts at the stock top.* That gives the same solid as the simulation's columns, and a feature can be changed or deleted on its own.
- *Holes are separate.* Drills and cones that go straight down take no part in the floors, so a hole in a pocket does not break the pocket's outline.
- *Curves within 0.4 of `--tol` become one.* Programs round to 4 places of an inch, and an arc's lead-in is a few micrometres off its line.
- *The result is checked.* The features are cut into a new stock and compared with the full simulation. What differs is listed with its tool and its lines, and the exit status is 1. A column at a wall may have any height between those of the nine simulated cells there. A cut that no feature makes in any of its nine cells is always a difference, also when it is one cell wide.
- *The check is as fine as the grid.* It takes each arc as a polygon within a tenth of a cell (0.002 mm at most), so a grid finer than 0.002 mm gives no false difference.
- *The search grid of the tool paths has a limit.* It has at most 513 buckets along a side; a stock longer than 1024 mm gets buckets larger than 2 mm.
- *A stock less than one full cell wide is an error.* One column or none would stand for all of it, so a cut beside its centre, or every program, would match. The run stops and asks for a finer `--res`.
- *One rule for the cells.* `Dexel::first_at` says which cells are before a limit. The sweep and the feature cut use it, and the grid counts its columns inside the stock with it once. The check takes that count. A centre within a millionth of a cell of a limit is on it, so the rounding at another stock origin changes nothing.

**Can be wrong without notice.** The check is as coarse as the grid: a rib thinner than about two cells, or a cut of that width beside a deeper one, can be missed, so use a fine `--res` for small details. When the cell does not divide the stock, a strip of at most half a cell at its +X or +Y side is not compared. The check compares the features, not SolidCraft's solid; only the lane compares that, for its three programs.

**Sources.** SolidCraft's public command documentation and parameter schemas (MIT OR Apache-2.0); none of its text or code was copied. The lane's programs are CamCraft's posted test part and `plate.nc`, written by hand.

**Dropped.**
- Copying the final files in one commit: the history and the authorship of each fix would be lost.
- A pin on the newest CamCraftLabs commit: the later commits only move message texts, which this crate does not use.
- Fitting lines and arcs to the grid's cells: the sizes would be off by part of a cell.
- Reading intent from the operation comments of a post: it works for one post only.
- A `.sc` file written directly: SolidCraft's command line writes it from the script, so gcode-sim needs neither the file format nor a new dependency.

**Cost to change.** The rebuild is in `src/rebuild/`; only `script.rs` knows SolidCraft. The version for the lane is in `tools/gcode-rebuild/install-solidcraft.sh`; move it together with `web/tests/solidcraft.sh`.
