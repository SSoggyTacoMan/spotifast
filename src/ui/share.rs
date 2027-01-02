//! The lyrics share card: a few lines of a song with its cover, as a picture
//! to save, copy or hand to the system's share sheet. Tucked away in the More
//! menu; what the dialog previews is the picture itself.
//!
//! The card is drawn on the CPU from egui's own laid-out text, so it needs no
//! window of its size and reads right to left, joins letters and falls back
//! between faces as the interface does.

use std::collections::BTreeSet;
use std::sync::Arc;

use egui::{Color32, ColorImage, Pos2, Rect, pos2, vec2};

use crate::app::App;
use crate::i18n::gettext;
use crate::lyrics::Lyrics;
use crate::model::{Action, Dialog};
use crate::theme;

/// The most lines a card holds.
pub const MOST_LINES: usize = 6;
const WIDTH: usize = 1080;
const LEAST_HEIGHT: usize = 1080;
const MOST_HEIGHT: usize = 1920;
const PAD: f32 = 88.0;
const COVER: f32 = 168.0;
const LINE_SIZE: f32 = 68.0;

/// What a card is made from: the song as it was when the dialog opened, and
/// the lines picked since.
#[derive(Clone, Debug)]
pub struct Card {
    pub title: String,
    pub artist: String,
    pub lyrics: Arc<Lyrics>,
    /// The cover's colours, the strongest first.
    pub colours: Vec<[u8; 3]>,
    pub cover_url: Option<String>,
    pub cover: Option<Arc<ColorImage>>,
    pub picked: BTreeSet<usize>,
}

impl Card {
    /// A card for `lyrics` with the line sung at `at` picked and the ones
    /// after it, or the first lines there are.
    pub fn new(title: String, artist: String, lyrics: Arc<Lyrics>, at: Option<usize>) -> Self {
        let words = |index: &usize| !lyrics.lines[*index].text.trim().is_empty();
        let from = at.filter(|at| *at < lyrics.lines.len()).unwrap_or(0);
        let picked = (from..lyrics.lines.len()).filter(words).take(3).collect();
        Self {
            title,
            artist,
            lyrics,
            colours: Vec::new(),
            cover_url: None,
            cover: None,
            picked,
        }
    }

    /// Picks the line at `index` or puts it back. A full card takes no more.
    pub fn toggle(&mut self, index: usize) {
        if !self.picked.remove(&index) && self.picked.len() < MOST_LINES {
            self.picked.insert(index);
        }
    }

    fn lines(&self) -> Vec<&str> {
        self.picked
            .iter()
            .filter_map(|index| self.lyrics.lines.get(*index))
            .map(|line| line.text.trim())
            .collect()
    }

    /// The top and bottom of the card's background, dark enough for white
    /// words.
    fn background(&self) -> [Color32; 2] {
        let dark = |[r, g, b]: [u8; 3], most: f32| {
            let light = 0.299 * f32::from(r) + 0.587 * f32::from(g) + 0.114 * f32::from(b);
            let scale = (most / light.max(1.0)).min(1.0);
            let part = |value: u8| (f32::from(value) * scale) as u8;
            Color32::from_rgb(part(r), part(g), part(b))
        };
        let first = self.colours.first().copied().unwrap_or([70, 70, 78]);
        let second = self.colours.get(1).copied().unwrap_or(first);
        [dark(first, 105.0), dark(second, 48.0)]
    }

