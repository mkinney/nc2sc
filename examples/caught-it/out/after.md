# Island, after

![Island, after](after.png)

| | |
|---|---|
| Program | `after.nc` |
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

Nothing found. This is not a safety certificate.
