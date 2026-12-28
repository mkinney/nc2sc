## #204 - Text after a `;` is not left out in silence

**What the manuals say.** The first two were opened for this decision; the pages are the printed ones.

| Control | Page | What it says of a `;` |
|---|---|---|
| FANUC | B-62684EN/02 (Power Mate H, 1996) | In a file the end of a block is LF; `;` is only how the manual writes it (p.62). A `;` in the program text itself is passed over (p.358). Only round brackets make a comment (p.59) |
| Haas | Mill Programming Workbook 2015 | A block is a line of text, and the screen shows a `;` at its end (p.22, page 28 of the PDF). Comments are in round brackets (p.23). It does not say what a `;` inside a line of a file does |
| LinuxCNC, PathPilot, Centroid, grblHAL, SINUMERIK | the rows on comments in `data/ncfacts` | It starts a comment |
| Mach3, Mach4, Mazak, Grbl, `waterjet-iso` | none found | Nothing. Using Mach3Mill p.116 lists the comment signs of Mach3, and `;` is not one of them |

So the two controls differ from what the issue took for granted. By p.358 FANUC reads `G0 X1. ; G0 X2.` as one block, and `X1 ; 5` as X15. On Haas the second part may be a block of its own. On neither is it a comment. The FANUC manual is that of an older motion controller; no page of a Series 0i or 30i on this was found.

**Decided.**

- FANUC and Haas: words with a number (`X2.`, `T8`), a macro statement, `%` or a program number after a `;` are the error `second-block`, and are not run. Other text there is one warning for the program. A `;` with nothing or a comment in round brackets after it is right.
- Mach3, Mach4, Mazak, Grbl, and in `sheet-sim` the laser and the waterjet: the same words are a warning. Other text gives no message.
- Every line of the file is looked at, also below M30 or `%` and in a subprogram that nothing calls.
- FANUC: a comment with no closing bracket (`comment-open`) is an error now, not a warning. The comment goes on over the next lines up to a `)` (p.59), and gcode-sim runs those lines. Every line of the file is looked at for this too (#211): the target of a GOTO that goes past the line can be in the comment.
- A line with no letter below the closing `%` (`12.5`) is program text (`after-end`).

**Why.** The tokenizer takes a `;` as the start of a comment on each control. A move or a jump after it was lost, and the run could pass.

**Dropped.** To run the second part as a block of its own, as the issue suggests: it is wrong on FANUC by p.358, and no page says it for a file on Haas. To run it as part of the same block on FANUC: one page of an older control is too little to pass a program on. An error for all text after a `;`: many programs have a note there. An error where no page was found: Grbl programs often have such notes, and a tool number in one would fail them.

**What it can pass.** A note with no number in it is only a warning on FANUC and Haas, and the control may stop there. On the controls with no page a lost move is only a warning.

**Cost to change.** `src/second_block.rs`: one line for a control when a page is found.
