## #207 - The height of the tool at each turn of A

A turned while the tool was at machine zero, 4 mm inside the circle that the bar sweeps, and the run said PASS. The height was "above the stock", as everywhere after G53, and the turn was passed over.

**Decided.** For each turn of A the run works out how high the tip is, from where the program got its Z. There are three results: judged and clear, the error `a-turns-low`, or the warning `a-turn-not-judged`. There is no fourth.

| Z at the turn is from | Height |
|---|---|
| A number of the program, with the length offset of the tool in the spindle | The number |
| `G53` | Machine position less the zero of the work offset less the length of the tool, from `--travel`, `--work-offset` and `--tool-length`. One of them missing: not known. The position is in the unit of the program |
| `G28` on Haas, and a tool change there to another tool | Machine zero (96-8210 p.371 and p.245, Workbook p.55 and p.125), then as `G53` |
| `G28` on the others, `G30` on all | Not known: the position is in the control (LinuxCNC p.945 and p.946; PathPilot KB 1100MX p.9; Centroid p.246 and p.247; Mach3 p.124) |
| A tool change on the others, one with A in its block on all, and the start of the program | Not known |
| A number written with no length offset, in a program that takes one somewhere, or with a second tool | The number less the length of the tool, when the program takes an offset and `--tool-length` gives the length; else not known |
| A number written with the offset of another tool | Not known. An H that is the number of no tool of the program is taken as right, as before (`length-offset-number`) |
| A number, and the length offset changed after it | LinuxCNC and PathPilot: the number, because G43 and G49 move nothing (LinuxCNC p.900). On FANUC they can (D74F-0210-PB11/02.1 p.159 and p.160), and for the others no fact says it: the lower of the two heights must be clear, else not known |
| A number after `G28`, `G30` or `G53` of Z on FANUC with no new G43 | The offset can be gone (B-64694EN-2/01 p.119): as the line above |
| A number written before the program names its first work offset | Not known |

- **Every point of the block counts**: the start, the end, and the point that a `G28` or `G30` goes through. `G28 Z5. A0.` turns A at Z5.
- **What is known is enough for an error.** One low end of the block is an error also when the other end is not known.
- **A height that is not known is no warning when it does not matter**: the tool, its holder and the spindle nose are past the end of the bar, or beside it. All three must be given for that.
- **A tool with no shape** is judged by its tip only: over all that turns it is clear, anywhere else it is not judged.
- **The result line** of the brief output says `PASS, BUT the room at 2 of 5 turns of A was not judged`. The run still passes and the exit code is 0.
- **The JSON report** gets `bar.turns` and `bar.turns_not_judged`. Every turn that is in no `a-turn-not-judged` warning was judged.

**Why a warning and not an error.** A right program often turns A at machine zero, and without the numbers of the machine nothing shows that it is wrong. An error would make each of them fail. A note was what let this one through.

**Dropped.**

- To take G28 as machine zero on LinuxCNC and PathPilot: it is so only while no one has stored another place.
- To take the top of `--travel` as the height after a tool change: a change can leave Z anywhere.
- An error when a program has no G43 at all: tools that are set by hand are common on small mills, and [#114](114-feed-and-length.md) leaves such a program alone. Only its first tool is taken so here.

**Limits.** Setting 296 of Haas can turn A at each tool change; it is taken to be off, and that stays a note (`a-tool-change`). The heights are used for the turns only: a rapid after `G53` is still taken to be above the bar (`assume-high`).

**Cost to change.** Where an axis position is from is in `src/rotary/source.rs`, with the pages; what follows from it is in `src/rotary/height.rs`. A new fact is one more case there. The tests are in `tests/indexed_heights.rs`.
