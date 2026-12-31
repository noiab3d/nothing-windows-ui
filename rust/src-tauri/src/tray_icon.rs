mod numerals;

use super::{dot, DIGITS, RED};

type Color = [u8; 4];
const SHAPES: &[u8; 4 * 4096] = include_bytes!("shapes.a8");
const BUDS: &[u8; 4096] = include_bytes!("cmf_buds.a8");

const FONTS: [&str; 8] = [
    "classic",
    "grid",
    "inter",
    "mosaic",
    "wide",
    "community",
    "wire",
    "soft",
];
const METERS: [&str; 6] = ["none", "underline", "dual", "ring", "glyph", "arc"];
const EXTRAS: [&str; 6] = [
    "dot_battery",
    "battery_numeric",
    "dual_bars",
    "ring",
    "glyph",
    "arc",
];

pub const DEFAULT: &str = "ring";

/// Keep the user's saved two-battery choice when connecting headphones.
pub fn effective(key: Option<&str>, single: bool) -> &str {
    let key = key.filter(|s| index(s).is_some()).unwrap_or(DEFAULT);
    if !single {
        return key;
    }
    match key {
        "dual_bars" => DEFAULT,
        "buds_dual" => "buds_underline",
        _ if key.ends_with("_dual") => key.trim_end_matches("_dual"),
        _ => key,
    }
}

// Positions follow the 59 combinations on the Figma review board.
pub fn index(key: &str) -> Option<usize> {
    if let Some(i) = EXTRAS.iter().position(|&s| s == key) {
        return Some(53 + i);
    }
    let (face, meter) = match key.split_once('_') {
        Some((_, "none")) => return None,
        Some(pair) => pair,
        None => (key, "none"),
    };
    let m = METERS.iter().position(|&s| s == meter)?;
    if face == "buds" {
        return m.checked_sub(1);
    }
    let font = FONTS.iter().position(|&s| s == face)?;
    Some(5 + 6 * font + m)
}

// Each row of the Figma export contains the outline, disc, dot, exclamation,
// bolt and check. The second row is the smaller ring/Glyph badge.
const BADGE_SIZE: usize = 22;
const BADGES: &[u8; 12 * BADGE_SIZE * BADGE_SIZE] = include_bytes!("status.a8");

#[derive(Clone, Copy, PartialEq)]
enum Badge {
    Low,
    Critical,
    Charging,
    Docked,
}

impl Badge {
    fn for_level(level: u8, charging: bool) -> Option<Self> {
        // The battery protocol exposes charge and level, with no separate dock flag.
        match (charging, level) {
            (true, 100) => Some(Self::Docked),
            (true, _) => Some(Self::Charging),
            (false, 0..=5) => Some(Self::Critical),
            (false, 6..=15) => Some(Self::Low),
            _ => None,
        }
    }
}

struct Canvas {
    scale: f32,
    pixels: Vec<u8>,
    ink: Color,
    active: Color,
    dim: Color,
    light: bool,
}

fn opacity(mut color: Color, a: f32) -> Color {
    color[3] = (a * 255.).round() as u8;
    color
}

fn filled(level: u8, count: usize) -> usize {
    ((level as usize * count + 50) / 100).max(usize::from(level > 0))
}

impl Canvas {
    // Coordinates are in logical pixels on the 16 x 16 design grid.
    fn circle(&mut self, x: f32, y: f32, r: f32, c: Color) {
        let (x, y) = self.position(x, y);
        dot(&mut self.pixels, x, y, self.scale * r, c);
    }

    // Anchor the complete drawing to the bottom-left of the 64 px buffer.
    fn position(&self, x: f32, y: f32) -> (f32, f32) {
        (x * self.scale, (64. - 16. * self.scale) + y * self.scale)
    }
    // Track and fill have independent corner radii. A short fill becomes an
    // ellipse, so a small nonzero reading still has a visible end cap.
    fn rounded_rect(&mut self, x: f32, y: f32, w: f32, h: f32, radius: f32, color: Color) {
        if w <= 0. || h <= 0. {
            return;
        }
        let (left, top) = self.position(x, y);
        let (right, bottom) = self.position(x + w, y + h);
        let rx = radius.min(w * 0.5) * self.scale;
        let ry = radius.min(h * 0.5) * self.scale;
        for row in top.floor() as usize..(bottom.ceil() as usize).min(64) {
            for col in left.floor() as usize..(right.ceil() as usize).min(64) {
                let mut hits = 0;
                for sy in [0.125, 0.375, 0.625, 0.875] {
                    let py = row as f32 + sy;
                    let dy = (top + ry - py).max(py - bottom + ry).max(0.) / ry;
                    for sx in [0.125, 0.375, 0.625, 0.875] {
                        let px = col as f32 + sx;
                        let dx = (left + rx - px).max(px - right + rx).max(0.) / rx;
                        if dx * dx + dy * dy <= 1. {
                            hits += 1;
                        }
                    }
                }
                let alpha = (hits * u32::from(color[3]) + 8) / 16;
                self.blend(col, row, color, alpha as u8);
            }
        }
    }

