use crate::sim::{CursorInstance, ShadowBlob, SpriteKind, Theme};

const SPRITE_SZ: usize = 56;

/// Classic Windows 7 arrow cursor polygon in normalized [0..1] sprite coords (tip at top-left).
const WIN_ARROW_OUTER: [(f32, f32); 7] = [
    (0.24, 0.06), // sharp tip
    (0.24, 0.80), // left vertical edge
    (0.42, 0.63), // inner left notch
    (0.56, 0.91), // tail outer right
    (0.67, 0.86), // tail outer bottom
    (0.53, 0.58), // inner right notch
    (0.76, 0.58), // right wing tip
];

/// Pre-baked cursor sprite (straight BGRA) for ultra-fast rotated blitting of 450+ cursors.
struct SpriteAtlas {
    normal: Vec<u8>,
    fang: Vec<u8>,
    cached_theme: Option<Theme>,
}

impl SpriteAtlas {
    fn new() -> Self {
        Self {
            normal: vec![0u8; SPRITE_SZ * SPRITE_SZ * 4],
            fang: vec![0u8; SPRITE_SZ * SPRITE_SZ * 4],
            cached_theme: None,
        }
    }

    fn ensure_theme(&mut self, theme: Theme) {
        if self.cached_theme == Some(theme) {
            return;
        }
        let (fill, border, fang_fill, fang_border) = match theme {
            Theme::CrimsonGlitch => (
                (244, 244, 248), // bone white
                (8, 8, 12),      // heavy obsidian ink
                (220, 20, 34),   // blood-crimson fangs & thorns
                (16, 2, 4),
            ),
            Theme::Win7White => (
                (252, 252, 255),
                (10, 12, 16),
                (252, 252, 255),
                (10, 12, 16),
            ),
            Theme::DarkInverted => (
                (14, 15, 20),    // jet black cursor
                (240, 244, 252), // crisp white razor outline
                (28, 30, 38),
                (255, 255, 255),
            ),
            Theme::MatrixGreen => (
                (22, 255, 110),  // phosphor matrix green
                (4, 22, 10),
                (120, 255, 160),
                (2, 18, 8),
            ),
        };
        bake_cursor_sprite(&mut self.normal, fill, border);
        bake_cursor_sprite(&mut self.fang, fang_fill, fang_border);
        self.cached_theme = Some(theme);
    }
}

/// Premultiplied BGRA framebuffer rendered straight into the Win32 DIB section.
pub struct FrameBuffer {
    pub width: usize,
    pub height: usize,
    pub pixels: Vec<u8>,
    atlas: SpriteAtlas,
}

impl FrameBuffer {
    pub fn new(width: usize, height: usize) -> Self {
        Self {
            width,
            height,
            pixels: vec![0u8; width * height * 4],
            atlas: SpriteAtlas::new(),
        }
    }

    pub fn resize_if_needed(&mut self, width: usize, height: usize) {
        if self.width != width || self.height != height {
            self.width = width;
            self.height = height;
            self.pixels.resize(width * height * 4, 0);
        }
    }

