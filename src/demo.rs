//! Sample data for screenshots and headless rendering tests.
//!
//! Nothing here talks to Spotify: the backend is switched offline, the
//! session is marked connected, and every page is filled with plausible
//! content. Cover art is generated locally (see [`crate::images::demo_art_url`])
//! so the artwork pipeline (disk cache, decode, accent colour) is exercised
//! without touching the network.

use std::time::Instant;

use jiff::{SignedDuration, Timestamp};

use crate::api::models::{
    Album, Artist, ArtistRef, Context, Copyright, Device, Episode, Followers, Image, Owner,
    Page as ApiPage, PlayHistory, PlayableItem, PlaybackState, Playlist, PlaylistItem, Queue,
    ResumePoint, SavedAlbum, SavedEpisode, SavedShow, SavedTrack, SearchResults, Show, Track,
    TrackCount, User,
};
use crate::app::{App, RemoteSnapshot};
use crate::backend::AuthStatus;
use crate::model::*;

fn image(seed: u32) -> Vec<Image> {
    [(640u32, 640u32), (300, 300), (64, 64)]
        .into_iter()
        .map(|(width, height)| Image {
            url: crate::images::demo_art_url(seed, width),
            width: Some(width),
            height: Some(height),
        })
        .collect()
}

const ARTISTS: &[&str] = &[
    "Bonobo",
    "Khruangbin",
    "Nils Frahm",
    "Little Simz",
    "Floating Points",
    "Jon Hopkins",
    "Sault",
    "Four Tet",
];

const ALBUMS: &[(&str, usize, &str)] = &[
    ("Fragments", 0, "2022"),
    ("Mordechai", 1, "2020"),
    ("All Melody", 2, "2018"),
    ("Sometimes I Might Be Introvert", 3, "2021"),
    ("Promises", 4, "2021"),
    ("Immunity", 5, "2013"),
    ("Untitled (Black Is)", 6, "2020"),
    ("There Is Love in You", 7, "2010"),
];

const TRACKS: &[&str] = &[
    "Rosewood",
    "Otomo",
    "Shadows",
    "Tides",
    "Elysian",
    "Closer",
    "Counterpart",
    "Sapien",
    "From You",
    "Day by Day",
    "Age of Phase",
    "Polyghost",
    "Time Moves Slow",
    "August 10",
    "So Rare",
    "Fugue",
    "Encores",
    "Sunlight",
    "My Friend the Forest",
    "Kaleidoscope",
];

/// A real track with a Spotify Canvas, for demo shots of the moving
/// background and the cover player.
#[cfg(feature = "demo")]
const CANVAS_TRACK: &str = "4LRPiXqCikLlN15c3yImP7";

/// Invented Hebrew and Arabic titles for `--demo-show rtl`: whole lines,
/// lines mixed with English, numbers, brackets, and punctuation.
#[cfg(feature = "demo")]
const RTL_TRACKS: &[(&str, &str, &str)] = &[
    ("שיר ישן (גרסה חיה)", "להקת הים", "גלים, 2024"),
    ("Song 12 שיר ישן, part 3", "Kasia & נועה", "Sessions: חלק ב"),
    ("غيوم في السماء (Live) 2024", "فرقة الغيوم", "السماء"),
    ("ليل طويل، الجزء الأول", "نور", "رحلة 7"),
    ("Tel Aviv Nights: לילות, חלק 2", "Sam & דנה", "Nights"),
    ("مدينة [Remix]", "فرقة الغيوم", "Remixes: مدينة"),
];

fn demo_added_at(index: usize, now: Timestamp) -> String {
    let age = match index {
        0 => SignedDuration::from_secs(30),
        1 => SignedDuration::from_mins(5),
        2 => SignedDuration::from_hours(3),
        3 => SignedDuration::from_hours(2 * 24),
        4 => SignedDuration::from_hours(2 * 7 * 24),
        _ => SignedDuration::from_hours((35 + index as i64) * 24),
    };
    (now - age).to_string()
}

const PLAYLISTS: &[&str] = &[
    "Discover Weekly",
    "Late night focus",
    "Sunday morning",
    "Running 2026",
    "Release Radar",
    "Berlin nights",
    "Dinner party",
    "Deep work",
    "Road trip",
    "Kitchen jams",
];

const TOP_MIXES: &[(&str, &str)] = &[
    ("Downtempo Mix", "Bonobo, Khruangbin and Floating Points"),
    ("Nils Frahm Mix", "Nils Frahm, Jon Hopkins and Four Tet"),
    ("Electronic Mix", "Four Tet, Floating Points and Bonobo"),
    ("Chill Mix", "Khruangbin, Sault and Nils Frahm"),
    ("Hip Hop Mix", "Little Simz, Sault and Khruangbin"),
    ("2010s Mix", "Jon Hopkins, Bonobo and Four Tet"),
];

fn artist_ref(index: usize) -> ArtistRef {
    ArtistRef {
        id: Some(format!("art{index}")),
        name: ARTISTS[index % ARTISTS.len()].to_string(),
        uri: Some(format!("spotify:artist:art{index}")),
    }
}

fn artist(index: usize) -> Artist {
    Artist {
        id: format!("art{index}"),
        name: ARTISTS[index % ARTISTS.len()].to_string(),
        uri: format!("spotify:artist:art{index}"),
        images: image(100 + index as u32),
        genres: vec!["electronic".into(), "downtempo".into(), "ambient".into()],
        followers: Some(Followers {
            total: 1_284_930 + index as u64 * 10_431,
        }),
        popularity: Some(70),
        ..Artist::default()
    }
}

fn album(index: usize) -> Album {
    let (name, artist_index, year) = ALBUMS[index % ALBUMS.len()];
    Album {
        id: format!("alb{index}"),
        name: name.to_string(),
        uri: format!("spotify:album:alb{index}"),
        album_type: Some(if index % 4 == 3 {
            "single".into()
        } else {
            "album".into()
        }),
        total_tracks: Some(12),
        images: image(200 + index as u32),
        artists: vec![artist_ref(artist_index)],
        release_date: Some(match index {
            1 => year.to_string(), // known only to the year
            _ => format!("{year}-03-1{}", index % 9),
        }),
        label: Some("Ninja Tune".into()),
        copyrights: vec![Copyright {
            text: format!("{year} Ninja Tune"),
            kind: "C".into(),
        }],
        ..Album::default()
    }
}

fn track(index: usize) -> Track {
    let album_index = index % ALBUMS.len();
    let mut album = album(album_index);
    album.tracks = None;
    Track {
        id: Some(format!("trk{index}")),
        name: TRACKS[index % TRACKS.len()].to_string(),
        uri: format!("spotify:track:trk{index}"),
        duration_ms: 180_000 + (index as u32 * 37_000) % 240_000,
        explicit: index % 7 == 3,
        artists: vec![artist_ref(album_index)],
        album: Some(album),
        track_number: Some((index % 12) as u32 + 1),
        disc_number: Some(1),
        popularity: Some(60 + (index % 40) as u8),
        ..Track::default()
    }
}

fn playlist(index: usize) -> Playlist {
    let name = PLAYLISTS[index % PLAYLISTS.len()];
    let spotify_owned = matches!(name, "Discover Weekly" | "Release Radar");
    Playlist {
        id: format!("pl{index}"),
        name: name.to_string(),
        uri: format!("spotify:playlist:pl{index}"),
        description: Some(if spotify_owned {
            "Your weekly mixtape of fresh music. Enjoy new music and deep cuts picked for you. Updates every Monday.".into()
        } else {
            String::new()
        }),
        images: image(300 + index as u32),
        owner: Owner {
            id: Some(if spotify_owned {
                "spotify".into()
            } else {
                "demo".into()
            }),
            display_name: Some(if spotify_owned {
                "Spotify".into()
            } else {
                "Carmine".into()
            }),
            uri: None,
        },
        public: Some(index.is_multiple_of(2)),
        collaborative: false,
        snapshot_id: Some("snap".into()),
        tracks: Some(TrackCount {
            total: 30 + index as u32 * 7,
        }),
        followers: Some(Followers {
            total: if spotify_owned {
                1_845_680
            } else {
                12_345 + index as u64
            },
        }),
        ..Playlist::default()
    }
}

fn top_mix(index: usize) -> Playlist {
    let (name, artists) = TOP_MIXES[index % TOP_MIXES.len()];
    Playlist {
        id: format!("mix{index}"),
        name: name.to_string(),
        uri: format!("spotify:playlist:mix{index}"),
        description: Some(artists.to_string()),
        images: image(600 + index as u32),
        owner: Owner {
            id: Some("spotify".into()),
            display_name: Some("Spotify".into()),
            uri: None,
        },
        tracks: Some(TrackCount { total: 50 }),
        ..Playlist::default()
    }
}

fn episode(index: usize, show_index: usize) -> Episode {
    Episode {
        id: format!("ep{show_index}_{index}"),
        name: format!("Episode {}: {}", 120 - index, TRACKS[(index * 3) % TRACKS.len()]),
        uri: format!("spotify:episode:ep{show_index}_{index}"),
        duration_ms: 2_400_000 + (index as u32 * 311_000) % 2_000_000,
        description: "A conversation about how software gets made, why some tools feel fast, and what we can learn from the people who build them. Recorded live.".into(),
        images: image(400 + index as u32),
        release_date: Some(format!("2026-0{}-{:02}", 1 + index % 8, 1 + index % 27)),
        resume_point: Some(ResumePoint {
            fully_played: index.is_multiple_of(5),
            resume_position_ms: if index % 3 == 1 { 600_000 } else { 0 },
        }),
        show: Some(show(show_index)),
        ..Episode::default()
    }
}

fn show(index: usize) -> Show {
    Show {
        id: format!("sh{index}"),
        name: ["Rework", "Song Exploder", "The Rest Is History", "Darknet Diaries"][index % 4].into(),
        uri: format!("spotify:show:sh{index}"),
        publisher: ["37signals", "Hrishikesh Hirway", "Goalhanger", "Jack Rhysider"][index % 4].into(),
        description: "A podcast about a better way to work and run your business. Hosted by the founders of 37signals.".into(),
        images: image(500 + index as u32),
        total_episodes: Some(84),
        ..Show::default()
    }
}

fn page<T>(items: Vec<T>) -> ApiPage<T> {
    let total = items.len() as u32;
    ApiPage {
        items,
        total,
        limit: total,
        offset: 0,
        next: None,
    }
}

#[cfg(feature = "demo")]
const DEMO_LOCAL_FOUND: &str = "spotify:local:Demo+Artist:Home+Recordings:Kitchen+Demo:184";
#[cfg(feature = "demo")]
const DEMO_LOCAL_MISSING: &str = "spotify:local:Demo+Artist:Home+Recordings:Lost+Take:203";

/// Makes the third and fifth rows of `playlist:pl1` local files.
#[cfg(feature = "demo")]
fn demo_local_rows(app: &mut App) {
    let Some(page) = app.playlist_pages.get_mut("pl1") else {
        return;
    };
    for (row, uri, title, ms) in [
        (2, DEMO_LOCAL_FOUND, "Kitchen Demo", 184_000),
        (4, DEMO_LOCAL_MISSING, "Lost Take", 203_000),
    ] {
        if let Some(item) = page.items.items.get_mut(row) {
            item.is_local = true;
            item.item = Some(PlayableItem::Track(Track {
                uri: uri.into(),
                name: title.into(),
                is_local: true,
                duration_ms: ms,
                artists: vec![crate::api::models::ArtistRef {
                    name: "Demo Artist".into(),
                    ..Default::default()
                }],
                album: Some(crate::api::models::Album {
                    name: "Home Recordings".into(),
                    ..Default::default()
                }),
                ..Default::default()
            }));
        }
    }
    page.items.revision = page.items.revision.wrapping_add(1);
}

/// Populates the offline app with cards for screenshots and UI tests.
pub fn populate(app: &mut App) {
    app.soloist_onboarding = crate::settings::SoloistOnboarding::Complete;
    app.backend.set_offline(true);
    app.offline = true;
    // A demo never reads the real login registration; it shows it off.
    app.autostart = Some(fastframe_autostart::State::Off);
    app.auth = AuthStatus::Connected {
        username: "demo".into(),
    };
    app.local_device_id = Some("local-demo".into());
    app.local_ready = true;
    app.local_playback = crate::backend::LocalPlayback::Ready {
        device_id: "local-demo".into(),
    };
    app.user = Some(User {
        id: "demo".into(),
        display_name: Some("Carmine".into()),
        images: image(1),
        product: Some("premium".into()),
        country: Some("DE".into()),
        uri: Some("spotify:user:demo".into()),
    });

    let playlists: Vec<Playlist> = (0..PLAYLISTS.len()).map(playlist).collect();
    for playlist in &playlists {
        app.saved.insert(playlist.uri.clone(), true);
    }
    app.library.playlists = Loadable::Loaded(playlists.clone());

    let tracks: Vec<Track> = (0..40).map(track).collect();
    for (index, track) in tracks.iter().enumerate() {
        app.saved.insert(track.uri.clone(), index % 3 == 0);
    }

    // Playlist page.
    let mut playlist_page = PlaylistPage {
        playlist: Loadable::Loaded(playlists[1].clone()),
        ..PlaylistPage::default()
    };
    let demo_now = Timestamp::now();
    playlist_page.items.absorb(
        0,
        page(
            tracks
                .iter()
                .enumerate()
                .map(|(index, track)| PlaylistItem {
                    // The first rows deliberately cover each relative-date
                    // unit; the rest remain absolute dates.
                    added_at: Some(demo_added_at(index, demo_now)),
                    is_local: false,
                    // Use multiple contributors so Added By and the byline render.
                    added_by: Some(crate::api::models::UserRef {
                        id: Some(if index % 3 == 1 { "kasia" } else { "sam" }.into()),
                    }),
                    item: Some(PlayableItem::Track(track.clone())),
                    track: None,
                })
                .collect(),
        ),
    );
    playlist_page.contributors.insert("kasia".into());
    playlist_page.contributors.insert("sam".into());
    app.playlist_pages.insert("pl1".into(), playlist_page);
    app.user_names.insert("kasia".into(), Some("Kasia".into()));
    app.user_names.insert("sam".into(), Some("Sam".into()));
    // One contributor has a picture and the other does not, so the Added by
    // column shows both treatments.
    app.user_images.insert(
        "kasia".into(),
        Some(image(701).first().map(|image| image.url.clone()).unwrap()),
    );
    // The playlist owner's picture, as the profile view would answer.
    app.user_images.insert(
        "demo".into(),
        Some(image(1).first().map(|image| image.url.clone()).unwrap()),
    );
    let mut discover_page = PlaylistPage {
        playlist: Loadable::Loaded(playlists[0].clone()),
        ..PlaylistPage::default()
    };
    discover_page.items.absorb(
        0,
        page(
            tracks
                .iter()
                .rev()
                .take(30)
                .map(|track| PlaylistItem {
                    added_at: Some("2026-08-24T05:00:00Z".into()),
                    is_local: false,
                    added_by: None,
                    item: Some(PlayableItem::Track(track.clone())),
                    track: None,
                })
                .collect(),
        ),
    );
    app.playlist_pages.insert("pl0".into(), discover_page);
    // Two songs hidden in Discover Weekly, greyed out and skipped.
    app.hidden_songs.insert(
        playlists[0].uri.clone(),
        tracks
            .iter()
            .rev()
            .skip(2)
            .step_by(5)
            .take(2)
            .map(|track| track.uri.clone())
            .collect(),
    );
    app.hidden_songs_revision += 1;

    // Album page.
    let mut album_page = AlbumPage {
        album: Loadable::Loaded(album(0)),
        ..AlbumPage::default()
    };
    album_page
        .tracks
        .absorb(0, page(tracks.iter().take(12).cloned().collect()));
    app.album_pages.insert("alb0".into(), album_page);
    app.saved.insert("spotify:album:alb0".into(), true);

    // Artist page.
    let mut artist_page = ArtistPage {
        artist: Loadable::Loaded(artist(0)),
        top_tracks: Loadable::Loaded(tracks.iter().take(10).cloned().collect()),
        related: Loadable::Loaded((1..8).map(artist).collect()),
        ..ArtistPage::default()
    };
    let mut albums = PagedList::default();
    albums.absorb(0, page((0..8).map(album).collect()));
    artist_page
        .albums
        .insert(DiscographyFilter::All.groups().to_string(), albums);
    app.artist_pages.insert("art0".into(), artist_page);
    app.saved.insert("spotify:artist:art0".into(), true);

    // Play counts for the album's songs and the artist's popular ones.
    for (index, track) in tracks.iter().take(12).enumerate() {
        let plays = 1_348_772_019 / (index as u64 * 3 + 1) + index as u64 * 7_919;
        app.play_counts.insert(track.uri.clone(), plays);
    }
    for uri in [album(0).uri, artist(0).uri] {
        app.play_count_reads
            .insert(uri, crate::app::PlayCountRead::Answered);
    }

    // Show page.
    let mut show_page = ShowPage {
        show: Loadable::Loaded(show(0)),
        ..ShowPage::default()
    };
    show_page
        .episodes
        .absorb(0, page((0..15).map(|index| episode(index, 0)).collect()));
    app.show_pages.insert("sh0".into(), show_page);
    // Two episodes only the podcast's subscribers can play (#1361), locked.
    for index in [2, 6] {
        app.subscriber_only_episodes.insert(episode(index, 0).uri);
    }
    // And one on Home's podcast shelf.
    app.subscriber_only_episodes.insert(episode(3, 1).uri);

    // Radio pages, for a song and for a playlist. A song radio starts with
    // the song it is based on; a playlist radio has no song seed.
    for (seed, songs) in [
        ("spotify:track:trk0", tracks[..30].to_vec()),
        ("spotify:playlist:pl1", tracks[8..38].to_vec()),
    ] {
        app.radio_pages.insert(
            seed.into(),
            RadioPage {
                songs: Loadable::Loaded(songs),
                ..RadioPage::default()
            },
        );
    }

    // Library.
    app.library.liked.absorb(
        0,
        page(
            tracks
                .iter()
                .filter(|track| app.saved.get(&track.uri) == Some(&true))
                .map(|track| SavedTrack {
                    added_at: Some("2026-06-12T08:30:00Z".into()),
                    track: track.clone(),
                })
                .collect(),
        ),
    );
    app.library.albums.absorb(
        0,
        page(
            (0..8)
                .map(|index| SavedAlbum {
                    added_at: None,
                    album: album(index),
                })
                .collect(),
        ),
    );
    app.library.artists.items = (0..8).map(artist).collect();
    app.library.artists.loaded_once = true;
    app.library.artists.complete = true;
    app.library.shows.absorb(
        0,
        page(
            (0..4)
                .map(|index| SavedShow {
                    added_at: None,
                    show: show(index),
                })
                .collect(),
        ),
    );
    app.library.episodes.absorb(
        0,
        page(
            (0..6)
                .map(|index| SavedEpisode {
                    added_at: None,
                    episode: episode(index, index % 4),
                })
                .collect(),
        ),
    );

    // Home.
    app.home.requested = true;
    app.home.loaded_at = Some(Instant::now());
    // Played from playlists, an album, Liked Songs, and on their own, as
    // Spotify's history reports them, for Home's quick-access tiles.
    let contexts = [
        Some("spotify:playlist:pl1".to_string()),
        Some("spotify:playlist:pl1".to_string()),
        None,
        Some("spotify:album:alb2".to_string()),
        Some("spotify:user:demo:collection".to_string()),
        Some("spotify:playlist:pl4".to_string()),
        None,
        Some("spotify:album:alb0".to_string()),
        Some("spotify:playlist:pl6".to_string()),
    ];
    app.home.recently_played = Loadable::Loaded(
        tracks
            .iter()
            .skip(5)
            .take(12)
            .enumerate()
            .map(|(index, track)| PlayHistory {
                track: track.clone(),
                played_at: Some("2026-08-26T21:12:00Z".into()),
                context: contexts.get(index).cloned().flatten().map(|uri| {
                    crate::api::models::Context {
                        kind: uri.split(':').nth(1).unwrap_or_default().to_string(),
                        uri,
                    }
                }),
            })
            .collect(),
    );
    // Recents tab (queue sidebar) – deduped, timestamped, paginated.
    let recents_now = Timestamp::now();
    app.recents.items = tracks
        .iter()
        .skip(2)
        .take(24)
        .enumerate()
        .map(|(index, track)| PlayHistory {
            track: track.clone(),
            played_at: Some(demo_added_at(index, recents_now)),
            context: None,
        })
        .collect();
    app.recents.loaded_once = true;
    app.recents.loading = false;
    app.recents.error = None;
    // Has more to load (before cursor of oldest item).
    let oldest = recents_now - SignedDuration::from_hours(48);
    // Cursor is unix millis; jiff Timestamp exposes seconds + nanos.
    let millis = oldest.as_second() * 1000 + i64::from(oldest.subsec_nanosecond() / 1_000_000);
    app.recents.after = Some(millis.to_string());
    app.recents.complete = false;
    // Podcast shelf: episodes to continue and new ones, dated from today so
    // the new ones stay new.
    let today = jiff::ZonedDateTime::now().date();
    app.home.podcasts = (0..4)
        .map(|show_index| {
            let episodes = (0..3)
                .map(|position| {
                    let mut episode = episode(show_index * 3 + position, show_index);
                    let age = (show_index * 4 + position * 7) as i64;
                    episode.release_date = today
                        .checked_sub(jiff::Span::new().days(age))
                        .ok()
                        .map(|date| date.to_string());
                    let started = match (show_index, position) {
                        (0, 0) => Some(1_200_000),
                        (1, 1) | (3, 1) => Some(900_000),
                        (1, 0) | (2, 0) => Some(0),
                        _ => None,
                    };
                    episode.resume_point = Some(ResumePoint {
                        fully_played: started.is_none(),
                        resume_position_ms: started.unwrap_or(0),
                    });
                    episode.show = None;
                    episode
                })
                .collect();
            (show(show_index), episodes)
        })
        .collect();
    app.home.podcasts_generation = app.home.generation;
    app.home.top_artists = Loadable::Loaded((0..8).map(artist).collect());
    let top_preview: Vec<_> = tracks.iter().skip(10).take(10).cloned().collect();
    let top_all: Vec<_> = tracks.iter().skip(10).cloned().collect();
    app.home.top_tracks = Loadable::Loaded(top_preview.clone());
    app.home.top_tracks_by_period = [
        Loadable::Loaded(top_preview.clone()),
        Loadable::Loaded(top_preview.clone()),
        Loadable::Loaded(top_preview),
    ];
    app.home.top_songs = Loadable::Loaded(top_all.clone());
    app.home.top_songs_by_period = [
        Loadable::Loaded(top_all.clone()),
        Loadable::Loaded(top_all.clone()),
        Loadable::Loaded(top_all),
    ];
    app.home.top_songs_complete = true;
    app.home.top_songs_by_period_complete = [true, true, true];
    app.home.recommendations = Loadable::Loaded(tracks.iter().skip(20).take(10).cloned().collect());
    app.home.made_for_you = Loadable::Loaded(playlists.iter().take(10).cloned().collect());
    app.home.top_mixes = Loadable::Loaded((0..TOP_MIXES.len()).map(top_mix).collect());
    // New releases: this autumn's records, newest first, and their songs.
    let releases: Vec<Album> = (0..8)
        .map(|index| {
            let mut release = album(index);
            release.release_date = Some(format!("2026-10-{:02}", 16 - index * 2));
            release
        })
        .collect();
    app.home.new_release_tracks = Loadable::Loaded(
        releases
            .iter()
            .enumerate()
            .flat_map(|(index, release)| {
                let songs = if release.is_single_release() { 1 } else { 3 };
                (0..songs).map(move |song| {
                    let mut track = track(index + song * ALBUMS.len());
                    track.album = Some(release.clone());
                    track.artists.clone_from(&release.artists);
                    track
                })
            })
            .collect(),
    );
    app.home.new_release_tracks_for = releases.iter().map(|release| release.uri.clone()).collect();
    app.home.new_releases = Loadable::Loaded(releases);

    // Search.
    app.search.query = "Bonobo".into();
    app.search.committed = "Bonobo".into();
    app.search.results = Loadable::Loaded(SearchResults {
        tracks: Some(page(tracks.iter().take(10).cloned().collect())),
        artists: Some(page((0..6).map(artist).collect())),
        albums: Some(page((0..6).map(album).collect())),
        playlists: Some(page(playlists.iter().take(6).cloned().collect())),
        shows: Some(page((0..4).map(show).collect())),
        episodes: Some(page((0..4).map(|index| episode(index, 1)).collect())),
    });
    app.settings.search_history = vec!["Khruangbin".into(), "ambient".into(), "Rework".into()];

    // Playback: a remote speaker is playing the second playlist.
    app.queue = Loadable::Loaded(Queue {
        currently_playing: Some(PlayableItem::Track(tracks[0].clone())),
        queue: tracks
            .iter()
            .skip(1)
            .take(12)
            .cloned()
            .map(PlayableItem::Track)
            .collect(),
    });
    app.devices = vec![
        Device {
            id: Some("local-demo".into()),
            name: "RustiSpot".into(),
            is_active: false,
            is_restricted: false,
            volume_percent: Some(70),
            supports_volume: Some(true),
            kind: "computer".into(),
        },
        Device {
            id: Some("remote1".into()),
            name: "Kitchen speaker".into(),
            is_active: true,
            is_restricted: false,
            volume_percent: Some(62),
            supports_volume: Some(true),
            kind: "speaker".into(),
        },
        Device {
            id: Some("remote2".into()),
            name: "Pixel 9".into(),
            is_active: false,
            is_restricted: false,
            volume_percent: Some(40),
            supports_volume: Some(true),
            kind: "smartphone".into(),
        },
    ];
    // Include an unsigned ZeroConf receiver in the device picker.
    app.receivers = vec![crate::zeroconf::Receiver {
        name: "House Spotify".into(),
        device_id: Some("house-speaker".into()),
        address: std::net::IpAddr::V4(std::net::Ipv4Addr::new(192, 168, 1, 42)),
        port: 5555,
        path: "/zc".into(),
        cast: false,
    }];
    app.remote = Some(RemoteSnapshot {
        state: PlaybackState {
            device: Some(app.devices[1].clone()),
            repeat_state: "off".into(),
            shuffle_state: true,
            context: Some(Context {
                uri: playlists[1].uri.clone(),
                kind: "playlist".into(),
            }),
            timestamp: 0,
            progress_ms: Some(83_000),
            is_playing: true,
            item: Some(PlayableItem::Track(tracks[0].clone())),
            currently_playing_type: Some("track".into()),
        },
        received_at: Instant::now(),
    });
    for track in &tracks {
        if let Some(id) = &track.id {
            app.track_cache.insert(id.clone(), track.clone());
        }
    }
}

#[cfg(feature = "demo")]
fn cast_devices(app: &mut App, connecting: bool) {
    app.show_devices = true;
    app.receivers.push(crate::zeroconf::Receiver {
        name: "Living room".into(),
        device_id: Some(crate::cast::device_id("Living room")),
        address: "192.168.1.43".parse().unwrap(),
        port: 8009,
        path: "/".into(),
        cast: true,
    });
    if connecting {
        app.activating_receiver = Some("Living room".into());
    }
}

#[cfg(any(test, feature = "demo"))]
/// Audio outputs as fastframe-audio lists them on Windows: WASAPI endpoint
/// ids, shown by name.
fn demo_outputs() -> Vec<fastframe_audio::DeviceInfo> {
    [
        ("Speakers (Realtek High Definition Audio)", "4d1c"),
        ("VoiceMeeter Input (VB-Audio VoiceMeeter VAIO)", "8a07"),
        (
            "VoiceMeeter Aux Input (VB-Audio VoiceMeeter AUX VAIO)",
            "8a08",
        ),
        ("LG TV (NVIDIA High Definition Audio)", "c3e2"),
    ]
    .into_iter()
    .enumerate()
    .map(|(index, (name, guid))| fastframe_audio::DeviceInfo {
        id: fastframe_audio::DeviceId::new(format!(
            "{{0.0.0.00000000}}.{{{guid}5f3e-9b1a-4c2d-8e7f-00000000000{index}}}"
        )),
        name: name.into(),
        is_default: index == 0,
    })
    .collect()
}

fn sonos_devices(app: &mut App, active: bool) {
    app.show_devices = true;
    app.receivers = vec![crate::zeroconf::Receiver {
        name: "Office".into(),
        device_id: Some("office".into()),
        address: "192.168.1.10".parse().unwrap(),
        port: 1400,
        path: "/spotifyzc".into(),
        cast: false,
    }];
    app.devices
        .retain(|device| device.id.as_deref() != Some("office"));
    if active {
        for device in &mut app.devices {
            device.is_active = false;
        }
        let device = Device {
            id: Some("office".into()),
            name: "Office".into(),
            is_active: true,
            is_restricted: true,
            volume_percent: Some(8),
            supports_volume: Some(true),
            kind: "speaker".into(),
        };
        if let Some(remote) = &mut app.remote {
            remote.state.device = Some(device.clone());
        }
        app.devices.push(device);
    }
}

/// Words to go with the sample track, timed so that the one being sung
/// sits mid-panel at the demo's playback position. Each word carries a stamp
/// of its own, so the demo fills the sung line the way timed lyrics do.
#[cfg(any(test, feature = "demo"))]
fn sample_lyrics() -> crate::lyrics::Lyrics {
    let lines = "[00:40.00] <00:40.00>Streetlights <00:40.38>blinking <00:40.76>down <00:41.14>the <00:41.52>river <00:41.90>road
[00:46.50] <00:46.50>Every <00:46.88>window <00:47.26>holding <00:47.64>someone's <00:48.02>evening
[00:53.00] <00:53.00>I <00:53.38>keep <00:53.76>the <00:54.14>radio <00:54.52>low <00:54.90>so <00:55.28>you <00:55.66>can <00:56.04>sleep
[00:59.50] <00:59.50>Counting <00:59.88>mile <01:00.26>markers <01:00.64>like <01:01.02>a <01:01.40>rosary
[01:06.00] <01:06.00>We <01:06.38>left <01:06.76>the <01:07.14>city <01:07.52>with <01:07.90>the <01:08.28>tank <01:08.66>half <01:09.04>full
[01:12.50] <01:12.50>And <01:12.88>a <01:13.26>map <01:13.64>that <01:14.02>only <01:14.40>shows <01:14.78>the <01:15.16>way <01:15.54>back
[01:19.00] <01:19.00>But <01:19.38>the <01:19.76>night <01:20.14>is <01:20.52>wide <01:20.90>and <01:21.28>the <01:21.66>road <01:22.04>is <01:22.42>long
[01:25.50] <01:25.50>And <01:25.88>there's <01:26.26>nowhere <01:26.64>I <01:27.02>would <01:27.40>rather <01:27.78>be
[01:32.00] <01:32.00>Coffee <01:32.38>going <01:32.76>cold <01:33.14>in <01:33.52>the <01:33.90>cup <01:34.28>holder
[01:38.50] <01:38.50>Your <01:38.88>hand <01:39.26>asleep <01:39.64>on <01:40.02>the <01:40.40>gear <01:40.78>stick
[01:45.00] <01:45.00>Somewhere <01:45.38>past <01:45.76>the <01:46.14>county <01:46.52>line
[01:51.50] <01:51.50>The <01:51.88>stars <01:52.26>come <01:52.64>out <01:53.02>to <01:53.40>see <01:53.78>us <01:54.16>through
[01:58.00] <01:58.00>Still <01:58.38>the <01:58.76>night <01:59.14>is <01:59.52>wide <01:59.90>and <02:00.28>the <02:00.66>road <02:01.04>is <02:01.42>long
[02:04.50] <02:04.50>And <02:04.88>there's <02:05.26>nowhere <02:05.64>I <02:06.02>would <02:06.40>rather <02:06.78>be
";
    crate::lyrics::Lyrics {
        lines: crate::lyrics::parse_lrc(lines),
        synced: true,
        instrumental: false,
        ..crate::lyrics::Lyrics::default()
    }
}

/// The same song with timing inside every line, as Spicy Lyrics answers,
/// and the community credit its terms require.
#[cfg(feature = "demo")]
fn word_sample_lyrics() -> crate::lyrics::Lyrics {
    let mut lyrics = sample_lyrics();
    let timing: Vec<u32> = lyrics.lines.iter().filter_map(|line| line.at_ms).collect();
    let texts: Vec<String> = lyrics.lines.iter().map(|line| line.text.clone()).collect();
    lyrics.lines = texts
        .iter()
        .enumerate()
        .map(|(index, text)| {
            let at = timing[index];
            let next = timing.get(index + 1).copied().unwrap_or(at + 6_500);
            demo_word_line(at, next, text)
        })
        .collect();
    lyrics.attribution = Some(crate::lyrics::Attribution {
        source: "spicy_lyrics".into(),
        uploader: Some(crate::lyrics::Credit {
            name: "night_driver".into(),
            url: None,
        }),
        maker: Some(crate::lyrics::Credit {
            name: "demo_sync".into(),
            url: None,
        }),
    });
    lyrics.song_writers = vec!["Demo Writer".into()];
    lyrics
}

/// The word-synced sample with a six-second instrumental break after the
/// line the demo playhead sits in, so the interlude dots are visible in a
/// still capture.
#[cfg(feature = "demo")]
fn interlude_sample_lyrics() -> crate::lyrics::Lyrics {
    let mut lyrics = word_sample_lyrics();
    let Some(index) = lyrics
        .lines
        .iter()
        .position(|line| line.text.contains("But the night"))
    else {
        return lyrics;
    };
    let at = lyrics.lines[index].at_ms.unwrap_or(0);
    if let Some(line) = lyrics.lines.get_mut(index) {
        line.end_ms = Some(at + 2_000);
    }
    let shift = 6_000;
    for line in lyrics.lines.iter_mut().skip(index + 1) {
        if let Some(at) = line.at_ms {
            line.at_ms = Some(at + shift);
        }
        if let Some(end) = line.end_ms {
            line.end_ms = Some(end + shift);
        }
        for syllable in &mut line.syllables {
            syllable.at_ms += shift;
            syllable.end_ms += shift;
        }
    }
    lyrics
}

/// A demo line with word timing, split into two syllables when a word is long
/// enough to make the karaoke fill visible.
#[cfg(feature = "demo")]
fn demo_word_line(at_ms: u32, next_at_ms: u32, text: &str) -> crate::lyrics::Line {
    let words: Vec<&str> = text.split_whitespace().collect();
    if words.is_empty() {
        return crate::lyrics::Line::new(Some(at_ms), text);
    }
    let end_all = next_at_ms.saturating_sub(350).max(at_ms + 900);
    let per_word = ((end_all - at_ms) / words.len() as u32).max(220);
    let mut at = at_ms;
    let mut syllables = Vec::new();
    for (index, word) in words.iter().enumerate() {
        let word_end = if index + 1 == words.len() {
            end_all
        } else {
            (at + per_word).min(end_all)
        };
        let parts = demo_syllables(word);
        let per_part = ((word_end - at) / parts.len() as u32).max(60);
        for (part_index, part) in parts.iter().enumerate() {
            let start = at + per_part * part_index as u32;
            let end = if part_index + 1 == parts.len() {
                word_end
            } else {
                at + per_part * (part_index + 1) as u32
            };
            syllables.push(crate::lyrics::Syllable {
                at_ms: start,
                end_ms: end.max(start + 60),
                text: (*part).to_string(),
                // The marker joins this syllable to the one after it, so
                // every piece but the last of a word carries it.
                part_of_word: part_index + 1 < parts.len(),
                ..crate::lyrics::Syllable::default()
            });
        }
        at = word_end.max(at + 1);
    }
    crate::lyrics::Line {
        at_ms: Some(at_ms),
        end_ms: Some(end_all),
        syllables,
        text: text.to_string(),
        ..crate::lyrics::Line::default()
    }
}

/// Splits a demo word in half when it is long enough for two syllables.
#[cfg(feature = "demo")]
fn demo_syllables(word: &str) -> Vec<&str> {
    let count = word.chars().count();
    if count < 7 || !word.chars().all(char::is_alphabetic) {
        return vec![word];
    }
    let middle = word
        .char_indices()
        .nth(count / 2)
        .map(|(at, _)| at)
        .unwrap_or(word.len());
    vec![&word[..middle], &word[middle..]]
}

/// The sample song in Russian, line for line with `sample_lyrics`, to show a
/// romanisation. The interface font draws Cyrillic, so a capture needs no
/// installed font.
#[cfg(feature = "demo")]
const ROMANISED_SAMPLE: [&str; 14] = [
    "Фонари мигают вдоль речной дороги",
    "В каждом окне чей-то вечер",
    "Я делаю радио тише, чтобы ты спала",
    "Считаю столбы, словно чётки",
    "Мы уехали из города с половиной бака",
    "И с картой, где есть только путь назад",
    "Но ночь широка, и дорога длинна",
    "И больше нигде я быть не хочу",
    "Кофе остывает в подстаканнике",
    "Твоя рука уснула на рычаге",
    "Где-то за границей округа",
    "Звёзды выходят нас проводить",
    "Всё так же ночь широка, и дорога длинна",
    "И больше нигде я быть не хочу",
];

/// Latin letters for Russian ones, as a source's romanisation spells them.
#[cfg(feature = "demo")]
fn demo_romanised(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for letter in text.chars() {
        let latin = match letter.to_lowercase().next().unwrap_or(letter) {
            'а' => "a",
            'б' => "b",
            'в' => "v",
            'г' => "g",
            'д' => "d",
            'е' | 'э' => "e",
            'ё' => "yo",
            'ж' => "zh",
            'з' => "z",
            'и' => "i",
            'й' | 'ы' => "y",
            'к' => "k",
            'л' => "l",
            'м' => "m",
            'н' => "n",
            'о' => "o",
            'п' => "p",
            'р' => "r",
            'с' => "s",
            'т' => "t",
            'у' => "u",
            'ф' => "f",
            'х' => "kh",
            'ц' => "ts",
            'ч' => "ch",
            'ш' => "sh",
            'щ' => "shch",
            'ъ' | 'ь' => "",
            'ю' => "yu",
            'я' => "ya",
            _ => {
                out.push(letter);
                continue;
            }
        };
        let mut latin = latin.chars();
        if letter.is_uppercase() {
            out.extend(latin.next().map(|first| first.to_ascii_uppercase()));
        }
        out.push_str(latin.as_str());
    }
    out
}

/// Puts the sample lyrics in Russian with their romanisation, and the
/// English words as the translation: on each syllable where the words are
/// timed, so it can take their place, and on the line where they are not.
#[cfg(feature = "demo")]
fn romanise_sample(lyrics: &mut crate::lyrics::Lyrics) {
    for (line, text) in lyrics.lines.iter_mut().zip(ROMANISED_SAMPLE) {
        let english = std::mem::take(&mut line.text);
        if line.syllables.is_empty() {
            line.text = text.to_string();
            line.transliterated = Some(demo_romanised(text));
        } else {
            // Over the span the English line had.
            let at = line.at_ms.unwrap_or(0);
            let end = line.end_ms.unwrap_or(at + 900);
            *line = demo_word_line(at, end + 350, text);
            for syllable in &mut line.syllables {
                syllable.transliterated = Some(demo_romanised(&syllable.text));
            }
        }
        line.translated = Some(english);
    }
}

/// Invented friends for `--demo-show friends`: one listening now, long
/// titles in two scripts, and each kind of place a song plays from.
#[cfg(feature = "demo")]
fn demo_friends() -> Vec<crate::session_reads::FriendActivity> {
    let now = jiff::Timestamp::now().as_millisecond();
    let friend = |name: &str,
                  minutes: i64,
                  playing: bool,
                  track: &str,
                  artist: &str,
                  context: Option<(&str, &str)>| {
        crate::session_reads::FriendActivity {
            user_uri: format!("spotify:user:{}", name.to_lowercase()),
            user_name: name.into(),
            image_url: None,
            timestamp_ms: now - minutes * 60_000,
            playing,
            track_uri: "spotify:track:4uLU6hMCjMI75M1A2tKUQC".into(),
            track_name: track.into(),
            artist_uri: Some("spotify:artist:0OdUWJ0sBjDrqHygGUXeCF".into()),
            artist_name: artist.into(),
            album_uri: Some("spotify:album:6akEvsycLGftJxYudPjmqK".into()),
            cover_url: None,
            context_uri: context.map(|(uri, _)| uri.to_string()),
            context_name: context.map(|(_, name)| name.to_string()),
        }
    };
    vec![
        friend(
            "Ana",
            0,
            true,
            "Northern Lights",
            "The Glass Harbour",
            Some((
                "spotify:album:6akEvsycLGftJxYudPjmqK",
                "A Thousand Things I Could Tell You",
            )),
        ),
        friend(
            "Marek",
            58,
            false,
            "Legendary Duo",
            "Aleshen",
            Some((
                "spotify:playlist:37i9dQZF1DXcBWIGoYBM5M",
                "Late night drive",
            )),
        ),
        friend(
            "Yuki",
            75,
            false,
            "熱異常 (feat. 宵崎奏&朝比奈まふゆ&東雲絵名&暁山瑞希&KAITO)",
            "25時、ナイトコードで。",
            Some(("spotify:user:yuki:collection", "")),
        ),
        friend(
            "Sam Whitfield-Montgomery",
            1300,
            false,
            "Maneater",
            "Nelly Furtado",
            Some(("spotify:artist:0OdUWJ0sBjDrqHygGUXeCF", "Nelly Furtado")),
        ),
        friend(
            "Lee",
            7200,
            false,
            "Paper Moon Static",
            "Velvetroot Drift",
            Some(("spotify:track:4uLU6hMCjMI75M1A2tKUQC", "Paper Moon Static")),
        ),
    ]
}

/// Applies `--demo-page` and `--demo-show`.
/// Makes the displayed song this computer's playback, with that song's own
/// metadata, so the player bar draws the same as without it.
#[cfg(feature = "demo")]
fn play_here(app: &mut App) {
    app.local_ready = true;
    let now = app.now_playing();
    app.local.track = Some(crate::player::LocalTrack {
        uri: now.as_ref().map(|now| now.uri.clone()).unwrap_or_default(),
        title: now
            .as_ref()
            .map(|now| now.title.clone())
            .unwrap_or_default(),
        artists: now
            .as_ref()
            .map(|now| now.artists.clone())
            .unwrap_or_default(),
        album: now
            .as_ref()
            .map(|now| now.album_name.clone())
            .unwrap_or_default(),
        art_url: now.as_ref().and_then(|now| now.art_url.clone()),
        art_small_url: now.as_ref().and_then(|now| now.art_small.clone()),
        duration_ms: now.as_ref().map(|now| now.duration_ms).unwrap_or_default(),
        is_episode: now.as_ref().is_some_and(|now| now.show_id.is_some()),
    });
    app.local.volume = app.settings.volume;
    // Where the displayed song was, so the player bar shows the same time.
    app.local.position_ms = now.as_ref().map_or(0, |now| now.position_ms);
}

#[cfg(feature = "demo")]
impl App {
    /// A capture run shows the sample at the moment its fixture chose: the
    /// remote snapshot's age is reset each frame, so starting the window and
    /// loading the cover do not carry the song past the words the still is
    /// meant to show. The shot and the lyrics then agree on the time.
    pub fn hold_demo_playhead(&mut self) {
        if let Some(remote) = &mut self.remote {
            remote.received_at = Instant::now();
        }
        self.local.position_at = None;
    }
}

/// Half a second of stereo sound shaped like a busy mix, the same every
/// time: a bass line, chords and their overtones at uneven levels up
/// through the mids and highs, a bright hi-hat hiss and pink noise
/// beneath, so a visualizer shows peaks across the whole range rather
/// than a slope from the bass.
#[cfg(feature = "demo")]
pub(crate) fn demo_sound() -> Vec<f64> {
    // Frequency and level of each partial, uneven on purpose so
    // neighbouring bands stand at different heights.
    const PARTIALS: [(f64, f64); 18] = [
        (55.0, 0.16),
        (110.0, 0.07),
        (146.8, 0.1),
        (196.0, 0.04),
        (246.9, 0.09),
        (392.0, 0.03),
        (523.3, 0.08),
        (740.0, 0.025),
        (880.0, 0.07),
        (1174.7, 0.02),
        (1568.0, 0.06),
        (2093.0, 0.018),
        (2637.0, 0.05),
        (3520.0, 0.014),
        (4698.6, 0.04),
        (6271.9, 0.012),
        (8372.0, 0.03),
        (11175.3, 0.01),
    ];
    let rate = f64::from(librespot_playback::SAMPLE_RATE);
    let mut seed = 0x2545_f491_u32;
    let mut white = move || {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        f64::from(seed) / f64::from(u32::MAX) - 0.5
    };
    // Paul Kellet's economy filter turns white noise pink; the difference
    // of two white samples leaves only the treble, like a hi-hat.
    let (mut b0, mut b1, mut b2, mut last) = (0.0, 0.0, 0.0, 0.0);
    (0..librespot_playback::SAMPLE_RATE as usize / 2)
        .flat_map(|index| {
            let time = index as f64 / rate;
            let noise = white();
            b0 = 0.99765 * b0 + noise * 0.099_046;
            b1 = 0.963 * b1 + noise * 0.296_516_4;
            b2 = 0.57 * b2 + noise * 1.052_691_3;
            let pink = (b0 + b1 + b2 + noise * 0.1848) * 0.12;
            let hiss = (noise - last) * 0.05;
            last = noise;
            let sample = PARTIALS
                .iter()
                .map(|(hertz, level)| {
                    // Everything above the bass half again as loud, so the
                    // skin's bars, four bands each, stand tall too.
                    let level = if *hertz > 100.0 { level * 1.5 } else { *level };
                    level * (time * hertz * std::f64::consts::TAU).sin()
                })
                .sum::<f64>()
                + pink
                + hiss;
            [sample, sample]
        })
        .collect()
}

/// A Client ID of the right shape that Spotify never issued.
#[cfg(feature = "demo")]
const DEMO_CLIENT_ID: &str = "0123456789abcdef0123456789abcdef";

/// Copies a skin into the demo's skins folder and says what it is called
/// there. The demo may be pointed at a skin in someone's real folder, so it
/// writes nothing through a link and never opens the file it would replace:
/// the copy arrives by rename, which replaces a name, not what it points at.
#[cfg(any(feature = "demo", all(test, unix)))]
fn place_skin(source: &std::path::Path, folder: &std::path::Path) -> std::io::Result<String> {
    use std::io::{Error, ErrorKind};
    let name = source
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .ok_or_else(|| Error::new(ErrorKind::InvalidInput, "the skin has no file name"))?;
    // The folder, or the config folder holding it, linked elsewhere would
    // put the writes below in someone's real data.
    for level in folder.ancestors().take(2) {
        if std::fs::symlink_metadata(level).is_ok_and(|meta| meta.file_type().is_symlink()) {
            return Err(Error::new(
                ErrorKind::InvalidInput,
                "the demo's skins folder is a link",
            ));
        }
    }
    std::fs::create_dir_all(folder)?;
    let target = folder.join(&name);
    let source = source.canonicalize()?;
    if target.canonicalize().is_ok_and(|target| target == source) {
        return Ok(name);
    }
    let temporary = folder.join(format!(".{name}.{}.part", std::process::id()));
    let written = std::fs::File::open(&source).and_then(|mut from| {
        let mut to = std::fs::File::create_new(&temporary)?;
        std::io::copy(&mut from, &mut to)?;
        std::fs::rename(&temporary, &target)
    });
    if written.is_err() {
        let _ = std::fs::remove_file(&temporary);
    }
    written.map(|()| name)
}

/// Select sample pages and UI states for deterministic, unauthenticated demos.
/// The By You fixtures cover owned rows and an intentionally unmatched search.
#[cfg(feature = "demo")]
pub fn apply_flags(app: &mut App, page: Option<&str>, show: Option<&str>) {
    // Default screenshots to the main window regardless of saved settings.
    app.settings.winamp_window = false;
    if matches!(page, Some("prerelease" | "prerelease-fog-lake")) {
        let uri = "spotify:prerelease:0kRaNkRxpO16BjxJU0IQAL";
        if let Ok(mut data) =
            crate::prerelease::Prerelease::decode(include_bytes!("testdata/prerelease.pb"), uri)
        {
            let body: serde_json::Value = if page == Some("prerelease-fog-lake") {
                let body: serde_json::Value =
                    serde_json::from_str(include_str!("testdata/fog-lake-prerelease-album.json"))
                        .unwrap();
                let card = crate::prerelease::UpcomingRelease::from_artist(
                    &serde_json::from_str(include_str!("testdata/artist-prerelease.json")).unwrap(),
                )
                .unwrap()
                .unwrap();
                data.uri = card.uri;
                data.release_unix = Some(Timestamp::now().as_second() + 14 * 86400);
                data.album.uri = body["data"]["albumUnion"]["uri"].as_str().unwrap().into();
                data.album.id = data.album.uri.rsplit(':').next().unwrap().into();
                data.album.name = card.name;
                data.album.images = card.images;
                data.album.artists = vec![crate::api::models::ArtistRef {
                    id: Some("04GCjO1r1hPelibCUq9S8H".into()),
                    name: "Fog Lake".into(),
                    uri: Some("spotify:artist:04GCjO1r1hPelibCUq9S8H".into()),
                }];
                body
            } else {
                serde_json::from_str(include_str!("testdata/prerelease-album.json")).unwrap()
            };
            let (tracks, total) = data.album_preview(&body).unwrap();
            if let Some(rows) = body
                .pointer("/data/albumUnion/tracksV2/items")
                .and_then(|rows| rows.as_array())
            {
                for row in rows {
                    if let (Some(uri), Some(count)) = (
                        row.pointer("/track/uri").and_then(|v| v.as_str()),
                        row.pointer("/track/playcount")
                            .and_then(|v| v.as_str())
                            .and_then(|v| v.parse::<u64>().ok()),
                    ) {
                        app.play_counts.insert(uri.into(), count);
                    }
                }
                app.play_count_reads
                    .insert(data.album.uri.clone(), crate::app::PlayCountRead::Answered);
            }
            data.tracks = tracks;
            data.album.total_tracks = Some(total);
            data.saved = Some(false);
            let id = data.album.id.clone();
            app.album_pages.insert(
                id.clone(),
                AlbumPage {
                    album: Loadable::Loaded(data.album.clone()),
                    prerelease: Some(data),
                    ..Default::default()
                },
            );
            app.local_ready = true;
            app.open(Page::Album(id));
        }
    }
    if let Some(page) = page.and_then(Page::decode) {
        app.open(page);
    }
    for surface in show.unwrap_or("").split(',').map(str::trim) {
        match surface {
            "recommendations-denied-before"
            | "recommendations-denied"
            | "recommendations-network"
            | "recommendations-available" => {
                app.open(Page::Home);
                app.settings.home.made_for_you.visible = false;
                app.home.new_releases = Loadable::Loaded(Vec::new());
                app.home.recently_played = Loadable::Loaded(Vec::new());
                app.home.top_artists = Loadable::Loaded(Vec::new());
                app.home.podcasts.clear();
                app.home.top_tracks = Loadable::Loaded((0..3).map(track).collect());
                app.settings.home.recommendations.visible = true;
                if surface == "recommendations-available" {
                    app.home.recommendations = Loadable::Loaded((3..6).map(track).collect());
                } else if surface == "recommendations-denied-before" {
                    // Reference fixture for the old, unhandled HTTP 404 state.
                    app.home.recommendations = Loadable::Failed("Not Found".into());
                } else {
                    app.home.recommendations = Loadable::Loading;
                    let error = if surface == "recommendations-network" {
                        crate::api::ApiError::Network("connection interrupted".into())
                    } else {
                        crate::api::ApiError::Status {
                            status: 404,
                            message: "Not Found".into(),
                        }
                    };
                    app.receive_recommendations(Err(error));
                }
            }
            "artist-upcoming" => {
                app.artist_prereleases.insert(
                    artist(0).uri,
                    crate::prerelease::UpcomingRelease {
                        uri: "spotify:prerelease:08LfxqlFRyEpd5h32mB8ho".into(),
                        name: "A new chapter".into(),
                        images: image(1),
                        release_unix: Timestamp::now().as_second() + 14 * 86400,
                    },
                );
            }
            "spotify-access-missing" | "spotify-access-authorizing" => {
                app.local_ready = false;
                app.local_playback = if surface == "spotify-access-missing" {
                    crate::backend::LocalPlayback::Unavailable
                } else {
                    crate::backend::LocalPlayback::Authorizing
                };
                app.friends = Loadable::Loaded(Vec::new());
            }
            "soloist-audio" => {
                app.soloist_audio = true;
                app.settings.player_bar_vis = crate::settings::PlayerBarVis::Spectrum;
                app.winamp.tap.push(&demo_sound(), 1.0);
            }
            "soloist-welcome" => {
                app.soloist_onboarding = crate::settings::SoloistOnboarding::Welcome;
            }
            "soloist-onboarding" => {
                app.soloist_onboarding = crate::settings::SoloistOnboarding::Setup;
            }
            "soloist-settled" => app.soloist_settled = true,
            "soloist-optional" => app.soloist_setup_optional = true,
            "soloist-home" => app.open(Page::Home),
            // Past the waits that change what a step says.
            "soloist-slow" => {
                let long_ago = std::time::Duration::from_secs(120);
                if let Some(past) = std::time::Instant::now().checked_sub(long_ago) {
                    app.soloist_status_at = past;
                }
            }
            "soloist-setup"
            | "soloist-starting"
            | "soloist-downloading"
            | "soloist-download-unknown"
            | "soloist-pairing"
            | "soloist-ready"
            | "soloist-verifying"
            | "soloist-playing"
            | "soloist-needs-key"
            | "soloist-reconnecting"
            | "soloist-error"
            | "soloist-bad-build" => {
                use crate::soloist::{Failure, Status};
                if surface != "soloist-playing" {
                    app.open(Page::Settings);
                }
                app.settings.soloist_enabled = surface != "soloist-setup";
                app.soloist_settled = surface != "soloist-verifying";
                app.soloist_status = match surface {
                    "soloist-starting" => Status::Starting,
                    "soloist-needs-key" => Status::NeedsKey,
                    "soloist-download-unknown" => Status::Downloading {
                        received: 0,
                        total: 0,
                    },
                    "soloist-reconnecting" => {
                        app.soloist_retry_at =
                            Some(std::time::Instant::now() + std::time::Duration::from_secs(3600));
                        Status::Failed(Failure::Stopped)
                    }
                    "soloist-downloading" => Status::Downloading {
                        received: 8_000_000,
                        total: 14_000_000,
                    },
                    "soloist-pairing" => Status::Pairing {
                        name: "RustiSpot Soloist (12345678)".into(),
                        version: "1.3.10".into(),
                    },
                    "soloist-ready" | "soloist-playing" | "soloist-verifying" => {
                        app.soloist_device_id =
                            (surface != "soloist-verifying").then(|| "demo-soloist".into());
                        if surface == "soloist-playing" {
                            let device = Device {
                                id: app.soloist_device_id.clone(),
                                name: "RustiSpot Soloist (12345678)".into(),
                                kind: "speaker".into(),
                                is_active: true,
                                volume_percent: Some(62),
                                supports_volume: Some(true),
                                ..Default::default()
                            };
                            for other in &mut app.devices {
                                other.is_active = false;
                            }
                            app.devices.push(device.clone());
                            app.selected_device = device.id.clone();
                            if let Some(remote) = &mut app.remote {
                                remote.state.device = Some(device);
                            }
                        }
                        Status::Ready {
                            name: "RustiSpot Soloist (12345678)".into(),
                            version: "1.3.10".into(),
                            expires: crate::soloist::install::now()
                                + 75 * crate::soloist::install::DAY,
                        }
                    }
                    "soloist-error" => Status::Failed(Failure::NotReady),
                    "soloist-bad-build" => Status::Failed(Failure::BadBuild),
                    _ => Status::Off,
                };
                if surface == "soloist-playing"
                    && let Some(now) = app.now_playing()
                {
                    app.soloist_streams.push(crate::soloist::quality::Stream {
                        uri: now.uri,
                        codec: "flac".into(),
                        bitrate: 1_400_000,
                        average_bitrate: 1_655_066,
                        sample_rate: 44_100,
                        sample_format: "32-bit-float-pcm".into(),
                        output: "32-bit-float-pcm, 44100 Hz".into(),
                        normalization: "album".into(),
                        gain_db: Some(-4.7),
                    });
                }
            }
            "prerelease-light-artwork" => {
                for page in app.album_pages.values_mut() {
                    if let Some(data) = &mut page.prerelease {
                        data.color = Some([255, 255, 255]);
                    }
                }
            }
            "album-discs" => {
                // The sample album's twelve songs on two discs of six.
                if let Some(page) = app.album_pages.get_mut("alb0") {
                    for (index, track) in page.tracks.items.iter_mut().enumerate() {
                        track.disc_number = Some(index as u32 / 6 + 1);
                        track.track_number = Some(index as u32 % 6 + 1);
                    }
                    page.tracks.revision += 1;
                }
            }
            "presaved" => {
                for page in app.album_pages.values_mut() {
                    if let Some(data) = &mut page.prerelease {
                        data.saved = Some(true);
                    }
                }
            }
            "library-list"
            | "library-list-narrow"
            | "library-list-wide"
            | "library-grid"
            | "library-grid-narrow"
            | "library-grid-wide" => {
                app.settings.sidebar_grid = surface.starts_with("library-grid");
                app.settings.art_expanded = false;
                app.settings.sidebar_width = if surface.ends_with("-narrow") {
                    230.0
                } else if surface.ends_with("-wide") {
                    600.0
                } else {
                    380.0
                };
            }
            "library-by-you" => app.settings.library_by_you = true,
            "library-by-you-empty" => {
                app.settings.library_by_you = true;
                app.library.filter = "No matching playlist".into();
            }
            "queue" => app.show_queue_panel = true,
            // Spotify DJ on another device, speaking before its first song.
            "dj-remote-speaking" => {
                if let Some(remote) = &mut app.remote {
                    remote.state.item = None;
                    remote.state.context = Some(crate::api::models::Context {
                        uri: crate::dj::DJ_CONTEXT_URI.into(),
                        ..Default::default()
                    });
                }
            }
            // Spotify DJ on this computer: the DJ button in shuffle's place,
            // and in the queue with its next set; `dj-local-speaking` while a
            // line plays.
            "dj-local" | "dj-local-speaking" => {
                play_here(app);
                app.local.playback = crate::player::Playback::Playing;
                app.local.dj_context = Some(crate::dj::DJ_CONTEXT_URI.into());
                app.local.dj_speaking = surface == "dj-local-speaking";
                if app.local.dj_speaking {
                    app.local.position_ms = 0;
                    app.local.position_at = None;
                }
                if let Loadable::Loaded(queue) = &app.queue {
                    let rows: Vec<String> = queue
                        .queue
                        .iter()
                        .take(3)
                        .map(|item| item.uri().to_owned())
                        .collect();
                    if let Some(first) = rows.last() {
                        app.local.dj_next_set = Some(crate::player::DjSet {
                            uri: first.clone(),
                            uid: "demo-next-set".into(),
                            consumed: rows.clone(),
                        });
                    }
                }
            }
            // Smart Shuffle on, with a suggestion waiting; give it after
            // `queue` to see the suggestion in its row.
            // `smart-shuffle-playing` plays a suggestion too.
            "smart-shuffle" | "smart-shuffle-playing" => {
                play_here(app);
                app.local.playback = crate::player::Playback::Playing;
                app.demo_smart_shuffle(surface == "smart-shuffle-playing");
            }
            "friends" => {
                app.show_friends_panel = true;
                app.friends = Loadable::Loaded(demo_friends());
            }
            "playing-next" => {
                app.show_queue_panel = true;
                if let Loadable::Loaded(queue) = &app.queue {
                    app.manual_queue = queue
                        .queue
                        .iter()
                        .take(6)
                        .map(|item| item.uri().to_string())
                        .collect();
                }
                // Local playback is the only target that can be reordered
                // or inserted into positionally; simulate it active so the
                // drag-to-reorder behaviour is reviewable here. Carry over
                // the displayed track's own metadata rather than a bare
                // default, so the player bar and top bar render the same
                // as without this override.
                play_here(app);
                app.local.playback = crate::player::Playback::Paused;
            }
            "player-bar-spectrum" | "player-bar-waveform" => {
                app.settings.player_bar_vis = if surface == "player-bar-spectrum" {
                    crate::settings::PlayerBarVis::Spectrum
                } else {
                    crate::settings::PlayerBarVis::Waveform
                };
                play_here(app);
                app.local.playback = crate::player::Playback::Playing;
                app.winamp.tap.push(&demo_sound(), 1.0);
                // Read the cover's colours, as a change of song does, so the
                // visualizer draws in them.
                if let Some(now) = app.now_playing() {
                    app.tint_for(now.art_small.or(now.art_url).as_deref());
                }
            }
            "player-bar-playing-pending" => {
                play_here(app);
                app.local.playback = crate::player::Playback::Playing;
                app.demo_hold_play();
            }
            // The sign-in card and the card while the session connects.
            "signed-out" => {
                app.auth = AuthStatus::SignedOut;
                app.user = None;
            }
            "connecting" => {
                app.auth = AuthStatus::Connecting;
                app.user = None;
            }
            // The sign-in card for someone signing in again with their app,
            // and each way Spotify can turn a sign-in down.
            "sign-in-returning" => {
                app.auth = AuthStatus::SignedOut;
                app.user = None;
                app.settings.web_client_id = Some(DEMO_CLIENT_ID.into());
            }
            "sign-in-malformed" => {
                app.auth = AuthStatus::SignedOut;
                app.user = None;
                app.settings.web_client_id = Some("developer.spotify.com/dashboard".into());
            }
            "sign-in-shared-retired" | "sign-in-unknown-client" | "sign-in-not-allowed" => {
                use crate::backend::SignInProblem;
                app.auth = AuthStatus::Refused(match surface {
                    "sign-in-shared-retired" => SignInProblem::SharedRetired,
                    "sign-in-unknown-client" => SignInProblem::UnknownClient,
                    _ => SignInProblem::AccountNotAllowed,
                });
                app.user = None;
                if surface != "sign-in-shared-retired" {
                    app.settings.web_client_id = Some(DEMO_CLIENT_ID.into());
                }
            }
            // Settings for a listener still on the shared grant from before
            // 0.14.2, and for one using their own app.
            "shared-grant" => app.shared_grant = true,
            "own-app" => {
                app.settings.web_client_id = Some(DEMO_CLIENT_ID.into());
                app.web_app = Some(DEMO_CLIENT_ID.into());
            }
            "waiting-for-browser" => {
                app.auth = AuthStatus::WaitingForBrowser {
                    url: "https://accounts.spotify.com/authorize".into(),
                };
                app.user = None;
            }
            "recents" => {
                app.show_queue_panel = true;
                app.queue_tab = QueueTab::Recents;
            }
            // Deterministic panel states for translation and layout reviews.
            "queue-empty" | "queue-loading" | "queue-error" => {
                app.show_queue_panel = true;
                app.queue = match surface {
                    "queue-loading" => Loadable::Loading,
                    "queue-error" => Loadable::Failed("Connection interrupted".into()),
                    _ => Loadable::Loaded(Queue::default()),
                };
            }
            "recents-empty" | "recents-loading" | "recents-error" => {
                app.show_queue_panel = true;
                app.queue_tab = QueueTab::Recents;
                app.recents.items.clear();
                app.recents_view = std::sync::Arc::from([]);
                app.recents.complete = true;
                app.recents.loaded_once = true;
                app.recents.loading = surface == "recents-loading";
                app.recents.error =
                    (surface == "recents-error").then(|| "Connection interrupted".into());
            }
            "collection-quota" => {
                let message = crate::ui::widgets::quota_headline(app.locale);
                match app.page().clone() {
                    Page::Playlist(id) => {
                        app.playlist_pages.get_mut(&id).unwrap().items.fail(message)
                    }
                    Page::Album(id) => app.album_pages.get_mut(&id).unwrap().tracks.fail(message),
                    _ => {}
                }
            }
            // What a finished action, a failed one and a failed one whose
            // reason is known look like, in the corner.
            "toasts" => {
                app.toast("Added to Late night focus");
                app.toast_failed(
                    "Couldn't add to queue: {error}",
                    &crate::api::ApiError::Status {
                        status: 502,
                        message: "Bad Gateway".into(),
                    },
                );
                app.toast_failed(
                    "Couldn't update the playlist: {error}",
                    &crate::api::ApiError::Network("error sending request for url".into()),
                );
            }
            // A removal that can be taken back, over one that cannot.
            "toast-undo" => {
                app.toast("Removed from Liked Songs");
                app.toast_undo(
                    "2 songs removed from queue",
                    Action::RestoreQueued { rows: Vec::new() },
                );
            }
            // Failures with each kind of button that gets past them.
            "toast-errors" => {
                app.toast_failed_retry(
                    "Couldn't add to queue: {error}",
                    &crate::api::ApiError::Network("error sending request for url".into()),
                    Action::QueueMany { songs: Vec::new() },
                );
                app.toast_error("Couldn't start playback: Device not found.");
                app.toast_error("Couldn't load your profile: not signed in");
            }
            // The page itself failed to load.
            "page-error" => {
                let error = || "Connection interrupted".to_string();
                match app.page().clone() {
                    Page::Playlist(id) => {
                        app.playlist_pages.get_mut(&id).unwrap().playlist =
                            Loadable::Failed(error());
                    }
                    Page::Album(id) => {
                        app.album_pages.get_mut(&id).unwrap().album = Loadable::Failed(error());
                    }
                    Page::Artist(id) => {
                        app.artist_pages.get_mut(&id).unwrap().artist = Loadable::Failed(error());
                    }
                    Page::Search => app.search.results = Loadable::Failed(error()),
                    Page::Queue => app.queue = Loadable::Failed(error()),
                    Page::TopSongs => app.home.top_songs = Loadable::Failed(error()),
                    _ => {}
                }
            }
            "collection-loading" => match app.page().clone() {
                Page::Playlist(id) => {
                    app.playlist_pages.get_mut(&id).unwrap().playlist = Loadable::Loading
                }
                Page::Album(id) => app.album_pages.get_mut(&id).unwrap().album = Loadable::Loading,
                Page::Artist(id) => {
                    app.artist_pages.get_mut(&id).unwrap().artist = Loadable::Loading
                }
                Page::Show(id) => app.show_pages.get_mut(&id).unwrap().show = Loadable::Loading,
                _ => {}
            },
            "lyrics-empty"
            | "lyrics-loading"
            | "lyrics-error"
            | "lyrics-instrumental"
            | "lyrics-no-playback" => {
                app.show_lyrics_panel = true;
                app.lyrics_uri = app.now_playing().map(|now| now.uri);
                app.lyrics_following = false;
                app.lyrics = match surface {
                    "lyrics-empty" => Loadable::Loaded(None),
                    "lyrics-loading" => Loadable::Loading,
                    "lyrics-error" => Loadable::Failed("Connection interrupted".into()),
                    _ => {
                        let mut lyrics = sample_lyrics();
                        lyrics.instrumental = surface == "lyrics-instrumental";
                        Loadable::Loaded(Some(std::sync::Arc::new(lyrics)))
                    }
                };
                if surface == "lyrics-no-playback" {
                    app.remote = None;
                }
            }
            // The Now Playing view beside a page.
            "now-playing" => app.show_now_playing_panel = true,
            "devices" => app.show_devices = true,
            // The same, with keyboard focus held on the playing device.
            "devices-focus" => {
                app.show_devices = true;
                crate::ui::devices::DEMO_FOCUS.store(true, std::sync::atomic::Ordering::Relaxed);
            }
            // Home while Spotify has yet to answer for its shelves.
            "home-loading" => {
                app.home.recently_played = Loadable::Loading;
                app.home.top_artists = Loadable::Loading;
                app.home.made_for_you = Loadable::Loading;
                app.home.top_mixes = Loadable::NotLoaded;
            }
            // The device picker's audio outputs, as fastframe-audio lists
            // them on Windows.
            "audio-outputs" => {
                app.show_devices = true;
                app.output_devices = Loadable::Loaded(demo_outputs());
            }
            "sonos-idle" => sonos_devices(app, false),
            "sonos-active" => sonos_devices(app, true),
            // The phone plays instead of the speaker, for captures of how
            // remote playback names and draws the playing device.
            "phone-playing" => {
                for device in &mut app.devices {
                    device.is_active = device.kind == "smartphone";
                }
                if let Some(remote) = &mut app.remote {
                    remote.state.device =
                        app.devices.iter().find(|device| device.is_active).cloned();
                }
            }
            "cast-idle" => cast_devices(app, false),
            "cast-connecting" => cast_devices(app, true),
            // These paired states capture both outcomes of the collection
            // Shuffle click for the PR visual comparison.
            "shuffle-selected" => {
                app.apply(Action::SetShuffle(true), &egui::Context::default());
            }
            "shuffle-started" => {
                app.apply(
                    Action::ShufflePlay("spotify:playlist:pl0".into()),
                    &egui::Context::default(),
                );
            }
            // Two local files in `playlist:pl1`, its third and fifth rows,
            // and no local files folder: both are unavailable.
            "local-rows" => demo_local_rows(app),
            // The same rows, and a local files folder of 128 songs that holds
            // the third row's file but not the fifth's.
            "local-files" => {
                demo_local_rows(app);
                app.settings.local_files_folder = Some("/home/you/Music".into());
                let mut uris: std::collections::HashMap<String, std::path::PathBuf> = (0..127)
                    .map(|n| {
                        (
                            format!("spotify:local:Demo:Demo:Song+{n}:180"),
                            format!("/home/you/Music/Song {n}.mp3").into(),
                        )
                    })
                    .collect();
                uris.insert(
                    crate::app::local_file_key(DEMO_LOCAL_FOUND),
                    "/home/you/Music/Kitchen Demo.mp3".into(),
                );
                app.local_files =
                    Some(("/home/you/Music".into(), std::sync::Arc::new(uris.into())));
            }
            "rtl" => {
                if let Some(page) = app.playlist_pages.get_mut("pl1") {
                    for (item, &(title, artist, album)) in
                        page.items.items.iter_mut().zip(RTL_TRACKS)
                    {
                        if let Some(PlayableItem::Track(track)) = &mut item.item {
                            track.name = title.into();
                            if let Some(first) = track.artists.first_mut() {
                                first.name = artist.into();
                            }
                            if let Some(album_ref) = &mut track.album {
                                album_ref.name = album.into();
                            }
                        }
                    }
                    page.items.revision += 1;
                }
            }
            "german" => {
                app.settings.language =
                    crate::settings::LanguageChoice::Locale(crate::i18n::Locale::German);
                app.locale = crate::i18n::Locale::German;
            }
            "update" => {
                app.update = Some(crate::updates::Release {
                    version: "0.7.1".into(),
                    url: "https://rustispot.ssoggy.com/download/".into(),
                    published_at: None,
                });
            }
            // The update window with a download ready to install.
            "update-ready" => {
                let installation = crate::updates::Installation {
                    executable: "/opt/rustispot/rustispot".into(),
                    kind: crate::updates::Kind::Portable,
                };
                app.update = Some(crate::updates::Release {
                    version: "0.18.0".into(),
                    url: "https://github.com/SSoggyTacoMan/rustispot/releases/tag/v0.18.0".into(),
                    published_at: None,
                });
                app.update_support = Some(Ok(installation.clone()));
                app.update_download = crate::updates::DownloadState::Ready(Box::new(
                    crate::updates::Prepared::sample(installation, "0.18.0"),
                ));
                app.show_update = true;
            }
            // Settings filtered down to the automatic update switch.
            "settings-updates" => {
                app.winamp.demo_settings_filter = Some("Update automatically".into());
            }
            // Settings filtered down to the mini player's visualizer choice.
            "settings-visualisation" => {
                app.winamp.demo_settings_filter = Some("Visualisation".into());
            }
            // Settings filtered down to the MilkDrop lyrics backdrop.
            "settings-milkdrop-backdrop" => {
                app.winamp.demo_settings_filter = Some("MilkDrop backdrop".into());
            }
            // The update window of a copy that can't update itself, for
            // each way RustiSpot is installed.
            "update-aur" | "update-homebrew" | "update-apt" | "update-copr" | "update-nixos"
            | "update-deb" | "update-flatpak" | "update-appimage" => {
                use crate::updates::{Notice, Route};
                let version = "0.18.0";
                let file = |name: &str| {
                    format!(
                        "https://github.com/SSoggyTacoMan/rustispot/releases/download/v{version}/{name}"
                    )
                };
                let route = (surface == "update-flatpak").then(|| Route {
                    download: file("rustispot-v0.18.0-x86_64.flatpak"),
                    command: "flatpak install --user ~/Downloads/rustispot-v0.18.0-x86_64.flatpak"
                        .into(),
                });
                let reason = if surface == "update-appimage" {
                    crate::updates::Unsupported::NotWritable
                } else {
                    crate::updates::Unsupported::NotPortable
                };
                app.update = Some(crate::updates::Release {
                    version: version.into(),
                    url: format!(
                        "https://github.com/SSoggyTacoMan/rustispot/releases/tag/v{version}"
                    ),
                    published_at: None,
                });
                app.update_support = Some(Err(Notice {
                    reason: reason.to_string(),
                    managed: surface != "update-appimage",
                    route,
                }));
                app.show_update = true;
            }
            "personal-app" => app.dialog = Some(Dialog::PersonalAppIntro),
            // The offer to hide Soloist, and its row in Settings.
            "soloist-hide" => {
                app.soloist_network = crate::soloist::hidden::Network::CanAsk;
                app.dialog = Some(Dialog::HideSoloist);
            }
            "slow-banner" => app.slow_banner = true,
            "audio-key-banner" => app.audio_key_banner = true,
            "many-devices" => {
                app.show_devices = true;
                app.devices.extend((0..40).map(|index| Device {
                    id: Some(format!("speaker-{index}")),
                    name: format!("Speaker {index:02}"),
                    kind: "speaker".into(),
                    ..Default::default()
                }));
            }
            // The list under the top bar's search field, with matches for
            // the demo query or, with the field empty, recent searches.
            "search-dropdown" => app.search.focus_requested = true,
            "search-dropdown-recent" => {
                app.search.query.clear();
                app.search.focus_requested = true;
            }
            "shortcuts" => app.dialog = Some(Dialog::Shortcuts),
            "clear-lyrics" => app.dialog = Some(Dialog::ConfirmClearLyrics),
            // The Go to palette. `palette=QUERY` opens it with that text
            // already typed, for captures of a filtered list; a capture
            // cannot type into the field by itself.
            surface if surface == "palette" || surface.starts_with("palette=") => {
                app.dialog = Some(Dialog::Palette);
                let query = surface["palette".len()..].strip_prefix('=').unwrap_or("");
                crate::ui::palette::demo_query(query);
            }
            "premium" => app.dialog = Some(Dialog::PremiumNeeded),
            "edit" => {
                app.dialog = Some(Dialog::EditPlaylist {
                    id: "pl1".into(),
                    name: "Long Way Home".into(),
                    description: "Songs for the road".into(),
                    public: Some(false),
                    cover: Default::default(),
                });
            }
            "create" => {
                app.dialog = Some(Dialog::CreatePlaylist {
                    name: "Autumn drives".into(),
                    public: false,
                    add_uris: vec!["spotify:track:trk1".into()],
                })
            }
            "duplicate" | "duplicates-mixed" | "duplicates-all" | "duplicates-unchecked" => {
                app.dialog = Some(Dialog::ConfirmPlaylistDuplicates {
                    position: None,
                    playlist_id: "pl1".into(),
                    playlist_name: "Long Way Home".into(),
                    items: if surface == "duplicate" {
                        vec![PlayableItem::Track(track(1))]
                    } else {
                        vec![PlayableItem::Track(track(1)), PlayableItem::Track(track(2))]
                    },
                    duplicate_check_complete: surface != "duplicates-unchecked",
                    duplicate_uris: if surface == "duplicates-all" {
                        vec!["spotify:track:trk1".into(), "spotify:track:trk2".into()]
                    } else {
                        vec!["spotify:track:trk1".into()]
                    },
                })
            }
            // A Spotify mix whose songs carry only the epoch Spotify stamps on
            // dates it never recorded.
            "undated-mix" => {
                if let Some(page) = app.playlist_pages.get_mut("pl0") {
                    for item in &mut page.items.items {
                        item.added_at = Some("1970-01-01T00:00:00Z".into());
                    }
                }
            }
            // The lyrics settings window, open on a category:
            // `lyrics-settings` (Text), `lyrics-settings-motion` and so on.
            "lyrics-settings"
            | "lyrics-settings-motion"
            | "lyrics-settings-languages"
            | "lyrics-settings-background"
            | "lyrics-settings-timing"
            | "lyrics-settings-layout"
            | "lyrics-settings-sources"
            | "lyrics-settings-troubleshooting" => {
                crate::ui::lyrics::demo_open_settings(
                    surface.strip_prefix("lyrics-settings-").unwrap_or("text"),
                );
            }
            "light" => {
                app.settings.theme = crate::settings::ThemeChoice::Light;
                app.actions.push(Action::SettingsChanged);
            }
            "dark" => {
                app.settings.theme = crate::settings::ThemeChoice::Dark;
                app.actions.push(Action::SettingsChanged);
            }
            // Settings filtered down to the equalizer, with Rock applied.
            "settings-equalizer" => {
                app.winamp.demo_settings_filter = Some("Equalizer".into());
                app.settings.eq_on = true;
                app.settings.eq_bands_db = crate::eq::PRESETS[13].bands_db;
            }
            // Settings filtered down to the skin cards.
            "settings-skins" => {
                app.winamp.demo_settings_filter = Some("Mini player".into());
            }
            "settings-player-skins" => {
                app.winamp.demo_settings_filter = Some("Windows Media Player".into());
            }
            // Follow system on a desktop fixed light or dark (Linux), for
            // shots of the light and dark mode themes.
            "system-light" | "system-dark" => {
                app.settings.theme = crate::settings::ThemeChoice::System;
                app.settings.custom_theme = None;
                #[cfg(target_os = "linux")]
                {
                    app.system_appearance = Some(crate::appearance::SystemAppearance::fixed(
                        surface == "system-dark",
                    ));
                }
                app.actions.push(Action::SettingsChanged);
            }
            "song-top-result" => {
                if let Loadable::Loaded(results) = &mut app.search.results {
                    results.artists = None;
                }
            }
            "finite-playlist" => {
                if let Some(page) = app.playlist_pages.get_mut("pl1") {
                    let seed = page.items.items.clone();
                    page.items.items = seed.iter().cycle().take(50).cloned().collect();
                    page.items.total = Some(1000);
                    page.items.next_offset = Some(50);
                    page.items.revision += 1;
                    if let Some(playlist) = page.playlist.get_mut() {
                        playlist.tracks = Some(crate::api::models::TrackCount { total: 1000 });
                    }
                }
            }
            "focus" => app.settings.sidebar_visible = false,
            // The library folded into Spotify's cover rail.
            "rail" => app.settings.sidebar_rail = true,
            // A cold start: no device is playing anything, and all the app
            // has is the song the last session ended on.
            "resume" => {
                app.remote = None;
                app.resume_context = Some("spotify:playlist:pl1".into());
                app.resume_track = Some("spotify:track:trk0".into());
                app.resume_position_ms = 19_566;
            }
            // The same cold start, one press of Next in: the song moved on
            // and nothing started playing.
            "resume-next" => {
                app.remote = None;
                app.resume_context = Some("spotify:playlist:pl1".into());
                app.resume_track = Some("spotify:track:trk0".into());
                app.resume_position_ms = 19_566;
                app.actions.push(Action::Next);
            }
            // Use the built-in skin for deterministic screenshots.
            "winamp" | "winamp-bars" | "winamp-scope" | "winamp-turkish" | "winamp-japanese" => {
                app.settings.winamp_window = true;
                app.settings.skin = None;
                // Two screen pixels per skin pixel, whatever the display, so
                // captures match the pages that show them.
                app.settings.skin_scale = Some(2);
                if surface == "winamp-turkish"
                    && let Some(remote) = &mut app.remote
                    && let Some(PlayableItem::Track(track)) = &mut remote.state.item
                {
                    // A dotless i must keep the skin font for the whole title.
                    track.name = "Tokyo Manifesto".into();
                    track.duration_ms = 265_000;
                    track.artists[0].name = "Cihangir Eryıldız".into();
                }
                if surface == "winamp-japanese"
                    && let Some(remote) = &mut app.remote
                    && let Some(PlayableItem::Track(track)) = &mut remote.state.item
                {
                    // The skin font has no kana or kanji, so the marquee is
                    // drawn from the pixel face at the bar's height (#104).
                    track.name = "夜明けの街角".into();
                    track.duration_ms = 265_000;
                    track.artists[0].name = "星野 透".into();
                }
                if matches!(surface, "winamp-bars" | "winamp-scope") {
                    app.settings.vis = if surface == "winamp-bars" {
                        crate::settings::VisMode::Bars
                    } else {
                        crate::settings::VisMode::Scope
                    };
                    play_here(app);
                    app.local.playback = crate::player::Playback::Playing;
                    app.winamp.tap.push(&demo_sound(), 1.0);
                }
            }
            surface if surface.starts_with("wmp-run=") => {
                // `|` stands for the comma that separates surfaces.
                let script = surface["wmp-run=".len()..].replace('|', ",");
                app.winamp.demo_scripts.push(script);
            }
            surface if surface.starts_with("wmp-skin=") => {
                // Through the skins folder, as the real load path reads it.
                let path = std::path::Path::new(&surface["wmp-skin=".len()..]);
                let placed = place_skin(path, &app.dirs.skins_dir());
                if let Err(error) = &placed {
                    log::warn!("the demo left {} alone: {error}", path.display());
                }
                if let Ok(name) = placed {
                    app.settings.winamp_window = true;
                    app.settings.skin = Some(name);
                    app.settings.skin_scale = Some(1);
                    app.settings.vis = crate::settings::VisMode::Bars;
                    play_here(app);
                    app.local.playback = crate::player::Playback::Playing;
                    app.winamp.tap.push(&demo_sound(), 1.0);
                    app.winamp.demo_sounding = true;
                }
            }
            // MilkDrop with something to answer, beside a skin: give it
            // after the skin, whose window the Winamp frame then opens from.
            "milkdrop-framed" => {
                app.settings.milkdrop_open = true;
                app.settings.skin_scale = Some(2);
                app.winamp.demo_sounding = true;
            }
            // Full screen lyrics with MilkDrop behind them, on whatever is
            // in the demo's presets folder.
            "lyrics-immersive" => {
                app.demo_lyrics_milkdrop(true);
                app.lyrics = Loadable::Loaded(Some(std::sync::Arc::new(sample_lyrics())));
                app.winamp.demo_sounding = true;
                play_here(app);
                app.local.playback = crate::player::Playback::Playing;
                app.actions.push(crate::model::Action::EnterImmersive);
            }
            "lyrics-milkdrop" | "lyrics-art" => {
                app.demo_lyrics_milkdrop(surface == "lyrics-milkdrop");
                app.lyrics = Loadable::Loaded(Some(std::sync::Arc::new(sample_lyrics())));
                app.winamp.demo_sounding = true;
                play_here(app);
                app.local.playback = crate::player::Playback::Playing;
            }
            "playlist" => app.settings.playlist_open = true,
            "shade" => app.settings.winamp_shaded = true,
            "playlist-shade" => app.settings.playlist_shaded = true,
            "eq" => {
                app.settings.eq_open = true;
                app.settings.eq_on = true;
                app.settings.eq_bands_db = crate::eq::PRESETS[13].bands_db;
            }
            "presets" => app.winamp.open_presets = true,
            // A headphone correction saved as a preset, and in use.
            "eq-user-presets" => {
                let bands_db = [1.2, 0.0, -1.9, -2.0, 0.0, 1.6, 1.6, 2.6, 0.0, -4.4];
                app.settings.eq_user_presets = vec![crate::settings::UserEqPreset {
                    name: "AirPods".into(),
                    preamp_db: -3.0,
                    bands_db,
                }];
                app.settings.eq_on = true;
                app.settings.eq_preamp_db = -3.0;
                app.settings.eq_bands_db = bands_db;
            }
            "art" => app.settings.art_expanded = true,
            "folders" => {
                use crate::player::RootlistEntry;
                let uri = |index: usize| format!("spotify:playlist:pl{index}");
                app.rootlist = vec![
                    RootlistEntry::FolderStart {
                        id: "f1".into(),
                        name: "Focus".into(),
                    },
                    RootlistEntry::Playlist(uri(1)),
                    RootlistEntry::Playlist(uri(2)),
                    RootlistEntry::FolderEnd,
                    RootlistEntry::FolderStart {
                        id: "f2".into(),
                        name: "Weekend".into(),
                    },
                    RootlistEntry::Playlist(uri(3)),
                    RootlistEntry::FolderEnd,
                    RootlistEntry::Playlist(uri(4)),
                    RootlistEntry::Playlist(uri(5)),
                ];
                app.collapsed_folders = vec!["f2".into()];
            }
            "small" => app.settings.skin_scale = Some(1),
            "windows-taskbar" => app.demo_windows_controls = true,
            // With `lyrics-fullscreen-view`: a focused control over the cover.
            "cover-focus" => app.demo_cover_focus = true,
            "start-in-tray" => {
                app.autostart = Some(fastframe_autostart::State::On(
                    fastframe_autostart::Start::Hidden,
                ));
            }
            "compact" => {
                app.settings.sidebar_compact = true;
                app.settings.tracklist_compact = true;
            }
            "eq-shade" => {
                app.settings.eq_open = true;
                app.settings.eq_shaded = true;
            }
            "milkdrop" => app.settings.milkdrop_open = true,
            "pins" => {
                app.settings.pinned_contexts =
                    vec!["spotify:playlist:pl2".into(), "spotify:playlist:pl4".into()];
            }
            "sorted" => {
                app.table_sorts.insert(
                    Page::Playlist("pl1".into()),
                    crate::model::TableSort {
                        column: crate::model::SortColumn::Added,
                        ascending: false,
                    },
                );
            }
            "lyrics"
            | "lyrics-lines"
            | "lyrics-fullscreen"
            | "lyrics-interlude"
            | "lyrics-spicy"
            | "lyrics-minimal"
            | "lyrics-canvas"
            | "lyrics-now-playing-canvas"
            | "lyrics-now-playing"
            | "lyrics-now-playing-open"
            | "lyrics-now-playing-narrow"
            | "lyrics-now-playing-open-narrow"
            | "lyrics-now-playing-expanded"
            | "lyrics-now-playing-expanded-narrow"
            | "lyrics-credits"
            | "lyrics-next-up-peek" => {
                app.lyrics_uri = app.now_playing().map(|now| now.uri);
                // `lyrics` and the real full screen show the word-synced
                // renderer; `lyrics-lines` keeps the older line-synced look
                // for comparison and for tests of line layout.
                let lyrics = if surface == "lyrics-lines" {
                    sample_lyrics()
                } else if surface == "lyrics-interlude" {
                    interlude_sample_lyrics()
                } else {
                    word_sample_lyrics()
                };
                app.lyrics = Loadable::Loaded(Some(std::sync::Arc::new(lyrics)));
                // Spicy's screenshot line, under the credits at the end.
                app.note_lyrics_load(crate::lyrics::LyricsLoad {
                    elapsed: std::time::Duration::from_millis(4),
                    from_cache: true,
                    stale: false,
                });
                app.lyrics_following = true;
                app.show_lyrics_panel = true;
                // A real track with a Spotify Canvas, for checking the moving
                // background. The sample words and cover stay fake.
                if matches!(surface, "lyrics-canvas" | "lyrics-now-playing-canvas") {
                    app.show_lyrics_panel = surface == "lyrics-canvas";
                    app.show_now_playing_panel = true;
                    app.settings.lyrics_width = 360.0;
                    if let Some(remote) = &mut app.remote
                        && let Some(PlayableItem::Track(track)) = &mut remote.state.item
                    {
                        track.id = Some(CANVAS_TRACK.into());
                        track.uri = format!("spotify:track:{CANVAS_TRACK}");
                    }
                }
                // Sit inside the sung line, so a still shot shows the
                // karaoke fill part way through a word.
                if let Some(remote) = &mut app.remote {
                    remote.state.progress_ms = Some(80_400);
                }
                // The six shots: the Now Playing panel with its lyrics card
                // (`lyrics-now-playing*`), that card expanded over the panel
                // (`*-expanded*`), and the Lyrics view with Now Playing beside
                // it (`*-open*`), each normal and narrow.
                if matches!(
                    surface,
                    "lyrics-now-playing"
                        | "lyrics-now-playing-open"
                        | "lyrics-now-playing-narrow"
                        | "lyrics-now-playing-open-narrow"
                        | "lyrics-now-playing-expanded"
                        | "lyrics-now-playing-expanded-narrow"
                ) {
                    app.now_playing_lyrics_expanded = surface.contains("expanded");
                    app.settings.lyrics_width = if surface.contains("narrow") {
                        280.0
                    } else {
                        360.0
                    };
                    app.show_now_playing_panel = true;
                    app.show_lyrics_panel = surface.contains("open");
                    app.local.position_ms = 80_400;
                    app.local.position_at = None;
                    if let Some(remote) = &mut app.remote {
                        remote.state.progress_ms = Some(80_400);
                    }
                }
                if surface == "lyrics-interlude" {
                    app.settings.lyrics_width = 360.0;
                    app.local.position_ms = 82_500;
                    app.local.position_at = None;
                    if let Some(remote) = &mut app.remote {
                        remote.state.progress_ms = Some(82_500);
                    }
                }
                if surface == "lyrics-credits" {
                    // Fictional names, no links to real people's accounts.
                    app.settings.lyrics_show_credits = false;
                    app.local.position_ms = 132_000;
                    app.local.position_at = None;
                    if let Some(remote) = &mut app.remote {
                        remote.state.progress_ms = Some(132_000);
                    }
                }
                if surface == "lyrics-next-up-peek" {
                    let end = app
                        .now_playing()
                        .map_or(170_000, |now| now.duration_ms.saturating_sub(10_000));
                    app.local.position_ms = end;
                    app.local.position_at = None;
                    if let Some(remote) = &mut app.remote {
                        remote.state.progress_ms = Some(end);
                    }
                }
                if matches!(surface, "lyrics-spicy" | "lyrics-minimal") {
                    if surface == "lyrics-minimal" {
                        app.settings.lyrics_style = crate::settings::LyricsStyle::Bloom;
                    }
                    app.settings.lyrics_width = 360.0;
                    app.local.position_ms = 80_400;
                    app.local.position_at = None;
                    if let Some(remote) = &mut app.remote {
                        remote.state.progress_ms = Some(80_400);
                    }
                }
                if surface == "lyrics-fullscreen" {
                    app.actions.push(Action::SetLyricsFullscreen(true));
                }
            }
            // Right-click menus that lift what they are opened on. With
            // `--demo-click` and `--demo-right-click`.
            "held-menus" => app.settings.held_menus = true,
            // Full-screen lyrics drawn in the window as it is, for shots at
            // a chosen size, which a real full screen would override.
            "lyrics-fullscreen-view"
            | "lyrics-fullscreen-instrumental"
            | "lyrics-words-fullscreen-view"
            | "lyrics-words-fullscreen-peek"
            | "lyrics-fullscreen-canvas" => {
                app.lyrics_uri = app.now_playing().map(|now| now.uri);
                let mut lyrics = if matches!(
                    surface,
                    "lyrics-words-fullscreen-view" | "lyrics-words-fullscreen-peek"
                ) {
                    word_sample_lyrics()
                } else {
                    sample_lyrics()
                };
                lyrics.instrumental = surface == "lyrics-fullscreen-instrumental";
                app.lyrics = Loadable::Loaded(Some(std::sync::Arc::new(lyrics)));
                app.lyrics_following = true;
                app.show_lyrics_panel = true;
                // A real track with a Canvas, for the cover player in full
                // screen; the sample words and cover stay fake.
                if surface == "lyrics-fullscreen-canvas"
                    && let Some(remote) = &mut app.remote
                    && let Some(PlayableItem::Track(track)) = &mut remote.state.item
                {
                    track.id = Some(CANVAS_TRACK.into());
                    track.uri = format!("spotify:track:{CANVAS_TRACK}");
                }
                // Sit inside the sung line here too, so the fill is visible
                // part way through a word rather than almost done.
                if let Some(remote) = &mut app.remote {
                    remote.state.progress_ms = Some(80_400);
                }
                // The last stretch of the song, where the Up Next card shows
                // at the foot of the words.
                if surface == "lyrics-words-fullscreen-peek" {
                    let end = app
                        .now_playing()
                        .map_or(170_000, |now| now.duration_ms.saturating_sub(10_000));
                    app.local.position_ms = end;
                    app.local.position_at = None;
                    if let Some(remote) = &mut app.remote {
                        remote.state.progress_ms = Some(end);
                    }
                }
                app.lyrics_fullscreen = Some(false);
            }
            // The sample song with a romanisation and a translation, which
            // the sample lyrics lack. Give it after a lyrics surface;
            // `lyrics-romanised-replace` also sets Romanisation to Replace
            // the line.
            "lyrics-romanised" | "lyrics-romanised-replace" => {
                if let Loadable::Loaded(Some(lyrics)) = &mut app.lyrics {
                    romanise_sample(std::sync::Arc::make_mut(lyrics));
                }
                if surface == "lyrics-romanised-replace" {
                    app.settings.lyrics_romanization_display =
                        crate::settings::RomanizationDisplay::Replace;
                }
            }
            // The translation dialog, and the share card with a cover.
            "translate-setup" => app.actions.push(Action::OpenTranslationSetup),
            // Translated lyrics, without asking anyone. Give it after `lyrics`.
            "lyrics-translated" => {
                app.settings.lyrics_translate = true;
                if let Loadable::Loaded(Some(lyrics)) = &mut app.lyrics {
                    let lines = [
                        "Laat de radio maar zacht aan staan",
                        "We hoeven nergens heen vannacht",
                        "En de weg is lang en breed",
                    ];
                    let words = std::sync::Arc::make_mut(lyrics);
                    let sung = words.lines.iter_mut().filter(|line| !line.text.is_empty());
                    for (line, text) in sung.zip(lines.iter().cycle()) {
                        line.translated = Some((*text).to_owned());
                    }
                }
            }
            "share-lyrics" => app.actions.push(Action::ShareLyrics),
            // All credits held at the foot of the words, and the sung line
            // near their top; give either after a lyrics surface.
            "lyrics-pinned-credits" => {
                app.settings.lyrics_pinned_credits = crate::settings::PinnedCredits::Full;
            }
            "lyrics-line-at-top" => app.settings.lyrics_line_at_top = true,
            "lyrics-handover" => {
                app.settings.lyrics_line_motion = crate::settings::LineMotion::Handover;
            }
            // The sung line in the player bar; give it after `lyrics`.
            "lyric-line-in-bar" => app.settings.lyrics_line_in_player_bar = true,
            // Emoji in titles, artists, playlist names and lyrics: joined
            // sequences, skin tones, flags and keycaps. Give it after
            // `lyrics` to put emoji in the words too.
            "emoji" => {
                let titles = [
                    ("Road Trip 🚗💨", "The Wanderers 🌵"),
                    ("Family 👨‍👩‍👧 Sunday", "Kasia 👋🏽"),
                    ("🇮🇹 Estate", "Nove 9️⃣"),
                    ("Heartbeat ❤️‍🔥", "Pulse"),
                    ("Rainbow 🏳️‍🌈 Parade", "Colours ✨"),
                    ("Night Drive 🌙", "Neon 🎧"),
                ];
                let rename = |track: &mut Track, (title, artist): (&str, &str)| {
                    track.name = title.to_string();
                    if let Some(first) = track.artists.first_mut() {
                        first.name = artist.to_string();
                    }
                };
                if let Some(page) = app.playlist_pages.get_mut("pl1") {
                    for (entry, names) in page.items.items.iter_mut().zip(titles) {
                        if let Some(PlayableItem::Track(track)) = &mut entry.item {
                            rename(track, names);
                        }
                    }
                    page.items.revision += 1;
                }
                if let Loadable::Loaded(queue) = &mut app.queue {
                    for (item, names) in queue.queue.iter_mut().zip(titles) {
                        if let PlayableItem::Track(track) = item {
                            rename(track, names);
                        }
                    }
                }
                if let Some(remote) = &mut app.remote
                    && let Some(PlayableItem::Track(track)) = &mut remote.state.item
                {
                    rename(track, titles[0]);
                }
                if let Some(track) = app.track_cache.get_mut("trk0") {
                    rename(track, titles[0]);
                }
                if let Loadable::Loaded(playlists) = &mut app.library.playlists {
                    let names = ["☕ Morning", "Gym 💪🏿", "🎄 Christmas"];
                    for (playlist, name) in playlists.iter_mut().skip(3).zip(names) {
                        playlist.name = name.to_string();
                    }
                }
                // Text fields: the top bar's search and, with `create`, the
                // new playlist's name.
                app.search.query = "road trip 🚗".into();
                if let Some(Dialog::CreatePlaylist { name, .. }) = &mut app.dialog {
                    *name = "Autumn drives 🍂🚗".into();
                }
                if let Loadable::Loaded(Some(lyrics)) = &mut app.lyrics {
                    let lyrics = std::sync::Arc::make_mut(lyrics);
                    let marks = ["🌃", "🪟", "📻", "🛣️", "⛽", "🗺️", "🌌", "🥰"];
                    for (line, mark) in lyrics.lines.iter_mut().zip(marks.iter().cycle()) {
                        line.text = format!("{} {mark}", line.text);
                    }
                }
            }
            // Titles in scripts the interface font does not cover.
            "scripts" => {
                let titles = [
                    ("\u{591c}\u{306b}\u{99c6}\u{3051}\u{308b}", "YOASOBI"),
                    (
                        "\u{8d77}\u{98ce}\u{4e86}",
                        "\u{4e70}\u{8fa3}\u{6912}\u{4e5f}\u{7528}\u{5238}",
                    ),
                    (
                        "\u{bd04}\u{c5ec}\u{b984}\u{ac00}\u{c744}\u{aca8}\u{c6b8} (Still Life)",
                        "BIGBANG",
                    ),
                    (
                        "\u{6253}\u{4e0a}\u{82b1}\u{706b}",
                        "DAOKO, \u{7c73}\u{6d25}\u{7384}\u{5e2b}",
                    ),
                    (
                        "\u{5149}\u{5e74}\u{4e4b}\u{5916}",
                        "G.E.M. \u{9093}\u{7d2b}\u{68cb}",
                    ),
                    ("\u{bc24}\u{d3b8}\u{c9c0}", "IU"),
                    ("Lemon", "\u{7c73}\u{6d25}\u{7384}\u{5e2b}"),
                    (
                        "\u{7ea2}\u{8272}\u{9ad8}\u{8ddf}\u{978b}",
                        "\u{8521}\u{5065}\u{96c5}",
                    ),
                ];
                let rename = |track: &mut Track, (title, artist): (&str, &str)| {
                    track.name = title.to_string();
                    track.artists = vec![ArtistRef {
                        id: None,
                        name: artist.to_string(),
                        uri: None,
                    }];
                };
                if let Some(page) = app.playlist_pages.get_mut("pl1") {
                    for (entry, names) in page.items.items.iter_mut().zip(titles) {
                        if let Some(PlayableItem::Track(track)) = &mut entry.item {
                            rename(track, names);
                        }
                    }
                }
                if let Loadable::Loaded(queue) = &mut app.queue {
                    for (item, names) in queue.queue.iter_mut().zip(titles) {
                        if let PlayableItem::Track(track) = item {
                            rename(track, names);
                        }
                    }
                }
                if let Some(remote) = &mut app.remote
                    && let Some(PlayableItem::Track(track)) = &mut remote.state.item
                {
                    rename(track, titles[0]);
                }
                if let Some(track) = app.track_cache.get_mut("trk0") {
                    rename(track, titles[0]);
                }
                if let Loadable::Loaded(playlists) = &mut app.library.playlists {
                    let names = [
                        "\u{901a}\u{52e4}\u{306e}BGM",
                        "\u{7761}\u{524d}\u{6b4c}\u{5355}",
                        "\u{cd9c}\u{adfc}\u{ae38} \u{d50c}\u{b808}\u{c774}\u{b9ac}\u{c2a4}\u{d2b8}",
                    ];
                    for (playlist, name) in playlists.iter_mut().skip(3).zip(names) {
                        playlist.name = name.to_string();
                    }
                }
            }
            // A Spotify app of one's own, in use.
            "faster" => {
                let id = "8f2c1d0e4a6b4c3d9e7f5a1b2c3d4e5f".to_string();
                app.settings.web_client_id = Some(id.clone());
                app.web_app = Some(id);
            }
            _ => {}
        }
    }
    // Fixtures assign panel flags directly, bypassing the toggles' mutual
    // exclusion: the queue wins, so staged states never show both right panels.
    if app.show_queue_panel {
        app.show_now_playing_panel = false;
        app.show_friends_panel = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::AppOptions;
    use crate::paths::AppDirs;
    use crate::settings::Settings;
    use std::sync::Arc;

    fn accessible_app(name: &str) -> (egui::Context, App) {
        let root =
            std::env::temp_dir().join(format!("rustispot-a11y-{name}-{}", std::process::id()));
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        let waker = crate::backend::Waker::default();
        waker.attach(&ctx);
        let mut app = App::new(
            &waker,
            AppDirs {
                config: root.join("config"),
                state: root.join("state"),
                cache: root.join("cache"),
            },
            Settings::default(),
            AppOptions {
                media_controls: false,
                restore_sign_in: false,
                tray: false,
                autostart: false,
            },
        );
        app.attach(&ctx);
        populate(&mut app);
        // These frames never advance the clock or take pictures.
        app.reveal_theme_changes = false;
        (ctx, app)
    }

    /// #576: the Library heading never runs under the header's buttons. It
    /// shrinks a little for a long translation and gives way entirely in
    /// the narrowest sidebar, but stays where there is room.
    #[test]
    fn the_library_heading_never_overlaps_its_buttons() {
        fn texts(shape: &egui::epaint::Shape, out: &mut Vec<(String, egui::Rect)>) {
            match shape {
                egui::epaint::Shape::Text(text) => out.push((
                    text.galley.job.text.clone(),
                    text.galley.rect.translate(text.pos.to_vec2()),
                )),
                egui::epaint::Shape::Vec(shapes) => {
                    shapes.iter().for_each(|shape| texts(shape, out));
                }
                _ => {}
            }
        }
        for locale in [crate::i18n::Locale::English, crate::i18n::Locale::German] {
            for width in [crate::ui::SIDEBAR_MIN_WIDTH, 250.0, 420.0] {
                let (ctx, mut app) = accessible_app("library-heading");
                app.locale = locale;
                app.settings.sidebar_width = width;
                let heading = crate::i18n::gettext(locale, "Your Library").into_owned();
                let create = crate::i18n::gettext(locale, "Create a playlist").into_owned();
                let mut last = None;
                for _ in 0..2 {
                    let mut output = ctx.run_ui(
                        egui::RawInput {
                            screen_rect: Some(egui::Rect::from_min_size(
                                egui::Pos2::ZERO,
                                egui::vec2(1280.0, 800.0),
                            )),
                            ..Default::default()
                        },
                        |ui| app.frame_ui(ui),
                    );
                    output.textures_delta.clear();
                    last = Some(output);
                }
                let output = last.unwrap();
                let mut drawn = Vec::new();
                output
                    .shapes
                    .iter()
                    .for_each(|shape| texts(&shape.shape, &mut drawn));
                let label = drawn
                    .iter()
                    .find(|(text, rect)| *text == heading && rect.top() < 300.0)
                    .map(|(_, rect)| *rect);
                let tree = output.platform_output.accesskit_update.unwrap();
                let button = tree
                    .nodes
                    .iter()
                    .find(|(_, node)| node.label() == Some(create.as_str()))
                    .and_then(|(_, node)| node.bounds())
                    .expect("the Create a playlist button");
                if let Some(label) = label {
                    assert!(
                        f64::from(label.right()) + 10.0 <= button.x0,
                        "{locale:?} at {width}: the heading ends at {} but the button starts at {}",
                        label.right(),
                        button.x0
                    );
                }
                if width >= 250.0 {
                    assert!(
                        label.is_some(),
                        "{locale:?} at {width}: the heading has room"
                    );
                }
                app.backend.shutdown();
            }
        }
    }

    /// Folding the library into the cover rail eases the panel width instead
    /// of jumping from the open shelf to the rail in one frame.
    #[test]
    fn folding_the_library_eases_the_sidebar_width() {
        fn draw(ctx: &egui::Context, app: &mut App, time: f64) {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1280.0, 800.0),
                    )),
                    time: Some(time),
                    predicted_dt: 1.0 / 60.0,
                    ..Default::default()
                },
                |ui| app.frame_ui(ui),
            );
            output.textures_delta.clear();
        }
        fn sidebar_width(ctx: &egui::Context) -> f32 {
            egui::containers::panel::PanelState::load(ctx, crate::ui::root_panel_id("sidebar"))
                .unwrap()
                .size()
                .x
        }

        let (ctx, mut app) = accessible_app("sidebar-rail-fold");
        app.settings.sidebar_width = 250.0;
        for step in 0..3 {
            draw(&ctx, &mut app, step as f64 / 60.0);
        }
        let open = sidebar_width(&ctx);
        assert!(
            (open - 250.0).abs() < 1.0,
            "the open library keeps the chosen width, got {open}"
        );

        app.settings.sidebar_rail = true;
        draw(&ctx, &mut app, 3.0 / 60.0);
        draw(&ctx, &mut app, 3.0 / 60.0 + 0.08);
        let mid = sidebar_width(&ctx);
        assert!(
            mid < open - 8.0 && mid > crate::ui::sidebar::RAIL_WIDTH + 8.0,
            "mid-fold the sidebar is between open and rail, got {mid} from {open}"
        );

        draw(&ctx, &mut app, 3.0 / 60.0 + 0.40);
        let rail = sidebar_width(&ctx);
        assert!(
            (rail - crate::ui::sidebar::RAIL_WIDTH).abs() < 1.0,
            "the settled rail is {} points wide, got {rail}",
            crate::ui::sidebar::RAIL_WIDTH
        );
        app.backend.shutdown();
    }

    /// A scrolled compact shelf keeps the same playlist at the top of the
    /// rail, even though compact rows and rail covers have different pitches.
    #[test]
    fn folding_a_scrolled_compact_list_keeps_the_visible_playlist() {
        fn draw(
            ctx: &egui::Context,
            app: &mut App,
            time: f64,
            events: Vec<egui::Event>,
        ) -> egui::FullOutput {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1280.0, 420.0),
                    )),
                    time: Some(time),
                    predicted_dt: 1.0 / 60.0,
                    events,
                    ..Default::default()
                },
                |ui| app.frame_ui(ui),
            );
            output.textures_delta.clear();
            output
        }
        fn playlist_top(output: &egui::FullOutput, name: &str) -> f32 {
            let tree = output
                .platform_output
                .accesskit_update
                .as_ref()
                .expect("accesskit tree");
            tree.nodes
                .iter()
                .find(|(_, node)| {
                    node.role() == egui::accesskit::Role::Button
                        && node.label() == Some(name)
                        && node.bounds().is_some_and(|bounds| bounds.x0 < 250.0)
                })
                .and_then(|(_, node)| node.bounds())
                .unwrap_or_else(|| panic!("missing visible playlist {name}"))
                .y0 as f32
        }

        let (ctx, mut app) = accessible_app("sidebar-rail-fold-scroll");
        app.settings.sidebar_compact = true;
        app.settings.sidebar_width = 250.0;
        for step in 0..3 {
            draw(&ctx, &mut app, step as f64 / 60.0, Vec::new());
        }

        let hover = egui::pos2(80.0, 220.0);
        let mut time = 3.0 / 60.0;
        draw(&ctx, &mut app, time, vec![egui::Event::PointerMoved(hover)]);
        let name = "Deep work";
        let mut before = None;
        for _ in 0..24 {
            time += 1.0 / 60.0;
            let output = draw(
                &ctx,
                &mut app,
                time,
                vec![
                    egui::Event::PointerMoved(hover),
                    egui::Event::MouseWheel {
                        unit: egui::MouseWheelUnit::Point,
                        delta: egui::vec2(0.0, -48.0),
                        phase: egui::TouchPhase::Move,
                        source: egui::MouseWheelSource::Unknown,
                        modifiers: egui::Modifiers::NONE,
                    },
                ],
            );
            let visible = output
                .platform_output
                .accesskit_update
                .as_ref()
                .and_then(|tree| {
                    tree.nodes.iter().find_map(|(_, node)| {
                        (node.role() == egui::accesskit::Role::Button && node.label() == Some(name))
                            .then(|| node.bounds())
                            .flatten()
                    })
                });
            if visible.is_some_and(|bounds| bounds.y0 < 280.0) {
                before = Some(output);
                break;
            }
        }
        let before = before.unwrap_or_else(|| panic!("scrolling never brought {name} upward"));
        app.settings.sidebar_rail = true;
        time += 1.0 / 60.0;
        draw(&ctx, &mut app, time, Vec::new());
        time += 0.08;
        draw(&ctx, &mut app, time, Vec::new());
        // The fold keeps the row crossing the top of the list. Rail rows are
        // taller, so the rows under it move further down.
        let anchor = match crate::ui::sidebar::fold_anchor(&ctx).expect("a fold anchor") {
            Page::LikedSongs => "Liked Songs".to_owned(),
            Page::Playlist(id) => match &app.library.playlists {
                Loadable::Loaded(playlists) => playlists
                    .iter()
                    .find(|playlist| playlist.id == id)
                    .expect("the anchored playlist")
                    .name
                    .clone(),
                _ => panic!("the demo's playlists are loaded"),
            },
            other => panic!("unexpected anchor {other:?}"),
        };
        let open_top = playlist_top(&before, &anchor);
        time += 0.40;
        let rail = draw(&ctx, &mut app, time, Vec::new());
        let rail_top = playlist_top(&rail, &anchor);
        assert!(
            (rail_top - open_top).abs() < 36.0,
            "folding should keep {anchor} near {open_top}, got {rail_top}"
        );

        app.settings.sidebar_rail = false;
        time += 1.0 / 60.0;
        draw(&ctx, &mut app, time, Vec::new());
        time += 0.40;
        let opened = draw(&ctx, &mut app, time, Vec::new());
        let opened_top = playlist_top(&opened, &anchor);
        assert!(
            (opened_top - open_top).abs() < 36.0,
            "opening should restore {anchor} near {open_top}, got {opened_top}"
        );
        app.backend.shutdown();
    }

    #[test]
    fn duplicate_dialog_buttons_fit_and_emit_the_selected_action() {
        use crate::i18n::{Locale, gettext};
        use egui::accesskit::Role;
        for locale in [Locale::English, Locale::German, Locale::French] {
            for width in [640.0, 1280.0] {
                for label in ["Skip duplicates", "Add anyway", "Cancel"] {
                    let (ctx, mut app) = accessible_app("duplicate-buttons");
                    app.locale = locale;
                    app.dialog = Some(Dialog::ConfirmPlaylistDuplicates {
                        playlist_id: "pl1".into(),
                        playlist_name: "Long Way Home".into(),
                        items: vec![PlayableItem::Track(track(1)), PlayableItem::Track(track(2))],
                        position: Some(3),
                        duplicate_uris: vec![track(1).uri],
                        duplicate_check_complete: true,
                    });
                    let render = |app: &mut App, events| {
                        let mut output = ctx.run_ui(
                            egui::RawInput {
                                screen_rect: Some(egui::Rect::from_min_size(
                                    egui::Pos2::ZERO,
                                    egui::vec2(width, 720.0),
                                )),
                                events,
                                ..Default::default()
                            },
                            |ui| crate::ui::show(app, ui),
                        );
                        output.textures_delta.clear();
                        output.platform_output.accesskit_update.unwrap()
                    };
                    render(&mut app, vec![]);
                    let tree = render(&mut app, vec![]);
                    let mut bounds = Vec::new();
                    for name in ["Skip duplicates", "Add anyway", "Cancel"] {
                        let translated = gettext(locale, name);
                        let id = accessible_node(&tree, &translated, Role::Button);
                        let rect = tree
                            .nodes
                            .iter()
                            .find(|(node, _)| *node == id)
                            .unwrap()
                            .1
                            .bounds()
                            .unwrap();
                        assert!(rect.x0 >= 0.0 && rect.x1 <= f64::from(width));
                        assert!(rect.y0 >= 0.0 && rect.y1 <= 720.0);
                        for other in &bounds {
                            assert!(
                                rect.intersect(*other).area() <= 0.0,
                                "{locale:?}: duplicate buttons overlap"
                            );
                        }
                        bounds.push(rect);
                    }
                    app.actions.clear();
                    let button = accessible_node(&tree, &gettext(locale, label), Role::Button);
                    render(
                        &mut app,
                        vec![accessible_action(
                            button,
                            egui::accesskit::Action::Click,
                            None,
                        )],
                    );
                    match label {
                        "Skip duplicates" => assert!(matches!(app.actions.as_slice(),
                            [Action::SkipPlaylistDuplicates { position: Some(3), items, duplicate_uris, .. }]
                                if items.len() == 2 && duplicate_uris == &[track(1).uri])),
                        "Add anyway" => assert!(matches!(app.actions.as_slice(),
                            [Action::ConfirmAddToPlaylist { position: Some(3), items, .. }] if items.len() == 2)),
                        _ => assert!(matches!(app.actions.as_slice(), [Action::CloseDialog])),
                    }
                    app.backend.shutdown();
                }
            }
        }
    }

    #[test]
    fn incomplete_duplicate_checks_disable_only_skipping() {
        let (ctx, mut app) = accessible_app("duplicate-check-failed");
        app.dialog = Some(Dialog::ConfirmPlaylistDuplicates {
            playlist_id: "pl1".into(),
            playlist_name: "Long Way Home".into(),
            items: vec![PlayableItem::Track(track(1)), PlayableItem::Track(track(2))],
            position: Some(3),
            duplicate_uris: vec![track(1).uri],
            duplicate_check_complete: false,
        });
        let _ = accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        for label in ["Skip duplicates", "Add anyway", "Cancel"] {
            let id = accessible_node(&tree, label, egui::accesskit::Role::Button);
            let node = &tree.nodes.iter().find(|(node, _)| *node == id).unwrap().1;
            assert_eq!(node.is_disabled(), label == "Skip duplicates");
        }
        app.actions.clear();
        let id = accessible_node(&tree, "Skip duplicates", egui::accesskit::Role::Button);
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1280.0, 800.0),
                )),
                events: vec![accessible_action(id, egui::accesskit::Action::Click, None)],
                ..Default::default()
            },
            |ui| crate::ui::show(&mut app, ui),
        );
        output.textures_delta.clear();
        assert!(
            app.actions.is_empty(),
            "disabled skip must not dispatch an action before application"
        );
        app.backend.shutdown();
    }

    #[test]
    fn change_cover_button_dispatches_the_native_picker_action() {
        let (ctx, mut app) = accessible_app("cover-button");
        app.dialog = Some(Dialog::EditPlaylist {
            id: "pl1".into(),
            name: "Test".into(),
            description: String::new(),
            public: Some(false),
            cover: Default::default(),
        });
        let _ = accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let button = accessible_node(&tree, "Change cover", egui::accesskit::Role::Button);
        let _ = accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(
                button,
                egui::accesskit::Action::Click,
                None,
            )],
        );
        let Some(Dialog::EditPlaylist { cover, .. }) = &app.dialog else {
            panic!()
        };
        assert!(cover.request.is_some());
        app.backend.shutdown();
    }

    #[test]
    fn cover_editing_fits_large_and_narrow_windows_in_both_themes() {
        for (width, height) in [(1240.0, 800.0), (760.0, 520.0)] {
            for light in [false, true] {
                let (ctx, mut app) = accessible_app("cover-dialog");
                app.open(Page::Playlist("pl1".into()));
                app.dialog = Some(Dialog::EditPlaylist {
                    id: "pl1".into(),
                    name: "Test".into(),
                    description: String::new(),
                    public: Some(false),
                    cover: Default::default(),
                });
                if light {
                    app.settings.theme = crate::settings::ThemeChoice::Light;
                    app.actions.push(Action::SettingsChanged);
                }
                if let Some(Dialog::EditPlaylist { cover, .. }) = &mut app.dialog {
                    cover.error = Some("Spotify refused this cover. Check that you own the playlist, then sign in again to grant image upload permission.".into());
                }
                for _ in 0..3 {
                    let mut output = ctx.run_ui(
                        egui::RawInput {
                            screen_rect: Some(egui::Rect::from_min_size(
                                egui::Pos2::ZERO,
                                egui::vec2(width, height),
                            )),
                            ..Default::default()
                        },
                        |ui| app.frame_ui(ui),
                    );
                    output.textures_delta.clear();
                }
                let rect = app.dialog_rect.unwrap();
                assert!(rect.left() >= 0.0 && rect.top() >= 0.0, "{rect:?}");
                assert!(rect.right() <= width && rect.bottom() <= height, "{rect:?}");
                app.backend.shutdown();
            }
        }
    }

    fn accessible_frame(
        ctx: &egui::Context,
        app: &mut App,
        events: Vec<egui::Event>,
    ) -> egui::accesskit::TreeUpdate {
        accessible_frame_height(ctx, app, events, 800.0)
    }

    fn accessible_frame_height(
        ctx: &egui::Context,
        app: &mut App,
        events: Vec<egui::Event>,
        height: f32,
    ) -> egui::accesskit::TreeUpdate {
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1280.0, height),
                )),
                events,
                ..Default::default()
            },
            |ui| app.frame_ui(ui),
        );
        output.textures_delta.clear();
        output
            .platform_output
            .accesskit_update
            .expect("screen-reader tree")
    }

    #[test]
    fn artist_upcoming_card_opens_countdown_without_saving_or_playing() {
        let (ctx, mut app) = accessible_app("artist-upcoming");
        let uri = "spotify:prerelease:08LfxqlFRyEpd5h32mB8ho";
        let release_unix = Timestamp::now().as_second() + 14 * 86400;
        app.artist_prereleases.insert(
            artist(0).uri,
            crate::prerelease::UpcomingRelease {
                uri: uri.into(),
                name: "A new chapter".into(),
                images: image(1),
                release_unix,
            },
        );
        app.open(Page::Artist("art0".into()));
        let _ = accessible_frame_height(&ctx, &mut app, vec![], 1200.0);
        let tree = accessible_frame_height(&ctx, &mut app, vec![], 1200.0);
        let button = tree
            .nodes
            .iter()
            .find(|(_, node)| {
                node.role() == egui::accesskit::Role::Button
                    && node
                        .label()
                        .is_some_and(|label| label.starts_with("Release countdown: A new chapter"))
            })
            .expect("upcoming release is an accessible button")
            .0;
        let saved_before = app.saved.clone();
        let playing_before = app.playing_context_uri().map(|uri| uri.into_owned());
        let _ = accessible_frame_height(
            &ctx,
            &mut app,
            vec![accessible_action(
                button,
                egui::accesskit::Action::Click,
                None,
            )],
            1200.0,
        );
        assert_eq!(app.pending_spotify_link(), Some(uri));
        assert_eq!(
            app.saved, saved_before,
            "opening the countdown does not pre-save"
        );
        assert_eq!(
            app.playing_context_uri().as_deref(),
            playing_before.as_deref(),
            "opening the countdown does not play"
        );
        app.backend.shutdown();
    }

    fn accessible_node(
        tree: &egui::accesskit::TreeUpdate,
        label: &str,
        role: egui::accesskit::Role,
    ) -> egui::accesskit::NodeId {
        use egui::accesskit::Role;
        // fastframe-ui names its menu rows menu items, its checked menu
        // rows menu item check boxes and its switches switches, where
        // RustiSpot's own widgets said button and check box.
        let same = |found: Role| {
            found == role
                || (role == Role::Button
                    && matches!(found, Role::MenuItem | Role::MenuItemCheckBox))
                || (role == Role::CheckBox
                    && matches!(found, Role::Switch | Role::MenuItemCheckBox))
        };
        tree.nodes
            .iter()
            .find(|(_, node)| node.label() == Some(label) && same(node.role()))
            .unwrap_or_else(|| {
                let named: Vec<_> = tree
                    .nodes
                    .iter()
                    .filter_map(|(_, node)| Some((node.label()?, node.role())))
                    .collect();
                panic!("missing {label:?} with role {role:?} among {named:?}")
            })
            .0
    }

    fn accessible_action(
        target: egui::accesskit::NodeId,
        action: egui::accesskit::Action,
        data: Option<egui::accesskit::ActionData>,
    ) -> egui::Event {
        egui::Event::AccessKitActionRequest(egui::accesskit::ActionRequest {
            target_tree: egui::accesskit::TreeId::ROOT,
            target_node: target,
            action,
            data,
        })
    }

    fn keyboard(key: egui::Key, modifiers: egui::Modifiers) -> egui::Event {
        egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        }
    }

    #[test]
    fn accessible_navigation_and_pause_work_without_a_pointer() {
        use egui::accesskit::{Action, Role};
        let (ctx, mut app) = accessible_app("navigate");
        accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let liked = accessible_node(&tree, "Liked Songs", Role::Button);
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(liked, Action::Click, None)],
        );
        assert_eq!(app.page(), &Page::LikedSongs);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let pause = accessible_node(&tree, "Pause", Role::Button);
        assert!(app.believed_playing());
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(pause, Action::Focus, None)],
        );
        let tree = accessible_frame(
            &ctx,
            &mut app,
            vec![keyboard(egui::Key::Space, egui::Modifiers::NONE)],
        );
        assert!(
            !app.believed_playing(),
            "focused Space must pause once, without firing the global shortcut too"
        );
        assert_eq!(tree.focus, pause);
        app.backend.shutdown();
    }

    /// #990: Page Up/Down scroll the main page, Home/End jump to its ends.
    /// The selection, page, navigation history and playback state stay put,
    /// at a normal and a narrow window size in both themes.
    #[test]
    fn page_navigation_scrolls_the_main_page() {
        let command = if cfg!(target_os = "macos") {
            egui::Modifiers::MAC_CMD | egui::Modifiers::COMMAND
        } else {
            egui::Modifiers::CTRL | egui::Modifiers::COMMAND
        };
        for (width, height) in [(1280.0, 800.0), (800.0, 600.0)] {
            for light in [false, true] {
                let (ctx, mut app) =
                    accessible_app(&format!("page-navigation-{width}x{height}-{light}"));
                let page = Page::Playlist("pl1".into());
                app.open(page.clone());
                app.settings.theme = if light {
                    crate::settings::ThemeChoice::Light
                } else {
                    crate::settings::ThemeChoice::Dark
                };
                app.actions.push(Action::SettingsChanged);
                let scrolled = egui::Id::unique(("page-scrolled", page.encode()));
                let mut time = 0.0;
                let mut frame = |app: &mut App, events: Vec<egui::Event>| -> f32 {
                    time += 1.0 / 60.0;
                    let mut output = ctx.run_ui(
                        egui::RawInput {
                            screen_rect: Some(egui::Rect::from_min_size(
                                egui::Pos2::ZERO,
                                egui::vec2(width, height),
                            )),
                            time: Some(time),
                            events,
                            ..Default::default()
                        },
                        |ui| app.frame_ui(ui),
                    );
                    output.textures_delta.clear();
                    ctx.data(|data| data.get_temp::<f32>(scrolled))
                        .unwrap_or(0.0)
                };
                let settle =
                    |app: &mut App, frame: &mut dyn FnMut(&mut App, Vec<egui::Event>) -> f32| {
                        let mut offset = 0.0;
                        for _ in 0..30 {
                            offset = frame(app, vec![]);
                        }
                        offset
                    };
                let press = |app: &mut App,
                             frame: &mut dyn FnMut(&mut App, Vec<egui::Event>) -> f32,
                             key: egui::Key| {
                    frame(app, vec![keyboard(key, egui::Modifiers::NONE)]);
                    settle(app, frame)
                };

                settle(&mut app, &mut frame);
                assert_eq!(
                    frame(&mut app, vec![]),
                    0.0,
                    "{width}x{height} light={light}"
                );
                assert_eq!(
                    app.palette.dark, !light,
                    "{width}x{height} light={light}: the theme applied"
                );

                // A real selection: Ctrl+A picks every song in the list.
                frame(&mut app, vec![keyboard(egui::Key::A, command)]);
                let selection = app.picked_rows(&page).cloned();
                assert!(
                    selection.as_ref().is_some_and(|rows| rows.len() > 10),
                    "{width}x{height} light={light}: the demo playlist selects"
                );
                let history = app.history.clone();
                let playing = app.now_playing().map(|now| (now.uri, now.playing));

                let first = press(&mut app, &mut frame, egui::Key::PageDown);
                assert!(
                    first > 0.0,
                    "{width}x{height} light={light}: Page Down scrolls"
                );
                let second = press(&mut app, &mut frame, egui::Key::PageDown);
                assert!(
                    second >= first,
                    "{width}x{height} light={light}: another Page Down grows or clamps"
                );
                let back = press(&mut app, &mut frame, egui::Key::PageUp);
                assert!(
                    back < second,
                    "{width}x{height} light={light}: Page Up moves back up"
                );
                let bottom = press(&mut app, &mut frame, egui::Key::End);
                assert!(
                    bottom > second,
                    "{width}x{height} light={light}: End reaches the bottom"
                );
                let again = press(&mut app, &mut frame, egui::Key::PageDown);
                assert_eq!(
                    again, bottom,
                    "{width}x{height} light={light}: Page Down past the bottom stays"
                );
                let top = press(&mut app, &mut frame, egui::Key::Home);
                assert_eq!(
                    top, 0.0,
                    "{width}x{height} light={light}: Home returns to the top"
                );

                assert_eq!(
                    app.picked_rows(&page).cloned(),
                    selection,
                    "{width}x{height} light={light}: scrolling keeps the selection"
                );
                assert_eq!(
                    app.page(),
                    &page,
                    "{width}x{height} light={light}: page scrolling keeps the current page"
                );
                assert_eq!(
                    app.history, history,
                    "{width}x{height} light={light}: page scrolling keeps navigation history"
                );
                assert_eq!(
                    app.now_playing().map(|now| (now.uri, now.playing)),
                    playing,
                    "{width}x{height} light={light}: page scrolling keeps playback unchanged"
                );

                // An open dialog owns the keys.
                app.dialog = Some(Dialog::Shortcuts);
                let offset = press(&mut app, &mut frame, egui::Key::PageDown);
                assert_eq!(
                    offset, 0.0,
                    "{width}x{height} light={light}: a dialog keeps Page Down"
                );
                app.dialog = None;

                // So does the device picker, an Area rather than a Popup.
                app.show_devices = true;
                let offset = press(&mut app, &mut frame, egui::Key::PageDown);
                assert_eq!(
                    offset, 0.0,
                    "{width}x{height} light={light}: the device picker keeps Page Down"
                );
                app.show_devices = false;
                app.backend.shutdown();
            }
        }
    }

    /// #990: the same keys scroll Liked Songs and an album page, the two
    /// other lists the issue names.
    #[test]
    fn page_navigation_scrolls_liked_songs_and_albums() {
        for page in [Page::LikedSongs, Page::Album("alb0".into())] {
            let (ctx, mut app) = accessible_app(&format!("page-navigation-{}", page.encode()));
            app.open(page.clone());
            let scrolled = egui::Id::unique(("page-scrolled", page.encode()));
            let mut time = 0.0;
            let mut frame = |app: &mut App, events: Vec<egui::Event>| -> f32 {
                time += 1.0 / 60.0;
                let mut output = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(800.0, 600.0),
                        )),
                        time: Some(time),
                        events,
                        ..Default::default()
                    },
                    |ui| app.frame_ui(ui),
                );
                output.textures_delta.clear();
                ctx.data(|data| data.get_temp::<f32>(scrolled))
                    .unwrap_or(0.0)
            };
            for _ in 0..5 {
                frame(&mut app, vec![]);
            }
            frame(
                &mut app,
                vec![keyboard(egui::Key::PageDown, egui::Modifiers::NONE)],
            );
            let mut offset = 0.0;
            for _ in 0..30 {
                offset = frame(&mut app, vec![]);
            }
            assert!(offset > 0.0, "{page:?}: Page Down scrolls the page");
            frame(
                &mut app,
                vec![keyboard(egui::Key::Home, egui::Modifiers::NONE)],
            );
            for _ in 0..30 {
                offset = frame(&mut app, vec![]);
            }
            assert_eq!(offset, 0.0, "{page:?}: Home returns to the top");
            app.backend.shutdown();
        }
    }

    #[test]
    fn library_filters_scroll_on_one_line_and_expanding_preserves_the_saved_width() {
        use egui::accesskit::{Action as AccessibleAction, Role};
        let (ctx, mut app) = accessible_app("library-filter-strip");
        app.settings.sidebar_width = 230.0;
        accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let bounds = |label| {
            let id = accessible_node(&tree, label, Role::Button);
            tree.nodes
                .iter()
                .find(|(key, _)| *key == id)
                .unwrap()
                .1
                .bounds()
                .unwrap()
        };
        let playlists = bounds("Playlists");
        for label in ["Podcasts", "Albums", "Artists", "By You"] {
            assert_eq!(bounds(label).y0, playlists.y0);
        }
        let click = |tree, label| {
            accessible_action(
                accessible_node(tree, label, Role::Button),
                AccessibleAction::Click,
                None,
            )
        };
        accessible_frame(&ctx, &mut app, vec![click(&tree, "More filters")]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        accessible_node(&tree, "Previous filters", Role::Button);
        accessible_frame(&ctx, &mut app, vec![click(&tree, "Expand library")]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        assert!(
            !tree
                .nodes
                .iter()
                .any(|(_, node)| node.label() == Some("More filters"))
        );
        accessible_frame(&ctx, &mut app, vec![click(&tree, "Restore library width")]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        accessible_node(&tree, "More filters", Role::Button);
        assert_eq!(app.settings.sidebar_width, 230.0);
        app.backend.shutdown();
    }

    #[test]
    fn library_filter_gutter_does_not_pick_the_chip_hidden_under_it() {
        use egui::accesskit::{Rect, Role, TreeUpdate};
        let (ctx, mut app) = accessible_app("library-filter-gutter");
        app.settings.sidebar_width = 230.0;
        let bounds = |tree: &TreeUpdate, label: &str| -> Rect {
            let id = accessible_node(tree, label, Role::Button);
            let (_, node) = tree.nodes.iter().find(|(key, _)| *key == id).unwrap();
            node.bounds().unwrap()
        };
        accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        // The strip between the arrow and the fade, where nothing is drawn.
        let gap = bounds(&tree, "More filters").x0 - 4.0;
        let artists = bounds(&tree, "Artists");
        let offset = (artists.x0 + artists.x1) / 2.0 - gap;
        assert!(offset > 0.0, "Artists starts past the gap");
        ctx.data_mut(|data| {
            data.insert_temp(egui::Id::unique("library-filters"), offset as f32);
        });
        accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        accessible_node(&tree, "More filters", Role::Button);
        let artists = bounds(&tree, "Artists");
        assert!(artists.x0 < gap && gap < artists.x1, "{artists:?} at {gap}");

        let click = |x: f64| {
            let y = (artists.y0 + artists.y1) / 2.0;
            pointer_click(egui::pos2(x as f32, y as f32), egui::PointerButton::Primary)
        };
        accessible_frame(&ctx, &mut app, click(gap));
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        // Only the Playlists shelf offers this filter.
        accessible_node(&tree, "By You", Role::Button);

        // The part of the same chip that can be seen still works.
        accessible_frame(&ctx, &mut app, click(gap - 12.0));
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        assert!(
            !tree
                .nodes
                .iter()
                .any(|(_, node)| node.label() == Some("By You"))
        );
        app.backend.shutdown();
    }

    #[test]
    fn accessible_resize_leaves_expanded_library_at_the_requested_width() {
        use egui::accesskit::{Action as AccessibleAction, Role};
        let (ctx, mut app) = accessible_app("library-accessible-resize");
        app.show_now_playing_panel = false;
        let prior = app.settings.sidebar_width;
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let expand = accessible_node(&tree, "Expand library", Role::Button);
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(expand, AccessibleAction::Click, None)],
        );
        accessible_frame(&ctx, &mut app, vec![]);
        let panel = crate::ui::root_panel_id("sidebar");
        let width = || {
            egui::containers::panel::PanelState::load(&ctx, panel)
                .unwrap()
                .outer_rect
                .width()
        };
        let expanded = width();
        let splitter = panel.with("__resize").accesskit_id();
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(
                splitter,
                AccessibleAction::Decrement,
                None,
            )],
        );
        let resized = width();
        assert!(prior < resized && resized < expanded);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        accessible_node(&tree, "Expand library", Role::Button);
        assert_eq!(width(), resized);
        assert_eq!(app.settings.sidebar_width, resized);
        app.backend.shutdown();
    }

    /// Drive By You through accessible button actions, verify owned rows remain
    /// visible, and confirm switching shelves preserves the remembered choice.
    #[test]
    fn by_you_sidebar_filter_can_be_toggled_and_survives_shelf_switches() {
        use egui::accesskit::{Action as AccessibleAction, Role};
        let (ctx, mut app) = accessible_app("by-you");
        app.settings.art_expanded = false;
        accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        accessible_node(&tree, "Discover Weekly", Role::Button);
        let by_you = accessible_node(&tree, "By You", Role::Button);
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(by_you, AccessibleAction::Click, None)],
        );
        assert!(app.settings.library_by_you);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        accessible_node(&tree, "Liked Songs", Role::Button);
        accessible_node(&tree, "Late night focus", Role::Button);
        assert!(
            !tree
                .nodes
                .iter()
                .any(|(_, node)| node.label() == Some("Discover Weekly"))
        );
        let albums = accessible_node(&tree, "Albums", Role::Button);
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(albums, AccessibleAction::Click, None)],
        );
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        assert!(
            !tree
                .nodes
                .iter()
                .any(|(_, node)| node.label() == Some("By You"))
        );
        let playlists = accessible_node(&tree, "Playlists", Role::Button);
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(playlists, AccessibleAction::Click, None)],
        );
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let by_you = accessible_node(&tree, "By You", Role::Button);
        assert!(app.settings.library_by_you);
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(by_you, AccessibleAction::Click, None)],
        );
        assert!(!app.settings.library_by_you);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        accessible_node(&tree, "Discover Weekly", Role::Button);
        app.backend.shutdown();
    }

    #[test]
    fn translated_sidebar_keeps_keyboard_navigation_and_accessible_names() {
        use crate::i18n::{Locale, gettext};
        use clap::ValueEnum;
        use egui::accesskit::{Action as AccessibleAction, Role};
        for &locale in Locale::value_variants() {
            let (ctx, mut app) = accessible_app(&format!("translated-sidebar-{locale:?}"));
            app.locale = locale;
            accessible_frame(&ctx, &mut app, vec![]);
            let tree = accessible_frame(&ctx, &mut app, vec![]);
            // Home sits in the top bar, right before the search field.
            let home = accessible_node(&tree, &gettext(locale, "Home"), Role::Button);
            accessible_node(&tree, &gettext(locale, "Create a playlist"), Role::Button);
            accessible_node(&tree, &gettext(locale, "Albums"), Role::Button);
            accessible_node(&tree, &gettext(locale, "Artists"), Role::Button);
            let liked = accessible_node(&tree, &gettext(locale, "Liked Songs"), Role::Button);
            accessible_frame(
                &ctx,
                &mut app,
                vec![accessible_action(home, AccessibleAction::Focus, None)],
            );
            accessible_frame(
                &ctx,
                &mut app,
                vec![keyboard(egui::Key::Tab, egui::Modifiers::NONE)],
            );
            assert!(
                ctx.memory(|memory| memory.has_focus(egui::Id::unique("global-search"))),
                "Tab order must survive translation"
            );
            accessible_frame(
                &ctx,
                &mut app,
                vec![accessible_action(liked, AccessibleAction::Focus, None)],
            );
            accessible_frame(
                &ctx,
                &mut app,
                vec![keyboard(egui::Key::Enter, egui::Modifiers::NONE)],
            );
            assert_eq!(app.page(), &Page::LikedSongs);

            let tree = accessible_frame(&ctx, &mut app, vec![]);
            let library_search =
                accessible_node(&tree, &gettext(locale, "Search Your Library"), Role::Button);
            accessible_frame(
                &ctx,
                &mut app,
                vec![accessible_action(
                    library_search,
                    AccessibleAction::Click,
                    None,
                )],
            );
            let tree = accessible_frame(&ctx, &mut app, vec![]);
            accessible_node(
                &tree,
                &gettext(locale, "Search in Your Library"),
                Role::TextInput,
            );
            app.library.filter = gettext(locale, "Liked Songs").to_uppercase();
            let tree = accessible_frame(&ctx, &mut app, vec![]);
            accessible_node(&tree, &gettext(locale, "Liked Songs"), Role::Button);
            assert!(
                !tree
                    .nodes
                    .iter()
                    .any(|(_, node)| node.label() == Some("Discover Weekly"))
            );
            app.backend.shutdown();
        }
    }

    /// Smart Shuffle is named on its button and marks its suggestion, and
    /// the button steps on to shuffle off (ROADMAP 13).
    #[cfg(feature = "demo")]
    #[test]
    fn smart_shuffle_is_named_and_marks_its_suggestion() {
        use egui::accesskit::{Action as AccessibleAction, Role};
        let (ctx, mut app) = accessible_app("smart-shuffle");
        app.backend.set_offline(true);
        apply_flags(&mut app, None, Some("queue,smart-shuffle"));
        app.show_now_playing_panel = false;
        accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let marks = accessible_bounds(&tree, "Suggested by Smart Shuffle", Role::Image);
        assert_eq!(marks.len(), 1, "one waiting suggestion is marked");
        let button = accessible_node(&tree, "Smart Shuffle", Role::CheckBox);
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(button, AccessibleAction::Click, None)],
        );
        assert!(!app.smart_shuffle() && !app.playing_context_shuffle());
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        accessible_node(&tree, "Shuffle", Role::CheckBox);
        assert!(accessible_bounds(&tree, "Suggested by Smart Shuffle", Role::Image).is_empty());
        app.backend.shutdown();
    }

    /// A suggestion can be answered in the queue and while it plays: the X
    /// takes it out, and the plus adds it to the playlist it came for.
    #[cfg(feature = "demo")]
    #[test]
    fn a_suggestion_can_be_added_or_removed_where_it_shows() {
        use egui::accesskit::Role;
        let (ctx, mut app) = accessible_app("smart-shuffle-answers");
        app.backend.set_offline(true);
        apply_flags(&mut app, None, Some("queue,smart-shuffle-playing"));
        app.show_now_playing_panel = false;
        let playing = app.now_playing().unwrap().uri;
        let waiting = app.queue.get().unwrap().queue[0].uri().to_owned();
        accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        // The queue's two rows and the player bar.
        let count = |name| accessible_bounds(&tree, name, Role::Image).len();
        assert_eq!(count("Suggested by Smart Shuffle"), 3);
        let (_, playlist) = app.suggestion_playlist().expect("a playlist of one's own");
        let add = format!("Add to {playlist}");
        assert_eq!(accessible_bounds(&tree, &add, Role::Button).len(), 3);
        let remove = "Remove this suggestion";
        assert_eq!(accessible_bounds(&tree, remove, Role::Button).len(), 3);

        let (id, _) = app.suggestion_playlist().unwrap();
        app.suggestions_added(&id, std::slice::from_ref(&playing));
        app.apply(Action::DismissSuggestion(waiting.clone()), &ctx);
        assert!(!app.smart_suggestion(&playing) && !app.smart_suggestion(&waiting));
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        assert!(accessible_bounds(&tree, remove, Role::Button).is_empty());
        app.backend.shutdown();
    }

    #[test]
    fn translated_player_bar_keeps_control_identity_and_keyboard_actions() {
        use crate::i18n::{Locale, gettext};
        use clap::ValueEnum;
        use egui::accesskit::{Action as AccessibleAction, Role};

        for &locale in Locale::value_variants() {
            let (ctx, mut app) = accessible_app(&format!("translated-player-{locale:?}"));
            accessible_frame(&ctx, &mut app, vec![]);
            let english = accessible_frame(&ctx, &mut app, vec![]);
            let controls = [
                ("Shuffle", Role::CheckBox),
                ("Previous", Role::Button),
                ("Pause", Role::Button),
                ("Next", Role::Button),
                ("Repeat", Role::Button),
                ("Playback position (%)", Role::Slider),
                ("Volume (%)", Role::Slider),
                ("Mute", Role::Button),
                ("Connect to a device", Role::Button),
                ("Queue", Role::Button),
                ("Lyrics", Role::Button),
            ];
            let ids: Vec<_> = controls
                .iter()
                .map(|(source, role)| accessible_node(&english, source, *role))
                .collect();
            let pause = accessible_node(&english, "Pause", Role::Button);
            accessible_frame(
                &ctx,
                &mut app,
                vec![accessible_action(pause, AccessibleAction::Focus, None)],
            );
            app.locale = locale;
            let translated = accessible_frame(&ctx, &mut app, vec![]);
            assert_eq!(translated.focus, pause, "translation must retain focus");
            // Ask the control itself for its new name: two controls can
            // share one, as German calls both Previous and Back "Zurück",
            // and the first node with a name is not always the one meant.
            for ((source, _), id) in controls.iter().zip(ids) {
                let node = translated
                    .nodes
                    .iter()
                    .find(|(node, _)| *node == id)
                    .map(|(_, node)| node)
                    .unwrap_or_else(|| panic!("translation must retain the {source} control"));
                assert_eq!(
                    node.label(),
                    Some(&*gettext(locale, source)),
                    "translation must rename the {source} control"
                );
                let english_role = english
                    .nodes
                    .iter()
                    .find(|(node, _)| *node == id)
                    .map(|(_, node)| node.role());
                assert_eq!(
                    Some(node.role()),
                    english_role,
                    "translation must keep the {source} control's role"
                );
            }

            // A reported pause uses the same control with its new label.
            // Offline demo requests have no backend acknowledgment, so a
            // requested remote pause would keep the pending spinner visible.
            app.remote.as_mut().unwrap().state.is_playing = false;
            let tree = accessible_frame(&ctx, &mut app, vec![]);
            assert_eq!(
                accessible_node(&tree, &gettext(locale, "Play"), Role::Button),
                pause
            );
            app.remote.as_mut().unwrap().state.is_playing = true;
            let tree = accessible_frame(&ctx, &mut app, vec![]);
            let volume = accessible_node(&tree, &gettext(locale, "Volume (%)"), Role::Slider);
            let before = app.now_playing().unwrap().volume_percent;
            accessible_frame(
                &ctx,
                &mut app,
                vec![accessible_action(volume, AccessibleAction::Focus, None)],
            );
            accessible_frame(
                &ctx,
                &mut app,
                vec![keyboard(egui::Key::ArrowRight, egui::Modifiers::NONE)],
            );
            assert_eq!(app.now_playing().unwrap().volume_percent, before + 5);
            accessible_frame(
                &ctx,
                &mut app,
                vec![accessible_action(pause, AccessibleAction::Focus, None)],
            );
            accessible_frame(
                &ctx,
                &mut app,
                vec![keyboard(egui::Key::Space, egui::Modifiers::NONE)],
            );
            assert!(!app.believed_playing());
            app.backend.shutdown();
        }
    }

    #[test]
    fn translated_player_bar_labels_follow_control_state_and_empty_playback() {
        use crate::i18n::{Locale, gettext};
        use clap::ValueEnum;
        use egui::accesskit::{Action as AccessibleAction, Role};

        for &locale in Locale::value_variants() {
            let (ctx, mut app) = accessible_app(&format!("translated-player-state-{locale:?}"));
            app.locale = locale;
            accessible_frame(&ctx, &mut app, vec![]);
            for (source, next) in [("Mute", "Unmute"), ("Unmute", "Mute")] {
                let tree = accessible_frame(&ctx, &mut app, vec![]);
                let button = accessible_node(&tree, &gettext(locale, source), Role::Button);
                accessible_frame(
                    &ctx,
                    &mut app,
                    vec![accessible_action(button, AccessibleAction::Click, None)],
                );
                let tree = accessible_frame(&ctx, &mut app, vec![]);
                accessible_node(&tree, &gettext(locale, next), Role::Button);
            }
            // Repeat is named after the mode it is in, and says whether it is
            // on, so off, all and one all sound different.
            let tree = accessible_frame(&ctx, &mut app, vec![]);
            let repeat = accessible_node(&tree, &gettext(locale, "Repeat"), Role::Button);
            for (source, on) in [
                ("Repeat", false),
                ("Repeat", true),
                ("Repeat one", true),
                ("Repeat", false),
            ] {
                let tree = accessible_frame(&ctx, &mut app, vec![]);
                let node = tree.nodes.iter().find(|(id, _)| *id == repeat);
                let (_, node) = node.expect("the same button throughout");
                assert_eq!(node.label(), Some(&*gettext(locale, source)));
                assert_eq!(node.toggled(), Some(on.into()), "{source}");
                accessible_frame(
                    &ctx,
                    &mut app,
                    vec![accessible_action(repeat, AccessibleAction::Click, None)],
                );
            }
            // A liked song's heart opens a checklist where unchecking Liked
            // Songs and choosing Done unlikes it; the heart then likes it at
            // once (#792).
            let click = |ctx: &egui::Context, app: &mut App, label: &'static str| {
                let tree = accessible_frame(ctx, app, vec![]);
                let button = accessible_node(&tree, &gettext(locale, label), Role::Button);
                accessible_frame(
                    ctx,
                    app,
                    vec![accessible_action(button, AccessibleAction::Click, None)],
                );
                // A menu's first frame only measures it.
                accessible_frame(ctx, app, vec![]);
            };
            let now = app.now_playing().unwrap().uri;
            assert_eq!(app.is_saved(&now), Some(true));
            click(&ctx, &mut app, "Add to playlist");
            let tree = accessible_frame(&ctx, &mut app, vec![]);
            accessible_node(&tree, &gettext(locale, "Filter playlists"), Role::TextInput);
            assert_eq!(app.is_saved(&now), Some(true), "opening it keeps the like");
            let liked = accessible_node(&tree, &gettext(locale, "Liked Songs"), Role::CheckBox);
            accessible_frame(
                &ctx,
                &mut app,
                vec![accessible_action(liked, AccessibleAction::Click, None)],
            );
            assert_eq!(app.is_saved(&now), Some(true), "a check waits for Done");
            click(&ctx, &mut app, "Done");
            assert_eq!(app.is_saved(&now), Some(false));
            // The demo's own playlist still holds the song, so its check
            // stays; in no playlist, the heart likes it at once.
            let tree = accessible_frame(&ctx, &mut app, vec![]);
            accessible_node(&tree, &gettext(locale, "Add to playlist"), Role::Button);
            app.playlist_pages.clear();
            click(&ctx, &mut app, "Save to Liked Songs");
            assert_eq!(app.is_saved(&now), Some(true));
            let tree = accessible_frame(&ctx, &mut app, vec![]);
            assert!(
                !tree.nodes.iter().any(|(_, node)| {
                    node.label() == Some(gettext(locale, "Filter playlists").as_ref())
                }),
                "liking a song does not open the menu"
            );

            app.remote = None;
            assert!(app.now_playing().is_none());
            let render = |app: &mut App, ui: &mut egui::Ui| crate::ui::player_bar::show(app, ui);
            view_frame(&ctx, &mut app, vec![], render);
            let painted = view_frame(&ctx, &mut app, vec![], render);
            for source in ["Nothing playing", "Pick a song, album, or playlist"] {
                assert!(
                    painted
                        .iter()
                        .any(|(text, _)| text == &gettext(locale, source)),
                    "missing translated empty playback label: {source}"
                );
            }
            app.backend.shutdown();
        }
    }

    #[test]
    fn translated_queue_controls_preserve_manual_and_context_rows() {
        use crate::i18n::{Locale, gettext};
        use clap::ValueEnum;
        use egui::accesskit::{Action as AccessibleAction, Role};

        for &locale in Locale::value_variants() {
            let (ctx, mut app) = accessible_app(&format!("translated-queue-{locale:?}"));
            app.locale = locale;
            app.show_queue_panel = true;
            app.local_ready = true;
            app.local.track = Some(crate::player::LocalTrack {
                uri: app.now_playing().unwrap().uri,
                ..Default::default()
            });
            app.local.playback = crate::player::Playback::Paused;
            let rows = app.queue.get().unwrap().queue.clone();
            app.manual_queue = rows[..2]
                .iter()
                .map(|item| item.uri().to_string())
                .collect();
            let saved_uris = app.queue_playlist_uris();
            accessible_frame(&ctx, &mut app, vec![]);
            let tree = accessible_frame(&ctx, &mut app, vec![]);
            let save = accessible_node(&tree, &gettext(locale, "Save as a playlist"), Role::Button);
            accessible_frame(
                &ctx,
                &mut app,
                vec![accessible_action(save, AccessibleAction::Click, None)],
            );
            let Some(Dialog::CreatePlaylist {
                name,
                public,
                add_uris,
            }) = &app.dialog
            else {
                panic!("saving the translated queue must open the existing playlist dialog");
            };
            assert_eq!(name, &app.queue_playlist_name());
            assert!(!public);
            assert_eq!(add_uris, &saved_uris);
            app.dialog = None;
            let tree = accessible_frame(&ctx, &mut app, vec![]);
            let clear = accessible_node(&tree, &gettext(locale, "Clear queue"), Role::Button);
            accessible_frame(
                &ctx,
                &mut app,
                vec![accessible_action(clear, AccessibleAction::Click, None)],
            );
            assert!(app.manual_queue.is_empty());
            assert_eq!(app.queue.get().unwrap().queue, rows[2..]);
            let tree = accessible_frame(&ctx, &mut app, vec![]);
            // The queue panel's tab, on the right: in Chinese the library's
            // Recently played sort shares its label.
            let recent = tree
                .nodes
                .iter()
                .find(|(_, node)| {
                    node.label() == Some(&*gettext(locale, "Recent"))
                        && node.role() == Role::Button
                        && node.bounds().is_some_and(|bounds| bounds.x0 > 640.0)
                })
                .unwrap_or_else(|| panic!("missing the queue's Recent tab in {locale:?}"))
                .0;
            accessible_frame(
                &ctx,
                &mut app,
                vec![accessible_action(recent, AccessibleAction::Click, None)],
            );
            assert_eq!(app.queue_tab, QueueTab::Recents);
            let tree = accessible_frame(&ctx, &mut app, vec![]);
            let close = accessible_node(&tree, &gettext(locale, "Close"), Role::Button);
            accessible_frame(
                &ctx,
                &mut app,
                vec![accessible_action(close, AccessibleAction::Click, None)],
            );
            assert!(!app.show_queue_panel);
            app.backend.shutdown();
        }
    }

    #[test]
    fn translated_lyrics_controls_keep_retry_and_fullscreen_actions() {
        use crate::i18n::{Locale, gettext};
        use clap::ValueEnum;
        use egui::accesskit::{Action as AccessibleAction, Role};

        for &locale in Locale::value_variants() {
            let (ctx, mut app) = accessible_app(&format!("translated-lyrics-{locale:?}"));
            app.locale = locale;
            app.show_lyrics_panel = true;
            app.lyrics_uri = app.now_playing().map(|now| now.uri);
            app.lyrics = Loadable::Loaded(Some(std::sync::Arc::new(sample_lyrics())));
            accessible_frame(&ctx, &mut app, vec![]);
            let tree = accessible_frame(&ctx, &mut app, vec![]);
            let expand =
                accessible_node(&tree, &gettext(locale, "Full screen lyrics"), Role::Button);
            accessible_frame(
                &ctx,
                &mut app,
                vec![accessible_action(expand, AccessibleAction::Click, None)],
            );
            assert!(app.lyrics_fullscreen.is_some());
            let tree = accessible_frame(&ctx, &mut app, vec![]);
            let leave = accessible_node(
                &tree,
                &gettext(locale, "Leave full screen (Esc)"),
                Role::Button,
            );
            accessible_frame(
                &ctx,
                &mut app,
                vec![accessible_action(leave, AccessibleAction::Click, None)],
            );
            assert!(app.lyrics_fullscreen.is_none());
            for fullscreen in [false, true] {
                app.lyrics_fullscreen = fullscreen.then_some(false);
                app.lyrics = Loadable::Failed("fixture failure".into());
                let tree = accessible_frame(&ctx, &mut app, vec![]);
                let retry = accessible_node(&tree, &gettext(locale, "Try again"), Role::Button);
                accessible_frame(
                    &ctx,
                    &mut app,
                    vec![accessible_action(retry, AccessibleAction::Click, None)],
                );
                // Offline retries finish without contacting a lyrics provider.
                assert!(matches!(app.lyrics, Loadable::Loaded(None)));
            }
            app.lyrics_fullscreen = None;
            let tree = accessible_frame(&ctx, &mut app, vec![]);
            let close = accessible_node(&tree, &gettext(locale, "Close"), Role::Button);
            accessible_frame(
                &ctx,
                &mut app,
                vec![accessible_action(close, AccessibleAction::Click, None)],
            );
            assert!(!app.show_lyrics_panel);
            app.backend.shutdown();
        }
    }

    /// A used-up request allowance reads plainly on a page, in every
    /// language, and offers the guide instead of a Retry that cannot help.
    #[test]
    fn a_used_up_allowance_explains_itself_without_a_dead_retry() {
        use crate::i18n::{Locale, gettext};
        use crate::ui::widgets::{QUOTA_GUIDE, quota_detail, quota_headline};
        use clap::ValueEnum;
        for &locale in Locale::value_variants() {
            let (ctx, mut app) = accessible_app(&format!("quota-row-{locale:?}"));
            app.locale = locale;
            app.queue = Loadable::Failed(crate::api::ApiError::QuotaExhausted.to_string());
            view_frame(&ctx, &mut app, vec![], crate::ui::queue::page);
            let painted = view_frame(&ctx, &mut app, vec![], crate::ui::queue::page);
            for message in [quota_headline(locale), quota_detail(locale)] {
                assert!(
                    painted.iter().any(|(text, _)| text == &message),
                    "{locale:?}: missing {message}: {painted:?}"
                );
            }
            assert!(
                !painted
                    .iter()
                    .any(|(text, _)| text.contains("Development Mode")),
                "{locale:?}"
            );
            assert!(
                !painted
                    .iter()
                    .any(|(text, _)| text == &gettext(locale, "Retry")),
                "{locale:?}: no Retry"
            );
            let why = painted
                .iter()
                .find(|(text, _)| text == &gettext(locale, "Why?"))
                .unwrap_or_else(|| panic!("{locale:?}: the guide link"))
                .1
                .center();
            app.actions.clear();
            view_frame(
                &ctx,
                &mut app,
                pointer_click(why, egui::PointerButton::Primary),
                crate::ui::queue::page,
            );
            assert!(
                app.actions
                    .iter()
                    .any(|action| matches!(action, Action::OpenUrl(url) if url == QUOTA_GUIDE)),
                "{locale:?}: {:?}",
                app.actions
            );
            app.backend.shutdown();
        }
    }

    /// The song's title and artists under the full screen cover are links,
    /// as on the player bar: the title opens the album, an artist opens
    /// their page, and either leaves the full screen.
    #[cfg(feature = "demo")]
    #[test]
    fn full_screen_lyrics_cover_text_links_to_the_album_and_the_artist() {
        use egui::accesskit::{Action as AccessibleAction, Role};

        // The player bar and the cover both link the title and the artist,
        // and the bar's draw first in the tree. The cover's text sits under
        // the cover, well above the bar, so bounds tell them apart.
        let cover_link = |tree: &egui::accesskit::TreeUpdate, label: &str| {
            let under_the_cover: Vec<_> = tree
                .nodes
                .iter()
                .filter(|(_, node)| {
                    node.role() == Role::Link
                        && node.label() == Some(label)
                        && node.bounds().is_some_and(|rect| rect.y1 < 700.0)
                })
                .map(|(id, _)| *id)
                .collect();
            assert_eq!(
                under_the_cover.len(),
                1,
                "one {label:?} link under the cover"
            );
            under_the_cover[0]
        };

        let (ctx, mut app) = accessible_app("lyrics-cover-links");
        apply_flags(&mut app, None, Some("lyrics-fullscreen-view"));
        accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let title = cover_link(&tree, "Rosewood");
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(title, AccessibleAction::Click, None)],
        );
        assert_eq!(app.page(), &Page::Album("alb0".into()));
        assert!(
            app.lyrics_fullscreen.is_none(),
            "opening leaves full screen"
        );

        // Back in the view, the artist's name opens the artist's page.
        apply_flags(&mut app, None, Some("lyrics-fullscreen-view"));
        accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let artist = cover_link(&tree, "Bonobo");
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(artist, AccessibleAction::Click, None)],
        );
        assert_eq!(app.page(), &Page::Artist("art0".into()));
        assert!(
            app.lyrics_fullscreen.is_none(),
            "opening leaves full screen"
        );
        app.backend.shutdown();
    }

    /// Full screen with the cover player whole: the progress bar and the
    /// volume bar on the cover.
    #[cfg(feature = "demo")]
    fn cover_player_app(name: &str) -> (egui::Context, App) {
        let (ctx, mut app) = accessible_app(name);
        app.backend.set_offline(true);
        app.settings.lyrics_timeline_outside_cover = false;
        app.settings.lyrics_volume_slider = true;
        apply_flags(&mut app, None, Some("lyrics-fullscreen-view"));
        (ctx, app)
    }

    /// Draws `frames` frames, `events` in the first, and returns the last
    /// screen-reader tree with how dark the veil over the cover is: 0 at
    /// rest, 110 with the controls fully shown.
    #[cfg(feature = "demo")]
    fn cover_frames(
        ctx: &egui::Context,
        app: &mut App,
        events: Vec<egui::Event>,
        frames: usize,
    ) -> (egui::accesskit::TreeUpdate, u8) {
        fn veil(shape: &egui::epaint::Shape, found: &mut u8) {
            match shape {
                egui::epaint::Shape::Rect(rect)
                    // The cover's own shadow is square too, but blurred.
                    if rect.blur_width == 0.0
                        && rect.rect.width() > 160.0
                        && (rect.rect.width() - rect.rect.height()).abs() < 0.5
                        && rect.fill.r() == 0
                        && rect.fill.g() == 0
                        && rect.fill.b() == 0
                        && rect.fill.a() <= 110 =>
                {
                    *found = (*found).max(rect.fill.a());
                }
                egui::epaint::Shape::Vec(shapes) => {
                    shapes.iter().for_each(|shape| veil(shape, found));
                }
                _ => {}
            }
        }
        let mut events = Some(events);
        let mut last = None;
        for _ in 0..frames {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1280.0, 800.0),
                    )),
                    events: events.take().unwrap_or_default(),
                    ..Default::default()
                },
                |ui| app.frame_ui(ui),
            );
            output.textures_delta.clear();
            let mut dark = 0;
            for clipped in &output.shapes {
                veil(&clipped.shape, &mut dark);
            }
            last = Some((output.platform_output.accesskit_update.unwrap(), dark));
        }
        last.unwrap()
    }

    #[cfg(feature = "demo")]
    fn node_of(
        tree: &egui::accesskit::TreeUpdate,
        id: egui::accesskit::NodeId,
    ) -> &egui::accesskit::Node {
        &tree.nodes.iter().find(|(node, _)| *node == id).unwrap().1
    }

    /// The controls over full screen's cover are reachable without a
    /// pointer: Tab walks them in reading order, they show while one has
    /// focus and fade when focus moves on.
    #[cfg(feature = "demo")]
    #[test]
    fn tab_walks_the_full_screen_cover_controls_and_shows_them() {
        use egui::accesskit::{Action as AccessibleAction, Role};

        let (ctx, mut app) = cover_player_app("cover-controls-tab");
        let (tree, dark) = cover_frames(&ctx, &mut app, vec![], 20);
        assert_eq!(dark, 0, "at rest the cover is bare");
        let cover = accessible_node(
            &tree,
            "Album cover: double-click to play or pause",
            Role::Button,
        );
        cover_frames(
            &ctx,
            &mut app,
            vec![accessible_action(cover, AccessibleAction::Focus, None)],
            2,
        );
        let now = app.now_playing().unwrap();
        let heart = if app.is_saved(&now.uri) == Some(true) {
            "Remove from Liked Songs"
        } else {
            "Save to Liked Songs"
        };
        let play = if now.playing { "Pause" } else { "Play" };
        for label in [
            heart,
            "Volume (%)",
            "Shuffle",
            "Previous",
            play,
            "Next",
            "Repeat",
            "Playback position (%)",
        ] {
            let (tree, dark) = cover_frames(
                &ctx,
                &mut app,
                vec![keyboard(egui::Key::Tab, egui::Modifiers::NONE)],
                20,
            );
            assert_eq!(node_of(&tree, tree.focus).label(), Some(label));
            assert_eq!(dark, 110, "{label:?} is shown while it has focus");
        }
        let (_, dark) = cover_frames(
            &ctx,
            &mut app,
            vec![keyboard(egui::Key::Tab, egui::Modifiers::NONE)],
            30,
        );
        assert_eq!(dark, 0, "focus has left, so they fade");
        app.backend.shutdown();
    }

    /// Each control over the cover says what it is and whether it is on,
    /// Enter works it and the arrows move its two bars.
    #[cfg(feature = "demo")]
    #[test]
    fn the_full_screen_cover_controls_report_state_and_take_keys() {
        use egui::accesskit::{Action as AccessibleAction, Role, Toggled};

        let (ctx, mut app) = cover_player_app("cover-controls-keys");
        let (tree, _) = cover_frames(&ctx, &mut app, vec![], 20);
        let shuffle = accessible_node(&tree, "Shuffle", Role::CheckBox);
        let toggled = if app.now_playing().unwrap().shuffle {
            Toggled::True
        } else {
            Toggled::False
        };
        assert_eq!(node_of(&tree, shuffle).toggled(), Some(toggled));
        let volume = accessible_node(&tree, "Volume (%)", Role::Slider);
        let before = app.now_playing().unwrap().volume_percent;
        assert!((1..=95).contains(&before), "room to move both ways");
        // The bar keeps an `f32`, so its percentage is not exactly whole.
        let shown = node_of(&tree, volume).numeric_value().unwrap();
        assert!((shown - f64::from(before)).abs() < 0.001, "{shown}");

        let focus = |app: &mut App, id| {
            cover_frames(
                &ctx,
                app,
                vec![accessible_action(id, AccessibleAction::Focus, None)],
                2,
            );
        };
        let press = |app: &mut App, key| {
            cover_frames(&ctx, app, vec![keyboard(key, egui::Modifiers::NONE)], 2)
        };
        focus(&mut app, volume);
        press(&mut app, egui::Key::ArrowUp);
        assert_eq!(app.now_playing().unwrap().volume_percent, before + 5);
        press(&mut app, egui::Key::ArrowDown);
        assert_eq!(app.now_playing().unwrap().volume_percent, before);

        let seek = accessible_node(&tree, "Playback position (%)", Role::Slider);
        focus(&mut app, seek);
        let at = app.now_playing().unwrap().position_ms;
        press(&mut app, egui::Key::ArrowRight);
        assert!(app.now_playing().unwrap().position_ms > at + 500);

        let (tree, _) = cover_frames(&ctx, &mut app, vec![], 2);
        let repeat = accessible_node(&tree, "Repeat", Role::Button);
        assert_eq!(node_of(&tree, repeat).toggled(), Some(Toggled::False));
        focus(&mut app, repeat);
        let (tree, _) = press(&mut app, egui::Key::Enter);
        assert_eq!(node_of(&tree, repeat).label(), Some("Repeat"));
        assert_eq!(node_of(&tree, repeat).toggled(), Some(Toggled::True));
        let (tree, _) = press(&mut app, egui::Key::Enter);
        assert_eq!(node_of(&tree, repeat).label(), Some("Repeat one"));
        assert_eq!(node_of(&tree, repeat).toggled(), Some(Toggled::True));
        app.backend.shutdown();
    }

    /// Full screen's view buttons go while nothing moves. Tab brings them
    /// back, reaches them and keeps them up, and Enter works them.
    #[cfg(feature = "demo")]
    #[test]
    fn tab_brings_back_and_reaches_the_full_screen_view_buttons() {
        const LEAVE: &str = "Leave full screen (Esc)";
        let drawn = |tree: &egui::accesskit::TreeUpdate| {
            tree.nodes
                .iter()
                .any(|(_, node)| node.label() == Some(LEAVE))
        };

        let (ctx, mut app) = cover_player_app("full-screen-view-buttons");
        let (tree, _) = cover_frames(&ctx, &mut app, vec![], 90);
        assert!(!drawn(&tree), "gone at rest");
        let reached = (0..60).any(|_| {
            let tab = keyboard(egui::Key::Tab, egui::Modifiers::NONE);
            let (tree, _) = cover_frames(&ctx, &mut app, vec![tab], 3);
            node_of(&tree, tree.focus).label() == Some(LEAVE)
        });
        assert!(reached, "Tab reaches the leave button");
        let (tree, _) = cover_frames(&ctx, &mut app, vec![], 90);
        assert!(drawn(&tree), "focus keeps it up");
        let enter = keyboard(egui::Key::Enter, egui::Modifiers::NONE);
        cover_frames(&ctx, &mut app, vec![enter], 2);
        assert!(app.lyrics_fullscreen.is_none());
        app.backend.shutdown();
    }

    /// A hidden control never takes a click it does not show, the mouse
    /// works as before, and a screen reader's click brings the controls up.
    #[cfg(feature = "demo")]
    #[test]
    fn hidden_cover_controls_ignore_the_pointer_and_show_for_a_screen_reader() {
        use egui::PointerButton::Primary;
        use egui::accesskit::{Action as AccessibleAction, Role};

        let (ctx, mut app) = cover_player_app("cover-controls-pointer");
        let (tree, _) = cover_frames(&ctx, &mut app, vec![], 20);
        let now = app.now_playing().unwrap();
        let saved = app.is_saved(&now.uri) == Some(true);
        let label = if saved {
            "Remove from Liked Songs"
        } else {
            "Save to Liked Songs"
        };
        let heart = accessible_node(&tree, label, Role::Button);
        let bounds = node_of(&tree, heart).bounds().unwrap();
        let centre = egui::pos2(
            ((bounds.x0 + bounds.x1) / 2.0) as f32,
            ((bounds.y0 + bounds.y1) / 2.0) as f32,
        );
        // A finger stays down for some frames, and the controls come up under
        // it meanwhile.
        let mut press = pointer_click(centre, Primary);
        let release = press.split_off(2);
        cover_frames(&ctx, &mut app, press, 10);
        cover_frames(&ctx, &mut app, release, 2);
        assert_eq!(
            app.is_saved(&now.uri) == Some(true),
            saved,
            "a tap before the veil shows does nothing unseen"
        );

        let (_, dark) = cover_frames(&ctx, &mut app, vec![], 20);
        assert_eq!(dark, 110, "the pointer over the cover shows them");
        cover_frames(&ctx, &mut app, pointer_click(centre, Primary), 2);
        assert_eq!(app.is_saved(&now.uri) == Some(true), !saved);
        let away = egui::Event::PointerMoved(egui::pos2(1270.0, 400.0));
        let (tree, dark) = cover_frames(&ctx, &mut app, vec![away], 30);
        assert_eq!(dark, 0, "a click leaves no focus holding them up");

        let play = if app.believed_playing() {
            "Pause"
        } else {
            "Play"
        };
        let playing = app.believed_playing();
        let play = accessible_node(&tree, play, Role::Button);
        let (_, dark) = cover_frames(
            &ctx,
            &mut app,
            vec![accessible_action(play, AccessibleAction::Click, None)],
            20,
        );
        assert_ne!(app.believed_playing(), playing);
        assert_eq!(dark, 110, "what was pressed is shown");
        app.backend.shutdown();
    }

    /// A local file has no album or show page to go to, so its title and
    /// artists under the full-screen cover, and on the player bar below,
    /// read as plain text rather than links.
    #[cfg(feature = "demo")]
    #[test]
    fn a_local_file_playing_reads_as_plain_text_not_links() {
        use egui::accesskit::Role;

        let (ctx, mut app) = accessible_app("local-cover-text");
        apply_flags(&mut app, None, Some("lyrics-fullscreen-view"));
        app.local.track = Some(crate::player::LocalTrack {
            uri: "spotify:local:Kasia:Kitchen Sessions:Kitchen Demo:180".into(),
            title: "Kitchen Demo".into(),
            artists: vec![crate::api::models::ArtistRef {
                id: None,
                name: "Kasia".into(),
                uri: None,
            }],
            album: "Kitchen Sessions".into(),
            duration_ms: 180_000,
            ..Default::default()
        });
        app.local.playback = crate::player::Playback::Playing;
        accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let drawn = |tree: &egui::accesskit::TreeUpdate, text: &str| {
            tree.nodes
                .iter()
                .any(|(_, node)| node.label() == Some(text) || node.value() == Some(text))
        };
        for label in ["Kitchen Demo", "Kasia"] {
            let links = tree
                .nodes
                .iter()
                .filter(|(_, node)| node.role() == Role::Link && node.label() == Some(label))
                .count();
            assert_eq!(links, 0, "{label:?} is plain text for a local file");
            assert!(drawn(&tree, label), "{label:?} is still drawn");
        }
        app.backend.shutdown();
    }

    #[test]
    fn translated_panel_states_keep_original_lyrics_and_failure_details() {
        use crate::i18n::{Locale, gettext};
        use clap::ValueEnum;
        for &locale in Locale::value_variants() {
            let (ctx, mut app) = accessible_app(&format!("translated-panel-states-{locale:?}"));
            app.locale = locale;
            app.show_lyrics_panel = true;
            app.lyrics_uri = app.now_playing().map(|now| now.uri);
            for fullscreen in [false, true] {
                app.lyrics_fullscreen = fullscreen.then_some(false);
                let view = |app: &mut App, ui: &mut egui::Ui| app.frame_ui(ui);
                let mut instrumental = sample_lyrics();
                instrumental.instrumental = true;
                for (state, messages) in [
                    (
                        Loadable::Loading,
                        vec![gettext(locale, "Loading lyrics").into_owned()],
                    ),
                    (
                        Loadable::Failed("fixture {count} 42".into()),
                        vec![
                            crate::ui::widgets::failure(
                                &gettext(locale, "Couldn't get the lyrics: {error}"),
                                "",
                            )
                            .0,
                            "Fixture {count} 42.".into(),
                        ],
                    ),
                    (
                        Loadable::Loaded(None),
                        vec![
                            gettext(locale, "No lyrics for this song yet").into_owned(),
                            gettext(
                                locale,
                                "None of your lyrics sources has it. New lyrics are added all the time, so check back later.",
                            )
                            .into_owned(),
                        ],
                    ),
                    (
                        Loadable::Loaded(Some(std::sync::Arc::new(instrumental))),
                        vec![
                            gettext(locale, "Instrumental").into_owned(),
                            gettext(locale, "No timed lyrics for this track.").into_owned(),
                        ],
                    ),
                    (
                        Loadable::Loaded(Some(std::sync::Arc::new(sample_lyrics()))),
                        vec!["But the night is wide and the road is long".to_owned()],
                    ),
                ] {
                    app.lyrics = state;
                    app.lyrics_following = false;
                    view_frame(&ctx, &mut app, vec![], view);
                    let painted = view_frame(&ctx, &mut app, vec![], view);
                    for message in messages {
                        assert!(
                            painted.iter().any(|(text, _)| text == &message),
                            "{locale:?}: missing {message}"
                        );
                    }
                }
            }
            for (state, messages) in [
                (
                    Loadable::Loading,
                    vec![gettext(locale, "Loading…").into_owned()],
                ),
                (
                    Loadable::Failed("fixture {count} 42".into()),
                    vec![
                        "fixture {count} 42".into(),
                        gettext(locale, "Retry").into_owned(),
                    ],
                ),
                (
                    Loadable::Loaded(Queue::default()),
                    vec![
                        gettext(locale, "Nothing queued").into_owned(),
                        gettext(locale, "Queued songs appear here.").into_owned(),
                    ],
                ),
            ] {
                app.queue = state;
                view_frame(&ctx, &mut app, vec![], crate::ui::queue::page);
                let painted = view_frame(&ctx, &mut app, vec![], crate::ui::queue::page);
                for message in messages {
                    assert!(
                        painted.iter().any(|(text, _)| text == &message),
                        "{locale:?}: missing {message}"
                    );
                }
            }
            app.queue_tab = QueueTab::Recents;
            app.recents.items.clear();
            app.recents_view = std::sync::Arc::from([]);
            app.recents.loaded_once = true;
            app.recents.complete = true;
            for (loading, error, sources) in [
                (
                    false,
                    None,
                    vec!["No recent plays", "Played songs appear here."],
                ),
                (true, None, vec!["Loading…"]),
                (false, Some("fixture failure".into()), vec!["Retry"]),
            ] {
                app.recents.loading = loading;
                app.recents.error = error;
                view_frame(&ctx, &mut app, vec![], crate::ui::queue::side_panel);
                let painted = view_frame(&ctx, &mut app, vec![], crate::ui::queue::side_panel);
                for source in sources {
                    assert!(
                        painted
                            .iter()
                            .any(|(text, _)| text == &gettext(locale, source))
                    );
                }
                if app.recents.error.is_some() {
                    let retry = painted
                        .iter()
                        .find(|(text, _)| text == &gettext(locale, "Retry"))
                        .unwrap()
                        .1
                        .center();
                    app.actions.clear();
                    view_frame(
                        &ctx,
                        &mut app,
                        pointer_click(retry, egui::PointerButton::Primary),
                        crate::ui::queue::side_panel,
                    );
                    assert!(
                        app.actions
                            .iter()
                            .any(|action| matches!(action, crate::model::Action::ReloadRecents))
                    );
                }
            }
            app.backend.shutdown();
        }
    }

    #[test]
    fn library_sort_menu_preserves_saved_order_and_keyboard_activation() {
        use crate::settings::{LibraryShelf, LibrarySort};
        use egui::accesskit::{Action as AccessibleAction, Role};
        let (ctx, mut app) = accessible_app("library-sort");
        app.settings.sidebar_order =
            vec!["spotify:playlist:pl4".into(), "spotify:playlist:pl1".into()];
        let saved = app.settings.sidebar_order.clone();
        accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let sort = accessible_node(&tree, "Local custom order", Role::Button);
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(sort, AccessibleAction::Click, None)],
        );
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        assert!(
            !tree
                .nodes
                .iter()
                .any(|(_, node)| node.label() == Some("Recently added"))
        );
        let name = accessible_node(&tree, "Name", Role::Button);
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(name, AccessibleAction::Focus, None)],
        );
        accessible_frame(
            &ctx,
            &mut app,
            vec![keyboard(egui::Key::Enter, egui::Modifiers::NONE)],
        );
        assert_eq!(
            app.settings.library_sort.get(&LibraryShelf::Playlists),
            Some(&LibrarySort::Name)
        );
        assert_eq!(app.settings.sidebar_order, saved);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let sort = accessible_node(&tree, "Name", Role::Button);
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(sort, AccessibleAction::Click, None)],
        );
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let local = accessible_node(&tree, "Local custom order", Role::Button);
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(local, AccessibleAction::Click, None)],
        );
        assert_eq!(
            app.settings.library_sort.get(&LibraryShelf::Playlists),
            Some(&LibrarySort::Local)
        );
        assert_eq!(app.settings.sidebar_order, saved);
        let restored: Settings =
            serde_json::from_str(&serde_json::to_string(&app.settings).unwrap()).unwrap();
        assert_eq!(restored.library_sort, app.settings.library_sort);
        assert_eq!(restored.sidebar_order, saved);
        app.backend.shutdown();
    }

    /// Home's podcast shelf uses the ordinary cards, leaves out audiobooks
    /// and shows no longer saved, and is not drawn at all when empty.
    #[test]
    fn the_home_podcast_shelf_shows_saved_podcasts_only() {
        let (ctx, mut app) = accessible_app("home-podcasts");
        let view = crate::ui::home::show;
        view_frame(&ctx, &mut app, vec![], view);
        let painted = view_frame(&ctx, &mut app, vec![], view);
        let has = |painted: &[(String, egui::Rect)], wanted: &str| {
            painted.iter().any(|(text, _)| text == wanted)
        };
        assert!(has(&painted, "Your podcasts"));
        assert!(has(&painted, "20 min left • Rework"));
        // Its newest episode is for the podcast's subscribers only (#1361).
        assert!(has(&painted, "Subscribers only • Song Exploder"));

        let rework = app.home.podcasts[0].0.uri.clone();
        app.audiobook_shows.insert(rework);
        let exploder = app.home.podcasts[1].0.uri.clone();
        app.saved.insert(exploder, false);
        let painted = view_frame(&ctx, &mut app, vec![], view);
        assert!(!has(&painted, "20 min left • Rework"));
        assert!(!has(&painted, "Subscribers only • Song Exploder"));
        assert!(has(&painted, "43 min left • Darknet Diaries"));

        app.home.podcasts.clear();
        let painted = view_frame(&ctx, &mut app, vec![], view);
        assert!(!has(&painted, "Your podcasts"));
        assert!(has(&painted, "Your top artists"));
        app.backend.shutdown();
    }

    /// The Home card's Play continues from the place that card shows, even
    /// when another loaded copy of the episode, here in saved episodes,
    /// still holds an older place.
    #[test]
    fn a_home_podcast_card_resumes_from_the_place_it_shows() {
        let (ctx, mut app) = accessible_app("home-podcast-resume");
        let card = app.home.podcasts[0].1[0].clone();
        assert_eq!(card.resume_ms(), Some(1_200_000));
        let mut stale = card.clone();
        stale.resume_point = Some(ResumePoint {
            fully_played: false,
            resume_position_ms: 600_000,
        });
        app.library.episodes.items.push(SavedEpisode {
            episode: stale,
            ..SavedEpisode::default()
        });
        let frame = |ctx: &egui::Context, app: &mut App, events| {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1280.0, 2200.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ui| crate::ui::home::show(app, ui),
            );
            output.textures_delta.clear();
            output
        };
        let painted = view_frame(&ctx, &mut app, vec![], crate::ui::home::show);
        let left = painted
            .iter()
            .find(|(text, _)| text == "20 min left • Rework")
            .map(|(_, rect)| rect.center())
            .expect("the started episode's card");
        frame(&ctx, &mut app, vec![egui::Event::PointerMoved(left)]);
        let tree = frame(&ctx, &mut app, vec![egui::Event::PointerMoved(left)])
            .platform_output
            .accesskit_update
            .unwrap();
        let play = tree
            .nodes
            .iter()
            .filter(|(_, node)| node.label() == Some("Play"))
            .filter_map(|(_, node)| node.bounds())
            .map(|bounds| {
                egui::pos2(
                    ((bounds.x0 + bounds.x1) / 2.0) as f32,
                    ((bounds.y0 + bounds.y1) / 2.0) as f32,
                )
            })
            // The hovered card's button sits on its cover, just above the text.
            .filter(|center| center.y < left.y && left.distance(*center) < 250.0)
            .min_by(|a, b| left.distance(*a).total_cmp(&left.distance(*b)))
            .expect("the card's Play button on hover");
        app.actions.clear();
        frame(
            &ctx,
            &mut app,
            vec![
                egui::Event::PointerMoved(play),
                egui::Event::PointerButton {
                    pos: play,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
                egui::Event::PointerButton {
                    pos: play,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
        assert!(
            app.actions.iter().any(|action| matches!(
                action,
                Action::PlayEpisode { uri, resume_ms: Some(1_200_000) } if *uri == card.uri
            )),
            "{:?}",
            app.actions
        );
        app.backend.shutdown();
    }

    /// Long saved and podcast episode lists retain their scroll extent and
    /// play the visible episode, including its resume point, far down the list.
    #[test]
    fn virtual_episode_lists_keep_their_rows_and_play_actions() {
        for dark in [false, true] {
            for size in [egui::vec2(720.0, 600.0), egui::vec2(1280.0, 800.0)] {
                for podcast in [false, true] {
                    let (ctx, mut app) = accessible_app("virtual-episodes");
                    if dark {
                        ctx.set_visuals(egui::Visuals::dark());
                    } else {
                        ctx.set_visuals(egui::Visuals::light());
                    }
                    app.palette = if dark {
                        crate::theme::Palette::dark()
                    } else {
                        crate::theme::Palette::light()
                    };
                    let mut template = app.library.episodes.items[0].clone();
                    template.episode.images.clear();
                    template.episode.resume_point = Some(ResumePoint {
                        fully_played: false,
                        resume_position_ms: 600_000,
                    });
                    let episodes: Vec<_> = (0..1000)
                        .map(|index| {
                            let mut saved = template.clone();
                            saved.episode.name = format!("Virtual episode {index}");
                            saved.episode.uri = format!("spotify:episode:virtual{index}");
                            saved
                        })
                        .collect();
                    let show = app.show_pages.get_mut("sh0").unwrap();
                    show.episodes.items = episodes.iter().map(|s| s.episode.clone()).collect();
                    show.episodes.total = Some(1000);
                    app.library.episodes.items = episodes;
                    app.library.episodes.total = Some(1000);
                    for offset in [0.0, 400.0 * crate::ui::show::EPISODE_ROW_HEIGHT] {
                        // Start a separate click sequence after scrolling, even
                        // when a later row occupies the same screen position.
                        let mut frame_time = if offset == 0.0 { 0.0 } else { 1.0 };
                        let mut draw = |events| {
                            frame_time += 1.0 / 60.0;
                            let mut height = 0.0;
                            let mut output = ctx.run_ui(
                                egui::RawInput {
                                    screen_rect: Some(egui::Rect::from_min_size(
                                        egui::Pos2::ZERO,
                                        size,
                                    )),
                                    time: Some(frame_time),
                                    events,
                                    ..Default::default()
                                },
                                |ui| {
                                    let scroll = egui::ScrollArea::vertical()
                                        .vertical_scroll_offset(offset)
                                        .show(ui, |ui| {
                                            if podcast {
                                                crate::ui::show::show(&mut app, ui, "sh0");
                                            } else {
                                                crate::ui::library::show(
                                                    &mut app,
                                                    ui,
                                                    Page::Episodes,
                                                );
                                            }
                                        });
                                    height = scroll.content_size.y;
                                },
                            );
                            output.textures_delta.clear();
                            assert!(height >= 1000.0 * crate::ui::show::EPISODE_ROW_HEIGHT);
                            menu_text(&output)
                        };
                        draw(vec![]);
                        let text = draw(vec![]);
                        let rows: Vec<_> = text
                            .iter()
                            .filter(|(name, rect)| {
                                name.starts_with("Virtual episode ")
                                    && rect.center().y > 0.0
                                    && rect.center().y < size.y
                            })
                            .collect();
                        assert!(!rows.is_empty() && rows.len() < 10, "{rows:?}");
                        let (name, rect) = rows[0];
                        let index: usize = name
                            .strip_prefix("Virtual episode ")
                            .unwrap()
                            .parse()
                            .unwrap();
                        if offset == 0.0 {
                            assert_eq!(index, 0);
                        } else {
                            assert!((390..410).contains(&index), "{index}");
                        }
                        for _ in 0..2 {
                            draw(pointer_click(rect.center(), egui::PointerButton::Primary));
                        }
                        assert!(
                            app.actions.iter().any(|action| matches!(
                                action,
                                Action::PlayEpisode { uri, resume_ms: Some(600_000) }
                                    if *uri == format!("spotify:episode:virtual{index}")
                            )),
                            "{:?}",
                            app.actions
                        );
                        app.actions.clear();
                    }
                    assert_eq!(app.library.episodes.items.len(), 1000);
                    assert_eq!(app.show_pages["sh0"].episodes.items.len(), 1000);
                    app.backend.shutdown();
                }
            }
        }
    }

    /// Spotify lists audiobooks among saved shows, but librespot can't play
    /// them, so the Podcasts shelf leaves out any show marked as one.
    #[test]
    fn the_podcasts_shelf_leaves_out_audiobooks() {
        let (ctx, mut app) = accessible_app("library-podcasts-audiobooks");
        let view = crate::ui::sidebar::show;
        view_frame(&ctx, &mut app, vec![], view);
        let painted = view_frame(&ctx, &mut app, vec![], view);
        let chip = painted
            .iter()
            .find(|(text, _)| text == "Podcasts")
            .unwrap()
            .1
            .center();
        view_frame(
            &ctx,
            &mut app,
            pointer_click(chip, egui::PointerButton::Primary),
            view,
        );
        let shows: Vec<(String, String)> = app
            .library
            .shows
            .items
            .iter()
            .map(|saved| (saved.show.uri.clone(), saved.show.name.clone()))
            .collect();
        assert!(shows.len() >= 2, "the demo library saves several shows");
        let painted = view_frame(&ctx, &mut app, vec![], view);
        assert!(painted.iter().any(|(text, _)| *text == shows[0].1));

        app.audiobook_shows.insert(shows[0].0.clone());
        let painted = view_frame(&ctx, &mut app, vec![], view);
        assert!(!painted.iter().any(|(text, _)| *text == shows[0].1));
        assert!(painted.iter().any(|(text, _)| *text == shows[1].1));
        app.backend.shutdown();
    }

    #[test]
    fn library_grid_toggle_is_accessible_and_persistent() {
        use egui::accesskit::{Action as AccessibleAction, Role};
        let (ctx, mut app) = accessible_app("library-grid-toggle");
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let grid = accessible_node(&tree, "Show as grid", Role::Button);
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(grid, AccessibleAction::Click, None)],
        );
        assert!(app.settings.sidebar_grid);

        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let list = accessible_node(&tree, "Show as list", Role::Button);
        assert!(tree.nodes.iter().any(|(_, node)| {
            node.role() == Role::Button && node.label() == Some("Discover Weekly")
        }));
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(list, AccessibleAction::Click, None)],
        );
        assert!(!app.settings.sidebar_grid);
        app.backend.shutdown();
    }

    #[test]
    fn library_folder_accessibility_labels_follow_the_locale() {
        use crate::i18n::Locale;
        use crate::player::RootlistEntry::{FolderEnd, FolderStart};
        use egui::accesskit::Role;
        let (ctx, mut app) = accessible_app("library-folder-labels");
        app.locale = Locale::German;
        app.settings.sidebar_grid = true;
        app.rootlist = vec![
            FolderStart {
                id: "focus".into(),
                name: "Focus".into(),
            },
            FolderEnd,
            FolderStart {
                id: "weekend".into(),
                name: "Weekend".into(),
            },
            FolderEnd,
        ];
        app.collapsed_folders = vec!["weekend".into()];

        let tree = accessible_frame(&ctx, &mut app, vec![]);
        accessible_node(&tree, "Focus, Ordner, ausgeklappt", Role::Button);
        accessible_node(&tree, "Weekend, Ordner, eingeklappt", Role::Button);
        app.backend.shutdown();
    }

    #[test]
    fn library_context_menu_labels_follow_the_locale() {
        use crate::i18n::{Locale, gettext};
        use egui::accesskit::{Action as AccessibleAction, Role};
        let (ctx, mut app) = accessible_app("library-menu-locale");
        app.locale = Locale::German;
        app.settings.liked_songs_pinned = false;
        let row = |tree: &egui::accesskit::TreeUpdate, label: &str| {
            let bounds = tree
                .nodes
                .iter()
                .find(|(_, node)| {
                    node.role() == Role::Button
                        && node.label() == Some(label)
                        && node.bounds().is_some_and(|bounds| bounds.x0 < 250.0)
                })
                .unwrap_or_else(|| panic!("missing sidebar row {label}"))
                .1
                .bounds()
                .unwrap();
            egui::Rect::from_min_max(
                egui::pos2(bounds.x0 as f32, bounds.y0 as f32),
                egui::pos2(bounds.x1 as f32, bounds.y1 as f32),
            )
        };

        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let liked = row(&tree, &gettext(Locale::German, "Liked Songs")).center();
        accessible_frame(
            &ctx,
            &mut app,
            pointer_click(liked, egui::PointerButton::Secondary),
        );
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        accessible_node(&tree, &gettext(Locale::German, "Play"), Role::Button);
        let pin = accessible_node(&tree, &gettext(Locale::German, "Pin to top"), Role::Button);
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(pin, AccessibleAction::Click, None)],
        );

        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let liked = row(&tree, &gettext(Locale::German, "Liked Songs")).center();
        accessible_frame(
            &ctx,
            &mut app,
            pointer_click(liked, egui::PointerButton::Secondary),
        );
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        accessible_node(&tree, &gettext(Locale::German, "Unpin"), Role::Button);
        app.backend.shutdown();
    }

    /// With lifting on, a right-click's menu hangs off the row instead of
    /// covering it, the page under it takes no clicks, and closing it leaves
    /// nothing behind. Off, the menu opens at the pointer as it always has.
    #[test]
    fn a_right_click_lifts_the_row_only_when_asked_to() {
        use egui::accesskit::Role;
        let (ctx, mut app) = accessible_app("held-menu");
        let bounds = |tree: &egui::accesskit::TreeUpdate, role: Role, label: &str| {
            tree.nodes
                .iter()
                .find(|(_, node)| {
                    node.role() == role
                        && node.label() == Some(label)
                        && node
                            .bounds()
                            .is_some_and(|bounds| role == Role::MenuItem || bounds.x0 < 250.0)
                })
                .and_then(|(_, node)| node.bounds())
                .map(|bounds| {
                    egui::Rect::from_min_max(
                        egui::pos2(bounds.x0 as f32, bounds.y0 as f32),
                        egui::pos2(bounds.x1 as f32, bounds.y1 as f32),
                    )
                })
        };
        for lifts in [false, true] {
            app.settings.held_menus = lifts;
            accessible_frame(&ctx, &mut app, vec![]);
            let tree = accessible_frame(&ctx, &mut app, vec![]);
            let row = bounds(&tree, Role::Button, "Liked Songs").expect("the row");
            accessible_frame(
                &ctx,
                &mut app,
                pointer_click(row.center(), egui::PointerButton::Secondary),
            );
            accessible_frame(&ctx, &mut app, vec![]);
            let tree = accessible_frame(&ctx, &mut app, vec![]);
            let play = bounds(&tree, Role::MenuItem, "Play").expect("the menu");
            let plate = crate::ui::held::lifted(&ctx);
            assert_eq!(plate.is_some(), lifts);
            if let Some(plate) = plate {
                assert!(play.top() >= plate.bottom(), "{play:?} covers {plate:?}");
            }
            let page = app.page().clone();
            let elsewhere = egui::pos2(row.center().x, row.bottom() + 300.0);
            app.actions.clear();
            if lifts {
                accessible_frame(
                    &ctx,
                    &mut app,
                    pointer_click(elsewhere, egui::PointerButton::Primary),
                );
                assert_eq!(app.page(), &page, "the click only closes the menu");
            } else {
                egui::Popup::close_all(&ctx);
            }
            for _ in 0..60 {
                accessible_frame(&ctx, &mut app, vec![]);
            }
            let tree = accessible_frame(&ctx, &mut app, vec![]);
            assert!(bounds(&tree, Role::MenuItem, "Play").is_none());
            assert!(crate::ui::held::lifted(&ctx).is_none());
        }
        app.backend.shutdown();
    }

    #[test]
    fn the_liked_songs_menu_is_as_narrow_as_the_other_menus() {
        use egui::accesskit::Role;
        let (ctx, mut app) = accessible_app("liked-menu-width");
        let button = |tree: &egui::accesskit::TreeUpdate, label: &str| {
            let bounds = tree
                .nodes
                .iter()
                // The sidebar's row is a button; the menu's rows are
                // fastframe-ui menu items.
                .find(|(_, node)| {
                    // Home has a tile of the same name.
                    let here = node.role() == Role::MenuItem
                        || node.bounds().is_some_and(|bounds| bounds.x0 < 250.0);
                    matches!(node.role(), Role::Button | Role::MenuItem)
                        && node.label() == Some(label)
                        && here
                })
                .unwrap_or_else(|| panic!("missing button {label}"))
                .1
                .bounds()
                .unwrap();
            (
                bounds.x0 as f32,
                bounds.x1 as f32,
                bounds.y0 as f32,
                bounds.y1 as f32,
            )
        };

        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let (x0, x1, y0, y1) = button(&tree, "Liked Songs");
        accessible_frame(
            &ctx,
            &mut app,
            pointer_click(
                egui::pos2((x0 + x1) / 2.0, (y0 + y1) / 2.0),
                egui::PointerButton::Secondary,
            ),
        );
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        // A menu item spans its menu, so its width is the menu's.
        let (x0, x1, _, _) = button(&tree, "Play");
        assert!(x1 - x0 <= 300.0, "the menu is {} points wide", x1 - x0);
        app.backend.shutdown();
    }

    #[test]
    fn library_grid_ignores_song_and_card_drops_behind_expanded_art() {
        use egui::accesskit::Role;
        let (ctx, mut app) = accessible_app("library-grid-art-drops");
        app.settings.sidebar_grid = true;
        app.settings.art_expanded = true;
        assert!(app.now_playing().unwrap().art_url.is_some());
        let frame = |ctx: &egui::Context, app: &mut App, events| {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1280.0, 800.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ui| crate::ui::sidebar::show(app, ui),
            );
            output.textures_delta.clear();
            output
                .platform_output
                .accesskit_update
                .expect("sidebar tree")
        };
        let tree = frame(&ctx, &mut app, vec![]);
        let art = ctx
            .read_response(egui::Id::unique("sidebar-art"))
            .expect("expanded artwork")
            .rect;
        let playlists = app.library.playlists.get().expect("demo playlists");
        // Pick an editable card actually covered by the artwork, regardless
        // of platform font metrics and title-bar height.
        let pos = tree
            .nodes
            .iter()
            .find_map(|(_, node)| {
                let label = node.label()?;
                if node.role() != Role::Button
                    || !playlists
                        .iter()
                        .any(|playlist| playlist.name == label && app.can_edit_playlist(playlist))
                {
                    return None;
                }
                let bounds = node.bounds()?;
                let card = egui::Rect::from_min_max(
                    egui::pos2(bounds.x0 as f32, bounds.y0 as f32),
                    egui::pos2(bounds.x1 as f32, bounds.y1 as f32),
                );
                let overlap = card.intersect(art);
                (overlap.width() > 16.0 && overlap.height() > 16.0).then(|| overlap.center())
            })
            .expect("an editable card behind the artwork");
        // A visible card, for the control drop that must still land.
        let visible = tree
            .nodes
            .iter()
            .find_map(|(_, node)| {
                let bounds = (node.role() == Role::Button && node.label() == Some("Liked Songs"))
                    .then(|| node.bounds())
                    .flatten()?;
                Some(egui::pos2(bounds.x0 as f32 + 24.0, bounds.y0 as f32 + 24.0))
            })
            .expect("Liked Songs card");
        assert!(!art.contains(visible));
        let release = |app: &mut App, pos| {
            frame(&ctx, app, vec![egui::Event::PointerMoved(pos)]);
            frame(
                &ctx,
                app,
                vec![egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                }],
            );
        };
        app.actions.clear();
        let song = PlayableItem::Track(Track {
            uri: "spotify:track:art-drop".into(),
            name: "Art drop".into(),
            ..Default::default()
        });
        egui::DragAndDrop::set_payload(
            &ctx,
            DragTrack {
                title: "Art drop".into(),
                image: None,
                items: vec![song],
                from: None,
                source_playlist: None,
                from_queue: false,
            },
        );
        release(&mut app, pos);
        assert!(!app.actions.iter().any(|action| matches!(
            action,
            Action::AddToPlaylist { .. } | Action::SetSavedMany { .. }
        )));
        egui::DragAndDrop::clear_payload(&ctx);

        let drag_card = || {
            egui::DragAndDrop::set_payload(
                &ctx,
                DragEntry {
                    uri: "spotify:playlist:pl1".into(),
                    title: "Late night focus".into(),
                    image: None,
                },
            );
        };
        let rearranged = |app: &App| {
            app.actions
                .iter()
                .any(|action| matches!(action, Action::ArrangeLibrary { .. }))
        };
        drag_card();
        release(&mut app, pos);
        assert!(!rearranged(&app), "a card dropped on the artwork moved");
        egui::DragAndDrop::clear_payload(&ctx);

        drag_card();
        release(&mut app, visible);
        assert!(rearranged(&app), "a card dropped on a visible card stayed");
        egui::DragAndDrop::clear_payload(&ctx);
        app.backend.shutdown();
    }

    #[test]
    fn library_grid_highlights_a_song_drop_target_during_drag() {
        use egui::accesskit::Role;
        let (ctx, mut app) = accessible_app("library-grid-drop-highlight");
        app.settings.sidebar_grid = true;
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let liked = tree
            .nodes
            .iter()
            .find_map(|(_, node)| {
                (node.role() == Role::Button && node.label() == Some("Liked Songs"))
                    .then(|| node.bounds())
                    .flatten()
                    .filter(|bounds| bounds.x0 < 250.0)
            })
            .expect("Liked Songs card");
        let pos = egui::pos2(liked.x0 as f32 + 24.0, liked.y0 as f32 + 24.0);
        egui::DragAndDrop::set_payload(
            &ctx,
            DragTrack {
                title: "Art drop".into(),
                image: None,
                items: vec![PlayableItem::Track(Track {
                    uri: "spotify:track:highlight".into(),
                    ..Default::default()
                })],
                from: None,
                source_playlist: None,
                from_queue: false,
            },
        );
        let run = |app: &mut App, events| {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1280.0, 800.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ui| app.frame_ui(ui),
            );
            output.textures_delta.clear();
            output
        };
        // Hold the button down away from the card, as a real drag does:
        // egui then stops reporting other widgets as hovered, so the
        // outline has to follow the pointer instead.
        let start = egui::pos2(900.0, 400.0);
        run(
            &mut app,
            vec![
                egui::Event::PointerMoved(start),
                egui::Event::PointerButton {
                    pos: start,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
        run(&mut app, vec![egui::Event::PointerMoved(pos)]);
        let output = run(&mut app, vec![egui::Event::PointerMoved(pos)]);
        assert!(ctx.input(|input| input.pointer.primary_down()));
        assert!(
            output.shapes.iter().any(|clipped| matches!(&clipped.shape,
                egui::epaint::Shape::Rect(rect)
                    if rect.stroke.width == 2.0
                        && rect.stroke.color == app.palette.accent
                        && rect.rect.contains(pos)
            )),
            "no accent outline on the drop target"
        );
        egui::DragAndDrop::clear_payload(&ctx);
        app.backend.shutdown();
    }

    #[test]
    fn library_grid_cards_navigate_and_their_corner_buttons_play() {
        use egui::accesskit::{Action as AccessibleAction, Role};
        let (ctx, mut app) = accessible_app("library-grid-card-actions");
        app.settings.sidebar_grid = true;
        app.open(Page::Search);

        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let card = accessible_node(&tree, "Sunday morning", Role::Button);
        let previous_context = app.playing_context_uri().map(|uri| uri.into_owned());
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(card, AccessibleAction::Click, None)],
        );
        assert_eq!(app.page(), &Page::Playlist("pl2".into()));
        assert_eq!(
            app.playing_context_uri().as_deref(),
            previous_context.as_deref()
        );

        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let play = accessible_node(&tree, "Play Sunday morning", Role::Button);
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(play, AccessibleAction::Click, None)],
        );
        assert_eq!(
            app.playing_context_uri().as_deref(),
            Some("spotify:playlist:pl2")
        );
        assert_eq!(app.page(), &Page::Playlist("pl2".into()));
        app.backend.shutdown();
    }

    #[test]
    fn double_clicking_a_library_grid_card_only_navigates() {
        let (ctx, mut app) = accessible_app("library-grid-double-click");
        app.settings.sidebar_grid = true;
        app.open(Page::Search);
        let view = crate::ui::sidebar::show;
        view_frame(&ctx, &mut app, vec![], view);
        let painted = view_frame(&ctx, &mut app, vec![], view);
        let card = sidebar_text(&painted, "Sunday morning").center();
        app.actions.clear();

        let [first, second] = double_click(card);
        view_frame(&ctx, &mut app, first, view);
        view_frame(&ctx, &mut app, second, view);

        assert!(played_contexts(&app).is_empty());
        assert!(
            app.actions
                .iter()
                .any(|action| matches!(action, Action::Open(Page::Playlist(id)) if id == "pl2"))
        );
        app.backend.shutdown();
    }

    #[test]
    fn library_sorts_finish_paging_without_retrying_failed_pages() {
        use crate::settings::{LibraryShelf, LibrarySort};
        for (shelf, label, page) in [
            (LibraryShelf::Albums, "Albums", Page::Albums),
            (LibraryShelf::Artists, "Artists", Page::Artists),
            (LibraryShelf::Podcasts, "Podcasts", Page::Podcasts),
        ] {
            let (ctx, mut app) = accessible_app(&format!("library-sort-paging-{shelf:?}"));
            let view = crate::ui::sidebar::show;
            // Keep each target fully on screen for the pointer click. The
            // narrow layout exercises the arrow controls in its own test.
            app.settings.sidebar_width = 500.0;
            app.settings.library_sort.insert(shelf, LibrarySort::Name);
            app.library.albums.next_offset = Some(50);
            app.library.artists.complete = false;
            app.library.artists.after = Some("next".into());
            app.library.shows.next_offset = Some(50);
            view_frame(&ctx, &mut app, vec![], view);
            let painted = view_frame(&ctx, &mut app, vec![], view);
            let position = painted
                .iter()
                .find(|(text, _)| text == label)
                .unwrap()
                .1
                .center();
            view_frame(
                &ctx,
                &mut app,
                pointer_click(position, egui::PointerButton::Primary),
                view,
            );
            app.actions.clear();
            view_frame(&ctx, &mut app, vec![], view);
            assert!(
                app.actions
                    .iter()
                    .any(|action| matches!(action, Action::LoadMore(found) if *found == page))
            );
            app.actions.clear();
            app.library.albums.error = Some("Try again later".into());
            app.library.artists.error = Some("Try again later".into());
            app.library.shows.error = Some("Try again later".into());
            for _ in 0..3 {
                view_frame(&ctx, &mut app, vec![], view);
                assert!(
                    !app.actions
                        .iter()
                        .any(|action| matches!(action, Action::LoadMore(found) if *found == page)),
                    "failed pages must not retry every frame"
                );
            }
            app.backend.shutdown();
        }
    }

    #[test]
    fn slow_banner_closes_or_opens_personal_app_setup() {
        use egui::accesskit::{Action as AccessibleAction, Role};

        for setup in [false, true] {
            let (ctx, mut app) = accessible_app(&format!("slow-banner-{setup}"));
            app.slow_banner = true;
            accessible_frame(&ctx, &mut app, vec![]);
            let tree = accessible_frame(&ctx, &mut app, vec![]);
            let button = accessible_node(
                &tree,
                if setup {
                    "Register RustiSpot"
                } else {
                    "Close banner"
                },
                Role::Button,
            );
            accessible_frame(
                &ctx,
                &mut app,
                vec![accessible_action(button, AccessibleAction::Click, None)],
            );
            assert!(!app.slow_banner);
            assert!(app.dialog.is_none());
            if setup {
                assert_eq!(app.page(), &Page::Settings);
                assert_eq!(app.settings.slow_app_banner.dismissals, 0);
            } else {
                assert_eq!(app.settings.slow_app_banner.dismissals, 1);
            }
            app.backend.shutdown();
        }
    }

    #[test]
    fn audio_key_banner_opens_the_device_picker_or_closes() {
        use egui::accesskit::{Action as AccessibleAction, Role};

        for other_device in [false, true] {
            let (ctx, mut app) = accessible_app(&format!("audio-key-banner-{other_device}"));
            app.audio_key_banner = true;
            app.slow_banner = true;
            app.show_devices = false;
            let title = "Spotify won't let this computer play this song right now.";
            let shows = |tree: &egui::accesskit::TreeUpdate, text: &str| {
                tree.nodes
                    .iter()
                    .any(|(_, node)| node.label() == Some(text) || node.value() == Some(text))
            };
            app.dialog = Some(Dialog::Shortcuts);
            accessible_frame(&ctx, &mut app, vec![]);
            let tree = accessible_frame(&ctx, &mut app, vec![]);
            assert!(!shows(&tree, title), "not over a dialog");
            app.dialog = None;
            accessible_frame(&ctx, &mut app, vec![]);
            let tree = accessible_frame(&ctx, &mut app, vec![]);
            assert!(shows(&tree, title));
            assert!(
                !shows(&tree, "Spotify is being slow on the shared sign-in."),
                "one banner at a time, the audio key's first"
            );
            let button = accessible_node(
                &tree,
                if other_device {
                    "Play on another device"
                } else {
                    "Close banner"
                },
                Role::Button,
            );
            accessible_frame(
                &ctx,
                &mut app,
                vec![accessible_action(button, AccessibleAction::Click, None)],
            );
            if other_device {
                assert!(app.show_devices, "the device picker opens");
                assert!(app.audio_key_banner, "until a device is chosen");
            } else {
                assert!(!app.audio_key_banner);
                assert!(app.slow_banner, "the slow banner's turn comes next");
            }
            app.backend.shutdown();
        }
    }

    #[test]
    fn personal_app_intro_can_be_dismissed_or_open_setup_with_keyboard_focus() {
        use egui::accesskit::{Action as AccessibleAction, Role};

        for setup in [false, true] {
            let (ctx, mut app) = accessible_app(&format!("personal-app-intro-{setup}"));
            app.dialog = Some(Dialog::PersonalAppIntro);
            accessible_frame(&ctx, &mut app, vec![]);
            let tree = accessible_frame(&ctx, &mut app, vec![]);
            let button = accessible_node(
                &tree,
                if setup {
                    "Register RustiSpot"
                } else {
                    "Not now"
                },
                Role::Button,
            );
            accessible_frame(
                &ctx,
                &mut app,
                vec![accessible_action(button, AccessibleAction::Click, None)],
            );
            assert!(app.dialog.is_none());
            assert!(app.settings.personal_app_intro_seen);
            if setup {
                assert_eq!(app.page(), &Page::Settings);
                accessible_frame(&ctx, &mut app, vec![]);
                assert!(
                    ctx.memory(
                        |memory| memory.has_focus(egui::Id::unique("personal-web-client-id"))
                    )
                );
            }
            app.backend.shutdown();
        }
        let (ctx, mut app) = accessible_app("personal-app-intro-escape");
        app.dialog = Some(Dialog::PersonalAppIntro);
        accessible_frame(&ctx, &mut app, vec![]);
        accessible_frame(
            &ctx,
            &mut app,
            vec![keyboard(egui::Key::Escape, egui::Modifiers::NONE)],
        );
        assert!(app.dialog.is_none());
        assert!(app.settings.personal_app_intro_seen);
        app.backend.shutdown();
    }

    fn settings_filter(ctx: &egui::Context) -> String {
        ctx.data_mut(|data| {
            data.get_temp::<String>(egui::Id::unique("settings-filter"))
                .unwrap_or_default()
        })
    }

    #[test]
    fn update_window_keeps_downloads_running_and_waits_for_restart() {
        use crate::updates::{DownloadState, Installation, Kind, Prepared};
        use egui::accesskit::{Action as AccessibleAction, Role};
        let (ctx, mut app) = accessible_app("update-window");
        app.update = Some(crate::updates::Release {
            version: "9.9.9".into(),
            url: "https://example.invalid/release".into(),
            published_at: None,
        });
        let installation = Installation {
            executable: std::path::PathBuf::from("/test/rustispot"),
            kind: Kind::Portable,
        };
        app.update_support = Some(Ok(installation.clone()));
        assert!(!app.show_update);
        app.actions.push(Action::ShowUpdate);
        accessible_frame(&ctx, &mut app, vec![]);
        // The window's first frame only measures it, and egui keeps
        // widgets it has not shown out of the screen-reader tree.
        accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let download = accessible_node(&tree, "Download update", Role::Button);
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(download, AccessibleAction::Click, None)],
        );
        assert!(matches!(
            app.update_download,
            DownloadState::Downloading { .. }
        ));
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let close = accessible_node(&tree, "Close update", Role::Button);
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(close, AccessibleAction::Click, None)],
        );
        assert!(!app.show_update);
        assert!(matches!(
            app.update_download,
            DownloadState::Downloading { .. }
        ));
        app.update_download =
            DownloadState::Ready(Box::new(Prepared::sample(installation, "9.9.9")));
        accessible_frame(&ctx, &mut app, vec![]);
        assert!(!app.show_update);
        assert!(matches!(app.update_download, DownloadState::Ready(_)));
        app.actions.push(Action::ShowUpdate);
        accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let restart = accessible_node(&tree, "Restart to update", Role::Button);
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(restart, AccessibleAction::Click, None)],
        );
        assert!(matches!(app.update_download, DownloadState::Installing));
        app.backend.shutdown();
    }

    /// Cmd+F selects what is already in the search field, so typing
    /// replaces the query rather than adding to it.
    #[test]
    fn cmd_f_selects_the_search_query() {
        let (ctx, mut app) = accessible_app("search-select-on-focus");
        app.open(Page::Home);
        let id = egui::Id::unique("global-search");
        let press_cmd_f = || {
            vec![egui::Event::Key {
                key: egui::Key::F,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::COMMAND,
            }]
        };

        // The shortcut becomes an action in this frame; the top bar focuses
        // the field and sets the selection on the next.
        accessible_frame(&ctx, &mut app, press_cmd_f());
        accessible_frame(&ctx, &mut app, vec![]);
        accessible_frame(&ctx, &mut app, vec![]);

        let range = egui::TextEdit::load_state(&ctx, id)
            .and_then(|state| state.cursor.char_range())
            .expect("the search field's cursor");
        assert_eq!(
            (range.secondary.index.0, range.primary.index.0),
            (0, 6),
            "the whole query is selected"
        );
        assert!(
            ctx.memory(|memory| memory.has_focus(id)),
            "the field keeps focus"
        );

        // A character in the frame after Cmd+F must replace the query. The
        // old order processed it before the selection, so it appended to
        // the old query and only then selected the updated one. Cover a
        // multibyte query too: the selection counts characters, not bytes.
        for query in ["Bonobo", "Björk"] {
            app.search.query = query.into();
            let end = query.chars().count();
            let mut state = egui::TextEdit::load_state(&ctx, id).expect("the field's state");
            state
                .cursor
                .set_char_range(Some(egui::text::CCursorRange::one(
                    egui::text::CCursor::new(end),
                )));
            state.store(&ctx, id);
            accessible_frame(&ctx, &mut app, press_cmd_f());
            accessible_frame(&ctx, &mut app, vec![egui::Event::Text("a".into())]);
            assert_eq!(
                app.search.query, "a",
                "the first typed character replaces {query}"
            );
        }

        app.backend.shutdown();
    }

    #[test]
    fn the_cross_on_a_recent_search_forgets_only_that_query() {
        use egui::accesskit::{Action as AccessibleAction, Role};
        let (ctx, mut app) = accessible_app("search-history");
        app.open(Page::Search);
        // Recent searches stand in for results only while nothing is searched
        app.search.query.clear();
        app.search.committed.clear();
        accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let forget = accessible_node(&tree, "Remove ambient", Role::Button);
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(forget, AccessibleAction::Click, None)],
        );
        assert_eq!(app.settings.search_history, ["Khruangbin", "Rework"]);
        assert!(
            app.search.committed.is_empty(),
            "the cross must forget a query without running it"
        );
        app.backend.shutdown();
    }

    /// #596: clearing the global search from another page empties the field
    /// without leaving that page.
    #[test]
    fn clearing_the_global_search_stays_on_the_current_page() {
        use egui::accesskit::{Action as AccessibleAction, Role};
        let (ctx, mut app) = accessible_app("global-search-clear");
        app.open(Page::Home);
        accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        assert!(!app.search.query.is_empty());
        let clear = tree
            .nodes
            .iter()
            .find(|(_, node)| {
                node.label() == Some("Clear")
                    && node.role() == Role::Button
                    && node.bounds().is_some_and(|bounds| bounds.y1 < 80.0)
            })
            .expect("Clear beside the global search")
            .0;
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(clear, AccessibleAction::Click, None)],
        );
        for _ in 0..3 {
            accessible_frame(&ctx, &mut app, vec![]);
        }
        assert!(app.search.query.is_empty());
        assert!(
            matches!(app.page(), Page::Home),
            "clearing must not open the search page"
        );
        assert!(
            ctx.memory(|memory| memory.has_focus(egui::Id::unique("global-search"))),
            "the field stays ready for the next query"
        );
        // Typing a new query drops the list under the field and stays on
        // the page; Enter opens the Search page.
        accessible_frame(&ctx, &mut app, vec![egui::Event::Text("Rework".into())]);
        accessible_frame(&ctx, &mut app, vec![]);
        assert_eq!(app.search.query, "Rework");
        assert!(matches!(app.page(), Page::Home));
        assert!(crate::ui::search_dropdown::DropdownState::load(&ctx).open);
        accessible_frame(
            &ctx,
            &mut app,
            vec![keyboard(egui::Key::Enter, egui::Modifiers::NONE)],
        );
        accessible_frame(&ctx, &mut app, vec![]);
        assert!(matches!(app.page(), Page::Search));
        assert_eq!(app.search.committed, "Rework");
        assert!(!crate::ui::search_dropdown::DropdownState::load(&ctx).open);
        app.backend.shutdown();
    }

    /// The magnifier in the global search submits what was typed, the way
    /// Enter does: the Search page opens for the query and the list under
    /// the field closes. A blank query leaves it a plain icon.
    #[test]
    fn the_global_search_magnifier_submits_the_query() {
        use egui::accesskit::{Action as AccessibleAction, Role};
        let (ctx, mut app) = accessible_app("global-search-magnifier");
        app.open(Page::Home);
        app.search.query.clear();
        accessible_frame(&ctx, &mut app, vec![]);
        let magnifier = |tree: &egui::accesskit::TreeUpdate| {
            let field = tree
                .nodes
                .iter()
                .find(|(_, node)| {
                    node.label() == Some("What do you want to play?")
                        && node.role() == Role::TextInput
                })
                .and_then(|(_, node)| node.bounds())
                .expect("the global search field");
            tree.nodes
                .iter()
                .find(|(_, node)| {
                    node.label() == Some("Search")
                        && node.role() == Role::Button
                        && node.bounds().is_some_and(|bounds| {
                            bounds.x1 <= field.x0 + 1.0
                                && bounds.y0 < field.y1
                                && bounds.y1 > field.y0
                        })
                })
                .map(|(id, _)| *id)
        };
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        assert!(magnifier(&tree).is_none(), "a blank query submits nothing");

        let id = egui::Id::unique("global-search");
        ctx.memory_mut(|memory| memory.request_focus(id));
        accessible_frame(&ctx, &mut app, vec![]);
        accessible_frame(&ctx, &mut app, vec![egui::Event::Text("Rework".into())]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        assert_eq!(app.search.query, "Rework");
        assert!(matches!(app.page(), Page::Home));
        assert!(crate::ui::search_dropdown::DropdownState::load(&ctx).open);
        let button = magnifier(&tree).expect("the magnifier is a Search button");
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(button, AccessibleAction::Click, None)],
        );
        accessible_frame(&ctx, &mut app, vec![]);
        assert!(matches!(app.page(), Page::Search));
        assert_eq!(app.search.committed, "Rework");
        assert!(!crate::ui::search_dropdown::DropdownState::load(&ctx).open);
        app.backend.shutdown();
    }

    /// Clicking the field drops recent searches under it, and a row opens
    /// the Search page for that query. Cmd+F does the same without leaving
    /// the page.
    #[test]
    fn the_search_field_drops_recent_searches_and_keeps_the_page() {
        let (ctx, mut app) = accessible_app("search-dropdown-recent");
        app.open(Page::Home);
        app.search.query.clear();
        accessible_frame(&ctx, &mut app, vec![]);
        accessible_frame(
            &ctx,
            &mut app,
            vec![egui::Event::Key {
                key: egui::Key::F,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::COMMAND,
            }],
        );
        accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        assert!(matches!(app.page(), Page::Home), "Cmd+F keeps the page");
        assert!(crate::ui::search_dropdown::DropdownState::load(&ctx).open);
        // Down picks the first recent search, Enter runs it.
        accessible_node(&tree, "Khruangbin", egui::accesskit::Role::Button);
        accessible_frame(
            &ctx,
            &mut app,
            vec![keyboard(egui::Key::ArrowDown, egui::Modifiers::NONE)],
        );
        accessible_frame(
            &ctx,
            &mut app,
            vec![keyboard(egui::Key::Enter, egui::Modifiers::NONE)],
        );
        accessible_frame(&ctx, &mut app, vec![]);
        assert!(matches!(app.page(), Page::Search));
        assert_eq!(app.search.query, "Khruangbin");
        // The Search page shows its own results, so the list is gone.
        assert!(!crate::ui::search_dropdown::DropdownState::load(&ctx).open);
        app.backend.shutdown();
    }

    #[cfg(feature = "demo")]
    #[test]
    fn search_cover_plays_on_release_and_keeps_the_field_focused() {
        let (ctx, mut app) = accessible_app("search-cover-click");
        app.open(Page::Home);
        app.search.focus_requested = true;
        app.search.results = Loadable::Loaded(SearchResults {
            tracks: Some(page(vec![track(1)])),
            ..Default::default()
        });
        // Draw only the bar so we can inspect the action before playback consumes it.
        let draw = |app: &mut App, time, events| {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    time: Some(time),
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1280.0, 800.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ui| crate::ui::topbar::show(app, ui),
            );
            output.textures_delta.clear();
            output
        };
        for time in [0.0, 0.01, 0.02] {
            let _ = draw(&mut app, time, vec![]);
        }
        let tree = draw(&mut app, 0.03, vec![])
            .platform_output
            .accesskit_update
            .unwrap();
        let cover = tree
            .nodes
            .iter()
            .find(|(_, node)| {
                node.label() == Some("Play") && node.role() == egui::accesskit::Role::Button
            })
            .unwrap()
            .1
            .bounds()
            .unwrap();
        let pos = egui::pos2(
            ((cover.x0 + cover.x1) / 2.0) as f32,
            ((cover.y0 + cover.y1) / 2.0) as f32,
        );
        let mut press = pointer_click(pos, egui::PointerButton::Primary);
        let release = press.pop().unwrap();
        app.actions.clear();
        let _ = draw(&mut app, 0.04, press);
        assert!(app.actions.is_empty());
        let _ = draw(&mut app, 0.05, vec![release]);
        // A fast second click must not pause or restart the selected song.
        let _ = draw(
            &mut app,
            0.10,
            pointer_click(pos, egui::PointerButton::Primary),
        );
        let _ = draw(&mut app, 0.11, vec![]);
        assert!(matches!(
            app.actions.as_slice(),
            [crate::model::Action::PlayUris { uris, index: 0 }] if uris.as_slice() == [track(1).uri]
        ));
        assert!(crate::ui::search_dropdown::DropdownState::load(&ctx).open);
        assert!(ctx.memory(|memory| memory.has_focus(egui::Id::unique("global-search"))));

        // egui shares click counts across buttons. A secondary click must
        // not swallow the next primary activation on the same cover.
        app.actions.clear();
        let _ = draw(
            &mut app,
            1.0,
            pointer_click(pos, egui::PointerButton::Secondary),
        );
        assert!(app.actions.is_empty());
        let _ = draw(
            &mut app,
            1.05,
            pointer_click(pos, egui::PointerButton::Primary),
        );
        assert!(matches!(
            app.actions.as_slice(),
            [crate::model::Action::PlayUris { uris, index: 0 }] if uris.as_slice() == [track(1).uri]
        ));

        let outside = egui::pos2(10.0, 750.0);
        let _ = draw(
            &mut app,
            2.0,
            pointer_click(outside, egui::PointerButton::Primary),
        );
        assert!(!crate::ui::search_dropdown::DropdownState::load(&ctx).open);
        app.backend.shutdown();
    }

    /// A song row in the list under the search field links its artist: the
    /// link opens the artist's page and closes the list. Its cover plays it
    /// and the + saves it, each without closing the list.
    #[cfg(feature = "demo")]
    #[test]
    fn the_search_dropdown_links_artists_and_offers_play_and_save() {
        use egui::accesskit::{Action as AccessibleAction, Role};
        let (ctx, mut app) = accessible_app("search-dropdown-row-controls");
        app.open(Page::Home);
        crate::demo::apply_flags(&mut app, None, Some("search-dropdown"));
        for _ in 0..4 {
            accessible_frame(&ctx, &mut app, vec![]);
        }
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        assert!(crate::ui::search_dropdown::DropdownState::load(&ctx).open);
        // The highest Bonobo link is the first song's, under the field; the
        // player bar's is at the bottom of the window.
        let link = tree
            .nodes
            .iter()
            .filter(|(_, node)| node.label() == Some("Bonobo") && node.role() == Role::Link)
            .min_by(|(_, a), (_, b)| {
                let top = |node: &egui::accesskit::Node| node.bounds().map_or(f64::MAX, |r| r.y0);
                top(a).total_cmp(&top(b))
            })
            .expect("a song row links its artist")
            .0;
        let plays = tree
            .nodes
            .iter()
            .filter(|(_, node)| node.label() == Some("Play") && node.role() == Role::Button)
            .count();
        assert!(plays >= 2, "each match's cover offers Play");
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(link, AccessibleAction::Click, None)],
        );
        accessible_frame(&ctx, &mut app, vec![]);
        assert!(
            matches!(app.page(), Page::Artist(_)),
            "the artist link opens the artist: {:?}",
            app.page()
        );
        assert!(!crate::ui::search_dropdown::DropdownState::load(&ctx).open);
        app.backend.shutdown();
    }

    /// The MilkDrop backdrop is a Lyrics setting, off by default, and the
    /// settings page can turn it on.
    #[test]
    fn the_milkdrop_backdrop_is_a_searchable_lyrics_setting() {
        use egui::accesskit::{Action as AccessibleAction, Role};
        let (ctx, mut app) = accessible_app("settings-milkdrop-backdrop");
        app.open(Page::Settings);
        assert!(!app.settings.lyrics_milkdrop);
        ctx.data_mut(|data| {
            data.insert_temp(
                egui::Id::unique("settings-filter"),
                "MilkDrop backdrop".to_string(),
            )
        });
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let toggle = accessible_node(&tree, "MilkDrop backdrop", Role::CheckBox);
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(toggle, AccessibleAction::Click, None)],
        );
        assert!(app.settings.lyrics_milkdrop);
        app.backend.shutdown();
    }

    /// The mini player's visualiser is chosen in Settings, not by clicking the
    /// display.
    #[test]
    fn the_mini_player_visualizer_is_a_settings_choice() {
        use crate::settings::VisMode;
        let (ctx, mut app) = accessible_app("settings-visualisation");
        app.open(Page::Settings);
        ctx.data_mut(|data| {
            data.insert_temp(
                egui::Id::unique("settings-filter"),
                "Visualisation".to_string(),
            )
        });
        let painted = view_frame(&ctx, &mut app, vec![], App::frame_ui);
        let combo = sidebar_text(&painted, "Spectrum analyser").center();
        view_frame(
            &ctx,
            &mut app,
            pointer_click(combo, egui::PointerButton::Primary),
            App::frame_ui,
        );
        let painted = view_frame(&ctx, &mut app, vec![], App::frame_ui);
        let scope = painted
            .iter()
            .filter(|(text, rect)| text == "Oscilloscope" && rect.center().y > combo.y)
            .map(|(_, rect)| rect.center())
            .next()
            .expect("the visualiser menu");
        view_frame(
            &ctx,
            &mut app,
            pointer_click(scope, egui::PointerButton::Primary),
            App::frame_ui,
        );
        assert_eq!(app.settings.vis, VisMode::Scope);
        app.backend.shutdown();
    }

    /// The lyrics settings window's rows share their subheading's card and
    /// stay switches a click toggles.
    #[test]
    fn lyrics_settings_rows_in_one_card_still_toggle() {
        use egui::accesskit::{Action as AccessibleAction, Role};
        let (ctx, mut app) = accessible_app("lyrics-settings-card");
        crate::ui::lyrics::open_settings_window(&ctx);
        accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let glow = accessible_node(&tree, "Glow", Role::Switch);
        accessible_node(&tree, "Distance blur", Role::Switch);
        let before = app.settings.lyrics_glow;
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(glow, AccessibleAction::Click, None)],
        );
        assert_ne!(app.settings.lyrics_glow, before);
        app.backend.shutdown();
    }

    /// The Sources page lists every source in order with its switch and
    /// moves; moving one up saves the new order and switching one off
    /// saves that.
    #[cfg(feature = "demo")]
    #[test]
    fn the_sources_page_orders_and_switches_sources() {
        use egui::accesskit::{Action as AccessibleAction, Role};
        let (ctx, mut app) = accessible_app("lyrics-settings-sources");
        crate::ui::lyrics::open_settings_window_on(&ctx, "sources");
        accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        for name in [
            "AMLL TTML DB",
            "Unison",
            "lrc.red",
            "NetEase Cloud Music",
            "Spotify",
            "LRCLIB",
        ] {
            accessible_node(&tree, name, Role::Switch);
        }
        let up = tree
            .nodes
            .iter()
            .filter(|(_, node)| node.label() == Some("Move up") && node.role() == Role::Button)
            .max_by(|(_, a), (_, b)| {
                let y = |node: &egui::accesskit::Node| node.bounds().map_or(0.0, |rect| rect.y0);
                y(a).total_cmp(&y(b))
            })
            .map(|(id, _)| *id)
            .expect("LRCLIB's move up, the lowest");
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(up, AccessibleAction::Click, None)],
        );
        assert_eq!(
            app.settings.lyrics_source_order,
            [
                "amll",
                "unison",
                "lrc_red",
                "better_lyrics",
                "netease",
                "lrcmux",
                "lrclib",
                "spotify"
            ]
        );
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let netease = accessible_node(&tree, "NetEase Cloud Music", Role::Switch);
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(netease, AccessibleAction::Click, None)],
        );
        assert_eq!(app.settings.lyrics_sources_off, ["netease"]);
        app.backend.shutdown();
    }

    /// Troubleshooting holds what to try when a song's lyrics are wrong and
    /// copies the details for a bug report.
    #[cfg(feature = "demo")]
    #[test]
    fn lyrics_troubleshooting_offers_a_way_out_of_wrong_lyrics() {
        use egui::accesskit::{Action as AccessibleAction, Role};
        let (ctx, mut app) = accessible_app("lyrics-settings-troubleshooting");
        crate::ui::lyrics::open_settings_window_on(&ctx, "troubleshooting");
        // Row titles are painted text, not named nodes, and the last rows are
        // below the window's first screenful, so each is searched for.
        let size = egui::vec2(1280.0, 800.0);
        let mut found = std::collections::HashSet::new();
        for query in ["ask every source again", "look stuck", "bug report"] {
            ctx.data_mut(|data| {
                data.insert_temp(
                    egui::Id::unique("lyrics-settings-window").with("query"),
                    query.to_owned(),
                );
            });
            view_frame_sized(&ctx, &mut app, vec![], App::frame_ui, size);
            let painted = view_frame_sized(&ctx, &mut app, vec![], App::frame_ui, size);
            found.extend(painted.into_iter().map(|(text, _)| text));
        }
        for label in [
            "Look up this song again",
            "Refresh this song's lyrics",
            "Copy details for a bug report",
        ] {
            assert!(found.contains(label), "missing {label}: {found:?}");
        }
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let copy = accessible_node(&tree, "Copy", Role::Button);
        app.toasts.clear();
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(copy, AccessibleAction::Click, None)],
        );
        assert!(
            app.toasts.iter().any(|toast| toast.message == "Copied"),
            "{:?}",
            app.toasts
                .iter()
                .map(|toast| &toast.message)
                .collect::<Vec<_>>()
        );
        app.backend.shutdown();
    }

    /// Every button on the Timing page reaches the playing song, and so does
    /// the same row found by search. They once did nothing: the page noted
    /// the choice, and only the Interface page passed it on.
    #[test]
    fn a_songs_timing_buttons_move_its_words() {
        use egui::accesskit::{Action as AccessibleAction, Role};
        let (ctx, mut app) = accessible_app("lyrics-settings-song-timing");
        let now = app.now_playing().expect("the demo plays a song");
        let key = app.lyrics_offset_key(&now);
        let before = app.lyrics_track_offsets.get(&key);
        crate::ui::lyrics::open_settings_window_on(&ctx, "timing");
        for (press, query) in [(1, ""), (2, "this song only")] {
            ctx.data_mut(|data| {
                data.insert_temp(
                    egui::Id::unique("lyrics-settings-window").with("query"),
                    query.to_owned(),
                );
            });
            accessible_frame(&ctx, &mut app, vec![]);
            let tree = accessible_frame(&ctx, &mut app, vec![]);
            let later = accessible_node(&tree, "+", Role::Button);
            accessible_frame(
                &ctx,
                &mut app,
                vec![accessible_action(later, AccessibleAction::Click, None)],
            );
            assert_eq!(
                app.lyrics_track_offsets.get(&key),
                before + press * crate::ui::lyrics::TIMING_STEP_MS
            );
        }
        app.backend.shutdown();
    }

    /// Troubleshooting > Performance offers Spicy's Limit Frame Rate, off by
    /// default, and its switch turns the cap on.
    #[test]
    fn lyrics_settings_offer_the_frame_rate_limit() {
        use egui::accesskit::{Action as AccessibleAction, Role};
        let (ctx, mut app) = accessible_app("lyrics-settings-fps-cap");
        crate::ui::lyrics::open_settings_window_on(&ctx, "troubleshooting");
        accessible_frame_height(&ctx, &mut app, vec![], 3000.0);
        let tree = accessible_frame_height(&ctx, &mut app, vec![], 3000.0);
        let limit = accessible_node(&tree, "Limit frame rate", Role::Switch);
        assert!(!app.settings.lyrics_fps_cap_enabled);
        accessible_frame_height(
            &ctx,
            &mut app,
            vec![accessible_action(limit, AccessibleAction::Click, None)],
            3000.0,
        );
        assert!(app.settings.lyrics_fps_cap_enabled);
        assert_eq!(app.settings.lyrics_fps_cap, 60);
        app.backend.shutdown();
    }

    /// Troubleshooting > Performance offers Pause with the Music, on by default,
    /// and its switch turns it off.
    #[test]
    fn lyrics_settings_offer_pause_with_the_music() {
        use egui::accesskit::{Action as AccessibleAction, Role};
        let (ctx, mut app) = accessible_app("lyrics-settings-pause-with-music");
        crate::ui::lyrics::open_settings_window_on(&ctx, "troubleshooting");
        accessible_frame_height(&ctx, &mut app, vec![], 3000.0);
        let tree = accessible_frame_height(&ctx, &mut app, vec![], 3000.0);
        let pause = accessible_node(&tree, "Pause with the music", Role::Switch);
        assert!(app.settings.lyrics_pause_with_music);
        accessible_frame_height(
            &ctx,
            &mut app,
            vec![accessible_action(pause, AccessibleAction::Click, None)],
            3000.0,
        );
        assert!(!app.settings.lyrics_pause_with_music);
        app.backend.shutdown();
    }

    /// Languages offers Spicy's Romanization, under each line unless
    /// chosen otherwise, and shows the choice that is saved.
    #[test]
    fn lyrics_settings_offer_the_romanisation_display() {
        let (ctx, mut app) = accessible_app("lyrics-settings-romanisation");
        crate::ui::lyrics::open_settings_window_on(&ctx, "languages");
        // Its row is far down a long page, where only drawn rows are painted.
        ctx.data_mut(|data| {
            data.insert_temp(
                egui::Id::unique("lyrics-settings-window").with("query"),
                "romanisation".to_owned(),
            );
        });
        let size = egui::vec2(1280.0, 800.0);
        // Row titles and a drop-down's choice are painted text, not named
        // nodes.
        let painted = |app: &mut App| {
            view_frame_sized(&ctx, app, vec![], App::frame_ui, size);
            view_frame_sized(&ctx, app, vec![], App::frame_ui, size)
        };
        let shows = |painted: &[(String, egui::Rect)], label: &str| {
            painted.iter().any(|(text, _)| text == label)
        };
        let drawn = painted(&mut app);
        assert!(shows(&drawn, "Romanisation"), "{drawn:?}");
        assert!(shows(&drawn, "Under each line"), "{drawn:?}");
        assert!(!shows(&drawn, "Replace the line"), "{drawn:?}");
        app.settings.lyrics_romanization_display = crate::settings::RomanizationDisplay::Replace;
        let drawn = painted(&mut app);
        assert!(shows(&drawn, "Replace the line"), "{drawn:?}");
        assert!(!shows(&drawn, "Under each line"), "{drawn:?}");
        app.backend.shutdown();
    }

    #[test]
    fn settings_search_filters_rows_clearing_and_empty_state() {
        use egui::accesskit::{Action as AccessibleAction, Role};
        let (ctx, mut app) = accessible_app("settings-search");
        app.open(Page::Settings);
        accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let field = accessible_node(&tree, "Search settings", Role::TextInput);
        // Typing narrows the page to matching rows.
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(field, AccessibleAction::Focus, None)],
        );
        let tree = accessible_frame(&ctx, &mut app, vec![egui::Event::Text("volume".into())]);
        assert_eq!(settings_filter(&ctx), "volume");
        accessible_node(&tree, "Normalize volume", Role::CheckBox);
        assert!(
            !tree
                .nodes
                .iter()
                .any(|(_, node)| node.label() == Some("Compact track list")),
            "non-matching rows stay hidden while filtering"
        );
        // Clearing the field brings every row back.
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        // The populated demo also has a global search, with its own Clear
        // button. Accessibility tree order does not identify which field a
        // button belongs to. Click the one beside the Settings input.
        let field = accessible_node(&tree, "Search settings", Role::TextInput);
        let field_bounds = tree
            .nodes
            .iter()
            .find(|(id, _)| *id == field)
            .unwrap()
            .1
            .bounds()
            .unwrap();
        let field_y = (field_bounds.y0 + field_bounds.y1) / 2.0;
        let clear_buttons: Vec<_> = tree
            .nodes
            .iter()
            .filter(|(_, node)| node.label() == Some("Clear") && node.role() == Role::Button)
            .collect();
        assert_eq!(clear_buttons.len(), 2, "both searches have a Clear button");
        let clear = clear_buttons
            .iter()
            .find(|(_, node)| {
                node.bounds()
                    .is_some_and(|bounds| bounds.y0 <= field_y && field_y <= bounds.y1)
            })
            .expect("Clear beside Search settings")
            .0;
        let global_search = app.search.query.clone();
        let tree = accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(clear, AccessibleAction::Click, None)],
        );
        assert!(settings_filter(&ctx).is_empty());
        assert_eq!(
            app.search.query, global_search,
            "global search stays intact"
        );
        accessible_node(&tree, "Compact track list", Role::CheckBox);
        // Gibberish matches nothing: every section's controls disappear
        // and the empty state takes the page. (Plain labels expose no
        // accesskit name, so the empty state itself is covered through
        // the absence of each section's controls.)
        let field = accessible_node(&tree, "Search settings", Role::TextInput);
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(field, AccessibleAction::Focus, None)],
        );
        let tree = accessible_frame(&ctx, &mut app, vec![egui::Event::Text("zzznope".into())]);
        assert_eq!(settings_filter(&ctx), "zzznope");
        for (label, role) in [
            ("Sign out", Role::Button),
            ("Normalize volume", Role::CheckBox),
            ("Dark", Role::Button),
            ("Switch to it", Role::Button),
            ("MilkDrop window", Role::CheckBox),
            ("Equalizer", Role::CheckBox),
            ("Clear artwork", Role::Button),
            ("Check for updates", Role::Button),
        ] {
            assert!(
                tree.nodes
                    .iter()
                    .all(|(_, node)| !(node.label() == Some(label) && node.role() == role)),
                "{label} is hidden when nothing matches"
            );
        }
        app.backend.shutdown();
    }

    #[test]
    fn personal_app_setup_clears_a_saved_settings_search() {
        use egui::accesskit::{Action as AccessibleAction, Role};
        let (ctx, mut app) = accessible_app("settings-search-setup");
        app.open(Page::Settings);
        accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let field = accessible_node(&tree, "Search settings", Role::TextInput);
        // Search for something that hides the Account section...
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(field, AccessibleAction::Focus, None)],
        );
        accessible_frame(&ctx, &mut app, vec![egui::Event::Text("theme".into())]);
        assert_eq!(settings_filter(&ctx), "theme");
        // ...leave Settings...
        app.open(Page::Home);
        accessible_frame(&ctx, &mut app, vec![]);
        // ...and enter Personal App setup, which must reveal and focus
        // the Client ID field instead of landing on a filtered-out row.
        app.dialog = Some(Dialog::PersonalAppIntro);
        accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let setup = accessible_node(&tree, "Register RustiSpot", Role::Button);
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(setup, AccessibleAction::Click, None)],
        );
        assert_eq!(app.page(), &Page::Settings);
        assert!(
            settings_filter(&ctx).is_empty(),
            "setup must drop the saved search so its row is visible"
        );
        accessible_frame(&ctx, &mut app, vec![]);
        assert!(
            ctx.memory(|memory| memory.has_focus(egui::Id::unique("personal-web-client-id"))),
            "the Client ID field takes focus once its row is visible"
        );
        app.backend.shutdown();
    }

    fn settings_text(ctx: &egui::Context, app: &mut App, query: &str) -> Vec<String> {
        ctx.data_mut(|data| {
            data.insert_temp(egui::Id::unique("settings-filter"), query.to_owned());
        });
        view_frame(ctx, app, vec![], crate::ui::settings::show);
        view_frame(ctx, app, vec![], crate::ui::settings::show)
            .into_iter()
            .map(|(text, _)| text)
            .collect()
    }

    #[test]
    fn storage_shows_measured_sizes_and_refreshes_after_clearing() {
        use crate::storage::Size;
        let (ctx, mut app) = accessible_app("storage-sizes");
        std::fs::create_dir_all(&app.dirs.state).unwrap();
        std::fs::create_dir_all(app.dirs.art_cache_dir()).unwrap();
        std::fs::create_dir_all(app.dirs.audio_cache_dir().join("nested")).unwrap();
        std::fs::write(app.dirs.art_cache_dir().join("sample"), [0; 13]).unwrap();
        std::fs::write(app.dirs.audio_cache_dir().join("nested/sample"), [0; 27]).unwrap();
        app.plays.record(track(0), jiff::Timestamp::now());
        let history = serde_json::to_vec(app.plays.plays()).unwrap();
        let history_size = history.len() as u64;
        std::fs::write(app.dirs.history_file(), history).unwrap();
        // `art: false` leaves the artwork cache out of the comparison: a demo
        // cover fetched while the audio cache clears can land in it.
        let wait = |app: &mut App, expected: [Size; 3], art: bool| {
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
            loop {
                let text = settings_text(&ctx, app, "Storage");
                let sizes = &app.storage_usage.sizes;
                if (!art || sizes[0] == expected[0]) && sizes[1..] == expected[1..] {
                    break text;
                }
                assert!(
                    std::time::Instant::now() < deadline,
                    "storage scan timed out: expected {expected:?}, got {:?}",
                    app.storage_usage.sizes
                );
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
        };
        let text = wait(
            &mut app,
            [Size::Bytes(13), Size::Bytes(27), Size::Bytes(history_size)],
            true,
        );
        for label in [
            "Artwork cache · 13 B".to_owned(),
            "Audio cache · 27 B".to_owned(),
            format!(
                "Play history · {}",
                crate::storage::format_bytes(history_size)
            ),
        ] {
            assert!(text.iter().any(|text| text == &label), "{text:?}");
        }
        // Run the real action handler without drawing the rest of the app,
        // whose demo covers would download and refill the cache under test.
        app.apply(Action::ClearArtCache, &ctx);
        wait(
            &mut app,
            [Size::Bytes(0), Size::Bytes(27), Size::Bytes(history_size)],
            true,
        );
        app.apply(Action::ClearPlayHistory, &ctx);
        wait(
            &mut app,
            [Size::Bytes(0), Size::Bytes(27), Size::Bytes(2)],
            true,
        );
        assert!(app.plays.is_empty());
        app.apply(Action::ClearAudioCache, &ctx);
        assert!(app.clearing_audio_cache);
        let text = settings_text(&ctx, &mut app, "Storage");
        assert!(text.iter().any(|text| text == "Clearing…"));
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while app.clearing_audio_cache {
            app.background_frame(&ctx);
            assert!(
                std::time::Instant::now() < deadline,
                "audio clear timed out"
            );
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        wait(
            &mut app,
            [Size::Bytes(0), Size::Bytes(0), Size::Bytes(2)],
            false,
        );
        app.backend.shutdown();
    }

    /// `wmp-skin=` pointed at the real skins folder must leave it whole: it
    /// once truncated a skin by copying it through a link onto itself.
    #[cfg(unix)]
    #[test]
    fn placing_a_demo_skin_never_writes_through_a_link_or_onto_its_source() {
        use std::os::unix::fs::symlink;
        let root = std::env::temp_dir().join(format!("rustispot-demo-skin-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let real = root.join("real");
        std::fs::create_dir_all(&real).unwrap();
        let skin = real.join("skin.wmz");
        std::fs::write(&skin, b"the skin").unwrap();
        let read = |path: &std::path::Path| std::fs::read(path).unwrap();

        // A plain copy, and the source stays put.
        let plain = root.join("plain/skins");
        assert_eq!(place_skin(&skin, &plain).unwrap(), "skin.wmz");
        assert_eq!(read(&plain.join("skin.wmz")), b"the skin");

        // The folder the skin is already in: nothing to write.
        assert_eq!(place_skin(&skin, &real).unwrap(), "skin.wmz");
        assert_eq!(read(&skin), b"the skin");

        // A linked skins folder is refused, even though the source is there.
        let linked = root.join("linked");
        std::fs::create_dir_all(&linked).unwrap();
        symlink(&real, linked.join("skins")).unwrap();
        assert!(place_skin(&skin, &linked.join("skins")).is_err());
        assert_eq!(read(&skin), b"the skin");

        // So is a linked config folder above it.
        symlink(&root, root.join("config")).unwrap();
        assert!(place_skin(&skin, &root.join("config/real")).is_err());
        assert_eq!(read(&skin), b"the skin");

        // A link where the copy goes is replaced; what it points at is not
        // touched, however that file is reached.
        let other = root.join("other.wmz");
        std::fs::write(&other, b"another skin").unwrap();
        let folder = root.join("links");
        std::fs::create_dir_all(&folder).unwrap();
        symlink(&other, folder.join("skin.wmz")).unwrap();
        assert_eq!(place_skin(&skin, &folder).unwrap(), "skin.wmz");
        assert_eq!(read(&other), b"another skin");
        assert!(
            !std::fs::symlink_metadata(folder.join("skin.wmz"))
                .unwrap()
                .file_type()
                .is_symlink()
        );

        // A link back to the source itself: nothing to write.
        let looped = root.join("looped");
        std::fs::create_dir_all(&looped).unwrap();
        symlink(&skin, looped.join("skin.wmz")).unwrap();
        assert_eq!(place_skin(&skin, &looped).unwrap(), "skin.wmz");
        assert_eq!(read(&skin), b"the skin");

        // A hard link shares the source's contents; it is replaced too.
        let hard = root.join("hard");
        std::fs::create_dir_all(&hard).unwrap();
        std::fs::hard_link(&skin, hard.join("skin.wmz")).unwrap();
        assert_eq!(place_skin(&skin, &hard).unwrap(), "skin.wmz");
        assert_eq!(read(&skin), b"the skin");
        assert_eq!(read(&hard.join("skin.wmz")), b"the skin");

        let _ = std::fs::remove_dir_all(root);
    }

    /// A Windows Media Player skin is listed under its own title, even from
    /// a `.zip`, and choosing one says what it lacks before it has loaded.
    #[test]
    fn the_mini_player_settings_give_each_kind_of_skin_its_own_source() {
        let (ctx, mut app) = accessible_app("settings-media-player-skin");
        let folder = app.dirs.skins_dir();
        std::fs::create_dir_all(&folder).unwrap();
        let archive = crate::skin::zip::write(&[(
            "chrome.wms",
            br#"<VIEW width="30" height="20"/>"#.as_slice(),
            false,
        )]);
        std::fs::write(folder.join("chrome.zip"), archive).unwrap();
        // The folder is listed on another thread.
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        let mut text = settings_text(&ctx, &mut app, "Mini player");
        while !text.iter().any(|text| text == "chrome") {
            assert!(
                std::time::Instant::now() < deadline,
                "the skins were not listed: {text:?}"
            );
            std::thread::sleep(std::time::Duration::from_millis(5));
            text = settings_text(&ctx, &mut app, "Mini player");
        }
        let count = |wanted: &str| text.iter().filter(|text| *text == wanted).count();
        assert_eq!(count("Winamp"), 1);
        assert_eq!(count("Windows Media Player"), 1);
        assert_eq!(count("chrome"), 1);
        assert_eq!(count("Skin Museum"), 1);
        assert_eq!(count("Windows Media Player Skins Collection"), 1);
        // One folder holds both kinds, so one button opens it, on its own row.
        assert_eq!(count("Skins folder"), 1);
        assert_eq!(count("Open folder"), 1);
        let _ = std::fs::remove_dir_all(folder.parent().unwrap().parent().unwrap());
    }

    /// A copy Homebrew or another manager installed is told where updates
    /// come from in the listener's language, and any other reason shows as is.
    #[test]
    fn a_managed_copy_is_told_how_to_update_in_its_own_language() {
        use crate::i18n::{Locale, gettext};
        let (ctx, mut app) = accessible_app("update-managed");
        app.locale = Locale::German;
        app.show_update = true;
        app.update = Some(crate::updates::Release {
            version: "9.9.9".into(),
            url: "https://github.com/SSoggyTacoMan/rustispot/releases/tag/v9.9.9".into(),
            published_at: None,
        });
        let told = gettext(
            Locale::German,
            "RustiSpot can't update this copy itself. Download the new version from GitHub, or update it the way you installed it.",
        );
        let reason = crate::updates::Unsupported::Homebrew.to_string();
        assert!(!told.contains("GitHub, or"), "the German catalogue has it");
        for managed in [true, false] {
            app.update_support = Some(Err(crate::updates::Notice {
                reason: reason.clone(),
                managed,
                route: None,
            }));
            let view = |app: &mut App, ui: &mut egui::Ui| app.frame_ui(ui);
            view_frame(&ctx, &mut app, vec![], view);
            let painted = view_frame(&ctx, &mut app, vec![], view);
            let shows = |text: &str| painted.iter().any(|(shown, _)| shown == text);
            assert_eq!(shows(&told), managed, "{painted:?}");
            assert_eq!(shows(&reason), !managed, "{painted:?}");
        }
        app.backend.shutdown();
    }

    /// The About card credits upstream Spotifast and who made it, and each name opens
    /// its own site.
    #[test]
    fn the_about_card_credits_upstream_and_its_author() {
        let (ctx, mut app) = accessible_app("about-credit");
        // Only the About card says this. Other sections fill in from
        // background reads, which would move the names between the frame that
        // places them and the click.
        settings_text(&ctx, &mut app, "librespot");
        for (name, site) in [
            ("Spotifast", crate::ui::widgets::SPOTIFAST_URL),
            ("Carmine Paolino", crate::ui::widgets::AUTHOR_URL),
        ] {
            let texts = view_frame(&ctx, &mut app, vec![], crate::ui::settings::show);
            assert!(
                texts.iter().any(|(text, _)| text.contains("Built on")),
                "{texts:?}"
            );
            let at = texts
                .iter()
                .find(|(text, _)| text == name)
                .map(|(_, rect)| rect.center())
                .unwrap_or_else(|| panic!("{name} is credited: {texts:?}"));
            app.actions.clear();
            let press = |pressed| egui::Event::PointerButton {
                pos: at,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            };
            view_frame(
                &ctx,
                &mut app,
                vec![egui::Event::PointerMoved(at), press(true), press(false)],
                crate::ui::settings::show,
            );
            assert!(
                app.actions
                    .iter()
                    .any(|action| matches!(action, Action::OpenUrl(url) if url == site)),
                "{name}: {:?}",
                app.actions
            );
        }
        app.backend.shutdown();
    }

    #[test]
    fn settings_search_finds_complete_descriptions_and_current_status() {
        let (ctx, mut app) = accessible_app("settings-search-text");
        for (query, row) in [
            ("without a cover", "Compact track list"),
            ("Ctrl+0", "Interface zoom"),
            ("Rust", "About"),
            ("installs them the next time", "Update automatically"),
        ] {
            let query = if cfg!(target_os = "macos") && query == "Ctrl+0" {
                "Cmd+0"
            } else {
                query
            };
            let text = settings_text(&ctx, &mut app, query);
            assert!(text.iter().any(|text| text == row), "{query}: {text:?}");
        }
        // fastframe-audio is the only output: Settings has no backend row.
        for query in ["Rodio", "ALSA", "PulseAudio"] {
            let text = settings_text(&ctx, &mut app, query);
            assert!(!text.iter().any(|text| text == "Audio output"), "{query}");
        }
        app.local_playback =
            crate::backend::LocalPlayback::Failed("Test connection failure".into());
        let text = settings_text(&ctx, &mut app, "connection failure");
        assert!(text.iter().any(|text| text == "Status: Unavailable"));
        app.backend.shutdown();
    }

    #[test]
    fn settings_search_never_shows_a_section_for_an_unavailable_row() {
        let (ctx, mut app) = accessible_app("settings-search-availability");
        let text = settings_text(&ctx, &mut app, "Show in taskbar");
        assert_eq!(text.iter().any(|text| text == "Mini player"), cfg!(windows));
        if !cfg!(windows) {
            assert!(text.iter().any(|text| text.starts_with("No settings for")));
        }
        app.demo_windows_controls = true;
        let text = settings_text(&ctx, &mut app, "Show in taskbar");
        assert!(text.iter().any(|text| text == "Mini player"));
        assert!(text.iter().any(|text| text == "Show in taskbar"));

        app.settings.web_client_id = None;
        app.web_app = None;
        let text = settings_text(&ctx, &mut app, "RustiSpot registered");
        assert!(!text.iter().any(|text| text == "Account"));
        assert!(text.iter().any(|text| text.starts_with("No settings for")));
        app.settings.web_client_id = Some("test-client".into());
        app.web_app = Some("test-client".into());
        let text = settings_text(&ctx, &mut app, "RustiSpot registered");
        assert!(text.iter().any(|text| text == "RustiSpot registered"));
        app.backend.shutdown();
    }

    #[test]
    fn create_an_app_row_hides_once_the_personal_app_is_ready() {
        let (ctx, mut app) = accessible_app("settings-create-app");
        app.settings.web_client_id = None;
        app.web_app = None;
        let text = settings_text(&ctx, &mut app, "Account");
        assert!(text.iter().any(|text| text == "Register RustiSpot"));

        app.settings.web_client_id = Some("test-client".into());
        let text = settings_text(&ctx, &mut app, "Account");
        assert!(text.iter().any(|text| text == "Register RustiSpot"));
        assert!(text.iter().any(|text| text == "Authorize your Client ID"));

        app.web_app = Some("test-client".into());
        let text = settings_text(&ctx, &mut app, "Account");
        assert!(text.iter().any(|text| text == "RustiSpot registered"));
        assert!(!text.iter().any(|text| text == "Register RustiSpot"));
        assert!(!text.iter().any(|text| text == "Setup guide"));
        app.backend.shutdown();
    }

    #[test]
    fn settings_search_keeps_apply_available_after_a_playback_edit() {
        use egui::accesskit::{Action as AccessibleAction, Role};
        let (ctx, mut app) = accessible_app("settings-search-apply");
        app.open(Page::Settings);
        ctx.data_mut(|data| {
            data.insert_temp(egui::Id::unique("settings-filter"), "normalize".to_string())
        });
        accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let toggle = accessible_node(&tree, "Normalize volume", Role::CheckBox);
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(toggle, AccessibleAction::Click, None)],
        );
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        accessible_node(&tree, "Apply and restart playback", Role::Button);
        app.backend.shutdown();
    }

    #[test]
    fn accessible_sliders_accept_keyboard_and_screen_reader_values() {
        use crate::ui::widgets::{SliderEvent, thin_slider};
        use egui::accesskit::{Action, ActionData, Role};
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        crate::theme::install(&ctx);
        let palette = crate::theme::Palette::dark();
        let mut value = 0.5;
        let mut render = |events| {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    events,
                    ..Default::default()
                },
                |ui| {
                    if let SliderEvent::Committed(next) = thin_slider(
                        ui,
                        &palette,
                        egui::Id::unique("test-volume"),
                        "Volume (%)",
                        value,
                        200.0,
                        Some(0.05),
                    ) {
                        value = next;
                    }
                },
            );
            output.textures_delta.clear();
            (value, output.platform_output.accesskit_update.unwrap())
        };
        let (_, tree) = render(vec![]);
        let slider = accessible_node(&tree, "Volume (%)", Role::Slider);
        render(vec![accessible_action(slider, Action::Focus, None)]);
        let (value, _) = render(vec![keyboard(egui::Key::ArrowRight, egui::Modifiers::NONE)]);
        assert!((value - 0.55).abs() < 0.001);
        let (value, tree) = render(vec![accessible_action(
            slider,
            Action::SetValue,
            Some(ActionData::NumericValue(35.0)),
        )]);
        assert!((value - 0.35).abs() < 0.001);
        let node = &tree.nodes.iter().find(|(id, _)| *id == slider).unwrap().1;
        assert!((node.numeric_value().unwrap() - 35.0).abs() < 0.001);
        assert_eq!(node.min_numeric_value(), Some(0.0));
        assert_eq!(node.max_numeric_value(), Some(100.0));
        let (value, _) = render(vec![accessible_action(
            slider,
            Action::SetValue,
            Some(ActionData::NumericValue(200.0)),
        )]);
        assert_eq!(value, 1.0);
        let (value, _) = render(vec![accessible_action(
            slider,
            Action::SetValue,
            Some(ActionData::NumericValue(f64::NAN)),
        )]);
        assert_eq!(value, 1.0);
    }

    #[test]
    fn accessible_switch_has_a_name_state_and_keyboard_activation() {
        use egui::accesskit::{Action, Role, Toggled};
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        crate::theme::install(&ctx);
        let palette = crate::theme::Palette::dark();
        let mut on = false;
        let mut render = |events| {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    events,
                    ..Default::default()
                },
                |ui| {
                    crate::ui::widgets::switch(ui, &palette, "Autoplay", &mut on);
                },
            );
            output.textures_delta.clear();
            (on, output.platform_output.accesskit_update.unwrap())
        };
        let (_, tree) = render(vec![]);
        let switch = accessible_node(&tree, "Autoplay", Role::CheckBox);
        let node = &tree.nodes.iter().find(|(id, _)| *id == switch).unwrap().1;
        assert_eq!(node.toggled(), Some(Toggled::False));
        render(vec![accessible_action(switch, Action::Focus, None)]);
        let (on, tree) = render(vec![keyboard(egui::Key::Space, egui::Modifiers::NONE)]);
        assert!(on);
        let node = &tree.nodes.iter().find(|(id, _)| *id == switch).unwrap().1;
        assert_eq!(node.toggled(), Some(Toggled::True));
    }

    /// Whether the button called `label` that reports on or off is on. Other
    /// buttons may share the name.
    fn pressed(tree: &egui::accesskit::TreeUpdate, label: &str) -> egui::accesskit::Toggled {
        tree.nodes
            .iter()
            .filter(|(_, node)| node.label() == Some(label))
            .find_map(|(_, node)| node.toggled())
            .unwrap_or_else(|| panic!("{label:?} reports no on or off state"))
    }

    #[test]
    fn accessible_panel_buttons_say_whether_their_panel_is_open() {
        use egui::accesskit::{Action, Role, Toggled};
        let (ctx, mut app) = accessible_app("panel-toggles");
        app.show_queue_panel = false;
        app.show_friends_panel = false;
        app.show_lyrics_panel = false;
        let _ = accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        for label in ["Queue", "Lyrics", "Listening activity"] {
            assert_eq!(pressed(&tree, label), Toggled::False, "{label}");
        }
        let queue = accessible_node(&tree, "Queue", Role::Button);
        let _ = accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(queue, Action::Click, None)],
        );
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        assert!(app.show_queue_panel);
        assert_eq!(pressed(&tree, "Queue"), Toggled::True);
        app.backend.shutdown();
    }

    #[test]
    fn accessible_device_picker_names_the_device_and_gives_focus_back() {
        use egui::accesskit::{Action, Role, Toggled};
        let (ctx, mut app) = accessible_app("device-picker");
        app.local_ready = true;
        let _ = accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let opener = accessible_node(&tree, "Connect to a device", Role::Button);
        let _ = accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(opener, Action::Focus, None)],
        );
        let _ = accessible_frame(
            &ctx,
            &mut app,
            vec![keyboard(egui::Key::Enter, egui::Modifiers::NONE)],
        );
        assert!(app.show_devices);
        for _ in 0..3 {
            let _ = accessible_frame(&ctx, &mut app, vec![]);
        }
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        assert_eq!(pressed(&tree, "Kitchen speaker"), Toggled::True);
        assert_eq!(pressed(&tree, "Pixel 9"), Toggled::False);
        assert_ne!(tree.focus, opener, "focus moves into the picker");
        let _ = accessible_frame(
            &ctx,
            &mut app,
            vec![keyboard(egui::Key::Escape, egui::Modifiers::NONE)],
        );
        assert!(!app.show_devices);
        let _ = accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        assert_eq!(tree.focus, opener, "and back to the button that opened it");
        app.backend.shutdown();
    }

    /// Every slider, drop-down and value box says what it sets.
    fn assert_controls_are_named(tree: &egui::accesskit::TreeUpdate, page: &str) {
        use egui::accesskit::Role;
        for (_, node) in &tree.nodes {
            if matches!(
                node.role(),
                Role::Slider | Role::SpinButton | Role::ComboBox
            ) {
                assert!(
                    node.label().is_some_and(|label| !label.is_empty()),
                    "{page}: unnamed {:?} showing {:?} / {:?}",
                    node.role(),
                    node.value(),
                    node.numeric_value()
                );
            }
        }
    }

    #[test]
    fn accessible_settings_sliders_and_drop_downs_are_named() {
        let (ctx, mut app) = accessible_app("named-settings");
        app.open(Page::Settings);
        let _ = accessible_frame_height(&ctx, &mut app, vec![], 12_000.0);
        let tree = accessible_frame_height(&ctx, &mut app, vec![], 12_000.0);
        assert_controls_are_named(&tree, "settings");
        app.backend.shutdown();

        for category in [
            "text",
            "motion",
            "languages",
            "background",
            "timing",
            "layout",
            "sources",
            "troubleshooting",
        ] {
            let (ctx, mut app) = accessible_app("named-lyrics-settings");
            crate::ui::lyrics::open_settings_window_on(&ctx, category);
            let _ = accessible_frame(&ctx, &mut app, vec![]);
            let tree = accessible_frame(&ctx, &mut app, vec![]);
            assert_controls_are_named(&tree, category);
            app.backend.shutdown();
        }
    }

    #[test]
    fn accessible_equalizer_sliders_take_arrows_and_screen_reader_values() {
        use egui::accesskit::{Action, ActionData, Role};
        let (ctx, mut app) = accessible_app("equalizer-sliders");
        app.open(Page::Settings);
        ctx.data_mut(|data| {
            data.insert_temp(egui::Id::unique("settings-filter"), "Equalizer".to_string())
        });
        let _ = accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        accessible_node(&tree, "Preamp", Role::Slider);
        let band = accessible_node(&tree, "1 kHz", Role::Slider);
        let _ = accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(band, Action::Focus, None)],
        );
        let _ = accessible_frame(
            &ctx,
            &mut app,
            vec![keyboard(egui::Key::ArrowUp, egui::Modifiers::NONE)],
        );
        assert!((app.settings.eq_bands_db[4] - 0.5).abs() < 0.001);
        let _ = accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(
                band,
                Action::SetValue,
                Some(ActionData::NumericValue(-6.0)),
            )],
        );
        assert!((app.settings.eq_bands_db[4] + 6.0).abs() < 0.001);
        app.backend.shutdown();
    }

    #[test]
    fn accessible_now_playing_controls_are_named_and_keyboard_operable() {
        use egui::accesskit::{Action, Role};
        let (ctx, mut app) = accessible_app("now-playing-controls");
        app.show_queue_panel = false;
        app.show_friends_panel = false;
        app.show_now_playing_panel = false;
        app.now_playing_collapsed = true;
        let _ = accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let strip = accessible_node(&tree, "Show Now Playing view", Role::Button);
        let _ = accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(strip, Action::Focus, None)],
        );
        let _ = accessible_frame(
            &ctx,
            &mut app,
            vec![keyboard(egui::Key::Enter, egui::Modifiers::NONE)],
        );
        assert!(app.show_now_playing_panel);
        for _ in 0..30 {
            let _ = accessible_frame(&ctx, &mut app, vec![]);
        }
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let cover = accessible_node(
            &tree,
            "Album cover: double-click to play or pause",
            Role::Button,
        );
        let playing = app.believed_playing();
        let _ = accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(cover, Action::Click, None)],
        );
        assert_ne!(app.believed_playing(), playing);
        app.backend.shutdown();
    }

    #[test]
    fn accessible_toasts_are_read_out() {
        let (ctx, mut app) = accessible_app("toasts");
        app.toast("Added to the queue");
        let _ = accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        assert!(
            tree.nodes
                .iter()
                .any(|(_, node)| node.live() == Some(egui::accesskit::Live::Polite))
        );
        app.backend.shutdown();
    }

    #[test]
    fn accessible_song_focus_survives_visible_row_changes_and_keeps_duplicates_distinct() {
        use crate::ui::widgets::{TrackRow, track_row};
        use egui::accesskit::{Action as AccessibleAction, Role};
        let (ctx, mut app) = accessible_app("rows");
        let item = app.queue.get().unwrap().queue[0].clone();
        let context = crate::model::RowContext::Uris(Arc::from(vec![item.uri().to_string(); 2]));
        let label = format!("Play {}, {}", item.name(), item.subtitle());
        let mut render = |first, events| {
            app.actions.clear();
            let mut output = ctx.run_ui(
                egui::RawInput {
                    events,
                    ..Default::default()
                },
                |ui| {
                    for index in first..2 {
                        track_row(
                            ui,
                            &mut app,
                            TrackRow {
                                index,
                                number: Some(index + 1),
                                item: &item,
                                context: &context,
                                show_cover: false,
                                show_album: false,
                                added_at: None,
                                added_by: None,
                                added_by_id: None,
                                show_added_by: false,
                                show_plays: false,
                                compact: false,
                                thin: false,
                                shift: 0.0,
                                picked: false,
                                picked_songs: &[],
                                picked_positions: &[],
                                position: None,
                                occurrence: None,
                            },
                        );
                    }
                },
            );
            output.textures_delta.clear();
            (
                output.platform_output.accesskit_update.unwrap(),
                app.actions.clone(),
            )
        };
        let (tree, _) = render(0, vec![]);
        let mut positioned_rows: Vec<_> = tree
            .nodes
            .iter()
            .filter(|(_, node)| node.label() == Some(label.as_str()) && node.role() == Role::Button)
            .map(|(id, node)| (*id, node.bounds().unwrap().y0))
            .collect();
        positioned_rows.sort_by(|a, b| a.1.total_cmp(&b.1));
        let rows: Vec<_> = positioned_rows.into_iter().map(|(id, _)| id).collect();
        assert_eq!(rows.len(), 2);
        assert_ne!(rows[0], rows[1]);
        render(
            0,
            vec![accessible_action(rows[1], AccessibleAction::Focus, None)],
        );
        let (tree, _) = render(1, vec![]);
        assert_eq!(
            accessible_node(&tree, &label, Role::Button),
            rows[1],
            "scrolling must not give a song another row's identity"
        );
        assert_eq!(tree.focus, rows[1]);
        let (_, actions) = render(1, vec![keyboard(egui::Key::Enter, egui::Modifiers::NONE)]);
        assert!(matches!(
            actions.as_slice(),
            [crate::model::Action::PlayFromRow { index: 1, .. }]
        ));
        let (tree, _) = render(1, vec![]);
        let more = accessible_node(&tree, "More", Role::Button);
        render(
            1,
            vec![accessible_action(more, AccessibleAction::Focus, None)],
        );
        let (tree, _) = render(1, vec![]);
        assert_eq!(
            tree.focus, more,
            "More must remain reachable after focus leaves the song row"
        );
        render(1, vec![keyboard(egui::Key::Enter, egui::Modifiers::NONE)]);
        // The menu's first frame only measures it, and egui keeps widgets it
        // has not shown out of the screen-reader tree.
        let (tree, _) = render(1, vec![]);
        assert!(
            tree.nodes
                .iter()
                .any(|(_, node)| node.label() == Some("Add to queue")),
            "the keyboard opens the song menu"
        );
        app.backend.shutdown();
    }

    #[test]
    fn accessible_tab_reaches_songs_beyond_the_visible_list() {
        use crate::ui::widgets::{TrackRow, track_row, virtual_rows};
        use egui::accesskit::{Action as AccessibleAction, Role};
        let (ctx, mut app) = accessible_app("scroll");
        let item = app.queue.get().unwrap().queue[0].clone();
        let context = crate::model::RowContext::Uris(Arc::from(vec![item.uri().to_string(); 20]));
        let label = format!("Play {}, {}", item.name(), item.subtitle());
        let mut reached_last = false;
        let mut render = |events| {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(700.0, 200.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ui| {
                    egui::ScrollArea::vertical().animated(false).show(ui, |ui| {
                        virtual_rows(ui, 20, crate::theme::ROW_HEIGHT, |ui, index| {
                            if index == 19 && ui.cursor().top() < ui.clip_rect().bottom() {
                                reached_last = true;
                            }
                            track_row(
                                ui,
                                &mut app,
                                TrackRow {
                                    index,
                                    number: Some(index + 1),
                                    item: &item,
                                    context: &context,
                                    show_cover: false,
                                    show_album: false,
                                    added_at: None,
                                    added_by: None,
                                    added_by_id: None,
                                    show_added_by: false,
                                    show_plays: false,
                                    compact: false,
                                    thin: false,
                                    shift: 0.0,
                                    picked: false,
                                    picked_songs: &[],
                                    picked_positions: &[],
                                    position: None,
                                    occurrence: None,
                                },
                            );
                        });
                    });
                },
            );
            output.textures_delta.clear();
            output.platform_output.accesskit_update.unwrap()
        };
        let tree = render(vec![]);
        let first = accessible_node(&tree, &label, Role::Button);
        render(vec![accessible_action(
            first,
            AccessibleAction::Focus,
            None,
        )]);
        for _ in 0..120 {
            render(vec![keyboard(egui::Key::Tab, egui::Modifiers::NONE)]);
        }
        assert!(
            reached_last,
            "Tab must scroll through the virtual list instead of trapping focus in its first visible rows"
        );
        app.backend.shutdown();
    }

    #[test]
    fn accessible_tab_reaches_cards_beyond_the_visible_grid() {
        use crate::ui::widgets::{CardCover, card, card_row_height, virtual_wrapped_cards};
        use egui::accesskit::{Action as AccessibleAction, Role};
        let (ctx, mut app) = accessible_app("card-grid");
        let mut reached_last = false;
        let mut render = |events| {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(400.0, 280.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ui| {
                    egui::ScrollArea::vertical().animated(false).show(ui, |ui| {
                        let height = card_row_height(ui);
                        virtual_wrapped_cards(ui, 24, height, |ui, index| {
                            if index == 23 && ui.cursor().top() < ui.clip_rect().bottom() {
                                reached_last = true;
                            }
                            card(
                                ui,
                                &mut app,
                                None,
                                &format!("Album {index}"),
                                "Artist",
                                CardCover::default(),
                            );
                        });
                    });
                },
            );
            output.textures_delta.clear();
            output.platform_output.accesskit_update.unwrap()
        };
        let tree = render(vec![]);
        let first = accessible_node(&tree, "Album 0, Artist", Role::Button);
        render(vec![accessible_action(
            first,
            AccessibleAction::Focus,
            None,
        )]);
        for _ in 0..80 {
            render(vec![keyboard(egui::Key::Tab, egui::Modifiers::NONE)]);
        }
        assert!(
            reached_last,
            "Tab must scroll through the virtual card grid instead of trapping focus in its first visible row"
        );
        app.backend.shutdown();
    }

    #[test]
    fn accessible_playing_and_queued_copies_target_their_own_context() {
        use crate::model::RowContext;
        use crate::ui::widgets::{TrackRow, track_row};
        use egui::accesskit::{Action as AccessibleAction, Role};
        let (ctx, mut app) = accessible_app("queued-copy");
        let item = app.queue.get().unwrap().currently_playing.clone().unwrap();
        let contexts = [
            RowContext::Uris(Arc::from([item.uri().to_string()])),
            RowContext::Queue,
        ];
        let label = format!("Play {}, {}", item.name(), item.subtitle());
        let mut render = |events| {
            app.actions.clear();
            let mut output = ctx.run_ui(
                egui::RawInput {
                    events,
                    ..Default::default()
                },
                |ui| {
                    for context in &contexts {
                        track_row(
                            ui,
                            &mut app,
                            TrackRow {
                                index: 0,
                                number: Some(1),
                                item: &item,
                                context,
                                show_cover: false,
                                show_album: false,
                                added_at: None,
                                added_by: None,
                                added_by_id: None,
                                show_added_by: false,
                                show_plays: false,
                                compact: false,
                                thin: false,
                                shift: 0.0,
                                picked: false,
                                picked_songs: &[],
                                picked_positions: &[],
                                position: None,
                                occurrence: None,
                            },
                        );
                    }
                },
            );
            output.textures_delta.clear();
            (
                output.platform_output.accesskit_update.unwrap(),
                app.actions.clone(),
            )
        };
        let (tree, _) = render(vec![]);
        let mut rows: Vec<_> = tree
            .nodes
            .iter()
            .filter(|(_, node)| node.label() == Some(label.as_str()) && node.role() == Role::Button)
            .map(|(id, node)| (*id, node.bounds().unwrap().y0))
            .collect();
        rows.sort_by(|a, b| a.1.total_cmp(&b.1));
        assert_eq!(
            rows.len(),
            2,
            "the playing song and queued copy need separate controls"
        );
        let (_, actions) = render(vec![accessible_action(
            rows[1].0,
            AccessibleAction::Click,
            None,
        )]);
        assert!(matches!(
            actions.as_slice(),
            [crate::model::Action::PlayFromRow {
                context: RowContext::Queue,
                index: 0,
                ..
            }]
        ));
        let (_, actions) = render(vec![accessible_action(
            rows[0].0,
            AccessibleAction::Click,
            None,
        )]);
        assert!(matches!(
            actions.as_slice(),
            [crate::model::Action::PlayFromRow {
                context: RowContext::Uris(_),
                index: 0,
                ..
            }]
        ));
        app.backend.shutdown();
    }

    #[test]
    fn the_windows_taskbar_setting_keeps_its_choice_without_closing_settings() {
        use egui::accesskit::Role;
        let (ctx, mut app) = accessible_app("winamp-taskbar-setting");
        app.open(Page::Settings);
        accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        if !cfg!(windows) {
            assert!(
                !tree
                    .nodes
                    .iter()
                    .any(|(_, node)| node.label() == Some("Show the mini player in taskbar"))
            );
        }
        app.demo_windows_controls = true;
        // Settle before looking for the switch: the demo flag starts a
        // scroll-to-me animation (up to 0.3 s of frame time), and the skin
        // listing lands on another thread and adds its cards to the rows
        // above this switch. Either landing between the tree frame and the
        // click frame misses the click, so run frames until the listing has
        // landed and the scroll has had time to arrive (capped, in case the
        // listing thread never answers).
        for frame in 0..120 {
            accessible_frame(&ctx, &mut app, vec![]);
            if frame >= 24 && app.winamp.choices_known() {
                break;
            }
        }
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let control = accessible_node(&tree, "Show the mini player in taskbar", Role::CheckBox);
        let generation = app.winamp.choices_generation();
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(
                control,
                egui::accesskit::Action::Click,
                None,
            )],
        );
        let tree_after = accessible_frame(&ctx, &mut app, vec![]);
        let control_after = accessible_node(
            &tree_after,
            "Show the mini player in taskbar",
            Role::CheckBox,
        );
        let toggled = |tree: &egui::accesskit::TreeUpdate, id: egui::accesskit::NodeId| {
            tree.nodes
                .iter()
                .find(|(found, _)| *found == id)
                .and_then(|(_, node)| node.toggled())
        };
        assert!(
            !app.settings.winamp_show_taskbar,
            "setting={} control={control:?} after={control_after:?} \
             toggled_before={:?} toggled_after={:?} generation={generation} generation_after={}",
            app.settings.winamp_show_taskbar,
            toggled(&tree, control),
            toggled(&tree_after, control_after),
            app.winamp.choices_generation(),
        );
        assert!(!app.settings.winamp_window && !app.switch_intent);
        let path = app.dirs.config.join("winamp-taskbar-choice.json");
        app.settings.save(&path);
        app.settings = Settings::load(&path);
        assert!(!app.settings.winamp_show_taskbar);
        app.backend.shutdown();
    }

    /// Linux offers middle-click autoscroll as a switch that starts off and
    /// is saved; Windows always autoscrolls and macOS never does, so neither
    /// shows the row.
    #[test]
    fn the_linux_autoscroll_switch_starts_off_and_is_saved() {
        use egui::accesskit::{Role, Toggled};
        let (ctx, mut app) = accessible_app("autoscroll-setting");
        let text = settings_text(&ctx, &mut app, "Middle-click autoscroll");
        assert_eq!(
            text.iter().any(|text| text == "Appearance"),
            cfg!(target_os = "linux")
        );
        if !cfg!(target_os = "linux") {
            app.backend.shutdown();
            return;
        }
        app.open(Page::Settings);
        accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let control = accessible_node(&tree, "Middle-click autoscroll", Role::CheckBox);
        let toggled = |tree: &egui::accesskit::TreeUpdate| {
            tree.nodes
                .iter()
                .find(|(id, _)| *id == control)
                .and_then(|(_, node)| node.toggled())
        };
        assert_eq!(toggled(&tree), Some(Toggled::False));
        assert!(!app.settings.middle_click_autoscroll);
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(
                control,
                egui::accesskit::Action::Click,
                None,
            )],
        );
        assert!(app.settings.middle_click_autoscroll);
        let path = app.dirs.config.join("autoscroll-choice.json");
        app.settings.save(&path);
        app.settings = Settings::load(&path);
        assert!(app.settings.middle_click_autoscroll);
        app.backend.shutdown();
    }

    /// X11 can hide the mini player's taskbar entry, so it gets the same row
    /// and menu item as Windows; Wayland and macOS never show them.
    #[test]
    fn the_taskbar_setting_follows_the_window_backend() {
        let (ctx, mut app) = accessible_app("x11-taskbar-setting");
        app.taskbar_hiding_supported = true;
        let text = settings_text(&ctx, &mut app, "Show in taskbar");
        assert!(text.iter().any(|text| text == "Mini player"));
        assert!(text.iter().any(|text| text == "Show in taskbar"));

        app.taskbar_hiding_supported = false;
        let text = settings_text(&ctx, &mut app, "Show in taskbar");
        assert_eq!(text.iter().any(|text| text == "Mini player"), cfg!(windows));
        app.backend.shutdown();
    }

    #[test]
    fn wayland_on_top_setting_is_disabled_and_does_not_look_active() {
        use egui::accesskit::{Role, Toggled};
        let (ctx, mut app) = accessible_app("wayland-on-top");
        app.window_level_supported = false;
        app.settings.winamp_on_top = true;
        app.open(Page::Settings);
        accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let id = accessible_node(&tree, "Always on top", Role::CheckBox);
        let node = &tree
            .nodes
            .iter()
            .find(|(node_id, _)| *node_id == id)
            .unwrap()
            .1;
        assert!(node.is_disabled());
        assert_eq!(node.toggled(), Some(Toggled::False));
        assert!(
            app.settings.winamp_on_top,
            "the saved preference is preserved"
        );
        app.backend.shutdown();
    }

    fn frame(ctx: &egui::Context, app: &mut App) {
        frame_events(ctx, app, Vec::new());
    }

    /// The lyric lines the last frame painted on the graphics card, which
    /// egui's own text shapes leave out.
    fn lyric_lines(ctx: &egui::Context) -> Vec<(String, egui::Rect)> {
        let lines = crate::ui::lyrics::drawn(ctx);
        ctx.data_mut(|d| d.remove::<Vec<(String, egui::Rect)>>(egui::Id::unique("lyrics-drawn")));
        lines
    }

    /// The lyrics hover boxes a frame painted: Spicy's translucent white
    /// rows, at most a tenth of white and shorter than the lyrics card.
    #[cfg(feature = "demo")]
    fn lyric_hover_boxes(output: &egui::FullOutput) -> Vec<egui::Rect> {
        output
            .shapes
            .iter()
            .filter_map(|clipped| {
                let egui::epaint::Shape::Rect(shape) = &clipped.shape else {
                    return None;
                };
                let alpha = shape.fill.a();
                (alpha > 0
                    && alpha <= 26
                    && shape.fill == egui::Color32::from_white_alpha(alpha)
                    && shape.rect.height() < 100.0)
                    .then_some(shape.rect)
            })
            .collect()
    }

    /// Where a line of lyrics was drawn, in a frame of full screen lyrics.
    #[cfg(feature = "milkdrop")]
    fn lyric_at(ctx: &egui::Context, app: &mut App, line: &str) -> egui::Pos2 {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1280.0, 800.0),
            )),
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| app.frame_ui(ui));
        output.textures_delta.clear();
        lyric_lines(ctx)
            .into_iter()
            .find_map(|(text, rect)| (text == line).then(|| rect.center()))
            .expect("the line is drawn")
    }

    /// A frame at this input time, with what egui hands back.
    #[cfg(feature = "milkdrop")]
    fn timed(
        ctx: &egui::Context,
        app: &mut App,
        time: f64,
        events: Vec<egui::Event>,
    ) -> Vec<String> {
        let (text, _) = timed_output(ctx, app, time, events);
        text
    }

    #[cfg(feature = "milkdrop")]
    fn timed_output(
        ctx: &egui::Context,
        app: &mut App,
        time: f64,
        events: Vec<egui::Event>,
    ) -> (Vec<String>, egui::CursorIcon) {
        let input = egui::RawInput {
            time: Some(time),
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1280.0, 800.0),
            )),
            events,
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| app.frame_ui(ui));
        output.textures_delta.clear();
        let mut text: Vec<String> = output
            .shapes
            .iter()
            .filter_map(|shape| match &shape.shape {
                egui::Shape::Text(text) => Some(text.galley.job.text.clone()),
                _ => None,
            })
            .collect();
        text.extend(lyric_lines(ctx).into_iter().map(|(line, _)| line));
        (text, output.platform_output.cursor_icon)
    }

    #[cfg(feature = "milkdrop")]
    fn immersive_app(name: &str) -> (egui::Context, App) {
        use crate::milkdrop::pane::Picture;
        let (ctx, mut app) = accessible_app(name);
        app.backend.set_offline(true);
        populate(&mut app);
        app.show_lyrics_panel = true;
        app.lyrics_fullscreen = Some(false);
        app.lyrics = Loadable::Loaded(Some(std::sync::Arc::new(sample_lyrics())));
        app.lyrics_following = false;
        app.settings.lyrics_milkdrop = true;
        app.answer_milkdrop(Picture::Frame(egui::TextureId::default()));
        // With a preset here, nothing is fetched.
        let presets = app.dirs.milkdrop_dir();
        std::fs::create_dir_all(&presets).unwrap();
        std::fs::write(presets.join("test.milk"), "").unwrap();
        (ctx, app)
    }

    /// The cover opens MilkDrop alone; any click brings back just what was
    /// there; the controls come with the mouse and go again.
    #[cfg(feature = "milkdrop")]
    #[test]
    fn the_cover_opens_milkdrop_alone_and_any_click_comes_back() {
        use egui::PointerButton::Primary;
        // The line being sung at the demo's 1:23.
        const LINE: &str = "But the night is wide and the road is long";
        // Not to the second: the song plays on while a slow run catches up.
        const BAR: &str = "1:2";
        let (ctx, mut app) = immersive_app("immersive");
        // Near the cover's top left, clear of the controls that fade in over
        // its middle and foot while it is hovered.
        let cover = egui::pos2(120.0, 220.0);
        let mut t = 10.0;
        // Coarse frames, so the cover click's double-click delay expires
        // well inside the steps below however the click registers.
        let mut step = |ctx: &egui::Context, app: &mut App, events| {
            t += 0.2;
            timed_output(ctx, app, t, events)
        };
        let (text, _) = step(&ctx, &mut app, vec![egui::Event::PointerMoved(cover)]);
        assert!(text.iter().any(|text| text == LINE), "lyrics to begin with");
        step(&ctx, &mut app, Vec::new());
        step(&ctx, &mut app, pointer_click(cover, Primary));
        assert!(app.settings.lyrics_milkdrop, "the chosen backdrop");
        assert!(app.milkdrop_behind_lyrics(), "MilkDrop comes on");
        // A single click waits out the double-click window before it opens
        // MilkDrop, so a double tap can still play or pause.
        step(&ctx, &mut app, Vec::new());
        assert!(!app.immersive(), "not before the double-click window ends");
        // Four more frames: the delay expires on the third, the action lands
        // after that frame, and the fourth is the first backdrop frame, which
        // still draws the lyrics until the picture arrives.
        for _ in 0..4 {
            step(&ctx, &mut app, Vec::new());
        }
        let (text, cursor) = step(&ctx, &mut app, Vec::new());
        assert!(app.immersive());
        assert!(text.is_empty(), "nothing but the picture: {text:?}");
        assert_eq!(cursor, egui::CursorIcon::None, "and no cursor while idle");

        // The mouse brings the controls over the picture, and they leave.
        let (text, cursor) = step(
            &ctx,
            &mut app,
            vec![egui::Event::PointerMoved(cover + egui::vec2(9.0, 0.0))],
        );
        assert!(text.iter().any(|text| text.contains(BAR)), "{text:?}");
        assert_ne!(cursor, egui::CursorIcon::None);
        let (text, _) = timed_output(&ctx, &mut app, 40.0, Vec::new());
        assert!(text.is_empty(), "gone again: {text:?}");

        // Any click: lyrics again, and the backdrop off as it was.
        let far = egui::pos2(1000.0, 100.0);
        timed(&ctx, &mut app, 41.0, vec![egui::Event::PointerMoved(far)]);
        timed(&ctx, &mut app, 41.1, pointer_click(far, Primary));
        assert!(!app.immersive());
        assert!(app.milkdrop_behind_lyrics(), "on as it was, not toggled");
        let text = timed(&ctx, &mut app, 41.2, Vec::new());
        assert!(text.iter().any(|text| text == LINE));

        // A second trip leaves the chosen backdrop on.
        timed(&ctx, &mut app, 45.0, vec![egui::Event::PointerMoved(cover)]);
        timed(&ctx, &mut app, 45.1, Vec::new());
        timed(&ctx, &mut app, 45.2, pointer_click(cover, Primary));
        for time in [45.3, 45.4, 45.5, 45.6, 45.7] {
            timed(&ctx, &mut app, time, Vec::new());
        }
        assert!(app.immersive());
        // Move first, as the first trip out did, so the click lands with the
        // pointer already there.
        timed(&ctx, &mut app, 45.8, vec![egui::Event::PointerMoved(far)]);
        timed(&ctx, &mut app, 45.9, pointer_click(far, Primary));
        assert!(!app.immersive());
        assert!(app.milkdrop_behind_lyrics(), "on as it was");
        assert!(app.settings.lyrics_milkdrop);
        timed(&ctx, &mut app, 46.0, Vec::new());

        // Esc leaves full screen as ever, and the backdrop as it was.
        timed(&ctx, &mut app, 49.8, vec![egui::Event::PointerMoved(cover)]);
        timed(&ctx, &mut app, 49.9, Vec::new());
        timed(&ctx, &mut app, 50.0, pointer_click(cover, Primary));
        for time in [50.1, 50.2, 50.3, 50.4, 50.5] {
            timed(&ctx, &mut app, time, Vec::new());
        }
        assert!(app.immersive());
        let esc = egui::Event::Key {
            key: egui::Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        timed(&ctx, &mut app, 50.6, vec![esc]);
        assert!(app.lyrics_fullscreen.is_none());
        assert!(!app.immersive());
        app.actions.push(Action::SetLyricsFullscreen(true));
        timed(&ctx, &mut app, 50.7, Vec::new());
        assert!(app.milkdrop_behind_lyrics(), "the chosen backdrop");
        assert!(app.settings.lyrics_milkdrop);
        app.lyrics = Loadable::Loaded(Some(std::sync::Arc::new(sample_lyrics())));

        // N changes the preset, and nothing else.
        timed(&ctx, &mut app, 54.8, vec![egui::Event::PointerMoved(cover)]);
        timed(&ctx, &mut app, 54.9, Vec::new());
        timed(&ctx, &mut app, 55.0, pointer_click(cover, Primary));
        for time in [55.1, 55.2, 55.3, 55.4, 55.5] {
            timed(&ctx, &mut app, time, Vec::new());
        }
        assert!(app.immersive());
        let key = |key| egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        timed(&ctx, &mut app, 55.6, vec![key(egui::Key::N)]);
        assert!(app.immersive(), "N changes the preset and nothing else");
        app.backend.shutdown();
    }

    /// With no MilkDrop, or no art to click, nothing changes.
    #[cfg(feature = "milkdrop")]
    #[test]
    fn the_cover_changes_nothing_without_milkdrop_or_art() {
        use crate::milkdrop::pane::Picture;
        use egui::PointerButton::Primary;
        let (ctx, mut app) = immersive_app("immersive-none");
        app.answer_milkdrop(Picture::None);
        let cover = egui::pos2(288.0, 300.0);
        timed(&ctx, &mut app, 10.0, vec![egui::Event::PointerMoved(cover)]);
        timed(&ctx, &mut app, 10.1, Vec::new());
        timed(&ctx, &mut app, 10.2, pointer_click(cover, Primary));
        for frame in 0..4 {
            timed(&ctx, &mut app, 10.3 + f64::from(frame) / 10.0, Vec::new());
        }
        assert!(!app.immersive());
        assert!(app.milkdrop_behind_lyrics(), "the chosen backdrop stays");

        let (ctx, mut app) = immersive_app("immersive-no-art");
        if let Some(remote) = &mut app.remote
            && let Some(PlayableItem::Track(track)) = &mut remote.state.item
        {
            track.album = None;
        }
        timed(&ctx, &mut app, 10.0, vec![egui::Event::PointerMoved(cover)]);
        timed(&ctx, &mut app, 10.1, Vec::new());
        timed(&ctx, &mut app, 10.2, pointer_click(cover, Primary));
        timed(&ctx, &mut app, 10.3, Vec::new());
        timed(&ctx, &mut app, 10.4, Vec::new());
        assert!(!app.immersive());
        app.backend.shutdown();
    }

    /// The MilkDrop backdrop is a settings choice. A click on nothing, a drag
    /// or a line does not turn it on or off.
    #[cfg(feature = "milkdrop")]
    #[test]
    fn only_the_setting_puts_milkdrop_behind_the_lyrics() {
        use egui::PointerButton::Primary;
        let (ctx, mut app) = accessible_app("lyrics-backdrop-click");
        app.backend.set_offline(true);
        populate(&mut app);
        app.show_lyrics_panel = true;
        app.lyrics_fullscreen = Some(false);
        app.lyrics = Loadable::Loaded(Some(std::sync::Arc::new(sample_lyrics())));
        app.lyrics_following = false;
        let empty = egui::pos2(20.0, 400.0);
        for _ in 0..3 {
            frame(&ctx, &mut app);
        }
        assert!(
            !app.milkdrop_behind_lyrics(),
            "Spicy's background by default"
        );

        // Far enough apart in time that no two make a double click.
        let run = |ctx: &egui::Context, app: &mut App, events: Vec<egui::Event>| {
            let time = ctx.input(|input| input.time) + 2.0;
            let input = egui::RawInput {
                time: Some(time),
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1280.0, 800.0),
                )),
                events,
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| app.frame_ui(ui));
            output.textures_delta.clear();
        };
        run(&ctx, &mut app, vec![egui::Event::PointerMoved(empty)]);
        run(&ctx, &mut app, pointer_click(empty, Primary));
        assert!(!app.milkdrop_behind_lyrics(), "a click changes nothing");
        assert!(!app.settings.lyrics_milkdrop);

        // A synced line still seeks; it does not reach the backdrop.
        let line = lyric_at(&ctx, &mut app, "But the night is wide and the road is long");
        run(&ctx, &mut app, vec![egui::Event::PointerMoved(line)]);
        run(&ctx, &mut app, pointer_click(line, Primary));
        assert!(!app.milkdrop_behind_lyrics());

        // The setting is the switch; a click leaves it alone.
        app.settings.lyrics_milkdrop = true;
        run(&ctx, &mut app, Vec::new());
        assert!(app.milkdrop_behind_lyrics());
        run(&ctx, &mut app, vec![egui::Event::PointerMoved(empty)]);
        run(&ctx, &mut app, pointer_click(empty, Primary));
        assert!(app.milkdrop_behind_lyrics(), "and a click leaves it on");

        // Full screen's own leave button is a control: it leaves, and the
        // backdrop stays out of it. In the pill at the top left, its second
        // button.
        let label = crate::i18n::gettext(app.locale, "Leave full screen (Esc)");
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let leave = tree
            .nodes
            .iter()
            .find(|(_, node)| node.label() == Some(label.as_ref()))
            .and_then(|(_, node)| node.bounds())
            .expect("full screen has its leave button");
        let button = egui::pos2(
            ((leave.x0 + leave.x1) / 2.0) as f32,
            ((leave.y0 + leave.y1) / 2.0) as f32,
        );
        run(&ctx, &mut app, vec![egui::Event::PointerMoved(button)]);
        run(&ctx, &mut app, pointer_click(button, Primary));
        assert!(app.lyrics_fullscreen.is_none(), "the button leaves");
        assert!(app.settings.lyrics_milkdrop, "the choice stays");
    }

    #[test]
    fn an_idle_sonos_in_the_picker_transfers_instead_of_authorizing() {
        for palette in [
            crate::theme::Palette::dark(),
            crate::theme::Palette::light(),
        ] {
            let (ctx, mut app) = accessible_app("sonos-device-picker");
            app.backend.set_offline(true);
            app.palette = palette;
            app.local_ready = true;
            sonos_devices(&mut app, false);
            app.devices.clear();
            let draw = |app: &mut App, events: Vec<egui::Event>| {
                let mut output = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(760.0, 620.0),
                        )),
                        events,
                        ..Default::default()
                    },
                    |_| crate::ui::devices::popup(app, &ctx),
                );
                output.textures_delta.clear();
                output
            };
            draw(&mut app, Vec::new());
            let output = draw(&mut app, Vec::new());
            let labels = menu_text(&output);
            assert_eq!(
                labels.iter().filter(|(text, _)| text == "Office").count(),
                1
            );
            let office = labels.iter().find(|(text, _)| text == "Office").unwrap().1;
            app.actions.clear();
            draw(
                &mut app,
                pointer_click(office.center(), egui::PointerButton::Primary),
            );
            assert!(app.actions.iter().any(
                |action| matches!(action, crate::model::Action::Transfer(id) if id == "office")
            ));
            assert!(
                !app.actions
                    .iter()
                    .any(|action| matches!(action, crate::model::Action::ActivateReceiver(_)))
            );
            app.backend.shutdown();
        }
    }

    #[test]
    fn a_long_device_list_stays_in_the_window_and_scrolls_to_the_last_speaker() {
        let (ctx, mut app) = accessible_app("long-device-list");
        app.backend.set_offline(true);
        app.show_devices = true;
        app.local_ready = true;
        app.receivers.clear();
        app.devices = (0..40)
            .map(|index| Device {
                id: Some(format!("speaker-{index}")),
                name: format!("Speaker {index:02}"),
                kind: "speaker".into(),
                ..Default::default()
            })
            .collect();
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(760.0, 620.0));
        ctx.data_mut(|data| {
            data.insert_temp(
                egui::Id::unique(crate::ui::devices::BUTTON_RECT_ID),
                egui::Rect::from_min_size(egui::pos2(680.0, 580.0), egui::vec2(32.0, 32.0)),
            )
        });
        let draw = |app: &mut App, events: Vec<egui::Event>| {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(screen),
                    events,
                    ..Default::default()
                },
                |_| crate::ui::devices::popup(app, &ctx),
            );
            output.textures_delta.clear();
            output
        };
        // Open with only this computer, then let device discovery fill the list.
        let discovered = std::mem::take(&mut app.devices);
        draw(&mut app, vec![]);
        draw(&mut app, vec![]);
        app.devices = discovered;
        draw(&mut app, vec![]);
        let output = draw(&mut app, vec![]);
        let visible_speakers = output
            .shapes
            .iter()
            .filter(|shape| {
                matches!(&shape.shape, egui::epaint::Shape::Text(text)
                    if text.galley.job.text.starts_with("Speaker ")
                        && shape.clip_rect.contains_rect(text.visual_bounding_rect()))
            })
            .count();
        assert!(
            visible_speakers >= 5,
            "show several devices before scrolling, found {visible_speakers}"
        );
        let popup = egui::AreaState::load(&ctx, egui::Id::unique("devices-popup"))
            .unwrap()
            .rect();
        assert!(screen.contains_rect(popup), "the popup must fit: {popup:?}");
        let cursor = popup.center();
        draw(
            &mut app,
            vec![
                egui::Event::PointerMoved(cursor),
                egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: egui::vec2(0.0, -10_000.0),
                    modifiers: egui::Modifiers::NONE,
                    phase: egui::TouchPhase::Move,
                    source: egui::MouseWheelSource::Unknown,
                },
            ],
        );
        let mut found = None;
        for _ in 0..30 {
            let output = draw(&mut app, vec![]);
            for shape in output.shapes {
                if let egui::epaint::Shape::Text(text) = shape.shape
                    && text.galley.job.text == "Speaker 39"
                    && shape.clip_rect.contains_rect(text.visual_bounding_rect())
                {
                    found = Some(text.visual_bounding_rect().center());
                }
            }
        }
        let last = found.expect("scrolling reaches the last speaker");
        app.actions.clear();
        draw(&mut app, pointer_click(last, egui::PointerButton::Primary));
        assert!(app.actions.iter().any(
            |action| matches!(action, crate::model::Action::Transfer(id) if id == "speaker-39")
        ));
        app.devices.clear();
        draw(&mut app, vec![]);
        draw(&mut app, vec![]);
        let popup = egui::AreaState::load(&ctx, egui::Id::unique("devices-popup"))
            .unwrap()
            .rect();
        assert!(
            popup.height() < 160.0,
            "a list with only this computer should shrink to fit: {popup:?}"
        );
        app.backend.shutdown();
    }

    #[test]
    fn playlist_filter_preserves_edit_permissions_and_keyboard_selection() {
        use egui::accesskit::Role;
        for count in [1, 2] {
            let (ctx, mut app) = accessible_app(&format!("playlist-filter-{count}"));
            app.backend.set_offline(true);
            let owner = app.user_id().unwrap().to_string();
            let make = |id: &str, name: &str, owned: bool, collaborative| Playlist {
                id: id.into(),
                uri: format!("spotify:playlist:{id}"),
                name: name.into(),
                owner: crate::api::models::Owner {
                    id: Some(if owned {
                        owner.clone()
                    } else {
                        "another-user".into()
                    }),
                    ..Default::default()
                },
                collaborative,
                ..Default::default()
            };
            app.library.playlists = Loadable::Loaded(vec![
                make("readonly", "Night locked", false, false),
                make("owned", "Night drive", true, false),
                make("shared", "Night together", false, true),
                make("day", "Daylight", true, false),
            ]);
            let items: Vec<_> = (0..count).map(|i| PlayableItem::Track(track(i))).collect();
            let mut query = String::new();
            let draw = |app: &mut App, query: &mut String, focus: bool, events| {
                let mut output = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(760.0, 620.0),
                        )),
                        events,
                        ..Default::default()
                    },
                    |ui| {
                        let field =
                            crate::ui::widgets::playlist_picker(ui, app, &items, query, None);
                        if focus {
                            field.request_focus();
                        }
                    },
                );
                output.textures_delta.clear();
                output
            };
            draw(&mut app, &mut query, true, vec![]);
            let output = draw(
                &mut app,
                &mut query,
                false,
                vec![egui::Event::Text("  NiGhT  ".into())],
            );
            assert_eq!(query, "  NiGhT  ");
            let tree = output.platform_output.accesskit_update.unwrap();
            for name in ["Night locked", "Daylight"] {
                assert!(
                    !tree
                        .nodes
                        .iter()
                        .any(|(_, node)| node.label() == Some(name)),
                    "{name} must not be offered"
                );
            }
            let owned = accessible_node(&tree, "Night drive", Role::Button);
            accessible_node(&tree, "Night together", Role::Button);
            let mut reached = false;
            for _ in 0..6 {
                let output = draw(
                    &mut app,
                    &mut query,
                    false,
                    vec![keyboard(egui::Key::Tab, egui::Modifiers::NONE)],
                );
                if output.platform_output.accesskit_update.unwrap().focus == owned {
                    reached = true;
                    break;
                }
            }
            assert!(
                reached,
                "Tab must reach the filtered playlist from the search field"
            );
            app.actions.clear();
            draw(
                &mut app,
                &mut query,
                false,
                vec![keyboard(egui::Key::Enter, egui::Modifiers::NONE)],
            );
            assert!(
                matches!(app.actions.as_slice(), [crate::model::Action::AddToPlaylist { playlist_id, items: selected, .. }] if playlist_id == "owned" && selected == &items)
            );
            query = "no such playlist".into();
            let output = draw(&mut app, &mut query, false, vec![]);
            let tree = output.platform_output.accesskit_update.unwrap();
            accessible_node(&tree, "New playlist", Role::Button);
            assert!(output.shapes.iter().any(|shape| matches!(&shape.shape, egui::epaint::Shape::Text(text) if text.galley.job.text == "No matching playlists")));
            app.backend.shutdown();
        }
    }

    /// Typing in the playlist filter chooses the first match, so Enter adds
    /// to it at once; Up and Down move the choice first.
    #[test]
    fn typing_in_the_playlist_filter_chooses_the_first_match() {
        let (ctx, mut app) = accessible_app("playlist-filter-choice");
        app.backend.set_offline(true);
        let owner = app.user_id().unwrap().to_string();
        let make = |id: &str, name: &str| Playlist {
            id: id.into(),
            uri: format!("spotify:playlist:{id}"),
            name: name.into(),
            owner: crate::api::models::Owner {
                id: Some(owner.clone()),
                ..Default::default()
            },
            ..Default::default()
        };
        app.library.playlists = Loadable::Loaded(vec![
            make("drive", "Night drive"),
            make("day", "Daylight"),
            make("walk", "Night walk"),
            make("owls", "Night owls"),
        ]);
        let items = vec![PlayableItem::Track(track(0))];
        let draw = |app: &mut App, query: &mut String, focus: bool, events| {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(760.0, 620.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ui| {
                    let field = crate::ui::widgets::playlist_picker(ui, app, &items, query, None);
                    if focus {
                        field.request_focus();
                    }
                },
            );
            output.textures_delta.clear();
        };
        let added = |app: &App| match app.actions.as_slice() {
            [crate::model::Action::AddToPlaylist { playlist_id, .. }] => Some(playlist_id.clone()),
            [] => None,
            other => panic!("expected one addition, got {other:?}"),
        };
        let key = |key| vec![keyboard(key, egui::Modifiers::NONE)];

        // #given the filter has focus
        let mut query = String::new();
        draw(&mut app, &mut query, true, vec![]);

        // #when a filter is typed and Enter pressed
        draw(
            &mut app,
            &mut query,
            false,
            vec![egui::Event::Text("night".into())],
        );
        draw(&mut app, &mut query, false, key(egui::Key::Enter));

        // #then the first match is added
        assert_eq!(added(&app).as_deref(), Some("drive"));

        // #when Down moves the choice twice and Up once, past both ends
        app.actions.clear();
        let mut query = String::new();
        draw(&mut app, &mut query, true, vec![]);
        draw(
            &mut app,
            &mut query,
            false,
            vec![egui::Event::Text("night".into())],
        );
        draw(&mut app, &mut query, false, key(egui::Key::ArrowUp));
        for _ in 0..3 {
            draw(&mut app, &mut query, false, key(egui::Key::ArrowDown));
        }
        draw(&mut app, &mut query, false, key(egui::Key::ArrowUp));
        assert_eq!(query, "night", "the arrows do not edit the filter");
        draw(&mut app, &mut query, false, key(egui::Key::Enter));

        // #then the choice it reached is added
        assert_eq!(added(&app).as_deref(), Some("walk"));

        // #when the filter changes after a choice was moved
        app.actions.clear();
        let mut query = String::new();
        draw(&mut app, &mut query, true, vec![]);
        draw(
            &mut app,
            &mut query,
            false,
            vec![egui::Event::Text("night".into())],
        );
        draw(&mut app, &mut query, false, key(egui::Key::ArrowDown));
        draw(
            &mut app,
            &mut query,
            false,
            vec![egui::Event::Text(" o".into())],
        );
        draw(&mut app, &mut query, false, key(egui::Key::Enter));

        // #then the choice starts again at the first match
        assert_eq!(added(&app).as_deref(), Some("owls"));

        // #when Enter is pressed with nothing typed
        app.actions.clear();
        let mut query = String::new();
        draw(&mut app, &mut query, true, vec![]);
        draw(&mut app, &mut query, false, key(egui::Key::Enter));

        // #then nothing is chosen for the listener
        assert_eq!(added(&app), None);
        app.backend.shutdown();
    }

    /// In the heart's checklist a click checks a playlist instead of adding
    /// to it, a playlist holding the song starts checked, one not read in
    /// full is marked as unknown rather than lacking it, and Done adds to
    /// the newly checked and takes the song out of the unchecked.
    #[test]
    fn the_heart_checklist_adds_and_removes_only_on_done() {
        use crate::ui::widgets::Mark;
        use egui::accesskit::{Action as AccessibleAction, Role};

        let (ctx, mut app) = accessible_app("playlist-checklist");
        app.backend.set_offline(true);
        let owner = app.user_id().unwrap().to_string();
        let make = |id: &str, name: &str| Playlist {
            id: id.into(),
            uri: format!("spotify:playlist:{id}"),
            name: name.into(),
            owner: crate::api::models::Owner {
                id: Some(owner.clone()),
                ..Default::default()
            },
            ..Default::default()
        };
        app.library.playlists =
            Loadable::Loaded(vec![make("drive", "Night drive"), make("day", "Daylight")]);
        let item = PlayableItem::Track(track(0));
        app.playlist_pages.insert(
            "day".into(),
            PlaylistPage {
                local_additions: [item.uri().to_string()].into(),
                ..PlaylistPage::default()
            },
        );
        let items = vec![item.clone()];
        let mut checks = crate::ui::widgets::PlaylistChecks::new(&app, &item);
        assert_eq!(checks.mark("drive"), Mark::Unknown, "never read");
        let mut query = String::new();
        let mut draw = |app: &mut App, events| {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(760.0, 620.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ui| {
                    crate::ui::widgets::playlist_picker(
                        ui,
                        app,
                        &items,
                        &mut query,
                        Some(&mut checks),
                    );
                },
            );
            output.textures_delta.clear();
            output.platform_output.accesskit_update.unwrap()
        };
        let tree = draw(&mut app, vec![]);
        let checked = |tree: &egui::accesskit::TreeUpdate, name: &str| {
            let id = accessible_node(tree, name, Role::CheckBox);
            let node = &tree.nodes.iter().find(|(node, _)| *node == id).unwrap().1;
            node.toggled() == Some(egui::accesskit::Toggled::True)
        };
        assert!(checked(&tree, "Liked Songs"));
        assert!(checked(&tree, "Daylight"), "it holds the song");
        assert!(!checked(&tree, "Night drive"));

        for name in ["Night drive", "Daylight"] {
            let row = accessible_node(&tree, name, Role::CheckBox);
            draw(
                &mut app,
                vec![accessible_action(row, AccessibleAction::Click, None)],
            );
        }
        let tree = draw(&mut app, vec![]);
        assert!(checked(&tree, "Night drive"));
        assert!(!checked(&tree, "Daylight"));
        assert!(app.actions.is_empty(), "nothing changes before Done");

        let changes = checks.changes(&app, &item);
        assert!(matches!(
            changes,
            Some(crate::model::Action::UpdatePlaylists { item: changed, add, remove })
                if changed.uri() == item.uri()
                    && add == [("drive".to_string(), "Night drive".to_string())]
                    && remove == ["day"]
        ));

        app.playlist_pages.insert(
            "drive".into(),
            PlaylistPage {
                items: PagedList {
                    loaded_once: true,
                    next_offset: None,
                    ..Default::default()
                },
                ..PlaylistPage::default()
            },
        );
        let checks = crate::ui::widgets::PlaylistChecks::new(&app, &item);
        assert_eq!(checks.mark("drive"), Mark::Unchecked, "all rows read");
        app.backend.shutdown();
    }

    /// The player bar's heart applies its checks on Done, asking about each
    /// playlist it adds to, and a click outside drops them unapplied.
    #[test]
    fn the_hearts_done_applies_its_checks_and_a_click_outside_drops_them() {
        use crate::backend::ApiRequest;
        use egui::accesskit::{Action as AccessibleAction, Role};

        let (ctx, mut app) = accessible_app("heart-checklist-done");
        app.backend.set_offline(true);
        let owner = app.user_id().unwrap().to_string();
        let make = |id: &str, name: &str| Playlist {
            id: id.into(),
            uri: format!("spotify:playlist:{id}"),
            name: name.into(),
            owner: crate::api::models::Owner {
                id: Some(owner.clone()),
                ..Default::default()
            },
            ..Default::default()
        };
        app.library.playlists =
            Loadable::Loaded(vec![make("drive", "Night drive"), make("day", "Daylight")]);
        let click = |app: &mut App, label: &str, role: Role| {
            let tree = accessible_frame(&ctx, app, vec![]);
            let node = accessible_node(&tree, label, role);
            accessible_frame(
                &ctx,
                app,
                vec![accessible_action(node, AccessibleAction::Click, None)],
            );
            // A menu's first frame only measures it.
            accessible_frame(&ctx, app, vec![]);
        };
        // Neither playlist was read in full, so both are checks to make.
        let check_both = |app: &mut App| {
            click(app, "Add to playlist", Role::Button);
            click(app, "Night drive", Role::CheckBox);
            click(app, "Daylight", Role::CheckBox);
        };
        let asked = |app: &App| -> Vec<String> {
            app.backend
                .take_playlist_add_requests()
                .into_iter()
                .filter_map(|request| match request {
                    // Probes only look, to tick the checklist; asking about
                    // an add is the non-probe duplicate check.
                    ApiRequest::CheckPlaylistDuplicates {
                        playlist_id, probe, ..
                    } if !probe => Some(playlist_id),
                    _ => None,
                })
                .collect()
        };
        accessible_frame(&ctx, &mut app, vec![]);
        let now = app.now_playing().unwrap().uri;
        assert_eq!(app.is_saved(&now), Some(true));

        check_both(&mut app);
        // The margin at the bar's left edge, beside the cover.
        let outside = egui::pos2(6.0, 796.0);
        // Pressed and released in one frame, as a quick click arrives.
        accessible_frame(
            &ctx,
            &mut app,
            pointer_click(outside, egui::PointerButton::Primary),
        );
        accessible_frame(&ctx, &mut app, vec![]);
        assert!(!egui::Popup::is_any_open(&ctx), "a click outside closes it");
        assert!(asked(&app).is_empty(), "a click outside changes nothing");

        // Kept checks would uncheck both here, and Done would ask nothing.
        check_both(&mut app);
        click(&mut app, "Done", Role::Button);
        assert_eq!(asked(&app), ["drive", "day"]);
        assert_eq!(app.is_saved(&now), Some(true), "it stays liked");
        app.backend.shutdown();
    }

    #[test]
    fn play_next_menus_queue_the_chosen_rows_only_for_local_playback() {
        for multiple in [false, true] {
            for local in [false, true] {
                let (ctx, mut app) = accessible_app(&format!("play-next-{multiple}-{local}"));
                let queued = seed_queued_songs(&mut app);
                if !local {
                    app.local.playback = crate::player::Playback::Stopped;
                    app.local_ready = false;
                }
                let songs: Vec<_> = if multiple { vec![2, 1, 2] } else { vec![2] }
                    .into_iter()
                    .map(|index| PlayableItem::Track(track(index)))
                    .collect();
                let draw = |app: &mut App, events| {
                    let mut output = ctx.run_ui(
                        egui::RawInput {
                            screen_rect: Some(egui::Rect::from_min_size(
                                egui::Pos2::ZERO,
                                egui::vec2(760.0, 620.0),
                            )),
                            events,
                            ..Default::default()
                        },
                        |ui| {
                            if multiple {
                                crate::ui::widgets::open_menu(ui, |ui| {
                                    crate::ui::widgets::picked_menu(ui, app, &songs, &[], None)
                                });
                            } else {
                                crate::ui::widgets::open_menu(ui, |ui| {
                                    crate::ui::widgets::item_menu(ui, app, &songs[0], None, None)
                                });
                            }
                        },
                    );
                    output.textures_delta.clear();
                    output
                };
                draw(&mut app, vec![]);
                let output = draw(&mut app, vec![]);
                let node = output
                    .platform_output
                    .accesskit_update
                    .as_ref()
                    .unwrap()
                    .nodes
                    .iter()
                    .find(|(_, node)| node.label() == Some("Play next"))
                    .expect("Play next is present in both song menus")
                    .1
                    .clone();
                assert_eq!(node.is_disabled(), !local);
                let bounds = node.bounds().unwrap();
                let pos = egui::pos2(
                    (bounds.x0 + 20.0) as f32,
                    ((bounds.y0 + bounds.y1) / 2.0) as f32,
                );
                app.actions.clear();
                draw(&mut app, pointer_click(pos, egui::PointerButton::Primary));
                assert_eq!(app.manual_queue, queued, "drawing only emits an action");
                if local {
                    let actions = std::mem::take(&mut app.actions);
                    assert!(
                        matches!(actions.as_slice(), [Action::PlayNext { items }] if items == &songs)
                    );
                    for action in actions {
                        app.apply(action, &ctx);
                    }
                    let expected: Vec<_> = songs
                        .iter()
                        .map(|item| item.uri().to_string())
                        .chain(queued)
                        .collect();
                    assert_eq!(app.manual_queue, expected);
                } else {
                    assert!(
                        app.actions.is_empty(),
                        "a disabled entry must not append remotely"
                    );
                }
                app.backend.shutdown();
            }
        }
    }

    #[test]
    fn playlist_submenu_keeps_typing_and_resets_after_the_parent_closes() {
        use egui::accesskit::{Action, Role};
        let (ctx, mut app) = accessible_app("playlist-submenu");
        app.backend.set_offline(true);
        let songs = vec![PlayableItem::Track(track(0))];
        let draw = |app: &mut App, show_parent: bool, events| {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(760.0, 620.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ui| {
                    if show_parent {
                        crate::ui::widgets::open_menu(ui, |ui| {
                            crate::ui::widgets::picked_menu(ui, app, &songs, &[], None)
                        });
                    }
                },
            );
            output.textures_delta.clear();
            output
        };
        // A menu's first frame only measures it.
        draw(&mut app, true, vec![]);
        let tree = draw(&mut app, true, vec![])
            .platform_output
            .accesskit_update
            .unwrap();
        let add = accessible_node(&tree, "Add to playlist", Role::Button);
        let open = || vec![accessible_action(add, Action::Click, None)];
        draw(&mut app, true, open());
        draw(&mut app, true, vec![]);
        let tree = draw(&mut app, true, vec![egui::Event::Text("night".into())])
            .platform_output
            .accesskit_update
            .unwrap();
        assert!(egui::Popup::is_any_open(&ctx));
        assert!(
            tree.nodes
                .iter()
                .any(|(_, node)| node.value() == Some("night"))
        );
        accessible_node(&tree, "Late night focus", Role::Button);
        assert!(
            !tree
                .nodes
                .iter()
                .any(|(_, node)| node.label() == Some("Sunday morning"))
        );
        // Escape goes one step at a time, as fastframe-ui's menus do: out
        // of the filter field, then out of the submenu, then out of the
        // menu it opened from.
        for _ in 0..3 {
            assert!(egui::Popup::is_any_open(&ctx));
            draw(
                &mut app,
                true,
                vec![keyboard(egui::Key::Escape, egui::Modifiers::NONE)],
            );
        }
        assert!(!egui::Popup::is_any_open(&ctx));
        // A closed outer context menu no longer draws its submenu at all.
        draw(&mut app, false, vec![]);
        // Open the menu again (Escape closed it), measured first.
        egui::Popup::open_id(&ctx, egui::Id::unique("rustispot-test-menu"));
        draw(&mut app, true, vec![]);
        draw(&mut app, true, vec![]);
        draw(&mut app, true, open());
        draw(&mut app, true, vec![]);
        let tree = draw(&mut app, true, vec![])
            .platform_output
            .accesskit_update
            .unwrap();
        accessible_node(&tree, "Sunday morning", Role::Button);
        assert!(
            !tree
                .nodes
                .iter()
                .any(|(_, node)| node.value() == Some("night"))
        );
        app.backend.shutdown();
    }

    #[test]
    fn playlist_submenu_stays_open_for_a_click_in_its_filter_and_grows_back_when_cleared() {
        use egui::accesskit::{Action, Role};
        let (ctx, mut app) = accessible_app("playlist-submenu-click");
        app.backend.set_offline(true);
        let songs = vec![PlayableItem::Track(track(0))];
        let draw = |app: &mut App, events| {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(760.0, 620.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ui| {
                    crate::ui::widgets::open_menu(ui, |ui| {
                        crate::ui::widgets::picked_menu(ui, app, &songs, &[], None)
                    });
                },
            );
            output.textures_delta.clear();
            output.platform_output.accesskit_update.unwrap()
        };
        // A menu's first frame only measures it.
        draw(&mut app, vec![]);
        let tree = draw(&mut app, vec![]);
        let add = accessible_node(&tree, "Add to playlist", Role::Button);
        draw(&mut app, vec![accessible_action(add, Action::Click, None)]);
        draw(&mut app, vec![]);
        let tree = draw(&mut app, vec![]);
        let field = tree
            .nodes
            .iter()
            .find(|(_, node)| node.label() == Some("Filter playlists"))
            .and_then(|(_, node)| node.bounds())
            .expect("the playlist filter");
        let center = egui::pos2(
            ((field.x0 + field.x1) / 2.0) as f32,
            ((field.y0 + field.y1) / 2.0) as f32,
        );
        let height = || {
            let layer = ctx.layer_id_at(center).expect("the submenu's layer");
            ctx.memory(|memory| memory.area_rect(layer.id))
                .expect("the submenu's area")
                .height()
        };
        let full = height();

        // #when the filter field is clicked
        draw(
            &mut app,
            pointer_click(center, egui::PointerButton::Primary),
        );
        let tree = draw(&mut app, vec![]);

        // #then the submenu stays open with every playlist
        assert!(egui::Popup::is_any_open(&ctx));
        accessible_node(&tree, "Sunday morning", Role::Button);

        // #when a filter narrows the list and is then cleared
        draw(&mut app, vec![egui::Event::Text("night".into())]);
        draw(&mut app, vec![]);
        assert!(height() < full, "the filter shrinks the submenu");
        draw(
            &mut app,
            vec![keyboard(egui::Key::Backspace, egui::Modifiers::NONE); 5],
        );
        draw(&mut app, vec![]);
        draw(&mut app, vec![]);

        // #then the submenu grows back to its full height
        assert_eq!(height(), full);
        app.backend.shutdown();
    }

    #[test]
    fn an_empty_search_half_is_not_reported_as_no_results_while_the_other_waits_or_fails() {
        let (ctx, mut app) = accessible_app("partial-search-status");
        app.search.committed = "new query".into();
        app.search.results = Loadable::Loaded(SearchResults::default());
        for pending in [true, false] {
            app.search.catalogue_pending = pending;
            app.search.error = (!pending).then(|| "Search: network error".into());
            search_frame(&ctx, &mut app, vec![]);
            let text = search_frame(&ctx, &mut app, vec![]);
            assert!(!text.iter().any(|(label, _)| label.contains("No results")));
            if !pending {
                assert!(
                    text.iter()
                        .any(|(label, _)| label.contains("Can't connect right now"))
                );
            }
        }
        app.backend.shutdown();
    }

    /// While a new search runs, the page holds skeleton rows, not a lone
    /// spinner over an empty page, also when an empty half has answered.
    #[test]
    fn a_running_search_shows_skeleton_rows() {
        let (ctx, mut app) = accessible_app("search-skeleton");
        app.locale = crate::i18n::Locale::English;
        app.search.committed = "new query".into();
        for (results, catalogue_pending, playlists_pending) in [
            (Loadable::NotLoaded, true, true),
            (Loadable::Loading, false, false),
            (Loadable::Loading, true, false),
            (
                Loadable::Loaded(SearchResults {
                    playlists: Some(page(vec![])),
                    ..Default::default()
                }),
                true,
                false,
            ),
            (
                Loadable::Loaded(SearchResults {
                    tracks: Some(page(vec![])),
                    ..Default::default()
                }),
                false,
                true,
            ),
        ] {
            app.search.results = results;
            app.search.catalogue_pending = catalogue_pending;
            app.search.playlists_pending = playlists_pending;
            search_frame(&ctx, &mut app, vec![]);
            let painted = search_frame(&ctx, &mut app, vec![]);
            assert!(
                !painted
                    .iter()
                    .any(|(text, _)| text == "Loading…" || text.starts_with("No results")),
                "neither a spinner row nor a premature empty state"
            );
            assert_eq!(
                search_skeleton_count(&ctx, &mut app),
                1,
                "one six-row skeleton"
            );
        }

        // Both halves answered without results, so the placeholder gives way to the empty state.
        app.search.catalogue_pending = false;
        app.search.playlists_pending = false;
        app.search.results = Loadable::Loaded(SearchResults {
            tracks: Some(page(vec![])),
            playlists: Some(page(vec![])),
            ..Default::default()
        });
        search_frame(&ctx, &mut app, vec![]);
        let painted = search_frame(&ctx, &mut app, vec![]);
        assert!(
            painted
                .iter()
                .any(|(text, _)| text.starts_with("No results"))
        );
        assert!(!painted.iter().any(|(text, _)| text == "Loading…"));
        assert_eq!(search_skeleton_count(&ctx, &mut app), 0);
        app.backend.shutdown();
    }

    #[test]
    fn search_keeps_visible_results_below_the_spinner_until_the_other_half_finishes() {
        let (ctx, mut app) = accessible_app("search-partial-results");
        app.locale = crate::i18n::Locale::English;
        app.search.committed = "new query".into();
        app.search.filter = SearchFilter::Songs;
        let song = track(0);
        let title = song.name.clone();
        app.search.results = Loadable::Loaded(SearchResults {
            tracks: Some(page(vec![song])),
            ..Default::default()
        });
        for playlists_pending in [true, false] {
            app.search.playlists_pending = playlists_pending;
            search_frame(&ctx, &mut app, vec![]);
            let painted = search_frame(&ctx, &mut app, vec![]);
            let (_, result) = painted
                .iter()
                .find(|(text, _)| text == &title)
                .expect("the song remains visible");
            let spinner = painted.iter().find(|(text, _)| text == "Loading…");
            if playlists_pending {
                let (_, spinner) = spinner.expect("a spinner while playlists are pending");
                assert!(spinner.bottom() <= result.top(), "spinner above the song");
            } else {
                assert!(spinner.is_none(), "spinner removed after completion");
            }
            assert_eq!(search_skeleton_count(&ctx, &mut app), 0);
        }
        app.backend.shutdown();
    }

    #[test]
    fn a_failed_search_shows_one_error_without_a_loading_placeholder() {
        let (ctx, mut app) = accessible_app("search-failed");
        app.locale = crate::i18n::Locale::English;
        app.search.committed = "new query".into();
        let error = "Search: network error";
        app.search.results = Loadable::Failed(error.into());
        for has_summary in [false, true] {
            app.search.error = has_summary.then(|| error.into());
            search_frame(&ctx, &mut app, vec![]);
            let painted = search_frame(&ctx, &mut app, vec![]);
            let said = crate::ui::widgets::sanitize_error_message(error, app.locale);
            assert_eq!(painted.iter().filter(|(text, _)| *text == said).count(), 1);
            assert!(
                !painted
                    .iter()
                    .any(|(text, _)| text == "Loading…" || text.starts_with("No results"))
            );
            assert_eq!(search_skeleton_count(&ctx, &mut app), 0);
        }
        app.backend.shutdown();
    }

    fn search_skeleton_count(ctx: &egui::Context, app: &mut App) -> usize {
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1280.0, 2200.0),
                )),
                ..Default::default()
            },
            |ui| crate::ui::search::show(app, ui),
        );
        output.textures_delta.clear();
        let tree = output.platform_output.accesskit_update.unwrap();
        // The skeleton paints no text; its accessible label spans six rows.
        tree.nodes
            .iter()
            .filter(|(_, node)| {
                node.label() == Some("Loading…") || node.value() == Some("Loading…")
            })
            .filter_map(|(_, node)| node.bounds())
            .filter(|bounds| bounds.height() >= f64::from(crate::theme::ROW_HEIGHT * 6.0 - 1.0))
            .count()
    }

    fn search_frame(
        ctx: &egui::Context,
        app: &mut App,
        events: Vec<egui::Event>,
    ) -> Vec<(String, egui::Rect)> {
        view_frame(ctx, app, events, crate::ui::search::show)
    }

    /// Beside an artist line shorter than the title, the player bar's empty
    /// space does nothing, and the words keep their links.
    #[test]
    fn a_click_beside_the_playing_artist_does_nothing() {
        use crate::player::{LocalState, LocalTrack, Playback};

        let (ctx, mut app) = accessible_app("player-bar-beside-artist");
        app.settings.player_bar_vis_click = true;
        app.local = LocalState {
            playback: Playback::Playing,
            track: Some(LocalTrack {
                uri: "spotify:track:long".into(),
                title: "A song with a rather long title".into(),
                artists: vec![ArtistRef {
                    id: Some("short".into()),
                    name: "Abba".into(),
                    uri: Some("spotify:artist:short".into()),
                }],
                duration_ms: 200_000,
                ..LocalTrack::default()
            }),
            ..LocalState::default()
        };
        let view = crate::ui::player_bar::show;
        view_frame(&ctx, &mut app, vec![], view);
        let text = view_frame(&ctx, &mut app, vec![], view);
        let rect = |label: &str| text.iter().find(|(text, _)| text == label).unwrap().1;
        let title = rect("A song with a rather long title");
        let artist = rect("Abba");
        assert!(title.right() > artist.right() + 40.0);

        app.actions.clear();
        let beside = egui::pos2((artist.right() + title.right()) / 2.0, artist.center().y);
        view_frame(
            &ctx,
            &mut app,
            pointer_click(beside, egui::PointerButton::Primary),
            view,
        );
        assert!(
            app.actions.is_empty(),
            "the bar no longer has a visualizer to change: {:?}",
            app.actions
        );

        app.actions.clear();
        view_frame(
            &ctx,
            &mut app,
            pointer_click(artist.center(), egui::PointerButton::Primary),
            view,
        );
        assert!(
            matches!(app.actions.as_slice(), [Action::Open(Page::Artist(id))] if id == "short"),
            "{:?}",
            app.actions
        );
        app.backend.shutdown();
    }

    #[test]
    fn playing_artist_links_work_before_web_metadata_and_after_focus_returns() {
        use crate::player::{LocalState, LocalTrack, Playback};

        let (ctx, mut app) = accessible_app("playing-artist-links");
        let artists = vec![
            ArtistRef {
                id: Some("first".into()),
                name: "Tyler, the Creator".into(),
                uri: Some("spotify:artist:first".into()),
            },
            ArtistRef {
                id: Some("guest".into()),
                name: "Guest".into(),
                uri: Some("spotify:artist:guest".into()),
            },
        ];
        app.local = LocalState {
            playback: Playback::Playing,
            track: Some(LocalTrack {
                uri: "spotify:track:uncached".into(),
                title: "Song".into(),
                artists: artists.clone(),
                duration_ms: 200_000,
                ..LocalTrack::default()
            }),
            ..LocalState::default()
        };
        app.track_cache.clear();
        let view = crate::ui::player_bar::show;
        for cached in [false, true] {
            if cached {
                // A partial response must not turn working links back into text.
                app.track_cache.insert("uncached".into(), Track::default());
            }
            view_frame(&ctx, &mut app, vec![], view);
            let text = view_frame(&ctx, &mut app, vec![], view);
            for artist in &artists {
                let pos = text
                    .iter()
                    .find(|(text, _)| text == &artist.name)
                    .unwrap()
                    .1
                    .center();
                app.actions.clear();
                view_frame(
                    &ctx,
                    &mut app,
                    pointer_click(pos, egui::PointerButton::Primary),
                    view,
                );
                assert!(
                    matches!(app.actions.as_slice(), [Action::Open(Page::Artist(id))] if Some(id) == artist.id.as_ref())
                );
            }
            view_frame(
                &ctx,
                &mut app,
                vec![egui::Event::WindowFocused(false), egui::Event::PointerGone],
                view,
            );
            view_frame(&ctx, &mut app, vec![egui::Event::WindowFocused(true)], view);
        }
        app.backend.shutdown();
    }

    #[test]
    fn compact_track_rows_leave_a_gap_before_the_added_date_separator() {
        fn rows(app: &mut App, ui: &mut egui::Ui) {
            use crate::model::RowContext;
            use crate::ui::widgets::{TrackRow, track_row};
            ui.set_max_width(520.0);
            for count in 1..=2 {
                let mut song = track(count);
                song.artists = (0..count)
                    .map(|index| ArtistRef {
                        id: Some(format!("artist-{index}")),
                        name: format!("Artist {index}"),
                        uri: Some(format!("spotify:artist:artist-{index}")),
                    })
                    .collect();
                let item = PlayableItem::Track(song);
                let context = RowContext::Uris(std::sync::Arc::from([item.uri().to_owned()]));
                track_row(
                    ui,
                    app,
                    TrackRow {
                        index: count,
                        number: Some(count),
                        item: &item,
                        context: &context,
                        show_cover: false,
                        show_album: false,
                        added_at: Some("2026-01-01T00:00:00Z"),
                        added_by: None,
                        added_by_id: None,
                        show_added_by: false,
                        show_plays: false,
                        compact: false,
                        thin: true,
                        shift: 0.0,
                        picked: false,
                        picked_songs: &[],
                        picked_positions: &[],
                        position: None,
                        occurrence: None,
                    },
                );
            }
        }
        let (ctx, mut app) = accessible_app("compact-artist-date-gap");
        for palette in [
            crate::theme::Palette::dark(),
            crate::theme::Palette::light(),
        ] {
            app.palette = palette;
            crate::theme::apply(&ctx, &palette);
            view_frame(&ctx, &mut app, vec![], rows);
            let text = view_frame(&ctx, &mut app, vec![], rows);
            for (label, artist) in text
                .iter()
                .filter(|(label, _)| label.starts_with("Artist "))
            {
                let separator = text.iter().find(|(label, rect)| {
                    label == "•"
                        && (rect.center().y - artist.center().y).abs() < 3.0
                        && rect.left() >= artist.right() - 0.1
                });
                // Only the last artist in each row borders the date separator.
                if let Some((_, separator)) = separator {
                    let gap = separator.left() - artist.right();
                    assert!(
                        gap >= 5.9,
                        "{label} needs a gap before the date bullet, got {gap}"
                    );
                }
            }
            assert_eq!(text.iter().filter(|(label, _)| label == "•").count(), 4);
        }
        app.backend.shutdown();
    }

    fn view_frame(
        ctx: &egui::Context,
        app: &mut App,
        events: Vec<egui::Event>,
        view: fn(&mut App, &mut egui::Ui),
    ) -> Vec<(String, egui::Rect)> {
        view_frame_sized(ctx, app, events, view, egui::vec2(1280.0, 2200.0))
    }

    fn view_frame_sized(
        ctx: &egui::Context,
        app: &mut App,
        events: Vec<egui::Event>,
        view: fn(&mut App, &mut egui::Ui),
        size: egui::Vec2,
    ) -> Vec<(String, egui::Rect)> {
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                events,
                ..Default::default()
            },
            |ui| view(app, ui),
        );
        output.textures_delta.clear();
        fn walk(shape: &egui::epaint::Shape, text: &mut Vec<(String, egui::Rect)>) {
            match shape {
                egui::epaint::Shape::Text(shape) => text.push((
                    shape.galley.job.text.clone(),
                    shape.galley.rect.translate(shape.pos.to_vec2()),
                )),
                egui::epaint::Shape::Vec(shapes) => {
                    shapes.iter().for_each(|shape| walk(shape, text));
                }
                _ => {}
            }
        }
        let mut text = Vec::new();
        for shape in &output.shapes {
            walk(&shape.shape, &mut text);
        }
        // The lyrics are painted on the graphics card, not as egui text.
        let clip = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
        text.extend(
            lyric_lines(ctx)
                .into_iter()
                .filter(|(_, rect)| rect.intersects(clip)),
        );
        text
    }

    /// `--demo-show rtl` fills the playlist with right-to-left titles, which
    /// the page hands to layout in the order they were typed.
    /// A local file the folder holds plays; one it does not hold, or any
    /// local file without a folder, stays unavailable (#3).
    #[cfg(feature = "demo")]
    #[test]
    fn local_rows_play_only_from_the_folder() {
        let rows = |app: &App| -> Vec<bool> {
            app.playlist_pages["pl1"].items.items[..5]
                .iter()
                .map(|row| app.row_playable(row.playable().unwrap()))
                .collect()
        };
        let (_, mut app) = accessible_app("local-rows");
        apply_flags(&mut app, Some("playlist:pl1"), Some("local-rows"));
        assert_eq!(rows(&app), [true, true, false, true, false]);
        let (_, mut app) = accessible_app("local-files");
        apply_flags(&mut app, Some("playlist:pl1"), Some("local-files"));
        assert_eq!(rows(&app), [true, true, true, true, false]);
    }

    #[cfg(feature = "demo")]
    #[test]
    fn the_rtl_demo_shows_right_to_left_titles() {
        fn playlist(app: &mut App, ui: &mut egui::Ui) {
            crate::ui::collection::playlist(app, ui, "pl1");
        }
        let (ctx, mut app) = accessible_app("rtl-titles");
        apply_flags(&mut app, Some("playlist:pl1"), Some("rtl"));
        view_frame(&ctx, &mut app, vec![], playlist);
        let painted = view_frame(&ctx, &mut app, vec![], playlist);
        for (title, artist, _) in RTL_TRACKS {
            assert!(
                painted.iter().any(|(text, _)| text == title),
                "{title} is not drawn"
            );
            assert!(
                painted.iter().any(|(text, _)| text.contains(artist)),
                "{artist} is not drawn"
            );
        }
        app.backend.shutdown();
    }

    /// Emoji titles keep their own text: the colour pictures are painted
    /// over hidden glyphs, so layout, copying and screen readers see the
    /// title exactly as Spotify sent it.
    #[cfg(feature = "demo")]
    #[test]
    fn emoji_titles_are_drawn_whole() {
        fn playlist(app: &mut App, ui: &mut egui::Ui) {
            crate::ui::collection::playlist(app, ui, "pl1");
        }
        let (ctx, mut app) = accessible_app("emoji-titles");
        apply_flags(&mut app, Some("playlist:pl1"), Some("emoji"));
        view_frame(&ctx, &mut app, vec![], playlist);
        let painted = view_frame(&ctx, &mut app, vec![], playlist);
        for title in ["Road Trip 🚗💨", "Family 👨‍👩‍👧 Sunday", "🇮🇹 Estate"] {
            assert!(
                painted.iter().any(|(text, _)| text == title),
                "{title} is not drawn"
            );
        }
        app.backend.shutdown();
    }

    /// Spotify's own mixes carry only the epoch it stamps on dates it never
    /// recorded: their table has no Date added column, and the album names
    /// sit under their heading rather than a column's width to its right.
    #[cfg(feature = "demo")]
    #[test]
    fn an_undated_mix_has_no_date_added_column() {
        fn playlist(app: &mut App, ui: &mut egui::Ui) {
            crate::ui::collection::playlist(app, ui, "pl0");
        }
        let left_of = |painted: &[(String, egui::Rect)], label: &str| {
            painted
                .iter()
                .find(|(text, _)| text == label)
                .map(|(_, rect)| rect.left())
        };
        let render = |name: &str, show: Option<&str>| {
            let (ctx, mut app) = accessible_app(name);
            apply_flags(&mut app, Some("playlist:pl0"), show);
            view_frame(&ctx, &mut app, vec![], playlist);
            let painted = view_frame(&ctx, &mut app, vec![], playlist);
            let first_album = match &app.playlist_pages["pl0"].items.items[0].item {
                Some(PlayableItem::Track(track)) => track.album.clone().expect("an album").name,
                _ => panic!("the demo playlist starts with a song"),
            };
            app.backend.shutdown();
            (painted, first_album)
        };

        // #given the dated demo playlist
        let (painted, _) = render("dated-mix", None);
        assert!(
            left_of(&painted, "DATE ADDED").is_some(),
            "a dated playlist has the column"
        );

        // #when every song carries the epoch
        let (painted, first_album) = render("undated-mix", Some("undated-mix"));

        // #then there is no column, and the album names line up with their heading
        assert_eq!(left_of(&painted, "DATE ADDED"), None);
        let heading = left_of(&painted, "ALBUM").expect("the album heading");
        let album = left_of(&painted, &first_album).expect("the first song's album");
        assert!(
            (heading - album).abs() < 1.0,
            "album heading at {heading}, album names at {album}"
        );
    }

    /// A notice too long for the mini player's marquee moves through it
    /// with no song loaded, as a song's name does, until the notice leaves.
    #[cfg(feature = "demo")]
    #[test]
    fn a_long_notice_moves_through_the_mini_players_marquee() {
        let (ctx, mut app) = accessible_app("winamp-notice");
        app.backend.set_offline(true);
        apply_flags(&mut app, None, Some("winamp"));
        app.remote = None;
        app.local.track = None;
        assert!(app.now_playing().is_none());
        let delay = |app: &mut App| {
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| app.frame_ui(ui));
            output.textures_delta.clear();
            output.viewport_output[&egui::ViewportId::ROOT].repaint_delay
        };
        // The first frames settle start-up work that asks for frames of its
        // own; the steady state is what matters.
        app.toast("Downloading MilkDrop preset packs, which takes a while");
        for _ in 0..3 {
            delay(&mut app);
        }
        let moving = delay(&mut app);
        assert!(
            moving <= std::time::Duration::from_millis(250),
            "the marquee moves a character every 220 ms, not when the notice \
             leaves: asked for {moving:?}"
        );
        app.backend.shutdown();
    }

    /// The player bar draws no visualizer, even for an older settings file
    /// that chose one, and asks for no frames for it.
    #[cfg(feature = "demo")]
    #[test]
    fn the_player_bar_draws_no_visualizer() {
        use crate::settings::PlayerBarVis;
        let (ctx, mut app) = accessible_app("player-bar-vis");
        let draw = |app: &mut App| {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1280.0, 800.0),
                    )),
                    ..Default::default()
                },
                |ui| crate::ui::player_bar::show(app, ui),
            );
            output.textures_delta.clear();
            output
        };
        // Both draw an untextured mesh; the waveform also strokes its line
        // in many short runs.
        let lines = |output: &egui::FullOutput| {
            output
                .shapes
                .iter()
                .filter(|shape| matches!(&shape.shape, egui::Shape::Path(_)))
                .count()
        };
        let drawn = |output: &egui::FullOutput| {
            output.shapes.iter().any(|shape| {
                matches!(&shape.shape, egui::Shape::Mesh(mesh)
                    if mesh.texture_id == egui::TextureId::default() && !mesh.vertices.is_empty())
            })
        };
        let spectrum = |output: &egui::FullOutput| drawn(output) && lines(output) < 20;
        let waveform = |output: &egui::FullOutput| drawn(output) && lines(output) >= 20;

        // #given a song playing here with an old settings file's spectrum
        apply_flags(&mut app, None, Some("player-bar-spectrum"));
        draw(&mut app);
        let output = draw(&mut app);
        assert!(!spectrum(&output), "the bar draws no spectrum");
        app.settings.player_bar_vis = PlayerBarVis::Waveform;
        let output = draw(&mut app);
        assert!(!waveform(&output), "nor a waveform");
        app.backend.shutdown();
    }

    /// A click on the player bar's empty space changes nothing, and the
    /// play button is still the play button.
    #[cfg(feature = "demo")]
    #[test]
    fn clicking_the_player_bars_empty_space_does_nothing() {
        let (ctx, mut app) = accessible_app("player-bar-cycle");
        let draw = |app: &mut App, events: Vec<egui::Event>| {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1280.0, 800.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ui| crate::ui::player_bar::show(app, ui),
            );
            output.textures_delta.clear();
        };
        draw(&mut app, vec![]);
        // The margin at the bar's left edge, beside the cover.
        let empty = egui::pos2(6.0, 796.0);
        draw(&mut app, pointer_click(empty, egui::PointerButton::Primary));
        assert!(app.actions.is_empty(), "{:?}", app.actions);

        // The play button, in the middle of the bar, is still the play button.
        app.actions.clear();
        let play = egui::pos2(640.0, 800.0 - crate::theme::PLAYER_BAR_HEIGHT / 2.0 - 10.0);
        draw(&mut app, pointer_click(play, egui::PointerButton::Primary));
        assert!(
            matches!(app.actions.as_slice(), [Action::TogglePlay]),
            "{:?}",
            app.actions
        );
        app.backend.shutdown();
    }

    /// Hovering the player bar's play button with a custom dark theme fills
    /// it in the theme's text colour, never a hard-coded white (#1426).
    #[cfg(feature = "demo")]
    #[test]
    fn the_play_buttons_hover_follows_a_custom_theme() {
        let (ctx, mut app) = accessible_app("player-bar-play-hover");
        app.palette = crate::theme::Palette {
            text: egui::Color32::from_rgb(0xff, 0x00, 0x3c),
            accent: egui::Color32::from_rgb(0xff, 0x00, 0x3c),
            accent_hover: egui::Color32::from_rgb(0xff, 0x29, 0x5b),
            on_accent: egui::Color32::from_rgb(0x06, 0x04, 0x00),
            ..crate::theme::Palette::dark()
        };
        let mut time = 0.0;
        let mut draw = |app: &mut App, pos: egui::Pos2| {
            time += 1.0;
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1280.0, 800.0),
                    )),
                    time: Some(time),
                    events: vec![egui::Event::PointerMoved(pos)],
                    ..Default::default()
                },
                |ui| crate::ui::player_bar::show(app, ui),
            );
            output.textures_delta.clear();
            // The play disc is the bar's only circle this large.
            fn discs(shape: &egui::epaint::Shape, found: &mut Vec<egui::Color32>) {
                match shape {
                    egui::epaint::Shape::Circle(circle) if circle.radius > 17.0 => {
                        found.push(circle.fill);
                    }
                    egui::epaint::Shape::Vec(shapes) => {
                        shapes.iter().for_each(|shape| discs(shape, found));
                    }
                    _ => {}
                }
            }
            let mut found = Vec::new();
            output
                .shapes
                .iter()
                .for_each(|clipped| discs(&clipped.shape, &mut found));
            found
        };

        // #when the pointer rests on the play button
        let play = egui::pos2(640.0, 800.0 - crate::theme::PLAYER_BAR_HEIGHT / 2.0 - 10.0);
        for _ in 0..3 {
            draw(&mut app, play);
        }
        let fills = draw(&mut app, play);

        // #then the disc grows in the theme's own hover, not white
        assert_eq!(fills, vec![app.palette.text_hover()]);
        assert_ne!(fills[0], egui::Color32::WHITE);
        app.backend.shutdown();
    }

    #[test]
    fn loading_collections_keep_their_hero_layout() {
        fn playlist(app: &mut App, ui: &mut egui::Ui) {
            crate::ui::collection::playlist(app, ui, "pl1");
        }
        fn album(app: &mut App, ui: &mut egui::Ui) {
            crate::ui::collection::album(app, ui, "alb0");
        }
        fn artist(app: &mut App, ui: &mut egui::Ui) {
            crate::ui::artist::show(app, ui, "art0");
        }
        fn show(app: &mut App, ui: &mut egui::Ui) {
            crate::ui::show::show(app, ui, "sh0");
        }

        let (ctx, mut app) = accessible_app("loading-collections");
        app.playlist_pages.remove("pl1");
        app.album_pages.remove("alb0");
        app.artist_pages.remove("art0");
        app.show_pages.remove("sh0");
        app.library.playlists = Loadable::Loaded(Vec::new());
        app.library.albums.items.clear();
        app.library.artists.items.clear();
        app.library.shows.items.clear();
        app.search.results.get_mut().unwrap().albums = None;
        for (title, detail, view) in [
            (
                "Late night focus",
                "Carmine",
                playlist as fn(&mut App, &mut egui::Ui),
            ),
            ("Fragments", "Bonobo", album),
            ("Bonobo", "electronic, downtempo, ambient", artist),
            ("Rework", "37signals", show),
        ] {
            let painted = view_frame(&ctx, &mut app, vec![], view);
            let title = painted.iter().find(|(text, _)| text == title).unwrap().1;
            assert!(painted.iter().any(|(text, _)| text.contains(detail)));
            // The songs to come are skeleton rows, which screen readers
            // hear as Loading…, below the known header (#674).
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1280.0, 2200.0),
                    )),
                    ..Default::default()
                },
                |ui| view(&mut app, ui),
            );
            output.textures_delta.clear();
            let tree = output.platform_output.accesskit_update.unwrap();
            let loading = tree
                .nodes
                .iter()
                .find(|(_, node)| {
                    node.label() == Some("Loading…") || node.value() == Some("Loading…")
                })
                .and_then(|(_, node)| node.bounds())
                .expect("a loading skeleton");
            assert!(loading.y0 as f32 > title.bottom());
            assert!(
                !painted.iter().any(|(text, _)| text == "Loading…"),
                "no spinner row"
            );
        }
        app.backend.shutdown();
    }

    /// Home's shelves wait in card-shaped skeletons, not a spinner row, each
    /// heard as Loading… (#674).
    #[test]
    fn loading_home_shelves_show_card_skeletons() {
        let (ctx, mut app) = accessible_app("loading-home");
        app.home.recently_played = Loadable::Loading;
        app.home.top_artists = Loadable::Loading;
        app.home.made_for_you = Loadable::Loading;
        let view = crate::ui::home::show;
        view_frame(&ctx, &mut app, vec![], view);
        let painted = view_frame(&ctx, &mut app, vec![], view);
        assert!(!painted.iter().any(|(text, _)| text == "Loading…"));
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1280.0, 2200.0),
                )),
                ..Default::default()
            },
            |ui| view(&mut app, ui),
        );
        output.textures_delta.clear();
        let tree = output.platform_output.accesskit_update.unwrap();
        let skeletons = tree
            .nodes
            .iter()
            .filter(|(_, node)| {
                node.value() == Some("Loading…") || node.label() == Some("Loading…")
            })
            .count();
        assert_eq!(skeletons, 3, "one per loading shelf");
        app.backend.shutdown();
    }

    #[test]
    fn failed_collections_keep_known_metadata_above_retry() {
        fn playlist(app: &mut App, ui: &mut egui::Ui) {
            crate::ui::collection::playlist(app, ui, "pl1");
        }
        fn album(app: &mut App, ui: &mut egui::Ui) {
            crate::ui::collection::album(app, ui, "alb0");
        }
        fn artist(app: &mut App, ui: &mut egui::Ui) {
            crate::ui::artist::show(app, ui, "art0");
        }
        fn show(app: &mut App, ui: &mut egui::Ui) {
            crate::ui::show::show(app, ui, "sh0");
        }

        let (ctx, mut app) = accessible_app("failed-collections");
        app.playlist_pages.get_mut("pl1").unwrap().playlist =
            Loadable::Failed("Connection interrupted".into());
        app.album_pages.get_mut("alb0").unwrap().album =
            Loadable::Failed("Connection interrupted".into());
        app.artist_pages.get_mut("art0").unwrap().artist =
            Loadable::Failed("Connection interrupted".into());
        app.show_pages.get_mut("sh0").unwrap().show =
            Loadable::Failed("Connection interrupted".into());

        for (title, detail, view) in [
            (
                "Late night focus",
                "Carmine",
                playlist as fn(&mut App, &mut egui::Ui),
            ),
            ("Fragments", "Bonobo", album),
            ("Bonobo", "electronic, downtempo, ambient", artist),
            ("Rework", "37signals", show),
        ] {
            let painted = view_frame(&ctx, &mut app, vec![], view);
            let title = painted.iter().find(|(text, _)| text == title).unwrap().1;
            assert!(painted.iter().any(|(text, _)| text.contains(detail)));
            assert!(
                painted
                    .iter()
                    .any(|(text, _)| text.starts_with("Can't connect right now"))
            );
            let retry = painted.iter().find(|(text, _)| text == "Retry").unwrap().1;
            assert!(retry.top() > title.bottom());
        }
        app.backend.shutdown();
    }

    fn pointer_click(pos: egui::Pos2, button: egui::PointerButton) -> Vec<egui::Event> {
        vec![
            egui::Event::PointerMoved(pos),
            egui::Event::PointerButton {
                pos,
                button,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            },
            egui::Event::PointerButton {
                pos,
                button,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            },
        ]
    }

    /// Painted labels of a freshly drawn menu, for asserting which entries
    /// a context offers.
    fn menu_text(output: &egui::FullOutput) -> Vec<(String, egui::Rect)> {
        fn walk(shape: &egui::epaint::Shape, text: &mut Vec<(String, egui::Rect)>) {
            match shape {
                egui::epaint::Shape::Text(shape) => text.push((
                    shape.galley.job.text.clone(),
                    shape.galley.rect.translate(shape.pos.to_vec2()),
                )),
                egui::epaint::Shape::Vec(shapes) => {
                    shapes.iter().for_each(|shape| walk(shape, text));
                }
                _ => {}
            }
        }
        let mut text = Vec::new();
        for shape in &output.shapes {
            walk(&shape.shape, &mut text);
        }
        text
    }

    #[test]
    fn choosing_a_language_redraws_the_interface_at_once_and_is_saved() {
        use crate::i18n::{Locale, gettext};
        use crate::settings::LanguageChoice;
        use egui::accesskit::Role;
        let (ctx, mut app) = accessible_app("language-picker");
        app.open(Page::Settings);
        ctx.data_mut(|data| {
            data.insert_temp(egui::Id::unique("settings-filter"), "Language".to_string())
        });
        assert_eq!(app.settings.language, LanguageChoice::System);
        for _ in 0..3 {
            view_frame(&ctx, &mut app, vec![], App::frame_ui);
        }
        let painted = view_frame(&ctx, &mut app, vec![], App::frame_ui);
        let picker = sidebar_text(&painted, "System").center();
        view_frame(
            &ctx,
            &mut app,
            pointer_click(picker, egui::PointerButton::Primary),
            App::frame_ui,
        );
        let painted = view_frame(&ctx, &mut app, vec![], App::frame_ui);
        let menu_y = |name: &str| {
            painted
                .iter()
                .filter(|(text, rect)| text == name && rect.center().y > picker.y)
                .map(|(_, rect)| rect.center().y)
                .next()
        };
        // System first, then each language under its own name. The menu
        // scrolls, so only the entries above its fold are painted.
        let mut previous = menu_y("System").expect("System heads the menu");
        let shown = crate::i18n::LOCALES
            .iter()
            .map_while(|locale| menu_y(locale.native_name()))
            .inspect(|&y| {
                assert!(previous < y, "languages are listed in order");
                previous = y;
            })
            .count();
        assert!(shown >= 8, "only {shown} languages fit before scrolling");
        view_frame(
            &ctx,
            &mut app,
            pointer_click(
                sidebar_text(&painted, "Español").center(),
                egui::PointerButton::Primary,
            ),
            App::frame_ui,
        );
        assert_eq!(
            app.settings.language,
            LanguageChoice::Locale(Locale::Spanish)
        );
        assert_eq!(app.locale, Locale::Spanish);
        // The English search text no longer matches the Spanish row.
        crate::ui::settings::clear_search(&ctx);
        accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        accessible_node(&tree, &gettext(Locale::Spanish, "Home"), Role::Button);
        let id = accessible_node(&tree, &gettext(Locale::Spanish, "Language"), Role::ComboBox);
        let node = &tree
            .nodes
            .iter()
            .find(|(node_id, _)| *node_id == id)
            .unwrap()
            .1;
        assert_eq!(node.value(), Some("Español"));

        app.apply(Action::SetLanguage(LanguageChoice::System), &ctx);
        assert_eq!(app.settings.language, LanguageChoice::System);
        assert_eq!(app.locale, Locale::English, "tests read an English system");
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        accessible_node(&tree, "Home", Role::Button);
        app.backend.shutdown();
    }

    /// Beside the themes folder, a button opens the guide to writing a
    /// theme.
    #[test]
    fn the_theme_row_links_to_the_guide_to_making_a_theme() {
        // Only the page is drawn, so the click's action is collected and
        // never opens a browser.
        let (ctx, mut app) = accessible_app("theme-guide");
        ctx.data_mut(|data| {
            data.insert_temp(
                egui::Id::unique("settings-filter"),
                "Appearance".to_string(),
            )
        });
        for _ in 0..3 {
            view_frame(&ctx, &mut app, vec![], crate::ui::settings::show);
        }
        let painted = view_frame(&ctx, &mut app, vec![], crate::ui::settings::show);
        let guide = sidebar_text(&painted, "How to make a theme").center();
        let folder = sidebar_text(&painted, "Open themes folder").center();
        assert!((guide.y - folder.y).abs() < 1.0, "side by side");
        app.actions.clear();
        view_frame(
            &ctx,
            &mut app,
            pointer_click(guide, egui::PointerButton::Primary),
            crate::ui::settings::show,
        );
        assert!(app.actions.iter().any(|action| matches!(action,
            Action::OpenUrl(url) if url == "https://rustispot.ssoggy.com/settings-and-files/#custom-themes")));
        app.backend.shutdown();
    }

    #[test]
    fn custom_theme_picker_applies_the_clicked_palette_and_exposes_its_name_and_value() {
        let (ctx, mut app) = accessible_app("custom-theme-picker");
        app.open(Page::Settings);
        ctx.data_mut(|data| {
            data.insert_temp(
                egui::Id::unique("settings-filter"),
                "Appearance".to_string(),
            )
        });
        let mut palette = crate::theme::Palette::light();
        palette.accent = egui::Color32::from_rgb(140, 63, 165);
        app.custom_themes = crate::theme::Catalog::preview(
            vec![crate::theme::CustomTheme {
                filename: "local.json".into(),
                palette,
            }],
            false,
        );
        for _ in 0..3 {
            view_frame(&ctx, &mut app, vec![], App::frame_ui);
        }
        let painted = view_frame(&ctx, &mut app, vec![], App::frame_ui);
        let picker = sidebar_text(&painted, "Follow system").center();
        view_frame(
            &ctx,
            &mut app,
            pointer_click(picker, egui::PointerButton::Primary),
            App::frame_ui,
        );
        let painted = view_frame(&ctx, &mut app, vec![], App::frame_ui);
        let menu_y = |name: &str| {
            painted
                .iter()
                .filter(|(text, rect)| text == name && rect.center().y > picker.y)
                .map(|(_, rect)| rect.center().y)
                .next()
                .expect("theme menu entry")
        };
        assert!(menu_y("Follow system") < menu_y("Light"));
        assert!(menu_y("Light") < menu_y("Dark"));
        // Listed by name, without `.json`.
        assert!(menu_y("Dark") < menu_y("local"));
        let custom = sidebar_text(&painted, "local").center();
        view_frame(
            &ctx,
            &mut app,
            pointer_click(custom, egui::PointerButton::Primary),
            App::frame_ui,
        );
        assert_eq!(app.settings.custom_theme.as_deref(), Some("local.json"));
        assert_eq!(app.palette, palette);
        assert_eq!(
            app.settings.custom_theme_cache.as_ref().unwrap().palette,
            palette
        );
        assert_eq!(ctx.theme(), egui::Theme::Light);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let id = accessible_node(&tree, "Theme", egui::accesskit::Role::ComboBox);
        let node = &tree
            .nodes
            .iter()
            .find(|(node_id, _)| *node_id == id)
            .unwrap()
            .1;
        assert_eq!(node.value(), Some("local"), "read out as shown");
        app.backend.shutdown();
    }

    /// Settings offers Off, the window and the tray for a start at login,
    /// and a pick is an action; a run that cannot register shows no row.
    #[test]
    fn start_with_computer_offers_three_choices_and_asks_for_the_pick() {
        use fastframe_autostart::{Start, State};
        let (ctx, mut app) = accessible_app("start-with-computer");
        app.backend.shutdown();
        ctx.data_mut(|data| {
            data.insert_temp(
                egui::Id::unique("settings-filter"),
                "Start with".to_string(),
            )
        });
        for _ in 0..3 {
            view_frame(&ctx, &mut app, vec![], crate::ui::settings::show);
        }
        let painted = view_frame(&ctx, &mut app, vec![], crate::ui::settings::show);
        sidebar_text(&painted, "Start with your computer");
        sidebar_text(&painted, "Off");
        sidebar_text(&painted, "With the window");
        let (in_tray, starting_in_tray) = if cfg!(target_os = "macos") {
            ("In the menu bar", "Starting in the menu bar")
        } else {
            ("In the tray", "Starting in the tray")
        };
        let tray = sidebar_text(&painted, in_tray).center();
        view_frame(
            &ctx,
            &mut app,
            pointer_click(tray, egui::PointerButton::Primary),
            crate::ui::settings::show,
        );
        assert!(matches!(
            app.actions.as_slice(),
            [Action::SetStartWithComputer(Some(Start::Hidden))]
        ));
        app.actions.clear();

        // Off keeps the tray out of reach: the row says the window opens.
        app.autostart = Some(State::On(Start::Hidden));
        app.settings.keep_playing_in_background = false;
        let painted = view_frame(&ctx, &mut app, vec![], crate::ui::settings::show);
        assert!(painted.iter().any(|(text, _)| {
            text.starts_with(&format!(
                "{starting_in_tray} needs Keep music playing when the window closes."
            ))
        }));

        app.autostart = Some(State::Unsupported);
        let painted = view_frame(&ctx, &mut app, vec![], crate::ui::settings::show);
        assert!(
            !painted.iter().any(|(text, _)| text == in_tray),
            "nothing to offer where nothing can be registered"
        );
    }

    /// Follow system offers a light and a dark theme, each listing only the
    /// palettes of its base; a fixed choice hides them (#619).
    #[test]
    fn follow_system_offers_a_light_and_a_dark_theme_of_their_own_base() {
        let (ctx, mut app) = accessible_app("theme-pair-picker");
        app.backend.shutdown();
        app.open(Page::Settings);
        ctx.data_mut(|data| {
            data.insert_temp(
                egui::Id::unique("settings-filter"),
                "Appearance".to_string(),
            )
        });
        let theme = |filename: &str, palette| crate::theme::CustomTheme {
            filename: filename.into(),
            palette,
        };
        app.custom_themes = crate::theme::Catalog::preview(
            vec![
                theme("Latte.json", crate::theme::Palette::light()),
                theme("Mocha.json", crate::theme::Palette::dark()),
            ],
            false,
        );
        for _ in 0..3 {
            view_frame(&ctx, &mut app, vec![], App::frame_ui);
        }
        let painted = view_frame(&ctx, &mut app, vec![], App::frame_ui);
        let title = sidebar_text(&painted, "Light mode theme");
        assert!(sidebar_text(&painted, "Dark mode theme").top() > title.top());
        // The picker beside the title shows RustiSpot's own Light.
        let picker = painted
            .iter()
            .find(|(text, rect)| {
                text == "Light" && (rect.center().y - title.center().y).abs() < 30.0
            })
            .map(|(_, rect)| rect.center())
            .expect("light mode picker");
        view_frame(
            &ctx,
            &mut app,
            pointer_click(picker, egui::PointerButton::Primary),
            App::frame_ui,
        );
        let painted = view_frame(&ctx, &mut app, vec![], App::frame_ui);
        assert!(
            painted.iter().all(|(text, _)| text != "Mocha"),
            "a dark palette is not offered for light mode"
        );
        let latte = sidebar_text(&painted, "Latte").center();
        view_frame(
            &ctx,
            &mut app,
            pointer_click(latte, egui::PointerButton::Primary),
            App::frame_ui,
        );
        assert_eq!(
            app.settings
                .theme_pair
                .filename(fastframe_theme::Base::Light),
            Some("Latte.json")
        );
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let id = accessible_node(&tree, "Light mode theme", egui::accesskit::Role::ComboBox);
        let node = &tree
            .nodes
            .iter()
            .find(|(node_id, _)| *node_id == id)
            .unwrap()
            .1;
        assert_eq!(node.value(), Some("Latte"), "read out as shown");

        app.apply(Action::SetTheme(crate::settings::ThemeChoice::Dark), &ctx);
        let painted = view_frame(&ctx, &mut app, vec![], App::frame_ui);
        assert!(
            painted.iter().all(|(text, _)| text != "Light mode theme"),
            "a fixed theme has no light and dark themes"
        );
    }

    #[test]
    fn themes_folder_button_is_visible_accessible_and_emits_an_action() {
        let (ctx, mut app) = accessible_app("themes-folder-button");
        app.backend.shutdown();
        ctx.data_mut(|data| {
            data.insert_temp(egui::Id::unique("settings-filter"), "Theme".to_string())
        });
        for _ in 0..3 {
            view_frame(&ctx, &mut app, vec![], crate::ui::settings::show);
        }
        let painted = view_frame(&ctx, &mut app, vec![], crate::ui::settings::show);
        let button = sidebar_text(&painted, "Open themes folder").center();
        view_frame(
            &ctx,
            &mut app,
            pointer_click(button, egui::PointerButton::Primary),
            crate::ui::settings::show,
        );
        assert!(matches!(app.actions.as_slice(), [Action::OpenThemesFolder]));
        app.actions.clear();
        app.open(Page::Settings);
        ctx.data_mut(|data| {
            data.insert_temp(egui::Id::unique("settings-filter"), "Theme".to_string())
        });
        accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        accessible_node(&tree, "Open themes folder", egui::accesskit::Role::Button);
        assert!(
            !app.dirs.config.join("themes").exists(),
            "drawing cannot open or create folders"
        );
    }

    /// The theme's buttons keep a gap below its menu rather than touching
    /// it.
    #[test]
    fn the_theme_buttons_keep_a_gap_below_the_theme_menu() {
        let (ctx, mut app) = accessible_app("theme-buttons-gap");
        app.backend.shutdown();
        app.open(Page::Settings);
        ctx.data_mut(|data| {
            data.insert_temp(egui::Id::unique("settings-filter"), "Theme".to_string())
        });
        accessible_frame(&ctx, &mut app, vec![]);
        accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let bounds = |label: &str, role| {
            let id = accessible_node(&tree, label, role);
            tree.nodes
                .iter()
                .find(|(node, _)| *node == id)
                .and_then(|(_, node)| node.bounds())
                .unwrap_or_else(|| panic!("{label} has bounds"))
        };
        let menu = bounds("Theme", egui::accesskit::Role::ComboBox);
        let folder = bounds("Open themes folder", egui::accesskit::Role::Button);
        assert!(
            folder.y0 - menu.y1 >= 5.5,
            "the menu ends at {} and the buttons start at {}",
            menu.y1,
            folder.y0
        );
    }

    /// The painted rect of a sidebar label, for pointer tests against the
    /// sidebar's private rows.
    fn sidebar_text(painted: &[(String, egui::Rect)], label: &str) -> egui::Rect {
        painted
            .iter()
            .find(|(text, _)| text == label)
            .map(|(_, rect)| *rect)
            .unwrap_or_else(|| panic!("missing sidebar text {label:?}"))
    }

    fn double_click(pos: egui::Pos2) -> [Vec<egui::Event>; 2] {
        [
            pointer_click(pos, egui::PointerButton::Primary),
            pointer_click(pos, egui::PointerButton::Primary),
        ]
    }

    fn played_contexts(app: &App) -> Vec<String> {
        app.actions
            .iter()
            .filter_map(|action| match action {
                Action::PlayContext { uri, .. } => Some(uri.clone()),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn search_top_result_opens_the_menu_for_its_item() {
        for kind in ["track", "artist", "album", "playlist", "show"] {
            let (ctx, mut app) = accessible_app(&format!("top-result-{kind}"));
            let (results, title, uri) = match kind {
                "track" => {
                    let item = track(0);
                    (
                        SearchResults {
                            tracks: Some(page(vec![item.clone()])),
                            ..Default::default()
                        },
                        item.name,
                        item.uri,
                    )
                }
                "artist" => {
                    let item = artist(0);
                    (
                        SearchResults {
                            artists: Some(page(vec![item.clone()])),
                            ..Default::default()
                        },
                        item.name,
                        item.uri,
                    )
                }
                "album" => {
                    let item = album(0);
                    (
                        SearchResults {
                            albums: Some(page(vec![item.clone()])),
                            ..Default::default()
                        },
                        item.name,
                        item.uri,
                    )
                }
                "playlist" => {
                    let item = playlist(0);
                    (
                        SearchResults {
                            playlists: Some(page(vec![item.clone()])),
                            ..Default::default()
                        },
                        item.name,
                        item.uri,
                    )
                }
                _ => {
                    let item = show(0);
                    (
                        SearchResults {
                            shows: Some(page(vec![item.clone()])),
                            ..Default::default()
                        },
                        item.name,
                        item.uri,
                    )
                }
            };
            app.search.results = Loadable::Loaded(results);
            app.saved.clear();
            search_frame(&ctx, &mut app, vec![]);
            let text = search_frame(&ctx, &mut app, vec![]);
            let pos = text
                .iter()
                .find(|(text, _)| text == &title)
                .expect("top result title")
                .1
                .center();
            app.actions.clear();
            search_frame(
                &ctx,
                &mut app,
                pointer_click(pos, egui::PointerButton::Secondary),
            );
            let text = search_frame(&ctx, &mut app, vec![]);
            assert!(
                app.actions.is_empty(),
                "right-clicking {kind} must not navigate or play"
            );
            let expected = match kind {
                "track" => &[
                    "Add to queue",
                    "Save to Liked Songs",
                    "Add to playlist",
                    "Go to song radio",
                    "Go to artist",
                    "Go to album",
                ][..],
                "artist" => &["Play", "Follow"][..],
                "album" => &[
                    "Play",
                    "Shuffle play",
                    "Add to queue",
                    "Add to Your Library",
                ][..],
                _ => &["Play", "Add to Your Library"][..],
            };
            for label in expected {
                assert!(
                    text.iter().any(|(text, _)| text == label),
                    "{kind} menu is missing {label}"
                );
            }
            let copy = text
                .iter()
                .find(|(text, _)| text == "Copy link")
                .unwrap_or_else(|| {
                    panic!("right-clicking the {kind} top result must open its menu")
                });
            search_frame(
                &ctx,
                &mut app,
                pointer_click(copy.1.center(), egui::PointerButton::Primary),
            );
            assert!(
                matches!(app.actions.as_slice(), [crate::model::Action::CopyLink(link)] if link == &uri)
            );
            app.backend.shutdown();
        }
    }

    #[test]
    fn song_menu_copies_the_title_and_artists_from_a_submenu() {
        let (ctx, mut app) = accessible_app("song-menu-copy-details");
        let mut item = track(0);
        item.artists = vec![
            ArtistRef {
                id: Some("first".into()),
                name: "Ween".into(),
                uri: Some("spotify:artist:first".into()),
            },
            ArtistRef {
                id: None,
                name: "Guest".into(),
                uri: None,
            },
        ];
        let title = item.name.clone();
        app.search.results = Loadable::Loaded(SearchResults {
            tracks: Some(page(vec![item])),
            ..Default::default()
        });
        for (label, expected) in [
            ("Song title", title.clone()),
            ("Artist", "Ween, Guest".to_string()),
            ("Artist and song title", format!("Ween, Guest - {title}")),
        ] {
            search_frame(&ctx, &mut app, vec![]);
            let text = search_frame(&ctx, &mut app, vec![]);
            let pos = text
                .iter()
                .find(|(text, _)| text == &title)
                .expect("top result title")
                .1
                .center();
            search_frame(
                &ctx,
                &mut app,
                pointer_click(pos, egui::PointerButton::Secondary),
            );
            let text = search_frame(&ctx, &mut app, vec![]);
            assert!(
                !text.iter().any(|(text, _)| text == "Song title"),
                "the copy entries stay inside the submenu"
            );
            let details = text
                .iter()
                .find(|(text, _)| text == "Copy details")
                .expect("the song menu offers Copy details")
                .1
                .center();
            search_frame(
                &ctx,
                &mut app,
                pointer_click(details, egui::PointerButton::Primary),
            );
            search_frame(&ctx, &mut app, vec![]);
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1280.0, 2200.0),
                    )),
                    ..Default::default()
                },
                |ui| crate::ui::search::show(&mut app, ui),
            );
            // A cover may arrive in this very frame.
            output.textures_delta.clear();
            let text = menu_text(&output);
            let tree = output.platform_output.accesskit_update.unwrap();
            // A menu item spans its menu, so its width is the menu's.
            let width = tree
                .nodes
                .iter()
                .find(|(_, node)| {
                    // A fastframe-ui menu row.
                    node.role() == egui::accesskit::Role::MenuItem
                        && node.label() == Some("Song title")
                })
                .and_then(|(_, node)| node.bounds())
                .expect("the submenu's first entry")
                .width();
            assert!(width <= 300.0, "the submenu is {width} points wide");
            let entry = text
                .iter()
                .rev()
                .find(|(text, _)| text == label)
                .unwrap_or_else(|| panic!("Copy details is missing {label}"))
                .1
                .center();
            app.actions.clear();
            search_frame(
                &ctx,
                &mut app,
                pointer_click(entry, egui::PointerButton::Primary),
            );
            assert!(
                matches!(app.actions.as_slice(), [Action::CopyText(text)] if text == &expected),
                "{label}: {:?}",
                app.actions
            );
        }
        app.backend.shutdown();
    }

    /// A local file's title comes from its URI and can be empty, so each
    /// entry needs only what it copies.
    #[test]
    fn copy_details_offers_only_what_the_song_has() {
        for (case, title, artist, offered) in [
            ("no-title", "", "Ween", &["Artist"][..]),
            ("no-artist", "Mutilated Lips", "", &["Song title"][..]),
            ("neither", "", "", &[][..]),
        ] {
            let (ctx, mut app) = accessible_app(&format!("song-menu-copy-{case}"));
            let mut song = track(0);
            song.name = title.into();
            song.artists = (!artist.is_empty())
                .then(|| ArtistRef {
                    name: artist.into(),
                    ..Default::default()
                })
                .into_iter()
                .collect();
            let song = PlayableItem::Track(song);
            let draw = |app: &mut App, events| {
                let mut output = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(1280.0, 800.0),
                        )),
                        events,
                        ..Default::default()
                    },
                    |ui| {
                        crate::ui::widgets::open_menu(ui, |ui| {
                            crate::ui::widgets::item_menu(ui, app, &song, None, None)
                        });
                    },
                );
                output.textures_delta.clear();
                menu_text(&output)
            };
            draw(&mut app, vec![]);
            let text = draw(&mut app, vec![]);
            let details = text.iter().find(|(text, _)| text == "Copy details");
            let Some((_, details)) = details else {
                assert!(offered.is_empty(), "{case}: Copy details is missing");
                app.backend.shutdown();
                continue;
            };
            assert!(
                !offered.is_empty(),
                "{case}: Copy details has nothing to copy"
            );
            draw(
                &mut app,
                pointer_click(details.center(), egui::PointerButton::Primary),
            );
            draw(&mut app, vec![]);
            let text = draw(&mut app, vec![]);
            for label in ["Song title", "Artist", "Artist and song title"] {
                assert_eq!(
                    text.iter().any(|(text, _)| text == label),
                    offered.contains(&label),
                    "{case}: {label}"
                );
            }
            let entry = text
                .iter()
                .find(|(text, _)| text == offered[0])
                .expect("the submenu's entry")
                .1
                .center();
            app.actions.clear();
            draw(&mut app, pointer_click(entry, egui::PointerButton::Primary));
            let expected = if title.is_empty() { artist } else { title };
            assert!(
                matches!(app.actions.as_slice(), [Action::CopyText(text)] if text == expected),
                "{case}: {:?}",
                app.actions
            );
            app.backend.shutdown();
        }
    }

    #[test]
    fn song_top_result_artist_name_opens_the_available_profile_or_the_album() {
        for artist_id in [Some("ween"), None] {
            let (ctx, mut app) = accessible_app("top-result-song-artist");
            let mut item = track(0);
            let album_id = item.album.as_ref().unwrap().id.clone();
            item.artists = vec![ArtistRef {
                id: artist_id.map(str::to_string),
                name: "Ween".into(),
                uri: artist_id.map(|id| format!("spotify:artist:{id}")),
            }];
            app.search.results = Loadable::Loaded(SearchResults {
                tracks: Some(page(vec![item])),
                ..Default::default()
            });
            search_frame(&ctx, &mut app, vec![]);
            let text = search_frame(&ctx, &mut app, vec![]);
            let songs_left = text
                .iter()
                .filter(|(text, _)| text == "Songs")
                .max_by(|(_, left), (_, right)| left.left().total_cmp(&right.left()))
                .expect("songs heading")
                .1
                .left();
            let artist = text
                .iter()
                .find(|(text, rect)| text == "Ween" && rect.left() < songs_left)
                .expect("top result artist name");
            app.actions.clear();
            search_frame(
                &ctx,
                &mut app,
                pointer_click(
                    egui::pos2(artist.1.right() - 4.0, artist.1.center().y),
                    egui::PointerButton::Primary,
                ),
            );
            if artist_id.is_some() {
                assert!(
                    matches!(app.actions.as_slice(), [Action::Open(Page::Artist(id))] if id == "ween")
                );
            } else {
                assert!(
                    matches!(app.actions.as_slice(), [Action::Open(Page::Album(id))] if id == &album_id)
                );
            }
            app.backend.shutdown();
        }
    }

    fn check_card_menu(
        app: &mut App,
        ctx: &egui::Context,
        view: fn(&mut App, &mut egui::Ui),
        section: &str,
        title: &str,
        uri: &str,
        labels: &[&str],
    ) {
        view_frame(ctx, app, vec![], view);
        let text = view_frame(ctx, app, vec![], view);
        let below = text
            .iter()
            .find(|(text, _)| text == section)
            .unwrap()
            .1
            .bottom();
        let pos = text
            .iter()
            .find(|(text, rect)| text == title && rect.top() >= below)
            .unwrap_or_else(|| panic!("{title} in {section}"))
            .1
            .center();
        let earlier_card = text
            .iter()
            .find(|(_, rect)| (rect.center().y - pos.y).abs() < 1.0 && rect.center().x < pos.x)
            .map(|(_, rect)| rect.center());
        app.actions.clear();
        view_frame(
            ctx,
            app,
            pointer_click(pos, egui::PointerButton::Secondary),
            view,
        );
        // A hovered Play button must not change which item owns the open menu.
        if let Some(pos) = earlier_card {
            view_frame(ctx, app, vec![egui::Event::PointerMoved(pos)], view);
        }
        let text = view_frame(ctx, app, vec![], view);
        // Drawing may request page metadata, independently of the menu gesture.
        app.actions
            .retain(|action| !matches!(action, Action::RequestPlayCounts(_)));
        assert!(
            app.actions.is_empty(),
            "right-click must not navigate or play"
        );
        for label in labels {
            assert!(
                text.iter().any(|(text, _)| text == label),
                "{section}: missing {label}"
            );
        }
        let copy = text
            .iter()
            .find(|(text, _)| text == "Copy link")
            .unwrap_or_else(|| panic!("{section}: no menu for {title}"));
        view_frame(
            ctx,
            app,
            pointer_click(copy.1.center(), egui::PointerButton::Primary),
            view,
        );
        app.actions
            .retain(|action| !matches!(action, Action::RequestPlayCounts(_)));
        assert!(matches!(app.actions.as_slice(), [Action::CopyLink(link)] if link == uri));
    }

    #[test]
    fn library_and_discography_cards_open_their_own_menus() {
        for (page, section, title, uri, labels) in [
            (
                Page::Albums,
                "Albums",
                album(1).name,
                album(1).uri,
                vec!["Add to queue", "Shuffle play"],
            ),
            (
                Page::Artists,
                "Artists",
                artist(1).name,
                artist(1).uri,
                vec!["Follow"],
            ),
            (
                Page::Podcasts,
                "Podcasts",
                show(1).name,
                show(1).uri,
                vec!["Add to Your Library"],
            ),
            (
                Page::Artist("art0".into()),
                "Discography",
                album(1).name,
                album(1).uri,
                vec!["Add to queue", "Shuffle play"],
            ),
            (
                Page::Artist("art0".into()),
                "Fans also like",
                artist(2).name,
                artist(2).uri,
                vec!["Follow"],
            ),
        ] {
            let (ctx, mut app) = accessible_app(&format!("library-card-{section}"));
            app.open(page);
            fn view(app: &mut App, ui: &mut egui::Ui) {
                if let Page::Artist(id) = app.page().clone() {
                    crate::ui::artist::show(app, ui, &id);
                } else {
                    crate::ui::library::show(app, ui, app.page().clone());
                }
            }
            check_card_menu(&mut app, &ctx, view, section, &title, &uri, &labels);
            app.backend.shutdown();
        }
    }

    #[test]
    fn a_search_result_song_plays_on_its_own_not_the_other_results() {
        use egui::accesskit::{Action as AccessibleAction, Role};
        let (ctx, mut app) = accessible_app("search-song-plays-alone");
        app.open(Page::Search);
        app.search.filter = SearchFilter::Songs;
        let Loadable::Loaded(results) = &app.search.results else {
            panic!("demo search results");
        };
        let songs = results.tracks.as_ref().expect("demo songs").items.clone();
        assert!(songs.len() > 2, "the demo needs several results");
        let chosen = PlayableItem::Track(songs[1].clone());
        let label = format!("Play {}, {}", chosen.name(), chosen.subtitle());
        // Only the search view: its actions stay queued instead of being applied.
        let render = |app: &mut App, events| {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1280.0, 2200.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ui| crate::ui::search::show(app, ui),
            );
            output.textures_delta.clear();
            output
                .platform_output
                .accesskit_update
                .expect("screen-reader tree")
        };
        render(&mut app, vec![]);
        let tree = render(&mut app, vec![]);
        let row = accessible_node(&tree, &label, Role::Button);
        app.actions.clear();
        render(
            &mut app,
            vec![accessible_action(row, AccessibleAction::Click, None)],
        );
        let played = app.actions.iter().find_map(|action| match action {
            crate::model::Action::PlayFromRow {
                context: RowContext::Uris(uris),
                uri,
                ..
            } => Some((uris.to_vec(), uri.clone())),
            _ => None,
        });
        assert_eq!(
            played,
            Some((vec![chosen.uri().to_string()], chosen.uri().to_string())),
            "a search result is not a queue of the other results"
        );
        app.backend.shutdown();
    }

    #[test]
    fn search_shelves_and_filtered_grids_open_item_menus() {
        for (filter, title, uri, labels) in [
            (
                SearchFilter::Artists,
                artist(1).name,
                artist(1).uri,
                vec!["Follow"],
            ),
            (
                SearchFilter::Albums,
                album(0).name,
                album(0).uri,
                vec!["Add to queue", "Add to Your Library"],
            ),
            (
                SearchFilter::Playlists,
                playlist(1).name,
                playlist(1).uri,
                vec!["Edit details", "Delete"],
            ),
            (
                SearchFilter::Podcasts,
                show(0).name,
                show(0).uri,
                vec!["Add to Your Library"],
            ),
        ] {
            for selected in [SearchFilter::All, filter] {
                let (ctx, mut app) =
                    accessible_app(&format!("search-card-{selected:?}-{filter:?}"));
                app.saved.clear();
                app.search.filter = selected;
                // Keep matching artist subtitles in song rows out of the card lookup.
                if let Loadable::Loaded(results) = &mut app.search.results {
                    results.tracks = None;
                    results.episodes = None;
                }
                let section = if selected == SearchFilter::All {
                    filter.label(crate::i18n::Locale::English)
                } else {
                    "All".into()
                };
                check_card_menu(
                    &mut app,
                    &ctx,
                    crate::ui::search::show,
                    &section,
                    &title,
                    &uri,
                    &labels,
                );
                app.backend.shutdown();
            }
        }
    }

    #[test]
    fn home_json_hides_only_the_chosen_recommendation_shelves() {
        let (ctx, mut app) = accessible_app("home-json-visibility");
        let view = crate::ui::home::show;
        for (made_for_you, recommendations) in
            [(true, true), (false, true), (true, false), (false, false)]
        {
            app.settings.home = serde_json::from_str(&format!(
                r#"{{"made_for_you":{{"visible":{made_for_you}}},"recommendations":{{"visible":{recommendations}}}}}"#
            )).unwrap();
            let size = egui::vec2(1280.0, 3200.0);
            view_frame_sized(&ctx, &mut app, vec![], view, size);
            let text = view_frame_sized(&ctx, &mut app, vec![], view, size);
            for (label, expected) in [
                ("Made for you", made_for_you),
                ("Your top mixes", made_for_you),
                ("New releases", true),
                ("Recommended for you", recommendations),
                ("Liked Songs", true),
                ("Recently played", true),
                ("Your top artists", true),
                ("Your top songs", true),
            ] {
                assert_eq!(
                    text.iter().any(|(text, _)| text == label),
                    expected,
                    "{label}, made_for_you={made_for_you}, recommendations={recommendations}"
                );
            }
        }
        app.backend.shutdown();
    }

    /// #907: the New releases page lists the releases' songs, newest
    /// release first, under a Play button.
    #[test]
    fn the_new_releases_page_lists_the_songs_of_the_releases() {
        let (ctx, mut app) = accessible_app("new-releases-page");
        let view = crate::ui::new_releases::page;
        view_frame(&ctx, &mut app, vec![], view);
        let text = view_frame(&ctx, &mut app, vec![], view);
        let first = app.home.new_release_tracks.get().unwrap()[0].clone();
        assert_eq!(
            first.album.as_ref().map(|album| album.uri.as_str()),
            app.home
                .new_releases
                .get()
                .unwrap()
                .first()
                .map(|album| album.uri.as_str())
        );
        for label in ["New releases", first.name.as_str()] {
            assert!(
                text.iter().any(|(text, _)| text == label),
                "{label} missing from {:?}",
                text.iter().map(|(text, _)| text).collect::<Vec<_>>()
            );
        }
        app.backend.shutdown();
    }

    #[test]
    fn home_cards_open_item_menus() {
        for (section, title, uri, labels) in [
            (
                crate::util::greeting(crate::i18n::Locale::English),
                playlist(1).name,
                playlist(1).uri,
                vec!["Edit details", "Delete"],
            ),
            (
                crate::util::greeting(crate::i18n::Locale::English),
                playlist(0).name,
                playlist(0).uri,
                vec!["Remove from Your Library"],
            ),
            (
                "Made for you".into(),
                playlist(0).name,
                playlist(0).uri,
                vec!["Remove from Your Library"],
            ),
            (
                "Recently played".into(),
                track(5).name,
                track(5).uri,
                vec!["Add to queue", "Add to playlist", "Go to song radio"],
            ),
            (
                "Your top artists".into(),
                artist(1).name,
                artist(1).uri,
                vec!["Follow"],
            ),
        ] {
            let (ctx, mut app) = accessible_app(&format!("home-card-{section}-{title}"));
            check_card_menu(
                &mut app,
                &ctx,
                crate::ui::home::show,
                &section,
                &title,
                &uri,
                &labels,
            );
            app.backend.shutdown();
        }
    }

    #[test]
    fn home_liked_songs_tile_keeps_its_primary_click_only() {
        let (ctx, mut app) = accessible_app("home-liked-tile");
        let view = crate::ui::home::show;
        view_frame(&ctx, &mut app, vec![], view);
        let text = view_frame(&ctx, &mut app, vec![], view);
        let pos = text
            .iter()
            .find(|(text, _)| text == "Liked Songs")
            .unwrap()
            .1
            .center();
        app.actions.clear();
        view_frame(
            &ctx,
            &mut app,
            pointer_click(pos, egui::PointerButton::Secondary),
            view,
        );
        let text = view_frame(&ctx, &mut app, vec![], view);
        assert!(app.actions.is_empty());
        assert!(!text.iter().any(|(text, _)| text == "Copy link"));
        view_frame(
            &ctx,
            &mut app,
            pointer_click(pos, egui::PointerButton::Primary),
            view,
        );
        assert!(matches!(
            app.actions.as_slice(),
            [Action::Open(Page::LikedSongs)]
        ));
        app.backend.shutdown();
    }

    fn frame_events(ctx: &egui::Context, app: &mut App, events: Vec<egui::Event>) {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1280.0, 800.0),
            )),
            events,
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| {
            app.frame_ui(ui);
        });
        output.textures_delta.clear();
    }

    /// The rolled-up player keeps the real analyser, its repaint cadence,
    /// and its local-audio-only behaviour inside the skin's tiny display.
    #[cfg(feature = "demo")]
    #[test]
    fn the_collapsed_winamp_visualizer_draws_and_repaints_only_while_moving() {
        use crate::settings::VisMode;
        let (ctx, mut app) = accessible_app("winamp-shade-vis");
        app.backend.set_offline(true);
        apply_flags(&mut app, None, Some("winamp-bars,shade"));
        let mut frame = 0;
        let mut draw = |app: &mut App| {
            frame += 1;
            let mut output = ctx.run_ui(
                egui::RawInput {
                    time: Some(f64::from(frame) / 60.0),
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(550.0, 28.0),
                    )),
                    ..Default::default()
                },
                |ui| crate::ui::winamp::show(app, ui),
            );
            output.textures_delta.clear();
            output
        };
        let display = egui::Rect::from_min_size(egui::pos2(158.0, 10.0), egui::vec2(76.0, 10.0));
        let pixels = |output: &egui::FullOutput| {
            output
                .shapes
                .iter()
                .filter_map(|shape| match &shape.shape {
                    egui::Shape::Rect(rect)
                        if display.contains_rect(rect.rect) && rect.rect != display =>
                    {
                        Some(rect.rect)
                    }
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        let wants_frames = |output: &egui::FullOutput| {
            output.viewport_output[&egui::ViewportId::ROOT].repaint_delay
                < std::time::Duration::from_millis(100)
        };
        draw(&mut app);
        let bars = draw(&mut app);
        assert!(!pixels(&bars).is_empty(), "local sound draws compact bars");
        assert!(
            wants_frames(&bars),
            "shade mode must keep the animation cadence"
        );
        assert!(!app.winamp.analyser.settled());

        // A loading/live item can have no seek duration. That early return
        // must still report that the visualiser is moving.
        app.local.track.as_mut().unwrap().duration_ms = 0;
        assert!(wants_frames(&draw(&mut app)));

        app.settings.vis = VisMode::Scope;
        let wave = draw(&mut app);
        assert_ne!(pixels(&wave), pixels(&bars));
        assert!(wants_frames(&wave));
        assert!(
            pixels(&wave)
                .iter()
                .any(|rect| rect.top() != pixels(&wave)[0].top())
        );

        app.local.playback = crate::player::Playback::Paused;
        draw(&mut app);
        let paused = draw(&mut app);
        let flat = pixels(&paused);
        assert!(!flat.is_empty());
        assert!(flat.iter().all(|rect| rect.top() == flat[0].top()));
        assert!(
            !wants_frames(&paused),
            "a paused scope needs no animation frames"
        );

        app.settings.vis = VisMode::Off;
        draw(&mut app);
        let off = draw(&mut app);
        assert!(pixels(&off).is_empty());
        assert!(!wants_frames(&off));

        // A remote device must not display the old samples left in the tap.
        app.local = Default::default();
        assert!(app.now_playing().is_some_and(|now| !now.local));
        app.settings.vis = VisMode::Bars;
        app.winamp.analyser.reset();
        draw(&mut app);
        let remote = draw(&mut app);
        assert!(pixels(&remote).is_empty());
        assert!(!wants_frames(&remote));
        app.backend.shutdown();
    }

    /// A click on the collapsed visualiser changes nothing: the mode is
    /// chosen in Settings or the V menu.
    #[cfg(feature = "demo")]
    #[test]
    fn clicking_the_collapsed_visualizer_changes_nothing() {
        use crate::settings::VisMode;
        let (ctx, mut app) = accessible_app("winamp-shade-vis-click");
        app.backend.set_offline(true);
        apply_flags(&mut app, None, Some("winamp-bars,shade"));
        let draw = |app: &mut App, events: Vec<egui::Event>| {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        crate::ui::winamp::initial_size(&app.settings, &app.winamp.skin),
                    )),
                    events,
                    ..Default::default()
                },
                |ui| crate::ui::winamp::show(app, ui),
            );
            output.textures_delta.clear();
        };
        // The hit target scales with the skin, and remains active when off.
        for scale in 1..=4 {
            app.settings.skin_scale = Some(scale);
            for mode in [VisMode::Bars, VisMode::Scope, VisMode::Off] {
                app.settings.vis = mode;
                draw(&mut app, Vec::new());
                draw(&mut app, Vec::new());
                app.actions.clear();
                let at = egui::pos2(98.0, 7.0) * f32::from(scale);
                draw(&mut app, pointer_click(at, egui::PointerButton::Primary));
                assert!(app.actions.is_empty(), "{:?}", app.actions);
                assert_eq!(app.settings.vis, mode);
                assert!(app.settings.winamp_shaded);
                assert!(!app.winamp.time_remaining);
            }
        }
        app.backend.shutdown();
    }

    /// A click just past the end of the mini player's volume bar is near
    /// the balance slider, which egui would hand it to, but it leaves the
    /// balance alone; a click on the balance slider's own track still moves
    /// it (#804).
    #[cfg(feature = "demo")]
    #[test]
    fn a_click_beside_the_balance_slider_leaves_the_balance_centred() {
        let (ctx, mut app) = accessible_app("winamp-balance-halo");
        app.backend.set_offline(true);
        apply_flags(&mut app, None, Some("winamp"));
        let draw = |app: &mut App, events: Vec<egui::Event>| {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(550.0, 232.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ui| app.frame_ui(ui),
            );
            output.textures_delta.clear();
        };
        draw(&mut app, Vec::new());
        draw(&mut app, Vec::new());
        // Two points per skin pixel. The volume bar ends at x 175 and the
        // balance slider starts at 177, both centred on y 63.5.
        let y = 63.5 * 2.0;
        for x in [175.6, 176.4, 176.9] {
            draw(
                &mut app,
                pointer_click(egui::pos2(x * 2.0, y), egui::PointerButton::Primary),
            );
            draw(&mut app, Vec::new());
            assert_eq!(app.settings.balance, 0.0, "a click at x {x}");
        }
        // Just outside the slider, above and below.
        for dy in [-8.0, 8.0] {
            draw(
                &mut app,
                pointer_click(
                    egui::pos2(200.0 * 2.0, y + dy * 2.0),
                    egui::PointerButton::Primary,
                ),
            );
            draw(&mut app, Vec::new());
            assert_eq!(app.settings.balance, 0.0, "a click {dy} skin pixels off");
        }
        // The right end of the balance track.
        draw(
            &mut app,
            pointer_click(egui::pos2(214.0 * 2.0, y), egui::PointerButton::Primary),
        );
        draw(&mut app, Vec::new());
        assert_eq!(app.settings.balance, 1.0);
        app.backend.shutdown();
    }

    /// Every line of the sign-in card is drawn whole, without a scroll bar,
    /// in each state at the smallest main window and a usual one (#782).
    #[test]
    fn the_sign_in_card_fits_what_it_shows_without_scrolling() {
        let (ctx, mut app) = accessible_app("sign-in-card");
        app.backend.set_offline(true);
        let states = [
            AuthStatus::SignedOut,
            AuthStatus::WaitingForBrowser {
                url: "https://accounts.spotify.com/authorize".into(),
            },
            AuthStatus::Connecting,
            // The longest explanations, beside the setup steps.
            AuthStatus::Refused(crate::backend::SignInProblem::SharedRetired),
            AuthStatus::Refused(crate::backend::SignInProblem::AccountNotAllowed),
            AuthStatus::Refused(crate::backend::SignInProblem::MalformedClientId),
        ];
        for size in [
            egui::vec2(
                crate::window::MAIN_MIN_SIZE[0],
                crate::window::MAIN_MIN_SIZE[1],
            ),
            egui::vec2(1280.0, 800.0),
        ] {
            let draw = |app: &mut App, events: Vec<egui::Event>| {
                let mut events = Some(events);
                let mut output = None;
                for _ in 0..6 {
                    let mut frame = ctx.run_ui(
                        egui::RawInput {
                            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                            events: events.take().unwrap_or_default(),
                            ..Default::default()
                        },
                        |ui| app.frame_ui(ui),
                    );
                    frame.textures_delta.clear();
                    output = Some(frame);
                }
                output.unwrap()
            };
            // The card's title, and that no text in the card is cut off.
            let title = |output: &egui::FullOutput, state: &AuthStatus| {
                let mut title = None;
                for clipped in &output.shapes {
                    if let egui::epaint::Shape::Text(text) = &clipped.shape {
                        let rect = text.galley.rect.translate(text.pos.to_vec2());
                        assert!(
                            clipped.clip_rect.expand(0.5).contains_rect(rect),
                            "{:?} is cut off at {size:?} in {state:?}",
                            text.galley.job.text
                        );
                        if text.galley.job.text == "RustiSpot" {
                            title = Some(rect);
                        }
                    }
                }
                title.unwrap_or_else(|| panic!("the card was drawn in {state:?}"))
            };
            for state in &states {
                app.auth = state.clone();
                app.user = None;
                let before = title(&draw(&mut app, Vec::new()), state);
                // A card with nothing hidden has nothing to scroll, and so
                // shows no scroll bar.
                let wheel = vec![
                    egui::Event::PointerMoved(before.center()),
                    egui::Event::MouseWheel {
                        unit: egui::MouseWheelUnit::Point,
                        delta: egui::vec2(0.0, -400.0),
                        modifiers: egui::Modifiers::NONE,
                        phase: egui::TouchPhase::Move,
                        source: egui::MouseWheelSource::Unknown,
                    },
                ];
                draw(&mut app, wheel);
                let after = title(&draw(&mut app, Vec::new()), state);
                assert_eq!(before, after, "the card scrolled at {size:?} in {state:?}");
                // Back to the top for the next state.
                let wheel = vec![egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: egui::vec2(0.0, 400.0),
                    modifiers: egui::Modifiers::NONE,
                    phase: egui::TouchPhase::Move,
                    source: egui::MouseWheelSource::Unknown,
                }];
                draw(&mut app, wheel);
                draw(&mut app, Vec::new());
            }
        }
        app.backend.shutdown();
    }

    /// A toast is wide enough to avoid wrapping every word.
    #[test]
    fn a_toast_is_wide_enough_to_read() {
        let root =
            std::env::temp_dir().join(format!("rustispot-toast-test-{}", std::process::id()));
        let dirs = AppDirs {
            config: root.join("config"),
            state: root.join("state"),
            cache: root.join("cache"),
        };
        let ctx = egui::Context::default();
        let waker = crate::backend::Waker::default();
        waker.attach(&ctx);
        let mut app = App::new(
            &waker,
            dirs,
            Settings::default(),
            AppOptions {
                media_controls: false,
                restore_sign_in: false,
                tray: false,
                autostart: false,
            },
        );
        app.attach(&ctx);
        populate(&mut app);
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1280.0, 800.0),
            )),
            ..Default::default()
        };
        // A short toast first: the toasts area remembers its size, and a
        // long toast used to inherit the narrow width and wrap inside it.
        app.toast("Saved");
        for _ in 0..2 {
            frame(&ctx, &mut app);
        }
        app.toasts.clear();
        app.toast("Wish You Were Here added to queue");
        // Two frames: an area sizes itself on its first one.
        let mut first = ctx.run_ui(input.clone(), |ui| app.frame_ui(ui));
        first.textures_delta.clear();
        let mut output = ctx.run_ui(input, |ui| app.frame_ui(ui));
        output.textures_delta.clear();

        fn widest_toast_text(shape: &egui::epaint::Shape) -> Option<f32> {
            match shape {
                egui::epaint::Shape::Text(text)
                    if text.galley.job.text.contains("Wish You Were Here") =>
                {
                    Some(text.galley.rect.width())
                }
                egui::epaint::Shape::Vec(shapes) => {
                    shapes.iter().filter_map(widest_toast_text).next()
                }
                _ => None,
            }
        }
        let width = output
            .shapes
            .iter()
            .filter_map(|clipped| widest_toast_text(&clipped.shape))
            .next()
            .expect("the toast's text is painted");
        assert!(
            width > 150.0,
            "one word per line again: the toast text is only {width}px wide"
        );
        app.backend.shutdown();
    }

    /// The shortcuts are longer than a small window is tall, so the
    /// dialog scrolls them rather than running off the bottom with the
    /// Done button somewhere past the edge of the screen.
    #[test]
    fn the_shortcuts_dialog_fits_a_small_window() {
        let root =
            std::env::temp_dir().join(format!("rustispot-shortcuts-test-{}", std::process::id()));
        let dirs = AppDirs {
            config: root.join("config"),
            state: root.join("state"),
            cache: root.join("cache"),
        };
        let ctx = egui::Context::default();
        let waker = crate::backend::Waker::default();
        waker.attach(&ctx);
        let mut app = App::new(
            &waker,
            dirs,
            Settings::default(),
            AppOptions {
                media_controls: false,
                restore_sign_in: false,
                tray: false,
                autostart: false,
            },
        );
        app.attach(&ctx);
        populate(&mut app);
        app.dialog = Some(Dialog::Shortcuts);

        let height = 420.0;
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(900.0, height),
            )),
            ..Default::default()
        };
        // Two frames: the dialog sizes itself on the first.
        let mut first = ctx.run_ui(input.clone(), |ui| app.frame_ui(ui));
        first.textures_delta.clear();
        let mut output = ctx.run_ui(input, |ui| app.frame_ui(ui));
        output.textures_delta.clear();

        let dialog = app.dialog_rect.expect("the dialog drew itself");
        let bottom = dialog.max.y;
        assert!(
            bottom <= height + 1.0,
            "the dialog runs {} pixels past the bottom of a {height}-tall window",
            bottom - height
        );
        app.backend.shutdown();
    }

    /// Playlist forms stay sized to their content even on a tall window.
    #[test]
    fn playlist_dialogs_stay_compact_on_tall_windows() {
        for light in [false, true] {
            for size in [egui::vec2(1280.0, 800.0), egui::vec2(720.0, 1600.0)] {
                for edit in [false, true] {
                    for busy in [false, true] {
                        let (ctx, mut app) = accessible_app("compact-playlist-dialog");
                        app.settings.theme = if light {
                            crate::settings::ThemeChoice::Light
                        } else {
                            crate::settings::ThemeChoice::Dark
                        };
                        app.actions.push(Action::SettingsChanged);
                        app.playlist_busy = busy;
                        let input = egui::RawInput {
                            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                            ..Default::default()
                        };
                        // The same modal area has already shown a longer dialog.
                        app.dialog = Some(Dialog::Shortcuts);
                        for _ in 0..3 {
                            let mut output = ctx.run_ui(input.clone(), |ui| app.frame_ui(ui));
                            output.textures_delta.clear();
                        }
                        app.dialog = None;
                        let mut output = ctx.run_ui(input.clone(), |ui| app.frame_ui(ui));
                        output.textures_delta.clear();
                        app.dialog = Some(if edit {
                            Dialog::EditPlaylist {
                                id: "pl1".into(),
                                name: "Long Way Home".into(),
                                description: "Songs for the road".into(),
                                public: Some(false),
                                cover: Default::default(),
                            }
                        } else {
                            Dialog::CreatePlaylist {
                                name: "Peak Masculinity".into(),
                                public: false,
                                add_uris: vec!["spotify:track:trk1".into()],
                            }
                        });
                        for _ in 0..3 {
                            let mut output = ctx.run_ui(input.clone(), |ui| app.frame_ui(ui));
                            output.textures_delta.clear();
                        }
                        let dialog = app.dialog_rect.expect("playlist dialog");
                        let limit = if edit { 600.0 } else { 360.0 };
                        assert!(
                            dialog.height() <= limit,
                            "edit={edit}, busy={busy}, light={light}, size={size:?}: {dialog:?}"
                        );
                        assert!(dialog.top() >= 0.0 && dialog.bottom() <= size.y);
                        app.backend.shutdown();
                    }
                }
            }
        }
    }

    /// Rule: the interface zoom control puts minus on the left and plus
    /// on the right. The setting row's control is right-to-left, which
    /// used to reverse the two buttons.
    #[test]
    fn interface_zoom_puts_minus_on_the_left() {
        let root =
            std::env::temp_dir().join(format!("rustispot-zoom-order-test-{}", std::process::id()));
        let dirs = AppDirs {
            config: root.join("config"),
            state: root.join("state"),
            cache: root.join("cache"),
        };
        let ctx = egui::Context::default();
        let waker = crate::backend::Waker::default();
        waker.attach(&ctx);
        let mut app = App::new(
            &waker,
            dirs,
            Settings::default(),
            AppOptions {
                media_controls: false,
                restore_sign_in: false,
                tray: false,
                autostart: false,
            },
        );
        app.attach(&ctx);
        populate(&mut app);
        app.settings.zoom = 1.0;
        app.open(Page::Settings);

        let mut placed: Vec<(String, f32, f32)> = Vec::new();
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1280.0, 6000.0),
            )),
            ..Default::default()
        };
        for _ in 0..2 {
            placed.clear();
            let mut output = ctx.run_ui(input.clone(), |ui| app.frame_ui(ui));
            output.textures_delta.clear();
            fn walk(shape: &egui::epaint::Shape, placed: &mut Vec<(String, f32, f32)>) {
                match shape {
                    egui::epaint::Shape::Text(text) => {
                        placed.push((text.galley.job.text.clone(), text.pos.x, text.pos.y))
                    }
                    egui::epaint::Shape::Vec(shapes) => {
                        shapes.iter().for_each(|shape| walk(shape, placed))
                    }
                    _ => {}
                }
            }
            for clipped in &output.shapes {
                walk(&clipped.shape, &mut placed);
            }
        }
        let percent = placed
            .iter()
            .find(|(text, _, _)| text == "100%")
            .unwrap_or_else(|| panic!("the zoom percent was never drawn: {placed:?}"));
        let on_row = |label: &str| -> f32 {
            placed
                .iter()
                .filter(|(text, _, y)| text == label && (y - percent.2).abs() < 8.0)
                .min_by(|a, b| (a.1 - percent.1).abs().total_cmp(&(b.1 - percent.1).abs()))
                .unwrap_or_else(|| panic!("{label} was never drawn next to 100%: {placed:?}"))
                .1
        };
        let minus = on_row("-");
        let plus = on_row("+");
        assert!(
            minus < percent.1 && percent.1 < plus,
            "zoom control should read minus, percent, plus; got - at {minus}, 100% at {}, + at {plus}",
            percent.1
        );
        app.backend.shutdown();
        let _ = std::fs::remove_dir_all(root);
    }

    /// The frame rate is a dial with detents: it stops at the rates
    /// worth having, names the one it is on, and moving it one notch
    /// lands on the next of them rather than somewhere in between.
    #[cfg(feature = "milkdrop")]
    #[test]
    fn the_frame_rate_dial_steps_between_its_stops() {
        let root =
            std::env::temp_dir().join(format!("rustispot-fps-dial-test-{}", std::process::id()));
        let dirs = AppDirs {
            config: root.join("config"),
            state: root.join("state"),
            cache: root.join("cache"),
        };
        let ctx = egui::Context::default();
        let waker = crate::backend::Waker::default();
        waker.attach(&ctx);
        let mut app = App::new(
            &waker,
            dirs,
            Settings::default(),
            AppOptions {
                media_controls: false,
                restore_sign_in: false,
                tray: false,
                autostart: false,
            },
        );
        app.attach(&ctx);
        populate(&mut app);
        app.settings.milkdrop_screen_hz = 144;
        app.settings.milkdrop_fps = 60;
        // The main window's screen is not MilkDrop's: its dial keeps
        // the rate MilkDrop reported.
        app.screen_hz = 60;
        app.open(Page::Settings);

        // Read labels from the real Settings page.
        let drawn = |app: &mut App, ctx: &egui::Context| -> Vec<String> {
            let input = egui::RawInput {
                // Draw the full Settings page, including MilkDrop.
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1280.0, 8000.0),
                )),
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| app.frame_ui(ui));
            output.textures_delta.clear();
            let mut said = Vec::new();
            fn walk(shape: &egui::epaint::Shape, said: &mut Vec<String>) {
                match shape {
                    egui::epaint::Shape::Text(text) => said.push(text.galley.job.text.clone()),
                    egui::epaint::Shape::Vec(shapes) => {
                        shapes.iter().for_each(|shape| walk(shape, said))
                    }
                    _ => {}
                }
            }
            for clipped in &output.shapes {
                walk(&clipped.shape, &mut said);
            }
            said
        };

        for _ in 0..3 {
            let said = drawn(&mut app, &ctx);
            assert!(
                said.iter().any(|text| text.contains("60 fps")),
                "the dial names the rate it is on: {said:?}"
            );
        }

        // Every stop can be reached, and each names itself.
        for (rate, expected) in [
            (144, "144 fps, your screen"),
            (0, "Uncapped"),
            (30, "30 fps"),
        ] {
            app.settings.milkdrop_fps = rate;
            let said = drawn(&mut app, &ctx);
            assert!(
                said.iter().any(|text| text == expected),
                "the dial on {rate} should read {expected}: {said:?}"
            );
        }
        app.backend.shutdown();
    }

    /// The visualizers' frame-rate dial names the rate of the screen showing
    /// the main window as the screen's with MilkDrop never opened, and
    /// MilkDrop's until the window's screen has said.
    #[test]
    fn the_visualizer_dial_knows_the_screen_without_milkdrop() {
        let root =
            std::env::temp_dir().join(format!("rustispot-screen-dial-test-{}", std::process::id()));
        let dirs = AppDirs {
            config: root.join("config"),
            state: root.join("state"),
            cache: root.join("cache"),
        };
        let ctx = egui::Context::default();
        let waker = crate::backend::Waker::default();
        waker.attach(&ctx);
        let mut app = App::new(
            &waker,
            dirs,
            Settings::default(),
            AppOptions {
                media_controls: false,
                restore_sign_in: false,
                tray: false,
                autostart: false,
            },
        );
        app.attach(&ctx);
        populate(&mut app);
        app.open(Page::Settings);

        // Read labels from the real Settings page.
        let drawn = |app: &mut App, ctx: &egui::Context| -> Vec<String> {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1280.0, 6000.0),
                )),
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| app.frame_ui(ui));
            output.textures_delta.clear();
            let mut said = Vec::new();
            fn walk(shape: &egui::epaint::Shape, said: &mut Vec<String>) {
                match shape {
                    egui::epaint::Shape::Text(text) => said.push(text.galley.job.text.clone()),
                    egui::epaint::Shape::Vec(shapes) => {
                        shapes.iter().for_each(|shape| walk(shape, said))
                    }
                    _ => {}
                }
            }
            for clipped in &output.shapes {
                walk(&clipped.shape, &mut said);
            }
            said
        };

        assert_eq!(app.settings.milkdrop_screen_hz, 0, "MilkDrop never opened");
        app.screen_hz = 165;
        app.settings.visualizer_fps = 165;
        let mut said = Vec::new();
        for _ in 0..3 {
            said = drawn(&mut app, &ctx);
        }
        assert!(
            said.iter().any(|text| text == "165 fps, your screen"),
            "the dial names the window's screen: {said:?}"
        );

        app.screen_hz = 0;
        app.settings.milkdrop_screen_hz = 144;
        app.settings.visualizer_fps = 144;
        let said = drawn(&mut app, &ctx);
        assert!(
            said.iter().any(|text| text == "144 fps, your screen"),
            "MilkDrop's screen until the window's has said: {said:?}"
        );
        app.backend.shutdown();
        let _ = std::fs::remove_dir_all(root);
    }

    /// The panel edge drags: its width follows the pointer and is saved.
    #[test]
    fn the_lyrics_panel_resizes_by_dragging_its_edge() {
        use egui::PointerButton::Primary;
        let (ctx, mut app) = accessible_app("lyrics-resize");
        app.backend.set_offline(true);
        app.show_now_playing_panel = true;
        app.settings.lyrics_width = 360.0;
        for _ in 0..4 {
            frame(&ctx, &mut app);
        }
        let panel_state = |ctx: &egui::Context| {
            egui::containers::panel::PanelState::load(
                ctx,
                crate::ui::root_panel_id("now-playing-panel"),
            )
            .expect("the panel has drawn")
            .size()
            .x
        };
        let before = panel_state(&ctx);
        let left = egui::containers::panel::PanelState::load(
            &ctx,
            crate::ui::root_panel_id("now-playing-panel"),
        )
        .unwrap()
        .outer_rect
        .left();
        let edge = egui::pos2(left + 3.0, 300.0);
        frame_events(&ctx, &mut app, vec![egui::Event::PointerMoved(edge)]);
        frame_events(
            &ctx,
            &mut app,
            vec![egui::Event::PointerButton {
                pos: edge,
                button: Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            }],
        );
        let dragged = edge - egui::vec2(80.0, 0.0);
        frame_events(&ctx, &mut app, vec![egui::Event::PointerMoved(dragged)]);
        frame_events(
            &ctx,
            &mut app,
            vec![egui::Event::PointerButton {
                pos: dragged,
                button: Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            }],
        );
        for _ in 0..4 {
            frame(&ctx, &mut app);
        }
        let after = panel_state(&ctx);
        assert!(
            after > before + 40.0,
            "dragging the edge left widens the panel: {before} to {after}"
        );
        assert!(
            app.settings.lyrics_width > 360.0 + 40.0,
            "the chosen width is saved: {}",
            app.settings.lyrics_width
        );
        app.backend.shutdown();
    }

    /// Rule: side-panel headers stay on one line at their narrowest width.
    #[test]
    fn the_narrowest_panels_keep_their_headers_on_one_row() {
        let root = std::env::temp_dir().join(format!(
            "rustispot-queue-header-test-{}",
            std::process::id()
        ));
        let dirs = AppDirs {
            config: root.join("config"),
            state: root.join("state"),
            cache: root.join("cache"),
        };
        let ctx = egui::Context::default();
        let waker = crate::backend::Waker::default();
        waker.attach(&ctx);
        let mut app = App::new(
            &waker,
            dirs,
            Settings::default(),
            AppOptions {
                media_controls: false,
                restore_sign_in: false,
                tray: false,
                autostart: false,
            },
        );
        app.attach(&ctx);
        populate(&mut app);
        app.settings.queue_width = crate::theme::SIDE_PANEL_MIN_WIDTH;
        app.settings.lyrics_width = crate::theme::SIDE_PANEL_MIN_WIDTH;
        app.lyrics = Loadable::Loaded(Some(std::sync::Arc::new(sample_lyrics())));
        app.lyrics_following = false;

        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1280.0, 800.0),
            )),
            ..Default::default()
        };
        let drawn = |app: &mut App| {
            let mut placed = Vec::new();
            // A panel applies its requested width after the first frame.
            for _ in 0..2 {
                placed.clear();
                let mut output = ctx.run_ui(input.clone(), |ui| app.frame_ui(ui));
                output.textures_delta.clear();
                fn walk(shape: &egui::epaint::Shape, placed: &mut Vec<(String, egui::Rect)>) {
                    match shape {
                        egui::epaint::Shape::Text(text) => {
                            placed.push((text.galley.job.text.clone(), text.visual_bounding_rect()))
                        }
                        egui::epaint::Shape::Vec(shapes) => {
                            shapes.iter().for_each(|shape| walk(shape, placed))
                        }
                        _ => {}
                    }
                }
                for clipped in &output.shapes {
                    walk(&clipped.shape, &mut placed);
                }
            }
            placed
        };
        let assert_same_row = |placed: &[(String, egui::Rect)], left: &str, right: &str| {
            // A label such as "Now playing" also names a section lower in
            // the queue panel; the header is the topmost one.
            let at = |label: &str| {
                placed
                    .iter()
                    .filter(|(text, _)| text == label)
                    .min_by(|a, b| a.1.top().total_cmp(&b.1.top()))
                    .unwrap_or_else(|| panic!("{label} was never drawn: {placed:?}"))
                    .1
            };
            let (left_rect, right_rect) = (at(left), at(right));
            assert!(
                (left_rect.center().y - right_rect.center().y).abs() < 10.0
                    && (left_rect.right() <= right_rect.left()
                        || right_rect.right() <= left_rect.left()),
                "{left} and {right} should share a clear row at minimum width: {left_rect:?} vs {right_rect:?}"
            );
        };

        for (queue, now_playing) in [(false, false), (true, false), (false, true), (true, true)] {
            app.show_queue_panel = queue;
            app.show_now_playing_panel = now_playing;
            let placed = drawn(&mut app);
            if queue {
                assert_same_row(&placed, "Queue", "Recent");
            }
            if now_playing {
                // The header's title stays on one row beside the close button.
                let title = placed
                    .iter()
                    .filter(|(text, r)| text == "Late night focus" && r.left() > 400.0)
                    .min_by(|a, b| a.1.top().total_cmp(&b.1.top()))
                    .expect("the panel's header names where the song plays from")
                    .1;
                assert!(title.height() < 30.0, "one row: {title:?}");
            }
        }
        app.backend.shutdown();
    }

    /// A capture run shows the sample at the time its fixture chose, even
    /// after cover loading has taken longer than the lyrics' own line.
    #[cfg(feature = "demo")]
    #[test]
    fn a_capture_run_holds_the_sample_playhead_still() {
        let (_ctx, mut app) = accessible_app("demo-hold-playhead");
        if let Some(remote) = &mut app.remote {
            remote.state.progress_ms = Some(80_400);
            remote.received_at = Instant::now() - std::time::Duration::from_secs(10);
        }
        app.hold_demo_playhead();
        let now = app.now_playing().expect("the sample track");
        assert!(
            now.position_ms.abs_diff(80_400) < 100,
            "{}",
            now.position_ms
        );
        app.backend.shutdown();
    }

    /// A Now Playing app at the demo's 1:20, the panel open, settled.
    #[cfg(feature = "demo")]
    fn lyrics_panel_app(name: &str) -> (egui::Context, App, egui::Vec2) {
        lyrics_panel_app_sized(name, 360.0, egui::vec2(1100.0, 900.0))
    }

    /// [`lyrics_panel_app`] with the panel `width` wide in a window of `size`.
    #[cfg(feature = "demo")]
    fn lyrics_panel_app_sized(
        name: &str,
        width: f32,
        size: egui::Vec2,
    ) -> (egui::Context, App, egui::Vec2) {
        let (ctx, mut app) = accessible_app(name);
        app.backend.set_offline(true);
        app.show_now_playing_panel = true;
        app.settings.lyrics_width = width;
        app.lyrics = Loadable::Loaded(Some(std::sync::Arc::new(word_sample_lyrics())));
        app.local.position_ms = 80_400;
        app.local.position_at = None;
        if let Some(remote) = &mut app.remote {
            remote.state.progress_ms = Some(80_400);
        }
        for _ in 0..60 {
            view_frame_sized(&ctx, &mut app, Vec::new(), App::frame_ui, size);
        }
        (ctx, app, size)
    }

    /// The playlist's name starts at the panel's left edge, in line with the
    /// song's title, and makes way for the collapse button only while the
    /// pointer shows it.
    #[cfg(feature = "demo")]
    #[test]
    fn the_now_playing_header_names_the_playlist_from_the_left_edge() {
        use egui::accesskit::Role;
        for width in [crate::theme::SIDE_PANEL_MIN_WIDTH, 360.0] {
            let (ctx, mut app, size) =
                lyrics_panel_app_sized("now-playing-header-left", width, egui::vec2(1280.0, 900.0));
            // The name's, the song's and the button's left and right edges.
            let edges = |app: &mut App, events: Vec<egui::Event>| {
                view_frame_sized(&ctx, app, events, App::frame_ui, size);
                for _ in 0..60 {
                    view_frame_sized(&ctx, app, vec![], App::frame_ui, size);
                }
                let tree = accessible_frame_height(&ctx, app, vec![], size.y);
                let panel = f64::from(size.x - width) - 20.0;
                let of = |label: &str, role: Role| {
                    tree.nodes
                        .iter()
                        .filter(|(_, node)| {
                            // A plain label keeps its words as its value.
                            [node.label(), node.value()].contains(&Some(label))
                                && node.role() == role
                        })
                        .filter_map(|(_, node)| node.bounds())
                        .filter(|bounds| bounds.x0 > panel)
                        .min_by(|a, b| a.y0.total_cmp(&b.y0))
                        .map(|bounds| (bounds.x0, bounds.x1))
                        .unwrap_or_else(|| panic!("{label} is in the panel at {width}"))
                };
                (
                    of("Late night focus", Role::Label),
                    of("Rosewood", Role::Link),
                    of("Hide Now Playing view", Role::Button),
                )
            };
            let (name, song, _) = edges(&mut app, vec![]);
            assert!(
                (name.0 - song.0).abs() < 1.0,
                "at rest, {width}: {name:?} starts where {song:?} does"
            );
            let over = egui::pos2(size.x - width / 2.0, 300.0);
            let (name, _, hide) = edges(&mut app, vec![egui::Event::PointerMoved(over)]);
            assert!(
                name.0 >= hide.1,
                "pointed at, {width}: {name:?} clears {hide:?}"
            );
            app.backend.shutdown();
        }
    }

    /// Swiping the Now Playing cover skips only with the experimental
    /// setting on; off, a drag across it does nothing.
    #[cfg(feature = "demo")]
    #[test]
    fn swiping_the_cover_skips_only_when_turned_on() {
        let (ctx, mut app, size) = lyrics_panel_app("lyrics-cover-swipe");
        let drag = |app: &mut App| {
            let tree = accessible_frame_height(&ctx, app, vec![], size.y);
            let cover = tree
                .nodes
                .iter()
                .find(|(_, node)| {
                    node.label()
                        .is_some_and(|label| label.starts_with("Album cover"))
                })
                .and_then(|(_, node)| node.bounds())
                .expect("the cover is named");
            let from = egui::pos2(
                ((cover.x0 + cover.x1) / 2.0) as f32,
                ((cover.y0 + cover.y1) / 2.0) as f32,
            );
            app.cover_skip = None;
            let press = |pressed: bool, pos: egui::Pos2| egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            };
            // The frame applies the actions it emits; a skip shows as the
            // cover's direction.
            let frame = |app: &mut App, events: Vec<egui::Event>| {
                view_frame_sized(&ctx, app, events, App::frame_ui, size);
            };
            frame(
                app,
                vec![egui::Event::PointerMoved(from), press(true, from)],
            );
            for step in 1..=10 {
                frame(
                    app,
                    vec![egui::Event::PointerMoved(
                        from - egui::vec2(20.0 * step as f32, 0.0),
                    )],
                );
            }
            frame(app, vec![press(false, from - egui::vec2(200.0, 0.0))]);
            frame(app, vec![]);
            app.cover_skip.map(|(direction, _)| direction)
        };
        assert_eq!(drag(&mut app), None, "off by default");
        app.settings.lyrics_cover_swipe = true;
        assert_eq!(
            drag(&mut app),
            Some(crate::ui::lyrics::CoverDirection::Forward)
        );
        app.backend.shutdown();
    }

    /// The Now Playing panel's title links its album, as Spicy's NowBar
    /// does (ROADMAP 7.2), its artist line links the artist, and its lyrics
    /// card opens the Lyrics view.
    #[cfg(feature = "demo")]
    #[test]
    fn the_now_playing_title_and_artist_open_their_pages() {
        use egui::accesskit::{Action as AccessibleAction, Role};
        let (ctx, mut app, _) = lyrics_panel_app("lyrics-panel-song-links");
        let highest = |tree: &egui::accesskit::TreeUpdate, label: &str| {
            tree.nodes
                .iter()
                // The panel is the window's right 360 points.
                .filter(|(_, node)| {
                    node.label() == Some(label)
                        && node.role() == Role::Link
                        && node.bounds().is_some_and(|r| r.x0 > 800.0)
                })
                .min_by(|(_, a), (_, b)| {
                    let top =
                        |node: &egui::accesskit::Node| node.bounds().map_or(f64::MAX, |r| r.y0);
                    top(a).total_cmp(&top(b))
                })
                .map(|(id, _)| *id)
        };
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let title = highest(&tree, "Rosewood").expect("the panel links the title");
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(title, AccessibleAction::Click, None)],
        );
        accessible_frame(&ctx, &mut app, vec![]);
        assert!(
            matches!(app.page(), Page::Album(_)),
            "the title opens its album: {:?}",
            app.page()
        );
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let artist = highest(&tree, "Bonobo").expect("the panel links the artist");
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(artist, AccessibleAction::Click, None)],
        );
        accessible_frame(&ctx, &mut app, vec![]);
        assert!(
            matches!(app.page(), Page::Artist(_)),
            "the artist opens its page: {:?}",
            app.page()
        );
        // The lyrics card's first button opens the Lyrics view, as Spicy's
        // card opens its page, in place of full screen (ROADMAP 7.3).
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let open = tree
            .nodes
            .iter()
            .find(|(_, node)| {
                node.label() == Some("Lyrics view")
                    && node.role() == Role::Button
                    && node.bounds().is_some_and(|r| r.x0 > 800.0)
            })
            .expect("the lyrics card offers the Lyrics view")
            .0;
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(open, AccessibleAction::Click, None)],
        );
        assert!(app.show_lyrics_panel, "the Lyrics view opens");
        assert!(app.lyrics_fullscreen.is_none(), "not full screen");
        app.backend.shutdown();
    }

    /// The Now Playing panel shows the cover, the song, and Spicy Lyrics'
    /// frosted lyrics card underneath, with the line being sung in the upper
    /// part of the card and no Next up list.
    #[cfg(feature = "demo")]
    #[test]
    fn the_now_playing_panel_draws_the_song_and_lyrics_card() {
        let (ctx, mut app, size) = lyrics_panel_app("lyrics-panel-words");
        // Held, or a slow run of the tests sings past the line looked for.
        if let Some(remote) = &mut app.remote {
            remote.state.is_playing = false;
        }
        let drawn = view_frame_sized(&ctx, &mut app, Vec::new(), App::frame_ui, size);
        for text in ["Lyrics", "Rosewood", "Bonobo"] {
            assert!(
                drawn.iter().any(|(t, r)| t == text && r.left() > 700.0),
                "the panel draws {text}: {drawn:?}"
            );
        }
        let song = drawn
            .iter()
            .find(|(t, r)| t == "Rosewood" && r.left() > 700.0)
            .expect("the song row shows")
            .1;
        let card_header = drawn
            .iter()
            .find(|(t, r)| t == "Lyrics" && r.left() > 700.0)
            .expect("the lyrics card header shows")
            .1;
        let sung = drawn
            .iter()
            .find(|(t, _)| t == "But the night is wide and the road is long")
            .expect("the sung line is drawn")
            .1;
        let card_bottom = size.y - 88.0;
        assert!(
            card_header.top() > song.bottom(),
            "{card_header:?} under {song:?}"
        );
        assert!(
            sung.top() > card_header.bottom(),
            "{sung:?} under {card_header:?}"
        );
        assert!(
            card_bottom - card_header.bottom() >= 200.0,
            "the card keeps room at 900pt: {card_header:?}"
        );
        assert!(
            sung.top() < (card_header.bottom() + card_bottom) * 0.5,
            "the sung line sits in the upper half of the card: {sung:?}"
        );
        assert!(
            !drawn
                .iter()
                .any(|(t, r)| t == "Next up" && r.left() > 700.0),
            "Next up belongs beside the Lyrics view: {drawn:?}"
        );
        app.backend.shutdown();
    }

    /// The Now Playing card follows its switch, and Hide when there are no
    /// lyrics leaves it out only for a song with none, never while lyrics
    /// load. Turning the No lyrics notice off quiets the Lyrics view.
    #[cfg(feature = "demo")]
    #[test]
    fn the_lyrics_card_and_no_lyrics_notice_follow_their_switches() {
        let (ctx, mut app, size) = lyrics_panel_app("lyrics-card-switches");
        let settle = |app: &mut App| {
            let mut drawn = Vec::new();
            for _ in 0..30 {
                drawn = view_frame_sized(&ctx, app, Vec::new(), App::frame_ui, size);
            }
            drawn
        };
        let card = |drawn: &[(String, egui::Rect)]| {
            drawn.iter().any(|(t, r)| t == "Lyrics" && r.left() > 700.0)
        };
        let song = |drawn: &[(String, egui::Rect)]| {
            drawn
                .iter()
                .any(|(t, r)| t == "Rosewood" && r.left() > 700.0)
        };
        let drawn = settle(&mut app);
        assert!(card(&drawn), "the card shows by default: {drawn:?}");

        app.settings.now_playing_lyrics_card = false;
        let drawn = settle(&mut app);
        assert!(!card(&drawn), "switched off, no card: {drawn:?}");
        assert!(song(&drawn), "the song still shows: {drawn:?}");

        app.settings.now_playing_lyrics_card = true;
        app.settings.now_playing_hide_empty_card = true;
        let drawn = settle(&mut app);
        assert!(card(&drawn), "a song with lyrics keeps it: {drawn:?}");
        app.lyrics = Loadable::Loading;
        let drawn = settle(&mut app);
        assert!(card(&drawn), "kept while lyrics load: {drawn:?}");
        app.lyrics = Loadable::Loaded(None);
        let drawn = settle(&mut app);
        assert!(!card(&drawn), "left out for a song with none: {drawn:?}");
        assert!(song(&drawn), "the song still shows: {drawn:?}");

        app.settings.now_playing_hide_empty_card = false;
        app.show_lyrics_panel = true;
        let notice = "None of your lyrics sources has it. New lyrics are added all the time, so check back later.";
        let drawn = settle(&mut app);
        assert!(
            drawn.iter().any(|(t, _)| t == notice),
            "the Lyrics view says so: {drawn:?}"
        );
        app.settings.lyrics_no_lyrics_notice = false;
        let drawn = settle(&mut app);
        assert!(
            !drawn.iter().any(|(t, _)| t == notice),
            "and goes quiet when asked: {drawn:?}"
        );
        app.backend.shutdown();
    }

    /// The queue of this computer's DJ names the DJ as where its songs come
    /// from, keeps hand-queued songs first, and says which song its next set
    /// starts with (ROADMAP 8.3 B4, 8.5).
    #[cfg(feature = "demo")]
    #[test]
    fn a_local_dj_queue_names_the_dj_and_its_next_set() {
        let (ctx, mut app, size) = lyrics_panel_app("dj-local-queue");
        apply_flags(&mut app, None, Some("dj-local"));
        app.show_now_playing_panel = false;
        app.show_queue_panel = true;
        // The next set starts three songs after the hand-queued ones.
        let queued = app.queued_rows_len();
        let rows: Vec<(String, String)> = app
            .queue
            .get()
            .map(|queue| {
                queue.queue[queued..]
                    .iter()
                    .take(3)
                    .map(|item| (item.uri().to_owned(), item.name().to_owned()))
                    .collect()
            })
            .unwrap_or_default();
        assert_eq!(rows.len(), 3, "the demo queue has a DJ set to show");
        let (first_uri, first_name) = rows.last().cloned().expect("a set's first song");
        app.local.dj_next_set = Some(crate::player::DjSet {
            uri: first_uri,
            uid: "next-set".into(),
            consumed: rows.iter().map(|(uri, _)| uri.clone()).collect(),
        });
        let mut drawn = Vec::new();
        for _ in 0..30 {
            drawn = view_frame_sized(&ctx, &mut app, Vec::new(), App::frame_ui, size);
        }
        let shows = |text: &str| drawn.iter().any(|(t, _)| t == text);
        assert!(
            shows("Next from DJ"),
            "the DJ is where they come from: {drawn:?}"
        );
        let note = format!("The next set starts with {first_name}");
        assert!(shows(&note), "the next set is named: {drawn:?}");
        assert_eq!(
            app.dj_set_button().map(|(enabled, _)| enabled),
            Some(true),
            "and the DJ button can switch to it"
        );
        app.backend.shutdown();
    }

    /// While this computer's DJ speaks over the song it holds, the Now
    /// Playing card, the Lyrics view and full screen each show the DJ notice
    /// instead of that song's words, titled with what the clip is doing, and
    /// the words come back when the line ends (ROADMAP 8.3 B3, 8.4).
    #[cfg(feature = "demo")]
    #[test]
    fn a_local_dj_line_shows_its_notice_in_every_lyrics_view() {
        let (ctx, mut app, size) = lyrics_panel_app("dj-local-lyrics");
        apply_flags(&mut app, None, Some("dj-local-speaking"));
        assert!(app.dj().speaking, "the demo plays a DJ line here");
        let settle = |app: &mut App| {
            let mut drawn = Vec::new();
            for _ in 0..30 {
                drawn = view_frame_sized(&ctx, app, Vec::new(), App::frame_ui, size);
            }
            drawn
        };
        let notice = "Lyrics aren't available with the DJ";
        // The notice's own title, just above it; the player bar says the
        // same beside the artists.
        let titled = |drawn: &[(String, egui::Rect)], title: &str| {
            drawn.iter().filter(|(t, _)| t == notice).any(|(_, body)| {
                drawn.iter().any(|(t, r)| {
                    t == title && r.bottom() <= body.top() + 1.0 && body.top() - r.bottom() < 60.0
                })
            })
        };

        let drawn = settle(&mut app);
        assert!(
            titled(&drawn, "DJ speaking"),
            "the Now Playing card: {drawn:?}"
        );

        app.show_lyrics_panel = true;
        let drawn = settle(&mut app);
        assert!(titled(&drawn, "DJ speaking"), "the Lyrics view: {drawn:?}");

        app.lyrics_fullscreen = Some(false);
        let drawn = settle(&mut app);
        assert!(titled(&drawn, "DJ speaking"), "full screen: {drawn:?}");

        // #when the DJ is paused in the middle of a line
        app.local.playback = crate::player::Playback::Paused;
        let drawn = settle(&mut app);
        assert!(
            titled(&drawn, "DJ paused"),
            "a paused line says so: {drawn:?}"
        );

        // #when the line ends and the song plays
        app.local.playback = crate::player::Playback::Playing;
        app.local.dj_speaking = false;
        let drawn = settle(&mut app);
        assert!(
            !drawn.iter().any(|(t, _)| t == notice),
            "the song's words come back: {drawn:?}"
        );
        app.backend.shutdown();
    }

    #[cfg(feature = "demo")]
    #[test]
    fn the_lyrics_hover_boxes_cover_their_rows_and_fade_only_on_timed_lyrics() {
        let (ctx, mut app, size) = lyrics_panel_app("lyrics-hover-box");
        if let Some(remote) = &mut app.remote {
            remote.state.is_playing = false;
        }
        let mut lyrics = crate::lyrics::Lyrics {
            lines: vec![
                crate::lyrics::Line::new(Some(80_000), "First lyric"),
                crate::lyrics::Line::new(Some(82_000), "Second lyric"),
            ],
            synced: true,
            ..Default::default()
        };
        app.lyrics = Loadable::Loaded(Some(std::sync::Arc::new(lyrics.clone())));
        let mut time = ctx.input(|input| input.time);
        let mut step = |app: &mut App, events| {
            time += 1.0 / 60.0;
            let mut output = ctx.run_ui(
                egui::RawInput {
                    time: Some(time),
                    screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                    events,
                    ..Default::default()
                },
                |ui| app.frame_ui(ui),
            );
            // No renderer applies the frame's texture changes here.
            output.textures_delta.clear();
            let lines = lyric_lines(&ctx);
            let line = |text: &str| {
                lines
                    .iter()
                    .find(|(line, _)| line == text)
                    .unwrap_or_else(|| panic!("missing visible lyric: {text}"))
                    .1
            };
            let first = line("First lyric");
            let second = line("Second lyric");
            let boxes: Vec<(egui::Rect, u8)> = output
                .shapes
                .iter()
                .filter_map(|clipped| {
                    let egui::epaint::Shape::Rect(shape) = &clipped.shape else {
                        return None;
                    };
                    // The card is also translucent white, but it is taller
                    // than a lyric row. A box stays inside the lyrics clip,
                    // and is at most Spicy's tenth of white.
                    let alpha = shape.fill.a();
                    (alpha > 0
                        && alpha <= 26
                        && shape.fill == egui::Color32::from_white_alpha(alpha)
                        && shape.rect.height() < 100.0
                        && clipped.clip_rect.contains(first.center())
                        && clipped.clip_rect.contains(second.center())
                        && (first.top() - 4.0..=second.bottom() + 4.0)
                            .contains(&shape.rect.center().y))
                    .then_some((shape.rect, alpha))
                })
                .collect();
            (first, second, boxes)
        };
        let around = |boxes: &[(egui::Rect, u8)], line: egui::Rect| {
            boxes
                .iter()
                .find(|(rect, _)| (rect.center().y - line.center().y).abs() < 2.0)
                .copied()
        };

        let (first, second, idle) = step(&mut app, vec![]);
        assert!(idle.is_empty(), "{idle:?}");
        step(&mut app, vec![egui::Event::PointerMoved(first.center())]);
        // Up from the first hovered frame.
        let (_, _, shown) = step(&mut app, vec![]);
        assert!(around(&shown, first).is_some(), "{shown:?}");
        for _ in 0..30 {
            step(&mut app, vec![]);
        }
        let (_, _, boxes) = step(&mut app, vec![]);
        assert_eq!(boxes.len(), 1, "{boxes:?}");
        let (initial, full_alpha) = boxes[0];
        assert!(initial.contains(first.center()));
        assert!(!initial.contains(second.center()));
        // Spicy's box covers the line's row, not just its words.
        assert!(
            initial.left() < first.left() && initial.width() > first.width() * 1.5,
            "{initial:?} for {first:?}"
        );
        assert!(
            initial.height() > first.height(),
            "{initial:?} for {first:?}"
        );

        // Moving down fades the first box out in place and the second in at
        // its own line; nothing glides between them.
        let (_, _, both) = step(&mut app, vec![egui::Event::PointerMoved(second.center())]);
        let (_, _, both2) = step(&mut app, vec![]);
        for boxes in [&both, &both2] {
            let (leaving, _) = around(boxes, first).expect("the first box fades in place");
            assert!((leaving.center() - initial.center()).length() < 1.0);
        }
        // The new box starts from nothing, as a CSS transition does, and is
        // up by the next frame.
        assert!(around(&both2, second).is_some(), "{both2:?}");
        for _ in 0..30 {
            step(&mut app, vec![]);
        }
        let (_, _, boxes) = step(&mut app, vec![]);
        assert_eq!(boxes.len(), 1, "{boxes:?}");
        let (landed, _) = boxes[0];
        assert!(landed.contains(second.center()));
        assert!(!landed.contains(first.center()));

        step(&mut app, vec![egui::Event::PointerGone]);
        let (_, _, boxes) = step(&mut app, vec![]);
        let (fading, faded_alpha) = around(&boxes, second).expect("the box fades in place");
        // In place, shrinking back toward Spicy's 90% as it goes.
        assert!((fading.center() - landed.center()).length() < 0.01);
        assert!(fading.width() < landed.width());
        assert!(faded_alpha < full_alpha);
        for _ in 0..30 {
            step(&mut app, vec![]);
        }
        assert!(step(&mut app, vec![]).2.is_empty());

        lyrics.synced = false;
        app.lyrics = Loadable::Loaded(Some(std::sync::Arc::new(lyrics)));
        app.local.position_ms = 0;
        if let Some(remote) = &mut app.remote {
            remote.state.progress_ms = Some(0);
        }
        let (first, _, _) = step(&mut app, vec![]);
        step(&mut app, vec![egui::Event::PointerMoved(first.center())]);
        for _ in 0..15 {
            step(&mut app, vec![]);
        }
        assert!(
            step(&mut app, vec![]).2.is_empty(),
            "static lyrics do not highlight"
        );
        app.backend.shutdown();
    }

    /// Spicy's Pinned Credits: the credits stand at the foot of the words
    /// from the start of the song, where they otherwise scroll in at its end.
    #[cfg(feature = "demo")]
    #[test]
    fn pinned_credits_stand_at_the_foot_of_the_words() {
        use crate::settings::PinnedCredits;
        let (ctx, mut app, size) = lyrics_panel_app("lyrics-pinned-credits");
        // Held, or a slow run of the tests sings past the line looked for.
        if let Some(remote) = &mut app.remote {
            remote.state.is_playing = false;
        }
        apply_flags(&mut app, None, Some("lyrics"));
        app.backend.set_offline(true);
        let mut rows = |pinned| {
            app.settings.lyrics_pinned_credits = pinned;
            let mut drawn = Vec::new();
            for _ in 0..6 {
                drawn = view_frame_sized(&ctx, &mut app, Vec::new(), App::frame_ui, size);
            }
            let row = |text: &str| {
                drawn
                    .iter()
                    .find(|(drawn, _)| drawn.starts_with(text))
                    .map(|(_, rect)| *rect)
            };
            (
                row("Written by Demo Writer"),
                row("Uploaded by @night_driver"),
            )
        };
        assert_eq!(rows(PinnedCredits::Off), (None, None));
        let (writers, uploader) = rows(PinnedCredits::Full);
        let (writers, uploader) = (writers.expect("writers"), uploader.expect("uploader"));
        assert!(writers.bottom() < uploader.top());
        assert!(writers.top() > size.y / 2.0, "at the foot: {writers:?}");
        assert!(uploader.bottom() < size.y - 88.0, "over the player bar");
        let (writers, again) = rows(PinnedCredits::NoWriters);
        assert_eq!(writers, None, "the songwriters scroll");
        assert!((again.expect("uploader").bottom() - uploader.bottom()).abs() < 1.0);
        app.backend.shutdown();
    }

    /// Saved lyrics, and the translations that cost an allowance, go only
    /// after a yes.
    #[cfg(feature = "demo")]
    #[test]
    fn clearing_stored_lyrics_asks_first() {
        for (button, clears) in [("Cancel", false), ("Clear", true)] {
            let (ctx, mut app) = accessible_app("clear-lyrics");
            app.backend.set_offline(true);
            app.dialog = Some(Dialog::ConfirmClearLyrics);
            let draw = |app: &mut App, ui: &mut egui::Ui| crate::ui::modals(app, ui.ctx());
            let mut drawn = Vec::new();
            for _ in 0..30 {
                drawn = view_frame(&ctx, &mut app, Vec::new(), draw);
            }
            let at = drawn
                .iter()
                .find(|(text, _)| text == button)
                .expect("the button")
                .1
                .center();
            app.actions.clear();
            let click = pointer_click(at, egui::PointerButton::Primary);
            view_frame(&ctx, &mut app, click, draw);
            let has = |wanted: fn(&Action) -> bool| app.actions.iter().any(wanted);
            assert!(has(|action| matches!(action, Action::CloseDialog)));
            assert_eq!(
                has(|action| matches!(action, Action::ClearLyricsCache)),
                clears,
                "{button}"
            );
            app.backend.shutdown();
        }
    }

    /// Just before a line starts, Handover already holds it where Spicy still
    /// holds the line before.
    #[cfg(feature = "demo")]
    #[test]
    fn handover_holds_the_next_line_before_it_starts() {
        use crate::settings::LineMotion;
        let (ctx, mut app, size) = lyrics_panel_app("lyrics-handover");
        apply_flags(&mut app, None, Some("lyrics"));
        app.backend.set_offline(true);
        crate::motion::apply(&ctx, false);
        app.motion.pin(false);
        let lyrics = word_sample_lyrics();
        let at = lyrics
            .lines
            .iter()
            .position(|line| line.text.starts_with("But the night"))
            .expect("the sung line");
        let starts = lyrics.lines[at + 1].at_ms.expect("the next line's start");
        let next = lyrics.lines[at + 1].text.clone();
        app.lyrics = Loadable::Loaded(Some(std::sync::Arc::new(lyrics)));
        let mut place = |motion, position| {
            app.settings.lyrics_line_motion = motion;
            let remote = app.remote.as_mut().expect("the demo's remote");
            remote.state.is_playing = false;
            remote.state.progress_ms = Some(position);
            let mut drawn = Vec::new();
            for _ in 0..240 {
                drawn = view_frame_sized(&ctx, &mut app, Vec::new(), App::frame_ui, size);
            }
            drawn
                .into_iter()
                .find(|(line, _)| *line == next)
                .map(|(_, rect)| rect.center().y)
                .expect("the next line")
        };
        // Forward through the song: a step back this small is not a seek.
        let waiting = place(LineMotion::Spicy, starts - 60);
        let sung = place(LineMotion::Spicy, starts + 50);
        assert!(waiting > sung + 40.0, "Spicy waits: {waiting} {sung}");
        place(LineMotion::Handover, starts - 3_000);
        let early = place(LineMotion::Handover, starts - 700);
        assert!(
            (early - waiting).abs() < 6.0,
            "not before: {early} {waiting}"
        );
        let ready = place(LineMotion::Handover, starts - 60);
        assert!((ready - sung).abs() < 6.0, "in place: {ready} {sung}");

        // Played through, a frame at a time: there as it starts, and not by
        // jumping.
        place(LineMotion::Handover, starts - 3_000);
        place(LineMotion::Handover, starts - 1_200);
        let (mut last, mut longest) = (waiting, 0.0_f32);
        for frame in 0..=72 {
            let remote = app.remote.as_mut().expect("the demo's remote");
            remote.state.progress_ms = Some(starts - 1_200 + frame * 1_000 / 60);
            let drawn = view_frame_sized(&ctx, &mut app, Vec::new(), App::frame_ui, size);
            let now = drawn
                .into_iter()
                .find(|(line, _)| *line == next)
                .map(|(_, rect)| rect.center().y)
                .expect("the next line");
            longest = longest.max((last - now).abs());
            last = now;
        }
        assert!((last - sung).abs() < 6.0, "on time: {last} {sung}");
        assert!(longest < (waiting - sung) / 3.0, "{longest} in one frame");
        app.backend.shutdown();
    }

    /// Lyrics without timing stay put unless Auto-scroll is on, and Current
    /// line at the top lifts the sung line of timed ones.
    #[cfg(feature = "demo")]
    #[test]
    fn unsynced_lyrics_wait_and_the_sung_line_can_sit_at_the_top() {
        let (ctx, mut app, size) = lyrics_panel_app("lyrics-static-scroll");
        apply_flags(&mut app, None, Some("lyrics"));
        app.backend.set_offline(true);
        app.settings.lyrics_smooth_scroll = true;
        if let Some(remote) = &mut app.remote {
            remote.state.is_playing = false;
        }
        let mut lyrics = word_sample_lyrics();
        let settled = |app: &mut App, lyrics: &crate::lyrics::Lyrics, text: &str| {
            app.lyrics = Loadable::Loaded(Some(std::sync::Arc::new(lyrics.clone())));
            let mut drawn = Vec::new();
            for _ in 0..240 {
                drawn = view_frame_sized(&ctx, app, Vec::new(), App::frame_ui, size);
            }
            drawn
                .into_iter()
                .find(|(line, _)| line == text)
                .map(|(_, rect)| rect)
        };
        let sung = "But the night is wide and the road is long";
        let middle = settled(&mut app, &lyrics, sung).expect("the sung line");
        app.settings.lyrics_line_at_top = true;
        let top = settled(&mut app, &lyrics, sung).expect("the sung line");
        assert!(top.top() < middle.top() - 100.0, "{top:?} {middle:?}");
        app.settings.lyrics_line_at_top = false;

        lyrics.synced = false;
        let first = lyrics.lines[0].text.clone();
        let still = settled(&mut app, &lyrics, &first).expect("the song's first line");
        app.settings.lyrics_static_scroll = crate::settings::StaticScroll::Basic;
        let moved = settled(&mut app, &lyrics, &first);
        assert!(moved.is_none_or(|rect| rect.top() < still.top() - 40.0));
        app.backend.shutdown();
    }

    /// A box still fading on the last song's third line must not reach into
    /// a shorter song's lines once the lyrics change.
    #[cfg(feature = "demo")]
    #[test]
    fn a_hover_box_does_not_follow_into_shorter_lyrics() {
        let (ctx, mut app, size) = lyrics_panel_app("lyrics-hover-box");
        if let Some(remote) = &mut app.remote {
            remote.state.is_playing = false;
        }
        let song = |texts: &[&str]| crate::lyrics::Lyrics {
            lines: texts
                .iter()
                .enumerate()
                .map(|(i, text)| crate::lyrics::Line::new(Some(80_000 + 2_000 * i as u32), *text))
                .collect(),
            synced: true,
            ..Default::default()
        };
        app.lyrics = Loadable::Loaded(Some(std::sync::Arc::new(song(&[
            "Long one",
            "Long two",
            "Long three",
        ]))));
        let mut time = ctx.input(|input| input.time);
        let mut step = |app: &mut App, events| {
            time += 1.0 / 60.0;
            let mut output = ctx.run_ui(
                egui::RawInput {
                    time: Some(time),
                    screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                    events,
                    ..Default::default()
                },
                |ui| app.frame_ui(ui),
            );
            output.textures_delta.clear();
            (lyric_lines(&ctx), lyric_hover_boxes(&output))
        };
        let (lines, _) = step(&mut app, vec![]);
        let third = lines
            .iter()
            .find(|(text, _)| text == "Long three")
            .expect("the third line is drawn")
            .1;
        step(&mut app, vec![egui::Event::PointerMoved(third.center())]);
        for _ in 0..20 {
            step(&mut app, vec![]);
        }
        // Mid-fade, the song changes to one with a single line.
        step(&mut app, vec![egui::Event::PointerGone]);
        app.lyrics = Loadable::Loaded(Some(std::sync::Arc::new(song(&["Short one"]))));
        let mut drawn = false;
        for _ in 0..20 {
            let (lines, boxes) = step(&mut app, vec![]);
            if let Some((_, short)) = lines.iter().find(|(text, _)| text == "Short one") {
                drawn = true;
                // The old song's fading box is dropped, not moved onto the
                // new song's line.
                assert!(
                    !boxes.iter().any(|rect| rect.contains(short.center())),
                    "{boxes:?} over {short:?}"
                );
            }
        }
        assert!(drawn, "the new song's line is drawn");
        app.backend.shutdown();
    }

    /// A pointer sweeping across several lines leaves every one it crossed
    /// to fade out on its own, as each Spicy line's CSS transition does.
    #[cfg(feature = "demo")]
    #[test]
    fn every_line_a_sweep_crosses_fades_its_own_box() {
        let (ctx, mut app, size) = lyrics_panel_app("lyrics-hover-box");
        if let Some(remote) = &mut app.remote {
            remote.state.is_playing = false;
        }
        app.lyrics = Loadable::Loaded(Some(std::sync::Arc::new(crate::lyrics::Lyrics {
            lines: ["Sweep one", "Sweep two", "Sweep three"]
                .iter()
                .enumerate()
                .map(|(i, text)| crate::lyrics::Line::new(Some(80_000 + 2_000 * i as u32), *text))
                .collect(),
            synced: true,
            ..Default::default()
        })));
        let mut time = ctx.input(|input| input.time);
        let mut step = |app: &mut App, events| {
            time += 1.0 / 60.0;
            let mut output = ctx.run_ui(
                egui::RawInput {
                    time: Some(time),
                    screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                    events,
                    ..Default::default()
                },
                |ui| app.frame_ui(ui),
            );
            output.textures_delta.clear();
            (lyric_lines(&ctx), lyric_hover_boxes(&output))
        };
        let (lines, _) = step(&mut app, vec![]);
        let line = |text: &str| {
            lines
                .iter()
                .find(|(line, _)| line == text)
                .unwrap_or_else(|| panic!("missing visible lyric: {text}"))
                .1
        };
        let (one, two, three) = (line("Sweep one"), line("Sweep two"), line("Sweep three"));
        let around = |boxes: &[egui::Rect], line: egui::Rect| {
            boxes
                .iter()
                .any(|rect| (rect.center().y - line.center().y).abs() < 2.0)
        };
        step(&mut app, vec![egui::Event::PointerMoved(one.center())]);
        for _ in 0..30 {
            step(&mut app, vec![]);
        }
        step(&mut app, vec![egui::Event::PointerMoved(two.center())]);
        for _ in 0..3 {
            step(&mut app, vec![]);
        }
        let (_, boxes) = step(&mut app, vec![egui::Event::PointerMoved(three.center())]);
        assert!(around(&boxes, one), "the first line still fades: {boxes:?}");
        assert!(
            around(&boxes, two),
            "the second line still fades: {boxes:?}"
        );
        for _ in 0..30 {
            step(&mut app, vec![]);
        }
        let (_, boxes) = step(&mut app, vec![]);
        assert!(!around(&boxes, one) && !around(&boxes, two), "{boxes:?}");
        assert!(around(&boxes, three), "{boxes:?}");
        app.backend.shutdown();
    }

    /// A frame of the window at `size`: the screen reader's buttons by
    /// label, and the text drawn, lyrics included.
    #[cfg(feature = "demo")]
    #[allow(clippy::type_complexity)]
    fn card_frame(
        ctx: &egui::Context,
        app: &mut App,
        events: Vec<egui::Event>,
        size: egui::Vec2,
    ) -> (Vec<(String, egui::Rect)>, Vec<(String, egui::Rect)>) {
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                events,
                ..Default::default()
            },
            |ui| app.frame_ui(ui),
        );
        output.textures_delta.clear();
        let tree = output
            .platform_output
            .accesskit_update
            .expect("screen-reader tree");
        let buttons = tree
            .nodes
            .iter()
            .filter(|(_, node)| node.role() == egui::accesskit::Role::Button)
            .filter_map(|(_, node)| {
                let label = node.label()?.to_owned();
                let b = node.bounds()?;
                Some((
                    label,
                    egui::Rect::from_min_max(
                        egui::pos2(b.x0 as f32, b.y0 as f32),
                        egui::pos2(b.x1 as f32, b.y1 as f32),
                    ),
                ))
            })
            .collect();
        fn walk(shape: &egui::epaint::Shape, text: &mut Vec<(String, egui::Rect)>) {
            match shape {
                egui::epaint::Shape::Text(shape) => text.push((
                    shape.galley.job.text.clone(),
                    shape.galley.rect.translate(shape.pos.to_vec2()),
                )),
                egui::epaint::Shape::Vec(shapes) => {
                    shapes.iter().for_each(|shape| walk(shape, text));
                }
                _ => {}
            }
        }
        let mut text = Vec::new();
        for shape in &output.shapes {
            walk(&shape.shape, &mut text);
        }
        let clip = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
        text.extend(
            lyric_lines(ctx)
                .into_iter()
                .filter(|(_, rect)| rect.intersects(clip)),
        );
        (buttons, text)
    }

    #[cfg(feature = "demo")]
    fn find<'a>(
        items: &'a [(String, egui::Rect)],
        label: &str,
        left_of: f32,
    ) -> Option<&'a egui::Rect> {
        items
            .iter()
            .find(|(t, r)| t == label && r.left() > left_of)
            .map(|(_, r)| r)
    }

    /// Expand lyrics grows the Now Playing card over the whole panel: the
    /// header, the song and Next up give way, the controls glide to a
    /// centred row at the top and the words grow to Spicy's expanded size.
    /// Collapse brings the panel back as it was.
    #[cfg(feature = "demo")]
    #[test]
    fn expand_lyrics_takes_over_the_now_playing_panel() {
        let (ctx, mut app, _) = lyrics_panel_app("lyrics-card-expand");
        // Held, or a slow run of the tests sings past the line looked for.
        if let Some(remote) = &mut app.remote {
            remote.state.is_playing = false;
        }
        let size = egui::vec2(1280.0, 900.0);
        let sung = "But the night is wide and the road is long";
        let settle = |app: &mut App| {
            let mut frame = card_frame(&ctx, app, Vec::new(), size);
            for _ in 0..40 {
                frame = card_frame(&ctx, app, Vec::new(), size);
            }
            frame
        };
        let (buttons, drawn) = settle(&mut app);
        let docked = *find(&buttons, "Expand lyrics", 800.0).expect("the card offers Expand");
        let before =
            ["Rosewood", "Lyrics", "Next up"].map(|text| find(&drawn, text, 800.0).copied());
        let compact_line = *find(&drawn, sung, 800.0).expect("the sung line shows");
        assert!(find(&drawn, "Rosewood", 800.0).is_some(), "{drawn:?}");

        let press = |app: &mut App, at: egui::Rect| {
            card_frame(
                &ctx,
                app,
                vec![egui::Event::PointerMoved(at.center())],
                size,
            );
            card_frame(
                &ctx,
                app,
                pointer_click(at.center(), egui::PointerButton::Primary),
                size,
            );
        };
        press(&mut app, docked);
        assert!(app.now_playing_lyrics_expanded, "{:?}", app.actions);
        // The controls follow the morph frame by frame, never jumping or
        // trailing behind it.
        let mut tops = Vec::new();
        for _ in 0..40 {
            let (buttons, _) = card_frame(&ctx, &mut app, Vec::new(), size);
            tops.push(
                find(&buttons, "Collapse lyrics", 800.0)
                    .expect("the control stays reachable while it moves")
                    .top(),
            );
        }
        assert!(
            tops.windows(2).all(|pair| pair[1] <= pair[0]),
            "the controls rise steadily: {tops:?}"
        );
        assert!(tops[5] < docked.top() && tops[5] > tops[39], "{tops:?}");
        assert!(
            (tops[25] - tops[39]).abs() < 1.0,
            "settled within 450 ms: {tops:?}"
        );

        let (buttons, drawn) = settle(&mut app);
        let centred = *find(&buttons, "Collapse lyrics", 800.0).expect("collapse shows");
        let panel_centre = size.x - app.settings.lyrics_width / 2.0;
        assert!(
            (centred.center().x - panel_centre).abs() < 4.0,
            "the controls centre over the panel: {centred:?}"
        );
        assert!(centred.top() <= 80.0, "at the panel's top: {centred:?}");
        for gone in ["Rosewood", "Lyrics", "Next up"] {
            assert!(
                find(&drawn, gone, 800.0).is_none(),
                "{gone} gives way: {drawn:?}"
            );
        }
        let line = *find(&drawn, sung, 800.0).expect("the sung line shows expanded");
        assert!(line.left() > size.x - app.settings.lyrics_width, "{line:?}");
        assert!(line.right() <= size.x, "{line:?}");
        assert!(
            line.top() > centred.bottom(),
            "under the controls: {line:?}"
        );
        assert!(
            line.height() > compact_line.height(),
            "the words grow: {compact_line:?} to {line:?}"
        );

        press(&mut app, centred);
        assert!(!app.now_playing_lyrics_expanded);
        let (buttons, drawn) = settle(&mut app);
        let back = *find(&buttons, "Expand lyrics", 800.0).expect("expand is back");
        assert!(
            (back.center() - docked.center()).length() < 1.0,
            "{back:?} back at {docked:?}; before {before:?}; after {:?}",
            ["Rosewood", "Lyrics", "Next up"].map(|text| find(&drawn, text, 800.0).copied())
        );
        for text in ["Rosewood", "Lyrics"] {
            assert!(find(&drawn, text, 800.0).is_some(), "{text}: {drawn:?}");
        }
        app.backend.shutdown();
    }

    /// With less motion asked for, the card expands and collapses at once.
    #[cfg(feature = "demo")]
    #[test]
    fn expand_lyrics_is_instant_with_reduced_motion() {
        let (ctx, mut app, _) = lyrics_panel_app("lyrics-card-expand-reduced");
        app.motion.set(true);
        let size = egui::vec2(1280.0, 900.0);
        for _ in 0..3 {
            card_frame(&ctx, &mut app, Vec::new(), size);
        }
        app.apply(Action::ToggleNowPlayingLyricsExpanded, &ctx);
        card_frame(&ctx, &mut app, Vec::new(), size);
        let (buttons, drawn) = card_frame(&ctx, &mut app, Vec::new(), size);
        assert!(find(&drawn, "Rosewood", 800.0).is_none(), "{drawn:?}");
        let centred = *find(&buttons, "Collapse lyrics", 800.0).expect("collapse shows");
        assert!(centred.top() <= 80.0, "{centred:?}");
        app.apply(Action::ToggleNowPlayingLyricsExpanded, &ctx);
        card_frame(&ctx, &mut app, Vec::new(), size);
        let (_, drawn) = card_frame(&ctx, &mut app, Vec::new(), size);
        assert!(find(&drawn, "Rosewood", 800.0).is_some(), "{drawn:?}");
        app.backend.shutdown();
    }

    /// Reversing Expand Lyrics mid-morph keeps the controls where they are,
    /// instead of jumping to the mirrored ease.
    #[cfg(feature = "demo")]
    #[test]
    fn reversing_expand_lyrics_keeps_the_controls_in_place() {
        let (ctx, mut app, _) = lyrics_panel_app("lyrics-card-expand-reverse");
        let size = egui::vec2(1280.0, 900.0);
        for _ in 0..40 {
            card_frame(&ctx, &mut app, Vec::new(), size);
        }
        let (buttons, _) = card_frame(&ctx, &mut app, Vec::new(), size);
        let docked = find(&buttons, "Expand lyrics", 800.0)
            .expect("the card offers Expand")
            .top();
        app.apply(Action::ToggleNowPlayingLyricsExpanded, &ctx);
        let mut last_top = None;
        for _ in 0..8 {
            let (buttons, _) = card_frame(&ctx, &mut app, Vec::new(), size);
            last_top = find(&buttons, "Collapse lyrics", 800.0).map(|rect| rect.top());
        }
        let before = last_top.expect("collapse shows while expanding");
        app.apply(Action::ToggleNowPlayingLyricsExpanded, &ctx);
        let (buttons, _) = card_frame(&ctx, &mut app, Vec::new(), size);
        let after = find(&buttons, "Expand lyrics", 800.0)
            .or_else(|| find(&buttons, "Collapse lyrics", 800.0))
            .expect("the control stays reachable while reversing")
            .top();
        assert!(
            after + 2.0 >= before,
            "the controls jumped further expanded from {before} to {after}"
        );
        assert!(
            after < docked - 8.0,
            "the controls jumped back to the dock from {before} to {after}"
        );
        app.backend.shutdown();
    }

    /// Opening Lyrics view from the expanded card puts the Now Playing
    /// column back at once, instead of fading it with the leftover morph.
    #[cfg(feature = "demo")]
    #[test]
    fn opening_lyrics_view_from_the_expanded_card_shows_the_column() {
        let (ctx, mut app, _) = lyrics_panel_app("lyrics-card-expand-to-view");
        let size = egui::vec2(1280.0, 900.0);
        app.motion.set(false);
        for _ in 0..8 {
            card_frame(&ctx, &mut app, Vec::new(), size);
        }
        app.apply(Action::ToggleNowPlayingLyricsExpanded, &ctx);
        for _ in 0..40 {
            card_frame(&ctx, &mut app, Vec::new(), size);
        }
        let (_, drawn) = card_frame(&ctx, &mut app, Vec::new(), size);
        assert!(find(&drawn, "Rosewood", 800.0).is_none(), "{drawn:?}");
        app.apply(Action::ToggleLyricsPanel, &ctx);
        let (_, drawn) = card_frame(&ctx, &mut app, Vec::new(), size);
        assert!(app.show_lyrics_panel, "the Lyrics view opens");
        assert!(
            find(&drawn, "Rosewood", 800.0).is_some(),
            "the song returns at once: {drawn:?}"
        );
        assert!(
            find(&drawn, "Next up", 800.0).is_some(),
            "Next up returns at once: {drawn:?}"
        );
        app.backend.shutdown();
    }

    /// From the narrowest panel to the widest, the card keeps its title
    /// clear of its controls, the controls and words inside the panel and
    /// on screen, compact and expanded.
    #[cfg(feature = "demo")]
    #[test]
    fn the_lyrics_card_fits_narrow_and_wide_panels() {
        let size = egui::vec2(1600.0, 900.0);
        let sung = "But the night is wide and the road is long";
        for width in [280.0, 360.0, 640.0] {
            let (ctx, mut app, _) =
                lyrics_panel_app_sized(&format!("lyrics-card-fit-{width}"), width, size);
            // Held, or a slow run of the tests sings past the line looked for.
            if let Some(remote) = &mut app.remote {
                remote.state.is_playing = false;
            }
            app.motion.set(true);
            for expanded in [false, true] {
                app.now_playing_lyrics_expanded = expanded;
                let mut frame = card_frame(&ctx, &mut app, Vec::new(), size);
                for _ in 0..30 {
                    frame = card_frame(&ctx, &mut app, Vec::new(), size);
                }
                let (buttons, drawn) = frame;
                let left = size.x - width;
                let what = format!("{width} expanded {expanded}");
                let grow = if expanded {
                    "Collapse lyrics"
                } else {
                    "Expand lyrics"
                };
                let controls: Vec<egui::Rect> = ["Lyrics settings", grow, "Lyrics view"]
                    .iter()
                    .map(|label| {
                        *find(&buttons, label, left)
                            .unwrap_or_else(|| panic!("{what}: {label} in {buttons:?}"))
                    })
                    .collect();
                for (control, next) in controls.iter().zip(controls.iter().skip(1)) {
                    assert!(control.right() <= next.left(), "{what}: {controls:?}");
                }
                for control in &controls {
                    assert!(
                        control.left() >= left + 14.0
                            && control.right() <= size.x - 14.0
                            && control.bottom() <= size.y,
                        "{what}: {control:?}"
                    );
                }
                if !expanded {
                    let title = *find(&drawn, "Lyrics", left).expect("the title shows");
                    assert!(title.right() <= controls[0].left(), "{what}: {title:?}");
                    // The panel's 16 px margin and 8 px seam, then the header inset.
                    assert_eq!(title.left(), left + 24.0 + 16.0, "{what}");
                }
                let line = *find(&drawn, sung, left)
                    .unwrap_or_else(|| panic!("{what}: the sung line in {drawn:?}"));
                assert!(
                    line.left() >= left + 24.0 && line.right() <= size.x - 14.0,
                    "{what}: {line:?}"
                );
                assert!(line.bottom() <= size.y, "{what}: {line:?}");
                assert!(line.top() > controls[1].bottom(), "{what}: {line:?}");
            }
            app.backend.shutdown();
        }
    }

    /// Turning the retired header setting off leaves the Now Playing panel
    /// unchanged: the song always sits above its lyrics card.
    #[cfg(feature = "demo")]
    #[test]
    fn now_playing_always_keeps_the_song_above_its_card() {
        let (ctx, mut app, size) = lyrics_panel_app("lyrics-panel-brief");
        // Held, or a slow run of the tests sings past the line looked for.
        if let Some(remote) = &mut app.remote {
            remote.state.is_playing = false;
        }
        app.settings.lyrics_now_playing_header = false;
        let drawn = view_frame_sized(&ctx, &mut app, Vec::new(), App::frame_ui, size);
        let song = drawn
            .iter()
            .find(|(t, r)| t == "Rosewood" && r.left() > 700.0)
            .expect("the song row always shows")
            .1;
        let sung = drawn
            .iter()
            .find(|(t, _)| t == "But the night is wide and the road is long")
            .expect("the sung line is drawn")
            .1;
        assert!(sung.top() > song.bottom(), "{sung:?} under {song:?}");
        assert!(
            !drawn
                .iter()
                .any(|(t, r)| t == "Next up" && r.left() > 700.0),
            "Next up stays hidden when the card is shown: {drawn:?}"
        );
        app.backend.shutdown();
    }

    /// Previous sends the next change of cover in from the left; Next, like
    /// a song that ends, from the right. The Now Playing panel draws its
    /// cover through the change either way.
    #[cfg(feature = "demo")]
    #[test]
    fn skips_say_which_way_the_cover_changes() {
        use crate::ui::lyrics::CoverDirection;
        let (ctx, mut app) = accessible_app("cover-direction");
        app.show_now_playing_panel = true;
        frame(&ctx, &mut app);
        assert_eq!(app.cover_skip, None);
        app.actions.push(Action::Previous);
        frame(&ctx, &mut app);
        assert_eq!(
            app.cover_skip.map(|(direction, _)| direction),
            Some(CoverDirection::Backward)
        );
        app.actions.push(Action::Next);
        frame(&ctx, &mut app);
        frame(&ctx, &mut app);
        assert_eq!(
            app.cover_skip.map(|(direction, _)| direction),
            Some(CoverDirection::Forward)
        );
        app.backend.shutdown();
    }

    /// The album line under the artists is off by default, as Spicy's
    /// NowBar has none, and shows with Album set to Under the artists.
    #[cfg(feature = "demo")]
    #[test]
    fn the_now_playing_album_line_follows_its_setting() {
        let (ctx, mut app, size) = lyrics_panel_app("lyrics-panel-album-line");
        let album = app
            .now_playing()
            .map(|now| now.album_name)
            .expect("the demo plays a song");
        assert!(!album.is_empty(), "the demo song names its album");
        let album_line = |app: &mut App| {
            let drawn = view_frame_sized(&ctx, app, Vec::new(), App::frame_ui, size);
            let song = drawn
                .iter()
                .find(|(t, r)| t == "Rosewood" && r.left() > 700.0)
                .expect("the song row shows")
                .1;
            // Under the title, so the header's playing-from name does not
            // count.
            drawn
                .iter()
                .any(|(t, r)| t == &album && r.left() > 700.0 && r.top() > song.bottom())
        };
        assert!(!album_line(&mut app), "no album line by default");
        app.settings.lyrics_now_playing_album = crate::settings::NowPlayingAlbum::UnderArtist;
        assert!(album_line(&mut app), "the album shows under the artists");
        app.backend.shutdown();
    }

    /// A line's romanisation is drawn in place of its words only with
    /// Romanisation set to Replace the line; under each line, the default,
    /// and with translations and romanisations off, the words stay.
    #[cfg(feature = "demo")]
    #[test]
    fn a_romanisation_replaces_its_line_only_when_chosen() {
        let (ctx, mut app, size) = lyrics_panel_app("lyrics-romanisation");
        if let Some(remote) = &mut app.remote {
            remote.state.is_playing = false;
        }
        // The stage draws either text the same way, so plain letters do.
        app.lyrics = Loadable::Loaded(Some(std::sync::Arc::new(crate::lyrics::Lyrics {
            lines: vec![
                crate::lyrics::Line {
                    transliterated: Some("Romanised line".into()),
                    ..crate::lyrics::Line::new(Some(80_000), "Original line")
                },
                crate::lyrics::Line::new(Some(82_000), "Plain line"),
            ],
            synced: true,
            ..Default::default()
        })));
        let drawn = |app: &mut App| -> Vec<String> {
            // A changed setting builds the stage again; let it settle.
            for _ in 0..2 {
                view_frame_sized(&ctx, app, Vec::new(), App::frame_ui, size);
            }
            view_frame_sized(&ctx, app, Vec::new(), App::frame_ui, size)
                .into_iter()
                .map(|(text, _)| text)
                .collect()
        };
        let has = |lines: &[String], text: &str| lines.iter().any(|line| line == text);

        let under = drawn(&mut app);
        assert!(has(&under, "Original line"), "{under:?}");
        assert!(!has(&under, "Romanised line"), "{under:?}");

        app.settings.lyrics_romanization_display = crate::settings::RomanizationDisplay::Replace;
        let replaced = drawn(&mut app);
        assert!(has(&replaced, "Romanised line"), "{replaced:?}");
        assert!(!has(&replaced, "Original line"), "{replaced:?}");
        assert!(has(&replaced, "Plain line"), "{replaced:?}");

        app.settings.lyrics_show_translations = false;
        let off = drawn(&mut app);
        assert!(has(&off, "Original line"), "{off:?}");
        assert!(!has(&off, "Romanised line"), "{off:?}");
        app.backend.shutdown();
    }

    /// `lyrics-romanised` gives the sample song a romanisation on every
    /// syllable, which stays under the words; `lyrics-romanised-replace`
    /// draws it in their place, word by word.
    #[cfg(feature = "demo")]
    #[test]
    fn the_romanised_sample_reads_under_the_words_or_in_their_place() {
        let sung = "Но ночь широка, и дорога длинна";
        let romanised = "No noch shiroka, i doroga dlinna";
        for (show, drawn, absent) in [
            ("lyrics,lyrics-romanised", sung, romanised),
            ("lyrics,lyrics-romanised-replace", romanised, sung),
        ] {
            let (ctx, mut app) = accessible_app("lyrics-romanised-sample");
            apply_flags(&mut app, None, Some(show));
            app.local_ready = false;
            app.remote.as_mut().expect("demo playback").state.is_playing = false;
            let mut lines = Vec::new();
            for _ in 0..8 {
                lines = view_frame_sized(
                    &ctx,
                    &mut app,
                    vec![],
                    App::frame_ui,
                    egui::vec2(1400.0, 900.0),
                );
            }
            assert!(
                lines.iter().any(|(text, _)| text == drawn),
                "{show} draws {drawn}: {lines:?}"
            );
            assert!(
                !lines.iter().any(|(text, _)| text == absent),
                "{show} leaves {absent} out: {lines:?}"
            );
            // A long word is sung in two syllables, each with its own share
            // of the romanisation, and the English words are the translation.
            let Loadable::Loaded(Some(lyrics)) = &app.lyrics else {
                panic!("the sample lyrics are loaded");
            };
            let syllables = lyrics.lines[8]
                .syllables
                .iter()
                .filter_map(|syllable| syllable.transliterated.as_deref())
                .collect::<Vec<_>>();
            assert_eq!(
                syllables,
                ["Kofe", "osty", "vaet", "v", "podsta", "kannike"]
            );
            assert_eq!(
                lyrics.lines[8].translated.as_deref(),
                Some("Coffee going cold in the cup holder")
            );
            app.backend.shutdown();
        }
    }

    /// Full screen keeps a volume in every layout with controls: the dock's
    /// slider, and the bar on the cover's hover veil, which a screen reader
    /// finds under the same name.
    #[cfg(feature = "demo")]
    #[test]
    fn full_screen_volume_is_named_on_the_cover() {
        use egui::accesskit::Role;
        let (ctx, mut app) = accessible_app("fullscreen-cover-volume");
        app.show_lyrics_panel = true;
        app.lyrics_uri = app.now_playing().map(|now| now.uri);
        app.lyrics = Loadable::Loaded(Some(std::sync::Arc::new(word_sample_lyrics())));
        app.lyrics_fullscreen = Some(false);
        assert!(
            app.now_playing().is_some_and(|now| now.can_set_volume),
            "the demo player takes volume"
        );
        let label = crate::i18n::gettext(app.locale, "Volume (%)");
        let volume_on_left = |tree: &egui::accesskit::TreeUpdate| {
            tree.nodes.iter().any(|(_, node)| {
                node.role() == Role::Slider
                    && node.label() == Some(label.as_ref())
                    && node.bounds().is_some_and(|b| b.x1 < 640.0)
            })
        };
        for _ in 0..3 {
            let _ = accessible_frame_height(&ctx, &mut app, Vec::new(), 900.0);
        }
        // Sweep the song's half until the pointer is over the cover.
        let mut found = false;
        'sweep: for x in (60..620).step_by(40) {
            for y in (240..620).step_by(60) {
                let at = egui::pos2(x as f32, y as f32);
                for _ in 0..12 {
                    let tree = accessible_frame_height(
                        &ctx,
                        &mut app,
                        vec![egui::Event::PointerMoved(at)],
                        900.0,
                    );
                    if volume_on_left(&tree) {
                        found = true;
                        break 'sweep;
                    }
                }
            }
        }
        assert!(found, "the cover's volume bar is a named slider");
        app.backend.shutdown();
    }

    /// A full-screen app beside the Lyrics view's words, without a Canvas, so
    /// the song's half shows the cover.
    #[cfg(feature = "demo")]
    fn full_screen_cover_app(name: &str) -> (egui::Context, App) {
        let (ctx, mut app) = accessible_app(name);
        app.backend.set_offline(true);
        app.settings.lyrics_canvas = false;
        app.show_lyrics_panel = true;
        app.lyrics_uri = app.now_playing().map(|now| now.uri);
        app.lyrics = Loadable::Loaded(Some(std::sync::Arc::new(word_sample_lyrics())));
        app.lyrics_fullscreen = Some(false);
        (ctx, app)
    }

    /// Where a screen reader finds a node named `label` in `role`, for
    /// each one in the tree.
    #[cfg(feature = "demo")]
    fn accessible_bounds(
        tree: &egui::accesskit::TreeUpdate,
        label: &str,
        role: egui::accesskit::Role,
    ) -> Vec<egui::Rect> {
        tree.nodes
            .iter()
            .filter(|(_, node)| node.role() == role && node.label() == Some(label))
            .filter_map(|(_, node)| node.bounds())
            .map(|b| {
                egui::Rect::from_min_max(
                    egui::pos2(b.x0 as f32, b.y0 as f32),
                    egui::pos2(b.x1 as f32, b.y1 as f32),
                )
            })
            .collect()
    }

    /// The Now Playing panel's cover has no play button, transport, heart or
    /// volume under the pointer: the player bar has them (owner decision
    /// 2026-12-19). Full screen's cover keeps Spicy's controls.
    #[cfg(feature = "demo")]
    #[test]
    fn only_the_full_screen_cover_has_controls() {
        use egui::accesskit::Role;
        let (ctx, mut app) = accessible_app("now-playing-cover-controls");
        app.backend.set_offline(true);
        app.settings.lyrics_canvas = false;
        app.show_now_playing_panel = true;
        app.lyrics = Loadable::Loaded(Some(std::sync::Arc::new(word_sample_lyrics())));
        let labels: Vec<String> = ["Play", "Pause", "Shuffle", "Next"]
            .into_iter()
            .map(|source| crate::i18n::gettext(app.locale, source).into_owned())
            .collect();
        let controls_in = |tree: &egui::accesskit::TreeUpdate, area: egui::Rect| {
            labels.iter().any(|label| {
                accessible_bounds(tree, label, Role::Button)
                    .iter()
                    .any(|rect| area.contains(rect.center()))
            })
        };
        for _ in 0..30 {
            let _ = accessible_frame_height(&ctx, &mut app, Vec::new(), 900.0);
        }
        // The panel is the window's right 360 points; its cover is at the
        // top, over the song and the lyrics card.
        let panel = egui::Rect::from_min_max(egui::pos2(880.0, 0.0), egui::pos2(1280.0, 520.0));
        for x in (920..1260).step_by(60) {
            for y in (80..480).step_by(60) {
                let at = egui::pos2(x as f32, y as f32);
                for _ in 0..3 {
                    let tree = accessible_frame_height(
                        &ctx,
                        &mut app,
                        vec![egui::Event::PointerMoved(at)],
                        900.0,
                    );
                    assert!(
                        !controls_in(&tree, panel),
                        "no controls over the Now Playing cover with the pointer at {at:?}"
                    );
                }
            }
        }
        app.backend.shutdown();

        let (ctx, mut app) = full_screen_cover_app("fullscreen-cover-controls");
        let song_half = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(640.0, 900.0));
        let mut found = false;
        'sweep: for x in (60..620).step_by(40) {
            for y in (240..620).step_by(60) {
                let at = egui::pos2(x as f32, y as f32);
                for _ in 0..12 {
                    let tree = accessible_frame_height(
                        &ctx,
                        &mut app,
                        vec![egui::Event::PointerMoved(at)],
                        900.0,
                    );
                    if controls_in(&tree, song_half) {
                        found = true;
                        break 'sweep;
                    }
                }
            }
        }
        assert!(
            found,
            "full screen's cover shows its controls under the pointer"
        );
        app.backend.shutdown();
    }

    /// Timeline outside the cover, on by default as Spicy's Timeline Outside
    /// Media Box: full screen's progress bar shows under the cover with no
    /// pointer near it. Off, it waits unseen on the cover's controls, where
    /// a screen reader still finds it.
    #[cfg(feature = "demo")]
    #[test]
    fn full_screen_progress_bar_stays_in_view_outside_the_cover() {
        use egui::accesskit::Role;
        for outside in [true, false] {
            let (ctx, mut app) = full_screen_cover_app(&format!("fullscreen-timeline-{outside}"));
            app.settings.lyrics_timeline_outside_cover = outside;
            let label = crate::i18n::gettext(app.locale, "Playback position (%)");
            for _ in 0..60 {
                let _ = accessible_frame_height(&ctx, &mut app, Vec::new(), 900.0);
            }
            let tree = accessible_frame_height(&ctx, &mut app, Vec::new(), 900.0);
            let bars: Vec<egui::Rect> = accessible_bounds(&tree, &label, Role::Slider)
                .into_iter()
                .filter(|rect| rect.right() < 640.0)
                .collect();
            if outside {
                let bar = bars.first().expect("the progress bar shows at rest");
                // Under the cover, which is centred on the screen's middle.
                assert!(bar.top() > 450.0, "under the cover: {bar:?}");
            } else {
                let bar = bars.first().expect("a screen reader finds it at rest");
                assert!(bar.bottom() < 700.0, "on the cover: {bar:?}");
                let (_, dark) = cover_frames(&ctx, &mut app, vec![], 2);
                assert_eq!(dark, 0, "nothing of it is drawn");
            }
            app.backend.shutdown();
        }
    }

    /// With the Volume slider setting off, full screen's cover controls
    /// leave the volume out and keep the transport.
    #[cfg(feature = "demo")]
    #[test]
    fn full_screen_volume_slider_can_be_turned_off() {
        use egui::accesskit::Role;
        let (ctx, mut app) = full_screen_cover_app("fullscreen-volume-off");
        app.settings.lyrics_volume_slider = false;
        let volume = crate::i18n::gettext(app.locale, "Volume (%)");
        let shuffle = crate::i18n::gettext(app.locale, "Shuffle");
        let mut found = false;
        'sweep: for x in (60..620).step_by(40) {
            for y in (240..620).step_by(60) {
                let at = egui::pos2(x as f32, y as f32);
                for _ in 0..12 {
                    let tree = accessible_frame_height(
                        &ctx,
                        &mut app,
                        vec![egui::Event::PointerMoved(at)],
                        900.0,
                    );
                    assert!(
                        !accessible_bounds(&tree, &volume, Role::Slider)
                            .iter()
                            .any(|rect| rect.right() < 640.0),
                        "no volume on the song's half"
                    );
                    if accessible_bounds(&tree, &shuffle, Role::CheckBox)
                        .iter()
                        .any(|rect| rect.right() < 640.0)
                    {
                        found = true;
                        break 'sweep;
                    }
                }
            }
        }
        assert!(found, "the cover's transport still shows");
        app.backend.shutdown();
    }

    /// View controls position, Spicy's: the Lyrics view's buttons sit at the
    /// top, or at the foot beside the lyrics and Up Next switch.
    #[cfg(feature = "demo")]
    #[test]
    fn the_lyrics_view_buttons_follow_the_view_controls_position() {
        use egui::accesskit::Role;
        let (ctx, mut app) = accessible_app("lyrics-view-controls-position");
        app.backend.set_offline(true);
        app.show_lyrics_panel = true;
        app.show_now_playing_panel = false;
        app.lyrics_uri = app.now_playing().map(|now| now.uri);
        app.lyrics = Loadable::Loaded(Some(std::sync::Arc::new(word_sample_lyrics())));
        let settings = crate::i18n::gettext(app.locale, "Lyrics settings");
        let up_next = crate::i18n::gettext(app.locale, "Up next");
        let find = |app: &mut App, label: &str| {
            for _ in 0..10 {
                let _ = accessible_frame_height(&ctx, app, Vec::new(), 900.0);
            }
            let tree = accessible_frame_height(&ctx, app, Vec::new(), 900.0);
            accessible_bounds(&tree, label, Role::Button)
                .into_iter()
                .find(|rect| rect.left() > 300.0 && rect.bottom() < 830.0)
        };
        let top = find(&mut app, &settings).expect("the pill shows at the top");
        app.settings.lyrics_view_controls_position = crate::settings::ViewControlsPosition::Bottom;
        let bottom = find(&mut app, &settings).expect("the pill shows at the foot");
        let switch = find(&mut app, &up_next).expect("the lyrics and Up Next switch shows");
        assert!(
            bottom.top() > top.bottom() + 200.0,
            "the pill moves down: {top:?} to {bottom:?}"
        );
        assert!(
            (bottom.center().y - switch.center().y).abs() < 4.0,
            "level with the switch: {bottom:?} and {switch:?}"
        );
        assert!(
            bottom.right() <= switch.left(),
            "clear of the switch: {bottom:?} and {switch:?}"
        );
        app.backend.shutdown();
    }

    /// The gear in full screen lyrics opens its settings rather than passing
    /// the click to the words underneath, which used to tap the top line and
    /// seek back to it.
    #[cfg(feature = "demo")]
    #[test]
    fn full_screen_settings_open_without_seeking_the_lyrics() {
        use egui::accesskit::Role;
        let (ctx, mut app) = accessible_app("fullscreen-settings");
        app.show_lyrics_panel = true;
        app.lyrics_uri = app.now_playing().map(|now| now.uri);
        app.lyrics = Loadable::Loaded(Some(std::sync::Arc::new(word_sample_lyrics())));
        app.local.position_ms = 80_400;
        app.local.position_at = None;
        app.lyrics_fullscreen = Some(false);
        for _ in 0..3 {
            let _ = accessible_frame_height(&ctx, &mut app, Vec::new(), 900.0);
        }
        let tree = accessible_frame_height(&ctx, &mut app, Vec::new(), 900.0);
        let gear_label = crate::i18n::gettext(app.locale, "Lyrics settings");
        // The full screen gear, in the controls' pill over the page.
        let gear = tree
            .nodes
            .iter()
            .find(|(_, node)| {
                node.role() == Role::Button && node.label() == Some(gear_label.as_ref())
            })
            .expect("the gear is a button")
            .1
            .bounds()
            .expect("the gear has bounds");
        let at = egui::pos2(
            ((gear.x0 + gear.x1) / 2.0) as f32,
            ((gear.y0 + gear.y1) / 2.0) as f32,
        );
        app.actions.clear();
        let _ = accessible_frame_height(&ctx, &mut app, vec![egui::Event::PointerMoved(at)], 900.0);
        let _ = accessible_frame_height(
            &ctx,
            &mut app,
            pointer_click(at, egui::PointerButton::Primary),
            900.0,
        );
        assert!(
            !app.actions
                .iter()
                .any(|action| matches!(action, Action::Seek(_))),
            "the gear click must not seek: {:?}",
            app.actions
        );
        assert!(
            !app.milkdrop_behind_lyrics(),
            "the gear click is not a backdrop switch"
        );
        let painted = view_frame_sized(
            &ctx,
            &mut app,
            Vec::new(),
            App::frame_ui,
            egui::vec2(1280.0, 900.0),
        );
        let spring = crate::i18n::pgettext(app.locale, "lyrics style", "Spring");
        let all = crate::i18n::gettext(app.locale, "All settings…");
        let spacing = crate::i18n::gettext(app.locale, "Line spacing");
        assert!(
            painted
                .iter()
                .any(|(text, _)| text == &spring || text == &all),
            "the popup opens at {at:?}: {painted:?}"
        );
        assert!(
            painted.iter().any(|(text, _)| text == &spacing),
            "the popup offers line spacing: {painted:?}"
        );
        app.backend.shutdown();
    }

    /// The Lyrics view keeps the sidebar and puts the playing song and its
    /// queue in the Now Playing panel beside the centred words.
    #[cfg(feature = "demo")]
    #[test]
    fn lyrics_view_keeps_the_sidebar_and_now_playing_column() {
        let (ctx, mut app) = accessible_app("lyrics-split");
        app.show_lyrics_panel = true;
        app.show_now_playing_panel = true;
        app.lyrics_uri = app.now_playing().map(|now| now.uri);
        app.lyrics = Loadable::Loaded(Some(std::sync::Arc::new(word_sample_lyrics())));
        app.local.position_ms = 80_400;
        app.local.position_at = None;
        // Held, or a slow run of the tests sings past the line looked for.
        if let Some(remote) = &mut app.remote {
            remote.state.is_playing = false;
            remote.state.progress_ms = Some(80_400);
        }
        let size = egui::vec2(1400.0, 900.0);
        for _ in 0..5 {
            view_frame_sized(&ctx, &mut app, Vec::new(), App::frame_ui, size);
        }
        let painted = view_frame_sized(&ctx, &mut app, Vec::new(), App::frame_ui, size);
        // Home and Search sit in the top bar now; the Library heading
        // shows the sidebar stayed.
        for text in [
            "Your Library",
            "Next up",
            "But the night is wide and the road is long",
        ] {
            assert!(
                painted.iter().any(|(drawn, _)| drawn == text),
                "the Lyrics view draws {text}: {painted:?}"
            );
        }
        let sung = painted
            .iter()
            .find(|(drawn, _)| drawn == "But the night is wide and the road is long")
            .expect("the sung line is drawn")
            .1;
        let next_up = painted
            .iter()
            .find(|(drawn, _)| drawn == "Next up")
            .expect("Next up is drawn")
            .1;
        assert!(
            sung.right() < next_up.left(),
            "words sit left of the Now Playing column: {sung:?} vs {next_up:?}"
        );
        // Folding the Now Playing column away still leaves the words.
        app.apply(Action::ToggleNowPlayingPanel, &ctx);
        // The panel slides out over a few frames before it is gone.
        for _ in 0..30 {
            view_frame_sized(&ctx, &mut app, Vec::new(), App::frame_ui, size);
        }
        let painted = view_frame_sized(&ctx, &mut app, Vec::new(), App::frame_ui, size);
        assert!(
            !painted.iter().any(|(drawn, _)| drawn == "Next up"),
            "the column is gone: {painted:?}"
        );
        assert!(
            painted
                .iter()
                .any(|(drawn, _)| drawn == "But the night is wide and the road is long"),
            "the words stay: {painted:?}"
        );
        assert!(app.show_lyrics_panel, "the Lyrics view stays");
        // Choosing a page in the sidebar leaves the Lyrics view for it.
        app.apply(Action::Open(Page::Search), &ctx);
        assert!(!app.show_lyrics_panel);
        app.backend.shutdown();
    }

    #[cfg(feature = "demo")]
    #[test]
    fn holding_c_previews_credits_without_seeking() {
        check_credit_preview("lyrics-peek-credits", "lyrics", "@demo_sync");
    }

    #[cfg(feature = "demo")]
    #[test]
    fn holding_c_temporarily_reveals_hidden_provider_credits() {
        check_credit_preview(
            "lyrics-peek-provider",
            "lyrics-credits",
            "Lyrics from LRCLIB",
        );
    }

    #[cfg(feature = "demo")]
    fn check_credit_preview(name: &str, surface: &str, label: &str) {
        let (ctx, mut app) = accessible_app(name);
        apply_flags(&mut app, None, Some(surface));
        if surface == "lyrics-credits" {
            // At the end of the song the footer would normally be in view.
            assert!(!app.settings.lyrics_show_credits);
            let mut lyrics = word_sample_lyrics();
            lyrics.attribution = Some(crate::lyrics::Attribution {
                source: crate::lyrics::LRCLIB_SOURCE.into(),
                ..Default::default()
            });
            app.lyrics = Loadable::Loaded(Some(Arc::new(lyrics)));
        }
        app.local_ready = false;
        let remote = &mut app.remote.as_mut().expect("demo playback").state;
        remote.is_playing = false;
        let position = remote.progress_ms.expect("demo position");
        let size = egui::vec2(1400.0, 900.0);
        let key = |pressed| egui::Event::Key {
            key: egui::Key::C,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        for _ in 0..10 {
            view_frame_sized(&ctx, &mut app, vec![], App::frame_ui, size);
        }
        for pressed in [true, false] {
            let drawn = view_frame_sized(&ctx, &mut app, vec![key(pressed)], App::frame_ui, size);
            assert_eq!(
                drawn.iter().any(|(text, rect)| text.contains(label)
                    && rect.intersects(egui::Rect::from_min_size(egui::Pos2::ZERO, size))),
                pressed
            );
            // frame_ui already applied any queued seeks, including on key release.
            assert_eq!(app.now_playing().unwrap().position_ms, position);
        }
        app.backend.shutdown();
    }

    #[cfg(feature = "demo")]
    #[test]
    fn community_credits_survive_hiding_optional_credits() {
        let (ctx, mut app) = accessible_app("lyrics-credits");
        apply_flags(&mut app, None, Some("lyrics-credits"));
        assert!(!app.settings.lyrics_show_credits);
        for refined in [false, true] {
            app.settings.lyrics_refined_credits = refined;
            let mut drawn = Vec::new();
            for _ in 0..8 {
                drawn = view_frame_sized(
                    &ctx,
                    &mut app,
                    vec![],
                    App::frame_ui,
                    egui::vec2(1400.0, 900.0),
                );
            }
            for label in [
                "Spicy Lyrics · Community lyrics",
                "Made by @demo_sync",
                "Uploaded by @night_driver",
            ] {
                assert!(
                    drawn.iter().any(|(text, _)| text == label),
                    "missing {label}: {drawn:?}"
                );
            }
        }
        app.backend.shutdown();
    }

    /// The load stats line sits under the credits while credits and load
    /// stats are on, and is gone when either is off.
    #[cfg(feature = "demo")]
    #[test]
    fn load_stats_follow_their_settings() {
        let (ctx, mut app) = accessible_app("lyrics-credits");
        apply_flags(&mut app, None, Some("lyrics-credits"));
        let label = "Loaded in 4ms \u{b7} from cache";
        let shown = |app: &mut App| {
            let mut drawn = Vec::new();
            for _ in 0..8 {
                drawn =
                    view_frame_sized(&ctx, app, vec![], App::frame_ui, egui::vec2(1400.0, 900.0));
            }
            drawn.iter().any(|(text, _)| text == label)
        };
        assert!(!shown(&mut app), "credits are off in this shot");
        app.settings.lyrics_show_credits = true;
        assert!(shown(&mut app));
        app.settings.lyrics_load_stats = false;
        assert!(!shown(&mut app));
        app.backend.shutdown();
    }

    /// In the last stretch of a song the Lyrics view shows the Up Next card
    /// at the foot of the words; earlier in the song it does not.
    #[cfg(feature = "demo")]
    #[test]
    fn the_up_next_card_shows_for_the_last_stretch_of_the_song() {
        let (ctx, mut app) = accessible_app("lyrics-next-up-peek");
        app.show_lyrics_panel = true;
        app.lyrics_uri = app.now_playing().map(|now| now.uri);
        app.lyrics = Loadable::Loaded(Some(std::sync::Arc::new(word_sample_lyrics())));
        let duration = app.now_playing().map_or(180_000, |now| now.duration_ms);
        let size = egui::vec2(1400.0, 900.0);
        let set_pos = |app: &mut App, ms: u32| {
            app.local.position_ms = ms;
            app.local.position_at = None;
            if let Some(remote) = &mut app.remote {
                remote.state.progress_ms = Some(ms);
            }
        };
        // Mid-song: no Up Next card over the words.
        set_pos(&mut app, 80_400);
        for _ in 0..5 {
            view_frame_sized(&ctx, &mut app, Vec::new(), App::frame_ui, size);
        }
        let painted = view_frame_sized(&ctx, &mut app, Vec::new(), App::frame_ui, size);
        assert!(
            !painted.iter().any(|(drawn, _)| drawn == "Up next"),
            "no Up Next card mid-song: {painted:?}"
        );
        // Ten seconds from the end: the card fades in at the foot, naming
        // the queued song (the demo's second track).
        set_pos(&mut app, duration.saturating_sub(10_000));
        for _ in 0..30 {
            view_frame_sized(&ctx, &mut app, Vec::new(), App::frame_ui, size);
        }
        let painted = view_frame_sized(&ctx, &mut app, Vec::new(), App::frame_ui, size);
        let card = painted
            .iter()
            .find(|(drawn, _)| drawn == "Up next")
            .expect("the Up Next card shows near the end")
            .1;
        assert!(
            card.bottom() > size.y - 220.0,
            "the card sits at the foot of the view: {card:?}"
        );
        assert!(
            painted
                .iter()
                .any(|(drawn, rect)| drawn == "Otomo" && rect.top() > card.top() - 4.0),
            "the card names the queued song: {painted:?}"
        );
        for reduced in [false, true] {
            app.motion.pin(reduced);
            app.motion.set(reduced);
            crate::motion::apply(&ctx, reduced);
            app.local.repeat = crate::player::RepeatMode::Off;
            app.remote.as_mut().unwrap().state.repeat_state = "off".into();
            for _ in 0..30 {
                view_frame_sized(&ctx, &mut app, Vec::new(), App::frame_ui, size);
            }
            let painted = view_frame_sized(&ctx, &mut app, Vec::new(), App::frame_ui, size);
            assert!(painted.iter().any(|(drawn, _)| drawn == "Up next"));
            app.local.repeat = crate::player::RepeatMode::Track;
            app.remote.as_mut().unwrap().state.repeat_state = "track".into();
            for _ in 0..if reduced { 1 } else { 30 } {
                view_frame_sized(&ctx, &mut app, Vec::new(), App::frame_ui, size);
            }
            let painted = view_frame_sized(&ctx, &mut app, Vec::new(), App::frame_ui, size);
            assert!(
                !painted.iter().any(|(drawn, _)| drawn == "Up next"),
                "Repeat One hides the timed card (reduced={reduced}): {painted:?}"
            );
        }
        app.backend.shutdown();
    }

    /// Full screen always fills the screen with lyrics only, even if an older
    /// settings file carried `lyrics_split_view = true`.
    #[cfg(feature = "demo")]
    #[test]
    fn full_screen_ignores_split_view_setting() {
        let (ctx, mut app) = accessible_app("fullscreen-ignores-split");
        app.lyrics_uri = app.now_playing().map(|now| now.uri);
        app.lyrics = Loadable::Loaded(Some(std::sync::Arc::new(word_sample_lyrics())));
        app.local.position_ms = 80_400;
        app.local.position_at = None;
        // Held, or a slow run of the tests sings past the line looked for.
        if let Some(remote) = &mut app.remote {
            remote.state.is_playing = false;
            remote.state.progress_ms = Some(80_400);
        }
        app.settings.lyrics_split_view = true;
        app.lyrics_fullscreen = Some(false);
        let size = egui::vec2(1400.0, 900.0);
        for _ in 0..5 {
            view_frame_sized(&ctx, &mut app, Vec::new(), App::frame_ui, size);
        }
        let painted = view_frame_sized(&ctx, &mut app, Vec::new(), App::frame_ui, size);
        assert!(
            !painted.iter().any(|(drawn, _)| drawn == "Home"),
            "full screen draws no sidebar: {painted:?}"
        );
        assert!(
            painted
                .iter()
                .any(|(drawn, _)| drawn == "But the night is wide and the road is long"),
            "full screen draws the words: {painted:?}"
        );
        app.backend.shutdown();
    }

    /// The player bar's cover is the sole Now Playing button and opens the
    /// panel with its lyrics card; the Lyrics button opens the Lyrics view
    /// beside Now Playing's Next up column.
    #[cfg(feature = "demo")]
    #[test]
    fn the_now_playing_button_opens_its_own_panel() {
        let (ctx, mut app) = accessible_app("now-playing-button");
        // Held, or a slow run of the tests sings past the line looked for.
        if let Some(remote) = &mut app.remote {
            remote.state.is_playing = false;
            remote.state.progress_ms = Some(80_400);
        }
        app.lyrics_uri = app.now_playing().map(|now| now.uri);
        app.lyrics = Loadable::Loaded(Some(std::sync::Arc::new(word_sample_lyrics())));
        let size = egui::vec2(1280.0, 900.0);
        for _ in 0..3 {
            view_frame_sized(&ctx, &mut app, Vec::new(), App::frame_ui, size);
        }
        // The player bar sits at the bottom of the view.
        let bar_buttons = |tree: &egui::accesskit::TreeUpdate, label: &str| {
            tree.nodes
                .iter()
                .filter(|(_, node)| {
                    node.role() == egui::accesskit::Role::Button
                        && node.label() == Some(label)
                        && node.bounds().is_some_and(|bounds| bounds.y0 > 700.0)
                })
                .map(|(id, _)| *id)
                .collect::<Vec<_>>()
        };
        let label = crate::i18n::gettext(app.locale, "Now playing");
        let tree = accessible_frame_height(&ctx, &mut app, Vec::new(), 900.0);
        let buttons = bar_buttons(&tree, label.as_ref());
        assert_eq!(
            buttons.len(),
            1,
            "the cover is the only Now playing button in the player bar"
        );
        accessible_frame_height(
            &ctx,
            &mut app,
            vec![accessible_action(
                buttons[0],
                egui::accesskit::Action::Click,
                None,
            )],
            900.0,
        );
        assert!(app.show_now_playing_panel && !app.show_lyrics_panel);
        let painted = view_frame_sized(&ctx, &mut app, Vec::new(), App::frame_ui, size);
        for text in [
            "Rosewood",
            "Bonobo",
            "Lyrics",
            "But the night is wide and the road is long",
        ] {
            assert!(
                painted.iter().any(|(drawn, _)| drawn == text),
                "the Now Playing panel draws {text}: {painted:?}"
            );
        }
        assert!(
            !painted.iter().any(|(drawn, _)| drawn == "Next up"),
            "Next up stays hidden while the card is shown: {painted:?}"
        );
        // The lyrics button opens the Lyrics view in the middle and switches
        // the Now Playing panel beside it to Next up.
        let lyrics_label = crate::i18n::gettext(app.locale, "Lyrics");
        let tree = accessible_frame_height(&ctx, &mut app, Vec::new(), 900.0);
        let lyrics_button = bar_buttons(&tree, lyrics_label.as_ref())[0];
        accessible_frame_height(
            &ctx,
            &mut app,
            vec![accessible_action(
                lyrics_button,
                egui::accesskit::Action::Click,
                None,
            )],
            900.0,
        );
        assert!(app.show_lyrics_panel && app.show_now_playing_panel);
        let painted = view_frame_sized(&ctx, &mut app, Vec::new(), App::frame_ui, size);
        for text in ["But the night is wide and the road is long", "Next up"] {
            assert!(
                painted.iter().any(|(drawn, _)| drawn == text),
                "the Lyrics view draws {text}: {painted:?}"
            );
        }
        app.backend.shutdown();
    }

    /// Line spacing moves the following lines apart without changing the
    /// height of a line, and the lyrics view follows the new layout.
    #[cfg(feature = "demo")]
    #[test]
    fn line_spacing_moves_the_lines_apart() {
        let (ctx, mut app, _) = lyrics_panel_app("lyrics-spacing");
        // Held, or a slow run of the tests sings past the line looked for.
        if let Some(remote) = &mut app.remote {
            remote.state.is_playing = false;
        }
        // At the demo's 900pt height the card under the cover and song is
        // shorter than the sung line's three wrapped rows plus the following
        // line, so the following line falls below the card body and is not
        // drawn there. Measure at a taller window, where the card shows
        // both lines; the spacing itself is what is under test.
        let size = egui::vec2(1100.0, 1400.0);
        for _ in 0..10 {
            view_frame_sized(&ctx, &mut app, Vec::new(), App::frame_ui, size);
        }
        let gap = |ctx: &egui::Context, app: &mut App| {
            let drawn = view_frame_sized(ctx, app, Vec::new(), App::frame_ui, size);
            let top = |text: &str| {
                drawn
                    .iter()
                    .find(|(drawn, _)| drawn == text)
                    .unwrap_or_else(|| panic!("{text} is drawn: {drawn:?}"))
                    .1
                    .top()
            };
            top("And there's nowhere I would rather be")
                - top("But the night is wide and the road is long")
        };
        let before = gap(&ctx, &mut app);
        app.settings.lyrics_line_spacing = 150;
        for _ in 0..10 {
            view_frame_sized(&ctx, &mut app, Vec::new(), App::frame_ui, size);
        }
        let after = gap(&ctx, &mut app);
        assert!(
            after > before + 4.0,
            "the gap grows from {before} to {after}"
        );
        app.backend.shutdown();
    }

    /// A wheel over the Now Playing card scrolls the panel, not the words:
    /// the card moves up with Next up and the artist following it, and the
    /// sung line keeps its place inside the card.
    #[cfg(feature = "demo")]
    #[test]
    fn the_now_playing_card_scrolls_with_the_panel() {
        let (ctx, mut app, size) = lyrics_panel_app("lyrics-hand");
        let sung = "But the night is wide and the road is long";
        let at =
            |drawn: &[(String, egui::Rect)]| drawn.iter().find(|(t, _)| t == sung).map(|(_, r)| *r);
        let mut time = 100.0;
        let mut step = |app: &mut App, events: Vec<egui::Event>| {
            // On a busy machine the song would move on to another line.
            app.hold_demo_playhead();
            time += 1.0 / 60.0;
            let mut output = ctx.run_ui(
                egui::RawInput {
                    time: Some(time),
                    screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                    events,
                    ..Default::default()
                },
                |ui| app.frame_ui(ui),
            );
            output.textures_delta.clear();
            lyric_lines(&ctx)
        };
        for _ in 0..30 {
            step(&mut app, Vec::new());
        }
        let rest = at(&step(&mut app, Vec::new())).expect("the sung line shows");
        step(
            &mut app,
            vec![
                egui::Event::PointerMoved(rest.center()),
                egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: egui::vec2(0.0, -200.0),
                    modifiers: egui::Modifiers::NONE,
                    phase: egui::TouchPhase::Move,
                    source: egui::MouseWheelSource::Unknown,
                },
            ],
        );
        let mut moved = None;
        for _ in 0..30 {
            moved = at(&step(&mut app, Vec::new()));
        }
        assert!(
            moved.is_none_or(|r| r.top() < rest.top() - 40.0),
            "the panel scrolls: {rest:?} to {moved:?}"
        );
        // Long after, the words have not drifted back: the panel stays where
        // the hand left it.
        for _ in 0..120 {
            step(&mut app, Vec::new());
        }
        let later = at(&step(&mut app, Vec::new()));
        assert_eq!(
            later.map(|r| r.top().round()),
            moved.map(|r| r.top().round()),
            "the panel holds its scroll"
        );
        app.backend.shutdown();
    }

    /// Full screen puts the cover on the left and the lyrics beside it,
    /// the line being sung near the middle; a narrow window stacks them.
    #[cfg(feature = "demo")]
    #[test]
    fn full_screen_lyrics_sit_beside_the_cover() {
        let (ctx, mut app, _) = lyrics_panel_app("lyrics-fullscreen-layout");
        // Held, or a slow run of the tests sings past the line looked for.
        if let Some(remote) = &mut app.remote {
            remote.state.is_playing = false;
        }
        app.apply(Action::SetLyricsFullscreen(true), &ctx);
        app.lyrics = Loadable::Loaded(Some(std::sync::Arc::new(word_sample_lyrics())));
        for (size, beside) in [
            (egui::vec2(1400.0, 900.0), true),
            (egui::vec2(900.0, 900.0), false),
        ] {
            for _ in 0..40 {
                view_frame_sized(&ctx, &mut app, Vec::new(), App::frame_ui, size);
            }
            let drawn = view_frame_sized(&ctx, &mut app, Vec::new(), App::frame_ui, size);
            let sung = drawn
                .iter()
                .find(|(t, _)| t == "But the night is wide and the road is long")
                .unwrap_or_else(|| panic!("the sung line shows at {size:?}: {drawn:?}"))
                .1;
            if beside {
                assert!(sung.left() > size.x * 0.4, "right of the cover: {sung:?}");
                assert!(
                    (sung.center().y - size.y * 0.5).abs() < size.y * 0.2,
                    "{sung:?}"
                );
            } else {
                assert!(sung.left() < size.x * 0.2, "under the bar: {sung:?}");
            }
        }
        app.backend.shutdown();
    }

    /// A song that opens on a 4.5 s instrumental intro, then three lines, a
    /// break of a little over six seconds, and two more.
    #[cfg(feature = "demo")]
    fn intro_lyrics() -> crate::lyrics::Lyrics {
        let lines = [
            (4_500, 7_000, "First lyric"),
            (7_000, 9_500, "Second lyric"),
            (9_500, 12_000, "Third lyric"),
            (18_000, 20_500, "Fourth lyric"),
            (20_500, 23_000, "Fifth lyric"),
        ];
        crate::lyrics::Lyrics {
            lines: lines
                .iter()
                .map(|&(at, next, text)| demo_word_line(at, next, text))
                .collect(),
            synced: true,
            ..Default::default()
        }
    }

    /// Pauses the song at `ms` and lets the words settle there: the lyric
    /// lines and the interlude dots of the last frame.
    #[cfg(feature = "demo")]
    #[allow(clippy::type_complexity)]
    fn lyrics_paused_at(
        ctx: &egui::Context,
        app: &mut App,
        size: egui::Vec2,
        ms: u32,
    ) -> (Vec<(String, egui::Rect)>, Vec<(egui::Rect, egui::Rect)>) {
        app.local.position_ms = ms;
        app.local.position_at = None;
        if let Some(remote) = &mut app.remote {
            remote.state.progress_ms = Some(ms);
            remote.state.is_playing = false;
        }
        let mut last = (Vec::new(), Vec::new());
        for _ in 0..45 {
            let drawn = view_frame_sized(ctx, app, Vec::new(), App::frame_ui, size);
            let dots = crate::ui::lyrics::drawn_dots(ctx);
            ctx.data_mut(|d| {
                d.remove::<Vec<(egui::Rect, egui::Rect)>>(egui::Id::unique("lyrics-dots"))
            });
            last = (drawn, dots);
        }
        last
    }

    /// The three lyrics surfaces in turn: the Now Playing card, the Lyrics
    /// view and full screen, each with the window size it is checked at.
    #[cfg(feature = "demo")]
    fn each_lyrics_surface(
        name: &str,
        mut check: impl FnMut(&str, &egui::Context, &mut App, egui::Vec2),
    ) {
        for surface in ["Now Playing card", "Lyrics view", "full screen"] {
            let (ctx, mut app, size) = lyrics_panel_app(&format!("{name}-{surface}"));
            let size = match surface {
                "Lyrics view" => {
                    app.show_lyrics_panel = true;
                    size
                }
                "full screen" => {
                    app.apply(Action::SetLyricsFullscreen(true), &ctx);
                    egui::vec2(1400.0, 900.0)
                }
                _ => size,
            };
            // After the view change, which may ask for the song's lyrics again.
            app.lyrics = Loadable::Loaded(Some(std::sync::Arc::new(intro_lyrics())));
            check(surface, &ctx, &mut app, size);
            app.backend.shutdown();
        }
    }

    /// At the start of a song with an instrumental intro the dots take the
    /// first line's place: they sit inside the row the first line rests in
    /// once it is sung, not below it (ROADMAP 7.4).
    #[cfg(feature = "demo")]
    #[test]
    fn intro_dots_sit_where_the_first_line_rests() {
        each_lyrics_surface("lyrics-intro-dots", |surface, ctx, app, size| {
            let (_, dots) = lyrics_paused_at(ctx, app, size, 1_000);
            let &(dots, view) = dots
                .first()
                .unwrap_or_else(|| panic!("{surface}: the intro shows its dots"));
            let (drawn, after) = lyrics_paused_at(ctx, app, size, 4_800);
            assert!(after.is_empty(), "{surface}: the dots close: {after:?}");
            let first = drawn
                .iter()
                .find(|(text, _)| text == "First lyric")
                .unwrap_or_else(|| panic!("{surface}: the first line shows: {drawn:?}"))
                .1;
            eprintln!(
                "{surface}: view {view:?}, dots {dots:?} ({:.3} down), first line {first:?} ({:.3} down)",
                (dots.center().y - view.top()) / view.height(),
                (first.top() - view.top()) / view.height(),
            );
            assert!(
                (first.top() - 1.0..=first.bottom() + 1.0).contains(&dots.center().y),
                "{surface}: the dots at {dots:?} sit in the first line's row {first:?}"
            );
        });
    }

    /// A break in the middle of a song opens the dots between the lines
    /// around it, and they fold away 500 ms before the next line, which the
    /// words then move to.
    #[cfg(feature = "demo")]
    #[test]
    fn interlude_dots_open_between_lines_and_close_before_the_next() {
        each_lyrics_surface("lyrics-interlude-dots", |surface, ctx, app, size| {
            let (drawn, dots) = lyrics_paused_at(ctx, app, size, 14_000);
            let &(open, _) = dots
                .first()
                .unwrap_or_else(|| panic!("{surface}: the break shows its dots"));
            let line = |drawn: &[(String, egui::Rect)], text: &str| {
                drawn
                    .iter()
                    .find(|(line, _)| line == text)
                    .unwrap_or_else(|| panic!("{surface}: {text} shows: {drawn:?}"))
                    .1
            };
            let third = line(&drawn, "Third lyric");
            let fourth = line(&drawn, "Fourth lyric");
            assert!(
                third.bottom() < open.center().y && open.center().y < fourth.top(),
                "{surface}: the dots {open:?} sit between {third:?} and {fourth:?}"
            );
            // Still open just before the last half second.
            let (_, dots) = lyrics_paused_at(ctx, app, size, 17_400);
            assert_eq!(dots.len(), 1, "{surface}: open at 17.4 s");
            let (drawn, dots) = lyrics_paused_at(ctx, app, size, 17_600);
            assert!(dots.is_empty(), "{surface}: closed at 17.6 s: {dots:?}");
            let moved = line(&drawn, "Fourth lyric");
            assert!(
                moved.top() < fourth.top() - 10.0,
                "{surface}: the words move up to the next line: {fourth:?} to {moved:?}"
            );
        });
    }

    /// The Lyrics section offers Spring and Bloom, with a separate size
    /// choice that survives switching the animation.
    #[test]
    fn lyrics_styles_are_on_the_settings_page() {
        use egui::accesskit::{Action as AccessibleAction, Role};
        let (ctx, mut app) = accessible_app("lyrics-look-presets");
        app.open(Page::Settings);
        let tree = accessible_frame_height(&ctx, &mut app, vec![], 6000.0);
        let bloom = accessible_node(&tree, "Bloom", Role::Button);
        let _ = accessible_frame_height(
            &ctx,
            &mut app,
            vec![accessible_action(bloom, AccessibleAction::Click, None)],
            6000.0,
        );
        assert_eq!(
            app.settings.lyrics_style,
            crate::settings::LyricsStyle::Bloom
        );
        let tree = accessible_frame_height(&ctx, &mut app, vec![], 6000.0);
        let size = accessible_node(&tree, "130%", Role::Button);
        let _ = accessible_frame_height(
            &ctx,
            &mut app,
            vec![accessible_action(size, AccessibleAction::Click, None)],
            6000.0,
        );
        assert_eq!(app.settings.lyrics_font_size, 130);
        app.backend.shutdown();
    }

    /// Line spacing and Canvas are in Lyrics settings; the retired Split view
    /// and Song above the lyrics switches are gone.
    #[test]
    fn lyrics_settings_omit_the_retired_split_and_header_switches() {
        let (ctx, mut app) = accessible_app("lyrics-spacing-setting");
        app.open(Page::Settings);
        let painted = view_frame_sized(
            &ctx,
            &mut app,
            Vec::new(),
            App::frame_ui,
            egui::vec2(1280.0, 12000.0),
        );
        for source in ["Line spacing", "Spotify Canvas"] {
            let label = crate::i18n::gettext(app.locale, source);
            assert!(
                painted.iter().any(|(text, _)| text == &label),
                "the Lyrics settings offer {label:?}"
            );
        }
        for source in ["Split view", "Song above the lyrics"] {
            let label = crate::i18n::gettext(app.locale, source);
            assert!(
                !painted.iter().any(|(text, _)| text == &label),
                "the Lyrics settings no longer show {label:?}"
            );
        }
        app.backend.shutdown();
    }

    /// About names the license this fork is under and links its notices, so
    /// the AGPL terms and the Spicy Lyrics source are reachable in the app.
    #[test]
    fn about_names_the_fork_license_and_offers_its_notices() {
        use egui::accesskit::Role;
        let (ctx, mut app) = accessible_app("about-license");
        app.open(Page::Settings);
        let tree = accessible_frame_height(&ctx, &mut app, vec![], 6000.0);
        accessible_node(&tree, "Licenses", Role::Button);
        let free = crate::i18n::gettext(
            app.locale,
            "Free software under the GNU AGPL v3.0. Code from Spotifast keeps its MIT license, and the lyrics view is adapted from Spicy Lyrics Mobile.",
        );
        let painted = view_frame_sized(
            &ctx,
            &mut app,
            vec![],
            App::frame_ui,
            egui::vec2(1280.0, 12000.0),
        );
        assert!(
            painted.iter().any(|(text, _)| text == &free),
            "About names the license"
        );
        app.backend.shutdown();
    }

    /// The queue names where the playing song comes from, on one row
    /// with its label: the playlist, or the song a radio is seeded by.
    /// With nothing reported, the row is not drawn.
    #[test]
    fn the_queue_names_where_the_song_plays_from() {
        let root = std::env::temp_dir().join(format!(
            "rustispot-playing-from-test-{}",
            std::process::id()
        ));
        let dirs = AppDirs {
            config: root.join("config"),
            state: root.join("state"),
            cache: root.join("cache"),
        };
        let ctx = egui::Context::default();
        let waker = crate::backend::Waker::default();
        waker.attach(&ctx);
        let mut app = App::new(
            &waker,
            dirs,
            Settings::default(),
            AppOptions {
                media_controls: false,
                restore_sign_in: false,
                tray: false,
                autostart: false,
            },
        );
        app.attach(&ctx);
        populate(&mut app);
        app.show_queue_panel = true;

        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1280.0, 800.0),
            )),
            ..Default::default()
        };
        let drawn = |app: &mut App| {
            let mut placed = Vec::new();
            // A panel applies its requested width after the first frame.
            for _ in 0..2 {
                placed.clear();
                let mut output = ctx.run_ui(input.clone(), |ui| app.frame_ui(ui));
                output.textures_delta.clear();
                fn walk(shape: &egui::epaint::Shape, placed: &mut Vec<(String, egui::Rect)>) {
                    match shape {
                        egui::epaint::Shape::Text(text) => {
                            placed.push((text.galley.job.text.clone(), text.visual_bounding_rect()))
                        }
                        egui::epaint::Shape::Vec(shapes) => {
                            shapes.iter().for_each(|shape| walk(shape, placed))
                        }
                        _ => {}
                    }
                }
                for clipped in &output.shapes {
                    walk(&clipped.shape, &mut placed);
                }
            }
            placed
        };
        let find = |placed: &[(String, egui::Rect)], label: &str| {
            placed
                .iter()
                .find(|(text, _)| text == label)
                .map(|(_, rect)| *rect)
                .unwrap_or_else(|| panic!("{label} was never drawn: {placed:?}"))
        };

        // The name sits to the right of its label on one row. The sidebar
        // draws the same playlist name elsewhere, so look beside the label.
        let beside = |placed: &[(String, egui::Rect)], text: &str| {
            let label = find(placed, "Playing from");
            placed
                .iter()
                .find(|(drawn, rect)| {
                    drawn == text
                        && (rect.center().y - label.center().y).abs() < 10.0
                        && rect.left() >= label.right()
                })
                .unwrap_or_else(|| panic!("{text} was not drawn beside its label: {placed:?}"));
        };

        // The demo plays the second playlist.
        beside(&drawn(&mut app), "Late night focus");

        // A song radio is named after its song.
        if let Some(remote) = app.remote.as_mut() {
            remote.state.context = Some(Context {
                uri: "spotify:station:track:trk0".into(),
                kind: "station".into(),
            });
        }
        beside(&drawn(&mut app), "Rosewood Radio");

        // Nothing reported, nothing named.
        if let Some(remote) = app.remote.as_mut() {
            remote.state.context = None;
        }
        let placed = drawn(&mut app);
        assert!(
            !placed.iter().any(|(text, _)| text == "Playing from"),
            "the row hides without a context"
        );
        app.backend.shutdown();
    }

    /// Staged fixture combinations never leave both right panels open,
    /// no matter the surface order: the queue wins.
    #[cfg(feature = "demo")]
    #[test]
    fn demo_surfaces_keep_a_single_panel() {
        for (i, show) in [
            "now-playing,queue",
            "queue,now-playing",
            "lyrics-now-playing,queue",
            "queue,lyrics-now-playing",
        ]
        .iter()
        .enumerate()
        {
            let (_ctx, mut app) = accessible_app(&format!("single-panel-{i}"));
            apply_flags(&mut app, None, Some(show));
            assert!(
                !(app.show_queue_panel && app.show_now_playing_panel),
                "{show} leaves both right panels open"
            );
            assert!(app.show_queue_panel, "{show} keeps the queue");
        }
    }

    /// Swap sides moves the song to the right half and the words to the
    /// left; compact mode puts the song above the words; the NowBar button
    /// hides the song.
    #[cfg(feature = "demo")]
    #[test]
    fn full_screen_swaps_sides_goes_compact_and_hides_the_nowbar() {
        let (ctx, mut app) = accessible_app("lyrics-swap-sides");
        apply_flags(&mut app, None, Some("lyrics-words-fullscreen-view"));
        let size = egui::vec2(1600.0, 900.0);
        let title = |ctx: &egui::Context, app: &mut App| {
            let mut found = None;
            for _ in 0..4 {
                found = view_frame_sized(ctx, app, Vec::new(), App::frame_ui, size)
                    .into_iter()
                    .find(|(text, _)| text == "Rosewood")
                    .map(|(_, rect)| rect);
            }
            found.expect("the song is drawn")
        };
        assert!(
            title(&ctx, &mut app).center().x < 800.0,
            "the song starts on the left"
        );
        app.apply(Action::SwapFullscreenSides, &ctx);
        assert!(
            title(&ctx, &mut app).center().x > 800.0,
            "and swaps to the right"
        );
        app.apply(Action::ToggleFullscreenCompact, &ctx);
        let compact = title(&ctx, &mut app);
        assert!(
            compact.center().y < 400.0,
            "compact puts it at the top: {compact:?}"
        );
        // The NowBar off hides the song; the words take the screen.
        app.apply(Action::ToggleFullscreenCompact, &ctx);
        app.apply(Action::ToggleFullscreenNowBar, &ctx);
        let mut drawn = Vec::new();
        for _ in 0..4 {
            drawn = view_frame_sized(&ctx, &mut app, Vec::new(), App::frame_ui, size);
        }
        assert!(
            !drawn.iter().any(|(text, _)| text == "Rosewood"),
            "the NowBar is hidden"
        );
        assert!(
            drawn
                .iter()
                .any(|(text, _)| text == "But the night is wide and the road is long"),
            "the words stay"
        );
        app.backend.shutdown();
    }

    /// While full screen's lyrics load, and when fetching them failed, the
    /// song keeps its side and the note shows in the words' half, with the
    /// retry beneath a failure.
    #[cfg(feature = "demo")]
    #[test]
    fn full_screen_keeps_the_song_on_its_side_until_there_are_words() {
        let in_half = |shapes: &[egui::epaint::ClippedShape], wanted: &str, right: bool| {
            shapes.iter().any(|shape| match &shape.shape {
                egui::Shape::Text(text) if text.galley.job.text == wanted => {
                    let x = shape.shape.visual_bounding_rect().center().x;
                    if right { x > 800.0 } else { x < 800.0 }
                }
                _ => false,
            })
        };
        for (state, below) in [
            (Loadable::Loading, None),
            (
                Loadable::Failed("Connection interrupted".into()),
                Some("Try again"),
            ),
        ] {
            let (ctx, mut app) = accessible_app("lyrics-song-side-while-loading");
            apply_flags(&mut app, None, Some("lyrics-fullscreen-view"));
            app.lyrics = state;
            let mut shapes = Vec::new();
            for frame in 0..10 {
                let mut output = ctx.run_ui(
                    egui::RawInput {
                        time: Some(f64::from(frame) / 30.0),
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(1600.0, 900.0),
                        )),
                        ..Default::default()
                    },
                    |ui| app.frame_ui(ui),
                );
                output.textures_delta.clear();
                shapes = output.shapes;
            }
            assert!(
                in_half(&shapes, "Rosewood", false),
                "the song keeps its side"
            );
            if let Some(below) = below {
                assert!(in_half(&shapes, below, true), "{below} in the words' half");
            }
            app.backend.shutdown();
        }
    }

    #[test]
    fn soloist_mode_hides_only_builtin_preferences_and_preserves_them() {
        let (ctx, mut app) = accessible_app("soloist-preferences");
        app.settings.bitrate = 160;
        app.settings.normalisation = false;
        app.settings.audio_cache_mb = 4096;
        for enabled in [true, false] {
            app.settings.soloist_enabled = enabled;
            // Soloist has an Audio quality row of its own, so this looks for
            // the built-in one by what it says.
            let text = settings_text(&ctx, &mut app, "Audio quality");
            assert_eq!(
                text.iter()
                    .any(|label| label == "Higher bitrates use more data and cache space."),
                !enabled,
                "{text:?}"
            );
            let text = settings_text(&ctx, &mut app, "Normalize volume");
            assert_eq!(
                text.iter()
                    .any(|label| label == "Keep loud and quiet tracks at a similar level."),
                !enabled,
                "{text:?}"
            );
            for title in [
                "Autoplay",
                "Gapless playback",
                "Local files",
                "Audio cache",
                "Equalizer",
                "MilkDrop",
                "Frame rate",
            ] {
                let text = settings_text(&ctx, &mut app, title);
                assert_eq!(
                    text.iter().filter(|label| *label == title).count() > 1,
                    !enabled,
                    "{title}: {text:?}"
                );
            }
            for title in [
                "Keep music playing when the window closes",
                "Start with your computer",
                "Automatic update checks",
                "Update automatically",
            ] {
                let text = settings_text(&ctx, &mut app, title);
                assert!(
                    text.iter().filter(|label| *label == title).count() > 1,
                    "{title}: {text:?}"
                );
            }
        }
        assert_eq!(app.settings.bitrate, 160);
        assert!(!app.settings.normalisation);
        assert_eq!(app.settings.audio_cache_mb, 4096);
        app.backend.shutdown();
    }

    #[test]
    fn soloist_activity_offers_authorization_for_missing_or_empty_results() {
        let (ctx, mut app) = accessible_app("soloist-activity-access");
        app.settings.soloist_enabled = true;
        app.local_ready = false;
        app.local_playback = crate::backend::LocalPlayback::Unavailable;
        for results in [
            Loadable::NotLoaded,
            Loadable::Failed("no session".into()),
            Loadable::Loaded(Vec::new()),
        ] {
            app.friends = results;
            view_frame(&ctx, &mut app, vec![], crate::ui::friends::side_panel);
            let text = view_frame(&ctx, &mut app, vec![], crate::ui::friends::side_panel);
            assert!(text.iter().any(|(s, _)| s == "Authorize"), "{text:?}");
            assert!(
                text.iter()
                    .any(|(s, _)| s == "Connect Spotify to see listening activity."),
                "{text:?}"
            );
        }
        app.backend.shutdown();
    }

    #[test]
    fn routed_soloist_shows_only_supported_audio_controls() {
        let (ctx, mut app) = accessible_app("soloist-processing");
        app.settings.soloist_enabled = true;
        app.soloist_audio = true;
        for title in ["Equalizer", "MilkDrop", "Frame rate"] {
            let text = settings_text(&ctx, &mut app, title);
            // Windows can observe the owned process but cannot apply EQ to
            // its audible output. Keep the visualizers without promising EQ.
            let supported = title != "Equalizer" || !cfg!(target_os = "windows");
            assert_eq!(
                text.iter().filter(|label| *label == title).count() > 1,
                supported,
                "{title}: {text:?}"
            );
        }
        let text = settings_text(&ctx, &mut app, "Normalize volume");
        assert!(
            !text
                .iter()
                .any(|label| label == "Keep loud and quiet tracks at a similar level."),
            "{text:?}"
        );
        for title in ["Local files", "Audio cache"] {
            let text = settings_text(&ctx, &mut app, title);
            assert_eq!(
                text.iter().filter(|label| *label == title).count(),
                1,
                "{title}: {text:?}"
            );
        }
        app.soloist_audio = false;
        assert!(!app.audio_processing_available());
        assert!(!app.visualizers_available());
        app.backend.shutdown();
    }

    #[cfg(feature = "demo")]
    #[test]
    fn soloist_drives_the_media_player_skin_visualizer() {
        let (_ctx, mut app) = accessible_app("soloist-skin-visualizer");
        app.backend.set_offline(true);
        apply_flags(&mut app, None, Some("soloist-playing,devices"));
        assert!(app.targets_own_soloist());
        assert!(!app.now_playing().unwrap().local);
        app.settings.vis = crate::settings::VisMode::Scope;
        app.winamp.tap.push(&demo_sound(), 1.0);
        // Soloist's captured sound reaches the skin like the player bar's.
        app.soloist_audio = true;
        assert!(crate::ui::winamp::skin_effect_moving(&mut app));
        // Without the capture there is nothing to show.
        app.soloist_audio = false;
        assert!(!crate::ui::winamp::skin_effect_moving(&mut app));
        app.backend.shutdown();
    }

    #[test]
    fn soloist_keeps_spotify_feature_authorization_available() {
        use crate::backend::LocalPlayback;
        let (ctx, mut app) = accessible_app("soloist-spotify-access");
        app.settings.soloist_enabled = true;
        app.selected_device = Some("own-soloist".into());
        app.local_ready = false;
        app.local_playback = LocalPlayback::Unavailable;
        for query in ["Spotify access", "lyrics", "activity", "Made for you"] {
            let text = settings_text(&ctx, &mut app, query);
            assert!(text.iter().any(|s| s == "Spotify access"), "{text:?}");
            assert!(text.iter().any(|s| s == "Authorize"), "{text:?}");
        }
        for (state, label, can_authorize) in [
            (LocalPlayback::Unavailable, "Authorize", true),
            (LocalPlayback::Failed("expired".into()), "Try again", true),
            (
                LocalPlayback::Authorizing,
                "Finish authorizing in your browser.",
                false,
            ),
            (LocalPlayback::Connecting, "Connecting to Spotify…", false),
            (
                LocalPlayback::WaitingForNetwork,
                "Waiting for network…",
                false,
            ),
            (
                LocalPlayback::Ready {
                    device_id: "built-in".into(),
                },
                "Connected",
                false,
            ),
        ] {
            app.local_playback = state;
            settings_text(&ctx, &mut app, "Spotify access");
            let text = view_frame(&ctx, &mut app, vec![], crate::ui::settings::show);
            let pos = text
                .iter()
                .find(|(s, _)| s == label)
                .expect(label)
                .1
                .center();
            app.actions.clear();
            view_frame(
                &ctx,
                &mut app,
                vec![
                    egui::Event::PointerMoved(pos),
                    egui::Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed: true,
                        modifiers: egui::Modifiers::NONE,
                    },
                    egui::Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed: false,
                        modifiers: egui::Modifiers::NONE,
                    },
                ],
                crate::ui::settings::show,
            );
            assert_eq!(
                app.actions
                    .iter()
                    .any(|a| matches!(a, Action::EnablePlayback)),
                can_authorize
            );
            assert!(
                !app.actions
                    .iter()
                    .any(|a| matches!(a, Action::UseBuiltInPlayer | Action::SetSoloist(false)))
            );
            assert!(app.settings.soloist_enabled);
            assert_eq!(app.selected_device.as_deref(), Some("own-soloist"));
        }
        app.settings.soloist_enabled = false;
        let text = settings_text(&ctx, &mut app, "lyrics");
        assert!(!text.iter().any(|s| s == "Spotify access"));
        app.backend.shutdown();
    }

    #[cfg(feature = "demo")]
    #[test]
    fn soloist_local_presentation_keeps_remote_routing_and_other_devices() {
        use egui::accesskit::Role;
        let (ctx, mut app) = accessible_app("soloist-local-ui");
        app.backend.set_offline(true);
        apply_flags(&mut app, None, Some("soloist-playing,devices"));
        // A matching name is not proof that a player belongs to this process.
        app.devices.push(Device {
            id: Some("someone-elses-soloist".into()),
            name: "RustiSpot Soloist (12345678)".into(),
            kind: "speaker".into(),
            ..Default::default()
        });
        accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        accessible_node(&tree, "This computer", Role::Button);
        accessible_node(&tree, "RustiSpot Soloist (12345678)", Role::Button);
        assert!(!tree.nodes.iter().any(|(_, n)| n.label().is_some_and(|s| {
            s.starts_with("Playing on") || s == "RustiSpot (this computer)" || s == "Audio output"
        })));
        assert!(app.targets_own_soloist());
        assert!(
            matches!(app.target(), crate::app::Target::Remote(Some(id)) if id == "demo-soloist")
        );
        assert!(
            !app.now_playing().unwrap().local,
            "Soloist cannot inherit the built-in audio/queue capabilities"
        );

        app.soloist_audio = true;
        assert!(app.visualizer_sounding(app.now_playing().as_ref()));
        assert_eq!(app.visualizer_lag(), 0);
        app.selected_device = Some("someone-elses-soloist".into());
        app.remote.as_mut().unwrap().state.device = app.devices.last().cloned();
        assert!(!app.visualizer_sounding(app.now_playing().as_ref()));
        assert_eq!(app.visualizer_lag(), crate::vis::LAG);
        accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        assert!(!app.targets_own_soloist());
        accessible_node(
            &tree,
            "Playing on RustiSpot Soloist (12345678)",
            Role::Button,
        );

        app.apply(Action::SetSoloist(false), &ctx);
        accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        accessible_node(&tree, "RustiSpot (this computer)", Role::Button);
        accessible_node(&tree, "Audio output", Role::Button);
        app.backend.shutdown();
    }

    #[cfg(feature = "demo")]
    #[test]
    fn soloist_ready_card_keeps_details_visible_and_can_switch_back() {
        if !crate::soloist::install::supported() {
            return;
        }
        use egui::accesskit::{Action as AccessibleAction, Role};
        let (ctx, mut app) = accessible_app("soloist-compact-card");
        app.backend.set_offline(true);
        apply_flags(&mut app, None, Some("soloist-ready"));
        let text = settings_text(&ctx, &mut app, "Spotify Soloist");
        assert!(text.iter().any(|s| s == "Ready on this computer."));
        assert!(text.iter().any(|s| s.starts_with("1.3.10, good until")));
        assert!(text.iter().any(|s| s == "Audio quality"));
        assert!(text.iter().any(|s| s == "Spotify access"));
        assert!(
            !text
                .iter()
                .any(|s| s == "Details" || s.contains("12345678"))
        );
        assert!(text.iter().any(|s| s == "Setup, privacy and limitations"));
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let off = accessible_node(&tree, "Turn off", Role::Button);
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(off, AccessibleAction::Click, None)],
        );
        assert!(!app.settings.soloist_enabled);
        assert!(matches!(app.soloist_status, crate::soloist::Status::Off));
        app.backend.shutdown();
    }

    #[cfg(feature = "demo")]
    #[test]
    fn connection_status_centers_the_spinner_and_translated_label_together() {
        use clap::ValueEnum;
        for &locale in crate::i18n::Locale::value_variants() {
            for (flag, message) in [
                ("connecting", "Connecting to Spotify…"),
                ("soloist-verifying", "Verifying Soloist…"),
            ] {
                let (ctx, mut app) = accessible_app("loading-status-centered");
                app.backend.set_offline(true);
                apply_flags(&mut app, None, Some(flag));
                app.locale = locale;
                for width in [760.0, 1280.0] {
                    let texts = view_frame_sized(
                        &ctx,
                        &mut app,
                        vec![],
                        App::frame_ui,
                        egui::vec2(width, 900.0),
                    );
                    let label = &texts
                        .iter()
                        .find(|(text, _)| *text == crate::i18n::gettext(locale, message))
                        .expect("connection status drawn")
                        .1;
                    let gap = ctx.style_of(egui::Theme::Dark).spacing.item_spacing.x;
                    let group_left = label.left() - 18.0 - gap;
                    let center = (group_left + label.right()) / 2.0;
                    assert!(
                        (center - width / 2.0).abs() < 1.0,
                        "{locale:?} {flag} at {width}: status centered at {center}"
                    );
                }
                app.backend.shutdown();
            }
        }
    }

    #[cfg(feature = "demo")]
    #[test]
    fn soloist_verification_uses_the_sign_in_loading_screen() {
        let (ctx, mut app) = accessible_app("soloist-verifying");
        app.backend.set_offline(true);
        apply_flags(&mut app, None, Some("soloist-verifying"));
        app.open(Page::Home);
        accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let texts = view_frame_sized(
            &ctx,
            &mut app,
            vec![],
            App::frame_ui,
            egui::vec2(1280.0, 800.0),
        );
        assert!(texts.iter().any(|(text, _)| text == "Verifying Soloist…"));
        assert!(
            texts
                .iter()
                .any(|(text, _)| text == "A native Spotify client.")
        );
        assert!(
            !tree
                .nodes
                .iter()
                .any(|(_, node)| node.label() == Some("Next"))
        );
        assert!(
            !tree
                .nodes
                .iter()
                .any(|(_, node)| node.label() == Some("Set up Soloist")),
            "waiting is no way into setup, which a saved session would remember"
        );
        assert_eq!(
            app.soloist_onboarding,
            crate::settings::SoloistOnboarding::Complete
        );
        app.backend.shutdown();
    }

    #[cfg(feature = "demo")]
    #[test]
    fn soloist_setup_is_the_first_screen_and_the_builtin_exit_works_during_pairing() {
        if !crate::soloist::install::supported() {
            return;
        }
        use crate::settings::SoloistOnboarding;
        use egui::accesskit::{Action as AccessibleAction, Role};
        let (ctx, mut app) = accessible_app("soloist-welcome");
        apply_flags(&mut app, None, Some("soloist-welcome"));
        accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let setup = accessible_node(&tree, "Set up Soloist", Role::Button);
        accessible_node(&tree, "Use the built-in player", Role::Link);
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(setup, AccessibleAction::Click, None)],
        );
        assert_eq!(app.soloist_onboarding, SoloistOnboarding::Setup);
        assert!(
            !app.settings.soloist_enabled,
            "choosing setup does not download without a key"
        );
        apply_flags(&mut app, None, Some("soloist-pairing"));
        accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let builtin = accessible_node(&tree, "Use the built-in player", Role::Link);
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(builtin, AccessibleAction::Click, None)],
        );
        assert!(!app.settings.soloist_enabled);
        assert_eq!(app.soloist_onboarding, SoloistOnboarding::Complete);
        app.backend.shutdown();
    }

    #[cfg(feature = "demo")]
    #[test]
    fn soloist_pairing_focuses_on_the_instruction_and_exact_device_name() {
        if !crate::soloist::install::supported() {
            return;
        }
        for light in [false, true] {
            for size in [egui::vec2(760.0, 720.0), egui::vec2(1240.0, 800.0)] {
                for (flag, title, instruction, waiting) in [
                    (
                        "soloist-pairing",
                        "Choose Soloist in Spotify",
                        "Open its list of devices and choose:",
                        "Waiting for Spotify…",
                    ),
                    (
                        "soloist-verifying",
                        "Almost there",
                        "Soloist is connected. Spotify is confirming it's on your account.",
                        "Verifying Soloist…",
                    ),
                ] {
                    let (ctx, mut app) = accessible_app("soloist-pairing-hierarchy");
                    app.backend.set_offline(true);
                    apply_flags(
                        &mut app,
                        None,
                        Some(&format!(
                            "soloist-onboarding,{flag}{}",
                            if light { ",light" } else { "" }
                        )),
                    );
                    for _ in 0..3 {
                        view_frame_sized(&ctx, &mut app, vec![], App::frame_ui, size);
                    }
                    let text = view_frame_sized(&ctx, &mut app, vec![], App::frame_ui, size);
                    let bounds = |label: &str| {
                        text.iter()
                            .find(|(s, _)| s == label)
                            .unwrap_or_else(|| panic!("missing {label}: {text:?}"))
                            .1
                    };
                    let title = bounds(title);
                    let instruction = bounds(instruction);
                    let device = bounds("RustiSpot Soloist (12345678)");
                    let status = bounds(waiting);
                    let fallback = bounds("Use the built-in player");
                    assert!(title.bottom() < instruction.top());
                    assert!(instruction.bottom() < device.top());
                    assert!(device.bottom() < status.top());
                    assert!(status.bottom() < fallback.top(), "fallback outside card");
                    for rect in [title, instruction, device, status, fallback] {
                        assert!(
                            rect.left() >= 0.0
                                && rect.right() <= size.x
                                && rect.top() >= 0.0
                                && rect.bottom() <= size.y,
                            "{rect:?} in {size:?}"
                        );
                    }
                    for unwanted in [
                        "Listen with Spotify Soloist",
                        "Setup, privacy and limitations",
                        "Spotify manages audio quality.",
                        "Start listening",
                    ] {
                        assert!(!text.iter().any(|(s, _)| s == unwanted), "{unwanted}");
                    }
                    assert!(!text.iter().any(|(s, _)| s.starts_with("Version ")));
                    let tree = accessible_frame(&ctx, &mut app, vec![]);
                    accessible_node(
                        &tree,
                        "Use the built-in player",
                        egui::accesskit::Role::Link,
                    );
                    app.backend.shutdown();
                }
            }
        }
    }

    #[cfg(feature = "demo")]
    #[test]
    fn soloist_pairing_wraps_a_long_device_name_without_hiding_it() {
        if !crate::soloist::install::supported() {
            return;
        }
        let (ctx, mut app) = accessible_app("soloist-long-device");
        app.backend.set_offline(true);
        apply_flags(&mut app, None, Some("soloist-onboarding,soloist-pairing"));
        let name = "RustiSpot Soloist on the living room computer (12345678)";
        app.soloist_status = crate::soloist::Status::Pairing {
            name: name.into(),
            version: "test".into(),
        };
        let size = egui::vec2(760.0, 520.0);
        for _ in 0..3 {
            view_frame_sized(&ctx, &mut app, vec![], App::frame_ui, size);
        }
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                ..Default::default()
            },
            |ui| app.frame_ui(ui),
        );
        output.textures_delta.clear();
        let text = output
            .shapes
            .iter()
            .find_map(|shape| match &shape.shape {
                egui::Shape::Text(text) if text.galley.job.text == name => Some(text),
                _ => None,
            })
            .expect("complete device name drawn");
        assert!(!text.galley.elided);
        assert!(text.galley.rows.len() > 1);
        let rect = text.galley.rect.translate(text.pos.to_vec2());
        assert!(rect.left() >= 0.0 && rect.right() <= size.x && rect.bottom() <= size.y);
        app.backend.shutdown();
    }

    #[cfg(feature = "demo")]
    #[test]
    fn soloist_verified_setup_offers_one_primary_action() {
        if !crate::soloist::install::supported() {
            return;
        }
        use egui::accesskit::{Action as AccessibleAction, Role};
        let (ctx, mut app) = accessible_app("soloist-ready-step");
        app.backend.set_offline(true);
        apply_flags(&mut app, None, Some("soloist-onboarding,soloist-ready"));
        accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let start = accessible_node(&tree, "Start listening", Role::Button);
        accessible_node(&tree, "Use the built-in player", Role::Link);
        assert_eq!(
            tree.nodes
                .iter()
                .filter(|(_, n)| n.role() == Role::Button && n.label() == Some("Start listening"))
                .count(),
            1
        );
        let text = view_frame_sized(
            &ctx,
            &mut app,
            vec![],
            App::frame_ui,
            egui::vec2(760.0, 520.0),
        );
        assert!(text.iter().any(|(s, _)| s == "Ready to listen"));
        assert!(!text.iter().any(|(s, _)| s.starts_with("Version ")
            || s == "Updates automatically."
            || s == "Setup, privacy and limitations"));
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(start, AccessibleAction::Click, None)],
        );
        assert_eq!(
            app.soloist_onboarding,
            crate::settings::SoloistOnboarding::Complete
        );
        app.backend.shutdown();
    }

    #[test]
    fn soloist_can_be_enabled_again_without_pasting_the_saved_key() {
        if !crate::soloist::install::supported() {
            return;
        }
        use egui::accesskit::{Action as AccessibleAction, Role};
        let (ctx, mut app) = accessible_app("soloist-saved-key");
        app.backend.set_offline(true);
        app.open(Page::Settings);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let button = accessible_node(&tree, "Set up Soloist", Role::Button);
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(button, AccessibleAction::Click, None)],
        );
        assert!(app.settings.soloist_enabled);
        assert!(app.soloist_key.is_empty());
        assert!(matches!(
            app.soloist_status,
            crate::soloist::Status::Starting
        ));
        assert_eq!(app.soloist_view(), crate::app::SoloistView::Setup);
        app.backend.shutdown();
    }

    /// Someone who finished setup keeps the app when Soloist stops, with the
    /// message and one way forward over it, and no key field (the page this
    /// used to be).
    #[cfg(feature = "demo")]
    #[test]
    fn a_stopped_soloist_offers_try_again_over_the_app() {
        if !crate::soloist::install::supported() {
            return;
        }
        use egui::accesskit::{Action as AccessibleAction, Role};
        let (ctx, mut app) = accessible_app("soloist-stopped-banner");
        app.backend.set_offline(true);
        apply_flags(&mut app, None, Some("soloist-error,soloist-home"));
        accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        assert_eq!(app.soloist_view(), crate::app::SoloistView::App);
        accessible_node(&tree, "Home", Role::Button);
        accessible_node(&tree, "Use the built-in player", Role::Button);
        assert!(
            !tree
                .nodes
                .iter()
                .any(|(_, node)| node.label() == Some("Download Soloist"))
        );
        let retry = accessible_node(&tree, "Try again", Role::Button);
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(retry, AccessibleAction::Click, None)],
        );
        assert!(matches!(
            app.soloist_status,
            crate::soloist::Status::Starting
        ));
        app.backend.shutdown();
    }

    /// While RustiSpot restarts the player there is nothing to press.
    #[cfg(feature = "demo")]
    #[test]
    fn a_reconnecting_soloist_asks_for_nothing() {
        let (ctx, mut app) = accessible_app("soloist-reconnecting-banner");
        app.backend.set_offline(true);
        apply_flags(&mut app, None, Some("soloist-reconnecting,soloist-home"));
        accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        assert!(
            !tree
                .nodes
                .iter()
                .any(|(_, node)| node.label() == Some("Try again"))
        );
        let text = view_frame_sized(
            &ctx,
            &mut app,
            vec![],
            App::frame_ui,
            egui::vec2(1180.0, 800.0),
        );
        assert!(text.iter().any(|(s, _)| s == "Reconnecting Soloist…"));
        app.backend.shutdown();
    }

    /// Setup says how far along it is, and a key that cannot be one never
    /// gets as far as the button (#1137 thought that button was dead).
    #[cfg(feature = "demo")]
    #[test]
    fn soloist_setup_shows_its_step_and_guards_the_key() {
        if !crate::soloist::install::supported() {
            return;
        }
        let (ctx, mut app) = accessible_app("soloist-key-step");
        app.backend.set_offline(true);
        apply_flags(&mut app, None, Some("soloist-onboarding,soloist-setup"));
        let size = egui::vec2(640.0, 800.0);
        for key in ["", "has a space"] {
            app.soloist_key = key.into();
            view_frame_sized(&ctx, &mut app, vec![], App::frame_ui, size);
            let text = view_frame_sized(&ctx, &mut app, vec![], App::frame_ui, size);
            assert!(text.iter().any(|(s, _)| s == "Step 1 of 3"));
            assert_eq!(
                text.iter()
                    .any(|(s, _)| s == "That doesn't look like a Soloist key."),
                !key.is_empty(),
            );
        }
        app.backend.shutdown();
    }

    /// Long translations stay inside the card at the narrowest window.
    #[cfg(feature = "demo")]
    #[test]
    fn soloist_setup_fits_narrow_windows_in_every_language() {
        use clap::ValueEnum;
        if !crate::soloist::install::supported() {
            return;
        }
        for &locale in crate::i18n::Locale::value_variants() {
            for flag in [
                "soloist-welcome",
                "soloist-pairing",
                "soloist-error",
                "soloist-bad-build",
            ] {
                let (ctx, mut app) = accessible_app("soloist-narrow");
                app.backend.set_offline(true);
                apply_flags(&mut app, None, Some(&format!("soloist-onboarding,{flag}")));
                app.locale = locale;
                let size = egui::vec2(640.0, 800.0);
                view_frame_sized(&ctx, &mut app, vec![], App::frame_ui, size);
                let text = view_frame_sized(&ctx, &mut app, vec![], App::frame_ui, size);
                for (label, rect) in &text {
                    assert!(
                        rect.left() >= 0.0 && rect.right() <= size.x,
                        "{locale:?} {flag}: {label} at {rect:?}"
                    );
                }
                app.backend.shutdown();
            }
        }
    }

    #[test]
    fn soloist_setup_states_render_in_both_themes() {
        let (ctx, mut app) = accessible_app("soloist");
        app.open(Page::Settings);
        for dark in [false, true] {
            app.settings.theme = if dark {
                crate::settings::ThemeChoice::Dark
            } else {
                crate::settings::ThemeChoice::Light
            };
            for status in [
                crate::soloist::Status::Off,
                crate::soloist::Status::NeedsKey,
                crate::soloist::Status::Downloading {
                    received: 5,
                    total: 10,
                },
                crate::soloist::Status::Pairing {
                    name: "RustiSpot Soloist (12345678)".into(),
                    version: "1.3".into(),
                },
                crate::soloist::Status::Ready {
                    name: "RustiSpot Soloist (12345678)".into(),
                    version: "1.3".into(),
                    expires: crate::soloist::install::now() + 86400,
                },
                crate::soloist::Status::Failed(crate::soloist::Failure::Stopped),
            ] {
                app.soloist_status = status;
                frame(&ctx, &mut app);
            }
        }
    }

    /// Every page, panel, and dialog lays out without panicking.
    #[test]
    fn every_surface_renders_headless() {
        let root =
            std::env::temp_dir().join(format!("rustispot-render-test-{}", std::process::id()));
        let dirs = AppDirs {
            config: root.join("config"),
            state: root.join("state"),
            cache: root.join("cache"),
        };
        let ctx = egui::Context::default();
        let waker = crate::backend::Waker::default();
        waker.attach(&ctx);
        let mut app = App::new(
            &waker,
            dirs,
            Settings::default(),
            AppOptions {
                media_controls: false,
                restore_sign_in: false,
                tray: false,
                autostart: false,
            },
        );
        app.attach(&ctx);
        populate(&mut app);
        // These frames never advance the clock or take pictures.
        app.reveal_theme_changes = false;

        let pages = [
            Page::Home,
            Page::TopSongs,
            Page::Search,
            Page::LikedSongs,
            Page::Albums,
            Page::Artists,
            Page::Podcasts,
            Page::Episodes,
            Page::Playlist("pl1".into()),
            Page::Playlist("missing".into()),
            Page::Album("alb0".into()),
            Page::Artist("art0".into()),
            Page::Show("sh0".into()),
            Page::Queue,
            Page::Settings,
        ];
        for page in pages {
            app.open(page.clone());
            for _ in 0..3 {
                frame(&ctx, &mut app);
            }
            assert_eq!(app.page(), &page);
        }
        app.settings.sidebar_visible = false;
        frame(&ctx, &mut app);
        app.settings.sidebar_visible = true;
        app.show_queue_panel = true;
        app.show_devices = true;
        frame(&ctx, &mut app);
        // Draw the Playing next section with a manual queue row.
        if let Loadable::Loaded(queue) = &app.queue
            && let Some(first) = queue.queue.first()
        {
            app.manual_queue = vec![first.uri().to_string()];
        }
        frame(&ctx, &mut app);
        app.manual_queue.clear();
        app.lyrics_uri = app.now_playing().map(|now| now.uri);
        app.lyrics = Loadable::Loaded(Some(std::sync::Arc::new(sample_lyrics())));
        app.show_lyrics_panel = true;
        frame(&ctx, &mut app);
        app.lyrics_fullscreen = Some(false);
        frame(&ctx, &mut app);
        app.lyrics_fullscreen = None;
        app.show_lyrics_panel = false;
        for dialog in [
            Dialog::Shortcuts,
            Dialog::CreatePlaylist {
                name: "x".into(),
                public: true,
                add_uris: vec![],
            },
            Dialog::EditPlaylist {
                cover: Default::default(),
                id: "pl1".into(),
                name: "x".into(),
                description: String::new(),
                public: Some(false),
            },
            Dialog::ConfirmDeletePlaylist {
                id: "pl1".into(),
                name: "x".into(),
                owned: true,
            },
            Dialog::ConfirmClearLyrics,
            Dialog::ConfirmPlaylistDuplicates {
                position: None,
                playlist_id: "pl1".into(),
                playlist_name: "x".into(),
                items: vec![PlayableItem::Track(track(1))],
                duplicate_uris: vec!["spotify:track:trk1".into()],
                duplicate_check_complete: true,
            },
        ] {
            app.dialog = Some(dialog);
            frame(&ctx, &mut app);
        }
        app.settings.theme = crate::settings::ThemeChoice::Light;
        app.actions.push(Action::SettingsChanged);
        app.open(Page::Home);
        for _ in 0..3 {
            frame(&ctx, &mut app);
        }
        assert!(!app.palette.dark);
        app.lyrics_fullscreen = Some(false);
        frame(&ctx, &mut app);
        app.backend.shutdown();
        let _ = std::fs::remove_dir_all(root);
    }

    /// Virtual queue rows and library cards still draw a long list, and the
    /// library still asks for the next page when the end is near.
    #[test]
    fn a_long_virtual_queue_and_library_still_draw() {
        let root =
            std::env::temp_dir().join(format!("rustispot-virtual-long-{}", std::process::id()));
        let dirs = AppDirs {
            config: root.join("config"),
            state: root.join("state"),
            cache: root.join("cache"),
        };
        let ctx = egui::Context::default();
        let waker = crate::backend::Waker::default();
        waker.attach(&ctx);
        let mut app = App::new(
            &waker,
            dirs,
            Settings::default(),
            AppOptions {
                media_controls: false,
                restore_sign_in: false,
                tray: false,
                autostart: false,
            },
        );
        app.attach(&ctx);
        populate(&mut app);
        if let Loadable::Loaded(queue) = &mut app.queue {
            let seed = queue.queue.clone();
            queue.queue = seed.iter().cloned().cycle().take(200).collect();
            app.manual_queue = queue
                .queue
                .iter()
                .take(80)
                .map(|item| item.uri().to_string())
                .collect();
        }
        app.show_queue_panel = true;
        for _ in 0..3 {
            frame(&ctx, &mut app);
        }
        app.library.albums.items = (0..80)
            .map(|index| SavedAlbum {
                added_at: None,
                album: album(index % 8),
            })
            .collect();
        app.library.albums.next_offset = Some(80);
        app.library.albums.loaded_once = true;
        app.open(Page::Albums);
        app.actions.clear();
        for _ in 0..3 {
            frame(&ctx, &mut app);
        }
        app.backend.shutdown();
        let _ = std::fs::remove_dir_all(root);
    }

    /// A drag in flight renders, and releasing it over an owned playlist
    /// row lands in the same add-to-playlist plumbing the row menu uses.
    #[test]
    fn dropping_selected_songs_on_a_sidebar_playlist_adds_them_all() {
        drop_songs_on_sidebar(2);
    }

    #[test]
    fn dropping_a_song_on_a_sidebar_playlist_adds_it() {
        drop_songs_on_sidebar(1);
    }

    fn drop_songs_on_sidebar(count: usize) {
        let root = std::env::temp_dir().join(format!(
            "rustispot-drag-test-{}-{count}",
            std::process::id()
        ));
        let dirs = AppDirs {
            config: root.join("config"),
            state: root.join("state"),
            cache: root.join("cache"),
        };
        let ctx = egui::Context::default();
        let waker = crate::backend::Waker::default();
        waker.attach(&ctx);
        let mut app = App::new(
            &waker,
            dirs,
            Settings::default(),
            AppOptions {
                media_controls: false,
                restore_sign_in: false,
                tray: false,
                autostart: false,
            },
        );
        app.attach(&ctx);
        populate(&mut app);
        app.library
            .playlists
            .get_mut()
            .expect("the demo library")
            .retain(|playlist| playlist.id == "pl1");
        app.open(Page::Playlist("pl1".into()));
        for _ in 0..3 {
            frame(&ctx, &mut app);
        }
        let before = app.playlist_pages["pl1"].items.items.len();
        let mut dragged = vec![
            PlayableItem::Track(Track {
                id: Some("not-in-demo-playlists".into()),
                uri: "spotify:track:not-in-demo-playlists".into(),
                name: "A new song".into(),
                ..Default::default()
            }),
            PlayableItem::Track(Track {
                id: Some("also-not-in-demo-playlists".into()),
                uri: "spotify:track:also-not-in-demo-playlists".into(),
                name: "Another new song".into(),
                ..Default::default()
            }),
        ];

        dragged.truncate(count);

        // Sweep a held track down the sidebar; somewhere along the sweep
        // the pointer crosses an owned playlist row, and releasing there
        // must mark the playlist edit busy through the existing plumbing.
        // Where exactly the rows sit depends on the loaded fonts, so the
        // sweep does not hardcode a row position.
        let mut dropped = false;
        for step in 0..40 {
            let pos = egui::pos2(120.0, 120.0 + step as f32 * 15.0);
            egui::DragAndDrop::set_payload(
                &ctx,
                DragTrack {
                    title: "A new song".into(),
                    image: None,
                    items: dragged.clone(),
                    from: None,
                    source_playlist: None,
                    from_queue: false,
                },
            );
            frame_events(&ctx, &mut app, vec![egui::Event::PointerMoved(pos)]);
            frame_events(
                &ctx,
                &mut app,
                vec![egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                }],
            );
            assert!(!egui::DragAndDrop::has_any_payload(&ctx));
            if app.playlist_busy {
                dropped = true;
                break;
            }
        }
        assert!(dropped, "no sweep position landed on an owned playlist row");
        assert_eq!(app.playlist_pages["pl1"].items.items.len(), before + count);
        assert_eq!(
            app.playlist_pages["pl1"].items.items[before..]
                .iter()
                .map(|row| row.playable().unwrap().uri())
                .collect::<Vec<_>>(),
            dragged.iter().map(PlayableItem::uri).collect::<Vec<_>>()
        );
        app.backend.shutdown();
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn selecting_album_rows_then_dragging_to_a_playlist_copies_display_order() {
        use egui::accesskit::Role;
        for compact in [false, true] {
            for sorted in [false, true] {
                let (ctx, mut app) =
                    accessible_app(&format!("album-selection-drag-{compact}-{sorted}"));
                app.settings.tracklist_compact = compact;
                let source = Page::Album("alb0".into());
                app.open(source.clone());
                let tracks = &mut app.album_pages.get_mut("alb0").unwrap().tracks;
                tracks.items.truncate(3);
                for (index, name) in ["Charlie", "Bravo", "Alpha"].iter().enumerate() {
                    tracks.items[index].name = name.to_string();
                    tracks.items[index].uri = format!("spotify:track:source{index}");
                    tracks.items[index].id = Some(format!("source{index}"));
                }
                tracks.total = Some(3);
                tracks.next_offset = None;
                tracks.revision += 1;
                if sorted {
                    app.table_sorts.insert(
                        source.clone(),
                        crate::model::TableSort {
                            column: crate::model::SortColumn::Title,
                            ascending: true,
                        },
                    );
                }
                let draw = |app: &mut App, mut events: Vec<egui::Event>, modifiers| {
                    events.insert(0, egui::Event::ModifiersChanged(modifiers));
                    accessible_frame(&ctx, app, events)
                };
                draw(&mut app, vec![], egui::Modifiers::NONE);
                let tree = draw(&mut app, vec![], egui::Modifiers::NONE);
                let row = |name: &str| {
                    let prefix = format!("Play {name},");
                    let bounds = tree
                        .nodes
                        .iter()
                        .find(|(_, node)| {
                            node.role() == Role::Button
                                && node.label().is_some_and(|label| label.starts_with(&prefix))
                        })
                        .unwrap()
                        .1
                        .bounds()
                        .unwrap();
                    egui::pos2(bounds.x0 as f32 + 130.0, bounds.y0 as f32 + 8.0)
                };
                let first = row(if sorted { "Alpha" } else { "Charlie" });
                let last = row(if sorted { "Charlie" } else { "Alpha" });
                // Pick in reverse order, using Cmd on macOS or Ctrl elsewhere.
                draw(
                    &mut app,
                    pointer_click(last, egui::PointerButton::Primary),
                    egui::Modifiers::NONE,
                );
                assert_eq!(
                    app.picked_rows(&source)
                        .map(|rows| rows.iter().copied().collect::<Vec<_>>()),
                    Some(vec![2]),
                    "first click at {last:?}, page {:?}",
                    app.page()
                );
                let modifier = egui::Modifiers {
                    command: true,
                    mac_cmd: cfg!(target_os = "macos"),
                    ctrl: !cfg!(target_os = "macos"),
                    ..Default::default()
                };
                let mut click = pointer_click(first, egui::PointerButton::Primary);
                for event in &mut click {
                    if let egui::Event::PointerButton { modifiers, .. } = event {
                        *modifiers = modifier;
                    }
                }
                draw(&mut app, click, modifier);
                assert_eq!(
                    app.picked_rows(&source)
                        .unwrap()
                        .iter()
                        .copied()
                        .collect::<Vec<_>>(),
                    [0, 2]
                );
                draw(
                    &mut app,
                    vec![
                        egui::Event::PointerMoved(last),
                        egui::Event::PointerButton {
                            pos: last,
                            button: egui::PointerButton::Primary,
                            pressed: true,
                            modifiers: egui::Modifiers::NONE,
                        },
                    ],
                    egui::Modifiers::NONE,
                );
                draw(
                    &mut app,
                    vec![egui::Event::PointerMoved(last + egui::vec2(15.0, 0.0))],
                    egui::Modifiers::NONE,
                );
                let payload = egui::DragAndDrop::payload::<DragTrack>(&ctx)
                    .expect("drag from a selected row");
                let expected = if sorted {
                    ["spotify:track:source2", "spotify:track:source0"]
                } else {
                    ["spotify:track:source0", "spotify:track:source2"]
                };
                assert_eq!(
                    payload
                        .items
                        .iter()
                        .map(PlayableItem::uri)
                        .collect::<Vec<_>>(),
                    expected
                );
                assert_eq!(payload.from, None);
                let bounds = tree
                    .nodes
                    .iter()
                    .find(|(_, node)| {
                        node.role() == Role::Button && node.label() == Some("Late night focus")
                    })
                    .unwrap()
                    .1
                    .bounds()
                    .unwrap();
                let target = egui::pos2(
                    ((bounds.x0 + bounds.x1) / 2.0) as f32,
                    ((bounds.y0 + bounds.y1) / 2.0) as f32,
                );
                let before = app.playlist_pages["pl1"].items.items.len();
                let playing = app.current_track_uri();
                draw(
                    &mut app,
                    vec![egui::Event::PointerMoved(target)],
                    egui::Modifiers::NONE,
                );
                draw(
                    &mut app,
                    vec![egui::Event::PointerButton {
                        pos: target,
                        button: egui::PointerButton::Primary,
                        pressed: false,
                        modifiers: egui::Modifiers::NONE,
                    }],
                    egui::Modifiers::NONE,
                );
                assert_eq!(
                    app.playlist_pages["pl1"].items.items[before..]
                        .iter()
                        .map(|row| row.playable().unwrap().uri())
                        .collect::<Vec<_>>(),
                    expected
                );
                let sent = app.backend.take_playlist_add_requests();
                assert!(
                    matches!(sent.as_slice(), [crate::backend::ApiRequest::AddToPlaylist { playlist_id, uris, position: None, .. }] if playlist_id == "pl1" && uris == &expected)
                );
                assert_eq!(app.current_track_uri(), playing);
                app.backend.shutdown();
            }
        }
    }

    /// Double-clicking a playable Library row plays its context, in both the
    /// normal and compact sidebar modes. The first click still opens the page.
    #[test]
    fn double_clicking_a_sidebar_row_plays_its_context() {
        for compact in [false, true] {
            let (ctx, mut app) = accessible_app(&format!("sidebar-double-click-{compact}"));
            app.settings.sidebar_compact = compact;
            let view = crate::ui::sidebar::show;
            view_frame(&ctx, &mut app, vec![], view);
            let painted = view_frame(&ctx, &mut app, vec![], view);
            let name = sidebar_text(&painted, "Sunday morning").center();
            app.actions.clear();
            let [first, second] = double_click(name);
            view_frame(&ctx, &mut app, first, view);
            view_frame(&ctx, &mut app, second, view);
            assert_eq!(played_contexts(&app), ["spotify:playlist:pl2"]);
            assert!(
                app.actions.iter().any(
                    |action| matches!(action, Action::Open(Page::Playlist(id)) if id == "pl2")
                ),
                "double click must still open the page"
            );
            app.backend.shutdown();
        }
    }

    /// A single Library row click keeps navigating and never starts playback.
    #[test]
    fn single_clicking_a_sidebar_row_only_navigates() {
        let (ctx, mut app) = accessible_app("sidebar-single-click");
        let view = crate::ui::sidebar::show;
        view_frame(&ctx, &mut app, vec![], view);
        let painted = view_frame(&ctx, &mut app, vec![], view);
        let name = sidebar_text(&painted, "Sunday morning").center();
        app.actions.clear();
        view_frame(
            &ctx,
            &mut app,
            pointer_click(name, egui::PointerButton::Primary),
            view,
        );
        assert!(played_contexts(&app).is_empty());
        assert!(
            app.actions
                .iter()
                .any(|action| matches!(action, Action::Open(Page::Playlist(id)) if id == "pl2"))
        );
        app.backend.shutdown();
    }

    /// A Liked Songs row plays the collection while its rows are still
    /// loading. It used to play only the loaded rows as a nameless list,
    /// which stopped after the last of them and gave Spotify no context.
    #[test]
    fn a_liked_row_plays_the_collection_before_all_rows_load() {
        use egui::accesskit::{Action as AccessibleAction, Role};
        let (ctx, mut app) = accessible_app("liked-row-plays-collection");
        app.open(Page::LikedSongs);
        let liked = &mut app.library.liked;
        liked.next_offset = Some(liked.items.len() as u32);
        assert!(!app.library.liked.is_complete(), "more rows to load");
        let chosen = PlayableItem::Track(app.library.liked.items[1].track.clone());
        let label = format!("Play {}, {}", chosen.name(), chosen.subtitle());
        // Only the page: its actions stay queued instead of being applied.
        let render = |app: &mut App, events| {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1280.0, 2200.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ui| crate::ui::collection::liked(app, ui),
            );
            output.textures_delta.clear();
            output
                .platform_output
                .accesskit_update
                .expect("screen-reader tree")
        };
        render(&mut app, vec![]);
        let tree = render(&mut app, vec![]);
        let row = accessible_node(&tree, &label, Role::Button);
        app.actions.clear();
        render(
            &mut app,
            vec![accessible_action(row, AccessibleAction::Click, None)],
        );
        let played = app.actions.iter().find_map(|action| match action {
            Action::PlayFromRow {
                context: RowContext::Context { uri: context, .. },
                uri,
                ..
            } => Some((context.clone(), uri.clone())),
            _ => None,
        });
        assert_eq!(
            played,
            Some((
                "spotify:user:demo:collection".to_string(),
                chosen.uri().to_string()
            ))
        );
        app.backend.shutdown();
    }

    #[test]
    fn double_clicking_a_sidebar_liked_row_plays_the_collection() {
        let (ctx, mut app) = accessible_app("sidebar-double-click-liked");
        let view = crate::ui::sidebar::show;
        view_frame(&ctx, &mut app, vec![], view);
        let painted = view_frame(&ctx, &mut app, vec![], view);
        let name = sidebar_text(&painted, "Liked Songs").center();
        app.actions.clear();
        let [first, second] = double_click(name);
        view_frame(&ctx, &mut app, first, view);
        view_frame(&ctx, &mut app, second, view);
        assert_eq!(played_contexts(&app), ["spotify:user:demo:collection"]);
        app.backend.shutdown();
    }

    #[test]
    fn double_clicking_a_sidebar_folder_plays_nothing() {
        use crate::player::RootlistEntry;
        let (ctx, mut app) = accessible_app("sidebar-double-click-folder");
        app.rootlist = vec![
            RootlistEntry::FolderStart {
                id: "f1".into(),
                name: "Focus".into(),
            },
            RootlistEntry::Playlist("spotify:playlist:pl1".into()),
            RootlistEntry::Playlist("spotify:playlist:pl2".into()),
            RootlistEntry::FolderEnd,
        ];
        let view = crate::ui::sidebar::show;
        view_frame(&ctx, &mut app, vec![], view);
        let painted = view_frame(&ctx, &mut app, vec![], view);
        let name = sidebar_text(&painted, "Focus").center();
        app.actions.clear();
        let [first, second] = double_click(name);
        view_frame(&ctx, &mut app, first, view);
        view_frame(&ctx, &mut app, second, view);
        assert!(played_contexts(&app).is_empty(), "folders must not play");
        app.backend.shutdown();
    }

    /// The cover play button sits on top of its row. A double click on it
    /// sends one play command, not one for each click plus the row's.
    #[test]
    fn double_clicking_a_sidebar_cover_plays_once() {
        let (ctx, mut app) = accessible_app("sidebar-double-click-cover");
        let view = crate::ui::sidebar::show;
        view_frame(&ctx, &mut app, vec![], view);
        let painted = view_frame(&ctx, &mut app, vec![], view);
        let name = sidebar_text(&painted, "Sunday morning");
        // The cover is the 44 point square centered 34 points left of the
        // name and on the row's centre, nine points below the name line.
        let cover = egui::pos2(name.left() - 34.0, name.center().y + 9.0);
        app.actions.clear();
        let [first, second] = double_click(cover);
        view_frame(&ctx, &mut app, first, view);
        assert_eq!(played_contexts(&app), ["spotify:playlist:pl2"]);
        view_frame(&ctx, &mut app, second, view);
        assert_eq!(
            played_contexts(&app),
            ["spotify:playlist:pl2"],
            "the second click must not play again"
        );
        app.backend.shutdown();
    }

    /// The cover's control follows its row: the playlist that is playing
    /// offers pause on its cover, not a restart of the context.
    #[test]
    fn clicking_the_cover_of_the_playing_playlist_pauses() {
        let (ctx, mut app) = accessible_app("sidebar-cover-pause");
        let view = crate::ui::sidebar::show;
        view_frame(&ctx, &mut app, vec![], view);
        let painted = view_frame(&ctx, &mut app, vec![], view);
        // The demo's remote snapshot plays the "Late night focus" playlist.
        let name = sidebar_text(&painted, "Late night focus");
        let cover = egui::pos2(name.left() - 34.0, name.center().y + 9.0);
        app.actions.clear();
        let [click, _] = double_click(cover);
        view_frame(&ctx, &mut app, click, view);
        assert!(
            app.actions
                .iter()
                .any(|action| matches!(action, Action::TogglePlay)),
            "the playing playlist's cover pauses"
        );
        assert!(
            played_contexts(&app).is_empty(),
            "the playing playlist must not be started over"
        );
        app.backend.shutdown();
    }

    /// A paused context keeps the play glyph, and pressing it resumes where
    /// the song was instead of starting the context over.
    #[test]
    fn clicking_the_cover_of_the_paused_playlist_resumes() {
        let (ctx, mut app) = accessible_app("sidebar-cover-resume");
        // The demo's remote snapshot plays "Late night focus"; pause it.
        app.remote.as_mut().unwrap().state.is_playing = false;
        let view = crate::ui::sidebar::show;
        view_frame(&ctx, &mut app, vec![], view);
        let painted = view_frame(&ctx, &mut app, vec![], view);
        let name = sidebar_text(&painted, "Late night focus");
        let cover = egui::pos2(name.left() - 34.0, name.center().y + 9.0);
        app.actions.clear();
        let [click, _] = double_click(cover);
        view_frame(&ctx, &mut app, click, view);
        assert!(
            app.actions
                .iter()
                .any(|action| matches!(action, Action::TogglePlay)),
            "the paused playlist's cover resumes"
        );
        assert!(
            played_contexts(&app).is_empty(),
            "the paused playlist must not be started over"
        );
        app.backend.shutdown();
    }

    /// The cover and title in the bottom-left player are a song source, not
    /// just links. The sidebar can therefore receive the same complete row it
    /// receives when a table song is dragged.
    #[test]
    fn dragging_the_now_playing_song_supplies_a_playlist_row() {
        let root = std::env::temp_dir().join(format!(
            "rustispot-now-playing-drag-test-{}",
            std::process::id()
        ));
        let dirs = AppDirs {
            config: root.join("config"),
            state: root.join("state"),
            cache: root.join("cache"),
        };
        let ctx = egui::Context::default();
        let waker = crate::backend::Waker::default();
        waker.attach(&ctx);
        let mut app = App::new(
            &waker,
            dirs,
            Settings::default(),
            AppOptions {
                media_controls: false,
                restore_sign_in: false,
                tray: false,
                autostart: false,
            },
        );
        app.attach(&ctx);
        populate(&mut app);
        for _ in 0..3 {
            frame(&ctx, &mut app);
        }

        let start = egui::pos2(40.0, 755.0);
        frame_events(
            &ctx,
            &mut app,
            vec![
                egui::Event::PointerMoved(start),
                egui::Event::PointerButton {
                    pos: start,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
        frame_events(
            &ctx,
            &mut app,
            vec![egui::Event::PointerMoved(start + egui::vec2(20.0, -10.0))],
        );

        let payload = egui::DragAndDrop::payload::<DragTrack>(&ctx)
            .expect("dragging the bottom-left song should create a song payload");
        assert_eq!(payload.items.len(), 1);
        assert_eq!(payload.items[0].uri(), "spotify:track:trk0");
        assert_eq!(payload.from, None, "this is an add, not a playlist move");

        egui::DragAndDrop::clear_payload(&ctx);
        frame_events(
            &ctx,
            &mut app,
            vec![egui::Event::PointerButton {
                pos: start,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            }],
        );
        app.backend.shutdown();
        let _ = std::fs::remove_dir_all(root);
    }

    /// Dropping a dragged song on the queue button in the player bar queues
    /// it, the same as the "Add to queue" menu item.
    #[test]
    fn dropping_a_dragged_song_on_the_queue_button_queues_it() {
        let (ctx, mut app) = accessible_app("queue-button-drop");
        let source_uri = app
            .queue
            .get()
            .unwrap()
            .currently_playing
            .clone()
            .unwrap()
            .uri()
            .to_string();

        accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let button = accessible_node(&tree, "Queue", egui::accesskit::Role::Button);
        let bounds = tree
            .nodes
            .iter()
            .find(|(id, _)| *id == button)
            .unwrap()
            .1
            .bounds()
            .unwrap();
        let end = egui::pos2(
            (bounds.x0 + bounds.x1) as f32 / 2.0,
            (bounds.y0 + bounds.y1) as f32 / 2.0,
        );

        // Drag the now-playing song from the bottom-left player, same
        // starting point as the equivalent playlist-insert test.
        let start = egui::pos2(40.0, 755.0);
        frame_events(
            &ctx,
            &mut app,
            vec![
                egui::Event::PointerMoved(start),
                egui::Event::PointerButton {
                    pos: start,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
        frame_events(
            &ctx,
            &mut app,
            vec![egui::Event::PointerMoved(start + egui::vec2(20.0, -10.0))],
        );
        let payload = egui::DragAndDrop::payload::<DragTrack>(&ctx)
            .expect("dragging the now-playing song should create a payload");
        assert_eq!(payload.items[0].uri(), source_uri);

        frame_events(&ctx, &mut app, vec![egui::Event::PointerMoved(end)]);
        frame_events(
            &ctx,
            &mut app,
            vec![egui::Event::PointerButton {
                pos: end,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            }],
        );

        assert_eq!(app.manual_queue, vec![source_uri]);
        assert!(
            app.toasts
                .iter()
                .any(|toast| toast.message == "1 song added to queue"),
            "{:?}",
            app.toasts
        );
        app.backend.shutdown();
    }

    /// Dropping a dragged song anywhere on the open queue list (side panel
    /// or full page) queues it. The queue has no positional drop slots, so
    /// any point in the list works, not just the toggle button.
    #[test]
    fn dropping_a_dragged_song_on_the_open_queue_list_queues_it() {
        let (ctx, mut app) = accessible_app("queue-list-drop");
        app.show_queue_panel = true;
        let source_uri = app
            .queue
            .get()
            .unwrap()
            .currently_playing
            .clone()
            .unwrap()
            .uri()
            .to_string();
        for _ in 0..3 {
            frame_events(&ctx, &mut app, vec![]);
        }

        // A point well inside the queue side panel's body, clear of its
        // close/save buttons and tab chips.
        let end = egui::pos2(1100.0, 300.0);

        let start = egui::pos2(40.0, 755.0);
        frame_events(
            &ctx,
            &mut app,
            vec![
                egui::Event::PointerMoved(start),
                egui::Event::PointerButton {
                    pos: start,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
        frame_events(
            &ctx,
            &mut app,
            vec![egui::Event::PointerMoved(start + egui::vec2(20.0, -10.0))],
        );
        let payload = egui::DragAndDrop::payload::<DragTrack>(&ctx)
            .expect("dragging the now-playing song should create a payload");
        assert_eq!(payload.items[0].uri(), source_uri);

        frame_events(&ctx, &mut app, vec![egui::Event::PointerMoved(end)]);
        frame_events(
            &ctx,
            &mut app,
            vec![egui::Event::PointerButton {
                pos: end,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            }],
        );

        assert_eq!(app.manual_queue, vec![source_uri]);
        assert!(
            app.toasts
                .iter()
                .any(|toast| toast.message == "1 song added to queue"),
            "{:?}",
            app.toasts
        );
        app.backend.shutdown();
    }

    /// Seeds three manually queued songs at the front of "Playing next",
    /// named "Queued 0".."Queued 2", for the queue-reorder tests below.
    /// Also makes the local player the active target, the only case where
    /// the queue can be reordered or inserted into positionally.
    fn seed_queued_songs(app: &mut App) -> Vec<String> {
        app.local_ready = true;
        app.local.track = Some(crate::player::LocalTrack {
            uri: app.now_playing().unwrap().uri,
            ..Default::default()
        });
        app.local.playback = crate::player::Playback::Paused;
        let songs: Vec<Track> = (0..3)
            .map(|index| {
                let mut t = track(index);
                t.uri = format!("spotify:track:queued{index}");
                t.id = Some(format!("queued{index}"));
                t.name = format!("Queued {index}");
                t
            })
            .collect();
        if let Loadable::Loaded(queue) = &mut app.queue {
            for (offset, song) in songs.iter().enumerate() {
                queue
                    .queue
                    .insert(offset, PlayableItem::Track(song.clone()));
            }
        }
        let uris: Vec<String> = songs.iter().map(|song| song.uri.clone()).collect();
        app.manual_queue = uris.clone();
        uris
    }

    /// Dragging a song already in "Playing next" and dropping it elsewhere
    /// in the queue moves it there instead of adding a duplicate.
    #[test]
    fn dragging_a_queued_row_within_the_queue_reorders_it() {
        let (ctx, mut app) = accessible_app("queue-reorder");
        app.show_queue_panel = true;
        let uris = seed_queued_songs(&mut app);
        for _ in 0..3 {
            frame_events(&ctx, &mut app, vec![]);
        }
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let row_rect = |name: &str| {
            let prefix = format!("Play {name},");
            let bounds = tree
                .nodes
                .iter()
                .find(|(_, node)| {
                    node.role() == egui::accesskit::Role::Button
                        && node.label().is_some_and(|text| text.starts_with(&prefix))
                })
                .unwrap_or_else(|| panic!("missing row {name}"))
                .1
                .bounds()
                .unwrap();
            egui::Rect::from_min_max(
                egui::pos2(bounds.x0 as f32, bounds.y0 as f32),
                egui::pos2(bounds.x1 as f32, bounds.y1 as f32),
            )
        };
        let start_row = row_rect("Queued 0");
        let start = egui::pos2(start_row.left() + 80.0, start_row.center().y);
        // Dropped past the last queued row: moves to the end of "Playing next".
        let last_row = row_rect("Queued 2");
        let end = egui::pos2(last_row.left() + 130.0, last_row.bottom() - 1.0);

        frame_events(
            &ctx,
            &mut app,
            vec![
                egui::Event::PointerMoved(start),
                egui::Event::PointerButton {
                    pos: start,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
        frame_events(
            &ctx,
            &mut app,
            vec![egui::Event::PointerMoved(start + egui::vec2(15.0, -10.0))],
        );
        let payload =
            egui::DragAndDrop::payload::<DragTrack>(&ctx).expect("a reorderable queue row drags");
        assert_eq!(
            payload.from,
            Some(("queue".to_string(), 0)),
            "the queue row must tag itself as the move source"
        );

        frame_events(&ctx, &mut app, vec![egui::Event::PointerMoved(end)]);
        frame_events(
            &ctx,
            &mut app,
            vec![egui::Event::PointerButton {
                pos: end,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            }],
        );

        assert_eq!(
            app.manual_queue,
            vec![uris[1].clone(), uris[2].clone(), uris[0].clone()],
            "moved, not duplicated"
        );
        app.backend.shutdown();
    }

    /// Right-clicking a song under Playing next offers to take it out of
    /// the queue, and doing so removes that row; a Next up row, which
    /// plays from the context, offers no such entry (#721).
    #[test]
    fn a_queued_rows_menu_removes_it_from_the_queue() {
        use egui::accesskit::Role;
        let (ctx, mut app) = accessible_app("queue-remove");
        app.show_queue_panel = true;
        let uris = seed_queued_songs(&mut app);
        for _ in 0..3 {
            frame_events(&ctx, &mut app, vec![]);
        }
        // The queue panel's own row: some of its songs are also on the
        // page behind it, and the panel opens against the right edge.
        let row_center = |tree: &egui::accesskit::TreeUpdate, name: &str| {
            let prefix = format!("Play {name},");
            let bounds = tree
                .nodes
                .iter()
                .find(|(_, node)| {
                    node.role() == Role::Button
                        && node.label().is_some_and(|text| text.starts_with(&prefix))
                        && node
                            .bounds()
                            .is_some_and(|bounds| bounds.x0 >= 900.0 && bounds.y1 <= 800.0)
                })
                .unwrap_or_else(|| panic!("missing queue row {name}"))
                .1
                .bounds()
                .unwrap();
            egui::pos2(
                ((bounds.x0 + bounds.x1) / 2.0) as f32,
                ((bounds.y0 + bounds.y1) / 2.0) as f32,
            )
        };
        let has_remove = |tree: &egui::accesskit::TreeUpdate| {
            tree.nodes
                .iter()
                .any(|(_, node)| node.label() == Some("Remove from queue"))
        };

        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let next_up = row_center(&tree, "Otomo");
        accessible_frame(
            &ctx,
            &mut app,
            pointer_click(next_up, egui::PointerButton::Secondary),
        );
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        accessible_node(&tree, "Add to queue", Role::Button);
        assert!(!has_remove(&tree), "a Next up row cannot be removed");
        accessible_frame(
            &ctx,
            &mut app,
            vec![keyboard(egui::Key::Escape, egui::Modifiers::NONE)],
        );

        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let queued = row_center(&tree, "Queued 1");
        accessible_frame(
            &ctx,
            &mut app,
            pointer_click(queued, egui::PointerButton::Secondary),
        );
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let remove = accessible_node(&tree, "Remove from queue", Role::Button);
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(
                remove,
                egui::accesskit::Action::Click,
                None,
            )],
        );
        assert_eq!(app.manual_queue, [uris[0].clone(), uris[2].clone()]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        assert!(
            !tree.nodes.iter().any(|(_, node)| node
                .label()
                .is_some_and(|text| text.starts_with("Play Queued 1,"))),
            "the removed row leaves the queue at once"
        );
        app.backend.shutdown();
    }

    /// The Undo of a toast is a button under the pointer and for a screen
    /// reader, and holds its toast while the pointer is on it. The rest of
    /// the toast lets clicks through.
    #[test]
    fn a_toasts_undo_can_be_pressed() {
        use egui::accesskit::Role;
        let (ctx, mut app) = accessible_app("toast-undo");
        seed_queued_songs(&mut app);
        let queued = app.manual_queue.clone();
        app.toasts.clear();
        app.apply(Action::ClearQueue, &ctx);
        assert!(app.manual_queue.is_empty());
        // In place, rather than on its way up.
        let settle = |app: &mut App| {
            for toast in &mut app.toasts {
                toast.created -= std::time::Duration::from_secs(4);
            }
        };
        settle(&mut app);
        for _ in 0..3 {
            accessible_frame(&ctx, &mut app, vec![]);
        }
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let undo = accessible_node(&tree, "Undo", Role::Button);
        let bounds = tree
            .nodes
            .iter()
            .find(|(id, _)| *id == undo)
            .and_then(|(_, node)| node.bounds())
            .unwrap();
        let center = egui::pos2(
            ((bounds.x0 + bounds.x1) / 2.0) as f32,
            ((bounds.y0 + bounds.y1) / 2.0) as f32,
        );
        assert!(app.toasts[0].created.elapsed() > std::time::Duration::from_secs(3));
        accessible_frame(&ctx, &mut app, vec![egui::Event::PointerMoved(center)]);
        assert!(
            app.toasts[0].created.elapsed() < std::time::Duration::from_secs(3),
            "a toast under the pointer starts its time over"
        );
        let beside = center - egui::vec2(bounds.width() as f32, 0.0);
        assert!(
            ctx.layer_id_at(beside) != ctx.layer_id_at(center),
            "only the button takes the pointer"
        );
        accessible_frame(
            &ctx,
            &mut app,
            pointer_click(center, egui::PointerButton::Primary),
        );
        accessible_frame(&ctx, &mut app, vec![]);
        assert_eq!(app.manual_queue, queued);
        assert!(app.toasts.is_empty());
        app.backend.shutdown();
    }

    /// If the playing song advances (consuming the front queued row) while a
    /// queued row is mid-drag, the drop must still act on the song that was
    /// actually picked up, not on whatever now sits at the drag's recorded
    /// start index.
    #[test]
    fn dragging_a_queued_row_while_next_advances_moves_the_dragged_song() {
        let (ctx, mut app) = accessible_app("queue-reorder-mid-drag-advance");
        app.show_queue_panel = true;
        let uris = seed_queued_songs(&mut app);
        for _ in 0..3 {
            frame_events(&ctx, &mut app, vec![]);
        }
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let row_rect = |name: &str| {
            let prefix = format!("Play {name},");
            let bounds = tree
                .nodes
                .iter()
                .find(|(_, node)| {
                    node.role() == egui::accesskit::Role::Button
                        && node.label().is_some_and(|text| text.starts_with(&prefix))
                })
                .unwrap_or_else(|| panic!("missing row {name}"))
                .1
                .bounds()
                .unwrap();
            egui::Rect::from_min_max(
                egui::pos2(bounds.x0 as f32, bounds.y0 as f32),
                egui::pos2(bounds.x1 as f32, bounds.y1 as f32),
            )
        };
        // "Queued 1" is dragged; row 0's slot is the drop target, captured
        // now so the drop still lands there once row 0 shifts up.
        let start_row = row_rect("Queued 1");
        let start = egui::pos2(start_row.left() + 80.0, start_row.center().y);
        let front_slot = row_rect("Queued 0");
        let end = egui::pos2(front_slot.left() + 130.0, front_slot.top() + 1.0);

        frame_events(
            &ctx,
            &mut app,
            vec![
                egui::Event::PointerMoved(start),
                egui::Event::PointerButton {
                    pos: start,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
        frame_events(
            &ctx,
            &mut app,
            vec![egui::Event::PointerMoved(start + egui::vec2(15.0, -10.0))],
        );
        let payload =
            egui::DragAndDrop::payload::<DragTrack>(&ctx).expect("a reorderable queue row drags");
        assert_eq!(
            payload.from,
            Some(("queue".to_string(), 1)),
            "the queue row must tag itself as the move source"
        );

        // "Next" fires mid-drag: the front queued row is consumed and every
        // later row's index shifts down by one, so index 1 (the recorded
        // drag source) now names "Queued 2" instead of the dragged song.
        app.manual_queue.remove(0);
        if let Loadable::Loaded(queue) = &mut app.queue {
            queue.queue.remove(0);
        }

        frame_events(&ctx, &mut app, vec![egui::Event::PointerMoved(end)]);
        frame_events(
            &ctx,
            &mut app,
            vec![egui::Event::PointerButton {
                pos: end,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            }],
        );

        // The dragged song ("Queued 1") had already shifted to the front on
        // its own; dropping it back on the front slot is a no-op. Trusting
        // the stale index 1 would instead have moved "Queued 2" (the wrong
        // song) to the front.
        assert_eq!(
            app.manual_queue,
            vec![uris[1].clone(), uris[2].clone()],
            "the dragged song stays put instead of the wrong row moving"
        );
        app.backend.shutdown();
    }

    /// "Next up" plays from the current context, not from a list RustiSpot
    /// can rewrite, so it is never a drop target: dropping a queued row on
    /// it must not move or insert anything, even though the row sits inside
    /// the same scrollable list as "Playing next".
    #[test]
    fn dropping_a_queued_row_on_next_up_does_nothing() {
        let (ctx, mut app) = accessible_app("queue-reorder-next-up-not-a-target");
        app.show_queue_panel = true;
        let uris = seed_queued_songs(&mut app);
        for _ in 0..3 {
            frame_events(&ctx, &mut app, vec![]);
        }
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        // "Otomo" is also a demo library track shown elsewhere on the page
        // behind the queue side panel, so match on the queue panel's own
        // on-screen column (it opens flush against the right edge) rather
        // than the first node with a matching label.
        let row_rect = |name: &str| {
            let prefix = format!("Play {name},");
            let bounds = tree
                .nodes
                .iter()
                .find(|(_, node)| {
                    node.role() == egui::accesskit::Role::Button
                        && node.label().is_some_and(|text| text.starts_with(&prefix))
                        && node
                            .bounds()
                            .is_some_and(|bounds| bounds.x0 >= 900.0 && bounds.y1 <= 800.0)
                })
                .unwrap_or_else(|| panic!("missing on-screen queue row {name}"))
                .1
                .bounds()
                .unwrap();
            egui::Rect::from_min_max(
                egui::pos2(bounds.x0 as f32, bounds.y0 as f32),
                egui::pos2(bounds.x1 as f32, bounds.y1 as f32),
            )
        };
        let start_row = row_rect("Queued 0");
        let start = egui::pos2(start_row.left() + 80.0, start_row.center().y);
        // "Otomo" is the first row of "Next up", from the default demo
        // queue past the three manually queued rows seeded above.
        let next_up_row = row_rect("Otomo");
        // The "Next up" heading (or "Next from {context}" when a context is
        // playing) sits just below Playing next's last row.
        let is_heading = |text: Option<&str>| {
            text.is_some_and(|t| t == "Next up" || t.starts_with("Next from "))
        };
        let heading = tree
            .nodes
            .iter()
            .find(|(_, node)| is_heading(node.label()) || is_heading(node.value()))
            .and_then(|(_, node)| node.bounds())
            .expect("the Next up heading");
        let heading = egui::Rect::from_min_max(
            egui::pos2(heading.x0 as f32, heading.y0 as f32),
            egui::pos2(heading.x1 as f32, heading.y1 as f32),
        );

        for end in [
            egui::pos2(next_up_row.left() + 130.0, next_up_row.center().y),
            egui::pos2(heading.left() + 130.0, heading.center().y),
            egui::pos2(heading.left() + 130.0, heading.top() + 1.0),
        ] {
            frame_events(
                &ctx,
                &mut app,
                vec![
                    egui::Event::PointerMoved(start),
                    egui::Event::PointerButton {
                        pos: start,
                        button: egui::PointerButton::Primary,
                        pressed: true,
                        modifiers: egui::Modifiers::NONE,
                    },
                ],
            );
            frame_events(
                &ctx,
                &mut app,
                vec![egui::Event::PointerMoved(start + egui::vec2(15.0, -10.0))],
            );
            egui::DragAndDrop::payload::<DragTrack>(&ctx).expect("a reorderable queue row drags");

            frame_events(&ctx, &mut app, vec![egui::Event::PointerMoved(end)]);
            frame_events(
                &ctx,
                &mut app,
                vec![egui::Event::PointerButton {
                    pos: end,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                }],
            );
            frame_events(&ctx, &mut app, vec![]);

            assert_eq!(
                app.manual_queue, uris,
                "Next up is never a drop target: nothing moves or gets inserted (dropped at {end:?})"
            );
        }
        app.backend.shutdown();
    }

    /// Holding a dragged queue row at the bottom edge of the open queue
    /// scrolls it, as the playlist table does, so a row can be moved past
    /// the rows that fit on screen.
    #[test]
    fn dragging_a_queued_row_scrolls_a_long_playing_next() {
        use egui::accesskit::Role;
        let (ctx, mut app) = accessible_app("queue-drag-scroll");
        app.show_queue_panel = true;
        seed_queued_songs(&mut app);
        let songs: Vec<Track> = (3..40)
            .map(|index| {
                let mut t = track(index);
                t.uri = format!("spotify:track:queued{index}");
                t.id = Some(format!("queued{index}"));
                t.name = format!("Queued {index}");
                t
            })
            .collect();
        if let Loadable::Loaded(queue) = &mut app.queue {
            for (offset, song) in songs.iter().enumerate() {
                queue
                    .queue
                    .insert(3 + offset, PlayableItem::Track(song.clone()));
            }
        }
        app.manual_queue
            .extend(songs.iter().map(|song| song.uri.clone()));
        let uris = app.manual_queue.clone();
        let on_screen = |tree: &egui::accesskit::TreeUpdate, name: &str| {
            let prefix = format!("Play {name},");
            tree.nodes.iter().find_map(|(_, node)| {
                (node.role() == Role::Button
                    && node.label().is_some_and(|text| text.starts_with(&prefix)))
                .then(|| node.bounds())
                .flatten()
                .filter(|bounds| bounds.x0 >= 900.0)
            })
        };
        for _ in 0..3 {
            frame_events(&ctx, &mut app, vec![]);
        }
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        assert!(
            on_screen(&tree, "Queued 39").is_none(),
            "the last queued row starts out of view"
        );
        let first = on_screen(&tree, "Queued 0").expect("the first queued row is shown");
        let start = egui::pos2(first.x0 as f32 + 80.0, ((first.y0 + first.y1) / 2.0) as f32);
        frame_events(
            &ctx,
            &mut app,
            vec![
                egui::Event::PointerMoved(start),
                egui::Event::PointerButton {
                    pos: start,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
        frame_events(
            &ctx,
            &mut app,
            vec![egui::Event::PointerMoved(start + egui::vec2(15.0, -10.0))],
        );
        egui::DragAndDrop::payload::<DragTrack>(&ctx).expect("a reorderable queue row drags");
        frame_events(
            &ctx,
            &mut app,
            vec![egui::Event::PointerMoved(egui::pos2(
                start.x,
                800.0 - crate::theme::PLAYER_BAR_HEIGHT - crate::ui::CARD_GAP - 14.0,
            ))],
        );
        for _ in 0..400 {
            frame_events(&ctx, &mut app, vec![]);
        }
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        assert!(
            on_screen(&tree, "Queued 39").is_some(),
            "holding the drag at the bottom edge scrolls Playing next into view"
        );
        assert_eq!(
            app.manual_queue, uris,
            "scrolling alone must not reorder rows"
        );
        egui::DragAndDrop::clear_payload(&ctx);
        app.backend.shutdown();
    }

    /// With nothing manually queued yet, every row the open queue shows
    /// belongs to "Next up", so neither a Next up row nor its heading takes
    /// a dragged song. The player bar's Queue button still does.
    #[test]
    fn dropping_a_song_on_next_up_with_an_empty_playing_next_does_nothing() {
        use egui::accesskit::Role;
        let (ctx, mut app) = accessible_app("queue-empty-playing-next-not-a-target");
        app.show_queue_panel = true;
        // Make the local player the active target, like `seed_queued_songs`,
        // but leave "Playing next" empty.
        app.local_ready = true;
        app.local.track = Some(crate::player::LocalTrack {
            uri: app.now_playing().unwrap().uri,
            ..Default::default()
        });
        app.local.playback = crate::player::Playback::Paused;
        assert!(app.manual_queue.is_empty());
        assert!(app.queue_locally_reorderable());

        let source_uri = app
            .queue
            .get()
            .unwrap()
            .currently_playing
            .clone()
            .unwrap()
            .uri()
            .to_string();

        for _ in 0..3 {
            frame_events(&ctx, &mut app, vec![]);
        }
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let bounds_of = |id: egui::accesskit::NodeId| {
            let bounds = tree
                .nodes
                .iter()
                .find(|(node, _)| *node == id)
                .unwrap()
                .1
                .bounds()
                .unwrap();
            egui::Rect::from_min_max(
                egui::pos2(bounds.x0 as f32, bounds.y0 as f32),
                egui::pos2(bounds.x1 as f32, bounds.y1 as f32),
            )
        };
        // "Otomo" is the first row of the default demo queue's "Next up".
        // It is also a demo library track shown elsewhere on the page
        // behind the queue side panel, so match on the queue panel's own
        // on-screen column (it opens flush against the right edge) rather
        // than the first node with a matching label.
        let row = tree
            .nodes
            .iter()
            .find(|(_, node)| {
                node.role() == Role::Button
                    && node
                        .label()
                        .is_some_and(|text| text.starts_with("Play Otomo,"))
                    && node
                        .bounds()
                        .is_some_and(|bounds| bounds.x0 >= 900.0 && bounds.y1 <= 800.0)
            })
            .unwrap_or_else(|| panic!("missing on-screen queue row Otomo"))
            .0;
        let row = bounds_of(row);
        let heading = tree
            .nodes
            .iter()
            .find(|(_, node)| {
                let heading = |text: Option<&str>| {
                    text.is_some_and(|t| t == "Next up" || t.starts_with("Next from "))
                };
                heading(node.label()) || heading(node.value())
            })
            .expect("the Next up heading")
            .0;
        let heading = bounds_of(heading);
        // The player bar's Queue button, not the queue panel's Queue tab.
        let button = tree
            .nodes
            .iter()
            .find(|(_, node)| {
                node.role() == Role::Button
                    && node.label() == Some("Queue")
                    && node.bounds().is_some_and(|bounds| {
                        bounds.y0 >= f64::from(800.0 - crate::theme::PLAYER_BAR_HEIGHT)
                    })
            })
            .expect("the player bar's Queue button")
            .0;
        let button = bounds_of(button);

        let drag_to = |app: &mut App, end: egui::Pos2| {
            let start = egui::pos2(40.0, 755.0);
            frame_events(
                &ctx,
                app,
                vec![
                    egui::Event::PointerMoved(start),
                    egui::Event::PointerButton {
                        pos: start,
                        button: egui::PointerButton::Primary,
                        pressed: true,
                        modifiers: egui::Modifiers::NONE,
                    },
                ],
            );
            frame_events(
                &ctx,
                app,
                vec![egui::Event::PointerMoved(start + egui::vec2(20.0, -10.0))],
            );
            let payload = egui::DragAndDrop::payload::<DragTrack>(&ctx)
                .expect("dragging the now-playing song should create a payload");
            assert_eq!(payload.items[0].uri(), source_uri);
            frame_events(&ctx, app, vec![egui::Event::PointerMoved(end)]);
            frame_events(
                &ctx,
                app,
                vec![egui::Event::PointerButton {
                    pos: end,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                }],
            );
            frame_events(&ctx, app, vec![]);
        };

        for end in [
            egui::pos2(row.left() + 130.0, row.center().y),
            egui::pos2(row.left() + 130.0, row.top() + 2.0),
            heading.center(),
            egui::pos2(heading.left() + 130.0, heading.top() - 2.0),
        ] {
            drag_to(&mut app, end);
            assert!(
                app.manual_queue.is_empty(),
                "Next up is never a drop target, even when Playing next has no rows of its own (dropped at {end:?})"
            );
        }

        drag_to(&mut app, button.center());
        assert_eq!(
            app.manual_queue,
            vec![source_uri],
            "the Queue button still queues the dropped song"
        );
        app.backend.shutdown();
    }

    /// With Playing next empty, a song dropped on the lower half of the Now
    /// playing row plays next, as Spotify's queue shows a line under it.
    #[test]
    fn dropping_under_the_playing_song_starts_playing_next() {
        check_now_playing_drop("queue-drop-under-now-playing", true, false, None);
    }

    #[test]
    fn dropping_on_the_upper_half_of_now_playing_does_nothing() {
        check_now_playing_drop("queue-drop-upper-now-playing", false, false, None);
    }

    #[test]
    fn dropping_under_now_playing_leaves_an_existing_queue_alone() {
        check_now_playing_drop("queue-drop-under-now-playing-with-queue", true, true, None);
    }

    /// A row dragged out of Playing next is not a new song for it.
    #[test]
    fn a_queue_row_dropped_under_now_playing_is_not_added_again() {
        check_now_playing_drop(
            "queue-drop-queue-row-under-now-playing",
            true,
            false,
            Some(("queue".into(), 0)),
        );
    }

    fn check_now_playing_drop(
        name: &str,
        lower_half: bool,
        already_queued: bool,
        from: Option<(String, u32)>,
    ) {
        use egui::accesskit::Role;
        let (ctx, mut app) = accessible_app(name);
        app.show_queue_panel = true;
        let item = app.queue.get().unwrap().queue[3].clone();
        let mut expected = if already_queued {
            seed_queued_songs(&mut app)
        } else {
            app.local_ready = true;
            app.local.track = Some(crate::player::LocalTrack {
                uri: app.now_playing().unwrap().uri,
                ..Default::default()
            });
            app.local.playback = crate::player::Playback::Paused;
            Vec::new()
        };
        assert!(app.queue_locally_reorderable());
        assert_eq!(app.queued_rows_len(), expected.len());
        for _ in 0..3 {
            frame_events(&ctx, &mut app, vec![]);
        }
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let playing = tree
            .nodes
            .iter()
            .filter(|(_, node)| {
                node.role() == Role::Button
                    && node.label().is_some_and(|text| text.starts_with("Play "))
                    && node
                        .bounds()
                        .is_some_and(|bounds| bounds.x0 >= 900.0 && bounds.y1 <= 800.0)
            })
            .filter_map(|(_, node)| node.bounds())
            .min_by(|a, b| a.y0.total_cmp(&b.y0))
            .expect("the Now playing row");
        let y = if lower_half {
            playing.y1 as f32 - 4.0
        } else {
            playing.y0 as f32 + 4.0
        };
        let end = egui::pos2(playing.x0 as f32 + 130.0, y);
        egui::DragAndDrop::set_payload(
            &ctx,
            DragTrack {
                title: item.name().to_string(),
                image: None,
                items: vec![item.clone()],
                from: from.clone(),
                source_playlist: None,
                from_queue: false,
            },
        );
        frame_events(&ctx, &mut app, vec![egui::Event::PointerMoved(end)]);
        frame_events(
            &ctx,
            &mut app,
            vec![egui::Event::PointerButton {
                pos: end,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            }],
        );
        frame_events(&ctx, &mut app, vec![]);
        if lower_half && !already_queued && from.is_none() {
            expected.push(item.uri().to_string());
        }
        assert_eq!(app.manual_queue, expected, "drop at {end:?}");
        egui::DragAndDrop::clear_payload(&ctx);
        app.backend.shutdown();
    }

    /// Dropping a song from elsewhere at a specific row in "Playing next"
    /// inserts it there instead of always appending at the end.
    #[test]
    fn dropping_a_new_song_at_a_queue_position_inserts_it_there() {
        let (ctx, mut app) = accessible_app("queue-insert-position");
        app.show_queue_panel = true;
        let uris = seed_queued_songs(&mut app);
        for _ in 0..3 {
            frame_events(&ctx, &mut app, vec![]);
        }
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let row_rect = |name: &str| {
            let prefix = format!("Play {name},");
            let bounds = tree
                .nodes
                .iter()
                .find(|(_, node)| {
                    node.role() == egui::accesskit::Role::Button
                        && node.label().is_some_and(|text| text.starts_with(&prefix))
                })
                .unwrap_or_else(|| panic!("missing row {name}"))
                .1
                .bounds()
                .unwrap();
            egui::Rect::from_min_max(
                egui::pos2(bounds.x0 as f32, bounds.y0 as f32),
                egui::pos2(bounds.x1 as f32, bounds.y1 as f32),
            )
        };
        // Drop on top of "Queued 1": inserts before it.
        let target_row = row_rect("Queued 1");
        let end = egui::pos2(target_row.left() + 130.0, target_row.top() + 1.0);

        let start = egui::pos2(40.0, 755.0);
        frame_events(
            &ctx,
            &mut app,
            vec![
                egui::Event::PointerMoved(start),
                egui::Event::PointerButton {
                    pos: start,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
        frame_events(
            &ctx,
            &mut app,
            vec![egui::Event::PointerMoved(start + egui::vec2(20.0, -10.0))],
        );
        let payload = egui::DragAndDrop::payload::<DragTrack>(&ctx)
            .expect("dragging the now-playing song should create a payload");
        let dropped_uri = payload.items[0].uri().to_string();

        frame_events(&ctx, &mut app, vec![egui::Event::PointerMoved(end)]);
        frame_events(
            &ctx,
            &mut app,
            vec![egui::Event::PointerButton {
                pos: end,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            }],
        );

        assert_eq!(
            app.manual_queue,
            vec![
                uris[0].clone(),
                dropped_uri,
                uris[1].clone(),
                uris[2].clone(),
            ],
        );
        app.backend.shutdown();
    }

    /// Without local playback active, neither the Web API nor librespot can
    /// reorder or insert into the live queue, so a drop still just appends,
    /// exactly like before this position-aware behavior existed.
    #[test]
    fn dropping_on_the_queue_without_local_playback_still_just_appends() {
        let (ctx, mut app) = accessible_app("queue-remote-fallback");
        app.show_queue_panel = true;
        let uris = seed_queued_songs(&mut app);
        app.local_ready = false;
        assert!(!app.queue_locally_reorderable());
        for _ in 0..3 {
            frame_events(&ctx, &mut app, vec![]);
        }
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let bounds = tree
            .nodes
            .iter()
            .find(|(_, node)| {
                node.role() == egui::accesskit::Role::Button
                    && node
                        .label()
                        .is_some_and(|text| text.starts_with("Play Queued 0,"))
            })
            .unwrap()
            .1
            .bounds()
            .unwrap();
        // Drop right on the first queued row; without local playback this
        // still appends at the end, ignoring the row it landed on.
        let end = egui::pos2(bounds.x0 as f32 + 130.0, bounds.y0 as f32 + 2.0);

        let start = egui::pos2(40.0, 755.0);
        frame_events(
            &ctx,
            &mut app,
            vec![
                egui::Event::PointerMoved(start),
                egui::Event::PointerButton {
                    pos: start,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
        frame_events(
            &ctx,
            &mut app,
            vec![egui::Event::PointerMoved(start + egui::vec2(20.0, -10.0))],
        );
        let payload = egui::DragAndDrop::payload::<DragTrack>(&ctx)
            .expect("dragging the now-playing song should create a payload");
        assert_eq!(payload.from, None, "not reorderable, so not tagged as one");
        let dropped_uri = payload.items[0].uri().to_string();

        frame_events(&ctx, &mut app, vec![egui::Event::PointerMoved(end)]);
        frame_events(
            &ctx,
            &mut app,
            vec![egui::Event::PointerButton {
                pos: end,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            }],
        );

        assert_eq!(
            app.manual_queue,
            vec![
                uris[0].clone(),
                uris[1].clone(),
                uris[2].clone(),
                dropped_uri
            ],
        );
        app.backend.shutdown();
    }

    /// The on-screen rect of the queue side panel's row for `name`. Some
    /// demo songs are also on the page behind the panel, so match on the
    /// panel's own column: it opens flush against the right edge.
    fn queue_panel_row(tree: &egui::accesskit::TreeUpdate, name: &str) -> egui::Rect {
        let prefix = format!("Play {name},");
        let bounds = tree
            .nodes
            .iter()
            .find(|(_, node)| {
                node.role() == egui::accesskit::Role::Button
                    && node.label().is_some_and(|text| text.starts_with(&prefix))
                    && node
                        .bounds()
                        .is_some_and(|bounds| bounds.x0 >= 900.0 && bounds.y1 <= 800.0)
            })
            .unwrap_or_else(|| panic!("missing on-screen queue row {name}"))
            .1
            .bounds()
            .unwrap();
        egui::Rect::from_min_max(
            egui::pos2(bounds.x0 as f32, bounds.y0 as f32),
            egui::pos2(bounds.x1 as f32, bounds.y1 as f32),
        )
    }

    /// Picks up the row under `start`, drops it at `end`, and returns what
    /// was carried in between.
    fn drag_row(
        ctx: &egui::Context,
        app: &mut App,
        start: egui::Pos2,
        end: egui::Pos2,
    ) -> std::sync::Arc<DragTrack> {
        frame_events(
            ctx,
            app,
            vec![
                egui::Event::PointerMoved(start),
                egui::Event::PointerButton {
                    pos: start,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
        frame_events(
            ctx,
            app,
            vec![egui::Event::PointerMoved(start + egui::vec2(15.0, -10.0))],
        );
        let payload = egui::DragAndDrop::payload::<DragTrack>(ctx).expect("a queue row drags");
        frame_events(ctx, app, vec![egui::Event::PointerMoved(end)]);
        frame_events(
            ctx,
            app,
            vec![egui::Event::PointerButton {
                pos: end,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            }],
        );
        frame_events(ctx, app, vec![]);
        payload
    }

    fn queue_row_uris(app: &App) -> Vec<String> {
        app.queue
            .get()
            .unwrap()
            .queue
            .iter()
            .map(|item| item.uri().to_string())
            .collect()
    }

    /// Without local playback active the queue cannot be reordered, so a
    /// row dragged within it has nowhere to move. Dropping it back on the
    /// queue used to append it like a song from elsewhere, which queued a
    /// second copy of a song already there. Neither section's rows do that.
    #[test]
    fn dragging_a_queue_row_without_local_playback_adds_no_copy() {
        let (ctx, mut app) = accessible_app("queue-remote-row-drag");
        app.show_queue_panel = true;
        let uris = seed_queued_songs(&mut app);
        app.local_ready = false;
        assert!(!app.queue_locally_reorderable());
        for _ in 0..3 {
            frame_events(&ctx, &mut app, vec![]);
        }
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let rows = queue_row_uris(&app);
        // "Otomo" is the first row of "Next up", from the default demo
        // queue past the three manually queued rows seeded above.
        for (from, to) in [
            ("Queued 0", "Queued 2"),
            ("Queued 2", "Otomo"),
            ("Otomo", "Queued 1"),
        ] {
            let from_row = queue_panel_row(&tree, from);
            let to_row = queue_panel_row(&tree, to);
            let payload = drag_row(
                &ctx,
                &mut app,
                egui::pos2(from_row.left() + 80.0, from_row.center().y),
                egui::pos2(to_row.left() + 130.0, to_row.bottom() - 1.0),
            );
            assert!(payload.from_queue, "{from} is a row of the queue");
            assert_eq!(payload.from, None, "not reorderable, so no move source");
            assert_eq!(
                app.manual_queue, uris,
                "{from} dropped on {to} queues no second copy"
            );
            assert_eq!(queue_row_uris(&app), rows, "{from} dropped on {to}");
            assert!(
                app.toasts
                    .iter()
                    .all(|toast| !toast.message.contains("added to queue")),
                "{:?}",
                app.toasts
            );
        }
        app.backend.shutdown();
    }

    /// "Next up" plays from the current context, so its rows cannot move
    /// into "Playing next". Dropping one there used to insert it like a
    /// song from elsewhere, leaving the song in the queue twice. It now
    /// does nothing; the player bar's Queue button still queues a copy,
    /// the same as the row's "Add to queue" menu item.
    #[test]
    fn dragging_a_next_up_row_into_playing_next_adds_no_copy() {
        let (ctx, mut app) = accessible_app("queue-next-up-row-drag");
        app.show_queue_panel = true;
        let uris = seed_queued_songs(&mut app);
        assert!(app.queue_locally_reorderable());
        for _ in 0..3 {
            frame_events(&ctx, &mut app, vec![]);
        }
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let rows = queue_row_uris(&app);
        let next_up_row = queue_panel_row(&tree, "Otomo");
        let start = egui::pos2(next_up_row.left() + 80.0, next_up_row.center().y);
        let otomo = rows[uris.len()].clone();

        // On top of "Queued 1", then past the last queued row: both are
        // slots a song from elsewhere would be inserted at.
        let target_row = queue_panel_row(&tree, "Queued 1");
        let last_row = queue_panel_row(&tree, "Queued 2");
        for end in [
            egui::pos2(target_row.left() + 130.0, target_row.top() + 1.0),
            egui::pos2(last_row.left() + 130.0, last_row.bottom() - 1.0),
        ] {
            let payload = drag_row(&ctx, &mut app, start, end);
            assert_eq!(payload.items[0].uri(), otomo);
            assert!(payload.from_queue, "a Next up row is a row of the queue");
            assert_eq!(payload.from, None, "Next up rows have no move source");
            assert_eq!(
                app.manual_queue, uris,
                "a Next up row is not queued again (dropped at {end:?})"
            );
            assert_eq!(queue_row_uris(&app), rows, "dropped at {end:?}");
        }

        // The player bar's Queue button, not the queue panel's Queue tab.
        let button = tree
            .nodes
            .iter()
            .find(|(_, node)| {
                node.role() == egui::accesskit::Role::Button
                    && node.label() == Some("Queue")
                    && node.bounds().is_some_and(|bounds| {
                        bounds.y0 >= f64::from(800.0 - crate::theme::PLAYER_BAR_HEIGHT)
                    })
            })
            .and_then(|(_, node)| node.bounds())
            .expect("the player bar's Queue button");
        let button = egui::pos2(
            (button.x0 + button.x1) as f32 / 2.0,
            (button.y0 + button.y1) as f32 / 2.0,
        );
        drag_row(&ctx, &mut app, start, button);
        assert_eq!(
            app.manual_queue,
            [uris.as_slice(), std::slice::from_ref(&otomo)].concat(),
            "the Queue button still queues the dropped row's song"
        );
        app.backend.shutdown();
    }

    /// The queue can empty while its last row is held: the song starts
    /// playing, its row leaves, and the panel shows "Nothing queued". That
    /// empty panel takes a song from elsewhere as the first queued song,
    /// but releasing the held row there must not queue the song that just
    /// started. Both a "Playing next" row and a "Next up" row are tried.
    #[test]
    fn dropping_the_last_queue_row_after_the_queue_empties_adds_no_copy() {
        for queued_by_hand in [true, false] {
            let (ctx, mut app) = accessible_app(&format!("queue-last-row-drag-{queued_by_hand}"));
            app.show_queue_panel = true;
            seed_queued_songs(&mut app);
            // Leave one row in the whole queue: "Queued 0" under Playing
            // next, or "Otomo", the demo queue's first row, under Next up.
            let name = if queued_by_hand { "Queued 0" } else { "Otomo" };
            app.manual_queue.truncate(usize::from(queued_by_hand));
            if let Loadable::Loaded(queue) = &mut app.queue {
                if !queued_by_hand {
                    queue.queue.drain(..3);
                }
                queue.queue.truncate(1);
            }
            assert!(app.queue_locally_reorderable());
            for _ in 0..3 {
                frame_events(&ctx, &mut app, vec![]);
            }
            let tree = accessible_frame(&ctx, &mut app, vec![]);
            let row = queue_panel_row(&tree, name);
            let start = egui::pos2(row.left() + 80.0, row.center().y);
            frame_events(
                &ctx,
                &mut app,
                vec![
                    egui::Event::PointerMoved(start),
                    egui::Event::PointerButton {
                        pos: start,
                        button: egui::PointerButton::Primary,
                        pressed: true,
                        modifiers: egui::Modifiers::NONE,
                    },
                ],
            );
            frame_events(
                &ctx,
                &mut app,
                vec![egui::Event::PointerMoved(start + egui::vec2(15.0, -10.0))],
            );
            let payload = egui::DragAndDrop::payload::<DragTrack>(&ctx).expect("a queue row drags");
            assert!(payload.from_queue, "{name} is a row of the queue");

            // The held song starts mid-drag, so its row leaves the queue.
            app.manual_queue.clear();
            if let Loadable::Loaded(queue) = &mut app.queue {
                queue.queue.clear();
            }

            // A point well inside the queue side panel's body.
            let end = egui::pos2(1100.0, 300.0);
            frame_events(&ctx, &mut app, vec![egui::Event::PointerMoved(end)]);
            frame_events(
                &ctx,
                &mut app,
                vec![egui::Event::PointerButton {
                    pos: end,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                }],
            );
            frame_events(&ctx, &mut app, vec![]);

            assert!(
                app.manual_queue.is_empty(),
                "{name} is not queued again: {:?}",
                app.manual_queue
            );
            assert!(queue_row_uris(&app).is_empty(), "{name}");
            app.backend.shutdown();
        }
    }

    /// Pins are pins: dropping a pinned row at the top of the block
    /// reorders the pins themselves, and the rest of the shelf stays in
    /// its automatic order.
    #[test]
    fn dragging_within_the_pinned_block_reorders_it() {
        let root =
            std::env::temp_dir().join(format!("rustispot-reorder-test-{}", std::process::id()));
        let dirs = AppDirs {
            config: root.join("config"),
            state: root.join("state"),
            cache: root.join("cache"),
        };
        let ctx = egui::Context::default();
        let waker = crate::backend::Waker::default();
        waker.attach(&ctx);
        let mut app = App::new(
            &waker,
            dirs,
            Settings::default(),
            AppOptions {
                media_controls: false,
                restore_sign_in: false,
                tray: false,
                autostart: false,
            },
        );
        app.attach(&ctx);
        populate(&mut app);
        app.settings.pinned_contexts =
            vec!["spotify:playlist:pl2".into(), "spotify:playlist:pl4".into()];
        for _ in 0..3 {
            frame(&ctx, &mut app);
        }

        // Sweep from the top: the first slot inside the list drops the
        // dragged row above Liked Songs. Where the list begins
        // depends on the loaded fonts, so the sweep does not hardcode it.
        let mut dropped = false;
        for step in 0..40 {
            let pos = egui::pos2(120.0, 100.0 + step as f32 * 10.0);
            egui::DragAndDrop::set_payload(
                &ctx,
                DragEntry {
                    uri: "spotify:playlist:pl4".into(),
                    title: "Release Radar".into(),
                    image: None,
                },
            );
            frame_events(&ctx, &mut app, vec![egui::Event::PointerMoved(pos)]);
            frame_events(
                &ctx,
                &mut app,
                vec![egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                }],
            );
            egui::DragAndDrop::clear_payload(&ctx);
            if app.settings.pinned_contexts.first().map(String::as_str)
                == Some("spotify:playlist:pl4")
            {
                dropped = true;
                break;
            }
        }
        assert!(dropped, "no sweep position landed in the pinned block");
        assert_eq!(
            app.settings.pinned_contexts,
            vec![
                "spotify:playlist:pl4".to_string(),
                crate::settings::LIKED_SONGS_KEY.to_string(),
                "spotify:playlist:pl2".to_string(),
            ],
        );
        assert!(app.settings.sidebar_order.is_empty());
        app.backend.shutdown();
        let _ = std::fs::remove_dir_all(root);
    }

    /// Reordering unpinned playlists creates a custom sidebar order.
    #[test]
    fn dropping_between_unpinned_playlists_creates_the_custom_order() {
        let root =
            std::env::temp_dir().join(format!("rustispot-unpinned-test-{}", std::process::id()));
        let dirs = AppDirs {
            config: root.join("config"),
            state: root.join("state"),
            cache: root.join("cache"),
        };
        let ctx = egui::Context::default();
        let waker = crate::backend::Waker::default();
        waker.attach(&ctx);
        let mut app = App::new(
            &waker,
            dirs,
            Settings::default(),
            AppOptions {
                media_controls: false,
                restore_sign_in: false,
                tray: false,
                autostart: false,
            },
        );
        app.attach(&ctx);
        populate(&mut app);
        assert!(app.settings.pinned_contexts.is_empty());
        assert!(app.settings.sidebar_order.is_empty());
        for _ in 0..3 {
            frame(&ctx, &mut app);
        }

        // Sweep from the top; the first slot inside the list is the one
        // right under Liked Songs, between what were the first two
        // unpinned playlists.
        let mut dropped = false;
        for step in 0..40 {
            let pos = egui::pos2(120.0, 100.0 + step as f32 * 10.0);
            egui::DragAndDrop::set_payload(
                &ctx,
                DragEntry {
                    uri: "spotify:playlist:pl4".into(),
                    title: "Release Radar".into(),
                    image: None,
                },
            );
            frame_events(&ctx, &mut app, vec![egui::Event::PointerMoved(pos)]);
            frame_events(
                &ctx,
                &mut app,
                vec![egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                }],
            );
            egui::DragAndDrop::clear_payload(&ctx);
            if !app.settings.sidebar_order.is_empty() {
                dropped = true;
                break;
            }
        }
        assert!(dropped, "no sweep position landed below Liked Songs");
        let expected: Vec<String> = [0, 4]
            .into_iter()
            .chain((1..PLAYLISTS.len()).filter(|index| *index != 4))
            .map(|index| format!("spotify:playlist:pl{index}"))
            .collect();
        assert_eq!(app.settings.sidebar_order, expected);
        assert_eq!(
            app.settings.library_pins(),
            [crate::settings::LIKED_SONGS_KEY]
        );
        app.backend.shutdown();
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn dragging_liked_songs_moves_it_and_its_menu_can_pin_it_again() {
        use crate::settings::LIKED_SONGS_KEY;
        use egui::accesskit::Role;
        for compact in [false, true] {
            let (ctx, mut app) = accessible_app(&format!("liked-drag-{compact}"));
            app.settings.sidebar_compact = compact;
            app.rootlist.clear();
            app.settings.pinned_contexts = vec!["spotify:playlist:pl2".into()];
            app.settings.sidebar_order = (0..PLAYLISTS.len())
                .filter(|index| *index != 2)
                .map(|index| format!("spotify:playlist:pl{index}"))
                .collect();
            let row = |tree: &egui::accesskit::TreeUpdate, label: &str| {
                let bounds = tree
                    .nodes
                    .iter()
                    .find(|(_, node)| {
                        node.role() == Role::Button
                            && node.label() == Some(label)
                            && node.bounds().is_some_and(|bounds| bounds.x0 < 250.0)
                    })
                    .unwrap_or_else(|| panic!("missing sidebar row {label}"))
                    .1
                    .bounds()
                    .unwrap();
                egui::Rect::from_min_max(
                    egui::pos2(bounds.x0 as f32, bounds.y0 as f32),
                    egui::pos2(bounds.x1 as f32, bounds.y1 as f32),
                )
            };
            accessible_frame(&ctx, &mut app, vec![]);
            let tree = accessible_frame(&ctx, &mut app, vec![]);
            let source = row(&tree, "Liked Songs").center();
            let target = row(&tree, "Late night focus");
            let target = egui::pos2(source.x, target.top() + 1.0);
            accessible_frame(
                &ctx,
                &mut app,
                vec![
                    egui::Event::PointerMoved(source),
                    egui::Event::PointerButton {
                        pos: source,
                        button: egui::PointerButton::Primary,
                        pressed: true,
                        modifiers: egui::Modifiers::NONE,
                    },
                ],
            );
            accessible_frame(
                &ctx,
                &mut app,
                vec![egui::Event::PointerMoved(source + egui::vec2(12.0, 0.0))],
            );
            assert_eq!(
                egui::DragAndDrop::payload::<DragEntry>(&ctx).unwrap().uri,
                LIKED_SONGS_KEY
            );
            accessible_frame(&ctx, &mut app, vec![egui::Event::PointerMoved(target)]);
            accessible_frame(
                &ctx,
                &mut app,
                vec![egui::Event::PointerButton {
                    pos: target,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                }],
            );
            assert!(!app.settings.liked_songs_pinned);
            assert_eq!(
                &app.settings.sidebar_order[..3],
                [
                    "spotify:playlist:pl0",
                    LIKED_SONGS_KEY,
                    "spotify:playlist:pl1"
                ]
            );
            let expected = app.settings.sidebar_order.clone();
            let path = app.dirs.config.join("liked-placement.json");
            app.settings.save(&path);
            app.settings = Settings::load(&path);
            let tree = accessible_frame(&ctx, &mut app, vec![]);
            assert_eq!(app.settings.sidebar_order, expected);
            assert!(row(&tree, "Discover Weekly").top() < row(&tree, "Liked Songs").top());
            assert!(row(&tree, "Liked Songs").top() < row(&tree, "Late night focus").top());
            let source = row(&tree, "Liked Songs").center();
            accessible_frame(
                &ctx,
                &mut app,
                pointer_click(source, egui::PointerButton::Secondary),
            );
            let tree = accessible_frame(&ctx, &mut app, vec![]);
            let pin = accessible_node(&tree, "Pin to top", Role::Button);
            accessible_frame(
                &ctx,
                &mut app,
                vec![accessible_action(pin, egui::accesskit::Action::Click, None)],
            );
            assert_eq!(
                app.settings.library_pins(),
                ["spotify:playlist:pl2", LIKED_SONGS_KEY]
            );
            assert!(
                !app.settings
                    .sidebar_order
                    .iter()
                    .any(|key| key == LIKED_SONGS_KEY)
            );
            let tree = accessible_frame(&ctx, &mut app, vec![]);
            let source = row(&tree, "Liked Songs").center();
            accessible_frame(
                &ctx,
                &mut app,
                pointer_click(source, egui::PointerButton::Secondary),
            );
            let tree = accessible_frame(&ctx, &mut app, vec![]);
            let unpin = accessible_node(&tree, "Unpin", Role::Button);
            accessible_frame(
                &ctx,
                &mut app,
                vec![accessible_action(
                    unpin,
                    egui::accesskit::Action::Click,
                    None,
                )],
            );
            assert!(!app.settings.liked_songs_pinned);
            let tree = accessible_frame(&ctx, &mut app, vec![]);
            let target = row(&tree, "Liked Songs").center();
            app.saved.insert("spotify:track:trk0".into(), false);
            let source = egui::pos2(40.0, 755.0);
            accessible_frame(
                &ctx,
                &mut app,
                vec![
                    egui::Event::PointerMoved(source),
                    egui::Event::PointerButton {
                        pos: source,
                        button: egui::PointerButton::Primary,
                        pressed: true,
                        modifiers: egui::Modifiers::NONE,
                    },
                ],
            );
            accessible_frame(
                &ctx,
                &mut app,
                vec![egui::Event::PointerMoved(source + egui::vec2(16.0, 0.0))],
            );
            assert_eq!(
                egui::DragAndDrop::payload::<DragTrack>(&ctx).unwrap().items[0].uri(),
                "spotify:track:trk0"
            );
            accessible_frame(&ctx, &mut app, vec![egui::Event::PointerMoved(target)]);
            accessible_frame(
                &ctx,
                &mut app,
                vec![egui::Event::PointerButton {
                    pos: target,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                }],
            );
            assert_eq!(
                app.is_saved("spotify:track:trk0"),
                Some(true),
                "dropping a song on the relocated row still saves it"
            );
            assert!(app.backend.take_playlist_add_requests().is_empty());
            app.backend.shutdown();
        }
    }

    #[test]
    fn queue_and_player_drags_insert_at_the_chosen_playlist_position() {
        for from_queue in [false, true] {
            for compact in [false, true] {
                for position in [0, 1, 4] {
                    let (ctx, mut app) =
                        accessible_app(&format!("insert-drag-{from_queue}-{compact}-{position}"));
                    app.settings.tracklist_compact = compact;
                    app.show_queue_panel = from_queue;
                    app.open(Page::Playlist("pl1".into()));
                    let items = &mut app.playlist_pages.get_mut("pl1").unwrap().items;
                    items.items.truncate(4);
                    for (index, row) in items.items.iter_mut().enumerate() {
                        if let Some(PlayableItem::Track(track)) = &mut row.item {
                            track.uri = format!("spotify:track:destination{index}");
                            track.id = Some(format!("destination{index}"));
                            track.name = format!("Destination {index}");
                        }
                    }
                    items.total = Some(4);
                    items.next_offset = None;
                    items.revision += 1;
                    let queue_before: Vec<_> = app
                        .queue
                        .get()
                        .unwrap()
                        .queue
                        .iter()
                        .map(|item| item.uri().to_string())
                        .collect();
                    let manual_before = app.manual_queue.clone();
                    let playing_before = app.current_track_uri();
                    let source_item = if from_queue {
                        app.queue.get().unwrap().queue[0].clone()
                    } else {
                        app.queue.get().unwrap().currently_playing.clone().unwrap()
                    };
                    accessible_frame(&ctx, &mut app, vec![]);
                    let tree = accessible_frame(&ctx, &mut app, vec![]);
                    let row_rect = |name: &str| {
                        let prefix = format!("Play {name},");
                        let bounds = tree
                            .nodes
                            .iter()
                            .find(|(_, node)| {
                                node.role() == egui::accesskit::Role::Button
                                    && node.label().is_some_and(|text| text.starts_with(&prefix))
                            })
                            .unwrap_or_else(|| panic!("missing row {name}"))
                            .1
                            .bounds()
                            .unwrap();
                        egui::Rect::from_min_max(
                            egui::pos2(bounds.x0 as f32, bounds.y0 as f32),
                            egui::pos2(bounds.x1 as f32, bounds.y1 as f32),
                        )
                    };
                    let start = if from_queue {
                        let row = row_rect(source_item.name());
                        egui::pos2(row.left() + 80.0, row.center().y)
                    } else {
                        egui::pos2(40.0, 755.0)
                    };
                    let row = row_rect(&format!("Destination {}", position.min(3)));
                    let end = egui::pos2(
                        row.left() + 130.0,
                        if position == 4 {
                            row.bottom() - 1.0
                        } else {
                            row.top() + 1.0
                        },
                    );
                    frame_events(
                        &ctx,
                        &mut app,
                        vec![
                            egui::Event::PointerMoved(start),
                            egui::Event::PointerButton {
                                pos: start,
                                button: egui::PointerButton::Primary,
                                pressed: true,
                                modifiers: egui::Modifiers::NONE,
                            },
                        ],
                    );
                    frame_events(
                        &ctx,
                        &mut app,
                        vec![egui::Event::PointerMoved(start + egui::vec2(15.0, -10.0))],
                    );
                    let payload =
                        egui::DragAndDrop::payload::<DragTrack>(&ctx).expect("real source drag");
                    assert_eq!(payload.items[0].uri(), source_item.uri());
                    assert_eq!(payload.from, None);
                    frame_events(&ctx, &mut app, vec![egui::Event::PointerMoved(end)]);
                    frame_events(
                        &ctx,
                        &mut app,
                        vec![egui::Event::PointerButton {
                            pos: end,
                            button: egui::PointerButton::Primary,
                            pressed: false,
                            modifiers: egui::Modifiers::NONE,
                        }],
                    );
                    let rows = &app.playlist_pages["pl1"].items.items;
                    assert_eq!(rows.len(), 5, "{from_queue} {compact} {position}");
                    assert_eq!(rows[position].playable().unwrap().uri(), source_item.uri());
                    let sent = app.backend.take_playlist_add_requests();
                    assert!(
                        matches!(sent.as_slice(), [crate::backend::ApiRequest::AddToPlaylist { playlist_id, position: Some(at), uris, .. }] if playlist_id == "pl1" && *at == position as u32 && uris == &[source_item.uri()])
                    );
                    assert_eq!(app.current_track_uri(), playing_before);
                    assert_eq!(app.manual_queue, manual_before);
                    assert_eq!(
                        app.queue
                            .get()
                            .unwrap()
                            .queue
                            .iter()
                            .map(|item| item.uri().to_string())
                            .collect::<Vec<_>>(),
                        queue_before
                    );
                    app.backend.shutdown();
                }
            }
        }
    }

    #[test]
    fn playlist_drop_targets_cover_empty_lists_and_preserve_editing_boundaries() {
        for mode in [
            "foreign",
            "empty",
            "multiple",
            "own-multiple",
            "own-moved",
            "readonly",
            "sorted",
            "filtered",
        ] {
            let (ctx, mut app) = accessible_app(&format!("playlist-drop-target-{mode}"));
            let mut target = track(0);
            target.name = "Drop target".into();
            target.uri = "spotify:track:destination".into();
            let rows = vec![(PlayableItem::Track(target), None, None)];
            if mode == "sorted" {
                app.table_sorts.insert(
                    Page::Playlist("pl1".into()),
                    crate::model::TableSort {
                        column: crate::model::SortColumn::Title,
                        ascending: true,
                    },
                );
            }
            let draw = |app: &mut App, events, empty| {
                let mut output = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(760.0, 620.0),
                        )),
                        events,
                        ..Default::default()
                    },
                    |ui| {
                        crate::ui::collection::table(
                            app,
                            ui,
                            crate::ui::collection::Table {
                                pagination: None,
                                items: if empty { &[] } else { &rows },
                                row_offset: if mode == "empty" { 0 } else { 100 },
                                context: crate::model::RowContext::Context {
                                    uri: "spotify:playlist:pl1".into(),
                                    editable_playlist: (mode != "readonly")
                                        .then(|| ("pl1".into(), None)),
                                },
                                editable_playlist_name: (mode != "readonly")
                                    .then_some("Demo playlist"),
                                show_album: false,
                                show_cover: true,
                                show_added: false,
                                show_added_by: false,
                                show_plays: false,
                                page: Page::Playlist("pl1".into()),
                                loading: false,
                                error: None,
                                can_load_more: false,
                                filter: if mode == "filtered" {
                                    "Drop target"
                                } else {
                                    ""
                                },
                                items_revision: u64::from(empty),
                                plays_shown_rows: false,
                            },
                        );
                    },
                );
                output.textures_delta.clear();
                output.platform_output.accesskit_update.unwrap()
            };
            draw(&mut app, vec![], false);
            let tree = draw(&mut app, vec![], false);
            let bounds = tree
                .nodes
                .iter()
                .find(|(_, node)| {
                    node.label()
                        .is_some_and(|label| label.starts_with("Play Drop target,"))
                })
                .unwrap()
                .1
                .bounds()
                .unwrap();
            let end = egui::pos2(
                bounds.x0 as f32 + 140.0,
                if mode == "empty" {
                    400.0
                } else {
                    bounds.y0 as f32 + 2.0
                },
            );
            let several = matches!(mode, "multiple" | "own-multiple" | "own-moved");
            let dragged = app.queue.get().unwrap().queue[..if several { 2 } else { 1 }].to_vec();
            let expected: Vec<_> = dragged.iter().map(|item| item.uri().to_string()).collect();
            egui::DragAndDrop::set_payload(
                &ctx,
                DragTrack {
                    title: dragged[0].name().into(),
                    image: None,
                    items: dragged,
                    from: (mode == "foreign").then(|| ("pl2".into(), 5)),
                    // Several rows from this playlist move with their
                    // positions; without them they are refused (#669).
                    source_playlist: match mode {
                        "foreign" => Some(("pl2".into(), vec![5])),
                        "own-multiple" => Some(("pl1".into(), Vec::new())),
                        "own-moved" => Some(("pl1".into(), vec![102, 104])),
                        _ => None,
                    },
                    from_queue: false,
                },
            );
            draw(
                &mut app,
                vec![
                    egui::Event::PointerMoved(end),
                    egui::Event::PointerButton {
                        pos: end,
                        button: egui::PointerButton::Primary,
                        pressed: true,
                        modifiers: egui::Modifiers::NONE,
                    },
                ],
                mode == "empty",
            );
            app.actions.clear();
            draw(
                &mut app,
                vec![egui::Event::PointerButton {
                    pos: end,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                }],
                mode == "empty",
            );
            if matches!(mode, "foreign" | "empty" | "multiple") {
                assert!(
                    matches!(app.actions.as_slice(), [Action::InsertInPlaylist { playlist_id, position, items }] if playlist_id == "pl1" && *position == if mode == "empty" { 0 } else { 100 } && items.iter().map(PlayableItem::uri).collect::<Vec<_>>() == expected),
                    "{mode}: {:?}",
                    app.actions
                );
            } else if mode == "own-moved" {
                assert!(
                    matches!(app.actions.as_slice(), [Action::MoveInPlaylist { playlist_id, rows, to }] if playlist_id == "pl1" && rows == &[102, 104] && *to == 100),
                    "{mode}: {:?}",
                    app.actions
                );
            } else {
                assert!(
                    !app.actions.iter().any(|action| matches!(
                        action,
                        Action::InsertInPlaylist { .. } | Action::MoveInPlaylist { .. }
                    )),
                    "{mode}"
                );
            }
            app.backend.shutdown();
        }
    }

    #[test]
    fn dragging_at_playlist_edges_reaches_rows_beyond_the_viewport() {
        for compact in [false, true] {
            for upwards in [false, true] {
                let (ctx, mut app) = accessible_app(&format!("drag-scroll-{compact}-{upwards}"));
                app.settings.tracklist_compact = compact;
                app.open(Page::Playlist("pl1".into()));
                let items = &mut app.playlist_pages.get_mut("pl1").unwrap().items.items;
                let count = items.len();
                assert!(count > 20);
                for (index, name) in [(0, "First song"), (count - 1, "Last song")] {
                    if let Some(PlayableItem::Track(track)) = &mut items[index].item {
                        track.name = name.into();
                    }
                }
                let from = if upwards { count - 1 } else { 0 };
                let dragged_uri = items[from].playable().unwrap().uri().to_string();
                let mut time = 0.0;
                let mut draw = |app: &mut App, events, offset: Option<f32>| {
                    time += 1.0 / 60.0;
                    let mut result = None;
                    let mut output = ctx.run_ui(
                        egui::RawInput {
                            screen_rect: Some(egui::Rect::from_min_size(
                                egui::Pos2::ZERO,
                                egui::vec2(760.0, 620.0),
                            )),
                            time: Some(time),
                            events,
                            ..Default::default()
                        },
                        |ui| {
                            let mut scroll = egui::ScrollArea::vertical()
                                .id_salt("drag-scroll-playlist")
                                .auto_shrink([false, false]);
                            if let Some(offset) = offset {
                                scroll = scroll.vertical_scroll_offset(offset);
                            }
                            let shown = scroll
                                .show(ui, |ui| crate::ui::collection::playlist(app, ui, "pl1"));
                            result = Some((shown.state.clamped_offset().y, shown.inner_rect));
                        },
                    );
                    output.textures_delta.clear();
                    let (offset, viewport) = result.unwrap();
                    (
                        offset,
                        viewport,
                        output.platform_output.accesskit_update.unwrap(),
                    )
                };
                let row = |tree: &egui::accesskit::TreeUpdate, name: &str| {
                    let prefix = format!("Play {name},");
                    let bounds = tree
                        .nodes
                        .iter()
                        .find(|(_, node)| {
                            node.role() == egui::accesskit::Role::Button
                                && node.label().is_some_and(|label| label.starts_with(&prefix))
                        })
                        .unwrap_or_else(|| panic!("missing {name}"))
                        .1
                        .bounds()
                        .unwrap();
                    egui::Rect::from_min_max(
                        egui::pos2(bounds.x0 as f32, bounds.y0 as f32),
                        egui::pos2(bounds.x1 as f32, bounds.y1 as f32),
                    )
                };
                draw(
                    &mut app,
                    vec![],
                    Some(if upwards { 100_000.0 } else { 0.0 }),
                );
                let (start, viewport, tree) = draw(&mut app, vec![], None);
                let source = row(&tree, if upwards { "Last song" } else { "First song" });
                let pos = egui::pos2(source.left() + 160.0, source.top() + 18.0);
                assert!(viewport.contains(pos));
                draw(
                    &mut app,
                    vec![
                        egui::Event::PointerMoved(pos),
                        egui::Event::PointerButton {
                            pos,
                            button: egui::PointerButton::Primary,
                            pressed: true,
                            modifiers: egui::Modifiers::NONE,
                        },
                    ],
                    None,
                );
                draw(
                    &mut app,
                    vec![egui::Event::PointerMoved(pos + egui::vec2(12.0, 0.0))],
                    None,
                );
                assert!(
                    egui::DragAndDrop::has_payload_of_type::<DragTrack>(&ctx),
                    "the row must start a real drag"
                );
                let edge = egui::pos2(
                    pos.x,
                    if upwards {
                        viewport.top() + 2.0
                    } else {
                        viewport.bottom() - 2.0
                    },
                );
                draw(&mut app, vec![egui::Event::PointerMoved(edge)], None);
                for _ in 0..30 {
                    draw(&mut app, vec![], None);
                }
                let (moved, _, _) = draw(&mut app, vec![], None);
                assert!(
                    if upwards {
                        start - moved > 200.0
                    } else {
                        moved - start > 200.0
                    },
                    "holding a stationary pointer at an edge must scroll"
                );
                draw(
                    &mut app,
                    vec![egui::Event::PointerMoved(viewport.center())],
                    None,
                );
                let (paused, _, _) = draw(&mut app, vec![], None);
                for _ in 0..10 {
                    draw(&mut app, vec![], None);
                }
                let (still, _, _) = draw(&mut app, vec![], None);
                assert_eq!(paused, still, "leaving the edge stops scrolling");
                draw(&mut app, vec![egui::Event::PointerMoved(edge)], None);
                for _ in 0..300 {
                    draw(&mut app, vec![], None);
                }
                let (_, _, tree) = draw(&mut app, vec![], None);
                let target = row(&tree, if upwards { "First song" } else { "Last song" });
                let pos = egui::pos2(
                    pos.x,
                    if upwards {
                        target.top() + 1.0
                    } else {
                        target.bottom() - 1.0
                    },
                );
                draw(&mut app, vec![egui::Event::PointerMoved(pos)], None);
                app.actions.clear();
                draw(
                    &mut app,
                    vec![egui::Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed: false,
                        modifiers: egui::Modifiers::NONE,
                    }],
                    None,
                );
                assert!(
                    matches!(app.actions.as_slice(), [Action::MoveInPlaylist { playlist_id, rows, to }] if playlist_id == "pl1" && rows == &[from as u32] && *to == if upwards { 0 } else { count as u32 })
                );
                for action in std::mem::take(&mut app.actions) {
                    app.apply(action, &ctx);
                }
                let items = &app.playlist_pages["pl1"].items.items;
                assert_eq!(
                    items[if upwards { 0 } else { count - 1 }]
                        .playable()
                        .unwrap()
                        .uri(),
                    dragged_uri
                );
                app.backend.shutdown();
            }
        }
    }

    #[test]
    fn dragging_a_library_entry_scrolls_to_offscreen_playlists() {
        use egui::accesskit::Role;
        for compact in [false, true] {
            let (ctx, mut app) = accessible_app(&format!("sidebar-drag-scroll-{compact}"));
            app.settings.sidebar_compact = compact;
            app.rootlist.clear();
            app.settings.pinned_contexts.clear();
            let playlists: Vec<_> = (0..60)
                .map(|index| {
                    let mut playlist = playlist(1);
                    playlist.id = format!("target{index}");
                    playlist.uri = format!("spotify:playlist:target{index}");
                    playlist.name = format!("Target {index}");
                    playlist
                })
                .collect();
            app.settings.sidebar_order = playlists
                .iter()
                .map(|playlist| playlist.uri.clone())
                .collect();
            app.library.playlists = Loadable::Loaded(playlists);
            let original = app.settings.sidebar_order.clone();
            accessible_frame(&ctx, &mut app, vec![]);
            let tree = accessible_frame(&ctx, &mut app, vec![]);
            let first = accessible_node(&tree, "Target 0", Role::Button);
            let bounds = tree
                .nodes
                .iter()
                .find(|(id, _)| *id == first)
                .unwrap()
                .1
                .bounds()
                .unwrap();
            let pos = egui::pos2(100.0, ((bounds.y0 + bounds.y1) / 2.0) as f32);
            accessible_frame(
                &ctx,
                &mut app,
                vec![
                    egui::Event::PointerMoved(pos),
                    egui::Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed: true,
                        modifiers: egui::Modifiers::NONE,
                    },
                ],
            );
            accessible_frame(
                &ctx,
                &mut app,
                vec![egui::Event::PointerMoved(pos + egui::vec2(12.0, 0.0))],
            );
            assert!(egui::DragAndDrop::has_payload_of_type::<DragEntry>(&ctx));
            accessible_frame(
                &ctx,
                &mut app,
                vec![egui::Event::PointerMoved(egui::pos2(
                    112.0,
                    800.0 - crate::theme::PLAYER_BAR_HEIGHT - crate::ui::CARD_GAP - 14.0,
                ))],
            );
            for _ in 0..400 {
                accessible_frame(&ctx, &mut app, vec![]);
            }
            let tree = accessible_frame(&ctx, &mut app, vec![]);
            accessible_node(&tree, "Target 59", Role::Button);
            assert_eq!(
                app.settings.sidebar_order, original,
                "scrolling alone must not reorder entries"
            );
            egui::DragAndDrop::clear_payload(&ctx);
            app.backend.shutdown();
        }
    }

    /// Dragging a row within an owned playlist's table moves it through
    /// the same MoveInPlaylist action the menu's move items use: the slot
    /// is Spotify's insert-before, which the handler mirrors locally
    /// before asking the server.
    #[test]
    fn dragging_a_row_within_a_playlist_reorders_it() {
        let root = std::env::temp_dir().join(format!("rustispot-move-test-{}", std::process::id()));
        let dirs = AppDirs {
            config: root.join("config"),
            state: root.join("state"),
            cache: root.join("cache"),
        };
        let ctx = egui::Context::default();
        let waker = crate::backend::Waker::default();
        waker.attach(&ctx);
        let mut app = App::new(
            &waker,
            dirs,
            Settings::default(),
            AppOptions {
                media_controls: false,
                restore_sign_in: false,
                tray: false,
                autostart: false,
            },
        );
        app.attach(&ctx);
        populate(&mut app);
        app.open(Page::Playlist("pl1".into()));
        for _ in 0..3 {
            frame(&ctx, &mut app);
        }
        let order = |app: &App| -> Vec<String> {
            app.playlist_pages["pl1"]
                .items
                .items
                .iter()
                .filter_map(|item| item.playable().map(|playable| playable.uri().to_string()))
                .collect()
        };
        let original = order(&app);
        let from = 5usize;
        let held = |from: usize, uri: &str| DragTrack {
            title: "Closer".into(),
            image: None,
            items: vec![PlayableItem::Track(Track {
                uri: uri.to_string(),
                name: "Closer".into(),
                ..Default::default()
            })],
            from: Some(("pl1".into(), from as u32)),
            source_playlist: Some(("pl1".into(), vec![from as u32])),
            from_queue: false,
        };

        // Sweep the held row down the page; above the table nothing
        // bites, and the first slot inside it lands the row above its old
        // place. Where the table begins depends on the loaded fonts, so
        // the sweep does not hardcode it.
        let mut landed = None;
        for step in 0..45 {
            let pos = egui::pos2(700.0, 120.0 + step as f32 * 15.0);
            egui::DragAndDrop::set_payload(&ctx, held(from, &original[from]));
            frame_events(&ctx, &mut app, vec![egui::Event::PointerMoved(pos)]);
            frame_events(
                &ctx,
                &mut app,
                vec![egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                }],
            );
            egui::DragAndDrop::clear_payload(&ctx);
            if app.playlist_busy {
                landed = Some(pos);
                break;
            }
        }
        let landed = landed.expect("no sweep position landed inside the table");
        let drop_at = |ctx: &egui::Context, app: &mut App, payload: DragTrack| {
            egui::DragAndDrop::set_payload(ctx, payload);
            frame_events(ctx, app, vec![egui::Event::PointerMoved(landed)]);
            frame_events(
                ctx,
                app,
                vec![egui::Event::PointerButton {
                    pos: landed,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                }],
            );
            egui::DragAndDrop::clear_payload(ctx);
        };
        // The handler mirrored the move locally: the dragged row moved
        // up, everything else kept its order.
        let now = order(&app);
        let to = now
            .iter()
            .position(|uri| *uri == original[from])
            .expect("the dragged row vanished");
        assert!(to < from, "the row should have moved up, not to {to}");
        let mut expected = original.clone();
        let moved = expected.remove(from);
        expected.insert(to, moved);
        assert_eq!(now, expected);

        // Dropping the row on the same slot again moves nothing: the slot
        // is insert-before, so a row's own edges are a no-op. A slot sent
        // one row out would move it here.
        app.playlist_busy = false;
        drop_at(&ctx, &mut app, held(to, &expected[to]));
        assert!(!app.playlist_busy, "a row dropped on its own slot moved");
        assert_eq!(order(&app), expected);

        // A sorted view refuses the move: positions on screen no longer
        // match the server's.
        app.table_sorts.insert(
            Page::Playlist("pl1".into()),
            TableSort {
                column: SortColumn::Title,
                ascending: true,
            },
        );
        frame(&ctx, &mut app);
        drop_at(&ctx, &mut app, held(to, &expected[to]));
        assert!(!app.playlist_busy, "a sorted view accepted a move");
        assert_eq!(order(&app), expected);
        app.backend.shutdown();
        let _ = std::fs::remove_dir_all(root);
    }

    /// #646: rows picked with Ctrl and dragged together move within their
    /// own playlist to where they are dropped, in playlist order, through
    /// one request with a range move for each run, and the picks let go
    /// of rows that now hold other songs.
    #[test]
    fn dragging_picked_rows_within_a_playlist_moves_them_together() {
        use egui::accesskit::Role;
        let (ctx, mut app) = accessible_app("playlist-picked-move");
        let page = Page::Playlist("pl1".into());
        app.open(page.clone());
        let order = |app: &App| -> Vec<String> {
            app.playlist_pages["pl1"]
                .items
                .items
                .iter()
                .filter_map(|row| row.playable().map(|item| item.uri().to_string()))
                .collect()
        };
        let items = &mut app.playlist_pages.get_mut("pl1").unwrap().items.items;
        for (index, name) in [(1, "Picked first"), (3, "Picked second"), (6, "Landing")] {
            if let Some(PlayableItem::Track(track)) = &mut items[index].item {
                track.name = name.into();
            }
        }
        let original = order(&app);
        // Tall enough that every row the test touches is drawn.
        let draw = |app: &mut App, mut events: Vec<egui::Event>, modifiers| {
            events.insert(0, egui::Event::ModifiersChanged(modifiers));
            accessible_frame_height(&ctx, app, events, 1600.0)
        };
        draw(&mut app, vec![], egui::Modifiers::NONE);
        let tree = draw(&mut app, vec![], egui::Modifiers::NONE);
        let row = |name: &str| {
            let prefix = format!("Play {name},");
            let bounds = tree
                .nodes
                .iter()
                .find(|(_, node)| {
                    node.role() == Role::Button
                        && node.label().is_some_and(|label| label.starts_with(&prefix))
                })
                .unwrap_or_else(|| panic!("missing {name}"))
                .1
                .bounds()
                .unwrap();
            egui::Rect::from_min_max(
                egui::pos2(bounds.x0 as f32, bounds.y0 as f32),
                egui::pos2(bounds.x1 as f32, bounds.y1 as f32),
            )
        };
        let first = row("Picked first").left_top() + egui::vec2(160.0, 8.0);
        let second = row("Picked second").left_top() + egui::vec2(160.0, 8.0);
        let landing = row("Landing").left_top() + egui::vec2(160.0, 2.0);
        draw(
            &mut app,
            pointer_click(first, egui::PointerButton::Primary),
            egui::Modifiers::NONE,
        );
        let modifier = egui::Modifiers {
            command: true,
            mac_cmd: cfg!(target_os = "macos"),
            ctrl: !cfg!(target_os = "macos"),
            ..Default::default()
        };
        let mut click = pointer_click(second, egui::PointerButton::Primary);
        for event in &mut click {
            if let egui::Event::PointerButton { modifiers, .. } = event {
                *modifiers = modifier;
            }
        }
        draw(&mut app, click, modifier);
        assert_eq!(
            app.picked_rows(&page)
                .map(|rows| rows.iter().copied().collect::<Vec<_>>()),
            Some(vec![1, 3])
        );
        draw(
            &mut app,
            vec![
                egui::Event::PointerMoved(second),
                egui::Event::PointerButton {
                    pos: second,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
            egui::Modifiers::NONE,
        );
        draw(
            &mut app,
            vec![egui::Event::PointerMoved(second + egui::vec2(15.0, 0.0))],
            egui::Modifiers::NONE,
        );
        let payload =
            egui::DragAndDrop::payload::<DragTrack>(&ctx).expect("drag from a picked row");
        assert_eq!(payload.from, None);
        assert_eq!(payload.source_playlist, Some(("pl1".into(), vec![1, 3])));
        draw(
            &mut app,
            vec![egui::Event::PointerMoved(landing)],
            egui::Modifiers::NONE,
        );
        draw(
            &mut app,
            vec![egui::Event::PointerButton {
                pos: landing,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            }],
            egui::Modifiers::NONE,
        );
        // Shown at once: the picked rows sit together before the row they
        // were dropped on, everything else keeps its order, nothing is copied.
        let mut expected = original.clone();
        let picked = [expected.remove(3), expected.remove(1)];
        let at = expected.iter().position(|uri| *uri == original[6]).unwrap();
        expected.splice(at..at, [picked[1].clone(), picked[0].clone()]);
        assert_eq!(order(&app), expected);
        let sent = app.backend.take_playlist_add_requests();
        assert!(
            matches!(sent.as_slice(), [crate::backend::ApiRequest::ReorderPlaylist { playlist_id, moves, .. }] if playlist_id == "pl1" && *moves == crate::model::range_moves(&[1, 3], 6)),
            "{sent:?}"
        );
        draw(&mut app, vec![], egui::Modifiers::NONE);
        assert_eq!(app.picked_rows(&page), None);
        app.backend.shutdown();
    }

    /// The sleep timer belongs to the song that plays now: its menu (in a
    /// list, on the player bar and in the Now Playing panel, which all use
    /// `item_menu`) offers the fork's timer, and another song's does not.
    #[test]
    fn the_sleep_timer_is_offered_only_in_the_playing_songs_menu() {
        let (ctx, mut app) = accessible_app("sleep-timer-menu");
        let playing = app.queue.get().unwrap().currently_playing.clone().unwrap();
        let other = PlayableItem::Track(track(1));
        assert_ne!(playing.uri(), other.uri());
        let paint = |app: &mut App, item: &PlayableItem| {
            let draw = |app: &mut App| {
                let mut output = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(760.0, 620.0),
                        )),
                        ..Default::default()
                    },
                    |ui| {
                        crate::ui::widgets::open_menu(ui, |ui| {
                            crate::ui::widgets::item_menu(ui, app, item, None, None)
                        });
                    },
                );
                output.textures_delta.clear();
                output
            };
            // A menu's first frame only measures it.
            draw(app);
            menu_text(&draw(app))
        };
        let labels = |painted: &[(String, egui::Rect)]| -> Vec<String> {
            painted.iter().map(|(text, _)| text.clone()).collect()
        };
        let playing_menu = labels(&paint(&mut app, &playing));
        assert!(
            playing_menu.iter().any(|label| label == "Sleep timer"),
            "the playing song's menu offers the sleep timer: {playing_menu:?}"
        );
        let other_menu = labels(&paint(&mut app, &other));
        assert!(
            !other_menu
                .iter()
                .any(|label| label.starts_with("Sleep timer")),
            "another song's menu leaves the timer out: {other_menu:?}"
        );
        app.sleep_timer = Some(crate::app::SleepTimer::Songs(1));
        let running = labels(&paint(&mut app, &playing));
        assert!(
            running
                .iter()
                .any(|label| label == "Sleep timer: end of this song"),
            "the running timer shows what is left: {running:?}"
        );
        assert!(
            !other_menu.iter().any(|label| label == "Turn off timer"),
            "only the playing song's menu turns the timer off: {other_menu:?}"
        );
        app.backend.shutdown();
    }

    #[test]
    fn sorted_playlist_view_keeps_remove_but_not_moves() {
        let (ctx, mut app) = accessible_app("sorted-remove-menu");
        app.backend.set_offline(true);
        let item = PlayableItem::Track(track(0));
        let uri = item.uri().to_string();
        let editable = Some(("pl1".to_string(), None));
        let unsorted = RowContext::Context {
            uri: "spotify:playlist:pl1".into(),
            editable_playlist: editable.clone(),
        };
        let sorted = RowContext::View {
            uris: Arc::from([uri.clone()]),
            context_uri: "spotify:playlist:pl1".into(),
            editable_playlist: editable.clone(),
        };
        let paint = |ctx: &egui::Context,
                     app: &mut App,
                     item: &PlayableItem,
                     context: &RowContext,
                     events: Vec<egui::Event>| {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(760.0, 620.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ui| {
                    crate::ui::widgets::open_menu(ui, |ui| {
                        crate::ui::widgets::item_menu(ui, app, item, Some(context), Some(1))
                    });
                },
            );
            output.textures_delta.clear();
            menu_text(&output)
        };
        // The unsorted menu offers positional moves and removal. A menu's
        // first frame only measures it.
        paint(&ctx, &mut app, &item, &unsorted, vec![]);
        let painted = paint(&ctx, &mut app, &item, &unsorted, vec![]);
        for label in ["Move up", "Move down", "Remove from this playlist"] {
            assert!(
                painted.iter().any(|(text, _)| text == label),
                "unsorted menu is missing {label}"
            );
        }
        // A sorted view keeps the URI-based removal but drops the
        // positional moves: screen positions no longer match the server's.
        let painted = paint(&ctx, &mut app, &item, &sorted, vec![]);
        assert!(
            painted
                .iter()
                .any(|(text, _)| text == "Remove from this playlist"),
            "sorted menu lost its removal"
        );
        for label in ["Move up", "Move down"] {
            assert!(
                !painted.iter().any(|(text, _)| text == label),
                "sorted menu must not offer {label}"
            );
        }
        // Clicking the sorted removal removes that song by URI.
        let remove = painted
            .iter()
            .find(|(text, _)| text == "Remove from this playlist")
            .unwrap()
            .1
            .center();
        app.actions.clear();
        paint(
            &ctx,
            &mut app,
            &item,
            &sorted,
            pointer_click(remove, egui::PointerButton::Primary),
        );
        assert!(
            matches!(app.actions.as_slice(), [Action::RemoveFromPlaylist { playlist_id, uris, .. }] if playlist_id == "pl1" && uris == std::slice::from_ref(&uri))
        );
        // A view without edit rights offers no removal at all.
        let readonly = RowContext::View {
            uris: Arc::from([uri.clone()]),
            context_uri: "spotify:playlist:pl1".into(),
            editable_playlist: None,
        };
        // The click closed the menu: open it again, measured first.
        egui::Popup::open_id(&ctx, egui::Id::unique("rustispot-test-menu"));
        paint(&ctx, &mut app, &item, &readonly, vec![]);
        let painted = paint(&ctx, &mut app, &item, &readonly, vec![]);
        assert!(
            painted.iter().any(|(text, _)| text == "Save to Liked Songs"
                || text == "Remove from Liked Songs"),
            "the read-only menu is drawn"
        );
        assert!(
            !painted
                .iter()
                .any(|(text, _)| text == "Remove from this playlist"),
            "a read-only view must not offer removal"
        );
        // The multi-select menu removes the whole selection by URI too.
        let songs = vec![PlayableItem::Track(track(0)), PlayableItem::Track(track(1))];
        let frame = |ctx: &egui::Context,
                     app: &mut App,
                     songs: &[PlayableItem],
                     events: Vec<egui::Event>| {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(760.0, 620.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ui| {
                    crate::ui::widgets::open_menu(ui, |ui| {
                        crate::ui::widgets::picked_menu(
                            ui,
                            app,
                            songs,
                            &[],
                            Some(&("pl1".to_string(), None)),
                        );
                    });
                },
            );
            output.textures_delta.clear();
            menu_text(&output)
        };
        frame(&ctx, &mut app, &songs, vec![]);
        let text = frame(&ctx, &mut app, &songs, vec![]);
        let remove = text
            .iter()
            .find(|(text, _)| text == "Remove from this playlist")
            .expect("multi-select menu lost its removal")
            .1
            .center();
        app.actions.clear();
        frame(
            &ctx,
            &mut app,
            &songs,
            pointer_click(remove, egui::PointerButton::Primary),
        );
        let expected: Vec<String> = songs.iter().map(|song| song.uri().to_string()).collect();
        assert!(
            matches!(app.actions.as_slice(), [Action::RemoveFromPlaylist { playlist_id, uris, .. }] if playlist_id == "pl1" && *uris == expected)
        );
        app.backend.shutdown();
    }

    /// The custom order is a setting like any other: it survives the trip
    /// through the settings file, and older files without it stay in the
    /// automatic order.
    #[test]
    fn custom_sidebar_order_round_trips_through_settings() {
        let settings = Settings {
            sidebar_order: vec![
                "spotify:playlist:pl4".to_string(),
                "spotify:playlist:pl0".to_string(),
            ],
            ..Settings::default()
        };
        let json = serde_json::to_string(&settings).unwrap();
        let restored: Settings = serde_json::from_str(&json).unwrap();
        assert_eq!(restored.sidebar_order, settings.sidebar_order);
        let older: Settings = serde_json::from_str("{}").unwrap();
        assert!(older.sidebar_order.is_empty());
    }

    /// Clicking the search icon in the library header reveals and focuses
    /// the sidebar search field.
    #[test]
    fn clicking_search_in_library_shelf_focuses_search_field() {
        let root = std::env::temp_dir().join(format!(
            "rustispot-sidebar-search-focus-test-{}",
            std::process::id()
        ));
        let dirs = AppDirs {
            config: root.join("config"),
            state: root.join("state"),
            cache: root.join("cache"),
        };
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        let waker = crate::backend::Waker::default();
        waker.attach(&ctx);
        let mut app = App::new(
            &waker,
            dirs,
            Settings::default(),
            AppOptions {
                media_controls: false,
                restore_sign_in: false,
                tray: false,
                autostart: false,
            },
        );
        app.attach(&ctx);
        populate(&mut app);

        // Use the button's actual bounds: the header can gain controls
        // without changing which button this pointer test exercises.
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let search = accessible_node(&tree, "Search Your Library", egui::accesskit::Role::Button);
        let bounds = tree
            .nodes
            .iter()
            .find(|(id, _)| *id == search)
            .and_then(|(_, node)| node.bounds())
            .expect("Search Your Library bounds");
        let search_pos = egui::pos2(
            ((bounds.x0 + bounds.x1) / 2.0) as f32,
            ((bounds.y0 + bounds.y1) / 2.0) as f32,
        );

        // Click on the search button in the Library shelf header.
        frame_events(
            &ctx,
            &mut app,
            vec![
                egui::Event::PointerMoved(search_pos),
                egui::Event::PointerButton {
                    pos: search_pos,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
                egui::Event::PointerButton {
                    pos: search_pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );

        // Advance one frame so the focused widget processes events.
        frame(&ctx, &mut app);

        // Verify the search field is shown and has keyboard focus.
        let search_id = egui::Id::unique("sidebar-search");
        let has_focus = ctx.memory(|m| m.has_focus(search_id));
        assert!(
            has_focus,
            "sidebar-search must have keyboard focus after clicking the search icon"
        );

        app.backend.shutdown();
        let _ = std::fs::remove_dir_all(root);
    }

    /// The badges at the right end of the top bar sit in a right-to-left
    /// layout, which does not wrap and does not clip: anything that does not
    /// fit marches left over the search field. Draw the real bar and check
    /// that it never does.
    #[test]
    fn the_top_bar_badges_never_cover_the_search_field() {
        use crate::updates::{DownloadState, Installation, Kind, Prepared};
        use egui::accesskit::{Action as AccessibleAction, Role};
        // `widgets::search_field` insets its text this far from the pill's
        // right edge, so the pill reaches past the rect the field reports.
        const FIELD_RIGHT_INSET: f32 = 30.0;
        let (ctx, mut app) = accessible_app("topbar-badges");
        // The panels open at once, so each width measures the bar beside a
        // settled panel rather than one sliding in.
        app.motion.set(true);
        app.open(Page::Playlist("pl1".into()));
        for panel in [None, Some("queue"), Some("now-playing")] {
            app.show_queue_panel = panel == Some("queue");
            app.show_now_playing_panel = panel == Some("now-playing");
            for (label, state) in [
                (None, DownloadState::Idle),
                (Some("Update to 9.9.9"), DownloadState::Idle),
                (
                    Some("Downloading update…"),
                    DownloadState::Downloading {
                        received: 1,
                        total: 2,
                    },
                ),
                (
                    Some("Update ready"),
                    DownloadState::Ready(Box::new(Prepared::sample(
                        Installation {
                            executable: "/test/rustispot".into(),
                            kind: Kind::Portable,
                        },
                        "9.9.9",
                    ))),
                ),
            ] {
                app.update_download = state;
                app.update = label.map(|_| crate::updates::Release {
                    version: "9.9.9".into(),
                    url: "https://example.invalid/releases".into(),
                    published_at: None,
                });
                // Keep the original 760-point coverage without a right panel,
                // and the reported 1080-point size with one. Full-height panel
                // placement at 760 points is checked independently below.
                let widths: &[f32] = if panel.is_some() {
                    &[1080.0, 1120.0, 1200.0, 1280.0, 1440.0, 1600.0, 1920.0]
                } else {
                    &[
                        760.0, 800.0, 860.0, 900.0, 1000.0, 1080.0, 1200.0, 1280.0, 1440.0, 1600.0,
                        1920.0,
                    ]
                };
                for &width in widths {
                    let narrowest = width == widths[0];
                    let mut draw = || {
                        let mut output = ctx.run_ui(
                            egui::RawInput {
                                screen_rect: Some(egui::Rect::from_min_size(
                                    egui::Pos2::ZERO,
                                    egui::vec2(width, 620.0),
                                )),
                                ..Default::default()
                            },
                            |ui| app.frame_ui(ui),
                        );
                        output.textures_delta.clear();
                        output
                            .platform_output
                            .accesskit_update
                            .expect("screen-reader tree")
                    };
                    // The first frame settles the new window size.
                    draw();
                    let tree = draw();
                    let badge = |label: &str| {
                        tree.nodes
                            .iter()
                            .find(|(_, node)| {
                                node.role() == Role::Button
                                    && node.label().is_some_and(|name| name.starts_with(label))
                            })
                            .and_then(|(_, node)| node.bounds())
                            .map(|bounds| bounds.x0 as f32)
                    };
                    let field = ctx
                        .read_response(egui::Id::unique("global-search"))
                        .expect("the search field")
                        .rect
                        .right()
                        + FIELD_RIGHT_INSET;
                    // Collapsed to an icon a badge keeps its label for a screen
                    // reader, so it is found at every width.
                    let device = badge("Playing on").expect("the device badge");
                    assert!(
                        device >= field,
                        "the device badge covers {} px of the search field at {width} px",
                        field - device
                    );
                    if let Some(label) = label {
                        let release = badge(label).expect("the update badge");
                        assert!(
                            release >= field,
                            "the update badge covers {} px of the search field at {width} px",
                            field - release
                        );
                        if narrowest {
                            let button = accessible_node(&tree, label, Role::Button);
                            let mut output = ctx.run_ui(
                                egui::RawInput {
                                    screen_rect: Some(egui::Rect::from_min_size(
                                        egui::Pos2::ZERO,
                                        egui::vec2(width, 620.0),
                                    )),
                                    events: vec![accessible_action(
                                        button,
                                        AccessibleAction::Click,
                                        None,
                                    )],
                                    ..Default::default()
                                },
                                |ui| app.frame_ui(ui),
                            );
                            output.textures_delta.clear();
                            assert!(
                                app.show_update,
                                "the collapsed {label} badge must open the updater"
                            );
                            app.show_update = false;
                        }
                    }
                }
            }
        }
        app.backend.shutdown();
    }
    /// The device popup lists this computer's audio outputs on request,
    /// by name, and writes the chosen one's id to `audio_device`; System
    /// default clears it (#963).
    #[test]
    fn the_device_popup_chooses_this_computers_audio_output() {
        use egui::accesskit::{Action as AccessibleAction, Role};
        let (ctx, mut app) = accessible_app("audio-outputs");
        app.show_devices = true;
        app.settings.audio_device = None;
        app.output_devices = Loadable::Loaded(demo_outputs()[..2].to_vec());
        let click = |ctx: &egui::Context, app: &mut App, label: &str| {
            let tree = accessible_frame(ctx, app, vec![]);
            let node = accessible_node(&tree, label, Role::Button);
            accessible_frame(
                ctx,
                app,
                vec![accessible_action(node, AccessibleAction::Click, None)],
            );
        };
        let listed = |ctx: &egui::Context, app: &mut App, label: &str| {
            accessible_frame(ctx, app, vec![])
                .nodes
                .iter()
                .any(|(_, node)| node.label() == Some(label))
        };
        let voicemeeter = "VoiceMeeter Input (VB-Audio VoiceMeeter VAIO)";
        accessible_frame(&ctx, &mut app, vec![]);
        assert!(
            !listed(&ctx, &mut app, voicemeeter),
            "listed only on request"
        );
        click(&ctx, &mut app, "Audio output");
        assert!(listed(&ctx, &mut app, "System default"));
        assert!(
            app.output_devices.get().is_some(),
            "an earlier list stays while it is read again"
        );
        click(&ctx, &mut app, voicemeeter);
        accessible_frame(&ctx, &mut app, vec![]);
        let voicemeeter_id = demo_outputs()[1].id.as_str().to_string();
        assert_eq!(app.settings.audio_device, Some(voicemeeter_id.clone()));
        assert!(listed(&ctx, &mut app, voicemeeter), "shown by its name");
        assert!(!listed(&ctx, &mut app, &voicemeeter_id));
        click(&ctx, &mut app, "System default");
        accessible_frame(&ctx, &mut app, vec![]);
        assert_eq!(app.settings.audio_device, None);
        app.backend.shutdown();
    }

    /// A name an older build saved shows as that device, chosen, and gives
    /// way to its id once playback opened on it; a name no output has, such
    /// as an ALSA one from before PipeWire's host, stays listed as saved.
    #[test]
    fn an_old_saved_output_name_shows_and_becomes_its_id() {
        let (ctx, mut app) = accessible_app("audio-outputs");
        app.show_devices = true;
        app.output_devices = Loadable::Loaded(demo_outputs());
        let speakers = demo_outputs()[0].clone();
        app.settings.audio_device = Some(speakers.name.clone());
        accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let node = accessible_node(&tree, "Audio output", egui::accesskit::Role::Button);
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(
                node,
                egui::accesskit::Action::Click,
                None,
            )],
        );
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let rows = tree
            .nodes
            .iter()
            .filter(|(_, node)| node.label() == Some(speakers.name.as_str()))
            .count();
        assert_eq!(
            rows, 1,
            "the saved name is the listed device, not a row of its own"
        );

        // Another choice made meanwhile is kept.
        app.settings.audio_device = Some("other".into());
        app.on_audio_device_found(&speakers.name, speakers.id.as_str().into());
        assert_eq!(app.settings.audio_device.as_deref(), Some("other"));
        app.settings.audio_device = Some(speakers.name.clone());
        app.on_audio_device_found(&speakers.name, speakers.id.as_str().into());
        assert_eq!(
            app.settings.audio_device.as_deref(),
            Some(speakers.id.as_str())
        );

        app.settings.audio_device = Some("PipeWire Sound Server".into());
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        assert!(
            tree.nodes
                .iter()
                .any(|(_, node)| node.label() == Some("PipeWire Sound Server"))
        );
        app.backend.shutdown();
    }

    /// Clicking a page's header cover shows Spotify's largest artwork, and a
    /// click on it, a click beside it, or Esc closes it (#586). Liked Songs'
    /// drawn cover has nothing to enlarge.
    #[test]
    fn clicking_a_header_cover_enlarges_it_until_any_click_or_escape() {
        use egui::accesskit::{Action as AccessibleAction, Role};
        let (ctx, mut app) = accessible_app("cover-art");
        let open = |ctx: &egui::Context, app: &mut App| {
            let tree = accessible_frame(ctx, app, vec![]);
            let cover = accessible_node(&tree, "Enlarge cover", Role::Button);
            accessible_frame(
                ctx,
                app,
                vec![accessible_action(cover, AccessibleAction::Click, None)],
            );
            let Some(Dialog::CoverArt { url, title, .. }) = &app.dialog else {
                panic!("the cover opens enlarged: {:?}", app.dialog);
            };
            assert!(url.ends_with("/640"), "the largest artwork: {url}");
            assert_eq!(title, "Late night focus");
            // The modal's first frame only measures it.
            accessible_frame(ctx, app, vec![]);
            accessible_frame(ctx, app, vec![])
        };
        app.open(Page::Playlist("pl1".into()));
        accessible_frame(&ctx, &mut app, vec![]);
        let centre = egui::pos2(640.0, 400.0);
        for close in [
            pointer_click(centre, egui::PointerButton::Primary),
            pointer_click(egui::pos2(8.0, 8.0), egui::PointerButton::Primary),
            vec![egui::Event::Key {
                key: egui::Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }],
        ] {
            let tree = open(&ctx, &mut app);
            accessible_node(&tree, "Late night focus", Role::Image);
            accessible_frame(&ctx, &mut app, close);
            accessible_frame(&ctx, &mut app, vec![]);
            assert!(app.dialog.is_none(), "it closes");
            assert_eq!(app.page(), &Page::Playlist("pl1".into()), "on its page");
        }
        app.open(Page::LikedSongs);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        assert!(
            !tree
                .nodes
                .iter()
                .any(|(_, node)| node.label() == Some("Enlarge cover")),
            "Liked Songs has no artwork to enlarge"
        );
        app.backend.shutdown();
    }

    #[test]
    fn saved_toggles_stay_green_while_hovered() {
        // alb0 is saved, its first song is liked, and so is the song in
        // the player bar, so all three save toggles show their on state.
        type Pick = fn(&egui::accesskit::Rect) -> bool;
        let targets: [(&str, &str, Pick); 3] = [
            ("album header", "Remove from Your Library", |_| true),
            ("song row", "Remove from Liked Songs", |b| b.y1 < 700.0),
            ("player bar", "Add to playlist", |b| b.y0 > 700.0),
        ];
        for theme in ["dark", "light"] {
            for (place, label, pick) in targets {
                let (ctx, mut app) = accessible_app(&format!("saved-hover-{theme}"));
                app.open(Page::Album("alb0".into()));
                app.settings.theme = if theme == "light" {
                    crate::settings::ThemeChoice::Light
                } else {
                    crate::settings::ThemeChoice::Dark
                };
                app.actions.push(Action::SettingsChanged);
                let mut frame = |events| {
                    let mut output = ctx.run_ui(
                        egui::RawInput {
                            screen_rect: Some(egui::Rect::from_min_size(
                                egui::Pos2::ZERO,
                                egui::vec2(1280.0, 800.0),
                            )),
                            events,
                            ..Default::default()
                        },
                        |ui| app.frame_ui(ui),
                    );
                    output.textures_delta.clear();
                    output
                };
                frame(vec![]);
                let tree = frame(vec![])
                    .platform_output
                    .accesskit_update
                    .expect("screen-reader tree");
                let bounds = tree
                    .nodes
                    .iter()
                    .filter(|(_, node)| {
                        node.label() == Some(label) && node.role() == egui::accesskit::Role::Button
                    })
                    .filter_map(|(_, node)| node.bounds())
                    .find(pick)
                    .unwrap_or_else(|| panic!("missing {place} {label:?}"));
                let centre = egui::pos2(
                    (bounds.x0 + bounds.x1) as f32 / 2.0,
                    (bounds.y0 + bounds.y1) as f32 / 2.0,
                );
                // The highlight fades in.
                for _ in 0..20 {
                    frame(vec![egui::Event::PointerMoved(centre)]);
                }
                let output = frame(vec![egui::Event::PointerMoved(centre)]);
                // Icons are textured rects tinted by their fill.
                let tints: Vec<_> = output
                    .shapes
                    .iter()
                    .filter_map(|shape| match &shape.shape {
                        egui::Shape::Rect(rect)
                            if rect.brush.is_some() && rect.rect.contains(centre) =>
                        {
                            Some(rect.fill)
                        }
                        _ => None,
                    })
                    .collect();
                assert!(
                    tints.contains(&app.palette.accent_hover),
                    "a hovered {place} button in {theme} must still look saved: {tints:?}"
                );
                assert!(!tints.contains(&app.palette.text), "{place} in {theme}");
                app.backend.shutdown();
            }
        }
    }

    #[test]
    fn side_panels_keep_their_full_height_beside_the_page_toolbar() {
        for theme in ["dark", "light"] {
            let (ctx, mut app) = accessible_app(&format!("full-height-panels-{theme}"));
            app.open(Page::Playlist("pl1".into()));
            app.settings.theme = if theme == "light" {
                crate::settings::ThemeChoice::Light
            } else {
                crate::settings::ThemeChoice::Dark
            };
            app.actions.push(Action::SettingsChanged);
            for panel in ["queue", "now-playing"] {
                app.show_queue_panel = panel == "queue";
                app.show_now_playing_panel = panel == "now-playing";
                for width in [760.0, 1080.0, 1600.0] {
                    for _ in 0..3 {
                        let mut output = ctx.run_ui(
                            egui::RawInput {
                                screen_rect: Some(egui::Rect::from_min_size(
                                    egui::Pos2::ZERO,
                                    egui::vec2(width, 800.0),
                                )),
                                ..Default::default()
                            },
                            |ui| app.frame_ui(ui),
                        );
                        output.textures_delta.clear();
                    }
                    let rect = |name: &str| {
                        egui::containers::panel::PanelState::load(
                            &ctx,
                            crate::ui::root_panel_id(name),
                        )
                        .expect("the panel was drawn")
                        .outer_rect
                    };
                    let side = rect(&format!("{panel}-panel"));
                    let library = rect("sidebar");
                    let player = rect("player-bar");
                    assert_eq!(side.top(), library.top(), "{panel} at {width} in {theme}");
                    assert_eq!(
                        side.top(),
                        rect("topbar").bottom(),
                        "{panel} must start under the spanning top bar"
                    );
                    assert_eq!(side.bottom(), player.top());
                    let search = ctx
                        .read_response(egui::Id::unique("global-search"))
                        .unwrap();
                    assert!(
                        search.rect.top() < side.top(),
                        "the top bar's search sits above {panel}"
                    );
                }
            }
            app.backend.shutdown();
        }
    }

    /// #644: Go to song radio from a list names the radio after the song
    /// even when the song was never played or seen on a radio, instead of
    /// opening a page titled just "Radio" with no cover.
    #[test]
    fn song_radio_from_liked_songs_is_named_after_the_song() {
        let (ctx, mut app) = accessible_app("liked-song-radio");
        let view = crate::ui::collection::liked;
        let song = app
            .library
            .liked
            .items
            .last()
            .expect("a liked song")
            .track
            .clone();
        let seed = song.uri.clone();
        // Only songs that played or came back from a radio are cached.
        app.track_cache.clear();
        view_frame(&ctx, &mut app, vec![], view);
        let text = view_frame(&ctx, &mut app, vec![], view);
        let row = text
            .iter()
            .rev()
            .find(|(text, _)| text == &song.name)
            .unwrap_or_else(|| panic!("{} in Liked Songs", song.name))
            .1
            .center();
        view_frame(
            &ctx,
            &mut app,
            pointer_click(row, egui::PointerButton::Secondary),
            view,
        );
        let text = view_frame(&ctx, &mut app, vec![], view);
        let radio = text
            .iter()
            .find(|(text, _)| text == "Go to song radio")
            .expect("the song's menu")
            .1
            .center();
        app.actions.clear();
        view_frame(
            &ctx,
            &mut app,
            pointer_click(radio, egui::PointerButton::Primary),
            view,
        );
        let actions = std::mem::take(&mut app.actions);
        assert!(
            matches!(actions.as_slice(), [Action::OpenSongRadio { uri, .. }] if uri == &seed),
            "the menu opens the song's radio: {actions:?}"
        );
        assert!(
            app.track_cache.is_empty(),
            "the menu leaves the cache to the action, applied after drawing"
        );
        for action in actions {
            app.apply(action, &ctx);
        }
        assert_eq!(app.page(), &Page::Radio(seed.clone()));
        assert_eq!(
            app.radio_name(&seed),
            Some(format!("{} Radio", song.name)),
            "the radio is named after the song"
        );
        assert_eq!(
            app.radio_pages[&seed].name,
            Some(format!("{} Radio", song.name)),
            "the page keeps the name"
        );
        app.backend.shutdown();
    }

    /// A song already cached from an album's song list, which comes without
    /// the album, takes the row's album for the radio's cover, while what
    /// the cache already knows is kept.
    #[test]
    fn song_radio_takes_the_rows_album_art_for_a_cached_song() {
        let (ctx, mut app) = accessible_app("song-radio-album-art");
        let song = app
            .library
            .liked
            .items
            .last()
            .expect("a liked song")
            .track
            .clone();
        assert!(
            song.album.as_ref().is_some_and(|a| !a.images.is_empty()),
            "the demo's liked song has album art"
        );
        let seed = song.uri.clone();
        let id = crate::util::uri_id(&seed).expect("a track id").to_owned();
        let mut cached = song.clone();
        cached.album = None;
        cached.name = "Cached name".into();
        app.track_cache.clear();
        app.track_cache.insert(id.clone(), cached);
        app.apply(
            Action::OpenSongRadio {
                uri: seed.clone(),
                track: Box::new(song.clone()),
            },
            &ctx,
        );
        assert_eq!(app.page(), &Page::Radio(seed.clone()));
        assert_eq!(
            app.radio_images(&seed),
            song.album.as_ref().unwrap().images,
            "the cover comes from the row's album"
        );
        assert_eq!(
            app.track_cache[&id].name, "Cached name",
            "the cached song is kept"
        );
        app.backend.shutdown();
    }

    /// Discography placeholders fill the old grid, including any space
    /// reserved for pagination, without relying on an outer minimum height.
    #[test]
    fn discography_placeholders_fill_the_previous_grid_height() {
        use crate::ui::widgets;

        let (ctx, mut app) = accessible_app("discography-placeholder-height");
        for light in [false, true] {
            ctx.set_theme(if light {
                egui::Theme::Light
            } else {
                egui::Theme::Dark
            });
            for width in [760.0, 1280.0] {
                for count in [1, 8, 20] {
                    for footer in [0.0, 32.0] {
                        let mut loaded_height = 0.0;
                        let mut output = ctx.run_ui(
                            egui::RawInput {
                                screen_rect: Some(egui::Rect::from_min_size(
                                    egui::Pos2::ZERO,
                                    egui::vec2(width, 6000.0),
                                )),
                                ..Default::default()
                            },
                            |ui| {
                                ui.set_width(width - 298.0);
                                loaded_height = ui
                                    .scope(|ui| {
                                        widgets::grid(ui, |ui| {
                                            for index in 0..count {
                                                let album = super::album(index);
                                                widgets::card(
                                                    ui,
                                                    &mut app,
                                                    None,
                                                    &album.name,
                                                    "2026 • Album",
                                                    widgets::CardCover::square(false),
                                                );
                                            }
                                        });
                                        ui.add_space(footer);
                                    })
                                    .response
                                    .rect
                                    .height();
                            },
                        );
                        output.textures_delta.clear();
                        let palette = app.palette;
                        let locale = app.locale;
                        let mut skeleton_height = 0.0;
                        let mut output = ctx.run_ui(
                            egui::RawInput {
                                screen_rect: Some(egui::Rect::from_min_size(
                                    egui::Pos2::ZERO,
                                    egui::vec2(width, 6000.0),
                                )),
                                ..Default::default()
                            },
                            |ui| {
                                ui.set_width(width - 298.0);
                                skeleton_height = ui
                                    .scope(|ui| {
                                        widgets::grid(ui, |ui| {
                                            widgets::skeleton_cards_filling(
                                                ui,
                                                &palette,
                                                locale,
                                                count,
                                                false,
                                                loaded_height,
                                            );
                                        });
                                    })
                                    .response
                                    .rect
                                    .height();
                            },
                        );
                        output.textures_delta.clear();
                        assert!(
                            (skeleton_height - loaded_height).abs() <= 1.0,
                            "{width}px, light={light}, {count} cards, footer={footer}: \
                             loaded {loaded_height}, skeletons {skeleton_height}"
                        );
                    }
                }
            }
        }
        app.backend.shutdown();
    }

    /// Choosing a discography category for the first time must not move the
    /// page: placeholders replace the old category and reserve its height
    /// until the selected category arrives.
    #[test]
    fn a_discography_category_keeps_the_page_scrolled_while_it_loads() {
        for width in [760.0, 1280.0] {
            for light in [false, true] {
                check_discography_category_scroll(width, light);
            }
        }
    }

    /// Exercises the category change at one window width and theme.
    fn check_discography_category_scroll(width: f32, light: bool) {
        use egui::accesskit::Role;

        let (ctx, mut app) = accessible_app("discography-filter-scroll");
        app.settings.theme = if light {
            crate::settings::ThemeChoice::Light
        } else {
            crate::settings::ThemeChoice::Dark
        };
        // More than six placeholders can fill: preserving the old height
        // must work for a long discography too.
        let releases: Vec<_> = (0..20)
            .map(|index| {
                let mut album = super::album(index);
                album.name = format!("Previous release {index}");
                album
            })
            .collect();
        let mut list = PagedList::default();
        list.absorb(0, super::page(releases));
        app.artist_pages
            .get_mut("art0")
            .unwrap()
            .albums
            .insert(DiscographyFilter::All.groups().to_string(), list);
        let page = Page::Artist("art0".into());
        app.open(page.clone());
        let scrolled_id = egui::Id::unique(("page-scrolled", page.encode()));
        let singles = DiscographyFilter::Singles.label(app.locale).into_owned();
        let screen = egui::vec2(width, 900.0);
        let mut time = 0.0;
        let mut draw = |app: &mut App, events: Vec<egui::Event>| {
            time += 1.0 / 60.0;
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, screen)),
                    time: Some(time),
                    events,
                    ..Default::default()
                },
                |ui| app.frame_ui(ui),
            );
            output.textures_delta.clear();
            let offset = ctx
                .data(|data| data.get_temp::<f32>(scrolled_id))
                .unwrap_or(0.0);
            let tree = output.platform_output.accesskit_update.unwrap();
            (offset, tree)
        };
        for _ in 0..4 {
            draw(&mut app, Vec::new());
        }
        // As far on every system: a notch goes a third as far on a Mac.
        let wheel = |steps: f32| {
            let notch = ctx.options(|options| options.input_options.line_scroll_speed);
            let notches = steps * 120.0 / notch;
            vec![
                egui::Event::PointerMoved(egui::pos2(550.0, 400.0)),
                egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Line,
                    delta: egui::vec2(0.0, -notches),
                    phase: egui::TouchPhase::Move,
                    modifiers: egui::Modifiers::NONE,
                    source: egui::MouseWheelSource::Unknown,
                },
            ]
        };
        let chip_bounds = |tree: &egui::accesskit::TreeUpdate| {
            tree.nodes
                .iter()
                .find(|(_, node)| {
                    node.role() == Role::Button && node.label() == Some(singles.as_str())
                })
                .and_then(|(_, node)| node.bounds())
        };
        // egui smooths a wheel notch over a few frames, so let the page come
        // to rest after each one before reading the chip's position.
        macro_rules! settle {
            () => {{
                let mut last = f32::NAN;
                let mut still = 0;
                let mut offset = 0.0;
                for _ in 0..120 {
                    offset = draw(&mut app, Vec::new()).0;
                    if (offset - last).abs() < 0.01 {
                        still += 1;
                    } else {
                        still = 0;
                    }
                    last = offset;
                    if still >= 3 {
                        break;
                    }
                }
                offset
            }};
        }
        let mut at = None;
        let mut before = 0.0;
        // Half a step back once a step has passed the chip, or a chip that
        // sits between two whole notches is never where it can be clicked.
        let mut step: f32 = 1.0;
        // Below the bar, which a Mac's window buttons make taller.
        let top =
            f64::from(crate::theme::top_bar_height() + crate::theme::titlebar_inset(&ctx)) + 4.0;
        for _ in 0..20 {
            let (offset, tree) = draw(&mut app, Vec::new());
            let Some(bounds) = chip_bounds(&tree) else {
                draw(&mut app, wheel(step));
                settle!();
                continue;
            };
            if bounds.y0 >= top && bounds.y1 <= 200.0 {
                before = offset;
                at = Some(egui::pos2(
                    ((bounds.x0 + bounds.x1) / 2.0) as f32,
                    ((bounds.y0 + bounds.y1) / 2.0) as f32,
                ));
                break;
            }
            let down = bounds.y0 >= top;
            if down != (step > 0.0) {
                step /= -2.0;
            }
            draw(&mut app, wheel(step));
            settle!();
        }
        let at = at.unwrap_or_else(|| panic!("no visible {singles:?} chip"));
        draw(
            &mut app,
            vec![
                egui::Event::PointerMoved(at),
                egui::Event::PointerButton {
                    pos: at,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
                egui::Event::PointerButton {
                    pos: at,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
        let after = settle!();
        assert_eq!(
            app.artist_pages["art0"].filter,
            DiscographyFilter::Singles,
            "the click must select the chip"
        );
        assert!(
            (after - before).abs() <= 1.0,
            "selecting {singles:?} moved the page from {before} to {after}"
        );

        let (_, tree) = draw(&mut app, Vec::new());
        let loading = crate::i18n::gettext(app.locale, "Loading…");
        assert!(
            tree.nodes.iter().any(|(_, node)| {
                node.label() == Some(loading.as_ref()) || node.value() == Some(loading.as_ref())
            }),
            "the selected category shows loading placeholders"
        );
        assert!(
            tree.nodes.iter().all(|(_, node)| {
                !node
                    .label()
                    .is_some_and(|label| label.starts_with("Previous release "))
            }),
            "the previous category's cards must disappear while loading"
        );

        // The answer arrives with as many cards as the list it replaces, so
        // taking its place must leave the reader where they were.
        let mut list = PagedList::default();
        list.absorb(
            0,
            super::page(
                (0..20)
                    .map(|index| {
                        let mut album = super::album(index);
                        album.name = format!("Selected single {index}");
                        album.album_type = Some("single".into());
                        album
                    })
                    .collect(),
            ),
        );
        app.artist_pages
            .get_mut("art0")
            .unwrap()
            .albums
            .insert(DiscographyFilter::Singles.groups().to_string(), list);
        let loaded = settle!();
        assert_eq!(
            app.artist_pages["art0"].filter,
            DiscographyFilter::Singles,
            "the loaded category remains selected"
        );
        assert!(
            (loaded - before).abs() <= 1.0,
            "loading {singles:?} moved the page from {before} to {loaded}"
        );
        let (_, tree) = draw(&mut app, Vec::new());
        assert!(
            tree.nodes.iter().any(|(_, node)| {
                node.label()
                    .is_some_and(|label| label.starts_with("Selected single "))
            }),
            "the selected category replaces the placeholders"
        );
        app.backend.shutdown();
    }

    /// At a fractional zoom such as 90%, the account menu sat a pixel apart
    /// on alternate repaints while a song played: it was lined up by its
    /// end, from the width it measured on the last frame, and that width
    /// depends on where it sits on the pixel grid.
    #[test]
    fn the_account_menu_holds_still_at_a_fractional_zoom() {
        use egui::accesskit::{Action as AccessibleAction, Role};
        for zoom in [0.9_f32, 1.0, 1.1, 1.25] {
            let (ctx, mut app) = accessible_app("account-menu-zoom");
            app.settings.zoom = zoom;
            ctx.set_zoom_factor(zoom);
            let now = app.now_playing().expect("the demo plays a song");
            app.local_ready = true;
            app.local.track = Some(crate::player::LocalTrack {
                uri: now.uri,
                title: now.title,
                artists: now.artists,
                album: now.album_name,
                art_url: now.art_url,
                art_small_url: now.art_small,
                duration_ms: now.duration_ms.max(200_000),
                is_episode: false,
            });
            app.local.playback = crate::player::Playback::Playing;
            app.local.position_ms = 60_000;
            let name = app.user.as_ref().expect("signed in").name().to_string();
            // A 1920 by 1040 pixel window.
            let size = egui::vec2(1920.0, 1040.0) / zoom;
            let mut time = 0.0;
            let mut frame = |app: &mut App, events: Vec<egui::Event>| {
                time += 0.25;
                let mut output = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                        time: Some(time),
                        predicted_dt: 1.0 / 60.0,
                        events,
                        ..Default::default()
                    },
                    |ui| app.frame_ui(ui),
                );
                output.textures_delta.clear();
                let tree = output.platform_output.accesskit_update.expect("tree");
                let avatar = tree.nodes.iter().find(|(_, node)| {
                    node.label() == Some(name.as_str()) && node.role() == Role::Button
                });
                let avatar = avatar.map(|(id, node)| (*id, node.bounds()));
                let menu = ctx.memory(|memory| {
                    memory
                        .areas()
                        .visible_layer_ids()
                        .into_iter()
                        .filter(|layer| layer.order == egui::Order::Foreground)
                        .find_map(|layer| memory.area_rect(layer.id))
                });
                (avatar, menu)
            };
            for _ in 0..4 {
                frame(&mut app, vec![]);
            }
            let (avatar, _) = frame(&mut app, vec![]);
            let (avatar, bounds) = avatar.expect("the avatar");
            let click = accessible_action(avatar, AccessibleAction::Click, None);
            frame(&mut app, vec![click]);
            let (_, first) = frame(&mut app, vec![]);
            let first = first.expect("the menu opened");
            for step in 0..12 {
                app.local.position_ms = 60_000 + step * 250;
                let (_, menu) = frame(&mut app, vec![]);
                assert_eq!(
                    menu,
                    Some(first),
                    "zoom {zoom}, repaint {step}: the menu held still"
                );
            }
            // It still ends at the avatar, within two pixels.
            let avatar_right = bounds.expect("the avatar's bounds").x1 as f32;
            assert!(
                (first.right() - avatar_right).abs() <= 2.0 / zoom,
                "zoom {zoom}: the menu {first:?} ends at the avatar's right edge {avatar_right}"
            );
            app.backend.shutdown();
        }
    }
}