    fn blend(&mut self, x: usize, y: usize, color: Color, alpha: u8) {
        if alpha == 0 {
            return;
        }
        let p = (y * 64 + x) * 4;
        let pixel = &mut self.pixels[p..p + 4];
        let front = u32::from(alpha) * 255;
        let back = u32::from(pixel[3]) * (255 - u32::from(alpha));
        let total = front + back;
        for channel in 0..3 {
            pixel[channel] =
                ((u32::from(color[channel]) * front + u32::from(pixel[channel]) * back + total / 2)
                    / total) as u8;
        }
        pixel[3] = ((total + 127) / 255) as u8;
    }

    fn mask(
        &mut self,
        data: &[u8],
        stride: usize,
        (cx, cy): (f32, f32),
        (width, height): (f32, f32),
        color: Color,
    ) {
        let rows = data.len() / stride;
        let (left, top) = self.position(cx - width * 0.5, cy - height * 0.5);
        let w = width * self.scale;
        let h = height * self.scale;
        // Keep fractional bearings. Sampling the footprint of each output
        // pixel prevents thin strokes from disappearing between pixel centres.
        let right = ((left + w).ceil() as usize).min(64);
        let bottom = ((top + h).ceil() as usize).min(64);
        for y in top.floor() as usize..bottom {
            for x in left.floor() as usize..right {
                let mut coverage = 0u32;
                for dy in [0.125, 0.375, 0.625, 0.875] {
                    let v = (y as f32 + dy - top) / h;
                    if !(0.0..1.0).contains(&v) {
                        continue;
                    }
                    let row = (v * rows as f32) as usize;
                    for dx in [0.125, 0.375, 0.625, 0.875] {
                        let u = (x as f32 + dx - left) / w;
                        if (0.0..1.0).contains(&u) {
                            coverage +=
                                u32::from(data[row * stride + (u * stride as f32) as usize]);
                        }
                    }
                }
                let p = (64 * y + x) * 4;
                let alpha = ((coverage + 8) / 16) as u8;
                if alpha > self.pixels[p + 3] {
                    self.pixels[p..p + 3].copy_from_slice(&color[..3]);
                    self.pixels[p + 3] = alpha;
                }
            }
        }
    }

    fn artwork(&mut self, data: &[u8]) {
        if self.scale == 4. {
            for (p, &alpha) in self.pixels.chunks_exact_mut(4).zip(data) {
                if alpha > 0 {
                    p.copy_from_slice(&[self.ink[0], self.ink[1], self.ink[2], alpha]);
                }
            }
        } else {
            self.mask(data, 64, (8., 8.), (16., 16.), self.ink);
        }
    }

    fn shape(&mut self, id: usize) {
        self.artwork(&SHAPES[id * 4096..(id + 1) * 4096]);
    }

    fn dot_battery(&mut self, level: u8) {
        self.shape(0);
        // Continue the dotted shell's grid. Empty columns are transparent.
        for col in 0..filled(level, 6) {
            for row in 0..4 {
                self.circle(
                    2.75 + 1.75 * col as f32,
                    5.3 + 1.8 * row as f32,
                    0.73,
                    self.active,
                );
            }
        }
    }

