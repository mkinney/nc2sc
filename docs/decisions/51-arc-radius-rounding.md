## #51 - An arc exactly at the radius limit is not refused through float rounding

**Decided.** The arc radius check (`RadiusRule::refuses`, `src/dialect.rs`) subtracts a fixed rounding allowance from the difference of the two radii before it compares it with the limit. The allowance is a millionth of the limit (of `abs_mm`, the smallest limit of the rule): 2e-9 mm for Tormach in a metric program, 5.08e-9 mm in an inch one, 5e-9 mm for LinuxCNC. It does not depend on the arc's coordinates or centre. An arc whose centre or end is more than 1e6 mm from zero (the coordinate cap, #35) is an error and is not simulated (`src/motion.rs`). The limits do not change: 0.002 mm and 0.0002 in for Tormach (#45), LinuxCNC's as before.

**Why.** The rule is an error when the radii differ by *more than* the limit (Tormach UM10564 24R Operator's Manual, PDF p. 173). A program's decimals are not exact in binary, and they are scaled to mm, added up in incremental moves, offset to the centre and put through `hypot`, so a difference of exactly 0.0002 in came out a few units in the last place over 0.00508 mm, and the arc was refused (repro in #51).

The first version of this PR scaled the allowance with the arc's largest coordinate. The review of #52 found two faults: an arc centre has no bound, so a centre 1e12 mm away made the allowance larger than the limit and an arc 0.003 mm over the limit passed; and the allowance missed rounding carried over from earlier G91 moves (an arc from `X100.1` then `G91 X-100` was refused at exactly 0.002 mm). A fixed allowance cannot grow with the centre, and a centre past the cap is refused, so neither fault can happen again. The second review of #52 then found that the allowance is not the whole slack: see "What it does not cover".

**What it covers.** Measured against exact decimal arithmetic (200,000 random arcs with four-place decimals, start, end and centre anywhere within the 1e6 mm cap, G20 and G21): the worst float error of the radius difference of one arc was 7.2e-10 mm, under the 2e-9 mm allowance. Tests: arcs at the limit pass and arcs clearly over (0.0003 in, 0.003 mm) are refused, in inch and metric programs; arcs at the limit after incremental moves, including a chain of 24 moves out to X900000.0988 (inside the cap) and back, give no error at all (`tests/cutting.rs`; the chain fails on the code before this PR); the allowance is the same at a radius of 0.1 mm and of 999,999 mm (`src/dialect.rs`).

**What it does not cover.** The positions that the check is given are floats. After G91 moves they carry the rounding of every earlier sum, and nothing takes that off. So the total slack of the check is the fixed allowance plus the rounding carried into the arc's start, end and centre, and an arc over the limit by up to that total can pass. Its sizes, measured against exact decimal arithmetic with four-place increments:

| Chain | Carried rounding (mm) |
|---|---|
| The second #52 review: `X900002.003`, `G91`, 30 × `X-0.0001`, `X-900000`, then an arc 2.5e-9 mm over the limit (it passes) | 1.6e-9 |
| Random moves, positions 8e5 to 1e6 mm: 10 / 100 / 1,000 moves | 3.3e-10 / 1.0e-9 / 3.7e-9 |
| Random moves within 1 m of zero: 1,000 moves | 3.9e-12 |

The worst case for one move below 1e6 mm is half a float step of the sum plus half a float step of the increment, 1.75e-10 mm per move and axis, so it grows at most linearly with the number of incremental moves: 1.75e-7 mm after 1,000 moves at the cap. Every measured total (allowance plus carried rounding, under 6e-9 mm) is five orders of magnitude under 0.001 mm, and the linear worst case after 1,000 moves is more than three orders under it; 0.001 mm and 0.0001 in are the smallest programmable step of a Haas program (Haas Mill Operator's Manual 96-8210, Setting 9, PDF p. 508, via `data/ncfacts/haas-ngc-mill.jsonl`), and the smallest radius limit here is 0.002 mm. A difference this small cannot be written with the four decimals of such a step.

The other way round, rounding can also make the difference look larger than it is: then an arc at exactly the limit may be refused. That is on the safe side.

**Dropped.** An allowance that scales with the arc's coordinates (the first version): it grew without bound with the centre, and it missed rounding from earlier moves. Rounding the difference to the program's decimal places: the control's own arithmetic is not documented, and it would hide a real difference below that place. Exact decimal arithmetic: positions are floats once incremental moves are added, so it would need a second number type through the interpreter. Loosening the limit: the manual gives it.

**Cost to change.** One constant, `ALLOW_PER_LIMIT` in `src/dialect.rs`, the centre check in `src/motion.rs`, and their tests in `src/dialect.rs` and `tests/cutting.rs`.
