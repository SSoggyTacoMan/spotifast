//! The two-finger swipe over the page: where it may start, what it does and
//! the arrow that shows it. The gesture itself is [`crate::trackpad::Swipe`].

use egui::{
    Context, Event, Id, LayerId, MouseWheelSource, MouseWheelUnit, Pos2, Rect, TouchPhase, Vec2,
    pos2, vec2,
};

use crate::app::App;
use crate::model::Action;
use crate::theme::Icon;
use crate::trackpad::{self, Step};

/// What the last frame drew that a swipe has to know about.
#[derive(Clone, Default)]
struct Regions {
    /// The page's card, and the layer it is on.
    page: Option<(LayerId, Rect)>,
    /// Everything that takes a sideways drag or scroll for itself.
    sideways: Vec<Rect>,
}

fn regions_id() -> Id {
    Id::unique("swipe-regions")
}

/// `card` is the page: swipes start over it.
pub(super) fn page(ui: &egui::Ui, card: Rect) {
    let layer = ui.layer_id();
    ui.ctx().data_mut(|data| {
        data.get_temp_mut_or_default::<Regions>(regions_id()).page = Some((layer, card));
    });
}

/// A shelf, a row of chips or a slider in `rect`: a swipe never starts on it.
pub(super) fn blocks(ui: &egui::Ui, rect: Rect) {
    let rect = rect.intersect(ui.clip_rect());
    ui.ctx().data_mut(|data| {
        data.get_temp_mut_or_default::<Regions>(regions_id())
            .sideways
            .push(rect);
    });
}

/// Whether the page is what the window shows, with nothing open over it.
fn page_in_front(app: &App, ctx: &Context) -> bool {
    app.dialog.is_none()
        && !app.show_devices
        && !app.show_lyrics_panel
        && app.lyrics_fullscreen.is_none()
        && !egui::Popup::is_any_open(ctx)
}

/// Which ways a gesture starting now may go, as (back, forward).
fn ways(app: &App, ctx: &Context, regions: &Regions) -> (bool, bool) {
    let (pointer, held) = ctx.input(|input| (input.pointer.latest_pos(), input.pointer.any_down()));
    let open = !held
        && page_in_front(app, ctx)
        && pointer
            .zip(regions.page)
            .is_some_and(|(pos, (layer, card))| {
                over_open_page(pos, card, &regions.sideways)
                    && ctx.layer_id_at(pos).is_none_or(|top| top == layer)
            })
        && trackpad::swipe_between_pages();
    (open && app.can_go_back(), open && app.can_go_forward())
}

fn over_open_page(pos: Pos2, card: Rect, sideways: &[Rect]) -> bool {
    card.contains(pos) && !sideways.iter().any(|rect| rect.contains(pos))
}

fn lift(app: &mut App, ctx: &Context, delta: Vec2) {
    if let Some(step) = app.swipe.lift(delta)
        && page_in_front(app, ctx)
    {
        app.actions.push(match step {
            Step::Back => Action::Back,
            Step::Forward => Action::Forward,
        });
    }
}

