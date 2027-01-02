//! Which of Apple's SF Symbols stands in for each of the app's icons on
//! macOS, and how its picture fits the icon's box.
//!
//! Apple lets an app draw its symbols on Apple's systems but not ship them,
//! so nothing of theirs is in RustiSpot: this names them, and
//! `mac_symbols.rs` asks AppKit to draw them while the app runs. An icon
//! without a symbol here, or whose symbol this macOS does not have, keeps
//! RustiSpot's own drawing. Other systems use none of this.

use egui::load::SizeHint;
use egui::{Color32, ColorImage, Vec2};

use crate::theme::Icon;

/// A symbol's name in Apple's catalogue, and how large it is drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Symbol {
    pub name: &'static str,
    /// The symbol whose picture sets this one's size and place. Its own,
    /// except for a family that must not move as one follows another.
    pub sized_like: &'static str,
    /// The point size it is set at, as a share of the box.
    ratio: f64,
    /// How far right of the middle it stands, as a share of the box.
    shift: f64,
}

/// How large symbols are set, which makes them as large as the icons they
/// replace.
const RATIO: f64 = 0.92;
/// Play and pause, whose pictures fill more of their point size. This makes
/// them 17/24 of the box tall, like the shapes `ui::lyrics::glyph` turns
/// into each other between them.
const PLAY_RATIO: f64 = 0.84;
/// No symbol fills more of its box than this.
const LARGEST: f64 = 0.94;
/// How far right of the middle RustiSpot's own play triangle stands, which
/// [`crate::theme::play_glyph_offset`] counts on.
const PLAY_SHIFT: f64 = 1.0 / 24.0;

/// The symbol for `icon`, or `None` to keep RustiSpot's own.
pub(crate) fn symbol(icon: Icon) -> Option<Symbol> {
    let name = name(icon)?;
    let sized_like = match icon {
        // The speaker stays where it is as its waves come and go.
        Icon::Volume | Icon::Volume1 | Icon::Volume2 | Icon::VolumeX => "speaker.wave.2",
        _ => name,
    };
    let (ratio, shift) = match icon {
        Icon::Play | Icon::PlayFilled => (PLAY_RATIO, PLAY_SHIFT),
        Icon::Pause | Icon::PauseFilled => (PLAY_RATIO, 0.0),
        _ => (RATIO, 0.0),
    };
    Some(Symbol {
        name,
        sized_like,
        ratio,
        shift,
    })
}