    fn battery_number(&mut self, level: u8) {
        self.shape(1);
        // The terminal is outside the readout. Leave one column between digits
        // and use the extra width for single digits, which always have a badge.
        const HEIGHT: f32 = 1.32;
        const WIDTH: f32 = 1.34;
        const CENTER: f32 = 7.1;
        let (width, digits): (f32, &[(u8, f32)]) = match level {
            0..=9 => (1.65, &[(level, CENTER)]),
            10..=99 => (
                WIDTH,
                &[(level / 10, CENTER - 2. * WIDTH), (level % 10, CENTER + 2. * WIDTH)],
            ),
            // Align the slim 1 and both zeros to the grid at full size.
            // The badge shrinks the body, so pull the last zero off the rim.
            _ if self.scale < 4. => (1., &[(1, 3.25), (0, 6.25), (0, 10.25)]),
            _ => (1., &[(1, 3.5), (0, 6.5), (0, 10.5)]),
        };
        for &(digit, cx) in digits {
            let rows = if level == 100 && digit == 1 {
                ["010"; 5]
            } else {
                DIGITS[digit as usize]
            };
            for (row, bits) in rows.iter().enumerate() {
                let y = 8. + (row as f32 - 2.5) * HEIGHT;
                for (col, bit) in bits.bytes().enumerate() {
                    if bit == b'1' {
                        let x = cx + (col as f32 - 1.5) * width;
                        self.rounded_rect(x, y, width, HEIGHT, 0.35, self.active);
                    }
                }
            }
        }
    }

    fn ring(&mut self, level: u8, density: usize, weight: f32, badge: bool) {
        let skip = badge && density != 16;
        let count = density - usize::from(skip);
        let alpha = (weight + if self.light { 0. } else { 0.06 }).min(1.);
        let (offset, radius, size) = match density {
            12 => (15., 7.22, 0.755),
            16 => (0., 6.96, 0.97),
            _ => (0., 7., 0.9),
        };
        for i in 0..count {
            let slot = i + usize::from(skip && i > 0);
            let a = (offset + 360. * slot as f32 / density as f32).to_radians();
            let c = if i < filled(level, count) {
                opacity(self.active, alpha)
            } else {
                opacity(self.ink, alpha * 0.24)
            };
            self.circle(8. + radius * a.sin(), 8. - radius * a.cos(), size, c);
        }
    }
    fn glyph(&mut self, level: u8, solo: bool) {
        // The standalone mark wraps further around the centre than the
        // segments framing a number or the Buds silhouette.
        let (radius, stroke, half_angle, track) = if solo {
            (6., 1.75, 29_f32, opacity(self.active, 0.22))
        } else {
            (7.22, 1.34, 22_f32, self.dim)
        };
        let (sin, cos) = half_angle.to_radians().sin_cos();
        let (cx, cy) = self.position(8., 8.);
        let r = radius * self.scale;
        let half_width = stroke * self.scale * 0.5;
        let lit = filled(level, 4);
        for y in 0..64 {
            for x in 0..64 {
                let dx = x as f32 + 0.5 - cx;
                let dy = y as f32 + 0.5 - cy;
                // Fold each quarter onto the nearest of the four strokes.
                let (segment, along, across) = if dx.abs() > dy.abs() {
                    (if dx > 0. { 1 } else { 3 }, dx.abs(), dy.abs())
                } else {
                    (if dy > 0. { 2 } else { 0 }, dy.abs(), dx.abs())
                };
                let distance = if across * cos <= along * sin {
                    (along.hypot(across) - r).abs()
                } else {
                    // Past the arc, measure from its rounded end.
                    (along - r * cos).hypot(across - r * sin)
                };
                let color = if segment < lit { self.active } else { track };
                let coverage = (half_width + 0.5 - distance).clamp(0., 1.);
                self.blend(x, y, color, (coverage * color[3] as f32).round() as u8);
            }
        }
        if solo {
            self.circle(8., 8., 0.875, self.active);
        }
    }

    fn arc(&mut self, level: u8, solo: bool) {
        let (radius, cy, end_angle, size) = if solo {
            (6.7, 4.65, 90., 1.13)
        } else {
            (8.05, 6.59, 52.75, 0.93)
        };
        let lit = filled(level, 7);
        let track = opacity(self.ink, 0.20);
        for i in 0..7 {
            let angle = ((i as f32 - 3.) * end_angle / 3.).to_radians();
            let color = if i < lit { self.active } else { track };
            self.circle(
                8. + radius * angle.sin(),
                cy + radius * angle.cos(),
                size,
                color,
            );
        }
    }

    fn underline(&mut self, x: f32, width: f32, level: u8, buds: bool) {
        let (y, height) = if buds { (13.25, 1.85) } else { (13., 2.) };
        let radius = height * 0.5;
        self.rounded_rect(x, y, width, height, radius, opacity(self.ink, 0.23));
        if level > 0 {
            let fill = (width * level as f32 / 100.).max(1.);
            self.rounded_rect(x, y, fill, height, radius, self.active);
        }
    }

