//! Lyrics in another language, from DeepL or Google Cloud Translation with
//! the listener's own key.
//!
//! Only the documented APIs are used. Google's keyless web endpoint is not
//! one of them, and turns programs away.
//!
//! Every different line goes once, in as few requests as the services take,
//! and the answers are matched back by the line's words. A line already in
//! the chosen language gets none.

use std::collections::HashMap;
use std::path::Path;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use super::Lyrics;
use crate::settings::LyricsTranslator;

const DEEPL: &str = "https://api.deepl.com";
const DEEPL_FREE: &str = "https://api-free.deepl.com";
const GOOGLE: &str = "https://translation.googleapis.com";
const TIMEOUT: Duration = Duration::from_secs(20);
/// The most lines both services take at once.
const BATCH_LINES: usize = 50;
/// Well inside both services' request limits, in bytes of lyrics.
const BATCH_BYTES: usize = 20_000;

/// What a line's words mean in the chosen language.
pub type Translations = HashMap<String, String>;

/// No Debug: each is a usable secret.
#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Keys {
    #[serde(default)]
    pub deepl: String,
    #[serde(default)]
    pub google: String,
}

impl Keys {
    pub fn get(&self, translator: LyricsTranslator) -> &str {
        match translator {
            LyricsTranslator::DeepL => &self.deepl,
            LyricsTranslator::Google => &self.google,
        }
    }

    pub fn set(&mut self, translator: LyricsTranslator, key: String) {
        match translator {
            LyricsTranslator::DeepL => self.deepl = key,
            LyricsTranslator::Google => self.google = key,
        }
    }

    /// Uses `key` from now on; returns the one it takes the place of.
    pub fn replace(&mut self, translator: LyricsTranslator, key: String) -> String {
        let before = self.get(translator).to_owned();
        self.set(translator, key);
        before
    }

    pub fn valid(&self) -> bool {
        let fits = |key: &String| key.is_empty() || valid_key(key);
        (!self.deepl.is_empty() || !self.google.is_empty())
            && fits(&self.deepl)
            && fits(&self.google)
    }
}

/// Whether `key` could be one: printable, and no longer than keys are.
pub fn valid_key(key: &str) -> bool {
    (16..=200).contains(&key.len()) && key.bytes().all(|byte| byte.is_ascii_graphic())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failure {
    NoKey,
    /// The service does not know the key, or it may not translate.
    KeyRefused,
    /// The account's allowance is used up.
    Quota,
    /// The service cannot translate into the chosen language.
    Language,
    Unavailable,
}

/// A language to read lyrics in. The names are the languages' own, so a
/// listener finds theirs whatever the app is in.
pub struct Language {
    pub tag: &'static str,
    pub name: &'static str,
    deepl: Option<&'static str>,
    google: &'static str,
}

const fn language(
    tag: &'static str,
    name: &'static str,
    deepl: Option<&'static str>,
    google: &'static str,
) -> Language {
    Language {
        tag,
        name,
        deepl,
        google,
    }
}

pub const LANGUAGES: [Language; 33] = [
    language("ar", "العربية", Some("AR"), "ar"),
    language("bg", "Български", Some("BG"), "bg"),
    language("cs", "Čeština", Some("CS"), "cs"),
    language("da", "Dansk", Some("DA"), "da"),
    language("de-DE", "Deutsch", Some("DE"), "de"),
    language("el", "Ελληνικά", Some("EL"), "el"),
    language("en", "English", Some("EN-US"), "en"),
    language("es", "Español", Some("ES"), "es"),
    language("et", "Eesti", Some("ET"), "et"),
    language("fi", "Suomi", Some("FI"), "fi"),
    language("fr", "Français", Some("FR"), "fr"),
    language("he", "עברית", Some("HE"), "he"),
    language("hi", "हिन्दी", None, "hi"),
    language("hu", "Magyar", Some("HU"), "hu"),
    language("id", "Bahasa Indonesia", Some("ID"), "id"),
    language("it", "Italiano", Some("IT"), "it"),
    language("ja", "日本語", Some("JA"), "ja"),
    language("ko", "한국어", Some("KO"), "ko"),
    language("lt", "Lietuvių", Some("LT"), "lt"),
    language("lv", "Latviešu", Some("LV"), "lv"),
    language("nb", "Norsk bokmål", Some("NB"), "no"),
    language("nl", "Nederlands", Some("NL"), "nl"),
    language("pl", "Polski", Some("PL"), "pl"),
    language("pt-BR", "Português (Brasil)", Some("PT-BR"), "pt"),
    language("pt-PT", "Português (Portugal)", Some("PT-PT"), "pt-PT"),
    language("ro", "Română", Some("RO"), "ro"),
    language("ru", "Русский", Some("RU"), "ru"),
    language("sk", "Slovenčina", Some("SK"), "sk"),
    language("sv", "Svenska", Some("SV"), "sv"),
    language("tr", "Türkçe", Some("TR"), "tr"),
    language("uk", "Українська", Some("UK"), "uk"),
    language("zh-Hans", "简体中文", Some("ZH-HANS"), "zh-CN"),
    language("zh-Hant", "繁體中文", Some("ZH-HANT"), "zh-TW"),
];

/// The language `tag` names, or English for one that is not offered.
pub fn target(tag: &str) -> &'static Language {
    let find = |tag: &str| LANGUAGES.iter().find(|language| language.tag == tag);
    find(tag).or_else(|| find("en")).expect("English is listed")
}