fn name(icon: Icon) -> Option<&'static str> {
    Some(match icon {
        // Apple keeps its AirPlay, iPad and Safari symbols for its own
        // products, and RustiSpot means Cast, any tablet and browsing.
        Icon::Cast | Icon::Tablet | Icon::Compass => return None,
        // Nothing in the catalogue says the same.
        Icon::ShuffleSmart
        | Icon::ChevronsDownUp
        | Icon::GripVertical
        | Icon::Loader
        | Icon::Suggestion => return None,

        Icon::ArrowLeft => "arrow.left",
        Icon::ArrowLeftRight => "arrow.left.arrow.right",
        Icon::ArrowRight => "arrow.right",
        Icon::AudioLines => "waveform",
        Icon::BadgeCheck => "checkmark.seal",
        Icon::Bookmark => "bookmark",
        Icon::BookmarkFilled => "bookmark.fill",
        Icon::Car => "car",
        Icon::Check => "checkmark",
        Icon::ChevronDown => "chevron.down",
        Icon::ChevronLeft => "chevron.left",
        Icon::ChevronRight => "chevron.right",
        Icon::ChevronUp => "chevron.up",
        Icon::ChevronsUpDown => "chevron.up.chevron.down",
        Icon::CircleAlert => "exclamationmark.circle",
        Icon::CircleCheck => "checkmark.circle",
        Icon::CirclePlay => "play.circle",
        Icon::CirclePlus => "plus.circle",
        Icon::CircleX => "xmark.circle",
        Icon::Clock => "clock",
        Icon::Copy => "doc.on.doc",
        Icon::CornerDownLeft => "return",
        Icon::Disc => "square.stack",
        Icon::Ellipsis => "ellipsis",
        Icon::Expand | Icon::Maximize => "arrow.up.left.and.arrow.down.right",
        Icon::Eye => "eye",
        Icon::EyeOff => "eye.slash",
        Icon::ExternalLink => "arrow.up.right.square",
        Icon::Gamepad => "gamecontroller",
        Icon::Globe => "globe",
        Icon::Headphones => "headphones",
        Icon::Heart => "heart",
        Icon::HeartFilled => "heart.fill",
        Icon::House => "house",
        Icon::Info => "info.circle",
        Icon::Laptop => "laptopcomputer",
        Icon::Library => "books.vertical",
        Icon::Languages => "translate",
        Icon::LayoutGrid => "square.grid.2x2",
        Icon::LayoutList | Icon::ListVideo => "list.bullet",
        Icon::ListEnd => "text.line.last.and.arrowtriangle.forward",
        Icon::ListMusic => "music.note.list",
        Icon::ListPlus => "text.badge.plus",
        Icon::Image => "photo",
        Icon::LayoutPanelTop => "rectangle.topthird.inset.filled",
        Icon::Lock => "lock",
        Icon::MaximizeScreen => "viewfinder",
        Icon::LogOut => "rectangle.portrait.and.arrow.right",
        Icon::Mic => "mic",
        Icon::Minus => "minus",
        Icon::Monitor => "display",
        Icon::Moon => "moon",
        Icon::Music => "music.note",
        Icon::Pause => "pause",
        Icon::PauseFilled => "pause.fill",
        Icon::PanelLeft => "sidebar.left",
        Icon::PanelRightClose | Icon::PanelRightOpen => "sidebar.right",
        Icon::PictureInPicture => "pip",
        Icon::Pin => "pin",
        Icon::PinOff => "pin.slash",
        Icon::Pencil => "pencil",
        Icon::Play => "play",
        Icon::PlayFilled => "play.fill",
        Icon::Plus => "plus",
        Icon::Radio => "dot.radiowaves.left.and.right",
        Icon::Refresh => "arrow.clockwise",
        Icon::Repeat => "repeat",
        Icon::Repeat1 => "repeat.1",
        Icon::Search => "magnifyingglass",
        Icon::Settings => "gearshape",
        Icon::Shrink => "arrow.down.right.and.arrow.up.left",
        Icon::Shuffle => "shuffle",
        Icon::SkipBack => "backward.end",
        Icon::SkipBackFilled => "backward.fill",
        // Only "Play next" in the menus draws this one.
        Icon::SkipForward => "text.line.first.and.arrowtriangle.forward",
        Icon::SkipForwardFilled => "forward.fill",
        Icon::Smartphone => "smartphone",
        Icon::Sparkles => "sparkles",
        Icon::Speaker => "hifispeaker",
        Icon::Square => "square",
        Icon::SquarePen => "square.and.pencil",
        Icon::Sun => "sun.max",
        Icon::Trash => "trash",
        Icon::TrendingUp => "chart.line.uptrend.xyaxis",
        Icon::Tv => "tv",
        Icon::User => "person",
        Icon::Users => "person.2",
        Icon::Volume => "speaker",
        Icon::Volume1 => "speaker.wave.1",
        Icon::Volume2 => "speaker.wave.2",
        Icon::VolumeX => "speaker.slash",
        Icon::Watch => "watch.analog",
        Icon::WifiOff => "wifi.slash",
        Icon::X => "xmark",
        Icon::Zap => "bolt",
    })
}

/// A drawn symbol as AppKit measures it, in points from its bottom left.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Measured {
    pub height: f64,
    /// The marks themselves, without the margins Apple leaves around them:
    /// left, bottom, right, top.
    pub ink: [f64; 4],
}

/// Where a symbol goes in its box, in pixels from the bottom left.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Place {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl Symbol {
    /// Places the symbol, `width` by `height` at `point_size`, in a box of
    /// `side` pixels. `like` measures [`Symbol::sized_like`] at the same
    /// point size: its marks are what fits and centres in the box.
    pub(crate) fn place(
        &self,
        (width, height): (f64, f64),
        like: &Measured,
        point_size: f64,
        side: f64,
    ) -> Place {
        let [left, bottom, right, top] = like.ink;
        let longest = (right - left).max(top - bottom).max(1.0);
        let scale = (side * self.ratio / point_size).min(side * LARGEST / longest);
        Place {
            x: side * (0.5 + self.shift) - (left + right) / 2.0 * scale,
            // Symbols of one family share a middle line, not a foot.
            y: side / 2.0 - ((bottom + top) / 2.0 + (height - like.height) / 2.0) * scale,
            width: width * scale,
            height: height * scale,
        }
    }
}

