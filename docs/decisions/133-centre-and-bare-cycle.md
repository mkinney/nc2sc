## #133, #138 - A Centroid G51 with no centre, and a Mach cycle code with no axis word, are errors

**Decided.**

1. **Centroid G51** (#133): each axis whose factor (I, J, K) is not 1 must have its own X, Y or Z in the block. Without it the block is the error `not-simulated`, as a G68 without its centre is (#85). An axis with the factor 1 needs no word, because it stays where it is about any centre: `G51 X0 I-1` runs.
2. **Mach3 and Mach4** (#138): a block that names a canned cycle and has no X, Y, Z or R is the error `cycle-no-axis`, the rule name that #98 uses for the other controls. No hole is simulated. An R alone keeps its own error (`cycle`, [4-mach-dialects.md](4-mach-dialects.md)), and so does a cycle beside G28, G30 or G53, or in a dwell block of Mach4: each block is reported once.

**Why.**

1. The manual gives two answers (Centroid M-Series Mill Operators Manual, CNC12 Version 4.20). The G51 section gives the position of the tool as the default centre (printed p.219). The table of machine parameter 2 gives 0,0,0 for scale, mirror and rotate, and the position of the tool only with bit 4 set (printed p.284). The program does not show the parameter, and the part is mirrored in another place in one of the two cases. The facts of V5.42+ agree with p.219 for G51 (p.251) and name parameter 2 for the centre of G68 (p.256). The parameter table of V5.42+ itself was not read.
2. Mach3: a canned cycle with X, Y and Z all missing is an error (Using Mach3Mill, Release 1.84, printed p.10-26, page 130 of the PDF). Mach4: the chapter on canned cycles (Mill Programming Guide, Version 1.1, p.56 to p.75) does not say what such a block does. It may drill where the tool is, so passing it in silence could hide a hole.

**What is refused now and ran before.** On Mach3 and Mach4, a cycle code in a block of its own, with the hole in the next one (`G98 G83 F100`, then `X15 Z-2 R1 Q1`). Mach3 stops there by its manual. For Mach4 this is the careful side of an open question: write the first hole in the block of the code.

**Dropped.**
- A warning in place of the errors: the run could then pass with a mirrored part in the wrong place, or with a hole missing.
- An option for parameter 2: writing X and Y in the program says the same, and holds on every machine.
- A block under a kept cycle that names no cycle code and has no axis word (`F200`, `M8`, `G4 P1`) stays without a finding.

**Cost to change.** Small: `Interp::needs_axis_centre` in `src/transform.rs`, and `mach_bare_cycle` in `src/mach_modes.rs`. A fact on Mach4 would change only that control's branch.
