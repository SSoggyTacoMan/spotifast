---
redirect_from:
  - /using-rustispot/
  - /using-fastpotify/
title: Everyday Use
description: Play music, arrange playlists, find lyrics, and make RustiSpot your own.
nav_order: 3
---

## Middle-click autoscroll

On Windows, since 0.8.0, and on Linux once turned on, middle-click anywhere
in a scrolling list, then move the pointer away from the starting point. That
list follows the pointer, faster as the distance grows, and the pointer shows
the direction it is scrolling. Speed and dead zone match Chromium's
autoscroll. Moving across another pane keeps the original list in control.
A small dead zone prevents an ordinary middle-click from moving the view.
You can also hold the middle button while moving and release it to stop.
Otherwise click again, press Esc, turn the wheel, or switch to another window
to stop.
Text fields keep middle-click paste, and sliders and scroll bars keep their
own dragging.

This works automatically on Windows, with no setting to enable. On Linux, turn
on **Middle-click autoscroll** under **Settings > Appearance**. It is off by
default, because Linux desktops usually paste the primary selection on middle
click. macOS retains its existing middle-click behavior.

## Scrolling shelves

The tiles at the top of Home show what you played most recently, as
Spotify's Home does: the playlists, albums, artists and podcasts you played
from, Liked Songs, and songs you played on their own, newest first. A tile
opens its page, and its play button starts it again; a song's tile plays the
song and opens its album. Until Spotify's play history arrives, or when it
holds fewer than eight, Liked Songs and the first playlists in your Library
fill the rest.

**Made for you** shows the personalized playlist cards Spotify returns for
your account, in Spotify's order, when local playback and a current Web API
Home grant for that playback account are available. If local playback is
unavailable, the session read fails, or the grant check fails, the same shelf
shows approximate matches found through a Web API playlist search, which can
be rate-limited. If a refresh fails, cards already on screen remain available;
**Retry** is shown when the first load fails. Spotify DJ's card shows when
this computer plays the music; it starts the DJ with a fresh set, and the
**DJ** button in the player bar changes to its next set. While the DJ talks the
song's clock waits and the lyrics say so. **Save as a playlist** in the queue saves the
song playing and those still queued, named after the DJ and the day; songs that
have already played are not included. A link to the DJ opens
a page that starts it, or lets you choose this computer first when another
device is chosen. A DJ playing on another
device shows here too, but changes its sets only in Spotify. Soloist cannot play
the DJ, so its card is hidden while Soloist is chosen.

**Your top mixes** follows Made for you with the artist, genre and decade
mixes Spotify builds from your listening, in Spotify's order. It comes from
the same personalized read and has no fallback: the shelf appears once
local playback has read it, and stays hidden for accounts Spotify gives no
top mixes. If a refresh fails, the mixes already on screen remain.

**New releases** shows the latest albums, EPs and singles from the artists
you follow, newest first. A card opens its release. The shelf's title opens
the **New releases** page, which lists every song of those releases, newest
release first, with Play and Shuffle as on a playlist. The releases come
from the feed behind the bell in Spotify's own apps when local playback is
set up; reading it there does not mark anything as seen in Spotify. Without
local playback, or when that feed cannot be read, the shelf asks the Web API
for the newest albums and singles of up to 50 of the artists you follow
instead. The shelf stays hidden when there are no releases.

In Discover Weekly and Spotify's other playlists, a song's menu offers
**Hide in this playlist**, as Spotify's apps do. A hidden song stays in the
list, greyed out, and is skipped when the playlist plays; **Show in this
playlist** brings it back. Spotify keeps the choice, so it carries over to
its other apps. This needs local playback.

On Home, in Search and on artist pages, point at a row of cards, or move into
it with `Tab`, to see a round arrow at each edge with more cards beyond it.
Click an arrow to move one page. You can also drag the cards sideways, swipe
on a trackpad, or hold `Shift` while turning the mouse wheel. Release `Shift`
to scroll the page normally.

## Podcasts on Home

Since 0.10.0, Home has a **Your podcasts** shelf below Recently
played. It lists episodes you have started and not finished, with the time
left, followed by each podcast's newest episode if it came out in the last 30
days and you have not started it, marked **New**. It covers the eight podcasts
you saved most recently and the five newest episodes of each. Audiobooks are
left out. The shelf is hidden when there is nothing to show. Click a card to
open the podcast, or use its play button to play the episode. An episode you
have started continues from where you left it. The same is true of Play on a
podcast page, a saved episode, or a search result.

## Dragging beyond the visible list

Since 0.8.0, hold a dragged song near the top or
bottom of an editable playlist's visible area to scroll. Scrolling gets faster
closer to the edge and stops when you move away or release the mouse. This
lets you move a song from the end to the beginning without dropping it along
the way. Clear filters and sorting before reordering playlist songs.

Since 0.8.0, drag a song from the player bar, the queue, or another
list into an open editable playlist. The line between rows marks its insertion
position. Dropping below the last row appends; the blank area of an empty
playlist accepts its first song. The source song stays in its list or queue,
and playback continues unchanged. Dragging a row within the same playlist
still moves that row.

Since 0.8.0, select several songs with `Ctrl`-click (`Cmd`-click
on macOS) or `Shift`-click, then drag any selected row. The whole selection
travels together in its displayed order, even if you selected the rows in
a different order. The preview names the first song and counts the rest.
Drop it on a sidebar playlist to append, between rows of another editable
playlist to insert, or on Liked Songs to save every selected song.
Selected rows have a translucent neutral highlight. Keyboard focus uses
the row highlight without an extra outline.

Dragging an unselected row copies just that song. Several selected songs
dropped between the rows of their own open playlist move there together, in
the playlist's order, and the selection clears. Dropped on that playlist in
the sidebar, they ask before being added again.

Drag an album cover from Home, Search, an artist's discography or upcoming
release card, or Your Library. On an album page, drag its cover or title. Drag
an album name from a song row to do the same. Drop it on a sidebar playlist to
append, or on Liked Songs to save every song. Songs are added in album order,
so in Liked Songs the album's last song ends up on top, as when you save several
selected songs. Unavailable tracks are included.

## Copying and pasting songs

Since 0.10.0, press `Ctrl+A` (`Cmd+A` on macOS) in a playlist,
album or Liked Songs to select every song the list shows. A
filter narrows the selection to the matching songs. In a long playlist that
is still loading, it selects the songs loaded so far.

`Ctrl+C` (`Cmd+C`) copies the selected songs' `open.spotify.com` links, one
per line, ready to paste into another playlist, a message, or Spotify's own
apps. `Ctrl+V` (`Cmd+V`) in a playlist you can edit adds every song link on
the clipboard to its end. Links copied from RustiSpot add their rows at
once; links from elsewhere appear as soon as Spotify names the songs. Songs
already in the playlist ask before being added twice, and links that are
not songs, such as albums, are skipped.

`Ctrl+X` (`Cmd+X`) in a playlist you can edit copies the selected songs'
links the same way and removes the songs from the playlist, so `Ctrl+V` in
another playlist moves them there.

These keys edit the text instead while a search, filter or other text field
has focus.

On macOS, **Share…** under **Copy link** in the right-click menu opens the
system's share sheet with the link, for AirDrop, Messages, Mail and the other
places your Mac can share to. Nothing is sent until you pick one.

