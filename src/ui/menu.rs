//! The menus of songs, albums, artists, playlists, shows and queue rows, as
//! data: what each offers and what choosing it does.
//!
//! A menu is described once here and shown either way. fastframe-ui draws it
//! ([`draw`]), or on macOS the system opens it as an `NSMenu`
//! ([`crate::system_menu`]). [`context`] and [`more`] decide which.

use std::sync::Arc;
use std::time::{Duration, Instant};

use egui::{Id, Key, Modifiers, Pos2, Rect, Response, vec2};
use fastframe_ui::{MenuItem, MenuUi};

use super::{held, widgets};
use crate::api::models::*;
use crate::app::{App, SleepTimer};
use crate::i18n::{gettext, ngettext, pgettext};
use crate::model::{Action, Dialog, Page, RowContext};
use crate::system_menu::{Line, Request};
use crate::theme::Icon;
use crate::util;

/// The widest a menu is drawn. Without it a menu stretches as wide as the
/// window.
const MAX_WIDTH: f32 = 300.0;
/// The longest label the system's menu gets, in characters. It is as wide as
/// its longest item, and a playlist can be named a paragraph.
const LONGEST_LABEL: usize = 60;
/// Between a control and the menu under it.
const GAP: f32 = 4.0;

/// A menu, however it is shown.
#[derive(Clone, Debug)]
pub struct Menu {
    /// The narrowest it is drawn.
    min_width: f32,
    pub entries: Vec<Entry>,
}

#[derive(Clone, Debug)]
pub enum Entry {
    Item(Item),
    Separator,
    /// Words over the items, which cannot be chosen.
    Heading(String),
    Submenu(Submenu),
    /// "Add to playlist" for these songs: a list with a filter where it is
    /// drawn, and every playlist in the system's menu, which finds one by
    /// typing its name.
    AddToPlaylist(Arc<[PlayableItem]>),
}

#[derive(Clone, Debug)]
pub struct Item {
    pub label: String,
    icon: Option<Icon>,
    pub enabled: bool,
    pub pick: Pick,
}

#[derive(Clone, Debug)]
pub struct Submenu {
    pub label: String,
    icon: Option<Icon>,
    min_width: Option<f32>,
    max_width: Option<f32>,
    pub entries: Vec<Entry>,
}

/// What choosing an item does, worked out when it is chosen: a menu can stay
/// open for a while.
#[derive(Clone, Debug)]
pub enum Pick {
    Act(Box<Action>),
    /// Open the share sheet beside the item, or where the menu was.
    Share(String),
    /// Pause this many minutes from the choice.
    SleepIn(u64),
    PlayNext(Arc<[PlayableItem]>),
    Queue(Arc<[PlayableItem]>),
    AddTo {
        songs: Arc<[PlayableItem]>,
        playlist_id: String,
        playlist_name: String,
    },
    /// Spotify has not said yet what this would play.
    Nothing,
}

impl Pick {
    /// The action it stands for, chosen at `anchor`.
    pub fn action(self, anchor: Rect) -> Option<Action> {
        Some(match self {
            Self::Act(action) => *action,
            Self::Share(uri) => Action::ShareLink { uri, anchor },
            Self::SleepIn(minutes) => Action::SetSleepTimer(Some(SleepTimer::At(
                Instant::now() + Duration::from_secs(minutes * 60),
            ))),
            Self::PlayNext(songs) => Action::PlayNext {
                items: songs.to_vec(),
            },
            Self::Queue(songs) => Action::QueueMany {
                songs: songs
                    .iter()
                    .map(|item| (item.uri().to_string(), item.name().to_string()))
                    .collect(),
            },
            Self::AddTo {
                songs,
                playlist_id,
                playlist_name,
            } => Action::AddToPlaylist {
                playlist_id,
                playlist_name,
                items: songs.to_vec(),
            },
            Self::Nothing => return None,
        })
    }
}

impl From<Action> for Pick {
    fn from(action: Action) -> Self {
        Self::Act(Box::new(action))
    }
}

impl Menu {
    pub fn new(min_width: f32) -> Self {
        Self {
            min_width,
            entries: Vec::new(),
        }
    }

