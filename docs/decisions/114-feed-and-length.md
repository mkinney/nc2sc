## #114 - A cut with no feed, a cut after the tool length offset is cancelled, and an H that is not the tool number

The first part of #114 (the Okuma forms) is in [112-codes-in-one-block.md](112-codes-in-one-block.md). All facts here are in `data/ncfacts`, by PDF page.

**Decided.** As for the spindle ([106-spindle-stopped.md](106-spindle-stopped.md)): an error where a fact of the control says so, a warning where no fact says it.

**1. A feed move with no feed** (`feed-unset`), once for each of three reasons:

| Reason | Error | Warning |
|---|---|---|
| No F in the program so far | G1 to G3 on LinuxCNC (p.932, p.933) and PathPilot (KB 1100MX p.5); G1 to G3 and the cycles on FANUC (alarm PS0011, B-64697EN/01 p.410) | Haas, Centroid, Mazak, Mach3, Mach4, Okuma, SINUMERIK, and the cycles on LinuxCNC and PathPilot |
| F0, or an F below 0 | the same | the same |
| No F since G93, G94 or G95 changed the feed mode | G1 to G3 on LinuxCNC (p.975) and PathPilot (KB 1100MX p.15) | the others, FANUC too |

- On Haas it is a warning although there is no feed at power-on: an F from before the program is kept (Mill Programming Workbook 2015 p.24).
- Not reported here: Grbl and grblHAL, which refuse the block already; a block in G93 with no F, which is `inverse-time`; a tapping feed, which is the pitch times S.
- An F beside G4 is the feed, but on Okuma (P200M p.53) and SINUMERIK (p.369), where it is the time of the dwell: no fact of the others gives G4 an F.

**2. A cut after the tool length offset is cancelled** (`length-cancelled`). The simulation takes the length of each tool as in force. After G49, or H0 where a fact says that it cancels (FANUC, Haas, Centroid, Mach3, Mazak, Okuma), that is not true.

- **An error** when a Z in G90 was given since the cancel, for the tool that had the offset: that number is now one of the spindle and not of the tip, so the tool is lower than shown by its length.
- **A warning** for a cut with no such Z: the tool may still be where it was. FANUC can move Z at the G49 (D74F-0210-PB11/02.1 p.160). A warning too for another tool that is loaded after the cancel and takes no offset, because it may have no length.
- **An H alone after H0** takes its offset again on FANUC and Centroid, with no finding: H0 is an offset number of zero, and G43 stays on until another code of its group (FANUC B-64694EN-2/01 p.114, and B-64697EN/01 p.289, where an H block sets the offset; Centroid p.193). On Haas, Mazak and Mach3 no fact says if G43 stays on after H0, so a cut there is the warning. After G49 a new G43 is needed on all of them.
- **Okuma** has G53 and G56 in place of G49 and G43. A move of Z after G53 was an error already (`tool-length`); a cut in X and Y is now the warning.
- **No finding** for a program that never takes an offset (tools set by hand), for rapids, and for Grbl, which has no G43. SINUMERIK has D, and refuses another D already.

**3. An H that is not the tool number** (`length-offset-number`) is a note, once: `T1` with `G43 H2`, on Okuma `G56 H2`. It can be intended, so it changes no verdict.

**Why.** Each case gave PASS with no message. With no feed the control stops, or cuts with a feed from an earlier program. A Z after G49 can drive the tool into the part by its whole length.

**Dropped.**

- An error for a missing F on every control: a feed set before the program can be right where no fact says otherwise.
- An error for each cut after G49: a program that lifts the tool, cancels and goes on with a tool of no length can be right.
- To simulate the change of Z at G49: the length in the control is not known.
- H0 as a cancel on LinuxCNC, where it is the offset of the tool in the spindle (p.952), and on PathPilot, Mach4 and grblHAL, where no fact says it. There a G43 H0 gives no finding.

**Not covered** (#154). No finding: for a tool without an offset when another tool has one and nothing cancels it between them; for `G43 H0` on PathPilot, Mach4 and grblHAL; for a `G43` with no H, which counts as an offset taken also where a fact says that the offset is zero (Mach3 p.127; Centroid after an H0, p.193); for a cut after G28, G30 or G53 on FANUC, which clear the offset of the axis they move (B-64694EN-2/01 p.119).

**Cost to change.** A new fact moves a control from a warning to an error in `page` in `src/feed_unset.rs`, or adds it to `zero_cancels` in `src/length_cancel.rs`. The tests are in `tests/feed_and_length.rs`.
