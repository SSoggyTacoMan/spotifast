//! Draws SF Symbols through AppKit, as masks the interface tints.
//!
//! Each symbol is drawn once, large, on a thread of its own as the app
//! starts. The sizes the interface asks for are made from that drawing, so
//! a new size, another display's scale or a rebuilt texture costs no more
//! calls into AppKit. Which symbol stands for which icon is in
//! `symbols.rs`. Everything here happens in memory: no symbol is saved.

use std::sync::{LazyLock, OnceLock};

use objc2::AnyThread as _;
use objc2::rc::{Retained, autoreleasepool};
use objc2_app_kit::{
    NSBitmapImageRep, NSCompositingOperation, NSDeviceRGBColorSpace, NSFontWeightMedium,
    NSGraphicsContext, NSImage, NSImageSymbolConfiguration,
};
use objc2_foundation::{NSPoint, NSRect, NSSize, NSString};

use crate::symbols::{self, Measured, Symbol};
use crate::theme::Icon;

/// The point size symbols are asked for and measured at.
const POINT_SIZE: f64 = 100.0;
/// How many pixels a side the drawing kept for each symbol has.
const KEPT_SIDE: usize = 192;
/// The faintest mark that counts as part of a symbol when it is measured.
const FAINTEST: u8 = 16;

/// The drawing of each of [`Icon::ALL`], `None` where there is no symbol.
static KEPT: LazyLock<Vec<OnceLock<Option<Vec<u8>>>>> =
    LazyLock::new(|| Icon::ALL.iter().map(|_| OnceLock::new()).collect());

/// Draws every symbol ahead of its first use, away from the main thread.
/// The first lookup opens Apple's catalogue, which takes over a tenth of a
/// second.
pub(crate) fn warm_up() {
    let drawing = std::thread::Builder::new()
        .name("sf-symbols".into())
        .spawn(|| {
            for index in 0..Icon::ALL.len() {
                kept(index);
            }
        });
    if let Err(error) = drawing {
        log::debug!("symbols are drawn as they are needed: {error}");
    }
}

/// The mask of `icon`'s symbol at `side` pixels a side, top row first.
/// `None` where it has none or this macOS does not know it.
pub(crate) fn mask(icon: Icon, side: usize) -> Option<Vec<u8>> {
    // Close to the kept size or past it, shrinking would blur.
    if side * 2 > KEPT_SIDE {
        return draw(&symbols::symbol(icon)?, side);
    }
    let index = Icon::ALL.iter().position(|other| *other == icon)?;
    Some(symbols::shrink(kept(index)?, KEPT_SIDE, side))
}

fn kept(index: usize) -> Option<&'static [u8]> {
    KEPT.get(index)?
        .get_or_init(|| draw(&symbols::symbol(Icon::ALL[index])?, KEPT_SIDE))
        .as_deref()
}

fn draw(symbol: &Symbol, side: usize) -> Option<Vec<u8>> {
    autoreleasepool(|_| {
        let image = load(symbol.name)?;
        let like = if symbol.sized_like == symbol.name {
            measure(&image)?
        } else {
            let sized_like = load(symbol.sized_like)?;
            measure(&sized_like)?
        };
        let size = image.size();
        let place = symbol.place((size.width, size.height), &like, POINT_SIZE, side as f64);
        alpha(&image, side, side, place.into())
    })
}

/// The symbol called `name`, or `None` if this macOS has no such symbol.
fn load(name: &str) -> Option<Retained<NSImage>> {
    let image = NSImage::imageWithSystemSymbolName_accessibilityDescription(
        &NSString::from_str(name),
        None,
    )?;
    // SAFETY: a constant AppKit defines.
    let weight = unsafe { NSFontWeightMedium };
    let configuration =
        NSImageSymbolConfiguration::configurationWithPointSize_weight(POINT_SIZE, weight);
    image.imageWithSymbolConfiguration(&configuration)
}

