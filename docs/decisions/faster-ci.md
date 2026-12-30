## Faster CI - what runs for a change of text, and how the tests are built

**Decided.**

- **Text alone.** A pull request that changes only files on the list in `tools/ci/text_only.py` runs the job `rules` (line limit, links, tests of these two scripts) and builds nothing. The list has only files that no build, test, page or package reads. Everything else, and every doubt, runs everything: a new file, a text that a test reads (`CHANGELOG.md`, `docs/usage.md`), a list of files that cannot be read.
- **The required check** keeps its name, `rust`. It is now a small job that is green only when `changes`, `rules` and `tests` passed, or when only text is changed and `tests` was skipped.
- **The page.** A push to `main` always builds and publishes it, also for text: of the pushes that wait, GitHub keeps the newest ([177-ci-gaps.md](177-ci-gaps.md)), so a push of text can take the place of one of code.
- **The build of the tests.** CI compiles them with `opt-level = 1`. Debug assertions and overflow checks stay on, so the tests that a release build would skip or change are the same. All commands and all tests stay.

**Why.** Nearly all of the time went into running tests in an unoptimised build: about 27 of 30 minutes for each of two runs.

**Dropped.**

- `paths-ignore`: a required check that never starts stays pending and blocks the merge.
- One of the two test runs. The one with `--all-features` compiles nothing new, because the crate has itself with `step` as a dev-dependency ([668-step-mesh.md](668-step-mesh.md)). It costs little now, and it stays.
- The tests on several computers side by side: more jobs, and no longer needed.

**Known gaps.** When a program begins to read a file of the list, a person has to take the file off the list; no test finds that. An optimised build uses less stack, so a recursion that is too deep only in an unoptimised build is not found; the programs that we publish are release builds.

**Cost to change.** Two lines of `env` in `ci.yml`; one line in the list for each file.
