# Clean-room statement

nc2sc is built clean room. This page says what that means. The rules that contributors (people and agents) follow are in [AGENTS.md](../AGENTS.md#clean-room-the-same-as-camcraft-and-camcraftlabs).

nc2sc is independent. It is not affiliated with or endorsed by Tangency Labs (the makers of SolidCraft), Autodesk or any maker of a control. Product names belong to their owners and are used only to say what a file or a setting is for.

## Sources we allow

- Public G-code standards: RS-274 (the NIST RS274NGC v3 report) and ISO 6983.
- Machine-tool handbooks and published technical literature.
- Control manuals and control makers' public documentation, read for behaviour only.
- Public file-format specifications (STL, PLY, 3MF, zip).
- Our own notes, code and methods.

Code that came from [CamCraftLabs](https://github.com/mkinney/CamCraftLabs) (Apache-2.0) is named where it is used. Each source module starts with a comment that says where it comes from.

## What we do not use

- No Autodesk code, binaries, post files (`.cps`) or G-code output, from Fusion, HSMWorks or Inventor CAM. Not read, not decompiled, not traced, not copied.
- No probing-macro code from Renishaw or FANUC.
- No manual text and no manuals in this repository.
- No GPL or LGPL code (see below).

The `.cps` names in [the fixture manifest](../tests/fixtures/testpart/manifest.toml) are CamCraft's post files, not Autodesk's.

## How control facts are recorded

The facts are in [data/ncfacts](../data/ncfacts/README.md), one claim per line. A claim names:

- the control, and what the claim is about;
- the claim, with a note in our own words;
- the manual (`source`) and, where it is known, its `edition`;
- the page (`pdf_page`). This is the page index of the PDF, which may differ from the number printed on the page. For a web page it is the index of the page or section that was read;
- who or what extracted it (`extractor`; AI models are used for this), when, and its `trust` level. `page-checked` means that a checker pass compared the claim with the cited page and agreed.

Not every claim records an edition. None is filled in by guessing.

The facts are copied from CamCraftLabs, where they are added, checked and fixed.

## Where test programs come from

For now, test fixtures are our own hand-written G-code or CamCraft output only. No output of an open-source CAM program ([owner's answer](https://github.com/mkinney/nc2sc/pull/32#issuecomment-7869935443)).

- Our own G-code is inside the test code and in the demos of `examples/`, which list [where each file comes from](../examples/README.md#where-the-files-come-from).
- CamCraft output comes from CamCraft's own posts. CamCraft is a separate clean-room project with its own rules on what it may read.

Every file under `tests/fixtures/` is listed with its source and licence in [tests/fixtures/PROVENANCE.md](../tests/fixtures/PROVENANCE.md), and a test fails when one is not. The programs written inside the test code are covered there too. The general rule for fixtures is in [tests/README.md](../tests/README.md).

## The GPL boundary

nc2sc is [Apache-2.0](../LICENSE). No GPL or LGPL code is copied into it or linked into it. GPL and LGPL tools (for example LinuxCNC `rs274`, CAMotics or OpenCAMLib) may only be run as separate programs, in tests and harnesses, inside their own containers. The tests in this repository run none today.

## Reporting a problem with the converter

Never attach Autodesk-made G-code, a `.cps` file or probing macro code to an issue. The rule, and what to send instead, is in [REPORTING.md](REPORTING.md).

## If you think material was used wrongly

[Open an issue](https://github.com/mkinney/nc2sc/issues/new) and start its title with `clean-room:`. Say which file or line, and whose material you think it is. **Do not paste the material itself**: the repository is public. A pointer (title, part number, page) is enough.

We remove the material and say in the issue what we did. Removing a file does not remove it from the git history or from copies others have made; the issue will say what remains.
