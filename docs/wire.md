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

`--thickness`, `--res`, `--out` and `--format` are as in [sheet.md](sheet.md#options).

## Slug or part

The start hole is never in the part. So a loose piece with the start hole in it is a slug (`Scrap` in the report), and the workpiece round it is what you keep. Any other loose piece is a part (a punch). A small piece between a lead-in and a lead-out is waste.

## Checks

| Rule | Level | What it finds |
|---|---|---|
| `taper` | error | The wire leans. Said once; the pieces shown are wrong |
| `cut-after-drop` | error | A pass along a part that already dropped, such as a skim after the full contour of a punch. A warning when M00 or M01 is between them |
| `slug-drop` | warning | A piece drops, and the wire cuts on with no M00 or M01 to take it out |
| `kerf-wrong-side` | error | The start hole is on one side of the path, and G41 or G42 puts the wire on the other |
| `not-closed` | error | The path comes back near itself, but nothing comes free, and no later pass cuts the rest |
| `open-cut` | warning | A pass that lets nothing go |
| `tab` | note | A pass leaves a piece on a tab that a later pass cuts |
| `cut-in-two` | warning | Both pieces reach the edge of the workpiece: which one is clamped is not known |
| `rapid-with-wire` | error | G00 through solid material with the wire threaded. A warning without `--sheet` |
| `no-wire` | error | A cut after T90 with no T91 |
| `start-hole` | note | The places where the workpiece needs a start hole |
| `start-on-edge`, `lead-out-in-part` | error | The start hole is on the contour, or the last move goes into the part |
| `skim-order` | warning | A skim with a larger offset than the pass before it |
| `kerf-width` | warning or note | The kerf is wider than the offset allows, two conditions have one width, or the width comes from the offset |
| `no-kerf-offset` | warning | No G41 or G42, and no `--offset-path` |
| `wire-offset` | error | A register with no value, or an offset switched in a way that no fact covers |
| `no-kerf`, `no-units`, `position` | error | The width, the unit or the place of the wire is not known |
| `off-sheet`, `cuts-nothing` | error, warning | The contour leaves the workpiece, or the pass takes nothing |
| `other-control` | warning | A code that only the manual of the other Sodick control names. It moves nothing |
| `not-interpreted`, `bad-word`, `modal-group`, `order-not-known` | error | A code or a word that is not read. It is never skipped silently |

## Limits

- Not read yet, each an error: automatic corner rounding (`R` in a G01 block), mirror and rotation (G05 to G09, G26, G126), scaling (`FLAG3D`), the offset change `FLAG7D`, subprograms (M98), Q routines and variables.
- How the wire comes to the first point with the offset on is a setting of the control (`Approach Pattern`). Within one offset of that point the edge can differ.
- A piece that reaches the edge of the workpiece is never loose here, so a part that is cut off at the edge is not checked for a drop.
- With no offset (`--offset-path`), a start hole in the wrong piece cannot be seen: a punch with its hole inside looks like an opening. Read the list of the pieces.
- Cutting conditions, flushing, the tank and the height of the upper head (Z) are not checked.

**A pass is not a safety certificate.** Make a dry run before you cut.
