# The cases of the plugin

Each `.json` is one case of `solidcraft-cli plugin test` (the form: SolidCraft's `docs/book/src/dev/plugins.md`, v0.67.0). `../tests/cases.rs` runs the same cases natively. `../package.sh` copies them and their programs into the package.

## Our own eleven programs

Written by hand for these cases; Apache-2.0 (this repository). No CAM program made them. The volume in a case is worked out by hand, below, not taken from a run. The tolerance is 0.1 %, because a wall is placed to within half a grid cell.

| Program | Control | What it cuts | Volume left (mm3) |
|---|---|---|---|
| `face.ngc` | LinuxCNC | 1 mm off the whole top, 40 x 40 x 10 | 40 · 40 · 9 = 14400 |
| `slot-inch.nc` | Haas, inch | a slot 0.5 in wide, 0.1 in deep, 2 in long | 50.8² · 12.7 − 12.7 · 50.8 · 2.54 = 31135.42 |
| `holes.nc` | FANUC | four blind holes, 6 mm, 118° point at Z-5 (G81); the angle is the dialog's | cone height 3 / tan 59° = 1.8026; 16000 − 4 · (π · 9 · 3.1974 + π · 9 · 1.8026 / 3) = 15570.42 |
| `circle.ngc` | LinuxCNC | a ring groove, radius 5 to 15, 2 mm deep (G2) | 16000 − π · (15² − 5²) · 2 = 14743.36 |
| `two-tools.tap` | Tormach | two slots, two tools, two operations | 20000 − 50 · 10 · 2 − 50 · 4 · 3 = 18400 |
| `two-tools.tap`, no stock given | Tormach | the same in the guessed stock, 70 x 19 x 3; the approach moves are then rapids in the stock, two errors | 3990 − (60 · 10 + π · 5²) · 2 − (60 · 4 + π · 2²) · 3 = 1875.22 |
| `ball-slot.nc` | FANUC | half a cylinder, radius 5, 40 long | 8000 − π · 5² / 2 · 40 = 6429.20 |
| `no-unit.nc` | FANUC | no G20 or G21: an error, and mm is assumed | 8000 − 40 · 10 · 1 = 7600 |
| `no-unit.nc`, inch chosen | FANUC | the same in inch, so 25.4 mm deep, in a stock 30 high | 24000 − 40 · 10 · 25.4 = 13840 |
| `rapid-crash.nc` | FANUC | wrong on purpose: line 10 is a G0 through the block, an error with its line | 16000 − 40 · 10 · 3 = 14800 |
| `below-r.nc` | FANUC | wrong on purpose: line 10 is a cycle that starts below R, so the control goes through the block in X first ([#166](https://github.com/mkinney/nc2sc/issues/166)), an error with its line | 16000 − 40 · 10 · 3 = 14800 |
| `unknown-tool.tap` | Mach3 | nothing says what T7 is: with no stock it is refused, with a stock it is an error and the block stays whole | 16000 |
| `router.nc` | Grbl | a slot 6 mm wide, with T and no M6 | 8000 − 40 · 6 · 1 = 7760 |

## The examples

`example-*.json` open the programs of [examples](../../examples/README.md#where-the-files-come-from) and CamCraft's posted test part ([source](../../tests/README.md#fixtures)), with the options of `examples/run-all.sh` and `examples/job-library/jobs.txt`. The numbers of errors are those of the published pages (`examples/*/out/*.md`). The volumes are from a run: they show that a later change moved the part, not that the part is right.

`refused-*.json`: no control, a stock of two numbers, and a file of 16 MiB and one byte (`package.sh` makes it).
