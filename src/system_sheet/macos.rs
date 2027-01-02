//! The AppKit half of [`super`]: an `NSAlert` sheet and the share sheet.
//!
//! Both are opened by a timer that fires on the run loop's next turn, not
//! from inside the app's own pass: winit is still handling an event then, and
//! AppKit would send it more from within the call. Nothing here runs a modal
//! loop of its own.

use std::cell::{Cell, RefCell};
use std::ptr::{self, NonNull};

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{AnyThread, MainThreadMarker};
use objc2_app_kit::{
    NSAlert, NSApplication, NSButton, NSEvent, NSEventMask, NSEventModifierFlags, NSModalResponse,
    NSSharingServicePicker, NSWindow,
};
use objc2_foundation::{NSArray, NSPoint, NSRect, NSRectEdge, NSSize, NSString, NSTimer, NSURL};

use super::{Key, Question, Shared, in_view, pressed};

/// `kVK_Escape`.
const ESCAPE: u16 = 53;

struct Open {
    id: u64,
    alert: Retained<NSAlert>,
    parent: Retained<NSWindow>,
}

thread_local! {
    /// The question's sheet, from the moment it is asked until it closes.
    static OPEN: RefCell<Option<Open>> = const { RefCell::new(None) };
    /// The last share sheet. AppKit does not promise to keep it alive.
    static PICKER: RefCell<Option<Retained<NSSharingServicePicker>>> =
        const { RefCell::new(None) };
}

/// Runs `work` on the main run loop's next turn.
pub fn soon(_: MainThreadMarker, work: impl FnOnce() + 'static) {
    let work = Cell::new(Some(work));
    let block = RcBlock::new(move |_: NonNull<NSTimer>| {
        if let Some(work) = work.take() {
            work();
        }
    });
    // SAFETY: the block must be sendable because a timer can be handed to
    // another thread's run loop. This one is scheduled on the run loop of
    // the thread it is made on, the main one, and never leaves it.
    unsafe {
        NSTimer::scheduledTimerWithTimeInterval_repeats_block(0.0, false, &block);
    }
}

fn usable(window: &NSWindow) -> bool {
    window.canBecomeMainWindow() && window.isVisible() && !window.isMiniaturized()
}

/// The app's window: the main one, or the one showing while another app is in
/// front. Not the notch card or the menu-bar player, which are panels.
pub fn window(mtm: MainThreadMarker) -> Option<Retained<NSWindow>> {
    let app = NSApplication::sharedApplication(mtm);
    app.mainWindow()
        .filter(|window| usable(window))
        .or_else(|| app.windows().iter().find(|window| usable(window)))
}

/// Puts `question` on the window. `answer` gets the index of the button
/// pressed, or nothing when the sheet closed without one. False when there is
/// no window to put it on.
pub fn ask(id: u64, question: &Question, answer: impl Fn(Option<usize>) + 'static) -> bool {
    let Some(mtm) = MainThreadMarker::new() else {
        return false;
    };
    let Some(parent) = window(mtm) else {
        return false;
    };
    let alert = NSAlert::new(mtm);
    alert.setMessageText(&NSString::from_str(&question.title));
    alert.setInformativeText(&NSString::from_str(&question.paragraphs.join("\n\n")));
    let mut cancel = None;
    for (index, button) in question.buttons.iter().enumerate() {
        let shown = alert.addButtonWithTitle(&NSString::from_str(&button.label));
        // Always set: AppKit gives Return to the first button, and Escape
        // only to one that says "Cancel" in English.
        shown.setKeyEquivalent(&NSString::from_str(match question.key(index) {
            Key::Return => "\r",
            Key::Escape => "\u{1b}",
            Key::None => "",
        }));
        shown.setHasDestructiveAction(button.destructive);
        shown.setEnabled(button.enabled);
        if question.escape_presses() == Some(index) {
            cancel = Some(shown);
        }
    }
    OPEN.set(Some(Open {
        id,
        alert: alert.clone(),
        parent: parent.clone(),
    }));
    soon(mtm, move || {
        // Taken down before it was up.
        if !OPEN.with_borrow(|open| open.as_ref().is_some_and(|open| open.id == id)) {
            return;
        }
        let monitor =
            Cell::new(cancel.and_then(|cancel| escape_presses(cancel, alert.window(), mtm)));
        let closed = RcBlock::new(move |response: NSModalResponse| {
            if let Some(monitor) = monitor.take() {
                // SAFETY: it is what adding the monitor returned, and it is
                // removed once.
                unsafe { NSEvent::removeMonitor(&monitor) };
            }
            OPEN.with_borrow_mut(|open| {
                if open.as_ref().is_some_and(|open| open.id == id) {
                    *open = None;
                }
            });
            answer(pressed(response));
        });
        alert.beginSheetModalForWindow_completionHandler(&parent, Some(&closed));
    });
    true
}

