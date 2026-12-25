# One arc, two controls

![One arc, two controls](arc.png)

| | |
|---|---|
| Program | `arc.nc` |
| Read as | fanuc, mm, work offset G54 |
| Stock | 60.00 mm x 40.00 mm x 10.00 mm (given) |
| Stock position | X -30.00 mm to 30.00 mm, Y -20.00 mm to 20.00 mm, top at Z 0.00 mm |
| Part, X x Y | 60.00 mm x 40.00 mm (the program does not cut all of the outline: a side of the stock is a side of the part) |
| Metal | 24.0 cm3 of stock, 0.8 cm3 cut to chips, 23.2 cm3 in the part |

## Flat areas, from the top down

| Depth below the stock top | Size X x Y | Centre X, Y | Area | |
|---|---|---|---|---|
| 0.00 mm | 60.00 mm x 40.00 mm | 0.00 mm, 0.00 mm | 2011 mm2 | stock surface |
| 2.00 mm | 34.00 mm x 14.00 mm | -6.00 mm, 4.00 mm | 389 mm2 | cut |

## Tools, in the order of use

| Tool | Shape | Deepest cut (program Z) | Metal cut | First line |
|---|---|---|---|---|
| T2 | flat end mill, 6.00 mm | -2.00 mm | 0.78 cm3 | 11 |

## Look at these before you run it

| Line | | What |
|---|---|---|
| 18 | warning | start and end radii differ by 0.0120 mm: parameter 3410 of the control sets how much is allowed, and more is an alarm. gcode-sim cut a spiral |

### Only on linuxcnc

| Line | | What |
|---|---|---|
| 18 | error | start and end radii differ by 0.0120 mm: the control refuses the arc (linuxcnc) |
