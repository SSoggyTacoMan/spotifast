"""Regression tests for .github/scripts/update-translations.sh.

The wrapper finds fastframe-i18n's updater through `cargo metadata`, runs it,
then strips the orphan `#, rust-format` flags msgmerge leaves before obsolete
entries. These tests put a fake cargo and a fake updater on PATH, so they need
neither Cargo nor GNU gettext: they cover the wrapper's own work only.
"""

import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import textwrap
import unittest

sys.dont_write_bytecode = True

WRAPPER = Path(__file__).with_name("update-translations.sh")
BUGS = "https://github.com/SSoggyTacoMan/spotifast/issues/new?template=translation.yml"
FIXED_ARGS = ["--package", "Spotifast", "--domain", "spotifast", "--bugs", BUGS, "--keyword", "gettext"]

# msgmerge's output after a message became obsolete: the live entry keeps its
# flag, the obsolete one leaves its flag line un-commented above the `#~` block.
CATALOGUE = textwrap.dedent(
    """\
    msgid ""
    msgstr ""
    "Content-Type: text/plain; charset=UTF-8\\n"

    #: src/ui/queue.rs:10
    #, rust-format
    msgid "Added {name}"
    msgstr "{name} hinzugefügt"

    #, rust-format

    #~ msgid "Removed {name}"
    #~ msgstr "{name} entfernt"

    #, fuzzy
    #~ msgid "Größe"
    #~ msgstr "Größe"
    """
)
CLEANED = textwrap.dedent(
    """\
    msgid ""
    msgstr ""
    "Content-Type: text/plain; charset=UTF-8\\n"

    #: src/ui/queue.rs:10
    #, rust-format
    msgid "Added {name}"
    msgstr "{name} hinzugefügt"


    #~ msgid "Removed {name}"
    #~ msgstr "{name} entfernt"

    #~ msgid "Größe"
    #~ msgstr "Größe"
    """
)
# Nothing to strip: a flag line followed by a live entry stays.
CLEAN_CATALOGUE = textwrap.dedent(
    """\
    msgid ""
    msgstr ""

    #, rust-format
    msgid "再生 {name} 🎵"
    msgstr "再生 {name} 🎵"
    """
)

FAKE_CARGO = """#!/usr/bin/env bash
printf '%s\\n' "$@" > "$FAKE_LOG_DIR/cargo-args"
printf '{"packages":[{"name":"serde","manifest_path":"/registry/serde/Cargo.toml"},'
printf '{"name":"fastframe-i18n","manifest_path":"%s"}]}\\n' "$FAKE_FASTFRAME/Cargo.toml"
"""
FAKE_UPDATER = """#!/usr/bin/env bash
printf '%s\\n' "$@" > "$FAKE_LOG_DIR/updater-args"
exit "${FAKE_UPDATER_EXIT:-0}"
"""