/// Makes Escape and Command-period press `cancel` while `sheet` has the
/// keyboard. Returns what removes it again.
fn escape_presses(
    cancel: Retained<NSButton>,
    sheet: Retained<NSWindow>,
    mtm: MainThreadMarker,
) -> Option<Retained<AnyObject>> {
    let block = RcBlock::new(move |event: NonNull<NSEvent>| -> *mut NSEvent {
        // SAFETY: AppKit hands the monitor a live event for the call.
        let key = unsafe { event.as_ref() };
        let period = || {
            key.modifierFlags().contains(NSEventModifierFlags::Command)
                && key
                    .charactersIgnoringModifiers()
                    .is_some_and(|typed| typed.to_string() == ".")
        };
        if key.window(mtm).is_some_and(|window| window == sheet)
            && (key.keyCode() == ESCAPE || period())
        {
            // SAFETY: no sender is needed.
            unsafe { cancel.performClick(None) };
            return ptr::null_mut();
        }
        event.as_ptr()
    });
    // SAFETY: the block returns the event it was given, or null to stop it.
    unsafe { NSEvent::addLocalMonitorForEventsMatchingMask_handler(NSEventMask::KeyDown, &block) }
}

/// Takes the question's sheet down. Its answer says it closed without one.
pub fn dismiss() {
    // Out of the cell first: ending the sheet can run its handler at once.
    if let Some(open) = OPEN.take() {
        let sheet = open.alert.window();
        if sheet.sheetParent().is_some() {
            open.parent.endSheet(&sheet);
        }
    }
}

/// Opens the share sheet for `what`, beside `anchor` in the window.
pub fn share(what: &Shared, anchor: egui::Rect) {
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    let url = match what {
        Shared::Link(link) => NSURL::URLWithString(&NSString::from_str(link)),
        Shared::File(path) => path
            .to_str()
            .map(|path| NSURL::fileURLWithPath(&NSString::from_str(path))),
    };
    let (Some(url), Some(view)) = (url, window(mtm).and_then(|window| window.contentView())) else {
        log::warn!("the share sheet had nothing to share or no window to open in");
        return;
    };
    soon(mtm, move || {
        let items = NSArray::from_retained_slice(&[Retained::<AnyObject>::from(url)]);
        // SAFETY: a URL is an item every sharing service knows.
        let picker = unsafe {
            NSSharingServicePicker::initWithItems(NSSharingServicePicker::alloc(), &items)
        };
        let flipped = view.isFlipped();
        let at = in_view(anchor, view.bounds().size.height as f32, flipped);
        let at = NSRect::new(
            NSPoint::new(at.left().into(), at.top().into()),
            NSSize::new(at.width().into(), at.height().into()),
        );
        PICKER.set(Some(picker.clone()));
        // Under what was clicked.
        let below = if flipped {
            NSRectEdge::MaxY
        } else {
            NSRectEdge::MinY
        };
        picker.showRelativeToRect_ofView_preferredEdge(at, &view, below);
    });
}
