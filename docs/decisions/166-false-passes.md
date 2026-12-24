## #166 to #173 - Eight kinds of wrong program that passed in silence

All eight passed with no message at 1f147a7, on the command line, the web page and the plugin.

**Decided.**

An error where a page says that the control goes wrong or stops, where a setting that the program does not state decides about a collision, or where nothing says what the code does. A warning where only a doubt is left. What is not known is never run as a guess that looks safe.

1. **A canned cycle that starts below R (#166).** LinuxCNC, PathPilot and Mach3 go up to R first. FANUC and Haas move in X and Y first, so the tool can go through the stock. For Centroid, Mach4 and grblHAL no page gives the order: the lower path is run, which meets all that the higher one can, with a warning. Mazak keeps its error.
2. **G53 in G91 (#167)** is an error and is not run: the tool stays where it was, so a later rapid through the stock is found too. On Grbl and grblHAL it is a warning and the move is run. Mazak keeps its own rule.
3. **A rapid in two or three axes (#168)** is also looked at along the path with equal axis rates, but only when the straight line is clear and the start is known. It is a finding only when that path meets the stock, a fixture, or a described shank or holder: an error where a setting decides (Haas, FANUC), a warning where no page says it, nothing where the line is straight. Centroid moves Z apart, up first and down last, so there only X and Y together are looked at, at the higher Z: a warning.
4. **A feed move in X or Y at a Z that is not known (#169)** is an error, one for a row of such moves. **G53 to a machine Z other than zero** is a warning.
5. **M codes (#170):** each control has a list of the codes that a page names as harmless. All others are errors, and the text says whether a page names the code or none does. Centroid M200 and M201 are stops, as M0. Codes that switch an output are warnings, and so is M19 where no page of the control gives it. Centroid M25 alone is run as Z to its home. **P, Q, D, E and H words that nothing takes** are warnings, but for E on the controls that refuse it or read it as a work offset. An arc takes no E; PathPilot M59 does. The P of G54.1 is the number of the offset.
6. **No G90 or G91, no G17 to G19 (#171):** one warning each, at the first block that depends on it.
7. **An arc whose radii differ on FANUC, Haas and Centroid (#172):** a warning above both 0.005 mm and 0.1 % of the radius, an error above 0.5 mm.
8. **Text (#173):** an E as an exponent, a comment that is not closed (an error on LinuxCNC, PathPilot and Mach3, else a warning), a Ctrl-Z with text after it, and a program with no M2, M30 or closing `%` (warnings).

The new rule ids in the report are `rapid-dogleg`, `machine-height`, `m-code-unsure`, `distance-unset`, `plane-unset`, `comment-open`, `end-of-file-mark` and `no-program-end`.

**Why.** Facts are `data/ncfacts/` claims or manuals that were opened for this change. The page is the PDF page.

| Rule | Source |
|---|---|
| Up to R first | LinuxCNC Documentation p.963; PathPilot KB 1100MX p.16; NIST RS274NGC v3 p.31; Mach3Mill section 10.7.24.1 |
| X and Y first | FANUC B-64694EN-2/01 p.38; Haas 96-8210 p.462 and Workbook p.81 (for a start below R: the issue) |
| G53 is absolute; no word on G91 | LinuxCNC p.954; NIST p.29; Mach3Mill p.127; Mach4 p.45; Centroid p.252; Haas 96-8210 p.392; Grbl wiki p.5; grblHAL p.11 |
| G53 in G91 is incremental on Mazak | H740PB0041E p.303 |
| Rapid path | Haas 96-8210 p.356 and p.551 (Setting 335), Workbook p.36; FANUC D74F-0210 p.129 (parameter 1401); Z apart: Centroid p.241; straight: LinuxCNC p.931, KB 1100MX p.5, Mach3Mill p.120 |
| M codes | a page for each code in `src/m_codes.rs`; M7 on FANUC: NIST p.39 |
| E | LinuxCNC p.960, p.982 to p.984; NIST p.15 and p.16; Mach3Mill p.113; Centroid p.192; Haas 96-8210 p.356, Workbook p.31; PathPilot KB G64/M59 Guide p.1 |
| P of G54.1 | Mazak H740PB0041E p.316; PathPilot KB 1100MX p.13 |
| Modes at the start | FANUC B-64697EN/01 p.256 (parameter 3402); LinuxCNC p.928 |
| Radii of an arc | FANUC D74F-0210 p.110 (parameter 3410, alarm PS0020); the numbers: LinuxCNC p.934 |

**No source could be opened** for these, so the answer is "not known", as an error or a warning: the order below R on Centroid, Mach4 and grblHAL; G53 in G91 on each control but Mazak; the rapid path on Mach4, Mazak, Grbl, grblHAL, Okuma and SINUMERIK, and of X and Y together on Centroid; the arc limit of Haas and Centroid; M19 on FANUC and Mach3.

**Dropped.**
- *A warning for each rapid in two axes below the stock top.* An ordinary rapid beside the part would get it. Only a path that hits something is reported.
- *A warning for M codes that nobody knows.* A warning does not fail the verdict, and the code may jump (`M96` on Haas) or move the tool.
- *An error for a missing G90 or G17.* No page says that the machine is in another mode; most start in these.
- *G28 in G91 like G53.* `G91 G28 Z0` is the usual way home, and the pages give it.
- *Rapid rates as an option.* It is a new input; equal rates find the case of the issue. The limit is in the report.

**Cost to change.** Each rule is a small file with its own texts: `src/cycle_start.rs`, `g53_mode.rs`, `dogleg.rs`, `m_codes.rs`, `start_modes.rs`, `arc_doubt.rs` and `lost_words.rs`. A new fact changes one line of a table there. The checks of point 8 and the start modes of point 6 are not in the readers of Okuma and SINUMERIK. Tests: `tests/false_passes.rs`, `tests/silent_blocks.rs`, `tests/right_blocks.rs`, `convert/tests/false_passes.rs` and the plugin case `own-below-r`.
