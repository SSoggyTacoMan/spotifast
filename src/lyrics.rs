//! Lyrics for the playing track, from Spotify, a local file or LRCLIB.
//!
//! [LRCLIB](https://lrclib.net) provides plain and LRC-synced lyrics without an
//! account or key. RustiSpot tries Spotify's transcription first when the
//! playback session is signed in, then LRCLIB.
//!
//! Matching starts with an exact lookup, then ranks search results. Track
//! length is the strongest signal for distinguishing versions with the same
//! title.

use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{Context, Result};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use sha1::{Digest, Sha1};

mod amll;
mod better_lyrics;
mod lrc_red;
mod lrcmux;
mod netease;
mod remote;
pub mod sources;
mod spicy;
pub mod translate;
mod ttml;
mod unison;

pub use amll::fetch_amll;
pub use better_lyrics::fetch_better_lyrics;
pub use lrc_red::fetch_lrc_red;
pub use lrcmux::fetch_lrcmux;
pub use netease::fetch_netease;
pub use spicy::{attribution_title, parse_spicy_sdk_body};
pub use unison::fetch_unison;

const API: &str = "https://lrclib.net/api";
/// Lyrics do not change; a cached answer is good for this long unless the
/// listener chose otherwise (`keep_for`).
const CACHE_LIFETIME: Duration = Duration::from_secs(30 * 24 * 60 * 60);
/// How many days a saved answer is used before its sources are asked again:
/// the lyrics settings' Keep lyrics for, 30 unless chosen. One per process,
/// as the settings are.
static KEEP_DAYS: std::sync::atomic::AtomicU32 =
    std::sync::atomic::AtomicU32::new((CACHE_LIFETIME.as_secs() / (24 * 60 * 60)) as u32);
/// Bumped when stored lyrics are cleared, so a lookup already running
/// cannot write its answer back afterwards.
static CACHE_GEN: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// The cache generation a lookup should keep while it runs.
/// Held while clearing and while a lookup checks the generation and writes,
/// so a lookup that began before a clear can never write after it.
static CACHE_WRITE: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Saves `found` unless the cache was cleared since `generation` was read.
pub fn store_if_current(path: &Path, found: &Option<Lyrics>, generation: u64) {
    write_if_current(generation, || write_cache(path, found));
}

/// Runs `write` unless the cache was cleared since `generation` was read.
fn write_if_current(generation: u64, write: impl FnOnce()) {
    holding_cache(|| {
        if CACHE_GEN.load(std::sync::atomic::Ordering::SeqCst) == generation {
            write();
        }
    });
}

/// Runs `change` while nothing else writes to the cache or clears it.
fn holding_cache(change: impl FnOnce()) {
    let _write = CACHE_WRITE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    change();
}

tokio::task_local! {
    /// The cache generation the lookup in this task was asked under.
    static LOOKUP_GEN: u64;
}

/// Runs `lookup` under `generation`, so every provider it asks, even one
/// started after a clear, saves nothing once that clear has happened.
pub async fn bound_to_cache<T>(generation: u64, lookup: impl std::future::Future<Output = T>) -> T {
    LOOKUP_GEN.scope(generation, lookup).await
}

/// The generation a write must still match: the running lookup's, or now's.
pub fn cache_generation() -> u64 {
    LOOKUP_GEN
        .try_with(|generation| *generation)
        .unwrap_or_else(|_| CACHE_GEN.load(std::sync::atomic::Ordering::SeqCst))
}
/// A cached "none" is good for this long. Spotify's may be wrong and costs a
/// look at LRCLIB every time; LRCLIB's changes as people upload new songs.
const NONE_LIFETIME: Duration = Duration::from_secs(7 * 24 * 60 * 60);
/// The version of what a cached answer records. An answer saved by an older
/// version is asked for again, once, so it gains what that version did not
/// keep; until the new answer arrives it still covers an outage. Files
/// without a version are version 0, which kept neither the source of every
/// answer nor its writers.
const CACHE_VERSION: u32 = 3;
/// A candidate this far from the playing track's length is another
/// recording, however well the names match.
const MAX_DRIFT_SECS: f64 = 30.0;
/// LRCLIB answers about one request a second and says how long to wait.
/// A search right after a missed exact lookup often lands in that second.
const RATE_LIMIT_RETRIES: u32 = 3;
const SERVICE_RETRIES: u32 = 1;
const LOOKUP_TIMEOUT: Duration = Duration::from_secs(20);
const REQUEST_TIMEOUT: Duration = Duration::from_secs(5);
/// Any longer and the song may have moved on; the error shows instead,
/// and a click on it asks again.
const MAX_RETRY_AFTER: Duration = Duration::from_secs(5);

/// Track metadata used for lyrics lookup.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Query {
    pub artist: String,
    pub title: String,
    pub album: String,
    pub duration_ms: u32,
    /// The recording's ISRC, when Spotify gave one. A single and its album
    /// cut share a name and nearly a length but not always the words; an
    /// ISRC names one recording, so a catalogue filed by it is asked first.
    pub isrc: Option<String>,
}

/// One timed piece of a line, usually a syllable or a whole word.
///
/// RustiSpot's own formats (LRC, Spotify, local tags) leave lines whole, so
/// these are only present on word-synced lyrics. Every field added after the
/// first cached format is optional and defaults, keeping old cache files
/// readable.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Syllable {
    pub at_ms: u32,
    /// When the syllable stops sounding. Zero when the source omitted it.
    #[serde(default)]
    pub end_ms: u32,
    pub text: String,
    #[serde(default)]
    pub transliterated: Option<String>,
    /// The next syllable continues this word, so no space goes between them.
    #[serde(default)]
    pub part_of_word: bool,
    /// The same marker for `transliterated`, which can split words where the
    /// original text does not, as Japanese does. Falls back to `part_of_word`
    /// when the source never said.
    #[serde(default)]
    pub transliterated_part_of_word: Option<bool>,
}

impl Syllable {
    /// How much of the syllable has been sung at `position_ms`, from 0 to 1.
    pub fn progress(&self, position_ms: u32) -> f32 {
        span_progress(self.at_ms, self.end_ms, position_ms)
    }
}

/// How much of a timed span has played at `position_ms`, from 0 to 1.
pub fn span_progress(at_ms: u32, end_ms: u32, position_ms: u32) -> f32 {
    if position_ms <= at_ms {
        return 0.0;
    }
    if end_ms <= at_ms {
        return 1.0;
    }
    ((position_ms - at_ms) as f32 / (end_ms - at_ms) as f32).clamp(0.0, 1.0)
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Line {
    /// When the line starts; `None` in lyrics that carry no timing.
    pub at_ms: Option<u32>,
    pub text: String,
    /// When the line stops sounding; `None` when the source omitted it.
    #[serde(default)]
    pub end_ms: Option<u32>,
    /// Word-level timing, empty on line-synced and plain lyrics.
    #[serde(default)]
    pub syllables: Vec<Syllable>,
    /// Backing vocals sung under this line.
    #[serde(default)]
    pub background: Vec<Syllable>,
    /// A duet line sung by the other side of the conversation.
    #[serde(default)]
    pub opposite_aligned: bool,
    /// Who sings this line, by the source's own name for them. `None` when
    /// it names nobody, or everybody.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub singer: Option<String>,
    #[serde(default)]
    pub transliterated: Option<String>,
    #[serde(default)]
    pub translated: Option<String>,
    /// A translation of `background`, without the brackets around it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub background_translated: Option<String>,
}

/// One translation for all of a line's backing vocals, which show as one row.
/// Each loses the brackets that mark it as a backing vocal: the smaller row
/// already says so.
fn join_backing_translations(parts: impl IntoIterator<Item = String>) -> Option<String> {
    let parts: Vec<String> = parts
        .into_iter()
        .map(|part| without_wrapping_brackets(&part).to_string())
        .filter(|part| !part.is_empty())
        .collect();
    (!parts.is_empty()).then(|| parts.join(" "))
}

/// `text` without the brackets around all of it, or a lone one at its edge,
/// as Spicy Lyrics Mobile's `WrappingParens`. Brackets inside it stay, and so
/// do the ones in `(a) b (c)`, where the first closes before the end.
fn without_wrapping_brackets(text: &str) -> &str {
    let text = text.trim();
    let inner = match (text.strip_prefix('('), text.strip_suffix(')')) {
        (Some(_), Some(_)) => {
            let mut depth = 0usize;
            let closes_early = text[..text.len() - 1].chars().any(|ch| {
                match ch {
                    '(' => depth += 1,
                    ')' => depth = depth.saturating_sub(1),
                    _ => {}
                }
                depth == 0
            });
            if closes_early {
                text
            } else {
                &text[1..text.len() - 1]
            }
        }
        (Some(rest), None) if !rest.contains(')') => rest,
        (None, Some(rest)) if !rest.contains('(') => rest,
        _ => text,
    };
    inner.trim()
}

impl Line {
    /// A line with timing only; the source had no word-level detail.
    pub fn new(at_ms: Option<u32>, text: impl Into<String>) -> Self {
        Self {
            at_ms,
            text: text.into(),
            ..Self::default()
        }
    }

    /// Whether this line has word-level timing to animate.
    pub fn has_syllables(&self) -> bool {
        !self.syllables.is_empty()
    }
}

/// A person credited for a community sync, and where to find them.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Credit {
    pub name: String,
    #[serde(default)]
    pub url: Option<String>,
}

/// Where word-synced lyrics came from, and who made them.
///
/// [Spicy Lyrics' terms](https://developers.spicylyrics.org/docs/attribution)
/// require the provider to be shown with the lyrics and, for community
/// syncs, the uploader and maker as well.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Attribution {
    /// `spicy_lyrics`, `apple_music`, `spotify`, or another source name.
    pub source: String,
    #[serde(default)]
    pub uploader: Option<Credit>,
    #[serde(default)]
    pub maker: Option<Credit>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Lyrics {
    pub lines: Vec<Line>,
    /// Every line has a time, so the panel can follow the song.
    pub synced: bool,
    /// The database knows there are no words.
    pub instrumental: bool,
    /// Present on lyrics fetched from Spicy Lyrics.
    #[serde(default)]
    pub attribution: Option<Attribution>,
    #[serde(default)]
    pub song_writers: Vec<String>,
}

impl Lyrics {
    /// Names `source` as where these lyrics came from, unless the provider
    /// already said more. Every answer then has a source to credit.
    pub fn with_source(mut self, source: &str) -> Self {
        if self.attribution.is_none() {
            self.attribution = Some(Attribution {
                source: source.to_owned(),
                ..Attribution::default()
            });
        }
        self
    }

