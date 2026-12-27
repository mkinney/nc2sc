# Contributing to nc2sc

Thank you. The full rules are in [AGENTS.md](AGENTS.md); they hold for people and for agents.

## Reporting a problem

1. Read [docs/REPORTING.md](docs/REPORTING.md). This project is built clean room: **never attach G-code or post files from Autodesk Fusion, HSMWorks or Inventor CAM** (also not in a screenshot), probing macros, customer drawings, part numbers, company names or anything you may not share. A report that breaks this rule is deleted unread.
2. Check [what the converter does not do](README.md#what-the-converter-does-not-do-not-bugs). Those are known limits, not bugs.
3. Make a small example (ten to fifty lines) by hand, with CamCraft or with an open-source CAM program, that shows the problem.
4. Open an issue with the [G-code converter problem form](https://github.com/mkinney/nc2sc/issues/new?template=nc2sc-problem.yml). It asks for the control, the stock and origin, the G-code, what you expected, what you got, and the versions.

## Changing the code

- One issue, one pull request; `Fixes #N` or `Refs #N` in the body.
- `cargo fmt --check`, `cargo clippy --all-targets --all-features -- -D warnings` and `cargo test` pass (CI runs them, but not for a pull request that changes only text that no program reads: [the list](tools/ci/text_only.py)).
- No `unwrap()`, `expect()` or `panic!()` outside tests; files under 400 lines; a one-line provenance comment at the top of each module.
- A control rule comes from the control's manual, with the page, in your own words.
- A new test fixture gets a row with its source and licence in [tests/README.md](tests/README.md), and each new file a row in [tests/fixtures/PROVENANCE.md](tests/fixtures/PROVENANCE.md), in the same PR.
- A critical decision gets a file in [docs/decisions](docs/decisions/README.md).
- A new dependency is named and justified in the PR.

A contribution is licensed under Apache-2.0, as section 5 of the [LICENSE](LICENSE) says.