On macOS, the right-click menus and the **More** menus (the three dots) of
songs, albums, artists, playlists, shows and queue rows are the system's own.
VoiceOver reads them, the arrow keys and Enter work in them, and typing the
start of a name jumps to it, which is the quick way to a playlist in
**Add to playlist**. Playback and lyrics go on while one is open.

To copy a song's title or artists instead of its link, right-click it and open
**Copy details**. It offers the song title, the artists, or both as
"Artist - Title".

Clear any playlist filter or sort before placing songs between rows, so the
visible positions match Spotify's order. A duplicate confirmation keeps the
chosen position when you select **Add anyway**. Dragging near the top or bottom
of the playlist scrolls to positions beyond the visible rows.

The Library sidebar also scrolls near its edges when you drag a song toward a
playlist or reorder its entries. Only the list under the pointer scrolls.

## Starting a playlist and resuming

Since 0.8.0, with Shuffle off and the playlist in its original
order, its **Play** button explicitly starts at the first available song.
The selected song appears in the player immediately, including while local
playback reconnects. The full playlist remains the playback source, even
when only its first page is loaded.

Click a column heading to sort by it, again to reverse it, and once more to
return to the list's own order. **Title** goes on to sort by artist (the
heading reads **Artist**) before returning: artist A–Z, then Z–A, with each
artist's songs grouped by album and then title.

Double-click a song to start at that row. Sorting the table plays its chosen
order when Shuffle is off. Shuffle chooses a random starting song unless you
choose a specific row. To resume the current song at its paused position,
use **Play** in the bottom player bar or press `Space`.

