//! The sign-in screen.

use std::time::{Duration, Instant};

use egui::{Align, CornerRadius, Frame, Layout, Margin, Rect, Stroke, Vec2, pos2};

use crate::app::App;
use crate::auth::ClientIdFlaw;
use crate::backend::{AuthStatus, SignInProblem};
use crate::i18n::gettext;
use crate::model::Action;
use crate::settings::ProxyMode;
use crate::theme;

/// Where listeners create their own Spotify app. Shown as a link they
/// click; RustiSpot never opens it by itself.
pub const DASHBOARD_URL: &str = "https://developer.spotify.com/dashboard";

/// The width of the card on its own, and at most of each column beside
/// the steps.
const COLUMN: f32 = 368.0;
/// The space between the sign-in column and the setup steps.
const GUTTER: f32 = 40.0;
/// The picture of Spotify's form, and the shortest window it fits beside
/// the steps. Shorter ones keep the steps and lose the picture.
const SKETCH_HEIGHT: f32 = 132.0;
pub const SKETCH_MIN_WINDOW: f32 = 680.0;
/// How long the browser has a sign-in before the screen says what to check.
const CHECK_AFTER: Duration = Duration::from_secs(20);

/// How long the browser has had the sign-in. Spotify keeps some errors on
/// its own page and never tells the app, so the screen offers what to check
/// once the listener comes back to the window, or after a while.
#[derive(Clone, Copy, Debug, Default)]
pub struct SignInWait {
    since: Option<Instant>,
    away: bool,
    back: bool,
}

impl SignInWait {
    pub fn started(now: Instant) -> Self {
        Self {
            since: Some(now),
            ..Self::default()
        }
    }

    /// Notes whether the window has focus. Coming back counts only after
    /// leaving for the browser.
    pub fn focus(&mut self, focused: bool) {
        if !focused {
            self.away = true;
        } else if self.away {
            self.back = true;
        }
    }

    /// How long until the screen says what to check; zero once it should,
    /// `None` when only a return to the window brings it.
    fn check_in(&self, now: Instant) -> Option<Duration> {
        if self.back {
            return Some(Duration::ZERO);
        }
        self.since
            .map(|since| CHECK_AFTER.saturating_sub(now.saturating_duration_since(since)))
    }
}

/// The steps of registering RustiSpot, in order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SetupStep {
    CreateApp = 1,
    RedirectUri,
    WebApi,
    ClientId,
}

/// The step that puts `problem` right, when it is one of them.
fn step_to_check(problem: SignInProblem) -> Option<SetupStep> {
    match problem {
        SignInProblem::OwnerNeedsPremium => Some(SetupStep::CreateApp),
        SignInProblem::NoAnswer => Some(SetupStep::RedirectUri),
        SignInProblem::MalformedClientId | SignInProblem::UnknownClient => {
            Some(SetupStep::ClientId)
        }
        SignInProblem::AccountNotAllowed
        | SignInProblem::NotOnUserList
        | SignInProblem::Declined
        | SignInProblem::NoConnection
        | SignInProblem::SharedRetired
        | SignInProblem::Expired => None,
    }
}

/// The step the listener is on: the one a failed sign-in points at, or the
/// one after the last they are known to have done.
fn current_step(app: &App, ctx: &egui::Context) -> SetupStep {
    if let AuthStatus::Refused(problem) = app.auth
        && let Some(step) = step_to_check(problem)
    {
        return step;
    }
    if app.settings.web_client_id.is_some() {
        return SetupStep::ClientId;
    }
    ctx.data(|data| {
        if data
            .get_temp::<f64>(egui::Id::unique(REDIRECT_COPIED))
            .is_some()
        {
            SetupStep::WebApi
        } else if data
            .get_temp::<bool>(egui::Id::unique(DASHBOARD_OPENED))
            .is_some()
        {
            SetupStep::RedirectUri
        } else {
            SetupStep::CreateApp
        }
    })
}

const DASHBOARD_OPENED: &str = "login-dashboard-opened";
const REDIRECT_COPIED: &str = "login-redirect-copied";

/// Whether the sign-in screen shows the steps for setting up an app: for a
/// listener who had none that looked right when the screen came up, and
/// whenever Spotify turned one down. Someone signing in again with their
/// app, or held up by something the steps don't cover, sees the button, and
/// can still open the steps. Decided once, so the card does not change
/// shape as a Client ID is typed.
fn show_steps(app: &App, ctx: &egui::Context) -> bool {
    if matches!(
        app.auth,
        AuthStatus::Refused(problem) if !matches!(
            problem,
            SignInProblem::Expired | SignInProblem::Declined | SignInProblem::NoConnection
        )
    ) {
        return true;
    }
    let id = egui::Id::unique(STEPS_OPEN);
    ctx.data_mut(|data| {
        *data.get_temp_mut_or_insert_with(id, || {
            !app.settings
                .web_client_id
                .as_deref()
                .is_some_and(crate::auth::looks_like_client_id)
        })
    })
}

const STEPS_OPEN: &str = "login-steps-open";

