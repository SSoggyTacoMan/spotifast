//! The lyrics drawn on the graphics card: glyphs filled by Spicy's moving
//! gradient, real Gaussian text shadows for the glow and distance blur, the
//! edge fade, and the Kawarp background. egui has no text shadow and no
//! per-glyph gradient, so both go through one paint callback of our own.
//!
//! Effects follow the reference renderer exactly: an inactive line is only
//! its shadow (transparent text with a white shadow blurred by its distance),
//! an active word is gradient text over a glow shadow. Shadows sharing a blur
//! are drawn into an offscreen buffer together, blurred in two passes, and
//! composited; wide blurs run at a fraction of the resolution.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use eframe::egui_glow;
use eframe::glow::{self, HasContext as _};
use egui::emath::TSTransform;
use egui::{Galley, Pos2, Rect, pos2};

/// How a run of glyphs is filled.
#[derive(Clone, Copy, Debug)]
pub enum Fill {
    /// Not drawn: the glyphs only cast their shadow.
    None,
    Solid(f32),
    /// Spicy's karaoke fill: `left` alpha up to `lo`, `right` from `hi`, a
    /// straight blend between. `along` is where the glyphs' origin sits on
    /// the gradient's axis; `vertical` runs it down the line instead.
    Wipe {
        along: f32,
        lo: f32,
        hi: f32,
        left: f32,
        right: f32,
        vertical: bool,
    },
}

#[derive(Clone, Copy, Default)]
#[repr(C)]
struct Vertex {
    pos: [f32; 2],
    uv: [f32; 2],
    /// Gradient coordinate, lo, hi, left alpha, right alpha.
    fill: [f32; 5],
}

const STRIDE: i32 = std::mem::size_of::<Vertex>() as i32;

struct Mesh {
    vertices: Vec<Vertex>,
    indices: Vec<u32>,
    bounds: Rect,
}

impl Default for Mesh {
    fn default() -> Self {
        Self {
            vertices: Vec::new(),
            indices: Vec::new(),
            bounds: Rect::NOTHING,
        }
    }
}

impl Mesh {
    fn extend(&mut self, quad: [Vertex; 4]) {
        let base = self.vertices.len() as u32;
        self.indices
            .extend_from_slice(&[base, base + 1, base + 2, base + 2, base + 1, base + 3]);
        for v in quad {
            self.bounds.extend_with(pos2(v.pos[0], v.pos[1]));
        }
        self.vertices.extend_from_slice(&quad);
    }
}

/// Shadow blur radii fall into these buckets (in pixels of sigma), so lines
/// blurred alike share one blur pass.
const SIGMAS: [f32; 14] = [
    0.35, 0.6, 0.85, 1.1, 1.5, 2.0, 2.6, 3.3, 4.2, 5.4, 7.0, 9.0, 12.0, 16.0,
];

fn bucket(sigma_px: f32) -> usize {
    // SIGMAS is sorted; a glyph asks for its bucket on every quad it casts,
    // so find the nearest with a binary search rather than scanning all 14.
    let upper = SIGMAS.partition_point(|&sigma| sigma < sigma_px);
    if upper == 0 {
        0
    } else if upper == SIGMAS.len() {
        SIGMAS.len() - 1
    } else if (SIGMAS[upper - 1] - sigma_px).abs() <= (SIGMAS[upper] - sigma_px).abs() {
        upper - 1
    } else {
        upper
    }
}

/// Everything one stage draws this frame.
pub struct Batch {
    text: Mesh,
    shadows: Vec<Mesh>,
    atlas: [f32; 2],
    ppp: f32,
    /// The lyrics area, for the mask: outer and inner fade distances in
    /// points from its top and bottom.
    mask: Option<(Rect, f32, f32)>,
    /// Where shadows divide into the ones above and the ones below; see
    /// [`Batch::split`].
    split: Option<f32>,
    /// Where the meshes go back for the next frame instead of being dropped.
    pool: Option<BatchPool>,
}

type BatchPool = Arc<Mutex<Vec<Batch>>>;

fn batch_pool(ctx: &egui::Context) -> BatchPool {
    ctx.data_mut(|d| {
        d.get_temp_mut_or_insert_with(egui::Id::unique("lyrics-batches"), || {
            Arc::new(Mutex::new(Vec::new()))
        })
        .clone()
    })
}

impl Batch {
    fn empty() -> Self {
        Self {
            text: Mesh {
                bounds: Rect::NOTHING,
                ..Mesh::default()
            },
            shadows: (0..SIGMAS.len() * 2)
                .map(|_| Mesh {
                    bounds: Rect::NOTHING,
                    ..Mesh::default()
                })
                .collect(),
            atlas: [1.0, 1.0],
            ppp: 1.0,
            mask: None,
            split: None,
            pool: None,
        }
    }

    pub fn new(ctx: &egui::Context) -> Self {
        let pool = batch_pool(ctx);
        let mut batch = pool
            .lock()
            .ok()
            .and_then(|mut batches| batches.pop())
            .unwrap_or_else(Self::empty);
        let [w, h] = ctx.fonts(|f| f.font_image_resolution());
        batch.atlas = [w.max(1) as f32, h.max(1) as f32];
        batch.ppp = ctx.pixels_per_point();
        batch.mask = None;
        batch.split = None;
        batch.pool = Some(pool);
        batch
    }

    /// Empties the meshes but keeps their capacity for the next frame.
    fn recycle(&mut self) {
        for mesh in std::iter::once(&mut self.text).chain(self.shadows.iter_mut()) {
            mesh.vertices.clear();
            mesh.indices.clear();
            mesh.bounds = Rect::NOTHING;
        }
        self.mask = None;
        self.split = None;
    }

    /// Fades the lyrics out over `inner` points from the area's top and
    /// bottom, fully gone in the outer `outer`.
    pub fn mask(&mut self, rect: Rect, outer: f32, inner: f32) {
        self.mask = Some((rect, outer, inner));
    }

    /// Blurs the shadows above `y` apart from the ones below it.
    ///
    /// Distance blur is symmetric about the line being sung, so one blur
    /// radius holds a line above it and a line below it, and a single pass
    /// for both blurs everything between them as well. Split at the sung
    /// line, each pass covers its own line: the blur's fill work drops to a
    /// fraction, and the picture is the same.
    pub fn split(&mut self, y: f32) {
        self.split = Some(y);
    }

    /// Adds a galley's glyphs, its top-left at `origin` before `transform`.
    /// `shadow` is (alpha, blur radius in points), drawn under the fill.
    pub fn glyphs(
        &mut self,
        galley: &Galley,
        origin: Pos2,
        transform: TSTransform,
        fill: Fill,
        shadow: Option<(f32, f32)>,
    ) {
        let draw_fill = !matches!(fill, Fill::None | Fill::Solid(0.0));
        let shadow = shadow.filter(|(alpha, _)| *alpha > 0.002);
        if !draw_fill && shadow.is_none() {
            return;
        }
        for placed in &galley.rows {
            let row = &placed.row;
            let mesh = &row.visuals.mesh;
            let range = &row.visuals.glyph_vertex_range;
            let mut v = range.start;
            while v + 3 < range.end {
                let quad: [&egui::epaint::Vertex; 4] = [
                    &mesh.vertices[v],
                    &mesh.vertices[v + 1],
                    &mesh.vertices[v + 2],
                    &mesh.vertices[v + 3],
                ];
                v += 4;
                // A quad is usually cast as a shadow and a fill: place and
                // transform its four corners once, then only the fill
                // channels differ between the two.
                let base = origin + placed.pos.to_vec2();
                let ats: [Pos2; 4] = std::array::from_fn(|i| base + quad[i].pos.to_vec2());
                let screen: [Pos2; 4] = std::array::from_fn(|i| transform * ats[i]);
                let (lo, hi, left, right) = match fill {
                    Fill::None => (0.0, 1.0, 0.0, 0.0),
                    Fill::Solid(a) => (0.0, 1.0, a, a),
                    Fill::Wipe {
                        lo,
                        hi,
                        left,
                        right,
                        ..
                    } => (lo, hi.max(lo + 1e-4), left, right),
                };
                let g: [f32; 4] = match fill {
                    Fill::Wipe {
                        along, vertical, ..
                    } => std::array::from_fn(|i| {
                        if vertical {
                            along + (ats[i].y - origin.y)
                        } else {
                            along + (ats[i].x - origin.x)
                        }
                    }),
                    _ => [0.0; 4],
                };
                let make = |i: usize, fill: [f32; 5]| Vertex {
                    pos: [screen[i].x, screen[i].y],
                    uv: [quad[i].uv.x, quad[i].uv.y],
                    fill,
                };
                if let Some((alpha, radius)) = shadow {
                    let below = self.split.is_some_and(|split| screen[0].y > split);
                    let index = bucket(radius / 2.0 * self.ppp) + usize::from(below) * SIGMAS.len();
                    let a = alpha.min(1.0);
                    self.shadows[index]
                        .extend(std::array::from_fn(|i| make(i, [0.0, 0.0, 1.0, a, a])));
                }
                if draw_fill {
                    self.text.extend(std::array::from_fn(|i| {
                        make(i, [g[i], lo, hi, left, right])
                    }));
                }
            }
        }
    }

    /// Hands the batch to the graphics card, painted over `rect`.
    pub fn paint(mut self, painter: &egui::Painter, rect: Rect) {
        if self.text.vertices.is_empty() && self.shadows.iter().all(|s| s.vertices.is_empty()) {
            return;
        }
        let gpu = gpu(painter.ctx());
        let pool = self.pool.take();
        let batch = Mutex::new(Some(self));
        let callback = egui_glow::CallbackFn::new(move |info, glow_painter| {
            let Some(mut batch) = batch.lock().ok().and_then(|mut b| b.take()) else {
                return;
            };
            let mut gpu = gpu.lock().expect("lyrics renderer");
            if let Some(renderer) = gpu.renderer(glow_painter.gl()) {
                renderer.draw(glow_painter, &info, &batch);
            }
            drop(gpu);
            batch.recycle();
            batch.pool = None;
            if let Some(pool) = pool.as_ref()
                && let Ok(mut pool) = pool.lock()
                && pool.len() < 4
            {
                pool.push(batch);
            }
        });
        painter.add(egui::PaintCallback {
            rect,
            callback: Arc::new(callback),
        });
    }
}

type Shared = Arc<Mutex<Gpu>>;

