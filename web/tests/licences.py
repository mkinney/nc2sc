"""Tests which licence expressions web/licences.py lets into a published file (#177).
Usage: python3 -I web/tests/licences.py   Original code, standard library."""

import importlib.util
import pathlib
import sys

sys.dont_write_bytecode = True  # no __pycache__ in web/
path = pathlib.Path(__file__).resolve().parent.parent / "licences.py"
spec = importlib.util.spec_from_file_location("licences", path)
licences = importlib.util.module_from_spec(spec)
spec.loader.exec_module(licences)

GOOD = [
    "MIT",
    "Apache-2.0",
    "(MIT)",
    "MIT OR Apache-2.0",
    "Apache-2.0 OR MIT",
    "MIT AND Apache-2.0",
    "Unlicense OR MIT",
    "Zlib OR Apache-2.0 OR MIT",
    "MIT OR Apache-2.0 OR LGPL-2.1-or-later",
    "Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT",
    "MIT OR GPL-3.0-only AND BSD-3-Clause",
    "(MIT OR GPL-3.0-only) AND (Apache-2.0 OR Zlib)",
    "MIT/Apache-2.0",
    "MIT / Apache-2.0",
]
BAD = [
    # Each of these holds the letters of an allowed licence, and needs another one too.
    "MIT AND GPL-3.0-only",
    "GPL-3.0-only AND MIT",
    "(MIT OR Apache-2.0) AND Unicode-3.0",
    "Unicode-3.0 AND (MIT OR Apache-2.0)",
    "MIT AND BSD-3-Clause OR Apache-2.0 AND Zlib",
    "MIT AND (Apache-2.0 AND (MIT AND ISC))",
    "MIT/GPL-3.0-only",
    # Another licence, with the letters of an allowed one in its name.
    "MIT-0",
    "MITNFA",
    "MIT-advertising",
    "LicenseRef-not-MIT",
    # An exception is a question to a person.
    "Apache-2.0 WITH LLVM-exception",
    # Neither of the two.
    "BSD-2-Clause",
    "BSL-1.0",
    "Zlib",
    # No licence, or no expression.
    "",
    " ",
    "MIT OR",
    "OR MIT",
    "MIT AND",
    "MIT Apache-2.0",
    "MIT, Apache-2.0",
    "MIT or Apache-2.0",
    "(MIT",
    "MIT)",
    "()",
    "MIT WITH",
    "MIT OR (Apache-2.0",
    "MIT OR Apache-2.0 WITH",
]
wrong = [f"refused: {e!r}" for e in GOOD if not licences.allowed(e)]
wrong += [f"let in: {e!r}" for e in BAD if licences.allowed(e)]
if wrong:
    raise SystemExit("\n".join(wrong))
print(f"{len(GOOD)} licence expressions let in, {len(BAD)} refused")
