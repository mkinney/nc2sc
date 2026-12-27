"""Tests of text_only.py with a made-up repository, of its list and the workflows of this one, and of links.py.
Provenance: our own code, after scripts/test_text_only.py of mkinney/pdf2sc (its PR 173)."""
import pathlib, re, subprocess, tempfile
import links, text_only

ROOT = pathlib.Path(__file__).resolve().parents[2]
FILES = ("README.md", "docs/sheet.md", "docs/usage.md", "CHANGELOG.md", "src/lib.rs")


def git(folder, *args):
    who = ["-c", "user.name=t", "-c", "user.email=t@example.invalid", "-c", "commit.gpgsign=false"]
    return subprocess.run(["git", *who, *args], cwd=folder, check=True, capture_output=True, text=True).stdout.strip()


def commit(folder):
    git(folder, "add", "-A")
    git(folder, "commit", "-q", "-m", "x")
    return git(folder, "rev-parse", "HEAD")


def write(folder, *names):
    for name in names:
        (folder / name).parent.mkdir(parents=True, exist_ok=True)
        with open(folder / name, "a", encoding="utf-8") as file:
            file.write(f"one more line of {name}\n")


def begin(folder):
    git(folder, "init", "-q", "-b", "main")
    write(folder, *FILES)
    return commit(folder)


def test_changes(root):
    first = begin(root)

    def says(change):
        git(root, "checkout", "-q", "--detach", first)
        change()
        new = commit(root)
        got = [text_only.text_only(event, first, new, root)[0] for event in ("pull_request", "push")]
        assert got[0] == got[1], got
        assert not text_only.text_only("workflow_dispatch", first, new, root)[0], "a run by hand runs everything"
        return got[0]

    assert says(lambda: write(root, "README.md"))
    assert says(lambda: write(root, "README.md", "docs/sheet.md", "docs/decisions/1-new.md"))
    assert says(lambda: (root / "docs/sheet.md").unlink())
    assert not says(lambda: write(root, "README.md", "src/lib.rs")), "text and code"
    assert not says(lambda: (root / "src/lib.rs").unlink()), "a deleted file"
    assert not says(lambda: git(root, "mv", "src/lib.rs", "docs/wire.md")), "a renamed file, by its old name"
    assert not says(lambda: git(root, "mv", "README.md", "src/README.md")), "a renamed file, by its new name"
    for name in ("docs/usage.md", "CHANGELOG.md", "release/download.md", "data/ncfacts/README.md",
                 "examples/part4/README.md", "examples/caught-it/out/after.md", "tests/fixtures/PROVENANCE.md"):
        assert not says(lambda: write(root, "README.md", name)), f"{name} is read"
    for name in ("docs/new.md", "docs/decisions/a/b.md", "docs/decisions/a.png", "docs/decisions/a\nb.md",
                 ".github/workflows/ci.yml", "tools/ci/text_only.py"):
        assert not says(lambda: write(root, name)), f"{name!r} is not on the list"


def test_main_goes_on(root):
    """A pull request is compared with the commit where it left main, a push with the commit before it."""
    first = begin(root)
    write(root, "src/lib.rs")
    main = commit(root)
    git(root, "checkout", "-q", "--detach", first)
    write(root, "README.md")
    branch = commit(root)
    assert text_only.text_only("pull_request", main, branch, root)[0]
    assert not text_only.text_only("push", main, branch, root)[0], "such a push takes the code of main back"


def test_doubt(root):
    first = begin(root)
    write(root, "README.md")
    new = commit(root)
    assert text_only.text_only("push", first, new, root)[0]
    # A first commit, a commit that is not there, no commit, another word, and no change at all.
    for old in ("0" * 40, "1" * 40, "", "main", "--help", new):
        for event in ("push", "pull_request"):
            assert not text_only.text_only(event, old, new, root)[0], (event, old)
    assert not text_only.text_only("", first, new, root)[0]
    assert not text_only.text_only("push", first, new, root / "none")[0]


def test_list(_):
    missing = [name for name in text_only.TEXT if not (ROOT / name).is_file()]
    assert not missing, f"gone, so take it off the list: {missing}"


def test_workflows(_):
    """Each heavy job asks whether only text is changed, or waits for a job of its workflow that asks."""
    for file in ("ci.yml", "pages.yml", "plugin.yml"):
        text = (ROOT / ".github/workflows" / file).read_text(encoding="utf-8").split("\njobs:\n")[1]
        parts = re.split(r"^  (\w+):\n", text, flags=re.M)
        jobs = dict(zip(parts[1::2], parts[2::2]))
        assert "    uses: ./.github/workflows/changes.yml\n" in jobs.pop("changes"), file
        assert "needs:" not in jobs.pop("rules", ""), "rules always runs"
        for name, job in jobs.items():
            only_main = "if: github.event_name == 'push' && github.ref == 'refs/heads/main'\n" in job
            assert only_main or "needs.changes.outputs.text_only" in job, f"{file}: {name} does not ask"


def test_links(_):
    there = {"", "docs", "docs/a b.md", "README.md", "docs/x.png"}.__contains__
    good = ("[a](a%20b.md) [b](../README.md#part) [c](#here) [d](https://example.invalid/no) [e](/docs) [f](..)\n"
            "<img src=\"x.png\"> `[g](no.md)` [h](<../README.md>)\n[i]: x.png\n```\n[j](no.md)\n```\n")
    assert links.broken("docs/p.md", good, there) == []
    bad = "[a](no.md) [b](../no.md#part)\n[c]: no.png\n<a href=\"../docs/no\">x</a> [d](readme.md)\n"
    assert len(links.broken("docs/p.md", bad, there)) == 5


if __name__ == "__main__":
    for test in (test_changes, test_main_goes_on, test_doubt, test_list, test_workflows, test_links):
        with tempfile.TemporaryDirectory() as scratch:
            test(pathlib.Path(scratch))
    print("test_ci: ok")
