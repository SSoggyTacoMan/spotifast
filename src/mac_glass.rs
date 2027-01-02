//! A spike, never part of a release: the system's own glass behind the
//! sidebar and the player bar. It answers step 1 of the roadmap's macOS
//! section and is not meant to be merged as it is.
//!
//! Only a macOS build with the `demo` feature has it, and only with
//! `RUSTISPOT_GLASS` set: `auto` for `NSGlassEffectView` on macOS 26 and later
//! and `NSVisualEffectView` before, `vibrancy` for the older view anywhere, or
//! `solid` for what Reduce Transparency and Increase Contrast show.
//! `RUSTISPOT_GLASS_TINT` is how much of the panel's own colour stays over the
//! glass, 0 to 100, for measuring how readable the words are.
//!
//! egui draws into one OpenGL surface, the window's content view. Each pane
//! clears its rect of that surface and reports it as an `egui::EmbeddedView`;
//! after the pass the AppKit view under the surface is moved there.

use egui::{Rect, Ui};

/// A part of the window with glass behind it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pane {
    Sidebar,
    PlayerBar,
}

/// Puts glass behind `rect`, clearing what `ui` has painted there, and answers
/// how strongly to paint the pane's own colour back over it. `None` when the
/// pane keeps its solid fill, as it always does outside the spike.
pub fn show(ui: &Ui, pane: Pane, rect: Rect) -> Option<f32> {
    #[cfg(all(target_os = "macos", feature = "demo"))]
    {
        native::show(ui, pane, rect)
    }
    #[cfg(not(all(target_os = "macos", feature = "demo")))]
    {
        let _ = (ui, pane, rect);
        None
    }
}

#[cfg(all(target_os = "macos", feature = "demo"))]
pub use native::{attach, detach, place, requested};

/// What stands behind a pane.
#[cfg(any(test, all(target_os = "macos", feature = "demo")))]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Material {
    /// The pane's own fill, as without the spike.
    #[default]
    Solid,
    /// `NSVisualEffectView`.
    Vibrancy,
    /// `NSGlassEffectView`.
    Glass,
}

/// Whether `asked`, the value of `RUSTISPOT_GLASS`, turns the spike on.
#[cfg(any(test, all(target_os = "macos", feature = "demo")))]
fn turned_on(asked: Option<&str>) -> bool {
    !matches!(asked, None | Some("" | "0" | "off"))
}

/// The material for `asked`. Either accessibility setting wins over it.
#[cfg(any(test, all(target_os = "macos", feature = "demo")))]
fn material(
    asked: Option<&str>,
    reduce_transparency: bool,
    increase_contrast: bool,
    has_glass: bool,
) -> Material {
    if !turned_on(asked) || asked == Some("solid") || reduce_transparency || increase_contrast {
        Material::Solid
    } else if has_glass && asked != Some("vibrancy") {
        Material::Glass
    } else {
        Material::Vibrancy
    }
}

/// The panel colour's strength over the glass for `RUSTISPOT_GLASS_TINT`.
#[cfg(any(test, all(target_os = "macos", feature = "demo")))]
fn tint(asked: Option<&str>) -> f32 {
    asked
        .and_then(|percent| percent.parse::<u8>().ok())
        .map_or(0.45, |percent| f32::from(percent.min(100)) / 100.0)
}

#[cfg(all(target_os = "macos", feature = "demo"))]
mod native {
    use std::cell::RefCell;
    use std::sync::OnceLock;
    use std::time::{Duration, Instant};

    use egui::{Rect, Ui};
    use objc2::rc::{Allocated, Retained};
    use objc2::runtime::{AnyClass, AnyObject};
    use objc2::{MainThreadMarker, class, msg_send};
    use objc2_app_kit::{
        NSView, NSVisualEffectBlendingMode, NSVisualEffectMaterial, NSVisualEffectState,
        NSVisualEffectView, NSWorkspace,
    };
    use objc2_foundation::{NSPoint, NSRect, NSSize, NSString};

    use super::{Material, Pane};

    /// How long the accessibility settings are trusted before asking again.
    const RECHECK: Duration = Duration::from_secs(1);
    const PANES: [Pane; 2] = [Pane::Sidebar, Pane::PlayerBar];

    struct Placed {
        view: Retained<NSView>,
        dark: Option<bool>,
    }

