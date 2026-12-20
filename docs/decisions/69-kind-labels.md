## #69 - every new issue gets a kind label

**Decided.** AGENTS.md asks for exactly one of `bug`, `enhancement` or `documentation` on each new issue. The converter problem form adds `bug` next to `nc2sc`.

**Why.** `coor next` gives no issue that lacks a label its pick order ranks (NeoTech/agent-swarm#534). The form is for a program the converter read or showed wrongly, which is a bug. A label set by the form is visible in the repository. `nc2sc` marks the area, not the kind.

**Dropped.** Relying on `nc2sc` being ranked in the pick file, which is outside this repository: the issue would rank below every bug and enhancement.

**Cost to change.** One label in the form and one sentence in docs/REPORTING.md. A report that turns out to be a request is relabelled by hand.
