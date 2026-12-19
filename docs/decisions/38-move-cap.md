## #38 - A program has at most 4,000,000 moves

**Decided.** gcode-sim keeps at most 4,000,000 moves (an arc is one move for each chord). One more is the error `too-many-moves`: the program is not simulated from that line on, so the run cannot pass.

**Why.** All moves are kept in memory until the sweep, about 100 bytes each, and an arc line can make 100,000 of them. A program of 6 kB took 2.7 GB. The cap holds the moves to about 400 MB. It is a bound of the simulation, not of a control.

**Dropped.** To sweep each move as it is made and keep none: it needs no cap, but the interpreter and the sweep are two steps in the API and the demos read the moves. #19 (the plugin's memory and time limits) can choose that, or a lower cap.

**Cost to change.** One number, `MAX_MOVES` in `src/interp.rs`, and the README line.
