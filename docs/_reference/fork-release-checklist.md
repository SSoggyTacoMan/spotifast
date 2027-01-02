---
title: Fork Release Checklist
description: The steps to release the Spicy Lyrics fork from its own repository, and which ones are still blocked.
---

This page is for maintainers of RustiSpot, the Spicy Lyrics fork of upstream Spotifast. It follows
`.github/workflows/release.yml` and the "Releases" section of `AGENTS.md`,
adapted to `SSoggyTacoMan/rustispot`.

No fork release has been published yet. As of December 2026 the fork has
upstream's tags up to `v0.17.1`, no GitHub releases, no Release workflow
runs and no repository variables. Its environments are `mac-project-signing`
and `release-signing`, which holds the fork's update signing key (set up
2026-12-19).

## What blocks a release

These open decisions come from section 10 of the roadmap. A step that depends
on one says so.

| Blocker | Why it matters |
| --- | --- |
| Version scheme (10.1) | Decided 2026-12-19: the fork's own line starts at `1.0.0`, with no suffix. The tag must equal `Cargo.toml`'s version with a `v` in front, and a tag with a `-` is a prerelease. Keep the development version until the release commit. |
| App identity (10.1) | Decided 2026-12-19: a new name and identity, so the fork installs beside upstream. The owner chose RustiSpot. The app and Flatpak use `com.ssoggy.RustiSpot`. Check that a fresh sign-in uses an independent profile and that removing RustiSpot leaves upstream Spotifast working. |
| Update signing key (10.2) | `publish` signs `checksums.txt` with `SPOTIFAST_UPDATE_SIGNING_KEY` from the `release-signing` environment and checks it against `assets/update-public-key.hex`. Done 2026-12-19: the fork's own key pair; the private half is the environment secret (with a Keychain backup on the owner's Mac). |
| Website (10.3) | The fork's site is on Vercel at `rustispot.ssoggy.com`, built from `docs/` on every push to `main`. `docs.yml` (GitHub Pages) runs only in upstream's repository, so the fork's pushes and releases skip it. The home page and the README say the fork has no release yet, and `docs/_guide/download.md` offers upstream's builds under a notice; all three need the fork's own links with its first release. |
| Package metadata and feeds (10.4) | Check the RustiSpot package metadata and signing identity on each platform. AppImage update metadata, release validation, package source URLs and the release repository now point to `SSoggyTacoMan/rustispot`. Verify actual archives and checksums before publishing. The packaging workflow receives no downstream publishing secrets. Neither manifest contains hosted or upstream publishing destinations. CI uses checksummed upstream v0.17.3 test inputs only when no release is requested. The fork has no Homebrew tap, AUR package or hosted repository. |
| macOS and Windows signing (10.4) | Without credentials the builds are unsigned. Azure signing is skipped while `AZURE_SIGNING_PROFILE` is empty, and the Apple secrets are optional. |

## One-time setup

- [x] Make a fork update signing key pair. Commit only the public key, in
  `assets/update-public-key.hex`. Done 2026-12-19.
- [x] Create a `release-signing` environment in `SSoggyTacoMan/rustispot`
  with a required reviewer and deployments limited to `v*` tags. Store the
  private key there as `SPOTIFAST_UPDATE_SIGNING_KEY`. Done 2026-12-19.
- [ ] Leave `PUBLISH_AUR`, `PUBLISH_HOMEBREW` and `PUBLISH_HOSTED` unset, so
  the packaging job never publishes to a feed.
- [ ] The `windows` job names a `windows-signing` environment. GitHub creates
  it empty on first use, and the job then builds unsigned packages.

## 1. The release commit

Make one commit on `main` and push it before the tag, so the binaries report
the right version.

- [ ] Set `version` in `Cargo.toml` to `1.0.0` for the first stable release.
- [ ] Refresh `Cargo.lock`. `cargo update --workspace` rewrites the crate's
  own entry without a build. CI builds with `--locked` and fails on a stale
  lockfile.
- [ ] Add a `<release version="..." date="...">` entry to
  `packaging/flatpak/com.ssoggy.RustiSpot.metainfo.xml`.
