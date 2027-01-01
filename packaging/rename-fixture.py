#!/usr/bin/env python3
"""Gives upstream Spotifast's release archives RustiSpot's file names.

The packaging checks need real release binaries, and this fork has none of
its own yet, so they use upstream's pinned v0.17.3 (packaging/fixture.sha256).
Run this on them once their checksums match: it renames each download, and in
the Linux archives the folder and the program too. Nothing inside is rebuilt,
so the program still reports itself as spotifast.

Usage: rename-fixture.py DIRECTORY
"""

import os
import sys
import tarfile
from pathlib import Path


def renamed(name):
    """A download's or an archive member's name, as a RustiSpot release has it."""
    folder, slash, rest = name.partition("/")
    return folder.replace("spotifast-", "rustispot-", 1) + slash + ("rustispot" if rest == "spotifast" else rest)


def check_inside(root, name):
    """Stops on a member that would land outside the folder it is unpacked in."""
    root = os.path.realpath(root)
    if not os.path.realpath(os.path.join(root, name)).startswith(root + os.sep):
        sys.exit(f"unsafe name in the archive: {name}")


def repack(source, target):
    with tarfile.open(source, "r:gz") as old, tarfile.open(target, "w:gz") as new:
        for member in old:
            check_inside(source.parent, member.name)
            data = old.extractfile(member) if member.isfile() else None
            member.name = renamed(member.name)
            member.pax_headers.pop("path", None)
            new.addfile(member, data)


def main(directory):
    found = sorted(Path(directory).glob("spotifast-v*"))
    if not found:
        sys.exit("no fixture downloads to rename")
    for source in found:
        target = source.with_name(renamed(source.name))
        if source.name.endswith("-linux-gnu.tar.gz"):
            repack(source, target)
            source.unlink()
        else:
            source.rename(target)
        print(target.name)


if __name__ == "__main__":
    main(*sys.argv[1:])
