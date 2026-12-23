## #113 - Words, blocks and program text are not dropped in silence

This decision covers #113 (words that nothing uses), #111 (text after the end of the program, the coordinate limit), #116 (blocks with `/`) and #115 (forms of M98, text after a `%`). The facts are the page-checked rows in `data/ncfacts`; the pages are of the manuals named there.

**Decided.**

| Case | Choice |
|---|---|
| I, J or K beside G4, G28, G30, G53 or G50.1 | Error `word-not-read`, and no arc is cut. No fact gives such a word a meaning. Beside a G4, an arc in the same block uses the word. On a straight move beside a G4 it is an error too, and the move is run |
| X, Y or Z beside G50.1 on LinuxCNC, PathPilot, Haas and Centroid | Error `not-simulated`, and no move. No fact names G50.1 there. On FANUC (D74F-0210-PB11/02.1 p.161) and Mazak (MATRIX p.238) the words only name the axes |
| L beside G4, G28, G30, G53 or G50.1, or on a G0 or G1 move | Error `word-not-read`; the move is run once. On Centroid the L of G28, G30 and G53 is a feed for that block (CNC12 mill manual p.226), so it is no error. An L with a code that takes one (G10, G65, G66, a cycle, M66, a call) is none either |
| The centre word across the plane of an arc (K in G17) | Error `word-not-read`. A zero is a warning, because it changes nothing if it is ignored, and ordinary programs have it. A note only on Centroid, which ignores the word (p.274), and on grblHAL, which uses the two words of the plane (p.4). Nothing on Mazak beside an R, where I, J and K are ignored (MATRIX p.52) |
| M19 | The spindle counts as stopped until the next M3 or M4, so a cut is `cut-spindle-off`. LinuxCNC: p.980; Haas: 96-8210 p.473. On Centroid M19 does nothing until the machine's builder defines it (p.281): the same choice, because the program asks for a spindle at rest |
| G0 to G3 with no axis word | Ends the cycle and its data, as with an axis word (LinuxCNC p.965, Haas 96-8210 p.409, grblHAL p.13). On the controls with no such fact this can only give one error more |
| Program text after M2 or M30 | Error `after-end` at its first line, on every control. This includes a second program, and text on or after a `%` line. A subprogram that no call runs is only a warning: it does not run from this program, and a file may keep some. A subprogram that was run gives no message. Blank lines, comments, a `%`, and more M2, M30, M99, M5 or M9 are no program text. On Mach3 a line with `%` is a comment (p.116) |
| Program text after a second `%` on Grbl, grblHAL, Mach4, Mazak and Okuma | Run, as before (#9), now with a warning: no fact says if the control runs it |
| A block with `/` | Run, with the switch off, and one warning `block-skip` for each program, at the first such block |
| A `/` before M2, M30, M99, `endsub` or `return` | Error `block-skip` when other blocks follow before the next end: with the switch on, the control runs into them, and they were not checked. No error when the next block only ends too (`/M99`, `M99`). After a `/` before a return, that next end must be a return with nothing else in its block but M9: the caller goes on, so an M5 on the way, or an M30 in place of the return, gives another part. Before the end of the program, M5 and M9 change nothing |
| A comment between M98 and P | A comment (LinuxCNC p.925), not a file name, on the five controls that run M98, when the block has the number. Without a number: an error, as before |
| Label 0 | Called on PathPilot (0 to 99999, CNC Programming Subroutines Reference p.1). An error on the others, as before: no fact |
| An arc that passes the 1 km limit between two chord ends | Error `arc`: the points farthest along each axis are checked too, as programmed and after a transform. When the end is a little off the circle, the radius changes along the arc, and these points are beside 0, 90, 180 and 270 degrees |
| A straight move over that limit | SINUMERIK: the block is refused like its other refused blocks, with its modes and its M30. The other controls: the modes of the block stay in force. The limit is one of the simulation (#35), not of the control, so the control would go on in those modes |

**Why.** Each case passed with a part that was not the part of the machine, or that left out what the program asked for, and no message said so.

**Dropped.** A warning for a lost word: a warning does not fail the run, and nobody knows what the control does with the word. Running a program for both positions of the `/` switch: every such block doubles the paths. An error for each uncalled subprogram: a correct program with a spare one would fail.

**Cost to change.** Three small files: `src/unused_words.rs`, `src/after_end.rs` and `src/block_skip.rs`. A new fact for one control changes one line there.
