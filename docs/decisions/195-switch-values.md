## #195 - Macro variables: under which block delete switch a value was set

Since [160-macro-places.md](160-macro-places.md) a variable that a call with `/` changes was not known anywhere after it. Right programs with two optional calls that share a counter were refused.

**Decided.** A switch skips all of its lines or none. So each variable has the switch of the line or of the call that set it, and the value that it has when the control skips them.

| Case | Choice |
|---|---|
| A use in a line with `/`, or in a call with `/`, also through calls in calls | The value is known: the line is run only when the lines that set it were run too |
| A use in any other line | A `macro` error, as in #160, until a line outside the `/` lines sets the variable again |
| The `/` lines give the variable the value back that it had before | Known everywhere |
| `/#100=-5.`, `/N5 #100=-5.` | Run under the same rule. It was an error on the line itself (#10), so optional passes that count in the main program were refused. A use outside is still an error |
| `/O50 #1=-2.`, `(a) /#1=-2.`, `N5 /#1=-2.` | An error on that line, as before: the first one hides the start of a subprogram, and for the others no page of each control says that a `/` may stand there |
| `(OPT) /M98 P50` | The variables that it sets have a switch too, and the line has the warning `block-skip`; both were missing. On Haas and PathPilot it is the switch of a `/` in front: all that follows a `/` is skipped (Haas Workbook 2015 p.28, PathPilot Post Processor Guidelines p.8). On the others no page says it, so it counts as a switch of its own |
| `/2` | A switch of its own: a value set under `/2` is not known under `/` or `/3`. The line stays a `word-format` error on these five controls: no fact in `data/ncfacts` gives them a switch with a number |

**Why.** The checked run has the switch off. A line under a switch is run only in that position, so its values are exact there. A line outside is run in both positions, and one run can check it only when both have the same value.

**Dropped.**

- To run the program once for each position: see #160.
- To follow a formula outside the `/` lines with two values (`#101=#100`, and then `#101` only in `/` lines): the issue keeps a use outside refused.
- To read `/2` as FANUC and others may have it: that needs a page for each control first.

**Limits.** The switch is taken to stay as it is during the run. What else a skipped line changes (the position, G91, the tool, a feed) has only the warning `block-skip`, as in #160.

**Cost to change.** A page for `/2` on a control changes how the line is read; the variables follow already (`Switches` in `src/block_skip.rs`).
