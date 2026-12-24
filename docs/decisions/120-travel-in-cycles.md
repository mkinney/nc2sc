## #120 - The travel check follows each word of a cycle that moves the tool

**Decided.** Points 2, 3 and 4 of #120 are in [118-false-errors.md](118-false-errors.md), and an R alone in a cycle block in [98-cycle-blocks.md](98-cycle-blocks.md). This is the rest of point 1.

1. **What an R in G91 counts from** (`src/cycle_level.rs`), for the cut and for the travel:
   - **FANUC, Centroid, Mazak**: the Z before the first hole, as before.
   - **LinuxCNC, PathPilot**: the Z where the tool is at the start of the block. After G99, or after a G98 to an R above the first Z, each block goes on from the R before it. The repeats of one block keep its R.
   - **Haas, grblHAL**: no fact says it. The Z before the first hole is taken, as before. A block where the two readings differ is a warning (`cycle`), and with a travel the other reading past a limit is a second warning (`travel`).
2. **The shift at the bottom of a bore** (G76) is checked in X and Y. A setting decides the direction of Q, so the hole is checked with Q to each side. I and J on Haas have a direction and are checked as they are; under a rotation, mirror or scaling they are taken like a Q. A Q stays in force for the next cycle blocks. A Q in a block of its own is not stored on FANUC; on Haas and Centroid no fact says it, so the larger of the two counts. The shift is not cut. A real back bore (G87 on FANUC, Z above R) is refused before its shift.
3. **A place that the tool can reach by such a setting is an error** (`travel`) when it is past a limit, or makes the program longer than the travel. The text says "can go to" and names the setting. These places are not in `extents_mm`.
   **A place that only a doubtful reading of the program gives is a warning** (`travel`, "possibly too far"), never silence:
   - the other reading of an R in G91 on Haas and grblHAL;
   - a Q, I or J without a decimal point on FANUC, Haas and Mazak, in whole units. The control may read `Q500` as 0.5 mm, so the size in the smallest unit is the one that gives the error. On Centroid whole units are the rule;
   - on Haas, a Q of an earlier block when a later one gives I or J;
   - on FANUC, the Q of a block with K0: p.40 says that K0 stores the data, p.47 that Q is stored only in a block that drills.
4. **Haas Setting 52** lifts the tool above R to clear chips in G83, and in G73 with K and Q. No program shows how far, so with a travel this is a note (`travel-setting`).

**Why.** Each of these passed with nothing said. With `G91 G99 G81 X1. Z-10. R20.` from Z50 and two more `X1.` blocks, LinuxCNC goes to Z110; the report had Z70. The holes were also cut at the wrong depth. The facts, in our own words (`data/ncfacts`; the page is the PDF page):

| Rule | Fact |
|---|---|
| R counts from the first Z | `fanuc-0if-mc` G73 to G89 p.42 to p.64, G99 p.40; `centroid-cnc12` canned-cycle p.260; `mazak-eia-iso` canned-cycle R p.202 |
| R counts from the current Z | `linuxcnc` canned-cycle p.962; `tormach-pathpilot` canned-cycle p.16 (KB 1100MX) |
| The repeats keep R | [LinuxCNC G-code page](https://linuxcnc.org/docs/html/gcode/g-code.html), section 43.3 |
| The shift by Q, and its direction | `fanuc-0if-mc` G76 p.46 and p.47, G87 p.62 and p.63; `haas-ngc-mill` G76 p.405 and p.406; `centroid-cnc12` G76 p.258 and p.263 |
| Where a Q is kept | `fanuc-0if-mc` G76 p.47; `mazak-eia-iso` canned-cycle p.204 |
| A number without a decimal point | `fanuc-0if-mc` P3401#0 p.256 (B-64697EN/01); the table in [668-gcode-sim.md](668-gcode-sim.md) |
| K0 stores the data | `fanuc-0if-mc` K p.40 |
| Setting 52 | `haas-ngc-mill` G83 p.413; G73 Workbook p.98 |

The facts of Mazak give Q in G76 no meaning. It is read as a possible shift, because silence would be worse.

**Dropped.**
- An error for a Haas or grblHAL row of holes in G91 G99, also only when the other reading goes past the travel. That is an ordinary program, and a long enough row always goes past it in one reading, so it would be a false error.
- A warning in place of the error for the direction of Q. The shift is sure and only its side is in a setting, so the program does not show that it stays inside, and #18 already closes the check when a needed number is missing.
- A warning for Setting 52 on each G83: it would be on nearly every Haas drilling program.
- Listing the over-travel of an R alone where the control stops or may not drill. That block is an error already (`cycle-no-axis`), and the next hole has the new R.

**Cost to change.** Small. A fact for Haas or grblHAL moves it to one of the two other arms of `counts_from`. An option for a setting would replace the four sides by one. `travel-setting` is a new rule name in the report.
