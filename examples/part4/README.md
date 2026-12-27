# Test part 4: a real job, from its program

A sampler part with 26 operations and 8 tools: facing, adaptive and offset pockets, a hex pocket, a slot, a trochoidal slot, a bore, a spot, a drill, a rigid tap, a trace groove, chamfers, engraving and a V-carve. CamCraft posted the program for a Tormach (PathPilot) mill, in inches. It is 16,700 lines long.

![Test part 4, from its program](out/part4-cut.png)

## Run it

```sh
cargo run --release --example job-card -- examples/part4/part4-cut.nc --facts data/ncfacts \
    --control tormach --stock -50.8,-31.75,-19.05,50.8,31.75,0 \
    --drill-angle 118 --spot-angle 90 \
    --title "Test part 4, from its program" --out part4-out
```

The stock is 4.000 x 2.500 x 0.750 in, and G54 is the centre of the raw stock's top, as the job was set up. The program names its tools in comments, so no tool table is needed. The comments of the drill and the spot drill give no point angle, so the command assumes 118 and 90 degrees, as [the web page](https://labs.craftydevs.org/nc2sc/) does.

It prints:

```
part4-cut.nc: 0 errors, 32 warnings, 15 passes that cut nothing, 0 tool length questions
```

[The page](out/part4-cut.md) has the sizes, the flat areas, the tools and every finding.

Without `--drill-angle` and `--spot-angle` the command line assumes no angle. It prints:

```
part4-cut.nc: 3 errors, 31 warnings, 15 passes that cut nothing, 0 tool length questions
```

The drill (T4) and the spot drill (T231) then have no shape, so they cut nothing, and there is no hole under the tap (T51).

## What it says

- **1 warning: the thread is not shown.** The tap's comment (`T51 1/4-20 tap - TAP D0.25`) gives its thread. The tap is checked against the hole that T4 drilled and against the pitch of the program (F30 at S600 is 0.050 in for each turn), and both are right. The thread itself is not drawn, so the hole keeps the drill's size ([Threads](../../docs/usage.md#threads)).
- **1 warning: assumed angles.** `T4 T4 0.201 drill - DRILL D0.201` and `T231 T231 1/4 spot drill - DRILL D0.25` give no point angle; both are plain drills ([the grammar](../../docs/usage.md)), and one warning names both. T231's comment has the word "spot", so it is a spot drill (90 degrees); T4 is a drill (118 degrees). With these angles the three spots and the three drilled holes are cut. If your tools differ, give their angles in a tools list: `units inch`, then `4 drill 0.201 angle=<angle>` and `231 drill 0.25 angle=<angle>`.
- **30 warnings: feed plunges.** T31 enters some levels straight down at the feed rate. Each removes very little metal (0.064 mm³ at line 911). Check that these are the entries you meant.
- **15 passes that cut nothing.** These are feed moves that remove no metal at this grid (0.1 mm). Eight are in the contour finishes (ops 02, 03, 04, 06, 07b, 08b, 10b, 11b). Four are in op 05, the adaptive rough of pocket A, at Z-0.020: the faced top, which op 01b already cut. The last three are in ops 08, 10 and 18. Each one costs cycle time, and a finish pass that cuts nothing at 0.1 mm can still be a spring pass. Look at each before you call it wasted.
- **The milled parts match the job.** The faced top is 0.020 in down. The deck is at 0.370 in, the bosses and pockets are at their depths, and the bored hole is 0.312 in and goes through.

## Against the model

[part4.step](part4.step) is the model of the part (SolidCraft, AP242, mm, the bottom at Z0). To compare, place it 0.750 in down, in a build with `--features step`:

```sh
cargo run --release --features step -- examples/part4/part4-cut.nc --facts data/ncfacts \
    --control tormach --stock -50.8,-31.75,-19.05,50.8,31.75,0 \
    --drill-angle 118 --spot-angle 90 \
    --model examples/part4/part4.step --model-offset 0,0,-19.05 --format brief --out part4-out
```

It prints, with the findings of the page:

```
deviation at tol 0.05 mm, res 0.1 mm: max over-cut 0.0029 mm (line 16285), max under-cut 1.5338 mm (line 16235), uncut stock left 0.0000 mm (0 columns over tol, 0 more given to another setup): out of tolerance
```

- **No gouge.** At the default grid of 0.1 mm (`--res 0.1`), nowhere is the cut more than 0.003 mm into the model. The figure depends on the grid: with `--res 0.05` it is 0.0036 mm, at line 15949.
- **One hole is not as deep as the model.** Line 16235 drills the blind hole at X0.55 Y-0.35 to Z-0.42, measured at the point of the drill. The model has its full diameter down to that depth. The difference is the length of the drill's point: 1.534 mm for a 0.201 in drill at 118 degrees.
- **Other places keep up to 0.35 mm more than the model.** `undercut_by_line` in the JSON report lists the 20 worst lines.
- **The run does not pass.** These places are out of tolerance.

The page above is still made from the program alone.

## Where the files come from

- `part4-cut.nc`: CamCraft output, our own. It was posted by the CamCraft command line, built from [NeoTech/Camcraft](https://github.com/NeoTech/Camcraft) `main` at commit `3e682947d0569a8a66b420e56846e9e2b77e20a3` (not a release), with the built-in "Tormach PathPilot" post, and is unchanged. It has no names, paths or machine connection details.
- `part4.step`: the part's model, written by SolidCraft and unchanged. Its header has no author, organisation or path.
- The owner allowed this part, and only this part, to be published as a demo ([the comment](https://github.com/mkinney/nc2sc/pull/34#issuecomment-7869868928)).

**Do not cut metal with this program as it is.** It is an example. The job it came from was checked and edited by hand before it ran.
