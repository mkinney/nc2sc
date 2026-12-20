# Test part 4: a real job, from its program

A sampler part with 26 operations and 8 tools: facing, adaptive and offset pockets, a hex pocket, a slot, a trochoidal slot, a bore, a spot, a drill, a rigid tap, a trace groove, chamfers, engraving and a V-carve. CamCraft posted the program for a Tormach (PathPilot) mill, in inches. It is 16,700 lines long.

![Test part 4, from its program](out/part4-cut.png)

## Run it

```sh
cargo run --release --example job-card -- examples/part4/part4-cut.nc --facts data/ncfacts \
    --control tormach --stock -50.8,-31.75,-19.05,50.8,31.75,0 \
    --title "Test part 4, from its program" --out part4-out
```

The stock is 4.000 x 2.500 x 0.750 in, and G54 is the centre of the raw stock's top, as the job was set up. The program names its milling tools in comments, so no tool table is needed for them.

It prints:

```
part4-cut.nc: 3 errors, 30 warnings, 15 passes that cut nothing, 0 tool length questions
```

[The page](out/part4-cut.md) has the sizes, the flat areas, the tools and every finding.

## What it says

- **3 errors: the drill, the spot drill and the tap are not simulated.** Their comments (`T4 ... DRILL D0.201`, `T231 ... DRILL D0.25`, `T51 ... TAP D0.25`) give no point angle, and gcode-sim does not guess one. So the three tapped and drilled holes are missing from the picture, and the run cannot pass. A [tools.txt](../lost-model/README.md) with `units inch` and one line for each of them, `4 drill 0.201 angle=<the drill's angle>` and `231 drill 0.25 angle=<the spot drill's angle>`, simulates the drill and the spot drill. A tap has no shape in gcode-sim yet.
- **30 warnings: feed plunges.** T31 enters some levels straight down at the feed rate. Each removes very little metal (0.064 mm³ at line 911). Check that these are the entries you meant.
- **15 passes that cut nothing.** These are feed moves that remove no metal at this grid (0.1 mm). Eight are in the contour finishes (ops 02, 03, 04, 06, 07b, 08b, 10b, 11b). Four are in op 05, the adaptive rough of pocket A, at Z-0.020: the faced top, which op 01b already cut. The last three are in ops 08, 10 and 18. Each one costs cycle time, and a finish pass that cuts nothing at 0.1 mm can still be a spring pass. Look at each before you call it wasted.
- **The milled parts match the job.** The faced top is 0.020 in down. The deck is at 0.370 in, the bosses and pockets are at their depths, and the bored hole is 0.312 in and goes through.

## Against the model

[part4.step](part4.step) is the model of the part (SolidCraft, AP242, mm, the bottom at Z0). To compare, place it 0.750 in down (`--model-offset 0,0,-19.05`, a build with `--features step`). Today gcode-sim's STEP reader refuses this model with `face 110 (cone): a boundary point is not on its surface`. That is [#47](https://github.com/mkinney/nc2sc/issues/47). Until it is fixed, the page above is made from the program alone.

## Where the files come from

- `part4-cut.nc`: CamCraft output, our own. It was posted by the CamCraft command line, built from [NeoTech/Camcraft](https://github.com/NeoTech/Camcraft) `main` at commit `3e682947d0569a8a66b420e56846e9e2b77e20a3` (not a release), with the built-in "Tormach PathPilot" post, and is unchanged. It has no names, paths or machine connection details.
- `part4.step`: the part's model, written by SolidCraft and unchanged. Its header has no author, organisation or path.
- The owner allowed this part, and only this part, to be published as a demo ([the comment](https://github.com/mkinney/nc2sc/pull/34#issuecomment-7869868928)).

**Do not cut metal with this program as it is.** It is an example. The job it came from was checked and edited by hand before it ran.
