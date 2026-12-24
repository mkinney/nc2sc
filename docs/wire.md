# Wire EDM programs in two axes

`sheet-sim` also reads wire EDM programs ([#28](https://github.com/mkinney/nc2sc/issues/28)). It takes the kerf of each pass out of the workpiece, shows what falls out, and checks the order of the passes. The files that it writes are the ones of the other cutting programs ([sheet.md](sheet.md)).

**Upright wire only.** Taper and four-axis cutting (G51, G52, G74, G141, G142, U and V) are an error.

```sh
cargo run --release -p nc2sc-sheet -- die.nc --control sodick-ln2w --thickness 20 --units mm \
    --offset H001=0.165,H002=0.145 --sheet -30,-30,30,30 --out wire/ --format brief
```

## Options

| Option | Meaning |
|---|---|
| `--control sodick-mark25`, `--control sodick-ln2w` | Sodick Mark 21 and Mark 25, or LN1W and LN2W. The codes are in `sheet/src/wire/codes.rs`, their pages in `data/ncfacts/sodick-edm.jsonl` |
| `--offset H001=0.165,...` | The value (mm) of each offset register that the program uses, as it is in the control. A value in the program's head is not used, because its scale is a setting |
| `--kerf <mm>`, `--kerf C001=0.33,...` | The kerf width of every pass, or of each cutting condition. Without it, twice the offset |
| `--units mm`, `--units inch` | How the control is set, for a program with no G20 or G21 |
| `--sheet xmin,ymin,xmax,ymax` | The workpiece. Give it: without it, a rapid through the work is only a warning |
| `--offset-path` | The CAM already moved the path: a pass with no G41 or G42 is right as it is |

`--thickness`, `--res`, `--out` and `--format` are as in [sheet.md](sheet.md#options). `--tabs`, `--cut-power`, `--water` and `--abrasive` are for the other processes: with a wire control each is refused.

## Slug or part

The start hole is never in the part. So a loose piece with the start hole in it is a slug (`Scrap` in the report), and the workpiece round it is what you keep. Any other loose piece is a part (a punch). A small piece between a lead-in and a lead-out is waste, also when a new wire skims the opening after it.

At a stop (M00, or M01 when it is on) a loose slug or a piece of waste is taken to be out: later passes and rapids go through air there. A loose part is taken to be still there, since the operator can fix it. A stop counts from its place in the program, also inside a pass: what drops after it is not out.

## Checks

| Rule | Level | What it finds |
|---|---|---|
| `taper` | error | The wire leans. Said once; the pieces shown are wrong |
| `cut-after-drop` | error | A pass along a part that already dropped, such as a skim after the full contour of a punch. A warning when M00 or M01 is between the drop and the pass. Also a pass that cuts into a loose slug, or starts in one, with no stop before it. In one pass: more than a quarter of the part's outline after it came free (a second lap) |
| `slug-drop` | warning | A piece drops, and the wire cuts on with no M00 or M01 to take it out, in the next pass or in the same one. A lead-out is no such cut |
| `overlap` | note or warning | A pass goes on along a part for a short way after it came free. A warning from 10 mm on |
| `optional-stop` | warning | Only an M01 stops for a loose piece, and no `FLAG2D1` says that M01 is on |
| `no-slug` | note | A closed opening with no slug: it is so narrow that the kerf takes all of it |
| `kerf-wrong-side` | error | The start hole is on one side of the path, and G41 or G42 puts the wire on the other. Also a skim along the edge of an earlier pass with the wire on its other side |
| `not-closed` | error | A contour comes back near itself, but nothing comes free, and no later pass cuts the rest. Each contour of a threading is looked at. With G41 or G42 also a contour that stops short of its start, so that only its leads close it: a wedge stays on the piece. A warning when that cut comes after M00 or M01 with the offset off: the cut-off of a part, which leaves a nib |
| `open-cut` | warning | A pass or a contour that lets nothing go, also one that runs out over the edge of the workpiece |
| `tab` | note | A pass leaves a piece on a tab that a later pass cuts |
| `cut-in-two` | warning | Both pieces reach the edge of the workpiece: which one is clamped is not known |
| `rapid-with-wire` | error | G00 through solid material with the wire threaded. A warning without `--sheet`. With no T91, the wire is in the work before the first rapid, unless an M00 comes after the rapid (after an M01: a warning). A wire that was threaded by hand can be cut and threaded again by hand: an M00 before the rapid and one after it |
| `no-wire` | error | A cut after T90 with no T91 |
| `start-hole` | note | The places where the workpiece needs a start hole |
| `start-on-edge` | error | The start hole is on the contour |
| `lead-out-in-part` | error | A lead goes into what you keep, also when it comes back. With G41 or G42 it is measured from the programmed edge, from 0.02 mm on; a warning when only the kerf, and not the middle of the wire, goes past the edge. A warning also for a slit from one opening to the next, and for a slit in a path with no offset. A note when a contour begins and ends in an inside corner: there the kerf goes past the first edge at the end, by up to one kerf in a sharp tip. Begin on a straight edge |
| `skim-order` | error | With G41 or G42: a contour that comes to an earlier one and is neither a skim of it nor the cut of its tab ([below](#skims-and-tabs)). Also a contour that closes and goes round again with no new G41 or G42 |
| `skim-order` | warning | A skim with a larger offset than the pass before it, or, with no offset, a later pass from the same start hole that cuts beside the first contour in solid material |
| `kerf-width` | warning or note | The kerf is wider than the offset allows (with `--offset-path`, an offset under a quarter of the kerf is taken as wear), two conditions have one width, or the width comes from the offset |
| `no-kerf-offset` | warning or note | No G41 or G42, and no `--offset-path`. With it, a note that says what cannot be checked |
| `wire-offset` | error | A register with no value, a negative H number, or an offset switched in a way that no fact covers |
| `no-kerf`, `no-units`, `position` | error | The width, the unit or the place of the wire is not known, also G00 after a T91 at a place that is not known |
| `no-decimal-point` | error | X, Y, I or J with no decimal point: the control can read it in its smallest unit |
| `no-condition` | note | A cut before the first C word: the control uses the condition from before |
| `no-end` | warning | No M02: the program can be cut short |
| `off-sheet`, `cuts-nothing` | error, warning | The contour leaves the workpiece, or the pass takes nothing |
| `other-control` | warning | A code that only the manual of the other Sodick control names. It moves nothing |
| `optional-block` | error or warning | A block with `/`: an error while G11 is on, since the control leaves the block out; else a warning that a setting can switch it off |
| `work-offsets` | error | A second work offset (G54 to G59 and the others), the first one after a move, or G92 after the wire has moved in the work |
| `not-interpreted`, `bad-word`, `modal-group`, `order-not-known` | error | A code or a word that is not read, also one after a `;`. It is never skipped silently |

## Skims and tabs

With G41 or G42, a contour that takes material where an earlier one did, or that lies in it, is read in two cases only:

- **A skim** goes along all of the programmed edge that was cut there before, and along no other. It can go forward or back, begin at another place, or use a new wire. The size comes from its H register.
- **The cut of a tab** has one new move, a line or an arc, from one open end of the earlier contour to the other, straight on with the edge there. It can overlap the edge at both ends.

Everything else is refused, since a wrong coordinate looks the same. So these are refused also when they are what you want:

- a skim with its own stock in the coordinates (put it in the H register), or of a part of the contour only;
- a skim, or the cut of a tab, with other leads under G41 or G42 than the first pass, such as an arc lead at another place (bring the offset on in the line that goes to the contour);
- a tab at a corner, or one that is cut in two or more moves; a contour that is cut in two halves;
- a roughing cut inside of the opening, a larger opening round a smaller one, a keyway in an opening that the program has cut;
- openings or punches whose kerfs overlap.

Differences of less than 0.005 mm are not told: the numbers of a program are rounded.

## Limits

- A negative offset (`--offset H001=-0.04`, for a die clearance) is refused: it is not read yet.
- A tab that is cut from the same start hole, after a lead-out that already closes the path round the piece, can be refused as `kerf-wrong-side`.
- Not read yet, each an error: automatic corner rounding (`R` in a G01 block), mirror and rotation (G05 to G09, G26, G126), scaling (`FLAG3D`), the offset change `FLAG7D`, subprograms (M98), Q routines and variables.
- How the wire comes to the first point with the offset on is a setting of the control (`Approach Pattern`). Within one offset of that point the edge can differ, and further along in a sharp inside corner (a note says how deep).
- An opening that the workpiece has before the first cut (a finished bore that gets a keyway) cannot be given. The program is refused as `kerf-wrong-side` or `open-cut`, also when its offset is right.
- A contour whose first line is shorter than the offset needs is refused as `kerf-offset`, also when the wire would fit. Start it on a longer line.
- A cut-off beside a contour that begins with an arc lead can be refused, or leave a small nib with no warning.
- A piece that reaches the edge of the workpiece is never loose here, so a part that is cut off at the edge is not checked for a drop.
- With no offset (`--offset-path`), a start hole in the wrong piece cannot be seen: a punch with its hole inside looks like an opening. A small notch of a lead, a contour that only its leads close, and a skim with a wrong coordinate are not told there either. Read the list of the pieces. A contour with less than three sides beside others in one threading, and a notch that a lead cuts after a stop, look like leads and contours too.
- Cutting conditions, flushing, the tank and the height of the upper head (Z) are not checked.

**A pass is not a safety certificate.** Make a dry run before you cut.