    /// The line being sung at `position_ms`, or `None` before the first one
    /// starts and for lyrics without timing.
    pub fn active_line(&self, position_ms: u32) -> Option<usize> {
        self.active_line_with_hold(position_ms, 0)
    }

    /// The line being sung at `position_ms`, optionally holding the previous line
    /// for up to `hold_ms` to avoid abrupt line switches.
    pub fn active_line_with_hold(&self, position_ms: u32, hold_ms: u32) -> Option<usize> {
        if !self.synced || self.lines.is_empty() {
            return None;
        }
        let started = self
            .lines
            .partition_point(|line| line.at_ms.is_some_and(|at| at <= position_ms));
        let current = started.checked_sub(1)?;
        if hold_ms > 0 && current > 0 {
            let prev = current - 1;
            let prev_end = self.lines[prev].end_ms.or(self.lines[current].at_ms);
            if let Some(end) = prev_end {
                let hold_until = end.saturating_add(hold_ms);
                let curr_end = self.lines[current].end_ms.unwrap_or(u32::MAX);
                if position_ms < hold_until && position_ms < curr_end {
                    return Some(prev);
                }
            }
        }
        Some(current)
    }

    /// Whether any line carries word-level timing.
    pub fn word_synced(&self) -> bool {
        self.lines.iter().any(Line::has_syllables)
    }

    /// Extends synced lines with interlude indicators during musical breaks.
    pub fn with_interludes(mut self, minimal_mode: bool) -> Self {
        if self.synced {
            self.lines = build_display_timeline(&self.lines, minimal_mode, false);
        }
        self
    }
}

pub const NORMAL_INTERLUDE_THRESHOLD_MS: u32 = 3_000;
pub const MINIMAL_INTERLUDE_THRESHOLD_MS: u32 = 5_000;
const INTERLUDE_TIME_PADDING_MS: f64 = -550.0;

/// The three interlude dots' `(start_ms, end_ms)` times: each fills a third of the gap,
/// shifted earlier so the last dot finishes 550ms before the next line.
pub fn interlude_dot_times(start_ms: u32, end_ms: u32) -> [(u32, u32); 3] {
    let total = (end_ms.saturating_sub(start_ms)) as f64;
    let base = total / 3.0;
    let padding = INTERLUDE_TIME_PADDING_MS / 3.0;
    let start = start_ms as f64;
    let dot1 = start.max(start + base + padding);
    let dot2 = dot1.max(start + base * 2.0 + padding * 2.0);
    let dot3 = dot2.max(start + total + INTERLUDE_TIME_PADDING_MS);
    let end1 = dot1.round() as u32;
    let end2 = dot2.round() as u32;
    let end3 = dot3.round() as u32;
    [(start_ms, end1), (end1, end2), (end2, end3)]
}

/// Builds the presentation timeline from lines, inserting interlude lines where vocal
/// pauses exceed the threshold.
pub fn build_display_timeline(
    lines: &[Line],
    minimal_mode: bool,
    hold_through_short_gaps: bool,
) -> Vec<Line> {
    if lines.is_empty() {
        return Vec::new();
    }
    let threshold = if minimal_mode {
        MINIMAL_INTERLUDE_THRESHOLD_MS
    } else {
        NORMAL_INTERLUDE_THRESHOLD_MS
    };

    let is_lead = |line: &Line| {
        !line.text.is_empty() || !line.syllables.is_empty() || !line.background.is_empty()
    };
    if !lines.iter().any(is_lead) {
        return lines.to_vec();
    }

    let mut timeline = Vec::with_capacity(lines.len() + 8);
    let mut previous_lead_end: Option<u32> = None;
    let mut previous_had_lead = false;

    let lead_indices: Vec<usize> = lines
        .iter()
        .enumerate()
        .filter_map(|(i, l)| if is_lead(l) { Some(i) } else { None })
        .collect();

    let mut lead_pos = 0;
    for line in lines {
        let mut shown = line.clone();
        if is_lead(line) {
            let line_start = line.at_ms.unwrap_or(0);
            let first_syllable_start = line
                .syllables
                .iter()
                .map(|s| s.at_ms)
                .min()
                .unwrap_or(line_start);
            let gap_start = if !previous_had_lead {
                0
            } else {
                previous_lead_end.unwrap_or(line_start)
            };
            let gap_end = if !previous_had_lead {
                first_syllable_start
            } else {
                line_start
            };

            if gap_end.saturating_sub(gap_start) >= threshold
                && (previous_lead_end.is_some() || !previous_had_lead)
            {
                let already_has_interlude = timeline
                    .last()
                    .is_some_and(|l: &Line| l.text.is_empty() && l.at_ms.is_some());
                if !already_has_interlude {
                    timeline.push(Line {
                        at_ms: Some(gap_start),
                        end_ms: Some(gap_end),
                        ..Line::default()
                    });
                }
            }

            previous_lead_end = line.end_ms;
            previous_had_lead = true;

            lead_pos += 1;
            if hold_through_short_gaps && lead_pos < lead_indices.len() {
                let next_lead = &lines[lead_indices[lead_pos]];
                if let (Some(curr_end), Some(next_start)) = (line.end_ms, next_lead.at_ms)
                    && next_start > curr_end
                    && next_start - curr_end < threshold
                {
                    shown.end_ms = Some(next_start);
                }
            }
        }
        timeline.push(shown);
    }
    timeline
}

/// Parses Spotify's `color-lyrics` response.
pub fn from_spotify(json: &serde_json::Value) -> Option<Lyrics> {
    let lyrics = json.get("lyrics")?;
    let synced = lyrics.get("syncType").and_then(|value| value.as_str()) == Some("LINE_SYNCED");
    let lines: Vec<Line> = lyrics
        .get("lines")?
        .as_array()?
        .iter()
        .filter_map(|line| {
            let text = line.get("words")?.as_str()?.trim();
            if text.is_empty() || text == "\u{266a}" {
                return None;
            }
            let at_ms = line
                .get("startTimeMs")
                .and_then(|value| {
                    value
                        .as_str()
                        .and_then(|text| text.parse().ok())
                        .or_else(|| value.as_u64().and_then(|n| u32::try_from(n).ok()))
                })
                .filter(|_| synced);
            Some(Line::new(at_ms, text))
        })
        .collect();
    if lines.is_empty() {
        return None;
    }
    let synced = synced && lines.iter().all(|line| line.at_ms.is_some());
    Some(
        Lyrics {
            lines,
            synced,
            instrumental: false,
            ..Lyrics::default()
        }
        .with_source(SPOTIFY_SOURCE),
    )
}

/// The source ids of the answers that come without Spicy Lyrics in front:
/// Spotify's own lyrics, LRCLIB and the files beside a local song.
pub const SPOTIFY_SOURCE: &str = "spotify_lyrics";
pub const LRCLIB_SOURCE: &str = "lrclib";
pub const LOCAL_SOURCE: &str = "local";

/// How one lookup's answer arrived, for the load stats under the credits.
/// It lives only while the answer is on screen; cache files never hold it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LyricsLoad {
    /// From the start of the lookup to its answer.
    pub elapsed: Duration,
    /// The answer was read from the disk cache instead of asked for.
    pub from_cache: bool,
    /// Its source could not be reached, so an older answer stood in.
    pub stale: bool,
}

tokio::task_local! {
    /// The answers the lookup running in this task read from the disk
    /// cache, each with whether it was an outage's older answer.
    static CACHE_READS: std::cell::RefCell<Vec<(Lyrics, bool)>>;
}

/// Records an answer read from the cache for [`timed`]. Outside a timed
/// lookup it does nothing.
fn note_cache_read(found: Option<&Lyrics>, stale: bool) {
    if let Some(lyrics) = found {
        let _ = CACHE_READS.try_with(|reads| reads.borrow_mut().push((lyrics.clone(), stale)));
    }
}

/// Runs a lookup and says how its answer arrived: the time it took and
/// whether the answer that won is one the cache supplied. Sources are asked
/// concurrently and the cascade keeps the best answer, so the cache reads
/// are matched against the answer itself, not counted.
pub async fn timed<E>(
    lookup: impl std::future::Future<Output = std::result::Result<Option<Lyrics>, E>>,
) -> (std::result::Result<Option<Lyrics>, E>, LyricsLoad) {
    let started = std::time::Instant::now();
    let (result, reads) = CACHE_READS
        .scope(std::cell::RefCell::new(Vec::new()), async {
            let result = lookup.await;
            (result, CACHE_READS.with(std::cell::RefCell::take))
        })
        .await;
    let read = result
        .as_ref()
        .ok()
        .and_then(Option::as_ref)
        .and_then(|found| reads.iter().find(|(read, _)| read == found));
    let load = LyricsLoad {
        elapsed: started.elapsed(),
        from_cache: read.is_some(),
        stale: read.is_some_and(|(_, stale)| *stale),
    };
    (result, load)
}

/// Uses saved answers for `days` before asking their sources again.
pub fn keep_for(days: u32) {
    KEEP_DAYS.store(days.max(1), std::sync::atomic::Ordering::Relaxed);
}

/// How long a saved answer is used: `days`, and a saved "none found" for
/// at most its week.
fn lifetimes(days: u32) -> (Duration, Duration) {
    let found = Duration::from_secs(u64::from(days.max(1)) * 24 * 60 * 60);
    (found, found.min(NONE_LIFETIME))
}

fn kept() -> (Duration, Duration) {
    lifetimes(KEEP_DAYS.load(std::sync::atomic::Ordering::Relaxed))
}

/// The cached answer at `path`, while it is fresh.
pub fn cached(path: &Path) -> Option<Option<Lyrics>> {
    let answer = read_cache(&path.to_path_buf())?;
    if answer.is_none() && older_than(path, kept().1) {
        return None;
    }
    Some(answer)
}

/// Deletes every saved answer in `cache_dir`, returning how many. Files
/// the cache did not write are left alone.
pub fn clear(cache_dir: &Path) -> Result<usize, String> {
    let _write = CACHE_WRITE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    // Before looking for the folder: a first lookup may not have made it yet.
    CACHE_GEN.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let entries = match std::fs::read_dir(cache_dir) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(0),
        Err(error) => return Err(error.to_string()),
    };
    let mut removed = 0;
    for entry in entries.flatten() {
        let path = entry.path();
        if entry.file_type().is_ok_and(|kind| kind.is_file())
            && path
                .extension()
                .is_some_and(|extension| extension == "json")
        {
            std::fs::remove_file(&path).map_err(|error| error.to_string())?;
            removed += 1;
        }
    }
    Ok(removed)
}

