## #142 - Numbered versions: what a release holds and what starts it

**Decided.**

- Only a pushed tag `v<version>` publishes. The workflow (`.github/workflows/release.yml`) refuses a tag that is not on `main`, that is not the version of the crates, or that has no part in `CHANGELOG.md`. A manual run, also one started on a tag, and a pull request do all the work before that and publish nothing.
- One archive for each of four systems: Windows x64, macOS on Apple silicon and on Intel, Linux x64. Each is unpacked and started on its own system before anything is published: a good example must pass and an example with a planted mistake must fail on its line.
- The programs are not signed. The release text says so, says what Windows and macOS then show, and gives the SHA-256 of each archive.
- An archive holds the program, `data/ncfacts`, two examples, the licences of what is built in, and the release text. The text tells the user to give `--facts`, because a code that the control does not know is reported only with it.
- The STEP reader is not in these programs.
- The Linux program is linked to musl, and the Windows program holds the C runtime, so neither needs another package.
- Only the job that publishes can write to the repository. It checks nothing out and runs no code of ours.

**Why.** The issue asks for the four systems, the checksums, unsigned programs and one start of each in CI. The tag is the one act of a person, so everything that can fail is tried before it. STEP is out because that build adds crates with licences that `web/licences.py` does not allow without a question to the owner: Inflector (BSD-2-Clause), xxhash-rust (BSL-1.0) and foldhash (Zlib). The default build has only crates that offer MIT or Apache-2.0. Without STEP the program says so and asks for an STL, so nothing passes by it. The warnings are described from [Microsoft's](https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/smartscreen-reputation) and [Apple's](https://support.apple.com/en-us/102445) own pages.

**Dropped.** A run by hand that publishes: a wrong branch could become a release. The bare program with no folder: the facts would be missing, and unknown codes would not be reported. `sheet-sim` in the archive: the issue asks for `gcode-sim`. A Linux program on glibc: it does not start on a system with an older one.

**Cost to change.** STEP: an answer about the three licences, their texts in `licences.txt`, and `--features step` in `release/pack.sh`. Signing: certificates from Apple and for Windows, their keys as secrets, and a step in the build job. Another system: a line in the matrix, in `release/texts.sh` and in `release/collect.sh`.