/// A square mask of `from` pixels a side made `to` a side, each new pixel
/// the average of what it covers.
pub(crate) fn shrink(mask: &[u8], from: usize, to: usize) -> Vec<u8> {
    let covered = |index: usize| {
        let ratio = from as f32 / to as f32;
        let (start, end) = (index as f32 * ratio, (index + 1) as f32 * ratio);
        (start as usize..(end.ceil() as usize).min(from)).map(move |source| {
            let share = end.min((source + 1) as f32) - start.max(source as f32);
            (source, share.max(0.0) / ratio)
        })
    };
    let mut rows = vec![0.0_f32; to * from];
    for y in 0..from {
        for x in 0..to {
            rows[y * to + x] = covered(x)
                .map(|(source, share)| f32::from(mask[y * from + source]) * share)
                .sum();
        }
    }
    let mut small = vec![0; to * to];
    for y in 0..to {
        for x in 0..to {
            let sum: f32 = covered(y)
                .map(|(source, share)| rows[source * to + x] * share)
                .sum();
            small[y * to + x] = sum.round() as u8;
        }
    }
    small
}

/// The picture for the icon at `uri` drawn at `hint`, white for its tint to
/// colour. `draw` draws an icon's mask at a number of pixels a side. `None`
/// leaves the icon to RustiSpot's own drawing.
pub(crate) fn image(
    uri: &str,
    hint: SizeHint,
    draw: impl FnOnce(Icon, usize) -> Option<Vec<u8>>,
) -> Option<ColorImage> {
    let SizeHint::Size { width, height, .. } = hint else {
        return None;
    };
    if width != height || width == 0 {
        return None;
    }
    let icon = Icon::ALL.iter().copied().find(|icon| icon.uri() == uri)?;
    let side = width as usize;
    let mask = draw(icon, side)?;
    let pixels = mask.into_iter().map(Color32::from_white_alpha).collect();
    // The grid every icon file is drawn on.
    Some(ColorImage::new([side, side], pixels).with_source_size(Vec2::splat(24.0)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square(side: u32) -> SizeHint {
        SizeHint::Size {
            width: side,
            height: side,
            maintain_aspect_ratio: true,
        }
    }

    /// Every icon either names a symbol or is one of the few that keep
    /// RustiSpot's drawing on purpose.
    #[test]
    fn every_icon_has_a_symbol_or_keeps_its_own_drawing() {
        let own: Vec<Icon> = Icon::ALL
            .iter()
            .copied()
            .filter(|icon| symbol(*icon).is_none())
            .collect();
        assert_eq!(
            own,
            [
                Icon::Cast,
                Icon::ChevronsDownUp,
                Icon::Compass,
                Icon::GripVertical,
                Icon::Loader,
                Icon::ShuffleSmart,
                Icon::Suggestion,
                Icon::Tablet,
            ]
        );
        for icon in Icon::ALL {
            if let Some(symbol) = symbol(*icon) {
                assert!(
                    !symbol.name.is_empty()
                        && symbol.name.bytes().all(|byte| byte.is_ascii_lowercase()
                            || byte.is_ascii_digit()
                            || byte == b'.'),
                    "{icon:?}: {}",
                    symbol.name
                );
            }
        }
        // States that replace each other must not look the same.
        for (one, other) in [
            (Icon::Heart, Icon::HeartFilled),
            (Icon::Bookmark, Icon::BookmarkFilled),
            (Icon::PlayFilled, Icon::PauseFilled),
            (Icon::Repeat, Icon::Repeat1),
            (Icon::Pin, Icon::PinOff),
            (Icon::Eye, Icon::EyeOff),
            (Icon::Expand, Icon::Shrink),
            (Icon::Volume, Icon::Volume1),
            (Icon::Volume1, Icon::Volume2),
            (Icon::Volume2, Icon::VolumeX),
            (Icon::SkipForward, Icon::ListEnd),
        ] {
            assert_ne!(symbol(one), symbol(other), "{one:?} and {other:?}");
        }
    }

    /// An icon whose symbol cannot be drawn is left to its own file, one at
    /// a time, and so is every picture that is not one of the app's icons.
    #[test]
    fn a_missing_symbol_leaves_the_icon_to_its_file() {
        let draw = |icon: Icon, side: usize| {
            (icon != Icon::Languages && symbol(icon).is_some()).then(|| vec![128; side * side])
        };
        assert!(image(Icon::Languages.uri(), square(18), draw).is_none());
        assert!(image(Icon::Cast.uri(), square(18), draw).is_none());
        assert!(image("bytes://someone-elses.svg", square(18), draw).is_none());
        assert!(image(Icon::Heart.uri(), square(0), draw).is_none());
        assert!(image(Icon::Heart.uri(), SizeHint::default(), draw).is_none());

        let heart = image(Icon::Heart.uri(), square(18), draw).unwrap();
        assert_eq!([heart.width(), heart.height()], [18, 18]);
        assert_eq!(heart.source_size(), Vec2::splat(24.0));
        assert!(
            heart
                .pixels()
                .iter()
                .all(|pixel| *pixel == Color32::from_white_alpha(128))
        );
    }

    /// Marks sit in the middle of the box and inside it, whatever margins
    /// the symbol comes with. Play stands where RustiSpot's own does.
    #[test]
    fn symbols_are_centred_in_their_box() {
        let side = 48.0;
        let like = Measured {
            height: 102.0,
            ink: [12.0, 9.0, 89.0, 93.0],
        };
        for (icon, shift) in [(Icon::Heart, 0.0), (Icon::PlayFilled, side / 24.0)] {
            let place = symbol(icon)
                .unwrap()
                .place((91.0, like.height), &like, 100.0, side);
            let scale = place.width / 91.0;
            let [left, bottom, right, top] = like.ink.map(|edge| edge * scale);
            let (left, right) = (place.x + left, place.x + right);
            let (bottom, top) = (place.y + bottom, place.y + top);
            assert!(((left + right) / 2.0 - side / 2.0 - shift).abs() < 1e-9);
            assert!(((bottom + top) / 2.0 - side / 2.0).abs() < 1e-9);
            assert!(left >= 0.0 && right <= side && bottom >= 0.0 && top <= side);
        }
        // One far wider than its point size still fits.
        let wide = Measured {
            height: 60.0,
            ink: [5.0, 5.0, 255.0, 55.0],
        };
        let place = symbol(Icon::Ellipsis)
            .unwrap()
            .place((260.0, 60.0), &wide, 100.0, side);
        assert!((250.0 * place.width / 260.0 - side * LARGEST).abs() < 1e-9);
    }

    /// The speaker itself does not move as the volume adds and drops waves.
    #[test]
    fn the_speaker_stays_put_as_its_waves_change() {
        let waves = Measured {
            height: 105.0,
            ink: [15.0, 9.0, 128.0, 96.0],
        };
        let at = |icon: Icon, width: f64, height: f64| {
            let symbol = symbol(icon).unwrap();
            assert_eq!(symbol.sized_like, "speaker.wave.2");
            symbol.place((width, height), &waves, 100.0, 36.0)
        };
        let two = at(Icon::Volume2, 144.0, 105.0);
        let none = at(Icon::Volume, 102.0, 105.0);
        assert_eq!((none.x, none.y, none.height), (two.x, two.y, two.height));
        // A taller picture of the same family keeps the middle line.
        let muted = at(Icon::VolumeX, 108.0, 125.0);
        assert!((muted.y + muted.height / 2.0 - two.y - two.height / 2.0).abs() < 1e-9);
    }

    #[test]
    fn a_shrunk_mask_keeps_its_weight() {
        assert!(shrink(&[255; 49], 7, 3).iter().all(|pixel| *pixel == 255));
        assert_eq!(shrink(&[9, 8, 7, 6], 2, 2), [9, 8, 7, 6]);
        // The left half, over a middle column that is half covered.
        let half: Vec<u8> = (0..36)
            .map(|index| if index % 6 < 3 { 200 } else { 0 })
            .collect();
        assert_eq!(shrink(&half, 6, 3), [200, 100, 0].repeat(3));
    }
}