pub fn show(app: &mut App, ui: &mut egui::Ui, connecting: bool) {
    let soloist = app.is_connected() && app.soloist_waiting();
    let palette = app.palette;
    let ctx = ui.ctx().clone();
    egui::CentralPanel::default()
        .frame(Frame::new().fill(palette.window))
        .show(ui, |ui| {
            let rect = ui.max_rect();
            // The native double-click action belongs to the top bar, not the empty login background.
            let drag_rect = if cfg!(target_os = "macos") {
                Rect::from_min_size(
                    rect.min,
                    Vec2::new(
                        rect.width(),
                        theme::TOP_BAR_HEIGHT + theme::titlebar_inset(ui.ctx()),
                    ),
                )
            } else {
                rect
            };
            fastframe_titlebar::drag(ui, drag_rect);
            backdrop(ui, rect, &palette);
            let waiting = connecting || matches!(app.auth, AuthStatus::WaitingForBrowser { .. });
            let steps = !waiting && show_steps(app, &ctx);
            // Two columns share what the window has beside the card's
            // margins, down to the smallest main window.
            let column = if steps {
                ((rect.width() - 120.0 - GUTTER) / 2.0).clamp(240.0, COLUMN)
            } else {
                COLUMN
            };
            let inner = if steps { column * 2.0 + GUTTER } else { COLUMN };
            let card_width = inner + 72.0;
            let proxy_id = egui::Id::unique("login-proxy-open");
            let proxy_open = !soloist
                && ui
                    .ctx()
                    .data(|data| data.get_temp::<bool>(proxy_id))
                    .unwrap_or(false);
            let card_height: f32 = if !proxy_open {
                400.0
            } else if app.settings.proxy_mode.is_manual() {
                720.0
            } else {
                500.0
            };
            let top_inset = 24.0 + theme::titlebar_inset(&ctx);
            let room = (rect.height() - top_inset - 52.0).max(0.0);
            // The card keeps its place, and grows down to fit what it holds
            // when that is taller, such as while waiting for the browser
            // (#782). It only scrolls when the window is too short for it.
            let content_id = egui::Id::unique("login-card-content");
            let content = ui.ctx().data(|data| data.get_temp::<f32>(content_id));
            let card = card_rect(rect, card_width, card_height.min(room), content, room);
            let padding = card_padding(room, content);
            let mut card_ui = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(card)
                    .layout(Layout::top_down(Align::Center)),
            );
            Frame::new()
                .fill(palette.panel)
                .stroke(Stroke::new(1.0, palette.outline))
                .corner_radius(CornerRadius::same(theme::RADIUS + 8))
                .inner_margin(Margin::symmetric(36, padding))
                .shadow(egui::epaint::Shadow {
                    offset: [0, 16],
                    blur: 48,
                    spread: 0,
                    color: palette.shadow,
                })
                .show(&mut card_ui, |ui| {
                    let scroll = egui::ScrollArea::vertical()
                        .id_salt("login-card-scroll")
                        .max_height((card.height() - 2.0 * f32::from(padding) - 2.0).max(0.0))
                        .auto_shrink([false, true])
                        .show(ui, |ui| {
                            ui.set_width(inner);
                            if steps {
                                ui.horizontal_top(|ui| {
                                    ui.spacing_mut().item_spacing.x = 0.0;
                                    ui.allocate_ui_with_layout(
                                        Vec2::new(column, 0.0),
                                        Layout::top_down(Align::Center),
                                        |ui| sign_in_column(app, ui, connecting, Some(column)),
                                    );
                                    ui.add_space(GUTTER);
                                    ui.allocate_ui_with_layout(
                                        Vec2::new(column, 0.0),
                                        Layout::top_down(Align::Min),
                                        |ui| {
                                            setup_steps(
                                                app,
                                                ui,
                                                column,
                                                rect.height() >= SKETCH_MIN_WINDOW,
                                            )
                                        },
                                    );
                                });
                            } else {
                                sign_in_column(app, ui, connecting, None);
                            }
                        });
                    let measured = scroll.content_size.y;
                    if content != Some(measured) {
                        ui.ctx()
                            .data_mut(|data| data.insert_temp(content_id, measured));
                        ui.ctx().request_repaint();
                    }
                });
            ui.painter().text(
                pos2(rect.center().x, rect.bottom() - 24.0),
                egui::Align2::CENTER_BOTTOM,
                // Translators: {version} is the app's version number, such as 1.2.0.
                gettext(
                    app.locale,
                    "RustiSpot {version} • not affiliated with Spotify",
                )
                .replace("{version}", env!("CARGO_PKG_VERSION")),
                theme::regular(11.5),
                palette.dim,
            );
        });
}

/// The screen's ground: the window's colour lit by two wide, soft glows of
/// the accent, one above and one low on the far side. Still, so the screen
/// asks for no frames while it waits.
fn backdrop(ui: &egui::Ui, rect: Rect, palette: &theme::Palette) {
    let top = super::blend(palette.window, palette.accent, 0.08);
    super::widgets::paint_vertical_gradient(ui, rect, top, palette.window);
    let painter = ui.painter().with_clip_rect(rect);
    let reach = rect.width().max(rect.height());
    glow(
        &painter,
        pos2(
            rect.left() + rect.width() * 0.28,
            rect.top() + rect.height() * 0.12,
        ),
        reach * 0.55,
        palette.accent.gamma_multiply(0.20),
    );
    glow(
        &painter,
        pos2(
            rect.left() + rect.width() * 0.82,
            rect.top() + rect.height() * 0.92,
        ),
        reach * 0.45,
        super::blend(palette.accent, palette.text, 0.35).gamma_multiply(0.10),
    );
}

/// A round glow of `color` at `center`, fading softly to nothing at
/// `radius`.
fn glow(painter: &egui::Painter, center: egui::Pos2, radius: f32, color: egui::Color32) {
    const SEGMENTS: u32 = 64;
    // Rings from the middle out, each fainter, for a gentle fall instead of a cone.
    const RINGS: [(f32, f32); 3] = [(0.35, 0.62), (0.7, 0.22), (1.0, 0.0)];
    let mut mesh = egui::Mesh::default();
    // The middle is one point, fanned out to the first ring.
    mesh.colored_vertex(center, color);
    for (ring, &(at, strength)) in RINGS.iter().enumerate() {
        let shade = color.gamma_multiply(strength);
        for segment in 0..SEGMENTS {
            let angle = segment as f32 / SEGMENTS as f32 * std::f32::consts::TAU;
            mesh.colored_vertex(center + Vec2::angled(angle) * radius * at, shade);
        }
        let outer = 1 + ring as u32 * SEGMENTS;
        for segment in 0..SEGMENTS {
            let next = (segment + 1) % SEGMENTS;
            if ring == 0 {
                mesh.add_triangle(0, outer + segment, outer + next);
            } else {
                let inner = outer - SEGMENTS;
                mesh.add_triangle(inner + segment, outer + segment, outer + next);
                mesh.add_triangle(inner + segment, outer + next, inner + next);
            }
        }
    }
    painter.add(egui::Shape::mesh(mesh));
}

