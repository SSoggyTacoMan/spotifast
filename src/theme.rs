//! Shared palette, typography, icons, and base widgets.
//!
//! Inter provides real font weights, and Lucide provides a consistent icon set.
//! On macOS the interface is set in the system's own face instead, San
//! Francisco, read from the system at run time, and most icons are drawn
//! from its SF Symbols (`symbols.rs`).
//! All colors use [`Palette`] so light, dark, and album-art-tinted themes stay
//! consistent.

use crate::i18n::{Locale, gettext};
use egui::{Color32, CornerRadius, Rect, Response, Sense, Stroke, Vec2};
use fastframe_fonts::Weight;
use std::borrow::Cow;

/// A palette file from the themes directory.
pub type CustomTheme = fastframe_theme::CustomTheme<Palette>;
/// The palette files, and the Omarchy palette where the desktop has one.
pub type Catalog = fastframe_theme::Catalog<Palette>;

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Palette {
    pub dark: bool,
    pub window: Color32,
    pub panel: Color32,
    pub surface: Color32,
    pub surface_hover: Color32,
    pub surface_active: Color32,
    pub outline: Color32,
    pub text: Color32,
    pub secondary: Color32,
    pub dim: Color32,
    pub accent: Color32,
    pub accent_hover: Color32,
    pub on_accent: Color32,
    pub danger: Color32,
    pub warning: Color32,
    pub overlay: Color32,
    pub shadow: Color32,
    /// The colour a page's header fades from when album art does not tint
    /// it; its alpha is the strength. Transparent leaves the plain window.
    #[serde(default)]
    pub tint: Color32,
}

impl Palette {
    pub fn dark() -> Self {
        Self {
            dark: true,
            window: Color32::from_rgb(0x00, 0x00, 0x00),
            panel: Color32::from_rgb(0x12, 0x12, 0x12),
            surface: Color32::from_rgb(0x1f, 0x1f, 0x1f),
            surface_hover: Color32::from_rgb(0x2a, 0x2a, 0x2a),
            surface_active: Color32::from_rgb(0x33, 0x33, 0x33),
            outline: Color32::from_rgb(0x29, 0x29, 0x29),
            text: Color32::from_rgb(0xff, 0xff, 0xff),
            secondary: Color32::from_rgb(0xb3, 0xb3, 0xb3),
            dim: Color32::from_rgb(0x7a, 0x7a, 0x7a),
            accent: Color32::from_rgb(0x1e, 0xd7, 0x60),
            accent_hover: Color32::from_rgb(0x3b, 0xe4, 0x77),
            on_accent: Color32::from_rgb(0x00, 0x00, 0x00),
            danger: Color32::from_rgb(0xf1, 0x5e, 0x6c),
            warning: Color32::from_rgb(0xff, 0xa4, 0x2b),
            overlay: Color32::from_rgb(0x28, 0x28, 0x28),
            shadow: Color32::from_black_alpha(160),
            tint: Color32::TRANSPARENT,
        }
    }

    /// The palette for controls on a card, which is `surface` itself: their
    /// fills set apart from it, lighter in the dark and white in the light.
    pub fn on_card(self) -> Self {
        if !self.dark {
            return Self {
                surface: self.panel,
                ..self
            };
        }
        let lift = |fill| crate::ui::blend(fill, Color32::WHITE, 0.02);
        Self {
            surface: lift(self.surface),
            surface_hover: lift(self.surface_hover),
            surface_active: lift(self.surface_active),
            ..self
        }
    }

    pub fn light() -> Self {
        Self {
            dark: false,
            window: Color32::from_rgb(0xf8, 0xf9, 0xfb),
            panel: Color32::from_rgb(0xff, 0xff, 0xff),
            surface: Color32::from_rgb(0xee, 0xf0, 0xf3),
            surface_hover: Color32::from_rgb(0xe3, 0xe6, 0xeb),
            surface_active: Color32::from_rgb(0xd7, 0xdb, 0xe1),
            outline: Color32::from_rgb(0xdd, 0xe1, 0xe6),
            text: Color32::from_rgb(0x14, 0x17, 0x1a),
            secondary: Color32::from_rgb(0x53, 0x5b, 0x66),
            dim: Color32::from_rgb(0x8b, 0x93, 0x9e),
            accent: Color32::from_rgb(0x15, 0xa6, 0x4a),
            accent_hover: Color32::from_rgb(0x12, 0x8f, 0x40),
            on_accent: Color32::WHITE,
            danger: Color32::from_rgb(0xd6, 0x3b, 0x4c),
            warning: Color32::from_rgb(0xb8, 0x7a, 0x14),
            overlay: Color32::from_rgb(0xff, 0xff, 0xff),
            shadow: Color32::from_black_alpha(50),
            tint: Color32::TRANSPARENT,
        }
    }

    /// The hover fill of a disc filled with `text`, such as the play button.
    /// On a dark palette it is `text` a quarter brighter in linear light,
    /// capped at full brightness: the built-in dark text becomes white, and a
    /// theme's own text colour stays its colour (#1426). On a light palette
    /// it is `text` itself.
    pub fn text_hover(&self) -> Color32 {
        if !self.dark {
            return self.text;
        }
        // Premultiplied, so full brightness is the text's own alpha.
        let text = egui::Rgba::from(self.text);
        let brighter = |channel: f32| (channel * 1.25).min(text.a());
        egui::Rgba::from_rgba_premultiplied(
            brighter(text.r()),
            brighter(text.g()),
            brighter(text.b()),
            text.a(),
        )
        .into()
    }

    /// A colour derived from album art, softened so it can sit behind text.
    pub fn tint_from_art(&self, rgb: [u8; 3]) -> Color32 {
        let [r, g, b] = rgb.map(|c| c as f32 / 255.0);
        let max = r.max(g).max(b);
        let min = r.min(g).min(b);
        let lightness = (max + min) / 2.0;
        let target = if self.dark { 0.30 } else { 0.72 };
        let (r, g, b) = if lightness < 0.01 {
            (target, target, target)
        } else {
            let scale = target / lightness;
            (
                (r * scale).min(1.0),
                (g * scale).min(1.0),
                (b * scale).min(1.0),
            )
        };
        Color32::from_rgb((r * 255.0) as u8, (g * 255.0) as u8, (b * 255.0) as u8)
    }
}

impl fastframe_theme::Palette for Palette {
    fn base(base: fastframe_theme::Base) -> Self {
        match base {
            fastframe_theme::Base::Dark => Self::dark(),
            fastframe_theme::Base::Light => Self::light(),
        }
    }

    fn set(&mut self, name: &str, color: Color32) -> bool {
        match name {
            "window" => self.window = color,
            "panel" => self.panel = color,
            "surface" => self.surface = color,
            "surface_hover" => self.surface_hover = color,
            "surface_active" => self.surface_active = color,
            "outline" => self.outline = color,
            "text" => self.text = color,
            "secondary" => self.secondary = color,
            "dim" => self.dim = color,
            "accent" => self.accent = color,
            "accent_hover" => self.accent_hover = color,
            "on_accent" => self.on_accent = color,
            "danger" => self.danger = color,
            "warning" => self.warning = color,
            "overlay" => self.overlay = color,
            "shadow" => self.shadow = color,
            "tint" => self.tint = color,
            _ => return false,
        }
        true
    }

    /// Menus, tooltips and dialogs follow a file's window when it leaves
    /// `overlay` out, as Omarchy's template and the shared palettes do:
    /// otherwise they kept RustiSpot's own blue-grey on every other theme.
    /// The proportions are the built-in palettes': a step above the window
    /// toward the text in dark ones, the panel in light ones.
    fn derive(&mut self, given: &std::collections::BTreeSet<&str>) {
        if given.contains("overlay") || !given.contains("window") {
            return;
        }
        self.overlay = if self.dark {
            self.window.lerp_to_gamma(self.text, 0.08)
        } else {
            self.panel
        };
    }
}

impl fastframe_theme::PaletteBase for Palette {
    fn palette_base(&self) -> fastframe_theme::Base {
        fastframe_theme::Base::from_dark(self.dark)
    }
}

/// The palettes Follow system shows in light and dark mode.
pub type ThemePair = fastframe_theme::Pair<Palette>;

/// Adds the desktop's palettes to a normal launch: the eight shared palettes,
/// installed into the themes folder as files on the first launch, and
/// Omarchy's on Linux, with the packaged template and hook installed for the
/// user.
pub fn enable_desktop_themes(catalog: &mut Catalog) {
    catalog.enable_desktop_themes(fastframe_theme::DesktopThemes {
        slug: crate::DESKTOP_ID,
        omarchy_template: include_str!("../contrib/omarchy/rustispot.json.tpl"),
        // The first template blended every shade from the background and
        // foreground; an unchanged copy of it is upgraded to Omarchy's own
        // semantic shades.
        omarchy_previous_templates: &[include_str!("omarchy_template_v1.json.tpl")],
        presets: true,
    });
}

/// The status line under the Theme setting, empty when all is well.
pub fn catalog_detail(
    catalog: &Catalog,
    locale: Locale,
    selected: Option<&str>,
) -> Cow<'static, str> {
    status_detail(catalog.status(selected), locale)
}

/// The status line under a Follow system light or dark theme setting.
pub fn pair_detail(
    catalog: &Catalog,
    locale: Locale,
    pair: &ThemePair,
    base: fastframe_theme::Base,
) -> Cow<'static, str> {
    status_detail(pair.status(base, catalog), locale)
}

fn status_detail(status: Option<fastframe_theme::Status>, locale: Locale) -> Cow<'static, str> {
    use fastframe_theme::{Problem, Status};
    let Some(status) = status else {
        return Cow::Borrowed("");
    };
    match status {
        Status::Loading => gettext(locale, "Loading local themes…"),
        Status::SelectedUnavailable => gettext(
            locale,
            "The selected theme is unavailable. Keeping the last usable appearance. See the log for details.",
        ),
        Status::Problem(Problem::Unreadable) => gettext(
            locale,
            "The themes folder could not be read. See the log for details.",
        ),
        Status::Problem(Problem::TooManyEntries) => gettext(
            locale,
            "The themes folder has more than 512 entries. Keep fewer files there to list the custom palettes.",
        ),
        Status::Problem(Problem::TooManyThemes) => gettext(
            locale,
            "Only 128 custom palettes can be listed. Keep fewer JSON files in the themes folder to see the rest.",
        ),
        Status::Problem(Problem::OmarchyUnreadable) => gettext(
            locale,
            "The Omarchy palette could not be loaded. Keeping the last usable appearance. See the log for details.",
        ),
        Status::Problem(_) => gettext(
            locale,
            "Custom themes could not be loaded. Run rustispot reload-themes to try again.",
        ),
    }
}

pub const RADIUS: u8 = 8;
pub const RADIUS_SMALL: u8 = 4;
pub const ROW_HEIGHT: f32 = 56.0;
pub const COMPACT_ROW_HEIGHT: f32 = 48.0;
/// The compact track list: one line, no cover.
pub const THIN_ROW_HEIGHT: f32 = 36.0;
pub const PLAYER_BAR_HEIGHT: f32 = 88.0;
/// The narrowest either right-hand panel goes. The queue and the lyrics
/// take the same edge and swap places there, so a width that suits one
/// has to suit the other, or the window would jump on the swap.
pub const SIDE_PANEL_MIN_WIDTH: f32 = 280.0;
pub const TOP_BAR_HEIGHT: f32 = 56.0;
pub const CUSTOM_TOP_BAR_HEIGHT: f32 = 48.0;