    fn dual_bars(&mut self, left: u8, right: u8) {
        for (x, value) in [(2., left), (9., right)] {
            let height = 14. * value as f32 / 100.;
            self.rounded_rect(x, 1., 5., 14., 2., opacity(self.ink, 0.23));
            self.rounded_rect(x, 15. - height, 5., height, 2., self.active);
        }
    }

    fn badge(&mut self, badge: Badge, compact: bool, accent: Color) {
        let sign = match badge {
            Badge::Low => 2,
            Badge::Critical => 3,
            Badge::Charging => 4,
            Badge::Docked => 5,
        };
        let contrast = if self.light {
            [245, 245, 245, 255]
        } else {
            [20, 20, 20, 255]
        };
        let area = BADGE_SIZE * BADGE_SIZE;
        let start = if compact { 6 * area } else { 0 };
        for (layer, color) in [(0, self.ink), (1, accent), (sign, contrast)] {
            let offset = start + layer * area;
            for (i, &coverage) in BADGES[offset..offset + area].iter().enumerate() {
                if coverage == 0 {
                    continue;
                }
                let x = 64 - BADGE_SIZE + i % BADGE_SIZE;
                let y = i / BADGE_SIZE;
                self.blend(x, y, color, coverage);
            }
        }
    }
}

/// Area-average the 64 px artwork in premultiplied space. In a common integer
/// grid, each output pixel spans 64 units and each source pixel spans `size`
/// units per axis. Fractional edges at 125% and 150% keep their coverage.
pub fn resolve(pixels: &[u8], size: usize) -> Vec<u8> {
    const SRC: usize = 64;
    const AREA: u32 = (SRC * SRC) as u32;
    debug_assert_eq!(pixels.len(), SRC * SRC * 4);
    debug_assert!((1..=SRC).contains(&size));
    let mut icon = vec![0; size * size * 4];
    for (i, out) in icon.chunks_exact_mut(4).enumerate() {
        let x = i % size * SRC;
        let y = i / size * SRC;
        let mut rgb = [0u32; 3];
        let mut alpha = 0u32;
        for row in y / size..(y + SRC).div_ceil(size) {
            let height = (y + SRC).min((row + 1) * size) - y.max(row * size);
            for col in x / size..(x + SRC).div_ceil(size) {
                let width = (x + SRC).min((col + 1) * size) - x.max(col * size);
                let offset = (row * SRC + col) * 4;
                let p = &pixels[offset..offset + 4];
                let a = u32::from(p[3]) * (width * height) as u32;
                alpha += a;
                for c in 0..3 {
                    rgb[c] += a * u32::from(p[c]);
                }
            }
        }
        if alpha > 0 {
            for c in 0..3 {
                out[c] = ((rgb[c] + alpha / 2) / alpha) as u8;
            }
            out[3] = ((alpha + AREA / 2) / AREA) as u8;
        }
    }
    icon
}