/// What Spotify's refusal means, and what to do about it.
fn problem_text(locale: crate::i18n::Locale, problem: SignInProblem) -> String {
    match problem {
        SignInProblem::MalformedClientId => gettext(
            locale,
            "That doesn't look like a Client ID. It is 32 letters and digits, shown on Spotify's page for your registration.",
        ),
        SignInProblem::UnknownClient => gettext(
            locale,
            "Spotify doesn't know this Client ID. Copy it again from Spotify's developer dashboard.",
        ),
        SignInProblem::AccountNotAllowed => gettext(
            locale,
            "Spotify didn't let this account use this Client ID. Sign in with the Spotify account that registered it, which needs Premium.",
        ),
        SignInProblem::NotOnUserList => gettext(
            locale,
            "This account isn't on your app's user list. Add it under User Management on Spotify's dashboard, or sign in with the account that created the app.",
        ),
        SignInProblem::OwnerNeedsPremium => gettext(
            locale,
            "Spotify says the account that created the app has no Premium. Create the app on an account with Premium.",
        ),
        SignInProblem::Declined => gettext(
            locale,
            "Access was declined on Spotify's page. Sign in again and choose Agree.",
        ),
        SignInProblem::NoConnection => gettext(
            locale,
            "Couldn't reach Spotify. Check your internet connection and Proxy Settings, then sign in again.",
        ),
        SignInProblem::NoAnswer => gettext(
            locale,
            "Spotify's page never came back. If it said “Invalid redirect URI”, add the address exactly, save, and sign in again.",
        ),
        SignInProblem::SharedRetired => gettext(
            locale,
            "Spotify no longer accepts the shared sign-in RustiSpot used before. Register RustiSpot to keep listening.",
        ),
        SignInProblem::Expired => {
            gettext(locale, "Your Spotify sign-in expired. Please sign in again.")
        }
    }
    .into_owned()
}

fn wrapped(ui: &mut egui::Ui, text: impl Into<String>, font: egui::FontId, color: egui::Color32) {
    ui.add(egui::Label::new(egui::RichText::new(text.into()).font(font).color(color)).wrap());
}

/// The logo, the Client ID and the button: everything that signs in. Beside
/// the steps, `beside` is the column's width.
fn sign_in_column(app: &mut App, ui: &mut egui::Ui, connecting: bool, beside: Option<f32>) {
    let palette = app.palette;
    let locale = app.locale;
    let ctx = ui.ctx().clone();
    let steps = beside.is_some();
    ui.set_width(beside.unwrap_or(COLUMN));
    ui.spacing_mut().item_spacing.y = 8.0;
    // Beside the steps, or in a short window, the card has more to hold in
    // the same height, so the heading is smaller.
    let compact = steps || ctx.content_rect().height() < SKETCH_MIN_WINDOW;
    let logo_size = if compact { 56.0 } else { 72.0 };
    let (logo, _) = ui.allocate_exact_size(Vec2::splat(logo_size), egui::Sense::hover());
    theme::logo(ui, logo.center(), logo_size);
    ui.add_space(6.0);
    theme::text(
        ui,
        "RustiSpot",
        theme::bold(if compact { 26.0 } else { 30.0 }),
        palette.text,
    );
    if !compact {
        theme::text(
            ui,
            gettext(locale, "A native Spotify client."),
            theme::regular(14.5),
            palette.secondary,
        );
    }
    ui.add_space(if compact { 12.0 } else { 22.0 });
    match &app.auth {
        AuthStatus::WaitingForBrowser { url } => {
            let url = url.clone();
            ui.horizontal(|ui| {
                ui.add_space((ui.available_width() - 250.0).max(0.0) / 2.0);
                theme::spinner(ui, 18.0, palette.accent);
                theme::text(
                    ui,
                    gettext(locale, "Waiting for Spotify in your browser…"),
                    theme::medium(14.0),
                    palette.text,
                );
            });
            ui.add_space(6.0);
            if theme::link(
                ui,
                gettext(locale, "Didn't open? Open the sign-in page again"),
                theme::regular(13.0),
                palette.secondary,
            )
            .clicked()
            {
                ctx.open_url(egui::OpenUrl::new_tab(url));
            }
            match app.sign_in_wait.check_in(Instant::now()) {
                Some(left) if left.is_zero() => what_to_check(app, ui),
                Some(left) => ctx.request_repaint_after(left),
                None => {}
            }
            ui.add_space(6.0);
            if theme::pill_button(ui, &palette, &gettext(locale, "Cancel"), false).clicked() {
                app.actions.push(Action::CancelSignIn);
            }
        }
        _ if connecting => {
            ui.horizontal(|ui| {
                let message = if app.soloist_waiting() && app.is_connected() {
                    app.soloist_wait_message()
                } else {
                    gettext(locale, "Connecting to Spotify…")
                };
                let gap = ui.spacing().item_spacing.x;
                let galley = crate::bidi::layout(
                    ui.painter(),
                    &message,
                    theme::medium(14.0),
                    palette.text,
                    (ui.available_width() - 18.0 - gap).max(0.0),
                    1,
                    Some(crate::bidi::ELLIPSIS),
                );
                let width = 18.0 + gap + galley.size().x;
                ui.add_space((ui.available_width() - width).max(0.0) / 2.0);
                theme::spinner(ui, 18.0, palette.accent);
                ui.add(egui::Label::new(galley).selectable(false));
            });
        }
        status => {
            let (step, problem) = match status {
                AuthStatus::Failed(message) => (None, Some(message.clone())),
                AuthStatus::Refused(problem) => (
                    step_to_check(*problem).filter(|_| steps),
                    Some(problem_text(locale, *problem)),
                ),
                _ => (None, None),
            };
            // The field says what is wrong with a Client ID as it is typed,
            // which the last failure no longer knows about.
            let mistyped = app
                .settings
                .web_client_id
                .as_deref()
                .is_some_and(|id| !crate::auth::looks_like_client_id(id));
            let failed = problem.is_some();
            if let Some(problem) = problem.filter(|_| !mistyped) {
                if let Some(step) = step {
                    wrapped(
                        ui,
                        // Translators: {number} is the number of a setup step, such as 2.
                        gettext(locale, "Check step {number}")
                            .replace("{number}", &(step as usize).to_string()),
                        theme::bold(14.0),
                        palette.text,
                    );
                }
                wrapped(ui, problem, theme::regular(13.0), palette.danger);
                ui.add_space(4.0);
            }
            client_id_field(app, ui);
            ui.add_space(4.0);
            let ready = app
                .settings
                .web_client_id
                .as_deref()
                .is_some_and(crate::auth::looks_like_client_id);
            // Readable while it waits for a Client ID: a dimmed green under
            // dark text was hard to make out on the dark theme. Drawn without
            // a disabled scope, which would halve it again.
            if big_button_painted(
                ui,
                app,
                &gettext(locale, "Sign in with Spotify"),
                true,
                ready,
            ) {
                app.actions.push(Action::SignIn);
            }
            // A problem needs the room more in the smallest window.
            if !failed && !mistyped {
                ui.add_space(10.0);
                wrapped(
                    ui,
                    gettext(
                        locale,
                        "Sign in through your browser. RustiSpot never sees your password. Local playback needs Spotify Premium.",
                    ),
                    theme::regular(12.5),
                    palette.secondary,
                );
            }
            if !steps {
                ui.add_space(4.0);
                if theme::link(
                    ui,
                    gettext(locale, "How to register RustiSpot"),
                    theme::regular(13.0),
                    palette.secondary,
                )
                .clicked()
                {
                    ctx.data_mut(|data| data.insert_temp(egui::Id::unique(STEPS_OPEN), true));
                }
            }
        }
    }
    // Waiting for Soloist is brief, and the app opens by itself if it isn't.
    if app.is_connected() && app.soloist_waiting() {
        return;
    }
    #[cfg(target_os = "macos")]
    if matches!(app.auth, AuthStatus::Starting | AuthStatus::SignedOut)
        || (app.keychain_unavailable
            && matches!(app.auth, AuthStatus::Failed(_) | AuthStatus::Refused(_)))
    {
        keychain_help(
            ui,
            &app.palette,
            app.locale,
            matches!(app.auth, AuthStatus::Starting),
            app.keychain_unavailable,
        );
    }
    let proxy_id = egui::Id::unique("login-proxy-open");
    let mut proxy_open = ui
        .data(|data| data.get_temp::<bool>(proxy_id))
        .unwrap_or(false);
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        ui.with_layout(Layout::top_down(Align::Center), |ui| {
            if theme::link(
                ui,
                gettext(locale, "Proxy Settings"),
                theme::regular(13.0),
                palette.secondary,
            )
            .clicked()
            {
                proxy_open = !proxy_open;
            }
        });
    });
    ui.add_space(4.0);
    if proxy_open {
        proxy_fields(ui, app);
    }
    ui.data_mut(|data| data.insert_temp(proxy_id, proxy_open));
}

