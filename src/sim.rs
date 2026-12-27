use std::f32::consts::{PI, TAU};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AiMode {
    Hunter,
    Stalker,
    Wander,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Theme {
    Classic,
    Aero,
    Neon,
}

#[derive(Clone, Copy, Debug)]
pub struct Vec2 {
    pub x: f32,
    pub y: f32,
}

impl Vec2 {
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }

    pub fn add(self, o: Self) -> Self {
        Self::new(self.x + o.x, self.y + o.y)
    }

    pub fn sub(self, o: Self) -> Self {
        Self::new(self.x - o.x, self.y - o.y)
    }

    pub fn mul(self, s: f32) -> Self {
        Self::new(self.x * s, self.y * s)
    }

    pub fn len(self) -> f32 {
        (self.x * self.x + self.y * self.y).sqrt()
    }

    pub fn norm(self) -> Self {
        let l = self.len();
        if l > 1e-5 {
            Self::new(self.x / l, self.y / l)
        } else {
            Self::new(1.0, 0.0)
        }
    }

    pub fn lerp(self, o: Self, t: f32) -> Self {
        Self::new(self.x + (o.x - self.x) * t, self.y + (o.y - self.y) * t)
    }
}

/// A single arrow-cursor sprite placement in world coordinates.
#[derive(Clone, Copy, Debug)]
pub struct CursorInstance {
    pub pos: Vec2,
    pub angle: f32,
    pub scale: f32,
    pub alpha: f32,
    pub is_body: bool,
}

#[derive(Clone, Copy, Debug)]
struct Leg {
    /// Hip attachment angle in body-local space (radians).
    base_angle: f32,
    /// +1 or -1 for knee bend direction.
    side: f32,
    /// Reach multiplier for natural leg proportions (front/back slightly longer).
    reach: f32,
    /// Upper/lower bone lengths (unscaled).
    l1: f32,
    l2: f32,
    /// Current planted foot position in world space.
    foot: Vec2,
    /// Step interpolation state.
    stepping: bool,
    step_t: f32,
    step_from: Vec2,
    step_to: Vec2,
    /// Stagger index (0..8) for sequential swarm assembly intro.
    order: usize,
}

pub struct SpiderSim {
    pub pos: Vec2,
    pub vel: Vec2,
    pub heading: f32,
    pub mode: AiMode,
    pub theme: Theme,
    pub scale: f32,
    pub cursor_tug: bool,
    pub paused: bool,
    /// Bounds (min_x, min_y, max_x, max_y) in virtual screen coords.
    pub bounds: (f32, f32, f32, f32),
    /// Assembly intro progress in seconds (0..INTRO_DURATION).
    intro_time: f32,
    time: f32,
    wander_target: Vec2,
    wander_timer: f32,
    rng_state: u64,
    legs: [Leg; 8],
    /// Output buffer reused each frame (no per-frame heap churn).
    pub instances: Vec<CursorInstance>,
}

const INTRO_DURATION: f32 = 2.0;

impl SpiderSim {
    pub fn new(start: Vec2, bounds: (f32, f32, f32, f32)) -> Self {
        let specs: [(f32, f32, f32, usize); 8] = [
            // (local angle deg, side, reach, assembly order)
            (-52.0, -1.0, 1.08, 0),
            (52.0, 1.0, 1.08, 1),
            (-82.0, -1.0, 0.96, 2),
            (82.0, 1.0, 0.96, 3),
            (-112.0, -1.0, 0.98, 4),
            (112.0, 1.0, 0.98, 5),
            (-140.0, -1.0, 1.12, 6),
            (140.0, 1.0, 1.12, 7),
        ];
        let mut legs = [Leg {
            base_angle: 0.0,
            side: 1.0,
            reach: 1.0,
            l1: 42.0,
            l2: 46.0,
            foot: start,
            stepping: false,
            step_t: 0.0,
            step_from: start,
            step_to: start,
            order: 0,
        }; 8];

        for (i, (deg, side, reach, order)) in specs.into_iter().enumerate() {
            let rad = deg.to_radians();
            let rest = start.add(Vec2::new(rad.cos() * 76.0 * reach, rad.sin() * 76.0 * reach));
            legs[i] = Leg {
                base_angle: rad,
                side,
                reach,
                l1: 42.0 * reach,
                l2: 46.0 * reach,
                foot: rest,
                stepping: false,
                step_t: 0.0,
                step_from: rest,
                step_to: rest,
                order,
            };
        }

        let mut sim = Self {
            pos: start,
            vel: Vec2::new(0.0, 0.0),
            heading: 0.0,
            mode: AiMode::Hunter,
            theme: Theme::Classic,
            scale: 1.0,
            cursor_tug: false,
            paused: false,
            bounds,
            intro_time: 0.0,
            time: 0.0,
            wander_target: start,
            wander_timer: 0.0,
            rng_state: 0x9E37_79B9_7F4A_7C15,
            legs,
            instances: Vec::with_capacity(64),
        };
        sim.build_instances();
        sim
    }