/// Whether the file at `path` was written over `age` ago.
fn older_than(path: &Path, age: Duration) -> bool {
    std::fs::metadata(path)
        .and_then(|metadata| metadata.modified())
        .ok()
        .and_then(|modified| modified.elapsed().ok())
        .is_none_or(|elapsed| elapsed > age)
}

/// Discards retired Spicy Lyrics files and any source's "none found" past
/// its week, which neither answers a lookup nor covers an outage. Other
/// sources' found lyrics keep their own outage behaviour.
pub fn purge_expired(cache_dir: &Path) {
    let Ok(entries) = std::fs::read_dir(cache_dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if !entry.file_type().is_ok_and(|kind| kind.is_file()) {
            continue;
        }
        let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
            continue;
        };
        if !name.ends_with(".json") {
            continue;
        }
        let expired = name.starts_with("spicy-")
            || (older_than(&path, NONE_LIFETIME) && is_cached_miss(&path));
        if expired {
            let _ = std::fs::remove_file(&path);
        }
    }
}

/// Whether the file at `path` records that a source had no lyrics. A miss
/// is a few bytes, so only small files are read.
fn is_cached_miss(path: &Path) -> bool {
    std::fs::metadata(path).is_ok_and(|metadata| metadata.len() <= 256)
        && read_cache_contents(path).is_some_and(|cached| cached.found.is_none())
}

/// Remember an answer at `path`, `None` included.
pub fn store(path: &Path, found: &Option<Lyrics>) {
    write_cache(path, found);
}

/// A previously found transcription still helps during an outage. An old
/// negative answer must never turn a failed request into "no lyrics".
pub fn previously_found(path: &Path) -> Option<Lyrics> {
    let found = read_cache_contents(path).and_then(|cached| cached.found);
    note_cache_read(found.as_ref(), true);
    found
}

/// Removes every answer cached for one song, misses included, so its next
/// fetch asks each source again. `track_id` is the Spotify ID that
/// Spotify's own answers, and Spicy Lyrics' from before, are filed under.
/// Other songs' answers stay.
pub fn forget(cache_dir: &Path, query: &Query, track_id: Option<&str>) {
    // lrc.red files a query that carries an ISRC apart from the same names
    // without one, and the ISRC may have arrived after the first lookup.
    let without_isrc = Query {
        isrc: None,
        ..query.clone()
    };
    let mut names = vec![
        cache_key(query),
        source_key(amll::CACHE_PREFIX, query),
        source_key(unison::CACHE_PREFIX, query),
        source_key(better_lyrics::CACHE_PREFIX, query),
        source_key(netease::CACHE_PREFIX, query),
        source_key(lrcmux::CACHE_PREFIX, query),
        lrc_red::key(query),
        lrc_red::key(&without_isrc),
    ];
    if let Some(id) = track_id {
        names.extend([
            format!("spotify-v2-{id}"),
            format!("spotify-{id}"),
            format!("spicy-{id}"),
        ]);
    }
    for name in names {
        let _ = std::fs::remove_file(cache_dir.join(format!("{name}.json")));
    }
}

/// Fetches lyrics for `query`, using the disk cache when available.
pub async fn fetch(
    http: &reqwest::Client,
    cache_dir: &Path,
    query: &Query,
) -> Result<Option<Lyrics>> {
    fetch_from(http, API, cache_dir, query).await
}

async fn fetch_from(
    http: &reqwest::Client,
    api: &str,
    cache_dir: &Path,
    query: &Query,
) -> Result<Option<Lyrics>> {
    let cache_path = cache_dir.join(format!("{}.json", cache_key(query)));
    if let Some(cached) = cached(&cache_path) {
        return Ok(cached);
    }
    let generation = cache_generation();
    let result = tokio::time::timeout(LOOKUP_TIMEOUT, lookup(http, api, query))
        .await
        .context("lyrics service did not respond in time")
        .and_then(|result| result);
    let found = match result {
        Ok(found) => found,
        Err(error) => return previously_found(&cache_path).map(Some).ok_or(error),
    };
    store_if_current(&cache_path, &found, generation);
    Ok(found)
}

async fn lookup(http: &reqwest::Client, api: &str, query: &Query) -> Result<Option<Lyrics>> {
    let title = clean_title(&query.title);
    let artist = clean_artist(&query.artist);
    if title.is_empty() || artist.is_empty() {
        return Ok(None);
    }
    let duration = (query.duration_ms / 1000).to_string();
    let mut exact = vec![
        ("artist_name", artist.as_str()),
        ("track_name", title.as_str()),
    ];
    if !query.album.trim().is_empty() {
        exact.push(("album_name", query.album.trim()));
    }
    if query.duration_ms > 0 {
        exact.push(("duration", duration.as_str()));
    }
    let exact_error = match get_from::<Record>(http, api, "/get", &exact).await {
        Ok(Some(record)) => {
            if let Some(lyrics) = record.lyrics() {
                return Ok(Some(lyrics));
            }
            None
        }
        Ok(None) => None,
        Err(error) => {
            // LRCLIB's exact lookup and search can fail independently. A
            // transient exact failure is not proof that search has no lyrics.
            let Some(wait) = search_after(&error) else {
                return Err(error);
            };
            tokio::time::sleep(wait).await;
            Some(error)
        }
    };
    let candidates = get_from::<Vec<Record>>(
        http,
        api,
        "/search",
        &[
            ("artist_name", artist.as_str()),
            ("track_name", title.as_str()),
        ],
    )
    .await?
    .unwrap_or_default();
    let found = pick(candidates, query).and_then(|record| record.lyrics());
    match (found, exact_error) {
        (None, Some(error)) => Err(error),
        (found, _) => Ok(found),
    }
}

#[derive(Debug)]
struct RequestFailure {
    status: reqwest::StatusCode,
    wait: Duration,
}

impl std::fmt::Display for RequestFailure {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(out, "LRCLIB answered {}", self.status)
    }
}

impl std::error::Error for RequestFailure {}

fn service_busy(status: reqwest::StatusCode) -> bool {
    matches!(status.as_u16(), 502..=504)
}

fn search_after(error: &anyhow::Error) -> Option<Duration> {
    if let Some(failure) = error.downcast_ref::<RequestFailure>() {
        return (service_busy(failure.status) && failure.wait <= MAX_RETRY_AFTER)
            .then_some(failure.wait);
    }
    error
        .downcast_ref::<reqwest::Error>()
        .filter(|error| error.is_connect() || error.is_timeout())
        .map(|_| Duration::from_secs(1))
}

fn retry_after(headers: &reqwest::header::HeaderMap) -> Duration {
    headers
        .get(reqwest::header::RETRY_AFTER)
        .map_or(Duration::from_secs(1), |value| {
            value
                .to_str()
                .ok()
                .and_then(|value| value.parse::<u64>().ok())
                .map_or(Duration::MAX, Duration::from_secs)
        })
}

