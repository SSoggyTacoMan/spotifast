//! Spicy Lyrics attribution and SDK payload conversion. The browser SDK
//! cannot run in the native client. Keep decoding independent of transport.

use serde::Deserialize;

use super::{Attribution, Credit, Line, Lyrics, Syllable};

const PROVIDER: &str = "Spicy Lyrics";

impl Attribution {
    pub fn is_community(&self) -> bool {
        matches!(self.source.as_str(), "spicy_lyrics" | "spl")
    }

    /// A credit's link, only when it is a profile page on the site its
    /// source files people under. A saved answer cannot point elsewhere.
    pub fn profile_link<'a>(&self, credit: &'a Credit) -> Option<&'a str> {
        let url = credit.url.as_deref()?;
        if self.is_community() {
            return profile_id(url).map(|_| url);
        }
        let prefix = match self.source.as_str() {
            "amll_ttml_db" => "https://github.com/",
            "unison" => "https://unison.boidu.dev/curator/",
            _ => return None,
        };
        let name = url.strip_prefix(prefix)?;
        let plain = |byte: u8| byte.is_ascii_alphanumeric() || byte == b'-';
        (!name.is_empty() && name.bytes().all(plain)).then_some(url)
    }

    /// Direct catalogues follow the display preference. SDK credits are required.
    pub fn requires_credit(&self) -> bool {
        self.source != crate::lyrics::LOCAL_SOURCE && remote_provider(&self.source).is_none()
    }
}

/// The heading shown above the credits at the end of the lyrics.
pub fn attribution_title(attribution: &Attribution, locale: crate::i18n::Locale) -> String {
    use crate::i18n::gettext;
    if attribution.source == crate::lyrics::LOCAL_SOURCE {
        return gettext(locale, "Lyrics from your files").into_owned();
    }
    if let Some(provider) = remote_provider(&attribution.source) {
        return gettext(locale, "Lyrics from {provider}").replace("{provider}", provider);
    }
    if attribution.is_community() {
        return format!("{PROVIDER} · {}", gettext(locale, "Community lyrics"));
    }
    if matches!(attribution.source.as_str(), "" | "unknown") {
        return gettext(locale, "Source unknown").into_owned();
    }
    gettext(locale, "Lyrics from {provider}")
        .replace("{provider}", &source_label(&attribution.source))
}

/// The remote providers that answer on their own, without Spicy Lyrics in
/// front of them. Their names are products, not translated words.
fn remote_provider(source: &str) -> Option<&'static str> {
    match source {
        "amll_ttml_db" => Some("AMLL TTML DB"),
        "unison" => Some("Unison"),
        "lrc_red" => Some("lrc.red"),
        "better_lyrics" => Some("Better Lyrics"),
        "netease" => Some("NetEase"),
        "lrcmux" => Some("lrcmux"),
        crate::lyrics::LRCLIB_SOURCE => Some("LRCLIB"),
        crate::lyrics::SPOTIFY_SOURCE => Some("Spotify"),
        _ => None,
    }
}

/// A source id as something a person reads. The API also answers with
/// Spicy's short codes, which its desktop and mobile apps name the same way.
fn source_label(source: &str) -> String {
    match source {
        "apple_music" | "aml" => "Apple Music".to_string(),
        "spotify" | "spt" => "Spotify".to_string(),
        "uns" => "Unison".to_string(),
        other => {
            let mut label = other.replace('_', " ");
            if let Some(first) = label.get_mut(0..1) {
                first.make_ascii_uppercase();
            }
            label
        }
    }
}