To hear a song immediately after the current one, right-click it and choose
**Play next**. A selection of songs is inserted in displayed order, ahead of
the songs already queued. This works while playing or paused on this computer;
the option is disabled when controlling another device. **Add to queue** puts
songs after those already queued. See [The Queue's Rules](/queue/).

The **Shuffle** button beside **Play** selects the playback order without
starting the playlist. Select Shuffle first, then press **Play**.

### Smart Shuffle {#smart-shuffle}

The Shuffle button in the player bar and in the lyrics views has a third
step: off, Shuffle, **Smart Shuffle**. Smart Shuffle keeps shuffling the
playlist, album, artist or Liked Songs you are playing, and adds one suggestion
after every second song. The button's arrows gain a star while it is on.

A green badge before the artist marks a suggestion, in the queue and while it
plays. Beside it, **X** removes the suggestion, skipping it if it is playing,
and it is not suggested again until you restart RustiSpot. **+** adds it to the
playlist you are playing, or to Liked Songs when that playlist is not yours to
change.

This is RustiSpot's own version. Spotify's Smart Shuffle is made for Spotify's
own apps and is not available to others, so the picks here are different ones.
They come from the radio Spotify offers for the playlist, or for the playing
song in Liked Songs. RustiSpot leaves out songs you liked, hid or played
lately, and songs in the part of the playlist it has loaded. Your saved
playlist changes only when you add a suggestion with **+**.

- Songs you queue yourself play first. No suggestion is added until they have.
- On this computer you can remove a suggestion from the queue, and turning
  Smart Shuffle off takes a waiting one back. Another device, Soloist included,
  keeps the one already in its queue.
- Suggestions need RustiSpot's playback connection to Spotify. Without it the
  button only turns Shuffle on and off. With Soloist, that is
  **Settings → Spotify Soloist → Spotify access**.
- `S`, the menus and media keys still turn Shuffle simply on or off.

When you start a song from a sorted playlist or Liked Songs, it appears in
the player bar straight away while playback connects. Sorting changes the
order you hear without rearranging the playlist saved on Spotify.

Local songs show readable titles, artists, and albums, including spaces and
accented characters. Names saved in older playlist caches are corrected
automatically when the cache is read.

A song that is no longer available, or not available in your country, stays
in its playlist with its whole row greyed out and does not play. A removed
song often keeps only its cover and album, without a title or length. On an
album page such a song is greyed out the same way, from the answer that brings
the [play counts](#play-counts), so it needs playback on this computer.
When Spotify leaves playability unknown, a song in an owned or followed
playlist is also dimmed if its title, artist credit or positive duration is
missing. You can still try to play it.

Sorted and filtered views omit unavailable songs and local files from playback.
The rows stay visible, and selecting a repeated song starts that occurrence. Filtering a playlist or Liked Songs plays only the matching songs,
including repeated entries. Play is disabled when the view has no playable
songs; it never falls back to the unfiltered playlist in that case. Clearing
the filter restores the original view. Existing Shuffle behavior is unchanged.

Right-clicking a song in an editable playlist offers **Remove from this
playlist** even when the list is sorted or filtered, since removal does not
depend on position. **Move up**, **Move down**, and drag-reorder stay on the
default order, where the rows on screen match the order saved on Spotify.
Right-clicking the playing song in the player bar offers the same removal
while it plays from a playlist you can edit.

## Undoing a removal

When you remove something, the message in the corner offers **Undo** for
about eight seconds, and stays while the pointer is on it. It works for songs
removed from a playlist, from the queue or from Liked Songs, for a cleared
queue, and for an album, artist, podcast or playlist taken out of Your
Library, including a playlist you deleted.

Songs return to the same place in the playlist, with today as the date they
were added. A playlist returns to the top of Your Library, outside any folder
it was in. There is no Undo for local files removed from a playlist, since
Spotify does not let other apps add them, or for a queue that has moved to
another device.

## When something fails

The message in the corner says what failed and why. Where there is a way past
it, the message has a button for it:

- **Try again** repeats what you asked for, such as the songs the queue
  refused or the playlist details you typed.
- **Choose a device** opens the device menu when the one you were using is
  gone.
- **Sign in** starts a new Spotify sign-in when the old one expired.
- **Open Settings** leads to the connection settings when a proxy does not
  work.

There is no button when trying again would only fail again, for example when
Spotify does not allow something for your account.

## Viewing cover artwork

Click the cover at the top of a playlist, album, artist, or podcast page to
see it enlarged, at the largest size Spotify has. Click anywhere or press
`Esc` to return to the page.

## Links in playlist descriptions

Links in a playlist's description stand out from the rest of it and can be
clicked: a link to a Spotify playlist, artist or other page opens it here, and
a web link opens in your browser.

## Release dates

Hover over the year at the top of an album, single or EP page to see its full release
date, like "Oct 5, 2026". Spotify knows some releases only to the year, for 
those, hovering will just show the year.

## Refreshing a playlist

Since 0.8.0, choose **Refresh** in a playlist's **…** menu to reload
its details and songs, including changes made in another Spotify client. The
menu item reads **Refreshing…** and is disabled while loading. Current songs,
filtering and sorting stay visible. RustiSpot finishes saving your edits before
loading changes from Spotify. If loading fails, your songs stay visible and
you can choose **Retry**.

An open playlist also picks up changes by itself after a few
minutes, such as Release Radar's new songs.

A podcast's **…** menu has the same **Refresh**. It asks Spotify for the
podcast again instead of reusing the episodes loaded earlier, so new
episodes appear without restarting RustiSpot. The episodes already shown
stay until the new list arrives.

## Playing from the sidebar

Double-click a playlist, Liked Songs, album, artist, or podcast row in the
Library sidebar to start playing it. A single click still opens the row's page.
Pointing at a row's cover art also shows a play button, but only when the
sidebar is not in compact mode.

## Playing a song from search

Click Play on a suggestion’s cover to start the song and keep the list open.
You can keep typing in the search box. Double-clicking a song suggestion
plays it once, even when a playlist sits behind the list.

A song picked from the search results plays on its own, and, with Autoplay on,
Spotify continues with songs it suggests after it, as in the Spotify apps. The other results are
not queued after it.

## Opening a Spotify link

Paste a link to a song, album, artist, playlist or podcast into the search box
and press `Enter` to open it. A link to a song opens its album with the song
selected and in view. RustiSpot does not start playing it.

## Search from a launcher

**In development, not included in 0.8.0:** a Spotify search link opens Search
and fills the box without starting playback. To try it in a development build,
set a launcher or keyboard shortcut to run:

```sh
rustispot 'https://open.spotify.com/search/here%20comes%20the%20sun'
```

This starts the app if needed or opens its existing window. When signed out,
the latest search link waits for sign-in. Use `https://open.spotify.com/search`
without a query to open an empty, focused search box.

On Linux, `playerctl --player=rustispot open` accepts the same search link
when the app is running. Links to songs, albums, and playlists still start
playback as before.

## Finding a setting

The Settings page has its own search field under the title. Type to narrow
the page to matching rows; sections without matches disappear. Clear the
field to see everything again.

## Keyboard and screen readers

Right-click a search, filter, settings or playlist-editing text field for
**Cut**, **Copy**, **Paste** and **Select all**. Cut and Copy require a text
selection. The usual keyboard shortcuts, including Undo, still work.
Since 0.8.0, Ctrl, Cmd and Alt arrow keys move the caret while
a text field has focus. Playback and navigation shortcuts on those keys
remain available from song rows and other controls.

The main window provides screen-reader names for playback controls, library
and song rows, menus, sliders, and settings switches. `Tab` and `Shift+Tab`
move keyboard focus, shown by an outline. `Enter` activates the
focused control; on a song row, it plays that song. The row's **More** button
opens its menu from the keyboard too.

In a playlist, album or Liked Songs, focus a song row and use the up and down
arrows to move between whole rows in the displayed order. Rows scroll into
view as you move; Enter plays the focused song. Tab still reaches artist
links and each row's Like and More controls.
Arrow navigation selects only the destination song. Hold `Shift` with up or
down to extend or shrink the selection from its anchor. Press `Delete` to
remove selected songs from a playlist you can edit, just like **Remove from
this playlist**. On macOS, both `Delete` and `Fn+Delete` work. Text fields,
dialogs and open menus keep Delete from acting on the list.

Press and hold the player bar's volume slider to update local volume without
moving the pointer. RustiSpot's own Soloist and a Sonos follow a drag as you
go. A long drag on a Sonos pauses live updates to stay within Spotify's
limits. Releasing the slider sends the final level. Other remote devices
receive the volume on release. RustiSpot keeps your chosen
level while Spotify updates, including during rate limits. Fresh updates
can confirm the level or show a change made on another device. Some speakers,
Sonos among them, report the old level for a few seconds after a change, so
for six seconds the slider keeps your level over such a report. If the volume
request fails, an error appears and the slider returns to the reported level.
The seek slider previews on press and seeks on release.

The default local output smooths volume and mute changes over 30 ms. Explicit
track changes and play/pause/stop use nominal 50 ms fades. Stopping can shorten
the fade to the queued audio. Natural track transitions remain gapless.

Left and right arrows adjust a focused volume slider by five percentage
points, or the seek slider by one percent of the song. Screen readers can
also read and set these sliders' values. `Ctrl+F` (`Cmd+F` on macOS) focuses
search and selects the current query, so typing replaces it. Since 0.9.0,
`Space` plays or pauses the current song even when a song row or control has
focus. Text fields keep Space for typing. Unmodified letter shortcuts still
yield to the focused control.

This is the first part of screen-reader support. Windows testing with NVDA
remains tracked in [#262](https://github.com/crmne/spotifast/issues/262).
Winamp skins do not yet have equivalent accessibility coverage.

## Keyboard shortcuts

| Shortcut | What it does |
| --- | --- |
| `Space` | Play or pause |
| `Ctrl+←` / `Ctrl+→` | Previous or next |
| `Shift+←` / `Shift+→` | Seek 10 seconds |
| `Ctrl+↑` / `Ctrl+↓` | Volume |
| `M` | Mute |
| `B` | Like or unlike the playing song |
| `S` / `R` | Shuffle / cycle repeat |
| `Q` | Queue panel, or the Up next page in full screen |
| `L` | Lyrics view |
| `Shift+[` / `Shift+]` | Show the playing song's words later or earlier, while lyrics are on screen |
| `F` | Enter or leave full screen lyrics |
| `N` / `P` | Full screen lyrics with the MilkDrop backdrop: next or previous preset |
| `Ctrl+F` or `/` | Search |
| `Ctrl+B` | Show or hide the sidebar |
| `Ctrl+K` | Go to a page, one of your playlists, or a recent search |
| `Alt+←` / `Alt+→` | Back or forward |
| `Page Up` / `Page Down` | Scroll the main page one page |
| `Home` / `End` | Top or bottom of the main page |
| `Ctrl+H` / `Ctrl+L` | Home / Liked Songs |
| `Ctrl+Shift+A` / `Ctrl+Shift+B` | Playing artist / album |
| `Ctrl+A` | Select every song in a playlist, album or Liked Songs |
| `Ctrl+C` / `Ctrl+V` | Copy the selected songs' links / add copied song links to your playlist |
| `Ctrl+X` | Copy the selected songs' links and remove the songs from your playlist |
| `Shift+Q` | Add the selected songs to the queue, or show the queue if none are selected |
| `Shift+N` | Play the selected songs next, on this computer |
| `Ctrl+M` | Mini player |
| `Ctrl+Shift+K` | MilkDrop |
| `Ctrl+,` | Settings |
| `Ctrl+/` or `?` | All shortcuts |
| `Ctrl+Q` | Quit |

On macOS, `Cmd` replaces `Ctrl`. A focused text field keeps its usual keys
for its own text.

In the built-in player, **Previous** restarts the current song when there
is no earlier song in the play order. This works with Shuffle on too. On
a restored, paused playlist, **Previous** at the first song returns it to
0:00 and leaves it paused.

Repeat cycles through off, the whole list, and one song. As in Spotify's own
apps, choosing another song while one song repeats (Next, Previous, or playing
a song) turns Repeat One back into repeating the whole list. Previous that
restarts the song keeps it repeating.

## Controlling it from the command line

The `rustispot` command controls the copy already running, on every
platform. Each verb prints nothing on success:

```
rustispot play-pause          rustispot volume 40
rustispot play                rustispot volume-up [percent]
rustispot pause               rustispot volume-down [percent]
rustispot next                rustispot mute
rustispot previous            rustispot shuffle [on|off]
rustispot seek 15             rustispot repeat [off|context|track]
rustispot seek -- -15         rustispot like
rustispot seek-to 90          rustispot play-uri spotify:playlist:37i9…
rustispot show                rustispot transfer <device-id>
rustispot now-playing [--raw] rustispot devices [--raw]
rustispot play-search <words> rustispot play-search --kind artist <name>
```

`shuffle` and `repeat` toggle when used without an argument. Pass a state to
set it directly. `like` adds or removes the playing track from your library.

`play-search` searches Spotify and plays the best match: a song, or with
`--kind album`, `artist`, or `playlist`, one of those from the start. It shows
a message instead when nothing matches.

`now-playing` prints one readable line. `--raw` prints tab-separated fields:
state, title, artists, album, position_ms, duration_ms, volume, shuffle,
repeat, art_url, saved, and device. `saved` is `yes`, `no`, or `unknown` while
loading. New fields are appended to keep older scripts working.

`devices` lists Spotify Connect devices with the ID first and the active one
marked with `*`. `--raw` prints JSON. The command refreshes the device list,
so the first call after startup may be empty. Run it again if needed.

A verb exits non-zero when RustiSpot is not running.

`rustispot <link>` opens a Spotify link, a `spotify:` URI or an
`open.spotify.com` address, in the running app, or starts the app on it.
This is what the desktop runs when a link is clicked. On Linux, RustiSpot is
also an MPRIS player, so `playerctl --player=rustispot play-pause` and media
keys work too.

Launchers such as Raycast or Alfred, and the Stream Deck plugin, can use
these commands. They reach RustiSpot through a private channel only your user
can open (on Windows, a loopback port that answers only requests carrying a
random token). Use the command rather than the channel itself.

## Updates

The Windows installer, Mac app, AppImage, and portable Windows and Linux
downloads update themselves. When RustiSpot finds a new release, it
downloads it in the background (not on a metered connection or without
internet) and the green button at the top reads **Update ready**. Click it
and choose **Restart to update** to install it now; otherwise it installs
the next time RustiSpot starts, before its window opens, and the new
version opens in its place. Nothing restarts while you listen.

Turn **Update automatically** off under **Settings > Updates** to decide each time: the green
update button then downloads a release when you click it. A new major
version always asks first. So does going back: if you install an older
version than one you ran before, RustiSpot still shows the newer releases
but installs none of them on its own until one newer than the version you
left comes out. Closing the update window keeps a download running. You can
also check for a new release from Settings, or on macOS from the
application menu.
**Release notes** in **Settings > About** opens the GitHub release page of
the version you are running, to read what changed.

RustiSpot checks each download before installing it. An interrupted or damaged
download leaves the running app alone, and a failed startup restores the
previous installation. Updates keep your settings and sign-ins. On macOS,
move RustiSpot to Applications before updating it.

Other installations, including Homebrew, Flatpak, DEB, RPM, Arch, Nix and
Cargo, do not replace themselves. They still show the green update button when
a new release is out, once RustiSpot has checked the release's signature. Its
window links to this fork's release on GitHub. For the Flatpak it also shows
the `flatpak install --user` command for the downloaded bundle, with a
**Copy** button; RustiSpot never runs it for you. The fork has no package
repository, Homebrew tap or AUR package yet, so a package manager cannot
fetch its updates.

On NixOS or with Home Manager, update it the way you installed it. Other
installations use the [Download page](/download/). Portable archives
identify themselves with `rustispot-portable.txt`. On Windows, a portable
copy keeps its settings, state and caches in the `rustispot-data` folder
next to it, which updates leave as it is (see
[portable copies](/settings-and-files/#portable-copies)). The AppImage
updates itself when you own it and can write to its folder, such as
`~/Applications`; one in a system folder or someone else's says so and
links to the release instead. AppImage updaters such as AppImageUpdate and
Gear Lever work as well, from the update information inside it.

## Library order

Use **Create** to make a playlist; it shows only a plus when the sidebar is
too narrow for the word. The button next to it expands the library and
restores its previous width. The button on the left folds it into a cover
rail. Scroll the filter row or use the arrows to reach more filters. Search
sits below the filters, opposite the sort menu and list or grid toggle.
**Recents** means **Recently played**.

Right-click an item and choose **Pin to top** to keep it above the other
items on its shelf. Drag pins into your preferred order. The cover rail also
follows your playlist pins. Spotify does not share its pins with RustiSpot,
so pinning and unpinning here only affect this computer.

Select **By You** with Playlists selected to show only playlists owned by your signed-in
account, alongside Liked Songs. Followed playlists and collaborative playlists
owned by someone else are hidden, including pinned ones. The selected sort still
applies. In text search and sorts that do not support folders, the playlists are shown 
in a flat list. In sorts that do support folders, folders stay in place with only your
playlists inside: folders left empty are hidden, counts show your playlists,
and collapsed folders stay collapsed. Turn By You off to restore the full list.
The choice is remembered on this computer and only affects the Playlists shelf.
It uses the ownership information already loaded with your library and makes no
additional Spotify requests.

Since 0.8.0, the menu below the Library filters selects an order
for each section. **Name** and **Recently played** are available throughout.
Albums and podcasts also offer **Recently added**, using their actual save
dates. Spotify does not supply equivalent dates for followed playlists or
artists, so those sections do not offer that choice. Entries with missing save
dates come last.

**Name** keeps your Spotify playlist folders, as Spotify does: playlists sort
by name inside each folder, and folders sort by name among the playlists
beside them. A search still lists matching playlists flat.

**Spotify custom order** follows your playlist order and folders from Spotify.
Set up playback on this computer to load that order. Your playlists stay
visible while it loads, and RustiSpot remembers the last order for your account.
When you rearrange your library in another Spotify app, RustiSpot picks up the
new order when you switch back to it.
Items you pin in RustiSpot remain at the top, including items from a closed
folder. Sorting or dragging Library items changes their order only in
RustiSpot; it does not rearrange your Spotify library.

Drag playlists to choose **Local custom order**. New playlists appear below the
pinned group. Selecting **Name**, **Recently played** or **Spotify custom order**
keeps the saved arrangement, so selecting **Local custom order** restores it.
The playlist context menu's **Sort by recently played** also preserves it.

Upgrading keeps the previous default: a saved local playlist arrangement wins;
otherwise available Spotify folders keep their order, and a flat playlist list
uses recent plays. Other sections keep their supplied Library order until you
select a sort. Choosing a sort loads the rest of that Library section in the
background. If loading fails, choose the order again to retry.

Liked Songs starts pinned at the top. Drag it between pins to choose its
position, or below the pin block to unpin it and put it in **Local custom
order**. Other pins can sit above it. Its right-click menu also offers **Unpin**
and **Pin to top**; pinning adds it after your existing pins. The arrangement
survives restarting RustiSpot and switching sort choices.

When unpinned, Liked Songs follows **Name** or **Recently played** like the other
rows. In **Spotify custom order**, it appears after the playlists because it
has no place in Spotify's playlist tree. Returning to **Local custom order**
restores its saved position. Dragging a song onto Liked Songs still saves that
song, wherever the row sits.

**Cover ambience** in the lyrics settings glows the playing cover's colour in
from the left of the player bar, fading across it. It is on by default and
stays dark enough for the bar's text. The player bar no longer draws a
spectrum or waveform; the mini player's display and MilkDrop remain. **Frame
rate** in **Settings > Appearance** sets how often the mini player's analyser
draws: 30, 60 (the default), the rate of the screen showing the window, or
Uncapped, which follows the display. It draws at half that rate while
RustiSpot's window is out of focus, at most 30 frames a second while the system
saves energy, and not at all while nobody can see the window: minimised, in the
tray, with the display off or the screen locked. MilkDrop has its own frame
rate.

RustiSpot follows the system when it asks for less motion: **Animation
effects** turned off in Windows, **Reduce motion** on macOS, or GNOME's
**Animations** turned off. Its animations then show where they end at once:
the player bar's colour changes without fading, lyrics jump to the sung line,
and a new theme replaces the old one without the reveal. The next song's cover
in the Now Playing panel and in full screen crossfades briefly instead of
sliding in. Spinners still turn.

In **Settings > Appearance**, **Compact track list** puts each song on one
line. In narrow lists, the added date follows the artist credits with a spaced
bullet; each artist name remains a separate link.

**Lift what you right-click**, also there, is experimental and off by default.
With it on, right-clicking a song, cover or library entry blurs the page and
lifts the thing you clicked out of it, with its menu under or above it. Click
anywhere else or press Escape to put it back. On macOS, RustiSpot then draws
these menus itself instead of using the system's. If the blur is too much for
your graphics card, **Fewer effects** in the lyrics settings dims the page
instead.

## Starting with your computer

**Settings > Playback on this computer > Start with your computer** opens
RustiSpot when you log in. **With the window** opens it as you would;
**In the tray** starts it without a window, ready for media keys and the tray
icon; on macOS it reads **In the menu bar**. **Off** leaves your login alone.

The setting is your system's own list of what starts at login, read back each
time Settings opens, so turning RustiSpot off there (System Settings on macOS,
Task Manager's Startup apps on Windows, your desktop's autostart settings on
Linux) shows here too.

- **In the tray** needs **Keep music playing when the window closes**: without
  it nothing could bring a hidden window back, so the window opens instead and
  the row says so. The window also opens when no panel shows the tray icon
  within 30 seconds of logging in.
- **macOS** asks you to allow it in **System Settings > General > Login
  Items** when it holds the item for approval; the row says so until then.
  It needs macOS 13 or later and the app from the disk image or Homebrew.
- **Flatpak** asks the desktop's background portal, which may ask you first.
  A change made later in the desktop's own settings is not seen by RustiSpot.
- If RustiSpot is already running when the login entry runs, nothing happens:
  it stays where it is.

## Windows taskbar controls

Since 0.8.0, hovering RustiSpot's taskbar button offers **Previous**,
**Play/Pause**, and **Next** beneath its window preview. They control the same
playing device as the player bar, update immediately, and are disabled when
there is no song or the device refuses controls. The icons follow the system
appearance and display scaling.

Since 0.8.0, clicking or double-clicking the Windows tray icon shows
and raises RustiSpot. Use **Show or hide RustiSpot** in the tray menu to hide
it again.

Closing to the tray removes the window and its preview. Reopening the main
window or switching to the Winamp window creates its controls again. Media
keys and the system's now-playing controls continue working while the window
is closed.

For the Winamp mini player, turn off **Show in taskbar** under
**Settings > Mini player**, or **Show in taskbar** in its options menu.
The choice survives restarts. The mini player stays visible; the tray icon,
**Ctrl+M**, the skin logo, and launching RustiSpot again remain ways to reach
the app. Returning to the main window always restores its taskbar button.
Changing the option while the mini player is open replaces that window while
playback continues. This setting is available on Windows and in Linux X11
sessions, where it hides the mini player from panels and task switchers that
follow the window manager's skip-taskbar state. Wayland has no standard way
for an app to leave the taskbar, so the option is not offered there; use your
desktop's window rules instead. It does not change the macOS Dock.

A window saved on a display that is no longer connected opens on the
primary display instead: on Windows and X11 it moves to the middle of the
primary monitor as it opens, and on macOS a position whose title bar would be
on no screen is not used. Positions on connected secondary displays still
restore. Reinstalling preserves settings; it is not needed to recover a
position left on an unplugged display.

## macOS menu bar and Dock menu

Click the macOS menu-bar icon, or choose **View > Menu-bar Mini-player**, to
open the mini-player. Click the artwork for **Now Playing** or the plus
beside the song to save it. Drag the slider between the elapsed time and
duration to seek. Shuffle and repeat flank the playback controls.
**Lyrics** and **Up Next** open their views in the main window.

Right-click or Control-click the menu-bar icon for the full menu, including
shuffle, repeat, saving the song, lyrics, the queue, Settings, Liked Songs,
show or hide, update checks, and **Quit RustiSpot**. The Windows and Linux
tray menus keep their existing interaction. The macOS controls stay available
with the main window open, with the Winamp mini player, and after closing
the main window to the menu bar.

RustiSpot also shows its Dock icon when run directly through Cargo, without
an installed app bundle.

Right-click or Control-click RustiSpot's Dock icon for **Play** (or **Pause**
while music plays), **Next**, and **Previous**, above the standard Dock items.
They control the same playing device as the player bar and keep working while
the window is closed to the menu bar.

### Questions in the window

On macOS, RustiSpot asks before it deletes a playlist or the saved lyrics, adds
a song twice or hides Soloist in a sheet on its window. `Esc` always cancels.
Where a yes deletes something, `Return` cancels too, so you have to click the
button that deletes.

### Menu bar only

Turn off **Show in Dock** under **Settings > Playback on this computer** to
run RustiSpot from the menu bar alone. The Dock icon goes at once, without a
restart, and the window stays open in front. RustiSpot then also leaves the
Cmd+Tab switcher and shows no menu bar of its own while you use it, as other
menu-bar apps do. Its keyboard shortcuts, including Cmd+Q, Cmd+comma and
copy and paste, keep working in the window.

The menu-bar icon stays: it is how you show the window again after closing
it, and how you quit while the window is closed. Opening RustiSpot again from
Finder or Launchpad also brings the window back. Turn the setting on to put
RustiSpot back in the Dock. The choice survives restarts, and RustiSpot
starts without the Dock icon; the Dock may show it for a moment as the app
launches. This option is only on macOS.

## Keeping the mini player above other windows

**Always on top** works on Windows, macOS and X11. On Wayland the app's
controls are unavailable, because your desktop manages which windows stay above
others.
Use your desktop's window rule or shortcut instead. In KDE Plasma, configure
**Keep Window Above Others** under **Settings > Keyboard > Shortcuts >
Window Management**. Your saved preference remains available when you use
RustiSpot on Windows, macOS, or X11 again.

Since 0.8.0, the top bar reserves room for the device and update
badges beside Search. In narrow windows those badges show only their icons.
The bar stays above the page. Library, Queue and Lyrics keep their full height.
When the window narrows, Library, Queue and Lyrics give up width before the
top bar runs out of room, and return to the widths you chose once it widens.
With Queue or Lyrics open, the window reserves room for them beside the page,
but limits that minimum width to fit the current monitor. When a narrow display
leaves too little room, the top bar leaves out what does not fit, starting with
Settings, MilkDrop and Listening activity. Settings stays in the account menu,
MilkDrop keeps its shortcut, and closing a panel brings the buttons back.
Moving between displays also updates the minimum for that display's scaling.
On Windows, reopening the window uses the destination display's scaling
so a higher scale on the primary display does not enlarge the saved size.
Hover to read the device name or available version; click to open the device
picker or update window.

## MacBook notch widget

On macOS machines equipped with a display notch, RustiSpot displays an
interactive Now Playing floating island under the notch when the main
window is minimized, in the background, or closed to the tray.

Hovering over the notch expands the widget with album artwork, title,
artist, elapsed and remaining time, a seek bar matching the player bar,
and playback controls (shuffle, previous, play/pause disc, next, repeat,
save to library, and Spotify Connect device). Scrubbing the seek bar seeks
within the playing track.

When music is paused, hovering still reveals the controls so you can
resume playback directly from the notch.

To turn on the notch overlay, check **MacBook notch widget** in
Settings under **Playback on this computer**.

## Where the music is playing from

Above the current song, the queue panel and the Now Playing panel's header say
what it is playing from: the playlist, album, artist or other page. Click the
name in the queue to open that page. A radio has no page, so its name is plain
text.

## Recent

The queue panel's second tab combines Spotify's history with tracks played
through RustiSpot, which Spotify does not record.

Since 0.8.0, choosing any Recent row starts that song on its own,
and the player bar shows the selection immediately while playback starts.

A song is added after about 30 seconds, or halfway through a shorter song.
Paused time and seeking do not count.

Since 0.8.0, each repeat remains a separate play, including songs
shorter than a minute. A newly loaded local repeat earns its own listening
time; pausing or seeking the current play does not create another entry.
The same play reported both locally and by Spotify appears once.

The local list is stored in `history.json` and is never uploaded. Settings →
Storage shows its location and has a **Clear history** button.

On Windows, the main window's minimize, maximize, and close buttons share the
top bar with RustiSpot's controls. Drag an empty part of that bar to move or
snap the window, and drag a window edge or corner to resize it.

## When Spotify won't play a song here {#audio-key}

If a song shows up as playing but nothing plays, and a banner says Spotify
won't let this computer play this song right now, see
[Spotify refused the audio key](/troubleshooting/#audio-key).

## Choosing the audio output

**Audio output**, at the bottom of the device picker, chooses where music
played on this computer goes: the system's default output, or a sound card,
headset, HDMI output, or virtual device such as VoiceMeeter. Click it to list
this computer's outputs, then pick one; local playback restarts on it at the
same place in the song. **System default** follows the system again, and moves
with it when the default output changes. The choice is saved as `audio_device`
in `settings.json`, by the device's own id, so it survives renames and
reordering. While a saved output is unplugged, music plays through the system
default, and the output stays listed so you can see and change the choice.

On Linux, RustiSpot plays through PipeWire when it is running, otherwise
through a PulseAudio server, and otherwise straight to ALSA. The picker lists
that sound system's outputs. RustiSpot 0.13.3 and earlier saved an output by
its name: a name an output still has is kept, and saved by its id the next
time music plays there. One that no output has any more, such as ALSA's
**PipeWire Sound Server**, plays through the system default until you choose
again.

Volume mixers show the stream as **RustiSpot**, with its icon, playing
**Spotify playback**, on PipeWire and PulseAudio. The mixer remembers its
volume for RustiSpot alone.

## Listening activity

The people button in the top bar opens what the people you follow on Spotify
are listening to. It takes the place of the Queue or Lyrics panel on the
right, and they take its place in turn. While it is open it refreshes every
15 seconds.

A blue dot on the avatar and bars in place of the time mean the person is
listening right now. Pointing at an avatar shows a play button: click it to
play their song, or to pause it when that song is already playing here. The song's title opens its
album, the artist opens their page, and the line below opens the playlist,
album or artist it plays from.

The panel needs playback on this computer, since only that session can read
it. In a very narrow window the people button gives way so the playback
controls keep their room; widen the window to bring it back.

## Sleep while playing

While music plays on this computer, RustiSpot keeps it from going to sleep
on its own, so a long playlist is not cut off by the idle timer. The display
still turns off and the screen still locks as usual, and you can still put
the computer to sleep yourself or close the lid. Pausing or stopping, or
playing on another device, lets the computer sleep again. On Linux this asks
the desktop (through the desktop portal, or else systemd-logind), so it
depends on the desktop honouring the request; GNOME and KDE do.

To stop playback after a set time, open **More** (the three dots) in the Now
playing panel and choose **Sleep timer**: 5, 10, 15, 30, 45 or 60 minutes, the
end of this song, or after three more songs. The menu shows the time or the
songs left, and **Turn off timer** clears it. The timer lasts for this session
and pauses playback when it runs out.

## Google Cast playback

Google Cast speakers and speaker groups appear in the device picker. Enable
local playback first, then select the speaker. Since 0.13.1, RustiSpot first
checks that the speaker is a genuine Google Cast device, as Chrome does (0.13.0
did not), then starts Spotify on
it, and the speaker plays like any other Spotify Connect device. A device that
fails the check gets nothing, and RustiSpot says it could not prove it is
genuine.

## Radio

Since 0.10.0, **Go to song radio** in a song's menu opens a page
of songs Spotify picks to go with it, without starting playback. Playlist,
album, and artist menus have **Go to playlist radio**, **Go to album radio**,
and **Go to artist radio**.

A song radio puts the song you chose first, then keeps Spotify's order.
For example, a 50-song mix includes that song in its 50. If Spotify
cannot play it, the full mix remains. A mix with just one other song
keeps both songs. Shuffle still decides what plays first.

Spotify mixes a radio afresh each time it is asked, so the page keeps the
songs it shows: **Play**, **Shuffle**, and a double-clicked row play those
songs, and the queue names the radio. Choose **Refresh** in the page's **…**
menu for a new mix. **Save as playlist** creates a private playlist named
after the radio with the songs on the page.

Radio comes from Spotify's playback service, so it needs playback on this
computer to be set up; the page can then play on any device.

## Play counts

Album pages have a **Plays** column, and an artist's popular songs show
how often each was played, as Spotify counts them. The counts come from
Spotify's playback service, so they need playback on this computer to be
set up. Without it, or when Spotify does not answer, the lists leave the
counts out. The column needs a window wide enough for it. Click the
**Plays** heading to sort the album's songs from most to least played, again
for least to most, and a third time to return to album order. Songs without a
count sort last.

The same answer gives an artist's monthly listeners, which the top of the
artist page then shows first.

When your Liked Songs include at least one song crediting an artist (as
primary or featured artist), their artist page shows a **Liked Songs** row
above Popular. Select it to open **Liked songs by {artist}**, a playable,
shuffleable, filterable list of those songs in liked order.

Opening an artist page never loads your whole Liked Songs. The row goes by the
liked songs RustiSpot already has and gives a count only once all of them are
loaded. The list loads the rest as you scroll, sort or filter it, and Play and
Shuffle use the songs it shows so far.

## Albums on several discs

An album released on more than one disc, such as a double album or a deluxe
edition with bonus discs, shows a **Disc 1**, **Disc 2** heading above each
disc's songs, and numbers the songs within their own disc, as Spotify's
track numbers do. On a long album, a disc's heading appears once the songs
around it have loaded, without moving the songs on screen. Sorting the album
by a column hides the headings and numbers the songs in the sorted order.

## Discography

An artist's discography can be narrowed to Albums, Singles & EPs, Compilations
or Appears On.

## Upcoming albums

Artist pages show a **Release countdown** section between Popular and Discography
when Spotify supplies a countdown page. Select its album row to open the artwork,
countdown, track preview and Pre-save button. The preview shows play counts when
Spotify supplies them and the window has room for the extra column.
Discovery needs both a ready same-account Spotify access (local playback)
connection and a verified Web API sign-in, including when Soloist handles
playback. Until both are ready, a fresh artist visit may show no countdown card.
Visiting the artist never pre-saves an album. Refresh the artist
page to check for a newly announced release; cards disappear after release time.

Open a `spotify:prerelease:` URI or an `open.spotify.com/prerelease/` link
with RustiSpot to see the artwork, release countdown and track-list preview.
This requires local playback authorization. Pre-save adds the resolved album
to your Spotify library and confirms its saved state. Unavailable preview
tracks cannot start playback.

The browser's **Open in app** action uses the registered `spotify:` handler.
Pasting an HTTPS address into the browser opens Spotify's website; RustiSpot
does not take over HTTP or HTTPS associations.

## Playlist contributors

On a playlist made together, the **Added by** column names the person who put
each song there. Their Spotify picture sits beside the name, or the round user
placeholder when there is none, so you can scan who added what without reading
every name.

## Playlist covers

**In development, not included in 0.8.0:** open a playlist you own and choose
**Edit details → Change cover**. Select a
JPEG or PNG, check the preview, then choose **Upload cover**. Cancelling the
picker leaves your previous selection intact. An upload error keeps the
preview so you can try again. Uploading the cover is separate from **Save**,
which saves the playlist name, description, and visibility. Spotify doesn't
let apps remove a description, so clearing the field keeps the current one.
You can replace it with other text instead.

If Spotify refuses permission, sign in again and approve image uploads. If you
use your own Client ID, authorize it again in Settings as well.

## Lyrics

The **Now playing** panel opens beside the page when RustiSpot starts. Choose
the cover in the player bar to open or close it: what the song is playing
from, the cover, the song, the plus that saves it to Liked Songs (a song in Liked Songs
or in one of your playlists shows a green check that opens your playlists), and Spicy Lyrics' frosted
lyrics card underneath over Kawarp, with the line being sung about a quarter
of the way down. The song's title opens its album and each artist opens their
page; set **Album** to **Under the artists** in the lyrics settings to show
the album's name as a link under them too. The cover has no controls of its
own, since the player bar has them. Double-click the cover, here or in full
screen, to play or pause; with **Swipe the cover to skip** on (experimental,
under Layout in the lyrics settings), drag it sideways to skip to the next or
previous song. The card's right-hand button opens the
Lyrics view, its gear holds the lyrics settings, and the button between them,
**Expand lyrics**, spreads the card over the whole panel with larger words and
its buttons centred at the top; **Collapse lyrics** brings the song and Next up
back. As in Spicy Lyrics, the card's buttons and the panel header's buttons stay
hidden until the pointer is over the panel, dim while it is, and show fully over
the buttons themselves or while one has keyboard focus or its menu is open. With
**Spotify Canvas** on (the default), a track that has one plays its loop across
the panel's top instead, fading into the backdrop under the song. **Next up**
follows the card with the time left in the queue, then **About the artist**;
the panel scrolls. The collapse button folds it to a strip at the window's
edge with an arrow, and **More** (the three dots) holds the song's menu and the
sleep timer. Next up includes each queued occurrence, even another copy of the
playing song, and the queue time includes its full duration. The small **Up next**
card over the lyrics appears in the last 30 seconds, except with Repeat One on.
Repeat One does not hide the queue you open yourself. Fullscreen **Up next**
scrolls through the complete queue, keeping repeated songs at their own positions.

Choose the microphone button in the player bar, or press **L**, to open the
Lyrics view: the words fill the middle of the window over the moving Kawarp
background, with the sidebar and the **Now playing** panel beside them, and
settings, full screen and close buttons in a frosted pill at the top right.
Set **View controls position** to **Bottom** in the lyrics settings to put the
pill at the foot instead, beside the lyrics and Up next switch. A
local file from a playlist shows the words in a `.lrc` file of the same name
beside it, or in its own tags, and the cover in its tags. Otherwise RustiSpot
asks the sources below in turn, and falls back to Spotify's own lyrics when the
session is signed in, and to LRCLIB by artist, title, album and length.
In Lyrics or full screen, hold **C** to see the credits without seeking.
Release it to resume the previous view. Press **[** to replay the most recent
line start and **]** to jump to the next one. Both keys skip backing
vocals and instrumental breaks and respect your timing offsets.

While lyrics load, soft lines stand where the words will be, with **Loading
lyrics** in the corner. A song title too long for its place waits, scrolls to its
end at a reading pace and comes back; Reduce motion keeps it still.

Synced lyrics follow the playing line automatically. Scroll to pause following;
the view returns to the song after a moment once the sung line is in sight, or
choose a line to jump to that part of the song.

Choosing the cover while the Lyrics view is open switches back to the Now
playing panel and closes the words, so the lyrics card is back. Beside the
Lyrics view, where the words already fill the middle, the panel fills its top
with the Canvas (or the animated background) and then shows the song, Next up
and About the artist; the card is not repeated. Its close button folds it away for full-width
words. Now playing, the Queue and Listening activity share the right side:
opening one closes the others.

Word-synced lyrics follow each word and fill it in as it is sung, with Spring
motion and its holding, glow and distance blur, as Spicy Lyrics draws them. Word
times in enhanced LRC, from a local file or LRCLIB, fill the same way.
Bloom is the softer alternative, closer to Apple Music.

**Translate lyrics**, in the More menu of the Now playing panel, in the view
controls over the lyrics and in the lyrics settings, translates each song as
its lyrics load. It uses DeepL or Google Cloud Translation with your own key,
which the first use asks for; DeepL gives a free one. The words of the songs you
read go to that service, and translations are kept with the saved lyrics. A line
already in your language is left alone. **Translated lines** sets whether a
translation shows under its line or in its place, where it is timed by the line.
Google's free web translator is not used: Google does not offer it to apps.

**Share lyrics**, in the same More menu, makes a picture of up to six lines with
the song's cover, to save or copy. On macOS, **Share…** hands the picture to
the system's share sheet.

Where a source gives a translation or a romanisation, it shows as a smaller
row under its line. Set **Romanisation** to **Replace the line**, under Languages
in the lyrics settings, to show a line's romanisation in place of its words
instead, as Spicy Lyrics can; a translation stays underneath. Word-synced
lyrics need a romanisation of each word for that, so one written for the whole
line stays under it.

Words in brackets at the start or end of a synced line, such as
`(Oh) I'm patient (so patient)`, show as its background vocals; directions such
as `(x2)` stay in the line. **Background vocals in brackets** turns this off.

In a duet, the second singer's lines stand on the right. **Switch sides with the
singer**, off by default, changes sides at every change of singer instead, which
suits songs with three or more. It needs lyrics that name their singers; for a
song looked up before this was added, use **Reload lyrics** first.
**Current line at the top** holds the sung line a fifth of the way down the
view instead of in its middle.

**Between lines** chooses how synced lyrics move on. **Spicy**, the default,
moves as a line starts. **Handover** moves in the pause before it, so the line is
in place when it is sung. The lines under it follow a moment later. **Smooth
scrolling** makes no difference to Handover.

Lyrics without timing stay where you leave them. **Auto-scroll unsynced
lyrics**, off by default as in Spicy Lyrics, moves them evenly through the song,
so they can drift from the singing. Spicy's version also skips quiet parts,
with loudness data Spotify does not offer to other apps.

**Lyric line in the player bar**, off by default, shows the line being sung under
the song at the bottom left, so you can follow along on any page. RustiSpot then
looks up lyrics for every song you play, not only while they are on screen.

**Pinned credits** keeps the credits at the bottom of the Lyrics view and full
screen while the words scroll: all of them, or all but the songwriters.

The unofficial renderer works without a Spicy Lyrics account. Live Spicy Lyrics
syncs are unavailable while the native client has no approved access method.
The [new SDK](https://developers.spicylyrics.org/docs/moving-to-the-sdk)
runs on browser pages. The old API key field has been removed.
If no source finds lyrics, a notice says so and offers to open the song in
Spotify.

When local lyrics lack timing, RustiSpot asks six catalogues at once.
[AMLL TTML DB](https://github.com/amll-dev/amll-ttml-db), Unison, lrc.red,
[Better Lyrics](https://betterlyrics.org), NetEase Cloud Music and
[lrcmux](https://lrcmux.dev) can each answer with word timing, line timing or plain
words. Word timing wins over line timing, with ties settled in the order
listed. Spotify and LRCLIB can supply missing line timing. Cached answers from
these sources can remain available during temporary outages.
**Reload lyrics**, in the More menu at the top of the Now playing panel,
removes the playing song's cached answers and asks every source again.
When a remote source answers, the end of the panel credits the provider and,
where the source names them, the people who uploaded or made the sync, along
with the song's writers. Under them, as in Spicy Lyrics, a line says how long
the lyrics took to load, such as `Loaded in 342ms`, and adds `from cache` when
RustiSpot already had them on disk. For a cached answer it shows the fastest
of the last 20 cache reads in this session, since one read made while a song
starts can wait behind it. Click the line for its card: the time, where the
lyrics came from (this device's cache, the request, or an older saved answer
while the source could not be reached), this load's own time and **Copy
stats**, which copies one sentence about it. Turn it off with **Loading time**,
under Text in the lyrics settings.

The Lyrics view can sit over Kawarp, Spicy's moving background that blurs and
warps the cover in time with the music, or over the artist's image, a still
cover, the cover's colours, or the window's own colour; the two still images
can be blurred. With **Spotify Canvas** on (the default), the loop fills the
top of the Now playing panel and the song's half of full screen instead, while
the panel's card keeps its square cover. Canvas is asked of Spotify over the
playback session and falls back to Spicy Lyrics' Canvas service; turn it off in
the lyrics settings. Behind the lyrics the Canvas is a soft glow at **Canvas
blur** 100% (the default); below that the video itself plays there, blurred
that much of the way to the glow, and at 0% it is sharp. **Cover ambience** glows the cover's colour in from the
left of the player bar.

The gear beside the words, in the Now playing card, the Lyrics view or full
screen, opens the lyrics settings window. Its pages are sorted by what you want
to change, and the search field looks through all of them:

- **Text**: size, line spacing, Spring or Bloom, glow, distance blur, fading
  sung lines away, duets and background vocals, and the credits.
- **Motion**: whether words light up whole or syllable by syllable, how strongly
  they move, and how the lyrics scroll from line to line.
- **Languages**: translations, where a romanisation shows, and **Translate
  lyrics** with its service.
- **Background**: what moves behind the words, image blur, the Now playing
  panel's animated background, **Spotify Canvas** and its blur, and **Cover
  ambience**.
- **Timing**: an offset for every song, one for the playing song, **Start tapped
  lines early** and the timing keys.
- **Layout**: what the Lyrics view, the Now playing panel and full screen show,
  where the view controls sit, and **In-window full screen**.
- **Sources**: the lyrics sources in your order of preference, and how long saved
  lyrics are kept. Each source has a switch, a move up and down, and the sync
  types that count from it. The most finely timed answer always wins; between
  answers timed alike, the higher source does, and a song's own file comes first.
  **Source for this song** asks one source alone, even one that is switched off,
  with every sync type it offers.
- **Troubleshooting**: **Fewer effects**, **Pause with the music** and the frame
  rate for slower computers, and what to try when lyrics look wrong. **Look up
  this song again** forgets what is saved for the song and asks every source.
  **Refresh this song's lyrics** loads the saved copy again. **Copy details for a
  bug report** copies the version, the song, where its lyrics came from and these
  settings, without any account details.

The window opens on the page you used last, and **All settings…**, under Layout,
opens the complete Settings window. The renderer is a native
port of Spicy Lyrics Mobile. Required provider credits remain visible at the end
of the lyrics even when optional credits are off.

The expand button in the Lyrics view, the Now playing panel or at the right of
the player bar, or **F** when no text field has focus, opens lyrics in full
screen. By default it enters the system's own full screen; turn on **In-window
full screen** in the lyrics settings to fill the app window instead. A narrow
window has no room for the player bar's button. Press **F** or **Esc**, or
choose the close button in the pill, to return to your previous window size.
Full-screen lyrics scroll smoothly and highlight the playing line
automatically. Scrolling by hand pauses following; it picks the song back up
once the sung line is in view.

Full screen gives half the window to the song and half to the words. The cover
sits at the screen's edge with the progress bar under it, always in view, and
the song under that; a Canvas fills that half edge to edge, with a dark foot
under the player, where the progress bar also stays while the transport and
volume come and go. Turn off **Timeline outside the cover** in the lyrics
settings to keep the progress bar with the controls instead, as compact mode
always does. The pill at the top holds compact mode, the NowBar, swap sides, the
system's own full screen, settings and close. At the bottom of the words'
half, the lyrics and Up next switch turns the words into the queue with the
time left; **Q** does the same. **Compact mode** puts a small cover and the
song above the words; **NowBar** hides the song half so the words or Up next
fill the screen; **Swap NowBar side** moves the song to the other side. Below
1000 points wide, the compact layout is used automatically. A song without
words, such as an instrumental, leaves the words' half quiet; its cover stays
on the song's side. Point at the cover to fade in Spicy's controls over it:
the save button, the transport and a tall volume bar, so the cover itself is a
player. Turn off **Volume slider** in the lyrics settings to leave the volume
out of full screen's player.

Settings → Lyrics → **MilkDrop backdrop** puts MilkDrop behind the words in
full screen. It is off by default, so full screen keeps Spicy's own background.
While it is on, **N** and **P** change the preset. The picture is dimmed as far
as it takes to keep the words clear, and holds still while the music is paused.
It uses the presets you have: with none, the background stays as it is. It
follows the sound after the equalizer and before the volume, like every
visualizer.

With the backdrop on, click the album art in full screen lyrics to leave
MilkDrop alone on the screen, edge to edge and at full brightness. Move the
mouse to see the player's controls for a few seconds; the cursor hides with
them. Any other click brings everything back as it was, and **Esc** leaves full
screen. **N** and **P** still work. A song with no art, or a computer with no
MilkDrop to show, stays as it is.

Since 0.10.0, quitting while lyrics are full screen no longer leaves
the next launch stuck in full screen: the window returns to its previous size.

| Now playing and the Lyrics view | Full screen |
| --- | --- |
| ![The Lyrics view with the Now playing panel, Canvas and Up next beside it](/assets/images/lyrics-view.png) | ![Full-screen lyrics with the cover, player dock and controls pill](/assets/images/lyrics-fullscreen.png) |