    pub fn item(&mut self, icon: Icon, label: impl Into<String>, pick: impl Into<Pick>) {
        self.item_enabled(icon, label, true, pick);
    }

    pub fn item_enabled(
        &mut self,
        icon: Icon,
        label: impl Into<String>,
        enabled: bool,
        pick: impl Into<Pick>,
    ) {
        self.entries
            .push(item(Some(icon), label.into(), enabled, pick));
    }

    pub fn separator(&mut self) {
        self.entries.push(Entry::Separator);
    }
}

fn item(icon: Option<Icon>, label: String, enabled: bool, pick: impl Into<Pick>) -> Entry {
    Entry::Item(Item {
        label,
        icon,
        enabled,
        pick: pick.into(),
    })
}

/// Draws the menu inside one that is open.
pub fn draw(ui: &mut MenuUi<'_>, app: &mut App, menu: &Menu) {
    ui.ui().set_min_width(menu.min_width);
    ui.ui().set_max_width(MAX_WIDTH);
    draw_entries(ui, app, &menu.entries);
}

fn draw_entries(ui: &mut MenuUi<'_>, app: &mut App, entries: &[Entry]) {
    let palette = app.palette;
    for entry in entries {
        match entry {
            Entry::Item(item) => {
                let mut row = MenuItem::new(item.label.as_str()).disabled(!item.enabled);
                if let Some(icon) = item.icon {
                    row = row.icon(icon.image(palette.secondary, 16.0));
                }
                let row = ui.add(row);
                if row.clicked() && item.enabled {
                    app.actions.extend(item.pick.clone().action(row.rect));
                }
            }
            Entry::Separator => widgets::menu_separator(ui, &palette),
            Entry::Heading(words) => ui.label(words.as_str()),
            Entry::Submenu(submenu) => {
                widgets::menu_submenu(ui, &palette, submenu.icon, &submenu.label, |ui| {
                    if let Some(width) = submenu.min_width {
                        ui.ui().set_min_width(width);
                    }
                    if let Some(width) = submenu.max_width {
                        ui.ui().set_max_width(width);
                    }
                    draw_entries(ui, app, &submenu.entries);
                });
            }
            Entry::AddToPlaylist(songs) => widgets::add_to_playlist_menu(ui, app, songs),
        }
    }
}

/// Shows `menu` as `response`'s right-click menu: the system's own where the
/// app uses it, and `shown` where it is drawn.
pub fn context(
    app: &mut App,
    response: &Response,
    shown: held::Menu,
    menu: impl FnOnce(&App) -> Menu,
) {
    let ctx = &response.ctx;
    let id = shown.menu_id(response);
    // A menu that lifts what it was opened on has to be drawn.
    if !app.settings.held_menus && uses_system(app, ctx, id) {
        let at = if response.secondary_clicked() || response.long_touched() {
            ctx.input(|input| input.pointer.interact_pos())
                .unwrap_or_else(|| response.rect.left_bottom())
        } else if response.has_focus()
            && (take_key(ctx, Modifiers::SHIFT, Key::F10)
                || take_key(ctx, Modifiers::NONE, Key::Menu))
        {
            under(response)
        } else {
            return;
        };
        let menu = menu(app);
        open_in_system(app, id, at, menu);
        return;
    }
    shown.id(id).show_context(response, |ui| {
        let menu = menu(app);
        draw(ui, app, &menu);
    });
}

/// Shows `menu` under the button `trigger`. `id` keeps a drawn menu under an
/// id of its own, not the button's.
pub fn more(app: &mut App, trigger: &Response, id: Option<Id>, menu: impl FnOnce(&App) -> Menu) {
    let ctx = &trigger.ctx;
    let id = id.unwrap_or_else(|| trigger.id.with("fastframe-menu"));
    if uses_system(app, ctx, id) {
        ctx.accesskit_node_builder(trigger.id, |node| {
            node.set_has_popup(egui::accesskit::HasPopup::Menu);
        });
        let arrow = trigger.has_focus()
            && (take_key(ctx, Modifiers::NONE, Key::ArrowDown)
                || take_key(ctx, Modifiers::NONE, Key::ArrowUp));
        if arrow {
            // The button keeps the focus the arrow would have moved.
            ctx.memory_mut(|memory| memory.move_focus(egui::FocusDirection::None));
        }
        if arrow || trigger.clicked() {
            let menu = menu(app);
            open_in_system(app, id, under(trigger), menu);
        }
        return;
    }
    fastframe_ui::Menu::new().id(id).show(trigger, |ui| {
        let menu = menu(app);
        draw(ui, app, &menu);
    });
}

