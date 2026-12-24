## #28 - Wire EDM programs in two axes

**Decided.**

1. Wire EDM is a process of `sheet-sim`, with two controls: `sodick-mark25` (Mark 21 and Mark 25) and `sodick-ln2w` (LN1W and LN2W). The grid, the pieces, the offset of the path and the output files are shared with plasma. The reader and the checks are its own (`sheet/src/wire/`), since a wire is threaded and not switched on, and since the workpiece round an opening can be the part.
2. Each control is a closed table, made from the page-checked facts of its own manual (`data/ncfacts/sodick-edm.jsonl`); a test compares them. Each other code or word is an error. A code that moves nothing and that only the manual of the other Sodick control names (`T94` on the LN2W) is read with a warning.
3. **A wire that leans is an error**, said once: G51 or G52 with an angle, G74, G141, G142, and U or V that is not zero. The pieces are still shown, as if the wire were upright, and the text says that they are wrong. `G51 A0.` and `U0. V0.` are upright and pass.
4. What the program does not say is an option, and a missing one is an error: `--offset H001=0.165` for each offset register, `--units` when no G20 or G21 is there. The head of a Sodick program can hold the registers, but how many of their digits are decimals is a setting of the control (`DIGIT`, PDF p.71), so they are not taken from there. **A negative offset is refused**, in the option and as a negative H number: the control takes it (fact `H`, PDF p.75), but the wire is then past the programmed edge, and the checks of the sides and the leads are not made for that. On the LN2W the unit is a setting (PDF p.105), so G20 and G21 are errors on it.
5. The kerf width of a pass is `--kerf` (one width, or one for each condition, `C001=0.33`), else twice the offset, with a note.
6. **Slug or part.** A start hole is never made in the part. So a loose piece with the start hole in it is a slug, and any other loose piece is a part (a punch). A smaller loose piece can be waste between two leads; the side of the offset says so, or the leads when there is no offset. When the start hole says one side and G41 or G42 the other, it is an error. What went out as waste at a stop is waste to the end, and so is each loose piece in the opening of a slug that only wires threaded in that opening go by: a new wire for the skim does not make a part of the wedge that an overcut leaves.
7. **What drops.** A pass along a part that an earlier pass let go is an error (`cut-after-drop`): a full contour of a punch and then its skims. With an M00 or M01 between the drop and the pass it is a warning, since the operator can fix the part there. A slug that drops while the wire cuts on with no stop is a warning (`slug-drop`); a pass that then cuts into it, or starts in it, is an error.
   - **At a stop a loose slug is taken to be out**, and the grid has no material there for later passes and rapids. So a die that is skimmed after the stop is right, in either direction and with any lead. The program cannot say that the operator took it out: the report's limits do.
   - A stop counts from its place, also inside a pass: only what is loose at that moment is out or fixed.
   - **Inside one pass** the place where a piece comes free is known too. From there on, more than a quarter of the outline of a part is a second lap, an error (after a stop: a warning); less is an overlap, a note, since a path often goes a little past its start, and a warning from 10 mm on. A cut in solid material after that place is a `slug-drop` warning, but not the lead-out of a punch: what comes after the last two corners of the path, up to the stop when there is one, and lets no other part go. The lead-out of an opening goes through its slug, so there all solid material counts. The quarter, the 10 mm and the two corners are our own limits, from no manual.
   - A cut into a slug that came free in the same pass is an error too, for more than two kerfs. The lead-out through the slug is none: it ends at the start hole.
   - M01 counts as a stop, also inside a pass. When a loose piece needs it and no `FLAG2D1` is in the program, there is a warning (`optional-stop`), since a setting of the control can switch it off (PDF p.64).
   - **A contour that does not close** (`not-closed`) is looked for in each stretch of the path, not in each threading: where the same piece is on both sides of a cut in the end, the cut let nothing go there. When such a stretch comes back near itself (five kerfs) it is an error. When it is most of a contour, or without G41 and G42 turns 250 degrees and more, it is a warning (`open-cut`). The numbers are our own.
   - **A cut into what you keep** (`lead-out-in-part`): the part, or the workpiece round an opening. With G41 or G42 the program says where the edge is, so a lead is compared with the edge itself and not with the grid (`wire/notch.rs`): when the middle of the wire goes past it, it is an error, also when it comes back; when only the kerf does, for more than 0.02 mm, it is a warning. A slit from one opening to the next, and each slit of a path with no offset (it can be a relief that somebody wants) of more than two kerfs, is a warning.
   - **A contour that only its leads close** is an error (`not-closed`) with G41 or G42: the programmed points do not come back to each other, and what you keep has a wedge there. With no offset the program does not say which part of the path is a lead, so a note says that this and a small notch are not checked.
   - **Where a piece comes free and where the contour closes are two places** when the lead lies at a small angle to the contour. What the wire takes between them is the last sliver of the contour's own kerf, and no cut after the drop (`wire/closing.rs`, for 20 kerfs at most).
   - **An opening that is all kerf** (a narrow slot) is right: a note says that no slug comes free.
   - A later pass from the same start hole that cuts beside the first contour in solid material is no skim: a warning (`skim-order`).
