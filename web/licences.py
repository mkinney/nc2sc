"""Writes the licences of the crates built into nc2sc_web.wasm (#23): each crate that the page's
WebAssembly build uses, with its licence texts. Build tools (proc macros, build scripts and what only
they use) are not in the file. The same for the downloads (#142), with their crate and Rust targets.
Usage: licences.py <out file> [<crate> <target>...]. Original code, standard library."""

import json
import pathlib
import re
import subprocess
import sys

PAGE = ("nc2sc-web", "wasm32-unknown-unknown")
ALLOWED = ("MIT", "Apache-2.0")
HERE = pathlib.Path(__file__).resolve().parent


def allowed(expression):
    """Whether ALLOWED is enough for a crate under this SPDX expression: OR gives a choice, AND needs
    both (Cargo's manifest reference, "license"), and AND binds closer (SPDX 2.3.1, annex D.4.5). An
    exception (WITH) is not in ALLOWED. Of the old form `A/B`, which Cargo's page calls deprecated and
    does not explain, each part must be allowed. What is no such expression is not allowed."""
    words = re.findall(r"[()/]|[^\s()/]+", expression)

    def one():
        word = words.pop(0) if words else ""
        if word == "(":
            good = either()
            return good if words and words.pop(0) == ")" else None
        if not re.fullmatch(r"[A-Za-z0-9.+:-]+", word) or word in ("AND", "OR", "WITH"):
            return None
        if words and words[0] == "WITH":
            del words[0]
            return None if one() is None else False
        return word in ALLOWED

    def joined(part, signs, judge):
        found = [part()]
        while words and words[0] in signs:
            del words[0]
            found.append(part())
        return None if None in found else judge(found)

    def both():
        return joined(one, ("AND", "/"), all)

    def either():
        return joined(both, ("OR",), any)

    return bool(either()) and not words


def cargo(*args):
    cmd = ["cargo", *args, "--locked"]
    return subprocess.run(cmd, check=True, capture_output=True, text=True, cwd=HERE).stdout


def shipped(crate, target):
    """The crates in the module, as cargo resolves its features, each as (name, version)."""
    tree = cargo("tree", "-p", crate, "--target", target, "-e", "normal,no-proc-macro",
                 "--prefix", "none", "--format", "{p}")
    return {tuple(line.split()[:2]) for line in tree.splitlines() if line.strip()}


def main(out, crate=PAGE[0], *targets):
    crates = set().union(*(shipped(crate, target) for target in targets or PAGE[1:]))
    meta = json.loads(cargo("metadata", "--format-version", "1"))
    packages = [p for p in meta["packages"] if (p["name"], f"v{p['version']}") in crates]
    if len(packages) != len(crates):
        sys.exit(f"{len(crates)} crates in the tree, {len(packages)} found")
    root = pathlib.Path(meta["workspace_root"])
    parts = [
        "nc2sc is under the Apache License 2.0 (its text is first below). The program (on the",
        "web page, its WebAssembly module) also holds the Rust standard library (MIT OR Apache-2.0, The Rust Project) and the crates below.",
        "", (root / "LICENSE").read_text(encoding="utf-8"),
    ]
    for p in sorted(packages, key=lambda p: (p["name"], p["version"])):
        if p["source"] is None:
            continue  # this repository's own
        licence = p["license"] or ""
        if not allowed(licence):
            sys.exit(f"{p['name']}: licence {licence!r} needs more than MIT or Apache-2.0: ask before you publish it")
        parts += ["=" * 78, f"{p['name']} {p['version']}: {licence}", p["repository"] or "", ""]
        folder = pathlib.Path(p["manifest_path"]).parent
        names = ("LICENSE", "LICENCE", "NOTICE", "COPYING")
        texts = sorted(f for f in folder.iterdir() if f.is_file() and f.name.upper().startswith(names))
        # The full Apache text is above; the MIT texts hold the copyright lines.
        texts = [f for f in texts if "APACHE" not in f.name.upper()] or texts
        parts += [f.read_text(encoding="utf-8", errors="replace") for f in texts]
    pathlib.Path(out).write_text("\n".join(parts), encoding="utf-8")


if __name__ == "__main__":
    main(*sys.argv[1:])