    /// The picture. `ui` supplies the fonts.
    pub fn draw(&self, ui: &egui::Ui, credit: &str) -> ColorImage {
        let scale = ui.pixels_per_point();
        let painter = ui.painter();
        // A pixel of the picture is a pixel of the font's texture.
        let font = |family: fn(f32) -> egui::FontId, pixels: f32| family(pixels / scale);
        let lay = |text: &str, font, color, width: f32, rows| {
            crate::bidi::layout(painter, text, font, color, width / scale, rows, Some('…'))
        };
        let room = WIDTH as f32 - 2.0 * PAD;
        let beside = room - COVER - 36.0;
        let beside = if self.cover.is_some() { beside } else { room };
        let soft = Color32::from_white_alpha(190);
        let title = lay(
            &self.title,
            font(theme::bold, 54.0),
            Color32::WHITE,
            beside,
            2,
        );
        let artist = lay(&self.artist, font(theme::medium, 40.0), soft, beside, 1);
        let credit = lay(credit, font(theme::medium, 28.0), soft, room, 1);
        // Without a cover the header is only as tall as the names in it.
        let names = (title.size().y + artist.size().y) * scale + 8.0;
        let header = if self.cover.is_some() { COVER } else { names };
        let head = PAD + header + 72.0;
        let foot = 48.0 + credit.size().y * scale + PAD;
        let (mut size, mut lines);
        let mut words: f32;
        size = LINE_SIZE;
        let picked = self.lines();
        let most = MOST_HEIGHT as f32 - head - foot;
        // Long lines shrink until they all fit under the header, and are cut
        // where they would be too small to read.
        loop {
            let last = size < 30.0;
            let each = most / picked.len().max(1) as f32 - size * 0.5;
            let rows = if last {
                ((each / (size * 1.4)) as usize).max(1)
            } else {
                usize::MAX
            };
            lines = picked
                .iter()
                .map(|line| {
                    // A word too long for the card shrinks with the rest, and
                    // is cut only at the smallest size.
                    let mark = last.then_some('…');
                    let font = font(theme::bold, size);
                    crate::bidi::layout(
                        painter,
                        line,
                        font,
                        Color32::WHITE,
                        room / scale,
                        rows,
                        mark,
                    )
                })
                .collect::<Vec<_>>();
            let wide = lines.iter().any(|line| line.size().x * scale > room + 1.0);
            let gaps = size * 0.5 * lines.len().saturating_sub(1) as f32;
            words = lines.iter().map(|line| line.size().y * scale).sum::<f32>() + gaps;
            if (words <= most && !wide) || last {
                break;
            }
            size *= 0.9;
        }
        let height = ((head + words + foot).ceil() as usize).clamp(LEAST_HEIGHT, MOST_HEIGHT);
        let mut picture = Picture::gradient([WIDTH, height], self.background());
        // Laying out put the glyphs in the atlas, so it is read after.
        let atlas = ui.fonts(|fonts| fonts.image());

        let mut left = PAD;
        if let Some(cover) = &self.cover {
            let rect = Rect::from_min_size(pos2(PAD, PAD), vec2(COVER, COVER));
            picture.cover(cover, rect, 18.0);
            left += COVER + 36.0;
        }
        let mut top = PAD + (header - names) / 2.0;
        for (galley, color) in [(&title, Color32::WHITE), (&artist, soft)] {
            let place = Rect::from_min_size(pos2(left, top), vec2(beside, 0.0));
            picture.text(&atlas, (galley, color), place, scale);
            top += galley.size().y * scale + 8.0;
        }
        // The words sit in the middle of what a short card has left over.
        let mut top = head + (height as f32 - head - foot - words).max(0.0) / 2.0;
        for line in &lines {
            let place = Rect::from_min_size(pos2(PAD, top), vec2(room, 0.0));
            picture.text(&atlas, (line, Color32::WHITE), place, scale);
            top += line.size().y * scale + size * 0.5;
        }
        let top = height as f32 - PAD - credit.size().y * scale;
        let place = Rect::from_min_size(pos2(PAD, top), vec2(room, 0.0));
        picture.text(&atlas, (&credit, soft), place, scale);
        picture.0
    }
}

struct Picture(ColorImage);

impl Picture {
    fn gradient([width, height]: [usize; 2], [top, bottom]: [Color32; 2]) -> Self {
        let mut pixels = Vec::with_capacity(width * height);
        for y in 0..height {
            for x in 0..width {
                // Slightly aslant, and dithered: the steps of a dark ramp
                // this long show as bands otherwise.
                let along = (y as f32 + x as f32 * 0.35) / (height as f32 + width as f32 * 0.35);
                let noise = ((x * 7 + y * 13 + (x * y) % 17) % 16) as f32 / 16.0 - 0.5;
                let part = |from: u8, to: u8| {
                    (egui::lerp(f32::from(from)..=f32::from(to), along) + noise)
                        .round()
                        .clamp(0.0, 255.0) as u8
                };
                pixels.push(Color32::from_rgb(
                    part(top.r(), bottom.r()),
                    part(top.g(), bottom.g()),
                    part(top.b(), bottom.b()),
                ));
            }
        }
        Self(ColorImage::new([width, height], pixels))
    }