#[derive(Default)]
struct Gpu {
    renderer: Option<Option<Renderer>>,
}

impl Gpu {
    fn renderer(&mut self, gl: &Arc<glow::Context>) -> Option<&mut Renderer> {
        self.renderer
            .get_or_insert_with(|| {
                let made = Renderer::new(gl.clone());
                if made.is_none() {
                    log::warn!("lyrics: the graphics card would not build the lyrics shaders");
                }
                made
            })
            .as_mut()
    }

    /// Deletes the renderer while the context that made it is current.
    fn release(&mut self, gl: &glow::Context) {
        if let Some(Some(renderer)) = self.renderer.take() {
            // A window recreated with another context cannot delete these;
            // its old context frees them when it is destroyed.
            if std::ptr::eq(Arc::as_ptr(&renderer.gl), gl) {
                renderer.destroy();
            }
        }
    }
}

/// Frees the lyrics renderer's graphics objects as its window goes away.
/// Without this the context would free them only when it is destroyed, which
/// a window closed to the tray keeps alive.
pub fn release(ctx: &egui::Context, gl: &glow::Context) {
    let shared: Option<Shared> = ctx.data(|data| data.get_temp(egui::Id::unique("lyrics-gpu")));
    if let Some(shared) = shared
        && let Ok(mut gpu) = shared.lock()
    {
        gpu.release(gl);
    }
}

fn gpu(ctx: &egui::Context) -> Shared {
    ctx.data_mut(|d| {
        d.get_temp_mut_or_insert_with(egui::Id::unique("lyrics-gpu"), || {
            Arc::new(Mutex::new(Gpu::default()))
        })
        .clone()
    })
}

struct Target {
    framebuffer: glow::Framebuffer,
    texture: glow::Texture,
    size: (i32, i32),
    /// The pixels touched by the last pass (left, bottom, right, top).
    /// Everything outside this area is kept transparent.
    dirty: Option<[i32; 4]>,
}

fn clear_bounds(previous: Option<[i32; 4]>, current: [i32; 4]) -> [i32; 4] {
    previous.map_or(current, |old| {
        [
            old[0].min(current[0]),
            old[1].min(current[1]),
            old[2].max(current[2]),
            old[3].max(current[3]),
        ]
    })
}

/// The area to clear in a blur buffer: the old and new glyph boxes, brought
/// out by the blur's reach. A blur tap reads up to three sigmas beside the
/// box, so clearing only the boxes would let a tap find a word from an
/// earlier frame and draw it again beside the new one.
fn clear_area(
    previous: Option<[i32; 4]>,
    current: [i32; 4],
    reach: i32,
    size: (i32, i32),
) -> [i32; 4] {
    let bounds = clear_bounds(previous, current);
    [
        (bounds[0] - reach).max(0),
        (bounds[1] - reach).max(0),
        (bounds[2] + reach).min(size.0),
        (bounds[3] + reach).min(size.1),
    ]
}

/// Every uniform name any program uses. A program that lacks one simply
/// gets no location for it, and setting it is skipped.
const UNIFORM_NAMES: &[&str] = &[
    "u_masked",
    "u_mask",
    "u_screen",
    "u_atlas_size",
    "u_atlas",
    "u_source",
    "u_step",
    "u_offsets",
    "u_weights",
    "u_count",
    "u_rect",
    "u_current",
    "u_next",
    "u_time",
    "u_blend",
    "u_scale",
    "u_filter",
    "u_clamp",
    "u_box",
    "u_radius",
    "u_tint",
    "u_edges",
    "u_order",
];

/// One program's uniform locations, looked up once when the renderer is
/// built: each lookup is a driver call, and the draw loop asks for several
/// per blur bucket on every frame.
struct ProgramLocations {
    map: HashMap<&'static str, glow::UniformLocation>,
}

impl ProgramLocations {
    fn new(gl: &glow::Context, program: glow::Program) -> Self {
        // SAFETY: the caller has the context current, as in `Renderer::new`.
        let map = UNIFORM_NAMES
            .iter()
            .filter_map(|name| {
                unsafe { gl.get_uniform_location(program, name) }.map(|location| (*name, location))
            })
            .collect();
        Self { map }
    }

    fn get(&self, name: &'static str) -> Option<&glow::UniformLocation> {
        self.map.get(name)
    }
}

struct Locations {
    text: ProgramLocations,
    blur: ProgramLocations,
    kawarp: ProgramLocations,
    blit: ProgramLocations,
    composite: ProgramLocations,
}

/// The glass's two programs, built apart from the lyrics' own.
struct FrostPrograms {
    blur: glow::Program,
    draw: glow::Program,
    blur_locs: ProgramLocations,
    draw_locs: ProgramLocations,
}

/// The scene behind one piece of glass, captured and blurred by
/// [`Renderer::frost_capture`] for [`Renderer::frost_draw`] to lay down.
#[derive(Clone, Copy)]
struct FrostRegion {
    /// Where the capture starts on the screen, in framebuffer pixels.
    origin: (i32, i32),
    /// The capture buffer's size; the half and quarter buffers are a half
    /// and a quarter of it.
    texture: (i32, i32),
    /// The blurred part of the quarter buffer, in its texels.
    used: (i32, i32),
}

struct Renderer {
    gl: Arc<glow::Context>,
    text: glow::Program,
    blur: glow::Program,
    kawarp: glow::Program,
    blit: glow::Program,
    composite: glow::Program,
    frost: Option<FrostPrograms>,
    locs: Locations,
    vao: Option<glow::VertexArray>,
    vbo: glow::Buffer,
    ebo: glow::Buffer,
    quad: glow::Buffer,
    targets: Vec<Target>,
    canvas: Option<Target>,
    /// The frost's capture, half, and two quarter buffers, grown as needed.
    frost_targets: Vec<Target>,
    /// The last capture, waiting for its glass to be drawn.
    frost_region: Option<FrostRegion>,
    ambient_programs: Option<AmbientPrograms>,
    /// The Canvas ambient's two buffers, drawn into and blurred between.
    ambient: Vec<(Target, Target)>,
    /// GLES before 3.1 cannot ask a texture its size.
    atlas_size_query: bool,
}

const TEXT_VS: &str = r"
uniform vec2 u_screen;
uniform vec2 u_atlas_size;
IN vec2 a_pos;
IN vec2 a_uv;
IN float a_g;
IN vec4 a_fill;
OUT vec2 v_uv;
OUT float v_g;
OUT vec4 v_fill;
void main() {
    gl_Position = vec4(2.0 * a_pos.x / u_screen.x - 1.0, 1.0 - 2.0 * a_pos.y / u_screen.y, 0.0, 1.0);
    v_uv = a_uv / u_atlas_size;
    v_g = a_g;
    v_fill = a_fill;
}
";

const MASK: &str = r"
uniform vec4 u_mask; // top, bottom (pixels from the framebuffer's bottom), outer, inner
uniform float u_masked;
float mask_at(float y) {
    if (u_masked < 0.5) return 1.0;
    float from_top = u_mask.x - y;
    float from_bottom = y - u_mask.y;
    float d = min(from_top, from_bottom);
    return clamp((d - u_mask.z) / max(u_mask.w - u_mask.z, 0.001), 0.0, 1.0);
}
";

const TEXT_FS: &str = r"
uniform sampler2D u_atlas;
VIN vec2 v_uv;
VIN float v_g;
VIN vec4 v_fill;
void main() {
    float coverage = TEX(u_atlas, v_uv).a;
    float t = clamp((v_g - v_fill.x) / max(v_fill.y - v_fill.x, 0.0001), 0.0, 1.0);
    float alpha = mix(v_fill.z, v_fill.w, t) * coverage * mask_at(gl_FragCoord.y);
    FRAG = vec4(alpha);
}
";

const QUAD_VS: &str = r"
IN vec2 a_pos;
OUT vec2 v_uv;
void main() {
    gl_Position = vec4(a_pos, 0.0, 1.0);
    v_uv = a_pos * 0.5 + 0.5;
}
";

/// One direction of the separable Gaussian. The kernel comes from
/// [`kernel`]: the centre tap, then pairs of texels read as one bilinear tap
/// each side, so a pixel reads half as many texels and computes no weights.
const BLUR_FS: &str = r"
uniform sampler2D u_source;
uniform vec2 u_step;
uniform float u_offsets[25];
uniform float u_weights[25];
uniform int u_count;
VIN vec2 v_uv;
void main() {
    float sum = TEX(u_source, v_uv).a * u_weights[0];
    for (int i = 1; i < 25; i++) {
        if (i >= u_count) break;
        vec2 d = u_step * u_offsets[i];
        sum += (TEX(u_source, v_uv + d).a + TEX(u_source, v_uv - d).a) * u_weights[i];
    }
    FRAG = vec4(sum);
}
";

/// Taps in [`BLUR_FS`]'s kernel: the centre and up to 24 linear pairs, which
/// covers the 48-texel reach of the widest bucket.
const KERNEL_TAPS: usize = 25;

/// A Gaussian of `sigma` texels out to three sigmas, as offsets and weights
/// for [`BLUR_FS`]: index 0 is the centre texel, and each later entry merges
/// texels `k` and `k + 1` into one tap placed between them by weight, which
/// a linearly filtered read returns exactly. The weights are normalized, so
/// a flat input stays flat. Returns how many entries are used.
fn kernel(sigma: f32) -> ([f32; KERNEL_TAPS], [f32; KERNEL_TAPS], usize) {
    let sigma = sigma.max(0.01);
    let reach = ((sigma * 3.0).ceil() as usize).min((KERNEL_TAPS - 1) * 2);
    let weight = |x: usize| {
        let x = x as f32;
        (-x * x / (2.0 * sigma * sigma)).exp()
    };
    let mut offsets = [0.0; KERNEL_TAPS];
    let mut weights = [0.0; KERNEL_TAPS];
    weights[0] = weight(0);
    let mut total = weights[0];
    let mut count = 1;
    let mut k = 1;
    while k <= reach {
        let w1 = weight(k);
        let w2 = if k < reach { weight(k + 1) } else { 0.0 };
        let w = w1 + w2;
        offsets[count] = (k as f32 * w1 + (k + 1) as f32 * w2) / w;
        weights[count] = w;
        total += 2.0 * w;
        count += 1;
        k += 2;
    }
    for w in &mut weights[..count] {
        *w /= total;
    }
    (offsets, weights, count)
}

