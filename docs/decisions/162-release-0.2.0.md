## #162 - What the release 0.2.0 holds, and what its changelog promises

**Decided.**

- The release is made as in [142-release.md](142-release.md): the same four downloads of `gcode-sim`, unsigned, without the STEP reader. A tag publishes, and no pull request does.
- **`sheet-sim` stays out of the downloads.** Laser, waterjet and wire EDM are new in it, so the changelog says at its top, and at each line, that a user has to build it. It is not in the web page or the plugin either.
- **The plugin has the version of the other crates.** The version test and `release/texts.sh` compare it too, so a release with an older plugin beside it is refused.
- The changelog of a version names the known gaps with their issues, also a program that 0.1.0 refused and 0.2.0 passes with a warning: a call with `/` that sets a variable (#160).
- The version test also asks for the sentence that a pass is not a safety certificate.

**Why.** The plugin and the downloads share the converter, and a user compares versions when two of them disagree. 0.1.0 checked the version of the plugin nowhere. A new process in the title of a release that is not in its files would mislead, so each such line names its program.

The findings of 0.1.0 and 0.2.0 were compared on every stored program, and on 3,300 small changes of them. No finding is gone but the `macro` errors of lines that are now followed. The numbers are in the pull request.

**Dropped.** `sheet-sim` in the archives: #142 decided on `gcode-sim` only, and a second program needs its own start test on each system. A stop of the release for #160: the line has its warning, as each block with `/` has, and the part is right with the switch off.

**Cost to change.** `sheet-sim` in the downloads: a second program in `release/pack.sh`, a test of it in `release/try.sh`, and the text in `release/download.md`.
