"""Gives each file that the built page loads the build's version in its address (`app.js?v=<commit>`).

GitHub Pages lets a browser keep a file for ten minutes, and each file by itself: after a release a
visitor could get the new page with the old style or the old script. A new address is always a new
file. Original code, no packages. Usage: python3 -I web/stamp.py <built page> <version>
"""

import pathlib
import re
import sys

out, version = pathlib.Path(sys.argv[1]), sys.argv[2]
if not re.fullmatch(r"[0-9A-Za-z._-]+", version):
    sys.exit(f"not a version for an address: {version!r}")
# Not the demo program: its address is also the name that the page shows and saves.
files = sorted(p.name for p in out.iterdir() if p.suffix in {".js", ".css", ".svg", ".webp", ".wasm"})
named = re.compile(r"""(["'`])((?:\./)?(?:%s))\1""" % "|".join(map(re.escape, files)))
seen = set()
for page in [out / "index.html", *sorted(out.glob("*.js"))]:
    text = page.read_text(encoding="utf-8")
    seen.update(name.removeprefix("./") for _, name in named.findall(text))
    page.write_text(named.sub(rf"\1\2?v={version}\1", text), encoding="utf-8")
missed = set(files) - seen
if missed:
    sys.exit(f"no file of the page loads {', '.join(sorted(missed))}")
