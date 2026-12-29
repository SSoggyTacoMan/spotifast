//! Spotify's own Smart Shuffle, for playlists and Liked Songs.
//!
//! The playing device mixes the suggestions into the playlist itself and says
//! so in its Connect state, on this computer and on any other device. They are
//! rows of Next up, not queued songs. Where Spotify has none, for an album, an
//! artist, or a filtered or sorted list, `smart_shuffle` uses its radio.

use super::*;
use crate::player::Suggestions;

/// How long this computer's player may take to say that Spotify's suggestions
/// are on before the radio is used.
const ANSWER_TIME: Duration = Duration::from_secs(8);

/// What `smart_shuffle` keeps about Spotify's own suggestions.
#[derive(Default)]
pub(super) struct FromSpotify {
    /// What the playing device last said.
    said: Suggestions,
    /// When this computer's player was asked for them, until it answers.
    asked: Option<Instant>,
    /// Suggestions the listener added, which are songs like any other now.
    accepted: HashSet<String>,
    /// Suggestions taken out, for queue answers from before that.
    dismissed: HashSet<String>,
}

impl FromSpotify {
    pub(super) fn accept(&mut self, uri: &str) {
        if self.said.holds(uri) {
            self.accepted.insert(uri.to_owned());
        }
    }

    fn marked(&self, uri: &str) -> bool {
        self.said.on && !self.accepted.contains(uri)
    }

    pub(super) fn plays(&self, uri: &str) -> bool {
        self.marked(uri)
            && self
                .said
                .playing
                .as_ref()
                .is_some_and(|pick| pick.uri == uri)
    }

    pub(super) fn waits(&self, uri: &str) -> bool {
        self.marked(uri) && self.said.upcoming.iter().any(|pick| pick.uri == uri)
    }
}

/// Whether Spotify has suggestions for music from `context`.
fn enhanceable(context: &str) -> bool {
    context.starts_with("spotify:playlist:")
        || context == "spotify:collection:tracks"
        || (context.starts_with("spotify:user:") && context.ends_with(":collection"))
}

impl App {
    /// Whether the playing device mixes Spotify's suggestions in, or is about
    /// to, so none are needed from the radio.
    pub(super) fn spotify_suggests(&self) -> bool {
        let spotify = &self.smart.spotify;
        spotify.said.on
            || spotify
                .asked
                .is_some_and(|asked| asked.elapsed() < ANSWER_TIME)
    }

    /// Another device has Spotify's Smart Shuffle on, whatever this app's own
    /// choice is.
    pub(super) fn smart_shuffled_elsewhere(&self) -> bool {
        self.smart.spotify.said.on && !matches!(self.target(), Target::Local)
    }

    /// Whether the queue row at `index` is a suggestion of Spotify's. The songs
    /// queued by hand above Next up are the listener's own.
    pub(super) fn spotify_suggestion_at(&self, index: usize, uri: &str) -> bool {
        self.smart.spotify.waits(uri) && index >= self.queued_rows_len()
    }

    /// A shuffled playlist that starts here while Smart Shuffle is on has
    /// Spotify's suggestions from the start.
    pub(super) fn load_with_suggestions(&mut self, load: &mut LoadSpec) {
        load.smart_shuffle = self.smart.on
            && load.shuffle == Some(true)
            && load.context_uri.as_deref().is_some_and(enhanceable);
        self.smart.spotify.asked = load.smart_shuffle.then(Instant::now);
    }

    /// Asks this computer's player to mix Spotify's suggestions into what it
    /// plays. Answers whether that can be done.
    pub(super) fn ask_spotify_for_suggestions(&mut self) -> bool {
        // The player's own word for it: a sorted or filtered playlist plays
        // as a plain list, which has none.
        let can = matches!(self.target(), Target::Local)
            && self.local.is_active()
            && enhanceable(&self.smart.spotify.said.context);
        if can {
            self.smart.spotify.asked = Some(Instant::now());
            self.backend.player(PlayerCommand::SmartShuffle(true));
        }
        can
    }

