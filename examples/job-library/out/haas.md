# LABS-TP1

![LABS-TP1](haas.png)

| | |
|---|---|
| Program | `haas.nc` |
| Read as | haas, inch, work offset G54 |
| Stock | 2.000 in (50.80 mm) x 1.500 in (38.10 mm) x 0.375 in (9.53 mm) (given) |
| Stock position | X 0.000 in (0.00 mm) to 2.000 in (50.80 mm), Y 0.000 in (0.00 mm) to 1.500 in (38.10 mm), top at Z 0.000 in (0.00 mm) |
| Part, X x Y | 2.000 in (50.80 mm) x 1.500 in (38.10 mm) (the program does not cut all of the outline: a side of the stock is a side of the part) |
| Metal | 18.4 cm3 of stock, 2.5 cm3 cut to chips, 15.9 cm3 in the part |

## Flat areas, from the top down

| Depth below the stock top | Size X x Y | Centre X, Y | Area | |
|---|---|---|---|---|
| 0.010 in (0.25 mm) | 2.000 in (50.80 mm) x 1.500 in (38.10 mm) | 1.000 in (25.40 mm), 0.750 in (19.05 mm) | 603 mm2 | cut |
| 0.010 in (0.25 mm) | 1.252 in (31.80 mm) x 0.752 in (19.10 mm) | 1.000 in (25.40 mm), 0.750 in (19.05 mm) | 527 mm2 | cut |
| 0.110 in (2.79 mm) | 1.748 in (44.40 mm) x 1.248 in (31.70 mm) | 1.000 in (25.40 mm), 0.750 in (19.05 mm) | 734 mm2 | cut |
| 0.110 in (2.79 mm) | round, diameter 0.375 in (9.52 mm) | 1.000 in (25.40 mm), 0.750 in (19.05 mm) | 71 mm2 | cut |

## Tools, in the order of use

| Tool | Shape | Deepest cut (program Z) | Metal cut | First line |
|---|---|---|---|---|
| T31 | flat end mill, 0.250 in (6.35 mm) | -0.110 in (-2.79 mm) | 2.54 cm3 | 13 |

## Look at these before you run it

| Line | | What |
|---|---|---|
| 67 | warning | feed plunge (steeper than 45 degrees) into stock: T31 removes 80.289 mm3, up to 2.540 mm deep at X39.650 Y3.250 Z-2.794 (mm) |
| 53 to 63 | cuts nothing | 4.728 in (120.10 mm) of feed at Z -0.010 in (-0.25 mm) removes no metal: a wasted pass, or a spring pass |
