## #108 - Haas: a G0 as the lead-in of G41 or G42

**Decided.** On Haas the first move after G41 or G42 must be a G1. A G0 there, written in the block or still in force, is the error `cutter-comp`, and its text says to use G1. It was a warning. This replaces the row of the Haas G0 lead-in in [101-silent-words.md](101-silent-words.md), and the point about it under "Dropped" there.

**Why.** The sources do not agree:

| Source | Page | What it says, in our words |
|---|---|---|
| Haas Mill Programming Workbook, 2015 | 73 | compensation goes on or off in a G00 or a G01, not in an arc |
| Haas Mill Operator's Manual 96-8210, Rev V | 256 | it goes on in a G01 move in X and Y |
| the same | 362 | it goes on and off in a linear move in X or Y, not in an arc |

No fact says that the control stops on G0, and none in the newer manual says that it takes it. With a warning the program passed on a guess. G1 is right by every page above, and changing the lead-in to G1 costs the user one word and a feed.

**What was not read.** The pages above are those of the page-checked claims in `data/ncfacts` and of the issue. The manuals were not opened again for this change, so the reading of the pages that #108 asks for is still to be done. Until then the strict side holds.

**Dropped.**
- *Keep the warning.* The program can pass, and nothing shows that the control runs it.
- *Take G0 with no message.* Only the older document allows it.
- *The same for the lead-out (G40 with G0).* The issue is about the lead-in only. Page 256 asks for a linear move for G40, and the claim does not name G01.

**Cost to change.** One arm of `comp_lead_in_fault` in `src/comp_words.rs`, its text, and the tests in `tests/cutter_comp_limits.rs`. If the pages, read again, agree that G0 is allowed, the arm goes and the test turns round.
