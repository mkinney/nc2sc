## #205 - Functions in macro formulas on FANUC and Haas

The first step of #205, after [202-macro-control-flow.md](202-macro-control-flow.md).

**Decided.** The functions that a page-checked fact names are worked out: on FANUC SIN, COS, TAN, ASIN, ACOS, ATAN, SQRT, ABS, LN, EXP, ROUND, FIX and FUP (B-63944EN/02 p.445 to p.448), on Haas the same without LN, EXP and FUP (96-8210 p.331). Angles are in degrees on both. What no page settles is a `macro` error:

| Question | Choice |
|---|---|
| ASIN of a negative value | An error. On FANUC a parameter decides between 270 to 360 and -90 to 0 degrees (p.446). For Haas no fact gives the range |
| ACOS and ATAN of a negative value | FANUC: 0 to 180, and -90 to 90 (p.446, p.447). Haas: an error, no fact gives the range |
| `ATAN[a]/[b]` | FANUC: the angle of two sides. A parameter decides between 0 to 360 and -180 to 180 (p.446); the two are the same when `a` is not negative, else it is an error. Haas: an error. Its fact names this form as the one of FANUC, and does not say what a `/` there does |
| `ATAN[a]/2` | An error on both: FANUC reads a second value there (p.447). `[ATAN[a]]/2` divides |
| FIX and FUP of a whole number | Worked out, with the warning `macro-rounding`. FANUC says that the rounding of the control can make FIX give one less (p.450), Haas that a 7 may be 6.999999 (p.301). An error would refuse most programs that count their passes. Each such line has its own warning, because the doubt and the remedy are those of the line; a line that a loop or a call runs many times has one ([#229](https://github.com/mkinney/nc2sc/issues/229)) |
| A comparison of two equal values, one of them from a function | Followed, with the warning `macro-rounding`, once for each line. FANUC names the rounding of the control for EQ too (p.450). With SQRT, SIN, ATAN and the others, a value that is exactly 2 here can be a little less or more there, and then each of the six comparisons can go the other way. The doubt goes with the value: through a formula, a variable and a G65. FIX, FUP and ROUND give a whole number and end it. Counts and lengths as written have no warning, or each loop would have one. Values that are nearly equal are an error, as before (#202) |
| FIX, FUP and ROUND within 0.000001 of a step, and not on it | An error: here the computer itself shows that the value is not exact. For a value above 1 the distance grows with it |
| ROUND of a half | An error. Haas rounds a half up (p.332), but the same doubt holds there, and for FANUC and for a half below zero no fact says it |
| ROUND in a word, or in the value of a G65 | An error. It goes to the step of the address there (FANUC p.447, Haas p.332), which is a setting on FANUC. Without the ROUND the word is rounded in the same way |
| Short names | Those that a fact names: SQR, ATN, RND, RO and FI, FANUC only (p.445 to p.448). It says that "most" functions have one of two letters, not which |
| EXP | Up to 110: a FANUC set to short numbers takes no more (p.451) |
| `ATAN[a]/[b]` after THEN | Read on FANUC, as in a setting alone on its line. Any other `/` outside brackets stays an error there |
| Brackets | Those of a function count as a level, at most 5 on FANUC (p.449) |
| `ATAN[a,b]` | An error. FANUC gives this form too (p.446); it is not read yet, and `ATAN[a]/[b]` says the same |
| A minus sign before a function | An error. Haas gives the sign before a variable and a bracket in the word of a block (p.330), and among the operators of a formula (p.334), with no word on a function. For FANUC no fact gives it. `[0-SIN[#1]]` is read on both |

**Sources.** The FANUC claims are those of CamCraftLabs `fanuc-macro-b`, the Haas ones are in `data/ncfacts`, by PDF page. The manuals themselves were not opened for this change. No probing macro was read or used.

**Not done, and still an error:** MOD, AND, OR and XOR, POW, ADP, BIN and BCD, and functions on LinuxCNC, PathPilot and Centroid. They have facts too, but each has its own form of ATAN and FIX to check.

**Cost to change.** One row in the table of a control, in `src/functions.rs`.
