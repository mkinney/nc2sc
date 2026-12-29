## #11 - Rotation, mirror, polar coordinates and scaling are applied one at a time

**Decided.** G68, G51.1 (Haas G101), G16 and G51 are applied in the XY plane on the controls whose facts describe them: FANUC, Haas and Centroid (G51, and since #134 also G68, only with X, Y and R: [59-tap-comments.md](59-tap-comments.md)). Before, each was an error. The interpreter keeps programmed coordinates, and each move is put in place when it is added, so arcs, cycles and incremental moves need no rules of their own. The pages of the facts are in `src/transform.rs`; what each control accepts is in [usage.md](../usage.md#rotation-mirror-polar-coordinates-and-scaling).

These choices decide whether a bad program can pass:

- **One at a time.** Two transforms together are an error, although FANUC and Haas give an order for them. Only a mirror of the second axis can join a mirror of the first.
- **The first move after a start or an end.** FANUC's manual says that an incremental move after G69 can go wrong (B-64694EN-2/01 p.201). No fact says from which value a control goes on when an axis is left out. So an incremental first move and an arc as first move are errors, and so is a first move under G68 with only one of X and Y. An axis that is left out under a mirror or scaling, or after a cancel, is taken to stay where it is, with a warning.
- **Which axes the first move is checked on.** All three: the manual's rule for G69 is about the move, not about the axes that were turned, so an incremental Z alone is an error too. `G91 G28 Z0.` after an end is allowed when the transform did not touch Z (a rotation, a mirror): its zero moves nothing on the way to the machine position, and the next move is still checked as the first one.
- **An incremental zero on an axis that the transform touched** is an error, on G28 and G30 too (`G91 G28 Z0.` after a scaling of Z). After `G51 Z0. P2.`, `Z5.` and `G50` the tool is at Z10. No fact says if the control goes on from 10 or from 5, and from 5 the "zero" is a rapid down to Z5 before the way home. A G90 move of that axis first makes it known.
- **The centre of an arc** must be within 1 km of zero (#35) as it is programmed and also where the transform puts it.
- **An R that is too small for its chord** is judged at the size that is cut as well as at the programmed size, so scaling up cannot hide it. The allowance is the one of an unscaled arc.
- **Settings of the control.** A missing R or P would come from a setting, so it is an error. FANUC scales only the axes that parameter 5401 names (D74F-0210-PB11/02.1 p.160): X, Y and Z are all scaled, with a warning, and the run can pass.
- **P without a decimal point** on G51 is an error on FANUC and Haas: no fact gives its unit.
- **Haas G101** only with zero: the manual gives the value as the mirror point on p.261, and work zero as the mirror point on p.423. With zero, both say the same.
- **G28, G30, G53 and work offsets** under a rotation, mirror or scaling are errors on each control. The fact is FANUC's, for G68 (p.201).
- **G4, G28, G30 or G53 beside a start code** or a mirror cancel is an error on each control: no fact says which code gets the words of the block.
- **A word that may be a move beside a mirror or scaling code** is an error. The fact for G50.1 gives it only with zeros, to name the axes (D74F-0210-PB11/02.1 p.161), so X, Y or Z with another value is refused, and so is any Z beside a motion code. `G50.1 X0. Y0. Z0.` and `G0 G50.1 X0.` stay accepted, and X and Y are then no move. While G2 or G3 is in force, R beside G51, and R, I, J or K beside G51.1 or G50.1, are refused too: they are the words of an arc, which would be missing with nothing said.
- **A canned cycle in force** when a rotation, mirror or scaling starts, or a mirror is cancelled, is an error on each control. The cycle drills on the X, Y or R of a block (B-64694EN-2/01 p.48), the transform code takes the same words, and no fact says which gets them: taken for the transform alone, a hole would be missing with nothing said. A motion code or G80 in the same block counts. G16 takes no words, so the cycle goes on under it.
- **Cutter compensation** (#1) with a transform is an error in either order, also between G40 and its lead-out: the offset path is made from programmed points, and no transform is followed with it.
- **AI contour control with G16** is an error on FANUC (B-64694EN-2/01 p.36). G5.1 with Q0 and G8 with P0 end that mode; any other use of them is taken to start it.
- **Cycles with Z scaled** only on Haas, whose manual gives the levels (p.392).
- **Uneven scaling of an arc** is an error: Centroid cuts no ellipse there, but a circle and perhaps a line (p.252).
- **A rebuilt model** (`--rebuild`, #75) reads whole arcs, so each arc is put in place too, not only its chords.
- **A tool under a kept cycle** (#63): X and Y of a rotation, mirror or scaling block, and the R of G68, belong to that code. They do not count as a use of the cycle, on the controls that run the code.
- **Haas rounds** a scaled coordinate to its smallest unit (p.392). gcode-sim does not; the difference is under 0.001 mm or 0.0001 inch.

**Why.** Bolt circles, turned features and mirrored parts are often written this way, and none of them could be checked.

**Dropped.** The order of combined transforms: it needs its own tests, and the issue asks for one at a time. Rotation in G18 and G19. Centroid G68, at first: its facts name only the angle R, not what X and Y mean. It runs since #134, with a manual page that names X and Y as the centre ([59-tap-comments.md](59-tap-comments.md)). G51 on FANUC with I, J and K: their meaning is a parameter.

**Cost to change.** Each refusal is one check in `src/transform_codes.rs` with a row in `tests/transforms.rs`. A combination needs a list of transforms in `State` in place of one.