const BLIT_FS: &str = r"
uniform sampler2D u_source;
uniform vec4 u_rect; // the area in the source's uv
VIN vec2 v_uv;
void main() {
    FRAG = vec4(TEX(u_source, mix(u_rect.xy, u_rect.zw, v_uv)).rgb, 1.0);
}
";

/// [`BLUR_FS`] for a picture: the same kernel over all four channels, for
/// the Canvas played behind the lyrics below full Canvas Blur.
const AMBIENT_BLUR_FS: &str = r"
uniform sampler2D u_source;
uniform vec2 u_step;
uniform float u_offsets[25];
uniform float u_weights[25];
uniform int u_count;
VIN vec2 v_uv;
void main() {
    vec4 sum = TEX(u_source, v_uv) * u_weights[0];
    for (int i = 1; i < 25; i++) {
        if (i >= u_count) break;
        vec2 d = u_step * u_offsets[i];
        sum += (TEX(u_source, v_uv + d) + TEX(u_source, v_uv - d)) * u_weights[i];
    }
    FRAG = sum;
}
";

/// The blurred Canvas onto the screen: the CSS `saturate() brightness()`
/// grade, at `u_blend` opacity (premultiplied, as egui blends).
const AMBIENT_GRADE_FS: &str = r"
uniform sampler2D u_source;
uniform vec4 u_rect;
uniform vec2 u_filter; // CSS saturate, brightness
uniform float u_blend;
VIN vec2 v_uv;
void main() {
    vec3 color = TEX(u_source, mix(u_rect.xy, u_rect.zw, v_uv)).rgb;
    float gray = dot(color, vec3(0.213, 0.715, 0.072));
    color = clamp(mix(vec3(gray), color, u_filter.x), 0.0, 1.0) * u_filter.y;
    FRAG = vec4(color * u_blend, u_blend);
}
";

/// The Canvas played behind the lyrics below full Canvas Blur, as Spicy
/// Lyrics Mobile's `CanvasBackdrop` draws it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ambient {
    /// The part of the frame shown, in the frame's uv (y down).
    pub uv: Rect,
    /// Sharp frames sample the original texture without a blur buffer.
    pub buffer: Option<(i32, i32)>,
    /// The Gaussian of each pass, in buffer texels.
    pub sigma: f32,
    /// How many times the separable blur runs; each run's Gaussians add up.
    pub passes: u32,
    /// The CSS `saturate()` and `brightness()` over it.
    pub filter: (f32, f32),
    /// Its opacity over what is behind it.
    pub alpha: f32,
}

/// The ambient pictures' programs, made apart from the lyrics' own: a
/// driver that refuses them leaves the lyrics and Kawarp drawing, with the
/// Canvas simply not played behind them.
struct AmbientPrograms {
    blur: glow::Program,
    grade: glow::Program,
    blur_locs: ProgramLocations,
    grade_locs: ProgramLocations,
}

/// The blurred shadow, upscaled onto the screen: one tap per pixel where the
/// second blur pass used to run its whole kernel at screen resolution.
const COMPOSITE_FS: &str = r"
uniform sampler2D u_source;
VIN vec2 v_uv;
void main() {
    float a = TEX(u_source, v_uv).a;
    FRAG = vec4(a * mask_at(gl_FragCoord.y));
}
";

/// One direction of a colour Gaussian for the frost, [`BLUR_FS`]'s kernel
/// over all four channels. Taps stay inside the captured area (`u_clamp`, in
/// uv), so the buffer's stale pixels past it never bleed in. With one tap
/// it is the 2×2 box that halves the capture.
const FROST_BLUR_FS: &str = r"
uniform sampler2D u_source;
uniform vec2 u_step;
uniform float u_offsets[25];
uniform float u_weights[25];
uniform int u_count;
uniform vec4 u_clamp;
VIN vec2 v_uv;
vec4 tap(vec2 uv) { return TEX(u_source, clamp(uv, u_clamp.xy, u_clamp.zw)); }
void main() {
    vec4 sum = tap(v_uv) * u_weights[0];
    for (int i = 1; i < 25; i++) {
        if (i >= u_count) break;
        vec2 d = u_step * u_offsets[i];
        sum += (tap(v_uv + d) + tap(v_uv - d)) * u_weights[i];
    }
    FRAG = sum;
}
";

/// The glass itself: the blurred scene through CSS's `contrast()`, then
/// `brightness()` and `saturate()` in the recipe's order, clamped after
/// each, under the tint, with Spicy's inset white edges, cut to a rounded
/// box.
const FROST_FS: &str = r"
uniform sampler2D u_source;
uniform vec4 u_box;    // capture origin and capture buffer size, in pixels
uniform vec4 u_clamp;  // the blurred area, in the quarter buffer's uv
uniform vec4 u_rect;   // the glass's centre and half size, in pixels
uniform vec2 u_radius; // corner radius, and one point, in pixels
uniform vec4 u_filter; // contrast, brightness, saturate, opacity
uniform vec4 u_tint;   // premultiplied
uniform vec4 u_edges;  // top highlight, ring, bottom highlight
uniform float u_order; // 1 saturates before brightening
float cover(vec2 p, vec2 half_size, float r) {
    vec2 q = abs(p - u_rect.xy) - half_size + r;
    float d = length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - r;
    return clamp(0.5 - d, 0.0, 1.0);
}
void main() {
    vec2 p = gl_FragCoord.xy;
    float r = u_radius.x;
    float px = u_radius.y;
    float inside = cover(p, u_rect.zw, r);
    if (inside <= 0.0) discard;
    vec2 uv = clamp((p - u_box.xy) / u_box.zw, u_clamp.xy, u_clamp.zw);
    vec3 c = TEX(u_source, uv).rgb;
    c = clamp((c - 0.5) * u_filter.x + 0.5, 0.0, 1.0);
    if (u_order < 0.5) c = clamp(c * u_filter.y, 0.0, 1.0);
    float gray = dot(c, vec3(0.213, 0.715, 0.072));
    c = clamp(mix(vec3(gray), c, u_filter.z), 0.0, 1.0);
    if (u_order >= 0.5) c = clamp(c * u_filter.y, 0.0, 1.0);
    c = u_tint.rgb + c * (1.0 - u_tint.a);
    // CSS inset shadows: where the box, moved by a point, no longer covers.
    c = mix(c, vec3(1.0), u_edges.x * (1.0 - cover(p + vec2(0.0, px), u_rect.zw, r)));
    c = mix(c, vec3(1.0), u_edges.y * (1.0 - cover(p, u_rect.zw - px, max(r - px, 0.0))));
    c = mix(c, vec3(1.0), u_edges.z * (1.0 - cover(p - vec2(0.0, px), u_rect.zw, r)));
    float a = inside * u_filter.w;
    FRAG = vec4(c * a, a);
}
";

/// The Kawarp shader, from Spicy Lyrics Mobile's fused AGSL port of
/// @kawarp/core: domain warp, crossfade, vignette, saturation, dither,
/// then the CSS `saturate() brightness()` filter on top.
const KAWARP_FS: &str = r"
uniform sampler2D u_current;
uniform sampler2D u_next;
uniform float u_time;
uniform float u_blend;
uniform float u_scale;
uniform vec2 u_filter; // CSS saturate, brightness
VIN vec2 v_uv;
vec3 mod289v3(vec3 x) { return x - floor(x * (1.0 / 289.0)) * 289.0; }
vec2 mod289v2(vec2 x) { return x - floor(x * (1.0 / 289.0)) * 289.0; }
vec3 permute(vec3 x) { return mod289v3(((x * 34.0) + 1.0) * x); }
float snoise(vec2 v) {
    const vec4 C = vec4(0.211324865405187, 0.366025403784439, -0.577350269189626, 0.024390243902439);
    vec2 i = floor(v + dot(v, C.yy));
    vec2 x0 = v - i + dot(i, C.xx);
    vec2 i1 = (x0.x > x0.y) ? vec2(1.0, 0.0) : vec2(0.0, 1.0);
    vec4 x12 = x0.xyxy + C.xxzz;
    x12.xy -= i1;
    i = mod289v2(i);
    vec3 p = permute(permute(i.y + vec3(0.0, i1.y, 1.0)) + i.x + vec3(0.0, i1.x, 1.0));
    vec3 m = max(0.5 - vec3(dot(x0, x0), dot(x12.xy, x12.xy), dot(x12.zw, x12.zw)), 0.0);
    m = m * m; m = m * m;
    vec3 x = 2.0 * fract(p * C.www) - 1.0;
    vec3 h = abs(x) - 0.5;
    vec3 ox = floor(x + 0.5);
    vec3 a0 = x - ox;
    m *= 1.79284291400159 - 0.85373472095314 * (a0 * a0 + h * h);
    vec3 g;
    g.x = a0.x * x0.x + h.x * x0.y;
    g.y = a0.y * x12.x + h.y * x12.y;
    g.z = a0.z * x12.z + h.z * x12.w;
    return 130.0 * dot(m, g);
}
float hash(vec3 p) {
    p = fract(p * 0.1031);
    p += dot(p, p.zyx + 31.32);
    return fract((p.x + p.y) * p.z);
}
void main() {
    vec2 tc = v_uv;
    vec2 uv = clamp((tc - 0.5) / u_scale + 0.5, 0.0, 1.0);
    float t = u_time * 0.05;
    float centerWeight = 1.0 - smoothstep(0.0, 0.7, length(uv - 0.5));
    float n1 = snoise(uv * 0.35 + vec2(t, t * 0.7));
    float n2 = snoise(uv * 0.35 + vec2(-t * 0.8, t * 0.5) + vec2(50.0, 50.0));
    float n3 = snoise(uv * 0.9 + vec2(t * 1.2, -t) + vec2(100.0, 0.0));
    float n4 = snoise(uv * 0.9 + vec2(-t, t * 1.1) + vec2(0.0, 100.0));
    vec2 warp = vec2(n1 * 0.65 + n3 * 0.35, n2 * 0.65 + n4 * 0.35) * centerWeight;
    vec2 warped = clamp(uv + warp, 0.0, 1.0);
    vec4 color = mix(TEX(u_current, warped), TEX(u_next, warped), u_blend);
    vec2 vc = tc - 0.5;
    color.rgb *= 1.0 - dot(vc, vc) * 0.3;
    float gray = dot(color.rgb, vec3(0.299, 0.587, 0.114));
    color.rgb = mix(vec3(gray), color.rgb, 1.5);
    vec2 grid = tc * vec2(300.0, 150.0) - 0.5;
    vec2 cell = floor(grid);
    vec2 f = grid - cell;
    vec2 lo = clamp(cell, vec2(0.0), vec2(299.0, 149.0));
    vec2 hi = clamp(cell + 1.0, vec2(0.0), vec2(299.0, 149.0));
    float frame = floor(u_time * 60.0);
    float noise = mix(mix(hash(vec3(lo.x, lo.y, frame)), hash(vec3(hi.x, lo.y, frame)), f.x),
                      mix(hash(vec3(lo.x, hi.y, frame)), hash(vec3(hi.x, hi.y, frame)), f.x), f.y);
    color.rgb += vec3((noise - 0.5) * 0.008);
    color.rgb = clamp(color.rgb, 0.0, 1.0);
    float cssGray = dot(color.rgb, vec3(0.213, 0.715, 0.072));
    color.rgb = clamp(mix(vec3(cssGray), color.rgb, u_filter.x), 0.0, 1.0);
    color.rgb *= u_filter.y;
    FRAG = vec4(color.rgb, 1.0);
}
";

