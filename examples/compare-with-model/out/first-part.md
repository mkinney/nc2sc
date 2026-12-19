# First part, against its model

![First part, against its model](first-part.png)

| | |
|---|---|
| Program | `first-part.nc` |
| Read as | fanuc, mm, work offset G54 |
| Stock | 100.00 mm x 60.00 mm x 20.00 mm (given) |
| Stock position | X -50.00 mm to 50.00 mm, Y -30.00 mm to 30.00 mm, top at Z 20.00 mm |
| Part, X x Y | 100.00 mm x 60.00 mm (the program does not cut all of the outline: a side of the stock is a side of the part) |
| Metal | 120.0 cm3 of stock, 52.1 cm3 cut to chips, 67.9 cm3 in the part |
| Against the model | FAIL at 0.1 mm: worst over-cut 0.000 mm (line 0), worst material left 5.000 mm (line 13), worst stock never cut 0.000 mm, 0 errors in the program |

## Flat areas, from the top down

| Depth below the stock top | Size X x Y | Centre X, Y | Area | |
|---|---|---|---|---|
| 5.00 mm | 60.00 mm x 30.00 mm | 0.00 mm, 0.00 mm | 1800 mm2 | cut |
| 10.00 mm | 100.00 mm x 60.00 mm | 0.00 mm, 0.00 mm | 4079 mm2 | cut |

## Holes and openings

| Diameter | Centre X, Y | Depth | Found |
|---|---|---|---|
| 6.00 mm | 38.00 mm, 23.00 mm | through | drilled, line 311 |
| 6.00 mm | -38.00 mm, 23.00 mm | through | drilled, line 317 |
| 6.00 mm | 38.00 mm, -23.00 mm | through | drilled, line 323 |
| 6.00 mm | -38.00 mm, -23.00 mm | through | drilled, line 329 |

## Tools, in the order of use

| Tool | Shape | Deepest cut (program Z) | Metal cut | First line |
|---|---|---|---|---|
| T3 | flat end mill, 10.00 mm | 15.00 mm | 30.00 cm3 | 11 |
| T2 | flat end mill, 6.00 mm | 10.00 mm | 20.96 cm3 | 56 |
| T1 | drill, 6.00 mm, 118 degree point | -2.80 mm | 1.13 cm3 | 305 |

## Look at these before you run it

| Line | | What |
|---|---|---|
| 228 | warning | feed plunge (steeper than 45 degrees) into stock: T2 removes 0.100 mm3, up to 5.000 mm deep at X48.850 Y-29.350 Z10.000 (mm) |
| 236 | warning | feed plunge (steeper than 45 degrees) into stock: T2 removes 0.000 mm3, up to 0.003 mm deep at X-28.050 Y-16.050 Z10.000 (mm) |
