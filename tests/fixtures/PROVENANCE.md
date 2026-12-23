# Where each test fixture comes from

The rule, for now: test fixtures are our own hand-written G-code or CamCraft output only. No output of an open-source CAM program ([../README.md](../README.md), which also covers models). `../provenance.rs` fails when a file here has no row, when a row has no file, and when a row has no source or licence. Paths are relative to this folder.

| File | Source | Licence |
|---|---|---|
| `plasma/center_punch_before_profile.nc` | CamCraft output (its Tormach plasma post), copied unchanged from its `crates/app/tests/golden/nc/tormach-plasma/` at commit `313f4f7ebe5360346686ffaf28eeb4cc2ee1e9e8`; SHA-256 `2e00826e8ec3c3640c3eacf5ce961d6626f7736fef809b6ee068742dcaa137c7` | Apache-2.0 |
| `plasma/plasma_plate_with_holes_control.nc` | CamCraft output (its Tormach plasma post), copied unchanged from its `crates/app/tests/golden/nc/tormach-plasma/` at commit `313f4f7ebe5360346686ffaf28eeb4cc2ee1e9e8`; SHA-256 `d889975b005d78c6270d5ce0cadb509bf3cdae48a328cc484454d35adce7686a` | Apache-2.0 |
| `plasma/plasma_plate_with_holes_mm.nc` | CamCraft output (its Tormach plasma post), copied unchanged from its `crates/app/tests/golden/nc/tormach-plasma/` at commit `313f4f7ebe5360346686ffaf28eeb4cc2ee1e9e8`; SHA-256 `808a0066bd198cb48b863709306fd34dce40f3ccf3caa455cf309bb1db27f8e3` | Apache-2.0 |
| `testpart/fanuc/fanuc.nc` | CamCraft output (its FANUC post, commit `49a77a95ad9a0b6d1fe9a151646695b197915984`), test part LABS-TP1; copied from CamCraftLabs | Apache-2.0 |
| `testpart/haas/haas.nc` | CamCraft output (its Haas post, same commit and part); copied from CamCraftLabs | Apache-2.0 |
| `testpart/linuxcnc/linuxcnc.nc` | CamCraft output (its LinuxCNC post, same commit and part); copied from CamCraftLabs | Apache-2.0 |
| `testpart/manifest.toml` | Written by CamCraftLabs `support/testpart/make.py`: the record of the run that made the programs above | Apache-2.0 |
| `thin_tube.step` | Our own model, not G-code: CamCraftLabs test part `data/machinability/parts/thin_tube.step`, written by its generator `make_parts_plain`; copied unchanged at commit `d026dabd6b08cdb663280bbdb535befd0ff83b30` | Apache-2.0 |
| `wire/edm_test_2axis.nc` | CamCraft output (its Sodick LN2W post, on its own test part), copied unchanged from its `crates/app/tests/golden/nc/sodick-ln2w/` at commit `1bb5cbfd1d03c142020e04815a37f87aca20e5f3`; SHA-256 `528e713030aea05368ec221f76a201e52bc962759e6646cac9f3061c806dcb92` | Apache-2.0 |
| `wire/edm_test_2axis_offset.nc` | CamCraft output (its Sodick LN2W post, on its own test part), copied unchanged from its `crates/app/tests/golden/nc/sodick-ln2w/` at commit `1bb5cbfd1d03c142020e04815a37f87aca20e5f3`; SHA-256 `50ae0a893c2d66662a064680d626c76b50fe90061fa089995bbc637c8c33a0b0` | Apache-2.0 |
| `wire/edm_test_square_offset.nc` | CamCraft output (its Sodick LN2W post, on its own test part), copied unchanged from its `crates/app/tests/golden/nc/sodick-ln2w/` at commit `1bb5cbfd1d03c142020e04815a37f87aca20e5f3`; SHA-256 `87619e2590d33f51bfc067faa4767921aff4e00c1621909cccb7281ec2ff898a` | Apache-2.0 |
| `wire/edm_test_taper.nc` | CamCraft output (its Sodick LN2W post, on its own test part), copied unchanged from its `crates/app/tests/golden/nc/sodick-ln2w/` at commit `1bb5cbfd1d03c142020e04815a37f87aca20e5f3`; SHA-256 `e7a041e88865315e46d6fcebb7ab91604dc99fc6a1c0ee89d9805a6e05dd055d` | Apache-2.0 |
| `wire/wire_dxf_die_circle.nc` | CamCraft output (its Sodick Mark 21 post, on its own test part), copied unchanged from its `crates/app/tests/golden/nc/sodick-wire/` at commit `1bb5cbfd1d03c142020e04815a37f87aca20e5f3`; SHA-256 `62f2ceb99d7a0cd93a2744e684efd31619b6b3e4e9de0b4ded1ce947ba45f38e` | Apache-2.0 |
| `wire/wire_dxf_die_circle_arc_lead.nc` | CamCraft output (its Sodick Mark 21 post, on its own test part), copied unchanged from its `crates/app/tests/golden/nc/sodick-wire/` at commit `1bb5cbfd1d03c142020e04815a37f87aca20e5f3`; SHA-256 `6c2d7b87f247502060696c3bd214a8583e431ca79811b9e54f8806085b90d224` | Apache-2.0 |
| `wire/wire_dxf_punch_fillet.nc` | CamCraft output (its Sodick Mark 21 post, on its own test part), copied unchanged from its `crates/app/tests/golden/nc/sodick-wire/` at commit `1bb5cbfd1d03c142020e04815a37f87aca20e5f3`; SHA-256 `2bca19e858a4a6396abb3fcc3e3942bf9c44293205b8f7c7e904a90145ddc72d` | Apache-2.0 |
| `wire/wire_slug_punch.nc` | CamCraft output (its Sodick Mark 21 post, on its own test part), copied unchanged from its `crates/app/tests/golden/nc/sodick-wire/` at commit `1bb5cbfd1d03c142020e04815a37f87aca20e5f3`; SHA-256 `101ea43d88985760076331f4ea46075ef0647a57a8e6550db2a88c043b3930ff` | Apache-2.0 |
| `wire/wire_slug_punch_passes.nc` | CamCraft output (its Sodick Mark 21 post, on its own test part), copied unchanged from its `crates/app/tests/golden/nc/sodick-wire/` at commit `1bb5cbfd1d03c142020e04815a37f87aca20e5f3`; SHA-256 `2657de20179442f6d68887b965da39831c5d2930bb184d1cdc1beda35440909a` | Apache-2.0 |

## Programs that are not files here

The other G-code programs, tool tables and box models that the tests use are written inside the `.rs` files of [`tests/`](..): written by us for these tests, or generated by the test code when it runs. Licence: Apache-2.0.