/// The listener's own app's Client ID, kept in settings as Settings keeps it.
fn client_id_field(app: &mut App, ui: &mut egui::Ui) {
    let palette = app.palette;
    let locale = app.locale;
    let mut client_id = app.settings.web_client_id.clone().unwrap_or_default();
    let response = Frame::new()
        .fill(palette.surface)
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::symmetric(12, 9))
        .show(ui, |ui| {
            super::widgets::text_edit(
                ui,
                locale,
                egui::TextEdit::singleline(&mut client_id)
                    .id(egui::Id::unique("login-client-id"))
                    .hint_text(egui::RichText::new(gettext(locale, "Client ID")).color(palette.dim))
                    .font(theme::regular(14.0))
                    .frame(egui::Frame::NONE)
                    .desired_width(ui.available_width()),
            )
        })
        .inner;
    if response.changed() {
        let trimmed = client_id.trim().to_string();
        app.settings.web_client_id = (!trimmed.is_empty()).then_some(trimmed);
        app.mark_settings_dirty();
    }
    let typed = client_id.trim();
    if !typed.is_empty()
        && let Some(flaw) = crate::auth::client_id_flaw(typed)
    {
        wrapped(
            ui,
            flaw_text(locale, flaw),
            theme::regular(12.0),
            palette.danger,
        );
    }
}

/// What is wrong with what was typed as a Client ID.
fn flaw_text(locale: crate::i18n::Locale, flaw: ClientIdFlaw) -> String {
    match flaw {
        // Translators: {count} is how many characters were pasted, such as 31.
        ClientIdFlaw::Length(count) => gettext(
            locale,
            "A Client ID is 32 characters long, and this is {count}. Copy it again from Spotify's dashboard.",
        )
        .replace("{count}", &count.to_string()),
        ClientIdFlaw::Characters => gettext(
            locale,
            "A Client ID has only digits and the letters a to f. Copy it again from Spotify's dashboard.",
        )
        .into_owned(),
    }
}

/// One numbered step of a setup.
pub(super) fn step(
    ui: &mut egui::Ui,
    palette: &theme::Palette,
    number: usize,
    text: &str,
    extra: impl FnOnce(&mut egui::Ui),
) {
    let soft = super::blend(palette.panel, palette.accent, 0.18);
    step_with_badge(ui, palette, number, (soft, palette.accent), text, extra);
}

/// [`step`] with its badge's fill and ink.
fn step_with_badge(
    ui: &mut egui::Ui,
    palette: &theme::Palette,
    number: usize,
    (fill, ink): (egui::Color32, egui::Color32),
    text: &str,
    extra: impl FnOnce(&mut egui::Ui),
) {
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 10.0;
        let (badge, _) = ui.allocate_exact_size(Vec2::splat(22.0), egui::Sense::hover());
        ui.painter().circle_filled(badge.center(), 11.0, fill);
        ui.painter().text(
            badge.center(),
            egui::Align2::CENTER_CENTER,
            number.to_string(),
            theme::bold(12.0),
            ink,
        );
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            ui.add_space(2.0);
            wrapped(ui, text, theme::regular(13.5), palette.text);
            extra(ui);
        });
    });
    ui.add_space(4.0);
}

