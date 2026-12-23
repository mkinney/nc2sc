## Test part 4 as a public demo

There is no issue for this PR, so the file has no number. It follows [demos-gallery.md](demos-gallery.md), which named this as follow-up work.

**Decided.**
- `examples/part4/` holds test part 4's cut program (`part4-cut.nc`) and its model (`part4.step`), both unchanged, with a page made by `job-card`. The owner allowed this part, and only this part, to be published ([the comment](https://github.com/mkinney/nc2sc/pull/34#issuecomment-7869868928)).
- Nothing else of the job is published: no probe program, no project file, no tool library, no setup notes, no pictures from other tools, no other test part.
- Before the copy, both files were checked for personal metadata, user names, local paths and machine connection details. The program's comments are the program number, the setup and operation names, the tool names and three spindle belt notes. The STEP header has empty author, organisation and authorisation fields. Neither file needed a change.
- The program comes from a CamCraft build of `main` at `3e682947d`, posted with CamCraft's built-in Tormach PathPilot post. The examples README says so, as it does for the catalogue programs.
- The page is made from the program alone, because the STEP reader refused the model then (#47). Since #47 is fixed, the README shows the comparison with the model, from the command line.

**Why.** It is the first demo of a real, many-operation job, and it found two problems in gcode-sim itself (#45, #47).

**Licence.** Both files are Apache-2.0, as the rest of this repository: approved by the owner on 2026-12-19 ([the comment](https://github.com/mkinney/nc2sc/pull/48#issuecomment-7877656322)).

**Cost to change.** Removing the part is one folder, two rows in `examples/README.md` and three lines in `run-all.sh`.