    fn blend(&mut self, x: i32, y: i32, over: Color32) {
        let [width, height] = self.0.resolution();
        if over.a() == 0 || x < 0 || y < 0 || x as usize >= width || y as usize >= height {
            return;
        }
        let pixel = &mut self.0.pixels_mut()[y as usize * width + x as usize];
        *pixel = pixel.blend(over);
    }

    /// `cover` scaled into `rect` with rounded corners.
    fn cover(&mut self, cover: &ColorImage, rect: Rect, radius: f32) {
        let [width, height] = cover.resolution();
        if width == 0 || height == 0 {
            return;
        }
        let (across, down) = (rect.width() as usize, rect.height() as usize);
        for y in 0..down {
            for x in 0..across {
                // Each pixel is the mean of the ones it stands for.
                let span = |at: usize, of: usize, from: usize| {
                    let start = at * from / of;
                    start..((at + 1) * from / of).clamp(start + 1, from.max(start + 1))
                };
                let mut sum = [0u32; 3];
                let mut count = 0;
                for from_y in span(y, down, height) {
                    for from_x in span(x, across, width) {
                        let color = cover.pixels()[from_y * width + from_x];
                        for (total, part) in sum.iter_mut().zip(color.to_array()) {
                            *total += u32::from(part);
                        }
                        count += 1;
                    }
                }
                let [r, g, b] = sum.map(|total| (total / count) as u8);
                let at = pos2(x as f32 + 0.5, y as f32 + 0.5);
                let color = Color32::from_rgb(r, g, b).gamma_multiply(inside_corners(
                    at,
                    vec2(rect.width(), rect.height()),
                    radius,
                ));
                let (left, top) = (rect.left() as i32, rect.top() as i32);
                self.blend(left + x as i32, top + y as i32, color);
            }
        }
    }

    /// `galley`'s glyphs, copied from the font `atlas` they were laid out
    /// from, in the one `color` they have. `place` is where the text goes and how wide it may be; text that
    /// reads right to left ends at its right.
    fn text(
        &mut self,
        atlas: &ColorImage,
        (galley, color): (&egui::Galley, Color32),
        place: Rect,
        scale: f32,
    ) {
        let origin = crate::bidi::galley_pos(place, galley);
        for row in &galley.rows {
            // The mesh, not the glyphs: a letter shaped into several, as with
            // the marks of many scripts, has only its first among them.
            let mesh = &row.visuals.mesh.vertices;
            let ends = row
                .glyphs
                .iter()
                .skip(1)
                .map(|next| next.first_vertex as usize);
            let ends = ends.chain([row.visuals.glyph_vertex_range.end]);
            for (glyph, end) in row.glyphs.iter().zip(ends) {
                for quad in mesh[glyph.first_vertex as usize..end].as_chunks::<4>().0 {
                    let uv = Rect::from_points(&[quad[0].uv, quad[3].uv]);
                    let corner = Rect::from_points(&[quad[0].pos, quad[3].pos]).min;
                    let at: Pos2 = origin + (row.pos.to_vec2() + corner.to_vec2()) * scale;
                    let (left, top) = (at.x.round() as i32, at.y.round() as i32);
                    let (from_x, from_y) = (uv.min.x as usize, uv.min.y as usize);
                    for y in from_y..uv.max.y as usize {
                        for x in from_x..uv.max.x as usize {
                            let ink = atlas.pixels()[y * atlas.resolution()[0] + x];
                            let ink = if glyph.is_color {
                                ink
                            } else {
                                color.gamma_multiply_u8(ink.a())
                            };
                            let step = ((x - from_x) as i32, (y - from_y) as i32);
                            self.blend(left + step.0, top + step.1, ink);
                        }
                    }
                }
            }
        }
    }
}

