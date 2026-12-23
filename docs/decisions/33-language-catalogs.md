## #33 - Every text in a catalog for each language, English first

**Decided.**

- Every text that a user reads is in a catalog, by id. The code holds the id. This is the form of the CamCraftLabs plugins, and it uses their lookup, `findings::catalog`.
- One Rust catalog, in the `gcode-sim` crate, serves all four crates (`gcode-sim`, `convert`, `sheet`, `web`). English has one file for each source file (`src/catalog/en/`), collected by `build.rs`. The web page has its own small catalog (`web/page/en.js`) for its scripts; the texts that stand on the page stay in `index.html`, each under an id.
- `findings` becomes a direct dependency of `gcode-sim`. It is at the pinned CamCraftLabs commit and `nc-lint` brings it already, so no new code is downloaded or linked.
- **The JSON report keeps its form.** Keys, rule ids (`travel`, `not-simulated`), severities and coded values (`spot drill`, `position`) are the same in every language. Only the texts change with it: `text`, `message`, `title`, `summary`, the names of operations and features, and the `origin` of a tool.
- The language: `--lang <tag>` on the command lines, else `LC_ALL`, `LC_MESSAGES` or `LANG`; the browser's list of languages on the web page, which passes its choice to the converter. A language or a text that has no catalog is English, without an error.
- `tests/catalog.rs` and `web/tests/text.mjs` fail when a text is in the code, when an id has no text or a text no use, when a call does not give the placeholders of its text, and when a catalog of another language lacks a text.

**Why.** A finding that its reader does not understand does not stop a bad program. With the ids in one place, a language is one file, and the tests say what it lacks. One fragment for each source file keeps two pull requests apart that add texts for different files.

**Dropped.**

- A catalog for each crate: `convert` and `sheet` show the texts of `gcode-sim`, so one language setting has to hold for all of them.
- The language as an argument of each function: every check that makes a text would need it. It is one setting for the process, made once at the start.
- An error for a `--lang` with no catalog: the issue asks for English, and a run must not depend on the language.
- An id for the titles of the manuals: a title is the same in every language.

**Cost to change.** A program that searches the report for English words breaks when the user's language gets a catalog; it must read the rule ids, or run with `--lang en`. A new lookup needs a change only in `src/catalog.rs` and `web/page/text.js`.