fn prelude(gl: &glow::Context, fragment: bool) -> String {
    let version = egui_glow::ShaderVersion::get(gl);
    let mut out = version.version_declaration().to_owned();
    if version.is_embedded() {
        out.push_str("precision highp float;\n");
    }
    if version.is_new_shader_interface() {
        out.push_str("#define IN in\n#define OUT out\n#define VIN in\n#define TEX texture\n");
        if fragment {
            out.push_str("out vec4 f_color;\n#define FRAG f_color\n");
        }
    } else {
        out.push_str("#define IN attribute\n#define OUT varying\n#define VIN varying\n#define TEX texture2D\n#define FRAG gl_FragColor\n");
    }
    out
}

unsafe fn program(
    gl: &glow::Context,
    vs: &str,
    fs: &str,
    attributes: &[&str],
) -> Option<glow::Program> {
    // SAFETY: the context is current inside egui's paint callback.
    unsafe {
        let program = gl.create_program().ok()?;
        let mut shaders = Vec::new();
        let linked = (|| {
            for (kind, source, fragment) in [
                (glow::VERTEX_SHADER, vs, false),
                (glow::FRAGMENT_SHADER, fs, true),
            ] {
                let shader = gl.create_shader(kind).ok()?;
                shaders.push(shader);
                let mut text = prelude(gl, fragment);
                if fragment {
                    text.push_str(MASK);
                }
                text.push_str(source);
                gl.shader_source(shader, &text);
                gl.compile_shader(shader);
                if !gl.get_shader_compile_status(shader) {
                    log::warn!("lyrics shader: {}", gl.get_shader_info_log(shader));
                    return None;
                }
            }
            for shader in &shaders {
                gl.attach_shader(program, *shader);
            }
            for (index, name) in attributes.iter().enumerate() {
                gl.bind_attrib_location(program, index as u32, name);
            }
            gl.link_program(program);
            if !gl.get_program_link_status(program) {
                log::warn!("lyrics shader: {}", gl.get_program_info_log(program));
                return None;
            }
            Some(())
        })();
        // Attached shaders stay alive with the program; a failed build must
        // leave nothing behind.
        for shader in shaders {
            gl.delete_shader(shader);
        }
        if linked.is_none() {
            gl.delete_program(program);
            return None;
        }
        Some(program)
    }
}

