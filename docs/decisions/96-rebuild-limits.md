## #96 - Limits of the checks: the work of `--rebuild`, the strip it does not compare, a cut that nearly closes, arcs in a fine grid

One pull request for #94, #95, #96 and #121. #95 is a plain error fix and decides nothing.

**Decided.**

1. *The search for the floors has a limit* (#96). `--rebuild` stops with an error (exit status 2) after 20,000,000,000 steps (`MAX_STEPS` in `src/rebuild/mod.rs`). A step is about one cell looked at; tool paths count too, each with the time that it costs. A run stopped by the limit gives no model, so it cannot pass. The index that finds the tool paths near a place has its own limit, 500,000,000 entries for one level (`MAX_ENTRIES` in `src/rebuild/buckets.rs`, 2 GB): its size is counted before any of it is made, and more is an error that says to run without `--rebuild` or to split the program. A coarser `--res` does not make it smaller.
2. *A level costs what it cuts.* Only the regions that hold a floor of the level are searched, not the whole grid.
3. *A cut in the strip that is not compared is a warning, not a difference* (#94). When the cell does not divide the stock, the check has no column in the last, partial cell. The run now looks at the side of the stock itself (0.02 of a cell inside it), from corner to corner, at eight places for each cell. A cut there that the model does not have is named with its side, lines, depth and length, in the brief output, in the note of the script and in the new field `rebuild.check.not_compared` of the JSON report (a list of texts, empty when there is nothing to say). `matches`, the verdict and the exit status stay as they were. This replaces the sentence on the strip under "Can be wrong without notice" in [75-rebuild-port.md](75-rebuild-port.md).
4. *`not-closed` looks at the whole path* (#121). In `sheet-sim`, a cut that parts nothing is also an error when any two places of its path come back to within 5 kerfs of each other, more than a kerf apart, and all of these are true:
   - the distance is less than a quarter of the way between them, and less than twice the area inside divided by its perimeter;
   - at one of the two places the path runs towards the other one (to 60 degrees), and behind them its two sides go apart (to twice the distance within three times the distance);
   - near them the path does not run beside itself the same way (a turn of a spiral);
   - after the last cut, the metal between them is still one piece with most of the metal along the inside of the path, and with the metal just outside of it. When a later cut lets the piece go, it is not. A piece that is loose must also be most of the metal along the outside of the path: the leads of a hole lie in its slug, so a loose slug is on both sides of them;
   - the path itself does not cross between them.

   In a cut that does part a piece, the same is a warning, when the area inside is more than twice what the cut let go along the path between the two places (the area inside has those pieces in it, so more stays than came off). The other parts of a chain of parts do not count. It is an error when only dust came off (less than one kerf squared, for example between a lead-out and the edge). The rule for the ends of a cut is unchanged. With `--tabs` ([25-laser-waterjet.md](25-laser-waterjet.md)) the gaps that it allows are closed first, on the copy of the sheet, and are no bridge; a wider gap is still one, also behind a lead-out.
5. *Chords follow the grid* (#121). An arc's chords in `sheet-sim` are within a hundredth of the step of it, and 0.002 mm at most. `docs/sheet.md` and the `limits` of the report promised a twentieth of a step for arcs. That was not true between the points of an outline, so they now promise an eighth of a step for an arc whose edge has a radius of at least 12 steps, and say that a tighter arc is less exact. Straight edges keep the twentieth.

**Why.**

- Time of the whole run on one computer, with a 1 mm tool in a stock of 100 x 100 mm at `--res 0.1`:

  | Program | Before | Now |
  |---|---|---|
  | 1,500 levels, a slot of its own at each | 30 s | about 1 s |
  | 1,440 levels, all one region | 49 s | about 21 s |

  The second kind still grows with levels x cells, so the limit is needed too. It is 500 levels that each take all of the largest grid, about 4 minutes at the 12 ns a step measured here.
- The limit of the steps does not bound the memory: one level of 20,000,000,000 entries is 80 GB. 500,000,000 entries are 125 for each move of a program with the most moves that are read (#38). A 10 mm tool with short moves needs about 50 for each.
- An eighth is the sum of what can go wrong for an arc, in steps: 0.08 from the outline with fewer points (0.04, and once more where its start is dropped), 0.01 from the chords, and for an edge of 12 steps 0.011 from placing it between two grid points and 0.021 from the straight way to the next point. The worst measured from 8 steps up was 0.078.
- A tool that runs along the finished side of a stock touches that side. An error for the strip would refuse such correct programs because of the last digit of an inch size. A warning is never silent, and it says how to get a finer check: a finer `--res` that divides the stock. No `--res` makes the check complete: it is as coarse as its cell, and a cut that is in no column is not seen.
- In rule 4, the shape alone does not say whether a piece was meant to come out: the neck of a T slot looks like a missed end. What the metal is after the last cut does say whether something is still held, so both are asked.
- A cut that parts something can leave a larger piece behind. That is a warning and not an error, because one cut can also go round several parts on purpose and leave what is between them.

**Dropped.**

- A limit on levels x cells alone: it would refuse programs with many small floors, which are quick now.
- A second grid from the far side of the stock, to compare the strip: it still leaves half a cell, as each grid does.
- To place arcs to a twentieth by keeping more points: every outline would change, for an error far under what a plasma cut can hold.
- A bridge wider than 5 kerfs as an error: that is a side left open, and a slot on purpose looks the same.

**Can be wrong without notice.** A cut that goes less than 0.02 of a cell into the side of the stock is not named, and one that is narrower than the finer grid of the strip can be missed (see [155-open-sides.md](155-open-sides.md)). The other way round, an edge that meets the side at a shallow angle can be named with a very short cut (a fraction of a millimetre) that is only its rounding to the cell. These give the warning `open-cut`, not the error: a last side that passes beside the start (a wrong coordinate across the path, which looks like a turn of a spiral), a lead-in that comes over the missed end at less than about 14 degrees, a missed tip of a wedge sharper than about 19 degrees, a gap of nearly half the width of the piece (more than about 4.5 mm on a square of 10 mm), and a missed hole in a loose part when less than half of the metal round the hole is that part. In a cut that parts something else, a chain of parts for example, most of these are now the warning `open-cut` too; [155-open-sides.md](155-open-sides.md) says which still say nothing. The other way round, a tab on purpose with a narrow neck and a wide head, whose cut stays in the sheet and lets nothing go, is an error: it cannot be told from a missed end.

**Known limits, kept for [#155](https://github.com/mkinney/nc2sc/issues/155)** (both are solved there: [155-open-sides.md](155-open-sides.md)). An outline with a whole side missing says nothing when an end of the cut is within a kerf of its own path, as before this change. A correct part cut in two cuts can be refused when a lead lies in the neck of a notch and the tongue in it stays on the skeleton; the rule for the ends refuses such programs too, but this change adds a few.

**Cost to change.** One number for each limit: `MAX_STEPS`, `MAX_ENTRIES`, `IN`, `PER_CELL`, `PER_TOOL` and `MOST_PER_CELL` in `src/rebuild/sides.rs`, `WIDEST` in `sheet/src/gap.rs`, `chord` in `sheet/src/geom.rs`. A reader of the JSON report may now depend on `not_compared`.
