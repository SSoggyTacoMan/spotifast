//! Smart Shuffle: shuffle that mixes in songs like these.
//!
//! Playlists and Liked Songs get Spotify's own suggestions, which the playing
//! device mixes in (`spotify_suggestions`). For anything else this takes songs
//! from the radio Spotify gives for what is playing and queues one after every
//! second song, skipping songs that are liked, hidden or played lately. One is queued at a
//! time, so it is always seen, marked, before it plays, and can be removed
//! like any queued song.

use std::collections::VecDeque;

use super::*;

/// Songs of the music itself between two suggestions.
const GAP: u32 = 2;
/// How many played songs a suggestion must not repeat.
const HEARD: usize = 200;
/// After this long without an answer the radio is asked again.
const PATIENCE: Duration = Duration::from_secs(45);

struct AskedRadio {
    seed: String,
    /// The confirmed playback owner this radio request belongs to.
    target: Target,
    at: Instant,
    /// Whether a response is still expected; cleared once answered while
    /// keeping `at` so `PATIENCE` prevents tight retry loops.
    waiting: bool,
}

pub(super) struct SmartShuffle {
    pub(super) on: bool,
    /// The playlist, album, artist or Liked Songs the suggestions are for.
    context: Option<String>,
    pool: VecDeque<Track>,
    /// The seed whose radio was asked for, for which device, and when.
    asked: Option<AskedRadio>,
    /// Say so if the radio fails: the listener has only just turned this on.
    announce_failure: bool,
    since: u32,
    /// The waiting suggestion's `manual_queue` index and URI, then the playing
    /// one's URI.
    queued: Option<(usize, String)>,
    /// Set when playback consumes the exact waiting suggestion entry, so
    /// `smart_song_started` promotes it instead of another copy of that URI.
    consumed: Option<String>,
    playing: Option<String>,
    heard: VecDeque<(String, String)>,
    /// Suggestions the listener took out, kept until Spotifast closes.
    dismissed: Vec<(String, String)>,
    /// Spotify's own suggestions, where it has them.
    pub(super) spotify: spotify_suggestions::FromSpotify,
}

impl SmartShuffle {
    pub(super) fn restored(on: bool) -> Self {
        Self {
            on,
            context: None,
            pool: VecDeque::new(),
            asked: None,
            announce_failure: false,
            since: GAP,
            queued: None,
            consumed: None,
            playing: None,
            heard: VecDeque::new(),
            dismissed: Vec::new(),
            spotify: Default::default(),
        }
    }

    /// Whether `uri` waits in the queue as a suggestion rather than as the
    /// listener's own song.
    pub(super) fn queued(&self, uri: &str) -> bool {
        self.queued
            .as_ref()
            .is_some_and(|(_, queued)| queued == uri)
    }

    /// Whether `manual_queue[index]` is the waiting suggestion.
    pub(super) fn queued_at(&self, index: usize, uri: &str) -> bool {
        self.queued
            .as_ref()
            .is_some_and(|(at, queued)| *at == index && queued == uri)
    }

    /// The row in `queue.queue` that corresponds to the waiting suggestion,
    /// preserving any listener-owned copies of the same URI.
    pub(super) fn queued_row_in(&self, queue: &Queue, manual: &[String]) -> Option<usize> {
        let (at, uri) = self.queued.as_ref()?;
        if manual.get(*at).map(String::as_str) != Some(uri.as_str()) {
            return None;
        }
        let occurrence = manual[..*at].iter().filter(|queued| *queued == uri).count();
        let queued_len = App::end_of_queued_rows(&queue.queue, manual);
        queue.queue[..queued_len]
            .iter()
            .enumerate()
            .filter(|(_, item)| item.uri() == uri)
            .nth(occurrence)
            .map(|(row, _)| row)
    }

    pub(super) fn queue_cleared(&mut self) {
        self.queued = None;
        self.consumed = None;
    }

    pub(super) fn queue_inserted(&mut self, at: usize) {
        if let Some((index, _)) = &mut self.queued
            && *index >= at
        {
            *index += 1;
        }
    }

    pub(super) fn queue_moved(&mut self, from: usize, to: usize) {
        if let Some((index, _)) = &mut self.queued {
            if *index == from {
                *index = to;
            } else if from < *index && *index <= to {
                *index -= 1;
            } else if to <= *index && *index < from {
                *index += 1;
            }
        }
    }

    pub(super) fn queue_removed(&mut self, removed: usize) {
        let Some((mut index, uri)) = self.queued.take() else {
            return;
        };
        if index == removed {
            return;
        }
        if index > removed {
            index -= 1;
        }
        self.queued = Some((index, uri));
    }

    pub(super) fn note_consumed(&mut self, uri: String) {
        self.consumed = Some(uri);
    }

    /// The listener queued `uri` themselves: it is theirs now.
    pub(super) fn forget(&mut self, uri: &str) {
        if self.queued(uri) {
            self.queued = None;
        }
    }

    /// The song `uri` is in the listener's library: no suggestion any more.
    pub(super) fn accept(&mut self, uri: &str) {
        self.forget(uri);
        self.playing.take_if(|playing| playing == uri);
        self.spotify.accept(uri);
    }
}

