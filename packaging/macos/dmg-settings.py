# dmgbuild settings for the Spotifast disk image, run by dmg.rb. The icon
# spots are in points from the top left and match dmg-background.swift.
import os

payload = defines["payload"]

format = "UDZO"
files = [os.path.join(payload, name) for name in sorted(os.listdir(payload))]
symlinks = {"Applications": "/Applications"}
hide_extensions = ["Spotifast.app"]

background = defines["background"]
# Finder's window bounds include the title bar, so the frame is taller than
# the 440-point layout; the background image extends past it.
window_rect = ((200, 200), (660, 470))
default_view = "icon-view"
icon_size = 112
text_size = 13
icon_locations = {
    "Spotifast.app": (170, 175),
    "Applications": (490, 175),
    "README.md": (250, 350),
    "LICENSE": (410, 350),
}
