## #66 - Operation headers of a plain drill: any work offset, and a message that names the comment

**Decided.**
- **The offset of a header may be any work offset that a post writes** (`plain_drill::OFFSETS`, `plain_drill::OFFSETS_P`). Before, only `G54` was taken, so a program in `G55` lost the assumed angle that the same program in `G54` got. The header is a comment, and its offset says nothing about the tool, so one list serves every control:

  | Offset | Control | Facts (`data/ncfacts`, manual page) |
  |---|---|---|
  | G54 to G59 | all | `haas-ngc-mill.jsonl` (Mill Programming Workbook 2015 p.51), `fanuc-0if-mc.jsonl` |
  | G59.1, G59.2, G59.3 | LinuxCNC, PathPilot | LinuxCNC Documentation 2.9.7 p.954; Tormach KB, Programming - 1100MX p.13 |
  | G54.1 P1 to P500 | PathPilot, FANUC (at most 300) | Tormach KB, Programming - 1100MX p.13; D74F-0210-PB11/02.1 p.106 |
  | G154 P1 to P99 | Haas | 96-8210 Rev V p.355 |
  | G54 P1 to P12 | Centroid | CNC12 mill manual p.253 |

  The form is exact: the code, one space, `P` and a number of the range with no leading zero, in any case, and nothing after it. Any other text there (`G53`, `G55 tap`, `G54.1 P0`) is not understood, as before.
- **No other header kind.** Only `DRILL` stays on the list. A kind that is not known to be a plain drill could be a tap or a reamer, and then an assumed angle would turn an error into a pass (#54).
- **The message says which comment is not understood.** When every comment of the tool that can be read says the same tool, the comments do not disagree. The message now is `T8: gcode-sim cannot tell what tool this comment means: line 3 ... So it does not use what it can read: line 1 ...`. When two comments that can be read say different tools, the message is the earlier one, `the program's comments do not all say the same tool`. The rule name stays `tool-comments-disagree` in the two cases, so reports, the cap of 19 tools and the converter do not change. The line for the tools after the cap fits both cases: `and N more tools whose comments cannot all be read as the same tool`.

**Why.** The issue left the scope to the owner. This is the recommended option, taken unattended: it takes in only offsets that a page-checked fact names, and it does not touch the name or the kind, which are what keeps a tap out.

**Dropped.** A list for each control: the header is never run, and a post for one control may be checked on a different one. G110 to G129 of Haas (the older names of G154 P1 to P20): the CamCraft post writes G154. G505 and later of SINUMERIK: that post writes its header after `;`, and a comment after `;` is never understood (#54).

**Tested.** `src/plain_drill.rs`: each offset taken, and 27 that are not. `tests/drill_headers.rs`: the program of the issue on each control, headers that are not a plain drill, and the two messages.

**Cost to change.** One line in `OFFSETS` or `OFFSETS_P`; the message is `comments::disagreement`.
