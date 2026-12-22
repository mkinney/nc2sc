(CamCraftLabs#668 rebuild case, written by hand: one of each feature on a 60 x 40 x 10 mm block)
(Stock -30,-20,-10 to 30,20,0. Tools in plate.tools)
G21 G90 G17 G40 G80
T1 M6
S8000 M3
G0 Z5
(STEP: along the -Y side, 3 mm into the block, 2 deep)
G0 X-35 Y-20
G1 Z-2 F300
G1 X35
G0 Z5
(POCKET WITH A ROUND ISLAND: centre -14,3, floor -4)
G0 X-6 Y3
G1 Z-4 F100
G3 X-6 Y3 I-8 J0 F500
G0 Z5
(STEPPED POCKET: 16 x 12 at -3, a slot in it at -6)
G0 X9 Y4
G1 Z-3 F100
G1 X19 F500
G1 Y7
G1 X9
G1 Y10
G1 X19
G1 Y4
G1 X9
G1 Y10
G0 Z5
G0 X11 Y7
G1 Z-6 F100
G1 X17 F500
G0 Z5
(SLOT THROUGH THE BLOCK)
G0 X8 Y-9
G1 Z-10.5 F100
G1 X20 F500
G0 Z5
M5
(HOLES: one through, one blind, pecked)
T4 M6
S3000 M3
G0 X26 Y16 Z5
G98 G83 X26 Y16 Z-13 R1 Q3 F150
X-26 Y16 Z-7
G80
M5
(COUNTERSINK on the through hole)
T6 M6
S2000 M3
G0 X26 Y16 Z5
G1 Z-3.5 F100
G0 Z5
M5
M30