/// Follow this frame's trackpad events. Runs before anything is drawn, so it
/// judges the pointer against what the last frame drew.
pub(super) fn handle(app: &mut App, ctx: &Context) {
    let regions = ctx
        .data_mut(|data| data.remove_temp::<Regions>(regions_id()))
        .unwrap_or_default();
    let events: Vec<Event> = ctx.input(|input| {
        input
            .events
            .iter()
            .filter(|event| {
                matches!(
                    event,
                    Event::MouseWheel { .. } | Event::PointerGone | Event::WindowFocused(false)
                )
            })
            .cloned()
            .collect()
    });
    for event in events {
        match event {
            Event::MouseWheel {
                unit: MouseWheelUnit::Point,
                delta,
                phase,
                source: MouseWheelSource::Trackpad,
                modifiers,
            } if modifiers.is_none() => match phase {
                TouchPhase::Start => {
                    let (back, forward) = ways(app, ctx, &regions);
                    app.swipe.start(back, forward, delta);
                }
                TouchPhase::Move => app.swipe.moved(delta),
                TouchPhase::End => lift(app, ctx, delta),
                TouchPhase::Cancel => app.swipe.cancel(),
            },
            // The system carrying the scroll on: the fingers have left, and
            // what it adds is not theirs.
            Event::MouseWheel {
                source: MouseWheelSource::Momentum,
                ..
            } => lift(app, ctx, Vec2::ZERO),
            _ => app.swipe.cancel(),
        }
    }
    // No fingers are on a capture's trackpad, and a window that loses focus
    // there would take the arrow out of the picture.
    #[cfg(any(test, feature = "demo"))]
    if let Some(held) = app.demo_swipe {
        app.swipe = held;
    }
    if app.swipe.shown().is_some() {
        // The page holds still under a swipe.
        ctx.input_mut(|input| input.smooth_scroll_delta.y = 0.0);
    }
}

/// The arrow at the page's edge, drawn over the page in `card`.
pub(super) fn arrow(app: &App, ui: &egui::Ui, card: Rect) {
    let Some((step, progress)) = app.swipe.shown() else {
        return;
    };
    const RADIUS: f32 = 20.0;
    let armed = progress >= 1.0;
    let slide = if app.motion.reduced() { 1.0 } else { progress };
    let inset = egui::lerp(-RADIUS..=RADIUS + 12.0, slide);
    let (x, icon) = match step {
        Step::Back => (card.left() + inset, Icon::ChevronLeft),
        Step::Forward => (card.right() - inset, Icon::ChevronRight),
    };
    let center = pos2(x, card.center().y);
    let palette = app.palette;
    // Filled once lifting the fingers would change page.
    let (fill, ink) = if armed {
        (palette.accent, palette.on_accent)
    } else {
        (palette.surface_hover, palette.text)
    };
    ui.painter()
        .with_clip_rect(card)
        .circle_filled(center, RADIUS, fill);
    icon.image(ink, 22.0)
        .paint_at(ui, Rect::from_center_size(center, vec2(22.0, 22.0)));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_swipe_starts_on_the_page_but_not_on_what_scrolls_sideways() {
        let card = Rect::from_min_size(pos2(0.0, 0.0), vec2(800.0, 600.0));
        let shelf = Rect::from_min_size(pos2(0.0, 200.0), vec2(800.0, 100.0));
        assert!(over_open_page(pos2(400.0, 100.0), card, &[shelf]));
        assert!(!over_open_page(pos2(400.0, 250.0), card, &[shelf]));
        assert!(!over_open_page(pos2(900.0, 100.0), card, &[shelf]));
    }
}

#[cfg(all(test, feature = "demo"))]
mod demo_tests {
    use super::*;
    use crate::app::AppOptions;
    use crate::model::Page;
    use crate::paths::AppDirs;
    use crate::settings::Settings;

    fn demo_app(name: &str) -> (Context, App) {
        let root =
            std::env::temp_dir().join(format!("rustispot-swipe-{name}-{}", std::process::id()));
        let ctx = Context::default();
        let waker = crate::backend::Waker::default();
        waker.attach(&ctx);
        let mut app = App::new(
            &waker,
            AppDirs {
                config: root.join("config"),
                state: root.join("state"),
                cache: root.join("cache"),
            },
            Settings::default(),
            AppOptions {
                media_controls: false,
                restore_sign_in: false,
                tray: false,
                autostart: false,
            },
        );
        app.attach(&ctx);
        crate::demo::populate(&mut app);
        app.reveal_theme_changes = false;
        (ctx, app)
    }

