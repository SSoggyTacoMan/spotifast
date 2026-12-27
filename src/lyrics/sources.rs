//! The lyrics sources a lookup asks, as the lyrics settings' Sources page
//! lists them: their order, which are on, and which sync types count from
//! each, like Spicy Lyrics' source manager. A local file's own lyrics are
//! not listed: they always come first.

use std::collections::BTreeMap;

use crate::settings::{LyricsSyncKind, Settings};

/// One remote source of lyrics.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Source {
    Amll,
    Unison,
    LrcRed,
    BetterLyrics,
    NetEase,
    Lrcmux,
    Spotify,
    Lrclib,
}

impl Source {
    /// Every source, in the order a lookup asked them before the order could
    /// be chosen: the community catalogues, then Spotify, then LRCLIB.
    pub const ALL: [Self; 8] = [
        Self::Amll,
        Self::Unison,
        Self::LrcRed,
        Self::BetterLyrics,
        Self::NetEase,
        Self::Lrcmux,
        Self::Spotify,
        Self::Lrclib,
    ];

    /// The name saved in settings files. Never change one.
    pub fn id(self) -> &'static str {
        match self {
            Self::Amll => "amll",
            Self::Unison => "unison",
            Self::LrcRed => "lrc_red",
            Self::BetterLyrics => "better_lyrics",
            Self::NetEase => "netease",
            Self::Lrcmux => "lrcmux",
            Self::Spotify => "spotify",
            Self::Lrclib => "lrclib",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|source| source.id() == id)
    }

    /// The name shown in the Sources page. Proper names, not translated.
    pub fn name(self) -> &'static str {
        match self {
            Self::Amll => "AMLL TTML DB",
            Self::Unison => "Unison",
            Self::LrcRed => "lrc.red",
            Self::BetterLyrics => "Better Lyrics",
            Self::NetEase => "NetEase Cloud Music",
            Self::Lrcmux => "lrcmux",
            Self::Spotify => "Spotify",
            Self::Lrclib => "LRCLIB",
        }
    }

    /// The sync types its answers can have, finest first. The TTML
    /// catalogues and Unison also hand back plain, untimed documents.
    pub fn kinds(self) -> &'static [LyricsSyncKind] {
        use LyricsSyncKind::{Line, Unsynced, Word};
        match self {
            Self::Amll
            | Self::Unison
            | Self::LrcRed
            | Self::BetterLyrics
            | Self::NetEase
            | Self::Lrcmux => &[Word, Line, Unsynced],
            Self::Spotify | Self::Lrclib => &[Line, Unsynced],
        }
    }

    /// Whether an answer can be timed word by word. Sources that cannot are
    /// asked only when nothing better has been found.
    pub fn times_words(self) -> bool {
        self.kinds().contains(&LyricsSyncKind::Word)
    }
}

/// The sources a lookup asks and how their answers rank: one snapshot of
/// the settings, sent with each lookup.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourcePolicy {
    order: Vec<Source>,
    off: Vec<Source>,
    kinds_off: BTreeMap<Source, Vec<LyricsSyncKind>>,
}

impl Default for SourcePolicy {
    fn default() -> Self {
        Self::new(&[], &[], &BTreeMap::new())
    }
}

impl SourcePolicy {
    /// Reads saved choices. Unknown names are ignored, a name given twice
    /// counts once, and sources the order leaves out follow it in their
    /// default order, so a source added later lands at the end.
    pub fn new(
        order: &[String],
        off: &[String],
        kinds_off: &BTreeMap<String, Vec<LyricsSyncKind>>,
    ) -> Self {
        let mut ordered: Vec<Source> = Vec::with_capacity(Source::ALL.len());
        for source in order.iter().filter_map(|id| Source::from_id(id)) {
            if !ordered.contains(&source) {
                ordered.push(source);
            }
        }
        for source in Source::ALL {
            if !ordered.contains(&source) {
                ordered.push(source);
            }
        }
        let mut off: Vec<Source> = off.iter().filter_map(|id| Source::from_id(id)).collect();
        off.sort();
        off.dedup();
        let kinds_off = kinds_off
            .iter()
            .filter_map(|(id, kinds)| {
                let source = Source::from_id(id)?;
                let mut kinds: Vec<LyricsSyncKind> = kinds
                    .iter()
                    .copied()
                    .filter(|kind| source.kinds().contains(kind))
                    .collect();
                kinds.sort();
                kinds.dedup();
                (!kinds.is_empty()).then_some((source, kinds))
            })
            .collect();
        Self {
            order: ordered,
            off,
            kinds_off,
        }
    }

    pub fn from_settings(settings: &Settings) -> Self {
        Self::new(
            &settings.lyrics_source_order,
            &settings.lyrics_sources_off,
            &settings.lyrics_sync_types_off,
        )
    }

    /// Asks `source` alone, with every sync type it can give, as a song's
    /// own choice of source does.
    pub fn only(mut self, source: Source) -> Self {
        self.off = Source::ALL
            .into_iter()
            .filter(|&each| each != source)
            .collect();
        self.kinds_off.remove(&source);
        self
    }

    /// Every source in the user's order, on or not.
    pub fn order(&self) -> &[Source] {
        &self.order
    }

