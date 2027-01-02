---
title: Privacy
description: What RustiSpot stores on your computer, what it sends and to whom, and what it never collects.
nav_order: 4
---

RustiSpot is a desktop app that runs entirely on your computer. It has no
account of its own, no server, no telemetry, no analytics, and no advertising.
Its author receives nothing about you or how you use it.

This page covers the RustiSpot app, version 0.8.0 and later. Earlier versions
kept sign-ins in files instead of the system credential store; update to a
current release.

## What stays on your computer

- **Spotify sign-ins.** The grants Spotify issues when you sign in, and the
  reusable playback credential, use Credential Manager on Windows and
  Secret Service on Linux. On macOS, RustiSpot encrypts each credential in
  the state folder with one profile key kept in Keychain. The Flatpak, which cannot read your other passwords, seals them in
  its own folder with a key the Secret portal keeps for it. On Windows a copy encrypted for your Windows account also stays in
  the data folder, for when Credential Manager loses it. Your Spotify
  password never passes through RustiSpot; you sign in on Spotify's own
  pages. A proxy password, if you set one, uses the same store.
- **Settings and history.** Settings, window positions, recent plays, the
  last session, skins, themes and MilkDrop presets live in the config
  directory. A copy started from the Windows ZIP keeps them, its state and
  its caches in `rustispot-data` next to it, so anyone who can read that
  folder, on a shared USB drive say, can read them.
- **Caches.** Downloaded audio, artwork, lyrics and library metadata live in
  the cache directory and can be deleted at any time.
- **Log.** `rustispot.log` records errors and diagnostics. It stays on your
  computer and never contains credentials; share it only if you choose to
  attach it to a bug report.

[Settings & Files](/settings-and-files/) lists every location and what is safe
to delete. **Sign out** in Settings removes the stored credentials and the
cached library metadata: playlists, Home and Liked Songs.

## What is sent, and to whom

RustiSpot connects only to the services below.