/// Keep the custom Windows header close to its 36-point caption controls.
/// Linux's custom title bar keeps the ordinary height.
pub fn top_bar_height() -> f32 {
    if cfg!(windows) && fastframe_titlebar::enabled() {
        CUSTOM_TOP_BAR_HEIGHT
    } else {
        TOP_BAR_HEIGHT
    }
}

/// macOS hides the titlebar and draws the window content all the way to the
/// top edge, so whatever sits at the top of the window has to leave room for
/// the traffic lights. Zero everywhere else, and in fullscreen, where the
/// buttons are gone.
pub fn titlebar_inset(ctx: &egui::Context) -> f32 {
    if cfg!(target_os = "macos") && !ctx.input(|input| input.viewport().fullscreen.unwrap_or(false))
    {
        28.0
    } else {
        0.0
    }
}

pub fn regular(size: f32) -> egui::FontId {
    interface_font(system_face().is_some(), Weight::Regular, size)
}

pub fn medium(size: f32) -> egui::FontId {
    interface_font(system_face().is_some(), Weight::Medium, size)
}

pub fn semibold(size: f32) -> egui::FontId {
    interface_font(system_face().is_some(), Weight::SemiBold, size)
}

pub fn bold(size: f32) -> egui::FontId {
    interface_font(system_face().is_some(), Weight::Bold, size)
}

/// San Francisco's two optical sizes: the name their families go by and
/// where each stands on its `opsz` axis, which runs from 17 to 28.
///
/// Small text is not set at the axis's own start. AppKit tightens the
/// spacing of that cut as it draws it, which egui cannot do, so it comes
/// out about 8% wider here. At 20 a line is as long as AppKit sets it.
const SYSTEM_CUTS: [(&str, f32); 2] = [("text", 20.0), ("display", 28.0)];

/// The size from which macOS sets its interface in the display cut.
const DISPLAY_CUT_FROM: f32 = 20.0;

/// The interface's face at `weight`: the system's where `system` says it has
/// one, else Inter.
fn interface_font(system: bool, weight: Weight, size: f32) -> egui::FontId {
    if system {
        egui::FontId::new(size, system_family(weight, size))
    } else {
        weight.font_id(size)
    }
}

/// The family [`add_system_fonts`] adds for `weight` at `size`.
fn system_family(weight: Weight, size: f32) -> egui::FontFamily {
    static FAMILIES: std::sync::LazyLock<[[egui::FontFamily; 4]; 2]> =
        std::sync::LazyLock::new(|| {
            SYSTEM_CUTS.map(|(cut, _)| {
                Weight::ALL.map(|weight| {
                    egui::FontFamily::Name(format!("system-{cut}-{}", weight.value()).into())
                })
            })
        });
    let weight = match weight {
        Weight::Regular => 0,
        Weight::Medium => 1,
        Weight::SemiBold => 2,
        Weight::Bold => 3,
    };
    FAMILIES[usize::from(size >= DISPLAY_CUT_FROM)][weight].clone()
}

/// The system's face `bytes` at every interface weight and in both cuts. Each
/// family goes on to Inter and its fallbacks at the same weight, so a letter
/// the system's face lacks looks as it did before.
///
/// Inter's own families stay as they are, for the lyrics when they are set
/// in Inter and for the skins, which draw with them.
fn add_system_fonts(fonts: &mut egui::FontDefinitions, bytes: &'static [u8]) {
    for weight in Weight::ALL {
        let behind = fonts
            .families
            .get(&weight.family())
            .cloned()
            .unwrap_or_default();
        for (cut, optical_size) in SYSTEM_CUTS {
            let name = format!("system-{cut}-{}", weight.value());
            fonts.font_data.insert(
                name.clone(),
                std::sync::Arc::new(system_font_data(bytes, weight.value(), optical_size)),
            );
            let mut family = vec![name.clone()];
            family.extend(behind.iter().cloned());
            fonts
                .families
                .insert(egui::FontFamily::Name(name.into()), family);
        }
    }
}

/// The system's variable face at one weight and optical size.
fn system_font_data(bytes: &'static [u8], weight: f32, optical_size: f32) -> egui::FontData {
    let mut data = egui::FontData::from_static(bytes);
    data.tweak.coords =
        egui::epaint::text::VariationCoords::new([(b"wght", weight), (b"opsz", optical_size)]);
    data
}

/// Paints a running time, its digits each in a cell as wide as the widest,
/// so the time does not shiver as it counts. Inter's digits are all one
/// width already; San Francisco's are not, and egui cannot ask it for the
/// ones that are.
pub fn paint_time(
    painter: &egui::Painter,
    anchor: egui::Pos2,
    align: egui::Align2,
    time: &str,
    font: egui::FontId,
    color: Color32,
) {
    let (galley, width) = time_galley(painter, time, font, color);
    let rect = align.anchor_size(anchor, Vec2::new(width, galley.size().y));
    painter.galley(rect.min, galley, color);
}

/// A time laid out as [`paint_time`] paints it, and how wide it stands. The
/// galley alone stops at the last digit, short of the end of its cell, and
/// egui rounds its width, by more or less as that digit changes. So the width
/// comes from the cells: a right-aligned time would step a pixel otherwise.
pub fn time_galley(
    painter: &egui::Painter,
    time: &str,
    font: egui::FontId,
    color: Color32,
) -> (std::sync::Arc<egui::Galley>, f32) {
    let (digits, between) = painter.fonts_mut(|fonts| {
        let digits =
            std::array::from_fn(|digit| fonts.glyph_width(&font, char::from(b'0' + digit as u8)));
        let between: f32 = time
            .chars()
            .filter(|letter| !letter.is_ascii_digit())
            .map(|letter| fonts.glyph_width(&font, letter))
            .sum();
        (digits, between)
    });
    match time_job(time, &digits, &font, color) {
        Some((job, cells)) => (painter.layout_job(job), cells + between),
        None => {
            let galley = painter.layout_no_wrap(time.to_owned(), font, color);
            let width = galley.size().x;
            (galley, width)
        }
    }
}

/// `time` with every digit centred in a cell as wide as the widest of
/// `digits`, and how wide those cells are together. `None` when the digits
/// are all as wide as each other and the text can be set as it is.
fn time_job(
    time: &str,
    digits: &[f32; 10],
    font: &egui::FontId,
    color: Color32,
) -> Option<(egui::text::LayoutJob, f32)> {
    let widest = digits.iter().copied().fold(0.0, f32::max);
    if digits.iter().all(|width| widest - width < 0.01) {
        return None;
    }
    let format = egui::TextFormat::simple(font.clone(), color);
    let mut job = egui::text::LayoutJob::default();
    let mut owed = 0.0;
    let mut bytes = [0; 4];
    for letter in time.chars() {
        let room = letter
            .to_digit(10)
            .map_or(0.0, |digit| (widest - digits[digit as usize]) / 2.0);
        job.append(letter.encode_utf8(&mut bytes), owed + room, format.clone());
        owed = room;
    }
    let count = time.chars().filter(char::is_ascii_digit).count();
    Some((job, widest * count as f32))
}

/// Whether lyrics take the system's face, from the settings at each frame.
static SYSTEM_LYRICS_FACE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

pub fn use_system_lyrics_face(on: bool) {
    SYSTEM_LYRICS_FACE.store(on, std::sync::atomic::Ordering::Relaxed);
}

/// Whether this system has a lyrics face of its own to choose.
pub fn has_system_lyrics_face() -> bool {
    system_face().is_some()
}

/// The lyrics' face at a weight of 500, 600 or 700: San Francisco where
/// the system has it, as Spicy Lyrics Mobile bundles, else Inter.
pub fn lyrics_face(weight: u16, size: f32) -> egui::FontId {
    let system = SYSTEM_LYRICS_FACE.load(std::sync::atomic::Ordering::Relaxed);
    lyrics_font(system, weight, size)
}

/// [`lyrics_face`], with the lyrics' own setting given. Turned off it asks
/// for Inter by name, since the interface's face may be the system's too.
fn lyrics_font(system: bool, weight: u16, size: f32) -> egui::FontId {
    if system {
        return egui::FontId::new(size, egui::FontFamily::Name(lyrics_family(weight).into()));
    }
    match weight {
        ..=500 => Weight::Medium,
        501..=600 => Weight::SemiBold,
        _ => Weight::Bold,
    }
    .font_id(size)
}

fn lyrics_family(weight: u16) -> &'static str {
    match weight {
        ..=500 => "lyrics-500",
        501..=600 => "lyrics-600",
        _ => "lyrics-700",
    }
}

/// San Francisco's file, read once; `None` off macOS or when it is missing.
fn system_face() -> Option<&'static [u8]> {
    static FACE: std::sync::OnceLock<Option<&'static [u8]>> = std::sync::OnceLock::new();
    *FACE.get_or_init(|| {
        if !cfg!(target_os = "macos") || cfg!(test) {
            return None;
        }
        std::fs::read("/System/Library/Fonts/SFNS.ttf")
            .ok()
            .map(|bytes| &*Box::leak(bytes.into_boxed_slice()))
    })
}

/// The lyrics families, each its weight of the system's face, then Inter and
/// its fallbacks at the same weight.
fn add_lyrics_fonts(fonts: &mut egui::FontDefinitions) {
    for (weight, interface) in [
        (500, Weight::Medium),
        (600, Weight::SemiBold),
        (700, Weight::Bold),
    ] {
        let mut family = Vec::new();
        if let Some(bytes) = system_face() {
            let name = format!("{}-system", lyrics_family(weight));
            // The display cut: lyrics are set large.
            let data = system_font_data(bytes, f32::from(weight), 28.0);
            fonts
                .font_data
                .insert(name.clone(), std::sync::Arc::new(data));
            family.push(name);
        }
        family.extend(
            fonts
                .families
                .get(&interface.family())
                .cloned()
                .unwrap_or_default(),
        );
        fonts
            .families
            .insert(egui::FontFamily::Name(lyrics_family(weight).into()), family);
    }
}

/// How the desktop renders text, read once per process.
///
/// Tests use the platform's default instead of asking the desktop, so they
/// neither wait on D-Bus nor depend on the machine's settings.
pub fn text_rendering() -> fastframe_text::TextRendering {
    static RENDERING: std::sync::OnceLock<fastframe_text::TextRendering> =
        std::sync::OnceLock::new();
    *RENDERING.get_or_init(|| {
        if cfg!(test) {
            fastframe_text::TextRendering::platform_default()
        } else {
            fastframe_text::detect()
        }
    })
}

/// Install fonts, icons, and the base style once.
pub fn install(ctx: &egui::Context) {
    install_fonts(ctx);
    egui_extras::install_image_loaders(ctx);
    fastframe_icons::install::<Icon>(ctx);
    #[cfg(target_os = "macos")]
    if !cfg!(test) {
        crate::mac_symbols::warm_up();
    }
    fastframe_titlebar::install(ctx);
    // Keep UI icon textures, embedded SVG or macOS's own symbol, permanently
    // cached across hover transitions instead of letting egui's default
    // loader evict secondary icon sizes every pass (which re-rasterises and
    // re-uploads GPU textures on every row hover).
    ctx.add_texture_loader(std::sync::Arc::new(SvgIconTextureLoader::default()));
    // Colour emoji over every text egui draws (see `crate::emoji`).
    ctx.add_plugin(fastframe_emoji::EmojiPlugin::default());
}

/// macOS's own symbol for the icon at `uri`, where it has one. Everywhere
/// else, and in tests, which must not depend on the machine they run on,
/// every icon is its SVG.
fn system_symbol(uri: &str, size_hint: egui::load::SizeHint) -> Option<egui::ColorImage> {
    #[cfg(target_os = "macos")]
    if !cfg!(test) {
        return crate::symbols::image(uri, size_hint, crate::mac_symbols::mask);
    }
    let _ = (uri, size_hint);
    None
}

