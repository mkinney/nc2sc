## #35 - A coordinate more than 1 km from zero is an error

**Decided.** A move that ends more than 1,000,000 mm from zero in X, Y or Z is the error `out-of-range`, so the run cannot pass. That axis is then not known. An arc that leaves the range is the error `arc`. The sweep cuts only the part of a move that can reach the stock.

**Why.** A few digits in a program hung the run: the sweep took one step for each tool radius of a move, also far outside the stock. The limit is a bound of the simulation, not of a control. It is far above what a control takes: the Haas limit is +/-39300 mm (Haas Mill Programming Workbook, 2015, PDF p. 50, in `data/ncfacts/haas-ngc-mill.jsonl`). So it refuses no program that a machine could run.

A move inside the range costs no more steps than the stock and the tool are wide, so a cap on the steps is not needed.

**Dropped.** Each control's own displacement limit: ncfacts does not have it for all five controls. The travel of the machine is #18.

**Cost to change.** One number, `MAX_COORD_MM` in `src/motion.rs`, and the README line.