/// Whether the system shows the menu `id`. One that is already drawn, because
/// the system could not show it, is drawn until it closes.
fn uses_system(app: &App, ctx: &egui::Context, id: Id) -> bool {
    app.system_menus()
        && ctx.viewport_id() == egui::ViewportId::ROOT
        && !egui::Popup::is_id_open(ctx, id)
}

fn under(response: &Response) -> Pos2 {
    response.rect.left_bottom() + vec2(0.0, GAP)
}

/// Whether `key` was pressed with exactly `modifiers`, taking its presses.
fn take_key(ctx: &egui::Context, modifiers: Modifiers, key: Key) -> bool {
    ctx.input_mut(|input| {
        let before = input.events.len();
        input.events.retain(|event| {
            !matches!(
                event,
                egui::Event::Key { key: pressed, pressed: true, modifiers: with, .. }
                    if *pressed == key && with.matches_exact(modifiers)
            )
        });
        input.events.len() < before
    })
}

fn open_in_system(app: &mut App, id: Id, at: Pos2, menu: Menu) {
    let request = request(app, id, at, menu);
    app.actions.push(Action::OpenMenu(Box::new(request)));
}

/// The menu as the system's lines, each with a number, and what each number
/// does.
fn request(app: &App, id: Id, at: Pos2, menu: Menu) -> Request {
    let mut picks = Vec::new();
    let lines = lines(app, menu.entries, &mut picks);
    Request {
        id,
        at,
        lines,
        picks,
    }
}

fn lines(app: &App, entries: Vec<Entry>, picks: &mut Vec<Pick>) -> Vec<Line> {
    let mut lines = Vec::new();
    for entry in entries {
        match entry {
            Entry::Item(item) => {
                let tag = item.enabled.then_some(picks.len());
                if item.enabled {
                    picks.push(item.pick);
                }
                lines.push(Line::Item {
                    label: shorten(item.label),
                    symbol: item.icon.and_then(symbol),
                    tag,
                });
            }
            // As the drawn menu does, one line between groups and none at
            // the ends: a group can turn out empty.
            Entry::Separator => {
                if !matches!(lines.last(), None | Some(Line::Separator)) {
                    lines.push(Line::Separator);
                }
            }
            Entry::Heading(words) => lines.push(Line::Heading(shorten(words))),
            Entry::Submenu(submenu) => lines.push(Line::Submenu {
                label: shorten(submenu.label),
                symbol: submenu.icon.and_then(symbol),
                lines: self::lines(app, submenu.entries, picks),
            }),
            Entry::AddToPlaylist(songs) => lines.push(Line::Submenu {
                label: gettext(app.locale, "Add to playlist").into_owned(),
                symbol: symbol(Icon::ListPlus),
                lines: self::lines(app, playlists(app, &songs), picks),
            }),
        }
    }
    if matches!(lines.last(), Some(Line::Separator)) {
        lines.pop();
    }
    lines
}

/// "Add to playlist" written out: a new playlist, then every one the songs
/// can go in.
fn playlists(app: &App, songs: &Arc<[PlayableItem]>) -> Vec<Entry> {
    let locale = app.locale;
    let mut entries = vec![
        item(
            Some(Icon::Plus),
            gettext(locale, "New playlist").into_owned(),
            true,
            Action::ShowDialog(Dialog::CreatePlaylist {
                name: String::new(),
                public: false,
                add_uris: songs.iter().map(|song| song.uri().to_string()).collect(),
            }),
        ),
        Entry::Separator,
    ];
    let playlists = app.editable_playlists();
    if playlists.is_empty() {
        entries.push(Entry::Heading(
            gettext(locale, "No editable playlists").into_owned(),
        ));
    }
    entries.extend(playlists.into_iter().map(|(id, name)| {
        item(
            None,
            name.clone(),
            true,
            Pick::AddTo {
                songs: Arc::clone(songs),
                playlist_id: id,
                playlist_name: name,
            },
        )
    }));
    entries
}

