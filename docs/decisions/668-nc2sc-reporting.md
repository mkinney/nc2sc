## CamCraftLabs#668 - Clean-room problem reports for the G-code converter

Ported from CamCraftLabs PR #712 (`docs/decisions/668-nc2sc-reporting.md`), with the paths of this repository.

**Decided.** [docs/REPORTING.md](../REPORTING.md) says what a report of the converter may hold. The issue form "G-code converter problem" (label `nc2sc`) asks for a required confirmation that the report holds no Autodesk CAM G-code, no `.cps` file and no probing macro. Each test fixture has its source and licence in [tests/README.md](../../tests/README.md).

**Why.** The clean-room rules of [AGENTS.md](../../AGENTS.md#clean-room-the-same-as-camcraft-and-camcraftlabs) forbid reading Fusion 360 and HSMWorks output and posts, and using Renishaw or FANUC probing macro code. A user's report is a way for such a file to reach an author, so the rules must be seen before the user pastes. The draft given with the job for CamCraftLabs#668 also names Inventor CAM. Three points are added to the draft: the repository is public, manual text is not copied into a report, and forbidden text in the body of an issue (which cannot be hidden) needs the issue deleted.

**Dropped.** An automatic scan of reports for forbidden G-code: a scanner would need to know what those posts write, which we may not read. A rule only in the README: a reporter opens the form, not the README.

**Limits.** The checkbox is the reporter's own word. A blank issue or a comment skips the form, so the triage rules still apply. CamCraftLabs#668 says to develop and test only on G-code from CamCraft's posts and on examples written from control manuals; the draft also allows open-source CAM output with a compatible licence. No such fixture exists now, and the owner has to say which rule holds before one is added.

**Cost to change.** Edit the page, the form, the README limits and the fixture README together.