/// How much of the pixel at `at` is inside a rounded square of `size`.
fn inside_corners(at: Pos2, size: egui::Vec2, radius: f32) -> f32 {
    let beyond = |at: f32, size: f32| (radius - at).max(at - (size - radius)).max(0.0);
    let away = vec2(beyond(at.x, size.x), beyond(at.y, size.y)).length();
    (radius - away + 0.5).clamp(0.0, 1.0)
}

/// The preview as drawn for one pick of lines.
#[derive(Clone)]
struct Preview {
    of: (BTreeSet<usize>, bool, u32),
    image: Arc<ColorImage>,
    texture: egui::TextureHandle,
}

pub fn dialog(app: &mut App, ui: &mut egui::Ui) {
    let palette = app.palette;
    let locale = app.locale;
    let Some(Dialog::ShareLyrics(card)) = &mut app.dialog else {
        return;
    };
    let heading = gettext(locale, "Share lyrics");
    theme::text(ui, heading, theme::bold(20.0), palette.text);
    ui.add_space(4.0);
    theme::text(
        ui,
        // Translators: {count} is a number.
        gettext(locale, "Pick up to {count} lines.").replace("{count}", &MOST_LINES.to_string()),
        theme::regular(13.0),
        palette.secondary,
    );
    ui.add_space(12.0);

    let id = egui::Id::unique("share-card-preview");
    let of = (
        card.picked.clone(),
        card.cover.is_some(),
        ui.pixels_per_point().to_bits(),
    );
    let ready = ui
        .data(|data| data.get_temp::<Preview>(id))
        .filter(|preview| preview.of == of);
    let preview = ready.unwrap_or_else(|| {
        let credit = card
            .lyrics
            .attribution
            .as_ref()
            .map(|attribution| crate::lyrics::attribution_title(attribution, locale))
            .unwrap_or_default();
        let image = Arc::new(card.draw(ui, &credit));
        let texture = ui.ctx().load_texture(
            "share-card",
            egui::ImageData::Color(Arc::clone(&image)),
            egui::TextureOptions::LINEAR.with_mipmap_mode(Some(egui::TextureFilter::Linear)),
        );
        let preview = Preview { of, image, texture };
        ui.data_mut(|data| data.insert_temp(id, preview.clone()));
        preview
    });

    // In a short window the lines give way, not the buttons under them.
    let height = (ui.ctx().content_rect().height() - 300.0).clamp(160.0, 300.0);
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 16.0;
        let (slot, _) = ui.allocate_exact_size(vec2(170.0, height), egui::Sense::hover());
        let size = preview.texture.resolution_vec2();
        let shown = size * (slot.width() / size.x).min(slot.height() / size.y);
        egui::Image::new((preview.texture.id(), shown))
            .corner_radius(8)
            .paint_at(ui, Rect::from_center_size(slot.center(), shown));
        ui.vertical(|ui| {
            egui::ScrollArea::vertical()
                .id_salt("share-lines")
                .max_height(height)
                .min_scrolled_height(height)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    let lyrics = Arc::clone(&card.lyrics);
                    let full = card.picked.len() >= MOST_LINES;
                    let first = card.picked.first().copied();
                    for (index, line) in lyrics.lines.iter().enumerate() {
                        let text = line.text.trim();
                        if text.is_empty() {
                            continue;
                        }
                        let picked = card.picked.contains(&index);
                        let row = line_row(ui, &palette, text, picked, picked || !full);
                        // Open on what is being sung, not on the first line.
                        let opened = id.with("scrolled");
                        if first == Some(index)
                            && !ui.data(|data| data.get_temp::<bool>(opened).unwrap_or(false))
                        {
                            ui.data_mut(|data| data.insert_temp(opened, true));
                            row.scroll_to_me(Some(egui::Align::Min));
                        }
                        if row.clicked() {
                            card.toggle(index);
                        }
                    }
                });
        });
    });
    ui.add_space(16.0);
    let empty = card.picked.is_empty();
    super::dialogs::buttons(ui, |ui| {
        ui.add_enabled_ui(!empty, |ui| {
            if theme::pill_button(ui, &palette, &gettext(locale, "Save image…"), true).clicked() {
                app.actions
                    .push(Action::SaveShareCard(Arc::clone(&preview.image)));
            }
            if theme::pill_button(ui, &palette, &gettext(locale, "Copy image"), false).clicked() {
                app.actions
                    .push(Action::CopyShareCard(Arc::clone(&preview.image)));
            }
            if app.sheets.available && !app.offline {
                let share = theme::pill_button(ui, &palette, &gettext(locale, "Share…"), false);
                if share.clicked() {
                    app.actions.push(Action::SendShareCard {
                        image: Arc::clone(&preview.image),
                        anchor: share.rect,
                    });
                }
            }
        });
        if theme::pill_button(ui, &palette, &gettext(locale, "Close"), false).clicked() {
            app.actions.push(Action::CloseDialog);
        }
    });
}

