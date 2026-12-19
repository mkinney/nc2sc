# slots

![slots](slots.png)

| | |
|---|---|
| Program | `slots.nc` |
| Read as | fanuc, mm, work offset G54 |
| Stock | 100.00 mm x 60.00 mm x 12.00 mm (given) |
| Stock position | X -50.00 mm to 50.00 mm, Y -30.00 mm to 30.00 mm, top at Z 12.00 mm |
| Part, X x Y | 100.00 mm x 60.00 mm (the program does not cut all of the outline: a side of the stock is a side of the part) |
| Metal | 72.0 cm3 of stock, 6.9 cm3 cut to chips, 65.1 cm3 in the part |

## Flat areas, from the top down

| Depth below the stock top | Size X x Y | Centre X, Y | Area | |
|---|---|---|---|---|
| 0.00 mm | 100.00 mm x 60.00 mm | 0.00 mm, 0.00 mm | 4843 mm2 | stock surface |
| 6.00 mm | 60.00 mm x 10.00 mm | 0.00 mm, -15.00 mm | 579 mm2 | cut |
| 6.00 mm | 60.00 mm x 10.00 mm | 0.00 mm, 15.00 mm | 579 mm2 | cut |

## Tools, in the order of use

| Tool | Shape | Deepest cut (program Z) | Metal cut | First line |
|---|---|---|---|---|
| T1 | flat end mill, 6.00 mm | 6.00 mm | 6.94 cm3 | 11 |

## Look at these before you run it

| Line | | What |
|---|---|---|
| 13 | warning | feed plunge (steeper than 45 degrees) into stock: T1 removes 84.840 mm3, up to 3.000 mm deep at X-25.450 Y10.050 Z9.000 (mm) |
| 28 | warning | feed plunge (steeper than 45 degrees) into stock: T1 removes 84.840 mm3, up to 3.000 mm deep at X-25.450 Y10.050 Z6.000 (mm) |