- [ ] Write `packaging/release-notes/vVERSION.md`. `packaging/test-release-names.py`,
  run by CI's `quality` job, fails when the file for the current version is
  missing or empty. Follow the release notes style in `AGENTS.md`. Also name
  the upstream Spotifast version the release is based on, and keep the
  Spicy Lyrics credit.
- [ ] For a stable release, set `rustispot_version` in `docs/_config.yml` and
  replace the version entry in `docs/_data/versions.yml`. A prerelease leaves
  both alone.
- [ ] For a stable release, before pushing that commit: in the Vercel project,
  turn off **Auto-assign Custom Production Domains** (Settings, Environments,
  Production). Vercel then builds `main` but `rustispot.ssoggy.com` keeps the
  last promoted page until you promote a new one in section 6.
- [ ] For a stable release, point both download entry points at the fork's
  files for this version: `docs/_guide/download.md` (the `base` address and the
  releases page link), `docs/_data/versions.yml`, and the `hero.download`
  installers and `linux_command` in `docs/index.md`. The fork hosts no install
  script, so do not leave upstream's `linux_command` there.
- [ ] If the librespot pin changed, follow the
  [librespot fork](/librespot-fork/) page first.
- [ ] Push and wait for every required CI job on that commit, including
  `Nix package` (`nix build .#default`).

## 2. Before tagging

There is no dry-run release workflow. These checks run without a tag and
publish nothing:

- [ ] The `Mac test build` workflow builds an ad-hoc signed `RustiSpot.app`
  for macOS arm64 on any push to a branch other than `main`, or by hand.
- [ ] CI's `test` job on Windows builds the Windows Installer package and
  installs, updates and removes it (`packaging/windows/test-msi.py`).

## 3. The tag

- [ ] Confirm side-by-side installation, package ownership and signing before tagging.
  The release workflow attaches native packages to GitHub automatically.
- [ ] Tag the release commit and push the tag to `origin`
  (`SSoggyTacoMan/rustispot`) only:

  ```sh
  git tag vVERSION
  git push origin vVERSION
  ```

  The `build` jobs fail when the tag and `Cargo.toml` disagree, and then
  `publish` does not run.

## 4. The Release workflow

- [ ] `build` builds Linux x86_64 and arm64 archives and the Windows x64 and
  arm64 binaries.
- [ ] For a stable tag, `build` also makes AppImages. `release-names.py`
  refuses one whose update string does not point at the fork's releases.
- [ ] `windows` packages the Windows zip and MSI. `macos` builds the universal
  DMG. `flatpak` builds the bundle, and its failure does not hold the release.
- [ ] `publish` waits for approval in `release-signing`. Approve it. It adds
  the source archive, writes `checksums.txt` with `packaging/release-names.py`,
  signs it as `checksums.txt.sig`, verifies the signature and creates the
  GitHub release from the written notes. A tag with a `-` is published as a
  prerelease, which the app's update check never offers.

## 5. Check the release

- [ ] Every artifact is attached, with `checksums.txt` and `checksums.txt.sig`.
- [ ] The release shows the written notes, not generated ones, and the
  download links work.
- [ ] On each platform you ship, install the release fresh.
- [ ] If an earlier stable fork release exists and this one is stable, also
  update to it from that build. The updater reads the fork's releases
  (`src/updates.rs`). A copy that carries upstream's key refuses a fork-signed
  release, so moving from upstream or an older build needs one manual install.
  For the first fork release or a prerelease there is no update path: test
  the manual install only and record that the update path was not tested.
- [ ] Report only the platforms you actually tested.

A prerelease stops here.

## 6. Stable releases only

- [ ] The `docs` job shows as skipped. It must never deploy to
  `spotifast.rocks`.
- [ ] Once section 5 passes, promote the Vercel deployment of the release
  commit to production. Until then visitors keep the previous download page.
  If publishing stalls, promote nothing.
- [ ] On `rustispot.ssoggy.com`, follow the installer and checksum links on
  both the home page and the download page. Every one must download this
  release from `SSoggyTacoMan/rustispot`.
- [ ] Verify the attached Linux packages install `rustispot` alongside upstream
  and that uninstalling either leaves the other working.
- [ ] **Blocked on 10.4.** Skip Homebrew and AUR. The fork has neither, and
  it never publishes under upstream's feed names.