pub fn render(id: usize, left: Option<u8>, right: Option<u8>, charging: bool, light: bool) -> Vec<u8> {
    let level = left.into_iter().chain(right).min().unwrap_or(0);
    let (left, right) = (left.unwrap_or(0), right.unwrap_or(0));
    let badge = Badge::for_level(level, charging);
    let warning = matches!(badge, Some(Badge::Low | Badge::Critical));
    let accent = if light { RED } else { [255, 69, 77, 255] };
    let meter = match id {
        0..=4 => id + 1,
        5..=52 => (id - 5) % 6,
        56..=58 => id - 53,
        _ => 0,
    };
    // A ring or Glyph surrounding a central symbol has room in its upper-right gap.
    let compact = id < 53 && matches!(meter, 3 | 4);
    let v = if light { 20 } else { 245 };
    let ink = [v, v, v, 255];
    let mut canvas = Canvas {
        scale: if badge.is_some() && !compact {
            3.2
        } else {
            4.0
        },
        pixels: vec![0; 64 * 64 * 4],
        ink,
        active: if warning { accent } else { ink },
        dim: opacity(ink, 0.24),
        light,
    };
    let (density, weight) = match id {
        0..=4 => {
            match id {
                0 | 1 => canvas.shape(2),
                4 => canvas.shape(3),
                _ => canvas.artwork(BUDS),
            }
            (12, 0.94)
        }
        5..=52 => {
            let font = (id - 5) / 6;
            numerals::draw(&mut canvas, font, level, meter);
            match font {
                0 | 1 | 7 => (8, 0.66),
                3 => (8, 0.84),
                5 => (12, 0.84),
                _ => (12, 0.94),
            }
        }
        53 => {
            canvas.dot_battery(level);
            (0, 0.)
        }
        54 => {
            canvas.battery_number(level);
            (0, 0.)
        }
        55 => {
            canvas.dual_bars(left, right);
            (0, 0.)
        }
        _ => (16, 1.),
    };
    match meter {
        1 => canvas.underline(1., 14., level, id == 0),
        2 => {
            canvas.underline(0., 7., left, false);
            canvas.underline(9., 7., right, false);
        }
        3 => canvas.ring(level, density, weight, badge.is_some()),
        4 => canvas.glyph(level, id == 57),
        5 => canvas.arc(level, id == 58),
        _ => {}
    }
    if let Some(status) = badge {
        canvas.badge(status, compact, accent)
    }
    canvas.pixels
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picker_styles_are_unique_and_single_battery_fallbacks_are_valid() {
        let mut keys = EXTRAS.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        for face in FONTS.into_iter().chain(["buds"]) {
            if face != "buds" {
                keys.push(face.to_string());
            }
            for meter in &METERS[1..] {
                keys.push(format!("{face}_{meter}"));
            }
        }
        let mut all = std::collections::HashSet::new();
        let mut single = std::collections::HashSet::new();
        for key in &keys {
            assert_eq!(effective(Some(key), false), key);
            let id = index(key).unwrap();
            assert!(id < 59 && all.insert(id));
            let safe = effective(Some(key), true);
            assert!(!safe.contains("dual"));
            single.insert(index(safe).unwrap());
        }
        assert_eq!((all.len(), single.len()), (59, 49));
        for key in [None, Some(""), Some("unknown"), Some("classic_none")] {
            assert_eq!(effective(key, false), "ring");
        }
        assert_eq!(effective(Some("classic"), false), "classic");
        assert_eq!(effective(Some("buds_dual"), true), "buds_underline");
        assert_eq!(effective(Some("dual_bars"), true), "ring");
    }

    #[test]
    fn resolving_preserves_coverage_and_ignores_transparent_rgb() {
        let mut samples = vec![0; 64 * 64 * 4];
        for y in 0..4 {
            for x in 0..4 {
                let p = 4 * ((y + 60) * 64 + x + 60);
                let color = if x < 2 { RED } else { [255, 255, 255, 0] };
                samples[p..p + 4].copy_from_slice(&color);
            }
        }
        let icon = resolve(&samples, 16);
        assert_eq!(icon.len(), 16 * 16 * 4);
        assert!(icon[..1020].iter().all(|&v| v == 0));
        assert_eq!(&icon[1020..], &[RED[0], RED[1], RED[2], 128]);
    }

    #[test]
    fn fractional_edges_keep_their_coverage_at_higher_dpi() {
        let mut samples = [255, 255, 255, 0].repeat(64 * 64);
        for row in samples.chunks_exact_mut(64 * 4) {
            row[..4].copy_from_slice(&RED);
        }
        for (size, alpha) in [(16, 64), (20, 80), (24, 96), (32, 128)] {
            let icon = resolve(&samples, size);
            assert_eq!(icon.len(), size * size * 4);
            for row in icon.chunks_exact(size * 4) {
                assert_eq!(&row[..4], &[RED[0], RED[1], RED[2], alpha]);
                assert!(row[4..].iter().all(|&v| v == 0));
            }
        }
    }

    #[test]
    fn numeric_battery_distinguishes_every_level_at_tray_size() {
        let id = index("battery_numeric").unwrap();
        for size in [16, 20, 24] {
            for charging in [false, true] {
                let mut seen = std::collections::HashSet::new();
                for level in 0..=100 {
                    let icon = resolve(&render(id, Some(level), Some(100), charging, true), size);
                    assert!(seen.insert(icon), "duplicate {level} at {size}px, charging={charging}");
                }
            }
        }
    }

    #[test]
    fn empty_dot_battery_has_no_fill_and_nonzero_level_lights_one_column() {
        let id = index("dot_battery").unwrap();
        let empty = render(id, Some(0), Some(100), false, true);
        let low = render(id, Some(1), Some(100), false, true);
        // The badge reduces the artwork to 80% and anchors it bottom-left.
        let alpha = |pixels: &[u8], x: usize| pixels[(30 * 64 + x) * 4 + 3];
        assert_eq!(alpha(&empty, 9), 0);
        assert_eq!(alpha(&low, 9), 255);
        assert_eq!(alpha(&low, 14), 0);
    }
}
