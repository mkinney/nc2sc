## #8 - Okuma OSP control

**Decided.**

- `--control okuma` (alias `osp`) covers Okuma machining centers with a reader of its own, `src/okuma.rs`. It runs only the codes and words that it lists, each with a page-checked fact. A code is compared as written, not rounded to one decimal (`G1.01` is not G1). Every other word, code or line is an error; its block is not run, and the position and the motion mode are not known after it.
- **No FANUC meanings.** G15 and G16 select the work offset (H0 is machine coordinates), G56 is the tool length offset of Z, G53 cancels it, G43 cancels the 3-D offset, and G20 and G21 only confirm the unit. G54, G55 and G57 to G59 (length offsets of other axes) and M98 (oil mist) are errors.
- **Arc check.** The start and end radii may differ by less than 0.020 mm; exactly 0.020 mm is refused, because the manual says "greater than or equal to". `RadiusRule` refuses above its limit, so the limit is 0.0199999 mm. An R arc has no tolerance beyond float rounding (1e-10 mm, more only for coordinates over 56 m): R under half the distance to the end point, R0 and an R with no end point are refused.
- **What a control parameter decides must be in the program.** No G90/G91 before the first move, no G17 to G19 before the first arc, no motion code, and an arc with one axis of its plane are errors. No G15 is a warning, because gcode-sim takes all offsets as one zero in any case.
- **Tool length.** A move of Z (an arc in G18 or G19 moves Z too, with no Z word) with no `G56 H1` or higher since the start, G53, `G56 H0` or a tool change is an error. H00 is a zero length and the reset state, and an offset kept through a tool change is the one of the old tool.
- **Helix.** It must be less than one turn. An end in the direction of the start, seen from the centre, is a full turn also when it is not the start itself (the end radius may differ by up to 0.020 mm), so with a move across the plane it is refused.
- **Program stop.** A parameter selects if M0 and M1 stop the spindle, so after them it is taken as stopped until M3 or M4. A cut before that is an error, also for M1, which stops only when its switch is on.
- **Dwell.** G4 needs one time from 0.01 to 999999.99 s, in F or P: the control counts it in 0.01 s, more than 0 and at most 99999999 (alarm list p.313). No fact says how it rounds, so a time under one count or over the last one is refused. The fact is about F; P is held to the same. F and P together are refused, because no fact says which one counts.
- **Facts.** `data/ncfacts/okuma-osp-p300.jsonl` and `okuma-osp-p200m.jsonl` are selections of unchanged lines from CamCraftLabs: the facts that this reader uses. `facts_id` is the P300 file; a test checks that it names every code that is run.

**Why.** The issue asks for a source for each rule that changes the cut and an error for every code that is not covered. The shared interpreter is open for words that it does not know and has the FANUC meaning of G15, G16, G43, G53 and G54 to G59 in it, so a separate reader is the safe one. It shares the arc, move and comment code.

**The sources do not all name one control.** The arc rules and the G15 rules are from the OSP-P200M programming manual (5228-E-R9), the code tables from the OSP-P300M/P300S pocketbook (ME30-004-R1), and the 0.020 mm from the alarm list of the OSP-P300S and the P300L, a lathe control (5921-E). The value is a parameter, so a machine can have another one. The report names each document and page.

**Two readings with no fact.** An arc whose end point is written and equals its start is a full circle, as on every other control here; the fact covers an end point that is left out. A flat arc whose end is not the start but in its direction from the centre is a full circle too. G30 is taken to move all axes together, so it is an error when Z is below the stock top.

**Dropped.**

- *Fixed cycles* (G73 to G89, G71 and M53/M54 return levels, tapping): their R, Q and return rules need facts of their own. Each is an error now. A tool in a tapping or thread cycle still takes no assumed angle (#54).
- *`CALL`, `MODIN`, variables, `HA`/`HB`/`HC` and `$` lines*: errors, as macros are on the other controls, and as subprogram calls are on Grbl, grblHAL and Mazak.
- *The whole fact files* (548 KB and more): most lines are about lathe cycles, parameters and variables that nothing here reads.
- *`code-not-in-facts` for this control*: a code that is not run is already an error.

**Cost to change.** A new code is one entry in the lists of `src/okuma.rs`, its fact line and a test. A tolerance from the user (the machine's own parameter) would need an option and a field in `Options`.
