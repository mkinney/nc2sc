# Before you run an old program again

`cover.nc` ran well on a Tormach with PathPilot, on 0.5 inch plate. Now the order is back, but the rack has only 0.625 inch plate, and the free machine is a Haas. Is the program still good?

No, for two reasons, and both are found before a tool moves:

![Three grooves that the rapids cut](out/cover.png)

The three grooves are not part of the cover. The tool goes from hole to hole at rapid, 0.05 inch above the *old* stock. In the thicker plate that is 0.075 inch deep in the metal.

## The answers

From [the page](out/cover.md):

| Question | Answer |
|---|---|
| Inch or mm? | Inch: line 3 has G20 |
| What stock does it need? | 3 x 2 x 0.5 inch with Z0 under the part. On that stock the same program has no finding ([page](../job-library/out/cover.md)) |
| Does a rapid hit this stock? | Yes: lines 13, 36, 37, 38 and 39 |
| What is different on the Haas? | Lines 10, 28, 33 and 41 say `Z2` with no decimal point |

The last one is the dangerous one. PathPilot reads `Z2` as 2 inches. A Haas may read it as 2 of its smallest unit, 0.0002 inch (Haas Mill Programming Workbook, 2015, p. 34), so a move that should stop 2 inches up goes down to the parallels. Write `Z2.`

Two things that the page cannot see:

- **G20 does not switch a Haas to inch.** It only checks that Setting 9 is INCH (the same workbook, p. 50). Look at Setting 9 first.
- **Z0 is on the parallels in this program.** If you set Z0 on top of the stock, as many shops do, each depth is wrong.

## Run it

```sh
cargo run --release --example job-card -- examples/before-you-rerun/cover.nc \
    --control tormach --also haas --tools examples/before-you-rerun/tools.txt \
    --stock -38.1,-25.4,0,38.1,25.4,15.875 --facts data/ncfacts --out cover-out
```

- `--control` is the control that the program was made for; `--also` is the one that you want to use. Give `--also` more than once for more controls.
- `--stock` is the plate that you will really put in the vise, in mm.
- `--facts data/ncfacts` also reports a G or M code that the control's manuals do not name.

A clean page is not a safety certificate. The travel limits are not checked, and the holder and the vise are checked only when you describe them ([usage](../../docs/usage.md)); this page does not. Use the control's own graphics and an air cut too.
