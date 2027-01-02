#!/usr/bin/env python3
"""Takes demo screenshots of a demo build, for review evidence made in CI.

Runs the binary once per surface, size and theme with `--demo-shot`, each
under a timeout, and writes `<surface>-<size>-<theme>.png` to the output
folder with a self-contained `index.html` contact sheet. The demo-captures
workflow uploads the folder as an artifact; nothing here is committed.

A surface is a `--demo-show` value (commas join several), optionally followed
by `@` and a `--demo-page` value: `lyrics`, `queue,devices`, `@settings`,
`queue@artist:art0`. Put `film:` in front to film it instead, for checking
motion: the frames go to a folder of the same name, each called after its time
in milliseconds, and its first frame stands for it in the contact sheet.
"""

import argparse
import base64
import html
import os
import re
import shutil
import subprocess
import sys
import time
from pathlib import Path

SIZE = re.compile(r"^\d{2,5}x\d{2,5}$")
# No leading dash, so a value can never be read as another flag.
SURFACE = re.compile(r"^([A-Za-z0-9:,=._/+][A-Za-z0-9:,=._/+-]*)?(@[A-Za-z0-9:._][A-Za-z0-9:._-]*)?$")
THEMES = ("light", "dark")
# A frame of one colour compresses to a few kilobytes; the app never does.
BLANK_BYTES = 20_000
FILM = "film:"
# Two passes of a placeholder's light, at the rate a software renderer keeps.
FILM_MS = 3_600
FILM_FPS = 12


def slug(surface):
    return re.sub(r"[^A-Za-z0-9._-]+", "_", surface.replace("@", "-at-")).strip("_-") or "default"


def capture(binary, surface, size, theme, path, timeout, log):
    film = surface.startswith(FILM)
    frames = path.with_suffix("")
    show, _, page = surface.removeprefix(FILM).partition("@")
    args = [binary, "--demo", "--demo-size", size]
    if film:
        args += ["--demo-filmstrip", str(frames), "--demo-filmstrip-ms", str(FILM_MS)]
        args += ["--demo-filmstrip-fps", str(FILM_FPS)]
    else:
        args += ["--demo-shot", str(path)]
    args += ["--demo-show", ",".join(part for part in (show, theme) if part)]
    if page:
        args += ["--demo-page", page]
    started = time.monotonic()
    with open(log, "wb") as out:
        out.write((" ".join(args) + "\n").encode())
        out.flush()
        try:
            status = subprocess.run(
                args, stdout=out, stderr=subprocess.STDOUT, timeout=timeout
            ).returncode
        except subprocess.TimeoutExpired:
            return f"timed out after {timeout}s", time.monotonic() - started
    seconds = time.monotonic() - started
    if film:
        taken = sorted(frames.glob("frame-*.png"))
        if len(taken) < 2:
            return f"{len(taken)} frames filmed (exit {status})", seconds
        shutil.copyfile(taken[0], path)
    if not path.exists():
        return f"no file written (exit {status})", seconds
    if path.stat().st_size < BLANK_BYTES:
        return f"probably blank ({path.stat().st_size} bytes)", seconds
    return None, seconds


def contact_sheet(rows, title):
    cards = []
    for name, problem, path in rows:
        image = ""
        if path.exists():
            data = base64.b64encode(path.read_bytes()).decode()
            image = f'<a href="{html.escape(name)}"><img src="data:image/png;base64,{data}" alt=""></a>'
        note = f'<p class="bad">{html.escape(problem)}</p>' if problem else ""
        cards.append(f"<figure>{image}<figcaption>{html.escape(name)}</figcaption>{note}</figure>")
    return (
        "<!doctype html><meta charset=utf-8>"
        f"<title>{html.escape(title)}</title>"
        "<style>body{font:14px system-ui;background:#222;color:#eee;margin:1rem}"
        "figure{display:inline-block;vertical-align:top;margin:0 1rem 1rem 0;max-width:46vw}"
        "img{max-width:100%;border:1px solid #555}.bad{color:#f77}</style>"
        f"<h1>{html.escape(title)}</h1>" + "".join(cards)
    )


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("binary")
    parser.add_argument("out", type=Path)
    parser.add_argument("--surfaces", required=True)
    parser.add_argument("--sizes", required=True)
    parser.add_argument("--themes", required=True)
    parser.add_argument("--timeout", type=int, default=90)
    parser.add_argument("--title", default="RustiSpot demo captures")
    options = parser.parse_args()

    surfaces = options.surfaces.split()
    sizes = options.sizes.split()
    themes = options.themes.split()
    bad = [s for s in surfaces if not SURFACE.match(s)]
    bad += [s for s in sizes if not SIZE.match(s)]
    bad += [t for t in themes if t not in THEMES]
    if bad or not (surfaces and sizes and themes):
        print(f"invalid or empty input: {' '.join(bad)}", file=sys.stderr)
        return 2
    binary = Path(options.binary).resolve()
    if not (binary.is_file() and os.access(binary, os.X_OK)):
        print(f"not an executable: {options.binary}", file=sys.stderr)
        return 2

    options.out.mkdir(parents=True, exist_ok=True)
    logs = options.out / "logs"
    logs.mkdir(exist_ok=True)
    rows = []
    lines = []
    for surface in surfaces:
        for size in sizes:
            for theme in themes:
                name = f"{slug(surface)}-{size}-{theme}.png"
                path = options.out / name
                problem, seconds = capture(
                    str(binary), surface, size, theme, path, options.timeout,
                    logs / name.replace(".png", ".log"),
                )
                rows.append((name, problem, path))
                status = problem or "ok"
                lines.append(f"| `{name}` | {status} | {seconds:.0f}s |")
                print(f"{name}: {status} ({seconds:.0f}s)", flush=True)

    (options.out / "index.html").write_text(contact_sheet(rows, options.title), encoding="utf-8")
    failed = [name for name, problem, _ in rows if problem]
    summary = os.environ.get("GITHUB_STEP_SUMMARY")
    if summary:
        with open(summary, "a", encoding="utf-8") as out:
            out.write(f"### {options.title}\n\n")
            out.write(f"{len(rows) - len(failed)} of {len(rows)} captures written.\n\n")
            out.write("| File | Result | Time |\n| --- | --- | --- |\n")
            out.write("\n".join(lines) + "\n\n")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