    #[derive(Default)]
    struct State {
        /// The window's content view, which egui draws into.
        content: Option<Retained<NSView>>,
        placed: [Option<Placed>; 2],
        material: Material,
        checked: Option<Instant>,
    }

    thread_local! {
        static STATE: RefCell<State> = RefCell::default();
    }

    fn asked() -> Option<&'static str> {
        static ASKED: OnceLock<Option<String>> = OnceLock::new();
        ASKED
            .get_or_init(|| std::env::var("RUSTISPOT_GLASS").ok())
            .as_deref()
    }

    fn tint() -> f32 {
        static TINT: OnceLock<f32> = OnceLock::new();
        *TINT.get_or_init(|| super::tint(std::env::var("RUSTISPOT_GLASS_TINT").ok().as_deref()))
    }

    fn glass_class() -> Option<&'static AnyClass> {
        AnyClass::get(c"NSGlassEffectView")
    }

    /// Whether the window needs a surface that keeps its alpha. OpenGL decides
    /// that when the window is made, so it cannot follow a setting later.
    pub fn requested() -> bool {
        super::turned_on(asked())
    }

    /// Remembers the window the glass goes in.
    pub fn attach(window: &impl raw_window_handle::HasWindowHandle) {
        if !requested() {
            return;
        }
        let Ok(handle) = window.window_handle() else {
            return;
        };
        let raw_window_handle::RawWindowHandle::AppKit(handle) = handle.as_raw() else {
            return;
        };
        // SAFETY: winit's handle names its live content view, and eframe calls
        // the app creator on the main thread.
        let content = unsafe { Retained::retain(handle.ns_view.as_ptr().cast::<NSView>()) };
        STATE.with_borrow_mut(|state| {
            *state = State {
                content,
                ..State::default()
            };
        });
    }

    /// Lets go of the window's views as it closes.
    pub fn detach() {
        drop(STATE.take());
    }

    pub fn show(ui: &Ui, pane: Pane, rect: Rect) -> Option<f32> {
        if !requested() || current() == Material::Solid {
            return None;
        }
        egui::EmbeddedView::new(id(pane)).below().show_in(ui, rect);
        Some(tint())
    }

    fn id(pane: Pane) -> egui::Id {
        egui::Id::unique(match pane {
            Pane::Sidebar => "mac-glass-sidebar",
            Pane::PlayerBar => "mac-glass-player-bar",
        })
    }

    /// The material for the accessibility settings as they are now.
    fn current() -> Material {
        STATE.with_borrow_mut(|state| {
            let now = Instant::now();
            if state
                .checked
                .is_none_or(|checked| now.duration_since(checked) >= RECHECK)
            {
                let workspace = NSWorkspace::sharedWorkspace();
                let material = super::material(
                    asked(),
                    workspace.accessibilityDisplayShouldReduceTransparency(),
                    workspace.accessibilityDisplayShouldIncreaseContrast(),
                    glass_class().is_some(),
                );
                if state.checked.is_none() || material != state.material {
                    eprintln!("mac-glass material={material:?} tint={:.2}", tint());
                }
                state.material = material;
                state.checked = Some(now);
            }
            state.material
        })
    }

    /// Moves the views to where the pass put their panes, and hides the view
    /// of a pane that is not on screen.
    pub fn place(ctx: &egui::Context, output: &egui::FullOutput) {
        let Some(mtm) = MainThreadMarker::new() else {
            return;
        };
        STATE.with_borrow_mut(|state| {
            let Some(content) = state.content.clone() else {
                return;
            };
            // The content view is egui's surface, so what goes under it has to
            // be its sibling in the window's frame view.
            // SAFETY: asked on the main thread of a view in a live window.
            let Some(parent) = (unsafe { content.superview() }) else {
                return;
            };
            let dark = ctx.global_style().visuals.dark_mode;
            let zoom = ctx.zoom_factor();
            for (pane, slot) in PANES.into_iter().zip(&mut state.placed) {
                let shown = output
                    .platform_output
                    .embedded_views
                    .iter()
                    .find(|view| view.id == id(pane));
                let Some(shown) = shown else {
                    if let Some(placed) = slot {
                        placed.view.setHidden(true);
                    }
                    continue;
                };
                let placed = slot.get_or_insert_with(|| {
                    let view = build(state.material, mtm);
                    // NSWindowBelow is -1.
                    // SAFETY: both views are live, and `content` is a subview
                    // of `parent`.
                    unsafe {
                        let _: () = msg_send![
                            &*parent,
                            addSubview: &*view,
                            positioned: -1isize,
                            relativeTo: &*content
                        ];
                    }
                    Placed { view, dark: None }
                });
                let frame = native_rect(shown.rect, zoom, content.frame(), parent.isFlipped());
                if placed.view.frame() != frame {
                    placed.view.setFrame(frame);
                }
                // The app's theme, which need not be the system's.
                if placed.dark != Some(dark) {
                    placed.dark = Some(dark);
                    set_appearance(&placed.view, dark);
                }
                placed.view.setHidden(false);
            }
        });
    }

    /// `rect`, in egui's points from the top left of `content`, as a frame in
    /// the view around it.
    fn native_rect(rect: Rect, zoom: f32, content: NSRect, flipped: bool) -> NSRect {
        let rect = rect * zoom;
        let y = if flipped {
            f64::from(rect.top())
        } else {
            content.size.height - f64::from(rect.bottom())
        };
        NSRect::new(
            NSPoint::new(
                content.origin.x + f64::from(rect.left()),
                content.origin.y + y,
            ),
            NSSize::new(f64::from(rect.width()), f64::from(rect.height())),
        )
    }

    fn build(material: Material, mtm: MainThreadMarker) -> Retained<NSView> {
        if material == Material::Glass
            && let Some(class) = glass_class()
        {
            // SAFETY: NSGlassEffectView is an NSView, made on the main thread.
            return unsafe {
                let allocated: Allocated<NSView> = msg_send![class, alloc];
                msg_send![allocated, initWithFrame: NSRect::ZERO]
            };
        }
        let view = NSVisualEffectView::initWithFrame(mtm.alloc(), NSRect::ZERO);
        view.setMaterial(NSVisualEffectMaterial::Sidebar);
        view.setBlendingMode(NSVisualEffectBlendingMode::BehindWindow);
        view.setState(NSVisualEffectState::FollowsWindowActiveState);
        view.into_super()
    }

    fn set_appearance(view: &NSView, dark: bool) {
        let name = NSString::from_str(if dark {
            "NSAppearanceNameDarkAqua"
        } else {
            "NSAppearanceNameAqua"
        });
        // SAFETY: both selectors take these types, and a nil appearance means
        // the window's own.
        unsafe {
            let appearance: Option<Retained<AnyObject>> =
                msg_send![class!(NSAppearance), appearanceNamed: &*name];
            let _: () = msg_send![view, setAppearance: appearance.as_deref()];
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn a_pane_keeps_its_place_from_the_windows_bottom() {
            let content = NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(1000.0, 600.0));
            let bar = Rect::from_min_max(egui::pos2(0.0, 220.0), egui::pos2(500.0, 300.0));
            let frame = native_rect(bar, 2.0, content, false);
            assert_eq!(frame.origin, NSPoint::new(0.0, 0.0));
            assert_eq!(frame.size, NSSize::new(1000.0, 160.0));
            assert_eq!(native_rect(bar, 2.0, content, true).origin.y, 440.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_changes_until_the_spike_is_asked_for() {
        for asked in [None, Some(""), Some("0"), Some("off")] {
            assert!(!turned_on(asked));
            assert_eq!(material(asked, false, false, true), Material::Solid);
        }
    }

    #[test]
    fn the_newest_view_the_system_has_is_used() {
        assert_eq!(material(Some("auto"), false, false, true), Material::Glass);
        assert_eq!(
            material(Some("auto"), false, false, false),
            Material::Vibrancy
        );
        assert_eq!(
            material(Some("vibrancy"), false, false, true),
            Material::Vibrancy
        );
        assert_eq!(material(Some("solid"), false, false, true), Material::Solid);
    }

    #[test]
    fn accessibility_settings_bring_the_solid_fill_back() {
        for asked in ["auto", "vibrancy"] {
            assert_eq!(material(Some(asked), true, false, true), Material::Solid);
            assert_eq!(material(Some(asked), false, true, true), Material::Solid);
        }
    }

    #[test]
    fn the_tint_is_a_percentage() {
        assert_eq!(tint(Some("0")), 0.0);
        assert_eq!(tint(Some("60")), 0.6);
        assert_eq!(tint(Some("200")), 1.0);
        assert_eq!(tint(Some("nonsense")), tint(None));
    }
}