    pub fn is_on(&self, source: Source) -> bool {
        !self.off.contains(&source) && !self.kinds(source).is_empty()
    }

    /// The sources a lookup asks, in the user's order.
    pub fn asked(&self) -> impl Iterator<Item = Source> + '_ {
        self.order
            .iter()
            .copied()
            .filter(|&source| self.is_on(source))
    }

    /// Where `source` ranks among answers timed alike: lower wins. A local
    /// file's own lyrics rank 0, ahead of every source.
    pub fn rank(&self, source: Source) -> usize {
        1 + self
            .order
            .iter()
            .position(|&each| each == source)
            .unwrap_or(self.order.len())
    }

    /// The sync types still on for `source`, finest first.
    pub fn kinds(&self, source: Source) -> Vec<LyricsSyncKind> {
        let off = self.kinds_off.get(&source);
        source
            .kinds()
            .iter()
            .copied()
            .filter(|kind| off.is_none_or(|off| !off.contains(kind)))
            .collect()
    }

    /// Whether an answer from `source` timed as `kind` counts.
    pub fn counts(&self, source: Source, kind: LyricsSyncKind) -> bool {
        !self.off.contains(&source) && self.kinds(source).contains(&kind)
    }
}

/// The saved form of an order: the ids, first asked first.
pub fn order_ids(order: &[Source]) -> Vec<String> {
    order.iter().map(|source| source.id().to_owned()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use LyricsSyncKind::{Line, Unsynced, Word};

    fn ids(ids: &[&str]) -> Vec<String> {
        ids.iter().map(|id| (*id).to_owned()).collect()
    }

    /// Nothing chosen asks every source in the order lookups always used.
    #[test]
    fn the_default_policy_keeps_the_old_order() {
        let policy = SourcePolicy::default();
        assert_eq!(policy.order(), Source::ALL);
        assert_eq!(policy.asked().collect::<Vec<_>>(), Source::ALL);
        assert_eq!(policy.rank(Source::Amll), 1);
        assert_eq!(policy.rank(Source::Lrclib), 8);
        for source in Source::ALL {
            for &kind in source.kinds() {
                assert!(policy.counts(source, kind), "{source:?} {kind:?}");
            }
            assert_eq!(Source::from_id(source.id()), Some(source));
        }
        // A plain answer from any source still counts by default, as it did
        // before sync types could be chosen.
        for source in Source::ALL {
            assert!(policy.counts(source, Unsynced), "{source:?}");
        }
    }

    /// Unknown and repeated names are dropped and missing sources follow
    /// in their default order.
    #[test]
    fn a_saved_order_is_cleaned_up() {
        let policy = SourcePolicy::new(
            &ids(&["lrclib", "gone", "spotify", "lrclib"]),
            &ids(&["netease", "nope", "netease"]),
            &BTreeMap::new(),
        );
        assert_eq!(
            policy.order(),
            [
                Source::Lrclib,
                Source::Spotify,
                Source::Amll,
                Source::Unison,
                Source::LrcRed,
                Source::BetterLyrics,
                Source::NetEase,
                Source::Lrcmux,
            ]
        );
        assert!(!policy.is_on(Source::NetEase));
        assert_eq!(
            policy.asked().collect::<Vec<_>>(),
            [
                Source::Lrclib,
                Source::Spotify,
                Source::Amll,
                Source::Unison,
                Source::LrcRed,
                Source::BetterLyrics,
                Source::Lrcmux,
            ]
        );
        assert!(policy.rank(Source::Lrclib) < policy.rank(Source::Amll));
        assert_eq!(
            order_ids(policy.order()),
            ids(&[
                "lrclib",
                "spotify",
                "amll",
                "unison",
                "lrc_red",
                "better_lyrics",
                "netease",
                "lrcmux",
            ])
        );
    }

    /// A song's own source is asked alone, even one switched off.
    #[test]
    fn a_songs_own_source_is_asked_alone() {
        let policy = SourcePolicy::new(
            &[],
            &ids(&["lrclib"]),
            &BTreeMap::from([("lrclib".to_owned(), vec![Line])]),
        )
        .only(Source::Lrclib);
        assert_eq!(policy.asked().collect::<Vec<_>>(), [Source::Lrclib]);
        assert!(policy.counts(Source::Lrclib, Line));
        assert!(!policy.counts(Source::Amll, Word));
    }

    /// A sync type switched off never counts; one a source cannot give is
    /// ignored; a source with every type off is not asked.
    #[test]
    fn sync_types_switch_off_per_source() {
        let kinds_off = BTreeMap::from([
            ("amll".to_owned(), vec![Line, Unsynced]),
            ("lrclib".to_owned(), vec![Line, Unsynced]),
            ("unknown".to_owned(), vec![Word]),
        ]);
        let policy = SourcePolicy::new(&[], &[], &kinds_off);
        assert!(policy.counts(Source::Amll, Word));
        assert!(!policy.counts(Source::Amll, Line));
        assert_eq!(policy.kinds(Source::Amll), [Word]);
        assert!(!policy.is_on(Source::Lrclib), "nothing left to count");
        assert!(!policy.asked().any(|source| source == Source::Lrclib));
        assert!(policy.counts(Source::Spotify, Line));
    }
}
