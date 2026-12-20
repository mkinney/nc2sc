## #39 - Files and lines over a fixed size are refused

**Decided.** gcode-sim refuses, with a message that names the limit:

| Input | Limit | Constant in `src/limits.rs` |
|---|---|---|
| a program | 64 MiB | `MAX_PROGRAM_BYTES` |
| a line of a program, its comments included | 64 KiB | `MAX_LINE_BYTES` |
| a tool table | 1 MiB | `MAX_TABLE_BYTES` |
| a model file, STL or STEP | 256 MiB | `MAX_MODEL_BYTES` |

The command line, and the job-card example, read no more of a file than its limit; job-card's job list has the limit of a tool table. The library refuses a model file over its limit in `read_stl` and `read_step`, whoever reads the file; `interpret` and `interpret_up_to` read no program over its limits and give one error, `too-large`, and no moves. The web page keeps its lower limit of 16 MiB for a program and takes the same limit for a line. Program text in an issue, and tool table and STL text in an error, is cut to 80 characters, as a quoted comment already is (#54). The interpreter splits one line at a time into words.

**Why.** There was no limit, so one wrong or hostile file could fill the memory, and a macro line of 50 MB was copied in full into the report. The limits are bounds of the simulation, not of a control. They are our own numbers, chosen to be far above normal files: 64 MiB is more than 2 million lines such as `G1 X10.0000 Y10.0000 Z-1.0`, and a binary STL of 256 MiB has about 5 million triangles.

A refusal is safer than reading a part of the file: a program that is cut short could pass.

**Dropped.** A limit on one word: a word is never longer than its line, and an issue shows at most 80 characters of it. A lower limit for a line: a comment may list thousands of tools, and the tests have one.

**Cost to change.** One number each in `src/limits.rs`, and the lines in the README and `docs/web-page.md`.