    pub fn render(
        &mut self,
        origin_x: i32,
        origin_y: i32,
        instances: &[CursorInstance],
        shadows: &[ShadowBlob],
        theme: Theme,
    ) {
        self.atlas.ensure_theme(theme);
        self.pixels.fill(0);

        // Pass 1: soft dark drop shadows (+ eerie underglow on Crimson Glitch / Matrix Green).
        let glow_rgb: Option<(u8, u8, u8)> = match theme {
            Theme::CrimsonGlitch => Some((155, 6, 14)),
            Theme::MatrixGreen => Some((0, 120, 42)),
            Theme::DarkInverted => Some((40, 44, 60)),
            Theme::Win7White => None,
        };
        for (idx, s) in shadows.iter().enumerate() {
            let tint = if idx == 0 { glow_rgb } else { None };
            self.draw_ellipse_shadow(
                s.pos.x - origin_x as f32,
                s.pos.y - origin_y as f32,
                s.rx,
                s.ry,
                s.alpha,
                tint,
            );
        }

        // Pass 2: 450+ crisp rotated Windows arrow cursors + glowing eyes.
        let eye_rgb = match theme {
            Theme::CrimsonGlitch => (255, 24, 34),
            Theme::Win7White => (220, 36, 36),
            Theme::DarkInverted => (210, 235, 255),
            Theme::MatrixGreen => (60, 255, 130),
        };

        for c in instances {
            let cx = c.pos.x - origin_x as f32;
            let cy = c.pos.y - origin_y as f32;
            match c.kind {
                SpriteKind::Normal => {
                    blit_sprite(
                        &mut self.pixels,
                        self.width,
                        self.height,
                        &self.atlas.normal,
                        cx,
                        cy,
                        c.size,
                        c.angle,
                        c.alpha,
                    );
                }
                SpriteKind::Fang => {
                    blit_sprite(
                        &mut self.pixels,
                        self.width,
                        self.height,
                        &self.atlas.fang,
                        cx,
                        cy,
                        c.size,
                        c.angle,
                        c.alpha,
                    );
                }
                SpriteKind::Eye => {
                    self.draw_glow_eye(cx, cy, c.size * 0.5, eye_rgb, c.alpha);
                }
            }
        }
    }

    fn draw_ellipse_shadow(
        &mut self,
        cx: f32,
        cy: f32,
        rx: f32,
        ry: f32,
        alpha: f32,
        tint: Option<(u8, u8, u8)>,
    ) {
        if rx <= 1.0 || ry <= 1.0 || alpha <= 0.01 {
            return;
        }
        let x0 = ((cx - rx).floor() as i32).max(0) as usize;
        let y0 = ((cy - ry).floor() as i32).max(0) as usize;
        let x1 = ((cx + rx).ceil() as i32).min(self.width as i32 - 1).max(0) as usize;
        let y1 = ((cy + ry).ceil() as i32).min(self.height as i32 - 1).max(0) as usize;
        if x0 > x1 || y0 > y1 {
            return;
        }
        let (tr, tg, tb) = match tint {
            Some((r, g, b)) => (r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0),
            None => (0.0, 0.0, 0.0),
        };
        let inv_rx = 1.0 / rx;
        let inv_ry = 1.0 / ry;
        for y in y0..=y1 {
            let dy = (y as f32 + 0.5 - cy) * inv_ry;
            let dy2 = dy * dy;
            for x in x0..=x1 {
                let dx = (x as f32 + 0.5 - cx) * inv_rx;
                let r2 = dx * dx + dy2;
                if r2 >= 1.0 {
                    continue;
                }
                let falloff = (1.0 - r2) * (1.0 - r2);
                let sa = (alpha * falloff).clamp(0.0, 1.0);
                let idx = (y * self.width + x) * 4;
                let inv = 1.0 - sa;
                let db = self.pixels[idx] as f32 / 255.0;
                let dg = self.pixels[idx + 1] as f32 / 255.0;
                let dr = self.pixels[idx + 2] as f32 / 255.0;
                let da = self.pixels[idx + 3] as f32 / 255.0;
                self.pixels[idx] = ((tb * sa + db * inv).min(1.0) * 255.0) as u8;
                self.pixels[idx + 1] = ((tg * sa + dg * inv).min(1.0) * 255.0) as u8;
                self.pixels[idx + 2] = ((tr * sa + dr * inv).min(1.0) * 255.0) as u8;
                self.pixels[idx + 3] = ((sa + da * inv).clamp(0.0, 1.0) * 255.0) as u8;
            }
        }
    }

