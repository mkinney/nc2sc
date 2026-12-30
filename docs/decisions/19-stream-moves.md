## #19 - The simulation takes each move as it is made

**Decided.** A run of the command line keeps no list of the moves of a program with more than 250,000 (`KEPT_MOVES`). The interpreter hands each move over (`src/moves.rs`), and the simulation cuts with it at once.

- The program is read once for what only its end settles: the tools of its comments, its threads, whether it has an end, and the first tool on Grbl. Up to 250,000 moves stay in memory from that reading, about 26 MB. With one more, all are let go, and the program is read again for each walk over the moves: the cut, the operations and the cycle time.
- `Moves` is one source for both ways, a list or a program that is read again. The cut, the checks, the operations and the time have one code for both, so they cannot drift apart.
- Moves are handed over at the start of the next block, and when another line makes one. What looks back at a move (a tapped hole, an arc, a bore) looks at its own block only.
- Still with a list: `--rebuild`, which goes back and forth in the moves, `--bar`, the library's `run`, and the converter of the web page and the plugin, which shows the path. Its cap of 250,000 moves is about 26 MB, inside the 128 MiB of the plugin.
- The stated limit for a program that is read again is 16 bytes for each move, beside the program text and the grid. `tests/streamed_memory.rs` counts every allocation and fails above it.

**Why.** A program of 3D surfacing has many short moves, and a kept move is about 100 bytes, more while the list grows. Measured with our own generated surface, a 6 mm ball on a grid of 0.5 mm, in a release build (the program text is not in the numbers):

| Moves | Program text | With the list | Handed over |
|---|---|---|---|
| 100,000 | 3.3 MB | 23.6 MB, 1.57 s | 0.2 MB, 1.52 s |
| 250,000 | 8.2 MB | 47.2 MB, 3.12 s | 0.4 MB, 3.15 s |
| 1,000,000 | 32.9 MB | 188.8 MB, 12.06 s | 1.2 MB, 11.82 s |

In that table the program is read twice. The command line reads it four times (also for the operations and the time). Measured there, on the same grid: 500,000 moves took 88 MB before and 51 MB now (16 MB of each is the program text), and 13 s of processor time, not 7 s. So a long program costs about 6 s more for each 500,000 moves, whatever the grid. A program of 200,000 moves takes the time and the memory that it took.

The numbers of the table can be made again with `cargo test --release --test streamed_memory -- --ignored --nocapture`. `tests/streamed.rs` compares both ways on every control: the stock to the last bit, the report, the operations and the time.

**Since #221.** The operations and the time are made in the walk of the cut, so the command line reads a long program twice, and the page and the plugin keep no list of its moves either ([221-long-programs.md](221-long-programs.md)). What is said above of four readings, and below of these two, is how it was.

**Dropped.**

- To cut in the first reading: the tools of a comment, the threads and the end of the program are known only when all of it is read, so the checks would need a second code for what comes late.
- To keep no move of a short program either: each would take up to twice the time, to save memory that nobody misses.
- To make the table of times in the walk of the cut, so that a long program is read fewer times: the operations must be known first. It can come later, inside `operations.rs` and `cycle_time.rs`.
- A higher cap on the moves. 4,000,000 moves already take long to cut with a large tool, so the cap also bounds the time.
- To hand the moves over in the web page and the plugin: the shown path and its spacing need the moves, and their memory is not what limits them.

**Cost to change.** A look-back over more than one block must keep those moves: `hand_over` in `src/moves.rs` is the one place that lets them go. A new step that walks over the moves takes a `Moves`, and costs one more reading of the program.