/// One LRCLIB request. A 404 is "nobody has transcribed this" and a 400 is
/// "that is not a question I can answer"; neither is a fault worth showing.
/// Retry short overloads, but stop when the requested wait exceeds our
/// budget. Never shorten Retry-After, including an unparsed HTTP date.
async fn get_from<T: DeserializeOwned>(
    http: &reqwest::Client,
    api: &str,
    path: &str,
    params: &[(&str, &str)],
) -> Result<Option<T>> {
    let mut attempt = 0;
    let response = loop {
        let response = http
            .get(format!("{api}{path}"))
            .query(params)
            .header("Accept", "application/json")
            .timeout(REQUEST_TIMEOUT)
            .send()
            .await
            .map_err(reqwest::Error::without_url)
            .context("cannot reach LRCLIB")?;
        let retries = if response.status() == reqwest::StatusCode::TOO_MANY_REQUESTS {
            RATE_LIMIT_RETRIES
        } else if service_busy(response.status()) {
            SERVICE_RETRIES
        } else {
            0
        };
        let wait = retry_after(response.headers());
        if attempt >= retries || wait > MAX_RETRY_AFTER {
            break response;
        }
        attempt += 1;
        tokio::time::sleep(wait).await;
    };
    let status = response.status();
    if status == reqwest::StatusCode::NOT_FOUND || status == reqwest::StatusCode::BAD_REQUEST {
        return Ok(None);
    }
    if !status.is_success() {
        return Err(RequestFailure {
            status,
            wait: retry_after(response.headers()),
        }
        .into());
    }
    Ok(Some(
        response
            .json()
            .await
            .map_err(reqwest::Error::without_url)
            .context("unexpected answer from LRCLIB")?,
    ))
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Record {
    track_name: String,
    artist_name: String,
    duration: Option<f64>,
    instrumental: bool,
    synced_lyrics: Option<String>,
    plain_lyrics: Option<String>,
}

impl Record {
    fn synced(&self) -> Option<&str> {
        self.synced_lyrics
            .as_deref()
            .filter(|text| !text.trim().is_empty())
    }

    fn plain(&self) -> Option<&str> {
        self.plain_lyrics
            .as_deref()
            .filter(|text| !text.trim().is_empty())
    }

    fn lyrics(&self) -> Option<Lyrics> {
        self.parsed()
            .map(|lyrics| lyrics.with_source(LRCLIB_SOURCE))
    }

    fn parsed(&self) -> Option<Lyrics> {
        if self.instrumental {
            return Some(Lyrics {
                instrumental: true,
                ..Lyrics::default()
            });
        }
        if let Some(synced) = self.synced() {
            let lines = parse_lrc(synced);
            if !lines.is_empty() {
                return Some(Lyrics {
                    lines,
                    synced: true,
                    instrumental: false,
                    ..Lyrics::default()
                });
            }
        }
        let plain = self.plain()?;
        Some(Lyrics {
            lines: plain
                .lines()
                .map(|line| Line::new(None, line.trim_end()))
                .collect(),
            synced: false,
            instrumental: false,
            ..Lyrics::default()
        })
    }
}

/// How well a search result fits what is playing; `None` rules it out.
fn score(record: &Record, query: &Query) -> Option<i64> {
    if !loose_match(&record.track_name, &clean_title(&query.title)) {
        return None;
    }
    let mut score = 0;
    if loose_match(&record.artist_name, &clean_artist(&query.artist)) {
        score += 1000;
    }
    if query.duration_ms > 0
        && let Some(duration) = record.duration.filter(|duration| *duration > 0.0)
    {
        let drift = (duration - f64::from(query.duration_ms) / 1000.0).abs();
        if drift > MAX_DRIFT_SECS {
            return None;
        }
        score += ((MAX_DRIFT_SECS - drift) * 10.0) as i64;
    }
    // Timing is the point, so a synced upload wins a tie.
    if record.synced().is_some() {
        score += 200;
    } else if record.plain().is_some() {
        score += 50;
    }
    Some(score)
}

fn pick(records: Vec<Record>, query: &Query) -> Option<Record> {
    let mut best: Option<(i64, Record)> = None;
    for record in records {
        let Some(score) = score(&record, query) else {
            continue;
        };
        if best.as_ref().is_none_or(|(held, _)| score > *held) {
            best = Some((score, record));
        }
    }
    best.map(|(_, record)| record)
}

// ---- names ----------------------------------------------------------------

/// Words a title carries in brackets that a lyrics database does not.
const BRACKET_NOISE: &[&str] = &[
    "remaster",
    "remastered",
    "remix",
    "live",
    "acoustic",
    "version",
    "edit",
    "mix",
    "mono",
    "stereo",
    "deluxe",
    "bonus",
    "expanded",
    "explicit",
    "anniversary",
    "feat",
    "featuring",
    "with",
];

/// What a " - " suffix says when it is not part of the title.
const SUFFIX_NOISE: &[&str] = &[
    "remaster",
    "remastered",
    "radio edit",
    "single version",
    "album version",
    "live",
    "mono",
    "stereo",
    "rerecorded",
    "re-recorded",
];

/// Invisible characters that carry no meaning: a zero-width space, the word
/// joiner and the invisible operators, and a byte order mark. Not the
/// zero-width joiner or non-joiner, which hold emoji sequences and Indic
/// and Persian words together.
fn is_disposable(c: char) -> bool {
    matches!(c, '\u{200b}' | '\u{2060}'..='\u{2064}' | '\u{feff}')
}

/// Whether `text` contains `phrase` as whole words, case-insensitively.
fn has_phrase(text: &str, phrase: &str) -> bool {
    let words: Vec<String> = text
        .to_lowercase()
        .split(|c: char| !c.is_alphanumeric() && c != '-')
        .filter(|word| !word.is_empty())
        .map(|word| word.trim_matches('-').to_string())
        .collect();
    let wanted: Vec<&str> = phrase.split(' ').collect();
    words
        .windows(wanted.len())
        .any(|window| window.iter().zip(&wanted).all(|(a, b)| a == b))
}

/// Strips what a player adds to a title and a database leaves out:
/// "(Remastered 2011)", " - Live at Wembley", "feat. Someone".
pub fn clean_title(title: &str) -> String {
    let original: String = title.chars().filter(|c| !is_disposable(*c)).collect();
    let mut cleaned = String::with_capacity(original.len());
    let mut rest = original.as_str();
    while let Some(open) = rest.find(['(', '[']) {
        let closer = if rest[open..].starts_with('(') {
            ')'
        } else {
            ']'
        };
        let Some(close) = rest[open..].find(closer) else {
            break;
        };
        let inner = &rest[open + 1..open + close];
        let noisy = BRACKET_NOISE.iter().any(|word| has_phrase(inner, word));
        if noisy {
            cleaned.push_str(rest[..open].trim_end());
        } else {
            cleaned.push_str(&rest[..open + close + 1]);
        }
        rest = &rest[open + close + 1..];
    }
    cleaned.push_str(rest);
    let mut cleaned = cleaned.trim().to_string();
    // " - Remastered 2009" and friends, from the first dash whose tail is
    // noise; a dash inside a real title stays.
    let mut cut = None;
    for (index, _) in cleaned.match_indices(" - ") {
        let tail = &cleaned[index + 3..];
        if SUFFIX_NOISE.iter().any(|phrase| has_phrase(tail, phrase))
            || tail
                .split_whitespace()
                .next()
                .is_some_and(|word| word.len() == 4 && word.chars().all(|c| c.is_ascii_digit()))
                && has_phrase(tail, "version")
        {
            cut = Some(index);
            break;
        }
    }
    if let Some(index) = cut {
        cleaned.truncate(index);
    }
    let cleaned = strip_featuring(cleaned.trim());
    if cleaned.is_empty() {
        original.trim().to_string()
    } else {
        cleaned
    }
}

/// Everything from a standalone "feat", "ft", or "featuring" on.
fn strip_featuring(text: &str) -> String {
    // The marker is looked for in a lower-cased copy and the cut is made in
    // `text`, and lower casing does not preserve length: Turkish 'İ' becomes
    // two characters and one byte longer, capital sharp s one byte shorter.
    // An offset measured in the copy therefore means somewhere else in the
    // title -- letters kept that should have gone, or, when it lands inside a
    // character, a panic. `starts` carries every offset in the copy back to
    // the same place in `text`, so no offset is ever used in the string it
    // was not measured in.
    let mut lower = String::with_capacity(text.len());
    let mut starts: Vec<usize> = Vec::with_capacity(text.len() + 1);
    for (at, character) in text.char_indices() {
        for lowered in character.to_lowercase() {
            for _ in 0..lowered.len_utf8() {
                starts.push(at);
            }
            lower.push(lowered);
        }
    }
    starts.push(text.len());
    let mut cut = None;
    for marker in ["featuring", "feat", "ft"] {
        let mut from = 0;
        while let Some(found) = lower[from..].find(marker) {
            let start = from + found;
            let end = start + marker.len();
            let before = lower[..start]
                .trim_end()
                .trim_end_matches(['-', '('])
                .trim_end();
            let preceded = before.len() < start && !before.is_empty();
            let followed = lower[end..]
                .strip_prefix('.')
                .unwrap_or(&lower[end..])
                .starts_with(' ');
            if preceded && followed {
                let at = before.len();
                cut = Some(cut.map_or(at, |held: usize| held.min(at)));
                break;
            }
            from = end;
        }
    }
    match cut {
        Some(at) => text[..starts[at]].trim().to_string(),
        None => text.trim().to_string(),
    }
}

/// Players report collaborations in ways a database does not file them, and
/// LRCLIB itself sometimes stores "TOOL;Tool" for one artist.
pub fn clean_artist(artist: &str) -> String {
    let original: String = artist.chars().filter(|c| !is_disposable(*c)).collect();
    let cleaned = strip_featuring(&original);
    let cleaned = cleaned.split(';').next().unwrap_or_default().trim();
    if cleaned.is_empty() {
        original.trim().to_string()
    } else {
        cleaned.to_string()
    }
}

/// Lowercase, accents folded, punctuation gone, one space between words.
fn normalize(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut space = false;
    for c in text.chars() {
        let folded = fold(c);
        if folded == '\'' || folded == '’' || folded == '`' {
            continue;
        }
        if folded == '&' {
            for word in [' ', 'a', 'n', 'd', ' '] {
                push_normalized(&mut out, &mut space, word);
            }
            continue;
        }
        push_normalized(&mut out, &mut space, folded);
    }
    out.trim().to_string()
}

fn push_normalized(out: &mut String, space: &mut bool, c: char) {
    if c.is_alphanumeric() {
        out.extend(c.to_lowercase());
        *space = false;
    } else if !*space {
        out.push(' ');
        *space = true;
    }
}

/// The plain letter behind the Latin accents titles most often carry.
fn fold(c: char) -> char {
    match c {
        'À'..='Å' | 'à'..='å' => 'a',
        'Ç' | 'ç' => 'c',
        'È'..='Ë' | 'è'..='ë' => 'e',
        'Ì'..='Ï' | 'ì'..='ï' => 'i',
        'Ñ' | 'ñ' => 'n',
        'Ò'..='Ö' | 'Ø' | 'ò'..='ö' | 'ø' => 'o',
        'Ù'..='Ü' | 'ù'..='ü' => 'u',
        'Ý' | 'ý' | 'ÿ' => 'y',
        'ß' => 's',
        _ => c,
    }
}

pub(crate) fn loose_match(left: &str, right: &str) -> bool {
    let a = normalize(left);
    let b = normalize(right);
    if a.is_empty() || b.is_empty() {
        return false;
    }
    a == b || a.contains(&b) || b.contains(&a)
}

/// Lyrics from text a file holds: timed when its lines carry LRC stamps,
/// plain lines otherwise. `None` for text without words.
pub fn from_text(text: &str) -> Option<Lyrics> {
    if text.trim().is_empty() {
        return None;
    }
    let timed = parse_lrc(text);
    if !timed.is_empty() {
        return Some(Lyrics {
            lines: timed,
            synced: true,
            instrumental: false,
            ..Lyrics::default()
        });
    }
    Some(Lyrics {
        lines: text
            .trim()
            .lines()
            .map(|line| Line::new(None, line.trim_end()))
            .collect(),
        synced: false,
        instrumental: false,
        ..Lyrics::default()
    })
}

// ---- LRC ------------------------------------------------------------------

/// Parses `[mm:ss.xx]` lines. A line may open with several stamps when the
/// same words repeat, each copy starting where its stamp says; tags such as
/// `[ar:...]` carry no digits and are skipped. A line may also time each
/// word, as in `<00:12.50>We're <00:12.90>no`; those stamps are not words,
/// so they are dropped, and a line without a stamp of its own starts at its
/// first word. The result is sorted by time.
pub fn parse_lrc(text: &str) -> Vec<Line> {
    let mut lines = Vec::new();
    for raw in text.lines() {
        let mut rest = raw.trim_start();
        let mut times = Vec::new();
        while let Some(stamp) = leading_stamp(rest) {
            times.push(stamp.0);
            rest = &rest[stamp.1..];
        }
        let (mut body, mut words) = words_without_stamps(rest);
        if times.is_empty() {
            match words.first() {
                Some(first) => times.push(first.at_ms),
                None => continue,
            }
        }
        // Words the line holds before its first stamp are sung with the line.
        if words.first().is_some_and(|word| word.start > 0) {
            words.insert(
                0,
                Word {
                    at_ms: times[0],
                    start: 0,
                },
            );
        }
        // A timed line with no words is the band playing on, which the views
        // draw as a note; word times on it would replace that note with
        // nothing, and a line of only spaces is no words at all.
        if body.trim().is_empty() {
            body.clear();
            words.clear();
        }
        for at_ms in &times {
            // A repeated line sings its words again from its own start, so
            // each copy carries the words as far from the first copy as it
            // starts from it. The stamps need not climb: `[01:10][00:10]`
            // repeats a line earlier, and its words move earlier with it.
            let shift = i64::from(*at_ms) - i64::from(times[0]);
            let mut line = Line::new(Some(*at_ms), body.clone());
            line.syllables = word_syllables(&body, &words, shift);
            lines.push(line);
        }
    }
    lines.sort_by_key(|line| line.at_ms);
    end_last_words(&mut lines);
    lines
}

/// The longest the last word of an LRC line is filled for: the format gives
/// no word ends, and the next line may be a long instrumental away.
const LAST_WORD_MS: u32 = 1_500;

/// When a word of an enhanced LRC line starts, and where in the line's text.
struct Word {
    at_ms: u32,
    start: usize,
}

/// The words of an LRC line as syllables: each ends where the next starts.
fn word_syllables(text: &str, words: &[Word], shift: i64) -> Vec<Syllable> {
    let at = |word: &Word| (i64::from(word.at_ms) + shift).clamp(0, i64::from(u32::MAX)) as u32;
    words
        .iter()
        .enumerate()
        .filter_map(|(index, word)| {
            let next = words.get(index + 1);
            let part = &text[word.start..next.map_or(text.len(), |next| next.start)];
            (!part.trim().is_empty()).then(|| Syllable {
                at_ms: at(word),
                end_ms: next.map_or(0, at),
                text: part.trim().to_owned(),
                part_of_word: next.is_some() && !part.ends_with(char::is_whitespace),
                ..Default::default()
            })
        })
        .collect()
}

/// Ends each line's last word, which only the following line can bound.
fn end_last_words(lines: &mut [Line]) {
    for index in 0..lines.len() {
        let next = lines[index + 1..]
            .iter()
            .filter_map(|line| line.at_ms)
            .find(|at| Some(*at) > lines[index].at_ms);
        let Some(last) = lines[index].syllables.last_mut() else {
            continue;
        };
        if last.end_ms == 0 {
            let capped = last.at_ms.saturating_add(LAST_WORD_MS);
            last.end_ms = next.map_or(capped, |next| next.clamp(last.at_ms, capped));
        }
    }
}

/// The words of `text` with its word stamps removed, and when each of them
/// starts. Enhanced LRC puts a stamp before each word:
/// `<00:12.50>We're <00:12.90>no`. A `<` that does not open a stamp, as in
/// `<3`, is a word.
fn words_without_stamps(text: &str) -> (String, Vec<Word>) {
    let mut words = String::with_capacity(text.len());
    let mut timed = Vec::new();
    let mut rest = text.trim();
    while let Some(open) = rest.find('<') {
        words.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        // A stamp ends at the next `>`, and only when no `<` comes first.
        // Stopping at either delimiter keeps a `<` that never closes from
        // costing a scan of the whole rest of the line, once per `<`.
        let candidate = after
            .find(['<', '>'])
            .filter(|at| after[*at..].starts_with('>'))
            .map(|at| &rest[open..open + at + 2]);
        let Some((at_ms, len)) = candidate.and_then(|text| stamp(text, '<', '>')) else {
            words.push('<');
            rest = after;
            continue;
        };
        rest = &rest[open + len..];
        // A stamp between two words leaves the room of each behind.
        if words.ends_with(' ') && rest.starts_with(' ') {
            rest = &rest[1..];
        }
        timed.push(Word {
            at_ms,
            start: words.len(),
        });
    }
    words.push_str(rest);
    (words, timed)
}

/// A timestamp at the head of `text`: its milliseconds and its length.
pub(crate) fn leading_stamp(text: &str) -> Option<(u32, usize)> {
    stamp(text, '[', ']')
}

/// The stamp `text` opens with between `open` and `close`, if it is one.
fn stamp(text: &str, open: char, close: char) -> Option<(u32, usize)> {
    let inner = text.strip_prefix(open)?;
    let end = inner.find(close)?;
    let body = &inner[..end];
    let (minutes, seconds) = body.split_once(':')?;
    let (seconds, fraction) = match seconds.find(['.', ':']) {
        Some(dot) => (&seconds[..dot], Some(&seconds[dot + 1..])),
        None => (seconds, None),
    };
    let minutes: u32 = minutes.parse().ok()?;
    let seconds: u32 = seconds.parse().ok()?;
    let fraction_ms = match fraction {
        Some(digits) if !digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit()) => {
            let value: u32 = digits.chars().take(3).collect::<String>().parse().ok()?;
            value * 10u32.pow(3u32.saturating_sub(digits.len().min(3) as u32))
        }
        Some(_) => return None,
        None => 0,
    };
    // A stamp that does not fit in milliseconds is not a stamp: the words
    // around it are kept as text rather than panicking on the overflow.
    let at_ms = minutes
        .checked_mul(60_000)?
        .checked_add(seconds.checked_mul(1_000)?)?
        .checked_add(fraction_ms)?;
    let len = end + open.len_utf8() + close.len_utf8();
    Some((at_ms, len))
}