    /// The listener turned Smart Shuffle off: its suggestions leave the queue
    /// at once, and the player follows with the shuffle change.
    pub(super) fn forget_spotify_suggestions(&mut self) {
        let queued = self.queued_rows_len();
        let spotify = &mut self.smart.spotify;
        spotify.asked = None;
        if !std::mem::take(&mut spotify.said.on) {
            return;
        }
        let picks = std::mem::take(&mut spotify.said.upcoming);
        if let Loadable::Loaded(queue) = &mut self.queue {
            let mut index = 0;
            queue.queue.retain(|item| {
                let own = index < queued || !picks.iter().any(|pick| pick.uri == item.uri());
                index += 1;
                own
            });
        }
    }

    /// The listener does not want Spotify's suggestion `uri`.
    pub(super) fn dismiss_spotify_suggestion(&mut self, uri: &str) {
        let said = &mut self.smart.spotify.said;
        let playing = said.playing.take_if(|pick| pick.uri == uri);
        let skip = playing.is_some();
        let pick = playing.or_else(|| {
            let waiting = said.upcoming.iter().position(|pick| pick.uri == uri)?;
            Some(said.upcoming.remove(waiting))
        });
        let Some(pick) = pick else {
            return;
        };
        if matches!(self.target(), Target::Local) {
            self.backend
                .player(PlayerCommand::DismissSuggestion(pick.uid));
        }
        if skip {
            self.actions.push(Action::Next);
            return;
        }
        self.smart.spotify.dismissed.insert(pick.uri);
        let queued = self.queued_rows_len();
        if let Loadable::Loaded(queue) = &mut self.queue
            && let Some(row) =
                (queued..queue.queue.len()).find(|row| queue.queue[*row].uri() == uri)
        {
            queue.queue.remove(row);
        }
    }

    /// Spotify's queue answers can be from before a suggestion was taken out.
    pub(super) fn drop_dismissed_suggestions(&self, fetched: &mut Queue) {
        let dismissed = &self.smart.spotify.dismissed;
        if dismissed.is_empty() {
            return;
        }
        let queued = Self::end_of_queued_rows(&fetched.queue, &self.manual_queue);
        let mut index = 0;
        fetched.queue.retain(|item| {
            let kept = index < queued || !dismissed.contains(item.uri());
            index += 1;
            kept
        });
    }