    pub fn replay_intro(&mut self) {
        self.intro_time = 0.0;
    }

    fn next_rand(&mut self) -> f32 {
        // Simple xorshift64 — zero dependencies.
        let mut x = self.rng_state;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.rng_state = x;
        ((x >> 40) as f32) / ((1u32 << 24) as f32)
    }

    fn ideal_foot(&self, leg: &Leg) -> Vec2 {
        let ang = self.heading + leg.base_angle;
        let dist = 76.0 * leg.reach * self.scale;
        let lead = Vec2::new(self.vel.x * 0.14, self.vel.y * 0.14);
        self.pos
            .add(Vec2::new(ang.cos() * dist, ang.sin() * dist))
            .add(lead)
    }

    /// Update simulation by `dt` seconds. Returns an optional cursor tug target
    /// when `cursor_tug` is enabled and the spider is close enough to nudge the pointer.
    pub fn update(&mut self, dt: f32, mouse: Vec2) -> Option<(i32, i32)> {
        if self.paused {
            return None;
        }
        let dt = dt.clamp(0.0, 0.05);
        self.time += dt;
        if self.intro_time < INTRO_DURATION {
            self.intro_time = (self.intro_time + dt).min(INTRO_DURATION);
        }

        let target = match self.mode {
            AiMode::Hunter => mouse,
            AiMode::Stalker => {
                let away = self.pos.sub(mouse);
                let dist = away.len();
                if dist < 130.0 * self.scale {
                    // Hang back slightly from the cursor.
                    mouse.add(away.norm().mul(150.0 * self.scale))
                } else {
                    mouse
                }
            }
            AiMode::Wander => {
                self.wander_timer -= dt;
                if self.wander_timer <= 0.0 || self.wander_target.sub(self.pos).len() < 40.0 {
                    let (min_x, min_y, max_x, max_y) = self.bounds;
                    let pad = 90.0 * self.scale;
                    let w = (max_x - min_x - pad * 2.0).max(1.0);
                    let h = (max_y - min_y - pad * 2.0).max(1.0);
                    self.wander_target = Vec2::new(
                        min_x + pad + self.next_rand() * w,
                        min_y + pad + self.next_rand() * h,
                    );
                    self.wander_timer = 1.6 + self.next_rand() * 2.2;
                }
                self.wander_target
            }
        };

        let to_target = target.sub(self.pos);
        let dist = to_target.len();
        let max_speed = match self.mode {
            AiMode::Hunter => 290.0,
            AiMode::Stalker => 190.0,
            AiMode::Wander => 155.0,
        } * self.scale;

        let desired_speed = if dist > 18.0 * self.scale {
            (dist * 2.4).min(max_speed)
        } else {
            0.0
        };
        let desired_vel = if dist > 1e-3 {
            to_target.norm().mul(desired_speed)
        } else {
            Vec2::new(0.0, 0.0)
        };

        let accel = 7.5 * dt;
        self.vel = self.vel.lerp(desired_vel, accel.min(1.0));
        self.pos = self.pos.add(self.vel.mul(dt));

        // Clamp within virtual screen bounds.
        let pad = 32.0 * self.scale;
        self.pos.x = self.pos.x.clamp(self.bounds.0 + pad, (self.bounds.2 - pad).max(self.bounds.0 + pad));
        self.pos.y = self.pos.y.clamp(self.bounds.1 + pad, (self.bounds.3 - pad).max(self.bounds.1 + pad));

        // Smooth heading turn toward movement direction.
        if self.vel.len() > 8.0 {
            let target_h = self.vel.y.atan2(self.vel.x);
            let mut diff = target_h - self.heading;
            while diff > PI {
                diff -= TAU;
            }
            while diff < -PI {
                diff += TAU;
            }
            self.heading += diff * (8.0 * dt).min(1.0);
        }

        // Tripod-like alternating leg stepping.
        let step_threshold = 42.0 * self.scale;
        let mut active_steps = self.legs.iter().filter(|l| l.stepping).count();
        for i in 0..8 {
            let ideal = self.ideal_foot(&self.legs[i]);
            let opp_stepping = self.legs[i ^ 1].stepping;
            let leg = &mut self.legs[i];
            if leg.stepping {
                leg.step_t += dt * 7.5;
                if leg.step_t >= 1.0 {
                    leg.step_t = 1.0;
                    leg.foot = leg.step_to;
                    leg.stepping = false;
                    active_steps = active_steps.saturating_sub(1);
                } else {
                    let s = smoothstep(leg.step_t);
                    leg.foot = leg.step_from.lerp(leg.step_to, s);
                }
            } else if active_steps < 4 && !opp_stepping && leg.foot.sub(ideal).len() > step_threshold {
                leg.stepping = true;
                leg.step_t = 0.0;
                leg.step_from = leg.foot;
                leg.step_to = ideal;
                active_steps += 1;
            }
        }

        self.build_instances();

        if self.cursor_tug && self.mode == AiMode::Hunter {
            let d = mouse.sub(self.pos).len();
            if d < 28.0 * self.scale {
                let pull = self.pos.sub(mouse).mul(0.22);
                return Some(((mouse.x + pull.x) as i32, (mouse.y + pull.y) as i32));
            }
        }
        None
    }

