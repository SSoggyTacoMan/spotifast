//! Spicy Lyrics Mobile's Refined Background, its default: a new still
//! picture fades in over the one before and settles from a slight zoom,
//! and a change of background type crossfades instead of cutting. Kawarp
//! already eases between covers and Cover Colors between colours; this
//! covers the still pictures and the type changes. Only the timeline lives
//! here, so it is tested without drawing.

use super::motion::Bezier;
use crate::settings::LyricsBackground;

/// A new layer fades in over `900ms cubic-bezier(0.45, 0, 0.25, 1)`...
pub(super) const FADE_S: f64 = 0.9;
const FADE: Bezier = Bezier(0.45, 0.0, 0.25, 1.0);
/// ...and a still picture settles from 1.035x over
/// `1400ms cubic-bezier(0.23, 1, 0.32, 1)`; the one beneath goes once it has.
pub(super) const SETTLE_S: f64 = 1.4;
pub(super) const SETTLE_FROM: f32 = 1.035;
const SETTLE: Bezier = Bezier(0.23, 1.0, 0.32, 1.0);

/// Whether `elapsed` seconds have run `span`, allowing for the rounding in
/// a clock reading's subtraction (2.9 - 2.0 is just under 0.9).
fn ran(elapsed: f64, span: f64) -> bool {
    elapsed + 1e-6 >= span
}

/// How far a layer `elapsed` seconds into its fade shows, 0..=1.
pub(super) fn fade(elapsed: f64) -> f32 {
    FADE.ease((elapsed / FADE_S).clamp(0.0, 1.0) as f32)
}

/// A still picture's zoom `elapsed` seconds after it began to show.
pub(super) fn settle(elapsed: f64) -> f32 {
    let t = SETTLE.ease((elapsed / SETTLE_S).clamp(0.0, 1.0) as f32);
    SETTLE_FROM + (1.0 - SETTLE_FROM) * t
}

/// The still background's pictures: the one shown, and the one coming in
/// over it, which starts its fade only once its artwork first paints, so a
/// picture still loading never fades in as a placeholder.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Still {
    pub shown: Option<String>,
    pub incoming: Option<Incoming>,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Incoming {
    pub url: String,
    /// When it first painted; `None` while its artwork loads.
    pub since: Option<f64>,
}

impl Still {
    /// Follows the picture wanted now. `None` (still looking it up) keeps
    /// what shows. A newer picture replaces one still coming in; one more
    /// than halfway in by then counts as shown.
    pub fn want(&mut self, target: Option<&str>, now: f64) {
        let Some(target) = target else { return };
        if self
            .incoming
            .as_ref()
            .is_some_and(|incoming| incoming.url == target)
        {
            return;
        }
        let incoming = self.incoming.take();
        if self.shown.as_deref() == Some(target) {
            return;
        }
        if let Some(incoming) = incoming
            && incoming.since.is_some_and(|since| fade(now - since) >= 0.5)
        {
            self.shown = Some(incoming.url);
        }
        self.incoming = Some(Incoming {
            url: target.to_owned(),
            since: None,
        });
    }

    /// The incoming picture's opacity and zoom at `now`.
    pub fn incoming_look(&self, now: f64) -> Option<(f32, f32)> {
        let incoming = self.incoming.as_ref()?;
        Some(match incoming.since {
            Some(since) => (fade(now - since), settle(now - since)),
            None => (0.0, SETTLE_FROM),
        })
    }

    /// The incoming picture painted at `now`: its fade starts the first time.
    pub fn painted(&mut self, now: f64) {
        if let Some(incoming) = &mut self.incoming
            && incoming.since.is_none()
        {
            incoming.since = Some(now);
        }
    }

    /// Whether the incoming picture is on the move. One whose artwork is
    /// still loading is not: nothing of it shows, and its arrival wakes the
    /// window.
    pub fn moving(&self) -> bool {
        self.incoming
            .as_ref()
            .is_some_and(|incoming| incoming.since.is_some())
    }

    /// Once the incoming picture has settled it is the one shown, and the
    /// one beneath is dropped.
    pub fn settle(&mut self, now: f64) {
        if self
            .incoming
            .as_ref()
            .and_then(|incoming| incoming.since)
            .is_some_and(|since| ran(now - since, SETTLE_S))
        {
            self.shown = self.incoming.take().map(|incoming| incoming.url);
        }
    }
}

/// The background type last drawn, and the one it is fading from.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Kind {
    last: Option<LyricsBackground>,
    from: Option<(LyricsBackground, f64)>,
}

