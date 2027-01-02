#!/bin/bash
# Spike only: runs a demo build on the Actions Mac with the system's glass off
# and on, and keeps window pictures, frame times and CPU shares. The demo's own
# --demo-shot reads egui's frame, where native views are missing, so this takes
# pictures of the screen. A refused screen picture is logged, never worked around.
#
# Usage: mac-glass-captures.sh <app binary> <output folder>
set -u
bin=$1
out=$2
mkdir -p "$out"
log="$out/measurements.txt"

cat > "$out/backdrop.swift" <<'SWIFT'
import AppKit
// A plain window behind the app: the worst cases for text over glass.
let kind = CommandLine.arguments[1]
final class Backdrop: NSView {
    override func draw(_ dirty: NSRect) {
        (kind == "white" ? NSColor.white : NSColor.black).setFill()
        bounds.fill()
        guard kind == "stripes" else { return }
        let colours: [NSColor] = [.white, .systemRed, .black, .systemYellow, .systemBlue]
        var x: CGFloat = 0
        var index = 0
        while x < bounds.width {
            colours[index % colours.count].setFill()
            NSRect(x: x, y: 0, width: 60, height: bounds.height).fill()
            x += 60
            index += 1
        }
    }
}
let app = NSApplication.shared
app.setActivationPolicy(.accessory)
let screen = NSScreen.main!.frame
let window = NSWindow(contentRect: screen, styleMask: .borderless, backing: .buffered, defer: false)
window.contentView = Backdrop(frame: screen)
window.orderFrontRegardless()
app.run()
SWIFT
swiftc -O -o "$out/backdrop" "$out/backdrop.swift" || exit 1

{
  sw_vers
  sysctl -n machdep.cpu.brand_string hw.ncpu
  system_profiler SPDisplaysDataType
} > "$log" 2>&1

# name, glass, tint, backdrop, demo surfaces, size
run() {
  local name=$1 glass=$2 tint=$3 behind=$4 show=$5 size=$6
  "$out/backdrop" "$behind" &
  local backdrop=$!
  sleep 1
  RUSTISPOT_GLASS=$glass RUSTISPOT_GLASS_TINT=$tint \
    "$bin" --demo --demo-show "$show" --demo-size "$size" --demo-hud \
    > "$out/$name.log" 2>&1 &
  local app=$!
  sleep 8
  # The second sample covers five seconds of steady drawing.
  top -l 2 -s 5 -n 40 -o cpu -stats pid,command,cpu > "$out/$name.top" 2>&1
  {
    echo "== $name glass=$glass tint=$tint behind=$behind show=$show size=$size"
    if kill -0 "$app" 2> /dev/null; then echo "running"; else echo "APP EXITED EARLY"; fi
    grep -m2 "mac-glass" "$out/$name.log" || echo "no glass line"
    # The first four half seconds are startup.
    grep "lyrics-hud" "$out/$name.log" | tail -n +5 | sed 's/[a-z_]*=//g' |
      awk '{f+=$2; s+=$2*$3; t+=$2*$4; if ($3>m) m=$3} END {if (f) printf "frames=%d mean_frame_ms=%.3f worst_half_second_ms=%.3f mean_stage_ms=%.3f\n", f, s/f, m, t/f; else print "no frame times"}'
    awk '/^PID/ {n++} n==2 && /RustiSpot|rustispot|WindowServer/ {print "cpu", $0}' "$out/$name.top"
  } >> "$log"
  perl -e 'alarm 20; exec @ARGV' screencapture -x "$out/$name.png" ||
    echo "screencapture failed for $name" >> "$log"
  kill "$app" "$backdrop" 2> /dev/null
  wait "$app" "$backdrop" 2> /dev/null
  rm -f "$out/$name.top"
}

# Frame times: off at both ends shows how much the machine drifts.
run time-off-1 off 45 stripes lyrics,dark 1200x760
run time-glass auto 45 stripes lyrics,dark 1200x760
run time-vibrancy vibrancy 45 stripes lyrics,dark 1200x760
run time-solid solid 45 stripes lyrics,dark 1200x760
run time-off-2 off 45 stripes lyrics,dark 1200x760
# Contrast at its worst: light behind the dark theme, dark behind the light one.
for glass in auto vibrancy; do
  for tint in 45 75; do
    run "dark-on-white-$glass-$tint" "$glass" "$tint" white lyrics,dark 1200x760
    run "light-on-black-$glass-$tint" "$glass" "$tint" black lyrics,light 1200x760
  done
done
run light-off off 45 black lyrics,light 1200x760
# The panes must follow another window size.
run small-glass auto 45 stripes lyrics,dark 940x620
rm -f "$out/backdrop" "$out/backdrop.swift"
cat "$log"
