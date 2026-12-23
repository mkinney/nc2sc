## #9 - Subprograms in the same program are run

**Decided.** gcode-sim follows M98 and M99, the Haas M97, and the O-words `sub`, `endsub`, `call` and `return` of LinuxCNC and PathPilot. The table of rules for each control is in [usage.md](../usage.md#subprograms); the manual pages are in `src/calls.rs` and in each report. What the facts do not cover is an error, and the call is not run. Some choices the facts leave open:

| Question | Choice |
|---|---|
| Haas M98 to an `O` number in the same program | Run, with a warning: the manual calls it a program of its own (96-8210 p.261), so the control may have another one |
| G codes in the block of a call (`G90 G54 M98 P1000`) | Taken to hold in the subprogram, with a warning. An axis word or another M code there is an error |
| Nesting of M97 and M98 on Haas | 9, the limit that the facts give for G65 (p.345) |
| Centroid mill: where a subprogram is, and 20 levels | From the T-Series manual (p.35); the mill manual gives 20 levels for G65 (p.234) |
| The block of a Haas M97 | Only in the `O` program that has the call: the manual says the same program (96-8210 p.486). Two programs may have the same `N` |
| PathPilot M98 to an `o100 sub` | Run when `M99` ends it and the call is above it (Post Processor Guidelines p.8). With `call`, `return` or `endsub` in the program it is an error: no PathPilot fact covers the mix, and LinuxCNC refuses it (p.991) |
| FANUC P with more than four digits and an L | An error: the two program formats of the control read it differently |
| L0 on FANUC, Haas and PathPilot | An error; only LinuxCNC and Centroid have a fact that L0 skips the call |
| A subroutine that calls itself | An error. LinuxCNC allows it, but without conditions it never ends |
| M2 or M30 in a subprogram | An error: the subprogram has no return, and the moves after its call would be left out of the check |
| Text after `o100 call`, `return` or `endsub` | Only values in brackets, a number or a parameter each. Anything else (a formula too) is a macro error, and the line is not run |
| Numbers and labels | Haas P up to 99999 (Haas Mill Programming Workbook p.32). A PathPilot `O` number has at most five digits, leading zeros included (Programming - 1100MX p.25). On PathPilot (the same page) and LinuxCNC (p.989) a label defined twice is an error, called or not |
| LinuxCNC `M98 L0` in a program with a `sub` | An error: L0 skips the call, but the two styles still do not mix (p.991) |
| Text after the closing `%` | An error on LinuxCNC, PathPilot, FANUC, Haas and Centroid (`after-end`), and it is not run. LinuxCNC ignores it (LinuxCNC Documentation (PDF) p.908), but a stray `%` in the middle of a program would then drop the moves below it in silence. Empty lines and comments after it are no error. A `%` between `sub` and `endsub` is a missing `endsub`. On Grbl, grblHAL and Mazak no fact says that a `%` ends the program: what follows it is run, as before |
| A call or a return while cutter compensation is on (#1) | A `cutter-comp` error, and the path goes on as programmed. No fact says how a control looks ahead through a call. G41 to G40 inside one subprogram is run |
| Grbl, grblHAL and Mazak (#3, #7) | They have no row of rules: each call and return is an error, as before |
| M99 in the main program | An error: the control runs the program again without end. It is simulated once |

A main program that runs on into a second `O` number with no M30 is now an error too. Before, both programs were run as one.

**Limits of the simulation.** The lines run in subprograms have at most 64 MiB in all, counted each time they run: the size limit of a program (#39), so a repeat of a repeat cannot run without end. A program calls at most 10,000 different subprograms, and on LinuxCNC and PathPilot defines at most 10,000 `O` labels.

**Why.** Hole patterns, depth steps and several parts in one program are normally written as subprograms, and none of them could be checked. A program with calls must cut the same part as the same moves written out: the tests compare the two, move by move.

**Dropped.** Writing the calls out into one long text first: the line numbers of the findings would be lost, and the memory is that of the long text. A call to a file: the simulation reads one program. Values in an `o100 call [1]` line: each `#` that uses one is a macro statement, an error of its own.

**Cost to change.** One row for each control in `rules` (`src/calls.rs`). A new control has no row until its facts are read, and each of its calls is an error until then.
