## #10 - Macro calls: G65 with letter values

The second half of the first step of #10, after [10-macro-variables.md](10-macro-variables.md).

**Decided.** On FANUC, Haas and Centroid a `G65 P` with letter values runs a macro of the same program, by the same call stack as M98 (#9). The words of the G65 line are values only and move nothing. What no page gives is an error at the call:

| Question | Choice |
|---|---|
| Which variable a letter sets | The same table on the three: FANUC B-63944EN/02 p.465, Haas 96-8210 p.304 and p.305, Centroid mill manual p.197 |
| Local variables | #1 to #33 of the macro are its own, and the caller's come back at the M99: FANUC p.471, Haas p.307, Centroid p.233 and p.234 |
| A letter that is not given | No value, so a use is an error. FANUC and Haas leave it empty (p.465, p.307), Centroid takes 0 (p.197): each can hide a forgotten letter |
| A number with no decimal point | FANUC scales it by the letter and by settings (p.467), Haas by the letter (p.306): an error. On Haas D, E, F, H, S and T stay whole (p.306), and are read. On Centroid the number is taken as written, as in every other word |
| More than one set of I, J and K, or another order | An error. The second set goes to #7 and on (FANUC p.466, Haas p.305, Centroid p.255), and on FANUC the order counts by a parameter (p.465) |
| M in the line on Haas | An error: it sets #13 (p.305), and an M code behind the G65 is also said to work (p.345) |
| A word before the G65 | An error. FANUC wants the G65 before the values (p.466), Haas gives an alarm for an M code before it (p.345), and no page says what a G code there does |
| The N of the line | A block number in digits only. An assignment, a variable or another number behind the N is an error: the call does not run it |
| L | FANUC 1 to 999999999 (p.465). Haas up to 9999, the four digits of its form (p.345). Centroid also L0, which skips the call (p.255) |
| The local variables in a repeat | Haas: they go on, the letters count for the first run only (p.307). FANUC and Centroid: no page was found. A variable that is the same in both readings is known, any other has no value |
| Rounding of a value | No page says if FANUC or Haas rounds a formula on its way into the macro. It is passed on as it is, with the warning `macro-rounding` when that is not what a word would keep |
| Levels | Those of M98 for all calls together: FANUC 5, Haas 9 (p.345), Centroid 20 (p.234). FANUC allows 5 macros and 10 subprograms (p.464), so a deep mix is refused that the control runs |
| Where the macro is | In the same program, as for M98. On Haas it is a program of its own (p.345), so the run has the warning `subprogram-file` |

**Why.** In-house hole and pocket macros could not be checked at all. A wrong value moves the tool to a wrong place with no sign of it, so each doubt is an error that says what to write.

**Sources.** The Haas and Centroid claims are in `data/ncfacts`, the FANUC ones in CamCraftLabs `fanuc-macro-b`, by PDF page. The manuals themselves were not opened for this change. No probing macro was read or used: a call of one is an error, because it is not in the file.

**Limits.** A repeat count can be large; the bounds on the moves (#38) and on the lines run in subprograms (#9) end such a run with an error.

**Dropped.** G65 on Mach3, Mach4, Mazak and grblHAL: variables are errors there. G66, and G and M codes that call a macro.

**Cost to change.** The letters and the checks are in `src/macro_call.rs`. A page on repeats changes `before_repeat` in `src/subprogram_skip.rs`.
