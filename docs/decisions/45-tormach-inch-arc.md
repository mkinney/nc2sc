## #45 - Tormach: the arc radius limit is in the program's unit

**Decided.** For `--control tormach`, the start and end radii of an arc may differ by at most 0.0002 in (0.00508 mm) in an inch (G20) program, and by at most 0.002 mm in a metric (G21) program. More is the error `arc-radius`, as before. Before this change, 0.002 mm was used for both.

**Why.** The fact that the rule cites gives both numbers, one for each unit: Tormach UM10564 24R Operator's Manual, edition 0826A, PDF p. 173 (`data/ncfacts/tormach-pathpilot.jsonl`, page-checked). An inch program posted to 4 decimals has helix arcs whose radii differ by up to about 0.00014 in through rounding. The control runs them, but gcode-sim refused them, so a good program could not pass. CamCraft's post of test part 4 had 50 such arcs.

This makes the check looser only for inch programs, and only up to the number in the manual. A metric program is checked as before.

**Not changed.** LinuxCNC's own rule (0.5 mm, or 0.005 mm and 0.1 % of the radius; LinuxCNC Documentation p. 934). Whether it also depends on the unit must be checked on that page first. The other controls have no radius rule in gcode-sim.

**Cost to change.** One number, `inch_mm` in the tormach dialect (`src/dialect.rs`), and its test in `tests/cutting.rs`.
