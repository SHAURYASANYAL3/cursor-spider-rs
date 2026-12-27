use crate::sim::{CursorInstance, Theme};

/// Premultiplied BGRA pixel buffer rendered directly into the Win32 DIB section.
pub struct FrameBuffer {
    pub width: usize,
    pub height: usize,
    pub pixels: Vec<u8>,
}

/// Classic Windows arrow cursor polygon centered near its visual centroid.
const ARROW_POLY: [(f32, f32); 7] = [
    (11.0, 0.0),    // tip (pointing +X)
    (-9.0, -10.0),  // left wing
    (-6.0, -3.0),   // inner left notch
    (-13.0, -3.0),  // tail top
    (-13.0, 3.0),   // tail bottom
    (-6.0, 3.0),    // inner right notch
    (-9.0, 10.0),   // right wing
];

impl FrameBuffer {
    pub fn new(width: usize, height: usize) -> Self {
        Self {
            width,
            height,
            pixels: vec![0u8; width * height * 4],
        }
    }

    pub fn resize_if_needed(&mut self, width: usize, height: usize) {
        if self.width != width || self.height != height {
            self.width = width;
            self.height = height;
            self.pixels.resize(width * height * 4, 0);
        }
    }

    pub fn clear(&mut self) {
        self.pixels.fill(0);
    }

    pub fn render(&mut self, origin_x: i32, origin_y: i32, instances: &[CursorInstance], theme: Theme) {
        self.clear();
        let (fill_rgb, border_rgb, body_rgb) = match theme {
            Theme::Classic => ((248, 249, 252), (18, 22, 28), (235, 240, 248)),
            Theme::Aero => ((214, 240, 255), (14, 58, 96), (170, 224, 255)),
            Theme::Neon => ((24, 242, 255), (8, 24, 34), (160, 96, 255)),
        };

        // Pass 1: soft drop shadows under every cursor sprite.
        for c in instances {
            self.draw_cursor(
                c.pos.x - origin_x as f32 + 3.0,
                c.pos.y - origin_y as f32 + 4.5,
                c.angle,
                c.scale * 1.04,
                (0, 0, 0),
                0.28 * c.alpha,
                false,
            );
        }

        // Pass 2: crisp outlined arrow cursors on top.
        for c in instances {
            let fg = if c.is_body { body_rgb } else { fill_rgb };
            // Slightly larger border polygon underneath for a clean 1.5px outline.
            self.draw_cursor(
                c.pos.x - origin_x as f32,
                c.pos.y - origin_y as f32,
                c.angle,
                c.scale * 1.12,
                border_rgb,
                c.alpha,
                true,
            );
            self.draw_cursor(
                c.pos.x - origin_x as f32,
                c.pos.y - origin_y as f32,
                c.angle,
                c.scale * 0.94,
                fg,
                c.alpha,
                true,
            );
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_cursor(
        &mut self,
        cx: f32,
        cy: f32,
        angle: f32,
        scale: f32,
        rgb: (u8, u8, u8),
        alpha: f32,
        crisp: bool,
    ) {
        if alpha <= 0.01 || scale <= 0.05 {
            return;
        }
        let cos_a = angle.cos();
        let sin_a = angle.sin();
        let mut poly = [(0.0f32, 0.0f32); 7];
        let mut min_x = f32::MAX;
        let mut min_y = f32::MAX;
        let mut max_x = f32::MIN;
        let mut max_y = f32::MIN;

        for (i, (px, py)) in ARROW_POLY.into_iter().enumerate() {
            let x = cx + (px * cos_a - py * sin_a) * scale;
            let y = cy + (px * sin_a + py * cos_a) * scale;
            poly[i] = (x, y);
            min_x = min_x.min(x);
            min_y = min_y.min(y);
            max_x = max_x.max(x);
            max_y = max_y.max(y);
        }

        let x0 = (min_x.floor() as i32).max(0) as usize;
        let y0 = (min_y.floor() as i32).max(0) as usize;
        let x1 = (max_x.ceil() as i32).min(self.width as i32 - 1).max(0) as usize;
        let y1 = (max_y.ceil() as i32).min(self.height as i32 - 1).max(0) as usize;
        if x0 > x1 || y0 > y1 {
            return;
        }

        let sr = rgb.0 as f32 / 255.0;
        let sg = rgb.1 as f32 / 255.0;
        let sb = rgb.2 as f32 / 255.0;

        for y in y0..=y1 {
            let py = y as f32 + 0.5;
            for x in x0..=x1 {
                let px = x as f32 + 0.5;
                let cov = if crisp {
                    // 2x2 supersampling for clean diagonal edges.
                    let mut hits = 0u8;
                    for oy in [-0.25f32, 0.25] {
                        for ox in [-0.25f32, 0.25] {
                            if point_in_poly(px + ox, py + oy, &poly) {
                                hits += 1;
                            }
                        }
                    }
                    hits as f32 * 0.25
                } else if point_in_poly(px, py, &poly) {
                    1.0
                } else {
                    0.0
                };
                if cov <= 0.0 {
                    continue;
                }
                let sa = (alpha * cov).clamp(0.0, 1.0);
                let idx = (y * self.width + x) * 4;
                // Porter-Duff source-over on premultiplied BGRA.
                let db = self.pixels[idx] as f32 / 255.0;
                let dg = self.pixels[idx + 1] as f32 / 255.0;
                let dr = self.pixels[idx + 2] as f32 / 255.0;
                let da = self.pixels[idx + 3] as f32 / 255.0;
                let inv = 1.0 - sa;
                self.pixels[idx] = ((sb * sa + db * inv).clamp(0.0, 1.0) * 255.0) as u8;
                self.pixels[idx + 1] = ((sg * sa + dg * inv).clamp(0.0, 1.0) * 255.0) as u8;
                self.pixels[idx + 2] = ((sr * sa + dr * inv).clamp(0.0, 1.0) * 255.0) as u8;
                self.pixels[idx + 3] = ((sa + da * inv).clamp(0.0, 1.0) * 255.0) as u8;
            }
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
