//! The RustiSpot mark, drawn to pixels at any size: a handwritten "r" that
//! runs on into a sound wave, gold on a dark tile.
//!
//! `packaging/icons/rustispot.svg` is the same drawing. Everything here is in
//! its units, a 256-unit square centred on 128.

type Point = (f32, f32);

/// One weight of the wave. A thin line vanishes in a small icon, so each
/// range of sizes has its own drawing with a heavier line and less detail.
struct Weight {
    /// Cubic curves, end to end: a start, then three points for each curve.
    strokes: &'static [&'static [Point]],
    width: f32,
    scale: f32,
    /// The point of the drawing that lands in the middle of the tile.
    centre: Point,
    /// Leans the wave back by three degrees.
    tilted: bool,
}

const FULL: Weight = Weight {
    strokes: &[&[
        (42.0, 186.0),
        (60.0, 150.0),
        (84.0, 112.0),
        (84.0, 82.0),
        (84.0, 56.0),
        (50.0, 58.0),
        (53.0, 86.0),
        (56.0, 110.0),
        (89.0, 108.0),
        (110.0, 92.0),
        (99.0, 120.0),
        (91.0, 180.0),
        (113.0, 180.0),
        (132.0, 180.0),
        (130.0, 122.0),
        (147.0, 122.0),
        (163.0, 122.0),
        (160.0, 160.0),
        (176.0, 160.0),
        (189.0, 160.0),
        (190.0, 138.0),
        (200.0, 138.0),
        (204.0, 138.0),
        (208.0, 138.0),
        (212.0, 138.0),
    ]],
    width: 18.5,
    scale: 0.9044,
    centre: (129.94, 131.58),
    tilted: true,
};

const MEDIUM: Weight = Weight {
    strokes: &[&[
        (42.0, 186.0),
        (60.0, 150.0),
        (86.0, 114.0),
        (86.0, 82.0),
        (86.0, 52.0),
        (46.0, 54.0),
        (50.0, 86.0),
        (54.0, 112.0),
        (90.0, 110.0),
        (113.0, 92.0),
        (102.0, 120.0),
        (92.0, 180.0),
        (115.0, 180.0),
        (135.0, 180.0),
        (132.0, 121.0),
        (150.0, 121.0),
        (166.0, 121.0),
        (163.0, 160.0),
        (179.0, 160.0),
        (192.0, 160.0),
        (192.0, 138.0),
        (210.0, 138.0),
    ]],
    width: 22.0,
    scale: 0.9185,
    centre: (128.94, 130.11),
    tilted: true,
};

/// The "r" loses its loop here: at this size it would fill in.
const SMALL: Weight = Weight {
    strokes: &[
        &[(44.0, 190.0), (62.0, 152.0), (78.0, 112.0), (84.0, 64.0)],
        &[
            (76.0, 104.0),
            (96.0, 108.0),
            (116.0, 102.0),
            (134.0, 86.0),
            (120.0, 118.0),
            (108.0, 184.0),
            (136.0, 184.0),
            (164.0, 184.0),
            (158.0, 126.0),
            (180.0, 126.0),
            (192.0, 126.0),
            (196.0, 138.0),
            (210.0, 138.0),
        ],
    ],
    width: 24.0,
    scale: 0.9158,
    centre: (127.0, 127.0),
    tilted: false,
};

impl Weight {
    fn for_size(size: usize) -> &'static Self {
        match size {
            0..32 => &SMALL,
            32..96 => &MEDIUM,
            _ => &FULL,
        }
    }

    /// The wave's centre lines, in place on the tile.
    fn lines(&self) -> Vec<Vec<Point>> {
        self.strokes
            .iter()
            .map(|stroke| {
                flatten(stroke)
                    .into_iter()
                    .map(|point| self.place(point))
                    .collect()
            })
            .collect()
    }

    fn place(&self, (mut x, mut y): Point) -> Point {
        if self.tilted {
            let (sin, cos) = (-3.0_f32).to_radians().sin_cos();
            let (dx, dy) = (x + 1.0 - 128.0, y + 3.0 - 128.0);
            x = 128.0 + dx * cos - dy * sin;
            y = 128.0 + dx * sin + dy * cos;
        }
        (
            128.0 + (x - self.centre.0) * self.scale,
            128.0 + (y - self.centre.1) * self.scale,
        )
    }

    /// How far inside the drawn line `p` is; negative outside it. The ends
    /// and the joins come out round.
    fn depth(&self, lines: &[Vec<Point>], p: Point) -> f32 {
        let nearest = lines
            .iter()
            .flat_map(|line| line.windows(2))
            .map(|ends| segment_distance(p, ends[0], ends[1]))
            .fold(f32::INFINITY, f32::min);
        self.width * self.scale / 2.0 - nearest
    }
}

/// Half the tile's width.
const TILE: f32 = 104.0;

/// The tile's top right corner from its centre, with up positive. Its curve
/// eases in and out instead of being part of a circle, and the other three
/// corners mirror it.
const CORNER: [Point; 7] = [
    (30.0, 104.0),
    (56.0, 104.0),
    (72.0, 101.0),
    (85.8, 87.8),
    (100.0, 74.2),
    (104.0, 59.0),
    (104.0, 31.0),
];

