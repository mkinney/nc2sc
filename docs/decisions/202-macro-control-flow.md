## #202 - IF, WHILE and GOTO on FANUC and Haas

The step after [10-macro-variables.md](10-macro-variables.md) and [10-macro-calls.md](10-macro-calls.md).

**Decided.** On FANUC and Haas, `GOTO n`, `IF [..] GOTO n`, `IF [..] THEN #1=..`, `WHILE [..] DOn` with `ENDn`, and a `DOn` alone are run with the values that the program sets. What no page gives is a `macro` error:

| Question | Choice |
|---|---|
| Where a GOTO goes | A block of the same program (Haas 96-8210 p.337) with the number as its first word (FANUC B-63944EN/02 p.456). Two blocks with the number are an error: the target is then not defined (p.456) |
| A jump into a loop | An error, out of one is run (FANUC p.458 and p.462, Haas p.341). The END line is part of its loop, so a jump to it from inside goes on with the next run |
| DO and END | The numbers 1 to 3, one of each at a time, and three levels (FANUC p.461 and p.462, Haas p.341). A pair must be in one program. One wrong pair refuses all jumps of the file, because the places of the others are then in doubt |
| A condition | Two values with EQ, NE, GT, GE, LT or LE (FANUC p.460, Haas p.333). No page at hand says how a comparison and `+ - * /` go together, so a formula needs its own brackets. AND, OR and XOR are not read |
| Values that are nearly the same | An error, when they differ by less than 1e-9 of their size. FANUC names this for EQ (p.450). It also decides if a loop with steps of 0.1 runs once more, which is one more cut |
| A variable with no value | An error, as everywhere else (#10) |
| THEN | Only the setting of a variable. Haas also runs G codes there and passes over all of it when the condition is false (p.340): the second is followed, but a jump after THEN is an error at each value (p.340). No page says it for FANUC, so there the text must have the form of a setting |
| `GOTO #1`, `GOTO [..]` | An error. Haas rounds the number (p.337), for FANUC no page says it, and the places are looked up before the run |
| Where a program ends | At the next `O` number. A line that may start a program in a form that is not read (`O2 IF ..`, `O2.`, `:2`, `<NAME>`) refuses all jumps of the file, because a GOTO could go into that program |
| A DO or END that is not read | It refuses all jumps, because a jump into that loop would not be seen |
| A `/` before the line | An error: the switch of the control decides the path |
| A comment before the statement | An error. A setting there has only a warning (#160), but a jump that is not run changes all that follows |
| GOTO with other words in the block (Haas p.337) | An error |
| A jump while G41 or G42 is on | An error, as for a call: how the control looks ahead over a jump is not known |

**After an error.** When a jump or loop is not followed, the lines are run in the order in which they stand, as before this change, so the report still has the other findings. No later jump is run and no variable has a value then: nothing is guessed. An `IF .. THEN` in doubt only takes the values away.

**No end.** A loop is stopped after a million jumps back, or as many as the most moves when that is less, at 64 MiB of lines run again, or at 4 million of such lines (blank lines take time too). That is an error, never a pass. The last bound holds for subprograms without a loop as well.

The cut of such a program is ended early too, after 2 x 10^9 units of work (`src/work.rs`) and not 10^13: it fails whatever the rest is, and a million runs of a loop can each cost as much as a whole program. The error is `too-much-work`, with its own text. Searches along a slope that cut nothing are counted here only, so the work of every other program stays as it was. Measured on one PC, release build, at 0.1 mm: endless loops of a face mill, of a ball nose on a slope, and of cuts at two or at 36 angles of a bar end in 4 to 15 s, much of it for the reading and the files; one that goes on to new angles takes 35 s. Before, the slow ones did not end within the 50 to 100 s that they were given.

**With a bar in an A axis** (#13). A turn in a loop is made and checked in each run of it, and one that is jumped over is not made. In G91 the turns of a loop add up. A line `/G0 A90.` is run, as with the switch off, with the warning `block-skip`; a value that depends on the switch is no angle and no condition. The work of a turn now grows with the number of angles, as its time does: before, it was about 1 for each column. An angle that has no room for its map leaves the map in use as it was.

A run has at most a million turns (#211), in a loop or not: one more is the error `too-large`, and nothing is cut after it. Each turn is kept with the places of the tool, so an endless loop of turns took up to 2.5 GB before. No program that could pass is known to need more: with a rapid, a plunge, a cut and a retract at each angle it would reach the most moves (4 million) first.

**After the end.** A part after the M30 or M99 that a GOTO ran is in the part. When a GOTO names it and this run did not come to it, that is the warning `after-end`; as an error, no program with such a branch could pass.

**What a pass means.** One way through the program was checked. The report has the note `macro-path`, because the lines that were jumped over are not read, also their comments about tools. Two things are looked for in every line, because they can change where a jump goes: text after a `;`, and on FANUC a comment with no closing bracket ([#204](204-second-block.md), #211).

**Sources.** The FANUC claims are those of CamCraftLabs `fanuc-macro-b`, the Haas ones are in `data/ncfacts`, by PDF page. The manuals themselves were not opened for this change. No probing macro was read or used.

**Dropped.** Running both ways of each condition: the number of ways doubles with each one. Centroid: its IF and GOTO have another form (mill manual p.236), and a parameter changes how a block number is found. The O-word conditions of LinuxCNC and PathPilot.

**Cost to change.** The form of a statement is in `src/flow.rs`, the places in `src/flow_index.rs`, the run in `src/flow_run.rs`.