- **Spotify.** Sign-in, your library, search, playlists, playback and Spotify
  Connect all go to Spotify, under your account. Spotify's own
  [privacy policy](https://www.spotify.com/legal/privacy-policy/) applies to
  that data. Home's **Made for you** and **Your top mixes** requests send an
  already verified Web API access token to Spotify's Home service as well as
  the playback session's Login5 bearer and client token. The resulting cards
  are cached in memory for ten minutes and saved in the account-scoped Home
  cache for the next start. Both caches are cleared on sign-out. If the Made
  for you request fails, the Web API receives playlist-name searches
  for approximate suggestions. Home's **New releases** request sends the
  playback session's Login5 bearer and client token to Spotify's Pathfinder
  service, which answers with the account's feed of new releases; when it
  cannot, the Web API is asked for the followed artists and their latest
  albums. The shelf is saved in the same Home cache.
- **Lyrics sources.** When lyrics are on screen, RustiSpot asks the sources
  that are on in the lyrics settings, under **Sources**. The word-timing
  catalogues below are asked at the same time, so each of them receives the
  song even when another one's answer is used. A source that is off is not
  asked, unless you choose it for a song under **Source for this song**.
  Answers, "none found" included, are kept on this computer for the time set
  under **Keep lyrics for** (30 days unless you change it; "none found" for at
  most 7). A song with its own synced words in a local file is not looked up.
  Like any website, each source sees your internet address and the name and
  version of the app asking. Your Spotify account goes only to Spotify.
- **LRCLIB.** When no catalogue has synced lyrics for the song, or you rank
  LRCLIB above the one that only timed whole lines, RustiSpot sends its artist,
  title, album and length to [lrclib.net](https://lrclib.net). Nothing identifying you is included. Short
  overloads are retried within a 20-second lookup budget, respecting
  `Retry-After`; search can recover when the exact lookup is temporarily
  unavailable. A failed lookup can use older cached lyrics, but never caches
  an outage as a missing transcription.
- **Spicy Lyrics.** RustiSpot makes no developer API requests for lyrics.
  It ignores legacy keys in settings and the environment. The next settings
  save omits the old key. Previously cached Spicy Lyrics syncs are no longer
  displayed. At startup, RustiSpot tries to delete old Spicy Lyrics cache
  files regardless of age. Files can remain on disk if RustiSpot cannot
  list the folder or delete them. SDK lyrics cannot enter the shared disk
  cache or its offline fallback. Contributor links must match the documented
  `https://spicylyrics.org/uid/<numeric ID>` format and, when provided,
  the contributor ID. Opening a profile hands that URL to your browser.
- **Spotify Canvas.** When the lyrics view or the Now Playing panel is open and
  Spotify Canvas is on (the default), RustiSpot asks Spotify for the playing
  track's Canvas over the signed-in playback session, the request Spotify's
  web player makes. If Spotify does not answer, the track's Spotify ID goes to
  Spicy Lyrics' Canvas service at
  `regional.canvasstore.slnode.spicylyrics.org` instead, with no account
  data. The Canvas MP4 is downloaded from Spotify's `canvaz.scdn.co` and
  decoded locally to play across the top of the Now Playing panel and in the
  song's half of full screen. Answers, including "no Canvas", are remembered
  for 24 hours. A failed lookup is retried once, then pauses before asking
  again.
- **AMLL TTML DB.** The track's artist and title go to
  [api.amll.dev](https://api.amll.dev), then the id of the matched entry, and
  community TTML comes back. Nothing identifying you is included.
- **Unison.** The artist, title and a search phrase go to
  [unison.boidu.dev](https://unison.boidu.dev), then the id of the matched
  entry. Its answer includes the
  submitter's display name and, when they have one, their curator page link.
  A credit link opens only a GitHub profile (AMLL) or a Unison curator page.
  Nothing identifying you is included.
- **lrc.red.** The track's ISRC (the recording's public code) goes to
  [lrc.red](https://lrc.red) first. When that finds nothing, the title and
  artist go there, followed by a request for the matched recording by ISRC.
  Nothing identifying you is included.
- **Better Lyrics.** The title, artist, album and length go to
  [api.betterlyrics.org](https://betterlyrics.org), which returns community
  timing it already holds. Nothing identifying you is included.
- **lrcmux.** The title, artist, album and length go to
  [api.lrcmux.dev](https://lrcmux.dev), which asks Deezer, KuGou and YouTube
  Music itself. Nothing identifying you is included.
- **NetEase Cloud Music.** A search phrase built from the artist and title,
  then the matched song id, go to
  [music.163.com](https://music.163.com). Nothing identifying you is
  included.
- **DeepL or Google Cloud Translation.** Only after you turn on **Translate
  lyrics** and give your own key. The words of each song whose lyrics you read
  go to the one you chose, with the language to translate into and your key.
  Translations are kept with the saved lyrics: **Look up this song again** and
  **Reload lyrics** remove those of the lyrics shown, and **Clear saved
  lyrics** removes them all. Your key is kept in the system credential store, and **Sign out**
  removes it.
- **GitHub.** Once a day, RustiSpot asks GitHub for the latest release. You
  can turn automatic checks off in Settings. Downloading an update, and the
  first opening of MilkDrop, also fetch files from GitHub. No Spotify data is
  sent.
- **Your local network.** RustiSpot looks for Spotify Connect speakers over
  mDNS and talks to the ones you choose.

Links you open from the app, such as the Winamp Skin Museum or this website,
open in your browser.

## This website

This fork's website, rustispot.ssoggy.com, runs no analytics. Upstream's site,
spotifast.rocks, counts page visits with [Plausible](https://plausible.io/data-policy),
which uses no cookies and collects no personal data. The app itself contains
no analytics.

## Questions

Ask on [GitHub](https://github.com/SSoggyTacoMan/rustispot/issues).

## Optional Spotify Soloist

Enabling [Soloist](/soloist/) downloads Spotify's separate software from
`soloist-builds.spotifycdn.com`. It makes its own Spotify connections under
Spotify's privacy policy, including any diagnostics its binary implements.
RustiSpot's proxy does not configure those streaming connections. The personal
key is saved in the system credential store, but Soloist requires it in the
running process's arguments. RustiSpot does not log those arguments or the
child's output. Pairing state is stored in RustiSpot's private state folder
and removed at sign-out. Its unauthenticated local control socket is bound
to loopback only, never to the LAN. Soloist also announces itself on the local
network; on a Mac, RustiSpot stops that [once it is paired](/soloist/#local-network).
See the setup page for details and limits.