/// A label that does not make the system's menu as wide as the screen.
fn shorten(label: String) -> String {
    let cut = label.char_indices().nth(LONGEST_LABEL).map(|(cut, _)| cut);
    cut.map(|cut| format!("{}…", label[..cut].trim_end()))
        .unwrap_or(label)
}

/// The SF Symbol that stands for a menu's icon.
fn symbol(icon: Icon) -> Option<&'static str> {
    Some(match icon {
        Icon::Bookmark => "bookmark",
        Icon::ChevronDown => "chevron.down",
        Icon::ChevronUp => "chevron.up",
        Icon::CirclePlus => "plus.circle",
        Icon::CircleX => "xmark.circle",
        Icon::Clock => "clock",
        Icon::Copy => "doc.on.doc",
        Icon::Disc => "square.stack",
        Icon::ExternalLink => "arrow.up.right.square",
        Icon::Eye => "eye",
        Icon::EyeOff => "eye.slash",
        Icon::Heart => "heart",
        Icon::HeartFilled => "heart.fill",
        Icon::Image => "photo",
        Icon::Languages => "translate",
        Icon::ListEnd => "text.line.last.and.arrowtriangle.forward",
        Icon::ListMusic => "music.note.list",
        Icon::ListPlus => "text.badge.plus",
        Icon::Mic => "mic",
        Icon::Minus => "minus",
        Icon::Music => "music.note",
        Icon::Pencil => "pencil",
        Icon::Pin => "pin",
        Icon::PinOff => "pin.slash",
        Icon::Play => "play",
        Icon::Plus => "plus",
        Icon::Radio => "dot.radiowaves.left.and.right",
        Icon::Refresh => "arrow.clockwise",
        Icon::Shuffle => "shuffle",
        Icon::SkipForward => "text.line.first.and.arrowtriangle.forward",
        Icon::Trash => "trash",
        Icon::User => "person",
        Icon::X => "xmark",
        _ => {
            debug_assert!(false, "{icon:?} has no symbol to show in a menu");
            return None;
        }
    })
}

/// Actions on several picked songs.
///
/// Tracks stay in table order rather than selection order.
pub fn picked(
    app: &App,
    songs: &[PlayableItem],
    positions: &[u32],
    editable_playlist: Option<&(String, Option<String>)>,
) -> Menu {
    let locale = app.locale;
    let mut menu = Menu::new(220.0);
    let count = songs.len();
    let uris: Vec<String> = songs.iter().map(|item| item.uri().to_string()).collect();
    let songs: Arc<[PlayableItem]> = songs.into();
    menu.entries.push(Entry::Heading(
        ngettext(
            locale,
            // Translators: Keep {count} exactly as written. It becomes the number of selected songs.
            "{count} song",
            "{count} songs",
            count as u32,
        )
        .replace("{count}", &count.to_string()),
    ));
    menu.separator();
    // Local files queue only on this computer's player (#1002); the
    // others in the selection still go.
    let queueable = songs.iter().any(|item| app.can_queue(item.uri()));
    menu.item_enabled(
        Icon::SkipForward,
        gettext(locale, "Play next"),
        app.queue_locally_reorderable() && queueable,
        Pick::PlayNext(Arc::clone(&songs)),
    );
    menu.item_enabled(
        Icon::ListEnd,
        gettext(locale, "Add to queue"),
        queueable,
        Pick::Queue(Arc::clone(&songs)),
    );
    // Set one explicit saved state for the full selection.
    let all_saved = uris.iter().all(|uri| app.is_saved(uri).unwrap_or(false));
    let (icon, text) = if all_saved {
        (
            Icon::HeartFilled,
            gettext(locale, "Remove from Liked Songs"),
        )
    } else {
        (Icon::Heart, gettext(locale, "Save to Liked Songs"))
    };
    menu.item(
        icon,
        text,
        Action::SetSavedMany {
            uris: uris.clone(),
            saved: !all_saved,
        },
    );
    // One entry covers the whole selection on both the unsorted context and
    // a sorted or filtered view. The caller only passes a playlist when
    // every picked row shares it.
    if let Some((playlist_id, _)) = editable_playlist {
        menu.item(
            Icon::Minus,
            gettext(locale, "Remove from this playlist"),
            Action::RemoveFromPlaylist {
                playlist_id: playlist_id.clone(),
                uris,
                positions: positions.to_vec(),
            },
        );
    }
    menu.entries.push(Entry::AddToPlaylist(songs));
    menu
}