/// One song under another id is still the same song to a listener.
fn song_key(name: &str, artist: Option<&str>) -> String {
    format!(
        "{}\n{}",
        name.to_lowercase(),
        artist.unwrap_or_default().to_lowercase()
    )
}

fn track_key(track: &Track) -> String {
    song_key(
        &track.name,
        track.artists.first().map(|artist| artist.name.as_str()),
    )
}

/// Whether music from `context` is a collection to mix suggestions into. A
/// radio or a mix by the DJ is suggestions already.
fn mixes(context: &str) -> bool {
    context.ends_with(":collection")
        || (util::station_uri(context).is_some() && !context.starts_with("spotify:track:"))
}

impl App {
    pub(super) fn shuffled(&self) -> bool {
        self.now_playing()
            .map_or(self.shuffle_wanted, |now| now.shuffle)
    }

    /// Whether shuffle is on and mixing in suggestions.
    pub fn smart_shuffle(&self) -> bool {
        (self.smart.on || self.smart_shuffled_elsewhere()) && self.shuffled()
    }

    /// Whether the song `uri` is here because Smart Shuffle suggested it.
    pub fn smart_suggestion(&self, uri: &str) -> bool {
        self.queued_suggestion(uri) || self.playing_suggestion(uri)
    }

    /// Whether the suggestion `uri` is the one waiting in the queue. A copy
    /// of the playing one there is the listener's own.
    pub fn queued_suggestion(&self, uri: &str) -> bool {
        self.smart.queued(uri) || self.smart.spotify.waits(uri)
    }

    /// Whether the queue row at `index` is the waiting suggestion. A copy
    /// the listener inserted for the same song is theirs.
    pub fn queued_suggestion_at(&self, index: usize, uri: &str) -> bool {
        let Some(queue) = self.queue.get() else {
            return false;
        };
        (self.smart.queued_row_in(queue, &self.manual_queue) == Some(index)
            && self.smart.queued(uri))
            || self.spotify_suggestion_at(index, uri)
    }

    /// The `queue.queue` row belonging to the waiting suggestion, if loaded.
    pub(super) fn smart_queued_queue_row(&self, queue: &Queue) -> Option<usize> {
        self.smart.queued_row_in(queue, &self.manual_queue)
    }

    /// The confirmed playback owner from which `now_playing_live` reads.
    fn confirmed_playback_target(&self) -> Option<Target> {
        if self.local.is_active() && self.local_transfer_sequence != Some(self.local.track_sequence)
        {
            return Some(Target::Local);
        }
        let remote = self.remote_fresh()?;
        let device_id = remote.state.device.as_ref()?.id.as_deref()?;
        if self.local_device_id.as_deref() == Some(device_id) {
            return None;
        }
        Some(Target::Remote(Some(device_id.to_owned())))
    }

    /// The confirmed playback owner when it also matches the command target
    /// and no transfer is in flight.
    fn smart_playback_target(&self) -> Option<Target> {
        if self.transferring_to.is_some() || self.local_transfer_sequence.is_some() {
            return None;
        }
        let owner = self.confirmed_playback_target()?;
        (owner == self.target()).then_some(owner)
    }

    /// Removes the waiting suggestion's `manual_queue` entry on sign-out
    /// without issuing playback commands, so it is never saved as a manual song.
    pub(super) fn retire_queued_suggestion(&mut self) {
        let Some((at, uri)) = self.smart.queued.take() else {
            return;
        };
        if self.manual_queue.get(at).map(String::as_str) == Some(uri.as_str()) {
            self.remove_manual_queue_row(at);
        }
    }

    /// On this computer, a waiting suggestion gives way so a song the listener
    /// queues afterwards plays first. Queuing the suggestion's own URI keeps
    /// it and transfers ownership in `show_queued_song`.
    pub(super) fn yield_to_listener(&mut self, uri: Option<&str>) {
        if !self.queue_locally_reorderable() {
            return;
        }
        if uri.is_some_and(|uri| self.smart.queued(uri)) {
            return;
        }
        self.drop_suggestion();
    }

    /// Whether the suggestion `uri` is the one playing.
    pub fn playing_suggestion(&self, uri: &str) -> bool {
        self.smart.playing.as_deref() == Some(uri) || self.smart.spotify.plays(uri)
    }

    /// The playlist a suggestion can go in, as id and name: the one it was
    /// made for, if the listener may add to it.
    pub fn suggestion_playlist(&self) -> Option<(String, String)> {
        let context = self.smart.context.as_deref()?;
        let id = context
            .starts_with("spotify:playlist:")
            .then(|| util::uri_id(context))??;
        let playlist = self
            .library_entry(id)
            .or_else(|| self.playlist_pages.get(id)?.playlist.get())
            .filter(|playlist| self.can_edit_playlist(playlist))?;
        Some((id.to_owned(), playlist.name.clone()))
    }

    /// Whether an answer from Spotify is awaited before `uri` can be kept.
    pub fn keeping_suggestion(&self, uri: &str) -> bool {
        self.playlist_busy || self.saved_writes.contains_key(uri)
    }