/// The lines of `lyrics` to translate, each once, in order. Marks without a
/// letter in them, such as a lone note, are left out.
pub fn lines(lyrics: &Lyrics) -> Vec<String> {
    let mut seen = std::collections::HashSet::new();
    lyrics
        .lines
        .iter()
        .map(|line| line.text.trim())
        .filter(|text| text.chars().any(char::is_alphabetic))
        .filter(|text| seen.insert(*text))
        .map(str::to_owned)
        .collect()
}

/// `lyrics` with `found` under its lines, or in place of them. In place, a
/// line has the time of the whole line only: the translation's words are
/// not the ones that were timed. A line without an answer stays as it is,
/// with the translation its source gave it, if any.
pub fn apply(lyrics: &Lyrics, found: &Translations, replace: bool) -> Lyrics {
    let mut lyrics = lyrics.clone();
    for line in &mut lyrics.lines {
        let Some(translation) = found.get(line.text.trim()) else {
            continue;
        };
        if replace {
            line.text.clone_from(translation);
            line.syllables.clear();
            line.background.clear();
            line.transliterated = None;
            line.translated = None;
        } else {
            line.translated = Some(translation.clone());
        }
    }
    lyrics
}

/// Translates `lines`, from the cache when they were translated before.
pub async fn translate(
    http: &reqwest::Client,
    cache_dir: &Path,
    translator: LyricsTranslator,
    key: &str,
    lines: &[String],
    target: &Language,
) -> Result<Translations, Failure> {
    let path = cache_dir.join(format!("{}.json", cache_key(translator, lines, target)));
    let cached = path.clone();
    let cached = tokio::task::spawn_blocking(move || {
        let bytes = std::fs::read(cached).ok()?;
        serde_json::from_slice::<Saved>(&bytes).ok()
    });
    if let Ok(Some(saved)) = cached.await {
        return Ok(saved.translations);
    }
    if key.is_empty() {
        return Err(Failure::NoKey);
    }
    let base = match translator {
        LyricsTranslator::DeepL if key.ends_with(":fx") => DEEPL_FREE,
        LyricsTranslator::DeepL => DEEPL,
        LyricsTranslator::Google => GOOGLE,
    };
    let translations = ask(http, base, translator, key, lines, target).await?;
    let saved = Saved {
        translations: translations.clone(),
    };
    let _ = tokio::task::spawn_blocking(move || {
        let bytes = serde_json::to_vec(&saved)?;
        if let Some(folder) = path.parent() {
            std::fs::create_dir_all(folder)?;
        }
        fastframe_file::write_private(&path, bytes)
    })
    .await
    .map(|result| result.inspect_err(|error| log::debug!("translation not cached: {error}")));
    Ok(translations)
}

#[derive(Serialize, Deserialize)]
struct Saved {
    translations: Translations,
}

fn cache_key(translator: LyricsTranslator, lines: &[String], target: &Language) -> String {
    let mut hash = Sha256::new();
    for line in lines {
        hash.update(line.as_bytes());
        hash.update(b"\n");
    }
    format!(
        "translation-{}-{}-{:x}",
        match translator {
            LyricsTranslator::DeepL => "deepl",
            LyricsTranslator::Google => "google",
        },
        target.tag,
        hash.finalize()
    )
}

/// `lines` in groups both services take.
fn batches(lines: &[String]) -> Vec<&[String]> {
    let mut batches = Vec::new();
    let (mut start, mut bytes) = (0, 0);
    for (index, line) in lines.iter().enumerate() {
        if index > start && (index - start == BATCH_LINES || bytes + line.len() > BATCH_BYTES) {
            batches.push(&lines[start..index]);
            (start, bytes) = (index, 0);
        }
        bytes += line.len();
    }
    if start < lines.len() {
        batches.push(&lines[start..]);
    }
    batches
}

