## #221 - Long programs: fewer readings, and 1,000,000 moves in the page and the plugin

**Decided.**

- **The operations and the cycle time are made in the walk of the cut.** `sim::After` sees each move with what it met, and `Splitter` (`src/operations.rs`) and `Table` (`src/cycle_time.rs`) take the moves one at a time. A program of more than 250,000 moves (`KEPT_MOVES`) is read twice on the command line, not four times: for what its end settles, and for the cut. On Grbl with `--travel` it is read three times, not eight: the tool in the spindle is looked for once. A program with G93 is read one more time, because the first move of a block needs the length of them all.
- **The page and the plugin keep no moves of a long program either, and take 1,000,000 moves** (`MAX_MOVES` in `convert/src/limits.rs`, 250,000 before). One more is the error `too-many-moves`, as before. The text limit stays 16 MiB, so many programs reach that first.
- **The shown path is made in two walks:** its pieces are measured in the walk of the cut, and then only the points that are shown are made. The design is the same as before, to the last byte.
- The limit of the work of a cut (3 x 10^12 units, [174-outputs-and-limits.md](174-outputs-and-limits.md)) is unchanged. It bounds the time, whatever the number of moves, and Cancel works during the cut.

**Why.** Measured in a release build on one computer, with programs that we generate:

| Command line, 0.5 mm grid | Before | Now |
|---|---|---|
| 500,000 moves of a 6 mm ball, Haas: processor time | 6.96 s | 4.91 s |
| 300,000 moves, Grbl with `--travel` | 6.59 s | 3.62 s |

The memory is the same (49 and 43 MiB), and so are the JSON reports.

| Converter, 0.1 mm grid | Moves | Text | Most memory beside the text | Time |
|---|---|---|---|---|
| short strokes of a drill (`plugin/ci/pecks.sh`) | 1,000,000 | 10.4 MiB | 45 MiB | 5.4 s |
| G93, an F of its own for each move | 999,999 | 8.2 MiB | 101 MiB | 7.1 s |

The first number is that of the 250,000 moves that are kept until there is one more. The second is the most that we expect for a move. The page and the plugin run WebAssembly, which is slower. CI allows 256 MiB for the import of the first program in SolidCraft.

For programs of at most 250,000 moves the design, the report and the STL were compared with those of the version before: 106 runs (each example and each program of the plugin's tests on three controls, with and without a tool table, and four long ones), all the same. 47 of them were refused, with the same text.

**What it can pass.** Nothing new: every check sees every move, as before. A program of 250,001 to 1,000,000 moves was an error in the page and the plugin, and is now judged as on the command line.

**Dropped.**

- To make the operations in the first reading: the calls of subprograms and the tool of the first moves on Grbl are settled only at the end of it, and the walk of the cut costs nothing more.
- The 4,000,000 moves of the command line for the page and the plugin: at 16 MiB of text few programs have more than 1,000,000, and those that do make them in loops or arcs.
- To keep the text of the program in the page, for its view: the vertices of the path are made with the conversion, and are smaller than the moves were.

**Cost to change.** One number, and `plugin/ci/pecks.sh` with its case and the lines in `docs/web-page.md` and `plugin/README.md`. A new step that needs every move takes it from `sim::After`; one that needs what comes later takes a `Moves`, and costs one more reading.
