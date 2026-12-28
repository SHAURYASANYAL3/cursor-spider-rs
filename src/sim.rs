use crate::anim::{wrap_angle, AnimPose, Spring1D, Spring2D, SpringAngle};
use std::f32::consts::{PI, TAU};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AiMode {
    PetHunter,
    Stalker,
    Ambush,
    Autonomous,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Theme {
    CrimsonGlitch,
    Win7White,
    DarkInverted,
    MatrixGreen,
}

impl AiMode {
    pub fn next(self) -> Self {
        match self {
            Self::PetHunter => Self::Stalker,
            Self::Stalker => Self::Ambush,
            Self::Ambush => Self::Autonomous,
            Self::Autonomous => Self::PetHunter,
        }
    }

    pub fn idx(self) -> u8 {
        match self {
            Self::PetHunter => 0,
            Self::Stalker => 1,
            Self::Ambush => 2,
            Self::Autonomous => 3,
        }
    }
}

impl Theme {
    pub fn next(self) -> Self {
        match self {
            Self::CrimsonGlitch => Self::Win7White,
            Self::Win7White => Self::DarkInverted,
            Self::DarkInverted => Self::MatrixGreen,
            Self::MatrixGreen => Self::CrimsonGlitch,
        }
    }

    pub fn idx(self) -> u8 {
        match self {
            Self::CrimsonGlitch => 0,
            Self::Win7White => 1,
            Self::DarkInverted => 2,
            Self::MatrixGreen => 3,
        }
    }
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
            Self::new(0.0, -1.0)
        }
    }

    pub fn lerp(self, o: Self, t: f32) -> Self {
        Self::new(self.x + (o.x - self.x) * t, self.y + (o.y - self.y) * t)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpriteKind {
    Normal,
    Fang,
    Eye,
}

/// A single cursor sprite instance in world screen coordinates.
#[derive(Clone, Copy, Debug)]
pub struct CursorInstance {
    pub pos: Vec2,
    /// Size in screen pixels (full cursor height).
    pub size: f32,
    pub angle: f32,
    pub alpha: f32,
    pub kind: SpriteKind,
}

/// Soft elliptical shadow under body or leg joints.
#[derive(Clone, Copy, Debug)]
pub struct ShadowBlob {
    pub pos: Vec2,
    pub rx: f32,
    pub ry: f32,
    pub alpha: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct SilkLine {
    pub a: Vec2,
    pub b: Vec2,
    pub alpha: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct GhostPulse {
    pub pos: Vec2,
    pub radius: f32,
    pub alpha: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct BloodStain {
    pub pos: Vec2,
    pub radius: f32,
    pub drip_len: f32,
    pub alpha: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct CursorShard {
    pub pos: Vec2,
    pub vel: Vec2,
    pub angle: f32,
    pub spin: f32,
    pub size: f32,
    pub life: f32,
    pub is_blood: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct ClawGash {
    pub pos: Vec2,
    pub angle: f32,
    pub len: f32,
    pub life: f32,
}

#[derive(Clone, Copy, Debug)]
struct BodySeed {
    lx: f32,
    ly: f32,
    base_size: f32,
    rot_off: f32,
    phase: f32,
    scatter_x: f32,
    scatter_y: f32,
    layer: u8,       // 0 = inner core vortex, 1 = mid armor, 2 = outer spiked fringe
    spin_rate: f32,  // individual orbital/rotational speed
    is_accent: bool, // periodic crimson eldritch accent cursor
}

#[derive(Clone, Copy, Debug)]
struct StrayCursor {
    ox: f32,
    oy: f32,
    phase: f32,
    size: f32,
}

/// Detached cursor workers that fly out from the spider's body to "type" in VS Code during coding/execution.
#[derive(Clone, Copy, Debug)]
struct WorkerCursor {
    pos: Vec2,
    vel: Vec2,
    angle: f32,
    phase: f32,
    active: bool,
}

#[derive(Clone, Copy, Debug)]
struct Leg {
    idx: usize,
    gait_group: usize,
    root_local: Vec2,
    rest_local: Vec2,
    bend_sign: f32,
    l1: f32,
    l2: f32,
    foot: Vec2,
    step_from: Vec2,
    step_to: Vec2,
    stepping: bool,
    step_p: f32,
    step_dur: f32,
    lift: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IdeState {
    None,
    IdeIdle,
    Terminal,
    Searching,
    Running,
    Success,
    Error,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AiState {
    Chase,
    Inspect,
    Wander,
    Pause,
    Flee,
}

pub struct SpiderSim {
    pub pos: Vec2,
    pub vel: Vec2,
    /// Heading in radians; 0 = facing UP (-Y in screen coords).
    pub heading: f32,
    pub mode: AiMode,
    pub theme: Theme,
    pub scale: f32,
    pub cursor_tug: bool,
    pub paused: bool,
    pub chaos: bool,
    pub speaking: bool,
    pub ide_state: IdeState,
    pub perch_target: Option<Vec2>,
    ide_timer: f32,
    pub step_triggered: bool,
    pub shatter_triggered: bool,
    pub bounds: (f32, f32, f32, f32),

    time: f32,
    chaos_timer: f32,
    assembling: bool,
    assemble_t: f32,
    ai_state: AiState,
    state_timer: f32,
    wander_target: Vec2,
    prev_mouse: Vec2,
    mouse_idle: f32,
    grabbing: bool,
    grab_timer: f32,
    grab_cooldown: f32,
    grab_target: Vec2,
    rng: u64,

    // Secondary motion & biological springs (head gaze, abdomen lag, body bob/recoil).
    heading_spring: SpringAngle,
    head_yaw_spring: SpringAngle,
    abdomen_yaw_spring: SpringAngle,
    abdomen_lag_spring: Spring2D,
    body_bounce_spring: Spring1D,
    gaze_spring: Spring2D,
    pose: AnimPose,
    prev_vel: Vec2,
    predicted_mouse: Vec2,
    mouse_vel_smooth: Vec2,

    body_seeds: Vec<BodySeed>,
    strays: [StrayCursor; 14],
    workers: [WorkerCursor; 6],
    legs: [Leg; 8],

    pub instances: Vec<CursorInstance>,
    pub shadows: Vec<ShadowBlob>,
    pub silk: Option<SilkLine>,
    pub ghosts: Vec<GhostPulse>,
    pub stains: Vec<BloodStain>,
    pub shards: Vec<CursorShard>,
    pub gashes: Vec<ClawGash>,
}

const INTRO_DURATION: f32 = 2.0;
const BODY_COUNT: usize = 240;
const LEG_CURSORS: usize = 40;

impl SpiderSim {
    pub fn new(start: Vec2, bounds: (f32, f32, f32, f32)) -> Self {
        let mut rng: u64 = 0xD1B5_4A32_D192_ED03;
        let next_f = |r: &mut u64| -> f32 {
            let mut x = *r;
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            *r = x;
            ((x >> 40) as f32) / ((1u32 << 24) as f32)
        };

        // 240 boiling Fibonacci-packed cursors forming a spiked armored abdomen/thorax.
        let mut body_seeds = Vec::with_capacity(BODY_COUNT);
        let rx = 58.0f32;
        let ry = 80.0f32;
        let golden = PI * (3.0 - 5.0f32.sqrt());
        for i in 0..BODY_COUNT {
            let frac = (i as f32 + 0.5) / BODY_COUNT as f32;
            let r = frac.sqrt();
            let ang = i as f32 * golden;
            // Outer rim gets jagged carapace spikes for a terrifying silhouette.
            let spike = if r > 0.78 { 1.0 + 0.22 * (ang * 7.0).sin().abs() } else { 1.0 };
            let lx = ang.cos() * r * rx * spike * (0.90 + 0.20 * ang.sin());
            let ly = ang.sin() * r * ry * spike;
            let base_size = lerp(25.0, 35.0, next_f(&mut rng)) * (1.10 - 0.14 * r);
            let out_rot = (ly - 12.0).atan2(lx) + PI * 0.5;
            let rot_off = angle_wrap(out_rot * 0.58 + lerp(-0.55, 0.55, next_f(&mut rng)));
            let phase = next_f(&mut rng) * TAU;
            let scatter_x = lerp(-260.0, 260.0, next_f(&mut rng));
            let scatter_y = lerp(-260.0, 260.0, next_f(&mut rng));
            let layer = if r < 0.44 { 0 } else if r < 0.78 { 1 } else { 2 };
            let spin_rate = match layer {
                0 => lerp(0.55, 1.05, next_f(&mut rng)),
                1 => -lerp(0.25, 0.55, next_f(&mut rng)),
                _ => lerp(-0.18, 0.18, next_f(&mut rng)),
            };
            let is_accent = next_f(&mut rng) < if layer == 0 { 0.18 } else if layer == 2 { 0.10 } else { 0.04 };
            body_seeds.push(BodySeed {
                lx,
                ly,
                base_size,
                rot_off,
                phase,
                scatter_x,
                scatter_y,
                layer,
                spin_rate,
                is_accent,
            });
        }

        // 14 live scurrying stray micro-cursors trailing beneath/around the body.
        let mut strays = [StrayCursor {
            ox: 0.0,
            oy: 0.0,
            phase: 0.0,
            size: 24.0,
        }; 14];
        for (i, st) in strays.iter_mut().enumerate() {
            let ang = (i as f32 / 14.0) * TAU + lerp(-0.3, 0.3, next_f(&mut rng));
            let dist = lerp(85.0, 178.0, next_f(&mut rng));
            *st = StrayCursor {
                ox: ang.cos() * dist * 0.88,
                oy: ang.sin() * dist + 44.0,
                phase: next_f(&mut rng) * TAU,
                size: lerp(22.0, 30.0, next_f(&mut rng)),
            };
        }

        // 8 massive predatory legs (0 = UP / -Y forward), wider & more menacing reach.
        // (gait_group, root_x, root_y, rest_x, rest_y, l1, l2, bend_sign)
        let specs: [(usize, f32, f32, f32, f32, f32, f32, f32); 8] = [
            // Front hunter scythes (extra long & asymmetric!)
            (0, -30.0, -48.0, -108.0, -252.0, 112.0, 126.0, 1.0),
            (1, 30.0, -50.0, 128.0, -284.0, 132.0, 140.0, -1.0),
            // Mid-front wide sweeping spears
            (1, -44.0, -16.0, -206.0, -76.0, 90.0, 98.0, 1.0),
            (0, 44.0, -16.0, 212.0, -94.0, 96.0, 104.0, -1.0),
            // Mid-rear wide sweeping spears
            (0, -44.0, 16.0, -198.0, 82.0, 90.0, 98.0, -1.0),
            (1, 44.0, 16.0, 198.0, 78.0, 90.0, 98.0, 1.0),
            // Rear anchor legs
            (1, -36.0, 44.0, -138.0, 224.0, 106.0, 118.0, -1.0),
            (0, 36.0, 44.0, 142.0, 240.0, 114.0, 126.0, 1.0),
        ];

        let mut legs = [Leg {
            idx: 0,
            gait_group: 0,
            root_local: Vec2::new(0.0, 0.0),
            rest_local: Vec2::new(0.0, 0.0),
            bend_sign: 1.0,
            l1: 80.0,
            l2: 80.0,
            foot: start,
            step_from: start,
            step_to: start,
            stepping: false,
            step_p: 1.0,
            step_dur: 0.14,
            lift: 0.0,
        }; 8];

        for (i, (gg, rx, ry, tx, ty, l1, l2, bs)) in specs.into_iter().enumerate() {
            legs[i] = Leg {
                idx: i,
                gait_group: gg,
                root_local: Vec2::new(rx, ry),
                rest_local: Vec2::new(tx, ty),
                bend_sign: bs,
                l1,
                l2,
                foot: start,
                step_from: start,
                step_to: start,
                stepping: false,
                step_p: 1.0,
                step_dur: 0.14,
                lift: 0.0,
            };
        }

        let mut sim = Self {
            pos: start,
            vel: Vec2::new(0.0, 0.0),
            heading: -0.35,
            mode: AiMode::PetHunter,
            theme: Theme::CrimsonGlitch,
            scale: 0.78,
            cursor_tug: false,
            paused: false,
            chaos: false,
            speaking: false,
            ide_state: IdeState::None,
            perch_target: None,
            ide_timer: 0.0,
            step_triggered: false,
            shatter_triggered: false,
            bounds,
            time: 0.0,
            chaos_timer: 0.0,
            assembling: true,
            assemble_t: 0.0,
            ai_state: AiState::Wander,
            state_timer: 1.5,
            wander_target: start.add(Vec2::new(180.0, -120.0)),
            prev_mouse: start,
            mouse_idle: 0.0,
            grabbing: false,
            grab_timer: 0.0,
            grab_cooldown: 2.0,
            grab_target: start,
            rng,
            heading_spring: SpringAngle::new(-0.35, 9.5, 0.88),
            head_yaw_spring: SpringAngle::new(0.0, 14.0, 0.85),
            abdomen_yaw_spring: SpringAngle::new(0.0, 6.8, 0.72),
            abdomen_lag_spring: Spring2D::new(Vec2::new(0.0, 0.0), 9.0, 0.70),
            body_bounce_spring: Spring1D::new(0.0, 16.0, 0.65),
            gaze_spring: Spring2D::new(Vec2::new(0.0, -1.0), 15.0, 0.90),
            pose: AnimPose::idle(),
            prev_vel: Vec2::new(0.0, 0.0),
            predicted_mouse: start,
            mouse_vel_smooth: Vec2::new(0.0, 0.0),
            body_seeds,
            strays,
            workers: [WorkerCursor {
                pos: start,
                vel: Vec2::new(0.0, 0.0),
                angle: 0.0,
                phase: 0.0,
                active: false,
            }; 6],
            legs,
            instances: Vec::with_capacity(640),
            shadows: Vec::with_capacity(96),
            silk: None,
            ghosts: Vec::with_capacity(6),
            stains: Vec::with_capacity(64),
            shards: Vec::with_capacity(96),
            gashes: Vec::with_capacity(16),
        };
        sim.snap_legs();
        sim.build_batch(start);
        sim
    }

    pub fn toggle_chaos(&mut self, mouse: Vec2) {
        self.chaos = !self.chaos;
        self.chaos_timer = 0.0;
        if self.chaos {
            self.shatter_cursor(mouse);
            self.spawn_stain(mouse);
            self.spawn_gash(mouse);
        } else {
            self.stains.clear();
            self.shards.clear();
            self.gashes.clear();
        }
    }

    fn spawn_gash(&mut self, origin: Vec2) {
        let base_ang = lerp(-0.9, 0.9, self.next_rand());
        // Triple parallel claw slash marks tearing across the cursor.
        for k in -1..=1 {
            if self.gashes.len() >= 18 {
                self.gashes.remove(0);
            }
            let off_x = (k as f32) * 18.0;
            let off_y = (k as f32) * 12.0;
            let len = lerp(90.0, 175.0, self.next_rand());
            let angle = base_ang + lerp(-0.08, 0.08, self.next_rand());
            self.gashes.push(ClawGash {
                pos: Vec2::new(origin.x + off_x, origin.y + off_y),
                angle,
                len,
                life: 1.0,
            });
        }
    }

    fn spawn_stain(&mut self, pos: Vec2) {
        if self.stains.len() >= 64 {
            self.stains.remove(0);
        }
        let radius = lerp(16.0, 44.0, self.next_rand());
        let drip_len = lerp(24.0, 110.0, self.next_rand());
        let alpha = lerp(0.65, 0.94, self.next_rand());
        self.stains.push(BloodStain {
            pos,
            radius,
            drip_len,
            alpha,
        });
        // Spray 2 satellite droplets for realistic splatter.
        for _ in 0..2 {
            if self.stains.len() >= 64 {
                self.stains.remove(0);
            }
            let ox = lerp(-55.0, 55.0, self.next_rand());
            let oy = lerp(-40.0, 45.0, self.next_rand());
            let r = lerp(5.0, 13.0, self.next_rand());
            let d = lerp(10.0, 42.0, self.next_rand());
            let a = lerp(0.55, 0.85, self.next_rand());
            self.stains.push(BloodStain {
                pos: Vec2::new(pos.x + ox, pos.y + oy),
                radius: r,
                drip_len: d,
                alpha: a,
            });
        }
    }

    fn shatter_cursor(&mut self, origin: Vec2) {
        self.shatter_triggered = true;
        for i in 0..22 {
            let ang = self.next_rand() * TAU;
            let spd = lerp(180.0, 560.0, self.next_rand());
            let angle = self.next_rand() * TAU;
            let spin = lerp(-18.0, 18.0, self.next_rand());
            let size = lerp(11.0, 26.0, self.next_rand());
            let life = lerp(0.85, 1.65, self.next_rand());
            let is_blood = i % 2 == 0;
            if self.shards.len() >= 96 {
                self.shards.remove(0);
            }
            self.shards.push(CursorShard {
                pos: origin,
                vel: Vec2::new(ang.cos() * spd, ang.sin() * spd - 110.0),
                angle,
                spin,
                size,
                life,
                is_blood,
            });
        }
    }

    pub fn set_ide_event(&mut self, state: IdeState, anchor: Option<Vec2>, duration: f32) {
        self.ide_state = state;
        self.ide_timer = duration;
        if let Some(a) = anchor {
            self.perch_target = Some(a);
            self.wander_target = a;
            self.ai_state = AiState::Wander;
            self.state_timer = 3.5;
        } else if state == IdeState::None {
            // Immediately stop clinging to old IDE/terminal corner and follow the user's cursor!
            self.perch_target = None;
            if matches!(self.mode, AiMode::PetHunter | AiMode::Stalker) {
                self.ai_state = AiState::Chase;
                self.state_timer = 3.0;
            }
        }
    }

    pub fn replay_intro(&mut self, near: Option<Vec2>) {
        if let Some(p) = near {
            let pad = 140.0 * self.scale;
            self.pos = Vec2::new(
                p.x.clamp(self.bounds.0 + pad, (self.bounds.2 - pad).max(self.bounds.0 + pad)),
                p.y.clamp(self.bounds.1 + pad, (self.bounds.3 - pad).max(self.bounds.1 + pad)),
            );
        }
        self.grabbing = false;
        self.assembling = true;
        self.assemble_t = 0.0;
        self.vel = Vec2::new(0.0, 0.0);
        self.snap_legs();
    }

    fn next_rand(&mut self) -> f32 {
        let mut x = self.rng;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.rng = x;
        ((x >> 40) as f32) / ((1u32 << 24) as f32)
    }

    fn local_to_world(&self, local: Vec2) -> Vec2 {
        let c = self.heading.cos();
        let s = self.heading.sin();
        let sx = local.x * self.scale;
        let sy = local.y * self.scale;
        Vec2::new(self.pos.x + sx * c - sy * s, self.pos.y + sx * s + sy * c)
    }

    fn snap_legs(&mut self) {
        for i in 0..8 {
            let w = self.local_to_world(self.legs[i].rest_local);
            let leg = &mut self.legs[i];
            leg.foot = w;
            leg.step_from = w;
            leg.step_to = w;
            leg.stepping = false;
            leg.step_p = 1.0;
            leg.lift = 0.0;
        }
    }

    fn pick_wander_target(&mut self) {
        let pad = 140.0 * self.scale;
        let x0 = self.bounds.0 + pad;
        let x1 = (self.bounds.2 - pad).max(x0 + 1.0);
        let y0 = self.bounds.1 + pad;
        let y1 = (self.bounds.3 - pad).max(y0 + 1.0);
        // 40% chance to patrol near screen edges/corners like a real spider.
        if self.next_rand() < 0.40 {
            let edge = (self.next_rand() * 4.0) as u32 % 4;
            let t = self.next_rand();
            let off = self.next_rand() * 90.0;
            self.wander_target = match edge {
                0 => Vec2::new(lerp(x0, x1, t), y0 + off),
                1 => Vec2::new(lerp(x0, x1, t), y1 - off),
                2 => Vec2::new(x0 + off, lerp(y0, y1, t)),
                _ => Vec2::new(x1 - off, lerp(y0, y1, t)),
            };
        } else {
            self.wander_target = Vec2::new(lerp(x0, x1, self.next_rand()), lerp(y0, y1, self.next_rand()));
        }
    }

    pub fn update(&mut self, dt: f32, mouse: Vec2) -> Option<(i32, i32)> {
        self.step_triggered = false;
        self.shatter_triggered = false;
        if self.paused {
            return None;
        }
        let dt = dt.clamp(0.001, 0.05);
        self.time += dt;
        self.grab_cooldown = (self.grab_cooldown - dt).max(0.0);

        let m_vel = mouse.sub(self.prev_mouse).mul(1.0 / dt);
        let m_spd = m_vel.len();
        self.prev_mouse = mouse;
        // Smooth mouse velocity for predictive cursor tracking & gaze anticipation.
        let mv_blend = (1.0 - (-10.0 * dt).exp()).clamp(0.0, 1.0);
        self.mouse_vel_smooth = self.mouse_vel_smooth.lerp(m_vel, mv_blend);
        self.predicted_mouse = mouse.add(self.mouse_vel_smooth.mul(0.11));
        if m_spd < 45.0 {
            self.mouse_idle += dt;
        } else {
            self.mouse_idle = 0.0;
        }

        if self.assembling {
            self.assemble_t += dt;
            if self.assemble_t >= INTRO_DURATION {
                self.assembling = false;
            }
            self.snap_legs();
            self.build_batch(mouse);
            return None;
        }

        let to_m = mouse.sub(self.pos);
        let dist_m = to_m.len();
        let mut forced_cursor: Option<(i32, i32)> = None;

        // Opt-in cursor hijack (auto-releases after 1.6s or on sharp mouse tug).
        if self.grabbing {
            self.grab_timer -= dt;
            if !self.cursor_tug || self.grab_timer <= 0.0 || m_spd > 1450.0 {
                self.grabbing = false;
                self.grab_cooldown = 5.0;
                self.ai_state = AiState::Flee;
                self.state_timer = 1.1;
            } else {
                let d_g = self.grab_target.sub(self.pos);
                let des = d_g.norm().mul(260.0);
                self.vel = self.vel.lerp(des, (5.0 * dt).min(1.0));
                self.pos = self.pos.add(self.vel.mul(dt));
                let target_h = self.vel.x.atan2(-self.vel.y);
                self.heading = angle_lerp(self.heading, target_h, (7.5 * dt).min(1.0));
                let fang = self.local_to_world(Vec2::new(0.0, -98.0));
                forced_cursor = Some((fang.x as i32, fang.y as i32));
            }
        }

        if !self.grabbing {
            // Startle reflex when user flicks the mouse aggressively at the spider.
            if !matches!(self.mode, AiMode::Stalker | AiMode::Ambush)
                && dist_m < 145.0 * self.scale
                && m_spd > 1500.0
                && self.ai_state != AiState::Flee
            {
                self.ai_state = AiState::Flee;
                self.state_timer = 0.95 + self.next_rand() * 0.6;
            }

            // Ambush mode explodes from stillness when mouse gets within strike range!
            if self.mode == AiMode::Ambush && self.ai_state == AiState::Pause && dist_m < 360.0 * self.scale {
                self.ai_state = AiState::Chase;
                self.state_timer = 2.0;
            }

            self.state_timer -= dt;
            if self.state_timer <= 0.0 {
                match self.mode {
                    AiMode::Stalker => {
                        self.ai_state = AiState::Chase;
                        self.state_timer = 2.0;
                    }
                    AiMode::Ambush => {
                        if self.ai_state == AiState::Pause {
                            self.ai_state = AiState::Wander;
                            self.pick_wander_target();
                            self.state_timer = 3.2;
                        } else {
                            self.ai_state = AiState::Pause;
                            self.state_timer = 4.5;
                        }
                    }
                    AiMode::Autonomous => {
                        if self.ai_state == AiState::Wander {
                            self.ai_state = AiState::Pause;
                            self.state_timer = 1.3 + self.next_rand() * 2.1;
                        } else {
                            self.ai_state = AiState::Wander;
                            self.state_timer = 2.6 + self.next_rand() * 2.6;
                            self.pick_wander_target();
                        }
                    }
                    AiMode::PetHunter => {
                        let r = self.next_rand();
                        // Smarter brain: when user goes idle, creep over curiously; otherwise mix stalking & roaming.
                        if self.mouse_idle > 6.0 && dist_m > 160.0 * self.scale {
                            self.ai_state = AiState::Chase;
                            self.state_timer = 4.0;
                        } else if self.ai_state == AiState::Inspect {
                            self.ai_state = AiState::Wander;
                            self.state_timer = 3.0 + self.next_rand() * 2.8;
                            self.pick_wander_target();
                        } else if r < 0.62 {
                            self.ai_state = AiState::Chase;
                            self.state_timer = 3.2 + self.next_rand() * 2.4;
                        } else if r < 0.88 {
                            self.ai_state = AiState::Wander;
                            self.state_timer = 2.4 + self.next_rand() * 2.2;
                            self.pick_wander_target();
                        } else {
                            self.ai_state = AiState::Pause;
                            self.state_timer = 1.0 + self.next_rand() * 1.2;
                        }
                    }
                }
            }

            let mut des_vel = Vec2::new(0.0, 0.0);
            match self.ai_state {
                AiState::Chase => {
                    let stop_r = if self.mode == AiMode::Ambush || self.chaos { 78.0 } else { 128.0 } * self.scale;
                    if dist_m > stop_r {
                        let top = if self.chaos { 640.0 } else if self.mode == AiMode::Ambush { 520.0 } else { 360.0 };
                        let spd = lerp(130.0, top, ((dist_m - stop_r) / 340.0).clamp(0.0, 1.0));
                        des_vel = to_m.norm().mul(spd);
                    } else if self.cursor_tug && self.grab_cooldown <= 0.0 {
                        self.grabbing = true;
                        self.grab_timer = 1.6;
                        self.pick_wander_target();
                        self.grab_target = self.wander_target;
                    } else if self.mode == AiMode::PetHunter {
                        self.ai_state = AiState::Inspect;
                        self.state_timer = 1.8 + self.next_rand() * 1.2;
                    }
                }
                AiState::Inspect => {
                    if dist_m > 175.0 * self.scale {
                        self.ai_state = AiState::Chase;
                    } else if self.cursor_tug && self.grab_cooldown <= 0.0 && dist_m < 130.0 * self.scale {
                        self.grabbing = true;
                        self.grab_timer = 1.6;
                        self.pick_wander_target();
                        self.grab_target = self.wander_target;
                    } else {
                        let d = dist_m.max(1.0);
                        des_vel = Vec2::new(-to_m.y / d * 62.0, to_m.x / d * 62.0);
                    }
                }
                AiState::Flee => {
                    des_vel = to_m.norm().mul(-440.0);
                }
                AiState::Wander => {
                    let goal = self.perch_target.unwrap_or(self.wander_target);
                    let w = goal.sub(self.pos);
                    let wd = w.len();
                    if wd < 55.0 {
                        self.ai_state = AiState::Pause;
                        self.state_timer = 1.0 + self.next_rand() * 1.4;
                    } else {
                        let spd = (85.0 + wd * 0.45).min(235.0);
                        des_vel = w.norm().mul(spd);
                    }
                }
                AiState::Pause => {}
            }

            let accel = match self.ai_state {
                AiState::Flee => 6.8,
                AiState::Chase if self.mode == AiMode::Ambush => 8.5,
                _ => 4.2,
            };
            self.vel = self.vel.lerp(des_vel, (accel * dt).min(1.0));
            self.pos = self.pos.add(self.vel.mul(dt));

            // Soft desktop bounds.
            let pad = 85.0 * self.scale;
            if self.pos.x < self.bounds.0 + pad {
                self.pos.x = self.bounds.0 + pad;
                self.vel.x = self.vel.x.abs() * 0.4;
            } else if self.pos.x > self.bounds.2 - pad {
                self.pos.x = self.bounds.2 - pad;
                self.vel.x = -self.vel.x.abs() * 0.4;
            }
            if self.pos.y < self.bounds.1 + pad {
                self.pos.y = self.bounds.1 + pad;
                self.vel.y = self.vel.y.abs() * 0.4;
            } else if self.pos.y > self.bounds.3 - pad {
                self.pos.y = self.bounds.3 - pad;
                self.vel.y = -self.vel.y.abs() * 0.4;
            }

            // Smooth critically-damped heading spring (heading 0 = UP / -Y).
            let target_h = if self.vel.len() > 24.0 {
                self.vel.x.atan2(-self.vel.y)
            } else if (matches!(self.ai_state, AiState::Inspect | AiState::Chase)
                || self.mode == AiMode::Ambush
                || dist_m < 280.0 * self.scale)
                && dist_m > 18.0
            {
                let to_pred = self.predicted_mouse.sub(self.pos);
                to_pred.x.atan2(-to_pred.y)
            } else {
                self.heading
            };
            self.heading = self.heading_spring.step(target_h, dt);
        }

        // Decay transient IDE success/error animations back to calm idle.
        if self.ide_timer > 0.0 {
            self.ide_timer -= dt;
            if self.ide_timer <= 0.0 && matches!(self.ide_state, IdeState::Success | IdeState::Error) {
                self.ide_state = if self.perch_target.is_some() {
                    IdeState::IdeIdle
                } else {
                    IdeState::None
                };
            }
        }

        // Update animation pose blender smoothly from current behavior.
        let spd = self.vel.len();
        let target_pose = if self.chaos || self.ide_state == IdeState::Error {
            AnimPose::chaos()
        } else if self.ide_state == IdeState::Running {
            AnimPose::stalk()
        } else if self.ai_state == AiState::Flee || spd > 250.0 {
            AnimPose::sprint()
        } else if self.mode == AiMode::Ambush && self.ai_state == AiState::Pause {
            AnimPose::stalk()
        } else if self.ai_state == AiState::Inspect || self.mode == AiMode::Stalker {
            AnimPose::stalk()
        } else if spd > 32.0 {
            AnimPose::walk()
        } else {
            AnimPose::idle()
        };
        self.pose.blend_toward(target_pose, 6.5, dt);

        // Secondary motion: head tracks cursor FIRST, abdomen lags behind turns & acceleration!
        let to_pred = self.predicted_mouse.sub(self.pos);
        let raw_head_rel = if to_pred.len() > 20.0 {
            wrap_angle(to_pred.x.atan2(-to_pred.y) - self.heading).clamp(-0.55, 0.55)
        } else {
            0.0
        };
        self.head_yaw_spring.step(raw_head_rel, dt);

        // Abdomen rotational lag opposes angular velocity for organic whip/follow-through.
        let target_abd_yaw = (-self.heading_spring.vel * 0.14).clamp(-0.34, 0.34);
        self.abdomen_yaw_spring.step(target_abd_yaw, dt);

        // Abdomen inertia lags opposite to body acceleration.
        let accel_vec = self.vel.sub(self.prev_vel).mul(1.0 / dt);
        self.prev_vel = self.vel;
        let lag_target = Vec2::new(
            (-accel_vec.x * 0.008).clamp(-10.0, 10.0),
            (-accel_vec.y * 0.008).clamp(-10.0, 10.0),
        );
        self.abdomen_lag_spring.step(lag_target, dt);

        // Body bounce/crouch spring settles toward breathing + crouch offset.
        let breath_wave = (self.time * self.pose.breathe_hz).sin() * self.pose.bob_amp * self.scale;
        let bounce_target = breath_wave + self.pose.crouch * 4.5 * self.scale;
        self.body_bounce_spring.step(bounce_target, dt);

        // Eye gaze unit vector pointing toward predicted cursor in local space.
        let gaze_dir = to_pred.norm();
        self.gaze_spring.step(gaze_dir, dt);

        self.update_gait(dt);

        // Secret visual-only Chaos Mode: blood splatters, claw gashes, cursor shattering, feral speed.
        if self.chaos {
            self.chaos_timer -= dt;
            if self.chaos_timer <= 0.0 {
                self.chaos_timer = lerp(0.24, 0.55, self.next_rand());
                let rx = self.pos.x + lerp(-130.0, 130.0, self.next_rand());
                let ry = self.pos.y + lerp(-130.0, 130.0, self.next_rand());
                self.spawn_stain(Vec2::new(rx, ry));
                if self.next_rand() < 0.62 {
                    self.shatter_cursor(mouse);
                    self.spawn_stain(mouse);
                    self.spawn_gash(mouse);
                }
            }
            for st in &mut self.stains {
                st.alpha = (st.alpha - dt * 0.035).max(0.0);
            }
            self.stains.retain(|st| st.alpha > 0.04);
            for sh in &mut self.shards {
                sh.vel.y += 640.0 * dt;
                sh.pos = sh.pos.add(sh.vel.mul(dt));
                sh.angle += sh.spin * dt;
                sh.life -= dt;
            }
            self.shards.retain(|sh| sh.life > 0.0);
            for g in &mut self.gashes {
                g.life -= dt * 0.85;
            }
            self.gashes.retain(|g| g.life > 0.0);
        }

        // Update detached worker cursors:
        //   Searching -> burst down to taskbar/Start search bar and dart around
        //   Running   -> swoop up to the editor & scribble like coding bees
        //   otherwise -> fly back home and merge into the spider's body
        let searching = self.ide_state == IdeState::Searching;
        let working = self.ide_state == IdeState::Running;
        let active_mission = searching || working;
        let taskbar_target = Vec2::new(
            (self.bounds.0 + self.bounds.2) * 0.5,
            (self.bounds.3 - 34.0).max(self.bounds.1 + 100.0),
        );
        let work_target = if searching {
            taskbar_target
        } else {
            self.perch_target
                .unwrap_or_else(|| self.pos.add(Vec2::new(140.0 * self.scale, -80.0 * self.scale)))
        };
        for (i, w) in self.workers.iter_mut().enumerate() {
            let phase = self.time * (if searching { 7.5 } else { 4.5 }) + i as f32 * 1.05;
            w.phase = phase;
            if active_mission && !w.active {
                w.active = true;
                w.pos = self.pos;
                w.vel = Vec2::new(0.0, 0.0);
            }
            if !w.active {
                continue;
            }
            let dest = if active_mission {
                if searching {
                    Vec2::new(
                        work_target.x + phase.cos() * (80.0 + (i % 3) as f32 * 28.0),
                        work_target.y + (phase * 1.9).sin() * 18.0,
                    )
                } else {
                    Vec2::new(
                        work_target.x + phase.cos() * (56.0 + (i % 3) as f32 * 22.0) * self.scale,
                        work_target.y + (phase * 1.7).sin() * 34.0 * self.scale + (i as f32 - 2.5) * 14.0,
                    )
                }
            } else {
                self.pos
            };
            let to_d = dest.sub(w.pos);
            let dist_d = to_d.len();
            if !active_mission && dist_d < 18.0 * self.scale {
                w.active = false;
                continue;
            }
            let accel = to_d.mul(18.0).sub(w.vel.mul(6.5));
            w.vel = w.vel.add(accel.mul(dt));
            w.pos = w.pos.add(w.vel.mul(dt));
            if w.vel.len() > 8.0 {
                w.angle = w.vel.y.atan2(w.vel.x) + PI * 0.5;
            }
        }

        // Scurrying stray micro-cursors beneath/behind the body.
        for st in &mut self.strays {
            st.ox += (self.time * 2.6 + st.phase).sin() * 18.0 * dt;
            st.oy += (self.time * 2.2 + st.phase * 1.4).cos() * 18.0 * dt;
            let r_s = st.ox.hypot(st.oy - 45.0);
            if r_s > 170.0 {
                st.ox *= 1.0 - 1.5 * dt;
                st.oy = lerp(st.oy, 45.0, 1.5 * dt);
            }
        }

        self.build_batch(mouse);
        forced_cursor
    }

    fn update_gait(&mut self, dt: f32) {
        let cur_spd = self.vel.len();
        let mut group_busy = [false, false];
        for leg in &self.legs {
            if leg.stepping {
                group_busy[leg.gait_group] = true;
            }
        }

        let step_thresh = (44.0 - self.pose.crouch * 6.0).max(32.0) * self.scale;
        let max_stretch = 108.0 * self.scale;
        let yaw_vel = self.heading_spring.vel;

        for i in 0..8 {
            let local_rest = self.legs[i].rest_local;
            // Predict future foot position from BOTH linear velocity and angular turning rate.
            let c = self.heading.cos();
            let s = self.heading.sin();
            let rx = local_rest.x * self.scale;
            let ry = local_rest.y * self.scale;
            let world_offset = Vec2::new(rx * c - ry * s, rx * s + ry * c);
            let tang_vel = Vec2::new(-yaw_vel * world_offset.y, yaw_vel * world_offset.x);
            let lead_t = (cur_spd / 300.0).clamp(0.0, 1.0) * 0.16;
            let pred = self.pos.add(world_offset).add(self.vel.add(tang_vel).mul(lead_t));
            let jitter_x = lerp(-6.0, 6.0, self.next_rand()) * self.scale;
            let jitter_y = lerp(-6.0, 6.0, self.next_rand()) * self.scale;

            let leg = &mut self.legs[i];
            if leg.stepping {
                leg.step_p += dt / leg.step_dur.max(0.055);
                if leg.step_p >= 1.0 {
                    leg.step_p = 1.0;
                    leg.stepping = false;
                    leg.foot = leg.step_to;
                    leg.lift = 0.0;
                    self.step_triggered = true;
                    // Subtle cushioned landing recoil on the body spring!
                    self.body_bounce_spring.impulse(28.0 * self.scale);
                } else {
                    let u = smootherstep(leg.step_p);
                    leg.foot = leg.step_from.lerp(leg.step_to, u);
                    // Asymmetric lift curve: crisp quick lift, slightly cushioned descent.
                    let lift_curve = (leg.step_p.powf(0.72) * PI).sin();
                    leg.lift = lift_curve * 26.0 * self.pose.lift_scale * self.scale;
                }
            } else {
                let err = leg.foot.sub(pred).len();
                let other_grp = 1 - leg.gait_group;
                if (err > step_thresh && !group_busy[other_grp]) || err > max_stretch {
                    leg.stepping = true;
                    leg.step_p = 0.0;
                    leg.step_from = leg.foot;
                    leg.step_to = Vec2::new(pred.x + jitter_x, pred.y + jitter_y);
                    leg.step_dur = (0.155 - cur_spd * 0.00018).clamp(0.080, 0.165);
                    group_busy[leg.gait_group] = true;
                    self.step_triggered = true;
                }
            }
        }
    }

    fn build_batch(&mut self, mouse: Vec2) {
        self.instances.clear();
        self.shadows.clear();
        self.ghosts.clear();
        self.silk = None;

        let spd = self.vel.len();
        // Sprint afterimage trail when lunging (Ambush) or fleeing.
        if spd > 240.0 && !self.assembling {
            let dir = self.vel.norm();
            for k in 1..=3 {
                let back = dir.mul(-(k as f32) * 26.0 * self.scale);
                self.ghosts.push(GhostPulse {
                    pos: self.pos.add(back),
                    radius: (62.0 - k as f32 * 8.0) * self.scale,
                    alpha: (0.28 - k as f32 * 0.07) * ((spd - 240.0) / 260.0).clamp(0.2, 1.0),
                });
            }
        }

        // Eerie silk dragline shot toward the cursor during grabs or close stalking.
        if !self.assembling && (self.grabbing || (self.mode != AiMode::Autonomous && mouse.sub(self.pos).len() < 260.0 * self.scale && matches!(self.ai_state, AiState::Chase | AiState::Inspect))) {
            let fang = self.local_to_world(Vec2::new(0.0, -96.0));
            let a = if self.grabbing { 0.88 } else { 0.36 };
            self.silk = Some(SilkLine { a: fang, b: mouse, alpha: a });
        }

        let asm_body = if self.assembling {
            smootherstep(self.assemble_t / 0.95)
        } else {
            1.0
        };
        let breathe = 1.0 + 0.025 * (self.time * self.pose.breathe_hz).sin();
        let body_bob = self.body_bounce_spring.val;
        let abd_lag = self.abdomen_lag_spring.val();
        let abd_yaw = self.abdomen_yaw_spring.val;
        let head_yaw = self.head_yaw_spring.val;
        let gaze = self.gaze_spring.val();

        // 1. Dark ambient body shadow + larger menacing core footprint.
        self.shadows.push(ShadowBlob {
            pos: Vec2::new(
                self.pos.x + abd_lag.x * 0.5 - 10.0 * self.scale,
                self.pos.y + abd_lag.y * 0.5 + 24.0 * self.scale + body_bob * 0.35,
            ),
            rx: 82.0 * self.scale * asm_body,
            ry: 102.0 * self.scale * asm_body,
            alpha: 0.48 * asm_body,
        });

        // 2. 8 sweeping serrated cursor IK legs (32 overlapping cursors per leg!).
        for i in 0..8 {
            let leg = self.legs[i];
            let leg_ext = if self.assembling {
                let delay = 0.56 + leg.idx as f32 * 0.13;
                smootherstep((self.assemble_t - delay) / 0.34)
            } else {
                1.0
            };
            if leg_ext <= 0.02 {
                continue;
            }

            let root = self.local_to_world(leg.root_local);
            let foot = root.lerp(leg.foot, leg_ext);
            let l1 = leg.l1 * self.scale;
            let l2 = leg.l2 * self.scale;
            let knee = solve_ik_2bone(root, foot, l1, l2, leg.bend_sign, leg.lift * 0.85);

            // Independent organic leg micro-twitch spasm (sharply spiked wave).
            let twitch_raw = (self.time * (1.7 + leg.idx as f32 * 0.37) + leg.idx as f32 * 2.1).sin();
            let twitch = twitch_raw.max(0.0).powi(12) * (if self.chaos { 14.0 } else { 6.5 }) * self.scale;

            // Double-curved S-sweep: bowed femur control point + bowed tibia-tarsus control point.
            let f_seg = knee.sub(root);
            let flen = f_seg.len().max(1e-4);
            let f_perp = Vec2::new(-f_seg.y / flen, f_seg.x / flen).mul(leg.bend_sign);
            let f_bow = (14.0 * self.scale).min(flen * 0.16) + twitch * 0.4;
            let f_ctrl = root.lerp(knee, 0.5).add(f_perp.mul(f_bow));

            let mid = knee.lerp(foot, 0.52);
            let seg = foot.sub(knee);
            let slen = seg.len().max(1e-4);
            let mut perp = Vec2::new(-seg.y / slen, seg.x / slen);
            let rk = knee.sub(root);
            if perp.x * rk.x + perp.y * rk.y < 0.0 {
                perp = perp.mul(-1.0);
            }
            let bow = (24.0 * self.scale).min(slen * 0.17)
                + (self.time * 2.3 + leg.idx as f32).sin() * 4.5 * self.scale
                + twitch;
            let ctrl = Vec2::new(
                mid.x + perp.x * bow,
                mid.y + perp.y * bow - leg.lift * 0.30,
            );

            let split = 0.42f32;
            for j in 0..LEG_CURSORS {
                let u = j as f32 / (LEG_CURSORS - 1) as f32;
                let (pt, tang) = if u <= split {
                    let s = u / split;
                    let om = 1.0 - s;
                    let pt = Vec2::new(
                        om * om * root.x + 2.0 * om * s * f_ctrl.x + s * s * knee.x,
                        om * om * root.y + 2.0 * om * s * f_ctrl.y + s * s * knee.y,
                    );
                    let tx = 2.0 * om * (f_ctrl.x - root.x) + 2.0 * s * (knee.x - f_ctrl.x);
                    let ty = 2.0 * om * (f_ctrl.y - root.y) + 2.0 * s * (knee.y - f_ctrl.y);
                    (pt, ty.atan2(tx))
                } else {
                    let s = (u - split) / (1.0 - split);
                    let om = 1.0 - s;
                    let pt = Vec2::new(
                        om * om * knee.x + 2.0 * om * s * ctrl.x + s * s * foot.x,
                        om * om * knee.y + 2.0 * om * s * ctrl.y + s * s * foot.y,
                    );
                    let tx = 2.0 * om * (ctrl.x - knee.x) + 2.0 * s * (foot.x - ctrl.x);
                    let ty = 2.0 * om * (ctrl.y - knee.y) + 2.0 * s * (foot.y - ctrl.y);
                    (pt, ty.atan2(tx))
                };
                // Jagged serrated sawtooth scale variation along each appendage.
                let sawtooth = if j % 2 == 0 { 1.13 } else { 0.88 };
                let size = lerp(37.0, 13.0, u.powf(0.70)) * sawtooth * self.scale;
                let shiv = (self.time * 14.0 + j as f32 * 0.65 + leg.idx as f32).sin() * 0.075;
                self.instances.push(CursorInstance {
                    pos: pt,
                    size,
                    angle: tang + PI * 0.5 + shiv,
                    alpha: leg_ext,
                    kind: SpriteKind::Normal,
                });
                // Razor-thorn spikes jutting off femur, knee & tibia ridges.
                if j == 12 || j == 20 || j == 28 {
                    let thorn_pos = Vec2::new(
                        pt.x + perp.x * 18.0 * self.scale,
                        pt.y + perp.y * 18.0 * self.scale,
                    );
                    self.instances.push(CursorInstance {
                        pos: thorn_pos,
                        size: lerp(22.0, 15.0, u) * self.scale,
                        angle: tang + PI * 0.22 * leg.bend_sign,
                        alpha: leg_ext,
                        kind: SpriteKind::Fang,
                    });
                }
                if j % 5 == 0 {
                    let sh_off = (13.0 + leg.lift * 0.6) * self.scale;
                    self.shadows.push(ShadowBlob {
                        pos: Vec2::new(pt.x - sh_off * 0.4, pt.y + sh_off),
                        rx: size * 0.48,
                        ry: size * 0.36,
                        alpha: 0.22 * leg_ext,
                    });
                }
            }
        }

        // 3. Long curved scythe fang mandibles (chelicerae) tracking cursor with head yaw & bite sync.
        if asm_body > 0.35 {
            let aggro = if self.chaos || self.speaking {
                1.35
            } else {
                self.pose.aggro
            };
            let snap_rate = if self.speaking { 16.0 } else if self.chaos { 11.0 } else { 5.8 };
            let snap = ((self.time * snap_rate).sin() * 0.5 + 0.5) * 0.38 * aggro;
            let hc = (self.heading + head_yaw).cos();
            let hs = (self.heading + head_yaw).sin();
            for side in [-1.0f32, 1.0f32] {
                for j in 0..8 {
                    let u = j as f32 / 7.0;
                    // Curve outward then hook brutally inward like twin scythes.
                    let curve = (u * PI).sin() * 20.0;
                    let fx = side * (16.0 + curve - u * 12.0) * self.scale * (1.0 + snap * (1.0 - u * 0.4));
                    let fy = (-66.0 - u * 64.0) * self.scale;
                    let w = Vec2::new(
                        self.pos.x + fx * hc - fy * hs,
                        self.pos.y + fx * hs + fy * hc + body_bob * 0.5,
                    );
                    self.instances.push(CursorInstance {
                        pos: w,
                        size: lerp(28.0, 14.0, u) * self.scale,
                        angle: self.heading + head_yaw + side * (-0.42 + u * 0.88) + PI * 0.06,
                        alpha: asm_body,
                        kind: SpriteKind::Fang,
                    });
                }
            }
        }

        // 4. Scurrying stray micro-cursors trailing beneath/behind the body.
        for st in &self.strays {
            let w = self.local_to_world(Vec2::new(st.ox, st.oy));
            let rot = self.heading + (self.time * 5.0 + st.phase).sin() * 0.45;
            self.instances.push(CursorInstance {
                pos: w,
                size: st.size * self.scale,
                angle: rot,
                alpha: 0.85 * asm_body,
                kind: SpriteKind::Normal,
            });
        }

        // 5. Eldritch 3-layer orbital cursor swarm (counter-rotating core + pulsing outer spines).
        let ac = (self.heading + abd_yaw).cos();
        let as_ = (self.heading + abd_yaw).sin();
        let hc = (self.heading + head_yaw * 0.45).cos();
        let hs = (self.heading + head_yaw * 0.45).sin();
        let chaos_mul = if self.chaos { 2.35 } else { 1.0 };
        for seed in &self.body_seeds {
            // Deterministic orbital swirl per layer.
            let orbit_ang = self.time * seed.spin_rate * chaos_mul;
            let oc = orbit_ang.cos();
            let os = orbit_ang.sin();
            let ox = seed.lx * oc - seed.ly * os * 0.35;
            let oy = seed.lx * os * 0.35 + seed.ly * oc;
            // Blend between pure sculpted body and subtle orbital drift so silhouette stays fierce.
            let drift_mix = match seed.layer {
                0 => 0.22,
                1 => 0.12,
                _ => 0.08,
            };
            let bx = lerp(seed.lx, ox, drift_mix);
            let by = lerp(seed.ly, oy, drift_mix);

            // Outer fringe shards periodically lunge outward and retract like breathing spines.
            let radial_flare = if seed.layer == 2 {
                let p = (self.time * 2.8 * chaos_mul + seed.phase).sin().max(0.0).powi(4);
                1.0 + p * (if self.chaos { 0.34 } else { 0.14 })
            } else {
                1.0
            };

            let jitter_x = (self.time * 9.5 + seed.phase).sin() * 2.4 * chaos_mul;
            let jitter_y = (self.time * 8.2 + seed.phase * 1.3).cos() * 2.4 * chaos_mul;
            let sx = (bx * breathe * radial_flare + jitter_x + seed.scatter_x * (1.0 - asm_body)) * self.scale;
            let sy = (by * breathe * radial_flare + jitter_y + seed.scatter_y * (1.0 - asm_body)) * self.scale;

            let w = if seed.ly > 0.0 {
                Vec2::new(
                    self.pos.x + abd_lag.x + sx * ac - sy * as_,
                    self.pos.y + abd_lag.y + sx * as_ + sy * ac + body_bob,
                )
            } else {
                Vec2::new(
                    self.pos.x + sx * hc - sy * hs,
                    self.pos.y + sx * hs + sy * hc + body_bob * 0.7,
                )
            };
            let shiv = (self.time * 10.5 * chaos_mul + seed.phase).sin() * 0.09;
            let seg_yaw = if seed.ly > 0.0 { abd_yaw } else { head_yaw * 0.45 };
            let accent_pulse = seed.is_accent
                && (self.chaos || (self.time * 2.1 + seed.phase).sin() > 0.25);
            self.instances.push(CursorInstance {
                pos: w,
                size: seed.base_size * self.scale,
                angle: self.heading + seg_yaw + seed.rot_off + orbit_ang * 0.18 + shiv,
                alpha: asm_body,
                kind: if accent_pulse { SpriteKind::Fang } else { SpriteKind::Normal },
            });
        }

        // 6. Terrifying 8-eye predator cluster tracking the predicted cursor with pulsing glare.
        if asm_body > 0.65 {
            let eye_alpha = ((asm_body - 0.65) / 0.35).clamp(0.0, 1.0);
            let pulse = (0.92 + 0.14 * (self.time * 4.8).sin()) * self.pose.eye_dilate;
            let hc = (self.heading + head_yaw).cos();
            let hs = (self.heading + head_yaw).sin();
            let eyes: [(f32, f32, f32); 8] = [
                (-12.0, -56.0, 12.0),
                (12.0, -56.0, 12.0),
                (-25.0, -48.0, 8.0),
                (25.0, -48.0, 8.0),
                (-8.0, -68.0, 7.0),
                (8.0, -68.0, 7.0),
                (-31.0, -39.0, 5.5),
                (31.0, -39.0, 5.5),
            ];
            for (ex, ey, es) in eyes {
                let lx = ex * self.scale;
                let ly = ey * self.scale;
                // Subtle gaze shift toward predicted cursor makes the eyes feel alive.
                let w = Vec2::new(
                    self.pos.x + lx * hc - ly * hs + gaze.x * 2.2 * self.scale,
                    self.pos.y + lx * hs + ly * hc + body_bob * 0.6 + gaze.y * 2.2 * self.scale,
                );
                self.instances.push(CursorInstance {
                    pos: w,
                    size: es * pulse * self.scale,
                    angle: 0.0,
                    alpha: eye_alpha,
                    kind: SpriteKind::Eye,
                });
            }
        }

        // 6b. Detached coding worker cursors (bright, larger + silk tether back to body!).
        for (i, w) in self.workers.iter().enumerate() {
            if !w.active {
                continue;
            }
            self.instances.push(CursorInstance {
                pos: w.pos,
                size: 32.0 * self.scale,
                angle: w.angle,
                alpha: 1.0,
                kind: if i % 2 == 0 { SpriteKind::Fang } else { SpriteKind::Normal },
            });
        }
    }

    pub fn visual_bounds(&self) -> (i32, i32, i32, i32) {
        let pad = (46.0 * self.scale).ceil() as i32;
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
        for s in &self.shadows {
            min_x = min_x.min(s.pos.x - s.rx);
            min_y = min_y.min(s.pos.y - s.ry);
            max_x = max_x.max(s.pos.x + s.rx);
            max_y = max_y.max(s.pos.y + s.ry);
        }
        for g in &self.ghosts {
            min_x = min_x.min(g.pos.x - g.radius);
            min_y = min_y.min(g.pos.y - g.radius);
            max_x = max_x.max(g.pos.x + g.radius);
            max_y = max_y.max(g.pos.y + g.radius);
        }
        if let Some(silk) = self.silk {
            min_x = min_x.min(silk.a.x).min(silk.b.x);
            min_y = min_y.min(silk.a.y).min(silk.b.y);
            max_x = max_x.max(silk.a.x).max(silk.b.x);
            max_y = max_y.max(silk.a.y).max(silk.b.y);
        }
        if self.chaos {
            for st in &self.stains {
                min_x = min_x.min(st.pos.x - st.radius);
                min_y = min_y.min(st.pos.y - st.radius);
                max_x = max_x.max(st.pos.x + st.radius);
                max_y = max_y.max(st.pos.y + st.radius + st.drip_len);
            }
            for sh in &self.shards {
                min_x = min_x.min(sh.pos.x - sh.size);
                min_y = min_y.min(sh.pos.y - sh.size);
                max_x = max_x.max(sh.pos.x + sh.size);
                max_y = max_y.max(sh.pos.y + sh.size);
            }
            for g in &self.gashes {
                min_x = min_x.min(g.pos.x - g.len * 0.6);
                min_y = min_y.min(g.pos.y - g.len * 0.6);
                max_x = max_x.max(g.pos.x + g.len * 0.6);
                max_y = max_y.max(g.pos.y + g.len * 0.6);
            }
        }
        (
            min_x.floor() as i32 - pad,
            min_y.floor() as i32 - pad,
            max_x.ceil() as i32 + pad,
            max_y.ceil() as i32 + pad,
        )
    }
}

pub fn solve_ik_2bone(
    root: Vec2,
    target: Vec2,
    l1: f32,
    l2: f32,
    bend_sign: f32,
    lift_y: f32,
) -> Vec2 {
    let delta = target.sub(root);
    let max_r = (l1 + l2 - 2.0).max(1.0);
    let min_r = (l1 - l2).abs() + 4.0;
    let d = delta.len().clamp(min_r, max_r);
    let base_a = delta.y.atan2(delta.x);
    let cos_a = ((l1 * l1 + d * d - l2 * l2) / (2.0 * l1 * d)).clamp(-1.0, 1.0);
    let knee_a = base_a + bend_sign * cos_a.acos();
    Vec2::new(
        root.x + knee_a.cos() * l1,
        root.y + knee_a.sin() * l1 - lift_y,
    )
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn smootherstep(t: f32) -> f32 {
    let c = t.clamp(0.0, 1.0);
    c * c * c * (c * (c * 6.0 - 15.0) + 10.0)
}

fn angle_wrap(mut a: f32) -> f32 {
    while a > PI {
        a -= TAU;
    }
    while a < -PI {
        a += TAU;
    }
    a
}

fn angle_lerp(a: f32, b: f32, t: f32) -> f32 {
    a + angle_wrap(b - a) * t
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ik_respects_bone_lengths() {
        let root = Vec2::new(0.0, 0.0);
        let target = Vec2::new(80.0, 0.0);
        let knee = solve_ik_2bone(root, target, 50.0, 50.0, 1.0, 0.0);
        assert!((knee.sub(root).len() - 50.0).abs() < 0.2);
        assert!((target.sub(knee).len() - 50.0).abs() < 0.2);
    }

    #[test]
    fn swarm_assembles_over_600_cursors() {
        let bounds = (0.0, 0.0, 1920.0, 1080.0);
        let mut sim = SpiderSim::new(Vec2::new(960.0, 540.0), bounds);
        for _ in 0..160 {
            sim.update(1.0 / 60.0, Vec2::new(960.0, 540.0));
        }
        // 8*40 legs + 24 thorns + 16 fangs + 14 strays + 240 body + 8 eyes = 622 cursors.
        assert_eq!(sim.instances.len(), 622);
        assert!(sim.pos.x >= bounds.0 && sim.pos.x <= bounds.2);
    }

    #[test]
    fn chaos_mode_stays_finite_and_cleans_up() {
        let bounds = (0.0, 0.0, 1920.0, 1080.0);
        let mut sim = SpiderSim::new(Vec2::new(960.0, 540.0), bounds);
        sim.toggle_chaos(Vec2::new(960.0, 540.0));
        assert!(sim.chaos);
        for _ in 0..180 {
            sim.update(1.0 / 60.0, Vec2::new(900.0, 500.0));
        }
        assert!(sim.pos.x.is_finite() && sim.pos.y.is_finite());
        sim.toggle_chaos(Vec2::new(960.0, 540.0));
        assert!(!sim.chaos);
        assert!(sim.stains.is_empty() && sim.shards.is_empty() && sim.gashes.is_empty());
    }
}