/// How to create the app RustiSpot signs in with, the same steps the
/// guide gives (getting-started.md, Register RustiSpot with Spotify), with
/// a picture of Spotify's form where the window has room for it.
fn setup_steps(app: &App, ui: &mut egui::Ui, width: f32, sketch: bool) {
    let palette = app.palette;
    let locale = app.locale;
    let ctx = ui.ctx().clone();
    let current = current_step(app, &ctx);
    let mark = step_mark(&app.auth, &palette);
    let badge = |step: SetupStep| {
        if step == current {
            mark
        } else {
            (
                super::blend(palette.panel, palette.accent, 0.18),
                palette.accent,
            )
        }
    };
    let item =
        |ui: &mut egui::Ui, step: SetupStep, text: &str, extra: &mut dyn FnMut(&mut egui::Ui)| {
            step_with_badge(ui, &palette, step as usize, badge(step), text, extra)
        };
    ui.set_width(width);
    ui.spacing_mut().item_spacing.y = 6.0;
    ui.add_space(4.0);
    theme::text(
        ui,
        gettext(locale, "Register RustiSpot"),
        theme::bold(18.0),
        palette.text,
    );
    wrapped(
        ui,
        gettext(
            locale,
            "Spotify asks for this once. It takes about two minutes.",
        ),
        theme::regular(13.0),
        palette.secondary,
    );
    ui.add_space(6.0);
    if sketch {
        dashboard_sketch(ui, locale, &palette, width, current, mark);
        ui.add_space(6.0);
    }
    item(
        ui,
        SetupStep::CreateApp,
        &gettext(
            locale,
            "With a Premium account, choose Create app on Spotify's dashboard. Any name will do.",
        ),
        &mut |ui| {
            if theme::pill_button(ui, &palette, &gettext(locale, "Open dashboard"), false)
                .on_hover_text(DASHBOARD_URL)
                .clicked()
            {
                ctx.open_url(egui::OpenUrl::new_tab(DASHBOARD_URL));
                ctx.data_mut(|data| data.insert_temp(egui::Id::unique(DASHBOARD_OPENED), true));
            }
        },
    );
    item(
        ui,
        SetupStep::RedirectUri,
        &gettext(locale, "Under Redirect URIs, add exactly:"),
        &mut |ui| redirect_uri_row(ui, locale, &palette),
    );
    item(
        ui,
        SetupStep::WebApi,
        &gettext(locale, "Tick Web API, accept the terms, and save."),
        &mut |_| {},
    );
    item(
        ui,
        SetupStep::ClientId,
        &gettext(locale, "Paste the Client ID into the field and sign in."),
        &mut |_| {},
    );
}

/// The fill and ink that mark the current step: the accent, the danger
/// colour for a step Spotify reported wrong, and the warning colour for one
/// that is only worth checking.
fn step_mark(auth: &AuthStatus, palette: &theme::Palette) -> (egui::Color32, egui::Color32) {
    match auth {
        AuthStatus::Refused(SignInProblem::NoAnswer) => (palette.warning, palette.panel),
        AuthStatus::Refused(problem) if step_to_check(*problem).is_some() => {
            (palette.danger, palette.panel)
        }
        _ => (palette.accent, palette.on_accent),
    }
}

/// A drawing of the form on Spotify's dashboard, or of the app's page once
/// it is saved, with the field `step` is about marked. Schematic on
/// purpose: it shows where things are, not what Spotify's page looks like.
/// The field names stay in English, as the dashboard has them.
fn dashboard_sketch(
    ui: &mut egui::Ui,
    locale: crate::i18n::Locale,
    palette: &theme::Palette,
    width: f32,
    step: SetupStep,
    (mark, ink): (egui::Color32, egui::Color32),
) {
    const PAD: f32 = 12.0;
    const LABEL: f32 = 84.0;
    const ROW: f32 = 24.0;
    const PITCH: f32 = 31.0;
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(width, SKETCH_HEIGHT), egui::Sense::hover());
    let caption = gettext(locale, "Sketch of Spotify's page");
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, &*caption));
    let painter = ui.painter();
    painter.rect(
        rect,
        CornerRadius::same(10),
        palette.window,
        Stroke::new(1.0, palette.outline),
        egui::StrokeKind::Inside,
    );
    // Text from `left`, centred on `y`, cut to `room`.
    let write = |left: f32, y: f32, room: f32, text: &str, font: egui::FontId, color| {
        let galley = crate::bidi::layout(
            painter,
            text,
            font,
            color,
            room.max(0.0),
            1,
            Some(crate::bidi::ELLIPSIS),
        );
        painter.galley(pos2(left, y - galley.size().y / 2.0), galley, color);
    };
    let inner = rect.shrink(PAD);
    write(
        inner.left(),
        inner.top() + 5.0,
        inner.width(),
        &caption,
        theme::regular(11.0),
        palette.secondary,
    );
    let row = |index: usize| {
        Rect::from_min_size(
            pos2(inner.left(), inner.top() + 19.0 + index as f32 * PITCH),
            Vec2::new(inner.width(), ROW),
        )
    };
    let field = |index: usize, label: &str, value: &str, font: egui::FontId| {
        let row = row(index);
        write(
            row.left(),
            row.center().y,
            LABEL - 6.0,
            label,
            theme::medium(11.5),
            palette.text,
        );
        let input = row.with_min_x(row.left() + LABEL);
        painter.rect(
            input,
            CornerRadius::same(5),
            palette.surface,
            Stroke::new(1.0, palette.outline),
            egui::StrokeKind::Inside,
        );
        write(
            input.left() + 7.0,
            input.center().y,
            input.width() - 14.0,
            value,
            font,
            palette.secondary,
        );
        input
    };
    let name = field(
        0,
        "App name",
        &gettext(locale, "Any name"),
        theme::regular(11.5),
    );
    let marked = if step == SetupStep::ClientId {
        field(1, "Client ID", "••••••••••••••••", theme::regular(11.5))
    } else {
        let redirect = field(
            1,
            "Redirect URIs",
            &crate::auth::personal_redirect_uri(),
            egui::FontId::monospace(10.5),
        );
        let last = row(2);
        let tick = Rect::from_center_size(
            pos2(last.left() + LABEL + 8.0, last.center().y),
            Vec2::splat(14.0),
        );
        painter.rect(
            tick,
            CornerRadius::same(3),
            palette.surface_active,
            Stroke::new(1.0, palette.secondary),
            egui::StrokeKind::Inside,
        );
        painter.line(
            vec![
                tick.center() + Vec2::new(-3.5, 0.0),
                tick.center() + Vec2::new(-1.0, 2.5),
                tick.center() + Vec2::new(3.5, -3.0),
            ],
            Stroke::new(1.5, palette.text),
        );
        write(
            tick.right() + 7.0,
            last.center().y,
            70.0,
            "Web API",
            theme::medium(11.5),
            palette.text,
        );
        let save = last.with_min_x(last.right() - 58.0);
        painter.rect_filled(save, ROW / 2.0, palette.surface_active);
        painter.text(
            save.center(),
            egui::Align2::CENTER_CENTER,
            "Save",
            theme::medium(11.5),
            palette.text,
        );
        match step {
            SetupStep::CreateApp => name,
            SetupStep::RedirectUri => redirect,
            SetupStep::WebApi | SetupStep::ClientId => last.with_min_x(last.left() + LABEL - 5.0),
        }
    };
    let ring = marked.expand(3.0);
    painter.rect_stroke(
        ring,
        CornerRadius::same(7),
        Stroke::new(2.0, mark),
        egui::StrokeKind::Inside,
    );
    // The step's number on the mark's corner ties it to the list below.
    let corner = ring.right_top();
    painter.circle_filled(corner, 8.0, mark);
    painter.text(
        corner,
        egui::Align2::CENTER_CENTER,
        (step as usize).to_string(),
        theme::bold(10.5),
        ink,
    );
}