/// Draws `image` at its own size to find where its marks are.
fn measure(image: &NSImage) -> Option<Measured> {
    let size = image.size();
    let (width, height) = (size.width.ceil() as usize, size.height.ceil() as usize);
    let whole = NSRect::new(NSPoint::new(0.0, 0.0), size);
    let pixels = alpha(image, width, height, whole)?;
    let marked = |x: usize, y: usize| pixels[y * width + x] > FAINTEST;
    let columns = || (0..width).filter(move |x| (0..height).any(|y| marked(*x, y)));
    let rows = || (0..height).filter(move |y| (0..width).any(|x| marked(x, *y)));
    Some(Measured {
        height: size.height,
        // Rows run down and AppKit's points run up.
        ink: [
            columns().next()? as f64,
            (height - 1 - rows().next_back()?) as f64,
            (columns().next_back()? + 1) as f64,
            (height - rows().next()?) as f64,
        ],
    })
}

/// How much of each pixel `image` covers, drawn in `place` on a clear
/// bitmap of its own, top row first.
fn alpha(image: &NSImage, width: usize, height: usize, place: NSRect) -> Option<Vec<u8>> {
    if width == 0 || height == 0 {
        return None;
    }
    // SAFETY: no planes are given, so AppKit allocates the bitmap itself,
    // cleared and in the layout asked for: four bytes a pixel, alpha last.
    let bitmap = unsafe {
        NSBitmapImageRep::initWithBitmapDataPlanes_pixelsWide_pixelsHigh_bitsPerSample_samplesPerPixel_hasAlpha_isPlanar_colorSpaceName_bytesPerRow_bitsPerPixel(
            NSBitmapImageRep::alloc(),
            std::ptr::null_mut(),
            width as isize,
            height as isize,
            8,
            4,
            true,
            false,
            NSDeviceRGBColorSpace,
            0,
            0,
        )
    }?;
    let context = NSGraphicsContext::graphicsContextWithBitmapImageRep(&bitmap)?;
    // The current context belongs to this thread, so a window being drawn
    // on the main one is not disturbed.
    NSGraphicsContext::saveGraphicsState_class();
    NSGraphicsContext::setCurrentContext(Some(&context));
    image.drawInRect_fromRect_operation_fraction(
        place,
        NSRect::ZERO,
        NSCompositingOperation::SourceOver,
        1.0,
    );
    NSGraphicsContext::restoreGraphicsState_class();

    let stride = usize::try_from(bitmap.bytesPerRow()).ok()?;
    let data = bitmap.bitmapData();
    if data.is_null() || stride < width * 4 {
        return None;
    }
    // SAFETY: the bitmap holds `height` rows of `stride` bytes and outlives
    // the slice, and nothing draws into it any more.
    let bytes = unsafe { std::slice::from_raw_parts(data, stride * height) };
    Some(
        bytes
            .chunks_exact(stride)
            .flat_map(|row| row[..width * 4].iter().skip(3).step_by(4).copied())
            .collect(),
    )
}

impl From<symbols::Place> for NSRect {
    fn from(place: symbols::Place) -> Self {
        NSRect::new(
            NSPoint::new(place.x, place.y),
            NSSize::new(place.width, place.height),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A symbol this macOS has comes out centred and inside its box, at a
    /// small size and at one drawn on its own.
    #[test]
    fn a_symbol_is_drawn_in_the_middle_of_its_box() {
        for side in [18, 200] {
            let pixels = mask(Icon::Search, side).expect("macOS has a magnifying glass");
            assert_eq!(pixels.len(), side * side);
            let marked: Vec<(usize, usize)> = (0..side * side)
                .filter(|index| pixels[*index] > 60)
                .map(|index| (index % side, index / side))
                .collect();
            let span = |axis: fn(&(usize, usize)) -> usize| {
                let first = marked.iter().map(axis).min().unwrap();
                let last = marked.iter().map(axis).max().unwrap();
                (first, side - 1 - last)
            };
            for (before, after) in [span(|at| at.0), span(|at| at.1)] {
                assert!(before.abs_diff(after) <= 1, "{side}: {before} and {after}");
                assert!(before * 5 < side, "{side}: {before} pixels of margin");
            }
        }
    }

    #[test]
    fn a_symbol_this_macos_lacks_is_none() {
        assert!(load("rustispot.no.such.symbol").is_none());
        assert!(mask(Icon::Cast, 18).is_none());
        assert!(mask(Icon::Cast, 200).is_none());
    }
}
