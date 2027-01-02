---
title: Translating RustiSpot
description: Help translate RustiSpot and preview the work so far.
nav_order: 6
---

RustiSpot follows your computer's language when it has a translation for it,
and uses English otherwise. **Settings → Appearance → Language** picks another
language, listed under its own name, and applies it at once; **System** follows
the computer again. This arrived in 0.10.0. Corrections from
fluent speakers are welcome.

Translations are stored in `.po` files, a common format supported by editors
such as Poedit and Weblate. They are included with RustiSpot, so the app does
not contact an online translation service.

## Languages and coverage

| Language | Tag | Coverage |
| --- | --- | --- |
| English | `en` | Source language |
| Spanish | `es` | Complete |
| German | `de-DE` | Complete |
| Dutch | `nl` | Complete |
| Portuguese (Brazil) | `pt-BR` | Complete |
| Portuguese (Portugal) | `pt-PT` | Complete |
| French | `fr` | Complete |
| Swedish | `sv` | Complete |
| Polish | `pl` | Complete |
| Russian | `ru` | Complete |
| Italian | `it` | Complete |
| Japanese | `ja` | Complete |
| Korean | `ko` | Complete |
| Chinese (Simplified) | `zh-Hans` | Complete |
| Chinese (Traditional) | `zh-Hant` | Complete |
| Turkish | `tr` | Complete |
| Ukrainian | `uk` | Complete |
| Indonesian | `id` | Complete |
| Vietnamese | `vi` | Complete |

The interface is marked for translation throughout: navigation, Home, Search,
Library and collection pages, menus, the player bar, Queue and Lyrics, dialogs,
keyboard shortcuts, sign-in, Settings and notifications, including tooltips
and screen-reader names. The bundled catalogues cover every message in the
source template. The tray menu, the macOS menu bar and Dock menu, and the Windows
taskbar buttons are still English in every language,
as are error details reported by Spotify, the network or the system.

A regional system language uses the closest catalogue: `es-MX` and `es-419`
use Spanish, `de-AT` uses German, `pt-BR` and a plain `pt` use Portuguese
(Brazil), other Portuguese regions use Portuguese (Portugal), `zh-CN` and
`zh-SG` use Simplified Chinese, and `zh-TW`, `zh-HK` and `zh-MO` use
Traditional Chinese. When the system lists several preferred languages, the
first one with a catalogue wins.

Song, album, artist and playlist names come from Spotify or their creators and
are kept as provided, as are lyric lines and failure details. Generated queue
playlist names translate the surrounding words while retaining the song title
or the date in `YYYY-MM-DD` form.

## Glossary

