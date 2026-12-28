# sheet-sim: 2D cutting programs

`sheet-sim` reads a 2D cutting program (plasma, laser or waterjet), takes the kerf out of the sheet, and gives the parts, the scrap and the skeleton that are left. It writes a SolidCraft command script (one sketch and one extrude for each part and for the skeleton), a picture and a JSON report, and it checks the cuts.

```sh
cargo run --release -p nc2sc-sheet -- part.nc --control tormach-plasma --thickness 3 \
    --out sheet/ --format brief
cargo run --release -p nc2sc-sheet -- laser.nc --control grbl-laser --thickness 3 --kerf 0.2 \
    --offset-path --cut-power 500 --out sheet/ --format brief
cargo run --release -p nc2sc-sheet -- jet.nc --control waterjet-iso --water M10,M11 --abrasive M12,M13 \
    --thickness 10 --kerf 1 --offset-path --out sheet/ --format brief
solidcraft-cli run sheet/part.sheet.solidcraft.json --save part.sc --out part.step
```

Wire EDM programs have controls, options and checks of their own: [wire.md](wire.md).

## Options

| Option | Meaning |
|---|---|
| `--control` | `tormach-plasma`, `grbl-laser` or `waterjet-iso`. The cutting codes of each, with the manual and page, are one table in `sheet/src/codes.rs` and `sheet/src/codes/` |
| `--thickness <mm>` | The thickness of the sheet. Its top is at Z0 |
| `--kerf <mm>` | The kerf width. Without it, the width comes from the tool comment that CamCraft's posts write, `(T1 ... - KERF 1.5)`, in the program's unit |
| `--sheet xmin,ymin,xmax,ymax` | The sheet (mm, in the program's coordinates). Without it, a margin round the cuts (a note says so) |
| `--offset-path` | The CAM already moved the path by half a kerf: a program with no G41 or G42 is right as it is |
| `--tabs <mm>` | The widest tab (micro-joint) that the cuts leave on purpose. A cut that stops within it is no error, also with a lead-out after it; the piece stays in the sheet. Its pierce, leads and kerf side, and the holes in it, are checked as if the gap were closed. A wider gap is the error `not-closed` up to five kerfs, as without the option, and the warning `open-cut` past them. A narrow part in several cuts, with such tabs between their ends, is an `open-cut` and no error. A piece in a notch that a tab holds in the cut that also goes round the part has the note `tab` too; with a wider gap it is the warning `open-cut` there |
| `--may-stay <x>,<y>` | A place (mm, in the program's coordinates) in scrap that may stay on the sheet, in a notch of a part that comes out. The error `not-closed` for that notch is then the warning `open-cut`. Where it is that warning already, the text then says that the metal may stay. The place must be in the metal that stays, not in a kerf. It counts for that notch only: give the option once for each. The error names a place that fits. A place that lets nothing stay is the warning `may-stay`. Not for wire EDM |
| `--cut-power <S>` | `grbl-laser`: a run of the beam with a lower S marks the sheet and does not cut through. Without it, each run cuts through |
| `--water <on>,<off>` | `waterjet-iso`, required: the M codes of the water valve, such as `M10,M11`. No standard gives them, so there is no default |
| `--abrasive <on>,<off>` | `waterjet-iso`: the M codes of the abrasive. Leave it out for a job with water only |
| `--res <mm>` | The step of the grid, at most a third of the kerf. Without it, a tenth of the kerf, or up to a quarter for a large sheet |
| `--out <dir>`, `--format json\|brief` | Where the files go, and what is printed |

The files of an earlier run for the same program are removed before the program is read. An output never replaces the program: such a run is refused.

The exit status is 0 for no error, 1 for an error in the program, and 2 for a wrong option or a file that cannot be read.

## What it writes

- `<name>.sheet.solidcraft.json`: the parts and the skeleton as bodies. The kerf is the gap between them. Scrap is left out.
- `<name>.svg`: the pieces, the kerf and the pierces.
- `<name>.sheet.json`: the cuts (pierce, length, kerf, the pierce and height values that the program sets), the pieces (area, size, openings, the cut that lets each go) and the issues.

## Laser: `grbl-laser`

Grbl v1.1 in laser mode (`$32=1`; the program does not show this setting, so it is taken as on). The beam burns when M3 or M4 is in force, S is above zero and the motion mode is G1, G2 or G3. G0 puts it out. M3 burns also where the head stands, so it can pierce in a dwell; M4 burns only while the head moves. A feed in Z only burns in one place with both, so it counts as a pierce. So a contour with M4 needs no lead-in, and with M3 and no dwell the start on an edge is a warning. A block that Grbl refuses is an error, and nothing of it runs.

- Power: the largest and the smallest S of each cut are in the report (corner and small-feature ramps), as is the pierce time.
- Engraving: give `--cut-power`. The lines under it are marks: they take nothing from the sheet, are thin blue lines in the picture, and have `"mark": true` in the report. Engrave a part before its outline.

## Waterjet: `waterjet-iso`

The codes of the public standard (NIST RS274NGC v3) with the M codes of the water and the abrasive that you give. The pierce is the dwell between the abrasive and the first move; a cut with no `pierce_dwell_p` pierces while it moves. The dwells are listed as written: the standard has seconds, some controls take milliseconds.

## Parts and scrap

A piece is a **part** or **scrap** by how it lies in the others: the piece in an outline is a part, the piece in a hole of it is scrap, a piece in a hole of that scrap is a part again. The program does not say which is which.

## Checks

| Rule | Level | What it finds |
|---|---|---|
| `not-closed` | error | The path comes back near itself (5 kerfs), but not to within a kerf: the piece stays on the sheet. Leads do not hide it. The sides of a slot in the shape of a U, a zigzag or a spiral do not count, and neither does a place where a later cut lets the piece go, unless an end of the cut is that near. Metal that stays in a notch of a part that came out is this error too: it can be a piece that you want. In a cut that also goes round that part it is the warning `open-cut`. The text says what is left behind and where, and gives the `--may-stay` that allows it when it is scrap. The text also says how to allow a tab on purpose (`--tabs`) |
| `not-closed` | warning | The same in a cut that does part a piece, when what it leaves on the sheet is larger than what came off along that part of its path (a small loop at a corner, or a missed part in a chain of parts). When the gap is wide for the piece (nearly half its width or more), or the path is like a turn of a spiral there, it is the warning `open-cut` |
| `open-cut` | warning | A path that parts nothing: a slot, a forgotten side (also when a lead ends beside a side of the outline), or the edge of a notch whose scrap may stay on the sheet, as `--may-stay` says. The text says where such scrap is and how wide the metal is that holds it. Also metal that stays in a notch when one cut goes round the part and across the mouth of the notch, and stops short: the text says where. **It can be a piece that you want and that does not come out**, and the program passes, so look at that place. The same path is right for an open notch with a lead or an overcut that comes to within 5 kerfs of its other side. A start at another place, or a lead that goes straight down to the corner, has no such warning. A notch that is just open is not named, also with loops at its corners. **A right part with no notch can have this warning too**: when it has a small loop at an outer corner, and a link to or from another part of the same cut, or the plate's own lead-in or lead-out, passes up to 5 kerfs beside that loop. No other part is needed for it. The place in the text is then the strip of the sheet between the two. **Four missed pieces have no message.** Two of them have the path of a right part: a piece whose whole side at the mouth is forgotten (that is an open notch), and a piece that is less than about two to three kerfs wider than the gap that holds it (that is a narrow slot with a short lead). The other two hang on metal that is cut off itself: a piece where the lead-out, or the link to the next part, crosses the lead-in over the mouth, at any height, and a piece whose skeleton is cut loose, for example by a part only a kerf beside the plate |
| `may-stay` | warning | A place of `--may-stay` where no cut leaves scrap in a notch: a wrong coordinate, or a program that changed |
| `cut-after-drop` | error | A cut, or a pierce with no move, in a piece that an earlier cut already let go, or a cut that goes on in a part that it let go itself |
| `flat-lead-in` | note | The part is loose just before its contour closes at the end of a flat lead-in; the cut only ends the edge there |
| `start-in-notch` | note | A cut starts and ends at an inner corner of its part: a notch, or a last side that is not cut to its end |
| `cuts-nothing` | warning | A cut or a pierce that meets no material |
| `pierce-on-edge` | error | The pierce is on the edge of a part. Not for a laser that starts in a move: it makes no pierce hole |
| `start-on-edge` | warning | Laser: M3 with no dwell starts on the edge of a part, at full power while the head speeds up |
| `cut-through-part` | warning | A cut goes through a part for more than two kerfs, with the part on both sides (a slot, or a G0 that was forgotten) |
| `pierce-near-edge` | warning | The pierce is less than half a kerf from the edge of a part |
| `lead-in-part`, `lead-out-in-part` | error | The cut starts or ends in a part |
| `kerf-wrong-side` | error | G41 or G42 puts the kerf on the part |
| `no-kerf-offset` | warning | No G41 or G42, and no `--offset-path` |
| `tab` | note | A cut whose contour stops within `--tabs` of its own start, with one side of the gap ahead of the other. The leads do not count, but together they are not longer than the contour |
| `leads-cross` | warning | With `--tabs`: the contour stops before its start, but its leads cross in front of the gap, so the piece comes out with a bump. Without it too: the leads cross beside a contour that closes and part a small piece of their own. **Look at the notches under such a place**: when a lead-out, or a link to the next part, crosses the lead-in of a notch, a piece that was missed in that notch is not named. **Do not count on this warning there.** It can come only when another contour in the same cut closes. A plate that is alone in its cut has no message at all: the piece stays on the sheet and the program passes. The warning is missing too when the lead-in starts at the height of the link |
| `dwell-with-beam-off` | warning | Laser: a dwell that pierces nothing, with M4, in the mode G0, or with S0 where the next cut starts |
| `dwell-with-beam-on` | warning | Laser: a dwell with M3 after the first move of a cut |
| `z-feed-with-beam-on` | warning | Laser: a feed in Z only after the first move of a cut, or from a height that the program does not give |
| `dwell-with-water-on` | warning | Waterjet: a dwell after the first move of a cut, with the jet cutting (not after the abrasive is off) |
| `z-feed-with-water-on` | warning | Waterjet: a feed in Z only after the first move of a cut, with the jet cutting |
| `stop-with-water-on` | warning | Waterjet: M0, M1 or M6 with the water on |
| `stop-with-torch-on` | warning | Plasma: M0, M1 or M6 in a cut (Tormach UM10770 p.143, p.145) |
| `inverse-time` | error | Waterjet and plasma: G93 is in force and a G1, G2 or G3 move has no F (NIST RS274NGC v3 p.37, Tormach UM10770 p.140) |
| `after-end` | error | Program text after M2 or M30, which is never run. Plasma: a warning for a subprogram there that nothing calls, when it has its `endsub` or an M99 |
| `stop-with-beam-on`, `beam-armed-at-end` | warning | Laser: M0 or M1 while M3 burns; the text ends with M3 or M4 in force |
| `feed-with-s0` | note | Laser: feed moves with S0; the beam is off in them |
| `not-on-control`, `block-refused`, `word-format`, `macro`, `axis-not-simulated` | error | Laser: Grbl refuses the block |
| `cut-with-no-abrasive` | error | Waterjet: a cutting move with the abrasive off, when `--abrasive` is given |
| `abrasive-without-water` | warning | Waterjet: the abrasive starts before the water or stops after it |
| `kerf-width` | warning | D of G41.1 or G42.1 is not the kerf width |
| `kerf-offset` | error | An offset that the control refuses, or whose width is not known |
| `feed-with-head-off`, `rapid-with-head-on` | error | A cutting move with the torch off, a rapid with it on (also one in Z only). Laser: one or two straight feed moves with the beam off, to or from a contour that is whole, are a warning |
| `head-in-sheet`, `head-on-at-end`, `head-on-twice` | error | Z below the sheet with the torch on; no torch-off code. Waterjet: Z below zero with the water on is a warning, once, since no code says that Z0 is the top of the sheet |
| `off-sheet` | error | A closed path leaves the sheet, or is all off it. Its leads do not hide it. One lead may be off the sheet; two leads that meet within a kerf off the sheet count as a closed path |
| `arc`, `arc-radius` | error | An arc with no centre or radius, or with both R and I or J; radii that differ by more than the control allows |
| `no-kerf`, `no-units`, `no-cut` | error | The kerf width or the unit is not known; nothing is cut |
| `modal-group` | error | Two codes of one modal group in a block (`G0 G1`, `G20 G21`), or a motion code with G28 or G30. The block is not read |
| `order-not-known` | error | A block that turns the torch on or off and also moves (a full circle, Z alone, G28 and G30 too), or that has two of the codes for probe, torch on and torch off. Waterjet: the abrasive codes too; a water or abrasive code beside a dwell is a warning |
| `not-interpreted`, `bad-word` | error | A code or a word that is not read: also a code with more than one decimal (G1.01), a P, D or H word that no code of its block takes, an I, J, K, L, P or R in a block with no arc (also with G2 or G3 in force), and axis words beside G28.1 or G30.1. It is never skipped silently |

## Limits

- The kerf is a slot of one width with upright walls: no taper, no wider pierce hole, and no rounding of corners by the control.
- A cut that goes on in a part that it let go itself counts from one kerf squared of material; less is taken as the roughness of the grid. The path is followed in steps of half a kerf, and the place where it closes can split a step, so up to about one and a half kerfs squared is not reported.
- Straight edges are placed to within a twentieth of the grid step, sharp corners to within one step. An arc whose edge has a radius of at least 12 steps is placed to within an eighth of a step; a tighter arc is less exact (a finer `--res` helps).
- **Some right contours with a flat lead-in are still refused** with `cut-after-drop`. One passes when all of these are true ([why](decisions/156-flat-lead-in.md), and [the stricter rules](decisions/183-metal-left-in-a-notch.md)): its last side ends exactly at the end of the lead-in; each corner and the start of the lead-in are two kerfs or more from the contour; the lead-in does not end in a flat, straight piece after a corner; the two sides that meet where it closes have no small bend (20 degrees or less from one move to the next, also there and in a curve written as short G1 moves; an arc that goes on smoothly is right); no side of the contour has a step or a slanted end within five kerfs of its line, and that is also a small chamfer; the contour has no other corner within eight kerfs of the place where it closes, and does not bend both ways along the two sides that meet there; and no other part of the same cut stays on the sheet. Else the same path can be a last side that is too low and takes the edge off a loose part. A steeper lead-in passes; with M4 a laser needs none. **With G41 or G42** it is the path of the kerf's middle that must close at the end of the lead-in. When the lead-out leaves square to the side, that path turns off half a kerf before it, and a right contour is refused. A lead-out that curves away from the side, or none, passes.
- Not read yet, each an error: lasers other than Grbl v1.1 (LinuxCNC, grblHAL, Cincinnati, Mazak), waterjets with a language of their own (MatCam, FlowCUT, Hypertherm), gas and frequency codes, low-pressure pierce codes, `G4 X`, and settings lines such as `$32=1` in the program.
- Taper compensation, jet lag and the depth of a mark are not modelled. A contour in several cuts with tabs between them gives an `open-cut` warning for each; with `--tabs`, their leads and the holes inside are checked as for a contour that closes. Without `--tabs`, what falls out of a hole in such a part is taken for a part.
- A Grbl feed move under M5 that is only a slow way to or from a whole contour is a warning when it is one or two straight moves. A longer way is an error.
- Feeds, power, gas, heights and pierce values are listed, not checked.
- Work offsets are one zero; a second one in a program is an error. Subprograms, macros, G10, G52, G68 and G92 are errors.
- The relay codes M64 and M65 (CamCraft's corner dwell) and the marking head's M110 and M111 are not read yet, so a program with them does not pass ([#27](https://github.com/mkinney/nc2sc/issues/27)).
- M3 and M4 are errors on `tormach-plasma`: no manual page that we have says that they fire the torch.

**A pass is not a safety certificate.** Run the program with the torch off before you cut.
