#!/usr/bin/env bash
# Updates assets/i18n with fastframe-i18n's script, from the checkout Cargo
# already has. Requires GNU gettext tools with Rust support; normal Cargo
# builds do not. Pass --check to fail on a stale template instead.
set -euo pipefail
cd "$(dirname "$0")/../.."
crate=$(cargo metadata --format-version 1 --locked |
    grep -o '"manifest_path":"[^"]*fastframe-i18n/Cargo.toml"' | head -n1 |
    sed 's/^"manifest_path":"//; s/Cargo.toml"$//')
bash "$crate/scripts/update-translations.sh" --package Spotifast --domain spotifast \
    --bugs 'https://github.com/SSoggyTacoMan/spotifast/issues/new?template=translation.yml' --keyword gettext "$@"

# msgmerge can leave a rust-format flag line un-commented right before an
# obsolete entry. polib treats that line as the start of a new message, so the
# localization test sees one extra empty message in every catalogue. Strip
# those orphan flags from the same directory the updater used; --check changes
# nothing.
dir=assets/i18n
check=no
args=("$@")
index=0
while [[ $index -lt ${#args[@]} ]]; do
    case "${args[$index]}" in
        --check) check=yes; index=$((index + 1)) ;;
        --dir) dir=${args[$((index + 1))]:?}; index=$((index + 2)) ;;
        *) index=$((index + 1)) ;;
    esac
done
if [[ $check == yes ]]; then
    exit 0
fi
I18N_DIR="$dir" python3 - <<'PY'
from pathlib import Path
import os

directory = Path(os.environ["I18N_DIR"])
for path in sorted(directory.glob("*.po")):
    lines = path.read_text(encoding="utf-8").splitlines(keepends=True)
    kept = []
    removed = []
    for index, line in enumerate(lines):
        if line.startswith("#,"):
            next_index = index + 1
            while next_index < len(lines) and not lines[next_index].strip():
                next_index += 1
            if next_index < len(lines) and lines[next_index].startswith("#~"):
                removed.append(index + 1)
                continue
        kept.append(line)
    if removed:
        path.write_text("".join(kept), encoding="utf-8")
        print(f"{path}: removed stray flag line(s) {removed}")
PY
