# data/ncfacts: the control facts that gcode-sim reads

The first nine files are copied unchanged from [CamCraftLabs](https://github.com/mkinney/CamCraftLabs) `data/ncfacts/` at commit `290a96c359582db597227cd9b3f6ef08a7147450` (Apache-2.0). Each line is one claim about a control, in our own words, with the manual and page it comes from; the format is ncfacts v0 (CamCraftLabs `docs/ncfacts.md`).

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
| `mazak-eia-iso.jsonl`, `mazak-eia-iso-640m.jsonl` | `mazak` |
| `okuma-osp-p300.jsonl` (a selection) | `okuma` |
| `okuma-osp-p200m.jsonl` (a selection) | `okuma`: the rules of arcs, G4, G15, G16 and the power-on modes |
| `sinumerik-828d-mill.jsonl` | `sinumerik` |
| `sodick-edm.jsonl` | `sodick-mark25` and `sodick-ln2w` of `sheet-sim` (the `qualifier` says which) |

`haas-rotary.jsonl` is a **selection** of one line of the 346 of that file at CamCraftLabs commit `4edd53b98fb23c5b7ab00c09f17b2e68dfdf55c4`, unchanged: the direction of A on a Haas rotary (#13). No `--control` names it; `src/rotary/mod.rs` uses its page.

`sodick-edm.jsonl` is the whole file, unchanged, at CamCraftLabs commit `c9674a64d050c25b34343b318ac504ba138dcdec` (#28).

`sinumerik-828d-mill.jsonl` is a **selection**: 82 lines of the 6,399 of that file at the same commit, each line unchanged. They are the facts of the words that gcode-sim reads or names for this control (#5). To read more of its language, copy the lines (or the whole file) from CamCraftLabs.

The two Mazak files are **selections**: 88 lines of the 1,931 and 11 lines of the 2,025 of those files at the same commit, each line unchanged. They are the facts of the codes and rules that gcode-sim uses for this control (#7); the second file is there for M2 to M9, M19, M30 and the T word. To read more codes, copy their lines (or the whole file) from CamCraftLabs.

The two Okuma files are **selections** too, from the same commit: only the lines that the Okuma reader (`src/okuma*.rs`) uses, each unchanged and in the order of the whole file (#8). gcode-sim reads the codes of `okuma` from the P300 file; the P200M file is there for its pages.

The file for each control is named by `facts_id` in `src/dialect.rs` (the second Mazak file in `src/mazak.rs`). CamCraftLabs is where facts are added and checked: fix a fact there first, then copy the file here again with the new commit in this README. Do not edit these copies.

`gcode-sim --facts data/ncfacts` uses them to report a G or M code that the control's facts do not name. `tests/cutting.rs` reads them.