    fn draw_glow_eye(&mut self, cx: f32, cy: f32, r: f32, rgb: (u8, u8, u8), alpha: f32) {
        let outer = r * 1.9;
        let x0 = ((cx - outer).floor() as i32).max(0) as usize;
        let y0 = ((cy - outer).floor() as i32).max(0) as usize;
        let x1 = ((cx + outer).ceil() as i32).min(self.width as i32 - 1).max(0) as usize;
        let y1 = ((cy + outer).ceil() as i32).min(self.height as i32 - 1).max(0) as usize;
        if x0 > x1 || y0 > y1 {
            return;
        }
        let sr = rgb.0 as f32 / 255.0;
        let sg = rgb.1 as f32 / 255.0;
        let sb = rgb.2 as f32 / 255.0;
        for y in y0..=y1 {
            let dy = y as f32 + 0.5 - cy;
            for x in x0..=x1 {
                let dx = x as f32 + 0.5 - cx;
                let d = (dx * dx + dy * dy).sqrt();
                if d >= outer {
                    continue;
                }
                let sa = if d <= r {
                    alpha
                } else {
                    let g = 1.0 - (d - r) / (outer - r);
                    alpha * g * g * 0.55
                };
                // Bright hot core in center of each eye.
                let core = if d < r * 0.45 { 0.7 } else { 0.0 };
                let idx = (y * self.width + x) * 4;
                let inv = 1.0 - sa;
                let db = self.pixels[idx] as f32 / 255.0;
                let dg = self.pixels[idx + 1] as f32 / 255.0;
                let dr = self.pixels[idx + 2] as f32 / 255.0;
                let da = self.pixels[idx + 3] as f32 / 255.0;
                self.pixels[idx] = (((sb + core).min(1.0) * sa + db * inv).min(1.0) * 255.0) as u8;
                self.pixels[idx + 1] = (((sg + core).min(1.0) * sa + dg * inv).min(1.0) * 255.0) as u8;
                self.pixels[idx + 2] = (((sr + core).min(1.0) * sa + dr * inv).min(1.0) * 255.0) as u8;
                self.pixels[idx + 3] = ((sa + da * inv).min(1.0) * 255.0) as u8;
            }
        }
    }

}

#[allow(clippy::too_many_arguments)]
fn blit_sprite(
    pixels: &mut [u8],
    width: usize,
    height: usize,
    sprite: &[u8],
    cx: f32,
    cy: f32,
    size: f32,
    angle: f32,
    alpha: f32,
) {
    if size <= 1.0 || alpha <= 0.01 {
        return;
    }
    let half = size * 0.5;
    let bound = half * 1.42;
    let x0 = ((cx - bound).floor() as i32).max(0) as usize;
    let y0 = ((cy - bound).floor() as i32).max(0) as usize;
    let x1 = ((cx + bound).ceil() as i32).min(width as i32 - 1).max(0) as usize;
    let y1 = ((cy + bound).ceil() as i32).min(height as i32 - 1).max(0) as usize;
    if x0 > x1 || y0 > y1 {
        return;
    }

    let cos_a = (-angle).cos();
    let sin_a = (-angle).sin();
    let inv_size = (SPRITE_SZ as f32) / size;
    let s_half = SPRITE_SZ as f32 * 0.5;
    let max_s = (SPRITE_SZ - 1) as i32;

    for y in y0..=y1 {
        let dy = y as f32 + 0.5 - cy;
        for x in x0..=x1 {
            let dx = x as f32 + 0.5 - cx;
            let u = (dx * cos_a - dy * sin_a) * inv_size + s_half;
            let v = (dx * sin_a + dy * cos_a) * inv_size + s_half;
            let iu = u as i32;
            let iv = v as i32;
            if iu < 0 || iv < 0 || iu > max_s || iv > max_s {
                continue;
            }
            let sidx = (iv as usize * SPRITE_SZ + iu as usize) * 4;
            let sa = (sprite[sidx + 3] as f32 / 255.0) * alpha;
            if sa <= 0.004 {
                continue;
            }
            let sb = sprite[sidx] as f32 / 255.0;
            let sg = sprite[sidx + 1] as f32 / 255.0;
            let sr = sprite[sidx + 2] as f32 / 255.0;

            let idx = (y * width + x) * 4;
            let inv = 1.0 - sa;
            let db = pixels[idx] as f32 / 255.0;
            let dg = pixels[idx + 1] as f32 / 255.0;
            let dr = pixels[idx + 2] as f32 / 255.0;
            let da = pixels[idx + 3] as f32 / 255.0;
            pixels[idx] = ((sb * sa + db * inv).min(1.0) * 255.0) as u8;
            pixels[idx + 1] = ((sg * sa + dg * inv).min(1.0) * 255.0) as u8;
            pixels[idx + 2] = ((sr * sa + dr * inv).min(1.0) * 255.0) as u8;
            pixels[idx + 3] = ((sa + da * inv).min(1.0) * 255.0) as u8;
        }
    }
}