type SvgCacheKey = (String, egui::load::SizeHint, egui::TextureOptions);
type SvgCacheMap = std::collections::HashMap<SvgCacheKey, (Vec2, egui::TextureHandle)>;

#[derive(Default)]
struct SvgIconTextureLoader {
    cache: std::sync::Mutex<SvgCacheMap>,
}

impl egui::load::TextureLoader for SvgIconTextureLoader {
    fn id(&self) -> &str {
        concat!(module_path!(), "::SvgIconTextureLoader")
    }

    fn load(
        &self,
        ctx: &egui::Context,
        uri: &str,
        texture_options: egui::TextureOptions,
        size_hint: egui::load::SizeHint,
    ) -> egui::load::TextureLoadResult {
        if !(uri.starts_with("bytes://") && uri.ends_with(".svg")) {
            return Err(egui::load::LoadError::NotSupported);
        }
        let key = (uri.to_owned(), size_hint, texture_options);
        if let Ok(guard) = self.cache.lock()
            && let Some((source_size, handle)) = guard.get(&key)
        {
            return Ok(egui::load::TexturePoll::Ready {
                texture: egui::load::SizedTexture::new(handle.id(), *source_size),
            });
        }
        let drawn = match system_symbol(uri, size_hint) {
            Some(image) => egui::load::ImagePoll::Ready {
                image: std::sync::Arc::new(image),
            },
            None => ctx.try_load_image(uri, size_hint)?,
        };
        match drawn {
            egui::load::ImagePoll::Pending { size } => {
                Ok(egui::load::TexturePoll::Pending { size })
            }
            egui::load::ImagePoll::Ready { image } => {
                let source_size = image.source_size();
                let handle = ctx.load_texture(uri, image, texture_options);
                let texture = egui::load::SizedTexture::new(handle.id(), source_size);
                if let Ok(mut guard) = self.cache.lock() {
                    if guard.len() >= 512 {
                        guard.clear();
                    }
                    guard.insert(key, (source_size, handle));
                }
                Ok(egui::load::TexturePoll::Ready { texture })
            }
        }
    }

    fn forget(&self, uri: &str) {
        if let Ok(mut guard) = self.cache.lock() {
            guard.retain(|(cached_uri, _, _), _| cached_uri != uri);
        }
    }

    fn forget_all(&self) {
        if let Ok(mut guard) = self.cache.lock() {
            guard.clear();
        }
    }

    fn byte_size(&self) -> usize {
        self.cache
            .lock()
            .map_or(0, |guard| guard.values().map(|(_, h)| h.byte_size()).sum())
    }
}

/// Applies the palette to egui's own widgets so dialogs, menus, and text
/// fields agree with the custom views.
pub fn apply(ctx: &egui::Context, palette: &Palette) {
    let mut style = (*ctx.global_style()).clone();
    apply_to_style(&mut style, palette);
    ctx.set_global_style(style);
    crate::look::apply(ctx, palette);
}

/// Applies a palette to this view and children without changing global style.
pub fn apply_local(ui: &mut egui::Ui, palette: &Palette) {
    apply_to_style(ui.style_mut(), palette);
}

/// Gives this `ui`'s drop-downs, buttons and sliders `palette`'s fills.
pub fn fill_controls(ui: &mut egui::Ui, palette: &Palette) {
    control_fills(&mut ui.style_mut().visuals.widgets, palette);
}

fn control_fills(widgets: &mut egui::style::Widgets, palette: &Palette) {
    for (widget, fill) in [
        (&mut widgets.inactive, palette.surface),
        (&mut widgets.hovered, palette.surface_hover),
        (&mut widgets.active, palette.surface_active),
        (&mut widgets.open, palette.surface_hover),
    ] {
        widget.bg_fill = fill;
        widget.weak_bg_fill = fill;
    }
}

fn apply_to_style(style: &mut egui::Style, palette: &Palette) {
    let visuals = &mut style.visuals;
    *visuals = if palette.dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    visuals.dark_mode = palette.dark;
    // Glyph coverage, hinting and sub-pixel positions as the desktop draws
    // them: linear coverage in both themes on Linux, where egui's dark curve
    // (2c - c²) made text heavier than GTK's.
    text_rendering().apply_to_visuals(visuals);
    visuals.panel_fill = palette.panel;
    visuals.window_fill = palette.overlay;
    visuals.extreme_bg_color = palette.surface;
    visuals.faint_bg_color = palette.surface;
    visuals.code.bg_color = palette.surface;
    visuals.override_text_color = Some(palette.text);
    visuals.weak_text_color = Some(palette.secondary);
    visuals.hyperlink_color = palette.text;
    visuals.selection.bg_fill = palette.accent.gamma_multiply(0.35);
    visuals.selection.stroke = Stroke::new(1.0, palette.accent);
    visuals.window_stroke = Stroke::new(1.0, palette.outline);
    visuals.window_corner_radius = CornerRadius::same(RADIUS + 2);
    visuals.menu_corner_radius = CornerRadius::same(RADIUS);
    visuals.window_shadow = egui::epaint::Shadow {
        offset: [0, 6],
        blur: 24,
        spread: 0,
        color: palette.shadow,
    };
    visuals.popup_shadow = egui::epaint::Shadow {
        offset: [0, 4],
        blur: 16,
        spread: 0,
        color: palette.shadow,
    };
    let corner = CornerRadius::same(RADIUS_SMALL + 2);
    for widget in [
        &mut visuals.widgets.inactive,
        &mut visuals.widgets.hovered,
        &mut visuals.widgets.active,
        &mut visuals.widgets.open,
    ] {
        widget.corner_radius = corner;
        widget.bg_stroke = Stroke::NONE;
        widget.fg_stroke = Stroke::new(1.0, palette.text);
        widget.expansion = 0.0;
    }
    visuals.widgets.noninteractive.corner_radius = corner;
    visuals.widgets.noninteractive.bg_fill = palette.panel;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, palette.outline);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, palette.text);
    control_fills(&mut visuals.widgets, palette);
    visuals.text_cursor.stroke = Stroke::new(2.0, palette.accent);
    visuals.grid.striped = false;
    visuals.table.striped = false;
    visuals.slider_trailing_fill = true;
    visuals.handle_shape = egui::style::HandleShape::Circle;

    use egui::{FontId, TextStyle};
    style.text_styles = [
        (TextStyle::Small, regular(11.5)),
        (TextStyle::Body, regular(14.0)),
        (TextStyle::Button, regular(14.0)),
        (TextStyle::Heading, regular(22.0)),
        (TextStyle::Monospace, FontId::monospace(13.0)),
    ]
    .into();
    style.spacing.item_spacing = Vec2::new(8.0, 6.0);
    style.spacing.button_padding = Vec2::new(12.0, 6.0);
    style.spacing.interact_size = Vec2::new(40.0, 28.0);
    style.spacing.menu_margin = egui::Margin::same(6);
    style.spacing.window_margin = egui::Margin::same(16);
    style.spacing.scroll = egui::style::ScrollStyle {
        bar_width: 8.0,
        floating_width: 6.0,
        floating_allocated_width: 0.0,
        handle_min_length: 28.0,
        bar_inner_margin: 3.0,
        bar_outer_margin: 2.0,
        dormant_background_opacity: 0.0,
        dormant_handle_opacity: 0.0,
        active_background_opacity: 0.0,
        active_handle_opacity: 0.55,
        interact_handle_opacity: 0.85,
        foreground_color: true,
        ..egui::style::ScrollStyle::floating()
    };
    style.interaction.selectable_labels = false;
    style.interaction.tooltip_delay = 0.4;
    style.animation_time = crate::motion::ANIMATION_TIME;
    style.url_in_tooltip = false;
}

/// The system's face where it has one for its interface, and Inter at its
/// four weights with the monochrome emoji face right behind it
/// (so every emoji wears the same style, ahead of egui's own pair), then the
/// installed faces for the scripts Inter lacks, drawn the way the desktop
/// renders text.
fn install_fonts(ctx: &egui::Context) {
    let emoji = egui::FontData::from_static(include_bytes!("../assets/fonts/NotoEmoji.ttf"));
    // fastframe after eef4014 draws the platform's face by default;
    // RustiSpot keeps Inter.
    let mut fonts = fastframe_fonts::FontSetup::default()
        .primary(fastframe_fonts::Primary::Inter)
        .companion("noto_emoji", std::sync::Arc::new(emoji))
        .definitions();
    add_lyrics_fonts(&mut fonts);
    if let Some(bytes) = system_face() {
        add_system_fonts(&mut fonts, bytes);
    }
    text_rendering().apply_to(&mut fonts);
    ctx.set_fonts(fonts);
}

fastframe_icons::icons! {
    /// Every icon the interface draws. The shared Lucide icons come from
    /// fastframe-icons; the rest are RustiSpot's own files.
    pub enum Icon {
        prefix: "rustispot-icon-",
        directory: "../assets/icons/",
        ArrowLeft => lucide "arrow-left",
        ArrowLeftRight => "arrow-left-right",
        ArrowRight => "arrow-right",
        AudioLines => "audio-lines",
        BadgeCheck => "badge-check",
        Bookmark => "bookmark",
        BookmarkFilled => "bookmark-filled",
        Car => "car",
        Cast => "cast",
        Check => lucide "check",
        ChevronDown => lucide "chevron-down",
        ChevronLeft => lucide "chevron-left",
        ChevronRight => lucide "chevron-right",
        ChevronUp => lucide "chevron-up",
        ChevronsDownUp => "chevrons-down-up",
        ChevronsUpDown => "chevrons-up-down",
        CircleAlert => lucide "circle-alert",
        CircleCheck => lucide "circle-check",
        CirclePlay => "circle-play",
        CirclePlus => "circle-plus",
        CircleX => lucide "circle-x",
        Clock => lucide "clock",
        Compass => "compass",
        Copy => lucide "copy",
        CornerDownLeft => "corner-down-left",
        Disc => "disc-3",
        Ellipsis => lucide "ellipsis",
        Expand => "expand",
        Eye => "eye",
        EyeOff => "eye-off",
        ExternalLink => lucide "external-link",
        Gamepad => "gamepad-2",
        Globe => "globe",
        GripVertical => "grip-vertical",
        Headphones => "headphones",
        Heart => "heart",
        HeartFilled => "heart-filled",
        House => "house",
        Info => lucide "info",
        Laptop => "laptop",
        Library => "library",
        Languages => "languages",
        LayoutGrid => "layout-grid",
        LayoutList => "layout-list",
        ListEnd => "list-end",
        ListMusic => "list-music",
        ListPlus => "list-plus",
        ListVideo => "list-video",
        Image => "image",
        Loader => "loader-circle",
        LayoutPanelTop => "layout-panel-top",
        Lock => lucide "lock",
        Maximize => lucide "maximize-2",
        MaximizeScreen => "maximize",
        LogOut => lucide "log-out",
        Mic => lucide "mic",
        Minus => lucide "minus",
        Monitor => lucide "monitor",
        Moon => lucide "moon",
        Music => "music",
        Pause => lucide "pause",
        PauseFilled => "pause-filled",
        PanelLeft => lucide "panel-left",
        PanelRightClose => "panel-right-close",
        PanelRightOpen => "panel-right-open",
        PictureInPicture => "picture-in-picture",
        Pin => lucide "pin",
        PinOff => lucide "pin-off",
        Pencil => lucide "pencil",
        Play => lucide "play",
        PlayFilled => "play-filled",
        Plus => lucide "plus",
        Radio => "radio",
        Refresh => lucide "refresh-cw",
        Repeat => "repeat",
        Repeat1 => "repeat-1",
        Search => lucide "search",
        Settings => lucide "settings",
        Shrink => "shrink",
        Shuffle => "shuffle",
        ShuffleSmart => "shuffle-smart",
        SkipBack => "skip-back",
        SkipBackFilled => "skip-back-filled",
        SkipForward => "skip-forward",
        SkipForwardFilled => "skip-forward-filled",
        Smartphone => lucide "smartphone",
        Sparkles => "sparkles",
        Suggestion => "suggestion",
        Speaker => "speaker",
        Square => "square",
        SquarePen => lucide "square-pen",
        Sun => lucide "sun",
        Tablet => "tablet",
        Trash => lucide "trash-2",
        TrendingUp => "trending-up",
        Tv => "tv",
        User => lucide "user",
        Users => lucide "users",
        Volume => "volume",
        Volume1 => "volume-1",
        Volume2 => lucide "volume-2",
        VolumeX => lucide "volume-x",
        Watch => "watch",
        WifiOff => "wifi-off",
        X => lucide "x",
        Zap => "zap",
    }
}

