---
title: The librespot Fork
description: Where this fork's librespot comes from, what it carries, and how to move it to a newer base.
---

This page is for maintainers of RustiSpot, a fork of Spotifast. It covers
the librespot fork that carries Spotify's DJ.

## Where it lives

Every `librespot-*` crate comes from
[`SSoggyTacoMan/librespot`](https://github.com/SSoggyTacoMan/librespot),
branch `spotifast-dj`. The repository is public and is a GitHub fork of
`crmne/librespot`.

`spotifast-dj` is the `crmne/librespot` `spotifast-dev` pin, commit
`46053103d75932e3fa66250d794d4dd827e67c93`, with the DJ commits on top. That
pin is librespot's `dev` branch plus the Spotifast patches listed in the
comment above the pins in `Cargo.toml`, each open as a librespot pull request.

`Cargo.toml` pins all seven crates to one commit of that branch:
`librespot-audio`, `librespot-connect`, `librespot-core`, `librespot-metadata`,
`librespot-oauth`, `librespot-playback` and `librespot-protocol`. The pins are
in `[patch.crates-io]`, so crates that ask for librespot 0.8 from crates.io get
the fork too, and only one copy is built.

## What it carries

On top of `4605310`, `spotifast-dj` carries these commits, oldest first:

| Commit | Author | Change |
| --- | --- | --- |
| `1af0c8f` | Siddh | core: resolve paged contexts and synthesize DJ narration |
| `2ba9465` | Siddh | connect: play Spotify's DJ |
| `9df827e` | Siddh | playback: speak the DJ's narration around its tracks |
| `4623bbe` | Siddh | playback: address DJ review feedback |
| `b0291b4` | SSoggyTacoMan | playback: report DJ lines, the DJ's state and a narration switch |
| `cb07dc3` | SSoggyTacoMan | connect: change to the DJ's next set |

The first four are librespot pull request
[#1797](https://github.com/librespot-org/librespot/pull/1797), "Play Spotify's
DJ, with its narration", which is still open. That pull request also has a
commit that plays mono audio on both channels. The fork does not need it: the
base already has `8c68baf`, which decodes local files in any channel layout.

The last two are this fork's own. They add `PlayerEvent::Narration`,
`PlayerEvent::DjStateChanged` with `DjSet`, `DjJumpRejected`,
`Player::set_narration_enabled`, `ConnectState::next_dj_set` and
`Spirc::dj_next_set`.

To list the stack again:

```sh
git log --oneline 4605310..origin/spotifast-dj
gh api repos/SSoggyTacoMan/librespot/compare/4605310...spotifast-dj \
  --jq '.ahead_by, .behind_by'
```

The license is librespot's MIT license, kept unchanged in the fork's
`LICENSE`. `THIRD_PARTY_NOTICES.md` names the fork.

## Policy

- Pin an exact commit SHA with `rev = "..."`. Do not pin a tag or a branch. A
  SHA cannot move, so `Cargo.lock`, the Nix build and every release build fetch
  the same source.
- All seven crates use the same SHA. Two revisions would build two copies of
  librespot, and their types would not match.
- Never force-push `spotifast-dj` and never delete a commit a pin has used.
  Cargo fetches the pinned SHA from GitHub, so an older release's source must
  stay reachable from a branch.
- `.github/scripts/check-dependency-sources.py` allows git sources under
  `github.com/crmne/` and `github.com/SSoggyTacoMan/` only. Keep it that way,
  and do not send this allowlist change to upstream Spotifast.
- The Nix package reads `Cargo.lock` with `allowBuiltinFetchGit = true`
  (`flake.nix`), so a new pin needs no Nix hash.

## Moving to a newer base

Do this when `crmne/librespot` moves its `spotifast-dev` pin, or when a
librespot release includes what the pin carries.

1. In a clone of the fork, fetch the new base:

   ```sh
   git remote add crmne https://github.com/crmne/librespot.git
   git fetch origin
   git fetch crmne spotifast-dev
   ```

   For a librespot release, fetch its tag instead:

   ```sh
   git remote add upstream https://github.com/librespot-org/librespot.git
   git fetch upstream tag vX.Y.Z
   ```

2. Put the DJ stack on the new base in a new branch, so the old commits stay
   reachable:

   ```sh
   git switch -c spotifast-dj-next crmne/spotifast-dev   # or: vX.Y.Z
   git cherry-pick --no-merges 4605310..origin/spotifast-dj
   ```

   `4605310` is the current base and `spotifast-dj` the active branch. Use
   whatever this page names after the last update.

   Resolve conflicts commit by commit and keep each commit's message and
   author. Drop a commit when the new base already has its change (see the
   next section).

3. Run the fork's checks on a machine with disk space: `cargo fmt --all --check`
   and `cargo test --workspace`, or the fork's `test.sh`. The fork's CI
   (`build.yml`) runs only on pushes to `dev` or `master` and on pull
   requests, so a push to a Spotifast branch gets no fork CI run.

4. Push the new branch. Keep the active stack linear: never merge the new
   branch into `spotifast-dj`, or the next update's range contains a merge and
   both copies of the DJ commits. Instead push the old branch's tip to an
   archive branch (for example `spotifast-dj-4605310`), so the old pin stays
   reachable, then make the new branch the active one under a new name and
   update the comment in `Cargo.toml`. No published commit disappears.

   Then update this page in the same RustiSpot pull request: the active branch
   name, the base SHA, the cherry-pick range and the list of carried commits.

5. In RustiSpot, set the new SHA on all seven `rev =` lines in `Cargo.toml`,
   update the comment above them, then refresh the lockfile:

   ```sh
   cargo update -p librespot-audio -p librespot-connect -p librespot-core \
     -p librespot-metadata -p librespot-oauth -p librespot-playback \
     -p librespot-protocol
   ```

   Check that every crate has one source:

   ```sh
   grep -A2 'name = "librespot-' Cargo.lock | grep '^source' | sort -u
   ```

   It must print exactly one line, with the new SHA.

6. Open a pull request. CI's `policy` job runs the dependency source check,
   `test` builds and tests on Linux and Windows (add the `all-platforms`
   label for macOS and Windows on ARM), and `Nix package` runs
   `nix build .#default`. Wait for all of them before merging.

## Dropping patches

Once librespot or the `crmne/librespot` pin includes a carried change, drop
that commit at the next rebase. When the new base carries all of the DJ
stack, pin the seven crates to that `crmne` commit instead, as
`CONTRIBUTING.md` asks, and remove the fork's comment from `Cargo.toml`. Do
not delete the fork's branch: older releases still name its commits.