impl Renderer {
    fn new(gl: Arc<glow::Context>) -> Option<Self> {
        // SAFETY: the context is current inside egui's paint callback; every
        // object made here belongs to this renderer.
        unsafe {
            let mut programs = Vec::new();
            for (vs, fs, attributes) in [
                (TEXT_VS, TEXT_FS, &["a_pos", "a_uv", "a_g", "a_fill"][..]),
                (QUAD_VS, BLUR_FS, &["a_pos"][..]),
                (QUAD_VS, KAWARP_FS, &["a_pos"][..]),
                (QUAD_VS, BLIT_FS, &["a_pos"][..]),
                (QUAD_VS, COMPOSITE_FS, &["a_pos"][..]),
            ] {
                match program(&gl, vs, fs, attributes) {
                    Some(program) => programs.push(program),
                    None => {
                        for program in programs {
                            gl.delete_program(program);
                        }
                        return None;
                    }
                }
            }
            let [text, blur, kawarp, blit, composite] = [
                programs[0],
                programs[1],
                programs[2],
                programs[3],
                programs[4],
            ];
            // The glass is extra: a driver that rejects its shaders keeps the
            // lyrics, and the glass falls back to its solid look.
            let frost = match (
                program(&gl, QUAD_VS, FROST_BLUR_FS, &["a_pos"]),
                program(&gl, QUAD_VS, FROST_FS, &["a_pos"]),
            ) {
                (Some(blur), Some(draw)) => Some(FrostPrograms {
                    blur,
                    draw,
                    blur_locs: ProgramLocations::new(&gl, blur),
                    draw_locs: ProgramLocations::new(&gl, draw),
                }),
                (blur, draw) => {
                    for program in [blur, draw].into_iter().flatten() {
                        gl.delete_program(program);
                    }
                    log::warn!("lyrics: the graphics card would not build the glass shaders");
                    None
                }
            };
            let locs = Locations {
                text: ProgramLocations::new(&gl, text),
                blur: ProgramLocations::new(&gl, blur),
                kawarp: ProgramLocations::new(&gl, kawarp),
                blit: ProgramLocations::new(&gl, blit),
                composite: ProgramLocations::new(&gl, composite),
            };
            let vao = gl.create_vertex_array().ok();
            let mut buffers = Vec::new();
            for _ in 0..3 {
                let Ok(buffer) = gl.create_buffer() else {
                    if let Some(vao) = vao {
                        gl.delete_vertex_array(vao);
                    }
                    for buffer in buffers {
                        gl.delete_buffer(buffer);
                    }
                    for program in programs {
                        gl.delete_program(program);
                    }
                    if let Some(frost) = &frost {
                        gl.delete_program(frost.blur);
                        gl.delete_program(frost.draw);
                    }
                    return None;
                };
                buffers.push(buffer);
            }
            let [vbo, ebo, quad] = [buffers[0], buffers[1], buffers[2]];
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(quad));
            let corners: [f32; 8] = [-1.0, -1.0, 1.0, -1.0, -1.0, 1.0, 1.0, 1.0];
            gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, bytes_of(&corners), glow::STATIC_DRAW);
            gl.bind_buffer(glow::ARRAY_BUFFER, None);
            let atlas_size_query = !egui_glow::ShaderVersion::get(&gl).is_embedded();
            let ambient_programs = match (
                program(&gl, QUAD_VS, AMBIENT_BLUR_FS, &["a_pos"]),
                program(&gl, QUAD_VS, AMBIENT_GRADE_FS, &["a_pos"]),
            ) {
                (Some(blur), Some(grade)) => Some(AmbientPrograms {
                    blur,
                    grade,
                    blur_locs: ProgramLocations::new(&gl, blur),
                    grade_locs: ProgramLocations::new(&gl, grade),
                }),
                (blur, grade) => {
                    for made in [blur, grade].into_iter().flatten() {
                        gl.delete_program(made);
                    }
                    log::warn!("lyrics: the graphics card would not build the Canvas blur");
                    None
                }
            };
            Some(Self {
                gl,
                text,
                blur,
                kawarp,
                blit,
                composite,
                frost,
                locs,
                vao,
                vbo,
                ebo,
                quad,
                targets: Vec::new(),
                canvas: None,
                frost_targets: Vec::new(),
                frost_region: None,
                ambient_programs,
                ambient: Vec::new(),
                atlas_size_query,
            })
        }
    }

    /// Deletes everything this renderer made. Called with its context current
    /// as the window goes away; the context would free the objects at once
    /// anyway, but a window closed to the tray keeps the context alive.
    fn destroy(&self) {
        let gl = &self.gl;
        // SAFETY: the caller has the renderer's context current, and these
        // objects are this renderer's alone.
        unsafe {
            gl.delete_program(self.text);
            gl.delete_program(self.blur);
            gl.delete_program(self.kawarp);
            gl.delete_program(self.blit);
            gl.delete_program(self.composite);
            if let Some(frost) = &self.frost {
                gl.delete_program(frost.blur);
                gl.delete_program(frost.draw);
            }
            gl.delete_buffer(self.vbo);
            gl.delete_buffer(self.ebo);
            gl.delete_buffer(self.quad);
            if let Some(vao) = self.vao {
                gl.delete_vertex_array(vao);
            }
            for target in self.targets.iter().chain(&self.frost_targets) {
                gl.delete_texture(target.texture);
                gl.delete_framebuffer(target.framebuffer);
            }
            if let Some(canvas) = &self.canvas {
                gl.delete_texture(canvas.texture);
                gl.delete_framebuffer(canvas.framebuffer);
            }
            if let Some(programs) = &self.ambient_programs {
                gl.delete_program(programs.blur);
                gl.delete_program(programs.grade);
            }
            for (a, b) in &self.ambient {
                for target in [a, b] {
                    gl.delete_texture(target.texture);
                    gl.delete_framebuffer(target.framebuffer);
                }
            }
        }
    }

    unsafe fn target(gl: &glow::Context, size: (i32, i32), filter: u32) -> Option<Target> {
        // SAFETY: as in `new`.
        unsafe {
            let texture = gl.create_texture().ok()?;
            gl.bind_texture(glow::TEXTURE_2D, Some(texture));
            gl.tex_image_2d(
                glow::TEXTURE_2D,
                0,
                glow::RGBA8 as i32,
                size.0,
                size.1,
                0,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                glow::PixelUnpackData::Slice(None),
            );
            for (name, value) in [
                (glow::TEXTURE_MIN_FILTER, filter),
                (glow::TEXTURE_MAG_FILTER, filter),
                (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE),
                (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE),
            ] {
                gl.tex_parameter_i32(glow::TEXTURE_2D, name, value as i32);
            }
            let framebuffer = match gl.create_framebuffer() {
                Ok(framebuffer) => framebuffer,
                Err(_) => {
                    gl.delete_texture(texture);
                    return None;
                }
            };
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(framebuffer));
            gl.framebuffer_texture_2d(
                glow::FRAMEBUFFER,
                glow::COLOR_ATTACHMENT0,
                glow::TEXTURE_2D,
                Some(texture),
                0,
            );
            if gl.check_framebuffer_status(glow::FRAMEBUFFER) != glow::FRAMEBUFFER_COMPLETE {
                gl.bind_framebuffer(glow::FRAMEBUFFER, None);
                gl.delete_framebuffer(framebuffer);
                gl.delete_texture(texture);
                return None;
            }
            // Texture allocation leaves undefined pixels. Every tap outside
            // the current glyph box must see transparent pixels, not a word
            // from an earlier frame or another blur bucket.
            gl.disable(glow::SCISSOR_TEST);
            gl.clear_color(0.0, 0.0, 0.0, 0.0);
            gl.clear(glow::COLOR_BUFFER_BIT);
            gl.bind_framebuffer(glow::FRAMEBUFFER, None);
            Some(Target {
                framebuffer,
                texture,
                size,
                dirty: None,
            })
        }
    }

    /// Two buffers at `1 / scale` of the screen, made or resized as needed.
    unsafe fn targets(&mut self, screen: (i32, i32), scale: i32) -> Option<(usize, usize)> {
        let size = ((screen.0 / scale).max(1), (screen.1 / scale).max(1));
        let first = (scale.trailing_zeros() as usize) * 2;
        while self.targets.len() < first + 2 {
            // SAFETY: as in `new`.
            let made = unsafe { Self::target(&self.gl, size, glow::LINEAR)? };
            self.targets.push(made);
        }
        for i in [first, first + 1] {
            if self.targets[i].size != size {
                // Make the replacement before dropping the old one: a failed
                // allocation must leave the old buffer usable, not a deleted
                // handle that would draw whatever was last in its place.
                // SAFETY: as in `new`.
                let Some(made) = (unsafe { Self::target(&self.gl, size, glow::LINEAR) }) else {
                    log::warn!("lyrics: the graphics card would not make a {size:?} blur buffer");
                    return None;
                };
                let old = std::mem::replace(&mut self.targets[i], made);
                // SAFETY: as in `new`; the old objects are this renderer's.
                unsafe {
                    self.gl.delete_texture(old.texture);
                    self.gl.delete_framebuffer(old.framebuffer);
                }
            }
        }
        Some((first, first + 1))
    }

    unsafe fn bind_quad(&self, program: glow::Program) {
        let gl = &self.gl;
        // SAFETY: as in `new`.
        unsafe {
            gl.use_program(Some(program));
            if let Some(vao) = self.vao {
                gl.bind_vertex_array(Some(vao));
            }
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.quad));
            for i in 1..4 {
                gl.disable_vertex_attrib_array(i);
            }
            gl.enable_vertex_attrib_array(0);
            gl.vertex_attrib_pointer_f32(0, 2, glow::FLOAT, false, 8, 0);
        }
    }

    unsafe fn set_mask(
        &self,
        locs: &ProgramLocations,
        program: glow::Program,
        mask: Option<(Rect, f32, f32)>,
        ppp: f32,
        screen_h: f32,
    ) {
        let gl = &self.gl;
        // SAFETY: as in `new`.
        unsafe {
            gl.use_program(Some(program));
            let masked = locs.get("u_masked");
            let at = locs.get("u_mask");
            match mask {
                Some((rect, outer, inner)) => {
                    gl.uniform_1_f32(masked, 1.0);
                    gl.uniform_4_f32(
                        at,
                        screen_h - rect.top() * ppp,
                        screen_h - rect.bottom() * ppp,
                        outer * ppp,
                        inner * ppp,
                    );
                }
                None => gl.uniform_1_f32(masked, 0.0),
            }
        }
    }

    unsafe fn draw_mesh(
        &self,
        mesh: &Mesh,
        atlas: glow::Texture,
        atlas_size: [f32; 2],
        screen_points: [f32; 2],
    ) {
        let gl = &self.gl;
        // SAFETY: as in `new`.
        unsafe {
            gl.use_program(Some(self.text));
            if let Some(vao) = self.vao {
                gl.bind_vertex_array(Some(vao));
            }
            gl.uniform_2_f32(
                self.locs.text.get("u_screen"),
                screen_points[0],
                screen_points[1],
            );
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, Some(atlas));
            gl.uniform_2_f32(
                self.locs.text.get("u_atlas_size"),
                atlas_size[0],
                atlas_size[1],
            );
            gl.uniform_1_i32(self.locs.text.get("u_atlas"), 0);
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.vbo));
            gl.buffer_data_u8_slice(
                glow::ARRAY_BUFFER,
                bytes_of(&mesh.vertices),
                glow::STREAM_DRAW,
            );
            gl.bind_buffer(glow::ELEMENT_ARRAY_BUFFER, Some(self.ebo));
            gl.buffer_data_u8_slice(
                glow::ELEMENT_ARRAY_BUFFER,
                bytes_of(&mesh.indices),
                glow::STREAM_DRAW,
            );
            for i in 0..4 {
                gl.enable_vertex_attrib_array(i);
            }
            gl.vertex_attrib_pointer_f32(0, 2, glow::FLOAT, false, STRIDE, 0);
            gl.vertex_attrib_pointer_f32(1, 2, glow::FLOAT, false, STRIDE, 8);
            gl.vertex_attrib_pointer_f32(2, 1, glow::FLOAT, false, STRIDE, 16);
            gl.vertex_attrib_pointer_f32(3, 4, glow::FLOAT, false, STRIDE, 20);
            gl.draw_elements(
                glow::TRIANGLES,
                mesh.indices.len() as i32,
                glow::UNSIGNED_INT,
                0,
            );
        }
    }

    fn draw(
        &mut self,
        painter: &egui_glow::Painter,
        info: &egui::PaintCallbackInfo,
        batch: &Batch,
    ) {
        let Some(atlas) = painter.texture(egui::TextureId::default()) else {
            return;
        };
        let [sw, sh] = info.screen_size_px;
        let screen = (sw as i32, sh as i32);
        let ppp = info.pixels_per_point;
        let screen_points = [sw as f32 / ppp, sh as f32 / ppp];
        let clip = info.clip_rect_in_pixels();
        let gl = self.gl.clone();
        // SAFETY: egui calls this with its context current and restores its
        // own state after; the framebuffer and viewport are put back here.
        unsafe {
            // The atlas can grow between frames; ask once, not once per pass.
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, Some(atlas));
            let atlas_size = if self.atlas_size_query {
                let w = gl.get_tex_level_parameter_i32(glow::TEXTURE_2D, 0, glow::TEXTURE_WIDTH);
                let h = gl.get_tex_level_parameter_i32(glow::TEXTURE_2D, 0, glow::TEXTURE_HEIGHT);
                if w > 0 && h > 0 {
                    [w as f32, h as f32]
                } else {
                    batch.atlas
                }
            } else {
                batch.atlas
            };
            gl.disable(glow::SCISSOR_TEST);
            gl.enable(glow::BLEND);
            gl.blend_equation(glow::FUNC_ADD);
            gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
            for (index, mesh) in batch.shadows.iter().enumerate() {
                if mesh.vertices.is_empty() {
                    continue;
                }
                let sigma_px = SIGMAS[index % SIGMAS.len()];
                let scale = if sigma_px < 2.5 {
                    1
                } else if sigma_px < 6.0 {
                    2
                } else {
                    4
                };
                let Some((a, b)) = self.targets(screen, scale) else {
                    continue;
                };
                let sigma = sigma_px / scale as f32;
                let size = self.targets[a].size;
                // The glyphs' box and the blur's reach, in this buffer.
                let reach = sigma_px * 3.0 + 2.0;
                let clear_reach = (sigma * 3.0).ceil() as i32 + 2;
                let bounds = mesh.bounds;
                let x0 = ((bounds.left() * ppp - reach) / scale as f32)
                    .floor()
                    .max(0.0) as i32;
                let x1 = ((bounds.right() * ppp + reach) / scale as f32)
                    .ceil()
                    .min(size.0 as f32) as i32;
                let y0 = ((sh as f32 - bounds.bottom() * ppp - reach) / scale as f32)
                    .floor()
                    .max(0.0) as i32;
                let y1 = ((sh as f32 - bounds.top() * ppp + reach) / scale as f32)
                    .ceil()
                    .min(size.1 as f32) as i32;
                if x1 <= x0 || y1 <= y0 {
                    continue;
                }
                // The composite only needs the shadow's own box, not the
                // whole lyrics area: every bucket used to shade the full
                // clip, which is most of the frame's fill work.
                let sx0 = clip
                    .left_px
                    .max((bounds.left() * ppp - reach).floor() as i32);
                let sx1 = (clip.left_px + clip.width_px)
                    .min((bounds.right() * ppp + reach).ceil() as i32);
                let sy0 = clip
                    .from_bottom_px
                    .max((sh as f32 - bounds.bottom() * ppp - reach).floor() as i32);
                let sy1 = (clip.from_bottom_px + clip.height_px)
                    .min((sh as f32 - bounds.top() * ppp + reach).ceil() as i32);
                if sx1 <= sx0 || sy1 <= sy0 {
                    continue;
                }
                gl.enable(glow::SCISSOR_TEST);
                gl.viewport(0, 0, size.0, size.1);
                for index in [a, b] {
                    let target = &mut self.targets[index];
                    let current = [x0, y0, x1, y1];
                    let clear = clear_area(target.dirty, current, clear_reach, size);
                    target.dirty = Some(current);
                    gl.bind_framebuffer(glow::FRAMEBUFFER, Some(target.framebuffer));
                    // Clear the old damage as well as the new box, out to
                    // where this buffer's blur reads. Clearing only the
                    // boxes leaves ghost words that later blur passes
                    // sample, especially when scrolling or seeking.
                    gl.scissor(clear[0], clear[1], clear[2] - clear[0], clear[3] - clear[1]);
                    gl.clear_color(0.0, 0.0, 0.0, 0.0);
                    gl.clear(glow::COLOR_BUFFER_BIT);
                }
                gl.scissor(x0, y0, x1 - x0, y1 - y0);
                gl.bind_framebuffer(glow::FRAMEBUFFER, Some(self.targets[a].framebuffer));
                self.set_mask(&self.locs.text, self.text, None, ppp, sh as f32);
                self.draw_mesh(mesh, atlas, atlas_size, screen_points);
                // Across, into the second buffer.
                gl.bind_framebuffer(glow::FRAMEBUFFER, Some(self.targets[b].framebuffer));
                self.bind_quad(self.blur);
                let (offsets, weights, taps) = kernel(sigma);
                gl.uniform_1_f32_slice(self.locs.blur.get("u_offsets"), &offsets);
                gl.uniform_1_f32_slice(self.locs.blur.get("u_weights"), &weights);
                gl.uniform_1_i32(self.locs.blur.get("u_count"), taps as i32);
                gl.disable(glow::BLEND);
                gl.active_texture(glow::TEXTURE0);
                gl.bind_texture(glow::TEXTURE_2D, Some(self.targets[a].texture));
                gl.uniform_1_i32(self.locs.blur.get("u_source"), 0);
                gl.uniform_2_f32(self.locs.blur.get("u_step"), 1.0 / size.0 as f32, 0.0);

                gl.draw_arrays(glow::TRIANGLE_STRIP, 0, 4);
                // Down, back into the first buffer. The second pass runs at
                // the buffer's own resolution; doing it while upscaling to
                // the screen shaded every pixel of the lyrics area once per
                // bucket with the whole kernel.
                gl.bind_framebuffer(glow::FRAMEBUFFER, Some(self.targets[a].framebuffer));
                gl.bind_texture(glow::TEXTURE_2D, Some(self.targets[b].texture));
                gl.uniform_2_f32(self.locs.blur.get("u_step"), 0.0, 1.0 / size.1 as f32);

                gl.draw_arrays(glow::TRIANGLE_STRIP, 0, 4);
                // Onto the screen, one bilinear tap per pixel.
                gl.enable(glow::BLEND);
                gl.bind_framebuffer(glow::FRAMEBUFFER, painter.intermediate_fbo());
                gl.viewport(0, 0, screen.0, screen.1);
                gl.scissor(sx0, sy0, sx1 - sx0, sy1 - sy0);
                self.bind_quad(self.composite);
                gl.bind_texture(glow::TEXTURE_2D, Some(self.targets[a].texture));
                gl.uniform_1_i32(self.locs.composite.get("u_source"), 0);
                self.set_mask(
                    &self.locs.composite,
                    self.composite,
                    batch.mask,
                    ppp,
                    sh as f32,
                );
                gl.draw_arrays(glow::TRIANGLE_STRIP, 0, 4);
            }
            gl.bind_framebuffer(glow::FRAMEBUFFER, painter.intermediate_fbo());
            gl.viewport(0, 0, screen.0, screen.1);
            gl.enable(glow::SCISSOR_TEST);
            gl.scissor(
                clip.left_px,
                clip.from_bottom_px,
                clip.width_px,
                clip.height_px,
            );
            gl.enable(glow::BLEND);
            gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
            if !batch.text.vertices.is_empty() {
                gl.use_program(Some(self.text));
                self.set_mask(&self.locs.text, self.text, batch.mask, ppp, sh as f32);
                self.draw_mesh(&batch.text, atlas, atlas_size, screen_points);
            }
            for i in 0..4 {
                gl.disable_vertex_attrib_array(i);
            }
            if self.vao.is_some() {
                gl.bind_vertex_array(None);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_background(
        &mut self,
        painter: &egui_glow::Painter,
        info: &egui::PaintCallbackInfo,
        current: glow::Texture,
        next: glow::Texture,
        time: f32,
        blend: f32,
        scale: f32,
        filter: (f32, f32),
    ) {
        let gl = self.gl.clone();
        // SAFETY: as in `draw`.
        unsafe {
            if self.canvas.is_none() {
                self.canvas = Self::target(&gl, (300, 150), glow::LINEAR);
            }
            let Some(canvas) = self.canvas.as_ref() else {
                return;
            };
            let (framebuffer, texture) = (canvas.framebuffer, canvas.texture);
            gl.disable(glow::SCISSOR_TEST);
            gl.disable(glow::BLEND);
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(framebuffer));
            gl.viewport(0, 0, 300, 150);
            self.bind_quad(self.kawarp);
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, Some(current));
            gl.active_texture(glow::TEXTURE1);
            gl.bind_texture(glow::TEXTURE_2D, Some(next));
            let program = self.kawarp;
            let locs = &self.locs.kawarp;
            gl.uniform_1_i32(locs.get("u_current"), 0);
            gl.uniform_1_i32(locs.get("u_next"), 1);
            gl.uniform_1_f32(locs.get("u_time"), time);
            gl.uniform_1_f32(locs.get("u_blend"), blend);
            gl.uniform_1_f32(locs.get("u_scale"), scale);
            gl.uniform_2_f32(locs.get("u_filter"), filter.0, filter.1);
            self.set_mask(&self.locs.kawarp, program, None, 1.0, 1.0);
            gl.draw_arrays(glow::TRIANGLE_STRIP, 0, 4);
            gl.active_texture(glow::TEXTURE0);
            // Stretched over the area, the browser's bilinear upscale.
            gl.bind_framebuffer(glow::FRAMEBUFFER, painter.intermediate_fbo());
            let viewport = info.viewport_in_pixels();
            gl.viewport(
                viewport.left_px,
                viewport.from_bottom_px,
                viewport.width_px,
                viewport.height_px,
            );
            let clip = info.clip_rect_in_pixels();
            gl.enable(glow::SCISSOR_TEST);
            gl.scissor(
                clip.left_px,
                clip.from_bottom_px,
                clip.width_px,
                clip.height_px,
            );
            self.bind_quad(self.blit);
            gl.bind_texture(glow::TEXTURE_2D, Some(texture));
            gl.uniform_1_i32(self.locs.blit.get("u_source"), 0);
            gl.uniform_4_f32(self.locs.blit.get("u_rect"), 0.0, 0.0, 1.0, 1.0);
            self.set_mask(&self.locs.blit, self.blit, None, 1.0, 1.0);
            gl.draw_arrays(glow::TRIANGLE_STRIP, 0, 4);
            gl.disable_vertex_attrib_array(0);
            if self.vao.is_some() {
                gl.bind_vertex_array(None);
            }
        }
    }

    /// The frost's buffers, at least `need` pixels: the capture, its half
    /// and two quarters. They grow in steps of 64 and never shrink, so the
    /// few sizes of glass on a page share one set.
    unsafe fn frost_targets(&mut self, need: (i32, i32)) -> Option<(i32, i32)> {
        let have = self.frost_targets.first().map(|target| target.size);
        if let Some(size) = have
            && size.0 >= need.0
            && size.1 >= need.1
        {
            return Some(size);
        }
        let round = |n: i32| (n + 63) / 64 * 64;
        let old = have.unwrap_or((0, 0));
        let size = (round(need.0).max(old.0), round(need.1).max(old.1));
        let mut made = Vec::with_capacity(4);
        for part in [
            size,
            (size.0 / 2, size.1 / 2),
            (size.0 / 4, size.1 / 4),
            (size.0 / 4, size.1 / 4),
        ] {
            // SAFETY: as in `new`.
            match unsafe { Self::target(&self.gl, part, glow::LINEAR) } {
                Some(target) => made.push(target),
                None => {
                    // SAFETY: as in `new`; these were just made here.
                    unsafe {
                        for target in made {
                            self.gl.delete_texture(target.texture);
                            self.gl.delete_framebuffer(target.framebuffer);
                        }
                    }
                    log::warn!("lyrics: the graphics card would not make a {size:?} glass buffer");
                    return None;
                }
            }
        }
        // SAFETY: as in `new`; the old objects are this renderer's.
        unsafe {
            for target in std::mem::replace(&mut self.frost_targets, made) {
                self.gl.delete_texture(target.texture);
                self.gl.delete_framebuffer(target.framebuffer);
            }
        }
        Some(size)
    }

    /// Copies what is already drawn behind `glass`, out to the blur's
    /// reach, and blurs it by `blur` points at a quarter of the resolution,
    /// for [`Self::frost_draw`].
    fn frost_capture(
        &mut self,
        painter: &egui_glow::Painter,
        info: &egui::PaintCallbackInfo,
        glass: Rect,
        blur: f32,
    ) {
        self.frost_region = None;
        if self.frost.is_none() {
            return;
        }
        // Glass scrolled out of its clip is not drawn: skip the copy and the
        // blur passes too.
        if !glass.intersects(info.clip_rect) {
            return;
        }
        let [sw, sh] = info.screen_size_px;
        let (sw, sh) = (sw as i32, sh as i32);
        let ppp = info.pixels_per_point;
        let sigma = blur * ppp;
        let reach = (sigma * 3.0).ceil() as i32 + 4;
        let x0 = ((glass.left() * ppp).floor() as i32 - reach).max(0);
        let x1 = ((glass.right() * ppp).ceil() as i32 + reach).min(sw);
        let y0 = ((sh as f32 - glass.bottom() * ppp).floor() as i32 - reach).max(0);
        let y1 = ((sh as f32 - glass.top() * ppp).ceil() as i32 + reach).min(sh);
        if x1 <= x0 || y1 <= y0 {
            return;
        }
        let gl = self.gl.clone();
        // SAFETY: as in `draw`.
        unsafe {
            let Some(size) = self.frost_targets((x1 - x0, y1 - y0)) else {
                return;
            };
            let Some(frost) = self.frost.as_ref() else {
                return;
            };
            let locs = &frost.blur_locs;
            gl.disable(glow::BLEND);
            gl.disable(glow::SCISSOR_TEST);
            gl.bind_framebuffer(glow::FRAMEBUFFER, painter.intermediate_fbo());
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, Some(self.frost_targets[0].texture));
            gl.copy_tex_sub_image_2d(glow::TEXTURE_2D, 0, 0, 0, x0, y0, x1 - x0, y1 - y0);
            self.bind_quad(frost.blur);
            gl.uniform_1_i32(locs.get("u_source"), 0);
            gl.enable(glow::SCISSOR_TEST);
            let clamp = |texture: (i32, i32), used: (i32, i32)| {
                let (w, h) = (texture.0 as f32, texture.1 as f32);
                gl.uniform_4_f32(
                    locs.get("u_clamp"),
                    0.5 / w,
                    0.5 / h,
                    (used.0 as f32 - 0.5) / w,
                    (used.1 as f32 - 0.5) / h,
                );
            };
            // Halve twice. A half buffer's texel centre lands on a corner
            // between four of its source's texels, so one bilinear read
            // is their average.
            let mut offsets = [0.0; KERNEL_TAPS];
            let mut weights = [0.0; KERNEL_TAPS];
            weights[0] = 1.0;
            gl.uniform_1_f32_slice(locs.get("u_offsets"), &offsets);
            gl.uniform_1_f32_slice(locs.get("u_weights"), &weights);
            gl.uniform_1_i32(locs.get("u_count"), 1);
            let mut used = (x1 - x0, y1 - y0);
            for (from, to) in [(0, 1), (1, 2)] {
                clamp(self.frost_targets[from].size, used);
                used = ((used.0 + 1) / 2, (used.1 + 1) / 2);
                let into = &self.frost_targets[to];
                gl.bind_framebuffer(glow::FRAMEBUFFER, Some(into.framebuffer));
                gl.viewport(0, 0, into.size.0, into.size.1);
                gl.scissor(0, 0, used.0, used.1);
                gl.bind_texture(glow::TEXTURE_2D, Some(self.frost_targets[from].texture));
                gl.draw_arrays(glow::TRIANGLE_STRIP, 0, 4);
            }
            // Across into the other quarter buffer, then down back.
            let quarter = self.frost_targets[2].size;
            let taps;
            (offsets, weights, taps) = kernel(sigma / 4.0);
            gl.uniform_1_f32_slice(locs.get("u_offsets"), &offsets);
            gl.uniform_1_f32_slice(locs.get("u_weights"), &weights);
            gl.uniform_1_i32(locs.get("u_count"), taps as i32);
            clamp(quarter, used);
            gl.viewport(0, 0, quarter.0, quarter.1);
            gl.scissor(0, 0, used.0, used.1);
            for (from, to, step) in [
                (2, 3, (1.0 / quarter.0 as f32, 0.0)),
                (3, 2, (0.0, 1.0 / quarter.1 as f32)),
            ] {
                gl.bind_framebuffer(glow::FRAMEBUFFER, Some(self.frost_targets[to].framebuffer));
                gl.bind_texture(glow::TEXTURE_2D, Some(self.frost_targets[from].texture));
                gl.uniform_2_f32(locs.get("u_step"), step.0, step.1);
                gl.draw_arrays(glow::TRIANGLE_STRIP, 0, 4);
            }
            self.frost_region = Some(FrostRegion {
                origin: (x0, y0),
                texture: size,
                used,
            });
            gl.bind_framebuffer(glow::FRAMEBUFFER, painter.intermediate_fbo());
            gl.viewport(0, 0, sw, sh);
            gl.disable_vertex_attrib_array(0);
            if self.vao.is_some() {
                gl.bind_vertex_array(None);
            }
        }
    }

    /// Lays the glass captured by [`Self::frost_capture`] over `glass`.
    fn frost_draw(
        &mut self,
        painter: &egui_glow::Painter,
        info: &egui::PaintCallbackInfo,
        glass: Rect,
        radius: f32,
        look: &Frost,
        opacity: f32,
    ) {
        let region = self.frost_region.take();
        let Some(frost) = self.frost.as_ref() else {
            return;
        };
        // Without a capture (its buffers could not be made this frame), the
        // glass is drawn solid rather than left out.
        let solid;
        let (look, opacity) = if region.is_some() {
            (look, opacity)
        } else {
            let fill = super::glass::SOLID;
            let alpha = f32::from(fill.a()) / 255.0;
            let channel = |c: u8| f32::from(c) / 255.0 / alpha;
            solid = Frost {
                contrast: 1.0,
                brightness: 1.0,
                saturate: 1.0,
                saturate_first: false,
                tint: [channel(fill.r()), channel(fill.g()), channel(fill.b()), 1.0],
                edges: [0.0, look.edges[1], 0.0],
                ..*look
            };
            (&solid, opacity * alpha)
        };
        let [sw, sh] = info.screen_size_px;
        let (sw, sh) = (sw as i32, sh as i32);
        let ppp = info.pixels_per_point;
        let clip = info.clip_rect_in_pixels();
        let x0 = ((glass.left() * ppp).floor() as i32).max(clip.left_px);
        let x1 = ((glass.right() * ppp).ceil() as i32).min(clip.left_px + clip.width_px);
        let y0 = ((sh as f32 - glass.bottom() * ppp).floor() as i32).max(clip.from_bottom_px);
        let y1 = ((sh as f32 - glass.top() * ppp).ceil() as i32)
            .min(clip.from_bottom_px + clip.height_px);
        if x1 <= x0 || y1 <= y0 {
            return;
        }
        let gl = self.gl.clone();
        let locs = &frost.draw_locs;
        // SAFETY: as in `draw`.
        unsafe {
            gl.bind_framebuffer(glow::FRAMEBUFFER, painter.intermediate_fbo());
            gl.viewport(0, 0, sw, sh);
            gl.enable(glow::SCISSOR_TEST);
            gl.scissor(x0, y0, x1 - x0, y1 - y0);
            gl.enable(glow::BLEND);
            gl.blend_equation(glow::FUNC_ADD);
            gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
            self.bind_quad(frost.draw);
            gl.active_texture(glow::TEXTURE0);
            gl.uniform_1_i32(locs.get("u_source"), 0);
            if let Some(region) = region {
                gl.bind_texture(glow::TEXTURE_2D, Some(self.frost_targets[2].texture));
                let texture = (region.texture.0 as f32, region.texture.1 as f32);
                gl.uniform_4_f32(
                    locs.get("u_box"),
                    region.origin.0 as f32,
                    region.origin.1 as f32,
                    texture.0,
                    texture.1,
                );
                let quarter = (texture.0 / 4.0, texture.1 / 4.0);
                gl.uniform_4_f32(
                    locs.get("u_clamp"),
                    0.5 / quarter.0,
                    0.5 / quarter.1,
                    (region.used.0 as f32 - 0.5) / quarter.0,
                    (region.used.1 as f32 - 0.5) / quarter.1,
                );
            } else {
                // The opaque tint hides whatever an unbound sampler reads.
                gl.bind_texture(glow::TEXTURE_2D, None);
                gl.uniform_4_f32(locs.get("u_box"), 0.0, 0.0, sw as f32, sh as f32);
                gl.uniform_4_f32(locs.get("u_clamp"), 0.0, 0.0, 1.0, 1.0);
            }
            let half = (glass.width() * ppp / 2.0, glass.height() * ppp / 2.0);
            gl.uniform_4_f32(
                locs.get("u_rect"),
                glass.center().x * ppp,
                sh as f32 - glass.center().y * ppp,
                half.0,
                half.1,
            );
            gl.uniform_2_f32(
                locs.get("u_radius"),
                (radius * ppp).min(half.0).min(half.1),
                ppp,
            );
            gl.uniform_4_f32(
                locs.get("u_filter"),
                look.contrast,
                look.brightness,
                look.saturate,
                opacity,
            );
            let [r, g, b, a] = look.tint;
            gl.uniform_4_f32(locs.get("u_tint"), r, g, b, a);
            let [top, ring, bottom] = look.edges;
            gl.uniform_4_f32(locs.get("u_edges"), top, ring, bottom, 0.0);
            gl.uniform_1_f32(
                locs.get("u_order"),
                if look.saturate_first { 1.0 } else { 0.0 },
            );
            gl.draw_arrays(glow::TRIANGLE_STRIP, 0, 4);
            gl.disable_vertex_attrib_array(0);
            if self.vao.is_some() {
                gl.bind_vertex_array(None);
            }
        }
    }

    fn blur_ambient(
        &mut self,
        source: glow::Texture,
        ambient: Ambient,
        size: (i32, i32),
        blur: glow::Program,
    ) -> Option<glow::Texture> {
        let gl = self.gl.clone();
        // SAFETY: as in draw_ambient, the GL context is current.
        unsafe {
            // One pair per size: the Lyrics page and the Now Playing panel
            // show together, and differ.
            if !self.ambient.iter().any(|(a, _)| a.size == size) {
                let made = match (
                    Self::target(&gl, size, glow::LINEAR),
                    Self::target(&gl, size, glow::LINEAR),
                ) {
                    (Some(a), Some(b)) => (a, b),
                    (a, b) => {
                        for target in [a, b].into_iter().flatten() {
                            gl.delete_texture(target.texture);
                            gl.delete_framebuffer(target.framebuffer);
                        }
                        log::warn!(
                            "lyrics: the graphics card would not make a {size:?} Canvas buffer"
                        );
                        return None;
                    }
                };
                if self.ambient.len() >= 2 {
                    let (old_a, old_b) = self.ambient.remove(0);
                    for target in [old_a, old_b] {
                        gl.delete_texture(target.texture);
                        gl.delete_framebuffer(target.framebuffer);
                    }
                }
                self.ambient.push(made);
            }
            let (a, b) = self.ambient.iter().find(|(a, _)| a.size == size)?;
            let (a_fb, a_tex, b_fb, b_tex) = (a.framebuffer, a.texture, b.framebuffer, b.texture);
            gl.disable(glow::SCISSOR_TEST);
            gl.disable(glow::BLEND);
            gl.viewport(0, 0, size.0, size.1);
            // The frame's shown part into the buffer. egui's uv runs down
            // from the top and the buffer's rows up from the bottom, so the
            // area is read bottom first.
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(a_fb));
            self.bind_quad(self.blit);
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, Some(source));
            gl.uniform_1_i32(self.locs.blit.get("u_source"), 0);
            let uv = ambient.uv;
            gl.uniform_4_f32(
                self.locs.blit.get("u_rect"),
                uv.left(),
                uv.bottom(),
                uv.right(),
                uv.top(),
            );
            self.set_mask(&self.locs.blit, self.blit, None, 1.0, 1.0);
            gl.draw_arrays(glow::TRIANGLE_STRIP, 0, 4);
            {
                let (offsets, weights, count) = kernel(ambient.sigma);
                let locs = &self
                    .ambient_programs
                    .as_ref()
                    .expect("checked above")
                    .blur_locs;
                self.bind_quad(blur);
                gl.uniform_1_i32(locs.get("u_source"), 0);
                gl.uniform_1_f32_slice(locs.get("u_offsets"), &offsets);
                gl.uniform_1_f32_slice(locs.get("u_weights"), &weights);
                gl.uniform_1_i32(locs.get("u_count"), count as i32);
                self.set_mask(locs, blur, None, 1.0, 1.0);
                for _ in 0..ambient.passes {
                    for (into, from, step) in [
                        (b_fb, a_tex, (1.0 / size.0 as f32, 0.0)),
                        (a_fb, b_tex, (0.0, 1.0 / size.1 as f32)),
                    ] {
                        gl.bind_framebuffer(glow::FRAMEBUFFER, Some(into));
                        gl.bind_texture(glow::TEXTURE_2D, Some(from));
                        gl.uniform_2_f32(locs.get("u_step"), step.0, step.1);
                        gl.draw_arrays(glow::TRIANGLE_STRIP, 0, 4);
                    }
                }
            }
            Some(a_tex)
        }
    }

    /// Grade the original frame directly when no blur is needed. The blur
    /// pass already applies the crop and flips the texture vertically.
    fn draw_ambient(
        &mut self,
        painter: &egui_glow::Painter,
        info: &egui::PaintCallbackInfo,
        source: glow::Texture,
        ambient: Ambient,
    ) {
        let Some(programs) = self.ambient_programs.as_ref() else {
            return;
        };
        let (blur, grade) = (programs.blur, programs.grade);
        let (texture, crop) = if let Some(size) = ambient.buffer {
            let Some(texture) = self.blur_ambient(source, ambient, size, blur) else {
                return;
            };
            (texture, [0.0, 0.0, 1.0, 1.0])
        } else {
            let uv = ambient.uv;
            (source, [uv.left(), uv.bottom(), uv.right(), uv.top()])
        };
        let gl = &self.gl;
        // SAFETY: as in `draw`.
        unsafe {
            // Stretched over the area, graded, over the Kawarp beneath.
            gl.bind_framebuffer(glow::FRAMEBUFFER, painter.intermediate_fbo());
            let viewport = info.viewport_in_pixels();
            gl.viewport(
                viewport.left_px,
                viewport.from_bottom_px,
                viewport.width_px,
                viewport.height_px,
            );
            let clip = info.clip_rect_in_pixels();
            gl.enable(glow::SCISSOR_TEST);
            gl.scissor(
                clip.left_px,
                clip.from_bottom_px,
                clip.width_px,
                clip.height_px,
            );
            gl.enable(glow::BLEND);
            gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
            let locs = &self
                .ambient_programs
                .as_ref()
                .expect("checked above")
                .grade_locs;
            self.bind_quad(grade);
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, Some(texture));
            gl.uniform_4_f32(locs.get("u_rect"), crop[0], crop[1], crop[2], crop[3]);
            gl.uniform_1_i32(locs.get("u_source"), 0);
            gl.uniform_2_f32(locs.get("u_filter"), ambient.filter.0, ambient.filter.1);
            gl.uniform_1_f32(locs.get("u_blend"), ambient.alpha.clamp(0.0, 1.0));
            self.set_mask(locs, grade, None, 1.0, 1.0);
            gl.draw_arrays(glow::TRIANGLE_STRIP, 0, 4);
            gl.disable_vertex_attrib_array(0);
            if self.vao.is_some() {
                gl.bind_vertex_array(None);
            }
        }
    }
}