// ---- cache ------------------------------------------------------------------

#[derive(Serialize, Deserialize)]
struct Cached {
    /// [`CACHE_VERSION`] when it was saved; 0 for files from before it.
    #[serde(default)]
    version: u32,
    found: Option<Lyrics>,
}

/// The name a source that files answers under `prefix` caches `query` as.
pub(crate) fn source_key(prefix: &str, query: &Query) -> String {
    format!("{prefix}-{}", cache_key(query))
}

pub(crate) fn cache_key(query: &Query) -> String {
    let digest = Sha1::digest(
        format!(
            "{}|{}|{}|{}",
            query.artist, query.title, query.album, query.duration_ms
        )
        .as_bytes(),
    );
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn read_cache(path: &PathBuf) -> Option<Option<Lyrics>> {
    let lifetime = kept().0;
    let modified = std::fs::metadata(path).ok()?.modified().ok()?;
    if modified.elapsed().unwrap_or(lifetime) >= lifetime {
        return None;
    }
    let cached = read_cache_contents(path)?;
    let found = (cached.version >= CACHE_VERSION).then_some(cached.found)?;
    note_cache_read(found.as_ref(), false);
    Some(found)
}

/// The answer saved at `path`, whatever its age or version.
fn read_cache_contents(path: &Path) -> Option<Cached> {
    let text = std::fs::read_to_string(path).ok()?;
    let cached = serde_json::from_str::<Cached>(&text).ok()?;
    cache_allowed(path, &cached.found).then_some(cached)
}

/// Also guard outage fallback and accidental writes under a different key.
fn cache_allowed(path: &Path, found: &Option<Lyrics>) -> bool {
    !path
        .file_name()
        .is_some_and(|name| name.as_encoded_bytes().starts_with(b"spicy-"))
        && !found
            .as_ref()
            .and_then(|lyrics| lyrics.attribution.as_ref())
            .is_some_and(Attribution::requires_credit)
}

fn write_cache(path: &Path, found: &Option<Lyrics>) {
    if !cache_allowed(path, found) {
        return;
    }
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(text) = serde_json::to_string(&Cached {
        version: CACHE_VERSION,
        found: found.clone(),
    }) {
        let _ = std::fs::write(path, text);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_brackets_around_a_whole_backing_translation_go() {
        for (given, kept) in [
            ("(oh yes)", "oh yes"),
            (" ( oh yes ) ", "oh yes"),
            ("(oh (yes))", "oh (yes)"),
            ("(oh yes", "oh yes"),
            ("oh yes)", "oh yes"),
            ("(oh) yes (now)", "(oh) yes (now)"),
            ("oh (yes)", "oh (yes)"),
            ("(oh) yes", "(oh) yes"),
            ("(はい)", "はい"),
            ("(", ""),
            ("()", ""),
        ] {
            assert_eq!(without_wrapping_brackets(given), kept, "{given:?}");
        }
        let parts = ["(oh)", "()", "yeah"].map(String::from);
        assert_eq!(join_backing_translations(parts).as_deref(), Some("oh yeah"));
        assert_eq!(join_backing_translations(["( )".to_string()]), None);
    }

    /// Every answer names where it came from: Spotify's and LRCLIB's
    /// parsers say so, and a provider's own attribution is never replaced.
    #[test]
    fn every_answer_names_its_source() {
        let spotify = from_spotify(&serde_json::json!({
            "lyrics": {"syncType": "LINE_SYNCED", "lines": [
                {"startTimeMs": "1000", "words": "Hello"}
            ]}
        }))
        .unwrap();
        assert_eq!(spotify.attribution.unwrap().source, SPOTIFY_SOURCE);
        let lrclib = record("Song", "Artist", 200.0, true).lyrics().unwrap();
        assert_eq!(lrclib.attribution.unwrap().source, LRCLIB_SOURCE);
        let kept = Lyrics {
            attribution: Some(Attribution {
                source: "netease".into(),
                ..Attribution::default()
            }),
            ..Lyrics::default()
        }
        .with_source(LRCLIB_SOURCE);
        assert_eq!(kept.attribution.unwrap().source, "netease");
    }

    /// A local LRCLIB that gives each request, in turn, one of `answers`.
    async fn lrclib(
        answers: Vec<impl Into<String>>,
    ) -> (String, tokio::task::JoinHandle<Vec<String>>) {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let answers: Vec<String> = answers.into_iter().map(Into::into).collect();
        let server = tokio::spawn(async move {
            let mut paths = Vec::new();
            for answer in answers {
                let (mut socket, _) = listener.accept().await.unwrap();
                let mut bytes = [0u8; 4096];
                let len = socket.read(&mut bytes).await.unwrap();
                assert!(len > 0);
                paths.push(
                    String::from_utf8_lossy(&bytes[..len])
                        .split_whitespace()
                        .nth(1)
                        .unwrap()
                        .split('?')
                        .next()
                        .unwrap()
                        .to_owned(),
                );
                socket.write_all(answer.as_bytes()).await.unwrap();
            }
            paths
        });
        (format!("http://{address}"), server)
    }

    const LIMITED: &str = "HTTP/1.1 429 Too Many Requests\r\nRetry-After: 0\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
    const UNAVAILABLE: &str = "HTTP/1.1 503 Service Unavailable\r\nRetry-After: 0\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";

    fn answer(body: &str) -> String {
        format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        )
    }

    fn outage_query() -> Query {
        Query {
            artist: "Artist".into(),
            title: "Song".into(),
            album: "Album".into(),
            duration_ms: 120_000,
            isrc: None,
        }
    }

    #[tokio::test]
    async fn search_recovers_when_the_exact_lookup_stays_unavailable() {
        let found = answer(
            r#"[{"trackName":"Song","artistName":"Artist","duration":120,"syncedLyrics":"[00:01.00] A test line"}]"#,
        );
        let (api, server) =
            lrclib(vec![UNAVAILABLE.to_owned(), UNAVAILABLE.to_owned(), found]).await;
        let http = crate::http::plain_builder().no_proxy().build().unwrap();
        let lyrics = lookup(&http, &api, &outage_query()).await.unwrap().unwrap();
        assert!(lyrics.synced);
        assert_eq!(lyrics.lines[0].text, "A test line");
        assert_eq!(server.await.unwrap(), ["/get", "/get", "/search"]);
    }

    #[tokio::test]
    async fn a_short_503_is_retried_before_search() {
        let found = answer(r#"{"plainLyrics":"A test line"}"#);
        let (api, server) = lrclib(vec![UNAVAILABLE.to_owned(), found]).await;
        let http = crate::http::plain_builder().no_proxy().build().unwrap();
        assert!(
            lookup(&http, &api, &outage_query())
                .await
                .unwrap()
                .is_some()
        );
        assert_eq!(server.await.unwrap(), ["/get", "/get"]);
    }

    #[tokio::test]
    async fn an_empty_search_after_a_failed_exact_lookup_is_not_a_cached_miss() {
        let (api, server) = lrclib(vec![
            UNAVAILABLE.to_owned(),
            UNAVAILABLE.to_owned(),
            answer("[]"),
        ])
        .await;
        let root =
            std::env::temp_dir().join(format!("rustispot-lyrics-miss-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let http = crate::http::plain_builder().no_proxy().build().unwrap();
        assert!(
            fetch_from(&http, &api, &root, &outage_query())
                .await
                .is_err()
        );
        assert!(
            !root
                .join(format!("{}.json", cache_key(&outage_query())))
                .exists()
        );
        assert_eq!(server.await.unwrap(), ["/get", "/get", "/search"]);
    }

    #[tokio::test]
    async fn outages_keep_old_lyrics_without_renewing_their_cache_or_reusing_old_misses() {
        let http = crate::http::plain_builder().no_proxy().build().unwrap();
        let root =
            std::env::temp_dir().join(format!("rustispot-lyrics-stale-{}", std::process::id()));
        let path = root.join(format!("{}.json", cache_key(&outage_query())));
        for found in [from_text("[00:01.00] A test line"), None] {
            write_cache(&path, &found);
            let stale = std::time::SystemTime::now() - CACHE_LIFETIME - Duration::from_secs(60);
            std::fs::File::options()
                .write(true)
                .open(&path)
                .unwrap()
                .set_times(std::fs::FileTimes::new().set_modified(stale))
                .unwrap();
            assert!(read_cache(&path).is_none());
            let (api, server) = lrclib(vec![UNAVAILABLE; 4]).await;
            let result = fetch_from(&http, &api, &root, &outage_query()).await;
            if found.is_some() {
                assert_eq!(result.unwrap().unwrap().lines[0].text, "A test line");
            } else {
                assert!(result.is_err());
            }
            assert!(
                std::fs::metadata(&path)
                    .unwrap()
                    .modified()
                    .unwrap()
                    .elapsed()
                    .unwrap()
                    > CACHE_LIFETIME
            );
            assert_eq!(
                server.await.unwrap(),
                ["/get", "/get", "/search", "/search"]
            );
        }
        std::fs::remove_dir_all(root).unwrap();
    }

    /// Keep lyrics for: the chosen days for found answers, at most a week
    /// for a "none found", and never less than a day. Thirty days is the
    /// old fixed lifetime.
    #[test]
    fn kept_lyrics_last_the_chosen_days() {
        let day = Duration::from_secs(24 * 60 * 60);
        assert_eq!(lifetimes(30), (CACHE_LIFETIME, NONE_LIFETIME));
        assert_eq!(
            KEEP_DAYS.load(std::sync::atomic::Ordering::Relaxed),
            30,
            "the default"
        );
        assert_eq!(lifetimes(3), (3 * day, 3 * day));
        assert_eq!(lifetimes(90), (90 * day, NONE_LIFETIME));
        assert_eq!(lifetimes(0), (day, day));
    }

    /// Clear stored lyrics removes every saved answer, misses included,
    /// and nothing the cache did not write.
    #[test]
    fn clearing_removes_every_saved_answer_only() {
        let root =
            std::env::temp_dir().join(format!("rustispot-lyrics-clear-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        assert_eq!(clear(&root), Ok(0), "nothing saved yet");
        store(
            &root.join("lrclib-a.json"),
            &from_text("[00:01.00] A test line"),
        );
        store(&root.join("amll-b.json"), &None);
        std::fs::write(root.join("notes.txt"), "kept").unwrap();
        assert_eq!(clear(&root), Ok(2));
        assert!(!root.join("lrclib-a.json").exists());
        assert!(root.join("notes.txt").exists());
        std::fs::remove_dir_all(root).unwrap();
    }

    /// A provider asked after a clear, by a lookup that began before it,
    /// saves nothing.
    #[tokio::test]
    async fn a_lookup_older_than_a_clear_saves_nothing() {
        let root =
            std::env::temp_dir().join(format!("rustispot-lyrics-cleared-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let path = root.join("late.json");
        bound_to_cache(cache_generation(), async {
            clear(&root).unwrap();
            store_if_current(&path, &None, cache_generation());
        })
        .await;
        assert!(!path.exists());
    }

    #[test]
    fn sdk_syncs_cannot_enter_the_shared_cache_or_outage_fallback() {
        let root = std::env::temp_dir().join(format!("rustispot-sdk-cache-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let path = root.join("renamed.json");
        let found = Some(Lyrics::default().with_source("spl"));
        store(&path, &found);
        assert!(!path.exists());
        let bytes = serde_json::to_vec(&Cached {
            version: CACHE_VERSION,
            found,
        })
        .unwrap();
        std::fs::write(&path, bytes).unwrap();
        assert!(cached(&path).is_none());
        assert!(previously_found(&path).is_none());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn all_retired_spicy_answers_and_old_misses_are_deleted_without_touching_other_lyrics() {
        let root =
            std::env::temp_dir().join(format!("rustispot-lyrics-purge-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let stale = std::time::SystemTime::now() - CACHE_LIFETIME - Duration::from_secs(60);
        let week_old = std::time::SystemTime::now() - NONE_LIFETIME - Duration::from_secs(60);
        let line = from_text("[00:01.00] A test line");
        let mut paths = Vec::new();
        for (name, found, age) in [
            ("spicy-old.json", line.clone(), Some(stale)),
            ("spicy-fresh.json", line.clone(), None),
            ("lrclib-old.json", line.clone(), Some(stale)),
            ("netease-old-miss.json", None, Some(week_old)),
            ("amll-new-miss.json", None, None),
        ] {
            let path = root.join(name);
            if name.starts_with("spicy-") {
                std::fs::create_dir_all(&root).unwrap();
                std::fs::write(
                    &path,
                    r#"{"version":1,"found":{"lines":[],"synced":false,"instrumental":false}}"#,
                )
                .unwrap();
                assert!(previously_found(&path).is_none());
            } else {
                store(&path, &found);
            }
            if let Some(age) = age {
                std::fs::File::options()
                    .write(true)
                    .open(&path)
                    .unwrap()
                    .set_times(std::fs::FileTimes::new().set_modified(age))
                    .unwrap();
            }
            paths.push(path);
        }

        purge_expired(&root);

        assert!(!paths[0].exists(), "the stale Spicy answer is discarded");
        assert!(!paths[1].exists(), "even fresh legacy syncs are retired");
        assert!(
            paths[2].exists(),
            "another source's lyrics keep their own outage behaviour"
        );
        assert!(!paths[3].exists(), "a miss past its week is of no use");
        assert!(paths[4].exists(), "a recent miss still saves a lookup");
        std::fs::remove_dir_all(root).unwrap();
    }

    /// Reloading one song removes what every source cached for it, misses
    /// included, and leaves other songs' answers alone.
    #[test]
    fn forgetting_a_song_removes_only_its_cached_answers() {
        let root =
            std::env::temp_dir().join(format!("rustispot-lyrics-forget-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let song = |title: &str| Query {
            title: title.into(),
            isrc: Some("usabc2400001".into()),
            ..outage_query()
        };
        let names = |query: &Query, id: &str| {
            let key = cache_key(query);
            vec![
                format!("{key}.json"),
                format!("amll-{key}.json"),
                format!("unison-{key}.json"),
                format!("netease-{key}.json"),
                format!("lrc-red-{key}.json"),
                format!("lrc-red-{key}-USABC2400001.json"),
                format!("spotify-v2-{id}.json"),
                format!("spotify-{id}.json"),
                format!("spicy-{id}.json"),
            ]
        };
        let line = from_text("[00:01.00] A test line");
        let (reloaded, kept) = (song("Song"), song("Other song"));
        std::fs::create_dir_all(&root).unwrap();
        for name in names(&reloaded, "a").iter().chain(&names(&kept, "b")) {
            let path = root.join(name);
            if name.starts_with("spicy-") {
                // The cache no longer writes Spicy Lyrics answers, but files
                // from before that may still be on disk.
                std::fs::write(&path, r#"{"found":null}"#).unwrap();
                continue;
            }
            let found = if name.starts_with("netease-") {
                None
            } else {
                line.clone()
            };
            store(&path, &found);
        }

        forget(&root, &reloaded, Some("a"));

        for name in names(&reloaded, "a") {
            assert!(!root.join(&name).exists(), "{name} is forgotten");
        }
        for name in names(&kept, "b") {
            assert!(root.join(&name).exists(), "{name} stays");
        }
        std::fs::remove_dir_all(root).unwrap();
    }

    /// Once forgotten, a cached answer no longer stands in for the source.
    #[tokio::test]
    async fn a_forgotten_answer_is_asked_for_again() {
        let root =
            std::env::temp_dir().join(format!("rustispot-lyrics-refetch-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let path = root.join(format!("{}.json", cache_key(&outage_query())));
        store(&path, &from_text("Old words"));
        assert!(cached(&path).is_some());

        forget(&root, &outage_query(), None);

        let (api, server) = lrclib(vec![answer(r#"{"plainLyrics":"New words"}"#)]).await;
        let http = crate::http::plain_builder().no_proxy().build().unwrap();
        let found = fetch_from(&http, &api, &root, &outage_query())
            .await
            .unwrap()
            .unwrap();
        assert_eq!(found.lines[0].text, "New words");
        assert_eq!(server.await.unwrap(), ["/get"]);
        std::fs::remove_dir_all(root).unwrap();
    }

    /// An answer saved before the cache recorded every source and writer is
    /// asked for again, but still covers an outage until then.
    #[test]
    fn answers_from_an_older_cache_version_are_fetched_again_but_cover_an_outage() {
        let root =
            std::env::temp_dir().join(format!("rustispot-lyrics-version-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let line = from_text("[00:01.00] A test line").unwrap();
        let old = root.join("old.json");
        let unversioned = serde_json::json!({ "found": serde_json::to_value(&line).unwrap() });
        std::fs::write(&old, unversioned.to_string()).unwrap();
        assert!(
            cached(&old).is_none(),
            "a version 0 answer is fetched again"
        );
        assert_eq!(
            previously_found(&old).unwrap().lines[0].text,
            "A test line",
            "but it still helps during an outage"
        );
        let old_miss = root.join("old-miss.json");
        std::fs::write(&old_miss, r#"{"found":null}"#).unwrap();
        assert!(cached(&old_miss).is_none());

        let current = root.join("current.json");
        store(&current, &Some(line));
        assert_eq!(
            cached(&current).unwrap().unwrap().lines[0].text,
            "A test line"
        );
        let text = std::fs::read_to_string(&current).unwrap();
        assert!(
            text.contains(&format!("\"version\":{CACHE_VERSION}")),
            "{text}"
        );
        std::fs::remove_dir_all(root).unwrap();
    }

    #[tokio::test]
    async fn a_timed_lookup_says_whether_the_cache_supplied_its_answer() {
        let root =
            std::env::temp_dir().join(format!("rustispot-lyrics-timed-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let stored = from_text("[00:01.00] From the cache").unwrap();
        let asked = from_text("[00:01.00] From the network").unwrap();
        let path = root.join("stored.json");
        store(&path, &Some(stored.clone()));

        let (result, load) = timed(async { Ok::<_, String>(cached(&path).flatten()) }).await;
        assert_eq!(result.unwrap(), Some(stored.clone()));
        assert!(load.from_cache && !load.stale);

        // Read from the cache but beaten by another source's answer.
        let (result, load) = timed(async {
            let _ = cached(&path);
            Ok::<_, String>(Some(asked.clone()))
        })
        .await;
        assert_eq!(result.unwrap(), Some(asked));
        assert!(!load.from_cache && !load.stale);

        let (_, load) = timed(async { Ok::<_, String>(previously_found(&path)) }).await;
        assert!(load.from_cache && load.stale, "an outage's older answer");

        let (_, load) = timed(async { Ok::<_, String>(None) }).await;
        assert_eq!(
            load,
            LyricsLoad {
                elapsed: load.elapsed,
                ..LyricsLoad::default()
            }
        );
        // A cache read outside a timed lookup is not recorded anywhere.
        assert!(cached(&path).is_some());
        std::fs::remove_dir_all(root).unwrap();
    }

    /// Someone may upload a new song's words the day after it came out, so
    /// a miss is asked again after a week while found words keep a month.
    #[tokio::test]
    async fn a_miss_is_asked_again_after_a_week() {
        let http = crate::http::plain_builder().no_proxy().build().unwrap();
        let root =
            std::env::temp_dir().join(format!("rustispot-lyrics-week-{}", std::process::id()));
        let path = root.join(format!("{}.json", cache_key(&outage_query())));
        let eight_days = std::time::SystemTime::now() - Duration::from_secs(60 * 60 * 24 * 8);
        let age = |path: &Path| {
            std::fs::File::options()
                .write(true)
                .open(path)
                .unwrap()
                .set_times(std::fs::FileTimes::new().set_modified(eight_days))
                .unwrap();
        };

        write_cache(&path, &from_text("[00:01.00] Kept"));
        age(&path);
        let (api, _server) = lrclib(Vec::<String>::new()).await;
        let kept = fetch_from(&http, &api, &root, &outage_query()).await;
        assert_eq!(kept.unwrap().unwrap().lines[0].text, "Kept");

        write_cache(&path, &None);
        let (api, _server) = lrclib(Vec::<String>::new()).await;
        assert_eq!(
            fetch_from(&http, &api, &root, &outage_query())
                .await
                .unwrap(),
            None,
            "a fresh miss needs no request"
        );

        age(&path);
        let found = answer(r#"{"plainLyrics":"Uploaded since"}"#);
        let (api, server) = lrclib(vec![found]).await;
        let lyrics = fetch_from(&http, &api, &root, &outage_query())
            .await
            .unwrap()
            .unwrap();
        assert_eq!(lyrics.lines[0].text, "Uploaded since");
        assert_eq!(server.await.unwrap(), ["/get"]);
        assert_eq!(read_cache(&path), Some(Some(lyrics)));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[tokio::test]
    async fn a_long_retry_after_is_not_shortened_or_bypassed_by_search() {
        let http = crate::http::plain_builder().no_proxy().build().unwrap();
        for wait in ["60", "Thu, 29 Oct 2099 12:00:00 GMT"] {
            let response = format!(
                "HTTP/1.1 503 Service Unavailable\r\nRetry-After: {wait}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
            );
            let (api, server) = lrclib(vec![response]).await;
            let result =
                tokio::time::timeout(Duration::from_secs(1), lookup(&http, &api, &outage_query()))
                    .await
                    .unwrap();
            assert!(result.unwrap_err().to_string().contains("503"));
            assert_eq!(server.await.unwrap(), ["/get"]);
        }
    }

    #[tokio::test]
    async fn a_busy_lrclib_is_asked_again_when_it_says() {
        let found = "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: 2\r\nConnection: close\r\n\r\n[]";
        let (api, server) = lrclib(vec![LIMITED, LIMITED, found]).await;
        let http = crate::http::plain_builder().no_proxy().build().unwrap();
        let answer = get_from::<Vec<Record>>(&http, &api, "/search", &[]).await;
        assert!(matches!(answer, Ok(Some(records)) if records.is_empty()));
        server.await.unwrap();
    }

    #[tokio::test]
    async fn a_lrclib_that_stays_busy_is_an_error() {
        let answers = vec![LIMITED; RATE_LIMIT_RETRIES as usize + 1];
        let (api, server) = lrclib(answers).await;
        let http = crate::http::plain_builder().no_proxy().build().unwrap();
        let answer = get_from::<Vec<Record>>(&http, &api, "/search", &[]).await;
        let error = answer.expect_err("still limited");
        assert!(error.to_string().contains("429"), "{error}");
        server.await.unwrap();
    }

    #[test]
    fn a_featuring_is_cut_where_it_starts_whatever_the_case_costs() {
        // The cut is found in a lower-cased copy and applied to the original,
        // and lower casing is not always the same number of bytes. Turkish
        // 'İ' grows by one byte, so every offset past it points one byte too
        // far into the title, and the letters between are kept.
        assert_eq!(
            clean_title("\u{130}\u{130} feat. Someone"),
            "\u{130}\u{130}"
        );
        assert_eq!(clean_artist("\u{130}zel feat. Someone"), "\u{130}zel");

        // Capital sharp s shrinks by one, so the offset points one byte SHORT
        // -- and one byte short of the end of a character is a panic.
        assert_eq!(
            clean_title("\u{1e9e} caf\u{e9} feat. Someone"),
            "\u{1e9e} caf\u{e9}"
        );

        // The ASCII case, which already worked, still does.
        assert_eq!(clean_title("Song feat. Someone"), "Song");
        assert_eq!(clean_title("Song ft. Someone"), "Song");
        assert_eq!(clean_artist("Artist featuring Other"), "Artist");
    }

    #[test]
    fn titles_lose_what_a_database_leaves_out() {
        assert_eq!(clean_title("Song (Remastered 2011)"), "Song");
        assert_eq!(clean_title("Song - Live at Wembley"), "Song");
        assert_eq!(clean_title("Song - 2009 Remaster"), "Song");
        assert_eq!(clean_title("Song (feat. Someone)"), "Song");
        assert_eq!(clean_title("Song feat. Someone"), "Song");
        assert_eq!(clean_title("Song ft. Someone"), "Song");
        assert_eq!(clean_title("Song (Part One)"), "Song (Part One)");
        assert_eq!(clean_title("Hyphen - Ated"), "Hyphen - Ated");
        assert_eq!(clean_title("(Remastered)"), "(Remastered)", "never empty");
        assert_eq!(clean_title("Feat\u{200b}ure"), "Feature");
    }

    #[test]
    fn a_featuring_after_a_dash_takes_the_dash_with_it() {
        // Spotify writes some guests as "Title - feat. Guest". The space
        // between the dash and the marker hid the dash from the trim, so the
        // lookup asked LRCLIB for "Title -".
        assert_eq!(clean_title("Song - feat. Someone"), "Song");
        assert_eq!(clean_title("Song - ft. Someone"), "Song");
        assert_eq!(clean_title("Song - featuring Someone"), "Song");
        assert_eq!(clean_artist("Artist - feat. Guest"), "Artist");
        // A dash that belongs to the title stays.
        assert_eq!(clean_title("Hyphen - Ated feat. Someone"), "Hyphen - Ated");
    }

    #[test]
    fn artists_keep_their_first_name() {
        assert_eq!(clean_artist("TOOL;Tool"), "TOOL");
        assert_eq!(clean_artist("Artist feat. Guest"), "Artist");
        assert_eq!(clean_artist("Artist (feat. Guest)"), "Artist");
        assert_eq!(clean_artist("Beyoncé"), "Beyoncé");
    }

    #[test]
    fn matching_is_loose_about_case_accents_and_punctuation() {
        assert!(loose_match("Beyoncé", "beyonce"));
        assert!(loose_match("Rock & Roll", "rock and roll"));
        assert!(loose_match("Don't Stop", "dont stop"));
        assert!(loose_match("Song (Live)", "Song"));
        assert!(!loose_match("Something", "Else"));
        assert!(!loose_match("", "Else"));
    }

    /// Folding keeps the letters of every script, so names outside Latin
    /// are compared, not reduced to nothing and matched to anything. The
    /// case comes from BitChord's `ArtistCredits.kt`.
    #[test]
    fn names_in_other_scripts_are_compared_letter_by_letter() {
        assert!(!loose_match("Мата", "Мета"));
        assert!(loose_match("МАТА", "мата"));
        assert!(!loose_match("中島美嘉", "宇多田ヒカル"));
        assert!(loose_match("中島美嘉", "中島美嘉"));
        assert!(!loose_match("Мата", "Rosewood"));
    }

    fn record(track: &str, artist: &str, duration: f64, synced: bool) -> Record {
        Record {
            track_name: track.into(),
            artist_name: artist.into(),
            duration: Some(duration),
            instrumental: false,
            synced_lyrics: synced.then(|| "[00:01.00] a".to_string()),
            plain_lyrics: Some("a".to_string()),
        }
    }

    #[test]
    fn the_closest_length_wins_and_synced_breaks_ties() {
        let query = Query {
            artist: "Artist".into(),
            title: "Song".into(),
            album: String::new(),
            duration_ms: 200_000,
            isrc: None,
        };
        let picked = pick(
            vec![
                record("Song", "Artist", 260.0, true),
                record("Song", "Artist", 201.0, false),
                record("Song", "Artist", 202.0, true),
                record("Other", "Artist", 200.0, true),
            ],
            &query,
        )
        .unwrap();
        assert_eq!(picked.duration, Some(202.0));
        assert!(pick(vec![record("Song", "Artist", 400.0, true)], &query).is_none());
    }

    #[test]
    fn lrc_lines_parse_and_sort() {
        let lines = parse_lrc(
            "[ar:Someone]\n[00:12.50]First\n[00:05]Early\n[01:00.1][02:00.123]Twice\n\nNo stamp\n",
        );
        let times: Vec<u32> = lines.iter().filter_map(|line| line.at_ms).collect();
        assert_eq!(times, vec![5_000, 12_500, 60_100, 120_123]);
        assert_eq!(lines[0].text, "Early");
        assert_eq!(lines[2].text, "Twice");
        assert_eq!(lines[3].text, "Twice");
    }

    #[test]
    fn word_stamps_time_their_words_and_stay_out_of_them() {
        let lines = parse_lrc(
            "[00:18.89] <00:18.89>We're <00:19.25>no <00:19.53>strangers
             <00:22.82>You <00:23.23>know
             [00:30.00]Plain <00:30.40>line
             ",
        );
        let texts: Vec<&str> = lines.iter().map(|line| line.text.as_str()).collect();
        assert_eq!(texts, ["We're no strangers", "You know", "Plain line"]);
        let times: Vec<u32> = lines.iter().filter_map(|line| line.at_ms).collect();
        assert_eq!(times, vec![18_890, 22_820, 30_000]);
        let words: Vec<(u32, u32, &str)> = lines[0]
            .syllables
            .iter()
            .map(|word| (word.at_ms, word.end_ms, word.text.as_str()))
            .collect();
        assert_eq!(
            words,
            [
                (18_890, 19_250, "We're"),
                (19_250, 19_530, "no"),
                (19_530, 21_030, "strangers")
            ]
        );
        // The word a line opens with takes the line's own time.
        assert_eq!(lines[2].syllables[0].at_ms, 30_000);
        assert_eq!(lines[2].syllables[0].text, "Plain");
    }

    #[test]
    fn a_repeated_line_sings_its_words_again_from_its_own_start() {
        let lines = parse_lrc("[00:10][01:10]<00:10>one <00:11>two");
        assert_eq!(lines.len(), 2);
        let times =
            |line: &Line| -> Vec<u32> { line.syllables.iter().map(|word| word.at_ms).collect() };
        assert_eq!(times(&lines[0]), vec![10_000, 11_000]);
        assert_eq!(times(&lines[1]), vec![70_000, 71_000]);
        // Stamps may descend: the copy stamped earlier keeps its words with it.
        let lines = parse_lrc("[01:10][00:10]<01:10>one <01:11>two");
        assert_eq!(times(&lines[0]), vec![10_000, 11_000]);
        assert_eq!(times(&lines[1]), vec![70_000, 71_000]);
    }

    #[test]
    fn a_timed_line_with_no_words_keeps_its_note() {
        let lines = parse_lrc("[00:10]<00:10>");
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].text, "");
        assert!(lines[0].syllables.is_empty());
        // Stamps with only room between them are the same line.
        let lines = parse_lrc("[00:10] <00:10>  <00:11>");
        assert_eq!(lines[0].text, "");
        assert!(lines[0].syllables.is_empty());
    }

    #[test]
    fn an_opener_that_never_closes_costs_one_pass() {
        // A quadratic scan would spend minutes here; the parser stops each
        // candidate at the next delimiter instead.
        let text = format!("{}>", "<".repeat(50_000));
        let lines = parse_lrc(&format!("[00:01]{text}"));
        assert_eq!(lines[0].text, text);
        assert!(lines[0].syllables.is_empty());
    }

    #[test]
    fn a_stamp_past_the_millisecond_range_is_text() {
        // 71583 minutes would be four billion milliseconds.
        let lines = parse_lrc("[00:01]one <71583:00>two");
        assert_eq!(lines[0].text, "one <71583:00>two");
        assert!(lines[0].syllables.is_empty());
        assert!(parse_lrc("[71583:00]Huge").is_empty());
    }

    #[test]
    fn a_word_stamp_that_is_not_one_is_a_word() {
        let lines = parse_lrc("[00:05.00]I <3 <00:05.50>you");
        assert_eq!(lines[0].text, "I <3 you");
        assert_eq!(lines[0].syllables.len(), 2);
        assert_eq!(lines[0].syllables[0].text, "I <3");
    }

    #[test]
    fn cache_entries_from_another_shape_are_read_again() {
        let root =
            std::env::temp_dir().join(format!("rustispot-lyrics-shape-{}", std::process::id()));
        let path = root.join("old.json");
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(
            &path,
            r#"{"version":0,"found":{"lines":[],"synced":false,"instrumental":false}}"#,
        )
        .unwrap();
        assert!(read_cache(&path).is_none());
        // The same answer in the shape this build writes is taken.
        std::fs::write(
            &path,
            format!(
                r#"{{"version":{CACHE_VERSION},"found":{{"lines":[],"synced":false,"instrumental":false}}}}"#
            ),
        )
        .unwrap();
        assert!(read_cache(&path).is_some());
        write_cache(&path, &from_text("[00:01.00] A test line"));
        assert!(read_cache(&path).is_some());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn the_active_line_is_the_last_one_started() {
        let lyrics = Lyrics {
            lines: parse_lrc("[00:05]a\n[00:10]b\n[00:15]c"),
            synced: true,
            instrumental: false,
            ..Lyrics::default()
        };
        assert_eq!(lyrics.active_line(0), None);
        assert_eq!(lyrics.active_line(5_000), Some(0));
        assert_eq!(lyrics.active_line(12_000), Some(1));
        assert_eq!(lyrics.active_line(99_000), Some(2));
        let plain = Lyrics {
            lines: vec![Line::default()],
            synced: false,
            instrumental: false,
            ..Lyrics::default()
        };
        assert_eq!(plain.active_line(5_000), None);
    }

    #[test]
    fn records_turn_into_lyrics() {
        let mut instrumental = record("Song", "Artist", 100.0, false);
        instrumental.instrumental = true;
        assert!(instrumental.lyrics().unwrap().instrumental);
        let synced = record("Song", "Artist", 100.0, true).lyrics().unwrap();
        assert!(synced.synced);
        let plain = record("Song", "Artist", 100.0, false).lyrics().unwrap();
        assert!(!plain.synced);
        assert_eq!(plain.lines.len(), 1);
        let nothing = Record::default();
        assert!(nothing.lyrics().is_none());
    }

    #[test]
    fn active_line_with_hold_retains_previous_line_until_hold_expires() {
        let lyrics = Lyrics {
            synced: true,
            instrumental: false,
            lines: vec![
                Line {
                    at_ms: Some(1000),
                    end_ms: Some(3000),
                    text: "First line".into(),
                    ..Line::default()
                },
                Line {
                    at_ms: Some(3000),
                    end_ms: Some(5000),
                    text: "Second line".into(),
                    ..Line::default()
                },
            ],
            attribution: None,
            song_writers: Vec::new(),
        };

        // Without hold: line switches at 3000
        assert_eq!(lyrics.active_line(2999), Some(0));
        assert_eq!(lyrics.active_line(3000), Some(1));

        // With hold_ms = 400: line 0 held until 3000 + 400 = 3400
        assert_eq!(lyrics.active_line_with_hold(3000, 400), Some(0));
        assert_eq!(lyrics.active_line_with_hold(3399, 400), Some(0));
        assert_eq!(lyrics.active_line_with_hold(3400, 400), Some(1));

        // When hold_ms is 0, behaves normally
        assert_eq!(lyrics.active_line_with_hold(3000, 0), Some(1));
    }

    #[test]
    fn inserts_interlude_dots_for_vocal_gaps() {
        let lines = vec![
            Line {
                at_ms: Some(0),
                end_ms: Some(1000),
                text: "one".into(),
                ..Line::default()
            },
            Line {
                at_ms: Some(5000),
                end_ms: Some(6000),
                text: "two".into(),
                ..Line::default()
            },
        ];
        let timeline = build_display_timeline(&lines, false, false);
        assert_eq!(timeline.len(), 3);
        assert_eq!(timeline[1].text, "");
        assert_eq!(timeline[1].at_ms, Some(1000));
        assert_eq!(timeline[1].end_ms, Some(5000));
    }

    #[test]
    fn minimal_mode_uses_longer_threshold_and_holds_short_gaps() {
        let lines = vec![
            Line {
                at_ms: Some(0),
                end_ms: Some(1000),
                text: "one".into(),
                ..Line::default()
            },
            Line {
                at_ms: Some(5000),
                end_ms: Some(6000),
                text: "two".into(),
                ..Line::default()
            },
            Line {
                at_ms: Some(12000),
                end_ms: Some(13000),
                text: "three".into(),
                ..Line::default()
            },
        ];
        // 4s gap between one and two: under 5s threshold, so held and no interlude inserted.
        // 6s gap between two and three: >= 5s threshold, so interlude inserted.
        let timeline = build_display_timeline(&lines, true, true);
        assert_eq!(timeline.len(), 4);
        assert_eq!(timeline[0].end_ms, Some(5000));
        assert_eq!(timeline[1].text, "two");
        assert_eq!(timeline[1].end_ms, Some(6000));
        assert_eq!(timeline[2].text, "");
        assert_eq!(timeline[2].at_ms, Some(6000));
        assert_eq!(timeline[2].end_ms, Some(12000));
    }

    #[test]
    fn interlude_dot_timing_distributes_three_dots_with_padding() {
        let times = interlude_dot_times(1000, 4000);
        assert_eq!(times.len(), 3);
        assert_eq!(times[0].0, 1000);
        assert!(times[0].1 > times[0].0);
        assert_eq!(times[1].0, times[0].1);
        assert!(times[1].1 > times[1].0);
        assert_eq!(times[2].0, times[1].1);
        assert_eq!(times[2].1, 3450); // 4000 - 550 padding
    }
}
