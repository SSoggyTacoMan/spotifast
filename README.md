<p align="center">
  <picture>
    <source media="(prefers-color-scheme: light)" srcset="docs/assets/images/logo-light.svg">
    <img src="docs/assets/images/logo.svg" alt="RustiSpot logo" width="88" height="88">
  </picture>
</p>

<h1 align="center">RustiSpot</h1>

<p align="center">
  A native Spotify client for Linux, macOS and Windows, with the moving lyrics from Spicy Lyrics.<br>
  Made by <a href="https://github.com/SSoggyTacoMan">SSoggyTacoMan</a>, built on
  <a href="https://github.com/crmne/spotifast">Spotifast</a> by
  <a href="https://paolino.me">Carmine Paolino</a> and its contributors.
</p>

<p align="center">
  <a href="Cargo.toml"><img src="https://img.shields.io/badge/Built_with-Rust-1ed760" alt="Built with Rust"></a>
  <a href="#install"><img src="https://img.shields.io/badge/Linux_%C2%B7_macOS_%C2%B7_Windows-24292f" alt="Linux, macOS, and Windows"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-AGPL--3.0-1ed760" alt="AGPL-3.0 license"></a>
</p>

![RustiSpot Home with the Now Playing panel, Canvas and lyrics card open beside the playlist library and player](docs/screenshot.png)

