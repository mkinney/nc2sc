## #108 - Haas: a G0 as the lead-in of G41 or G42

**Decided.** On Haas the first move after G41 or G42 must be a G1. A G0 there, written in the block or still in force, is the error `cutter-comp`, and its text says to use G1. It was a warning. This replaces the row of the Haas G0 lead-in in [101-silent-words.md](101-silent-words.md), and the point about it under "Dropped" there.

**Why.** The sources do not agree:

| Source | Page | What it says, in our words |
|---|---|---|
| Haas Mill Programming Workbook, 2015 | 73 | compensation goes on or off in a G00 or a G01, not in an arc |
| Haas Mill Operator's Manual 96-8210, Rev V | 256 | it goes on in a G01 move in X and Y |
| the same | 362 | it goes on and off in a linear move in X or Y, not in an arc |

No fact says that the control stops on G0, and none in the newer manual says that it takes it. With a warning the program passed on a guess. G1 is right by every page above, and changing the lead-in to G1 costs the user one word and a feed.

**Read again on 2026-12-29.** Both documents were opened for this change. The Operator's Manual is 96-8210 Revision V of December 2025; the page counted as 256 in the file has the printed number 222. Its first rule is that compensation must be turned on in a G01 move in X and Y, at least as long as the tool radius. Its second rule asks for the same when it is turned off. The Workbook, p.73, allows a straight move with G00 or G01. So they do disagree, and the newer one, which is the control's own manual, names G01 only.

**Dropped.**
- *Keep the warning.* The program can pass, and nothing shows that the control runs it.
- *Take G0 with no message.* Only the older document allows it.
- *The same for the lead-out (G40 with G0).* The issue is about the lead-in only. The second rule above speaks for it; that is [#235](https://github.com/mkinney/nc2sc/issues/235).

**Cost to change.** One arm of `comp_lead_in_fault` in `src/comp_words.rs`, its text, and the tests in `tests/cutter_comp_limits.rs`. If a newer Haas document allows G0 there, the arm goes and the test turns round.
