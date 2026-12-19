# Bracket, from its program only

![Bracket, from its program only](bracket.png)

| | |
|---|---|
| Program | `bracket.nc` |
| Read as | fanuc, mm, work offset G54 |
| Stock | 120.00 mm x 84.00 mm x 12.00 mm (given) |
| Stock position | X -60.00 mm to 60.00 mm, Y -42.00 mm to 42.00 mm, top at Z 0.00 mm |
| Part, X x Y | 100.00 mm x 64.00 mm (the program cuts all of the outline) |
| Metal | 121.0 cm3 of stock, 52.7 cm3 cut to chips, 65.6 cm3 in the part |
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
| T1 | drill, 6.00 mm, 118 degree point | -14.80 mm | 1.36 cm3 | 12 |
| T2 | flat end mill, 6.00 mm | -6.00 mm | 5.71 cm3 | 27 |
| T3 | flat end mill, 10.00 mm | -12.50 mm | 45.67 cm3 | 70 |

## Look at these before you run it

Nothing found. This is not a safety certificate.
