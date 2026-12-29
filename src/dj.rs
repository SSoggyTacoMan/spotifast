//! Spotify DJ X detection helpers.
//!
//! This module is pure detection logic shared by every surface that needs to
//! know about DJ sessions. It deliberately separates two questions:
//!
//! - **Whole-session context** ([`is_dj_context`]): the player is inside a DJ X
//!   session. This can be established by the Connect/engine lexicon metadata
//!   or lexicon URL, or by the exact set of DJ playlist context URIs. The
//!   canonical context stays on the DJ playlist URI throughout the session, so
//!   ordinary DJ-set songs in that context are also part of the session.
//! - **Per-segment narration** ([`is_narration_segment`]): the current item is
//!   a DJ voice segment rather than a song. Narration markers (`provider`,
//!   seeking restrictions, `is_narration`) are segment signals, while an
//!   `unknown` item type is only meaningful together with a whole-session DJ
//!   context signal.
//!
//! A song in a DJ session carries `narration.intro.*`, `narration.outro.*` and
//! `narration.jump.*` SSML metadata for the voice clips that surround it. Those
//! keys describe upcoming or previous narration; they do not mean the song is
//! currently a narration segment, and this module never treats their presence
//! as such.

use std::collections::HashMap;

/// Playlist URI of the canonical Spotify DJ X context.
pub const DJ_CONTEXT_URI: &str = "spotify:playlist:37i9dQZF1EYkqdzj48dyYq";

/// Exact playlist URIs observed for Spotify DJ X contexts.
///
/// This is the canonical URI plus the twelve research URIs decompiled from
/// Spotify's Android app. Matching is by exact string, never by prefix:
/// `spotify:playlist:37i9dQZF1EYkqdzj48dyYp` (Today's Feed) differs by one
/// character and is a different context.
pub const DJ_CONTEXT_URIS: [&str; 13] = [
    DJ_CONTEXT_URI,
    "spotify:playlist:37i9dQZF1EYkqdzj8OSOas",
    "spotify:playlist:37i9dQZF1EYkqdzjdvy3mw",
    "spotify:playlist:37i9dQZF1EYkqdzjicdiyA",
    "spotify:playlist:37i9dQZF1EYkqdzjmSSxKE",
    "spotify:playlist:37i9dQZF1EYkqdzjrzxMWI",
    "spotify:playlist:37i9dQZF1EYkqdzjwgd28M",
    "spotify:playlist:37i9dQZF1EYkqdzjAWShkQ",
    "spotify:playlist:37i9dQZF1EYkqdzjFDxwwU",
    "spotify:playlist:37i9dQZF1EYkqdzjKkcLIY",
    "spotify:playlist:37i9dQZF1EYkqdzjP0S0V2",
    "spotify:playlist:37i9dQZF1EYkqdzjTHxg76",
    "spotify:playlist:37i9dQZF1EYkqdzjYocvja",
];

/// Metadata key whose value `"your_dj"` marks a DJ X context.
pub const LEXICON_SET_TYPE_KEY: &str = "lexicon_set_type";

/// Metadata key holding the session-scoped lexicon context URL.
pub const LEXICON_CONTEXT_URL_KEY: &str = "lexicon_context_url";

const YOUR_DJ: &str = "your_dj";
const LEXICON_SESSION_PROVIDER_PREFIX: &str = "hm://lexicon-session-provider/";

/// Returns whether `uri` is exactly one of the known DJ X context playlist URIs.
///
/// Surrounding whitespace is ignored, but matching is otherwise exact and
/// case-sensitive. No prefix or substring match is performed.
pub fn is_dj_context_uri(uri: &str) -> bool {
    let uri = uri.trim();
    DJ_CONTEXT_URIS.contains(&uri)
}

/// Whether the playlist `id` is one of the DJ's.
pub fn is_dj_playlist(id: &str) -> bool {
    is_dj_context_uri(&format!("spotify:playlist:{id}"))
}