async fn ask(
    http: &reqwest::Client,
    base: &str,
    translator: LyricsTranslator,
    key: &str,
    lines: &[String],
    target: &Language,
) -> Result<Translations, Failure> {
    let mut found = Translations::new();
    // The whole song is each request's context, which DeepL reads for
    // meaning and does not count.
    let context = lines.join("\n");
    for batch in batches(lines) {
        let request = match translator {
            LyricsTranslator::DeepL => http
                .post(format!("{base}/v2/translate"))
                .header("Authorization", format!("DeepL-Auth-Key {key}"))
                .json(&json!({
                    "text": batch,
                    "target_lang": target.deepl.ok_or(Failure::Language)?,
                    "context": context,
                    "split_sentences": "0",
                })),
            LyricsTranslator::Google => http
                .post(format!("{base}/language/translate/v2"))
                .header("X-goog-api-key", key)
                .json(&json!({ "q": batch, "target": target.google, "format": "text" })),
        };
        let response = request.timeout(TIMEOUT).send().await.map_err(|error| {
            log::warn!("translating failed: {}", error.without_url());
            Failure::Unavailable
        })?;
        let status = response.status().as_u16();
        let body: Value = response.json().await.unwrap_or_default();
        if status != 200 {
            log::warn!("translating failed: HTTP {status}");
            return Err(refusal(translator, status, &body));
        }
        let answers = match translator {
            LyricsTranslator::DeepL => body.pointer("/translations"),
            LyricsTranslator::Google => body.pointer("/data/translations"),
        }
        .and_then(Value::as_array)
        // An answer of another length cannot say which line it is for.
        .filter(|answers| answers.len() == batch.len())
        .ok_or(Failure::Unavailable)?;
        for (line, answer) in batch.iter().zip(answers) {
            if let Some(text) = meaning(translator, line, answer, target) {
                found.insert(line.clone(), text);
            }
        }
    }
    Ok(found)
}

fn refusal(translator: LyricsTranslator, status: u16, body: &Value) -> Failure {
    match (translator, status) {
        (LyricsTranslator::DeepL, 456) => Failure::Quota,
        (LyricsTranslator::DeepL, 401 | 403) => Failure::KeyRefused,
        (LyricsTranslator::Google, 401) => Failure::KeyRefused,
        // Google says why only in words and a reason.
        (LyricsTranslator::Google, 400 | 403) => {
            let said = body.to_string();
            if said.contains("LimitExceeded") || said.contains("RATE_LIMIT") {
                Failure::Quota
            } else {
                Failure::KeyRefused
            }
        }
        _ => Failure::Unavailable,
    }
}

/// `answer`'s text, unless the line was in the chosen language already or
/// came back as it went out.
fn meaning(
    translator: LyricsTranslator,
    line: &str,
    answer: &Value,
    target: &Language,
) -> Option<String> {
    let (text, from) = match translator {
        LyricsTranslator::DeepL => ("text", "detected_source_language"),
        LyricsTranslator::Google => ("translatedText", "detectedSourceLanguage"),
    };
    let text = answer.get(text)?.as_str()?.trim();
    let from = answer.get(from).and_then(Value::as_str).unwrap_or_default();
    let base = |tag: &str| {
        let tag = tag
            .split('-')
            .next()
            .unwrap_or_default()
            .to_ascii_lowercase();
        if tag == "no" { "nb".to_owned() } else { tag }
    };
    let words = |text: &str| -> String {
        text.chars()
            .filter(|letter| letter.is_alphanumeric())
            .flat_map(char::to_lowercase)
            .collect()
    };
    // Simplified and traditional Chinese are worth translating between.
    let same_language = base(from) == base(target.tag) && base(target.tag) != "zh";
    (!text.is_empty() && !same_language && words(text) != words(line)).then(|| text.to_owned())
}

#[cfg(test)]
mod tests {
    use super::super::remote::tests::answering;
    use super::super::{Line, Syllable};
    use super::*;

    fn owned(lines: &[&str]) -> Vec<String> {
        lines.iter().map(|line| (*line).to_owned()).collect()
    }

    #[test]
    fn each_different_line_goes_once() {
        let lyrics = Lyrics {
            lines: ["Hola", "♪", "", " Hola ", "Adiós"]
                .map(|text| Line::new(None, text))
                .into(),
            ..Lyrics::default()
        };
        assert_eq!(lines(&lyrics), owned(&["Hola", "Adiós"]));
        let many: Vec<String> = (0..120).map(|index| format!("line {index}")).collect();
        let sizes: Vec<usize> = batches(&many).iter().map(|batch| batch.len()).collect();
        assert_eq!(sizes, [50, 50, 20]);
        let long = vec!["x".repeat(BATCH_BYTES - 1); 2];
        assert_eq!(batches(&long).len(), 2);
        assert!(batches(&[]).is_empty());
    }

