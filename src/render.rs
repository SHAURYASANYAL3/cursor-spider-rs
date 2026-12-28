use crate::sim::{BloodStain, ClawGash, CursorInstance, CursorShard, GhostPulse, ShadowBlob, SilkLine, SpriteKind, Theme};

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

/// Pre-baked cursor sprite (straight BGRA) for ultra-fast rotated blitting of 614+ cursors.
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
                (22, 255, 110), // phosphor matrix green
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

/// Zero-copy premultiplied BGRA renderer that draws straight into the Win32 DIB memory.
pub struct Renderer {
    atlas: SpriteAtlas,
}

impl Renderer {
    pub fn new() -> Self {
        Self {
            atlas: SpriteAtlas::new(),
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn render_into(
        &mut self,
        pixels: &mut [u8],
        width: usize,
        height: usize,
        origin_x: i32,
        origin_y: i32,
        instances: &[CursorInstance],
        shadows: &[ShadowBlob],
        ghosts: &[GhostPulse],
        stains: &[BloodStain],
        shards: &[CursorShard],
        gashes: &[ClawGash],
        silk: Option<SilkLine>,
        chaos: bool,
        theme: Theme,
    ) {
        let active_theme = if chaos { Theme::CrimsonGlitch } else { theme };
        self.atlas.ensure_theme(active_theme);
        let used = width * height * 4;
        let buf = &mut pixels[..used];
        buf.fill(0);

        // Pass 0 (chaos mode only): blood stains + drip streaks underneath the spider.
        for st in stains {
            let sx = st.pos.x - origin_x as f32;
            let sy = st.pos.y - origin_y as f32;
            draw_ellipse_shadow(buf, width, height, sx, sy, st.radius, st.radius * 0.88, st.alpha, Some((135, 6, 14)));
            draw_ellipse_shadow(buf, width, height, sx + st.radius * 0.25, sy - st.radius * 0.35, st.radius * 0.45, st.radius * 0.42, st.alpha * 0.9, Some((185, 10, 20)));
            // Downward blood drip streak.
            draw_ellipse_shadow(buf, width, height, sx, sy + st.drip_len * 0.5, (st.radius * 0.18).max(2.5), st.drip_len * 0.55, st.alpha * 0.82, Some((115, 4, 10)));
        }

        // Pass 1: sprint afterimage ghosts + soft dark drop shadows.
        let glow_rgb: Option<(u8, u8, u8)> = match active_theme {
            Theme::CrimsonGlitch => Some((155, 6, 14)),
            Theme::MatrixGreen => Some((0, 120, 42)),
            Theme::DarkInverted => Some((40, 44, 60)),
            Theme::Win7White => None,
        };
        for g in ghosts {
            draw_ellipse_shadow(
                buf,
                width,
                height,
                g.pos.x - origin_x as f32,
                g.pos.y - origin_y as f32,
                g.radius,
                g.radius * 1.18,
                g.alpha,
                glow_rgb,
            );
        }
        for (idx, s) in shadows.iter().enumerate() {
            let tint = if idx == 0 { glow_rgb } else { None };
            draw_ellipse_shadow(
                buf,
                width,
                height,
                s.pos.x - origin_x as f32,
                s.pos.y - origin_y as f32,
                s.rx,
                s.ry,
                s.alpha,
                tint,
            );
        }

        // Pass 1.5: silk dragline connecting fangs to the cursor when stalking/grabbing.
        if let Some(line) = silk {
            let silk_rgb = match active_theme {
                Theme::CrimsonGlitch => (240, 48, 60),
                Theme::MatrixGreen => (60, 255, 130),
                Theme::DarkInverted => (220, 232, 255),
                Theme::Win7White => (245, 245, 252),
            };
            draw_silk_line(
                buf,
                width,
                height,
                line.a.x - origin_x as f32,
                line.a.y - origin_y as f32,
                line.b.x - origin_x as f32,
                line.b.y - origin_y as f32,
                silk_rgb,
                line.alpha,
            );
        }

        // Pass 2: 614 crisp rotated Windows arrow cursors + pulsing eyes.
        let eye_rgb = match active_theme {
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
                    blit_sprite_fp(
                        buf,
                        width,
                        height,
                        &self.atlas.normal,
                        cx,
                        cy,
                        c.size,
                        c.angle,
                        c.alpha,
                    );
                }
                SpriteKind::Fang => {
                    blit_sprite_fp(
                        buf,
                        width,
                        height,
                        &self.atlas.fang,
                        cx,
                        cy,
                        c.size,
                        c.angle,
                        c.alpha,
                    );
                }
                SpriteKind::Eye => {
                    let eye_r = if chaos { c.size * 0.68 } else { c.size * 0.5 };
                    draw_glow_eye(buf, width, height, cx, cy, eye_r, eye_rgb, c.alpha);
                }
            }
        }

        // Pass 3 (chaos mode): flying shattered cursor shards (mix of bone-white & blood-crimson).
        for sh in shards {
            let spr = if sh.is_blood { &self.atlas.fang } else { &self.atlas.normal };
            blit_sprite_fp(
                buf,
                width,
                height,
                spr,
                sh.pos.x - origin_x as f32,
                sh.pos.y - origin_y as f32,
                sh.size,
                sh.angle,
                sh.life.clamp(0.0, 1.0),
            );
        }

        // Pass 4 (chaos mode): triple crimson claw gashes tearing across the screen.
        for g in gashes {
            let hx = g.angle.cos() * g.len * 0.5;
            let hy = g.angle.sin() * g.len * 0.5;
            let gx = g.pos.x - origin_x as f32;
            let gy = g.pos.y - origin_y as f32;
            draw_silk_line(
                buf,
                width,
                height,
                gx - hx,
                gy - hy,
                gx + hx,
                gy + hy,
                (235, 18, 28),
                g.life.clamp(0.0, 1.0) * 0.92,
            );
            draw_silk_line(
                buf,
                width,
                height,
                gx - hx * 0.7,
                gy - hy * 0.7 + 1.5,
                gx + hx * 0.7,
                gy + hy * 0.7 + 1.5,
                (255, 210, 210),
                g.life.clamp(0.0, 1.0) * 0.65,
            );
        }

        // Pass 5 (chaos mode): subtle analog-horror horizontal glitch tear slices.
        if chaos && height > 64 {
            let tick = (origin_x.wrapping_mul(31) ^ origin_y.wrapping_mul(17) ^ width as i32) as usize;
            let stride = width * 4;
            for k in 0..3usize {
                let band_y = ((tick.wrapping_add(k * 97)) % (height - 24)) + 12;
                let shift = ((k as isize % 2) * 2 - 1) * 6;
                let row = band_y * stride;
                if shift > 0 {
                    let s = (shift as usize) * 4;
                    if s < stride {
                        buf.copy_within(row..row + stride - s, row + s);
                    }
                } else {
                    let s = ((-shift) as usize) * 4;
                    if s < stride {
                        buf.copy_within(row + s..row + stride, row);
                    }
                }
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_ellipse_shadow(
    pixels: &mut [u8],
    width: usize,
    height: usize,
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
    let x1 = ((cx + rx).ceil() as i32).min(width as i32 - 1).max(0) as usize;
    let y1 = ((cy + ry).ceil() as i32).min(height as i32 - 1).max(0) as usize;
    if x0 > x1 || y0 > y1 {
        return;
    }
    let (tr, tg, tb) = match tint {
        Some((r, g, b)) => (r as u32, g as u32, b as u32),
        None => (0u32, 0u32, 0u32),
    };
    let inv_rx = 1.0 / rx;
    let inv_ry = 1.0 / ry;
    let a_scale = alpha * 255.0;
    for y in y0..=y1 {
        let dy = (y as f32 + 0.5 - cy) * inv_ry;
        let dy2 = dy * dy;
        let row = y * width * 4;
        for x in x0..=x1 {
            let dx = (x as f32 + 0.5 - cx) * inv_rx;
            let r2 = dx * dx + dy2;
            if r2 >= 1.0 {
                continue;
            }
            let f = 1.0 - r2;
            let sa = (a_scale * f * f) as u32;
            if sa == 0 {
                continue;
            }
            let inv = 255 - sa;
            let idx = row + x * 4;
            pixels[idx] = ((tb * sa + pixels[idx] as u32 * inv) >> 8) as u8;
            pixels[idx + 1] = ((tg * sa + pixels[idx + 1] as u32 * inv) >> 8) as u8;
            pixels[idx + 2] = ((tr * sa + pixels[idx + 2] as u32 * inv) >> 8) as u8;
            pixels[idx + 3] = (sa + ((pixels[idx + 3] as u32 * inv) >> 8)).min(255) as u8;
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_glow_eye(
    pixels: &mut [u8],
    width: usize,
    height: usize,
    cx: f32,
    cy: f32,
    r: f32,
    rgb: (u8, u8, u8),
    alpha: f32,
) {
    let outer = r * 1.9;
    let x0 = ((cx - outer).floor() as i32).max(0) as usize;
    let y0 = ((cy - outer).floor() as i32).max(0) as usize;
    let x1 = ((cx + outer).ceil() as i32).min(width as i32 - 1).max(0) as usize;
    let y1 = ((cy + outer).ceil() as i32).min(height as i32 - 1).max(0) as usize;
    if x0 > x1 || y0 > y1 {
        return;
    }
    let sr = rgb.0 as f32 / 255.0;
    let sg = rgb.1 as f32 / 255.0;
    let sb = rgb.2 as f32 / 255.0;
    for y in y0..=y1 {
        let dy = y as f32 + 0.5 - cy;
        let row = y * width * 4;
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
            let core = if d < r * 0.45 { 0.7 } else { 0.0 };
            let idx = row + x * 4;
            let inv = 1.0 - sa;
            let db = pixels[idx] as f32 / 255.0;
            let dg = pixels[idx + 1] as f32 / 255.0;
            let dr = pixels[idx + 2] as f32 / 255.0;
            let da = pixels[idx + 3] as f32 / 255.0;
            pixels[idx] = (((sb + core).min(1.0) * sa + db * inv).min(1.0) * 255.0) as u8;
            pixels[idx + 1] = (((sg + core).min(1.0) * sa + dg * inv).min(1.0) * 255.0) as u8;
            pixels[idx + 2] = (((sr + core).min(1.0) * sa + dr * inv).min(1.0) * 255.0) as u8;
            pixels[idx + 3] = ((sa + da * inv).min(1.0) * 255.0) as u8;
        }
    }
}

/// 16.16 fixed-point integer sprite blitter with opaque-pixel fast path.
#[allow(clippy::too_many_arguments)]
fn blit_sprite_fp(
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
    let bound = size * 0.71;
    let x0 = ((cx - bound).floor() as i32).max(0) as usize;
    let y0 = ((cy - bound).floor() as i32).max(0) as usize;
    let x1 = ((cx + bound).ceil() as i32).min(width as i32 - 1).max(0) as usize;
    let y1 = ((cy + bound).ceil() as i32).min(height as i32 - 1).max(0) as usize;
    if x0 > x1 || y0 > y1 {
        return;
    }

    const FP: f32 = 65536.0;
    let inv_size = (SPRITE_SZ as f32) / size;
    let du_dx = ((-angle).cos() * inv_size * FP) as i32;
    let dv_dx = ((-angle).sin() * inv_size * FP) as i32;
    let du_dy = -dv_dx;
    let dv_dy = du_dx;
    let s_half = SPRITE_SZ as f32 * 0.5 * FP;

    let start_dx = x0 as f32 + 0.5 - cx;
    let start_dy = y0 as f32 + 0.5 - cy;
    let mut row_u = (start_dx * du_dx as f32 + start_dy * du_dy as f32 + s_half) as i32;
    let mut row_v = (start_dx * dv_dx as f32 + start_dy * dv_dy as f32 + s_half) as i32;

    let alpha_u8 = (alpha.clamp(0.0, 1.0) * 255.0) as u32;
    let max_s = (SPRITE_SZ as i32) << 16;

    for y in y0..=y1 {
        let mut u = row_u;
        let mut v = row_v;
        let mut idx = (y * width + x0) * 4;
        for _ in x0..=x1 {
            if u >= 0 && v >= 0 && u < max_s && v < max_s {
                let sidx = (((v >> 16) as usize) * SPRITE_SZ + ((u >> 16) as usize)) * 4;
                let sa_raw = sprite[sidx + 3] as u32;
                if sa_raw != 0 {
                    let sa = (sa_raw * alpha_u8) >> 8;
                    if sa >= 254 {
                        pixels[idx] = sprite[sidx];
                        pixels[idx + 1] = sprite[sidx + 1];
                        pixels[idx + 2] = sprite[sidx + 2];
                        pixels[idx + 3] = 255;
                    } else if sa != 0 {
                        let inv = 255 - sa;
                        pixels[idx] = ((sprite[sidx] as u32 * sa + pixels[idx] as u32 * inv) >> 8) as u8;
                        pixels[idx + 1] = ((sprite[sidx + 1] as u32 * sa + pixels[idx + 1] as u32 * inv) >> 8) as u8;
                        pixels[idx + 2] = ((sprite[sidx + 2] as u32 * sa + pixels[idx + 2] as u32 * inv) >> 8) as u8;
                        pixels[idx + 3] = (sa + ((pixels[idx + 3] as u32 * inv) >> 8)).min(255) as u8;
                    }
                }
            }
            u = u.wrapping_add(du_dx);
            v = v.wrapping_add(dv_dx);
            idx += 4;
        }
        row_u = row_u.wrapping_add(du_dy);
        row_v = row_v.wrapping_add(dv_dy);
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_silk_line(
    pixels: &mut [u8],
    width: usize,
    height: usize,
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    rgb: (u8, u8, u8),
    alpha: f32,
) {
    let dx = x1 - x0;
    let dy = y1 - y0;
    let steps = dx.abs().max(dy.abs()).ceil() as usize;
    if steps == 0 || steps > 2000 {
        return;
    }
    let sa = (alpha.clamp(0.0, 1.0) * 255.0) as u32;
    let (r, g, b) = (rgb.0 as u32, rgb.1 as u32, rgb.2 as u32);
    for i in 0..=steps {
        let t = i as f32 / steps as f32;
        let px = (x0 + dx * t) as i32;
        let py = (y0 + dy * t) as i32;
        for (ox, oy) in [(0, 0), (1, 0), (0, 1)] {
            let x = px + ox;
            let y = py + oy;
            if x >= 0 && y >= 0 && (x as usize) < width && (y as usize) < height {
                let idx = (y as usize * width + x as usize) * 4;
                let a = if ox == 0 && oy == 0 { sa } else { sa / 3 };
                let ia = 255 - a;
                pixels[idx] = ((b * a + pixels[idx] as u32 * ia) >> 8) as u8;
                pixels[idx + 1] = ((g * a + pixels[idx + 1] as u32 * ia) >> 8) as u8;
                pixels[idx + 2] = ((r * a + pixels[idx + 2] as u32 * ia) >> 8) as u8;
                pixels[idx + 3] = (a + ((pixels[idx + 3] as u32 * ia) >> 8)).min(255) as u8;
            }
        }
    }
}

fn bake_cursor_sprite(buf: &mut [u8], fill: (u8, u8, u8), border: (u8, u8, u8)) {
    buf.fill(0);
    let mut inner = [(0.0f32, 0.0f32); 7];
    let cx = 0.44f32;
    let cy = 0.50f32;
    for (i, (px, py)) in WIN_ARROW_OUTER.into_iter().enumerate() {
        inner[i] = (cx + (px - cx) * 0.72, cy + (py - cy) * 0.72);
    }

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
