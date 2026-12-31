//! Tray percentage typography. Rasterize reusable alpha masks into the same
//! coordinate system as the progress indicators and status badges.
use super::Canvas;

const CLASSIC: usize = 0;
const INTER: usize = 2;
const MOSAIC: usize = 3;
const WIRE: usize = 6;
const SOFT_DOTS: usize = 7;
const FACES: usize = super::FONTS.len();
const STANDARD: usize = 32 * 40;
const COMPACT: usize = 24 * 32;

// The alpha atlas has one regular and one small-size cut for each face.
// Each strip holds 0..9 followed by a double-width "100". The final mask
// is the bold Inter "100" used above the arc.
const STRIP: usize = 12;
const REGULAR_BYTES: usize = FACES * STRIP * STANDARD;
const ARC_FULL: usize = REGULAR_BYTES + FACES * STRIP * COMPACT;
const ATLAS: &[u8; ARC_FULL + 2 * STANDARD] = include_bytes!("../digits.a8");

#[derive(Clone, Copy)]
struct Metrics {
    width: f32,
    height: f32,
    advance: f32,
    center_y: f32,
    full_width: f32,
    full_height: f32,
}

const fn metrics(
    width: f32,
    height: f32,
    advance: f32,
    center_y: f32,
    full_width: f32,
    full_height: f32,
) -> Metrics {
    Metrics {
        width,
        height,
        advance,
        center_y,
        full_width,
        full_height,
    }
}

// Each face has four layouts in design order: plain, underline (both
// types), compact (ring and Glyph), and dot arc. All units are 16 px grid units.
// Each entry gives digit width, height, centre-to-centre advance and vertical
// centre, followed by the width and height of the dedicated "100" drawing.
const LAYOUTS: [[Metrics; 4]; 8] = [
    [
        // Classic. Allow for the soft outer edge of the round dots in the atlas.
        metrics(6.70, 11.18, 9.00, 7.75, 15.40, 10.30),
        metrics(6.70, 11.18, 9.00, 6.33, 15.40, 10.30),
        metrics(4.25, 6.75, 5.40, 8.00, 9.50, 6.10),
        metrics(5.27, 8.88, 7.21, 5.15, 13.27, 8.88),
    ],
    [
        // Dot Grid. Keep the four-column cut aligned to the 16 px grid.
        metrics(6.55, 11.50, 8.00, 8.00, 14.75, 10.90),
        metrics(6.35, 10.65, 7.85, 6.25, 14.25, 10.40),
        metrics(4.00, 7.00, 6.00, 7.50, 9.96, 5.96),
        metrics(5.40, 8.70, 6.60, 5.00, 12.75, 8.40),
    ],
    [
        // Inter
        metrics(6.35, 9.15, 7.10, 8.10, 14.30, 6.91),
        metrics(5.80, 8.32, 6.40, 7.00, 13.46, 6.51),
        metrics(5.08, 6.80, 5.00, 8.73, 10.00, 6.00),
        metrics(6.20, 8.30, 6.70, 4.73, 13.05, 5.90),
    ],
    [
        // Mosaic / Square
        metrics(6.825, 12.00, 8.175, 8.00, 15.00, 11.00),
        metrics(6.45, 11.00, 7.85, 6.35, 14.5, 10.00),
        metrics(4.20, 6.75, 5.30, 8.00, 9.50, 6.20),
        metrics(5.5, 8.9, 6.8, 5.15, 12.5, 8.5),
    ],
    [
        // Wide / Squareline
        metrics(6.825, 9.00, 8.175, 8.00, 15.00, 8.5),
        metrics(6.825, 9.00, 8.175, 6.5, 15.00, 8.5),
        metrics(4.75, 6.7, 5.65, 8.00, 10.4, 6.00),
        metrics(6.15, 7.8, 7.45, 5.15, 13.6, 7.5),
    ],
    [
        // Segmented / Prism
        metrics(6.825, 12.00, 8.175, 8.00, 15.00, 11.00),
        metrics(6.45, 11.00, 7.85, 6.35, 14.5, 10.00),
        metrics(4.75, 8.4, 5.65, 8.00, 10.4, 6.7),
        metrics(5.5, 8.9, 6.8, 5.15, 12.5, 8.5),
    ],
    [
        // Wire
        metrics(7.29, 11.22, 8.07, 8.00, 15.56, 11.00),
        metrics(7.25, 11.15, 8.01, 6.33, 15.56, 11.00),
        // Leave a fraction of a pixel between neighbouring Wire strokes.
        metrics(4.85, 8.04, 5.15, 8.00, 10.00, 6.00),
        metrics(5.77, 8.88, 6.39, 5.15, 12.56, 8.88),
    ],
    [
        // Soft Dots
        metrics(7.08, 10.27, 8.58, 8.00, 14.85, 10.27),
        metrics(7.08, 10.27, 8.58, 6.33, 14.85, 10.27),
        metrics(4.45, 6.80, 5.35, 8.00, 9.50, 6.30),
        metrics(6.12, 8.88, 7.42, 5.15, 12.83, 8.88),
    ],
];

struct Glyph {
    alpha: &'static [u8],
    width: usize,
}

impl Glyph {
    fn get(face: usize, digit: usize, compact: bool, bold_arc: bool) -> Self {
        let full = digit == 10;
        let slot = face * STRIP + digit;
        let (offset, width, height) = if bold_arc && full {
            (ARC_FULL, 32, 40)
        } else if compact || bold_arc {
            (REGULAR_BYTES + slot * COMPACT, 24, 32)
        } else {
            (slot * STANDARD, 32, 40)
        };
        let width = if full { width * 2 } else { width };
        Self {
            alpha: &ATLAS[offset..offset + width * height],
            width,
        }
    }