/// The tile from its edge inwards: how far in each layer starts, and its
/// grey at the top, the middle and the bottom. The first three are the thin
/// lit edge.
const LAYERS: [(f32, [[f32; 3]; 3]); 4] = [
    (0.0, [[148.0; 3], [54.0; 3], [83.0; 3]]),
    (1.0, [[98.0; 3], [37.0; 3], [48.0; 3]]),
    (2.0, [[57.0; 3], [36.0; 3], [32.0; 3]]),
    (3.2, [[36.0; 3], [27.0; 3], [12.0, 12.0, 13.0]]),
];

const GOLD: [f32; 3] = [255.0, 197.0, 61.0];

/// The app icon: the tile with the wave on it.
pub fn icon(size: usize) -> Vec<u8> {
    let mut rgba = vec![0u8; size * size * 4];
    // The tile keeps two pixels of margin, so its edge is never clipped.
    let unit = (size as f32 / 2.0 - 2.0) / TILE;
    if unit <= 0.0 {
        return rgba;
    }
    let weight = Weight::for_size(size);
    let lines = weight.lines();
    let mut outline = vec![(0.0, TILE)];
    outline.extend(flatten(&CORNER));
    outline.push((TILE, 0.0));
    for (index, pixel) in rgba.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let p = pixel_centre(index, size, unit);
        let depth = tile_depth(&outline, p);
        let coverage = covered(depth, unit);
        if coverage <= 0.0 {
            continue;
        }
        let down = ((p.1 - (128.0 - TILE)) / (2.0 * TILE)).clamp(0.0, 1.0);
        let mut colour = [0.0; 3];
        for (inset, [top, middle, bottom]) in LAYERS {
            let tone = if down < 0.5 {
                mix(top, middle, down * 2.0)
            } else {
                mix(middle, bottom, down * 2.0 - 1.0)
            };
            // The outermost layer is the ground the others are laid on.
            let laid = if inset == 0.0 {
                1.0
            } else {
                covered(depth - inset, unit)
            };
            colour = mix(colour, tone, laid);
        }
        colour = mix(colour, GOLD, covered(weight.depth(&lines, p), unit));
        *pixel = [
            colour[0].round() as u8,
            colour[1].round() as u8,
            colour[2].round() as u8,
            (coverage * 255.0).round() as u8,
        ];
    }
    rgba
}

/// The wave on its own, black on nothing, for the macOS menu bar. It fills
/// most of the width and keeps the margin the system's own symbols have.
pub fn template(size: usize) -> Vec<u8> {
    const ACROSS: f32 = 200.0;
    let unit = size as f32 / ACROSS;
    let lines = SMALL.lines();
    let mut rgba = vec![0u8; size * size * 4];
    for (index, pixel) in rgba.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let depth = SMALL.depth(&lines, pixel_centre(index, size, unit));
        pixel[3] = (covered(depth, unit) * 255.0).round() as u8;
    }
    rgba
}

/// The middle of a pixel in the drawing's units, `unit` pixels to each.
fn pixel_centre(index: usize, size: usize, unit: f32) -> Point {
    let along = |pixel: usize| 128.0 + (pixel as f32 + 0.5 - size as f32 / 2.0) / unit;
    (along(index % size), along(index / size))
}

/// How much of a pixel is covered by a shape whose edge is `depth` units
/// away, inside the shape when positive.
fn covered(depth: f32, unit: f32) -> f32 {
    (depth * unit + 0.5).clamp(0.0, 1.0)
}

/// How far inside the tile `p` is; negative outside it.
fn tile_depth(outline: &[Point], (x, y): Point) -> f32 {
    let p = ((x - 128.0).abs(), (y - 128.0).abs());
    let mut nearest = f32::INFINITY;
    let mut inside = true;
    for ends in outline.windows(2) {
        let (a, b) = (ends[0], ends[1]);
        nearest = nearest.min(segment_distance(p, a, b));
        // The outline runs clockwise and bulges outwards, so a point inside
        // is to the right of every part of it.
        inside &= (b.0 - a.0) * (p.1 - a.1) - (b.1 - a.1) * (p.0 - a.0) <= 0.0;
    }
    if inside { nearest } else { -nearest }
}

/// Turns a run of cubic curves into short straight lines.
fn flatten(curves: &[Point]) -> Vec<Point> {
    const STEPS: usize = 16;
    let mut points = vec![curves[0]];
    for start in (0..curves.len() - 1).step_by(3) {
        let [a, b, c, d] = [0, 1, 2, 3].map(|offset| curves[start + offset]);
        for step in 1..=STEPS {
            let t = step as f32 / STEPS as f32;
            let u = 1.0 - t;
            let at = |a: f32, b: f32, c: f32, d: f32| {
                u * u * u * a + 3.0 * u * u * t * b + 3.0 * u * t * t * c + t * t * t * d
            };
            points.push((at(a.0, b.0, c.0, d.0), at(a.1, b.1, c.1, d.1)));
        }
    }
    points
}

fn segment_distance(p: Point, a: Point, b: Point) -> f32 {
    let (ex, ey) = (b.0 - a.0, b.1 - a.1);
    let (px, py) = (p.0 - a.0, p.1 - a.1);
    let length = ex * ex + ey * ey;
    let along = if length > 0.0 {
        ((px * ex + py * ey) / length).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (px - ex * along).hypot(py - ey * along)
}

/// Mixes two colours, `t` of the way from `a` to `b`.
fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [0, 1, 2].map(|channel| a[channel] + (b[channel] - a[channel]) * t)
}