    /// The playing device said what it suggests.
    pub(super) fn receive_spotify_suggestions(&mut self, now: Suggestions) {
        let spotify = &mut self.smart.spotify;
        let before = std::mem::replace(&mut spotify.said, now);
        let now = &spotify.said;
        if before.context != now.context {
            spotify.accepted.clear();
            spotify.dismissed.clear();
        }
        if before.mixed != now.mixed {
            self.queue_recheck_at = Some(Instant::now() + QUEUE_RECHECK);
        }
        if !matches!(self.target(), Target::Local) {
            return;
        }
        // An answer right after the listener's own choice can still be about
        // the one before it.
        let settled = self
            .shuffle_set_at
            .is_none_or(|at| at.elapsed() > Duration::from_secs(5));
        let spotify = &mut self.smart.spotify;
        if spotify.said.on {
            spotify.asked = None;
            if !self.smart.on && settled {
                // Turned on in another Spotify app.
                self.smart.on = true;
                self.shuffle_wanted = true;
                self.session_dirty = true;
            }
        } else if before.on && before.context == spotify.said.context && self.smart.on {
            if before.mixed {
                // Turned off in another Spotify app, which leaves shuffle on.
                if settled {
                    self.stop_smart_shuffle();
                }
            } else {
                // Spotify had none for this playlist.
                spotify.asked = None;
                self.radio_takes_over();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player::Suggestion;

    const PLAYLIST: &str = "spotify:playlist:37i9dQZF1DX0XUsuxWHRQd";

    fn uri(name: &str) -> String {
        format!("spotify:track:{name}")
    }

    fn song(name: &str) -> PlayableItem {
        PlayableItem::Track(Track {
            id: Some(name.into()),
            uri: uri(name),
            name: format!("Song {name}"),
            ..Default::default()
        })
    }

    fn said(on: bool, mixed: bool, playing: &str, upcoming: &[&str]) -> Suggestions {
        let pick = |name: &str| Suggestion {
            uri: uri(name),
            uid: format!("uid-{name}"),
        };
        Suggestions {
            context: PLAYLIST.into(),
            on,
            mixed,
            playing: (!playing.is_empty()).then(|| pick(playing)),
            upcoming: upcoming.iter().map(|name| pick(name)).collect(),
        }
    }

    fn rows(app: &App) -> Vec<String> {
        let queue = app.queue.get().unwrap();
        queue.queue.iter().map(|item| item.uri().into()).collect()
    }

    fn commands(app: &App) -> Vec<PlayerCommand> {
        app.backend.take_player_commands()
    }

    /// A shuffled playlist playing on this computer.
    fn shuffled() -> App {
        let mut app = super::super::tests::headless_app();
        app.backend.set_offline(true);
        app.auth = AuthStatus::Connected {
            username: "alice".into(),
        };
        app.local_ready = true;
        app.local.playback = Playback::Playing;
        app.local.track = Some(crate::player::LocalTrack {
            uri: uri("one"),
            ..Default::default()
        });
        app.assumed_context = Some(AssumedContext {
            uri: PLAYLIST.into(),
            shuffle: Some(true),
            at: Instant::now(),
        });
        app.queue = Loadable::Loaded(Queue {
            currently_playing: Some(song("one")),
            queue: ["two", "pick", "three"].map(song).into(),
        });
        app.receive_spotify_suggestions(said(false, false, "", &[]));
        app.set_shuffle(true);
        commands(&app);
        app
    }

    fn suggesting() -> App {
        let mut app = shuffled();
        app.cycle_shuffle();
        app.receive_spotify_suggestions(said(true, false, "", &[]));
        app.receive_spotify_suggestions(said(true, true, "", &["pick"]));
        commands(&app);
        app
    }

    fn long_ago(app: &mut App) {
        app.shuffle_set_at = Some(Instant::now() - Duration::from_secs(10));
    }

    #[test]
    fn a_playlist_gets_spotifys_own_suggestions() {
        let mut app = shuffled();
        app.cycle_shuffle();
        assert!(app.smart_shuffle(), "at once");
        assert_eq!(commands(&app), [PlayerCommand::SmartShuffle(true)]);
        app.receive_spotify_suggestions(said(true, true, "", &["pick"]));
        assert!(app.queued_suggestion_at(1, &uri("pick")));
        assert!(!app.queued_suggestion_at(0, &uri("two")));
        assert!(app.manual_queue.is_empty(), "not queued by hand");
        app.receive_spotify_suggestions(said(true, true, "pick", &[]));
        assert!(app.playing_suggestion(&uri("pick")));
    }

    #[test]
    fn a_plain_list_and_an_album_use_the_radio() {
        for context in ["spotify:web-api", "spotify:album:4aawyAB9vmqN3uQ7FjRGTy"] {
            let mut app = shuffled();
            app.smart.spotify.said.context = context.into();
            app.cycle_shuffle();
            assert!(app.smart_shuffle() && !app.spotify_suggests());
            assert!(commands(&app).is_empty(), "{context}");
        }
    }

    #[test]
    fn the_radio_takes_over_when_spotify_has_none() {
        let mut app = shuffled();
        app.cycle_shuffle();
        assert!(app.spotify_suggests());
        app.receive_spotify_suggestions(said(true, false, "", &[]));
        app.receive_spotify_suggestions(said(false, false, "", &[]));
        assert!(app.smart_shuffle() && !app.spotify_suggests());
    }

    #[test]
    fn a_queued_copy_of_a_suggestion_is_the_listeners() {
        let mut app = suggesting();
        app.manual_queue = vec![uri("pick")];
        app.queue = Loadable::Loaded(Queue {
            currently_playing: Some(song("one")),
            queue: ["pick", "two", "pick"].map(song).into(),
        });
        assert!(!app.queued_suggestion_at(0, &uri("pick")));
        assert!(app.queued_suggestion_at(2, &uri("pick")));
        app.dismiss_suggestion(&uri("pick"));
        assert_eq!(rows(&app), [uri("pick"), uri("two")]);
        assert_eq!(app.manual_queue, [uri("pick")]);
    }

    #[test]
    fn a_dismissed_suggestion_leaves_for_good() {
        let mut app = suggesting();
        assert!(app.can_dismiss_suggestion(&uri("pick")));
        app.dismiss_suggestion(&uri("pick"));
        assert_eq!(rows(&app), [uri("two"), uri("three")]);
        assert_eq!(
            commands(&app),
            [PlayerCommand::DismissSuggestion("uid-pick".into())]
        );
        let mut late = Queue {
            currently_playing: Some(song("one")),
            queue: ["two", "pick", "three"].map(song).into(),
        };
        app.drop_dismissed_suggestions(&mut late);
        assert_eq!(late.queue.len(), 2, "an answer from before it");

        // While it plays, it is skipped as well.
        let mut app = suggesting();
        app.receive_spotify_suggestions(said(true, true, "pick", &[]));
        app.actions.clear();
        app.dismiss_suggestion(&uri("pick"));
        assert!(matches!(app.actions.as_slice(), [Action::Next]));
        assert!(!app.smart_suggestion(&uri("pick")));
    }

    #[test]
    fn an_added_suggestion_is_a_song_like_any_other() {
        let mut app = suggesting();
        app.smart.accept(&uri("pick"));
        assert!(!app.smart_suggestion(&uri("pick")));
        app.receive_spotify_suggestions(said(true, true, "pick", &[]));
        assert!(!app.playing_suggestion(&uri("pick")));
    }

    #[test]
    fn turning_it_off_takes_the_suggestions_out_at_once() {
        let mut app = suggesting();
        app.cycle_shuffle();
        assert!(!app.smart_shuffle() && !app.local.shuffle);
        assert_eq!(rows(&app), [uri("two"), uri("three")]);
        assert_eq!(commands(&app), [PlayerCommand::Shuffle(false)]);
        // A last answer from before that does not turn it on again.
        app.receive_spotify_suggestions(said(true, true, "", &["pick"]));
        assert!(!app.smart.on);
    }

    #[test]
    fn another_spotify_app_turns_it_on_and_off() {
        let mut app = shuffled();
        long_ago(&mut app);
        app.receive_spotify_suggestions(said(true, true, "", &["pick"]));
        assert!(app.smart_shuffle() && app.session_dirty);
        app.receive_spotify_suggestions(said(false, false, "", &[]));
        assert!(!app.smart_shuffle() && app.shuffled(), "shuffle stays on");
    }

    #[test]
    fn a_play_here_asks_for_suggestions_with_the_load() {
        let mut app = shuffled();
        let load = |app: &mut App, context: &str, shuffle| {
            let mut load = LoadSpec {
                context_uri: Some(context.into()),
                shuffle,
                ..Default::default()
            };
            app.load_with_suggestions(&mut load);
            assert_eq!(app.spotify_suggests(), load.smart_shuffle);
            load.smart_shuffle
        };
        assert!(!load(&mut app, PLAYLIST, Some(true)), "plain shuffle");
        app.smart.on = true;
        assert!(load(&mut app, PLAYLIST, Some(true)));
        assert!(load(&mut app, "spotify:user:alice:collection", Some(true)));
        assert!(!load(&mut app, PLAYLIST, None));
        let album = "spotify:album:4aawyAB9vmqN3uQ7FjRGTy";
        assert!(!load(&mut app, album, Some(true)), "the radio's");
    }
}
