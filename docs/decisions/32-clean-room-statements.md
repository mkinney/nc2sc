## #32 - Public clean-room statements

**Decided.** The public statement is [docs/CLEAN-ROOM.md](../CLEAN-ROOM.md), with a short form in the README. Each file under `tests/fixtures/` has a row in [PROVENANCE.md](../../tests/fixtures/PROVENANCE.md), and `tests/provenance.rs` fails without one. [tests/README.md](../../tests/README.md) stays the fixture record that AGENTS.md names. A report that material was used wrongly is an issue whose title starts with `clean-room:`; the material is removed and the issue says what was done and what remains.

For now, test fixtures are our own hand-written G-code or CamCraft output only, with no open-source CAM output ([owner's answer, 2026-12-19](https://github.com/mkinney/nc2sc/pull/32#issuecomment-7869935443)). This closes the question that [668-nc2sc-reporting.md](668-nc2sc-reporting.md) left open. A reporter may still send a small program from an open-source CAM program to show a problem; it is not kept as a fixture.

**Why.** The repository is public, and the rules were written for contributors only. A reader, a rights holder or a fold-in reviewer needs to see what was used and whom to tell. ISO 6983 is named as an allowed source, not as one the code was written from, because the module comments cite RS-274.

**Dropped.** Moving the fixture record out of `tests/README.md`: AGENTS.md names that file. A `clean-room` label: a title prefix needs no repository setting and works for any reporter.

**Cost to change.** Edit the README section, the page and, for the fixture list, the test together.