    #[test]
    fn a_translation_goes_under_its_line_or_in_its_place() {
        let mut sung = Line::new(Some(1000), "Hola");
        sung.syllables = vec![Syllable {
            at_ms: 1000,
            text: "Hola".into(),
            ..Syllable::default()
        }];
        let lyrics = Lyrics {
            lines: vec![sung, Line::new(Some(2000), "Hello")],
            synced: true,
            ..Lyrics::default()
        };
        let found = Translations::from([("Hola".to_owned(), "Hello".to_owned())]);
        let under = apply(&lyrics, &found, false);
        assert_eq!(under.lines[0].translated.as_deref(), Some("Hello"));
        assert!(under.word_synced(), "the words keep their timing");
        let instead = apply(&lyrics, &found, true);
        assert_eq!(instead.lines[0].text, "Hello");
        assert_eq!(instead.lines[0].at_ms, Some(1000));
        assert!(!instead.word_synced() && instead.lines[0].translated.is_none());
        assert_eq!(under.lines[1], lyrics.lines[1], "no answer, no change");
    }

    #[tokio::test]
    async fn deepl_answers_are_matched_and_same_language_lines_left_alone() {
        let body = json!({"translations": [
            {"detected_source_language": "ES", "text": "Hello"},
            {"detected_source_language": "EN", "text": "Baby"},
            {"detected_source_language": "ES", "text": "la la la"},
        ]});
        let (base, asked) = answering("200 OK", body.to_string()).await;
        let found = ask(
            &reqwest::Client::new(),
            &base,
            LyricsTranslator::DeepL,
            "key",
            &owned(&["Hola", "Baby", "La la la!"]),
            target("en"),
        )
        .await
        .unwrap();
        assert_eq!(asked.await.unwrap(), "/v2/translate");
        assert_eq!(
            found,
            Translations::from([("Hola".to_owned(), "Hello".to_owned())])
        );
    }

    #[tokio::test]
    async fn refusals_say_what_to_do_about_them() {
        let http = reqwest::Client::new();
        for (translator, status, body, failure) in [
            (
                LyricsTranslator::DeepL,
                "403 Forbidden",
                "{}",
                Failure::KeyRefused,
            ),
            (LyricsTranslator::DeepL, "456 Quota", "{}", Failure::Quota),
            (
                LyricsTranslator::DeepL,
                "503 Busy",
                "",
                Failure::Unavailable,
            ),
            (
                LyricsTranslator::Google,
                "400 Bad Request",
                r#"{"error":{"message":"API key not valid."}}"#,
                Failure::KeyRefused,
            ),
            (
                LyricsTranslator::Google,
                "403 Forbidden",
                r#"{"error":{"errors":[{"reason":"dailyLimitExceeded"}]}}"#,
                Failure::Quota,
            ),
            // One answer for two lines.
            (
                LyricsTranslator::Google,
                "200 OK",
                r#"{"data":{"translations":[{"translatedText":"a"}]}}"#,
                Failure::Unavailable,
            ),
        ] {
            let (base, _asked) = answering(status, body.into()).await;
            let answer = ask(
                &http,
                &base,
                translator,
                "key",
                &owned(&["uno", "dos"]),
                target("en"),
            )
            .await;
            assert_eq!(answer.err(), Some(failure), "{translator:?} {status}");
        }
        assert_eq!(
            ask(
                &http,
                "http://127.0.0.1:9",
                LyricsTranslator::DeepL,
                "key",
                &owned(&["uno"]),
                target("hi"),
            )
            .await
            .err(),
            Some(Failure::Language)
        );
    }

    #[test]
    fn every_app_language_can_be_translated_into() {
        use clap::ValueEnum;
        for locale in crate::i18n::Locale::value_variants() {
            assert_eq!(target(locale.tag()).tag, locale.tag());
        }
        assert_eq!(target("tlh").tag, "en");
    }

    #[test]
    fn a_key_is_checked_before_it_is_sent_anywhere() {
        assert!(valid_key("0123456789abcdef:fx"));
        for bad in ["", "short", "has a space in the key", "ключ-ключ-ключ-ключ"] {
            assert!(!valid_key(bad), "{bad:?}");
        }
        assert!(!Keys::default().valid());
        let mut keys = Keys::default();
        assert_eq!(keys.replace(LyricsTranslator::DeepL, "first".into()), "");
        let before = keys.replace(LyricsTranslator::DeepL, "slip".into());
        assert_eq!(
            (before.as_str(), keys.get(LyricsTranslator::DeepL)),
            ("first", "slip")
        );
    }
}
