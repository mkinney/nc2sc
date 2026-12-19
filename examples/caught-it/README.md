# Caught: a pass that cuts nothing

CamCraft had a bug ([NeoTech/Camcraft#7205](https://github.com/NeoTech/Camcraft/issues/7205), now closed): a 2D contour first ran a full lap at the top of a part that was already faced. The lap cut only air. Then the tool plunged straight down beside the finished wall, because the lead-in was used up on the empty lap.

The part comes out right, so a picture of it shows nothing. The page does:

![The island](out/before.png)

| | [before.nc](before.nc) | [after.nc](after.nc) |
|---|---|---|
| A pass that cuts nothing | lines 56 to 65: 208 mm of feed at Z15 | none |
| A plunge into the stock at the wall | line 66, 5 mm deep | none |
| The part | the same | the same |
| Page | [before](out/before.md) | [after](out/after.md) |

## In a program that CamCraft posted

`before.nc` and `after.nc` are written by hand to the pattern in the issue. They are **not** CamCraft output. The same pattern is in a real one: the test part LABS-TP1, posted by CamCraft on 2026-12-08 and in this repository since its first commit ([haas.nc](../../tests/fixtures/testpart/haas/haas.nc)). [Its page](../job-library/out/haas.md) flags:

- lines 53 to 63: 120 mm of feed at Z-0.010 inch, where the facing pass has been already,
- line 67: the plunge to Z-0.110 inch beside the wall.

## Run it

```sh
for p in before after; do
  cargo run --release --example job-card -- examples/caught-it/$p.nc --control fanuc \
      --tools examples/caught-it/tools.txt --stock -50,-30,0,50,30,20 --out island-out
done
```

A spring pass also removes nothing, and it is there on purpose. The page cannot know which one it is, so it names both.