/// Decodes the JSON object returned by the browser SDK's getLyrics.
/// The SDK has already removed the HTTP response envelope.
pub fn parse_spicy_sdk_body(json: &str) -> serde_json::Result<Option<Lyrics>> {
    serde_json::from_str::<Body>(json).map(Body::into_lyrics)
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Body {
    #[serde(rename = "Type", default)]
    kind: String,
    #[serde(rename = "Content", default)]
    content: Vec<serde_json::Value>,
    #[serde(rename = "Lines", default)]
    lines: Vec<RawStaticLine>,
    #[serde(rename = "SongWriters", default)]
    song_writers: Vec<String>,
    #[serde(rename = "UploadAttribution", default)]
    upload_attribution: Option<RawAttribution>,
    /// The API spells this one in lowercase, unlike its other fields.
    #[serde(rename = "source", default)]
    source: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct RawAttribution {
    uploader: Option<RawCredit>,
    maker: Option<RawCredit>,
}

/// A contributor. Unlike the rest of the response, these fields are
/// lowercase in the API, `username` and `url` included.
#[derive(Clone, Debug, Deserialize)]
struct RawCredit {
    #[serde(default)]
    username: String,
    id: Option<String>,
    #[serde(default)]
    url: Option<String>,
}

/// Match the documented profile path exactly. Never turn arbitrary metadata
/// into a browser destination, including lookalike hosts and redirect URLs.
fn profile_id(url: &str) -> Option<&str> {
    let id = url.strip_prefix("https://spicylyrics.org/uid/")?;
    (!id.is_empty() && id.len() <= 20 && id.bytes().all(|b| b.is_ascii_digit())).then_some(id)
}

impl RawCredit {
    fn into_credit(self) -> Option<Credit> {
        let name = self.username.trim().trim_start_matches('@');
        let url = self.url?;
        let id = profile_id(&url)?;
        if self.id.as_deref().is_some_and(|given| given != id)
            || name.is_empty()
            || name.chars().count() > 64
            || name.chars().any(char::is_whitespace)
            || name.chars().any(|c| {
                c.is_control() || matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
            })
        {
            return None;
        }
        Some(Credit {
            name: name.to_owned(),
            url: Some(url),
        })
    }
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct RawSyllableLine {
    #[serde(default)]
    lead: RawGroup,
    #[serde(default)]
    background: Vec<RawGroup>,
    #[serde(default)]
    opposite_aligned: bool,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct RawGroup {
    #[serde(default)]
    start_time: f64,
    #[serde(default)]
    end_time: f64,
    #[serde(default)]
    syllables: Vec<RawSyllable>,
    /// A translation of the whole group. Syllable-level translations do not
    /// exist, so this is the one the line shows.
    #[serde(default)]
    translated_text: Option<String>,
    /// A romanisation of the whole group, used when no syllable carries one.
    #[serde(default)]
    transliterated_text: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct RawSyllable {
    #[serde(default)]
    text: String,
    #[serde(default)]
    start_time: f64,
    #[serde(default)]
    end_time: f64,
    /// The next syllable continues this word.
    #[serde(default)]
    is_part_of_word: bool,
    #[serde(default)]
    transliterated_text: Option<String>,
    /// The same join marker for the romanisation, which can split words where
    /// the text does not. Falls back to `is_part_of_word`.
    #[serde(default)]
    transliterated_is_part_of_word: Option<bool>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct RawLine {
    #[serde(default)]
    text: String,
    #[serde(default)]
    start_time: f64,
    #[serde(default)]
    end_time: f64,
    #[serde(default)]
    transliterated_text: Option<String>,
    #[serde(default)]
    translated_text: Option<String>,
    #[serde(default)]
    opposite_aligned: bool,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct RawStaticLine {
    #[serde(default)]
    text: String,
    #[serde(default)]
    transliterated_text: Option<String>,
    #[serde(default)]
    translated_text: Option<String>,
}

impl Body {
    fn into_lyrics(self) -> Option<Lyrics> {
        let attribution = self.attribution()?;
        let writers = self
            .song_writers
            .iter()
            .map(|writer| writer.trim().to_string())
            .filter(|writer| !writer.is_empty())
            .collect();
        let mut lyrics = match self.kind.as_str() {
            "Syllable" => self.syllable_lyrics(),
            "Line" => self.line_lyrics(),
            "Static" => self.static_lyrics(),
            _ => None,
        }?;
        lyrics.attribution = Some(attribution);
        lyrics.song_writers = writers;
        Some(lyrics)
    }

    fn attribution(&self) -> Option<Attribution> {
        let mut credit = Attribution {
            source: self.source.trim().to_ascii_lowercase(),
            ..Attribution::default()
        };
        // An SDK response cannot opt into a direct catalogue's optional
        // attribution or disk cache by using its internal source identifier.
        if !credit.requires_credit()
            || !matches!(
                credit.source.as_str(),
                "spicy_lyrics"
                    | "spl"
                    | "apple_music"
                    | "aml"
                    | "spotify"
                    | "spt"
                    | "uns"
                    | "unknown"
                    | ""
            )
        {
            return None;
        }
        if credit.is_community() {
            let people = self.upload_attribution.as_ref()?;
            credit.uploader = Some(people.uploader.clone()?.into_credit()?);
            if let Some(maker) = &people.maker {
                credit.maker = Some(maker.clone().into_credit()?);
            }
        } else if self.upload_attribution.is_some() {
            return None;
        }
        Some(credit)
    }

    fn syllable_lyrics(&self) -> Option<Lyrics> {
        let mut lines = Vec::new();
        for value in &self.content {
            let Ok(raw) = serde_json::from_value::<RawSyllableLine>(value.clone()) else {
                continue;
            };
            let Some(line) = raw.into_line() else {
                continue;
            };
            lines.push(line);
        }
        if lines.is_empty() {
            return None;
        }
        lines.sort_by_key(|line| line.at_ms);
        Some(Lyrics {
            lines,
            synced: true,
            instrumental: false,
            ..Lyrics::default()
        })
    }

    fn line_lyrics(&self) -> Option<Lyrics> {
        let mut lines = Vec::new();
        for value in &self.content {
            let Ok(raw) = serde_json::from_value::<RawLine>(value.clone()) else {
                continue;
            };
            let text = raw.text.trim().to_string();
            let at = seconds_to_ms(raw.start_time);
            let end = seconds_to_ms(raw.end_time);
            lines.push(Line {
                at_ms: Some(at),
                text,
                end_ms: Some(end),
                transliterated: clean(raw.transliterated_text),
                translated: clean(raw.translated_text),
                opposite_aligned: raw.opposite_aligned,
                ..Line::default()
            });
        }
        if lines.is_empty() {
            return None;
        }
        lines.sort_by_key(|line| line.at_ms);
        Some(Lyrics {
            lines,
            synced: true,
            instrumental: false,
            ..Lyrics::default()
        })
    }

    fn static_lyrics(&self) -> Option<Lyrics> {
        let lines: Vec<Line> = self
            .lines
            .iter()
            .map(|raw| Line {
                transliterated: clean(raw.transliterated_text.clone()),
                translated: clean(raw.translated_text.clone()),
                ..Line::new(None, raw.text.trim())
            })
            .filter(|line| !line.text.is_empty() || line.translated.is_some())
            .collect();
        if lines.is_empty() {
            return None;
        }
        Some(Lyrics {
            lines,
            synced: false,
            instrumental: false,
            ..Lyrics::default()
        })
    }
}

impl RawSyllableLine {
    fn into_line(self) -> Option<Line> {
        let lead_start = self.lead.start_time;
        let lead_end = self.lead.end_time;
        let lead_transliterated = clean(self.lead.transliterated_text.clone());
        let lead_translated = clean(self.lead.translated_text.clone());
        let syllables = self.lead.syllables_into();
        let mut background = Vec::new();
        let mut background_translated = Vec::new();
        for mut group in self.background {
            let translated = clean(group.translated_text.take());
            let sung = group.syllables_into();
            if !sung.is_empty() {
                background_translated.extend(translated);
            }
            background.extend(sung);
        }
        if syllables.is_empty() && background.is_empty() {
            // A timed gap between sung lines; keep the time, not the words.
            let at = seconds_to_ms(lead_start);
            let end = seconds_to_ms(lead_end);
            return Some(Line {
                at_ms: Some(at),
                end_ms: Some(end.max(at)),
                opposite_aligned: self.opposite_aligned,
                ..Line::default()
            });
        }
        // A line of backing vocals alone still reads as words.
        let text = if syllables.is_empty() {
            join_words(&background)
        } else {
            join_words(&syllables)
        };
        // Prefer the syllable-level romanisation, as the API asks, and fall
        // back to the whole group's when no syllable carries one.
        let transliterated = join_optional(
            &syllables,
            |syllable| syllable.transliterated.as_deref(),
            |syllable| {
                syllable
                    .transliterated_part_of_word
                    .unwrap_or(syllable.part_of_word)
            },
        )
        .or(lead_transliterated);
        let at = if lead_start > 0.0 {
            seconds_to_ms(lead_start)
        } else if let Some(first) = syllables.first() {
            first.at_ms
        } else {
            background.first().map_or(0, |syllable| syllable.at_ms)
        };
        let end = if lead_end > 0.0 {
            seconds_to_ms(lead_end)
        } else if let Some(max) = syllables.iter().map(|s| s.end_ms).max() {
            max
        } else {
            background
                .iter()
                .map(|syllable| syllable.end_ms)
                .max()
                .unwrap_or(at)
        };
        Some(Line {
            at_ms: Some(at),
            text,
            end_ms: Some(end.max(at)),
            syllables,
            background,
            opposite_aligned: self.opposite_aligned,
            singer: None,
            transliterated,
            translated: lead_translated,
            background_translated: super::join_backing_translations(background_translated),
        })
    }
}

impl RawGroup {
    fn syllables_into(self) -> Vec<Syllable> {
        let mut out = Vec::new();
        for raw in self.syllables {
            let text = raw.text.trim().to_string();
            if text.is_empty() {
                continue;
            }
            let at = seconds_to_ms(raw.start_time);
            let mut end = seconds_to_ms(raw.end_time);
            if end <= at {
                end = at.saturating_add(80);
            }
            out.push(Syllable {
                at_ms: at,
                end_ms: end,
                text,
                transliterated: clean(raw.transliterated_text),
                part_of_word: raw.is_part_of_word,
                transliterated_part_of_word: raw.transliterated_is_part_of_word,
            });
        }
        out
    }
}

fn clean(text: Option<String>) -> Option<String> {
    text.map(|text| text.trim().to_string())
        .filter(|text| !text.is_empty())
}

/// The line as a person reads it: a space between words, none inside one.
///
/// `IsPartOfWord` marks the join to the next syllable, so the space goes
/// before a syllable when the one before it did not join.
fn join_words(syllables: &[Syllable]) -> String {
    let mut text = String::new();
    for (index, syllable) in syllables.iter().enumerate() {
        if index > 0 && !syllables[index - 1].part_of_word {
            text.push(' ');
        }
        text.push_str(&syllable.text);
    }
    text
}

fn join_optional(
    syllables: &[Syllable],
    field: impl Fn(&Syllable) -> Option<&str>,
    joins_next: impl Fn(&Syllable) -> bool,
) -> Option<String> {
    let mut text = String::new();
    let mut found = false;
    let mut previous_joined = None;
    for syllable in syllables {
        let Some(part) = field(syllable).filter(|part| !part.trim().is_empty()) else {
            continue;
        };
        if previous_joined == Some(false) {
            text.push(' ');
        }
        text.push_str(part.trim());
        previous_joined = Some(joins_next(syllable));
        found = true;
    }
    found.then_some(text).filter(|text| !text.trim().is_empty())
}

fn seconds_to_ms(seconds: f64) -> u32 {
    if !seconds.is_finite() || seconds <= 0.0 {
        return 0;
    }
    (seconds * 1000.0).round().min(f64::from(u32::MAX)) as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    fn body(json: &str) -> Body {
        let envelope: serde_json::Value = serde_json::from_str(json).unwrap();
        serde_json::from_value(envelope["Body"].clone()).unwrap()
    }

    #[test]
    fn credit_links_open_only_their_sources_profile_pages() {
        let opens = |source: &str, url: &str| {
            let attribution = Attribution {
                source: source.into(),
                ..Attribution::default()
            };
            let credit = Credit {
                name: "someone".into(),
                url: Some(url.into()),
            };
            attribution.profile_link(&credit).is_some()
        };
        assert!(opens("amll_ttml_db", "https://github.com/octocat"));
        assert!(opens(
            "unison",
            "https://unison.boidu.dev/curator/0123456789abcdef"
        ));
        for (source, url) in [
            ("amll_ttml_db", "https://example.com/octocat"),
            ("amll_ttml_db", "https://github.com.example.com/octocat"),
            ("amll_ttml_db", "https://github.com/octocat/repo"),
            ("amll_ttml_db", "https://github.com/"),
            ("unison", "https://github.com/octocat"),
            ("unison", "https://unison.boidu.dev/curator/a?next=x"),
            ("netease", "https://github.com/octocat"),
        ] {
            assert!(!opens(source, url), "{source} {url}");
        }
    }

    #[test]
    fn syllable_responses_become_words_with_credit() {
        let response = body(
            r#"{
              "Body": {
                "Type": "Syllable",
                "SongWriters": ["Ada Writer"],
                "StartTime": 1.0,
                "EndTime": 9.0,
                "source": "spicy_lyrics",
                "UploadAttribution": {
                  "Uploader": {"username": "up", "url": "https://spicylyrics.org/uid/123"},
                  "Maker": {"username": "maker", "url": "https://spicylyrics.org/uid/456"}
                },
                "Content": [
                  {"Lead": {"StartTime": 1.0, "EndTime": 2.0,
                    "TranslatedText": "Bonjour le monde",
                    "Syllables": [
                    {"Text": "Hel", "StartTime": 1.0, "EndTime": 1.4, "IsPartOfWord": true},
                    {"Text": "lo", "StartTime": 1.4, "EndTime": 1.8, "IsPartOfWord": false},
                    {"Text": "world", "StartTime": 1.8, "EndTime": 2.0, "IsPartOfWord": false}
                  ]}},
                  {"Lead": {"StartTime": 2.5, "EndTime": 3.0, "Syllables": []},
                   "OppositeAligned": true}
                ]
              },
              "Status": 200,
              "Type": "object"
            }"#,
        );
        let lyrics = response.into_lyrics().unwrap();
        assert!(lyrics.word_synced());
        assert_eq!(lyrics.lines.len(), 2);
        assert_eq!(lyrics.lines[0].text, "Hello world");
        assert_eq!(lyrics.lines[0].at_ms, Some(1_000));
        assert_eq!(lyrics.lines[0].end_ms, Some(2_000));
        assert_eq!(lyrics.lines[0].syllables.len(), 3);
        assert!(lyrics.lines[0].syllables[0].part_of_word);
        assert!(!lyrics.lines[0].syllables[1].part_of_word);
        assert_eq!(lyrics.lines[0].syllables[2].at_ms, 1_800);
        assert_eq!(
            lyrics.lines[0].translated.as_deref(),
            Some("Bonjour le monde")
        );
        assert_eq!(lyrics.lines[1].text, "");
        assert!(lyrics.lines[1].opposite_aligned);
        assert_eq!(lyrics.song_writers, ["Ada Writer"]);
        let attribution = lyrics.attribution.unwrap();
        assert_eq!(attribution.source, "spicy_lyrics");
        assert_eq!(attribution.uploader.unwrap().name, "up");
        assert_eq!(attribution.maker.unwrap().name, "maker");
    }

    #[test]
    fn backing_vocals_keep_their_own_translation() {
        let response = body(
            r#"{
              "Body": {
                "Type": "Syllable",
                "source": "apple_music",
                "Content": [
                  {"Lead": {"StartTime": 1.0, "EndTime": 2.0, "TranslatedText": "Hello",
                    "Syllables": [{"Text": "Hola", "StartTime": 1.0, "EndTime": 2.0}]},
                   "Background": [
                    {"StartTime": 2.0, "EndTime": 3.0, "TranslatedText": "(yes)",
                     "Syllables": [{"Text": "sí", "StartTime": 2.0, "EndTime": 3.0}]},
                    {"StartTime": 3.0, "EndTime": 3.0, "TranslatedText": "unsung",
                     "Syllables": []}
                  ]}
                ]
              }
            }"#,
        );
        let lyrics = response.into_lyrics().unwrap();
        let line = &lyrics.lines[0];
        assert_eq!(line.translated.as_deref(), Some("Hello"));
        assert_eq!(line.background_translated.as_deref(), Some("yes"));
    }

    #[test]
    fn a_word_split_into_three_keeps_no_spaces_inside_it() {
        let response = body(
            r#"{
              "Body": {
                "Type": "Syllable",
                "source": "apple_music",
                "Content": [
                  {"Lead": {"StartTime": 1.0, "EndTime": 2.0, "Syllables": [
                    {"Text": "He", "StartTime": 1.0, "EndTime": 1.2, "IsPartOfWord": true,
                     "TransliteratedText": "He", "TransliteratedIsPartOfWord": true},
                    {"Text": "ll", "StartTime": 1.2, "EndTime": 1.4, "IsPartOfWord": true,
                     "TransliteratedText": "ll", "TransliteratedIsPartOfWord": true},
                    {"Text": "o", "StartTime": 1.4, "EndTime": 1.6, "IsPartOfWord": false,
                     "TransliteratedText": "o", "TransliteratedIsPartOfWord": false},
                    {"Text": "there", "StartTime": 1.6, "EndTime": 2.0, "IsPartOfWord": false,
                     "TransliteratedText": "there", "TransliteratedIsPartOfWord": false}
                  ]}}
                ]
              }
            }"#,
        );
        let lyrics = response.into_lyrics().unwrap();
        let line = &lyrics.lines[0];
        assert_eq!(line.text, "Hello there");
        assert_eq!(line.transliterated.as_deref(), Some("Hello there"));
    }

    #[test]
    fn line_responses_stay_whole_and_have_no_community_credit() {
        let response = body(
            r#"{
              "Body": {
                "Type": "Line",
                "source": "apple_music",
                "Content": [
                  {"Text": "One line", "StartTime": 1.25, "EndTime": 3.5},
                  {"Text": "Two line", "StartTime": 3.5, "EndTime": 5.0,
                   "TranslatedText": "Deux lignes"}
                ]
              }
            }"#,
        );
        let lyrics = response.into_lyrics().unwrap();
        assert!(lyrics.synced);
        assert!(!lyrics.word_synced());
        assert_eq!(lyrics.lines[0].at_ms, Some(1_250));
        assert_eq!(lyrics.lines[1].translated.as_deref(), Some("Deux lignes"));
        let attribution = lyrics.attribution.unwrap();
        assert_eq!(attribution.source, "apple_music");
        assert!(attribution.uploader.is_none());
    }

    #[test]
    fn static_responses_have_no_timing() {
        let response = body(
            r#"{
              "Body": {
                "Type": "Static",
                "Lines": [{"Text": "A"}, {"Text": ""}, {"Text": "B"}]
              }
            }"#,
        );
        let lyrics = response.into_lyrics().unwrap();
        assert!(!lyrics.synced);
        assert_eq!(lyrics.lines.len(), 2);
        assert_eq!(lyrics.lines[1].text, "B");
    }

    #[test]
    fn a_syllable_is_bright_only_while_it_sounds() {
        let syllable = Syllable {
            at_ms: 1_000,
            end_ms: 2_000,
            text: "a".into(),
            ..Syllable::default()
        };
        assert_eq!(syllable.progress(500), 0.0);
        assert_eq!(syllable.progress(1_500), 0.5);
        assert_eq!(syllable.progress(2_500), 1.0);
        let instant = Syllable {
            at_ms: 1_000,
            end_ms: 1_000,
            ..syllable
        };
        assert_eq!(instant.progress(1_100), 1.0);
    }

    #[test]
    fn times_convert_from_seconds_without_losing_milliseconds() {
        assert_eq!(seconds_to_ms(0.0), 0);
        assert_eq!(seconds_to_ms(7.357), 7_357);
        assert_eq!(seconds_to_ms(-1.0), 0);
        assert_eq!(seconds_to_ms(f64::NAN), 0);
    }

    #[test]
    fn sdk_returns_the_body_directly() {
        let json = r#"{"Type":"Line","source":"spotify","Content":[{"Text":"A","StartTime":1.0,"EndTime":2.0}]}"#;
        let lyrics = parse_spicy_sdk_body(json).unwrap().unwrap();
        assert_eq!(lyrics.lines[0].text, "A");
        assert_eq!(lyrics.attribution.unwrap().source, "spotify");
        assert!(
            parse_spicy_sdk_body(r#"{"Body":{"Type":"Line"}}"#)
                .unwrap()
                .is_none()
        );
        assert!(parse_spicy_sdk_body("{").is_err());
    }

    #[test]
    fn sdk_credits_reject_misdirected_profiles_and_source_spoofing() {
        let mut data = serde_json::json!({
            "Type":"Line", "source":"spl",
            "Content":[{"Text":"A","StartTime":1.0,"EndTime":2.0}],
            "UploadAttribution":{"Uploader":{"username":"up","id":"123","url":"https://spicylyrics.org/uid/123"}}
        });
        let decode = |value: &serde_json::Value| parse_spicy_sdk_body(&value.to_string()).unwrap();
        assert!(decode(&data).is_some());
        for url in [
            "https://spicylyrics.org.evil.test/uid/123",
            "https://spicylyrics.org@evil.test/uid/123",
            "https://spicylyrics.org/uid/123?next=evil",
            "http://spicylyrics.org/uid/123",
            "https://spicylyrics.org/uid/456",
            "https://spicylyrics.org/uid/123/../456",
        ] {
            data["UploadAttribution"]["Uploader"]["url"] = url.into();
            assert!(decode(&data).is_none());
        }
        data["UploadAttribution"]["Uploader"]["url"] = "https://spicylyrics.org/uid/123".into();
        for name in ["@", "user\nsecond", "\u{202e}resu", "fake uploader"] {
            data["UploadAttribution"]["Uploader"]["username"] = name.into();
            assert!(decode(&data).is_none());
        }
        data["UploadAttribution"]["Uploader"]["username"] = "up".into();
        data["UploadAttribution"]["Maker"] = serde_json::json!({"username":"fake"});
        assert!(decode(&data).is_none());
        data["UploadAttribution"] = serde_json::Value::Null;
        for source in [
            "local",
            "lrclib",
            "spotify_lyrics",
            "spicy_lyrics",
            "spl",
            "fake provider",
        ] {
            data["source"] = source.into();
            assert!(decode(&data).is_none());
        }
    }

    #[test]
    fn community_sync_requires_contributor_links() {
        let mut response = body(
            r#"{"Body":{"Type":"Line","source":"spicy_lyrics","Content":[{"Text":"A","StartTime":1.0,"EndTime":2.0}]}}"#,
        );
        response.upload_attribution = Some(RawAttribution {
            uploader: Some(RawCredit {
                username: "up".into(),
                id: None,
                url: None,
            }),
            maker: None,
        });
        assert!(response.into_lyrics().is_none());
    }

    #[test]
    fn missing_sources_remain_unknown() {
        let response = body(
            r#"{"Body":{"Type":"Line","Content":[{"Text":"A","StartTime":1.0,"EndTime":2.0}]}}"#,
        );
        let lyrics = response.into_lyrics().unwrap();
        let attribution = lyrics.attribution.unwrap();
        assert!(attribution.source.is_empty());
        assert!(attribution.uploader.is_none());
        assert!(attribution.maker.is_none());
        assert_eq!(
            attribution_title(&attribution, crate::i18n::Locale::English),
            "Source unknown"
        );
    }

    #[test]
    fn the_api_spells_source_in_lowercase() {
        let response = body(r#"{"Body":{"Type":"Line","source":"spotify","Content":[]}}"#);
        assert_eq!(response.source, "spotify");
    }

    #[test]
    fn attribution_names_the_source_it_came_from() {
        let community = Attribution {
            source: "spicy_lyrics".into(),
            ..Attribution::default()
        };
        assert!(community.requires_credit());
        assert_eq!(
            attribution_title(&community, crate::i18n::Locale::English),
            "Spicy Lyrics · Community lyrics"
        );
        let apple = Attribution {
            source: "apple_music".into(),
            ..Attribution::default()
        };
        assert_eq!(
            attribution_title(&apple, crate::i18n::Locale::English),
            "Lyrics from Apple Music"
        );
    }

    /// Spicy's short codes read as the names its apps give them, never
    /// "via Spl". Modeled on the Empire State of Mind community upload
    /// (ROADMAP 5.6): word-synced, seven writers, one person as maker and
    /// uploader.
    #[test]
    fn short_source_codes_read_as_their_names() {
        let response = body(
            r#"{
              "Body": {
                "Type": "Syllable",
                "source": "spl",
                "SongWriters": ["Shawn Carter", "Alicia Keys", "Angela Hunte",
                  "Janet Sewell-Ulepic", "Alexander Shuckburgh", "Bert Keyes",
                  "Sylvia Robinson"],
                "UploadAttribution": {
                  "Uploader": {"username": "Qualek", "url": "https://spicylyrics.org/uid/789"},
                  "Maker": {"username": "Qualek", "url": "https://spicylyrics.org/uid/789"}
                },
                "Content": [
                  {"Lead": {"StartTime": 1.0, "EndTime": 2.0, "Syllables": [
                    {"Text": "New", "StartTime": 1.0, "EndTime": 1.5, "IsPartOfWord": false},
                    {"Text": "York", "StartTime": 1.5, "EndTime": 2.0, "IsPartOfWord": false}
                  ]}}
                ]
              }
            }"#,
        );
        let lyrics = response.into_lyrics().unwrap();
        assert!(lyrics.word_synced());
        assert_eq!(lyrics.song_writers.len(), 7);
        let attribution = lyrics.attribution.unwrap();
        assert_eq!(attribution.maker.unwrap().name, "Qualek");
        assert_eq!(attribution.uploader.unwrap().name, "Qualek");
        let title = |source: &str| {
            attribution_title(
                &Attribution {
                    source: source.into(),
                    ..Attribution::default()
                },
                crate::i18n::Locale::English,
            )
        };
        assert_eq!(
            title(&attribution.source),
            "Spicy Lyrics · Community lyrics"
        );
        assert_eq!(title("aml"), "Lyrics from Apple Music");
        assert_eq!(title("spt"), "Lyrics from Spotify");
        assert_eq!(title("uns"), "Lyrics from Unison");
    }

    /// Answers that come without Spicy Lyrics name their own source, never
    /// "via Spicy Lyrics".
    #[test]
    fn direct_sources_are_named_on_their_own() {
        let title = |source: &str| {
            attribution_title(
                &Attribution {
                    source: source.into(),
                    ..Attribution::default()
                },
                crate::i18n::Locale::English,
            )
        };
        assert_eq!(title(crate::lyrics::LRCLIB_SOURCE), "Lyrics from LRCLIB");
        assert_eq!(title(crate::lyrics::SPOTIFY_SOURCE), "Lyrics from Spotify");
        assert_eq!(title(crate::lyrics::LOCAL_SOURCE), "Lyrics from your files");
    }
}
