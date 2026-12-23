## #25, #26 - Laser and waterjet programs in sheet-sim

**Decided.** Two more controls beside `tormach-plasma` ([24-sheet-cutting.md](24-sheet-cutting.md)): `grbl-laser` and `waterjet-iso`. The pieces, the kerf, the leads, the order of the cuts and a part that drops too early are checked by the same code as for plasma.

1. **`grbl-laser`: the beam follows the modes.** It burns when M3 or M4 is in force, S is above zero and the motion mode is G1, G2 or G3. G0 puts it out and keeps M and S (Grbl wiki p.43, p.44). M3 burns also where the head stands, M4 only while it moves (page "Grbl v1.1 Laser Mode"; p.43). M2 and M30 put it out (p.31). So a cut starts and ends with no code of its own, and a G0 in a program is no error.
2. **A beam that is off is reported.** A feed move under M5, or with an S that was never set, is an error. A feed move with S0 under M3 or M4 is off on purpose (between the lines of an engraving): a note. A dwell with M4, or with M3 in the mode G0, pierces nothing: a warning.
3. **A block that Grbl refuses runs nothing.** sheet-sim takes the closed code list and the block checks of gcode-sim's Grbl reader ([3-grbl-dialects.md](3-grbl-dialects.md)); there is no second list.
4. **The order in a block** is that of NIST RS274NGC v3 p.41: S, M3 to M5, the dwell, the move. The Grbl pages give no order, so this is our choice.
5. **Marking needs the user's `--cut-power <S>`.** A run of the beam under it marks and does not cut. Without the option each run cuts through. A path whose power falls under the limit on one side leaves the part in the sheet. A mark in a piece that is loose already is an error.
6. **`waterjet-iso`: the user states the M codes of the valves.** `--water <on>,<off>` is required; `--abrasive <on>,<off>` is left out for a job with water only. There is no default. The other codes are those of NIST RS274NGC v3 (p.22, p.38), with its arc limits (p.24): a code outside it is an error.
7. **A cutting move with the abrasive off is an error** when `--abrasive` is given. The abrasive with the water off is a warning. An abrasive code beside a move is `order-not-known`, an error, as for the water: the standard's order (p.41) has no user M code. A valve code beside a dwell is a warning, since only the pierce time is in doubt.
8. **`--tabs <mm>`** (each control): a cut that stops within this distance of its own path leaves a tab, which is a note and not `not-closed`. The piece stays a piece of the sheet. The path must lie ahead of the end of the cut: the other long side of a narrow part lies beside it. A wider gap is `not-closed` up to five kerfs, as without the option, and `open-cut`, a warning, past them: a contour in several cuts with tabs between them is right, and one cut does not show if the others are there. For the same reason a cut with the end of another cut ahead of each of its ends, within the tab, is `open-cut` and not `not-closed`.
9. **The JSON report** gets `mark` for each cut, and in `values`: `power_s_max`, `power_s_min` and `pierce_delay_s` (laser), `valve_dwell_p` and `pierce_dwell_p` (waterjet, P as written). No field is renamed.
10. **A laser start on the edge of a part is `pierce-on-edge` only when the beam stands there** (M3 with a dwell, M0 or M1, and with M3 or M4 a feed in Z only, which burns in one place of the sheet). The page says that M4 turns the beam on "when the machine moves" and does not name an axis, so that Z counts too is our reading. When the program does not give the height before that feed, it is the warning `z-feed-with-beam-on`. With M4 the beam burns only while the head moves, so there is no pierce hole and no message. With M3 and no dwell it is the warning `start-on-edge`: the page "Grbl v1.1 Laser Mode" advises lead-ins for M3, against scorching. A start or an end in the part stays an error; a sharp corner of the contour's own (20 degrees or more) is not taken for one, but only when the path meets itself nowhere else. A lead-in and a lead-out from one point in the part make such a corner too, and their contour closes at another place.
11. **`cut-through-part`, a warning,** for a cut that goes through a part with the part on both sides for more than two kerfs, on each control. The error of item 10 found a forgotten G0 between a hole and the outline by chance; this finds it by its cause. It is no error, because a slit in a part is made the same way.

**Why.**

- *The valve codes.* No standard gives them a number. CamCraft's waterjet post declares them as options, and its default turns the water **off** with M11; the MatCam waterjet manual (p.202) turns its 2D device **on** with M11. A default would read one of the two programs the wrong way round.
- *Marks.* What a power does depends on the material, the thickness and the feed. The program does not say it, and a guess would either drop a cut or let a part go that hangs on.
- *S0 is not an error.* Engraving programs are full of such moves. The outline of a part with S0 on one side is still seen: the part does not come out, and the cut is `open-cut`.
- *Laser mode.* `$32=1` is a setting of the control (p.17). With `$32=0` the same program behaves otherwise. The program cannot show it, so the report says that it is taken as on.
- *Evidence.* CamCraft's three laser and two waterjet programs give their plates in size (100 by 60 mm, 40 by 40 mm) to within 0.02 mm, with no warning (with `--offset-path`, since the post moves the path itself).

**Dropped.**

- MatCam, FlowCUT, Hypertherm, Cincinnati and Mazak lasers now: each needs its own reader rules (MatCam: G70 and G71 for the unit, G04 F for the dwell). Their facts are in CamCraftLabs.
- LinuxCNC and grblHAL lasers: no fact that we have says which code fires the beam on LinuxCNC, or that G0 puts it out on grblHAL.
- A guess at marks from the shape of the path (close parallel lines).

**Cost to change.** A new control: one table in `sheet/src/codes/`. The beam is `sheet/src/read/beam.rs`, the abrasive `read/jet.rs`, the options `process.rs`, marks and tabs `tabs.rs`.
