## #59 - A tap is read from its comment only when it gives the thread in full

**Decided.** A tool comment `(T<n> <name> - TAP D<size>)` gives a tap when its name has one thread (`M6x1` in mm, `1/4-20` in inch) whose diameter agrees with D, and nothing else that the grammar does not know (`src/tap_comment.rs`). The tap is then the one that `<n> tap <diameter> pitch=<pitch>` gives in the tools list, with the checks of [#16](16-threads.md): the hole, the pitch, the stock, the spindle. A good one leaves the warning `thread-not-shown`; a tap into uncut metal is an error.

- **It is an allow list**, as the grammar of a plain drill is (#54). A thread with no pitch, a number size (`10-32`), a class or series (`6H`, `UNF`), a left-hand, form or pipe tap, a second thread or any unknown word gives no tap, the error of before.
- **The size is the thread's, not D's.** D may be rounded (`5/16-18` and D0.313). It must agree in its digits, as a drill's size does, and be within 1% of the thread's diameter, which is our own bound: `1/4-20` with D6 in a metric program are two sizes.
- **Another comment that holds the tool's number** must be the same tap or an operation header of it. Else the tool is `tool-comments-disagree`, as for a plain drill.
- **The cases of the issue** are tests in `tests/tap_comments.rs`. Small feed steps, and a tap that feeds down with G1, are `tap-no-cycle`; `M3x0.5` with D6 gives no tap; a tap over the edge of the stock is `thread-hole`; a plain drill in a tapping cycle takes no assumed angle (#54). The way down through the air of a pocket is no error any more.

**Why.** Before, every tap of a CamCraft program failed the run, also over a good hole, so the run could not say whether the hole was right. A comment that is read wrongly could turn that error into a pass; one that is not understood cannot.

**Dropped.** The branch `feat/tap-checks`: it needs a tap drill from a table of threads, and #16 checks the hole by the thread's minor diameter, which needs no table. Number sizes: their diameter needs a source that this repository does not have.

**Cost to change.** The words are `tap_comment::WORDS` and the forms are `tap_comment::thread`, with the list in `docs/usage.md`.

## #85 - Centroid G68 is run only with X, Y and R

**Decided.** On Centroid, G68 turns the path about X and Y by R degrees, counterclockwise for a positive R, with all the limits of [#11](11-transforms.md). The source is the Centroid M-Series Mill Operators Manual, CNC12 Version 4.20, printed p.225: it names X and Y as the centre in G17, and its example (R45 about X4 Y2) and figures show the direction. It is a [public manual](https://www.centroidcnc.com/centroid_diy/downloads/CNC12-v420_operator_manuals/centroid-cnc12-oak-allin1dc-mill-operator-manual-v4.20.pdf).

- **Without both X and Y it is an error.** Bit 4 of machine parameter 2 then takes work zero or the position of the tool (the same manual, p.284; `centroid-cnc12.jsonl` has the same for V5.42+, p.256). The program does not say which.
- **Without R it is an error**, and so is an angle over 360 degrees: the page gives no meaning for either.
- G68.1 stays an error.

**Why.** With the centre and the direction from the manual, the program alone says where the path goes.

**Dropped.** Taking work zero, the default of parameter 2: a machine with the other setting would cut elsewhere, with a pass.

**Cost to change.** One check, `Interp::needs_centre` in `src/transform.rs`. The facts of X, Y and R are not in `data/ncfacts`, whose files are copies: they are added in CamCraftLabs first.
