# Planted mistakes, no unit given

![Planted mistakes, no unit given](planted.png)

| | |
|---|---|
| Program | `planted.nc` |
| Read as | haas, mm, work offset G54 |
| Stock | 76.20 mm x 50.80 mm x 12.70 mm (given) |
| Stock position | X -38.10 mm to 38.10 mm, Y -25.40 mm to 25.40 mm, top at Z 0.00 mm |
| Part, X x Y | 76.20 mm x 50.80 mm (the program does not cut all of the outline: a side of the stock is a side of the part) |
| Metal | 49.2 cm3 of stock, 0.0 cm3 cut to chips, 49.2 cm3 in the part |

## Flat areas, from the top down

| Depth below the stock top | Size X x Y | Centre X, Y | Area | |
|---|---|---|---|---|
| 0.00 mm | 76.20 mm x 50.80 mm | 0.00 mm, 0.00 mm | 3823 mm2 | stock surface |
| 0.10 mm | 8.00 mm x 7.00 mm | 0.00 mm, 0.00 mm | 46 mm2 | cut |

## Holes and openings

| Diameter | Centre X, Y | Depth | Found |
|---|---|---|---|
| 6.00 mm | 0.00 mm, 0.00 mm | 0.60 mm to the tip | drilled, line 26 |

## Tools, in the order of use

| Tool | Shape | Deepest cut (program Z) | Metal cut | First line |
|---|---|---|---|---|
| T2 | flat end mill, 6.00 mm | -0.10 mm | 0.00 cm3 | 10 |
| T1 | drill, 6.00 mm, 118 degree point | -0.60 mm | 0.00 cm3 | 23 |

## Look at these before you run it

| Line | | What |
|---|---|---|
| 15 | error | rapid move cuts stock: T2 removes 0.455 mm3, up to 0.100 mm deep at X-1.450 Y-3.450 Z-0.100 (mm) |
| 8 | error | no G20/G21 before the first move and no --units: mm assumed |
| 23 | tool length | T1 is in the spindle, but G43 takes the length of tool H2 |