/// A static icon.
pub fn icon(ui: &mut egui::Ui, icon: Icon, size: f32, color: Color32) -> Response {
    ui.add(icon.image(color, size))
}

/// Paints an icon centred in `rect` without allocating space.
pub fn paint_icon(ui: &egui::Ui, icon: Icon, rect: egui::Rect, size: f32, color: Color32) {
    let icon_rect = egui::Rect::from_center_size(
        rect.center() + play_glyph_offset(icon, size),
        Vec2::splat(size),
    );
    icon.image(color, size).paint_at(ui, icon_rect);
}

/// Make keyboard focus visible without changing the control's layout.
pub fn focus_ring(ui: &egui::Ui, response: &Response) {
    if response.has_focus() {
        ui.painter().rect_stroke(
            response.rect.expand(2.0),
            4.0,
            ui.visuals().selection.stroke,
            egui::StrokeKind::Outside,
        );
    }
    if response.gained_focus() {
        response.scroll_to_me(None);
    }
}

/// The padding [`icon_button`] keeps around its glyph on every side. A
/// caller that places an icon button inside a fixed box must give the box
/// at least `size + ICON_BUTTON_PAD`: in a tighter one, egui clamps the
/// centered layout to the box's top edge and the glyph lands off-center.
pub const ICON_BUTTON_PAD: f32 = 12.0;

/// A frameless icon control whose colour lifts on hover: a fastframe-ui
/// icon-only button drawn with [`crate::look::IconStyle`], at the control size
/// nearest `size + ICON_BUTTON_PAD`.
pub fn icon_button(
    ui: &mut egui::Ui,
    icon: Icon,
    size: f32,
    color: Color32,
    hover: Color32,
    tooltip: &str,
) -> Response {
    // A hidden row button (a song row's heart and More off hover) keeps its
    // place, focus and name but paints nothing anyway.
    let hidden = ui.opacity() == 0.0;
    let ctx = ui.ctx().clone();
    let response = show_icon_button(&ctx, icon, size, color, hover, hidden, |button| {
        ui.add(button)
    });
    name_icon_button(ui, response, tooltip)
}

/// An [`icon_button`] drawn at its own size centred in `rect`, without a
/// place in `ui`'s layout or a Ui of its own, and sensed as `id`: for a
/// button in a table's painted cell. `hidden` keeps its place, focus and
/// name but paints nothing, where `icon_button` reads that from `ui`'s
/// opacity.
#[allow(
    clippy::too_many_arguments,
    reason = "icon_button's own arguments and where to draw it"
)]
pub fn icon_button_at(
    ui: &egui::Ui,
    id: egui::Id,
    rect: Rect,
    icon: Icon,
    size: f32,
    color: Color32,
    hover: Color32,
    hidden: bool,
    tooltip: &str,
) -> Response {
    let response = show_icon_button(ui.ctx(), icon, size, color, hover, hidden, |button| {
        button.show_at(ui, id, rect)
    });
    name_icon_button(ui, response, tooltip)
}

/// An [`icon_button`] in `cell`, as it is in a centred, justified child Ui
/// over the cell, without that Ui: it senses the whole cell, as `id`, and
/// paints at its own size in the middle. `hidden` as [`icon_button_at`].
#[allow(
    clippy::too_many_arguments,
    reason = "icon_button's own arguments and where to draw it"
)]
pub fn icon_button_in_cell(
    ui: &egui::Ui,
    id: egui::Id,
    cell: Rect,
    icon: Icon,
    size: f32,
    color: Color32,
    hover: Color32,
    hidden: bool,
    tooltip: &str,
) -> Response {
    let response = show_icon_button(ui.ctx(), icon, size, color, hover, hidden, |button| {
        button.show_in_cell(ui, id, cell)
    });
    name_icon_button(ui, response, tooltip)
}

/// Builds an icon button and hands it to `show`.
fn show_icon_button(
    ctx: &egui::Context,
    icon: Icon,
    size: f32,
    color: Color32,
    hover: Color32,
    hidden: bool,
    show: impl FnOnce(fastframe_ui::Button<'_>) -> Response,
) -> Response {
    // The control's height for its size: a bare icon button that names
    // its icon size and no height would be the icon and the size's padding
    // round it, 46 points rather than 38 for a 26-point icon.
    let control = crate::look::size_for(size + ICON_BUTTON_PAD);
    let height = icon_button_side(ctx, size);
    let button = fastframe_ui::Button::icon_only(icon.image(Color32::WHITE, size))
        .size(control)
        .height(height)
        .icon_size(size);
    let frameless = play_glyph_offset(icon, size) == Vec2::ZERO;
    if frameless && hidden {
        // Hidden, it would paint nothing anyway: skip loading its icon,
        // which every row would pay every frame.
        show(button.style(&Unpainted))
    } else {
        let style = crate::look::IconStyle {
            icon,
            size,
            color,
            hover,
        };
        show(button.style(&style))
    }
}

/// Names an icon button by its tooltip and shows the tooltip.
fn name_icon_button(ui: &egui::Ui, response: Response, tooltip: &str) -> Response {
    // fastframe-ui names an icon-only button by its label, which it has none of.
    response
        .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), tooltip));
    if response.gained_focus() {
        response.scroll_to_me(None);
    }
    if tooltip.is_empty() {
        response
    } else {
        response.on_hover_text(tooltip)
    }
}

/// The side of the square `icon_button` draws for a `size`-point icon:
/// its control size's height.
pub fn icon_button_side(ctx: &egui::Context, size: f32) -> f32 {
    let control = crate::look::size_for(size + ICON_BUTTON_PAD);
    fastframe_ui::tokens(ctx).shape.controls.heights[control]
}

/// The style of an icon button drawn at zero opacity, which would paint
/// nothing: it lays out as `FramelessIcon` does.
struct Unpainted;

impl fastframe_ui::ButtonStyle for Unpainted {
    fn paint(&self, _ui: &egui::Ui, _button: &fastframe_ui::ButtonConfiguration<'_>) {}

    fn fits_icon(&self) -> bool {
        true
    }
}

/// Horizontal offset that optically centers play triangles.
///
/// Lucide's play includes a 1/24-width shift, and `play-filled.svg` boxes
/// its triangle the same unit right of the middle; a measured 3% shift
/// centers either at RustiSpot's sizes. Use this everywhere instead of
/// per-call adjustments.
pub fn play_glyph_offset(icon: Icon, icon_size: f32) -> Vec2 {
    if matches!(icon, Icon::PlayFilled | Icon::Play) {
        Vec2::new(icon_size * (0.03 - 1.0 / 24.0), 0.0)
    } else {
        Vec2::ZERO
    }
}

/// The app's mark, the same picture as the app icon: the polished green
/// disc with the play triangle, rasterised once per size by
/// `util::app_icon_rgba` and drawn wherever the app shows its logo.
pub fn logo(ui: &egui::Ui, center: egui::Pos2, diameter: f32) {
    let ppp = ui.ctx().pixels_per_point();
    // The raster keeps two pixels of margin on each side of the disc.
    let pixels = (diameter * ppp).round() as usize + 4;
    let id = egui::Id::unique(("rustispot-logo", pixels));
    let texture = ui
        .ctx()
        .data(|data| data.get_temp::<egui::TextureHandle>(id))
        .unwrap_or_else(|| {
            let image = egui::ColorImage::from_rgba_unmultiplied(
                [pixels, pixels],
                &crate::util::app_icon_rgba(pixels),
            );
            let texture =
                ui.ctx()
                    .load_texture("rustispot-logo", image, egui::TextureOptions::LINEAR);
            ui.ctx()
                .data_mut(|data| data.insert_temp(id, texture.clone()));
            texture
        });
    let side = pixels as f32 / ppp;
    let rect = egui::Rect::from_center_size(center, Vec2::splat(side));
    ui.painter().image(
        texture.id(),
        rect,
        egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
        Color32::WHITE,
    );
}

pub fn circle_button(
    ui: &mut egui::Ui,
    icon: Icon,
    diameter: f32,
    fill: Color32,
    fill_hover: Color32,
    icon_color: Color32,
    tooltip: &str,
) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(diameter), Sense::click());
    paint_circle_button(
        ui, rect, response, icon, diameter, fill, fill_hover, icon_color, tooltip,
    )
}

/// A [`circle_button`] in `cell`, as it is in a centred, justified child Ui
/// over the cell, without that Ui: it senses the whole cell, as `id`, and
/// paints at `diameter` in the middle.
#[allow(
    clippy::too_many_arguments,
    reason = "circle_button's own arguments and where to draw it"
)]
pub fn circle_button_in_cell(
    ui: &egui::Ui,
    id: egui::Id,
    cell: Rect,
    icon: Icon,
    diameter: f32,
    fill: Color32,
    fill_hover: Color32,
    icon_color: Color32,
    tooltip: &str,
) -> Response {
    use egui::emath::GuiRounding as _;
    let cell = cell.round_ui();
    let rect = egui::Align2::CENTER_CENTER
        .align_size_within_rect(Vec2::splat(diameter), cell)
        .round_ui();
    let response = ui.interact(cell, id, Sense::click());
    paint_circle_button(
        ui, rect, response, icon, diameter, fill, fill_hover, icon_color, tooltip,
    )
}

/// Names and paints a circle button at `rect`, sensed by `response`.
#[allow(
    clippy::too_many_arguments,
    reason = "circle_button's own arguments and where it landed"
)]
fn paint_circle_button(
    ui: &egui::Ui,
    rect: Rect,
    response: Response,
    icon: Icon,
    diameter: f32,
    fill: Color32,
    fill_hover: Color32,
    icon_color: Color32,
    tooltip: &str,
) -> Response {
    response
        .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), tooltip));
    if ui.is_rect_visible(rect) {
        let lit = crate::motion::fade(ui, response.id, response.hovered());
        let radius = diameter / 2.0 * (1.0 + 0.05 * lit);
        let fill = crate::motion::mix(fill, fill_hover, lit);
        ui.painter().circle_filled(rect.center(), radius, fill);
        let icon_size = diameter * 0.46;
        let offset = play_glyph_offset(icon, icon_size);
        let icon_rect =
            egui::Rect::from_center_size(rect.center() + offset, Vec2::splat(icon_size));
        icon.image(icon_color, icon_size).paint_at(ui, icon_rect);
    }
    focus_ring(ui, &response);
    if tooltip.is_empty() {
        response
    } else {
        response.on_hover_text(tooltip)
    }
}