fn bake_cursor_sprite(buf: &mut [u8], fill: (u8, u8, u8), border: (u8, u8, u8)) {
    buf.fill(0);
    // Inset inner polygon to leave a crisp heavy ink outline.
    let mut inner = [(0.0f32, 0.0f32); 7];
    let cx = 0.44f32;
    let cy = 0.50f32;
    for (i, (px, py)) in WIN_ARROW_OUTER.into_iter().enumerate() {
        inner[i] = (cx + (px - cx) * 0.72, cy + (py - cy) * 0.72);
    }

    // 4x4 supersampled rasterization into BGRA straight-alpha sprite.
    for y in 0..SPRITE_SZ {
        for x in 0..SPRITE_SZ {
            let mut outer_hits = 0u8;
            let mut inner_hits = 0u8;
            for sy in 0..4 {
                for sx in 0..4 {
                    let u = (x as f32 + (sx as f32 + 0.5) * 0.25) / SPRITE_SZ as f32;
                    let v = (y as f32 + (sy as f32 + 0.5) * 0.25) / SPRITE_SZ as f32;
                    if point_in_poly(u, v, &WIN_ARROW_OUTER) {
                        outer_hits += 1;
                    }
                    if point_in_poly(u, v, &inner) {
                        inner_hits += 1;
                    }
                }
            }
            if outer_hits == 0 {
                continue;
            }
            let alpha = outer_hits as f32 / 16.0;
            let f_mix = inner_hits as f32 / outer_hits as f32;
            // Subtle vertical shading inside the arrow body for depth.
            let shade = 1.0 - (y as f32 / SPRITE_SZ as f32) * 0.14;
            let r = (border.0 as f32 * (1.0 - f_mix) + fill.0 as f32 * shade * f_mix).clamp(0.0, 255.0);
            let g = (border.1 as f32 * (1.0 - f_mix) + fill.1 as f32 * shade * f_mix).clamp(0.0, 255.0);
            let b = (border.2 as f32 * (1.0 - f_mix) + fill.2 as f32 * shade * f_mix).clamp(0.0, 255.0);
            let idx = (y * SPRITE_SZ + x) * 4;
            buf[idx] = b as u8;
            buf[idx + 1] = g as u8;
            buf[idx + 2] = r as u8;
            buf[idx + 3] = (alpha * 255.0) as u8;
        }
    }
}

fn point_in_poly(x: f32, y: f32, poly: &[(f32, f32); 7]) -> bool {
    let mut inside = false;
    let mut j = poly.len() - 1;
    for i in 0..poly.len() {
        let (xi, yi) = poly[i];
        let (xj, yj) = poly[j];
        let intersect = ((yi > y) != (yj > y))
            && (x < (xj - xi) * (y - yi) / ((yj - yi) + 1e-6) + xi);
        if intersect {
            inside = !inside;
        }
        j = i;
    }
    inside
}
