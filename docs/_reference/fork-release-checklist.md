---
title: Fork Release Checklist
description: The steps to release the Spicy Lyrics fork from its own repository, and which ones are still blocked.
---

This page is for maintainers of the Spicy Lyrics fork of Spotifast. It follows
`.github/workflows/release.yml` and the "Releases" section of `AGENTS.md`,
adapted to `SSoggyTacoMan/spotifast`.

No fork release has been published yet. As of December 2026 the fork has
upstream's tags up to `v0.17.1`, no GitHub releases, no Release workflow
runs, no repository variables and one environment (`mac-project-signing`).
The `publish` job cannot succeed until the signing key below exists.

## What blocks a release

These open decisions come from section 10 of the roadmap. A step that depends
on one says so.

| Blocker | Why it matters |
| --- | --- |
| Version scheme (10.1) | The tag must equal `Cargo.toml`'s version with a `v` in front. `Cargo.toml` says `0.18.0`, which is also upstream's release. A tag with a `-` is a prerelease. |
| App identity (10.1) | The bundle ID `rocks.spotifast.Spotifast`, the Flatpak ID and the settings folder decide whether a fork build replaces upstream's or installs beside it. |
| Update signing key (10.2) | `publish` signs `checksums.txt` with `SPOTIFAST_UPDATE_SIGNING_KEY` from the `release-signing` environment and checks it against `assets/update-public-key.hex`, which still holds upstream's public key. |
| Website (10.3) | The `docs` job deploys the site through `docs.yml`. `docs/CNAME` names `spotifast.rocks`, and the fork has no Pages site. |
| Package metadata and feeds (10.4) | `native-packages.yaml` and `packaging/` still name upstream's maintainer and publisher. Stable AppImages embed the update string `gh-releases-zsync|crmne|spotifast|latest|...` (`native-packages.yaml`, both AppImage entries), so AppImageUpdate would follow upstream's releases. Change it together with the expected string in `packaging/release-names.py`, which `publish` enforces. The fork has no Homebrew tap, AUR package or hosted repository. |
| macOS and Windows signing (10.4) | Without credentials the builds are unsigned. Azure signing is skipped while `AZURE_SIGNING_PROFILE` is empty, and the Apple secrets are optional. |

## One-time setup

- [ ] **Blocked on 10.2.** Make a fork update signing key pair. Commit only
  the public key, in `assets/update-public-key.hex`.
- [ ] **Blocked on 10.2.** Create a `release-signing` environment in
  `SSoggyTacoMan/spotifast` with a required reviewer and deployments limited
  to `v*` tags. Store the private key there as `SPOTIFAST_UPDATE_SIGNING_KEY`.
- [ ] Leave `PUBLISH_AUR`, `PUBLISH_HOMEBREW`, `PUBLISH_HOSTED` and
  `PUBLISH_COPR` unset, so the packaging job never publishes to a feed.
- [ ] The `windows` job names a `windows-signing` environment. GitHub creates
  it empty on first use, and the job then builds unsigned packages.

## 1. The release commit

Make one commit on `main` and push it before the tag, so the binaries report
the right version.

- [ ] **Blocked on 10.1.** Set `version` in `Cargo.toml`.
- [ ] Refresh `Cargo.lock`. `cargo update --workspace` rewrites the crate's
  own entry without a build. CI builds with `--locked` and fails on a stale
  lockfile.
- [ ] Add a `<release version="..." date="...">` entry to
  `packaging/flatpak/rocks.spotifast.Spotifast.metainfo.xml`.
- [ ] Write `packaging/release-notes/vVERSION.md`. `packaging/test-release-names.py`,
  run by CI's `quality` job, fails when the file for the current version is
  missing or empty. Follow the release notes style in `AGENTS.md`. Also name
  the upstream Spotifast version the release is based on, and keep the
  Spicy Lyrics credit.
- [ ] For a stable release, set `spotifast_version` in `docs/_config.yml` and
  replace the version entry in `docs/_data/versions.yml`. A prerelease leaves
  both alone.
- [ ] If the librespot pin changed, follow the
  [librespot fork](/librespot-fork/) page first.
- [ ] Push and wait for every required CI job on that commit, including
  `Nix package` (`nix build .#default`).

## 2. Before tagging

There is no dry-run release workflow. These checks run without a tag and
publish nothing:

- [ ] The `Mac test build` workflow builds an ad-hoc signed `Spotifast.app`
  for macOS arm64 on any push to a branch other than `main`, or by hand.
- [ ] CI's `test` job on Windows builds the Windows Installer package and
  installs, updates and removes it (`packaging/windows/test-msi.py`).

## 3. The tag

- [ ] **Blocked on 10.1 and 10.2.** A stable tag (no `-`) is also blocked on
  10.3 and 10.4: once `publish` succeeds, `release.yml` starts the `docs` and
  `packaging` jobs by itself, and a later checklist step cannot stop them.
  Until those are resolved, tag prereleases only.
- [ ] Tag the release commit and push the tag to `origin`
  (`SSoggyTacoMan/spotifast`) only:

  ```sh
  git tag vVERSION
  git push origin vVERSION
  ```

  The `build` jobs fail when the tag and `Cargo.toml` disagree, and then
  `publish` does not run.
- [ ] For a stable tag, push no docs change to `main` between the tag and the
  published release: that deploy would build `/` from the new tag before its
  downloads exist.

## 4. The Release workflow

- [ ] `build` builds Linux x86_64 and arm64 archives and the Windows x64 and
  arm64 binaries.
- [ ] **Blocked on 10.4.** For a stable tag, `build` also makes AppImages,
  whose update string still points at upstream's releases (see the 10.4 row).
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

- [ ] **Blocked on 10.3.** The `docs` job deploys the website after `publish`.
  Until the fork has its own site, it must not deploy to `spotifast.rocks`.
- [ ] **Blocked on 10.4.** The `packaging` job builds the Linux packages and
  attaches them to the release. Their metadata still names upstream's
  maintainer.
- [ ] **Blocked on 10.4.** Skip Homebrew and AUR. The fork has neither, and
  it never publishes under upstream's feed names.
