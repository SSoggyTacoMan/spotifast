//! The AppKit half of [`super`]: an `NSMenu` opened over the window.
//!
//! An open menu runs the run loop itself until it closes. It is opened by a
//! timer on the run loop's next turn, as [`crate::system_sheet`] opens its
//! sheets, so none of the app's own code is waiting underneath: winit's
//! events, and so playback and the lyrics, go on while it is open.

use std::cell::RefCell;

use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{
    NSAppearance, NSAppearanceCustomization, NSAppearanceNameAqua, NSAppearanceNameDarkAqua,
    NSImage, NSMenu, NSMenuItem,
};
use objc2_foundation::{NSObject, NSPoint, NSString};

use super::Line;
use crate::system_sheet::in_view;
use crate::system_sheet::platform::{soon, window};

type Answer = Box<dyn Fn(Option<usize>)>;

// What the items send their choice to.
define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "RustiSpotMenuTarget"]
    #[ivars = Answer]
    struct Target;

    impl Target {
        #[unsafe(method(choose:))]
        fn choose(&self, item: &NSMenuItem) {
            if let Ok(tag) = usize::try_from(item.tag()) {
                (self.ivars())(Some(tag));
            }
        }
    }
);

impl Target {
    fn new(mtm: MainThreadMarker, answer: Answer) -> Retained<Self> {
        let this = mtm.alloc::<Self>().set_ivars(answer);
        // SAFETY: `NSObject`'s own initializer, on a new object.
        unsafe { msg_send![super(this), init] }
    }
}

struct Open {
    menu: Retained<NSMenu>,
    /// The items do not keep their target alive.
    _target: Retained<Target>,
}

thread_local! {
    /// The menu, from the moment it is asked for until the next one, which
    /// outlasts anything AppKit still has to say about it.
    static OPEN: RefCell<Option<Open>> = const { RefCell::new(None) };
}

/// Opens a menu with its top left corner at `at`, in window points. `answer`
/// gets the tag of the item chosen, and nothing when the menu closes. False
/// when there is no window to open it in.
pub fn open(
    lines: Vec<Line>,
    at: egui::Pos2,
    dark: bool,
    answer: impl Fn(Option<usize>) + 'static,
) -> bool {
    let Some(mtm) = MainThreadMarker::new() else {
        return false;
    };
    let Some(view) = window(mtm).and_then(|window| window.contentView()) else {
        return false;
    };
    let target = Target::new(mtm, Box::new(answer));
    // The app's own theme, which can differ from the system's.
    // SAFETY: both names are constants AppKit exports.
    let appearance = NSAppearance::appearanceNamed(unsafe {
        if dark {
            NSAppearanceNameDarkAqua
        } else {
            NSAppearanceNameAqua
        }
    });
    let menu = build(mtm, &lines, &target, appearance.as_deref());
    OPEN.set(Some(Open {
        menu: menu.clone(),
        _target: target.clone(),
    }));
    soon(mtm, move || {
        // Dismissed before it was up.
        if !OPEN.with_borrow(|open| open.as_ref().is_some_and(|open| open.menu == menu)) {
            return;
        }
        let at = in_view(
            egui::Rect::from_min_max(at, at),
            view.bounds().size.height as f32,
            view.isFlipped(),
        );
        let at = NSPoint::new(at.left().into(), at.top().into());
        // Returns when the menu has closed. Nothing is borrowed here.
        menu.popUpMenuPositioningItem_atLocation_inView(None, at, Some(&view));
        (target.ivars())(None);
    });
    true
}

fn build(
    mtm: MainThreadMarker,
    lines: &[Line],
    target: &Target,
    appearance: Option<&NSAppearance>,
) -> Retained<NSMenu> {
    let menu = NSMenu::initWithTitle(mtm.alloc(), &NSString::new());
    // Otherwise AppKit enables what the target answers to, which is all.
    menu.setAutoenablesItems(false);
    menu.setAppearance(appearance);
    for line in lines {
        let shown = match line {
            Line::Separator => NSMenuItem::separatorItem(mtm),
            Line::Heading(words) => item(mtm, words, None, false),
            Line::Item { label, symbol, tag } => {
                let shown = item(mtm, label, *symbol, tag.is_some());
                if let Some(tag) = tag.and_then(|tag| isize::try_from(tag).ok()) {
                    shown.setTag(tag);
                    let target: &AnyObject = target;
                    // SAFETY: the target has `choose:`, which takes the item,
                    // and is kept for as long as the menu is.
                    unsafe {
                        shown.setAction(Some(sel!(choose:)));
                        shown.setTarget(Some(target));
                    }
                }
                shown
            }
            Line::Submenu {
                label,
                symbol,
                lines,
            } => {
                let shown = item(mtm, label, *symbol, true);
                shown.setSubmenu(Some(&build(mtm, lines, target, appearance)));
                shown
            }
        };
        menu.addItem(&shown);
    }
    menu
}

fn item(
    mtm: MainThreadMarker,
    label: &str,
    symbol: Option<&str>,
    enabled: bool,
) -> Retained<NSMenuItem> {
    // SAFETY: it has no action yet.
    let item = unsafe {
        NSMenuItem::initWithTitle_action_keyEquivalent(
            mtm.alloc(),
            &NSString::from_str(label),
            None,
            &NSString::new(),
        )
    };
    item.setEnabled(enabled);
    // None on a system older than the symbol, which leaves the words.
    let image = symbol.and_then(|name| {
        NSImage::imageWithSystemSymbolName_accessibilityDescription(&NSString::from_str(name), None)
    });
    item.setImage(image.as_deref());
    item
}

/// Closes the menu. It answers only that it closed.
pub fn dismiss() {
    // Out of the cell first: AppKit can call back into the app.
    if let Some(open) = OPEN.take() {
        open.menu.cancelTrackingWithoutAnimation();
    }
}
