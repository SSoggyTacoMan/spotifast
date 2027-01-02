//! The RustiSpot mark, drawn to pixels at any size: a handwritten "R" whose
//! leg runs on into a sound wave, gold on a dark tile or dark on a gold one.
//!
//! `packaging/icons/rustispot.svg` is the same drawing, and so is the gold
//! `docs/assets/images/logo-light.svg`. Everything here is in their units, a
//! 256-unit square centred on 128.

type Point = (f32, f32);

/// One weight of the letter. A thin line vanishes in a small icon, so each
/// range of sizes has its own drawing with a heavier line and less detail.
struct Weight {
    /// Cubic curves, end to end: a start, then three points for each curve.
    strokes: &'static [&'static [Point]],
    width: f32,
    scale: f32,
    /// The point of the drawing that lands in the middle of the tile.
    centre: Point,
}

const FULL: Weight = Weight {
    strokes: &[
        &[(70.0, 72.0), (70.0, 114.0), (64.0, 154.0), (54.0, 190.0)],
        &[
            (44.0, 92.0),
            (54.0, 58.0),
            (138.0, 42.0),
            (140.0, 82.0),
            (141.0, 110.0),
            (104.0, 122.0),
            (78.0, 125.0),
            (104.0, 128.0),
            (108.0, 186.0),
            (131.0, 186.0),
            (150.0, 186.0),
            (149.0, 134.0),
            (165.0, 134.0),
            (179.0, 134.0),
            (178.0, 170.0),
            (191.0, 170.0),
            (202.0, 170.0),
            (203.0, 154.0),
            (211.0, 154.0),
            (214.67, 154.0),
            (218.33, 154.0),
            (222.0, 154.0),
        ],
    ],
    width: 18.5,
    scale: 0.8448,
    centre: (133.00, 124.21),
};

const MEDIUM: Weight = Weight {
    strokes: &[
        &[(70.0, 72.0), (70.0, 114.0), (64.0, 154.0), (54.0, 192.0)],
        &[
            (43.0, 94.0),
            (54.0, 56.0),
            (142.0, 40.0),
            (144.0, 82.0),
            (145.0, 112.0),
            (106.0, 123.0),
            (76.0, 126.0),
            (106.0, 130.0),
            (110.0, 188.0),
            (135.0, 188.0),
            (156.0, 188.0),
            (155.0, 138.0),
            (172.0, 138.0),
            (188.0, 138.0),
            (186.0, 164.0),
            (200.0, 164.0),
            (207.33, 164.0),
            (214.67, 164.0),
            (222.0, 164.0),
        ],
    ],
    width: 22.0,
    scale: 0.8657,
    centre: (132.50, 124.55),
};

/// The "R" stands upright and loses its hook here, so its bowl stays open.
const SMALL: Weight = Weight {
    strokes: &[
        &[(62.0, 62.0), (62.0, 106.0), (62.0, 150.0), (62.0, 194.0)],
        &[
            (62.0, 62.0),
            (76.0, 62.0),
            (90.0, 62.0),
            (104.0, 62.0),
            (150.0, 62.0),
            (150.0, 124.0),
            (104.0, 124.0),
            (91.33, 124.0),
            (78.67, 124.0),
            (66.0, 124.0),
            (100.0, 124.0),
            (108.0, 190.0),
            (138.0, 190.0),
            (166.0, 190.0),
            (160.0, 148.0),
            (184.0, 148.0),
            (194.0, 148.0),
            (204.0, 148.0),
            (214.0, 148.0),
        ],
    ],
    width: 25.0,
    scale: 0.9831,
    centre: (138.00, 128.00),
};

impl Weight {
    fn for_size(size: usize) -> &'static Self {
        match size {
            0..32 => &SMALL,
            32..128 => &MEDIUM,
            _ => &FULL,
        }
    }

    /// The letter's centre lines, in place on the tile.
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

    fn place(&self, (x, y): Point) -> Point {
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

/// Which way round the two colours go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tile {
    /// Gold on near-black: the app icon, and the logo on dark pages.
    Dark,
    /// Near-black on gold: the logo on light pages.
    Gold,
}

/// A tile from its edge inwards: how far in each layer starts, and its
/// colour at the top, the middle and the bottom. The first three are the
/// thin lit edge.
type Layers = [(f32, [[f32; 3]; 3]); 4];

const DARK_LAYERS: Layers = [
    (0.0, [[148.0; 3], [54.0; 3], [83.0; 3]]),
    (1.0, [[98.0; 3], [37.0; 3], [48.0; 3]]),
    (2.0, [[57.0; 3], [36.0; 3], [32.0; 3]]),
    (3.2, [[36.0; 3], [27.0; 3], [12.0, 12.0, 13.0]]),
];

const GOLD_LAYERS: Layers = [
    (
        0.0,
        [
            [255.0, 238.0, 197.0],
            [255.0, 203.0, 80.0],
            [224.0, 173.0, 54.0],
        ],
    ),
    (1.0, [[255.0, 223.0, 148.0], GOLD, GOLD_SHADE]),
    (2.0, [[255.0, 212.0, 110.0], GOLD, GOLD_SHADE]),
    (3.2, [[255.0, 205.0, 88.0], GOLD, GOLD_SHADE]),
];

const GOLD: [f32; 3] = [255.0, 197.0, 61.0];
/// The gold tile's lower edge.
const GOLD_SHADE: [f32; 3] = [230.0, 177.0, 55.0];
const INK: [f32; 3] = [20.0; 3];

/// The tile with the letter on it.
pub fn icon(size: usize, tile: Tile) -> Vec<u8> {
    let (layers, letter) = match tile {
        Tile::Dark => (&DARK_LAYERS, GOLD),
        Tile::Gold => (&GOLD_LAYERS, INK),
    };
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
        for (inset, [top, middle, bottom]) in *layers {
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
        colour = mix(colour, letter, covered(weight.depth(&lines, p), unit));
        *pixel = [
            colour[0].round() as u8,
            colour[1].round() as u8,
            colour[2].round() as u8,
            (coverage * 255.0).round() as u8,
        ];
    }
    rgba
}

/// The letter on its own, black on nothing, for the macOS menu bar. It fills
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