/// A disc the size of a [`circle_button`] whose icon is replaced by a
/// spinner: the pressed play button itself shows that Spotify is reacting.
///
/// The arc fades in over [`crate::motion::ANIMATION_TIME`], so an answer that
/// comes in a frame or two leaves only a faint trace instead of a dark arc
/// flashing across the disc. It is gone the frame the button returns.
pub fn circle_spinner(
    ui: &mut egui::Ui,
    diameter: f32,
    fill: Color32,
    spin: Color32,
    tooltip: &str,
) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(diameter), Sense::hover());
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::Role::ProgressIndicator, ui.is_enabled(), tooltip)
    });
    let strength = spinner_strength(ui.ctx(), response.id.with("spinner-strength"));
    if ui.is_rect_visible(rect) {
        ui.painter()
            .circle_filled(rect.center(), diameter / 2.0, fill);
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect).layout(
            egui::Layout::centered_and_justified(egui::Direction::LeftToRight),
        ));
        spinner(&mut child, diameter * 0.55, spin.gamma_multiply(strength));
    }
    if tooltip.is_empty() {
        response
    } else {
        response.on_hover_text(tooltip)
    }
}

/// How strongly the spinner kept under `id` is drawn, from 0 on the frame it
/// first shows to 1 after [`crate::motion::ANIMATION_TIME`]. A spinner
/// missing for a frame starts over, so each wait fades in its own arc.
fn spinner_strength(ctx: &egui::Context, id: egui::Id) -> f32 {
    let now = ctx.input(|input| input.time);
    let frame = ctx.cumulative_frame_nr();
    let started = ctx
        .data(|data| data.get_temp::<(f64, u64)>(id))
        .filter(|(_, seen)| frame.saturating_sub(*seen) <= 1)
        .map_or(now, |(started, _)| started);
    ctx.data_mut(|data| data.insert_temp(id, (started, frame)));
    ((now - started) / f64::from(crate::motion::ANIMATION_TIME)).clamp(0.0, 1.0) as f32
}

/// A pill-shaped text button: filled for the primary action, outlined
/// otherwise (fastframe-ui's `Pill`).
pub fn pill_button(ui: &mut egui::Ui, _palette: &Palette, label: &str, primary: bool) -> Response {
    let role = if primary {
        fastframe_ui::ButtonRole::Primary
    } else {
        fastframe_ui::ButtonRole::default()
    };
    ui.add(
        fastframe_ui::Button::new(label)
            .role(role)
            .size(fastframe_ui::Size::Medium)
            .style(&crate::look::PILL),
    )
}

/// A muted button with an icon and label, for row and header actions.
pub fn soft_button(
    ui: &mut egui::Ui,
    palette: &Palette,
    icon: Option<Icon>,
    label: &str,
    active: bool,
) -> Response {
    let _ = palette;
    let mut button = fastframe_ui::Button::new(label)
        .selected(active)
        .size(fastframe_ui::Size::Small)
        .style(&crate::look::SOFT);
    if let Some(icon) = icon {
        button = button.icon(icon.image(Color32::WHITE, 15.0));
    }
    ui.add(button)
}

/// A [`soft_button`] whose icon turns into a cross on hover, allowing the
/// entry to be dismissed. The returned flag reports clicks on that cross.
pub fn soft_button_dismiss(
    ui: &mut egui::Ui,
    palette: &Palette,
    icon: Icon,
    label: &str,
) -> (Response, bool) {
    soft_button_inner(ui, palette, icon, label)
}

/// The width `soft_button` gives a button without an icon, for laying out
/// a row of them before drawing it.
pub fn soft_button_width(ui: &egui::Ui, label: &str) -> f32 {
    let galley = crate::bidi::layout_line(ui.painter(), label, medium(13.0), Color32::WHITE);
    galley.size().x + 24.0
}

/// fastframe-ui's buttons have no icon that turns into a dismiss cross
/// of its own, so this one is still drawn here.
fn soft_button_inner(
    ui: &mut egui::Ui,
    palette: &Palette,
    icon: Icon,
    label: &str,
) -> (Response, bool) {
    let icon = Some(icon);
    let active = false;
    let dismissible = true;
    let font = medium(13.0);
    let color = if active { palette.window } else { palette.text };
    let galley = crate::bidi::layout_line(ui.painter(), label, font, color);
    let icon_size = 15.0;
    let icon_width = if icon.is_some() { icon_size + 6.0 } else { 0.0 };
    let padding = Vec2::new(12.0, 7.0);
    let size = Vec2::new(galley.size().x + icon_width, galley.size().y) + padding * 2.0;
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), label));
    let icon_rect = egui::Rect::from_center_size(
        egui::pos2(rect.left() + padding.x + icon_size / 2.0, rect.center().y),
        Vec2::splat(icon_size),
    );
    // Claimed after the button, so the cross sits on top and keeps its own click.
    let dismiss = (dismissible && icon.is_some()).then(|| {
        let dismiss = ui.interact(
            icon_rect.expand(3.0),
            response.id.with("dismiss"),
            Sense::click(),
        );
        dismiss.widget_info(|| {
            egui::WidgetInfo::labeled(
                egui::Role::Button,
                ui.is_enabled(),
                format!("Remove {label}"),
            )
        });
        dismiss
    });
    let dismissed = dismiss.as_ref().is_some_and(Response::clicked);
    let over_dismiss = dismiss
        .as_ref()
        .is_some_and(|dismiss| dismiss.hovered() || dismiss.has_focus());
    if ui.is_rect_visible(rect) {
        let hovered = response.hovered() || over_dismiss;
        let fill = if active {
            palette.text
        } else if hovered {
            palette.surface_hover
        } else {
            palette.surface
        };
        ui.painter().rect_filled(rect, rect.height() / 2.0, fill);
        let mut x = rect.left() + padding.x;
        if let Some(icon) = icon {
            let icon = if dismiss.is_some() && hovered {
                Icon::X
            } else {
                icon
            };
            icon.image(color, icon_size).paint_at(ui, icon_rect);
            x += icon_width;
        }
        let pos = egui::pos2(x, rect.center().y - galley.size().y / 2.0);
        ui.painter().galley(pos, galley, color);
    }
    focus_ring(ui, &response);
    if let Some(dismiss) = dismiss {
        focus_ring(ui, &dismiss);
    }
    (response, dismissed)
}

/// Asks for the next frame `interval` from now, for animations that mean to
/// run slower than the display. Since 0.37 egui keeps the whole delay
/// instead of taking one predicted frame off it.
pub fn repaint_after(ctx: &egui::Context, interval: std::time::Duration) {
    ctx.request_repaint_after(interval);
}

/// Asks for a moving visualiser's next frame at `rate` frames a second, from
/// [`crate::power::visualiser_fps`]: 0 is the display's own rate, and `None`
/// asks for nothing, since nobody can see it.
pub fn visualiser_frame(ctx: &egui::Context, rate: Option<u32>) {
    let Some(rate) = rate else {
        return;
    };
    if rate == 0 {
        // The display paces it, through the vsync swap or, on Wayland, the
        // compositor's frame callback that eframe waits for.
        ctx.request_repaint();
        return;
    }
    frame_on_beat(ctx, egui::Id::unique("visualiser-frame-due"), rate);
}

/// Requests frames at `rate` frames per second. Surfaces sharing the same
/// `id` share a schedule, so their repaint requests fall on the same frames.
pub fn frame_on_beat(ctx: &egui::Context, id: egui::Id, rate: u32) {
    let interval = 1.0 / f64::from(rate.max(1));
    let now = ctx.input(|input| input.time);
    let pass = ctx.cumulative_pass_nr();
    let (mut due, seen) = ctx
        .data(|data| data.get_temp::<(f64, u64)>(id))
        .unwrap_or((now, u64::MAX));
    // Count each pass once, however many surfaces it draws.
    if seen != pass {
        due = next_beat(due, now, interval);
    }
    ctx.data_mut(|data| data.insert_temp(id, (due, pass)));
    let wait = due - now;
    if wait <= 0.0 {
        ctx.request_repaint();
    } else {
        repaint_after(ctx, std::time::Duration::from_secs_f64(wait));
    }
}

/// When the frame after one drawn at `now` is due, when this one was `due`.
///
/// Frames are due on a fixed beat, each one interval after the last was due
/// rather than after it was drawn, so a rate the display does not divide
/// evenly (60 on a 144 Hz screen) still averages out to the rate asked for,
/// and a rate equal to the display's does not slip to every other refresh.
/// A frame up to a millisecond early counts as on time; one drawn before
/// that (something else asked for it) keeps the beat; and after a pause
/// the beat starts again from now rather than rushing to catch up.
fn next_beat(due: f64, now: f64, interval: f64) -> f64 {
    if now + 0.001 < due {
        due
    } else if now - due > interval {
        now + interval
    } else {
        due + interval
    }
}

/// An animated busy indicator: the look's spinner, which steps ten times a
/// second (`motion::STEPPED_FPS`, fastframe-ui's default for every
/// indicator without a value). It holds still in a background window and
/// under reduced motion, and asks for no frames there. It is `size` points
/// square, as callers lay out its room (fastframe-ui's own sides come in
/// only four sizes, 12, 14, 16 and 24 points), in the control size nearest
/// below it.
pub fn spinner(ui: &mut egui::Ui, size: f32, color: Color32) -> Response {
    let step = if size < 13.0 {
        fastframe_ui::Size::XSmall
    } else if size < 15.0 {
        fastframe_ui::Size::Small
    } else if size < 20.0 {
        fastframe_ui::Size::Medium
    } else {
        fastframe_ui::Size::Large
    };
    ui.add(
        fastframe_ui::Progress::new()
            .color(color)
            .size(step)
            .width(size),
    )
}

/// Truncated single-line text in a given font and colour.
pub fn text(
    ui: &mut egui::Ui,
    text: impl Into<String>,
    font: egui::FontId,
    color: Color32,
) -> Response {
    text_with_sense(ui, text, font, color, Sense::hover())
}

pub fn draggable_text(
    ui: &mut egui::Ui,
    text: impl Into<String>,
    font: egui::FontId,
    color: Color32,
) -> Response {
    text_with_sense(ui, text, font, color, Sense::click_and_drag())
}

fn text_with_sense(
    ui: &mut egui::Ui,
    text: impl Into<String>,
    font: egui::FontId,
    color: Color32,
    sense: Sense,
) -> Response {
    let text = text.into();
    if crate::bidi::is_rtl(&text) {
        // Laid out here so a cut lands at the reading end, on the left.
        let galley = crate::bidi::layout(
            ui.painter(),
            &text,
            font,
            color,
            ui.available_width(),
            1,
            Some(crate::bidi::ELLIPSIS),
        );
        return ui.add(egui::Label::new(galley).selectable(false).sense(sense));
    }
    ui.add(
        egui::Label::new(egui::RichText::new(text).font(font).color(color))
            .truncate()
            .selectable(false)
            .sense(sense),
    )
}

/// Single-line text that acts like a link: underlines on hover, clickable.
pub fn link(
    ui: &mut egui::Ui,
    text: impl Into<String>,
    font: egui::FontId,
    color: Color32,
) -> Response {
    link_with_sense(ui, text, font, color, Sense::click())
}

pub fn draggable_link(
    ui: &mut egui::Ui,
    text: impl Into<String>,
    font: egui::FontId,
    color: Color32,
) -> Response {
    link_with_sense(ui, text, font, color, Sense::click_and_drag())
}

