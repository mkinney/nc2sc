(Patterns of holes for the rebuild, #30, written by hand: an 80 x 60 x 10 mm block)
(Stock -40,-30,-10 to 40,30,0. Tools in plate.tools)
G21 G90 G17 G40 G80
T1 M6
S8000 M3
G0 Z5
(ROUND POCKET in the middle: D11, floor -4)
G0 X2.5 Y0
G1 Z-4 F100
G3 X2.5 Y0 I-2.5 J0 F500
G0 Z5
M5
T4 M6
S3000 M3
(BOLT CIRCLE: 6 through holes on D32, not in the order of the circle)
G0 X16 Y0 Z5
G98 G83 X16 Y0 Z-13 R1 Q3 F150
X-16 Y0
X8 Y13.856
X-8 Y-13.856
X-8 Y13.856
X8 Y-13.856
(GRID: 2 x 4 blind holes, there and back)
G83 X26 Y-21 Z-7 R1 Q3 F150
X26 Y-7
X26 Y7
X26 Y21
X34 Y21
X34 Y7
X34 Y-7
X34 Y-21
(ONE HOLE of the same size that is in no pattern)
X-36 Y24
(ROW: 4 blind holes on a slanted line)
G83 X-36 Y-24 Z-5 R1 Q3 F150
X-33 Y-12
X-30 Y0
X-27 Y12
G80
M5
(COUNTERSINKS on the bolt circle)
T6 M6
S2000 M3
G0 X16 Y0 Z5
G98 G81 X16 Y0 Z-3.5 R1 F100
X8 Y13.856
X-8 Y13.856
X-16 Y0
X-8 Y-13.856
X8 Y-13.856
G80
M5
M30
