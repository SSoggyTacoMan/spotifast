//! Lyrics from [Better Lyrics](https://betterlyrics.org).
//!
//! Its API is open to other apps and serves TTML timed syllable by syllable
//! from its cache without a key (<https://docs.betterlyrics.org>). A song it
//! has not cached answers 401, which is a miss here: keys are not given out,
//! and there is nothing to ask again with.

use std::path::Path;

use anyhow::{Context, Result, anyhow};
use reqwest::StatusCode;
use serde_json::Value;

use super::remote::{TIMEOUT, ttml_in, with_cache};
use super::{Lyrics, Query, source_key, ttml};

const BASE: &str = "https://api.betterlyrics.org";
pub(super) const CACHE_PREFIX: &str = "better-lyrics";
const SOURCE: &str = "better_lyrics";

/// Better Lyrics' answer for `query`, or `None` when it has none cached.
pub async fn fetch_better_lyrics(
    http: &reqwest::Client,
    cache_dir: &Path,
    query: &Query,
) -> Result<Option<Lyrics>> {
    let key = source_key(CACHE_PREFIX, query);
    with_cache(cache_dir, &key, request_from(http, BASE, query)).await
}

async fn request_from(http: &reqwest::Client, base: &str, query: &Query) -> Result<Option<Lyrics>> {
    // Its cache goes by all four, so all four are always sent.
    let seconds = (f64::from(query.duration_ms) / 1000.0).round().to_string();
    let response = http
        .get(format!("{base}/getLyrics"))
        .query(&[
            ("s", query.title.as_str()),
            ("a", query.artist.as_str()),
            ("al", query.album.as_str()),
            ("d", seconds.as_str()),
        ])
        .timeout(TIMEOUT)
        .send()
        .await
        .map_err(reqwest::Error::without_url)
        .context("cannot reach Better Lyrics")?;
    match response.status() {
        StatusCode::UNAUTHORIZED | StatusCode::NOT_FOUND | StatusCode::UNPROCESSABLE_ENTITY => {
            Ok(None)
        }
        status if status.is_success() => {
            let body: Value = response
                .json()
                .await
                .map_err(reqwest::Error::without_url)
                .context("unexpected answer from Better Lyrics")?;
            Ok(ttml_in(&body)
                .and_then(|document| ttml::parse(&document))
                .map(|lyrics| lyrics.with_source(SOURCE)))
        }
        status => Err(anyhow!("Better Lyrics answered {status}")),
    }
}

#[cfg(test)]
mod tests {
    use super::super::remote::tests::answering;
    use super::*;

    fn query() -> Query {
        Query {
            artist: "Artist & Co".into(),
            title: "Song".into(),
            album: "Album".into(),
            duration_ms: 199_600,
            isrc: None,
        }
    }

    #[tokio::test]
    async fn the_cached_answer_is_read_with_all_it_is_filed_by() {
        let body = serde_json::json!({
            "ttml": "<tt xmlns:itunes=\"http://music.apple.com/lyric-ttml-internal\" itunes:timing=\"Word\"><body><div><p begin=\"1\" end=\"2\"><span begin=\"1\" end=\"2\">Hello</span></p></div></body></tt>"
        });
        let (base, asked) = answering("200 OK", body.to_string()).await;
        let lyrics = request_from(&reqwest::Client::new(), &base, &query())
            .await
            .unwrap()
            .unwrap();
        assert_eq!(lyrics.lines[0].text, "Hello");
        assert!(lyrics.word_synced());
        assert_eq!(lyrics.attribution.unwrap().source, SOURCE);
        assert_eq!(
            asked.await.unwrap(),
            "/getLyrics?s=Song&a=Artist+%26+Co&al=Album&d=200"
        );
    }

    /// Without a key a song it has not cached is refused, which is a miss;
    /// being asked too often is not.
    #[tokio::test]
    async fn an_uncached_song_is_a_miss_and_a_limit_is_an_error() {
        let http = reqwest::Client::new();
        let (base, _asked) = answering("401 Unauthorized", "{}".into()).await;
        assert_eq!(request_from(&http, &base, &query()).await.unwrap(), None);
        let (base, _asked) = answering("429 Too Many Requests", "{}".into()).await;
        assert!(request_from(&http, &base, &query()).await.is_err());
    }
}
