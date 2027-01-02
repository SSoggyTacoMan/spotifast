#!/bin/bash
# Build RustiSpot.app from a GUI binary, on a macOS machine.
#
#   packaging/macos/bundle.sh <binary> <output.app> <version>
#
# Set CODESIGN_IDENTITY to sign with a Developer ID; the default is an ad-hoc
# signature, which arm64 requires before the app will launch at all.
#
# The .icns is committed ready-made: its small sizes are drawn with a heavier
# line, which shrinking the 1024px PNG would lose. The Info.plist template
# lives next to this script.
set -euo pipefail

binary="$1"
app="$2"
version="$3"
here="$(cd "$(dirname "$0")" && pwd)"

rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"

executable=RustiSpot
identifier=com.ssoggy.RustiSpot
cp "$binary" "$app/Contents/MacOS/$executable"
chmod 755 "$app/Contents/MacOS/$executable"
# The build number has to be numbers: a release candidate's -rc1 comes off.
build="${version%%-*}"
sed -e "s/__VERSION__/$version/g" -e "s/__BUILD__/$build/g" \
    -e "s/__EXECUTABLE__/$executable/g" -e "s/__IDENTIFIER__/$identifier/g" "$here/Info.plist" \
    > "$app/Contents/Info.plist"
# Starting in the tray at login: a login item cannot pass --start-hidden, so
# SMAppService registers this agent from the bundle instead (#122).
mkdir -p "$app/Contents/Library/LaunchAgents"
cp "$here/autostart.plist" "$app/Contents/Library/LaunchAgents/$identifier.autostart.plist"

cp "$here/rustispot.icns" "$app/Contents/Resources/rustispot.icns"

# macOS 26 and later draw the icon from RustiSpot.icon instead: dark on gold,
# or gold on dark when the system's icon style is dark. Only actool from Xcode
# 26 or later can compile it. Without one the app keeps the .icns everywhere,
# which is fine for a local build but not for one we hand out.
compiled="$(mktemp -d)"
if xcrun actool "$here/RustiSpot.icon" --compile "$compiled" \
    --app-icon RustiSpot --output-partial-info-plist "$compiled/icon.plist" \
    --platform macosx --target-device mac --minimum-deployment-target 26.0 \
    > "$compiled/actool.log" 2>&1 && [[ -s "$compiled/Assets.car" ]]; then
    cp "$compiled/Assets.car" "$app/Contents/Resources/Assets.car"
    /usr/libexec/PlistBuddy -c "Add :CFBundleIconName string RustiSpot" \
        "$app/Contents/Info.plist"
else
    cat "$compiled/actool.log" >&2
    echo "bundle.sh: no light and dark icon, it needs Xcode 26 or later" >&2
    [[ -z "${CI:-}" ]] || exit 1
fi
rm -rf "$compiled"

# arm64 refuses to launch an unsigned bundle, so sign one way or another.
if [ -n "${CODESIGN_IDENTITY:-}" ]; then
    codesign --force --timestamp --options runtime \
        --sign "$CODESIGN_IDENTITY" "$app"
else
    codesign --force --sign - "$app"
fi
codesign --verify --strict "$app"

echo "$app"