    fn frame(ctx: &Context, app: &mut App, events: Vec<Event>) -> Vec<egui::Shape> {
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 800.0))),
                events,
                ..Default::default()
            },
            |ui| app.frame_ui(ui),
        );
        output.textures_delta.clear();
        output
            .shapes
            .into_iter()
            .map(|clipped| clipped.shape)
            .collect()
    }

    /// Whether the frame drew the armed arrow of a swipe back.
    fn armed_back_arrow(ctx: &Context, app: &App, shapes: &[egui::Shape]) -> bool {
        let card = regions(ctx).page.expect("a page card").1;
        let at = pos2(card.left() + 32.0, card.center().y);
        shapes.iter().any(|shape| {
            matches!(shape, egui::Shape::Circle(circle)
                if circle.center == at && circle.fill == app.palette.accent)
        })
    }

    fn wheel(phase: TouchPhase, source: MouseWheelSource, across: f32) -> Event {
        Event::MouseWheel {
            unit: MouseWheelUnit::Point,
            delta: vec2(across, 0.0),
            phase,
            source,
            modifiers: egui::Modifiers::NONE,
        }
    }

    /// Two fingers over `at`, moving `across` and lifting.
    fn two_fingers(ctx: &Context, app: &mut App, at: Pos2, across: f32) {
        use MouseWheelSource::Trackpad;
        frame(ctx, app, vec![Event::PointerMoved(at)]);
        frame(ctx, app, vec![wheel(TouchPhase::Start, Trackpad, 0.0)]);
        frame(ctx, app, vec![wheel(TouchPhase::Move, Trackpad, across)]);
        frame(ctx, app, vec![wheel(TouchPhase::End, Trackpad, 0.0)]);
    }

    fn regions(ctx: &Context) -> Regions {
        ctx.data(|data| data.get_temp::<Regions>(regions_id()))
            .expect("the page was drawn")
    }

    #[test]
    fn a_swipe_over_the_page_moves_through_history() {
        let (ctx, mut app) = demo_app("history");
        app.open(Page::LikedSongs);
        for _ in 0..3 {
            frame(&ctx, &mut app, Vec::new());
        }
        let middle = regions(&ctx).page.expect("a page card").1.center();

        // Momentum alone, with no fingers down, is not a swipe.
        frame(&ctx, &mut app, vec![Event::PointerMoved(middle)]);
        for phase in [TouchPhase::Start, TouchPhase::Move, TouchPhase::End] {
            let event = wheel(phase, MouseWheelSource::Momentum, 400.0);
            frame(&ctx, &mut app, vec![event]);
        }
        assert_eq!(*app.page(), Page::LikedSongs);

        two_fingers(&ctx, &mut app, middle, 200.0);
        assert_eq!(*app.page(), Page::Home);

        // Home's shelves scroll sideways, so the same fingers there only
        // scroll them.
        for _ in 0..3 {
            frame(&ctx, &mut app, Vec::new());
        }
        let home = regions(&ctx);
        let card = home.page.expect("a page card").1;
        let shelf = home
            .sideways
            .iter()
            .map(Rect::center)
            .find(|center| card.contains(*center))
            .expect("a shelf on Home");
        two_fingers(&ctx, &mut app, shelf, -200.0);
        assert_eq!(*app.page(), Page::Home);

        // Just inside the card's top edge, clear of every shelf.
        let clear = pos2(card.center().x, card.top() + 4.0);
        two_fingers(&ctx, &mut app, clear, -200.0);
        assert_eq!(*app.page(), Page::LikedSongs);
        app.backend.shutdown();
    }

    #[test]
    fn the_demo_surface_shows_the_arrow_whatever_the_window_reports() {
        let (ctx, mut app) = demo_app("surface");
        let shapes = frame(&ctx, &mut app, Vec::new());
        assert!(!armed_back_arrow(&ctx, &app, &shapes));

        crate::demo::apply_flags(&mut app, None, Some("swipe-back"));
        assert!(app.can_go_back());
        for event in [Event::PointerGone, Event::WindowFocused(false)] {
            let shapes = frame(&ctx, &mut app, vec![event]);
            assert!(armed_back_arrow(&ctx, &app, &shapes));
        }
        app.backend.shutdown();
    }
}
