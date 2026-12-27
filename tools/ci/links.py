"""Each relative link of a Markdown file leads to a file or a folder of the repository. No address is opened.
Provenance: our own code; the link forms are those of CommonMark (inline links, reference definitions) and HTML."""
import pathlib, re, subprocess, sys
from urllib.parse import unquote

ROOT = pathlib.Path(__file__).resolve().parents[2]
LINK = re.compile(r"\]\(\s*<?([^)\s>]+)|^ {0,3}\[[^\]]+\]:\s*<?([^\s>]+)|(?:href|src)=\"([^\"]+)\"", re.M)
CODE = re.compile(r"^(```|~~~).*?^\1|`[^`\n]*`", re.M | re.S)


def broken(name, text, there):
    """The links of one file that lead to nothing. `there` says whether a path of the repository exists."""
    found = []
    for groups in LINK.findall(CODE.sub("", text)):
        link = next(g for g in groups if g)
        target = unquote(link.split("#")[0].split("?")[0])
        if not target or re.match(r"[a-z][a-z0-9+.-]*:|//", link, re.I):
            continue  # a heading of the same file, or an address
        path = target.lstrip("/") if target.startswith("/") else f"{pathlib.PurePosixPath(name).parent}/{target}"
        parts = []
        for part in path.split("/"):
            if part == ".." and parts:
                parts.pop()
            elif part not in ("", "."):
                parts.append(part)
        if not there("/".join(parts)):
            found.append(f"{name}: no file for the link {link}")
    return found


def main():
    ask = ["git", "ls-files", "-z"]
    files = subprocess.run(ask, cwd=ROOT, check=True, capture_output=True).stdout.decode().split("\0")[:-1]
    # Names from git, not from the disk: they are exact in upper and lower case on every system.
    known = {""} | set(files) | {str(p) for f in files for p in pathlib.PurePosixPath(f).parents}
    pages = [f for f in files if f.endswith(".md") and (ROOT / f).is_file()]
    found = [b for f in pages for b in broken(f, (ROOT / f).read_text(encoding="utf-8"), known.__contains__)]
    print("\n".join(found) or f"links: ok in {len(pages)} files")
    return 1 if found or not pages else 0


if __name__ == "__main__":
    sys.exit(main())