/// Sets, shows and cancels the sleep timer, in the menu of what is playing.
fn sleep_timer(app: &App) -> Entry {
    let locale = app.locale;
    let label = match app.sleep_timer {
        Some(SleepTimer::At(at)) => gettext(locale, "Sleep timer: {minutes} min left").replace(
            "{minutes}",
            &at.saturating_duration_since(Instant::now())
                .as_secs()
                .div_ceil(60)
                .to_string(),
        ),
        Some(SleepTimer::Songs(1)) => gettext(locale, "Sleep timer: end of this song").to_string(),
        Some(SleepTimer::Songs(songs)) => gettext(locale, "Sleep timer: {songs} songs left")
            .replace("{songs}", &songs.to_string()),
        None => gettext(locale, "Sleep timer").to_string(),
    };
    let mut entries: Vec<Entry> = [5, 10, 15, 30, 45, 60]
        .into_iter()
        .map(|minutes: u64| {
            item(
                Some(Icon::Clock),
                gettext(locale, "{minutes} minutes").replace("{minutes}", &minutes.to_string()),
                true,
                Pick::SleepIn(minutes),
            )
        })
        .collect();
    entries.push(item(
        Some(Icon::Music),
        gettext(locale, "End of this song").into_owned(),
        true,
        Action::SetSleepTimer(Some(SleepTimer::Songs(1))),
    ));
    entries.push(item(
        Some(Icon::ListMusic),
        gettext(locale, "After 3 songs").into_owned(),
        true,
        Action::SetSleepTimer(Some(SleepTimer::Songs(3))),
    ));
    if app.sleep_timer.is_some() {
        entries.push(item(
            Some(Icon::X),
            gettext(locale, "Turn off timer").into_owned(),
            true,
            Action::SetSleepTimer(None),
        ));
    }
    Entry::Submenu(Submenu {
        label,
        icon: None,
        min_width: None,
        max_width: None,
        entries,
    })
}

/// "Copy link", "Share…" where the system has a share sheet, `details`, and
/// "Open in Spotify". A file on this computer has no link to share.
fn link_items(menu: &mut Menu, app: &App, uri: &str, details: Option<Entry>) {
    let locale = app.locale;
    menu.item(
        Icon::Copy,
        gettext(locale, "Copy link"),
        Action::CopyLink(uri.to_string()),
    );
    if app.system_sheets() && util::uri_kind(uri) != Some("local") {
        menu.item(
            Icon::ExternalLink,
            gettext(locale, "Share…"),
            Pick::Share(uri.to_string()),
        );
    }
    menu.entries.extend(details);
    menu.item(
        Icon::ExternalLink,
        gettext(locale, "Open in Spotify"),
        Action::OpenInSpotify(uri.to_string()),
    );
}