/// Glass's recipe: CSS `backdrop-filter` over what is drawn behind it, then
/// a tint and inset white edges.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frost {
    /// The `blur()` radius in points, a Gaussian's standard deviation.
    pub blur: f32,
    pub contrast: f32,
    pub brightness: f32,
    pub saturate: f32,
    /// Whether `saturate()` comes before `brightness()`, as the recipe's
    /// CSS lists them; the clamp after each makes the order matter.
    pub saturate_first: bool,
    /// Laid over the filtered scene, premultiplied.
    pub tint: [f32; 4],
    /// Alpha of the inset white edges: the top highlight, the ring and the
    /// bottom highlight, each a point wide.
    pub edges: [f32; 3],
}

/// Whether glass can be drawn: the lyrics renderer and its glass shaders
/// are built. Until a lyrics view has painted once, it cannot be; a renderer
/// queued but not built yet asks for one more frame, so a still view does
/// not keep its solid stand-in until the next input.
pub fn frost_ready(ctx: &egui::Context) -> bool {
    let shared: Option<Shared> = ctx.data(|data| data.get_temp(egui::Id::unique("lyrics-gpu")));
    let Some(shared) = shared else {
        return false;
    };
    let Ok(gpu) = shared.lock() else {
        return false;
    };
    match &gpu.renderer {
        Some(Some(renderer)) => renderer.frost.is_some(),
        Some(None) => false,
        None => {
            ctx.request_repaint();
            false
        }
    }
}

