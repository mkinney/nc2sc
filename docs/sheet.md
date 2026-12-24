# sheet-sim: 2D cutting programs

`sheet-sim` reads a 2D cutting program (plasma now; laser and waterjet use the same core), takes the kerf out of the sheet, and gives the parts, the scrap and the skeleton that are left. It writes a SolidCraft command script (one sketch and one extrude for each part and for the skeleton), a picture and a JSON report, and it checks the cuts.

```sh
cargo run --release -p nc2sc-sheet -- part.nc --control tormach-plasma --thickness 3 \
    --out sheet/ --format brief
solidcraft-cli run sheet/part.solidcraft.json --save part.sc --out part.step
```

## Options

| Option | Meaning |
|---|---|
| `--control tormach-plasma` | The control. Its cutting codes, with the manual and page of each, are one table in `sheet/src/codes.rs` |
| `--thickness <mm>` | The thickness of the sheet. Its top is at Z0 |
| `--kerf <mm>` | The kerf width. Without it, the width comes from the tool comment that CamCraft's posts write, `(T1 ... - KERF 1.5)`, in the program's unit |
| `--sheet xmin,ymin,xmax,ymax` | The sheet (mm, in the program's coordinates). Without it, a margin round the cuts (a note says so) |
| `--offset-path` | The CAM already moved the path by half a kerf: a program with no G41 or G42 is right as it is |
| `--res <mm>` | The step of the grid, at most a third of the kerf. Without it, a tenth of the kerf, or up to a quarter for a large sheet |
| `--out <dir>`, `--format json\|brief` | Where the files go, and what is printed |

The exit status is 0 for no error, 1 for an error in the program, and 2 for a wrong option or a file that cannot be read.

## What it writes

- `<name>.solidcraft.json`: the parts and the skeleton as bodies. The kerf is the gap between them. Scrap is left out.
- `<name>.svg`: the pieces, the kerf and the pierces.
- `<name>.sheet.json`: the cuts (pierce, length, kerf, the pierce and height values that the program sets), the pieces (area, size, openings, the cut that lets each go) and the issues.

A piece is a **part** or **scrap** by how it lies in the others: the piece in an outline is a part, the piece in a hole of it is scrap, a piece in a hole of that scrap is a part again. The program does not say which is which.

## Checks

| Rule | Level | What it finds |
|---|---|---|
| `not-closed` | error | The path comes back near itself (5 kerfs), but not to within a kerf: the piece stays on the sheet. Leads do not hide it. The sides of a slot in the shape of a U, a zigzag or a spiral do not count, and neither does a place where a later cut lets the piece go, unless an end of the cut is that near |
| `not-closed` | warning | The same in a cut that does part a piece, when what it leaves on the sheet is larger than what came off along that part of its path (a small loop at a corner, or a missed part in a chain of parts). Not seen in such a cut, and nothing is said: a gap of nearly half the width of the piece |
| `open-cut` | warning | A path that parts nothing (a slot, or a forgotten side) |
| `cut-after-drop` | error | A cut, or a pierce with no move, in a piece that an earlier cut already let go, or a cut that goes on in a part that it let go itself |
| `cuts-nothing` | warning | A cut or a pierce that meets no material |
| `pierce-on-edge` | error | The pierce is on the edge of a part |
| `pierce-near-edge` | warning | The pierce is less than half a kerf from the edge of a part |
| `lead-in-part`, `lead-out-in-part` | error | The cut starts or ends in a part |
| `kerf-wrong-side` | error | G41 or G42 puts the kerf on the part |
| `no-kerf-offset` | warning | No G41 or G42, and no `--offset-path` |
| `kerf-width` | warning | D of G41.1 or G42.1 is not the kerf width |
| `kerf-offset` | error | An offset that the control refuses, or whose width is not known |
| `feed-with-head-off`, `rapid-with-head-on` | error | A cutting move with the torch off, a rapid with it on (also one in Z only) |
| `head-in-sheet`, `head-on-at-end`, `head-on-twice` | error | Z below the sheet with the torch on; no torch-off code |
| `off-sheet` | error | A closed path leaves the sheet, or is all off it. Its leads do not hide it. One lead may be off the sheet; two leads that meet within a kerf off the sheet count as a closed path |
| `arc`, `arc-radius` | error | An arc with no centre or radius, or with both R and I or J; radii that differ by more than the control allows |
| `no-kerf`, `no-units`, `no-cut` | error | The kerf width or the unit is not known; nothing is cut |
| `modal-group` | error | Two codes of one modal group in a block (`G0 G1`, `G20 G21`), or a motion code with G28 or G30. The block is not read |
| `order-not-known` | error | A block that turns the torch on or off and also moves (a full circle, Z alone, G28 and G30 too), or that has two of the codes for probe, torch on and torch off |
| `not-interpreted`, `bad-word` | error | A code or a word that is not read: also a code with more than one decimal (G1.01), a P, D or H word that no code of its block takes, an I, J, K, L, P or R in a block with no arc (also with G2 or G3 in force), and axis words beside G28.1 or G30.1. It is never skipped silently |

## Limits

- The kerf is a slot of one width with upright walls: no taper, no wider pierce hole, and no rounding of corners by the control.
- A cut that goes on in a part that it let go itself counts from one kerf squared of material; less is taken as the roughness of the grid. The path is followed in steps of half a kerf, and the place where it closes can split a step, so up to about one and a half kerfs squared is not reported.
- Straight edges are placed to within a twentieth of the grid step, sharp corners to within one step. An arc whose edge has a radius of at least 12 steps is placed to within an eighth of a step; a tighter arc is less exact (a finer `--res` helps).
- Feeds, power, gas, heights and pierce values are listed, not checked.
- Work offsets are one zero; a second one in a program is an error. Subprograms, macros, G10, G52, G68 and G92 are errors.
- The relay codes M64 and M65 (CamCraft's corner dwell) and the marking head's M110 and M111 are not read yet, so a program with them does not pass ([#27](https://github.com/mkinney/nc2sc/issues/27)).
- M3 and M4 are errors on `tormach-plasma`: no manual page that we have says that they fire the torch.

**A pass is not a safety certificate.** Run the program with the torch off before you cut.