/// Returns whether `url` is a non-empty lexicon session provider URL.
///
/// Only URLs under the `hm://lexicon-session-provider/` authority are accepted;
/// other `hm://` hosts and the bare prefix without a session path are rejected.
pub fn is_dj_lexicon_url(url: &str) -> bool {
    let url = url.trim();
    url.strip_prefix(LEXICON_SESSION_PROVIDER_PREFIX)
        .is_some_and(|rest| !rest.is_empty())
}

/// Returns whether the current playback context is a DJ X session.
///
/// Any of the following whole-session signals is sufficient:
/// - the context URI is exactly in [`DJ_CONTEXT_URIS`];
/// - context metadata `lexicon_set_type` equals `"your_dj"`;
/// - context metadata `lexicon_context_url` is non-empty;
/// - `url` is a lexicon session provider URL ([`is_dj_lexicon_url`]).
///
/// `context_description == "DJ"` is intentionally ignored: an ordinary
/// playlist or user-created context can be named `DJ` without being a DJ X
/// session.
pub fn is_dj_context(uri: &str, url: &str, metadata: &HashMap<String, String>) -> bool {
    if is_dj_context_uri(uri) || is_dj_lexicon_url(url) {
        return true;
    }
    if metadata
        .get(LEXICON_SET_TYPE_KEY)
        .is_some_and(|value| value.trim() == YOUR_DJ)
    {
        return true;
    }
    metadata
        .get(LEXICON_CONTEXT_URL_KEY)
        .is_some_and(|value| !value.trim().is_empty())
}

/// Returns whether the current item is a DJ narration (voice) segment.
///
/// `dj_context` must come from [`is_dj_context`] for the surrounding session;
/// it is only consulted for the `unknown` item type case. Any of these
/// per-segment signals marks narration:
/// - `provider` starts with `"narration"`;
/// - any entry in `disallow_seeking_reasons` contains `"narration"`;
/// - `is_narration_metadata` is `Some("true")` (surrounding whitespace ignored);
/// - `item_type` is `Some("unknown")` while `dj_context` is true.
///
/// `unknown` outside a DJ context is not narration. Unrelated unknown or stale
/// items are left alone. This function takes only the item's explicit signals;
/// `narration.intro.ssml` and similar metadata on an ordinary DJ-set song are
/// not signals and must never be passed here as speaking-now.
pub fn is_narration_segment(
    dj_context: bool,
    provider: Option<&str>,
    disallow_seeking_reasons: &[String],
    is_narration_metadata: Option<&str>,
    item_type: Option<&str>,
) -> bool {
    if provider.is_some_and(|value| value.trim().starts_with("narration")) {
        return true;
    }
    if disallow_seeking_reasons
        .iter()
        .any(|reason| reason.contains("narration"))
    {
        return true;
    }
    if is_narration_metadata.is_some_and(|value| value.trim() == "true") {
        return true;
    }
    dj_context && item_type.is_some_and(|value| value.trim() == "unknown")
}

/// What one playback snapshot says about Spotify DJ: whether the player is
/// in a DJ session, and whether the DJ is speaking right now. Speaking
/// implies a session.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DjState {
    /// The context is a DJ X session ([`is_dj_context`]).
    pub session: bool,
    /// The current item is a narration segment ([`is_narration_segment`]).
    pub speaking: bool,
}

/// One snapshot's signals, as a Connect cluster or the Web API gives them.
/// Any may be missing; missing signals count as absent.
#[derive(Clone, Copy, Debug, Default)]
pub struct Signals<'a> {
    pub context_uri: &'a str,
    pub context_url: &'a str,
    pub context_metadata: Option<&'a HashMap<String, String>>,
    pub provider: Option<&'a str>,
    pub disallow_seeking_reasons: &'a [String],
    pub is_narration_metadata: Option<&'a str>,
    pub item_type: Option<&'a str>,
}

