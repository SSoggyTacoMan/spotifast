//! The lyrics as Spicy Lyrics Mobile draws them: lead lines, the background
//! vocals sung under them as lines of their own, and the interludes between,
//! with each held word split into timed letters.

use crate::lyrics::{Line, Lyrics};

/// What kind of lyrics these are; each draws differently.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Word by word.
    Syllable,
    /// A time per line.
    Line,
    /// No timing at all.
    Static,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Lead,
    Background,
    Interlude,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Letter {
    pub text: String,
    pub start: f64,
    pub end: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Word {
    pub text: String,
    pub start: f64,
    pub end: f64,
    /// No space between this word and the one before.
    pub glued: bool,
    /// Split into letters for the held-word emphasis.
    pub letters: Vec<Letter>,
}

impl Word {
    pub fn is_letter_group(&self) -> bool {
        !self.letters.is_empty()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct TLine {
    pub words: Vec<Word>,
    pub start: f64,
    pub end: f64,
    pub role: Role,
    /// The lead line and its background vocals share one.
    pub group: usize,
    pub opposite: bool,
    /// A line-timed line in word-synced lyrics.
    pub line_timed: bool,
    /// The plain text of the line, for line-synced and static lyrics.
    pub text: String,
    /// Romanisation, translation, shown under the line.
    pub notes: Vec<String>,
}

impl TLine {
    pub fn is_background(&self) -> bool {
        self.role == Role::Background
    }
    pub fn is_interlude(&self) -> bool {
        self.role == Role::Interlude
    }
    pub fn duration(&self) -> f64 {
        self.end - self.start
    }
}

pub const NORMAL_INTERLUDE_MS: f64 = 3_000.0;
pub const MINIMAL_INTERLUDE_MS: f64 = 5_000.0;
/// Interlude dots collapse this long before their line ends.
pub const PRE_HIDDEN_DOT_LINE_MS: f64 = 500.0;
/// Spring splits a word held this long into letters.
const LETTER_THRESHOLD_MS: f64 = 1_000.0;

/// How a word sung in syllables is filled.
pub use crate::settings::SyllableMerge;

#[derive(Clone, Copy, Debug)]
pub struct BuildOptions {
    pub bloom: bool,
    pub minimal: bool,
    pub merge: SyllableMerge,
    pub pace: bool,
    pub notes: bool,
    /// A romanisation takes its line's place, not a row under it.
    pub romanized: bool,
    /// Brackets at the ends of a line are its background vocals.
    pub split_backing: bool,
    /// Every change of singer changes sides, not only the marked lines.
    pub alternate: bool,
}

pub struct Timeline {
    pub kind: Kind,
    pub lines: Vec<TLine>,
    /// The last line's end, folded once here instead of every frame.
    pub last_end: f64,
}

impl Timeline {
    pub fn build(lyrics: &Lyrics, options: BuildOptions) -> Self {
        let kind = if !lyrics.synced {
            Kind::Static
        } else if lyrics.word_synced() {
            Kind::Syllable
        } else {
            Kind::Line
        };
        // Find each timestamp once. Searching the remaining suffix for
        // every untimed line made static songs quadratic to open.
        let mut starts = lyrics.lines.iter().filter_map(|line| line.at_ms).peekable();
        let mut lines = Vec::with_capacity(lyrics.lines.len());
        let sides = options
            .alternate
            .then(|| alternating_sides(&lyrics.lines))
            .flatten();
        for (group, line) in lyrics.lines.iter().enumerate() {
            if line.at_ms.is_some() {
                starts.next();
            }
            let next_start = starts.peek().copied().map(f64::from);
            let first = lines.len();
            lines.extend(convert(line, group, kind, next_start, options));
            if let Some(sides) = &sides {
                for line in &mut lines[first..] {
                    line.opposite = sides[group];
                }
            }
        }
        if kind != Kind::Static {
            lines = display_timeline(
                lines,
                options.minimal,
                options.bloom || (options.minimal && kind == Kind::Syllable),
            );
        }
        if kind == Kind::Syllable {
            for line in &mut lines {
                if line.is_interlude() || line.line_timed {
                    continue;
                }
                line.words = merge_syllables(std::mem::take(&mut line.words), options.merge);
                let background = line.is_background();
                line.words = if options.bloom {
                    bloom_words(std::mem::take(&mut line.words), background)
                } else {
                    std::mem::take(&mut line.words)
                        .into_iter()
                        .map(|word| synthesize(word, false, background))
                        .collect()
                };
            }
        }
        let last_end = lines.iter().map(|l| l.end).fold(f64::MIN, f64::max);
        Self {
            kind,
            lines,
            last_end,
        }
    }
}

/// Which lines stand on the far side when every change of singer changes
/// sides. A line that names no one singer stays where the last one was.
/// `None` when the song does not name two singers: its own marks stand.
fn alternating_sides(lines: &[Line]) -> Option<Vec<bool>> {
    let mut singer = None;
    let mut far = false;
    let mut changed = false;
    let sides = lines
        .iter()
        .map(|line| {
            if let Some(name) = line.singer.as_deref() {
                if singer.is_some_and(|singer| singer != name) {
                    far = !far;
                    changed = true;
                }
                singer = Some(name);
            }
            far
        })
        .collect();
    changed.then_some(sides)
}

fn convert(
    line: &Line,
    group: usize,
    kind: Kind,
    next_start: Option<f64>,
    options: BuildOptions,
) -> Vec<TLine> {
    let start = line.at_ms.map_or(0.0, f64::from);
    let worded =
        kind == Kind::Syllable && !(line.syllables.is_empty() && line.background.is_empty());
    // Shown in place of its line, a romanisation has no row under it. A
    // line timed word by word gives way only to a romanisation of each
    // word; one written for the whole line has no timing to give its words,
    // so it stays underneath.
    let whole = line
        .transliterated
        .as_deref()
        .map(str::trim)
        .filter(|text| !text.is_empty());
    let in_place = options.romanized
        && if worded {
            line.syllables
                .iter()
                .any(|syllable| transliteration(syllable).is_some())
        } else {
            whole.is_some()
        };
    let mut notes = Vec::new();
    if options.notes {
        if !in_place {
            let transliterated = line
                .transliterated
                .clone()
                .or_else(|| super::joined_transliteration(&line.syllables));
            notes.extend(transliterated.filter(|text| !text.trim().is_empty()));
        }
        notes.extend(
            line.translated
                .clone()
                .filter(|text| !text.trim().is_empty()),
        );
    }
    if !worded {
        // LRC end: the next distinct timestamp, else start + 4 s.
        let end = line
            .end_ms
            .map(f64::from)
            .filter(|end| *end > start)
            .or(next_start.filter(|next| *next > start))
            .unwrap_or(start + 4_000.0);
        let display = match whole {
            Some(romanised) if in_place => romanised,
            _ => line.text.as_str(),
        };
        if display.trim().is_empty() {
            return Vec::new();
        }
        let line_timed = kind == Kind::Syllable;
        // A line-synced source writes its backing vocals in brackets at the
        // ends of a line; they stack under the lead at the line's own time.
        // Static lyrics have no stage to stack on and keep the line whole.
        let split = options.split_backing && kind != Kind::Static;
        let parts = split.then(|| backing_parts(display)).flatten();
        let lead_text = parts
            .as_ref()
            .map_or(display, |parts| &display[parts.lead.clone()]);
        let single = |text: &str| Word {
            text: text.to_string(),
            start,
            end,
            glued: false,
            letters: Vec::new(),
        };
        let mut out = vec![TLine {
            words: vec![single(lead_text)],
            start,
            end,
            role: Role::Lead,
            group,
            opposite: line.opposite_aligned,
            line_timed,
            text: lead_text.to_string(),
            notes,
        }];
        for backing in parts.into_iter().flat_map(|parts| parts.backing) {
            out.push(TLine {
                words: vec![single(&display[backing])],
                start,
                end,
                role: Role::Background,
                group,
                opposite: line.opposite_aligned,
                line_timed,
                text: String::new(),
                notes: Vec::new(),
            });
        }
        return out;
    }
    let mut words = words_of(&line.syllables, options.romanized);
    let mut backing = Vec::new();
    let background = words_of(&line.background, options.romanized);
    let mut text = line.text.clone();
    // The original's brackets say what is a backing vocal: a romanisation
    // can leave them out. Both have the same words, one per syllable.
    let mut backing_notes = Vec::new();
    if !background.is_empty() {
        backing.push(background);
        if options.notes {
            backing_notes.extend(
                line.background_translated
                    .clone()
                    .filter(|text| !text.trim().is_empty()),
            );
        }
    } else if options.split_backing
        && let Some(split) = backing_words(&words_of(&line.syllables, false))
    {
        if split.end < words.len() {
            backing.push(words.split_off(split.end));
        }
        let lead = words.split_off(split.start);
        if !words.is_empty() {
            backing.insert(0, std::mem::replace(&mut words, lead));
        } else {
            words = lead;
        }
        words[0].glued = false;
        for part in &mut backing {
            part[0].glued = false;
        }
        if let Some(parts) = backing_parts(&text) {
            text = text[parts.lead].to_string();
        }
    }
    if in_place {
        text = joined(&words);
    }
    let words_end = words.iter().map(|w| w.end).fold(f64::MIN, f64::max);
    let mut lead_start = words.iter().map(|w| w.start).fold(start, f64::min);
    let mut lead_end = line
        .end_ms
        .map(f64::from)
        .unwrap_or(words_end)
        .max(words_end);
    for word in backing.iter().flatten() {
        lead_start = lead_start.min(word.start);
        lead_end = lead_end.max(word.end);
    }
    if words.is_empty() {
        lead_end = lead_end.max(lead_start);
    }
    let mut out = vec![TLine {
        text,
        words,
        start: lead_start,
        end: lead_end.max(lead_start),
        role: Role::Lead,
        group,
        opposite: line.opposite_aligned,
        line_timed: false,
        notes,
    }];
    for words in backing {
        let start = words.iter().map(|w| w.start).fold(f64::MAX, f64::min);
        let end = words.iter().map(|w| w.end).fold(start, f64::max);
        out.push(TLine {
            text: String::new(),
            words,
            start,
            end,
            role: Role::Background,
            group,
            opposite: line.opposite_aligned,
            line_timed: false,
            // Only backing vocals the source marks carry a translation, and
            // those are one row.
            notes: std::mem::take(&mut backing_notes),
        });
    }
    out
}

/// A line cut into what is sung and what answers it, as byte ranges.
struct Parts {
    lead: std::ops::Range<usize>,
    backing: Vec<std::ops::Range<usize>>,
}

/// The vocals a line answers itself with, written in brackets at its start
/// or end: `(Oh) I'm patient (so patient)`. The idea is Spicy Lyrics
/// Mobile's `BackgroundVocals`.
///
/// The bracket is matched by counting depth, so a nested pair does not split
/// the line at the inner one. A line that is bracketed whole has no lead to
/// hang under, and a bracket that is not sung, such as `(x2)`, stays in the
/// line. The brackets stay on the text: they are what the source published,
/// and the smaller line under the lead says "answer" either way.
fn backing_parts(text: &str) -> Option<Parts> {
    let end = text.trim_end().len();
    let start = end - text[..end].trim_start().len();
    let mut lead = start..end;
    let mut backing = Vec::new();
    if let Some(len) = bracket_len(text[lead.clone()].chars(), '(', ')')
        && sung(&text[start..start + len])
        && !text[start + len..].starts_with(|c: char| c.is_ascii_alphanumeric())
    {
        backing.push(start..start + len);
        let rest = &text[start + len..end];
        lead.start = end - rest.trim_start().len();
    }
    if let Some(len) = bracket_len(text[lead.clone()].chars().rev(), ')', '(')
        && sung(&text[end - len..end])
    {
        backing.push(end - len..end);
        lead.end = lead.start + text[lead.start..end - len].trim_end().len();
    }
    let worded = text[lead.clone()].chars().any(char::is_alphanumeric);
    (worded && !backing.is_empty()).then_some(Parts { lead, backing })
}

/// How long the bracket is that `chars` begins with, in bytes.
fn bracket_len(chars: impl Iterator<Item = char>, open: char, close: char) -> Option<usize> {
    let mut depth = 0usize;
    let mut len = 0;
    for ch in chars {
        len += ch.len_utf8();
        if ch == open {
            depth += 1;
        } else if ch == close {
            depth = depth.checked_sub(1)?;
        }
        if depth == 0 {
            return (ch == close).then_some(len);
        }
    }
    None
}

/// Whether a bracket holds words to sing, not a direction to the reader.
fn sung(bracket: &str) -> bool {
    let inner = bracket.trim_matches(['(', ')', ' ']).to_lowercase();
    let times = inner.strip_prefix('x').or_else(|| inner.strip_suffix('x'));
    let direction = times.is_some_and(|n| n.trim().parse::<u32>().is_ok())
        || matches!(
            inner.as_str(),
            "repeat" | "repeats" | "chorus" | "instrumental" | "interlude"
        );
    inner.chars().any(char::is_alphabetic) && !direction
}

/// The words of a word-synced line between its backing brackets, when each
/// bracket meets the lead at a word boundary; one opening mid-word
/// (`wait(ing)`) has no timing of its own to hand the backing line.
fn backing_words(words: &[Word]) -> Option<std::ops::Range<usize>> {
    let mut joined = String::new();
    let mut starts = Vec::with_capacity(words.len());
    for word in words {
        if !joined.is_empty() && !word.glued {
            joined.push(' ');
        }
        starts.push((joined.len(), word.glued));
        joined.push_str(&word.text);
    }
    let parts = backing_parts(&joined)?;
    let boundary = |at: usize| {
        starts
            .iter()
            .position(|&(start, glued)| start == at && !glued)
    };
    let mut range = 0..words.len();
    for backing in parts.backing {
        if backing.start == 0 {
            range.start = boundary(parts.lead.start)?;
        } else {
            range.end = boundary(backing.start)?;
        }
    }
    Some(range)
}

/// Syllables as words: `part_of_word` on a syllable glues the next one to it.
/// `romanized` shows each by its romanisation (see `shown`).
fn words_of(syllables: &[crate::lyrics::Syllable], romanized: bool) -> Vec<Word> {
    let mut words = Vec::with_capacity(syllables.len());
    let mut glue_next = false;
    for syllable in syllables {
        let (text, joins_next) = shown(syllable, romanized);
        let text = text.trim().to_string();
        if syllable.text.trim().is_empty() {
            glue_next = joins_next && glue_next;
            continue;
        }
        let start = f64::from(syllable.at_ms);
        let end = f64::from(syllable.end_ms.max(syllable.at_ms));
        words.push(Word {
            text,
            start,
            end,
            glued: glue_next,
            letters: Vec::new(),
        });
        glue_next = joins_next;
    }
    words
}

/// A syllable's romanisation, when its source gave one.
fn transliteration(syllable: &crate::lyrics::Syllable) -> Option<&str> {
    syllable
        .transliterated
        .as_deref()
        .filter(|text| !text.trim().is_empty())
}

/// What a syllable shows, and whether the next one continues its word.
/// Romanised, both come from the romanisation, which can end a word where
/// the original text runs on (romaji under Japanese); a syllable without
/// one keeps its own text, as Spicy Lyrics' Replace the line does.
fn shown(syllable: &crate::lyrics::Syllable, romanized: bool) -> (&str, bool) {
    match transliteration(syllable).filter(|_| romanized) {
        Some(text) => (
            text,
            syllable
                .transliterated_part_of_word
                .unwrap_or(syllable.part_of_word),
        ),
        None => (syllable.text.as_str(), syllable.part_of_word),
    }
}

/// The words as the line reads: a space before each that starts a word.
fn joined(words: &[Word]) -> String {
    let mut text = String::new();
    for word in words {
        if !text.is_empty() && !word.glued {
            text.push(' ');
        }
        text.push_str(&word.text);
    }
    text
}

/// Interludes in the gaps, and short gaps held through when asked.
fn display_timeline(lines: Vec<TLine>, minimal: bool, hold: bool) -> Vec<TLine> {
    let threshold = if minimal {
        MINIMAL_INTERLUDE_MS
    } else {
        NORMAL_INTERLUDE_MS
    };
    if !lines.iter().any(|l| l.role == Role::Lead) {
        return lines;
    }
    let leads: Vec<(f64, f64)> = lines
        .iter()
        .filter(|l| l.role == Role::Lead)
        .map(|l| (l.start, l.end))
        .collect();
    let mut timeline = Vec::with_capacity(lines.len() + 8);
    let mut previous: Option<f64> = None;
    let mut lead_index = 0;
    for line in lines {
        let mut shown = line;
        if shown.role == Role::Lead {
            let gap_start = previous.unwrap_or(0.0);
            let gap_end = if previous.is_none() {
                shown
                    .words
                    .iter()
                    .map(|w| w.start)
                    .fold(f64::MAX, f64::min)
                    .min(f64::MAX)
                    .min(if shown.words.is_empty() {
                        shown.start
                    } else {
                        f64::MAX
                    })
            } else {
                shown.start
            };
            if gap_end - gap_start >= threshold {
                timeline.push(TLine {
                    words: Vec::new(),
                    start: gap_start,
                    end: gap_end,
                    role: Role::Interlude,
                    group: usize::MAX,
                    opposite: false,
                    line_timed: false,
                    text: String::new(),
                    notes: Vec::new(),
                });
            }
            previous = Some(shown.end);
            lead_index += 1;
            if hold
                && let Some(&(next_start, _)) = leads.get(lead_index)
                && next_start > shown.end
                && next_start - shown.end < threshold
            {
                shown.end = next_start;
            }
        }
        timeline.push(shown);
    }
    timeline
}

const WORD_JOINERS: [char; 8] = ['/', '-', '‐', '‑', '‒', '–', '—', '―'];
const DASHES: [char; 7] = ['-', '‐', '‑', '‒', '–', '—', '―'];

fn is_unspaced(c: char) -> bool {
    let c = c as u32;
    [
        0x0E00..=0x0EFF,
        0x1000..=0x109F,
        0x1780..=0x17FF,
        0x2E80..=0x2FDF,
        0x3005..=0x3007,
        0x3021..=0x3029,
        0x3038..=0x303B,
        0x3040..=0x30FF,
        0x31F0..=0x31FF,
        0x3400..=0x4DBF,
        0x4E00..=0x9FFF,
        0xF900..=0xFAFF,
        0xFF66..=0xFF9F,
        0x20000..=0x323AF,
    ]
    .iter()
    .any(|range| range.contains(&c))
}

fn starts_new_word(prev: &Word, next: &Word) -> bool {
    let (Some(last), Some(first)) = (
        prev.text.trim_end().chars().last(),
        next.text.trim_start().chars().next(),
    ) else {
        return true;
    };
    WORD_JOINERS.contains(&last)
        || WORD_JOINERS.contains(&first)
        || is_unspaced(last)
        || is_unspaced(first)
}

/// Words in runs: a word, then the syllables glued to it.
fn runs(words: Vec<Word>) -> Vec<Vec<Word>> {
    let mut runs: Vec<Vec<Word>> = Vec::new();
    for word in words {
        if word.glued
            && let Some(run) = runs.last_mut()
            && !starts_new_word(run.last().expect("a run has a word"), &word)
        {
            run.push(word);
        } else {
            runs.push(vec![word]);
        }
    }
    runs
}

/// For each word, the index of the first word of its run.
pub fn run_starts(words: &[Word]) -> Vec<usize> {
    let mut starts = Vec::with_capacity(words.len());
    let mut first = 0;
    for (i, word) in words.iter().enumerate() {
        if i == 0 || !word.glued || starts_new_word(&words[i - 1], word) {
            first = i;
        }
        starts.push(first);
    }
    starts
}

fn joins_evenly(run: &[Word]) -> bool {
    const MAX_GAP: f64 = 100.0;
    const MAX_PACE: f64 = 3.0;
    let last = run.len() - 1;
    if run.iter().enumerate().any(|(i, part)| {
        let text = if i == last {
            part.text.trim_end()
        } else {
            &part.text
        };
        text.chars().any(char::is_whitespace)
    }) {
        return false;
    }
    if run[..last].iter().any(|part| {
        part.text
            .chars()
            .last()
            .is_some_and(|c| DASHES.contains(&c))
    }) {
        return false;
    }
    if run
        .windows(2)
        .any(|pair| pair[1].start - pair[0].end > MAX_GAP)
    {
        return false;
    }
    let total = run.iter().map(|w| w.end).fold(f64::MIN, f64::max) - run[0].start;
    let chars: usize = run.iter().map(|w| w.text.trim_end().chars().count()).sum();
    if total <= 0.0 || chars == 0 {
        return false;
    }
    run.iter().all(|part| {
        let time = (part.end - part.start) / total;
        let share = part.text.trim_end().chars().count() as f64 / chars as f64;
        time >= share / MAX_PACE && time <= share * MAX_PACE
    })
}

fn merge_syllables(words: Vec<Word>, merge: SyllableMerge) -> Vec<Word> {
    if merge == SyllableMerge::Off {
        return words;
    }
    runs(words)
        .into_iter()
        .flat_map(|run| {
            if run.len() == 1 || merge == SyllableMerge::Steady && !joins_evenly(&run) {
                return run;
            }
            let merged = Word {
                text: run.iter().map(|w| w.text.as_str()).collect(),
                start: run[0].start,
                end: run.iter().map(|w| w.end).fold(f64::MIN, f64::max),
                glued: run[0].glued,
                letters: Vec::new(),
            };
            if merge == SyllableMerge::Held && !letter_capable(&merged, false, false) {
                run
            } else {
                vec![merged]
            }
        })
        .collect()
}

/// How many grapheme clusters `text` has, without building them: the same
/// count [`graphemes`] returns, for callers that only need the number.
pub fn grapheme_count(text: &str) -> usize {
    use unicode_segmentation::UnicodeSegmentation as _;
    const JOINERS: [char; 5] = ['\u{200D}', '\u{094D}', '\u{09CD}', '\u{0BCD}', '\u{0CCD}'];
    let mut count = 0;
    let mut last_joiner = false;
    for grapheme in text.graphemes(true) {
        if !last_joiner {
            count += 1;
        }
        last_joiner = grapheme.ends_with(JOINERS);
    }
    count
}

pub fn graphemes(text: &str) -> Vec<String> {
    use unicode_segmentation::UnicodeSegmentation as _;
    let mut out: Vec<String> = Vec::new();
    for grapheme in text.graphemes(true) {
        // A virama or joiner ends a cluster that belongs with the next.
        if let Some(last) = out.last_mut()
            && last.ends_with(['\u{200D}', '\u{094D}', '\u{09CD}', '\u{0BCD}', '\u{0CCD}'])
        {
            last.push_str(grapheme);
        } else {
            out.push(grapheme.to_string());
        }
    }
    out
}

fn letter_capable(word: &Word, bloom: bool, background: bool) -> bool {
    let count = grapheme_count(&word.text);
    let (min, max) = if bloom { (2, 7) } else { (1, usize::MAX) };
    !(bloom && background)
        && word.end - word.start >= LETTER_THRESHOLD_MS
        && (min..=max).contains(&count)
        && !crate::bidi::is_rtl(&word.text)
}

fn synthesize(word: Word, bloom: bool, background: bool) -> Word {
    if !letter_capable(&word, bloom, background) {
        return Word {
            letters: Vec::new(),
            ..word
        };
    }
    split(word, bloom)
}

/// The held word's letters, over its emphasis window: Spring trims 250 ms
/// off its tail; Bloom starts 21 ms and ends 40 ms later.
fn split(word: Word, bloom: bool) -> Word {
    let parts = graphemes(&word.text);
    let (shift_start, shift_end) = if bloom { (21.0, 40.0) } else { (0.0, -250.0) };
    let from = word.start + shift_start;
    let to = (word.end + shift_end).max(from + 1.0);
    let span = (to - from) / parts.len() as f64;
    let letters = parts
        .into_iter()
        .enumerate()
        .map(|(i, text)| Letter {
            text,
            start: from + (i as f64 * span).floor(),
            end: from + ((i + 1) as f64 * span).floor(),
        })
        .collect();
    Word {
        start: from,
        end: to,
        letters,
        ..word
    }
}

/// Bloom judges a word sung in syllables as a whole.
fn bloom_words(words: Vec<Word>, background: bool) -> Vec<Word> {
    runs(words)
        .into_iter()
        .flat_map(|run| {
            if run.len() == 1 {
                return vec![synthesize(
                    run.into_iter().next().expect("one"),
                    true,
                    background,
                )];
            }
            let whole = Word {
                text: run.iter().map(|w| w.text.as_str()).collect(),
                start: run[0].start,
                end: run.iter().map(|w| w.end).fold(f64::MIN, f64::max),
                glued: run[0].glued,
                letters: Vec::new(),
            };
            let splits = letter_capable(&whole, true, background)
                && !run.iter().any(|w| crate::bidi::is_rtl(&w.text));
            run.into_iter()
                .map(|part| if splits { split(part, true) } else { part })
                .collect()
        })
        .collect()
}

#[cfg(test)]
/// The three interlude dots' (start, end): each a third of the gap, shifted
/// so the last ends 550 ms early.
pub fn interlude_dot_times(start: f64, end: f64) -> [(f64, f64); 3] {
    let total = end - start;
    let base = total / 3.0;
    let padding = -550.0 / 3.0;
    let d1 = start.max(start + base + padding).round();
    let d2 = d1.max(start + base * 2.0 + padding * 2.0).round();
    let d3 = d2.max(start + total - 550.0).round();
    [(start, d1), (d1, d2), (d2, d3)]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lyrics::Syllable;

    fn syl(text: &str, at: u32, end: u32, part: bool) -> Syllable {
        Syllable {
            text: text.into(),
            at_ms: at,
            end_ms: end,
            part_of_word: part,
            ..Syllable::default()
        }
    }

    fn options() -> BuildOptions {
        BuildOptions {
            bloom: false,
            minimal: false,
            merge: SyllableMerge::Off,
            pace: false,
            notes: true,
            romanized: false,
            split_backing: true,
            alternate: false,
        }
    }

    /// Three singers take turns: each change crosses over, and a line sung
    /// by everyone stays put. Off, or with one singer, the marks stand.
    #[test]
    fn each_change_of_singer_can_change_sides() {
        let line = |at, singer: Option<&str>, marked| Line {
            singer: singer.map(Into::into),
            opposite_aligned: marked,
            ..Line::new(Some(at), "words")
        };
        let song = lyrics(vec![
            line(1_000, Some("v1"), false),
            line(2_000, Some("v1"), false),
            line(3_000, Some("v2"), true),
            line(4_000, None, false),
            line(5_000, Some("v3"), false),
            line(6_000, Some("v1"), false),
        ]);
        let sides = |song: &Lyrics, alternate| -> Vec<bool> {
            let options = BuildOptions {
                alternate,
                ..options()
            };
            Timeline::build(song, options)
                .lines
                .iter()
                .filter(|line| !line.is_interlude())
                .map(|line| line.opposite)
                .collect()
        };
        assert_eq!(sides(&song, true), [false, false, true, true, false, true]);
        assert_eq!(
            sides(&song, false),
            [false, false, true, false, false, false]
        );
        let alone = lyrics(vec![
            line(1_000, Some("v1"), false),
            line(2_000, None, true),
        ]);
        assert_eq!(sides(&alone, true), [false, true]);
    }

    fn lyrics(lines: Vec<Line>) -> Lyrics {
        Lyrics {
            lines,
            synced: true,
            ..Lyrics::default()
        }
    }

    #[test]
    fn background_vocals_become_their_own_line_under_the_lead() {
        let line = Line {
            at_ms: Some(5_000),
            end_ms: Some(6_000),
            syllables: vec![syl("Hey", 5_000, 5_900, false)],
            background: vec![syl("(oh)", 5_500, 6_500, false)],
            ..Line::default()
        };
        let timeline = Timeline::build(&lyrics(vec![line]), options());
        let roles: Vec<Role> = timeline.lines.iter().map(|l| l.role).collect();
        assert_eq!(roles, [Role::Interlude, Role::Lead, Role::Background]);
        assert_eq!(
            timeline.lines[1].end, 6_500.0,
            "the lead covers its background"
        );
        assert_eq!(timeline.lines[1].words[0].end, 5_900.0);
    }

    #[test]
    fn a_closing_bracket_becomes_a_backing_line_in_line_synced_lyrics() {
        let lines = vec![
            Line::new(Some(1_000), "I'm foolishly patient (foolishly patient)"),
            Line::new(Some(4_000), "Next"),
        ];
        let timeline = Timeline::build(&lyrics(lines), options());
        let first: Vec<(Role, String)> = timeline.lines[..2]
            .iter()
            .map(|l| (l.role, l.words[0].text.clone()))
            .collect();
        assert_eq!(
            first,
            [
                (Role::Lead, "I'm foolishly patient".to_string()),
                (Role::Background, "(foolishly patient)".to_string()),
            ]
        );
        assert_eq!(timeline.lines[1].start, 1_000.0);
        assert_eq!(timeline.lines[1].end, 4_000.0);
    }

    #[test]
    fn brackets_that_are_not_a_backing_vocal_stay_on_the_line() {
        for text in [
            "(whole line in brackets)",
            "Say it (!)",
            "Mid (bracket) line",
            "Unbalanced)",
        ] {
            let timeline = Timeline::build(&lyrics(vec![Line::new(Some(0), text)]), options());
            assert_eq!(timeline.lines.len(), 1, "{text}");
            assert_eq!(timeline.lines[0].words[0].text, text);
        }
        // A nested pair splits at the outer bracket.
        let timeline =
            Timeline::build(&lyrics(vec![Line::new(Some(0), "Go (go (go))")]), options());
        assert_eq!(timeline.lines[1].words[0].text, "(go (go))");
    }

    #[test]
    fn brackets_at_both_ends_answer_the_line() {
        let built = |text: &str, split_backing| {
            let options = BuildOptions {
                split_backing,
                ..options()
            };
            Timeline::build(&lyrics(vec![Line::new(Some(0), text)]), options)
                .lines
                .iter()
                .map(|line| (line.role, line.words[0].text.clone()))
                .collect::<Vec<_>>()
        };
        let text = "(Oh) I want you (I want you)";
        assert_eq!(
            built(text, true),
            [
                (Role::Lead, "I want you".to_string()),
                (Role::Background, "(Oh)".to_string()),
                (Role::Background, "(I want you)".to_string()),
            ]
        );
        assert_eq!(built(text, false), [(Role::Lead, text.to_string())]);
        for text in ["Na na na (x2)", "Go (Repeat)", "(Re)load it", "(one) (two)"] {
            assert_eq!(built(text, true), [(Role::Lead, text.to_string())]);
        }
    }

    #[test]
    fn an_opening_bracket_keeps_its_own_timing_when_word_synced() {
        let line = Line {
            at_ms: Some(0),
            text: "(Oh yes) stay (stay)".into(),
            syllables: vec![
                syl("(Oh", 0, 200, false),
                syl("yes)", 200, 400, false),
                syl("stay", 500, 800, false),
                syl("(stay)", 900, 1_200, false),
            ],
            ..Line::default()
        };
        let timeline = Timeline::build(&lyrics(vec![line]), options());
        let lead = &timeline.lines[0];
        assert_eq!((lead.role, lead.text.as_str()), (Role::Lead, "stay"));
        assert_eq!(lead.words.len(), 1);
        assert_eq!((lead.start, lead.end), (0.0, 1_200.0));
        let backing: Vec<(f64, f64)> = timeline.lines[1..]
            .iter()
            .map(|l| (l.start, l.end))
            .collect();
        assert_eq!(backing, [(0.0, 400.0), (900.0, 1_200.0)]);
    }

    #[test]
    fn a_word_synced_backing_bracket_keeps_its_own_timing() {
        let line = Line {
            at_ms: Some(0),
            text: "Stay (stay)".into(),
            syllables: vec![syl("Stay", 0, 500, false), syl("(stay)", 600, 1_000, false)],
            ..Line::default()
        };
        let timeline = Timeline::build(&lyrics(vec![line]), options());
        let lead = timeline
            .lines
            .iter()
            .find(|l| l.role == Role::Lead)
            .expect("lead");
        let backing = timeline
            .lines
            .iter()
            .find(|l| l.role == Role::Background)
            .expect("backing");
        assert_eq!(lead.text, "Stay");
        assert_eq!(lead.words.len(), 1);
        assert_eq!((backing.start, backing.end), (600.0, 1_000.0));
    }

    #[test]
    fn a_bracket_opening_mid_word_is_not_split() {
        let line = Line {
            at_ms: Some(0),
            text: "Wait(ing)".into(),
            syllables: vec![syl("Wait", 0, 300, true), syl("(ing)", 300, 600, false)],
            ..Line::default()
        };
        let timeline = Timeline::build(&lyrics(vec![line]), options());
        assert!(timeline.lines.iter().all(|l| l.role != Role::Background));
    }

    #[test]
    fn a_held_word_splits_into_letters_over_its_trimmed_window() {
        let line = Line {
            at_ms: Some(0),
            syllables: vec![syl("Oh", 0, 1_250, false)],
            ..Line::default()
        };
        let timeline = Timeline::build(&lyrics(vec![line]), options());
        let word = &timeline.lines[0].words[0];
        assert_eq!(word.letters.len(), 2);
        assert_eq!(word.end, 1_000.0);
        assert_eq!(word.letters[1].start, 500.0);
    }

    #[test]
    fn glued_syllables_stay_glued_and_merge_when_asked() {
        let line = Line {
            at_ms: Some(0),
            syllables: vec![
                syl("Hel", 0, 300, true),
                syl("lo", 300, 600, false),
                syl("you", 600, 900, false),
            ],
            ..Line::default()
        };
        let plain = Timeline::build(&lyrics(vec![line.clone()]), options());
        let glued: Vec<bool> = plain.lines[0].words.iter().map(|w| w.glued).collect();
        assert_eq!(glued, [false, true, false]);
        let merged = Timeline::build(
            &lyrics(vec![line]),
            BuildOptions {
                merge: SyllableMerge::Full,
                ..options()
            },
        );
        assert_eq!(merged.lines[0].words[0].text, "Hello");
        assert_eq!(merged.lines[0].words.len(), 2);
    }

    #[test]
    fn dots_end_early() {
        let [a, b, c] = interlude_dot_times(0.0, 6_000.0);
        assert_eq!(a, (0.0, 1817.0));
        assert_eq!(b.1, 3633.0);
        assert_eq!(c.1, 5450.0);
    }

    #[test]
    fn timestamp_cursor_skips_untimed_gaps() {
        let song = lyrics(vec![
            Line::new(Some(500), "Lead"),
            Line::new(None, ""),
            Line::new(None, ""),
            Line::new(Some(2_000), "Next"),
        ]);
        let timeline = Timeline::build(&song, options());
        assert_eq!(timeline.lines[0].end, 2_000.0);
        let plain = Lyrics {
            lines: vec![Line::new(None, "Words"); 512],
            ..Lyrics::default()
        };
        let timeline = Timeline::build(&plain, options());
        assert_eq!(timeline.lines.len(), 512);
        assert!(timeline.lines.iter().all(|l| l.end == 4_000.0));
    }

    #[test]
    fn line_ends_use_the_next_line_then_four_seconds() {
        let timeline = Timeline::build(
            &lyrics(vec![
                Line::new(Some(1_000), "one"),
                Line::new(Some(3_000), "two"),
                Line::new(Some(8_000), "three"),
            ]),
            options(),
        );
        let leads: Vec<&TLine> = timeline
            .lines
            .iter()
            .filter(|line| line.role == Role::Lead)
            .collect();
        assert_eq!(leads.len(), 3);
        assert_eq!(leads[0].end, 3_000.0, "the next line's start");
        assert_eq!(leads[1].end, 8_000.0);
        assert_eq!(leads[2].end, 12_000.0, "the last line holds for 4 s");
    }

    #[test]
    fn an_end_before_the_start_falls_back_to_the_next_line() {
        let timeline = Timeline::build(
            &lyrics(vec![
                Line {
                    at_ms: Some(1_000),
                    end_ms: Some(500),
                    text: "one".into(),
                    ..Line::default()
                },
                Line::new(Some(4_000), "two"),
            ]),
            options(),
        );
        let lead = timeline
            .lines
            .iter()
            .find(|line| line.role == Role::Lead)
            .expect("a lead line");
        assert_eq!(lead.end, 4_000.0);
    }

    #[test]
    fn interludes_need_the_longer_gap_in_minimal_mode() {
        let lines = || {
            lyrics(vec![
                Line {
                    at_ms: Some(0),
                    end_ms: Some(1_000),
                    text: "one".into(),
                    ..Line::default()
                },
                Line::new(Some(4_000), "two"),
            ])
        };
        let normal = Timeline::build(&lines(), options());
        assert!(
            normal.lines.iter().any(TLine::is_interlude),
            "a 3 s gap draws dots"
        );
        let minimal = Timeline::build(
            &lines(),
            BuildOptions {
                minimal: true,
                ..options()
            },
        );
        assert!(
            !minimal.lines.iter().any(TLine::is_interlude),
            "minimal waits for 5 s"
        );
        let longer = Timeline::build(
            &lyrics(vec![
                Line {
                    at_ms: Some(0),
                    end_ms: Some(1_000),
                    text: "one".into(),
                    ..Line::default()
                },
                Line::new(Some(6_000), "two"),
            ]),
            BuildOptions {
                minimal: true,
                ..options()
            },
        );
        assert!(
            longer.lines.iter().any(TLine::is_interlude),
            "minimal draws dots after 5 s"
        );
    }

    #[test]
    fn notes_join_transliteration_and_translation_only_when_asked() {
        let line = Line {
            at_ms: Some(0),
            syllables: vec![
                Syllable {
                    transliterated: Some("ka".into()),
                    ..syl("Ka", 0, 500, true)
                },
                Syllable {
                    transliterated: Some("na".into()),
                    ..syl("na", 500, 1_000, false)
                },
            ],
            translated: Some("hello".into()),
            ..Line::default()
        };
        let with_notes = Timeline::build(&lyrics(vec![line.clone()]), options());
        assert_eq!(with_notes.lines[0].notes, ["kana", "hello"]);
        let without_notes = Timeline::build(
            &lyrics(vec![line]),
            BuildOptions {
                notes: false,
                ..options()
            },
        );
        assert!(without_notes.lines[0].notes.is_empty());
    }

    #[test]
    fn a_backing_vocals_translation_goes_under_it_only_when_asked() {
        let line = Line {
            at_ms: Some(0),
            syllables: vec![syl("Hola", 0, 1_000, false)],
            background: vec![syl("sí", 1_000, 2_000, false)],
            translated: Some("hello".into()),
            background_translated: Some("yes".into()),
            ..Line::default()
        };
        let notes = |options| -> Vec<Vec<String>> {
            Timeline::build(&lyrics(vec![line.clone()]), options)
                .lines
                .into_iter()
                .map(|line| line.notes)
                .collect()
        };
        assert_eq!(notes(options()), [["hello"], ["yes"]]);
        let without = BuildOptions {
            notes: false,
            ..options()
        };
        assert!(notes(without).iter().all(Vec::is_empty));
    }

    fn romanized() -> BuildOptions {
        BuildOptions {
            romanized: true,
            ..options()
        }
    }

    /// The original's brackets make the backing vocal, though its
    /// romanisation drops them.
    #[test]
    fn a_romanised_backing_vocal_stays_under_the_line() {
        let romanised = |text: &str, from, to| Syllable {
            transliterated: Some("koe".into()),
            ..syl(text, from, to, false)
        };
        let line = Line {
            at_ms: Some(0),
            text: "声 (声)".into(),
            syllables: vec![romanised("声", 0, 500), romanised("(声)", 500, 1_000)],
            ..Line::default()
        };
        let built = Timeline::build(&lyrics(vec![line]), romanized());
        assert_eq!(built.lines.len(), 2);
        assert_eq!(built.lines[0].text, "koe");
        assert_eq!(built.lines[1].role, Role::Background);
        assert_eq!(built.lines[1].words[0].text, "koe");
    }

    /// A syllable that keeps its own text keeps its own word breaks.
    #[test]
    fn a_syllable_without_a_romanisation_is_not_split() {
        let line = Line {
            at_ms: Some(0),
            text: "Hello 君".into(),
            syllables: vec![
                Syllable {
                    transliterated_part_of_word: Some(false),
                    ..syl("Hel", 0, 300, true)
                },
                syl("lo", 300, 600, false),
                Syllable {
                    transliterated: Some("kimi".into()),
                    ..syl("君", 600, 900, false)
                },
            ],
            ..Line::default()
        };
        let built = Timeline::build(&lyrics(vec![line]), romanized());
        assert_eq!(built.lines[0].text, "Hello kimi");
    }

    #[test]
    fn a_romanisation_takes_the_place_of_the_syllables_it_reads() {
        let line = Line {
            at_ms: Some(0),
            text: "君の name".into(),
            syllables: vec![
                Syllable {
                    transliterated: Some("kimi".into()),
                    transliterated_part_of_word: Some(false),
                    ..syl("君", 0, 400, true)
                },
                Syllable {
                    transliterated: Some("no".into()),
                    ..syl("の", 400, 800, false)
                },
                syl("name", 800, 1_200, false),
            ],
            background: vec![Syllable {
                transliterated: Some("ne".into()),
                ..syl("ね", 1_200, 1_600, false)
            }],
            translated: Some("your name".into()),
            ..Line::default()
        };
        let words_in = |timeline: &Timeline, line: usize| -> Vec<(String, bool)> {
            timeline.lines[line]
                .words
                .iter()
                .map(|word| (word.text.clone(), word.glued))
                .collect()
        };
        let word = |text: &str, glued: bool| (text.to_string(), glued);

        let replaced = Timeline::build(&lyrics(vec![line.clone()]), romanized());
        // The romanisation ends the word the original text runs on, and a
        // syllable without one keeps its own text.
        assert_eq!(
            words_in(&replaced, 0),
            [word("kimi", false), word("no", false), word("name", false)]
        );
        assert_eq!(replaced.lines[0].text, "kimi no name");
        let second = &replaced.lines[0].words[1];
        assert_eq!(
            (second.start, second.end),
            (400.0, 800.0),
            "each keeps its syllable's timing"
        );
        assert_eq!(
            replaced.lines[0].notes,
            ["your name"],
            "only the translation stays underneath"
        );
        assert_eq!(replaced.lines[1].role, Role::Background);
        assert_eq!(words_in(&replaced, 1), [word("ne", false)]);

        let under = Timeline::build(&lyrics(vec![line]), options());
        assert_eq!(
            words_in(&under, 0),
            [word("君", false), word("の", true), word("name", false)]
        );
        assert_eq!(under.lines[0].text, "君の name");
        assert_eq!(under.lines[0].notes, ["kimi no", "your name"]);
        assert_eq!(words_in(&under, 1), [word("ね", false)]);
    }

    #[test]
    fn a_romanisation_takes_the_place_of_a_line_timed_as_one() {
        let lines = vec![
            Line {
                transliterated: Some("Konnichiwa sekai".into()),
                translated: Some("Hello world".into()),
                ..Line::new(Some(1_000), "こんにちは世界")
            },
            // Nothing to show in its place: the line stays as it is.
            Line::new(Some(4_000), "Next"),
            // Only its romanisation was written down.
            Line {
                transliterated: Some("romaji".into()),
                ..Line::new(Some(6_000), "")
            },
        ];
        let replaced = Timeline::build(&lyrics(lines.clone()), romanized());
        let texts: Vec<&str> = replaced
            .lines
            .iter()
            .map(|line| line.words[0].text.as_str())
            .collect();
        assert_eq!(texts, ["Konnichiwa sekai", "Next", "romaji"]);
        assert_eq!(replaced.lines[0].text, "Konnichiwa sekai");
        assert_eq!(replaced.lines[0].notes, ["Hello world"]);

        let under = Timeline::build(&lyrics(lines.clone()), options());
        assert_eq!(under.lines[0].words[0].text, "こんにちは世界");
        assert_eq!(under.lines[0].notes, ["Konnichiwa sekai", "Hello world"]);

        // Lyrics without timing read the same way.
        let plain = Lyrics {
            lines,
            ..Lyrics::default()
        };
        let replaced = Timeline::build(&plain, romanized());
        assert_eq!(replaced.kind, Kind::Static);
        assert_eq!(replaced.lines[0].words[0].text, "Konnichiwa sekai");
        assert_eq!(replaced.lines[0].notes, ["Hello world"]);
    }

    #[test]
    fn a_romanisation_of_the_whole_line_stays_under_words_timed_one_by_one() {
        let line = Line {
            at_ms: Some(0),
            text: "なんで".into(),
            syllables: vec![syl("なん", 0, 400, true), syl("で", 400, 800, false)],
            transliterated: Some("nande".into()),
            ..Line::default()
        };
        let timeline = Timeline::build(&lyrics(vec![line]), romanized());
        let words: Vec<&str> = timeline.lines[0]
            .words
            .iter()
            .map(|word| word.text.as_str())
            .collect();
        assert_eq!(words, ["なん", "で"]);
        assert_eq!(timeline.lines[0].text, "なんで");
        assert_eq!(timeline.lines[0].notes, ["nande"]);
    }

    #[test]
    fn a_short_or_right_to_left_word_is_not_split_into_letters() {
        let short = Timeline::build(
            &lyrics(vec![Line {
                at_ms: Some(0),
                syllables: vec![syl("Oh", 0, 800, false)],
                ..Line::default()
            }]),
            options(),
        );
        assert!(short.lines[0].words[0].letters.is_empty());

        let rtl = Timeline::build(
            &lyrics(vec![Line {
                at_ms: Some(0),
                syllables: vec![syl("مرحبا", 0, 2_000, false)],
                ..Line::default()
            }]),
            options(),
        );
        assert!(rtl.lines[0].words[0].letters.is_empty());
    }

    #[test]
    fn bloom_leaves_background_words_whole() {
        let timeline = Timeline::build(
            &lyrics(vec![Line {
                at_ms: Some(0),
                syllables: vec![syl("Oh", 0, 2_000, false)],
                background: vec![syl("ah", 0, 2_000, false)],
                ..Line::default()
            }]),
            BuildOptions {
                bloom: true,
                ..options()
            },
        );
        let lead = timeline
            .lines
            .iter()
            .find(|line| line.role == Role::Lead)
            .expect("a lead line");
        let background = timeline
            .lines
            .iter()
            .find(|line| line.role == Role::Background)
            .expect("a background line");
        assert_eq!(lead.words[0].letters.len(), 2);
        assert!(background.words[0].letters.is_empty());
    }

    #[test]
    fn steady_merging_keeps_words_sung_unevenly_apart() {
        let line = Line {
            at_ms: Some(0),
            syllables: vec![syl("a", 0, 1_000, true), syl("bcdef", 1_000, 1_100, false)],
            ..Line::default()
        };
        let steady = Timeline::build(
            &lyrics(vec![line.clone()]),
            BuildOptions {
                merge: SyllableMerge::Steady,
                ..options()
            },
        );
        assert_eq!(steady.lines[0].words.len(), 2);
        let full = Timeline::build(
            &lyrics(vec![line]),
            BuildOptions {
                merge: SyllableMerge::Full,
                ..options()
            },
        );
        assert_eq!(full.lines[0].words.len(), 1);
        assert_eq!(full.lines[0].words[0].text, "abcdef");
    }

    #[test]
    fn graphemes_keep_combining_marks_and_viramas_with_their_cluster() {
        assert_eq!(graphemes("a\u{301}"), ["a\u{301}"]);
        assert_eq!(graphemes("👨‍👩‍👧").len(), 1);
        assert_eq!(graphemes("क\u{094D}ष").len(), 1);
        assert_eq!(graphemes("ab").len(), 2);
    }

    #[test]
    fn grapheme_count_matches_graphemes_without_building_them() {
        for text in [
            "",
            "ab",
            "a\u{301}",
            "👨‍👩‍👧",
            "क\u{094D}ष",
            "a\u{200D}b\u{200D}c",
            "hello world",
        ] {
            assert_eq!(grapheme_count(text), graphemes(text).len(), "{text:?}");
        }
    }

    #[test]
    fn run_starts_follow_glue_and_word_joiners() {
        let word = |text: &str, glued: bool| Word {
            text: text.into(),
            start: 0.0,
            end: 1.0,
            glued,
            letters: Vec::new(),
        };
        let words = [word("Hel", false), word("lo", true), word("world", false)];
        assert_eq!(run_starts(&words), [0, 0, 2]);
        // A dash or unspaced script starts a new word even when glued.
        let joined = [word("well-", false), word("known", true)];
        assert_eq!(run_starts(&joined), [0, 1]);
        let cjk = [word("你", false), word("好", true)];
        assert_eq!(run_starts(&cjk), [0, 1]);
    }
}
