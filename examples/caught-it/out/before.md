# Island, before

![Island, before](before.png)

| | |
|---|---|
| Program | `before.nc` |
| Read as | fanuc, mm, work offset G54 |
| Stock | 100.00 mm x 60.00 mm x 20.00 mm (given) |
| Stock position | X -50.00 mm to 50.00 mm, Y -30.00 mm to 30.00 mm, top at Z 20.00 mm |
| Part, X x Y | 100.00 mm x 60.00 mm (the program does not cut all of the outline: a side of the stock is a side of the part) |
| Metal | 120.0 cm3 of stock, 51.0 cm3 cut to chips, 69.0 cm3 in the part |

## Flat areas, from the top down

| Depth below the stock top | Size X x Y | Centre X, Y | Area | |
|---|---|---|---|---|
| 5.00 mm | 60.00 mm x 30.00 mm | 0.00 mm, 0.00 mm | 1800 mm2 | cut |
| 10.00 mm | 100.00 mm x 60.00 mm | 0.00 mm, 0.00 mm | 4198 mm2 | cut |

## Tools, in the order of use

| Tool | Shape | Deepest cut (program Z) | Metal cut | First line |
|---|---|---|---|---|
| T3 | flat end mill, 10.00 mm | 10.00 mm | 50.81 cm3 | 13 |
| T2 | flat end mill, 6.00 mm | 10.00 mm | 0.18 cm3 | 51 |

## Look at these before you run it

| Line | | What |
|---|---|---|
| 66 | warning | feed plunge (steeper than 45 degrees) into stock: T2 removes 1.400 mm3, up to 5.000 mm deep at X-30.150 Y-0.850 Z10.000 (mm) |
| 56 to 65 | cuts nothing | 208.28 mm of feed at Z 15.00 mm removes no metal: a wasted pass, or a spring pass |