/// What to look at while the browser has the sign-in and nothing came back.
/// Spotify keeps a redirect URI it does not know on its own page and never
/// tells the app, so this asks rather than claims. An unknown Client ID was
/// ruled out before the browser.
fn what_to_check(app: &App, ui: &mut egui::Ui) {
    let palette = app.palette;
    ui.add_space(4.0);
    wrapped(
        ui,
        gettext(
            app.locale,
            "Does Spotify's page say “Invalid redirect URI”? Add this address to your app exactly, save, and sign in again.",
        ),
        theme::regular(12.5),
        palette.secondary,
    );
    ui.horizontal(|ui| {
        ui.add_space((ui.available_width() - 310.0).max(0.0) / 2.0);
        redirect_uri_row(ui, app.locale, &palette);
    });
    if theme::link(
        ui,
        gettext(app.locale, "Open dashboard"),
        theme::regular(13.0),
        palette.secondary,
    )
    .on_hover_text(DASHBOARD_URL)
    .clicked()
    {
        ui.ctx().open_url(egui::OpenUrl::new_tab(DASHBOARD_URL));
    }
}

/// The redirect URI to paste, with a button that copies it.
fn redirect_uri_row(ui: &mut egui::Ui, locale: crate::i18n::Locale, palette: &theme::Palette) {
    let uri = crate::auth::personal_redirect_uri();
    crate::ui::widgets::copyable_text(
        ui,
        palette,
        locale,
        egui::Id::unique(REDIRECT_COPIED),
        &uri,
        12.5,
        crate::ui::widgets::CopyFit::Wrap,
    );
}

/// The card: `base` tall around the window's centre, as it has always been,
/// and extended downwards when the `content` it measured last frame needs
/// more, up to the `room` the window has.
fn card_rect(rect: Rect, width: f32, base: f32, content: Option<f32>, room: f32) -> Rect {
    // The Frame's inner margin and its one-point stroke, above and below.
    let margins = 2.0 * f32::from(card_padding(room, content)) + 2.0;
    let height = content
        .map_or(base, |content| content + margins)
        .max(base)
        .min(room);
    // Past the room it would have, slide up rather than over the version line.
    let top = (rect.center().y - 20.0 - base / 2.0)
        .min(rect.bottom() - 52.0 - height)
        .max(rect.bottom() - 52.0 - room);
    Rect::from_min_size(
        pos2(rect.center().x - width / 2.0, top),
        Vec2::new(width, height),
    )
}

fn card_padding(room: f32, content: Option<f32>) -> i8 {
    ((room - content.unwrap_or(0.0) - 2.0) / 2.0).clamp(12.0, 36.0) as i8
}

fn proxy_fields(ui: &mut egui::Ui, app: &mut App) {
    let palette = app.palette;
    let mut changed = false;
    let mut apply = false;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        let row_width: f32 = ProxyMode::ALL
            .iter()
            .map(|choice| {
                let galley = ui.painter().layout_no_wrap(
                    choice.label(app.locale).into_owned(),
                    theme::medium(13.0),
                    palette.text,
                );
                galley.size().x + 24.0
            })
            .sum::<f32>()
            + 6.0 * (ProxyMode::ALL.len() - 1) as f32;
        ui.add_space((ui.available_width() - row_width).max(0.0) / 2.0);
        for choice in ProxyMode::ALL {
            if theme::soft_button(
                ui,
                &palette,
                None,
                &choice.label(app.locale),
                app.settings.proxy_mode == choice,
            )
            .clicked()
                && app.settings.proxy_mode != choice
            {
                app.settings.proxy_mode = choice;
                changed = true;
                apply = !choice.is_manual();
            }
        }
    });
    if app.settings.proxy_mode.is_manual() {
        ui.add_space(10.0);
        if super::widgets::proxy_manual_form(
            ui,
            &palette,
            app.locale,
            &mut app.settings.proxy_host,
            &mut app.settings.proxy_port,
            &mut app.settings.proxy_username,
            &mut app.settings.proxy_password,
        ) {
            changed = true;
        }
        ui.add_space(6.0);
        super::widgets::proxy_scope_note(ui, &palette, app.locale, app.settings.proxy_mode);
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            if theme::pill_button(ui, &palette, &gettext(app.locale, "Apply settings"), true)
                .clicked()
            {
                apply = true;
            }
        });
    }
    if changed {
        app.actions.push(Action::ProxyEdited);
        app.mark_settings_dirty();
    }
    if apply {
        app.actions.push(Action::ApplyProxy);
    }
}

pub(super) fn big_button(ui: &mut egui::Ui, app: &App, label: &str) -> bool {
    let enabled = ui.is_enabled();
    big_button_painted(ui, app, label, false, enabled)
}

/// `big_button` whose label stays readable while it is disabled.
pub(super) fn step_button(ui: &mut egui::Ui, app: &App, label: &str) -> bool {
    let enabled = ui.is_enabled();
    big_button_painted(ui, app, label, true, enabled)
}

