## #10 - Macro variables, first step: arithmetic

**Decided.** LinuxCNC, PathPilot, FANUC, Haas and Centroid programs may set numbered variables and use them, or a formula in brackets with `+ - * /`, as the value of a word. The block is run with the values written out, by the same reader as every other block. What is read on which control is in [usage.md](../usage.md#macro-variables); the manual pages are in `src/variables.rs` and in each report. What no page gives is a `macro` error:

| Question | Choice |
|---|---|
| A variable with no value | An error on every control, as the issue asks. LinuxCNC takes 0 (LinuxCNC Documentation (PDF) p.911), Centroid starts #100 to #149 at 0 (Operators Manual p.197), FANUC and Haas leave the word out (B-63944EN/02 p.386, 96-8210 p.330): each can hide a wrong number |
| A statement that is not run | Its variable has no value afterwards, never its old one. When it is not clear which one it sets, all have none |
| The order of the operators | `* /` before `+ -` is on a page for LinuxCNC (p.919), PathPilot (Programming - 1100MX p.25) and FANUC (p.449), equal operators from the left only for LinuxCNC (p.919) and PathPilot (p.25). Elsewhere a formula whose value depends on it needs brackets |
| Operators outside brackets (`#1=#2+1`) | FANUC only: its page writes the operators that way (p.445). There `/` may also skip the rest of the block (p.509), so `/` needs brackets |
| A minus sign before a variable (`X-#1`) | Haas only (p.330). For FANUC no page was at hand, though such programs are common |
| `#1=10`, then `X#1` | 10 mm or 10 inch. FANUC says so (p.385, p.445). Haas has no such sentence, but its pages count a whole number as it is (`#599=[#599-1]` p.385, 7 is 7.000 p.301) |
| Rounding in a word | Haas: 3 decimals in mm, 4 in inch (p.330). FANUC rounds to the smallest unit (p.385), which is a setting: taken as the same, with a warning. In G91 the difference adds up, so it is not left out. The R of a G68 is an angle: 0.001 degree, in inch too (Haas p.332 and p.397, FANUC B-64694EN-2/01 p.199) |
| The angle Y under G16 (FANUC) | An error when the value has more than 3 decimals. The pages say that the second axis is the angle (B-64694EN-2/01 p.32, p.33), none its step. Rounded as a length in inch, 30.0006 stayed as it is, and a program passed the travel check that fails with 30.001. With 3 decimals or fewer the question does not arise |
| An `o100 call` | Sets #1 to #30, and the caller's own come back at the end (O Codes, Subroutines; PathPilot CNC Programming Subroutines Reference p.1). One that the call does not give: the two LinuxCNC pages disagree (0, or the caller's value), so it has no value. One that the call gives and that is not known is an error at the call, used or not |
| The value of `endsub [..]` and `return [..]` | It must be known, else an error, as at the call. Nothing can read it yet: it goes to a parameter with a name |
| M98 and M97 | The local variables are shared: FANUC p.464, Haas p.308, Centroid p.233, LinuxCNC O Codes, Fanuc-Style Programs. For PathPilot no page says it, so they have no value in and after the call, nor in the next run of an M98 with `L` |
| G, M, N, O, P, L from a variable, and K in a FANUC cycle | An error: they decide what a block is or how often it runs. The calls of a program are also found before it runs, without values |
| F of zero or less, S below zero, from a variable | An error. Written out they give no message yet, and before this change the line with the variable was an error |
| `/#1=5` and `/2 #1=5` | An error: a switch of the control decides if the variable is set |
| `#`, `[` or `=` in text that the lexer drops, after a number or a sign with no letter (`2 #1=5`) | An error, and no variable has a value afterwards. The lexer gives such a line no words, so it would pass in silence and the old value would be cut |
| FANUC #150 to #199 and #550 to #999 | Read, with a warning: only a control with the 600-variable option has them (p.384) |
| Haas #147 to #199 | Read, with a warning: they are for probe values when the probe option is installed (p.309) |
| A comment before an assignment | Read on LinuxCNC, where comments and settings may stand in any order (p.909, p.921). An error on the others: no page was read for them |
| Two statements in a line, or one with other words | An error. On LinuxCNC a value set in a line holds only after it, and no page was read for the others |

FANUC pages are PDF pages of B-63944EN/02 (30i/31i/32i), from the facts of CamCraftLabs `fanuc-macro-b` that the issue names. The LinuxCNC pages on parameters, formulas and O codes were also read on linuxcnc.org. The FANUC, Haas, Centroid and PathPilot manuals could not be opened for this change: their rules are only what the page-checked facts say.

**Why.** Family-of-parts programs could not be checked at all. A wrong value would move the tool to a wrong place with no sign of it, so each doubt is an error, and the message says how to write the line without it.

**Limits.** Nothing here can repeat a block, so a program is no longer than before: the limits of moves (#38) and of the lines in subprograms (#9) hold. Brackets go at most 20 deep, 5 on FANUC (p.449).

**Changed since** by [160-macro-places.md](160-macro-places.md): the Haas numbers, `O50 #1=2.`, a comment before an assignment, and a call with `/` that sets a variable; by [195-switch-values.md](195-switch-values.md): `/#1=5`; by [10-macro-calls.md](10-macro-calls.md): G65; and by [202-macro-control-flow.md](202-macro-control-flow.md): IF, WHILE and GOTO.

**Known limits,** all listed in #10: IF, WHILE, GOTO, G65, functions and system variables are errors. So are `X-#1` and a formula in an unclear order where no page is named above, a block skip with a number (`/2`), and the Haas numbers #800 to #999 and #10000 to #10999, which its manual has for free use (96-8210 p.308, p.309, p.314). An `O50 #1=2.` on one line is not found by an `M98 P50`, an error too. A call with `/` that sets a variable is run with a warning (`block-skip`): the values with the switch on are not checked.

**Dropped.** Taking the arithmetic rules of one control for all. Mach3, Mach4 and grblHAL: their facts have variables too, but on grblHAL they are a build option (p.28), and each needs its own check of what its other rules do with a computed word; they stay errors.

**Cost to change.** One row for each control in `rules` (`src/variables.rs`); a page that settles one of the questions turns one field on. G65 needs its arguments and a level of variables for each call; IF, WHILE and GOTO need a bound on the lines that run.