/// Glass over `rect`, cut to `radius`: the scene painted behind it so far,
/// blurred and filtered by `look`. `under` is painted after the scene is
/// taken and before the glass, so the glass's own shadow stays out of what
/// it blurs, as in CSS.
pub fn frost(
    painter: &egui::Painter,
    rect: Rect,
    radius: f32,
    look: Frost,
    under: impl IntoIterator<Item = egui::Shape>,
) {
    let opacity = painter.opacity();
    if opacity <= 0.01 {
        return;
    }
    let capture = gpu(painter.ctx());
    painter.add(egui::PaintCallback {
        rect: rect.expand(look.blur * 3.0 + 4.0),
        callback: Arc::new(egui_glow::CallbackFn::new(move |info, glow_painter| {
            let mut gpu = capture.lock().expect("lyrics renderer");
            if let Some(renderer) = gpu.renderer(glow_painter.gl()) {
                renderer.frost_capture(glow_painter, &info, rect, look.blur);
            }
        })),
    });
    for shape in under {
        painter.add(shape);
    }
    let draw = gpu(painter.ctx());
    painter.add(egui::PaintCallback {
        rect,
        callback: Arc::new(egui_glow::CallbackFn::new(move |info, glow_painter| {
            let mut gpu = draw.lock().expect("lyrics renderer");
            if let Some(renderer) = gpu.renderer(glow_painter.gl()) {
                renderer.frost_draw(glow_painter, &info, rect, radius, &look, opacity);
            }
        })),
    });
}