fn link_with_sense(
    ui: &mut egui::Ui,
    text: impl Into<String>,
    font: egui::FontId,
    color: Color32,
    sense: Sense,
) -> Response {
    let text = text.into();
    let response = if crate::bidi::is_rtl(&text) {
        let galley = crate::bidi::layout(
            ui.painter(),
            &text,
            font,
            color,
            ui.available_width(),
            1,
            Some(crate::bidi::ELLIPSIS),
        );
        ui.add(egui::Label::new(galley).selectable(false).sense(sense))
    } else {
        ui.add(
            egui::Label::new(egui::RichText::new(text.clone()).font(font).color(color))
                .truncate()
                .selectable(false)
                .sense(sense),
        )
    };
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Link, ui.is_enabled(), &text));
    focus_ring(ui, &response);
    let lit = crate::motion::fade(ui, response.id, response.hovered());
    if lit > 0.0 {
        let rect = response.rect;
        ui.painter().hline(
            rect.x_range(),
            rect.bottom() - 1.0,
            Stroke::new(1.0, color.gamma_multiply(lit)),
        );
    }
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

pub fn section_title(ui: &mut egui::Ui, palette: &Palette, label: &str) -> Response {
    text(ui, label, bold(17.0), palette.text)
}

pub fn subtle(ui: &mut egui::Ui, palette: &Palette, label: &str) -> Response {
    text(ui, label, regular(13.0), palette.secondary)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A field on a settings card shows where it is.
    #[test]
    fn controls_on_a_card_stand_out_from_it() {
        for palette in [Palette::dark(), Palette::light()] {
            let lifted = palette.on_card();
            let apart = lifted.surface.r().abs_diff(palette.surface.r());
            assert!(apart >= 15, "dark {}: {apart}", palette.dark);
            assert_ne!(lifted.surface, lifted.surface_hover);
        }
    }

    /// The transport and heart glyphs are pure fills on the shared 24-unit
    /// grid (roadmap 7.16): stroking a filled path fattens every edge and
    /// corner, which made the old set read as thick blobs. The outline
    /// heart is the filled heart's shape, so liking a song does not resize
    /// it.
    #[test]
    fn filled_transport_glyphs_have_no_stroke() {
        let filled = [
            (
                "play-filled",
                include_str!("../assets/icons/play-filled.svg"),
            ),
            (
                "pause-filled",
                include_str!("../assets/icons/pause-filled.svg"),
            ),
            (
                "skip-back-filled",
                include_str!("../assets/icons/skip-back-filled.svg"),
            ),
            (
                "skip-forward-filled",
                include_str!("../assets/icons/skip-forward-filled.svg"),
            ),
            (
                "heart-filled",
                include_str!("../assets/icons/heart-filled.svg"),
            ),
            ("shuffle", include_str!("../assets/icons/shuffle.svg")),
            ("repeat", include_str!("../assets/icons/repeat.svg")),
            ("repeat-1", include_str!("../assets/icons/repeat-1.svg")),
            (
                "bookmark-filled",
                include_str!("../assets/icons/bookmark-filled.svg"),
            ),
        ];
        for (name, svg) in filled {
            assert!(svg.starts_with("<svg"), "{name}");
            assert!(svg.contains(r#"viewBox="0 0 24 24""#), "{name}");
            assert!(svg.contains(r##"fill="#ffffff""##), "{name}");
            assert!(
                !svg.contains("stroke=") && !svg.contains("stroke-width="),
                "{name} is stroked"
            );
        }
        let heart = include_str!("../assets/icons/heart.svg");
        let filled_heart = include_str!("../assets/icons/heart-filled.svg");
        let path = |svg: &str| {
            let start = svg.find(" d=\"").expect("a path") + 4;
            let end = start + svg[start..].find('"').expect("its end");
            svg[start..end].to_owned()
        };
        assert_eq!(path(heart), path(filled_heart));
        assert!(heart.contains(r#"fill="none""#));
    }

    /// No icon is a filled shape with a stroke on top (roadmap 7.18): each
    /// is either a pure fill or a 2-unit outline on the 24-unit grid, so
    /// no thick filled-plus-stroked blob can come back in a new file.
    #[test]
    fn no_icon_is_both_filled_and_stroked() {
        let directory = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/icons");
        let mut checked = 0;
        for entry in std::fs::read_dir(&directory).expect("the icons directory") {
            let path = entry.expect("an icon").path();
            if path.extension().is_none_or(|extension| extension != "svg") {
                continue;
            }
            let svg = std::fs::read_to_string(&path).expect("a readable icon");
            let name = path.display();
            assert!(svg.contains(r#"viewBox="0 0 24 24""#), "{name}");
            if svg.contains(r#"fill="none""#) {
                assert!(svg.contains(r#"stroke-width="#), "{name} has no outline");
            } else {
                assert!(
                    !svg.contains("stroke=") && !svg.contains("stroke-width="),
                    "{name} is filled and stroked"
                );
            }
            checked += 1;
        }
        assert!(checked > 0);
    }

    /// The play disc's hover follows the palette's text (#1426): the
    /// built-in dark theme's is white as it always was, a custom theme's
    /// stays that theme's colour, and a light palette keeps its text.
    #[test]
    fn the_play_discs_hover_follows_the_palettes_text() {
        assert_eq!(Palette::dark().text_hover(), Color32::WHITE);
        assert_eq!(Palette::light().text_hover(), Palette::light().text);

        let red = Palette {
            text: Color32::from_rgb(0xff, 0x00, 0x3c),
            ..Palette::dark()
        };
        let hover = red.text_hover();
        assert_ne!(hover, Color32::WHITE);
        assert_eq!((hover.r(), hover.g()), (0xff, 0x00), "{hover:?}");
        assert!(hover.b() >= 0x3c && hover.b() < 0x50, "{hover:?}");
    }

    /// The logo drawn in the app is the app icon's own picture, not a
    /// disc in the theme's accent colour: it uploads the icon's pixels.
    #[test]
    fn the_logo_in_the_app_is_the_app_icon() {
        // #given the logo drawn 40 points wide at twice the pixel density
        let ctx = egui::Context::default();
        ctx.set_pixels_per_point(2.0);
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            logo(ui, egui::pos2(40.0, 40.0), 40.0);
        });

        // #then the frame uploads the icon rasterised at that size
        let uploaded = output
            .textures_delta
            .set
            .values()
            .flat_map(|deltas| deltas.iter())
            .find_map(|delta| match &delta.image {
                egui::ImageData::Color(image) if image.resolution() == [84, 84] => {
                    Some(image.clone())
                }
                _ => None,
            })
            .expect("the logo's texture");
        let icon = crate::util::app_icon_rgba(84);
        for (x, y) in [(42, 10), (47, 42), (42, 4)] {
            let expected = &icon[(y * 84 + x) * 4..(y * 84 + x) * 4 + 4];
            let got = uploaded.pixels()[y * 84 + x].to_srgba_unmultiplied();
            assert_eq!(&got[..], expected, "pixel {x},{y}");
        }
        output.textures_delta.clear();
    }

    /// A button placed in its cell (`icon_button_in_cell`,
    /// `circle_button_in_cell`) senses, hovers and paints as it did in a
    /// centred, justified child Ui over the cell, where the transport's
    /// buttons and a song row's Like and More sat before.
    #[test]
    fn a_button_in_its_cell_matches_one_in_a_centred_child() {
        type Draw = dyn Fn(&mut egui::Ui, Rect) -> Response;
        // The last of a few frames: the button's rect, whether the pointer
        // hovers it, and what it painted.
        fn frame(pixels_per_point: f32, pointer: egui::Pos2, draw: &Draw) -> (Rect, bool, String) {
            let ctx = egui::Context::default();
            install(&ctx);
            let cell = Rect::from_min_size(egui::pos2(40.3, 20.7), egui::vec2(29.0, 36.0));
            let mut last = None;
            for _ in 0..3 {
                let mut input = egui::RawInput::default();
                input
                    .viewports
                    .entry(egui::ViewportId::ROOT)
                    .or_default()
                    .native_pixels_per_point = Some(pixels_per_point);
                input.events.push(egui::Event::PointerMoved(pointer));
                let mut drawn = None;
                let mut output = ctx.run_ui(input, |ui| {
                    let response = draw(ui, cell);
                    drawn = Some((response.rect, response.hovered()));
                });
                output.textures_delta.clear();
                let (rect, hovered) = drawn.expect("drawn");
                last = Some((rect, hovered, format!("{:?}", output.shapes)));
            }
            last.expect("a frame")
        }
        let child = |ui: &mut egui::Ui, cell: Rect| {
            ui.new_child(egui::UiBuilder::new().max_rect(cell).layout(
                egui::Layout::centered_and_justified(egui::Direction::LeftToRight),
            ))
        };
        let id = egui::Id::unique("in-cell-test");
        let white = Color32::WHITE;
        let grey = Color32::GRAY;
        let icon_child: &Draw = &move |ui, cell| {
            icon_button(
                &mut child(ui, cell),
                Icon::Shuffle,
                17.0,
                grey,
                white,
                "Shuffle",
            )
        };
        let icon_in_cell: &Draw = &move |ui, cell| {
            icon_button_in_cell(
                ui,
                id,
                cell,
                Icon::Shuffle,
                17.0,
                grey,
                white,
                false,
                "Shuffle",
            )
        };
        let disc_child: &Draw = &move |ui, cell| {
            circle_button(
                &mut child(ui, cell),
                Icon::PlayFilled,
                29.0,
                white,
                grey,
                grey,
                "Play",
            )
        };
        let disc_in_cell: &Draw = &move |ui, cell| {
            circle_button_in_cell(
                ui,
                id,
                cell,
                Icon::PlayFilled,
                29.0,
                white,
                grey,
                grey,
                "Play",
            )
        };
        for pixels_per_point in [1.0, 1.5] {
            // The cell's corner, outside the button but inside its cell,
            // and far away.
            for pointer in [egui::pos2(41.0, 21.5), egui::pos2(300.0, 300.0)] {
                for (before, after) in [(icon_child, icon_in_cell), (disc_child, disc_in_cell)] {
                    assert_eq!(
                        frame(pixels_per_point, pointer, before),
                        frame(pixels_per_point, pointer, after),
                        "at {pixels_per_point}x, pointer at {pointer:?}"
                    );
                }
            }
        }
    }

    /// Palette files name the sixteen colours every app shares and
    /// RustiSpot's own `tint`, and only those: a typo is an invalid file,
    /// not an ignored colour.
    #[test]
    fn palette_files_set_every_base_colour() {
        use fastframe_theme::Palette as _;
        for name in fastframe_theme::BASE_COLORS.iter().chain(&["tint"]) {
            let mut palette = Palette::dark();
            assert!(palette.set(name, Color32::from_rgb(1, 2, 3)), "{name}");
            assert_ne!(palette, Palette::dark(), "{name}");
        }
        assert!(!Palette::dark().set("typo", Color32::RED));
        assert_eq!(Palette::dark().tint, Color32::TRANSPARENT);
        assert_eq!(Palette::light().tint, Color32::TRANSPARENT);
        let light: Palette =
            fastframe_theme::parse_palette(r##"{"base":"light","colors":{"accent":"#8c3fa5"}}"##)
                .unwrap();
        assert!(!light.dark);
        assert_eq!(light.accent, Color32::from_rgb(140, 63, 165));
        assert_eq!(light.window, Palette::light().window);
    }

    /// Ristretto's brown window must not open blue-grey menus.
    #[test]
    fn menus_follow_a_palette_that_leaves_overlay_out() {
        let shared: Palette = fastframe_theme::presets::themes()
            .find(|theme: &CustomTheme| theme.filename == "Ristretto.json")
            .unwrap()
            .palette;
        let [r, _, b, _] = shared.overlay.to_array();
        assert!(r > b, "{:?}", shared.overlay);
        assert_ne!(shared.overlay, Palette::dark().overlay);

        let latte: Palette = fastframe_theme::parse_palette(
            r##"{"base":"light","colors":{"window":"#eff1f5","panel":"#edeff3"}}"##,
        )
        .unwrap();
        assert_eq!(latte.overlay, latte.panel);

        let own: Palette = fastframe_theme::parse_palette(
            r##"{"colors":{"window":"#2c2525","overlay":"#010203"}}"##,
        )
        .unwrap();
        assert_eq!(own.overlay, Color32::from_rgb(1, 2, 3));
        let accent_only: Palette =
            fastframe_theme::parse_palette(r##"{"colors":{"accent":"#8c3fa5"}}"##).unwrap();
        assert_eq!(accent_only.overlay, Palette::dark().overlay);
    }

    /// Compared line by line: a Windows checkout may turn the files' line
    /// endings into CRLF, which no Linux package ships.
    #[test]
    fn the_shipped_omarchy_files_are_the_shared_ones() {
        let lines = |text: &str| text.replace("\r\n", "\n");
        assert_eq!(
            lines(include_str!("../contrib/omarchy/rustispot-theme")),
            lines(&fastframe_theme::omarchy::hook_script(crate::DESKTOP_ID))
        );
        // The first template was the shared one, so an unchanged copy of it
        // is recognised and upgraded.
        assert_eq!(
            lines(include_str!("omarchy_template_v1.json.tpl")),
            lines(fastframe_theme::omarchy::BASE_TEMPLATE)
        );
    }

    /// RustiSpot's own template takes Omarchy's semantic shades: the panels
    /// its darker background, selections its selection, outlines its muted
    /// colour, menus its lighter background.
    #[test]
    fn the_omarchy_template_uses_the_themes_own_shades() {
        let colors = "accent\t#7fbbb3\nbackground\t#2d353b\ndark_background\t#21272c\n\
            darker_background\t#181d20\nlighter_background\t#343f44\nforeground\t#d3c6aa\n\
            muted\t#475258\nselection\t#3d484d\nred\t#e67e80\nyellow\t#dbbc7f\nmode\tdark\n";
        let text = fastframe_theme::omarchy::render_seed::<Palette>(
            include_str!("../contrib/omarchy/rustispot.json.tpl"),
            colors,
        )
        .unwrap();
        let palette: Palette = fastframe_theme::parse_palette(&text).unwrap();
        assert!(palette.dark);
        assert_eq!(palette.window, Color32::from_rgb(0x2d, 0x35, 0x3b));
        assert_eq!(palette.panel, Color32::from_rgb(0x21, 0x27, 0x2c));
        assert_eq!(palette.surface_active, Color32::from_rgb(0x3d, 0x48, 0x4d));
        assert_eq!(palette.outline, Color32::from_rgb(0x3a, 0x44, 0x4a));
        assert_eq!(palette.accent, Color32::from_rgb(0x7f, 0xbb, 0xb3));
        assert!(palette.tint.a() > 0 && palette.tint.a() < 64);
        assert!(palette.shadow.a() < 255);
    }

    #[test]
    fn every_catalog_problem_has_a_sentence() {
        let catalog = Catalog::default();
        assert_eq!(catalog_detail(&catalog, Locale::English, None), "");
        assert!(
            catalog_detail(&catalog, Locale::English, Some("gone.json")).contains("last usable")
        );
    }

    /// A palette replaces egui's visuals, which must not take back the
    /// desktop's text rendering: on Linux, linear coverage in both themes.
    #[test]
    fn palettes_keep_the_desktops_text_rendering() {
        for palette in [Palette::dark(), Palette::light()] {
            let ctx = egui::Context::default();
            apply(&ctx, &palette);
            let options = ctx.global_style().visuals.text_options;
            assert_eq!(
                options.color_transfer_function,
                text_rendering().color_transfer_function(palette.dark),
                "dark: {}",
                palette.dark
            );
            if cfg!(target_os = "linux") {
                assert_eq!(
                    options.color_transfer_function,
                    egui::epaint::FontColorTransferFunction::Off
                );
            }
            assert!(options.subpixel_binning);
        }
    }

    /// Native desktop apps keep the arrow over buttons and switch to the
    /// hand only over links (#508).
    /// An icon button keeps the control height of its size, whatever the
    /// icon's size: a 26-point icon sits in a 38-point square, as the
    /// player's controls always did, and a 17-point one (the heart) in 28.
    #[test]
    fn icon_buttons_keep_their_control_height() {
        let ctx = egui::Context::default();
        install(&ctx);
        let palette = Palette::dark();
        apply(&ctx, &palette);
        let mut sides = Vec::new();
        for _ in 0..2 {
            sides.clear();
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                for (icon, size) in [(Icon::Heart, 17.0), (Icon::Shuffle, 26.0)] {
                    let rect =
                        icon_button(ui, icon, size, palette.secondary, palette.text, "").rect;
                    sides.push((rect.width(), rect.height()));
                }
            });
            output.textures_delta.clear();
        }
        assert_eq!(sides, [(28.0, 28.0), (38.0, 38.0)]);
    }

    #[test]
    fn only_links_show_the_hand_cursor() {
        let ctx = egui::Context::default();
        install(&ctx);
        let palette = Palette::dark();
        let draw = |ctx: &egui::Context, pointer: Option<egui::Pos2>| {
            let mut rects = (
                egui::Rect::NOTHING,
                egui::Rect::NOTHING,
                egui::Rect::NOTHING,
            );
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(400.0, 200.0),
                )),
                events: pointer
                    .map(|at| vec![egui::Event::PointerMoved(at)])
                    .unwrap_or_default(),
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| {
                rects.0 = pill_button(ui, &palette, "Play", true).rect;
                rects.1 = link(ui, "Bonobo", regular(14.0), palette.text).rect;
                rects.2 = icon_button(
                    ui,
                    Icon::Heart,
                    17.0,
                    palette.secondary,
                    palette.text,
                    "Save",
                )
                .rect;
            });
            output.textures_delta.clear();
            (rects, output.platform_output.cursor_icon)
        };
        draw(&ctx, None);
        let ((button, link_rect, icon), _) = draw(&ctx, None);
        let (_, over_button) = draw(&ctx, Some(button.center()));
        assert_eq!(over_button, egui::CursorIcon::Default);
        let (_, over_icon) = draw(&ctx, Some(icon.center()));
        assert_eq!(over_icon, egui::CursorIcon::Default);
        let (_, over_link) = draw(&ctx, Some(link_rect.center()));
        assert_eq!(over_link, egui::CursorIcon::PointingHand);
    }

    #[test]
    fn a_local_palette_keeps_rustispots_widget_style_local() {
        let ctx = egui::Context::default();
        apply(&ctx, &Palette::light());
        let dark = Palette::dark();
        let mut output = ctx.run_ui(Default::default(), |ui| {
            apply_local(ui, &dark);
            let style = ui.style();
            assert!(style.visuals.dark_mode);
            assert_eq!(
                style.visuals.widgets.inactive.corner_radius,
                CornerRadius::same(RADIUS_SMALL + 2)
            );
            assert_eq!(
                style.visuals.selection.stroke,
                Stroke::new(1.0, dark.accent)
            );
            assert_eq!(style.spacing.button_padding, Vec2::new(12.0, 6.0));
        });
        output.textures_delta.clear();
        assert!(!ctx.global_style().visuals.dark_mode);
    }

    #[test]
    fn fonts_install_and_layout_emojis() {
        let ctx = egui::Context::default();
        install(&ctx);
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            let galley = ui.painter().layout_no_wrap(
                "Rosewood 🔥 Otomo 🎵 ❤️ 🚀".to_string(),
                regular(14.0),
                Color32::WHITE,
            );
            assert!(galley.rows[0].glyphs.len() >= 5);
        });
        output.textures_delta.clear();
    }

    /// The monochrome emoji face comes right after Inter at every weight
    /// and in the monospace family, ahead of egui's own emoji pair.
    #[test]
    fn the_emoji_face_follows_inter_everywhere() {
        let ctx = egui::Context::default();
        install(&ctx);
        ctx.run_ui(egui::RawInput::default(), |_| {})
            .textures_delta
            .clear();
        let fonts = ctx.fonts(|fonts| fonts.definitions().clone());
        for weight in fastframe_fonts::Weight::ALL {
            let family = &fonts.families[&weight.family()];
            assert_eq!(family[..2], [weight.name(), "noto_emoji"], "{weight:?}");
        }
        assert_eq!(
            fonts.families[&egui::FontFamily::Monospace][1],
            "noto_emoji"
        );
    }

    /// Without the system's face, as off macOS and in these tests, the
    /// interface asks for the families it always did and no others exist.
    #[test]
    fn without_a_system_face_the_interface_stays_inter() {
        for weight in Weight::ALL {
            for size in [11.5, 14.0, 20.0, 32.0] {
                assert_eq!(interface_font(false, weight, size), weight.font_id(size));
            }
        }
        assert_eq!(regular(14.0), egui::FontId::proportional(14.0));
        let ctx = egui::Context::default();
        install(&ctx);
        ctx.run_ui(egui::RawInput::default(), |_| {})
            .textures_delta
            .clear();
        let fonts = ctx.fonts(|fonts| fonts.definitions().clone());
        assert!(fonts.font_data.keys().all(|name| !name.contains("system-")));
        for weight in Weight::ALL {
            for size in [14.0, 32.0] {
                assert!(!fonts.families.contains_key(&system_family(weight, size)));
            }
        }
    }

    /// The system's face leads each of its families and everything that drew
    /// before follows in the same order, so no script loses its fallback.
    /// Inter's own families are left alone.
    #[test]
    fn a_system_face_leads_and_inter_follows() {
        let before = fastframe_fonts::FontSetup::default()
            .primary(fastframe_fonts::Primary::Inter)
            .definitions();
        let mut after = before.clone();
        // Any variable face will do; Apple's stays on the system.
        add_system_fonts(&mut after, fastframe_fonts::INTER);
        for weight in Weight::ALL {
            let inter = &before.families[&weight.family()];
            assert_eq!(&after.families[&weight.family()], inter, "{weight:?}");
            for (size, cut) in [
                (11.5, "text"),
                (19.5, "text"),
                (20.0, "display"),
                (32.0, "display"),
            ] {
                let font = interface_font(true, weight, size);
                assert_eq!(font.size, size);
                let family = &after.families[&font.family];
                let name = format!("system-{cut}-{}", weight.value());
                assert_eq!(family[0], name);
                assert_eq!(&family[1..], &inter[..], "{name}");
                assert!(after.font_data.contains_key(&name));
            }
        }
    }

    /// The one setting that chooses a face is the lyrics'. Off means Inter,
    /// also where the interface is set in the system's face.
    #[test]
    fn lyrics_set_in_inter_stay_in_inter() {
        for (weight, inter) in [
            (500, Weight::Medium),
            (600, Weight::SemiBold),
            (700, Weight::Bold),
            (800, Weight::Bold),
        ] {
            let chosen = lyrics_font(false, weight, 27.0);
            assert_eq!(chosen, inter.font_id(27.0));
            assert_ne!(chosen, interface_font(true, inter, 27.0));
            assert_ne!(chosen, lyrics_font(true, weight, 27.0));
        }
    }

    /// A time is as wide at 1:11 as at 0:00 when the face's digits differ,
    /// and plain text when they do not.
    #[test]
    fn a_running_time_keeps_its_width() {
        let font = regular(12.0);
        assert!(time_job("1:23", &[7.0; 10], &font, Color32::WHITE).is_none());
        let mut digits = [7.5; 10];
        digits[1] = 5.5;
        digits[7] = 6.5;
        for time in ["0:00", "1:11", "1:07", "7:71"] {
            let (job, cells) = time_job(time, &digits, &font, Color32::WHITE).unwrap();
            assert_eq!(job.text, time);
            // To the bit: a right-aligned time is placed by it.
            assert_eq!(cells, 22.5, "{time}");
            let widths: Vec<f32> = time
                .chars()
                .filter_map(|letter| letter.to_digit(10))
                .map(|digit| digits[digit as usize])
                .collect();
            let room: f32 = job
                .sections
                .iter()
                .map(|section| section.leading_space)
                .sum();
            let after = cells - widths.iter().sum::<f32>() - room;
            let last = widths.last().unwrap();
            assert!((after - (7.5 - last) / 2.0).abs() < 0.001, "{time}");
        }
    }

    #[test]
    fn fonts_install_and_layout_mixed_cjk() {
        let ctx = egui::Context::default();
        install(&ctx);
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            let galley = ui.painter().layout_no_wrap(
                "Track 87: 恋におちて -Fall in love- (Live)".to_string(),
                regular(14.0),
                Color32::WHITE,
            );
            assert!(!galley.rows.is_empty());
            assert!(galley.rows[0].glyphs.len() >= 10);
        });
        output.textures_delta.clear();
    }

    /// An animation asking for its next frame in 33 ms gets it in 33 ms, not
    /// in the 16 ms left after egui's predicted frame.
    #[test]
    fn a_timed_repaint_waits_the_whole_interval() {
        let ctx = egui::Context::default();
        let delays = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let seen = std::sync::Arc::clone(&delays);
        ctx.set_request_repaint_callback(move |info| seen.lock().unwrap().push(info.delay));
        repaint_after(&ctx, std::time::Duration::from_millis(33));
        let delays = delays.lock().unwrap();
        assert_eq!(delays.len(), 1);
        let ms = delays[0].as_secs_f64() * 1_000.0;
        assert!((ms - 33.0).abs() < 0.5, "{ms} ms");
    }

    /// Frames `add` draws in two seconds with no input, the next coming
    /// when egui's repaint delay says, in a focused window or not.
    pub(crate) fn frames_in_two_seconds(focused: bool, mut add: impl FnMut(&mut egui::Ui)) -> u32 {
        let ctx = egui::Context::default();
        crate::look::apply(&ctx, &Palette::dark());
        let mut time = 0.0;
        let mut frames = 0;
        while time < 2.0 {
            let mut input = egui::RawInput {
                time: Some(time),
                focused,
                ..Default::default()
            };
            input
                .viewports
                .entry(egui::ViewportId::ROOT)
                .or_default()
                .focused = Some(focused);
            let mut output = ctx.run_ui(input, |ui| add(ui));
            output.textures_delta.clear();
            frames += 1;
            let delay = output
                .viewport_output
                .get(&egui::ViewportId::ROOT)
                .map_or(std::time::Duration::MAX, |viewport| viewport.repaint_delay);
            if delay == std::time::Duration::MAX {
                break;
            }
            time += delay.as_secs_f64().max(0.001);
        }
        frames
    }

    /// Both spinners, the bare one and the one in a circle, step ten times
    /// a second, fastframe-ui's default for an indicator without a value
    /// now that RustiSpot keeps no spinner style of its own, and draw no
    /// more frames than that; in a background window they hold still and
    /// ask for none once drawn.
    #[test]
    fn the_spinners_step_at_ten_frames_a_second() {
        let spinners: [fn(&mut egui::Ui); 2] = [
            |ui| {
                spinner(ui, 16.0, Color32::WHITE);
            },
            |ui| {
                circle_spinner(ui, 32.0, Color32::BLACK, Color32::WHITE, "Loading");
            },
        ];
        for add in spinners {
            let frames = frames_in_two_seconds(true, add);
            assert!((19..=23).contains(&frames), "{frames} frames in 2 s");
            let frames = frames_in_two_seconds(false, add);
            assert!(frames <= 3, "{frames} frames in 2 s in the background");

            // Once settled, the indicator is what asks for the next frame,
            // a tenth of a second on from the last step.
            let ctx = egui::Context::default();
            crate::look::apply(&ctx, &Palette::dark());
            let mut frame = fastframe_ui::motion::RequestedFrame::default();
            for time in [1.0, 1.02, 1.04, 1.06] {
                let input = egui::RawInput {
                    time: Some(time),
                    focused: true,
                    ..Default::default()
                };
                let mut output = ctx.run_ui(input, add);
                frame = fastframe_ui::motion::requested_frame(&ctx, &output);
                output.textures_delta.clear();
            }
            let next = frame.indicator.expect("the spinner asked for a frame");
            assert!(
                next.abs_diff(std::time::Duration::from_millis(40))
                    < std::time::Duration::from_millis(1),
                "{next:?}"
            );
            assert_eq!(frame.delay, frame.indicator);
        }
    }

    /// A visualiser nobody can see asks for no frames at all.
    #[test]
    fn an_unseen_visualiser_asks_for_no_frame() {
        let ctx = egui::Context::default();
        let asked = std::sync::Arc::new(std::sync::atomic::AtomicU32::new(0));
        let seen = std::sync::Arc::clone(&asked);
        ctx.set_request_repaint_callback(move |_| {
            seen.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        });
        visualiser_frame(&ctx, None);
        assert_eq!(asked.load(std::sync::atomic::Ordering::Relaxed), 0);
        visualiser_frame(&ctx, Some(30));
        assert_eq!(asked.load(std::sync::atomic::Ordering::Relaxed), 1);
    }

    /// Frames drawn in one second of a display refreshing `hz` times, when
    /// the visualiser asks for `rate`: each frame lands on the first refresh
    /// at or after it is due.
    fn frames_in_a_second(hz: u32, rate: u32) -> u32 {
        let refresh = 1.0 / f64::from(hz);
        let interval = 1.0 / f64::from(rate);
        let mut due = 0.0;
        let mut drawn = 0;
        for tick in 0..hz {
            let now = f64::from(tick) * refresh;
            if now + 0.001 >= due {
                drawn += 1;
                due = next_beat(due, now, interval);
            }
        }
        drawn
    }

    /// The beat holds the rate asked for whether or not the display divides
    /// it, and a rate equal to the display's draws every refresh.
    #[test]
    fn the_visualiser_keeps_its_beat_on_any_display() {
        assert_eq!(frames_in_a_second(144, 144), 144, "no slipped refreshes");
        assert_eq!(frames_in_a_second(60, 60), 60);
        assert_eq!(frames_in_a_second(144, 72), 72);
        let sixty = frames_in_a_second(144, 60);
        assert!((59..=61).contains(&sixty), "60 on 144 Hz drew {sixty}");
        let thirty = frames_in_a_second(165, 30);
        assert!((29..=31).contains(&thirty), "30 on 165 Hz drew {thirty}");
        assert_eq!(frames_in_a_second(60, 144), 60, "never above the display");
    }

    /// A frame something else asked for keeps the beat, and a pause starts
    /// it again from now instead of rushing frames to catch up.
    #[test]
    fn the_visualiser_beat_ignores_extra_frames_and_restarts_after_a_pause() {
        let interval = 1.0 / 60.0;
        assert_eq!(next_beat(1.0, 0.99, interval), 1.0, "early frame");
        assert_eq!(next_beat(1.0, 1.0, interval), 1.0 + interval);
        assert_eq!(
            next_beat(1.0, 5.0, interval),
            5.0 + interval,
            "after a pause"
        );
    }

    /// Embedded SVG icons rendered at multiple sizes stay cached across passes
    /// instead of being evicted when a hover-only size temporarily disappears.
    #[test]
    fn svg_icon_textures_stay_cached_across_passes() {
        let ctx = egui::Context::default();
        install(&ctx);
        let uri = Icon::PlayFilled.uri();
        let opts = egui::TextureOptions::LINEAR;
        let large = egui::load::SizeHint::Size {
            width: 24,
            height: 24,
            maintain_aspect_ratio: true,
        };
        let hover = egui::load::SizeHint::Size {
            width: 18,
            height: 18,
            maintain_aspect_ratio: true,
        };

        let load_id = |size: egui::load::SizeHint| match ctx.try_load_texture(uri, opts, size) {
            Ok(egui::load::TexturePoll::Ready { texture }) => texture.id,
            Ok(egui::load::TexturePoll::Pending { .. }) => {
                panic!("expected ready SVG icon texture, got Pending")
            }
            Err(err) => panic!("expected ready SVG icon texture, got error: {err}"),
        };

        let large_id = load_id(large);
        let hover_id = load_id(hover);
        assert_ne!(large_id, hover_id);

        // Advance several passes using only the large size; the hover size
        // must keep the exact same TextureId without re-uploading.
        for _ in 0..4 {
            let mut out = ctx.run_ui(egui::RawInput::default(), |_ui| {
                assert_eq!(load_id(large), large_id);
            });
            out.textures_delta.clear();
        }
        assert_eq!(load_id(hover), hover_id);
    }

    /// Without macOS's symbols, as on other systems and in these tests, no
    /// icon is anything but its own file.
    #[test]
    fn without_system_symbols_every_icon_is_its_file() {
        let hint = egui::load::SizeHint::Size {
            width: 18,
            height: 18,
            maintain_aspect_ratio: true,
        };
        for icon in Icon::ALL {
            assert!(system_symbol(icon.uri(), hint).is_none(), "{icon:?}");
        }
    }

    /// Draws a play disc's spinner in one frame at `time` (or nothing, for a
    /// frame that shows the button instead), and answers the alpha its arc is
    /// drawn with, or `None` when it draws no arc.
    fn spinner_alpha(ctx: &egui::Context, time: f64, drawn: bool) -> Option<u8> {
        let input = egui::RawInput {
            time: Some(time),
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| {
            if drawn {
                circle_spinner(ui, 36.0, Color32::WHITE, Color32::BLACK, "");
            }
        });
        output.textures_delta.clear();
        fn arc_alpha(shape: &egui::Shape) -> Option<u8> {
            match shape {
                egui::Shape::Vec(shapes) => shapes.iter().find_map(arc_alpha),
                egui::Shape::Path(path) => match path.stroke.color {
                    egui::epaint::ColorMode::Solid(color) => Some(color.a()),
                    egui::epaint::ColorMode::UV(_) => None,
                },
                _ => None,
            }
        }
        output
            .shapes
            .iter()
            .find_map(|clipped| arc_alpha(&clipped.shape))
    }

    /// A play button's spinner fades its arc in, so an answer that comes
    /// within a frame or two never flashes a dark arc on the disc.
    #[test]
    fn a_play_spinner_fades_its_arc_in() {
        // #given a spinner that first shows at 10 s
        let ctx = egui::Context::default();

        // #then its arc is invisible on that frame, faint soon after, and
        // fully drawn once it has had time to fade in
        assert_eq!(spinner_alpha(&ctx, 10.0, true), Some(0), "first frame");
        let partway = spinner_alpha(&ctx, 10.06, true).expect("an arc");
        assert!(
            (1..255).contains(&partway),
            "a faint arc, got alpha {partway}"
        );
        assert_eq!(spinner_alpha(&ctx, 10.2, true), Some(255), "faded in");
        assert_eq!(spinner_alpha(&ctx, 11.0, true), Some(255), "stays drawn");
    }

    /// Each wait fades in its own arc: a spinner that went away for a frame
    /// starts again from nothing rather than coming back fully drawn.
    #[test]
    fn a_play_spinner_starts_over_after_the_button_returns() {
        // #given a spinner that faded in fully, then gave way to the button
        let ctx = egui::Context::default();
        spinner_alpha(&ctx, 10.0, true);
        assert_eq!(spinner_alpha(&ctx, 10.5, true), Some(255));
        spinner_alpha(&ctx, 10.6, false);

        // #then the next wait starts with an invisible arc again
        assert_eq!(spinner_alpha(&ctx, 10.7, true), Some(0));
    }
}
