//! Lyrics from [lrcmux](https://lrcmux.dev), a free lyrics API for any app
//! that says who it is, which Spotifast's User-Agent does.
//!
//! It asks several catalogues itself and answers with the best one's lines,
//! timed by word where that catalogue times words, and the track they are
//! for, which is checked against the one playing.

use std::path::Path;

use anyhow::Result;
use serde_json::Value;

use super::remote::{duration_matches, get_json, number_at, same_track, string_at, with_cache};
use super::{Line, Lyrics, Query, Syllable, source_key};

const BASE: &str = "https://api.lrcmux.dev";
pub(super) const CACHE_PREFIX: &str = "lrcmux";
const SOURCE: &str = "lrcmux";

/// lrcmux's lyrics for `query`, or `None` when it has none.
pub async fn fetch_lrcmux(
    http: &reqwest::Client,
    cache_dir: &Path,
    query: &Query,
) -> Result<Option<Lyrics>> {
    let key = source_key(CACHE_PREFIX, query);
    with_cache(cache_dir, &key, request_from(http, BASE, query)).await
}

async fn request_from(http: &reqwest::Client, base: &str, query: &Query) -> Result<Option<Lyrics>> {
    let seconds = (query.duration_ms / 1000).to_string();
    let mut params = vec![
        ("title", query.title.as_str()),
        ("artist", query.artist.as_str()),
    ];
    if !query.album.is_empty() {
        params.push(("album", query.album.as_str()));
    }
    if query.duration_ms > 0 {
        params.push(("duration", seconds.as_str()));
    }
    let answer = get_json(http, &format!("{base}/get"), &params, &[]).await?;
    Ok(answer.and_then(|answer| read(&answer, query)))
}

fn read(answer: &Value, query: &Query) -> Option<Lyrics> {
    let track = answer.get("track")?;
    let length = number_at(track, "duration").unwrap_or(0.0) * 1000.0;
    if !same_track(
        &string_at(track, "title")?,
        &string_at(track, "artist")?,
        query,
    ) || !duration_matches(length as u64, query)
    {
        return None;
    }
    let level = answer.pointer("/meta/level").and_then(Value::as_str);
    let synced = matches!(level, Some("word" | "line"));
    let lines: Vec<Line> = answer
        .get("lines")?
        .as_array()?
        .iter()
        .filter_map(|line| read_line(line, synced, level == Some("word")))
        .collect();
    lines
        .iter()
        .any(|line| !line.text.is_empty())
        .then(|| Lyrics {
            lines,
            synced,
            ..Lyrics::default()
        })
        .map(|lyrics| lyrics.with_source(SOURCE))
}

/// Times are whole milliseconds. A word's text keeps the space after it,
/// and one without continues in the next.
fn read_line(line: &Value, synced: bool, worded: bool) -> Option<Line> {
    let at = |value: &Value, key| number_at(value, key).map(|ms| ms.max(0.0) as u32);
    let text = string_at(line, "text").unwrap_or_default();
    if !synced {
        return Some(Line {
            text,
            ..Line::default()
        });
    }
    let words = line.get("words").and_then(Value::as_array);
    let syllables = words
        .filter(|_| worded)
        .into_iter()
        .flatten()
        .filter_map(|word| {
            let text = word.get("text")?.as_str()?;
            (!text.trim().is_empty()).then_some(())?;
            Some(Syllable {
                at_ms: at(word, "start")?,
                end_ms: at(word, "end").unwrap_or(0),
                part_of_word: !text.ends_with(char::is_whitespace),
                text: text.trim().to_owned(),
                ..Syllable::default()
            })
        })
        .collect::<Vec<_>>();
    let mut line = Line {
        at_ms: Some(at(line, "start")?),
        end_ms: at(line, "end"),
        text,
        syllables,
        ..Line::default()
    };
    // The line's last word has nothing after it to continue in.
    if let Some(last) = line.syllables.last_mut() {
        last.part_of_word = false;
    }
    Some(line)
}

#[cfg(test)]
mod tests {
    use super::super::remote::tests::answering;
    use super::*;

    fn query() -> Query {
        Query {
            artist: "Artist".into(),
            title: "Song".into(),
            album: String::new(),
            duration_ms: 120_400,
            isrc: None,
        }
    }

    fn answer(level: &str, artist: &str) -> Value {
        serde_json::json!({
            "track": {"title": "Song", "artist": artist, "duration": 120},
            "meta": {"level": level, "source": {"id": "deezer"}},
            "lines": [{"text": "I'm singing", "start": 1000, "end": 2000, "words": [
                {"text": "I'm ", "start": 1000, "end": 1200},
                {"text": "sing", "start": 1300, "end": 1600},
                {"text": "ing", "start": 1600, "end": 2000},
            ]}]
        })
    }

    #[tokio::test]
    async fn words_keep_their_times_and_their_joins() {
        let (base, asked) = answering("200 OK", answer("word", "Artist").to_string()).await;
        let lyrics = request_from(&reqwest::Client::new(), &base, &query())
            .await
            .unwrap()
            .unwrap();
        assert_eq!(
            asked.await.unwrap(),
            "/get?title=Song&artist=Artist&duration=120"
        );
        assert!(lyrics.synced && lyrics.word_synced());
        let line = &lyrics.lines[0];
        assert_eq!((line.at_ms, line.end_ms), (Some(1000), Some(2000)));
        assert_eq!(
            line.syllables
                .iter()
                .map(|word| (word.text.as_str(), word.at_ms, word.part_of_word))
                .collect::<Vec<_>>(),
            [
                ("I'm", 1000, false),
                ("sing", 1300, true),
                ("ing", 1600, false)
            ]
        );
        assert_eq!(lyrics.attribution.unwrap().source, SOURCE);
    }

    #[test]
    fn coarser_answers_and_other_songs_are_told_apart() {
        let lines = read(&answer("line", "Artist"), &query()).unwrap();
        assert!(lines.synced && !lines.word_synced());
        let plain = read(&answer("none", "Artist"), &query()).unwrap();
        assert!(!plain.synced && plain.lines[0].at_ms.is_none());
        assert_eq!(read(&answer("word", "Someone else"), &query()), None);
        let longer = Query {
            duration_ms: 300_000,
            ..query()
        };
        assert_eq!(read(&answer("word", "Artist"), &longer), None);
    }
}
