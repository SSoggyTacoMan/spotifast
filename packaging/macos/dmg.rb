# frozen_string_literal: true

# native-packages supplies an owned copy, already signed when Apple credentials
# are configured. Keep it unchanged and package only this input.
# dmgbuild copies it with ditto and writes the Finder layout (background,
# window size, icon spots) straight into the image, so no Finder session is
# needed on the runner.
require "tmpdir"

payload, output = ARGV
abort "usage: dmg.rb PAYLOAD OUTPUT.dmg" unless payload && output
abort "output already exists: #{output}" if File.exist?(output)
abort "expected the signed Spotifast.app input" unless File.directory?(File.join(payload, "Spotifast.app"))

def run(*command)
  abort "failed: #{command.join(" ")}" unless system(*command)
end

here = __dir__
Dir.mktmpdir("spotifast-dmg-") do |directory|
  tools = File.join(directory, "tools")
  run("python3", "-m", "venv", tools)
  run(File.join(tools, "bin", "python"), "-m", "pip", "install", "--quiet",
    "--disable-pip-version-check", "--require-hashes", "--only-binary", ":all:",
    "-r", File.join(here, "dmg-requirements.txt"))

  art = File.join(directory, "art")
  Dir.mkdir(art)
  run("xcrun", "swift", File.join(here, "dmg-background.swift"), art)

  run(File.join(tools, "bin", "dmgbuild"), "-s", File.join(here, "dmg-settings.py"),
    "-D", "payload=#{File.expand_path(payload)}",
    "-D", "background=#{File.join(art, "background.png")}",
    "Spotifast", output)
end
abort "DMG verification failed" unless system("hdiutil", "verify", output)

# dmgbuild ignores ditto's exit status, so a failed copy would still build an
# image. Check that the app inside it is complete and its signature intact.
Dir.mktmpdir("spotifast-dmg-check-") do |mount|
  run("hdiutil", "attach", "-readonly", "-nobrowse", "-noautoopen", "-mountpoint", mount, output)
  begin
    run("codesign", "--verify", "--strict", File.join(mount, "Spotifast.app"))
  ensure
    system("hdiutil", "detach", "-quiet", mount) || system("hdiutil", "detach", "-force", "-quiet", mount)
  end
end
