## #235 - Haas: a G0 as the lead-out after G40

This file closes the point about the lead-out under "Dropped" in [108-haas-g0-lead-in.md](108-haas-g0-lead-in.md).

**Decided.** On Haas the first move after G40 must be a G1, as the first move after G41 or G42. A G0 there, in the block of G40, in the block after it or still in force, is the error `cutter-comp`, and its text says to use G1. It gave no message before. A G40 with no compensation on is not meant.

**Why.** The same two sources as for the lead-in. The Mill Operator's Manual 96-8210 Rev V, p.256 (printed 222), asks for the same rules when compensation goes off as when it goes on, and going on needs a G01 move. The Mill Programming Workbook 2015, p.73, takes G00 or G01 for both. The page of 96-8210 is as it was read for #108. The newer one is the control's own manual, and G1 is right by both.

**Checked.** The 44 public programs on 12 controls: no message changes. None of the milling programs uses G41 or G42, so this does not show how many real programs with a G0 lead-out get the error.

**Dropped.** *A warning.* The program could then pass, though the lead-in with the same sources is an error.

**Cost to change.** One arm of `comp_lead_out_fault` in `src/comp_words.rs`, its text, and the tests in `tests/cutter_comp_limits.rs`.
