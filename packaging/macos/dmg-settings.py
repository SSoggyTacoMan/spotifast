# dmgbuild settings for the Spotifast disk image, run by dmg.rb. The icon
# spots are in points from the top left and match dmg-background.swift.
import os

payload = defines["payload"]

format = "UDZO"
# LICENSE has no extension, so Finder would show it with a blank document
# icon; as LICENSE.txt it gets the plain-text icon. Extensions stay hidden.
renames = {"LICENSE": "LICENSE.txt"}
files = [
    (os.path.join(payload, name), renames.get(name, name))
    for name in sorted(os.listdir(payload))
    if not name.startswith(".")
]
symlinks = {"Applications": "/Applications"}
# Finder already shows Spotifast.app without its extension; setting the flag
# on the bundle writes Finder info that breaks `codesign --verify --strict`.
hide_extensions = ["LICENSE.txt", "README.md"]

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
    "LICENSE.txt": (410, 350),
}
