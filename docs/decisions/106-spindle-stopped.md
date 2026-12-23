## #105, #106, #107 - A cut while the spindle does not turn, and a dwell with no time

**Decided.** One rule for every cut: where a fact of the control says that the spindle stands still, the cut is an error (`cut-spindle-off`), so the run cannot pass. Where no fact says it, or a setting of the machine decides, it is a warning (`spindle-unsure`), once for each cause, at the first cut after it. M3 or M4 ends every stop. All facts are in `data/ncfacts`, by PDF page.

| Cause | Error | Warning | No finding |
|---|---|---|---|
| M6 with no M3 or M4 after it (#107) | LinuxCNC (p.606, p.979), PathPilot (1100MX programming p.20), Haas (96-8210 Rev V p.471, Workbook 2015 p.125) | FANUC, Centroid, Mach3, Mach4, Mazak, Okuma, SINUMERIK: no fact. grblHAL: some modes start the spindle again (core wiki p.12) | |
| M0 or M1 with no M3 or M4 after it (#105) | Haas (96-8210 Rev V p.470), Mach4 (p.82); Okuma as before (#8) | LinuxCNC, PathPilot, FANUC, Centroid, Mach3, Grbl, SINUMERIK: no fact. Mazak: the machine decides (H740PB0041E p.117) | grblHAL keeps the spindle on (p.16) |
| S0, or an S below 0 (#106) | every control | | |
| No S in the program so far (#106) | Haas: M3 and M4 need one (Workbook p.25). Grbl: S is 0 at power-on (wiki p.2), which is off (p.17) | the others: an S from before the program can be in force (Mach4 p.83 says so) | |

- **S0** is an error on every control because the program asks for a speed of zero. LinuxCNC (p.979, p.995), PathPilot (p.20), Mach3 (p.137, p.139) and Grbl (p.17) say that the spindle stands still then. The facts of the others say at most that S is the speed.
- **M1** counts as a stop although it stops only when its switch is on: the program must be right with the switch on.
- **Order in a block:** M6, then M3 or M4 (LinuxCNC p.927), then the moves, then M0 or M1. So `G1 X30. M0` cuts with a turning spindle. Okuma keeps its own order (Pocketbook p.44: M6 after the move).
- **Haas canned cycles:** G84 and G74 start the spindle themselves (Workbook p.88, p.89), and G81, G82, G86 and G89 take the last M3, M4 or M5, and else M3 (96-8210 Rev V p.409, p.411, p.417, p.418). The facts do not say what counts as the last one after M6 or M0, so a cut in a cycle after them is a warning on Haas. The older check of taps (#16) is unchanged: a tap after M6 with no M3 stays an error.
- **FANUC rigid tapping:** when a G74 or G84 with M29 ends (G80, or G0 to G3), S is 0 until a new S (B-64694EN-2/01 p.79, p.80, p.83, p.87, p.89). This holds for the thread checks too. M5 and M6 do not end the cycle, so the G80 or G0 after them still sets S to 0, also when an S came between them (p.89: a new S must come after the cancel). The G0 to G3 that ends the cycle ends M29 too, as G80 does. A parameter can make G74 and G84 rigid without M29 (p.81); that setting is not known here and is not reported.
- **G96 and G97** do not take the speed away for a cut. They still do for the pitch of a thread (#16).
- **G4** (`dwell`): an error with no time on LinuxCNC (p.937), PathPilot (p.8), Haas (p.366) and FANUC (D74F-0210-PB11/02.1 p.139), and with a negative time on LinuxCNC, PathPilot, Haas (0.001 to 1000 s, Workbook p.32) and Centroid (0.01 to 327.67 s, p.244). Centroid with no time is right (0.01 s, p.244), and with a P its X is not read (p.244). A time of zero or outside the range on Haas and Centroid, a negative time on FANUC, Mach3, Mach4, Mazak and SINUMERIK, and no time on Mazak and SINUMERIK, are warnings: no fact says what the control does. Grbl, grblHAL, Okuma, and Mach with no time, were errors already.

The JSON report gets no new field. `run.cut_with_spindle_off` counts the errors only. Two rule names are new: `spindle-unsure` and `dwell`; the second was on Okuma only.

**Why.** Each case gave PASS with no message. A cutter that is fed into metal with a still spindle breaks.

**Dropped.**

- An error for M6 on every control, as the thread checks have it (#16): grblHAL can start the spindle again, and for the others there is no fact. A warning is not silent, and gives no false error.
- An error for a program with no S on every control: a speed set before the program can be right on LinuxCNC, Mach and others.
- Reading LinuxCNC's `TOOL_CHANGE_WITH_SPINDLE_ON` (p.606): the setting is not in the program, so the default is taken, as in #16.

**Cost to change.** A new fact moves a control from one column to another: one line in `change_stops`, `program_stop_stops` or `needs_speed` in `src/spindle.rs`, or in `src/dwell.rs`.
