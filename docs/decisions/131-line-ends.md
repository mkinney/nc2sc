## #131 - A carriage return inside a line of a program is refused; Windows is built in CI

**Decided.**

- A line of a program ends with LF or with CR LF, and both read the same. Carriage returns directly before or directly after the LF, or at the start or the end of the file, belong to the line end. So LF CR CR reads the same too.
- A carriage return between other characters of a line is refused, for each control and in each tool (`gcode-sim`, `sheet-sim`, job-card, the converter of the web page). The message names the line. `interpret` gives one error, `line-ends`, and no moves. This is checked before the length of a line, so a long program with CR line ends only gets this message.
- The same for the tool table: a carriage return inside a line is an error.
- `.gitattributes` keeps LF in the work tree for every text file, and a CI job builds and tests a clone on Windows with `core.autocrlf` true and a space in its path.

**Why.** The readers end a line at LF only. In `;note<CR>G1 Z-1` the cut was a part of the comment: it was dropped with no error and no warning, and a whole program with CR line ends was one block. What a control does with a carriage return there is not in the facts, so the program is refused and not guessed at. Beside an LF nothing is lost: the LF has ended the block and its comment, and the readers take the carriage return as a blank. The [review of PR #135](https://github.com/mkinney/nc2sc/pull/135#issuecomment-8001543989) names a FANUC manual by which a control can write LF CR CR; the rule here rests on what our own reader does, not on that manual, which was not opened for this decision. In a tool table, `# now inch<CR>units inch` lost the unit in the same way, and the tool was read as 0.25 mm in place of 0.25 inch. The stored programs have no carriage return inside a line, so none of them changes.

**Dropped.** To end a line at a lone CR too: it changes the line numbers of the report against the user's editor or control, and it runs a move that a control may take as a comment. A warning: the lost move would still not be simulated. To let the facts reader take CR LF: it is in another repository, and other files would still differ between clones.

**Cost to change.** One function, `src/line_ends.rs`, and its tests.