RustiSpot is written in Rust with [egui](https://www.egui.rs) and
[fastframe](https://fastframe.dev), and has no browser engine. Music plays
through Spotify's own [Soloist](https://rustispot.ssoggy.com/soloist/) player or
the built-in [librespot](https://github.com/librespot-org/librespot) one.

- **You need Spotify Premium to play music.** Free accounts can browse and search.
- **There is no release yet.** You have to [build it from source](#install).
- **The lyrics renderer is an unofficial port.** Spicy Lyrics'
  own syncs are coming soon.

[Watch the lyrics](docs/assets/videos/lyrics.mp4) ·
[Watch the whole app](https://github.com/user-attachments/assets/a5f669ce-b3b7-4f8e-9933-976a78876c7e) ·
[User guide](https://rustispot.ssoggy.com/using-rustispot/)

## What it does

- **Lyrics:** words fill in as they are sung, with duets, backing vocals and
  translations. They come from Spotify, LRCLIB and six community catalogues.
- **Library:** playlists, Liked Songs, albums, artists and podcasts. You can
  search, and create, edit and reorder your playlists.
- **Spotify Connect:** play on this computer, or control your phone, TV, Sonos
  and Google Cast speakers.
- **Smart Shuffle and DJ:** mix suggestions into a playlist, or play Spotify's
  DJ on this computer if your account has it.
- **Queue and sleep timer:** reorder the songs you queued while the built-in
  player is playing, and stop after a set time, this song or three more.
- **Local files:** play the local files in your playlists from a folder you
  choose, with the built-in player.
- **Equalizer:** ten bands, with presets. With Soloist it works only on
  [some systems](https://rustispot.ssoggy.com/soloist/).
- **Themes:** light, dark, your own colours, or your Omarchy desktop theme. You can
  import and export themes from the picker.
- **Desktop:** media keys, keyboard shortcuts, a tray icon, a command line, and a
  small player in the macOS menu bar.

## Install

Build it with Rust 1.98 or newer:

```sh
cargo install --git https://github.com/SSoggyTacoMan/rustispot --locked
```

[Build from source](https://rustispot.ssoggy.com/getting-started/#build-from-source)
lists the tools this needs.

Upstream Spotifast has ready-made builds for Linux, macOS, and Windows on
[its own download page](https://spotifast.rocks/download/). They do not have
this fork's lyrics, Smart Shuffle or DJ. They keep separate settings and
sign-ins, so both can be installed.

On macOS, one Keychain item protects your saved credentials. When upgrading
from an older build, macOS may ask once for each old item as RustiSpot
[migrates your sign-in](docs/_reference/settings-and-files.md#macos-keychain).

## First playback

1. Register RustiSpot with Spotify, as the sign-in screen shows: in the
   [Spotify developer dashboard](https://developer.spotify.com/dashboard),
   click **Create app**, Spotify's name for this registration, with the
   redirect URI `http://127.0.0.1:8989/login` and **Web API** ticked. It takes
   about two minutes and gives you a Client ID. Spotify requires Premium on the
   account that registers, so a Free account can't do this step itself and
   needs a Client ID from someone with Premium who adds the account to theirs.
   [Getting started](https://rustispot.ssoggy.com/getting-started/#make-a-spotify-app)
   has the steps.
2. Paste the Client ID into RustiSpot and choose **Sign in with Spotify**.
   Approve access in your browser, then return to the app to see your library.
3. To listen on this computer, open the device menu in the bottom player bar
   and choose **Enable playback here**, also available in Settings.
4. Complete the separate playback approval in your browser. Your computer
   appears as a Spotify Connect device named **RustiSpot**.

Library access and local playback have separate approvals. RustiSpot remembers
both using your computer's protected storage. See
[Getting started](https://rustispot.ssoggy.com/getting-started/) for the full walkthrough
and [How it connects](https://rustispot.ssoggy.com/how-it-connects/) for the details.

## Lyrics

The **Now playing** panel shows the lyrics under the cover while you browse.
Press **L** for the larger Lyrics view or **F** for full screen. The gear on the
lyrics card opens their settings.

<p align="center">
  <img src="docs/assets/images/lyrics-view.png" alt="The Lyrics view with the Now playing panel, Spotify Canvas and Up next beside it" width="720">
</p>

The [lyrics guide](https://rustispot.ssoggy.com/using-rustispot/#lyrics) covers
every setting and source. [LYRICS.md](LYRICS.md) explains how the port handles
credits and storage.

## Help

The full guide is at [rustispot.ssoggy.com](https://rustispot.ssoggy.com/).

| You want to… | Read |
|---|---|
| Sign in, set up playback, or configure themes, fonts, and proxies | [Getting started](https://rustispot.ssoggy.com/getting-started/) |
| Learn shortcuts, command-line controls, and updates | [Everyday use](https://rustispot.ssoggy.com/using-rustispot/) |
| Follow lyrics, the Now Playing panel, and the Up next page | [Lyrics](https://rustispot.ssoggy.com/using-rustispot/#lyrics) |
| Set a sleep timer | [Sleep while playing](https://rustispot.ssoggy.com/using-rustispot/#sleep-while-playing) |
| Check storage sizes, clear cached audio and find stored files | [Settings and files](https://rustispot.ssoggy.com/settings-and-files/) |
| Understand scrolling performance and reduce loading delays | [Make it even faster](https://rustispot.ssoggy.com/make-it-even-faster/) |
| Fix "Spotify refused the audio key" or "Spotify is being slow" | [When something goes wrong](https://rustispot.ssoggy.com/troubleshooting/) |
| Understand what is stored and sent | [Privacy](https://rustispot.ssoggy.com/privacy/) · [How it connects](https://rustispot.ssoggy.com/how-it-connects/) |
| Check Spotify and librespot limitations | [What Spotify allows](https://rustispot.ssoggy.com/what-spotify-allows/) |
| Is it safe for my account? | [Account safety](https://rustispot.ssoggy.com/what-is-rustispot/#account-safety) |
| Report a bug or propose a feature | Read [Contributing](CONTRIBUTING.md), then use the [issue forms](https://github.com/SSoggyTacoMan/rustispot/issues/new/choose). |

## Contributing

Read [CONTRIBUTING.md](CONTRIBUTING.md) before opening an issue or pull
request. To look at the interface without a Spotify account, run:

```sh
cargo run --features demo -- --demo
```

Translations live in `assets/i18n/`; see
[Translating RustiSpot](docs/_reference/translating.md). Release packaging
is described in [PACKAGING.md](PACKAGING.md).

## Acknowledgements

**RustiSpot exists because of [Spotifast](https://spotifast.rocks)**, the native
Spotify client that [Carmine Paolino](https://paolino.me) and
[its contributors](https://github.com/crmne/spotifast/graphs/contributors) built.
The library, playback, Connect and equalizer are their work.
RustiSpot adds the Spicy Lyrics renderer, its own look and features such as the
macOS menu-bar player. It is a separate project: please report RustiSpot's bugs
[here](https://github.com/SSoggyTacoMan/rustispot/issues), not to upstream Spotifast.

RustiSpot also uses [librespot](https://github.com/librespot-org/librespot),
[egui](https://www.egui.rs), [fastframe](https://fastframe.dev), the [Inter](https://rsms.me/inter/)
and [Outfit](https://fonts.google.com/specimen/Outfit) typefaces (OFL), and
[Lucide](https://lucide.dev) icons (ISC).

RustiSpot is an independent project and is not affiliated with Spotify.
Spotify is a trademark of Spotify AB.

This unofficial fork integrates [Spicy Lyrics Mobile](https://github.com/spicylyrics/mobile)
and [Spicy Lyrics](https://github.com/Spikerko/spicy-lyrics) renderer behavior.
It is licensed as a combined work under [AGPL-3.0-only](LICENSE), with upstream
Spotifast's MIT notice retained. See [third-party notices](THIRD_PARTY_NOTICES.md)
for attribution, reference revisions and source-distribution requirements.
