"""Exercise native and Flatpak launcher installs using a release payload.

Uses the actual AUR package() and Flatpak install commands, without compiling or
launching the app. Ruby provides the existing YAML parser; no Python packages.
"""
import configparser
import json
import os
from pathlib import Path
import shlex
import shutil
import subprocess
import tempfile
import unittest

ROOT = Path(__file__).resolve().parent.parent


def yaml(path):
    return json.loads(subprocess.check_output([
        "ruby", "-rjson", "-ryaml", "-e",
        "puts JSON.generate(YAML.safe_load_file(ARGV.fetch(0), aliases: false))", str(path),
    ], text=True))


def payload(root):
    (root / "packaging/applications").mkdir(parents=True)
    (root / "packaging/icons").mkdir(parents=True)
    shutil.copyfile(ROOT / "packaging/applications/spotifast.desktop",
                    root / "packaging/applications/spotifast.desktop")
    shutil.copyfile(ROOT / "packaging/icons/spotifast.svg", root / "packaging/icons/spotifast.svg")
    (root / "target/release").mkdir(parents=True)
    for name in ["spotifast", "target/release/spotifast"]:
        shutil.copyfile(shutil.which("true"), root / name)
    for name in ["LICENSE", "README.md"]:
        shutil.copyfile(ROOT / name, root / name)
    shutil.copytree(ROOT / "contrib/omarchy", root / "contrib/omarchy")
    (root / "packaging/flatpak").mkdir()
    shutil.copyfile(ROOT / "packaging/flatpak/com.ssoggy.RustiSpot.metainfo.xml",
                    root / "packaging/flatpak/com.ssoggy.RustiSpot.metainfo.xml")


def gnu(tool):
    try:
        version = subprocess.run([tool, "--version"], capture_output=True, text=True)
    except OSError:
        return False
    return version.returncode == 0 and "GNU" in version.stdout


# The AUR and Flatpak builds run on Linux, with GNU install -D and sed -i.
# BSD's (macOS) take other flags, so those tests skip there.
GNU_TOOLS = unittest.skipUnless(gnu("install") and gnu("sed"), "needs GNU install and sed")


class LauncherInstallTest(unittest.TestCase):
    def test_generated_aur_versions_start_at_the_requested_release(self):
        for package in ["spotifast", "spotifast-bin", "spotifast-git"]:
            with self.subTest(package=package), tempfile.TemporaryDirectory() as directory:
                recipe = Path(directory) / "PKGBUILD"
                template = (ROOT / f"packaging/arch/{package}/PKGBUILD.in").read_text()
                recipe.write_text(template.replace("@VERSION@", "9.8.7"))
                version = subprocess.check_output([
                    "bash", "-c", 'source "$1"; printf "%s" "$pkgver"', "check", str(recipe),
                ], text=True)
                self.assertEqual(version, "9.8.7")

    def check_launcher(self, prefix, desktop, window_class, icon):
        entries = list((prefix / "share/applications").glob("*.desktop"))
        self.assertEqual([p.name for p in entries], [desktop + ".desktop"])
        parser = configparser.ConfigParser(interpolation=None)
        parser.read(entries[0])
        entry = parser["Desktop Entry"]
        self.assertEqual(entry["Name"], "RustiSpot")
        self.assertEqual(entry["Icon"], icon)
        self.assertEqual(entry["StartupWMClass"], window_class)
        self.assertEqual(entry["Exec"], "rustispot %u")
        self.assertIn("x-scheme-handler/spotify;", entry["MimeType"])
        icons = list((prefix / "share/icons/hicolor/scalable/apps").glob("*.svg"))
        self.assertEqual([p.name for p in icons], [icon + ".svg"])
        self.assertEqual(icons[0].read_bytes(), (ROOT / "packaging/icons/spotifast.svg").read_bytes())
        self.assertFalse((prefix / "bin/rustispot").is_symlink())
        self.assertTrue((prefix / "bin/rustispot").is_file())
        self.assertEqual([p.name for p in (prefix / "bin").iterdir()], ["rustispot"])

    @GNU_TOOLS
    def test_aur_payloads_install_the_launcher(self):
        for package in ["spotifast", "spotifast-bin", "spotifast-git"]:
            with self.subTest(package=package), tempfile.TemporaryDirectory() as directory:
                root = Path(directory)
                if package.endswith("-bin"):
                    relative = "spotifast-v9.8.7-x86_64-unknown-linux-gnu"
                elif package.endswith("-git"):
                    relative = "rustispot-git"
                else:
                    relative = "spotifast-9.8.7"
                payload(root / "src" / relative)
                template = ROOT / f"packaging/arch/{package}/PKGBUILD.in"
                command = "source " + shlex.quote(str(template)) + "; pkgver=9.8.7; package"
                subprocess.run(["bash", "-euc", command], check=True, cwd=root, env={
                    **os.environ, "CARCH": "x86_64", "srcdir": str(root / "src"),
                    "pkgdir": str(root / "pkg"),
                })
                self.check_launcher(root / "pkg/usr", "rustispot", "rustispot", "rustispot")

    @GNU_TOOLS
    def test_flatpak_install_commands_keep_app_id_and_icon_aligned(self):
        for manifest in ["com.ssoggy.RustiSpot.yml", "com.ssoggy.RustiSpot.bundle.yml"]:
            config = yaml(ROOT / "packaging/flatpak" / manifest)
            commands = config["modules"][-1]["build-commands"]
            with self.subTest(manifest=manifest), tempfile.TemporaryDirectory() as directory:
                root = Path(directory)
                payload(root / "source")
                # Exercise installation only. Cargo build coverage belongs to
                # the app suites; this fixture supplies the completed input.
                commands_to_run = [c for c in commands if not c.startswith("cargo ")]
                command = "\n".join(c.replace("/app/", str(root / "app") + "/") for c in commands_to_run)
                subprocess.run(["bash", "-euc", command], check=True, cwd=root / "source")
                self.check_launcher(root / "app", config["id"], config["id"], config["id"])

    def test_native_manifest_installs_the_launcher_and_icon(self):
        config = yaml(ROOT / "native-packages.yaml")
        contents = {entry["dst"]: entry["src"] for entry in config["nfpm"]["contents"]}
        self.assertEqual(config["nfpm"]["name"], "rustispot")
        self.assertEqual(config["nfpm"]["contents"], yaml(ROOT / "appimage.yaml")["nfpm"]["contents"])
        self.assertEqual(contents["/usr/bin/rustispot"], "@PAYLOAD@/spotifast-v@VERSION@-@TARGET@/spotifast")
        for path in ["/usr/share/applications/rustispot.desktop",
                     "/usr/share/icons/hicolor/scalable/apps/rustispot.svg"]:
            self.assertTrue((ROOT / contents[path]).is_file())
        desktop = (ROOT / contents["/usr/share/applications/rustispot.desktop"]).read_text()
        for line in ["Name=RustiSpot", "Exec=rustispot %u", "StartupWMClass=rustispot", "Icon=rustispot"]:
            self.assertIn(line, desktop.splitlines())


if __name__ == "__main__":
    unittest.main()
