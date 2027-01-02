//! Right-click menus that lift their song, cover or row off the page, after
//! Spicy Lyrics Mobile's held menu: the page blurs, the thing itself stands
//! on a frosted plate exactly as it was drawn, and its menu hangs off it.
//!
//! Every right-click menu is a [`Menu`]. With the setting off they are plain
//! menus.

use egui::emath::TSTransform;
use egui::epaint::Shadow;
use egui::{Color32, Context, Id, LayerId, Rect, Response, Sense, Stroke, StrokeKind, Vec2};
use egui::{pos2, vec2};
use fastframe_ui::MenuUi;

/// The plate's margin around what it lifts.
const PLATE_MARGIN: f32 = 8.0;
const PLATE_RADIUS: f32 = 14.0;
/// Between the plate and its menu.
const MENU_GAP: f32 = 10.0;
/// The least room kept between the plate or the menu and the window's edge.
const WINDOW_MARGIN: f32 = 8.0;
/// How long the page takes to come back, Spicy's 230 ms.
const CLOSE_SECONDS: f64 = 0.23;
/// The pop has settled by now.
const OPEN_SECONDS: f64 = 0.5;

/// What a menu was opened on.
#[derive(Clone, Copy, Debug)]
struct Held {
    opener: Id,
    /// Where the thing is drawn, and what part of it is on screen.
    layer: LayerId,
    rect: Rect,
    /// Where the pointer opened the menu, along the window.
    menu_x: f32,
    /// Whether it is drawn in white, whatever the theme.
    on_dark: bool,
    /// How far under `rect` it may be drawn.
    below: f32,
    opened: f64,
    /// The last pass its menu was open in, and the last it was drawn in.
    open_pass: u64,
    seen_pass: u64,
    /// When the menu closed, and how far the lift had come by then.
    closing: Option<(f64, f32)>,
}

impl Held {
    /// How far the thing has come off the page at `now`, and the page's fade
    /// with it: a little past 1 as it pops up, back to 0 once closed.
    fn progress(&self, now: f64, still: bool) -> f32 {
        match self.closing {
            Some(_) if still => 0.0,
            None if still => 1.0,
            Some((at, from)) => {
                let t = (((now - at) / CLOSE_SECONDS) as f32).clamp(0.0, 1.0);
                from * (1.0 - t * t * (3.0 - 2.0 * t))
            }
            None => pop((now - self.opened) as f32),
        }
    }
}

/// Spicy's lift, a spring of damping 0.72 and stiffness 420 from 0 to 1.
fn pop(seconds: f32) -> f32 {
    if f64::from(seconds) >= OPEN_SECONDS {
        return 1.0;
    }
    let t = seconds.max(0.0);
    let damping = 0.72_f32;
    let speed = 420.0_f32.sqrt();
    let wave = speed * (1.0 - damping * damping).sqrt();
    let decay = damping * speed;
    1.0 - (-decay * t).exp() * ((wave * t).cos() + decay / wave * (wave * t).sin())
}

fn held_id() -> Id {
    Id::unique("rustispot-held-menu")
}

fn enabled_id() -> Id {
    held_id().with("enabled")
}

/// Whether right-click menus lift what they were opened on, for this frame.
pub fn set_enabled(ctx: &Context, enabled: bool) {
    ctx.data_mut(|data| {
        data.insert_temp(enabled_id(), enabled);
        if !enabled {
            data.remove::<Held>(held_id());
        }
    });
}

/// A right-click menu, made as [`fastframe_ui::Menu`] is.
#[derive(Clone, Copy, Debug, Default)]
pub struct Menu {
    id: Option<Id>,
    on_dark: bool,
    below: f32,
}

impl Menu {
    pub fn new() -> Self {
        Self::default()
    }

    /// A menu for what is drawn in white in both themes, as the lyrics views
    /// are.
    pub fn on_dark() -> Self {
        Self {
            on_dark: true,
            ..Self::default()
        }
    }

    /// Keeps the menu under an id of its own, not the control's.
    pub fn id(mut self, id: Id) -> Self {
        self.id = Some(id);
        self
    }