    /// The listener wants the suggestion `uri`: it goes in the playlist, or
    /// in Liked Songs. It stays a suggestion until Spotify has it there, so
    /// a refused or cancelled add can be tried again.
    pub(super) fn keep_suggestion(&mut self, uri: &str) {
        if !self.smart_suggestion(uri) || self.keeping_suggestion(uri) {
            return;
        }
        let Some((playlist_id, playlist_name)) = self.suggestion_playlist() else {
            self.actions.push(Action::SetSavedMany {
                uris: vec![uri.to_owned()],
                saved: true,
            });
            return;
        };
        let song = util::uri_id(uri)
            .and_then(|id| self.track_cache.get(id))
            .cloned()
            .map(PlayableItem::Track)
            .or_else(|| self.now_playing_item().filter(|item| item.uri() == uri))
            .or_else(|| {
                let queue = self.queue.get()?;
                queue.queue.iter().find(|item| item.uri() == uri).cloned()
            });
        if let Some(song) = song {
            self.actions.push(Action::AddToPlaylist {
                playlist_id,
                playlist_name,
                items: vec![song],
            });
        }
    }

    /// Spotify added `uris` to `playlist`. A suggestion among them that was
    /// made for it is a song like any other from here on.
    pub(crate) fn suggestions_added(&mut self, playlist: &str, uris: &[String]) {
        if self
            .suggestion_playlist()
            .is_some_and(|(id, _)| id == playlist)
        {
            for uri in uris {
                self.smart.accept(uri);
            }
        }
    }

    /// Whether the suggestion `uri` can be taken out: the playing one can be
    /// skipped anywhere, but another device's queue cannot be changed.
    pub fn can_dismiss_suggestion(&self, uri: &str) -> bool {
        self.playing_suggestion(uri)
            || (self.queued_suggestion(uri) && self.queue_locally_reorderable())
    }

    /// The listener does not want the suggestion `uri`: it leaves the queue,
    /// or is skipped, and is not suggested again.
    pub(super) fn dismiss_suggestion(&mut self, uri: &str) {
        if !self.can_dismiss_suggestion(uri) {
            return;
        }
        let key = util::uri_id(uri)
            .and_then(|id| self.track_cache.get(id))
            .or_else(|| {
                // The cache lets go of songs; the queue still has this one.
                let queue = self.queue.get()?;
                queue.queue.iter().find_map(|item| match item {
                    PlayableItem::Track(track) if track.uri == uri => Some(track),
                    _ => None,
                })
            })
            .map(track_key)
            .unwrap_or_default();
        self.smart.dismissed.push((uri.to_owned(), key));
        if self.smart.queued(uri) {
            self.drop_suggestion();
        } else if self.smart.playing.as_deref() == Some(uri) {
            self.smart.playing = None;
            if self.now_playing().is_some_and(|now| now.uri == uri) {
                self.actions.push(Action::Next);
            }
        } else {
            self.dismiss_spotify_suggestion(uri);
        }
    }

    /// The first queued row as a waiting suggestion, and the playing song
    /// as one too when `playing`.
    #[cfg(feature = "demo")]
    pub(crate) fn demo_smart_shuffle(&mut self, playing: bool) {
        self.smart.context = Some("spotify:playlist:pl1".into());
        if playing {
            self.smart.playing = self.now_playing().map(|now| now.uri);
        }
        self.shuffle_wanted = true;
        self.local.shuffle = true;
        self.smart.on = true;
        let first = self
            .queue
            .get()
            .and_then(|queue| queue.queue.first())
            .map(|item| item.uri().to_owned());
        self.smart.queued = first.clone().map(|uri| (0, uri));
        self.manual_queue = first.into_iter().collect();
    }

    /// Off, shuffle, Smart Shuffle, off. Without the playback session there
    /// are no radios to take suggestions from, so that step is left out.
    pub(super) fn cycle_shuffle(&mut self) {
        if !self.shuffled() {
            self.set_shuffle(true);
        } else if !self.smart.on && self.local_ready {
            self.smart = SmartShuffle {
                heard: std::mem::take(&mut self.smart.heard),
                dismissed: std::mem::take(&mut self.smart.dismissed),
                spotify: std::mem::take(&mut self.smart.spotify),
                announce_failure: true,
                ..SmartShuffle::restored(true)
            };
            self.session_dirty = true;
            self.follow_smart_context();
            if self.ask_spotify_for_suggestions() {
                self.toast(gettext(
                    self.locale,
                    "Smart Shuffle is on. Spotify mixes in songs that fit.",
                ));
            } else {
                self.radio_takes_over();
            }
        } else {
            self.set_shuffle(false);
        }
    }

    /// Suggestions come from the radio where Spotify has none of its own.
    pub(super) fn radio_takes_over(&mut self) {
        self.toast(gettext(
            self.locale,
            "Smart Shuffle is on. Every third song is a suggestion from Spotify's radio.",
        ));
        self.suggest();
    }

    pub(super) fn stop_smart_shuffle(&mut self) {
        if self.smart.on {
            self.drop_suggestion();
            self.forget_spotify_suggestions();
            self.smart = SmartShuffle {
                heard: std::mem::take(&mut self.smart.heard),
                dismissed: std::mem::take(&mut self.smart.dismissed),
                spotify: std::mem::take(&mut self.smart.spotify),
                ..SmartShuffle::restored(false)
            };
            self.session_dirty = true;
        }
    }