Keep these names as they are in every language: RustiSpot, Spotify, Spotify Premium,
Spicy Lyrics, Canvas, DJ, Soloist, librespot, LRCLIB, Musixmatch, Apple Music, NowBar,
Kawarp, Spring, Bloom, MilkDrop, Winamp and Windows Media Player. Follow the official
Spotify client's wording for Spotify's own features where it has one, even when it looks
surprising (Spotify's Korean client calls the play queue 재생목록). Address the reader the
way the rest of the catalogue does, and keep to that register in every message.

The catalogues use these words for the terms that recur most. Use the same word for the
same meaning, so a setting, its tooltip and its menu item read alike.

| Language | Lyrics | Queue | Up next | Now playing | Playlist | Liked Songs | Settings | Reset |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Spanish | Letra | Cola | A continuación | Sonando ahora | Playlist | Canciones favoritas | Ajustes | Restablecer |
| German | Songtext | Warteschlange | Als Nächstes | Aktuelle Wiedergabe | Playlist | Lieblingssongs | Einstellungen | Zurücksetzen |
| Dutch | Songtekst | Wachtrij | Hierna | Wordt afgespeeld | Playlist | Gelikete nummers | Instellingen | Herstellen |
| Portuguese (Brazil) | Letra | Fila | A seguir | Tocando agora | Playlist | Músicas Curtidas | Configurações | Redefinir |
| Portuguese (Portugal) | Letra | Fila | A seguir | A reproduzir | Playlist | Músicas de que gostas | Definições | Repor |
| French | Paroles | File d’attente | À suivre | En cours de lecture | Playlist | Titres likés | Paramètres | Réinitialiser |
| Swedish | Låttext | Kö | Härnäst | Spelas nu | Spellista | Gillade låtar | Inställningar | Återställ |
| Polish | Tekst | Kolejka | Następne | Teraz odtwarzane | Playlista | Polubione utwory | Ustawienia | Resetuj |
| Russian | Текст песни | Очередь | Далее | Сейчас играет | Плейлист | Любимые треки | Настройки | Сбросить |
| Italian | Testo | Coda | A seguire | In riproduzione | Playlist | Brani che ti piacciono | Impostazioni | Ripristina |
| Japanese | 歌詞 | 再生待ちリスト | 次に再生 | 再生中 | プレイリスト | お気に入りの曲 | 設定 | リセット |
| Korean | 가사 | 재생목록 | 다음 곡 | 지금 재생 중 | 플레이리스트 | 좋아요 표시한 곡 | 설정 | 초기화 |
| Chinese (Simplified) | 歌词 | 播放队列 | 接下来播放 | 正在播放 | 歌单 | 已点赞的歌曲 | 设置 | 重置 |
| Chinese (Traditional) | 歌詞 | 待播清單 | 接下來播放 | 正在播放 | 播放清單 | 已按讚的歌曲 | 設定 | 重設 |
| Turkish | Şarkı Sözleri | Sıra | Sıradaki | Şu an çalıyor | Çalma listesi | Beğenilenler | Ayarlar | Sıfırla |
| Ukrainian | Текст пісні | Черга | Далі | Відтворюється | Плейліст | Пісні, що сподобалися | Налаштування | Скинути |

"Next up", the column beside the Lyrics view, and "Playing next", the queue's heading, are
separate messages from "Up next"; several catalogues give them different words on purpose,
so the queue never shows two identical headings.

## Edit and preview

The repository's `assets/i18n/rustispot.pot` is the English source template.
Open the PO for your language, such as `assets/i18n/es.po`, in your translation editor. Edit `msgstr` values;
keep `msgid`, `msgid_plural`, `msgctxt`, and placeholders such as `{count}`, `{date}`,
`{track}` and `{error}` unchanged.
Translator comments explain the placeholders. Clear a fuzzy flag only after
reviewing the translation against its current English source.

Build and preview your changes in demo mode, which uses sample music data and
needs no Spotify account. `--demo-language` takes a tag from the table above
and overrides both the setting and the system language:

```sh
cargo run --features demo -- --demo --demo-language es
cargo run --features demo -- --demo --demo-language es --demo-show light --demo-size 760x620
cargo run --features demo -- --demo --demo-language de-DE --demo-show playing-next
cargo run --features demo -- --demo --demo-language ja --demo-show lyrics
```

Check a narrow and a normal window, light and dark themes, keyboard navigation,
and screen-reader names. `--demo-shot PATH` saves the preview and exits. When automating screenshots, give the process
its own XDG config, data and state directories on Linux so framework window and
scroll state do not carry between captures. `--demo-filmstrip DIR` writes PNG
frames while seeking through the sample lyrics, then exits, for checking motion
such as scrolling, karaoke fills and the lyrics backdrop. It implies `--demo`.
The Demo captures workflow films a surface whose name starts with `film:`, for
example `film:home-loading@home`.

Panel fixtures also include `queue-empty`, `queue-loading`, `queue-error`,
`recents-empty`, `recents-loading`, `recents-error`, `lyrics-empty`,
`lyrics-loading`, `lyrics-error`, `lyrics-instrumental` and `lyrics-no-playback`.
Combine a lyrics fixture with `lyrics-fullscreen` first to preview that state
in full screen, for example `--demo-show lyrics-fullscreen,lyrics-error`.

## Update the template and check catalogs

Maintainers mark source phrases with `gettext(locale, "English text")` and whole
counted phrases with `ngettext(locale, "Singular", "Plural", count)`. Use
`pgettext(locale, "context", "English text")` when the same English word has
different meanings. For example, `Expand` in the `lyrics` context opens the
lyrics card, so its translation can differ from expanding a folder.
Interpolate with named placeholders, such as `gettext(locale, "Added {name}")`
followed by `.replace("{name}", &name)`, and explain each one in a
`// Translators:` comment above the phrase. Add any
new source file to `assets/i18n/POTFILES`. With GNU gettext tools that support
Rust installed, run:

```sh
.github/scripts/update-translations.sh
.github/scripts/update-translations.sh --check
cargo test --locked --test localization
```

The update command extracts the template with `xgettext` and merges it into
existing PO files with `msgmerge`. The check command verifies the template and
uses `msgfmt` to check catalog syntax and marked format placeholders. The
localization tests also check that every translated phrase preserves its named
placeholders, including phrases filled by string replacement. Submit changed
PO files and the template, together with any required source changes. Generated
Rust catalogs stay in Cargo's build directory and are not committed.

Normal application builds need no external gettext tools. The build validates
the PO files and compiles their translations and plural expressions to Rust.
Missing, empty, fuzzy, or incomplete plural entries fall back to the full English
phrase, so a catalogue can be published before it is complete. The localization
test requires all bundled catalogues to be complete; every catalogue must keep
the placeholders of what it translates. Each locale's `Plural-Forms` header
determines its plural choices; languages are not restricted to two forms.

## Another language or a correction

Create another PO from the template using your editor's new-translation command,
or `msginit`. Set its language and plural rules and translate what you can.
A maintainer must also register the locale in the app, including how system
language tags map to it, and preview it before it becomes available. Adding a
PO alone does not add a language to the Settings list.

Use the [translation problem form](https://github.com/SSoggyTacoMan/rustispot/issues/new?template=translation.yml)
for incorrect wording, missing translations or text that does not fit. Each
report gets its own issue. Include the language, version, affected control, and
the text you see; a suggested correction is welcome. The catalog headers link
to this form too.