impl DjState {
    /// Reads `signals`. A narration segment outside any session signal still
    /// counts as a session: a voice clip is only ever played by the DJ.
    pub fn of(signals: &Signals<'_>) -> Self {
        let empty = HashMap::new();
        let session = is_dj_context(
            signals.context_uri,
            signals.context_url,
            signals.context_metadata.unwrap_or(&empty),
        );
        let speaking = is_narration_segment(
            session,
            signals.provider,
            signals.disallow_seeking_reasons,
            signals.is_narration_metadata,
            signals.item_type,
        );
        Self {
            session: session || speaking,
            speaking,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn metadata(entries: &[(&str, &str)]) -> HashMap<String, String> {
        entries
            .iter()
            .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
            .collect()
    }

    const RESEARCH_DJ_URIS: [&str; 12] = [
        "spotify:playlist:37i9dQZF1EYkqdzj8OSOas",
        "spotify:playlist:37i9dQZF1EYkqdzjdvy3mw",
        "spotify:playlist:37i9dQZF1EYkqdzjicdiyA",
        "spotify:playlist:37i9dQZF1EYkqdzjmSSxKE",
        "spotify:playlist:37i9dQZF1EYkqdzjrzxMWI",
        "spotify:playlist:37i9dQZF1EYkqdzjwgd28M",
        "spotify:playlist:37i9dQZF1EYkqdzjAWShkQ",
        "spotify:playlist:37i9dQZF1EYkqdzjFDxwwU",
        "spotify:playlist:37i9dQZF1EYkqdzjKkcLIY",
        "spotify:playlist:37i9dQZF1EYkqdzjP0S0V2",
        "spotify:playlist:37i9dQZF1EYkqdzjTHxg76",
        "spotify:playlist:37i9dQZF1EYkqdzjYocvja",
    ];

    #[test]
    fn canonical_dj_uri_is_exact_match_only() {
        assert_eq!(DJ_CONTEXT_URI, "spotify:playlist:37i9dQZF1EYkqdzj48dyYq");
        assert!(is_dj_context_uri(DJ_CONTEXT_URI));
        assert!(!is_dj_context_uri(&DJ_CONTEXT_URI.to_uppercase()));
        assert!(!is_dj_context_uri("spotify:playlist:37i9dQZF1EYkqdzj48dy"));
        assert!(!is_dj_context_uri(
            "spotify:playlist:37i9dQZF1EYkqdzj48dyYq:extra"
        ));
    }

    #[test]
    fn all_research_dj_uris_are_accepted() {
        for uri in RESEARCH_DJ_URIS {
            assert!(is_dj_context_uri(uri), "{uri} should be accepted");
            assert!(DJ_CONTEXT_URIS.contains(&uri));
        }
        let unique: std::collections::HashSet<_> = DJ_CONTEXT_URIS.iter().collect();
        assert_eq!(
            unique.len(),
            DJ_CONTEXT_URIS.len(),
            "DJ context URIs must be unique"
        );
    }

    #[test]
    fn todays_feed_uri_is_rejected() {
        assert!(!is_dj_context_uri(
            "spotify:playlist:37i9dQZF1EYkqdzj48dyYp"
        ));
        assert!(!is_dj_context(
            "spotify:playlist:37i9dQZF1EYkqdzj48dyYp",
            "",
            &HashMap::new()
        ));
    }

    #[test]
    fn user_playlist_named_dj_is_not_a_dj_context() {
        let entries = metadata(&[
            ("context_description", "DJ"),
            ("name", "DJ Mix"),
            ("title", "DJ"),
        ]);
        assert!(!is_dj_context(
            "spotify:playlist:user:djmix123",
            "",
            &entries
        ));
        // context_description "DJ" alone is never sufficient.
        assert!(!is_dj_context(
            "",
            "",
            &metadata(&[("context_description", "DJ")])
        ));
    }

    #[test]
    fn lexicon_metadata_and_url_mark_dj_context() {
        let set_type = metadata(&[("lexicon_set_type", "your_dj")]);
        assert!(is_dj_context("", "", &set_type));
        assert!(!is_dj_context(
            "",
            "",
            &metadata(&[("lexicon_set_type", "other")])
        ));
        assert!(!is_dj_context(
            "",
            "",
            &metadata(&[("lexicon_set_type", "YOUR_DJ")])
        ));

        let context_url = metadata(&[("lexicon_context_url", "hm://something/else")]);
        assert!(is_dj_context("", "", &context_url));
        assert!(!is_dj_context(
            "",
            "",
            &metadata(&[("lexicon_context_url", "   ")])
        ));

        assert!(is_dj_context(
            "",
            "hm://lexicon-session-provider/session/abc",
            &HashMap::new()
        ));
        assert!(is_dj_context(
            "",
            "  hm://lexicon-session-provider/session/abc  ",
            &HashMap::new()
        ));
        assert!(!is_dj_context(
            "",
            "hm://lexicon-session-provider/",
            &HashMap::new()
        ));
    }

    #[test]
    fn other_hm_urls_are_rejected() {
        assert!(is_dj_lexicon_url("hm://lexicon-session-provider/abc"));
        assert!(!is_dj_lexicon_url(
            "hm://lexicon-session-provider-other/abc"
        ));
        assert!(!is_dj_lexicon_url("hm://lexicon-something/abc"));
        assert!(!is_dj_lexicon_url("https://lexicon-session-provider/abc"));
        assert!(!is_dj_lexicon_url("hm://lexicon-session-provider"));
        assert!(!is_dj_lexicon_url("hm://lexicon-session-provider/ "));
        assert!(!is_dj_lexicon_url(""));
        for url in [
            "hm://lexicon-session-provider-other/abc",
            "hm://lexicon-something/abc",
            "https://lexicon-session-provider/abc",
            "hm://lexicon-session-provider",
        ] {
            assert!(
                !is_dj_context("", url, &HashMap::new()),
                "unexpected DJ context for {url}"
            );
        }
    }

    #[test]
    fn narration_provider_marks_segment() {
        assert!(is_narration_segment(
            false,
            Some("narration"),
            &[],
            None,
            None
        ));
        assert!(is_narration_segment(
            false,
            Some("narration.intro"),
            &[],
            None,
            None
        ));
        assert!(is_narration_segment(
            false,
            Some("  narration.outro  "),
            &[],
            None,
            None
        ));
        assert!(!is_narration_segment(
            false,
            Some("Narration"),
            &[],
            None,
            None
        ));
        assert!(!is_narration_segment(
            false,
            Some("context"),
            &[],
            None,
            None
        ));
    }

    #[test]
    fn narration_seeking_restriction_marks_segment() {
        let reasons = vec!["seek_disabled".to_owned(), "narration".to_owned()];
        assert!(is_narration_segment(false, None, &reasons, None, None));
        let prefixed = vec!["dj_narration_active".to_owned()];
        assert!(is_narration_segment(false, None, &prefixed, None, None));
        let unrelated = vec!["seek_disabled".to_owned(), "advertisement".to_owned()];
        assert!(!is_narration_segment(false, None, &unrelated, None, None));
        assert!(!is_narration_segment(false, None, &[], None, None));
    }

    #[test]
    fn is_narration_metadata_marks_segment() {
        assert!(is_narration_segment(false, None, &[], Some("true"), None));
        assert!(is_narration_segment(false, None, &[], Some(" true "), None));
        assert!(!is_narration_segment(false, None, &[], Some("false"), None));
        assert!(!is_narration_segment(false, None, &[], Some("TRUE"), None));
        assert!(!is_narration_segment(false, None, &[], Some(""), None));
    }

    #[test]
    fn unknown_item_type_is_narration_only_within_dj_context() {
        assert!(is_narration_segment(true, None, &[], None, Some("unknown")));
        assert!(!is_narration_segment(
            false,
            None,
            &[],
            None,
            Some("unknown")
        ));
        assert!(!is_narration_segment(true, None, &[], None, Some("track")));
        assert!(!is_narration_segment(true, None, &[], None, None));
    }

    #[test]
    fn normal_song_with_narration_ssml_metadata_is_not_narration_now() {
        // A DJ-set song carries narration scripts for its intro/outro/jump
        // clips in track metadata. These keys describe future or past speech,
        // not the current item, so the normal song stays a normal track.
        let song_metadata = metadata(&[
            ("narration.intro.ssml", "<speak>Up next...</speak>"),
            ("narration.jump.ssml", "<speak>Jumping...</speak>"),
            ("narration.outro.ssml", "<speak>That was...</speak>"),
            ("is_narration", "false"),
        ]);
        let dj = is_dj_context(DJ_CONTEXT_URI, "", &song_metadata);
        assert!(dj);
        assert!(!is_narration_segment(
            dj,
            Some("context"),
            &[],
            song_metadata.get("is_narration").map(String::as_str),
            Some("track")
        ));
    }

    #[test]
    fn empty_and_whitespace_inputs_are_safe() {
        let blank_metadata = metadata(&[
            ("lexicon_set_type", " "),
            ("lexicon_context_url", "\t\n"),
            ("is_narration", " "),
        ]);
        assert!(!is_dj_context_uri(""));
        assert!(!is_dj_context_uri("   "));
        assert!(!is_dj_lexicon_url(""));
        assert!(!is_dj_lexicon_url("   "));
        assert!(!is_dj_context("", "", &HashMap::new()));
        assert!(!is_dj_context("  ", "  ", &blank_metadata));
        assert!(!is_narration_segment(
            false,
            Some("   "),
            &[String::new()],
            Some("   "),
            Some("   ")
        ));
        // Surrounding whitespace on exact DJ signals is tolerated.
        assert!(is_dj_context_uri(
            "  spotify:playlist:37i9dQZF1EYkqdzj48dyYq  "
        ));
        assert!(is_dj_context(
            "",
            "",
            &metadata(&[("lexicon_set_type", " your_dj ")])
        ));
    }

    #[test]
    fn a_snapshot_reads_session_and_speech_together() {
        let none = Signals::default();
        assert_eq!(DjState::of(&none), DjState::default());

        let song = Signals {
            context_uri: DJ_CONTEXT_URI,
            provider: Some("context"),
            ..Signals::default()
        };
        assert_eq!(
            DjState::of(&song),
            DjState {
                session: true,
                speaking: false
            }
        );

        let reasons = vec!["narration".to_owned()];
        let voice = Signals {
            disallow_seeking_reasons: &reasons,
            ..song
        };
        assert_eq!(
            DjState::of(&voice),
            DjState {
                session: true,
                speaking: true
            }
        );

        // A narration provider alone is a voice clip, so a DJ session.
        let clip = Signals {
            provider: Some("narration"),
            ..Signals::default()
        };
        assert_eq!(
            DjState::of(&clip),
            DjState {
                session: true,
                speaking: true
            }
        );

        // An unknown item is speech only inside a DJ session.
        let unknown = Signals {
            item_type: Some("unknown"),
            ..Signals::default()
        };
        assert_eq!(DjState::of(&unknown), DjState::default());
        let unknown_in_dj = Signals {
            item_type: Some("unknown"),
            ..song
        };
        assert!(DjState::of(&unknown_in_dj).speaking);

        // A playlist named DJ, or one URI off, is not the DJ.
        let mut metadata = HashMap::new();
        metadata.insert("context_description".to_owned(), "DJ".to_owned());
        let lookalike = Signals {
            context_uri: "spotify:playlist:37i9dQZF1EYkqdzj48dyYp",
            context_metadata: Some(&metadata),
            ..Signals::default()
        };
        assert_eq!(DjState::of(&lookalike), DjState::default());
    }
}
