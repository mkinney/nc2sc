## #160 - Macro variables: a skipped call, more Haas numbers, settings beside an O number or after a comment, S below zero

What the reviews of #125 left open after [10-macro-variables.md](10-macro-variables.md). All facts are in `data/ncfacts`, by PDF page.

**Changed since** by [195-switch-values.md](195-switch-values.md): a variable that a call with `/` sets is known in the other lines with `/`.

**Decided.** As for the other checks: an error where a fact of the control says so, a warning where no fact says it.

| Case | Choice |
|---|---|
| A call with `/` that sets a variable (`/M98`, `/M97`, `/o9 call`) | The call is run, with the warning `block-skip` as before. A variable that has another value after it than before it is not known from there on: a use of it is a `macro` error, until the program sets it again. A variable that the call leaves as it was, or gives its old value back, keeps it |
| Haas #800 to #999 and #10000 to #10999 | Read. They are for free use (96-8210 p.308, p.309, p.314). #10100 to #10199 and #100 to #199 are the same variables (p.308), and so are #500 to #549, #600 to #699 and #800 to #999 and the numbers 10000 above them (p.309). The others have one name. #10147 to #10199 have the warning for probe values, as #147 to #199 |
| Haas #10550 to #10599 | An error, as #550 to #599 already are: the facts of the list on p.309 name each part of the range but this one, though p.314 gives the whole range as general purpose |
| `O50 #1=-2.` on FANUC, Haas and Centroid | The O number is found and the setting is run, with the warning `macro-place`: no fact says that a setting may stand there. The rules of an O number hold (found twice, run into, not called) |
| `O50 #1=-2.` on LinuxCNC and PathPilot | An error on that line. An O-word line has no other word (LinuxCNC p.989); M98 is taken the same way, as in #9 |
| `O50 G1 Z#1` | An error on that line, as before, and no longer "O50 is not in this program" |
| A comment before a setting (`(depth) #100=2.`) | Read. PathPilot has words, settings and comments after the N number (Programming - 1100MX p.1). Haas ignores text in round brackets (Workbook 2015 p.29, 96-8210 p.237). On FANUC and Centroid no fact says it, so the setting is run with the warning `macro-place`. On Centroid round brackets can also be part of a formula (p.195) |
| A written S below 0 | `speed-below-zero`, also when nothing is cut. An error on LinuxCNC (p.996), PathPilot (1100MX p.22) and Haas, where S is an unsigned number from 1 on (Workbook 2015 p.33); a warning on the others. Grbl refuses the block, as before. A cut with such an S was an error already (#106), and still is |

**Why.** The call passed with the depth of one position of the switch, and the machine cut the other one. The line `/#100=-5.` was an error already, and the call does the same. The refused forms are ordinary programs, and a refusal with a wrong reason sends the user to the wrong line.

**Dropped.**

- To run the program for both positions of the switch: each `/` doubles the paths (#116).
- An error for each `/` call that sets a variable: a subprogram with a counter of its own is right, when nothing reads the counter after it.
- To refuse a setting where no page has it: the value is then not known, and the whole program cannot be checked. The warning names the doubt and what to write.
- A public FANUC or Centroid manual for the two warnings: a search found none that could be opened and that says it.

**Limits.** What else a skipped call changes (the position, G91, the tool, a feed) is not checked with the switch on; the warning `block-skip` stands for it. F of zero or less is in #114.

**Cost to change.** A page for a control takes it out of `comment_first` in `src/macro_line.rs` or out of the last arm of `speed_sign` in `src/spindle.rs`. The Haas names are `HAAS_TWO_NAMES` in `src/variables.rs`.