    /// Takes a suggestion that has not played out of the queue. Another
    /// device's queue cannot be changed, so there it stays.
    fn drop_suggestion(&mut self) {
        let Some((at, uri)) = self.smart.queued.clone() else {
            return;
        };
        if !self.queue_locally_reorderable() {
            self.smart.queued = None;
            return;
        }
        let shown = self
            .queue
            .get()
            .and_then(|queue| self.smart.queued_row_in(queue, &self.manual_queue));
        self.smart.queued = None;
        if self.manual_queue.get(at).map(String::as_str) != Some(uri.as_str()) {
            return;
        }
        match shown {
            Some(row) => self.remove_from_queue(vec![(row, uri)]),
            None => {
                self.remove_manual_queue_row(at);
                self.resync_local_queue();
            }
        }
    }

    /// A song has started: count it, and queue the next suggestion if due.
    pub(super) fn smart_song_started(&mut self, now: &NowPlaying) {
        let key = song_key(
            &now.title,
            now.artists.first().map(|artist| artist.name.as_str()),
        );
        self.smart.heard.push_back((now.uri.clone(), key));
        if self.smart.heard.len() > HEARD {
            self.smart.heard.pop_front();
        }
        self.smart.playing = None;
        if self.smart.consumed.take().as_deref() == Some(now.uri.as_str()) {
            self.smart.playing = Some(now.uri.clone());
            return;
        }
        if self.smart_shuffle() {
            self.follow_smart_context();
            self.smart.since = self.smart.since.saturating_add(1);
            self.suggest();
        }
    }

    /// Suggestions belong to the music they were asked for.
    fn follow_smart_context(&mut self) {
        if self.smart_playback_target().is_none() {
            return;
        }
        let context = self
            .playing_context_uri()
            .map(std::borrow::Cow::into_owned)
            .filter(|context| mixes(context));
        if self.smart.context != context {
            self.drop_suggestion();
            self.smart.context = context;
            self.smart.pool.clear();
            self.smart.asked = None;
        }
    }

    /// A `Contains` response settled: drop failed lookups so we neither queue
    /// unverified songs nor retry in a loop, then resume selection on success.
    pub(super) fn smart_contains_finished(&mut self, uris: &[String], ok: bool) {
        if !ok {
            self.smart.pool.retain(|track| !uris.contains(&track.uri));
        }
        if !self.smart.pool.is_empty() {
            self.suggest();
        }
    }

    /// Queues the next suggestion when one is due, or asks for more.
    fn suggest(&mut self) {
        // The listener's own queued songs come first, undisturbed, and the
        // observation and queue write must belong to the same confirmed device.
        let Some(owner) = self.smart_playback_target() else {
            return;
        };
        if self
            .smart
            .asked
            .as_ref()
            .is_some_and(|asked| asked.target != owner)
        {
            self.smart.pool.clear();
            self.smart.asked = None;
        }
        if !self.smart_shuffle()
            || self.spotify_suggests()
            || self.smart.since < GAP
            || !self.manual_queue.is_empty()
            || self
                .now_playing_live()
                .is_none_or(|now| now.is_episode || now.repeat == RepeatMode::Track)
        {
            return;
        }
        let Some(context) = self.smart.context.clone() else {
            return;
        };
        while let Some(track) = self.smart.pool.pop_front() {
            if self.already_known(&context, &track) || !self.can_queue(&track.uri) {
                continue;
            }
            if !track.uri.starts_with("spotify:local") && !self.saved.contains_key(&track.uri) {
                let uri = track.uri.clone();
                self.smart.pool.push_front(track);
                if !self.saved_pending.contains(&uri) {
                    self.request_contains(vec![uri]);
                }
                return;
            }
            if let Some(id) = &track.id {
                self.track_cache
                    .entry(id.clone())
                    .or_insert_with(|| track.clone());
            }
            self.smart.since = 0;
            self.smart.asked = None;
            let at = self.manual_queue.len();
            self.queue_one(track.uri.clone(), track.name.clone(), false);
            if self.manual_queue.get(at).map(String::as_str) == Some(track.uri.as_str()) {
                self.smart.queued = Some((at, track.uri));
            }
            return;
        }
        self.ask_for_suggestions(&context, owner);
    }

    fn already_known(&self, context: &str, track: &Track) -> bool {
        let uri = track.uri.as_str();
        let key = track_key(track);
        let same = |other: &Track| other.uri == uri || track_key(other) == key;
        let id = util::uri_id(context).unwrap_or_default();
        track.is_playable == Some(false)
            || self.saved.get(uri) == Some(&true)
            || self
                .smart
                .heard
                .iter()
                .chain(&self.smart.dismissed)
                .any(|(heard, name)| heard == uri || *name == key)
            || self
                .home
                .recently_played
                .get()
                .is_some_and(|played| played.iter().any(|play| same(&play.track)))
            || self
                .hidden_songs
                .get(id)
                .is_some_and(|hidden| hidden.contains(uri))
            || self.playlist_pages.get(id).is_some_and(|page| {
                page.items.items.iter().any(
                    |row| matches!(row.playable(), Some(PlayableItem::Track(other)) if same(other)),
                )
            })
            || self
                .album_pages
                .get(id)
                .is_some_and(|page| page.tracks.items.iter().any(same))
            || self.queue.get().is_some_and(|queue| {
                queue
                    .queue
                    .iter()
                    .any(|item| matches!(item, PlayableItem::Track(other) if same(other)))
            })
    }

