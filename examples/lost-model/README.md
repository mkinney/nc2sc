# The model is gone, the program is not

You have `bracket.nc` from an old job. The drawing and the CAD file are lost. This demo gets the part back as a shape, with the sizes that you need to draw it again or to quote it.

![The bracket, from its program only](out/bracket.png)

Brown is the stock surface that the program never touched. Blue is cut.

## Step by step

You need Rust ([rustup.rs](https://rustup.rs)) and a copy of this repository. Run the commands in its top folder.

**1. Write down the tools.** The program says `T3 M6`, but not what T3 is. Look at the setup sheet, the tool crib or the comments, and write one line for each tool. This is [tools.txt](tools.txt):

```
units mm
T1 drill 6 angle=118
T2 flat 6
T3 flat 10
```

A program posted by CamCraft names its tools in comments, and they are read from there. Then you need a line only for drills.

**2. Run it without a stock size.**

```sh
cargo run --release --example job-card -- examples/lost-model/bracket.nc \
    --control fanuc --tools examples/lost-model/tools.txt --out bracket-out
```

Use the control that the program was made for: `fanuc`, `haas`, `tormach`, `linuxcnc`, `centroid`, `mach3`, `mach4`, `mazak`, `okuma` or `sinumerik`. Open `bracket-out/bracket.md`. The stock on that page is a guess from the tool paths: 131 x 84 x 12.5 mm. It is too large here, because the tool starts outside the part and cuts 0.5 mm below it.

**3. Run it again with the real stock.** The comment on line 3 of the program gives it: 120 x 84 x 12, X0 Y0 in the centre, Z0 on top. Without such a comment, take the next standard size under the guess.

```sh
cargo run --release --example job-card -- examples/lost-model/bracket.nc \
    --control fanuc --tools examples/lost-model/tools.txt --stock 120,84,12 --out bracket-out
```

**4. Read the sizes.** [The page](out/bracket.md) has them all:

| | Measured from the program | What we programmed |
|---|---|---|
| Outline | 100.00 x 64.00 mm | 100 x 64 |
| Pocket | 40.00 x 24.00 mm, 6.00 deep, centre X-20 Y0 | the same |
| Bore | 20.00 mm, through, at X25 Y0 | the same |
| Four holes | 6.00 mm, through, at X±42 Y±24 | the same |

Sizes measured on the part are good to about one grid cell, 0.1 mm (`--res` changes it). The places of drilled holes come straight from the program, so they are exact.

**5. Open the shape in SolidCraft.** Import [`bracket.part.stl`](out/bracket.part.stl) (millimetres). It is a mesh, not a model with features: use it as a template, and draw the part over it with the sizes from the page.

**6. Or quote it.** The page gives 121.0 cm3 of stock, 52.7 cm3 cut to chips and the tool list. For an estimated time, run `gcode-sim` with `--time` ([how](../../docs/usage.md#cycle-time)).

## What the program cannot tell you

- Tolerances, threads, finish and material. A 6 mm hole may be a tap drill: look for a tap in the tool list.
- What other setups cut: the back, the sides, and everything before this program.
- The size that was measured on the machine, if wear offsets or cutter compensation changed it. A program with G41 or G42 is cut with the radius from the tool table, not with the value in the control.

The program is ours, written by hand for this demo ([where the files come from](../README.md#where-the-files-come-from)). Do not cut metal with it.