impl Kind {
    /// Follows the chosen type: while a change fades in, the type it came
    /// from and how far the new one shows. The first type drawn shows at
    /// once; a change during a fade starts from the type it was heading to.
    pub fn follow(&mut self, kind: LyricsBackground, now: f64) -> Option<(LyricsBackground, f32)> {
        match self.last.replace(kind) {
            Some(last) if last != kind => self.from = Some((last, now)),
            _ => {}
        }
        let (from, since) = self.from?;
        let shown = fade(now - since);
        if ran(now - since, FADE_S) || from == kind {
            self.from = None;
            return None;
        }
        Some((from, shown))
    }
}

/// The order two types are drawn in while one fades into the other, and
/// how far the upper one shows. Kawarp is drawn on the graphics card with
/// no opacity of its own, so it always stays underneath at full strength
/// and the other type fades over it: in when Kawarp is the old type, out
/// when it is the new one.
pub(super) fn layers(
    from: LyricsBackground,
    to: LyricsBackground,
    shown: f32,
) -> (LyricsBackground, LyricsBackground, f32) {
    if to == LyricsBackground::Dynamic {
        (to, from, 1.0 - shown)
    } else {
        (from, to, shown)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_fade_and_settle_follow_mobiles_curves() {
        assert_eq!(fade(0.0), 0.0);
        assert!((fade(FADE_S) - 1.0).abs() < 1e-4);
        assert!(fade(0.45) > 0.5, "front-loaded like the CSS curve");
        assert!((settle(0.0) - SETTLE_FROM).abs() < 1e-4);
        assert!((settle(SETTLE_S) - 1.0).abs() < 1e-4);
        assert!(settle(0.3) < 1.0125, "most of the zoom goes early");
    }

    #[test]
    fn a_new_picture_waits_for_its_artwork_then_fades_over_the_old() {
        let mut still = Still::default();
        still.want(Some("a"), 0.0);
        assert_eq!(still.incoming_look(0.0), Some((0.0, SETTLE_FROM)));
        assert!(!still.moving(), "no frames while the artwork loads");
        // The first picture fades in too, once it paints.
        still.painted(1.0);
        assert!(still.moving());
        still.settle(1.0 + SETTLE_S);
        assert!(!still.moving(), "nor once it has settled");
        assert_eq!(still.shown.as_deref(), Some("a"));
        assert_eq!(still.incoming, None);

        still.want(Some("b"), 10.0);
        still.want(None, 10.5);
        assert_eq!(still.shown.as_deref(), Some("a"), "kept while b loads");
        assert_eq!(still.incoming_look(12.0), Some((0.0, SETTLE_FROM)));
        still.painted(12.0);
        still.painted(12.5);
        let (shown, zoom) = still.incoming_look(12.45).unwrap();
        assert!(shown > 0.5 && zoom < SETTLE_FROM);
        still.settle(12.0 + SETTLE_S - 0.01);
        assert_eq!(still.shown.as_deref(), Some("a"), "beneath until settled");
        still.settle(12.0 + SETTLE_S);
        assert_eq!(still.shown.as_deref(), Some("b"));
    }

    #[test]
    fn a_newer_picture_replaces_one_still_coming_in() {
        let mut still = Still {
            shown: Some("a".into()),
            incoming: None,
        };
        still.want(Some("b"), 0.0);
        still.painted(0.0);
        still.want(Some("c"), 0.1);
        assert_eq!(still.shown.as_deref(), Some("a"), "b had barely begun");
        still.painted(0.2);
        still.want(Some("d"), 0.9);
        assert_eq!(
            still.shown.as_deref(),
            Some("c"),
            "c was most of the way in"
        );
        assert_eq!(still.incoming.as_ref().map(|i| i.url.as_str()), Some("d"));
        still.want(Some("c"), 1.0);
        assert_eq!(still.incoming, None, "back to the picture shown");
    }

    #[test]
    fn a_type_change_crossfades_with_kawarp_kept_beneath() {
        use LyricsBackground::{Colors, Cover, Dynamic};
        let mut kind = Kind::default();
        assert_eq!(
            kind.follow(Dynamic, 0.0),
            None,
            "the first type shows at once"
        );
        assert_eq!(kind.follow(Dynamic, 1.0), None);
        let (from, shown) = kind.follow(Cover, 2.0).unwrap();
        assert_eq!((from, shown), (Dynamic, 0.0));
        assert_eq!(layers(from, Cover, 0.3), (Dynamic, Cover, 0.3));
        assert!(kind.follow(Cover, 2.5).is_some());
        assert_eq!(kind.follow(Cover, 2.0 + FADE_S), None, "done after 900 ms");

        let (from, _) = kind.follow(Dynamic, 5.0).unwrap();
        assert_eq!(layers(from, Dynamic, 0.3), (Dynamic, Cover, 0.7));
        let (from, _) = kind.follow(Colors, 5.2).unwrap();
        assert_eq!(from, Dynamic, "from where it was heading");
        assert_eq!(layers(Cover, Colors, 0.4), (Cover, Colors, 0.4));
    }
}
