## #177 - Which licences are let in, and the order of the page's deploys

**Decided.**

- **Licences.** `web/licences.py` reads the licence of a crate as an SPDX expression. A crate is let into the page or a download only when MIT and Apache-2.0 are enough for it: `OR` is a choice, `AND` needs both sides. An exception (`WITH`), an unknown word and a broken expression stop the build with a question to a person. Of the old form `MIT/Apache-2.0` each part must be allowed, because Cargo's page calls the form deprecated and does not say what it means.
- **Deploys.** A push to `main` builds and deploys the page as one unit, and the next push waits for it. When more than one waits, only the last one runs. A run is never cancelled once it started. The job `publish` ([198-labs-page.md](198-labs-page.md)) is in the same unit and keeps its own group: a push that was replaced while it waited has no file on the release `page`, and the push that replaced it gets one when its build and tests pass.
- **The lock file.** Each cargo command in a workflow or a script has `--locked`, and `tests/ci_files.rs` fails for one that has not.
- **The Linux program.** `release/pack.sh` stops when `readelf` is missing or fails. Before, it packed the program unchecked.

**Why.** The licence check looked for the letters `MIT` in the text, so `MIT AND GPL-3.0-only` and `MIT-0` passed. The rules are those of [Cargo's manifest reference](https://doc.rust-lang.org/cargo/reference/manifest.html#the-license-and-license-file-fields) (AND, OR, WITH) and of [SPDX 2.3.1, annex D.4.5](https://spdx.github.io/spdx-spec/v2.3.1/SPDX-license-expressions/) (AND binds closer than OR). No crate that is published today changes its answer. For the deploys, [GitHub's page](https://docs.github.com/en/actions/how-tos/write-workflows/choose-when-workflows-run/control-workflow-concurrency) says that runs of a group go in the order in which they started to wait, and that a new one replaces the one that waits.

**Dropped.**

- `CARGO_LOCKED: "true"` for the whole workflow, as the issue proposes: cargo 1.100.0 does not know it. With it, a crate with an old `Cargo.lock` still built and its lock file was changed; with `--locked` the same command failed. It would have been a check that does nothing.
- `cargo deny check licenses`: one more tool to install and pin, for a rule of 30 lines.
- A look at the newest commit of `main` before the deploy: when the newest commit starts no run (`[skip ci]`), the page would stay old and nothing would say so.

**Known gap.** The same GitHub page says that the order is not guaranteed, because the start time of a run can vary. Two pushes within seconds could still change places. A person who starts an old run again deploys the old page, as before.

**Cost to change.** Another licence: one word in `ALLOWED`, after the owner's answer. The order: the `concurrency` lines of `pages.yml` and their test.