/// Forgets the last card's picture and place in the list.
pub fn begin(ctx: &egui::Context) {
    let id = egui::Id::unique("share-card-preview");
    ctx.data_mut(|data| {
        data.remove::<Preview>(id);
        data.remove::<bool>(id.with("scrolled"));
    });
}

fn line_row(
    ui: &mut egui::Ui,
    palette: &theme::Palette,
    text: &str,
    picked: bool,
    enabled: bool,
) -> egui::Response {
    let width = ui.available_width();
    let color = if picked {
        palette.text
    } else if enabled {
        palette.secondary
    } else {
        palette.dim
    };
    let galley = crate::bidi::layout(
        ui.painter(),
        text,
        theme::medium(13.5),
        color,
        width - 42.0,
        2,
        Some(crate::bidi::ELLIPSIS),
    );
    let size = vec2(width, galley.size().y + 12.0);
    let sense = if enabled {
        egui::Sense::click()
    } else {
        egui::Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(size, sense);
    response
        .widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, enabled, picked, text));
    let lit = crate::motion::fade(ui, response.id, enabled && response.hovered());
    let chosen = crate::motion::fade(ui, response.id.with("picked"), picked);
    ui.painter().rect_filled(
        rect,
        6.0,
        palette.surface_hover.gamma_multiply(lit.max(0.6 * chosen)),
    );
    if chosen > 0.0 {
        let mark =
            Rect::from_center_size(pos2(rect.left() + 16.0, rect.center().y), vec2(16.0, 16.0));
        theme::paint_icon(
            ui,
            theme::Icon::Check,
            mark,
            16.0 * (0.6 + 0.4 * chosen),
            palette.accent.gamma_multiply(chosen),
        );
    }
    let place = Rect::from_min_max(rect.min + vec2(32.0, 6.0), rect.max - vec2(10.0, 6.0));
    ui.painter()
        .galley(crate::bidi::galley_pos(place, &galley), galley, color);
    theme::focus_ring(ui, &response);
    if enabled {
        response.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        response
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lyrics::Line;

    fn card(lines: &[&str], at: Option<usize>) -> Card {
        let lyrics = Lyrics {
            lines: lines.iter().map(|text| Line::new(None, *text)).collect(),
            ..Lyrics::default()
        };
        Card::new("Song".into(), "Artist".into(), Arc::new(lyrics), at)
    }

    #[test]
    fn a_card_starts_at_the_sung_line_and_fills_up() {
        let lines = ["a", "", "b", "c", "d", "e", "f", "g", "h"];
        assert_eq!(card(&lines, None).lines(), ["a", "b", "c"]);
        let mut card = card(&lines, Some(1));
        assert_eq!(card.lines(), ["b", "c", "d"]);
        for index in [5, 6, 7, 8] {
            card.toggle(index);
        }
        assert_eq!(card.lines(), ["b", "c", "d", "e", "f", "g"], "six at most");
        card.toggle(3);
        assert_eq!(card.lines(), ["b", "d", "e", "f", "g"]);
    }

    /// Every shape the interface would draw is on the picture, also the ones
    /// a letter is made of beyond its first.
    #[test]
    fn every_mark_of_a_letter_is_drawn() {
        let ctx = egui::Context::default();
        theme::install(&ctx);
        ctx.run_ui(egui::RawInput::default(), |_| {})
            .textures_delta
            .clear();
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            let scale = ui.pixels_per_point();
            for text in [
                "Ey\u{301}\u{323} a\u{308}\u{301}",
                "น้ำ ก็",
                "हिन्दी र्कि",
                "بِّسْمِ",
            ] {
                let font = theme::bold(40.0);
                let white = Color32::WHITE;
                let galley =
                    crate::bidi::layout(ui.painter(), text, font, white, 900.0, 1, Some('…'));
                let atlas = ui.fonts(|fonts| fonts.image());
                let mut picture = Picture(ColorImage::filled([1000, 200], Color32::BLACK));
                let place = Rect::from_min_size(pos2(20.0, 20.0), vec2(900.0, 0.0));
                picture.text(&atlas, (&galley, white), place, scale);
                let origin = crate::bidi::galley_pos(place, &galley);
                let row = &galley.rows[0];
                let range = row.visuals.glyph_vertex_range.clone();
                for quad in row.visuals.mesh.vertices[range].as_chunks::<4>().0 {
                    let (uv, size) = (quad[0].uv, quad[3].uv - quad[0].uv);
                    let at = origin + (row.pos.to_vec2() + quad[0].pos.to_vec2()) * scale;
                    for y in 0..size.y as usize {
                        for x in 0..size.x as usize {
                            let ink = (uv.y as usize + y) * atlas.resolution()[0] + uv.x as usize;
                            if atlas.pixels()[ink + x].a() > 200 {
                                let (px, py) =
                                    (at.x.round() as usize + x, at.y.round() as usize + y);
                                let drawn = picture.0.pixels()[py * 1000 + px];
                                assert!(drawn.r() > 150, "{text}: {px} {py} {drawn:?}");
                            }
                        }
                    }
                }
            }
        });
        output.textures_delta.clear();
    }

    /// The words are on the picture, the picture never outgrows what the
    /// places it is shared to take, and white can be read on any cover.
    #[test]
    fn the_picture_has_its_words_and_keeps_its_size() {
        let ctx = egui::Context::default();
        theme::install(&ctx);
        let draw = |card: &Card| {
            let mut image = None;
            for _ in 0..2 {
                let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                    image = Some(card.draw(ui, "Lyrics from LRCLIB"));
                });
                output.textures_delta.clear();
            }
            image.unwrap()
        };
        let mut short = card(&["Hello there"], None);
        short.colours = vec![[255, 255, 255], [250, 240, 90]];
        for shade in short.background() {
            assert!(shade.g() < 120, "{shade:?} is too light for white words");
        }
        short.cover = Some(Arc::new(ColorImage::filled([64, 64], Color32::RED)));
        let image = draw(&short);
        assert_eq!(image.resolution(), [WIDTH, LEAST_HEIGHT]);
        let white = |image: &ColorImage| {
            image
                .pixels()
                .iter()
                .filter(|pixel| pixel.r() > 240 && pixel.g() > 240 && pixel.b() > 240)
                .count()
        };
        assert!(white(&image) > 2_000, "{} white pixels", white(&image));
        let middle = (PAD + COVER / 2.0) as usize;
        assert_eq!(image.pixels()[middle * WIDTH + middle], Color32::RED);

        let long = "A very long line that goes on and on until it wraps ".repeat(5);
        let mut tall = card(&[&long, &long, &long, &long, &long, &long], None);
        for index in 3..6 {
            tall.toggle(index);
        }
        let image = draw(&tall);
        assert!(image.resolution()[1] <= MOST_HEIGHT && image.resolution()[1] > LEAST_HEIGHT);
        // Lines no size could fit are cut above the credit.
        let endless = "hello ".repeat(500);
        let mut full = card(&[endless.as_str(); 6], None);
        for index in 3..6 {
            full.toggle(index);
        }
        let cut = draw(&full);
        let height = cut.resolution()[1];
        assert!(height <= MOST_HEIGHT);
        let above_credit = (height - PAD as usize - 70) * WIDTH;
        let gap = &cut.pixels()[above_credit..above_credit + 20 * WIDTH];
        assert!(
            gap.iter().all(|pixel| pixel.r() < 200),
            "room for the credit"
        );
        let last = &image.pixels()[(image.resolution()[1] - 40) * WIDTH..];
        assert!(last.iter().all(|pixel| pixel.r() < 200), "nothing runs off");
    }
}
