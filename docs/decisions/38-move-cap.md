## #38 - A program has at most 4,000,000 moves

**Decided.** gcode-sim keeps at most 4,000,000 moves (an arc is one move for each chord). One more is the error `too-many-moves`: the program is not simulated from that line on, so the run cannot pass.

**Why.** All moves are kept in memory until the sweep, about 100 bytes each, and an arc line can make 100,000 of them. A program of 6 kB took 2.7 GB. The cap holds the moves to about 400 MB. It is a bound of the simulation, not of a control.

**Dropped.** To sweep each move as it is made and keep none: it needs no cap, but the interpreter and the sweep are two steps in the API and the demos read the moves. #19 (the plugin's memory and time limits) can choose that, or a lower cap.

**Since #19.** With more than 250,000 moves, a run of the command line hands each to the simulation and keeps none ([19-stream-moves.md](19-stream-moves.md)). The cap stays the same: it bounds the time, and the memory of the runs that still keep a list (`--rebuild`, a bar).

**Since #221.** The page and the plugin have a cap of their own, 1,000,000 moves ([221-long-programs.md](221-long-programs.md)).

**Cost to change.** One number, `MAX_MOVES` in `src/limits.rs`, and the README line.
