# Changelog

What a user can do with each version of nc2sc. The part of a version is also the text of its [release](https://github.com/mkinney/nc2sc/releases).

## 0.1.0

The first numbered version.

**What you can do**

- See what a posted 3-axis milling program cuts: `gcode-sim` removes the material from a stock block with the program's tools and writes the part as STL and 3MF, which SolidCraft imports.
- Compare the part with your model (STL): the worst over-cut, the worst material left, the program lines that cause them, pass or fail at your tolerance, and a colour map.
- Get an editable SolidCraft model of a 2.5D part from its program (`--rebuild`): floors, walls, bores and drilled holes.
- See where a program spends its time (`--time`, and on the web page): cutting, air cutting, rapids, tool changes and dwells, and the longest stretches. It is an estimate, and it names what it assumes.
- Do the first of these in your browser, with nothing uploaded, on the [web page](https://mkinney.github.io/nc2sc/). It also saves a SolidCraft design with the part and the toolpath.

**Controls**

LinuxCNC, Tormach PathPilot, FANUC, Haas, Centroid CNC12, Mach3, Mach4, Grbl 1.1, grblHAL, Mazak (EIA/ISO programs), Okuma OSP (machining centers, no fixed cycles yet) and Siemens SINUMERIK 828D (a first part of its language). A program for another control may give errors or be read wrongly.

**What is checked**

- Rapid moves that cut stock, cuts with the spindle stopped, and steep plunges.
- Codes that the simulation does not follow: an error, so that the program cannot pass. With `--facts data/ncfacts`, codes that the control's facts do not name are reported too.
- Units, numbers without a decimal point where the control may read them in its smallest unit, and arcs whose radii do not agree.
- Cutter compensation in the XY plane, on LinuxCNC, PathPilot, FANUC, Haas and Centroid. On the other controls it is an error.
- Taps and thread mills against their hole and their pitch.
- Only when you describe them: the shank and the holder, fixtures (as boxes), and the travel of the machine.

These checks have gaps that we know of: a wrong program can still pass. They are in the [open problems](https://github.com/mkinney/nc2sc/issues?q=is%3Aissue+is%3Aopen+label%3Abug).

**What is not checked**

- Feeds and speeds, the spindle head, and the holder, fixtures or travel when you did not describe them.
- The values in the control itself: tool lengths, work offsets and cutter compensation. The simulation takes your tool list, and all work offsets as one zero.
- The bottom of the stock and its sides below the cut, in the comparison with a model.
- No lathe, no 4th or 5th axis, no undercuts, no macros or variables, no probing.

The [full list](https://github.com/mkinney/nc2sc#what-the-converter-does-not-do-not-bugs) is in the README. **A pass is not a safety certificate:** check every program with the control's own graphics and an air cut.
