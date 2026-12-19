# bracket

![bracket](bracket.png)

| | |
|---|---|
| Program | `bracket.nc` |
| Read as | fanuc, mm, work offset G54 |
| Stock | 131.00 mm x 84.00 mm x 12.50 mm (a guess from the tool paths: check it) |
| Stock position | X -71.00 mm to 60.00 mm, Y -42.00 mm to 42.00 mm, top at Z 0.00 mm |
| Part, X x Y | 100.00 mm x 64.00 mm (the program cuts all of the outline) |
| Metal | 137.6 cm3 of stock, 55.9 cm3 cut to chips, 68.6 cm3 in the part |
| Offcuts | 4 loose, not drawn |

## Flat areas, from the top down

| Depth below the stock top | Size X x Y | Centre X, Y | Area | |
|---|---|---|---|---|
| 0.00 mm | 100.00 mm x 64.00 mm | 0.00 mm, 0.00 mm | 4989 mm2 | stock surface |
| 6.00 mm | 40.00 mm x 24.00 mm | -20.00 mm, 0.00 mm | 952 mm2 | cut |

## Holes and openings

| Diameter | Centre X, Y | Depth | Found |
|---|---|---|---|
| 6.00 mm | 42.00 mm, 24.00 mm | through | drilled, line 13 |
| 6.00 mm | -42.00 mm, 24.00 mm | through | drilled, line 14 |
| 6.00 mm | -42.00 mm, -24.00 mm | through | drilled, line 15 |
| 6.00 mm | 42.00 mm, -24.00 mm | through | drilled, line 16 |
| 20.00 mm | 25.00 mm, 0.00 mm | through | milled, measured on the part |

## Tools, in the order of use

| Tool | Shape | Deepest cut (program Z) | Metal cut | First line |
|---|---|---|---|---|
| T1 | drill, 6.00 mm, 118 degree point | -14.80 mm | 1.41 cm3 | 12 |
| T2 | flat end mill, 6.00 mm | -6.00 mm | 5.71 cm3 | 27 |
| T3 | flat end mill, 10.00 mm | -12.50 mm | 48.81 cm3 | 70 |

## Look at these before you run it

| Line | | What |
|---|---|---|
| 86 | warning | feed plunge (steeper than 45 degrees) into stock: T3 removes 314.400 mm3, up to 4.000 mm deep at X-66.650 Y-4.950 Z-4.000 (mm) |
| 98 | warning | feed plunge (steeper than 45 degrees) into stock: T3 removes 314.400 mm3, up to 4.000 mm deep at X-66.650 Y-4.950 Z-8.000 (mm) |
| 110 | warning | feed plunge (steeper than 45 degrees) into stock: T3 removes 353.700 mm3, up to 4.500 mm deep at X-66.650 Y-4.950 Z-12.500 (mm) |