/// The menu of a song or an episode, in the list `context` at `index`. For a
/// playlist row at `position`, removing it removes that copy of a song the
/// list holds more than once.
pub fn song(
    app: &App,
    song: &PlayableItem,
    context: Option<&RowContext>,
    index: Option<usize>,
    position: Option<u32>,
) -> Menu {
    let locale = app.locale;
    let mut menu = Menu::new(220.0);
    let uri = song.uri().to_string();
    // A local file queues only on this computer's player (#1002).
    let queueable = app.can_queue(&uri);
    let only: Arc<[PlayableItem]> = Arc::new([song.clone()]);
    menu.item_enabled(
        Icon::SkipForward,
        gettext(locale, "Play next"),
        app.queue_locally_reorderable() && queueable,
        Pick::PlayNext(Arc::clone(&only)),
    );
    menu.item_enabled(
        Icon::ListEnd,
        gettext(locale, "Add to queue"),
        queueable,
        Action::AddToQueue {
            uri: uri.clone(),
            label: song.name().to_string(),
        },
    );
    // Only a song the user queued, and only on this computer's queue: the
    // context's rows play themselves, and no other queue can be rewritten.
    if let (Some(RowContext::Queue), Some(index)) = (context, index)
        && app.can_remove_from_queue(index)
    {
        menu.item(
            Icon::Minus,
            gettext(locale, "Remove from queue"),
            Action::RemoveFromQueue {
                rows: vec![(index, uri.clone())],
            },
        );
    }
    // The timer pauses what plays now, so only that item's menu offers it.
    if app.current_track_uri().as_deref() == Some(uri.as_str()) {
        menu.entries.push(sleep_timer(app));
    }
    if song.is_track() {
        let (icon, text) = if app.is_saved(&uri).unwrap_or(false) {
            (
                Icon::HeartFilled,
                gettext(locale, "Remove from Liked Songs"),
            )
        } else {
            (Icon::Heart, gettext(locale, "Save to Liked Songs"))
        };
        menu.item(icon, text, Action::ToggleSaved(uri.clone()));
        menu.entries.push(Entry::AddToPlaylist(only));
    } else {
        menu.item(
            Icon::Bookmark,
            gettext(locale, "Save episode"),
            Action::ToggleSaved(uri.clone()),
        );
    }
    playlist_items(&mut menu, app, song, context, index, position);
    menu.separator();
    let details = match song {
        PlayableItem::Track(track) => {
            track_links(&mut menu, app, track);
            copy_details(app, track)
        }
        PlayableItem::Episode(episode) => {
            if let Some(show) = &episode.show {
                menu.item(
                    Icon::Mic,
                    gettext(locale, "Go to podcast"),
                    Action::Open(Page::Show(show.id.clone())),
                );
            }
            None
        }
    };
    menu.separator();
    link_items(&mut menu, app, &uri, details);
    menu
}

/// What a song's menu offers for the playlist it is listed in.
fn playlist_items(
    menu: &mut Menu,
    app: &App,
    song: &PlayableItem,
    context: Option<&RowContext>,
    index: Option<usize>,
    position: Option<u32>,
) {
    let locale = app.locale;
    let uri = song.uri();
    // Removal names the row's song and position, so it stays available on
    // a sorted or filtered view. Moves are positional, so they stay on the unsorted
    // context only, where screen positions match server positions.
    let editable = match context {
        Some(RowContext::Context {
            editable_playlist: Some((playlist_id, _)),
            ..
        }) => Some((playlist_id, true)),
        Some(RowContext::View {
            editable_playlist: Some((playlist_id, _)),
            ..
        }) => Some((playlist_id, false)),
        _ => None,
    };
    if let Some((playlist_id, can_move)) = editable {
        if can_move && let Some(index) = index {
            if index > 0 {
                menu.item(
                    Icon::ChevronUp,
                    gettext(locale, "Move up"),
                    Action::MoveInPlaylist {
                        playlist_id: playlist_id.clone(),
                        rows: vec![index as u32],
                        to: index as u32 - 1,
                    },
                );
            }
            menu.item(
                Icon::ChevronDown,
                gettext(locale, "Move down"),
                Action::MoveInPlaylist {
                    playlist_id: playlist_id.clone(),
                    rows: vec![index as u32],
                    to: index as u32 + 2,
                },
            );
        }
        menu.item(
            Icon::Minus,
            gettext(locale, "Remove from this playlist"),
            Action::RemoveFromPlaylist {
                playlist_id: playlist_id.clone(),
                uris: vec![uri.to_string()],
                positions: position.into_iter().collect(),
            },
        );
    }
    // Spotify's own mixes hide a song for this listener without removing
    // it from anyone's copy (#779).
    let hide_in = match context {
        Some(RowContext::Context { uri, .. }) => Some(uri),
        Some(RowContext::View { context_uri, .. }) => Some(context_uri),
        _ => None,
    }
    .filter(|playlist| song.is_track() && app.can_hide_in(playlist));
    if let Some(playlist_uri) = hide_in {
        let hidden = app.hidden_in(playlist_uri, uri);
        let (icon, text) = if hidden {
            (Icon::Eye, gettext(locale, "Show in this playlist"))
        } else {
            (Icon::EyeOff, gettext(locale, "Hide in this playlist"))
        };
        menu.item(
            icon,
            text,
            Action::SetHiddenInPlaylist {
                playlist_uri: playlist_uri.clone(),
                track_uri: uri.to_string(),
                hidden: !hidden,
            },
        );
    }
}

