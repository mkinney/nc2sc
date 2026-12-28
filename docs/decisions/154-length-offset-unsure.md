## #154 - A cut at a height that the tool length offset may not give

What [114-feed-and-length.md](114-feed-and-length.md) left out. The rule is the same: an error where a fact of the control says that the height is wrong, a warning where no fact settles it, all as `length-cancelled`. The facts are in `data/ncfacts`, by PDF page.

**Decided.**

| Case | Finding | Fact |
|---|---|---|
| Another tool comes into the spindle and cuts with no G43 of its own | LinuxCNC: an error when a Z in G90 was given since, else a warning. The others: a warning | LinuxCNC 2.9.7 p.979: M6 does not change the offset; p.982: nor does M61. Haas 96-8210 p.380: newer software changes the offset with the tool, older software does not |
| A tool cuts with no offset, and a later line of the program takes one | A warning at the first cut of each such tool | None: it can be the reference tool |
| `G43 H0` on PathPilot, Mach4 and grblHAL | A warning | No page says if it cancels, or is the offset of the tool in the spindle as on LinuxCNC (p.952) |
| FANUC: a cut after Z went to a machine position with G28, G30 or G53, with no G43, G44 or H since | A warning | B-64694EN-2/01 p.119: the offset of that axis is cleared; P5001#6 decides if it comes back in the next block or only with H, G43 or G44 |
| An H alone after H0 on Haas, Mazak and Mach3 | A warning, as before | Still no page. Haas Workbook p.31 says only that H needs G43 or G44, not if H0 ends them |

**G43 with no H** is read by the fact of the control:

| Control | What it takes |
|---|---|
| LinuxCNC (p.952), PathPilot (UM10770 p.95), grblHAL (p.9) | The offset of the tool in the spindle: no finding |
| Mach3 (p.127) | Zero: it cancels, as H0 does |
| Centroid (CNC12 p.193) | The last H, which stays until another H. After H0 that is zero, so it cancels. With no H so far: a warning |
| FANUC (p.113), Haas (96-8210 p.380) | They need an H, and no page says what they do without one: a warning |
| Mazak, Mach4 | No page: a warning |

**No finding**, so that ordinary programs stay quiet:

- G43 with the H of the new tool, before, in or after the block of M6;
- the same tool loaded again, and the first tool when it comes back with its own offset still in force;
- a tool that was given H0 where H0 cancels: it is meant to have no length;
- a program that never takes an offset.

Each other tool that cuts with an old offset is told once, not only the first one. So is each tool that comes after a `G43 H0` or a G43 with no H that is not sure, or after a G49 (#216).

On FANUC an offset that was cleared stays cleared while another tool is in the spindle, and a G28, G30 or G53 given with that other tool clears it too (#216). When its tool comes back and cuts with no G43 or H since, that is the warning of the table.

**Why.** Each case gave PASS with no message, and the tool can be off by its whole length or by the difference of two lengths.

**Dropped.**

- An error for the offset of another tool on every control: only LinuxCNC has a page that says that the change leaves it. PathPilot is built on LinuxCNC, but its own pages do not say it.
- An error after G28, G30 or G53 on FANUC: with P5001#6 = 1 the program is right.
- The same warning on Mazak: it reads like FANUC, but no page of it says that the offset is cleared.
- Silence for a G43 with no H when the offset of the tool is in force already: no page says that FANUC or Haas keep it.

**Cost to change.** A new fact changes one arm in `offset_taken`, `zero_cancels` or `cut_after_cancel` in `src/length_cancel.rs`. The tests are in `tests/length_unsure.rs`.
