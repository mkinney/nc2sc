#!/bin/sh
# Prints a program at the limit of nc2sc, 1,000,000 moves, in as many pieces as they can make: 250,000
# strokes of a 0.3 mm drill, four moves each. The most that SolidCraft has to open (#151): the part has
# more faces than the design can hold, and so has the toolpath more pieces.
# Provenance: our own program.
awk 'BEGIN {
  print "(250000 SHORT STROKES, MADE BY plugin/ci/pecks.sh)"
  print "G21 G90 G17 G94 G40 G49 G80"
  print "G54"
  print "T1 M6"
  print "S12000 M3"
  print "G43 H1"
  for (k = 0; k < 250000; k++) {
    printf "G0 X%.1f Y%.1f\n", (k % 500) * 0.2 - 50, int(k / 500) * 0.2 - 50
    print "G0 Z1."
    print "G1 Z-1. F500."
    print "G0 Z2."
  }
  print "G0 Z3."
  print "M5"
  print "M30"
}'
