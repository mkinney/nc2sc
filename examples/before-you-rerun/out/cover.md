# Cover, on 0.625 inch stock

![Cover, on 0.625 inch stock](cover.png)

| | |
|---|---|
| Program | `cover.nc` |
| Read as | tormach, inch, work offset G54 |
| Stock | 3.000 in (76.20 mm) x 2.000 in (50.80 mm) x 0.625 in (15.88 mm) (given) |
| Stock position | X -1.500 in (-38.10 mm) to 1.500 in (38.10 mm), Y -1.000 in (-25.40 mm) to 1.000 in (25.40 mm), top at Z 0.625 in (15.88 mm) |
| Part, X x Y | 3.000 in (76.20 mm) x 2.000 in (50.80 mm) (the program does not cut all of the outline: a side of the stock is a side of the part) |
| Metal | 61.5 cm3 of stock, 8.6 cm3 cut to chips, 52.8 cm3 in the part |

## Flat areas, from the top down

| Depth below the stock top | Size X x Y | Centre X, Y | Area | |
|---|---|---|---|---|
| 0.000 in (0.00 mm) | 3.000 in (76.20 mm) x 2.000 in (50.80 mm) | 0.000 in (0.00 mm), 0.000 in (0.00 mm) | 2143 mm2 | stock surface |
| 0.325 in (8.26 mm) | 1.504 in (38.20 mm) x 0.748 in (19.00 mm) | 0.000 in (0.00 mm), 0.000 in (0.00 mm) | 718 mm2 | cut |

## Holes and openings

| Diameter | Centre X, Y | Depth | Found |
|---|---|---|---|
| 0.236 in (6.00 mm) | 1.250 in (31.75 mm), 0.750 in (19.05 mm) | through | drilled, line 36 |
| 0.236 in (6.00 mm) | -1.250 in (-31.75 mm), 0.750 in (19.05 mm) | through | drilled, line 37 |
| 0.236 in (6.00 mm) | -1.250 in (-31.75 mm), -0.750 in (-19.05 mm) | through | drilled, line 38 |
| 0.236 in (6.00 mm) | 1.250 in (31.75 mm), -0.750 in (-19.05 mm) | through | drilled, line 39 |

## Tools, in the order of use

| Tool | Shape | Deepest cut (program Z) | Metal cut | First line |
|---|---|---|---|---|
| T2 | flat end mill, 0.236 in (6.00 mm) | 0.300 in (7.62 mm) | 5.93 cm3 | 12 |
| T1 | drill, 0.236 in (6.00 mm), 118 degree point | -0.100 in (-2.54 mm) | 2.69 cm3 | 33 |

## Look at these before you run it

| Line | | What |
|---|---|---|
| 13 | error | rapid move cuts stock: T2 removes 53.778 mm3, up to 1.905 mm deep at X-16.650 Y-9.450 Z13.970 (mm) |
| 36 | error | rapid move cuts stock: T1 removes 19.875 mm3, up to 1.905 mm deep at X31.750 Y19.050 Z13.970 (mm) |
| 37 | error | rapid move cuts stock: T1 removes 376.266 mm3, up to 1.834 mm deep at X-14.550 Y19.050 Z14.041 (mm) |
| 37 | error | rapid move cuts stock: T1 removes 0.002 mm3, up to 0.102 mm deep at X-34.150 Y20.850 Z15.773 (mm) |
| 38, 38, 39, 39 | error | 4 more of the same (`rapid-into-stock`) |
| 14 | warning | feed plunge (steeper than 45 degrees) into stock: T2 removes 35.852 mm3, up to 1.270 mm deep at X-16.650 Y-9.450 Z12.700 (mm) |

### Only on haas

| Line | | What |
|---|---|---|
| 10 | error | no decimal point in Z2: haas may read it in the smallest unit (0.001 mm or 0.0001 inch), gcode-sim took whole units; write the decimal point |
| 28 | error | no decimal point in Z2: haas may read it in the smallest unit (0.001 mm or 0.0001 inch), gcode-sim took whole units; write the decimal point |
| 33 | error | no decimal point in Z2: haas may read it in the smallest unit (0.001 mm or 0.0001 inch), gcode-sim took whole units; write the decimal point |
| 41 | error | no decimal point in Z2: haas may read it in the smallest unit (0.001 mm or 0.0001 inch), gcode-sim took whole units; write the decimal point |
