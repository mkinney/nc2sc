# data/ncfacts: the control facts that gcode-sim reads

These nine files are copied unchanged from [CamCraftLabs](https://github.com/mkinney/CamCraftLabs) `data/ncfacts/` at commit `290a96c359582db597227cd9b3f6ef08a7147450` (Apache-2.0). Each line is one claim about a control, in our own words, with the manual and page it comes from; the format is ncfacts v0 (CamCraftLabs `docs/ncfacts.md`).

| File | `--control` |
|---|---|
| `linuxcnc.jsonl` | `linuxcnc` |
| `tormach-pathpilot.jsonl` | `tormach` |
| `fanuc-0if-mc.jsonl` | `fanuc` |
| `centroid-cnc12.jsonl` | `centroid` |
| `haas-ngc-mill.jsonl` | `haas` |
| `grbl.jsonl` | `grbl` |
| `grblhal.jsonl` | `grblhal` |
| `mach3.jsonl` | `mach3` |
| `mach4.jsonl` | `mach4` |

The file for each control is named by `facts_id` in `src/dialect.rs`. CamCraftLabs is where facts are added and checked: fix a fact there first, then copy the file here again with the new commit in this README. Do not edit these copies.

`gcode-sim --facts data/ncfacts` uses them to report a G or M code that the control's facts do not name. `tests/cutting.rs` reads them.
