<p align="center">
  <img src="docs/assets/images/logo.svg" alt="RustiSpot logo" width="88" height="88">
</p>

<h1 align="center">RustiSpot · Lyrics Edition</h1>

<p align="center">
  Made by <a href="https://github.com/SSoggyTacoMan">Maaren</a>, built on
  <a href="https://github.com/crmne/spotifast">Spotifast</a> by
  <a href="https://paolino.me">Carmine Paolino</a> and its contributors.<br>
  <a href="LYRICS.md"><strong>Explore the lyrics edition</strong></a> ·
  <a href="docs/assets/videos/lyrics.mp4">Watch the demo</a> ·
  <a href="LYRICS.md#who-made-the-sync">Contributor credits</a>
</p>

The lyrics renderer is an unofficial port. Spicy Lyrics community access is disabled.
This fork has no release yet: [build it from source](#install) to try it.

<p align="center"><strong>Spotify in Rust, with lyrics that move.</strong><br>A fast, native Spotify client for Linux, macOS, and Windows.</p>

<p align="center">
  <a href="#install"><strong>Install</strong></a> ·
  <a href="https://rustispot.ssoggy.com/getting-started/">Getting started</a> ·
  <a href="https://rustispot.ssoggy.com/using-rustispot/">User guide</a> ·
  <a href="CONTRIBUTING.md">Contribute</a>
</p>

<p align="center">
  <a href="Cargo.toml"><img src="https://img.shields.io/badge/Built_with-Rust-1ed760" alt="Built with Rust"></a>
  <a href="#install"><img src="https://img.shields.io/badge/Linux_%C2%B7_macOS_%C2%B7_Windows-24292f" alt="Linux, macOS, and Windows"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-AGPL--3.0-1ed760" alt="AGPL-3.0 license"></a>
</p>

RustiSpot is a Spotify client written in Rust with
[egui](https://www.egui.rs) and [fastframe](https://fastframe.dev), the
framework behind a family of native desktop apps. It plays music through
[Spotify Soloist](https://rustispot.ssoggy.com/soloist/) or the built-in
[librespot](https://github.com/librespot-org/librespot) player, and has no browser engine.

The interface includes complete
[translations for all supported languages](docs/_reference/translating.md#languages-and-coverage).

**Playback needs Spotify Premium.** Free accounts can browse and search, but
cannot play music through RustiSpot.

![RustiSpot Home with the Now Playing panel, Canvas and lyrics card open beside the playlist library and player](docs/screenshot.png)

<details>
<summary><strong>Watch RustiSpot in action</strong></summary>

https://github.com/user-attachments/assets/a5f669ce-b3b7-4f8e-9933-976a78876c7e

</details>

[Features](#your-music-on-your-desktop) · [Install](#install) · [First playback](#start-listening) · [Lyrics](#lyrics-in-motion) · [Mini player](#the-winamp-mini-player) · [MilkDrop](#music-in-motion) · [Help](#guides-and-help)

Since 0.15, setup leads with Spotify's
[Soloist player](https://rustispot.ssoggy.com/soloist/), with guided key setup,
one-time pairing and automatic renewal of expiring builds. New listeners and
people updating see this choice once after sign-in on supported platforms.
**Use the built-in player** keeps librespot, with RustiSpot's EQ, visualizers,
local files and full queue editing. The choice is remembered.
On Linux with PipeWire, Soloist also supports RustiSpot’s EQ and visualizers
through a private audio route. If your screen-sharing app lets you choose an
audio stream, select **RustiSpot** to share playback at the level set in the app.
[Native audio support](https://rustispot.ssoggy.com/soloist/#native-audio)
adds EQ and visualizers on macOS 14.2 or newer, and visualizers on Windows 11,
including MilkDrop. Windows Soloist playback does not support audible EQ.
The Mac route keeps Soloist at full volume after redirecting its output,
then applies RustiSpot’s volume after the visualizers, including mute. Phone
volume changes adjust that output level; Spotify’s indicator returns to 100%.
Windows visuals keep their level as Soloist’s volume falls and stop only when it is muted.
When enabled, Soloist appears as **This computer**; settings show the controls
that apply to it. Turning it off restores the built-in player's preferences.
While Soloist starts and its account is verified, the Spotify loading screen shows
**Verifying Soloist…** and waits to accept playback commands. Setup takes three
steps, and ends with choosing the named device in Spotify, with the built-in
player available as a quiet alternative below the card. If Soloist stops later,
a banner over the app says so while RustiSpot restarts it, and offers **Try
again** if that does not work. **Settings → Spotify Soloist → Spotify access**
connects the separate Spotify session for Made for you, listening activity and
Spotify lyrics without changing players.

## Your music, on your desktop

| Feature | What you can do |
|---|---|
| **Library and search** | Browse playlists, Liked Songs, albums, artists, and podcasts. Open your liked songs by an artist from their page. Drag a row of cards sideways or use its arrows to see more. Discover upcoming albums on artist pages and open their countdown to pre-save. Search the catalogue and edit playlists you own. Skip songs already in a playlist when adding a selection. New playlists pick up Spotify's generated cover on the page and in the Library while you listen. A song radio counts the starting song in the mix. Copy a song's link, title, or artists from its menu. |
| **Local files** | Play the local files your playlists list from a folder you choose in Settings, at any sample rate. Names show spaces and accents correctly, including in cached playlists. |
| **Lyrics** | Spotify lyrics when the playback session is signed in, with community timing from AMLL, Unison, lrc.red, Better Lyrics, NetEase and lrcmux, then LRCLIB, as fallbacks. A native port of Spicy Lyrics Mobile supplies Spring and Bloom motion, held letters, glow, distance blur, background vocals, duets and interlude dots. Spicy's Now Playing panel, lyrics card, fullscreen arrangement with its Up next page, Spotify Canvas and Kawarp backgrounds work without a browser engine. A lyrics settings window covers the look, motion, background, content and timing. Temporary LRCLIB overloads retry and try search; older cached lyrics remain available during outages. |
| **Smart Shuffle and DJ** | With playback on this computer set up, a third step on the shuffle button mixes in a suggestion from Spotify's radio after every second song. Where your account has Spotify's DJ, this computer plays it, with its voice and its changes of set. |
| **Spotify Connect** | Play on this computer or control playback on your other devices, including Google Cast speakers and groups. Cast devices appear as they are discovered; frequently and recently chosen outputs rise to the top. Remote volume keeps your chosen level while Spotify updates. On Sonos, you can hear the volume change as you drag the slider, and the song you select stays highlighted while the speaker catches up. When playback moves from the selected device to another one, the controls follow it. If the selected device has left Spotify, Play can continue on this computer. The progress bar starts moving when the other device accepts a song. |
| **Queue** | Add songs to the queue, or choose **Play next** to put a song or selection first when playing on this computer. Previous highlights the song you are going back to as soon as you press it when the built-in player knows the history. |
| **Sleep timer** | Pause after 5, 10, 15, 30, 45 or 60 minutes, at the end of this song, or after three more songs, from the Now Playing panel's **More** menu. |
| **Themes** | Choose light, dark, system appearance, or custom colours, with one theme for light mode and one for dark mode that switch with the system. On Omarchy, follow your desktop theme, in the panel, selection and muted shades each theme defines ([details](https://rustispot.ssoggy.com/settings-and-files/#follow-an-omarchy-theme)). |
| **Desktop controls** | Use keyboard shortcuts and media keys. In the built-in player, **Previous** restarts the first song when there is no earlier song. Keep music playing from the tray when supported by your desktop and settings. On macOS, click the menu-bar icon to seek, save, shuffle, repeat or open lyrics and the queue. Right-click it for the full menu. Start RustiSpot with your computer, with its window or in the tray. **Lift what you right-click**, an experimental setting under **Settings > Appearance** that is off by default, lifts a song or cover over a blurred page with its menu beside it. |
| **Winamp mini player** | Use classic skins with an equalizer, playlist, and animated sound displays. |
| **MilkDrop** | Watch music-reactive visuals in a separate window or full screen. See platform availability below. |

## Install

This fork has no release yet, so build it with Rust 1.98 or newer:

```sh
cargo install --git https://github.com/SSoggyTacoMan/rustispot --locked
```

[Build from source](https://rustispot.ssoggy.com/getting-started/#build-from-source)
lists the tools this needs, and how to leave MilkDrop out.

Upstream Spotifast has ready-made builds for Linux, macOS, and Windows on
[its own download page](https://spotifast.rocks/download/). They do not have
this fork's lyrics, Smart Shuffle or DJ. They keep separate settings and
sign-ins, so both can be installed.

On macOS, one Keychain item protects your saved credentials. When upgrading
from an older build, macOS may ask once for each old item as RustiSpot
[migrates your sign-in](docs/_reference/settings-and-files.md#macos-keychain).

## Start listening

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
   and choose **Set up playback here**, also available in Settings.
4. Complete the separate playback approval in your browser. Your computer
   appears as a Spotify Connect device named **RustiSpot**.

Library access and local playback have separate approvals. RustiSpot remembers
both using your computer's protected storage. See
[Getting started](https://rustispot.ssoggy.com/getting-started/) for the full walkthrough
and [How it connects](https://rustispot.ssoggy.com/how-it-connects/) for the details.

In **Your Library**, right-click a playlist and choose **Pin to top**. Drag
pins to arrange them. Pins stay on this computer and are independent of
Spotify's pins. Scroll the filter row or use its arrows to see more filters.

## Lyrics, in motion

The **Now playing** panel opens beside the page at launch. The player bar's
cover shows or hides it: the playing context, the cover, the song, the plus
that saves it, and Spicy Lyrics' frosted lyrics card over Kawarp, with the line being
sung about a quarter of the way down. **Next up** and **About the artist**
follow underneath, and **More** holds the song menu and the sleep timer. The
microphone button, or **L**, opens the Lyrics view, the words over Kawarp
beside the sidebar and the panel. **F**, or the expand button, goes full screen:
the cover and player dock on one side, the words or Up next on the other, with
compact mode, the NowBar, swapped sides and the system's own full screen in the
pill above them. Queued copies of the playing song stay in Next up and count
toward the time left. Repeat One hides the timed Up next card over the lyrics;
the queue remains available.

<p align="center">
  <img src="docs/assets/images/lyrics-view.png" alt="The Lyrics view with the Now playing panel, Spotify Canvas and Up next beside it" width="720">
</p>

This fork ports the Spicy Lyrics renderer. Live Spicy Lyrics syncs are
unavailable pending an approved native integration. The
[client SDK](https://developers.spicylyrics.org/docs/moving-to-the-sdk)
requires a browser page. No personal Spicy Lyrics key is needed.

Beyond Spotify's own lyrics and LRCLIB, RustiSpot asks AMLL, Unison, lrc.red, Better Lyrics, NetEase and lrcmux for community timing, and draws
word-synced words with Spicy's Spring and Bloom motion, held letters, glow,
distance blur, background vocals, duets and interlude dots. The gear opens the
lyrics settings window: Spring or Bloom, size, spacing, motion, whether lines move
on as they start (Spicy) or in the pause before (Handover), translations,
credits, timing, the background (Kawarp, the artist's image, the cover, the
cover's colours or none), Spotify Canvas, Cover ambience and a low performance
mode. Canvas fills the top of the Now Playing panel and the song's half of full
screen. Temporary LRCLIB overloads retry and try search; older cached lyrics
remain available during outages.

[Read the lyrics guide](https://rustispot.ssoggy.com/using-rustispot/#lyrics)

## The Winamp mini player

A classic look for your music, with Winamp 2 `.wsz` and Windows Media Player `.wmz` skins, an equalizer,
a playlist, and animated sound displays. Switch with **Ctrl+M**
(**Cmd+Shift+M** on macOS), the shrink button, or Settings.
The spectrum analyser and oscilloscope also work in the collapsed title bar.

<p align="center">
  <img src="docs/assets/images/winamp.png" alt="RustiSpot's Winamp mini player with the built-in skin, equalizer, and playlist" width="320">
</p>

[Explore the mini player](https://rustispot.ssoggy.com/winamp/), including skins,
window sizes, controls, and the return to the main player.

## Music in motion

MilkDrop reacts to music playing on this computer, with more than 10,000
presets downloaded on first use. Open it from the top bar's visualiser button,
Settings, or the mini player's **V** menu.

![MilkDrop visualiser displaying coloured concentric patterns in RustiSpot](docs/assets/images/milkdrop-poster.jpg)

Included on **Linux**, **macOS**, and **Windows Intel/AMD** builds.
It is not included in the Windows on ARM download.
[Read the MilkDrop guide](https://rustispot.ssoggy.com/milkdrop/) for presets,
controls, and fullscreen mode.

## Guides and help

The complete guide lives at **[rustispot.ssoggy.com](https://rustispot.ssoggy.com/)**.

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

## More native apps

**Want WhatsApp just as fast and native?** [ZapFast](https://zapfast.rocks)
is Spotifast's sibling. Both are built on
[fastframe](https://fastframe.dev).

## Spotify Connect updates

With local playback enabled, Spotify pushes changes from other devices over
RustiSpot's existing Connect session. Playback changes trigger a refresh.
Volume-only changes appear directly for the active playback device without
an extra request; an unconfirmed volume change made in RustiSpot takes
precedence. Push-triggered refreshes are at least a second apart and wait for
a pending playback read to finish. Changes received during that read are
folded into one follow-up.
Connect pushes are ignored when this computer is the active device both
before and after. A seek on another device triggers a refresh; the position
updates Spotify sends as a song plays on cause no requests. Regular polling
remains the fallback.

## Sonos playback

Sonos speakers use the Spotify Connect session for playback control. Enable
local playback first, then select the speaker in the device picker.

## Acknowledgements

**RustiSpot exists because of [Spotifast](https://spotifast.rocks)**, the native
Spotify client that [Carmine Paolino](https://paolino.me) and
[its contributors](https://github.com/crmne/spotifast/graphs/contributors) built.
The library, playback, Connect, equalizer, Winamp and MilkDrop work is theirs.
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

## Upstream star history

<a href="https://www.star-history.com/?repos=crmne%2Fspotifast&amp;type=date">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/chart?repos=crmne/spotifast&amp;type=date&amp;theme=dark">
    <img alt="Upstream Spotifast GitHub stars over time" src="https://api.star-history.com/chart?repos=crmne/spotifast&amp;type=date">
  </picture>
</a>
