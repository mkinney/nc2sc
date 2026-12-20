# Reporting a problem with the G-code to SolidCraft converter

The converter is `gcode-sim` ([usage](usage.md)). Thank you for reporting.

**nc2sc is an independent project.** It is not made, reviewed or endorsed by Tangency Labs, the makers of SolidCraft. Report problems with nc2sc here, not to them. If you are not sure which of the two has the problem, report it here first.

This project is built "clean room": its authors may not read certain G-code (the clean-room rules in [AGENTS.md](../AGENTS.md#clean-room-the-same-as-camcraft-and-camcraftlabs)). Please follow the rules below, or we have to delete the report unread. This repository is public, so anyone can read what you post.

Before you report, check [what the converter does not do](../README.md#what-the-converter-does-not-do-not-bugs).

## Never attach

- **G-code made by Autodesk Fusion, HSMWorks or Inventor CAM**, or any post processor file (`.cps`) from them, in full or in part, pasted or attached, also not in a screenshot.
- **Probing macros** from Renishaw or the FANUC probing option (for example `O9810`, `O9811` and the other `O9xxx` probe programs, or their calls with arguments).
- Customer drawings, part numbers, company names or anything you may not share.

If you only have such a file, do not send it. Describe the problem in your own words and make a small example instead (below).

## Good to attach

- A **small G-code file you wrote by hand**, or one made by CamCraft or by an open-source CAM program, that shows the problem. Ten to fifty lines is ideal.
- The **control** it is for (make and model, for example "Tormach PathPilot", "Haas NGC", "FANUC 0i-MF"), and if you know it, the manual and page that says how the control behaves for the lines in question. Say it in your own words; do not copy the manual's text.
- **Stock and origin:** stock size and where X0 Y0 Z0 is (top centre, corner and so on).
- **What you expected** and **what the converter showed**. A screenshot of SolidCraft is fine, as long as it shows only your example.
- The converter version (`version` in the JSON report, or the commit you built) and the SolidCraft version.

## Where

Open an issue with the [G-code converter problem form](https://github.com/mkinney/nc2sc/issues/new?template=nc2sc-problem.yml). It adds the labels `nc2sc` and `bug`.

## What the converter does not do (not bugs)

The list is in the [README](../README.md#what-the-converter-does-not-do-not-bugs). Please check it before you report.

## For maintainers and agents triaging

- If a report contains Autodesk-made G-code, a `.cps` file or a probing macro: **do not open or read the attachment.** Hide the comment (or ask GitHub support to delete the file), reply with a link to this page, and ask for a hand-made example. If it is in the text of the issue itself, which cannot be hidden, stop reading and ask a repository admin to delete the issue.
- Tests and fixtures may only use our own hand-written G-code or CamCraft output. A reporter's file, also one from an open-source CAM program, is not kept as a fixture: write our own small program that shows the same problem. Record where each fixture came from ([the fixture rule](../tests/README.md)).
- Control behaviour is cited from the control manual (page number), in our own words.