    /// World-space bounding box covering all active cursor sprites + shadow margin.
    pub fn visual_bounds(&self) -> (i32, i32, i32, i32) {
        let pad = (56.0 * self.scale).ceil() as i32;
        if self.instances.is_empty() {
            let x = self.pos.x as i32;
            let y = self.pos.y as i32;
            return (x - pad, y - pad, x + pad, y + pad);
        }
        let mut min_x = f32::MAX;
        let mut min_y = f32::MAX;
        let mut max_x = f32::MIN;
        let mut max_y = f32::MIN;
        for c in &self.instances {
            min_x = min_x.min(c.pos.x);
            min_y = min_y.min(c.pos.y);
            max_x = max_x.max(c.pos.x);
            max_y = max_y.max(c.pos.y);
        }
        (
            min_x.floor() as i32 - pad,
            min_y.floor() as i32 - pad,
            max_x.ceil() as i32 + pad,
            max_y.ceil() as i32 + pad,
        )
    }

    fn build_instances(&mut self) {
        self.instances.clear();
        let bob = (self.time * 4.2).sin() * 1.4 * self.scale;
        let body_center = Vec2::new(self.pos.x, self.pos.y + bob);
        let fwd = Vec2::new(self.heading.cos(), self.heading.sin());

        // 8 legs, each rendered as 3 cursor sprites along the 2-bone IK chain.
        for leg in &self.legs {
            let t_start = (leg.order as f32) * 0.14;
            let appear = ((self.intro_time - t_start) / 0.52).clamp(0.0, 1.0);
            if appear <= 0.0 {
                continue;
            }
            let e = ease_out_cubic(appear);

            let hip_ang = self.heading + leg.base_angle;
            let hip = body_center.add(Vec2::new(
                hip_ang.cos() * 14.0 * self.scale,
                hip_ang.sin() * 14.0 * self.scale,
            ));
            let l1 = leg.l1 * self.scale;
            let l2 = leg.l2 * self.scale;
            let knee = solve_ik_2bone(hip, leg.foot, l1, l2, leg.side);

            let segs = [
                (hip, knee, 0.72),
                (hip.lerp(knee, 0.55), leg.foot.lerp(knee, 0.45), 0.78),
                (knee, leg.foot, 0.85),
            ];
            for (k, (a, b, sc)) in segs.into_iter().enumerate() {
                let target_pos = a.lerp(b, 0.5);
                let target_ang = (b.y - a.y).atan2(b.x - a.x);
                // Fly in from outside during assembly intro.
                let scatter = Vec2::new(
                    (hip_ang + k as f32 * 0.4).cos() * 170.0 * self.scale * (1.0 - e),
                    (hip_ang + k as f32 * 0.4).sin() * 170.0 * self.scale * (1.0 - e),
                );
                let spin = (1.0 - e) * 3.8 * leg.side;
                self.instances.push(CursorInstance {
                    pos: target_pos.add(scatter),
                    angle: target_ang + spin,
                    scale: sc * self.scale,
                    alpha: e,
                    is_body: false,
                });
            }
        }

        // Body cluster (cephalothorax + abdomen cursors).
        let body_e = ease_out_cubic((self.intro_time / 0.55).clamp(0.0, 1.0));
        let abdomen = body_center.sub(fwd.mul(18.0 * self.scale));
        let thorax = body_center.add(fwd.mul(4.0 * self.scale));
        let head = body_center.add(fwd.mul(15.0 * self.scale));

        self.instances.push(CursorInstance {
            pos: abdomen,
            angle: self.heading + PI,
            scale: 1.28 * self.scale,
            alpha: body_e,
            is_body: true,
        });
        self.instances.push(CursorInstance {
            pos: thorax,
            angle: self.heading,
            scale: 1.05 * self.scale,
            alpha: body_e,
            is_body: true,
        });
        self.instances.push(CursorInstance {
            pos: head,
            angle: self.heading,
            scale: 0.86 * self.scale,
            alpha: body_e,
            is_body: true,
        });
    }
}