/// The big button; `enabled` decides whether it takes a click, so a caller
/// can keep it readable without the disabled scope's dimming.
fn big_button_painted(
    ui: &mut egui::Ui,
    app: &App,
    label: &str,
    readable: bool,
    enabled: bool,
) -> bool {
    let palette = app.palette;
    let muted = readable && !enabled;
    let color = if muted {
        palette.secondary
    } else {
        palette.on_accent
    };
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_string(), theme::bold(15.0), color);
    let size = Vec2::new(ui.available_width().min(300.0), 46.0);
    let sense = if enabled {
        egui::Sense::click()
    } else {
        egui::Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(size, sense);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, label));
    let fill = if muted {
        palette.surface_active
    } else if !enabled {
        palette.accent.gamma_multiply(0.45)
    } else {
        let lit = crate::motion::fade(ui, response.id, response.hovered());
        crate::motion::mix(palette.accent, palette.accent_hover, lit)
    };
    ui.painter().rect_filled(rect, 23.0, fill);
    ui.painter()
        .galley(rect.center() - galley.size() / 2.0, galley, color);
    theme::focus_ring(ui, &response);
    enabled && response.clicked()
}

/// Keep the explanation visible while macOS may be waiting for approval.
/// A failed restore leaves the retry instructions open on the sign-in screen.
#[cfg(any(target_os = "macos", test))]
fn keychain_help(
    ui: &mut egui::Ui,
    palette: &theme::Palette,
    locale: crate::i18n::Locale,
    starting: bool,
    unavailable: bool,
) {
    let title = gettext(locale, "macOS Keychain");
    let id = ui.make_persistent_id("keychain-help");
    let expanded = ui.data(|data| data.get_temp::<bool>(id)).unwrap_or(false);
    ui.add_space(6.0);
    if !starting && !unavailable {
        if theme::link(ui, title.clone(), theme::regular(13.0), palette.secondary).clicked() {
            ui.data_mut(|data| data.insert_temp(id, !expanded));
        }
        if !expanded {
            return;
        }
    }
    Frame::new()
        .fill(super::blend(palette.panel, palette.accent, 0.07))
        .stroke(Stroke::new(1.0, palette.outline))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::same(14))
        .show(ui, |ui| {
            ui.with_layout(Layout::top_down(Align::Min), |ui| {
                if starting || unavailable {
                    ui.horizontal(|ui| {
                        theme::icon(ui, theme::Icon::Lock, 16.0, palette.accent);
                        theme::text(ui, title, theme::bold(14.0), palette.text);
                    });
                }
                wrapped(
                    ui,
                    gettext(locale, "Keychain protects your saved sign-in. If you trust this copy of RustiSpot, enter your Mac password only in the macOS prompt. Choose “Always Allow” to remember access or “Allow” for this time only."),
                    theme::regular(13.0),
                    palette.secondary,
                );
                if unavailable {
                    wrapped(
                        ui,
                        gettext(locale, "Access unavailable. If you chose “Deny”, quit and reopen RustiSpot to try again."),
                        theme::medium(13.0),
                        palette.text,
                    );
                }
            });
        });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{app::AppOptions, backend::Waker, paths::AppDirs, settings::Settings};

    #[test]
    fn the_card_respects_reserved_titlebar_space_and_the_footer() {
        for size in [Vec2::new(760.0, 520.0), Vec2::new(1400.0, 900.0)] {
            for origin in [egui::Pos2::ZERO, pos2(20.0, 30.0)] {
                let rect = Rect::from_min_size(origin, size);
                for inset in [24.0, 52.0] {
                    let room = size.y - inset - 52.0;
                    for content in [None, Some(350.0), Some(800.0)] {
                        let card =
                            card_rect(rect, size.x - 48.0, 400.0_f32.min(room), content, room);
                        assert!(
                            card.top() >= rect.top() + inset,
                            "card overlaps the reserved top area: {card:?}, inset={inset}"
                        );
                        assert!(
                            card.bottom() <= rect.bottom() - 52.0,
                            "card overlaps the footer: {card:?}"
                        );
                        assert_eq!(card.left(), rect.left() + 24.0);
                        assert_eq!(card.right(), rect.right() - 24.0);
                    }
                }
            }
        }
    }

    const PROBLEMS: [SignInProblem; 10] = [
        SignInProblem::MalformedClientId,
        SignInProblem::UnknownClient,
        SignInProblem::AccountNotAllowed,
        SignInProblem::NotOnUserList,
        SignInProblem::OwnerNeedsPremium,
        SignInProblem::Declined,
        SignInProblem::NoConnection,
        SignInProblem::NoAnswer,
        SignInProblem::SharedRetired,
        SignInProblem::Expired,
    ];

    /// Every problem has words of its own, and only those a setup step can
    /// put right name one.
    #[test]
    fn each_sign_in_problem_has_its_own_message_and_step() {
        let text = |problem| problem_text(crate::i18n::Locale::English, problem);
        let messages: std::collections::HashSet<_> = PROBLEMS.map(text).into_iter().collect();
        assert_eq!(messages.len(), PROBLEMS.len());
        for (problem, step, says) in [
            (
                SignInProblem::UnknownClient,
                Some(SetupStep::ClientId),
                "doesn't know this Client ID",
            ),
            (
                SignInProblem::OwnerNeedsPremium,
                Some(SetupStep::CreateApp),
                "Premium",
            ),
            (SignInProblem::NotOnUserList, None, "User Management"),
            (SignInProblem::Declined, None, "declined"),
            (SignInProblem::NoConnection, None, "internet connection"),
        ] {
            assert_eq!(step_to_check(problem), step, "{problem:?}");
            assert!(text(problem).contains(says), "{problem:?}");
        }
        // Silence is not proof: the redirect URI is offered, not blamed.
        assert_eq!(
            step_to_check(SignInProblem::NoAnswer),
            Some(SetupStep::RedirectUri)
        );
        assert!(text(SignInProblem::NoAnswer).contains("If it said"));
        let palette = theme::Palette::dark();
        let mark = |problem| step_mark(&AuthStatus::Refused(problem), &palette).0;
        assert_eq!(mark(SignInProblem::NoAnswer), palette.warning);
        assert_eq!(mark(SignInProblem::UnknownClient), palette.danger);
        assert_eq!(mark(SignInProblem::Declined), palette.accent);
    }

    #[test]
    fn a_mistyped_client_id_is_explained() {
        let locale = crate::i18n::Locale::English;
        assert!(flaw_text(locale, ClientIdFlaw::Length(31)).contains("this is 31"));
        assert!(flaw_text(locale, ClientIdFlaw::Characters).contains("a to f"));
    }

    /// What to check comes when the listener returns from the browser, or
    /// after a while, and not before.
    #[test]
    fn what_to_check_waits_for_a_return_or_a_while() {
        let now = Instant::now();
        let mut wait = SignInWait::started(now);
        wait.focus(true);
        assert_eq!(wait.check_in(now), Some(CHECK_AFTER), "never left");
        wait.focus(false);
        assert_eq!(
            wait.check_in(now + Duration::from_secs(5)),
            Some(CHECK_AFTER - Duration::from_secs(5))
        );
        assert_eq!(wait.check_in(now + CHECK_AFTER * 2), Some(Duration::ZERO));
        wait.focus(true);
        assert_eq!(wait.check_in(now), Some(Duration::ZERO));
    }

    /// The glow is a closed disc fading from its middle to nothing at its
    /// radius.
    #[test]
    fn a_glow_is_a_whole_disc() {
        let ctx = egui::Context::default();
        let mut output = ctx.run_ui(Default::default(), |ui| {
            glow(ui.painter(), pos2(50.0, 50.0), 40.0, egui::Color32::RED);
        });
        let mesh = output
            .shapes
            .iter()
            .find_map(|clipped| match &clipped.shape {
                egui::Shape::Mesh(mesh) => Some(mesh.clone()),
                _ => None,
            })
            .expect("a glow mesh");
        output.textures_delta.clear();
        assert_eq!(mesh.vertices.len(), 1 + 3 * 64);
        assert_eq!(mesh.indices.len(), 3 * (64 + 2 * 64 * 2));
        assert!(
            mesh.indices
                .iter()
                .all(|&i| (i as usize) < mesh.vertices.len())
        );
        // Its middle is the full colour, its rim nothing, at the radius.
        assert_eq!(mesh.vertices[0].pos, pos2(50.0, 50.0));
        assert_eq!(mesh.vertices[0].color, egui::Color32::RED);
        for rim in &mesh.vertices[1 + 2 * 64..] {
            assert_eq!(rim.color, egui::Color32::TRANSPARENT);
            assert!((rim.pos.distance(pos2(50.0, 50.0)) - 40.0).abs() < 0.01);
        }
    }

    #[test]
    fn keychain_help_only_shows_retry_after_a_failed_restore() {
        for (starting, unavailable) in [(true, false), (false, true), (false, false)] {
            let ctx = egui::Context::default();
            ctx.enable_accesskit();
            theme::install(&ctx);
            let mut output = ctx.run_ui(Default::default(), |ui| {
                keychain_help(
                    ui,
                    &theme::Palette::dark(),
                    crate::i18n::Locale::English,
                    starting,
                    unavailable,
                );
            });
            output.textures_delta.clear();
            let tree = output.platform_output.accesskit_update.unwrap();
            let contains = |text: &str| {
                tree.nodes.iter().any(|(_, node)| {
                    [node.label(), node.value()]
                        .into_iter()
                        .flatten()
                        .any(|s| s.contains(text))
                })
            };
            assert_eq!(contains("Always Allow"), starting || unavailable);
            assert_eq!(contains("reopen RustiSpot"), unavailable);
        }
    }

    #[test]
    fn expanded_proxy_settings_remain_reachable_in_a_short_window() {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        theme::install(&ctx);
        let root = std::env::temp_dir().join(format!(
            "rustispot-proxy-short-login-{}",
            std::process::id()
        ));
        let mut app = App::new(
            &Waker::default(),
            AppDirs {
                config: root.join("config"),
                state: root.join("state"),
                cache: root.join("cache"),
            },
            Settings {
                proxy_mode: ProxyMode::Http,
                ..Default::default()
            },
            AppOptions {
                media_controls: false,
                restore_sign_in: false,
                tray: false,
                autostart: false,
            },
        );
        app.auth = AuthStatus::SignedOut;
        ctx.data_mut(|data| data.insert_temp(egui::Id::unique("login-proxy-open"), true));
        let screen = Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(760.0, 520.0));
        let mut frame = |events| {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(screen),
                    events,
                    ..Default::default()
                },
                |ui| show(&mut app, ui, false),
            );
            output.textures_delta.clear();
            output.platform_output.accesskit_update.unwrap()
        };
        let visible_button = |tree: &egui::accesskit::TreeUpdate, label: &str| {
            let bounds = tree
                .nodes
                .iter()
                .find(|(_, node)| {
                    node.label() == Some(label) && node.role() == egui::accesskit::Role::Button
                })
                .unwrap_or_else(|| panic!("missing accessible {label}"))
                .1
                .bounds()
                .unwrap();
            bounds.y0 >= 0.0 && bounds.y1 <= 480.0
        };
        let first = frame(vec![]);
        assert!(visible_button(&first, "Sign in with Spotify"));
        let center = |label: &str| {
            let bounds = first
                .nodes
                .iter()
                .find(|(_, node)| node.label() == Some(label))
                .unwrap_or_else(|| panic!("missing accessible {label}"))
                .1
                .bounds()
                .unwrap();
            (bounds.x0 + bounds.x1) / 2.0
        };
        assert!(
            (center("Proxy Settings") - center("Sign in with Spotify")).abs() < 1.0,
            "the proxy link stays centered under sign-in"
        );
        frame(vec![
            egui::Event::PointerMoved(egui::pos2(400.0, 250.0)),
            egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                phase: egui::TouchPhase::Move,
                delta: egui::vec2(0.0, -1000.0),
                source: egui::MouseWheelSource::Unknown,
                modifiers: egui::Modifiers::NONE,
            },
        ]);
        for _ in 0..30 {
            frame(vec![]);
        }
        assert!(
            visible_button(&frame(vec![]), "Apply settings"),
            "scrolling must reach Apply above the footer"
        );
    }
}
