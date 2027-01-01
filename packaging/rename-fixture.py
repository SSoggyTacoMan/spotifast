#!/usr/bin/env python3
"""Gives upstream Spotifast's release archives RustiSpot's file names.

The packaging checks need real release binaries, and this fork has none of
its own yet, so they use upstream's pinned v0.17.3 (packaging/fixture.sha256).
Run this on them once their checksums match: it renames each download, and in
the Linux archives the folder and the program too. Nothing inside is rebuilt,
so the program still reports itself as spotifast.

Usage: rename-fixture.py DIRECTORY
"""

import sys
import tarfile
import tempfile
from pathlib import Path

ARCHIVE = ".tar.gz"


def renamed(name):
    """A download's name, as a RustiSpot release has it."""
    return name.replace("spotifast-", "rustispot-", 1)


def repack(source, target):
    """Packs `source` again with its folder and program renamed. The names
    come from the download's own, and the "data" filter refuses a member that
    would land outside the folder it is unpacked in."""
    folder = source.name.removesuffix(ARCHIVE)
    with tempfile.TemporaryDirectory(dir=source.parent) as scratch:
        with tarfile.open(source, "r:gz") as old:
            old.extractall(scratch, filter="data")
        unpacked = Path(scratch) / folder
        (unpacked / "spotifast").rename(unpacked / "rustispot")
        with tarfile.open(target, "w:gz") as new:
            new.add(unpacked, arcname=renamed(folder))


def main(directory):
    found = sorted(Path(directory).glob("spotifast-v*"))
    if not found:
        sys.exit("no fixture downloads to rename")
    for source in found:
        target = source.with_name(renamed(source.name))
        if source.name.endswith("-linux-gnu" + ARCHIVE):
            repack(source, target)
            source.unlink()
        else:
            source.rename(target)
        print(target.name)


if __name__ == "__main__":
    main(*sys.argv[1:])
