#!/usr/bin/env python3
"""Gives upstream Spotifast's names to RustiSpot, and checks none came back.

This fork follows crmne/spotifast, whose files say "Spotifast" everywhere.
Without arguments this renames the files in the working tree and the name in
them, so a merge from upstream is: run it on upstream's commit, then merge.
With --check it changes nothing and fails on a name that should have been
RustiSpot's. What really is Spotifast's keeps its name: links to upstream,
credits, license notices, upstream's releases, its dependency branches, and
the few keys and secrets listed in KEEP.
"""

import argparse
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]

# Files that speak about upstream, or hold its history or license.
SKIP = (
    ".github/scripts/rustispot-names.py",
    "Cargo.lock",
    "LICENSE",
    "THIRD_PARTY_NOTICES.md",
    "docs/_guide/download.md",
    "docs/_includes/rustispot/home.html",
    "docs/_reference/credits.md",
    "docs/_reference/librespot-fork.md",
    "packaging/fixture.sha256",
    "packaging/release-notes/",
    "packaging/rename-fixture.py",
    "assets/fonts/",
)

# Text that is rightly upstream's. Longest first matters only for reading.
KEEP = [
    # Links, packages and identities of upstream's.
    r"(?:github\.com/|/repos/|repos=)?crmne(?:/|%2F|\|)(?:tap/)?spotifast\b(?:-[a-z]+|/releases/download/v#\{version\}/spotifast-)?",
    r"spotifast\.rocks\b",
    r"rocks\.spotifast\.Spotifast\b",
    r'"me", "paolino", "spotifast"',
    # The packaging fixture is upstream's own release.
    r'\bapp "Spotifast\.app"',
    r"\(rustispot\|spotifast\)",
    r"gh-releases-zsync\|crmne\|spotifast\|latest\|spotifast-",
    # Dependency branches.
    r"\bspotifast-(?:dj|dev)\b(?!-\$)[\w-]*",
    r"crmne/projectm's spotifast\b",
    # GitHub secrets cannot be read back, so they keep their names, as do the
    # signing certificate in one of them and SonarCloud's project.
    r"\bSpotifast Project Signing\b",
    r"\bSSoggyTacoMan_spotifast\b",
    r"\bSPOTIFAST_(?:UPDATE_SIGNING_KEY|SIGNING_P12|SIGNING_PASSWORD)\b",
    # Saved in settings files, so older ones keep their pins.
    r"spotifast:liked-songs\b",
    # Credits and comparisons.
    r"\[Spotifast\]\([^)]*\)",
    r"\b[Uu]pstream(?:'s)?\s+(?://[/!]?\s+|#\s+)?Spotifast\b(?:'s)?",
    r"\bSpotifast by (?:<a\b|\[?Carmine)",
    r'"Spotifast", (?:crate::ui::widgets::)?SPOTIFAST_URL\b',
    r"\bSPOTIFAST_URL\b",
    r"\bBuilt on Spotifast\b",
    r">Spotifast</a>",
    r"\bSupport Spotifast\b",
    r"\bSpotifast's changelog\b",
    r"\bSpotifast's 0\.17 film\b",
    r"\bSpotifast 0\.17 in\b",
    r"\bSpotifast Tall and Wide\b",
    r'<a href="https://github\.com/crmne/spotifast">Spotifast</a>',
    r"\b[Cc]ode from Spotifast\b",
    r"GNU AGPL v3\.0[^\n]*?Spotifast",
    r"\bSpotifast(?:'s|’s) (?:MIT|sibling)\b",
    r"\bSpotifast contributors\b",
    r'\bauthor="Spotifast" copyright="Part of Spotifast"',
]
KEPT = re.compile("|".join(f"(?:{pattern})" for pattern in KEEP))
NAME = re.compile(r"spotifast", re.IGNORECASE)
NEW = {"spotifast": "rustispot", "Spotifast": "RustiSpot", "SPOTIFAST": "RUSTISPOT"}


def rename(text):
    """`text` with the name changed wherever it is not upstream's."""
    out, at = [], 0
    for kept in KEPT.finditer(text):
        out += [replace(text[at : kept.start()]), kept.group()]
        at = kept.end()
    return "".join([*out, replace(text[at:])])


def replace(text):
    return NAME.sub(lambda found: NEW.get(found.group(), "RustiSpot"), text)


def tracked():
    listed = subprocess.run(["git", "ls-files", "-z"], cwd=ROOT, check=True, capture_output=True, text=True).stdout
    return [name for name in listed.split("\0") if name and not name.startswith(SKIP)]


def read(path):
    """A text file's contents, or None for a binary, a link or a missing file."""
    if path.is_symlink() or not path.is_file():
        return None
    try:
        return path.read_bytes().decode("utf-8")
    except UnicodeDecodeError:
        return None


def stray(name, text):
    """The lines of a file that still carry the name."""
    if rename(name) != name:
        yield f"{name}: the file's name"
    fixed = rename(text or "")
    if fixed != (text or ""):
        for number, (old, new) in enumerate(zip(text.split("\n"), fixed.split("\n")), 1):
            if old != new:
                yield f"{name}:{number}: {old.strip()[:140]}"


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("--check", action="store_true", help="only report names left over")
    if parser.parse_args().check:
        found = [line for name in tracked() for line in stray(name, read(ROOT / name))]
        for line in found:
            print(f"::error::{line}")
        if found:
            print("These still say Spotifast. Run .github/scripts/rustispot-names.py, or add what is upstream's to KEEP.")
        sys.exit(bool(found))
    for name in tracked():
        path = ROOT / name
        text = read(path)
        if text is not None and rename(text) != text:
            path.write_bytes(rename(text).encode("utf-8"))
        if rename(name) != name:
            (ROOT / rename(name)).parent.mkdir(parents=True, exist_ok=True)
            subprocess.run(["git", "mv", name, rename(name)], cwd=ROOT, check=True)


if __name__ == "__main__":
    main()
