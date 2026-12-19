# Planted mistakes, read in inches

![Planted mistakes, read in inches](planted.png)

| | |
|---|---|
| Program | `planted.nc` |
| Read as | haas, inch, work offset G54 |
| Stock | 3.000 in (76.20 mm) x 2.000 in (50.80 mm) x 0.500 in (12.70 mm) (given) |
| Stock position | X -1.500 in (-38.10 mm) to 1.500 in (38.10 mm), Y -1.000 in (-25.40 mm) to 1.000 in (25.40 mm), top at Z 0.000 in (0.00 mm) |
| Part, X x Y | 3.000 in (76.20 mm) x 2.000 in (50.80 mm) (the program does not cut all of the outline: a side of the stock is a side of the part) |
| Metal | 49.2 cm3 of stock, 2.4 cm3 cut to chips, 46.8 cm3 in the part |

## Flat areas, from the top down

| Depth below the stock top | Size X x Y | Centre X, Y | Area | |
|---|---|---|---|---|
| 0.000 in (0.00 mm) | 3.000 in (76.20 mm) x 2.000 in (50.80 mm) | 0.000 in (0.00 mm), 0.000 in (0.00 mm) | 3056 mm2 | stock surface |
| 0.100 in (2.54 mm) | 2.236 in (56.80 mm) x 1.236 in (31.40 mm) | 0.000 in (0.00 mm), 0.000 in (0.00 mm) | 786 mm2 | cut |

## Holes and openings

| Diameter | Centre X, Y | Depth | Found |
|---|---|---|---|
| 0.236 in (6.00 mm) | 0.000 in (0.00 mm), 0.000 in (0.00 mm) | through | drilled, line 26 |

## Tools, in the order of use

| Tool | Shape | Deepest cut (program Z) | Metal cut | First line |
|---|---|---|---|---|
| T2 | flat end mill, 0.236 in (6.00 mm) | -0.100 in (-2.54 mm) | 2.00 cm3 | 10 |
| T1 | drill, 0.236 in (6.00 mm), 118 degree point | -0.600 in (-15.24 mm) | 0.36 cm3 | 23 |

## Look at these before you run it

| Line | | What |
|---|---|---|
| 15 | error | rapid move cuts stock: T2 removes 382.194 mm3, up to 2.540 mm deep at X-26.050 Y6.950 Z-2.540 (mm) |
| 23 | tool length | T1 is in the spindle, but G43 takes the length of tool H2 |