class UpdateTranslationsTest(unittest.TestCase):
    def setUp(self):
        self.root = Path(tempfile.mkdtemp(prefix="update-translations-"))
        self.addCleanup(shutil.rmtree, self.root)
        scripts = self.root / "repo/.github/scripts"
        scripts.mkdir(parents=True)
        shutil.copy2(WRAPPER, scripts / WRAPPER.name)
        self.repo = self.root / "repo"
        self.fastframe = self.root / "git/checkouts/fastframe/crates/fastframe-i18n"
        (self.fastframe / "scripts").mkdir(parents=True)
        (self.fastframe / "scripts/update-translations.sh").write_text(FAKE_UPDATER, encoding="utf-8")
        self.bin = self.root / "bin"
        self.bin.mkdir()
        cargo = self.bin / "cargo"
        cargo.write_text(FAKE_CARGO, encoding="utf-8")
        cargo.chmod(0o755)
        self.logs = self.root / "logs"
        self.logs.mkdir()

    def catalogue(self, name, text, folder="assets/i18n"):
        path = self.repo / folder / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(text.encode("utf-8"))
        return path

    def run_wrapper(self, *args, updater_exit=0):
        env = {
            key: value
            for key, value in os.environ.items()
            if not key.startswith(("LC_", "PYTHON")) and key != "LANG"
        }
        # A plain C locale with Python's UTF-8 fallbacks off, so the cleanup
        # only reads and writes UTF-8 because it says so.
        env.update(
            PATH=f"{self.bin}{os.pathsep}{env.get('PATH', '')}",
            LC_ALL="C",
            LANG="C",
            PYTHONUTF8="0",
            PYTHONCOERCECLOCALE="0",
            FAKE_LOG_DIR=str(self.logs),
            FAKE_FASTFRAME=str(self.fastframe),
            FAKE_UPDATER_EXIT=str(updater_exit),
        )
        # Run from elsewhere: the wrapper must find the repository itself.
        return subprocess.run(
            ["bash", str(self.repo / ".github/scripts/update-translations.sh"), *args],
            cwd=self.root,
            env=env,
            capture_output=True,
            text=True,
            encoding="utf-8",
        )

    def log(self, name):
        return (self.logs / name).read_text(encoding="utf-8").splitlines()

    def test_runs_fastframe_updater_with_spotifast_arguments(self):
        result = self.run_wrapper()
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(self.log("cargo-args"), ["metadata", "--format-version", "1", "--locked"])
        self.assertEqual(self.log("updater-args"), FIXED_ARGS)

    def test_passes_caller_flags_through(self):
        result = self.run_wrapper("--check", "--dir", "elsewhere")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(self.log("updater-args"), [*FIXED_ARGS, "--check", "--dir", "elsewhere"])

    def test_strips_orphan_flags_before_obsolete_entries_only(self):
        broken = self.catalogue("de-DE.po", CATALOGUE)
        clean = self.catalogue("ja.po", CLEAN_CATALOGUE)
        result = self.run_wrapper()
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(broken.read_bytes(), CLEANED.encode("utf-8"))
        self.assertEqual(clean.read_bytes(), CLEAN_CATALOGUE.encode("utf-8"))
        self.assertIn(f"{Path('assets/i18n/de-DE.po')}: removed stray flag line(s) [10, 15]", result.stdout)
        self.assertNotIn("ja.po", result.stdout)

    def test_check_changes_nothing(self):
        broken = self.catalogue("de-DE.po", CATALOGUE)
        result = self.run_wrapper("--check")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(broken.read_bytes(), CATALOGUE.encode("utf-8"))
        self.assertEqual(result.stdout, "")

    def test_a_failing_updater_fails_the_wrapper_before_any_cleanup(self):
        broken = self.catalogue("de-DE.po", CATALOGUE)
        for args in ((), ("--check",)):
            with self.subTest(args=args):
                result = self.run_wrapper(*args, updater_exit=3)
                self.assertEqual(result.returncode, 3)
                self.assertEqual(broken.read_bytes(), CATALOGUE.encode("utf-8"))

    def test_dir_cleans_that_directory_and_leaves_the_default_alone(self):
        default = self.catalogue("de-DE.po", CATALOGUE)
        chosen = self.catalogue("de-DE.po", CATALOGUE, folder="scratch/i18n")
        result = self.run_wrapper("--dir", "scratch/i18n")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(chosen.read_bytes(), CLEANED.encode("utf-8"))
        self.assertEqual(default.read_bytes(), CATALOGUE.encode("utf-8"))

    def test_dir_after_other_flags_is_still_found(self):
        chosen = self.catalogue("de-DE.po", CATALOGUE, folder="scratch/i18n")
        result = self.run_wrapper("--fuzzy-matching", "--keyword", "translated:2", "--dir", "scratch/i18n")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(chosen.read_bytes(), CLEANED.encode("utf-8"))

    def test_non_ascii_catalogues_survive_a_c_locale(self):
        broken = self.catalogue("de-DE.po", CATALOGUE)
        clean = self.catalogue("ja.po", CLEAN_CATALOGUE)
        result = self.run_wrapper()
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertNotIn("UnicodeDecodeError", result.stderr)
        self.assertIn("Größe".encode("utf-8"), broken.read_bytes())
        self.assertEqual(clean.read_bytes(), CLEAN_CATALOGUE.encode("utf-8"))


if __name__ == "__main__":
    unittest.main()
