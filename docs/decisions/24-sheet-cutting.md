## #24 - The core for 2D cutting programs

**Decided.**

1. A crate of its own, `sheet/` (`nc2sc-sheet`, binary `sheet-sim`). It uses gcode-sim's issue type, units, size limits and arc-radius rule, and nc-lint's tokenizer. No new outside dependency.
2. A control is one table (`sheet/src/codes.rs`): its codes for cutting on and off and for the pierce and height values, each with the manual page. The reader, the kerf offset, the pieces and the checks are shared. The first table is `tormach-plasma`. A test compares it with `data/ncfacts`.
3. A code or a word that is not read is an error. M3 and M4 are errors on `tormach-plasma`: no fact says that they fire the torch. A block with two codes of one modal group is an error and is not read: the control's manual puts them in groups of which one is active (UM10770 p.117-118), and to choose one would be a guess. A torch code in a block with any move is an error: no fact gives the order. A code with more than one decimal is an error, not the nearest code. An arc with R and also I or J is an error (our own rule): we have no fact that says which one the control takes. A move in a block with G4 is read: the dwell only stops the head for a time (UM10770 p.128).
4. The pieces come from a grid of distances to the kerf, joined piece by piece. The cuts are undone in reverse to find which cut lets which piece go. The order is kept for each short step of the path, not only for each cut: a cut that lets a part go and then cuts on in it with no stop is `cut-after-drop` too. In a loose slug with no part in it (the lead-out of a hole) it may cut on.
5. Part or scrap comes from how the pieces lie in each other, not from the program.
6. The result for SolidCraft is a command script with one sketch and one extrude for each part and for the skeleton. CI runs it in SolidCraft and compares the volume.
7. A program with no kerf offset is a warning, not an error. `--offset-path` turns it off.

**Why.**

- Most of a 2D cutting program is the same for each process. Only the codes differ, so laser (#25), waterjet (#26) and the plasma specifics (#27) add tables and checks, not a new reader.
- The Z-dexel stock of gcode-sim needs a round tool with a depth. A 2D cut has neither, and the question here is which pieces come apart.
- CamCraft posts both kinds of program: with the path already moved by half a kerf, and with G41.1. From the G-code alone, the first looks the same as a program that lacks its offset. An error would refuse correct programs; silence would pass wrong ones.

**Dropped.**

- Exact offsets and boolean operations on the outlines: overlapping cuts, lead-ins that cross and shared edges make many special cases, and an error there gives a wrong piece with no sign of it. The grid has one known error, a fraction of its step.
- Reading part or scrap from the lead-in side: the lead-in is one of the things to check.
- An STL of the sheet: the script gives sketches that can be changed.

**Cost to change.** A new control: one table and its facts. The names of the rules and the fields of the JSON report are new here, and nothing else reads them yet.
