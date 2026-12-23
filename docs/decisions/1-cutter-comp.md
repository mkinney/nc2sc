## #1 - Cutter compensation (G41/G42) is applied in G17, and refused where it is not followed

**Decided.** gcode-sim offsets the tool centre from the programmed path while G41 (left of the travel) or G42 (right) is on, in the XY plane (G17) only. `src/comp.rs` has the geometry, `src/comp_run.rs` the path rules and `src/comp_words.rs` those that read the words of a block, for each control. This replaces the line "cutter compensation" under "Can pass a bad program" in [668-gcode-sim.md](668-gcode-sim.md).

- **The radius** is that of tool `D` of the tool table (`Options::tools`, the `--tools` table): half its diameter, or half of its `comp=` diameter, or half its diameter plus its `wear=`. A `D` that is not in the table is an error, also when the program's comments describe that tool. `D0` is no offset on Haas and FANUC and an error on the other controls. Without `D`, LinuxCNC and PathPilot take the loaded tool, which is that of the last M6 or `M61 Q`; on the other controls it is an error. An M61 with no Q, or with a Q that is not a whole number of zero or more, leaves no known tool. Tool 0 loaded and no `D` is an error as `D0` is: whether it is an empty spindle or a tool depends on the tool changer.
- **A radius of zero and `D0` are not the same.** `D0` starts no offset at all, so none of the rules below holds for the blocks that follow it. A `D` that names a tool whose compensation radius is zero (`comp=0`, or `wear=` that cancels the radius) does start the offset, as FANUC states for a D that is not zero (p.129): the tool centre runs on the programmed path, and every rule still holds, so engaging on an arc there is the error it is on the machine (FANUC alarm PS0034).
- **A line** moves sideways by the radius. **An arc** keeps its centre and gets a larger or smaller radius. An arc that curves towards the tool with a radius not larger than the compensation radius is an error.
- **An outside corner** (the path turns away from the tool): the first offset runs to its end, the tool centre goes around the corner on an arc of the compensation radius, and the second offset starts at its start. The tool stays on the corner.
- **An inside corner** (the path turns towards the tool): both offsets end where they cross. When they do not cross on both elements, or an element is used up by the joints at its two ends, it is an error: the tool does not fit.
- **A nearly tangent joint** (the directions differ by less than 0.005 rad): the tool goes straight from the end of the first offset to the start of the second. At an inside joint this cuts at most 0.0000125 of the radius too deep (0.04 micrometre for a 6 mm tool).
- **Lookahead** is one move: a move is cut when the next move, G40 or the end of the program shows where it ends. It is cut with the spindle state and the tool of its own block, so an M3, M5 or M6 after it does not change it.
- **The lead-in** is the first move in X or Y after G41/G42. It must be straight. It goes from where the tool is to the point beside the start of the next move, at a right angle to it.
- **The lead-out** is the first move after G40. It must be straight and travel in X or Y. The last compensated move ends beside its programmed end, at a right angle to it, and the lead-out goes from there to its programmed end.
- **An arc of the tool centre stays whole** beside its chords (`Program::arcs`), as a programmed arc does, also the arc about an outside corner. So `--rebuild` (#75) makes a compensated round pocket a bore of its programmed size.
- **Every other case is the error `cutter-comp`**, and from there the path is simulated as programmed until G40, as before this change: G18 or G19 (also when G17 is back before the next move), G41/G42 while it is on, two of G40, G41 and G42 in one block (they are one modal group, and neither of them is then run), a `D` word with another number while it is on, a move in Z only (also one between G41/G42 and the lead-in), a canned cycle (also a block that selects one and names no axis), a work offset (G54 to G59.3, also the one in force), G28, G30, G53 or a tool change (on LinuxCNC and PathPilot also M61) while it is on, I, J or K on a straight move, with G40 or on the move after it, a path that turns back on itself, on FANUC a G41, G42 or G40 block with no move in X or Y, on LinuxCNC a lead-in shorter than the radius, on PathPilot a lead-in that is a G0 or not longer than the radius, on both a lead-out shorter than the tool diameter and two rapids in a row while it is on, on Haas a lead-in or a lead-out not longer than the radius and M0, M1, M2, M30 or G103 while it is on, and on FANUC M2 or M30 while it is on. On FANUC a G40 while no offset is on needs no move (the usual safe start line). An error always fails the run.

**Why.** Finishing passes are often posted with G41/G42, so that the operator can trim the size at the control. Before this change each such program failed, and its walls were off by the tool radius (#1). The Prime Directive of CamCraft holds here too: the output is correct or it is visibly refused. So the handled case is small and exact, and each other case keeps the error.

The control facts, from `data/ncfacts/` in our own words (the page is the PDF page):

| Rule | Fact |
|---|---|
| G41 is left and G42 right of the travel | `linuxcnc` G41/G42 p.950; `haas-ngc-mill` G41/G42 p.249; `fanuc-0if-mc` G41/G42 p.128 |
| D names a tool of the tool table; another value is an alarm | `linuxcnc` G41 p.951 |
| Without D: the loaded tool | `linuxcnc` G41 p.950; `tormach-pathpilot` G41 mill, KB 1100MX p.12 |
| M61 Q sets the number of the loaded tool, with no tool change; Q is needed and not negative | `linuxcnc` M61 p.982; `tormach-pathpilot` M61, KB 1100MX p.21 |
| D is needed, or modal | `haas-ngc-mill` G41 p.249; `fanuc-0if-mc` D p.131; `centroid-cnc12` D p.192 |
| D0 is no offset | `haas-ngc-mill` D p.252; `fanuc-0if-mc` G41 p.129 (only a D that is not zero starts the offset) |
| D0 is the spindle tool or tool 0, by the kind of tool changer; or an alarm | `linuxcnc` G41 p.950; `tormach-pathpilot` G41 mill, KB 1100MX p.12 |
| The offset is half the D diameter | `centroid-cnc12` G41 p.247 |
| G41/G42 while it is on is an alarm | `linuxcnc` G41 p.951; `tormach-pathpilot` G41 mill, KB 1100MX p.12 |
| Another D while it is on changes the offset (an error here) | `fanuc-0if-mc` D p.131 |
| No plane change while it is on | `fanuc-0if-mc` G17 p.129 |
| Not in G19; arcs in G17 only | `linuxcnc` G41 p.951; `haas-ngc-mill` G41 p.371 |
| The start is a straight move, not an arc | `fanuc-0if-mc` G41 p.129; `tormach-pathpilot` G41, KB Post Processor Guidelines p.1 |
| The lead-in is at least the tool radius long | `linuxcnc` G41 p.951 |
| The lead-in is a G1 longer than the tool radius | `tormach-pathpilot` G41, KB Post Processor Guidelines p.1 |
| The blocks of G41, G42 and G40 need an axis move | `fanuc-0if-mc` G40/G41/G42 p.128 |
| G40 with I, J or K ends the last move at a calculated crossing (an error here) | `fanuc-0if-mc` G40 p.176 |
| Of rapids in a row after G41, only the last is compensated (an error here) | `linuxcnc` G41 p.902 |
| No work offset while it is on | `linuxcnc` G54 p.955; `tormach-pathpilot` G54, KB 1100MX p.12 |
| No canned cycle while it is on | `linuxcnc` canned-cycle p.963; `tormach-pathpilot` canned-cycle, KB 1100MX p.16 |
| T0 is an empty spindle or a tool, by the kind of tool changer | `linuxcnc` T p.996 |
| No program stop or end while it is on; no G103 | `haas-ngc-mill` cutter-comp p.249, G103 p.344 |
| The program ends with it off | `fanuc-0if-mc` cutter-comp p.145 |
| The lead-in and the lead-out are longer than the offset (p.256 also takes one as long: the stricter one is used) | `haas-ngc-mill` cutter-comp p.364, p.256 |
| The plane of a block is set before its compensation codes, in any word order | `linuxcnc` order-of-execution p.927 |
| The move after G40 is straight, and at least the tool diameter long | `linuxcnc` G40 p.950; `tormach-pathpilot` G40, KB 1100MX p.12; `fanuc-0if-mc` G02 p.129 |
| The last compensated move ends at a right angle to its path | `fanuc-0if-mc` G40 p.140 |
| I, J or K on G0 or G1 sets the offset vector | `fanuc-0if-mc` G41 p.165 |
| G40, G41 and G42 are one modal group, and a block holds one word of a group | `linuxcnc` G p.920; `tormach-pathpilot` block-format p.1; `haas-ngc-mill` G-code p.20; `centroid-cnc12` block p.240 |
| Two G codes of one group in a block: the last one is run | `fanuc-0if-mc` block p.115 (FANUC America training) |
| Engaging or cancelling while the motion mode is an arc is the alarm PS0034 | `fanuc-0if-mc` G41/G42/G40 p.411 (B-64697EN/01) |

The offset geometry is plane geometry (a parallel line, a concentric circle, the crossing of lines and circles), written by us. No control's code or output was read.

**Tests.** `tests/cutter_comp.rs`: a rectangle (outside, G41 and G42), a round pocket, a square pocket and a half disc (inside corners between lines and between a line and an arc), each once with compensation on the programmed wall and once as the tool-centre path written by hand; the two stocks match within one grid cell each way, and the same comparison fails for the uncompensated path. The negative cases: an inside arc smaller than the tool, an inside corner with no room, G41 on an arc, and nineteen more, each exactly one `cutter-comp` error. A tool whose compensation radius is zero keeps every rule and cuts the programmed path. `tests/cutter_comp_words.rs`: the words of the G40, G41 and G42 blocks for each control, two of them in one block among them. `tests/cutter_comp_modes.rs`: the codes that a control does not take while it is on, rapids in a row, tool 0, and the leads of Haas. `tests/cutter_comp_m61.rs`: the tool that M61 names, with G41 and without it. `tests/cutter_comp_rebuild.rs`: the features that `--rebuild` makes of compensated arcs. `src/comp_tests.rs` has the geometry with values worked by hand, and `src/tools_tests.rs` the table fields.

**What it does not check.**
- A wall on the far side of the tool: a slot narrower than the tool, or two corners closer than the tool. Only the two elements of each joint are compared. The cut is still simulated with the true tool, so such a gouge shows in the stock and against a model.
- The value in the control's D register. The simulation takes the tool table; the machine cuts with what the operator entered.
- Blocks with no move between two compensated moves. With too many of them, FANUC ends the move before them at a right angle and may cut too deep (`fanuc-0if-mc` cutter-comp p.168); how many is a parameter of the machine (19625), which is not known here.
- That `D` is the number of the loaded tool. Any tool of the table may be named.
- The lead-in and lead-out are not checked against the part. They are simulated as they are, so a lead that cuts the part shows in the stock.
- A control that follows a case that is an error here (compensation in G18 on LinuxCNC, a change of side on FANUC and Centroid, a modal D) still gets the error. That is on the safe side.

**Dropped.**
- *The crossing of the extended offsets at an outside corner.* It needs a limit for sharp corners, where the crossing is far away, and the tool leaves the corner. The arc is exact and has no special case. Controls differ here (FANUC has both, `fanuc-0if-mc` G40 p.172-175), and both keep the corner sharp, so the stock is the same on the part.
- *A zero offset for a missing D or for D0 on every control.* On FANUC and Centroid D is modal, and on LinuxCNC D0 is a tool: a zero offset there would be a wrong cut with no error.
- *The radius from a tool comment.* The table is what the user states about the offset; a comment gives a diameter and no wear.
- *More lookahead* (moves in Z only between two XY moves). It is not clear where on the corner each control makes the Z move. It stays an error until a fact settles it.
- *No simulation after an error.* The run already fails; the programmed path keeps the later positions known, so one error does not become many.

**Cost to change.** `src/comp.rs` (one joint rule each for inside and outside), `src/comp_run.rs` (one branch for each refused case) and their tests. A new field in the tool table needs `parse_table` and `docs/usage.md`. `Options::tools` is a new public field: each caller that builds `Options` by hand names it.
