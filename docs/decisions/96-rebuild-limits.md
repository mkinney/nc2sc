## #96 - Limits of the checks: the work of `--rebuild`, the strip it does not compare, a cut that nearly closes, arcs in a fine grid

One pull request for #94, #95, #96 and #121. #95 is a plain error fix and decides nothing.

**Decided.**

1. *The search for the floors has a limit* (#96). `--rebuild` stops with an error (exit status 2) after 20,000,000,000 steps (`MAX_STEPS` in `src/rebuild/mod.rs`). A step is about one cell looked at; tool paths count too, each with the time that it costs. A run stopped by the limit gives no model, so it cannot pass.
2. *A level costs what it cuts.* Only the regions that hold a floor of the level are searched, not the whole grid.
3. *A cut in the strip that is not compared is a warning, not a difference* (#94). When the cell does not divide the stock, the check has no column in the last, partial cell. The run now looks at the side of the stock itself (0.02 of a cell inside it). A cut there that the model does not have is named with its side, lines, depth and length, in the brief output, in the note of the script and in the new field `rebuild.check.not_compared` of the JSON report (a list of texts, empty when there is nothing to say). `matches`, the verdict and the exit status stay as they were. This replaces the sentence on the strip under "Can be wrong without notice" in [75-rebuild-port.md](75-rebuild-port.md).
4. *`not-closed` looks at the whole path* (#121). In `sheet-sim`, a cut that parts nothing is also an error when any two places of its path come back to within 5 kerfs of each other, more than a kerf apart, and all of these are true: the distance is less than a quarter of the way between them; it is less than twice the area inside divided by its perimeter; the path does not go on beside itself (a spiral); and there is still metal between them after the last cut. The rule for the ends of a cut is unchanged.
5. *Chords follow the grid* (#121). An arc's chords in `sheet-sim` are within a hundredth of the step of it, and 0.002 mm at most.

**Why.**

- Time of the whole run on one computer, with a 1 mm tool in a stock of 100 x 100 mm at `--res 0.1`:

  | Program | Before | Now |
  |---|---|---|
  | 1,500 levels, a slot of its own at each | 30 s | about 1 s |
  | 1,440 levels, all one region | 49 s | about 21 s |

  The second kind still grows with levels x cells, so the limit is needed too. It is 500 levels that each take all of the largest grid, about 4 minutes at the 12 ns a step measured here.
- A tool that runs along the finished side of a stock touches that side. An error for the strip would refuse such correct programs because of the last digit of an inch size. A warning is never silent, and it says how to get a full check: a `--res` that divides the stock.
- In rule 4, the two sides of a slot shaped like a U or a zigzag are as far from each other as what lies between them is wide, so the area test keeps them warnings. An outline with a missed end holds a piece much wider than the gap.

**Dropped.**

- A limit on levels x cells alone: it would refuse programs with many small floors, which are quick now.
- A second grid from the far side of the stock, to compare the strip: it still leaves half a cell, as each grid does.
- A bridge wider than 5 kerfs as an error: that is a side left open, and a slot on purpose looks the same.

**Can be wrong without notice.** A cut that goes less than 0.02 of a cell into the side of the stock is not named. A spiral whose turns are within 5 kerfs, and a missed end that runs beside the start for a quarter of the outline, both give the warning `open-cut`, not the error.

**Cost to change.** One number for each limit: `MAX_STEPS`, `IN` in `src/rebuild/sides.rs`, `WIDEST` in `sheet/src/gap.rs`, `chord` in `sheet/src/geom.rs`. A reader of the JSON report may now depend on `not_compared`.