    fn draw(&self, canvas: &mut Canvas, cx: f32, cy: f32, width: f32, height: f32) {
        canvas.mask(
            self.alpha,
            self.width,
            (cx, cy),
            (width, height),
            canvas.active,
        );
    }
}

pub(super) fn draw(canvas: &mut Canvas, face: usize, level: u8, meter: usize) {
    let layout = match meter {
        1 | 2 => 1,
        3 | 4 => 2,
        5 => 3,
        _ => 0,
    };
    let compact = layout == 2;
    // The regular Soft Dots masks retain the curved edges at small sizes.
    let compact_mask = compact && face != SOFT_DOTS;
    let bold_arc = face == INTER && layout == 3;
    let m = LAYOUTS[face][layout];
    if level >= 100 {
        let (cx, cy) = if compact {
            (8., 8.)
        } else {
            // The arc uses a cropped and re-centred number strip.
            let bearing = if layout == 3 {
                0.
            } else {
                [0., 0., -0.29, 0., 0., 0., 0., 0.41][face]
            };
            let offset = if face == INTER && canvas.scale < 4. {
                [-0.25, -0.48, 0., 0.85][layout]
            } else if face == INTER {
                [0.05, -0.24, 0., 0.16][layout]
            } else {
                0.
            };
            (8. + bearing * m.full_width / 15., m.center_y + offset)
        };
        Glyph::get(face, 10, compact_mask, bold_arc).draw(canvas, cx, cy, m.full_width, m.full_height);
        return;
    }

    let single = level < 10;
    let mut width = m.width;
    let mut height = m.height;
    let mut cy = m.center_y;
    // These masks include their own side bearings and a centred one.
    let fixed_cell = (3..=5).contains(&face);
    if single && compact {
        // Keep the larger single digits clear of the ring and status badge.
        (width, height, cy) = match face {
            CLASSIC => (5.1, 8.2, 8.),
            MOSAIC => (4.9, 7.9, 8.),
            SOFT_DOTS => (5.9, 8., 8.),
            WIRE => (7., 9., 8.),
            1 => (5.35, 8.4, 8.), // Dot Grid
            _ => (width, height, cy),
        };
    } else if single && face != INTER && !fixed_cell {
        width *= [1., 1., 1.04, 1.01, 1.18, 1.14, 1.24, 1.05][face];
    }
    // Figma uses Inter Medium above a bar, and Bold for the arc and circle.
    // Compensate for its left side bearing and fractional text baseline.
    let mut center_x = 8.;
    let mut advance = m.advance;
    if face == INTER {
        let reduced = canvas.scale < 4.;
        if single {
            center_x = [7.65, 7.5, if level == 0 { 7.7 } else { 8.45 }, 7.5][layout];
            width = [6.42, 5.7, 5.85, 6.4][layout];
            height = [9.45, 8.3, 8., 8.7][layout];
            cy = [8.45, 7.15, 8.13, 5.4][layout];
        } else {
            (center_x, cy) = match (layout, reduced) {
                (0, false) => (7.84, m.center_y),
                (0, true) => (7.9, 8.47),
                (1, false) => (7.67, m.center_y),
                (1, true) => (7.66, 7.15),
                (2, _) => (8.50, m.center_y),
                (3, true) => (8., 5.55),
                _ => (8., m.center_y),
            };
            if !compact && level / 10 == 1 {
                // A leading one has a narrower advance and a larger side bearing.
                center_x -= if layout == 0 { 0.95 } else { 0.6 };
                advance -= 0.5;
            }
        }
    }
    let digits = [level / 10, level % 10];
    for (i, &digit) in digits.iter().enumerate().skip(usize::from(single)) {
        let mut cx = if single {
            center_x
        } else {
            center_x + (i as f32 - 0.5) * advance
        };
        let mut draw_width = width;
        if face == INTER {
            // The atlas stores cropped ink. Restore proportional widths and
            // snap the wider compact glyphs to their individual pixel origins.
            draw_width *= match digit {
                0 => 1.04,
                1 => 0.58,
                2 | 5 => 0.94,
                4 => 1.05,
                _ => 1.,
            };
            if compact && !single {
                // Keep adjacent round stems from sharing a column at 16 px.
                if i == 0 {
                    cx -= match digit {
                        1 => 1.,
                        4 => 0.85,
                        _ => 0.1,
                    };
                } else if digit == 2 {
                    cx -= 0.15;
                } else if digit == 0 {
                    cx -= 0.1;
                }
                draw_width = draw_width.min(5.0);
            } else if !single {
                cx += match digit {
                    0 => -0.18,
                    1 if i == 1 => -0.4,
                    4 => 0.14,
                    5 => 0.10,
                    _ => 0.,
                };
            }
        } else if digit == 1 && !fixed_cell {
            if compact && !single {
                draw_width -= if matches!(face, CLASSIC | SOFT_DOTS) { 1.2 } else { 1. };
                cx += if i == 0 { 0.5 } else { -0.5 };
            } else {
                draw_width *= [1., 0.60, 0.58, 1., 1., 0.35, 0.63, 0.64][face];
                if face == WIRE && !single {
                    cx -= (width - draw_width) / 2.;
                }
            }
        }
        // Single digits use the larger original forms even inside a ring.
        let glyph = Glyph::get(
            face,
            digit as usize,
            compact_mask && (!single || face == INTER),
            bold_arc,
        );
        glyph.draw(canvas, cx, cy, draw_width, height);
    }
}
