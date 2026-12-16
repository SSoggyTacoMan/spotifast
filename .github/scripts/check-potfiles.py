"""Fail when a Rust source with translatable messages is missing from POTFILES.

xgettext reads only the files assets/i18n/POTFILES lists, so a message in an
unlisted file never reaches the template or the catalogues and stays English
in every language, while the translation check still passes. This lists every
file under src/ that calls gettext, ngettext or pgettext and fails on any that
POTFILES leaves out, and on a POTFILES entry that does not exist.

Usage: check-potfiles.py (checks the repository it lives in)
"""

import argparse
from pathlib import Path
import re
import sys

POTFILES = Path("assets/i18n/POTFILES")
CALL = re.compile(r"\b[np]?gettext\(")
# Files whose calls only look up messages other files already define.
EXEMPT = {
    # Test and demo fixtures check the translated text of existing labels.
    "src/demo.rs",
}


def listed(root):
    lines = (root / POTFILES).read_text(encoding="utf-8").splitlines()
    return [line.strip() for line in lines if line.strip() and not line.lstrip().startswith("#")]


def problems(root):
    root = Path(root)
    entries = listed(root)
    found = []
    for entry in entries:
        if not (root / entry).is_file():
            found.append((entry, f"{POTFILES} lists {entry}, which does not exist"))
    for path in sorted((root / "src").rglob("*.rs")):
        name = path.relative_to(root).as_posix()
        if name in EXEMPT or name in entries:
            continue
        if CALL.search(path.read_text(encoding="utf-8")):
            found.append((name, f"{name} has translatable messages; add it to {POTFILES}"))
    return found


def main():
    argparse.ArgumentParser(description=__doc__.splitlines()[0]).parse_args()
    # Always the repository this script lives in: no path comes from outside.
    found = problems(Path(__file__).resolve().parents[2])
    for _path, message in found:
        print(f"::error::{message}")
    if found:
        print("After editing POTFILES, refresh assets/i18n: see CONTRIBUTING.md, Checks.")
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
