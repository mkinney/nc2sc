# docs/decisions - one file per PR

Adapted from CamCraftLabs `docs/decisions/README.md`. Each PR that decides something critical (the list is in [AGENTS.md](../../AGENTS.md)) records it in its own file:

    docs/decisions/<issue>-<slug>.md

The entry format follows CamCraft's `docs/decisions/README.md`: a heading, then what was decided, why, what was considered and dropped, and what it would cost to change later.

```markdown
## #N - <title>

**Decided.** What was chosen.

**Why.** The reason, with evidence.

**Dropped.** What was considered and not chosen, and why.

**Cost to change.** What a later change would need.
```

One PR, one file. A review fix on the same PR edits that PR's file, never the file of a different PR.

**Issue numbers.** `#N` is an issue of this repository. The files that start with `668-` were written for CamCraftLabs#668 and keep that number.

## Decision index

| Issue | Decision | File |
|---|---|---|
| #233 | Release 0.3.0: the changelog starts with the twelve kinds of wrong program that 0.2.0 passes, each shown with both versions; the plugin asks for SolidCraft 0.77.0, the newest stable release, and CI pins it; the design format stays | [233-release-0.3.0.md](233-release-0.3.0.md) |
| #208 | What a report of a bar says when the model fits both ways, of the plunges (the deepest, and a line for each tool), and of A in feed moves (one error with a count) | [208-bar-report.md](208-bar-report.md) |
| #208 | A bar that is sawn off (only the comparison stops there), several programs in order on one bar, and a chamfer tool with a flat tip | [208-bar-cutoff-and-sequence.md](208-bar-cutoff-and-sequence.md) |
| #207 | The height of the tool at each turn of A: worked out from the program or from the numbers of the machine, and a warning in the result line where it is not known | [207-a-turn-heights.md](207-a-turn-heights.md) |
| CamCraftLabs#668 | gcode-sim level 1: own interpreter and Z-dexel stock, deviation at the column tops, errors for skipped blocks, the five dialect rules with manual pages, the fold-in plan | [668-gcode-sim.md](668-gcode-sim.md) |
| CamCraftLabs#668 | A STEP model is meshed to a tenth of the tolerance, so facets neither fail a correct round wall nor hide a gouge; the pages and plugins of CamCraftLabs keep their mesh | [668-step-mesh.md](668-step-mesh.md) |
| CamCraftLabs#668 | Clean-room problem reports: the reporting page, the issue form with a required clean-room box, the fixture rule | [668-nc2sc-reporting.md](668-nc2sc-reporting.md) |
| CamCraftLabs#668 | The move to this repository: history kept, Apache-2.0, CamCraftLabs crates as pinned git dependencies, data copied with provenance | [668-nc2sc-move.md](668-nc2sc-move.md) |
| #4 | The Mach3 and Mach4 dialects: what a setting of the control decides and the program does not state (the arc centre mode, the tool beside M6) is an error, and so is each code that no fact covers | [4-mach-dialects.md](4-mach-dialects.md) |
| #8 | Okuma OSP for machining centers: its own closed reader, no FANUC meanings, the 0.020 mm arc check, a G56 required before a Z move, no fixed cycles yet | [8-okuma-osp.md](8-okuma-osp.md) |
| #7 | Mazak EIA/ISO: a closed code list and a check of each block before the shared reader, errors for what a parameter sets or the facts leave open; LinuxCNC's arc radius limits, because no fact gives this control's | [7-mazak-eia.md](7-mazak-eia.md) |
| #3 | The Grbl v1.1 and grblHAL dialects: which codes each accepts; on Grbl every canned cycle and M6 is an error, and the first T names the one tool | [3-grbl-dialects.md](3-grbl-dialects.md) |
| #5 | SINUMERIK: its own closed reader for a first part of the language, every other word an error; LinuxCNC's arc radius limits, because no fact gives this control's | [5-sinumerik.md](5-sinumerik.md) |
| #112 | Codes that share a block (G54.1 P and an arc, G80 and G0, a transform start and its cancel), the X or Y of a K0 block, the Okuma forms of #114 and the words of Haas G174 and G184 (#61, #117) | [112-codes-in-one-block.md](112-codes-in-one-block.md) |
| #117 | After a scaling (G51) ends, an axis that it moved is open until a move in G90 gives it: in G91, in an arc and in a cycle it is an error, also after moves of the other axes | [117-axis-open-after-scaling.md](117-axis-open-after-scaling.md) |
| #238 | The same after a rotation or a mirror ends, and after a mirror or a scaling starts, for each axis whose value the change made unsure; what each manual says | [238-axis-open-after-every-change.md](238-axis-open-after-every-change.md) |
| #71 | The `nc2sc` label is dropped; the problem form adds only `bug` | [71-drop-nc2sc-label.md](71-drop-nc2sc-label.md) |
| #69 | Each new issue gets exactly one kind label; the problem form adds `bug` next to `nc2sc` | [69-kind-labels.md](69-kind-labels.md) |
| #18 | Machine travel is checked only when it is given, no machine is built in; by size without the machine position of the work offset, by position with it; what is missing is an error, not a pass; the report gets `travel` | [18-machine-travel.md](18-machine-travel.md) |
| #11 | Rotation, mirror, polar coordinates and scaling are applied one at a time in the XY plane; what the facts leave open is an error or a warning | [11-transforms.md](11-transforms.md) |
| #63 | A tool with no shape in a cycle or tapping code (also on a block with only R, or with no tool loaded) is `tool-unknown` even when it makes no move (a `G84` alone), once per tool; a bare cycle block stays no move, with what each control's facts say | [63-cycle-no-move.md](63-cycle-no-move.md) |
| #98, #99, #104 | Canned cycle blocks: FANUC drills on R alone, the other controls get an error; G28, G30 and G53 with a cycle in force; a word given twice; one P for two codes; G0 to G3 end a cycle | [98-cycle-blocks.md](98-cycle-blocks.md) |
| #104 | What was left of it: one P for two codes (an error where the path or the place depends on it, else the new warning `shared-word`), turns, H and G30 numbers that are not whole, R beside a dwell, an arc beside G28 on grblHAL | [104-shared-p-and-numbers.md](104-shared-p-and-numbers.md) |
| #23 | The web page: GitHub Pages, conversion in the browser with nothing uploaded, what is published, one converter for the page and the plugin, its limits | [23-web-page.md](23-web-page.md) |
| #198 | The built page of each commit of `main` is a signed file on the release `page`, from where labs.craftydevs.org takes it; never replaced, the newest five stay | [198-labs-page.md](198-labs-page.md) |
| #198 | The page moves to labs.craftydevs.org/nc2sc/; the old address leads there with the same file, query and hash, also without a script | [198-moved.md](198-moved.md) |
| #22 | The SolidCraft plugin: the web page's converter, a control that must be chosen, what is assumed is said, "not a safety check" after every import, no permission, `wit-bindgen` for the WebAssembly build | [22-solidcraft-plugin.md](22-solidcraft-plugin.md) |
| #24 | 2D cutting programs: a crate of their own, one code table for each control, pieces from a grid, part or scrap by nesting, unread codes are errors, no kerf offset is a warning | [24-sheet-cutting.md](24-sheet-cutting.md) |
| #25, #26 | Laser and waterjet programs in sheet-sim: when a Grbl beam burns, marks only by the user's limit, the valve codes stated by the user with no default, a cut with no abrasive is an error, tabs; a right contour with a flat lead-in is refused, not guessed | [25-laser-waterjet.md](25-laser-waterjet.md) |
| #28 | Wire EDM in two axes, in `sheet-sim`, for two Sodick controls: a wire that leans is an error; the offsets and the unit that the program does not say are options; the start hole says what is a slug; a pass on a part that already dropped is an error | [28-wire-edm.md](28-wire-edm.md) |
| #32 | Public clean-room statements, the per-file fixture list and its test, how to report wrongly used material | [32-clean-room-statements.md](32-clean-room-statements.md) |
| #35 | A coordinate more than 1 km from zero is an error; the sweep cuts only the part of a move over the stock | [35-coordinate-range.md](35-coordinate-range.md) |
| #96 | `--rebuild` stops after a set amount of work; a cut in the strip that it does not compare is a warning and a new field of the JSON report; `not-closed` looks at the whole path of a sheet cut, not only its ends; chords follow the grid (also #94, #95, #121) | [96-rebuild-limits.md](96-rebuild-limits.md) |
| #155 | `sheet-sim`: scrap that stays in the notch of a part that came out is a warning and no error, but only when the same cut goes on along that part; an outline of which only a lead comes back to its path is a warning | [155-open-sides.md](155-open-sides.md) |
| #174, #175, #176 | One program for each run; the files of an earlier run are removed first and an input is never replaced; text of a program is shown as text; the findings and the work of a cut have limits, past which a run fails | [174-outputs-and-limits.md](174-outputs-and-limits.md) |
| #38 | A program has at most 4,000,000 moves; one more is an error | [38-move-cap.md](38-move-cap.md) |
| #19 | Over 250,000 moves the command line hands each move to the simulation and keeps none: the program is read again for each walk over the moves; `--rebuild` and a bar keep their list | [19-stream-moves.md](19-stream-moves.md) |
| #221 | A long program is read twice, because the operations and the time are made with the cut; the web page and the plugin take 1,000,000 moves and keep no list of them | [221-long-programs.md](221-long-programs.md) |
| #39 | A program over 64 MiB, a line over 64 KiB, a tool table over 1 MiB and a model file over 256 MiB are refused; program text in an issue is cut to 80 characters | [39-size-limits.md](39-size-limits.md) |
| #118, #119, #120 | A contact at exactly a radius is one answer both ways; a Haas tapping cycle starts the spindle; `f=` says how a Mazak reads F of a tap in G94; a grid that cannot see a tool, and a tool with two length offsets under a travel, are errors | [118-false-errors.md](118-false-errors.md) |
| #9 | Subprograms in the same program are run, by the rules of each control; a call that no fact covers is an error; a Haas M98 is a warning | [9-subprograms.md](9-subprograms.md) |
| #10 | Macro variables with + - * / and brackets on five controls; what no page gives, and a variable with no value, is an error; IF, WHILE and GOTO stay errors | [10-macro-variables.md](10-macro-variables.md) |
| #10 | G65 with letter values runs a macro of the same program on FANUC, Haas and Centroid, with variables of its own; a value with no decimal point, a second set of I, J and K, and what no page gives are errors | [10-macro-calls.md](10-macro-calls.md) |
| #113, #111, #115, #116 | A word that nothing uses and program text after M2 or M30 are errors; an uncalled subprogram and a block with `/` are warnings, a `/` before an end above other blocks an error | [113-silent-words.md](113-silent-words.md) |
| #45 | Tormach: an arc's start and end radii may differ by 0.0002 in in an inch program, 0.002 mm in a metric one | [45-tormach-inch-arc.md](45-tormach-inch-arc.md) |
| #51 | An arc whose radii differ by exactly the limit passes, except where long G91 chains far from zero carry more float rounding than the fixed allowance: the allowance is far below the limit, the limits unchanged | [51-arc-radius-rounding.md](51-arc-radius-rounding.md) |
| #108 | Haas: a G0 as the lead-in of G41 or G42 is an error that says to use G1, because the page records of two Haas manuals disagree | [108-haas-g0-lead-in.md](108-haas-g0-lead-in.md) |
| #235 | Haas: a G0 as the lead-out after G40 is an error too, by the same two manuals | [235-haas-g0-lead-out.md](235-haas-g0-lead-out.md) |
| #101 | Words that were dropped or read as a move in silence (work offsets, G93 with no F, tool numbers, R beside I/J, axis words of G5.1, G43.1 and G50.1, repeat counts, M61): an error, or a warning where no cut depends on it | [101-silent-words.md](101-silent-words.md) |
| #54 | Drill and spot drill angles assumed only when asked (the page asks for 118 and 90), only for a comment that matches the grammar of a plain drill in full, never for a tool that taps, and only when every comment of the tool agrees; one warning and a list that is never cut name every such tool | [54-drill-angles.md](54-drill-angles.md) |
| #100, #102, #103 | Two codes of one modal group, a line with only text, a code with two decimals, a cycle code that the facts do not give and a Z or R kept across G90 and G91 (but for a Haas row of holes) are errors, and none is run as a guess | [100-block-codes.md](100-block-codes.md) |
| #59, #85 | A tap is read from its comment only when it gives the thread in full and agrees with D; Centroid G68 is run only with X, Y and R | [59-tap-comments.md](59-tap-comments.md) |
| #16 | A tap or a thread mill removes nothing and is checked against its hole and pitch; what is an error; the threads in the JSON report | [16-threads.md](16-threads.md) |
| #105, #106, #107 | A cut after M6, M0 or M1 with no new M3, and with S0 or no S: an error where a fact says that the spindle stands still, else a warning; G4 with no time or a negative one | [106-spindle-stopped.md](106-spindle-stopped.md) |
| #114 | A cut with no F, with F0 or with no F since the feed mode changed, and a cut after the tool length offset is cancelled: an error where a fact says so, else a warning; an H that is not the tool number is a note | [114-feed-and-length.md](114-feed-and-length.md) |
| #154 | A cut with the length offset of another tool, after `G43 H0` or a G43 with no H, before the first offset of the program, or after a machine position on FANUC: an error where a page says that the height is wrong, else a warning | [154-length-offset-unsure.md](154-length-offset-unsure.md) |
| #1 | Cutter compensation (G41/G42) in G17: the radius of tool D of the tool table, an arc around an outside corner, the crossing of the offsets at an inside corner, a straight lead-in and lead-out, and an error for each case that is not followed | [1-cutter-comp.md](1-cutter-comp.md) |
| #17 | The shank, the holder and fixture boxes: checked only when the user describes them, each hit an error, a note names what was not checked | [17-holder-fixture.md](17-holder-fixture.md) |
| #21 | The cycle time is an estimate: the assumed machine times are named and can be set, what has no time is listed, and it changes no verdict; the report gets `time` | [21-cycle-time.md](21-cycle-time.md) |
| #33 | Every text in a catalog for each language, English first, on the lookup of the CamCraftLabs plugins; `--lang`, else the locale; the JSON keys, rule ids and coded values stay the same in every language | [33-language-catalogs.md](33-language-catalogs.md) |
| #75 | `--rebuild` and the later converter fixes ported from CamCraftLabs commit by commit; the pin moves to `083ca6a5` (since #140 it is `50b9f7a8`); a rebuilt model that differs fails the verdict | [75-rebuild-port.md](75-rebuild-port.md) |
| #30 | `--rebuild` writes equal holes as one hole and a SolidCraft pattern: only where the program drills, at most 0.005 mm off, checked where the pattern puts them; the report gets `rebuild.patterns` | [30-hole-patterns.md](30-hole-patterns.md) |
| #131 | A program line ends with LF, also with carriage returns directly beside it (CR LF, LF CR CR); a carriage return inside a line of a program or a tool table is refused; LF in every clone, and a Windows job in CI | [131-line-ends.md](131-line-ends.md) |
| #133, #138 | Centroid G51 is run only with the centre of each axis that it scales or mirrors; a cycle code with no axis word is an error on Mach3 and Mach4 | [133-centre-and-bare-cycle.md](133-centre-and-bare-cycle.md) |
| #140 | The pin moves to `50b9f7a8`, whose STEP reader reads SolidCraft's drill points; its tokenizer ends a line at a carriage return, so ours are taken off before it | [140-step-pin.md](140-step-pin.md) |
| #141 | An arc that starts at a number of another work offset is an error without a travel too, on every control; a helix whose other axis does so is a warning | [141-arc-after-offset.md](141-arc-after-offset.md) |
| #151 | The SolidCraft design: at most half of the memory that SolidCraft takes to update it, format 95, a coarser part and a thinner path where needed, and said; checks on every move and the full grid; CI also with SolidCraft's newest release | [151-design-size.md](151-design-size.md) |
| #120 | What an R in G91 counts from on each control, the shift at the bottom of a bore (Q, I, J) and Haas Setting 52 in the travel check: past the travel, a place that a setting allows is an error and one that only a doubtful reading gives is a warning | [120-travel-in-cycles.md](120-travel-in-cycles.md) |
| #142 | A tag `v<version>` on main publishes `gcode-sim` for four systems, unsigned and without the STEP reader, with SHA-256; a manual run publishes nothing | [142-release.md](142-release.md) |
| #162 | Release 0.2.0: the downloads stay `gcode-sim` only, so the changelog says which lines are for `sheet-sim`; the plugin has the version of the other crates, and a test compares it; known gaps are named | [162-release-0.2.0.md](162-release-0.2.0.md) |
| #27 | `sheet-sim`: M212 or M213 with the torch on is the warning `stop-with-torch-on`, because the pause depends on an adapter that the program does not name | [27-plasma-pauses.md](27-plasma-pauses.md) |
| #156 | `sheet-sim`: a contour with a flat lead-in passes only when it closes exactly and nothing else of the path is in it; a corner of the lead-in within two kerfs of the contour stays refused; text after the end is an error on plasma and waterjet too | [156-flat-lead-in.md](156-flat-lead-in.md) |
| #183, #182 | `sheet-sim`: what 0.2.0 refuses does not pass with a warning: metal left in a notch is an error, and so are, behind a flat lead-in, a bend in it, a side that slants and a step of up to 5 kerfs; `--may-stay` allows scrap in one notch, by a place that the user gives | [183-metal-left-in-a-notch.md](183-metal-left-in-a-notch.md) |
| #186 | `sheet-sim`: a piece missed at the mouth of a notch is the warning `open-cut`, with its place, when one cut goes round the piece and the part, and no error: a lead or an overcut of a right, open notch can have the same path; a gap within `--tabs` is a tab there too | [186-missed-piece-in-one-cut.md](186-missed-piece-in-one-cut.md) |
| #188 | `sheet-sim`: the same warning when the mouth is cut in line with the top of the part, after the notch: the loop round the part is also looked at the other way round; a forgotten side at the mouth and a piece hardly wider than its gap stay a limit | [188-missed-piece-in-line.md](188-missed-piece-in-line.md) |
| #190 | `sheet-sim`: the warning of #188 also when the same cut goes round a larger part: a loop is compared with the parts along it, not with the largest part of the cut; two more limits are named | [190-missed-piece-beside-a-larger-part.md](190-missed-piece-beside-a-larger-part.md) |
| #220 | `sheet-sim`: the warning of #188 also when the lead-out or the link crosses the lead-in over the mouth: what the leads cut off there counts as the sheet; a lead that ends on the other one stays a limit | [220-crossing-leads.md](220-crossing-leads.md) |
| #162 | Release 0.2.0, second part: the changelog starts with "Please update" and the eight kinds of wrong program that 0.1.0 passed, and says what to do with an M code of the machine's builder; an H that an Okuma block takes is not called lost | [162-please-update.md](162-please-update.md) |
| #160 | Macro variables: one that a call with `/` changes is not known after it; Haas #800 to #999 and #10000 to #10999, with their two names; a setting beside an O number or after a comment is run, with a warning where no page says it; a written S below 0 is reported with no cut too | [160-macro-places.md](160-macro-places.md) |
| #13 | An indexed A axis: one height map for each angle; the way that A turns comes from a page (Haas) or from the user, never from a guess; what is an error when A turns; the JSON report gets a part `bar`; web page and plugin not yet | [13-indexed-axis.md](13-indexed-axis.md) |
| #195 | Macro variables: a value set in a line or call with `/` is known in the lines that the same switch skips, and not outside them; `/#100=-5.` is run under this rule; `/2` stays an error, no fact gives it | [195-switch-values.md](195-switch-values.md) |
| #204 | Words after a `;` are an error on FANUC and Haas, where it starts no comment, and a warning where no page was found; they are never run as a guess. An open comment on FANUC is an error, because it goes on over the next lines | [204-second-block.md](204-second-block.md) |
| #148 | Two M codes in a block are an error on Haas, Centroid and Mach4, whose facts allow one; M19 beside M3 or M4 is a warning where no fact gives the order; `:1234` is still not read as a FANUC program number | [148-two-m-codes.md](148-two-m-codes.md) |
| #177 | A crate is published only when MIT and Apache-2.0 are enough for its whole licence expression; pushes to `main` build and deploy the page one after the other; `--locked` on each cargo command, because cargo does not know `CARGO_LOCKED` | [177-ci-gaps.md](177-ci-gaps.md) |
| #166 to #173 | Programs that passed in silence: a cycle that starts below R, G53 in G91, a rapid that is not straight, a cut at an unknown Z, M codes and words that nothing reads, no G90 or G17, an arc that does not close, an open comment, no M30: an error where a page or a setting makes it unsafe, else a warning | [166-false-passes.md](166-false-passes.md) |
| #202 | IF, WHILE and GOTO are followed on FANUC and Haas with the values that the program sets; a jump in doubt is an error and is not guessed, and a loop with no end is stopped | [202-macro-control-flow.md](202-macro-control-flow.md) |
| #205, #229 | Functions in macro formulas on FANUC and Haas: an angle whose range depends on a setting is an error, and each line with FIX or FUP of a whole number has a warning | [205-macro-functions.md](205-macro-functions.md) |
| none | The demos in `examples/`: what is published and where it comes from, no private test part | [demos-gallery.md](demos-gallery.md) |
| none | Test part 4's program and model as a public demo, unchanged, with the owner's permission | [part4-demo.md](part4-demo.md) |
| none | What CI runs for a change of text alone, the required check `rust`, and the tests in a slightly optimised build | [faster-ci.md](faster-ci.md) |