8. A rapid with the wire threaded through solid material is an error when the size of the workpiece is given (`--sheet`), else a warning. With no T91 the wire is threaded by hand: at an M00 after the rapid, else it was in the work before it, and the rapid is checked too. A wire that was threaded by hand can be cut by hand at each M00 after it, so on a machine with no threader a rapid between two M00 is right; when one of the two is an M01 it is a warning. A wire from T91 needs T90. G00 after a T91 at a place that is not known is an error.
9. Where no fact settles what the control does, it is an error or a warning: G00 with the offset on, G41 while G42 is on, and G40 with no straight cut in its block are errors; an arc that ends where it starts is a warning. The limit for the radii of an arc is LinuxCNC's, as for Mazak ([7-mazak-eia.md](7-mazak-eia.md)), because it is a setting of this control and no fact gives its value.
10. **A length with no decimal point is an error** (`no-decimal-point`), as for FANUC, Haas, Mazak and Okuma. The Mark 25 takes such a number (PDF p.65), and its `Z35000` is `Z3.5` (PDF p.59), so `X5` can be 5 of the smallest unit. No fact gives the rule of the LN2W.
11. A program with no M02 is a warning, and a cut with no C word before it is a note.
12. The JSON report keeps its form. `cuts` are the passes; `values` has the number of the `condition`.

**Why.**

- Sodick is the wire control with the most complete facts and with programs of CamCraft's own posts to test on.
- A drop is what makes a two-axis program wrong with a correct path. The grid already knows which cut lets which piece go, so the order of the passes is checked on the pieces, not on the text of the program.
- A register or a unit that is guessed gives a wrong size with no sign of it.

**Dropped.**

- Negative offsets for a die clearance: rare, and each check that asks on which side the wire is would need a second meaning.
- A limit of two kerfs for a lead in what you keep: it let a notch of 0.75 mm pass.
- A table beside plasma's in `codes.rs`, on the plasma reader: G01 cuts here without a torch code, C and H words have meanings of their own, and `G04 X` is a time.
- Part or slug from how the pieces lie in each other, as for plasma: the slug of an opening would be called the part.
- Taking a loose part out at a stop too: a punch that is fixed and skimmed would keep the size of the rough pass.
- A pass that ends at each stop: the order of the skims and the leads are checked on whole passes.
- One test for a whole threading ("the last pass lets a piece go"): a contour that stays open passes when another one closes.
- An option that says punch or die: one program can have both.
- A limit for the taper from the machine files of CamCraftLabs (`machines/wire-edm/`): with taper refused, there is no angle to compare. They are for level 2.

**Cost to change.** Another wire control is one table and its facts, if its words are like these. The Charmilles and AgieVision facts of CamCraftLabs are not read yet. Taper needs a second contour for the upper face and pieces that are ruled solids; the reader has one place that refuses it (`leans`).