/// The Canvas loop's frame `texture` over `rect`, cropped, blurred and
/// graded as `ambient` says, over what is already painted there.
pub fn canvas_ambient(
    painter: &egui::Painter,
    rect: Rect,
    texture: egui::TextureId,
    ambient: Ambient,
) {
    let gpu = gpu(painter.ctx());
    let callback = egui_glow::CallbackFn::new(move |info, glow_painter| {
        let Some(source) = glow_painter.texture(texture) else {
            return;
        };
        let mut gpu = gpu.lock().expect("lyrics renderer");
        if let Some(renderer) = gpu.renderer(glow_painter.gl()) {
            renderer.draw_ambient(glow_painter, &info, source, ambient);
        }
    });
    painter.add(egui::PaintCallback {
        rect,
        callback: Arc::new(callback),
    });
}

/// One frame of the Kawarp background over `rect`.
#[allow(clippy::too_many_arguments)]
pub fn background(
    painter: &egui::Painter,
    rect: Rect,
    current: egui::TextureId,
    next: egui::TextureId,
    time: f32,
    blend: f32,
    scale: f32,
    filter: (f32, f32),
) {
    let gpu = gpu(painter.ctx());
    let callback = egui_glow::CallbackFn::new(move |info, glow_painter| {
        let (Some(current), Some(next)) =
            (glow_painter.texture(current), glow_painter.texture(next))
        else {
            return;
        };
        let mut gpu = gpu.lock().expect("lyrics renderer");
        if let Some(renderer) = gpu.renderer(glow_painter.gl()) {
            renderer.draw_background(
                glow_painter,
                &info,
                current,
                next,
                time,
                blend,
                scale,
                filter,
            );
        }
    });
    painter.add(egui::PaintCallback {
        rect,
        callback: Arc::new(callback),
    });
}

fn bytes_of<T: Copy>(items: &[T]) -> &[u8] {
    // SAFETY: `T` is plain old data here (f32 arrays, u32 and `Vertex`, which is
    // `repr(C)` floats), so its bytes are initialised and any view of them is valid.
    unsafe { std::slice::from_raw_parts(items.as_ptr().cast(), std::mem::size_of_val(items)) }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The per-texel Gaussian the shader used to compute, for comparison.
    fn texel_kernel(sigma: f32) -> Vec<f32> {
        let reach = (sigma * 3.0).ceil() as i32;
        let raw: Vec<f32> = (-reach..=reach)
            .map(|x| (-(x * x) as f32 / (2.0 * sigma * sigma)).exp())
            .collect();
        let total: f32 = raw.iter().sum();
        raw.into_iter().map(|w| w / total).collect()
    }

    #[test]
    fn the_linear_kernel_matches_the_texel_kernel() {
        for &sigma_px in &SIGMAS {
            for scale in [1.0, 2.0, 4.0] {
                let sigma = sigma_px / scale;
                let (offsets, weights, taps) = kernel(sigma);
                let total = weights[0] + 2.0 * weights[1..taps].iter().sum::<f32>();
                assert!(
                    (total - 1.0).abs() < 1e-5,
                    "sigma {sigma}: weights sum to {total}"
                );
                // Spread each linear tap back onto its two texels the way a
                // bilinear read does, and compare with the texel kernel.
                let texels = texel_kernel(sigma);
                let reach = (texels.len() - 1) / 2;
                let mut rebuilt = vec![0.0f32; reach + 2];
                rebuilt[0] = weights[0];
                for i in 1..taps {
                    let left = offsets[i].floor() as usize;
                    let frac = offsets[i] - left as f32;
                    rebuilt[left] += weights[i] * (1.0 - frac);
                    rebuilt[left + 1] += weights[i] * frac;
                }
                for x in 0..=reach {
                    let expected = texels[reach + x];
                    assert!(
                        (rebuilt[x] - expected).abs() < 1e-5,
                        "sigma {sigma}, texel {x}: {} vs {expected}",
                        rebuilt[x]
                    );
                }
                assert!(taps <= KERNEL_TAPS);
            }
        }
    }

    #[test]
    fn blur_buckets_cover_every_radius() {
        assert_eq!(bucket(0.0), 0);
        assert_eq!(bucket(100.0), SIGMAS.len() - 1);
        assert_eq!(bucket(2.0), 5);
    }

    #[test]
    fn a_blur_pass_clears_past_every_tap() {
        let old = [10, 20, 80, 100];
        let moved = [40, 120, 90, 180];
        assert_eq!(clear_area(None, moved, 6, (1000, 1000)), [34, 114, 96, 186]);
        assert_eq!(
            clear_area(Some(old), moved, 6, (1000, 1000)),
            [4, 14, 96, 186]
        );
        assert_eq!(
            clear_area(Some([0, 0, 1000, 1000]), [0, 0, 1, 1], 6, (1000, 1000)),
            [0, 0, 1000, 1000],
            "brought out, then kept inside the buffer"
        );
    }
}
