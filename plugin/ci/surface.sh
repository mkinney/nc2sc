#!/bin/sh
# Prints a long finishing program: a 3 mm ball nose over a wavy surface of 100 x 100 mm, 400 rows of
# 600 points, so 240,000 feed moves (nc2sc takes 1,000,000). For the memory that one import uses (#19):
# surface.json allows 256 MiB (it expects 0, and its tolerance is absolute below 1).
# Provenance: our own program, from the sine of its own formula.
awk 'BEGIN {
  print "(LONG SURFACING PROGRAM, MADE BY plugin/ci/surface.sh)"
  print "G21 G90 G17 G94 G40 G49 G80"
  print "G54"
  print "T1 M6"
  print "S12000 M3"
  print "G0 X-54. Y-50."
  print "G43 Z10. H1"
  print "G1 Z-3. F1000."
  for (row = 0; row < 400; row++) {
    y = -50 + row * 0.25
    for (k = 0; k < 600; k++) {
      x = -54 + (row % 2 ? 599 - k : k) * 108 / 599
      z = -3 + 2 * sin(x / 8) * cos(y / 8)
      printf "G1 X%.3f Y%.3f Z%.3f\n", x, y, z
    }
  }
  print "G0 Z10."
  print "M5"
  print "M30"
}'
