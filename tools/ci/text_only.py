"""Does a change touch only text that no build, test, page or package reads? Then CI runs `rules` and nothing heavy
(.github/workflows/changes.yml). Every doubt is a no: python3 -I tools/ci/text_only.py <event> <old commit> <new commit>

Prints `text_only=true` or `text_only=false` for GitHub's outputs, and why on the error output.
Provenance: our own code, after scripts/text_only.py of mkinney/pdf2sc (its PR 173)."""
import re, subprocess, sys

# Read by people, and by tools/ci/links.py, which `rules` runs. A new file is not on the list until somebody looked who
# reads it, and a file that a program begins to read is taken off. Not on it, for they are read:
#   CHANGELOG.md, release/download.md   the release text and the archives; tests/release.rs
#   docs/usage.md                       tests/hostile_comments.rs
#   data/ncfacts/README.md              release/pack.sh packs its folder
#   examples/part4/, examples/*/out/    tests/part4_demo.rs, web/tests/page.mjs; job-card writes them
#   tests/fixtures/PROVENANCE.md        tests/provenance.rs
#   plugin/package-tests/README.md      in a folder that plugin/tests/cases.rs reads
TEXT = {
    "AGENTS.md", "CONTRIBUTING.md", "README.md", "plugin/README.md", "tests/README.md",
    "docs/CLEAN-ROOM.md", "docs/REPORTING.md", "docs/sheet.md", "docs/web-page.md", "docs/wire.md",
    "examples/README.md", "examples/before-you-rerun/README.md", "examples/caught-it/README.md",
    "examples/compare-with-model/README.md", "examples/job-library/README.md", "examples/lost-model/README.md",
    "examples/planted-mistakes/README.md", "examples/two-controls/README.md",
}
DECISION = r"docs/decisions/[\w.-]+\.md"  # one more with each decision


def others(files):
    """The files that are not only text."""
    return [f for f in files if f not in TEXT and not re.fullmatch(DECISION, f)]


def changed(event, old, new, folder="."):
    """The files of a pull request since it left its base, or of a push; a renamed file is there with both of its names."""
    dots = {"pull_request": "...", "push": ".."}.get(event)
    if dots is None:
        raise ValueError(f"{event or 'no event'}: only a pull request or a push can be text only")
    for commit in (old, new):
        if not re.fullmatch(r"[0-9a-f]{40}", commit) or not commit.strip("0"):
            raise ValueError(f"no commit to compare with: {commit!r}")
    ask = ["git", "diff", "--name-only", "--no-renames", "-z", f"{old}{dots}{new}", "--"]
    files = subprocess.run(ask, cwd=folder, check=True, capture_output=True).stdout.decode().split("\0")[:-1]
    if not files:
        raise ValueError("no file is changed")
    return files


def text_only(event, old, new, folder="."):
    """(yes or no, why)"""
    try:
        files = changed(event, old, new, folder)
    except (OSError, ValueError, subprocess.CalledProcessError) as why:
        return False, f"everything runs: {why}"
    more = others(files)
    if more:
        return False, "everything runs, because of " + ", ".join(map(repr, more[:10])) + (" and more" if more[10:] else "")
    return True, "only the quick checks run, no program reads " + ", ".join(files)


if __name__ == "__main__":
    yes, reason = text_only(*sys.argv[1:])
    print(reason, file=sys.stderr)
    print(f"text_only={str(yes).lower()}")
