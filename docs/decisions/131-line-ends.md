## #131 - A carriage return inside a line of a program is refused; Windows is built in CI

**Decided.**

- A line of a program ends with LF or with CR LF, and both read the same. One or more carriage returns directly before the LF, or at the end of the file, belong to the line end.
- A carriage return anywhere else in a line is refused, for each control and in each tool (`gcode-sim`, `sheet-sim`, job-card, the converter of the web page). The message names the line. `interpret` gives one error, `line-ends`, and no moves.
- `.gitattributes` keeps LF in the work tree for every text file, and a CI job builds and tests a clone on Windows with `core.autocrlf` true and a space in its path.

**Why.** The readers end a line at LF only. In `;note<CR>G1 Z-1` the cut was a part of the comment: it was dropped with no error and no warning, and a whole program with CR line ends was one block. What a control does with such a character is not in the facts, so the program is refused and not guessed at. The stored programs have no such carriage return, so none of them changes.

**Dropped.** To end a line at a lone CR too: it changes the line numbers of the report against the user's editor or control, and it runs a move that a control may take as a comment. A warning: the lost move would still not be simulated. To let the facts reader take CR LF: it is in another repository, and other files would still differ between clones.

**Cost to change.** One function, `src/line_ends.rs`, and its tests.