    /// Liked Songs has no radio, so its suggestions follow the playing song.
    fn ask_for_suggestions(&mut self, context: &str, owner: Target) {
        if self
            .smart
            .asked
            .as_ref()
            .is_some_and(|asked| asked.at.elapsed() < PATIENCE)
        {
            return;
        }
        let seed = if util::station_uri(context).is_some() {
            Some(context.to_owned())
        } else {
            self.current_track_uri()
                .filter(|uri| util::station_uri(uri).is_some())
        };
        let Some(seed) = seed else {
            return;
        };
        self.smart.asked = Some(AskedRadio {
            seed: seed.clone(),
            target: owner,
            at: Instant::now(),
            waiting: true,
        });
        // An open radio page waiting for the same songs shares its answer,
        // and its request must keep the generation it is known by.
        let page_waits = self
            .radio_pages
            .get(&seed)
            .is_some_and(|page| page.refreshing || matches!(page.songs, Loadable::Loading));
        if !page_waits {
            self.load_generation = self.load_generation.wrapping_add(1);
            self.backend.send(Command::Radio {
                seed,
                generation: self.load_generation,
            });
        }
    }

    pub(super) fn receive_suggestions(&mut self, seed: &str, result: &Result<Vec<Track>, String>) {
        let Some(asked) = self.smart.asked.as_mut() else {
            return;
        };
        if !asked.waiting || asked.seed != seed {
            return;
        }
        let asked_target = asked.target.clone();
        asked.waiting = false;
        let announce = std::mem::take(&mut self.smart.announce_failure);
        if self.confirmed_playback_target().as_ref() != Some(&asked_target) {
            self.smart.asked = None;
            self.smart.pool.clear();
            return;
        }
        match result {
            Ok(songs) => {
                self.smart.pool = songs.iter().cloned().collect();
                self.request_contains(songs.iter().map(|track| track.uri.clone()).collect());
                self.suggest();
            }
            // Asked again once `PATIENCE` is over and another song starts.
            Err(_) if announce => self.toast_error(gettext(
                self.locale,
                "Smart Shuffle found no suggestions for this music. Shuffle stays on.",
            )),
            Err(_) => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CONTEXT: &str = "spotify:playlist:37i9dQZF1DX0XUsuxWHRQd";

    fn uri(name: &str) -> String {
        format!("spotify:track:{name}")
    }

    fn song(name: &str) -> Track {
        Track {
            id: Some(name.into()),
            uri: uri(name),
            name: format!("Song {name}"),
            ..Default::default()
        }
    }

    fn start(app: &mut App, name: &str) {
        app.local.track = Some(crate::player::LocalTrack {
            uri: uri(name),
            title: format!("Song {name}"),
            ..Default::default()
        });
        app.on_now_playing_changed();
    }

    /// A shuffled playlist playing here, with Smart Shuffle just turned on.
    fn mixing() -> App {
        let mut app = super::super::tests::headless_app();
        app.backend.set_offline(true);
        app.auth = AuthStatus::Connected {
            username: "alice".into(),
        };
        app.local_ready = true;
        app.local.playback = Playback::Playing;
        app.assumed_context = Some(AssumedContext {
            uri: CONTEXT.into(),
            shuffle: Some(true),
            at: Instant::now(),
        });
        start(&mut app, "one");
        app.cycle_shuffle();
        assert!(app.local.shuffle && !app.smart_shuffle());
        app.cycle_shuffle();
        assert!(app.smart_shuffle());
        app
    }

    fn answer(app: &mut App, names: &[&str]) {
        for name in names {
            app.saved.entry(uri(name)).or_insert(false);
        }
        let songs = names.iter().map(|name| song(name)).collect();
        app.receive_suggestions(CONTEXT, &Ok(songs));
    }

    #[test]
    fn a_suggestion_follows_every_second_song() {
        let mut app = mixing();
        answer(&mut app, &["p1", "p2", "p3"]);
        assert_eq!(app.manual_queue, [uri("p1")], "the first comes at once");
        assert!(app.smart_suggestion(&uri("p1")));
        start(&mut app, "p1");
        assert!(app.manual_queue.is_empty());
        assert!(app.smart_suggestion(&uri("p1")), "marked while it plays");
        start(&mut app, "two");
        assert!(!app.smart_suggestion(&uri("p1")));
        assert!(app.manual_queue.is_empty(), "one song between");
        start(&mut app, "three");
        assert_eq!(app.manual_queue, [uri("p2")]);
    }

    #[test]
    fn a_dismissed_suggestion_leaves_and_does_not_come_back() {
        let mut app = mixing();
        answer(&mut app, &["p1", "p2"]);
        app.dismiss_suggestion(&uri("p1"));
        assert!(app.manual_queue.is_empty() && !app.smart_suggestion(&uri("p1")));
        start(&mut app, "two");
        start(&mut app, "three");
        assert_eq!(app.manual_queue, [uri("p2")]);
        // While it plays, dismissing it skips it.
        start(&mut app, "p2");
        app.actions.clear();
        app.dismiss_suggestion(&uri("p2"));
        assert!(matches!(app.actions.as_slice(), [Action::Next]));
        assert!(!app.smart_suggestion(&uri("p2")));
        app.smart.heard.clear();
        app.smart.since = GAP;
        app.suggest();
        answer(&mut app, &["p1", "p2", "p3"]);
        assert_eq!(app.manual_queue, [uri("p3")]);
        // The listener's own songs are not suggestions to dismiss.
        app.actions.clear();
        app.dismiss_suggestion(&uri("three"));
        assert!(app.actions.is_empty());
    }

    #[test]
    fn a_suggestion_on_another_device_stays() {
        let mut app = mixing();
        answer(&mut app, &["p1"]);
        app.local.playback = Playback::Stopped;
        assert!(!app.queue_locally_reorderable());
        app.dismiss_suggestion(&uri("p1"));
        assert!(app.queued_suggestion(&uri("p1")), "still marked");
    }

    #[test]
    fn a_copy_of_the_playing_suggestion_is_the_listeners_own() {
        let mut app = mixing();
        answer(&mut app, &["p1"]);
        assert!(app.queued_suggestion(&uri("p1")) && !app.playing_suggestion(&uri("p1")));
        start(&mut app, "p1");
        app.queue_one(uri("p1"), "Song p1".into(), false);
        assert!(app.playing_suggestion(&uri("p1")));
        assert!(!app.queued_suggestion(&uri("p1")));
    }

    #[test]
    fn a_kept_suggestion_joins_the_playlist_or_liked_songs() {
        let mut app = mixing();
        answer(&mut app, &["p1"]);
        app.actions.clear();
        app.keep_suggestion(&uri("p1"));
        // Someone else's playlist takes no songs.
        assert!(matches!(
            app.actions.as_slice(),
            [Action::SetSavedMany { uris, saved: true }] if *uris == [uri("p1")]
        ));
        assert!(app.queued_suggestion(&uri("p1")), "until Spotify has it");
        let saved = |result: Result<(), crate::api::client::ApiError>| ApiResponse::SavedChanged {
            uris: vec![uri("p1")],
            saved: true,
            done: usize::from(result.is_ok()),
            result,
        };
        let refused = || crate::api::client::ApiError::Status {
            status: 403,
            message: "no".into(),
        };
        app.handle_api(saved(Err(refused())));
        assert!(app.queued_suggestion(&uri("p1")), "to be tried again");
        app.handle_api(saved(Ok(())));
        assert_eq!(app.manual_queue, [uri("p1")], "it still plays");
        assert!(!app.smart_suggestion(&uri("p1")), "as the listener's own");

        app.smart.queued = Some((0, uri("p1")));
        app.user = Some(crate::api::models::User {
            id: "alice".into(),
            ..Default::default()
        });
        app.library.playlists = Loadable::Loaded(vec![Playlist {
            id: util::uri_id(CONTEXT).unwrap().into(),
            name: "Mine".into(),
            owner: crate::api::models::Owner {
                id: Some("alice".into()),
                ..Default::default()
            },
            ..Default::default()
        }]);
        app.actions.clear();
        app.keep_suggestion(&uri("p1"));
        assert!(matches!(
            app.actions.as_slice(),
            [Action::AddToPlaylist { playlist_name, items, .. }]
                if playlist_name == "Mine" && items[0].uri() == uri("p1")
        ));
        // Only this song's own add settles it, and only once it is in.
        let changed = |added: &[&str], result| ApiResponse::PlaylistItemsChanged {
            id: util::uri_id(CONTEXT).unwrap().into(),
            added: added.iter().map(|name| uri(name)).collect(),
            message: String::new(),
            result,
        };
        app.handle_api(changed(&["other"], Ok(None)));
        app.handle_api(changed(&[], Ok(None)));
        app.handle_api(changed(&["p1"], Err(refused())));
        assert!(app.queued_suggestion(&uri("p1")));
        // A second press while the first is on its way does nothing.
        app.actions.clear();
        app.playlist_busy = true;
        app.keep_suggestion(&uri("p1"));
        assert!(app.actions.is_empty());
        app.handle_api(changed(&["p1"], Ok(None)));
        assert!(!app.queued_suggestion(&uri("p1")), "added for good");
    }

    #[test]
    fn known_songs_are_not_suggested() {
        let mut app = mixing();
        app.saved.insert(uri("liked"), true);
        app.hidden_songs.insert(
            util::uri_id(CONTEXT).unwrap().into(),
            HashSet::from([uri("hidden")]),
        );
        app.home.recently_played = Loadable::Loaded(vec![crate::api::models::PlayHistory {
            track: song("recent"),
            played_at: None,
            context: None,
        }]);
        let mut again = song("another-id");
        again.name = "song ONE".into();
        let mut songs: Vec<Track> = ["one", "liked", "hidden", "recent"].map(song).into();
        songs.extend([again, song("new")]);
        app.receive_suggestions(CONTEXT, &Ok(songs));
        assert!(app.manual_queue.is_empty(), "unknown saved status waits");
        app.handle_api(ApiResponse::Contains {
            uris: vec![uri("new")],
            result: Ok(vec![false]),
        });
        assert_eq!(app.manual_queue, [uri("new")]);
    }

    #[test]
    fn the_listeners_queue_comes_first() {
        let mut app = mixing();
        app.queue_one(uri("mine"), "Mine".into(), false);
        answer(&mut app, &["p1"]);
        assert_eq!(app.manual_queue, [uri("mine")]);
        assert!(!app.smart_suggestion(&uri("mine")));
    }

    #[test]
    fn turning_it_off_takes_the_suggestion_back_and_keeps_other_songs() {
        let mut app = mixing();
        answer(&mut app, &["p1"]);
        app.queue_one(uri("mine"), "Mine".into(), false);
        app.cycle_shuffle();
        assert!(!app.local.shuffle && !app.smart.on);
        assert_eq!(app.manual_queue, [uri("mine")]);
    }

    #[test]
    fn other_music_drops_the_old_suggestion() {
        let mut app = mixing();
        answer(&mut app, &["p1", "p2"]);
        app.assumed_context.as_mut().unwrap().uri = "spotify:album:4aawyAB9vmqN3uQ7FjRGTy".into();
        start(&mut app, "elsewhere");
        assert!(app.manual_queue.is_empty());
        answer(&mut app, &["late"]);
        assert!(app.manual_queue.is_empty(), "an answer for the old music");
    }

    #[test]
    fn without_the_playback_session_shuffle_only_turns_on_and_off() {
        let mut app = mixing();
        app.set_shuffle(false);
        app.local_ready = false;
        app.cycle_shuffle();
        app.cycle_shuffle();
        assert!(!app.smart.on && !app.shuffled());
    }

    #[test]
    fn only_collections_are_mixed_into() {
        assert!(mixes(CONTEXT));
        assert!(mixes("spotify:user:alice:collection"));
        assert!(!mixes("spotify:station:track:3JA9Jsuxr4xgHXEawAdCp4"));
        assert!(!mixes("spotify:track:3JA9Jsuxr4xgHXEawAdCp4"));
        assert!(!mixes(""));
    }

    #[test]
    fn unknown_saved_status_waits_for_contains_and_drops_failures() {
        let mut app = mixing();
        app.receive_suggestions(CONTEXT, &Ok(vec![song("p1"), song("p2")]));
        assert!(app.manual_queue.is_empty());
        assert!(app.saved_pending.contains(&uri("p1")));

        app.handle_api(ApiResponse::Contains {
            uris: vec![uri("p1"), uri("p2")],
            result: Ok(vec![true, false]),
        });
        assert_eq!(app.manual_queue, [uri("p2")]);
        assert!(app.queued_suggestion(&uri("p2")));

        // A failed lookup drops the candidate rather than queuing it unverified
        // or bypassing `PATIENCE`.
        let mut app = mixing();
        let before = app.smart.asked.as_ref().map(|asked| asked.at);
        app.receive_suggestions(CONTEXT, &Ok(vec![song("p1")]));
        assert!(app.manual_queue.is_empty());
        app.handle_api(ApiResponse::Contains {
            uris: vec![uri("p1")],
            result: Err(crate::api::ApiError::RateLimited),
        });
        assert!(app.manual_queue.is_empty());
        assert!(app.smart.pool.is_empty());
        assert_eq!(app.smart.asked.as_ref().map(|asked| asked.at), before);
    }

    #[test]
    fn empty_eligible_response_keeps_patience_wait() {
        let mut app = mixing();
        app.saved.insert(uri("liked"), true);
        let before = app.smart.asked.as_ref().map(|asked| asked.at);
        app.receive_suggestions(CONTEXT, &Ok(vec![song("liked")]));
        assert!(app.manual_queue.is_empty());
        let after = app.smart.asked.as_ref().expect("kept for retry delay");
        assert!(!after.waiting);
        assert_eq!(Some(after.at), before);
    }

    #[test]
    fn subsequently_queued_song_replaces_waiting_suggestion_locally() {
        let mut app = mixing();
        answer(&mut app, &["p1", "p2"]);
        assert_eq!(app.manual_queue, [uri("p1")]);
        app.queue_one(uri("mine"), "Mine".into(), false);
        assert_eq!(app.manual_queue, [uri("mine")]);
        assert!(!app.queued_suggestion(&uri("p1")));
    }

    #[test]
    fn positional_listener_copy_is_preserved_on_stop_and_save() {
        let mut app = mixing();
        app.queue = Loadable::Loaded(Queue {
            currently_playing: Some(PlayableItem::Track(song("one"))),
            queue: Vec::new(),
        });
        answer(&mut app, &["p1"]);
        assert_eq!(app.manual_queue, [uri("p1")]);
        for addition in &mut app.pending_queue_adds {
            addition.at = Instant::now() - Duration::from_secs(10);
        }
        let ctx = egui::Context::default();
        app.apply(
            Action::InsertInQueue {
                items: vec![
                    PlayableItem::Track(song("p1")),
                    PlayableItem::Track(song("b")),
                ],
                position: 0,
            },
            &ctx,
        );
        assert_eq!(app.manual_queue, [uri("p1"), uri("b"), uri("p1")]);
        assert!(!app.queued_suggestion_at(0, &uri("p1")));
        assert!(app.queued_suggestion_at(2, &uri("p1")));

        // Removing the suggestion drops index 2, keeping [listener p1, b].
        app.stop_smart_shuffle();
        assert_eq!(app.manual_queue, [uri("p1"), uri("b")]);
        let queue = app.queue.get().unwrap();
        assert_eq!(
            queue
                .queue
                .iter()
                .map(PlayableItem::uri)
                .collect::<Vec<_>>(),
            vec![uri("p1"), uri("b")]
        );
    }

    #[test]
    fn save_filters_only_the_suggestion_occurrence() {
        let mut app = mixing();
        app.queue = Loadable::Loaded(Queue {
            currently_playing: Some(PlayableItem::Track(song("one"))),
            queue: Vec::new(),
        });
        answer(&mut app, &["p1"]);
        for addition in &mut app.pending_queue_adds {
            addition.at = Instant::now() - Duration::from_secs(10);
        }
        let ctx = egui::Context::default();
        app.apply(
            Action::InsertInQueue {
                items: vec![
                    PlayableItem::Track(song("p1")),
                    PlayableItem::Track(song("b")),
                ],
                position: 0,
            },
            &ctx,
        );
        let kept_manual: Vec<String> = app
            .manual_queue
            .iter()
            .enumerate()
            .filter(|(index, uri)| !app.smart.queued_at(*index, uri))
            .map(|(_, uri)| uri.clone())
            .collect();
        assert_eq!(kept_manual, vec![uri("p1"), uri("b")]);
        let skip_row = app.smart_queued_queue_row(app.queue.get().unwrap());
        assert_eq!(skip_row, Some(2));
    }

    #[test]
    fn external_shuffle_off_stops_smart_shuffle_before_plain_toggle() {
        let mut app = mixing();
        app.shuffle_set_at = Some(Instant::now() - Duration::from_secs(10));
        let mut state = app.local.clone();
        state.shuffle = false;
        app.handle_local(state);
        assert!(!app.smart.on);
        app.set_shuffle(true);
        assert!(app.local.shuffle);
        assert!(!app.smart.on && !app.smart_shuffle());

        // Even if `smart.on` survived while shuffle is off, turning plain
        // Shuffle on clears Smart Shuffle.
        app.local.shuffle = false;
        app.shuffle_wanted = false;
        app.smart.on = true;
        app.set_shuffle(true);
        assert!(app.local.shuffle && !app.smart.on && !app.smart_shuffle());
    }

    #[test]
    fn remote_transfer_prevents_writing_device_a_radio_to_device_b() {
        let mut app = super::super::tests::headless_app();
        app.backend.set_offline(true);
        app.auth = AuthStatus::Connected {
            username: "alice".into(),
        };
        app.local_ready = true;
        app.local.playback = Playback::Stopped;
        app.remote = Some(RemoteSnapshot {
            state: crate::api::models::PlaybackState {
                device: Some(crate::api::models::Device {
                    id: Some("dev-a".into()),
                    name: "Device A".into(),
                    ..Default::default()
                }),
                is_playing: true,
                shuffle_state: true,
                context: Some(crate::api::models::Context {
                    uri: CONTEXT.into(),
                    kind: "playlist".into(),
                }),
                item: Some(PlayableItem::Track(song("one"))),
                ..Default::default()
            },
            received_at: Instant::now(),
        });
        app.smart.on = true;
        app.smart.context = Some(CONTEXT.into());
        app.ask_for_suggestions(CONTEXT, Target::Remote(Some("dev-a".into())));

        // Start transferring to device B before the radio reply arrives.
        app.transfer_remote("dev-b".into(), true);
        app.saved.insert(uri("p1"), false);
        app.receive_suggestions(CONTEXT, &Ok(vec![song("p1")]));
        assert!(app.manual_queue.is_empty());

        // Even after transfer failure leaves `selected_device` on B while the
        // live snapshot still reflects A, Smart Shuffle must not write to B.
        app.handle_api(ApiResponse::Transferred {
            device_id: "dev-b".into(),
            result: Err(crate::api::ApiError::RateLimited),
        });
        app.suggest();
        assert!(app.manual_queue.is_empty());
    }

    #[test]
    fn sign_out_retires_waiting_suggestion_from_manual_queue() {
        let mut app = mixing();
        answer(&mut app, &["p1"]);
        let ctx = egui::Context::default();
        app.apply(
            Action::InsertInQueue {
                items: vec![PlayableItem::Track(song("mine"))],
                position: 0,
            },
            &ctx,
        );
        assert_eq!(app.manual_queue, [uri("mine"), uri("p1")]);
        app.handle_auth(AuthStatus::SignedOut);
        assert_eq!(app.manual_queue, [uri("mine")]);
        assert!(!app.queued_suggestion(&uri("p1")));
        assert!(app.session_dirty);
    }
}
