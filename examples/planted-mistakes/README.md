# Three planted mistakes

[planted.nc](planted.nc) is a short program with three mistakes that we put in on purpose. Each is flagged with its line.

![The gouge between the two slots](out-inch/planted.png)

The wide groove that joins the two slots is mistake 2.

| Mistake | Line | What the page says |
|---|---|---|
| 1. No G20 | 8, the first move | no G20/G21 before the first move and no --units: mm assumed |
| 2. A rapid through the stock | 15, `G0 Y-0.5` with the tool still down | rapid move cuts stock: T2 removes 382 mm3, up to 2.540 mm deep |
| 3. The length of the wrong tool | 23, `G43 H2` with T1 in the spindle | T1 is in the spindle, but G43 takes the length of tool H2 |

Without G20 the program is read in mm, and the cuts are 25 times too small ([page](out/planted.md)). With the unit from the drawing, `--units inch`, the sizes are right and the two other mistakes stay ([page](out-inch/planted.md)).

Mistake 3 is a question, not an error: some shops use other H numbers on purpose. The picture shows the hole at its programmed depth, because the simulation does not know the lengths of your tools.

## Run it

```sh
cargo run --release --example job-card -- examples/planted-mistakes/planted.nc --control haas \
    --tools examples/planted-mistakes/tools.txt --stock 76.2,50.8,12.7 --out planted-out
```

Add `--units inch` for the second page. **Never run this program on a machine.**
