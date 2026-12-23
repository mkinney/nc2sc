## #3 - The Grbl v1.1 and grblHAL dialects

**Decided.** Two more controls, `--control grbl` and `--control grblhal`. The page numbers are those of the claims in `data/ncfacts/grbl.jsonl` (Grbl v1.1 wiki) and `data/ncfacts/grblhal.jsonl` (grblHAL documentation).

| Rule | Grbl v1.1 | grblHAL |
|---|---|---|
| I/J/K | incremental only; G91.1 is accepted, G90.1 is an error (p.2) | G90.1 and G91.1 (p.2, p.25) |
| Canned cycles | none: each is an error | G73, G81, G82, G83, G85, G86 and G89 (p.12, p.13); G98 returns to the Z before the cycle (p.15) |
| Tool change | none: M6 is an error | M6 changes to the tool of T (p.17) |
| Codes | a closed list; a block with another code or word letter is one error and is not run | a code that is not interpreted is an error, and so is one that no claim gives to a mill without a plugin (`not-on-control`: M999, G54.9, G97, M42) |
| Words of a cycle | - | Z and R, with Q for G73 and G83 and P for G82 and G89 (p.12); the same cycle keeps them, another cycle code needs its own |
| G53 | needs G0 or G1 in force (p.27) | needs G0 or G1 and an axis word in its block (p.11) |
| Motion mode at the start | G0 (p.2) | none: no claim gives one |
| G5.1, M72 | not on the control | a spline (p.5) and a restore of the modes (p.21): errors |
| Invalid block | one error (`block-refused`), and nothing of the block runs, not even its unit or its modes (p.25, p.27) | the same for the faults named below; an arc that cannot be made is an error, as on the other controls |
| G80 | leaves no motion mode in force (p.27) | goes back to G1 (p.13); axis words in its own block are an error, because no claim says if they move the tool |
| G43.1 | sets the tool length offset and moves nothing; an offset that is not zero is an error | the same, also for the axis words of G43.2, G10, G51 and G92 |
| G41, G42 | not on the control (p.2) | an error (`cutter-comp`), and the path is simulated as programmed: they need a plugin (p.9), so the offset of [#1](1-cutter-comp.md) is not applied |
| Arc radius check | 0.5 mm, or 0.005 mm and 0.1 % of the radius | the same |

- **The tool on Grbl.** The first T names the tool that is in the spindle for the whole program, also for the moves before it. Without a T it is tool 0, so `--tools` can give it as `0 flat 6`. A second, different T is an error, and the first tool cuts on.
- **M6 on Grbl** is an error, but the tool is taken as changed, so the report still shows the cut. Nothing else of its block runs.
- **An invalid block on Grbl** has two codes of one modal group, two codes that take the axis words, an axis or centre word that is missing or that nothing uses, a word twice, a malformed or negative number, no feed rate for a feed move, an axis that is not there, a macro, or an arc that cannot be made.
- **An invalid block on grblHAL** (`block-refused`) has two codes of one modal group (p.2), a word twice, no feed rate for G1, G2 or G3 (p.2, p.3), or a code without a word that it needs: P for G4 (p.4), M56 and M62 to M65 (p.19), P or E for M66, with L0 for E and a Q for an L above zero (p.20), E and Q for M67 and M68 (p.20). So does a value that the word cannot have: P of M56 other than 0 or 1 (p.19), L of M66 other than 0 to 4 (p.20), a dwell time below zero, and a pin number that is not a whole number from zero up. So does R or P of an arc in a block with no end and no centre word (`G2 R5`, or `R5` alone while G2 is in force), when no other code there takes the P.
- **On grblHAL these are errors too:** G74, G76, G84, G87 and G88, an L other than 1 in a cycle, also in a block that drills no hole, R, Q or P in such a block when no other code there takes it, a cycle code in one block with a code that takes its axis words (an offset such as G43.1, p.10, or G28 and G30, p.8), and P on an arc.
- **Text with no address letter** (`123`) is an error on both controls, also alone in its block (`word-format`).

**Why.**

- *G81 and M6 on Grbl.* ncfacts names neither. The list of supported codes in the README of [gnea/grbl](https://github.com/gnea/grbl) has G80 as its only code of the cycle kind and says that most canned cycles are not supported; its program flow codes are M0, M1, M2 and M30, with no M6. A code outside the list is error 20 (p.27), and a block with an error is not run at all (p.25). To accept them would pass a program that the machine stops on.
- *The tool on Grbl.* A move with no tool is an error in gcode-sim, so without this rule no correct Grbl program could pass. T is only the active tool number there, 0 after a reset (p.2): it moves and changes nothing. A program with two tools and no M6 would cut both operations with the first one.
- *Invalid blocks on Grbl.* A block with any error is discarded whole (p.25). A simulator that runs a part of it shows a cut that the machine does not make, or moves on in the wrong unit. The modal groups and one word per letter are those of RS274NGC v3; G49 beside a motion code is refused too, which can only refuse more.
- *Invalid blocks on grblHAL.* After an error the control reports it again for the blocks that follow, until it is cleared (p.2), so a run past such a block would show a cut that the machine does not make. One code of a group and one word of a letter in a block are rules of RS274NGC v3, as is M48 in the group of M49; no claim gives them for grblHAL itself, whose new codes generally follow LinuxCNC (p.1). For a cycle no claim says that an F is needed, so a cycle with none is not an error. The error for R or P of an arc with no end is our choice too: no claim says that grblHAL refuses such a block, but without the error the arc would be left out of a run that passes.
- *G43.1.* Its axis words are the offset (Grbl p.2, grblHAL p.10). The program does not say how the offset fits the work zero, so later moves may be shifted: an error, as for G92 and G10. Such a block under a kept cycle on grblHAL does not run the cycle, so it does not count for the shapeless-tool error of [#63](63-cycle-no-move.md).
- *The arc radius check.* The documents say only that an impossible arc is an error (Grbl p.27); no fact gives a number. The limits are LinuxCNC's, and are gcode-sim's own choice; the report's list of sources says so.
- *The grblHAL errors.* G76 is a lathe threading cycle there (p.12, p.13). No fact says what G74, G84, G87 and G88 do. The document itself is not sure of L (p.12). P on an arc is a number of full turns (p.4), and no fact says if the arc itself counts as one.

**Dropped.**

- Grbl's cycles run with a warning: a wrong pass.
- No arc radius check, as on FANUC: an arc whose end is far off its circle would pass.
- Grbl's chord error for arcs (`$12`, p.14): a machine setting that the program does not hold.

**Cost to change.** The lists `GRBL_G` and `GRBL_M` and the two dialects in `src/grbl.rs`, the block checks in `src/grbl_block.rs`, the grblHAL checks in `src/grblhal.rs` and `src/grblhal_block.rs`, `Dialect::runs_cycle` for a grblHAL cycle, and `tests/grbl.rs`, `tests/grbl_blocks.rs`, `tests/grblhal.rs` and `tests/grblhal_blocks.rs`. A fact that gives a number for the arc check, or the meaning of P or L, changes one line each.
