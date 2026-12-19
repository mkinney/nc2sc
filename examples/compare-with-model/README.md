# Does the program cut the model?

A program that CamCraft posted, cut in simulation and compared with the model of the part.

![Deviation map: green plate, blue corners](out/first-part.deviation.png)

Green is within 0.1 mm of the model. Blue is material left. Red would be an over-cut; there is none.

The four blue corners are real. The 6 mm end mill clears the shelf with its centre no closer to the corner than X47 Y27. The corner of the plate is at X50 Y30, 4.24 mm away, and the tool has a radius of 3 mm. So a thin sliver, 5 mm tall, stays on each corner. Everything else matches: both levels, the island and the four holes.

It is easy to miss in a program of 337 lines, and easy to see here.

## Run it

```sh
cargo run --release --example job-card -- examples/compare-with-model/first-part.nc \
    --control fanuc --tools examples/compare-with-model/tools.txt \
    --stock -50,-30,0,50,30,20 --model examples/compare-with-model/first-part.stl --tol 0.1 \
    --facts data/ncfacts --out first-part-out
```

It prints the result, and [the page](out/first-part.md) has the sizes:

```
model: FAIL at 0.1 mm: worst over-cut 0.000 mm (line 0), worst material left 5.000 mm (line 13), worst stock never cut 0.000 mm, 0 errors in the program
```

Line 13 is the facing pass, the last line that touched the corners. To see the map in 3D, run `gcode-sim` with `--model`: it writes the map as 3MF and PLY ([usage](../../docs/usage.md)).

`first-part.nc` is the case `2d/first-part` of CamCraft's example catalogue, unchanged. `first-part.stl` is ours: [make_model.py](make_model.py) writes it from the sizes in the README of that case.
