## #174, #175, #176 - The command line, its files, and the limits of a run

**Decided.**

1. **One program, and no word that is not known.** `gcode-sim` and `job-card` refuse a second program, and `gcode-sim` refuses a `--format` that is not `json` or `brief` (exit 2). `job-card` also refuses a program beside `--jobs`. A number that is not finite is refused in every option (#176).
2. **The files of an earlier run go first.** Before it reads the program, a run removes each file that it could write for that program. It writes the new files under temporary names, and gives them their own names when all are written, the report last. So a run that fails leaves no report that speaks for another program. A usage error (a wrong option) is found before that and removes nothing.
3. **An output never replaces an input** (the program, the tool table, the model, the job list): the run is refused, and nothing is removed. A link in the output folder is replaced, and what it points to stays as it is.
4. **File names.** `sheet-sim` writes `<name>.sheet.solidcraft.json`; `<name>.solidcraft.json` is only `gcode-sim --rebuild`'s. A name that is not UTF-8 is kept as it is. `job-card` names its files with `A-Z a-z 0-9 . _ -` only, and adds a number made from the whole name where it had to change one. In a list, the second program of one name is `part-2`.
5. **Text from a program is shown as text.** In messages, operation names and file names, a control character and a character that only sets the direction of the text are written out (`\x1b`, `\u{202e}`); a tab is a space. In the pages of `job-card` such text is never Markdown or HTML.
6. **Findings.** All are counted; of one rule at most 2,000 are held in memory, and the report lists the first 50, as before. After 1,000,000 errors the program is not read further: the error `too-many-findings`.
7. **The work of a cut is counted and limited.** Past the limit the run ends with the error `too-much-work`, which gives the line and the number of moves that are not simulated. It fails; it is never a shorter pass. The brief output always shows the errors that end a run. The limit is 10^13 units on the command line and 3 x 10^12 in the page and the plugin. In these two, Cancel now also works during the cut.

Counting the work costs time: `part4-cut.nc` at 0.05 mm takes 13.4 s, and 12.5 s before.

**Why.** A folder of outputs is read later, by people and by scripts, so what is in it must belong to the last run. A short program can call a subprogram very often, or use a very wide tool, and then runs for hours or fills the memory.

The work is counted and not timed, so a program gives the same report on every computer. One unit is one look at a grid column, about 1 ns. The programs of this repository, and long ones made for the measurement (a ball nose over a wavy surface of 100 x 100 mm):

| Program | Moves | Grid | Units | Limit / units |
|---|---|---|---|---|
| `part4-cut.nc`, 16,700 lines, the longest here | 57,318 | 0.1 mm | 8.8 x 10^9 | 1,130 |
| the same | 57,318 | 0.05 mm | 3.5 x 10^10 | 280 |
| every other example | up to 8,448 | 0.05 mm | up to 3.3 x 10^8 | over 30,000 |
| surface, 6 mm ball | 249,003 | 0.1 mm | 3.1 x 10^10 | 320 (page: 97) |
| the same | 249,003 | 0.05 mm | 1.2 x 10^11 | 81 |
| surface, 6 mm ball | 1,000,003 | 0.1 mm | 8.5 x 10^10 | 118 |
| the same, 6 minutes | 1,000,003 | 0.05 mm | 3.4 x 10^11 | 30 |
| surface, 20 mm ball, 9 minutes | 1,000,003 | 0.1 mm | 4.3 x 10^11 | 23 |

In the page and the plugin, 250,000 moves (their limit until #221; it is 1,000,000 now, so such a program can reach the limit of the work) that each cut every one of 1,000,000 columns (their limit) with a flat tool take 2.3 x 10^12 units, so a program of flat tools with no shank or holder described cannot reach the limit there. The check of a shank or a holder that goes below the top of the stock adds work of its own, and so does the search along a slope with the other shapes.

The limit of errors cannot refuse a good program: it has a million errors by then.

**Dropped.**

- A limit of 2 x 10^12 on the command line: the last row of the table has less than 5 times room, and at 0.05 mm it needs about four times as much work.
- A limit in seconds: the same program would pass on one computer and fail on another.
- A largest tool diameter: a wide face mill on a small part is right. The work has the same effect and refuses only what takes too long.
- To stop after 10,000 findings: a long program with one wrong mode has more, and its counts would no longer be exact.
- To tell apart two programs of one name in two runs of `gcode-sim` with one `--out`: a run cannot know that the earlier one was another program and not the last version of this one. The later run replaces the files; give each program its own folder.

**Cost to change.** `MAX_WORK` in `src/work.rs` and in `convert/src/limits.rs`, `MAX_ERRORS` in `src/found.rs`, and the lines in the README and in `docs/web-page.md`. The JSON report keeps its form; it has three new rule ids (`too-many-findings`, `too-much-work`, `stopped`). Scripts that read `sheet-sim`'s `<name>.solidcraft.json` need the new name.
