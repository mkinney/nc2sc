# hole work

![hole work](hole-work.png)

| | |
|---|---|
| Program | `hole-work.nc` |
| Read as | fanuc, mm, work offset G54 |
| Stock | 90.00 mm x 90.00 mm x 20.00 mm (given) |
| Stock position | X -45.00 mm to 45.00 mm, Y -45.00 mm to 45.00 mm, top at Z 20.00 mm |
| Part, X x Y | 90.00 mm x 90.00 mm (the program does not cut all of the outline: a side of the stock is a side of the part) |
| Metal | 162.0 cm3 of stock, 8.4 cm3 cut to chips, 153.6 cm3 in the part |

## Flat areas, from the top down

| Depth below the stock top | Size X x Y | Centre X, Y | Area | |
|---|---|---|---|---|
| 0.00 mm | 90.00 mm x 90.00 mm | 0.00 mm, 0.00 mm | 7673 mm2 | stock surface |

## Holes and openings

| Diameter | Centre X, Y | Depth | Found |
|---|---|---|---|
| 6.00 mm | 0.00 mm, 30.00 mm | through | drilled, line 14 |
| 6.00 mm | 30.00 mm, 0.00 mm | through | drilled, line 20 |
| 6.00 mm | 0.00 mm, -30.00 mm | through | drilled, line 26 |
| 6.00 mm | -30.00 mm, 0.00 mm | through | drilled, line 32 |
| 6.60 mm | 0.00 mm, 0.00 mm | 16.00 mm to the tip | drilled, line 259 |
| 16.00 mm | -30.00 mm, 30.00 mm | through | milled, measured on the part |
| 10.00 mm | 30.00 mm, 30.00 mm | through | milled, measured on the part |

## Tools, in the order of use

| Tool | Shape | Deepest cut (program Z) | Metal cut | First line |
|---|---|---|---|---|
| T1 | drill, 6.00 mm, 118 degree point | -2.80 mm | 2.26 cm3 | 11 |
| T2 | flat end mill, 6.00 mm | 0.00 mm | 5.59 cm3 | 42 |
| T4 | drill, 6.60 mm, 118 degree point | 4.00 mm | 0.50 cm3 | 253 |

## Look at these before you run it

| Line | | What |
|---|---|---|
| all | error | T3 has no shape (no tool table entry and no usable tool comment): its 237 moves are not simulated |
| 47 | warning | feed plunge (steeper than 45 degrees) into stock: T2 removes 56.560 mm3, up to 2.000 mm deep at X-30.450 Y27.050 Z18.000 (mm) |
| 58 | warning | feed plunge (steeper than 45 degrees) into stock: T2 removes 56.560 mm3, up to 2.000 mm deep at X-30.450 Y27.050 Z16.000 (mm) |
| 69 | warning | feed plunge (steeper than 45 degrees) into stock: T2 removes 56.560 mm3, up to 2.000 mm deep at X-30.450 Y27.050 Z14.000 (mm) |
| 80 | warning | feed plunge (steeper than 45 degrees) into stock: T2 removes 56.560 mm3, up to 2.000 mm deep at X-30.450 Y27.050 Z12.000 (mm) |
| 91, 102, 113, 124, 135, 146, 178, 185, 192, 199, 206, 213, 220, 227, 234, 241 | warning | 16 more of the same (`feed-plunge`) |
| 162 to 164 | cuts nothing | 31.41 mm of feed at Z -1.00 mm removes no metal: a wasted pass, or a spring pass |
