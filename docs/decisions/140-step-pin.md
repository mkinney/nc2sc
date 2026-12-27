## #140 - The new CamCraftLabs pin: drill points of SolidCraft are read, and a carriage return stays out of the tokenizer

**Decided.**

- The pin of the CamCraftLabs crates moves from `c581e596` to `50b9f7a8313a1006cabaa34a4d7916f0286ecec8`, the merge of CamCraftLabs PR #1408. Its STEP reader reads a cone that is placed at its tip with radius 0, as SolidCraft writes the bottom of a drilled hole.
- The tokenizer (`nc-lint`) of the new pin ends a line at each carriage return. Our rule of [131-line-ends.md](131-line-ends.md) stays: a carriage return beside an LF belongs to the line end, and one inside a line is refused. So the reader (`trim` in `src/line_ends.rs`) and job-card take the carriage returns off before they call the tokenizer.
- The SolidCraft lane compares `holes.nc` with its STEP file again, not with the STL file.

**Why.** The reader takes one block for each line. With the new tokenizer alone, a line after LF CR began with an empty block, and its words were lost: a small program with LF CR line ends gave `PASS` and cut nothing. The tests of #131 cover this too.

**Can still pass a bad program.** The limit for a point off its surface is 0.1 mm, as before, so a drill point up to that far off in the file is read. More such files are read now than before. The other limits are in CamCraftLabs `docs/decisions/668-cone-after-tip.md`.

**Dropped.**
- To take the new line ends of the tokenizer: #131 decided against a lone carriage return as a line end, because the line numbers and the comments can differ from the control's.
- To pin an older commit with the reader fix only: there is none on CamCraftLabs `main`.

**Cost to change.** The `rev` in `Cargo.toml` and `sheet/Cargo.toml`, moved together. At the next move, look at what changed in `crates/nc-lint/src/token.rs` first.