/// Where a song's menu leads: its radio, its artists and its album.
fn track_links(menu: &mut Menu, app: &App, track: &Track) {
    let locale = app.locale;
    menu.item(
        Icon::Radio,
        gettext(locale, "Go to song radio"),
        Action::OpenSongRadio {
            uri: track.uri.clone(),
            track: Box::new(track.clone()),
        },
    );
    let artists: Vec<(&str, &String)> = track
        .artists
        .iter()
        .filter_map(|artist| Some((artist.name.as_str(), artist.id.as_ref()?)))
        .collect();
    let go_to_artist = gettext(locale, "Go to artist");
    match artists.as_slice() {
        [] => {}
        [(_, id)] => menu.item(
            Icon::User,
            go_to_artist,
            Action::Open(Page::Artist((*id).clone())),
        ),
        artists => menu.entries.push(Entry::Submenu(Submenu {
            label: go_to_artist.into_owned(),
            icon: Some(Icon::User),
            min_width: Some(200.0),
            max_width: None,
            entries: artists
                .iter()
                .map(|(name, id)| {
                    item(
                        Some(Icon::User),
                        (*name).to_string(),
                        true,
                        Action::Open(Page::Artist((*id).clone())),
                    )
                })
                .collect(),
        })),
    }
    if let Some(album) = &track.album
        && !album.id.is_empty()
    {
        menu.item(
            Icon::Disc,
            gettext(locale, "Go to album"),
            Action::Open(Page::Album(album.id.clone())),
        );
    }
}

/// "Copy details": a song's title, its artists, or both.
fn copy_details(app: &App, track: &Track) -> Option<Entry> {
    let locale = app.locale;
    let artists = track.artist_names();
    let has_title = !track.name.is_empty();
    let has_artists = !artists.is_empty();
    let mut entries = Vec::new();
    let mut copy = |label: std::borrow::Cow<'_, str>, text: String| {
        entries.push(item(None, label.into_owned(), true, Action::CopyText(text)));
    };
    if has_title {
        copy(gettext(locale, "Song title"), track.name.clone());
    }
    if has_artists {
        copy(gettext(locale, "Artist"), artists.clone());
    }
    if has_title && has_artists {
        copy(
            gettext(locale, "Artist and song title"),
            format!("{artists} - {}", track.name),
        );
    }
    (!entries.is_empty()).then(|| {
        Entry::Submenu(Submenu {
            label: gettext(locale, "Copy details").into_owned(),
            icon: Some(Icon::Copy),
            min_width: Some(200.0),
            max_width: Some(MAX_WIDTH),
            entries,
        })
    })
}