    /// For what may be drawn up to `points` under its control for a moment,
    /// as a new song's title is while it rises into the player bar.
    pub fn drawn_below(mut self, points: f32) -> Self {
        self.below = points;
        self
    }

    /// The id the menu is kept under on `response`.
    pub fn menu_id(&self, response: &Response) -> Id {
        self.id.unwrap_or_else(|| response.id.with("held-menu"))
    }

    /// Shows the menu as `response`'s context menu.
    pub fn show_context<R>(
        self,
        response: &Response,
        add: impl FnOnce(&mut MenuUi<'_>) -> R,
    ) -> Option<R> {
        let ctx = &response.ctx;
        let id = self.menu_id(response);
        let shown = fastframe_ui::Menu::new().id(id).show_context(response, add);
        if ctx
            .data(|data| data.get_temp(enabled_id()))
            .unwrap_or(false)
        {
            self.note(response, id, shown.is_some());
        }
        shown
    }

    /// Keeps track of `response` while its menu is open or still going away, and
    /// moves the menu out from over it.
    fn note(self, response: &Response, menu: Id, open: bool) {
        let ctx = &response.ctx;
        let held = ctx.data(|data| data.get_temp::<Held>(held_id()));
        let ours = held.filter(|held| held.opener == response.id);
        if ours.is_none() && !open {
            return;
        }
        // Something already in front of the page has nothing to be lifted over.
        if response.layer_id.order >= egui::Order::Middle {
            return;
        }
        let pass = ctx.cumulative_pass_nr();
        let menu_rect = fastframe_ui::Menu::rect(ctx, menu);
        let mut held = ours
            .filter(|held| !open || held.closing.is_none())
            .unwrap_or_else(|| Held {
                opener: response.id,
                layer: response.layer_id,
                rect: response.interact_rect,
                menu_x: menu_rect.map_or(response.rect.left(), |rect| rect.left()),
                on_dark: self.on_dark,
                below: self.below,
                opened: ctx.input(|input| input.time),
                open_pass: pass,
                seen_pass: pass,
                closing: None,
            });
        held.layer = response.layer_id;
        held.rect = response.interact_rect;
        held.seen_pass = pass;
        if open {
            held.open_pass = pass;
            if let Some(size) = menu_rect.map(|rect| rect.size()) {
                let plate = plate_at_rest(held.rect, ctx.content_rect());
                if let Some(y) = beside(plate, size.y, ctx.content_rect()) {
                    fastframe_ui::Menu::move_to(ctx, menu, pos2(held.menu_x, y));
                }
            }
        }
        ctx.data_mut(|data| data.insert_temp(held_id(), held));
    }
}

/// The plate under `rect` once lifted, moved in from the window's edge.
fn plate_at_rest(rect: Rect, screen: Rect) -> Rect {
    let plate = rect.expand(PLATE_MARGIN);
    let room = screen.shrink(WINDOW_MARGIN);
    let shift = |low: f32, high: f32, min: f32, max: f32| {
        if high - low > max - min {
            (min + max - low - high) / 2.0
        } else {
            (min - low).max(0.0) - (high - max).max(0.0)
        }
    };
    plate.translate(vec2(
        shift(plate.left(), plate.right(), room.left(), room.right()),
        shift(plate.top(), plate.bottom(), room.top(), room.bottom()),
    ))
}

/// The top of a menu `height` tall beside `plate`: under it where that fits,
/// else above it. None where neither does, and the menu stays at the pointer.
fn beside(plate: Rect, height: f32, screen: Rect) -> Option<f32> {
    let room = screen.shrink(WINDOW_MARGIN);
    let below = plate.bottom() + MENU_GAP;
    let above = plate.top() - MENU_GAP - height;
    if below + height <= room.bottom() {
        Some(below)
    } else {
        (above >= room.top()).then_some(above)
    }
}

/// Draws the page pushed back and the thing lifted over it, while a menu is
/// open on one. Called once everything else is drawn. `plain` uses a
/// dimming instead of the blur.
pub fn show(ctx: &Context, dark: bool, plain: bool) {
    let Some(mut held) = ctx.data(|data| data.get_temp::<Held>(held_id())) else {
        return;
    };
    let pass = ctx.cumulative_pass_nr();
    let now = ctx.input(|input| input.time);
    let reduced = crate::motion::reduced(ctx);
    let open = held.open_pass == pass;
    if !open && held.closing.is_none() {
        held.closing = Some((now, held.progress(now, reduced)));
    }
    let progress = held.progress(now, reduced);
    if !open && progress <= 0.0 {
        ctx.data_mut(|data| data.remove::<Held>(held_id()));
        return;
    }
    ctx.data_mut(|data| data.insert_temp(held_id(), held));
    if !reduced && (!open || now - held.opened < OPEN_SECONDS) {
        ctx.request_repaint();
    }

    let screen = ctx.content_rect();
    let dark = dark || held.on_dark;
    // Gone from the page, as when its menu opened another one: only the page
    // comes back.
    let picture = if held.seen_pass == pass {
        drawn(ctx, held.layer, held.rect, held.below)
    } else {
        Vec::new()
    };
    egui::Area::new(held_id())
        .order(egui::Order::Middle)
        .fixed_pos(screen.min)
        .constrain(false)
        .movable(false)
        .fade_in(false)
        .default_size(screen.size())
        .interactable(open)
        .show(ctx, |ui| {
            // The page under it neither lights up nor takes the click that
            // closes the menu.
            let sense = if open {
                Sense::click_and_drag()
            } else {
                Sense::hover()
            };
            ui.allocate_rect(screen, sense);
            let mut painter = ui.painter().with_clip_rect(screen);
            painter.set_opacity(progress.clamp(0.0, 1.0));
            let veil = if dark {
                Color32::from_black_alpha(89)
            } else {
                Color32::from_white_alpha(89)
            };
            let blurred = !plain && super::lyrics::held_frost(&painter, screen, 0.0, veil, []);
            let scrim = match (blurred, dark) {
                (true, true) => 51,
                (true, false) => 26,
                (false, true) => 158,
                (false, false) => 92,
            };
            painter.rect_filled(screen, 0.0, Color32::from_black_alpha(scrim));
            if picture.is_empty() {
                return;
            }
            // Quick, because it starts over the very thing it copies.
            painter.set_opacity((progress * 3.0).clamp(0.0, 1.0));
            lift(
                &painter, held.rect, screen, progress, dark, blurred, picture,
            );
        });
}

/// What `layer` drew inside `rect` or up to `below` points under it, with what
/// each piece was cut to.
fn drawn(ctx: &Context, layer: LayerId, rect: Rect, below: f32) -> Vec<(Rect, egui::Shape)> {
    let mut around = rect.expand(0.5);
    around.max.y += below;
    ctx.graphics(|graphics| {
        let Some(list) = graphics.get(layer) else {
            return Vec::new();
        };
        list.all_entries()
            .filter_map(|entry| {
                let visible = entry
                    .shape
                    .visual_bounding_rect()
                    .intersect(entry.clip_rect);
                (visible.width() >= 0.0 && visible.height() >= 0.0 && around.contains_rect(visible))
                    .then(|| (entry.clip_rect.intersect(around), entry.shape.clone()))
            })
            .collect()
    })
}

fn lift(
    painter: &egui::Painter,
    rect: Rect,
    screen: Rect,
    progress: f32,
    dark: bool,
    blurred: bool,
    picture: Vec<(Rect, egui::Shape)>,
) {
    let rest: Vec2 = plate_at_rest(rect, screen).center() - rect.center();
    let offset = rest * progress;
    let plate = rect.translate(offset).expand(PLATE_MARGIN * progress);
    let shadow = Shadow {
        offset: [0, 10],
        blur: 30,
        spread: 0,
        color: Color32::from_black_alpha(if dark { 130 } else { 60 }),
    }
    .as_shape(plate, PLATE_RADIUS);
    // See-through over the blur, firm where there is none to show. The dark
    // plate is a grey, not Spicy's black, which is lost on a black page.
    let (fill, ring) = if dark {
        (
            Color32::from_rgba_unmultiplied(44, 44, 44, if blurred { 153 } else { 235 }),
            Color32::from_white_alpha(26),
        )
    } else {
        (
            Color32::from_white_alpha(if blurred { 128 } else { 217 }),
            Color32::from_black_alpha(15),
        )
    };
    if blurred {
        super::lyrics::held_frost(painter, plate, PLATE_RADIUS, fill, [shadow.into()]);
    } else {
        painter.add(shadow);
        painter.rect_filled(plate, PLATE_RADIUS, fill);
    }
    painter.rect_stroke(
        plate,
        PLATE_RADIUS,
        Stroke::new(1.0, ring),
        StrokeKind::Inside,
    );
    for (clip, mut shape) in picture {
        shape.transform(TSTransform::from_translation(offset));
        painter.with_clip_rect(clip.translate(offset)).add(shape);
    }
}

/// Where the thing a menu is open on stands once lifted, for tests.
#[cfg(test)]
pub fn lifted(ctx: &Context) -> Option<Rect> {
    ctx.data(|data| data.get_temp::<Held>(held_id()))
        .filter(|held| held.closing.is_none())
        .map(|held| plate_at_rest(held.rect, ctx.content_rect()))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: Rect = Rect::from_min_max(egui::Pos2::ZERO, pos2(1000.0, 700.0));

    /// The menu never covers what it was opened on while there is room under
    /// or over it.
    #[test]
    fn the_menu_hangs_off_the_plate() {
        let high = Rect::from_min_size(pos2(300.0, 100.0), vec2(400.0, 56.0));
        assert_eq!(beside(high, 300.0, SCREEN), Some(156.0 + MENU_GAP));
        let low = Rect::from_min_size(pos2(300.0, 600.0), vec2(400.0, 56.0));
        assert_eq!(beside(low, 300.0, SCREEN), Some(300.0 - MENU_GAP));
        let tall = Rect::from_min_size(pos2(300.0, 100.0), vec2(400.0, 500.0));
        assert_eq!(beside(tall, 300.0, SCREEN), None);
    }

    /// A row at the window's edge comes in far enough for its whole plate;
    /// one wider than the window is centred.
    #[test]
    fn the_plate_stays_inside_the_window() {
        let edge = Rect::from_min_size(pos2(0.0, 660.0), vec2(200.0, 40.0));
        let plate = plate_at_rest(edge, SCREEN);
        assert!(SCREEN.shrink(WINDOW_MARGIN).contains_rect(plate));
        assert_eq!(plate.size(), edge.expand(PLATE_MARGIN).size());
        let free = Rect::from_min_size(pos2(300.0, 300.0), vec2(200.0, 40.0));
        assert_eq!(plate_at_rest(free, SCREEN), free.expand(PLATE_MARGIN));
        let wide = Rect::from_min_size(pos2(0.0, 300.0), vec2(1000.0, 40.0));
        assert_eq!(plate_at_rest(wide, SCREEN).center().x, SCREEN.center().x);
    }

    /// A title still rising into the player bar is lifted with its control,
    /// without the line under it; other controls keep to their own bounds.
    #[test]
    fn a_title_on_its_way_up_is_lifted_too() {
        let ctx = Context::default();
        let control = Rect::from_min_size(pos2(100.0, 100.0), vec2(80.0, 18.0));
        let title = control.translate(vec2(0.0, 8.0));
        let artist = Rect::from_min_size(pos2(100.0, 120.0), vec2(80.0, 15.0));
        let mut found = Vec::new();
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            for rect in [title, artist] {
                ui.painter()
                    .with_clip_rect(SCREEN)
                    .rect_filled(rect, 0.0, Color32::WHITE);
            }
            found = [0.0, 10.0]
                .map(|below| drawn(&ctx, ui.layer_id(), control, below).len())
                .to_vec();
        });
        output.textures_delta.clear();
        assert_eq!(found, [0, 1]);
    }

    #[test]
    fn the_lift_pops_a_little_past_its_rest_and_settles() {
        assert_eq!(pop(0.0), 0.0);
        let peak = (0..500)
            .map(|ms| pop(ms as f32 / 1000.0))
            .fold(0.0, f32::max);
        assert!((1.01..1.08).contains(&peak), "{peak}");
        assert!((pop(OPEN_SECONDS as f32 - 0.001) - 1.0).abs() < 0.01);
        assert_eq!(pop(10.0), 1.0);
    }
}