/// Analytic 2-bone inverse kinematics solver returning the elbow/knee position.
pub fn solve_ik_2bone(root: Vec2, target: Vec2, l1: f32, l2: f32, bend_sign: f32) -> Vec2 {
    let delta = target.sub(root);
    let max_reach = (l1 + l2 - 0.01).max(0.01);
    let min_reach = (l1 - l2).abs() + 0.01;
    let d = delta.len().clamp(min_reach, max_reach);
    let dir = delta.norm();
    let cos_a = ((l1 * l1 + d * d - l2 * l2) / (2.0 * l1 * d)).clamp(-1.0, 1.0);
    let sin_a = (1.0 - cos_a * cos_a).max(0.0).sqrt() * bend_sign;
    let perp = Vec2::new(-dir.y, dir.x);
    root.add(dir.mul(l1 * cos_a)).add(perp.mul(l1 * sin_a))
}

fn smoothstep(t: f32) -> f32 {
    t * t * (3.0 - 2.0 * t)
}

fn ease_out_cubic(t: f32) -> f32 {
    let inv = 1.0 - t;
    1.0 - inv * inv * inv
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ik_respects_bone_lengths() {
        let root = Vec2::new(0.0, 0.0);
        let target = Vec2::new(60.0, 0.0);
        let knee = solve_ik_2bone(root, target, 40.0, 40.0, 1.0);
        assert!((knee.sub(root).len() - 40.0).abs() < 0.05);
        assert!((target.sub(knee).len() - 40.0).abs() < 0.05);
    }

    #[test]
    fn ik_clamps_unreachable_target() {
        let root = Vec2::new(0.0, 0.0);
        let target = Vec2::new(500.0, 0.0);
        let knee = solve_ik_2bone(root, target, 30.0, 30.0, -1.0);
        assert!((knee.sub(root).len() - 30.0).abs() < 0.05);
    }

    #[test]
    fn sim_assembles_and_stays_in_bounds() {
        let bounds = (0.0, 0.0, 1920.0, 1080.0);
        let mut sim = SpiderSim::new(Vec2::new(200.0, 200.0), bounds);
        for _ in 0..160 {
            sim.update(1.0 / 60.0, Vec2::new(5000.0, -500.0));
        }
        // 8 legs * 3 sprites + 3 body sprites = 27 cursor instances.
        assert_eq!(sim.instances.len(), 27);
        assert!(sim.pos.x <= bounds.2 && sim.pos.y >= bounds.1);
    }
}