/// The menu of an album, an artist, a show or a playlist. `owned_playlist` is
/// the playlist when the user can edit its details.
pub fn collection(app: &App, uri: &str, name: &str, owned_playlist: Option<&Playlist>) -> Menu {
    let locale = app.locale;
    let mut menu = Menu::new(200.0);
    let kind = util::uri_kind(uri).unwrap_or("");
    menu.item(
        Icon::Play,
        gettext(locale, "Play"),
        Action::PlayContext {
            uri: uri.to_string(),
            offset_uri: None,
            offset_index: None,
        },
    );
    if kind != "artist" {
        menu.item(
            Icon::Shuffle,
            gettext(locale, "Shuffle play"),
            Action::ShufflePlay(uri.to_string()),
        );
    }
    if kind == "album" {
        menu.item(
            Icon::ListEnd,
            gettext(locale, "Add to queue"),
            Action::AddToQueue {
                uri: uri.to_string(),
                label: name.to_string(),
            },
        );
    }
    if let Some(playlist) = owned_playlist {
        menu.item(
            Icon::Pencil,
            gettext(locale, "Edit details"),
            Action::ShowDialog(Dialog::EditPlaylist {
                cover: Default::default(),
                id: playlist.id.clone(),
                name: playlist.name.clone(),
                description: playlist
                    .description
                    .as_deref()
                    .map(util::strip_html)
                    .unwrap_or_default(),
                public: playlist.public,
            }),
        );
        menu.item(
            Icon::Trash,
            gettext(locale, "Delete"),
            Action::ShowDialog(Dialog::ConfirmDeletePlaylist {
                id: playlist.id.clone(),
                name: playlist.name.clone(),
                owned: true,
            }),
        );
    } else {
        let saved = app.is_saved(uri).unwrap_or(false);
        let (icon, text) = match (kind, saved) {
            ("artist", true) => (Icon::CircleX, pgettext(locale, "artist", "Unfollow")),
            ("artist", false) => (Icon::CirclePlus, pgettext(locale, "artist", "Follow")),
            (_, true) => (Icon::CircleX, gettext(locale, "Remove from Your Library")),
            (_, false) => (Icon::CirclePlus, gettext(locale, "Add to Your Library")),
        };
        menu.item(icon, text, Action::ToggleSaved(uri.to_string()));
    }
    menu.separator();
    let radio = match kind {
        "playlist" => Some(gettext(locale, "Go to playlist radio")),
        "album" => Some(gettext(locale, "Go to album radio")),
        "artist" => Some(gettext(locale, "Go to artist radio")),
        _ => None,
    };
    if let Some(label) = radio
        && util::station_uri(uri).is_some()
    {
        menu.item(
            Icon::Radio,
            label,
            Action::Open(Page::Radio(uri.to_string())),
        );
    }
    link_items(&mut menu, app, uri, None);
    menu
}

/// [`collection`] for a playlist, which its owner can edit and delete.
pub fn playlist(app: &App, playlist: &Playlist) -> Menu {
    let owned = app.user_id().is_some_and(|id| playlist.owned_by(id));
    collection(
        app,
        &playlist.uri,
        &playlist.name,
        owned.then_some(playlist),
    )
}

/// Pins a library entry, or takes its pin out.
pub fn pin_item(menu: &mut Menu, app: &App, key: &str) {
    let mut pins = app.settings.library_pins();
    let pinned = pins.iter().any(|held| held == key);
    let (icon, label) = if pinned {
        (Icon::PinOff, gettext(app.locale, "Unpin"))
    } else {
        (Icon::Pin, gettext(app.locale, "Pin to top"))
    };
    if pinned {
        pins.retain(|held| held != key);
    } else {
        pins.push(key.to_string());
    }
    menu.item(
        icon,
        label,
        Action::ArrangeLibrary {
            pinned: pins,
            playlist_order: None,
        },
    );
}

/// A page's **Refresh** item, which reloads it from Spotify. It reads
/// **Refreshing…** and is disabled while the page is loading.
pub fn refresh_item(menu: &mut Menu, app: &App, page: &Page, loading: bool) {
    let label = if loading {
        gettext(app.locale, "Refreshing…")
    } else {
        gettext(app.locale, "Refresh")
    };
    menu.item_enabled(Icon::Refresh, label, !loading, Action::Reload(page.clone()));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The menu can be open for minutes before a time is chosen from it.
    #[test]
    fn the_sleep_timer_counts_from_the_choice() {
        let pick = Pick::SleepIn(5);
        std::thread::sleep(Duration::from_millis(20));
        let before = Instant::now();
        let Some(Action::SetSleepTimer(Some(SleepTimer::At(at)))) = pick.action(Rect::ZERO) else {
            panic!("a timer");
        };
        assert!(at >= before + Duration::from_secs(5 * 60));
    }

    #[test]
    fn a_long_name_is_cut_by_characters() {
        assert_eq!(shorten("Short".into()), "Short");
        let exact = "é".repeat(LONGEST_LABEL);
        assert_eq!(shorten(exact.clone()), exact);
        assert_eq!(shorten(format!("{exact}é")), format!("{exact}…"));
    }
}
