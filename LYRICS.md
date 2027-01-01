# RustiSpot · Lyrics Edition

**A native desktop player for following a performance, one voice at a time.**

This is [Maaren’s independent fork](https://github.com/SSoggyTacoMan/rustispot)
of [Spotifast](https://github.com/crmne/spotifast) by Carmine Paolino. It runs on Linux, macOS
and Windows. The project is in development and has no active users yet.

[Watch the desktop demo](docs/assets/images/verse-tour.mp4) · [Try it without signing in](#try-it-without-signing-in) · [How credits work](#who-made-the-sync)

![The desktop lyrics view with library navigation, lyrics and Now Playing](docs/assets/images/lyrics-view.png)

The silent tour combines earlier demo screenshots and an excerpt of the project’s MilkDrop recording with the new credits view captured on Linux. It illustrates the different views, not playback performance.

## Follow a verse

Click the player cover to keep lyrics beside the library while you browse.
Press **L** to give the words more space. Press **F** to put the cover and
lyrics side by side in full screen. **Esc** returns to the previous view.

| While listening | In Lyrics or full screen |
| --- | --- |
| Hear a line again | Press **[** to seek back to the last lead entrance. |
| Skip to the next vocal | Press **]**. A backing part or instrumental break won't count as a new lead. |
| See who timed the song | Hold **C**. Playback continues. Release to resume the previous view, including manual scrolling. |

If a backing voice comes in halfway through a sustained word, each voice can
light up on its own timing. The keyboard follows the lead. Line navigation
uses the same track offset and fade compensation as clicking a line.

## Who made the sync?

![Synthetic community credits with a songwriter and separate maker and uploader](docs/assets/images/verse-credits.png)

The demo uses invented words and credits. The two handles are fictional
and deliberately have no live links. Live Spicy Lyrics access is disabled.

The footer starts with the writers when known. A community sync names
Spicy Lyrics, then shows **Made by** and **Uploaded by** in the order
used by the [desktop extension](https://github.com/Spikerko/spicy-lyrics/blob/main/src/utils/Lyrics/Applyer/Credits/ApplyIsByCommunity.tsx).
A sole uploader gets **Made by**. Role and handle share one profile button.
The initial is drawn locally, so opening the credits makes no avatar request.
Turning off optional credits leaves required attribution in the lyrics scroll.

## What stays on the device

The fork adapts [Spicy Lyrics Mobile](https://github.com/spicylyrics/mobile)
and the [desktop extension](https://github.com/Spikerko/spicy-lyrics).
It is unofficial and has no endorsement or approval from either project.
The renderer works with local files, Spotify and other [documented sources](docs/_reference/privacy.md).
Seeing word timing does not imply a Spicy Lyrics request.

| Protection | Implementation |
| --- | --- |
| No shared credentials | No personal key prompt, embedded server secret or developer API calls. The browser SDK cannot run in this native client. |
| Required credits | The [payload decoder](src/lyrics/spicy.rs) rejects a community sync if its uploader or a supplied maker lacks a valid name and profile. It accepts only the documented HTTPS profile path with a numeric ID, and checks a supplied ID against the link. |
| No disk fallback for SDK data | The [lyrics cache](src/lyrics.rs) rejects SDK results on write, read and outage recovery. Startup cleanup attempts to remove legacy Spicy JSON files regardless of age. Other catalogues keep their own cache rules. |
| Display only | No sync download, copy-as-file, export, relay or public lyrics endpoint. The in-app demo uses synthetic data. |

These safeguards address [attribution](https://developers.spicylyrics.org/docs/attribution)
and [storage and redistribution](https://developers.spicylyrics.org/terms).
They cannot prevent screenshots or changes to a locally built client.

### Native integration proposal

I’d like to help the Spicy Lyrics team test an official Rust SDK, including
cross-platform builds, contributor-link validation and synthetic regression
fixtures. The current [SDK migration](https://developers.spicylyrics.org/docs/moving-to-the-sdk)
requires a browser verification frame. Live access will stay disabled until
the team approves this fork and provides a supported native path.

## Try it without signing in

With the [build prerequisites](https://spotifast.rocks/getting-started/#build-from-source)
installed, run either command from this fork. The second opens the end
of the sample song with optional credits disabled.

```sh
cargo run --locked --no-default-features --features demo -- --demo --demo-show lyrics-now-playing-open
cargo run --locked --no-default-features --features demo -- --demo --demo-show lyrics-credits
```

The sample player uses no Spotify account. Demo artwork can load from
a public placeholder service. Demo mode never writes your settings.
