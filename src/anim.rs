use crate::sim::{Vec2};
use std::f32::consts::{PI, TAU};

/// Wrap any angle into `[-PI, PI]`.
pub fn wrap_angle(mut a: f32) -> f32 {
    if !a.is_finite() {
        return 0.0;
    }
    while a > PI {
        a -= TAU;
    }
    while a < -PI {
        a += TAU;
    }
    a
}

/// Critically-damped / configurable 1D spring using semi-implicit Euler.
/// Frame-rate independent and numerically clamped for stability.
#[derive(Clone, Copy, Debug)]
pub struct Spring1D {
    pub val: f32,
    pub vel: f32,
    pub omega: f32, // natural frequency (rad/s)
    pub zeta: f32,  // damping ratio (1.0 = critical, <1.0 = bouncy, >1.0 = overdamped)
}

impl Spring1D {
    pub const fn new(initial: f32, omega: f32, zeta: f32) -> Self {
        Self {
            val: initial,
            vel: 0.0,
            omega,
            zeta,
        }
    }

    pub fn step(&mut self, target: f32, dt: f32) -> f32 {
        let dt = dt.clamp(0.0, 0.05);
        if dt <= 0.0 {
            return self.val;
        }
        // Closed-form-like clamped substeps for rock-solid stability even at high omega.
        let substeps = 2;
        let h = dt / substeps as f32;
        let w2 = self.omega * self.omega;
        let c = 2.0 * self.zeta * self.omega;
        for _ in 0..substeps {
            let err = target - self.val;
            let acc = w2 * err - c * self.vel;
            self.vel = (self.vel + acc * h).clamp(-10_000.0, 10_000.0);
            self.val += self.vel * h;
        }
        if !self.val.is_finite() || !self.vel.is_finite() {
            self.val = target;
            self.vel = 0.0;
        }
        self.val
    }

    pub fn impulse(&mut self, dv: f32) {
        self.vel = (self.vel + dv).clamp(-10_000.0, 10_000.0);
    }
}

/// Shortest-arc angular damped spring (never wraps the long way across ±PI).
#[derive(Clone, Copy, Debug)]
pub struct SpringAngle {
    pub val: f32,
    pub vel: f32,
    pub omega: f32,
    pub zeta: f32,
}

impl SpringAngle {
    pub const fn new(initial: f32, omega: f32, zeta: f32) -> Self {
        Self {
            val: initial,
            vel: 0.0,
            omega,
            zeta,
        }
    }

    pub fn step(&mut self, target: f32, dt: f32) -> f32 {
        let dt = dt.clamp(0.0, 0.05);
        if dt <= 0.0 {
            return self.val;
        }
        let substeps = 2;
        let h = dt / substeps as f32;
        let w2 = self.omega * self.omega;
        let c = 2.0 * self.zeta * self.omega;
        for _ in 0..substeps {
            let err = wrap_angle(target - self.val);
            let acc = w2 * err - c * self.vel;
            self.vel = (self.vel + acc * h).clamp(-40.0, 40.0);
            self.val = wrap_angle(self.val + self.vel * h);
        }
        if !self.val.is_finite() || !self.vel.is_finite() {
            self.val = wrap_angle(target);
            self.vel = 0.0;
        }
        self.val
    }
}

/// 2D damped spring built from two independent `Spring1D` axes.
#[derive(Clone, Copy, Debug)]
pub struct Spring2D {
    pub x: Spring1D,
    pub y: Spring1D,
}

impl Spring2D {
    pub const fn new(initial: Vec2, omega: f32, zeta: f32) -> Self {
        Self {
            x: Spring1D::new(initial.x, omega, zeta),
            y: Spring1D::new(initial.y, omega, zeta),
        }
    }

    pub fn step(&mut self, target: Vec2, dt: f32) -> Vec2 {
        Vec2::new(self.x.step(target.x, dt), self.y.step(target.y, dt))
    }

    pub fn val(&self) -> Vec2 {
        Vec2::new(self.x.val, self.y.val)
    }

    pub fn impulse(&mut self, dv: Vec2) {
        self.x.impulse(dv.x);
        self.y.impulse(dv.y);
    }
}

/// Blended organic posture weights driven smoothly by the spider's current behavior.
#[derive(Clone, Copy, Debug)]
pub struct AnimPose {
    pub crouch: f32,      // 0 = upright, 1 = low predatory crouch
    pub bob_amp: f32,     // vertical breathing/walking oscillation amplitude
    pub lift_scale: f32,  // foot swing lift multiplier
    pub aggro: f32,       // fang widen + tremor intensity
    pub eye_dilate: f32,  // eye pulse/dilation multiplier
    pub breathe_hz: f32,  // breathing frequency
}

impl AnimPose {
    pub const fn idle() -> Self {
        Self {
            crouch: 0.10,
            bob_amp: 2.2,
            lift_scale: 0.85,
            aggro: 0.35,
            eye_dilate: 0.96,
            breathe_hz: 2.6,
        }
    }

    pub const fn walk() -> Self {
        Self {
            crouch: 0.25,
            bob_amp: 4.5,
            lift_scale: 1.05,
            aggro: 0.55,
            eye_dilate: 1.02,
            breathe_hz: 3.8,
        }
    }

    pub const fn stalk() -> Self {
        Self {
            crouch: 0.72,
            bob_amp: 2.8,
            lift_scale: 1.25,
            aggro: 0.95,
            eye_dilate: 1.12,
            breathe_hz: 4.6,
        }
    }

    pub const fn sprint() -> Self {
        Self {
            crouch: 0.55,
            bob_amp: 7.0,
            lift_scale: 1.48,
            aggro: 1.25,
            eye_dilate: 1.22,
            breathe_hz: 6.4,
        }
    }

    pub const fn chaos() -> Self {
        Self {
            crouch: 0.65,
            bob_amp: 8.5,
            lift_scale: 1.60,
            aggro: 1.55,
            eye_dilate: 1.38,
            breathe_hz: 8.2,
        }
    }

    pub fn blend_toward(&mut self, target: Self, rate: f32, dt: f32) {
        let t = (1.0 - (-rate * dt.clamp(0.0, 0.05)).exp()).clamp(0.0, 1.0);
        self.crouch += (target.crouch - self.crouch) * t;
        self.bob_amp += (target.bob_amp - self.bob_amp) * t;
        self.lift_scale += (target.lift_scale - self.lift_scale) * t;
        self.aggro += (target.aggro - self.aggro) * t;
        self.eye_dilate += (target.eye_dilate - self.eye_dilate) * t;
        self.breathe_hz += (target.breathe_hz - self.breathe_hz) * t;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spring_converges_without_overshoot_when_critical() {
        let mut s = Spring1D::new(0.0, 12.0, 1.0);
        let mut max_val = 0.0f32;
        for _ in 0..180 {
            let v = s.step(100.0, 1.0 / 60.0);
            max_val = max_val.max(v);
        }
        assert!((s.val - 100.0).abs() < 0.5);
        assert!(max_val <= 101.0);
    }

    #[test]
    fn spring_angle_takes_shortest_arc_across_pi() {
        let mut a = SpringAngle::new(PI - 0.1, 14.0, 1.0);
        for _ in 0..90 {
            a.step(-PI + 0.1, 1.0 / 60.0);
        }
        assert!(wrap_angle(a.val - (-PI + 0.1)).abs() < 0.05);
    }

    #[test]
    fn spring_survives_zero_and_huge_dt() {
        let mut s = Spring1D::new(5.0, 10.0, 0.9);
        assert_eq!(s.step(10.0, 0.0), 5.0);
        let v = s.step(10.0, 999.0);
        assert!(v.is_finite());
    }

    #[test]
    fn pose_blends_smoothly() {
        let mut p = AnimPose::idle();
        let target = AnimPose::chaos();
        p.blend_toward(target, 6.0, 1.0 / 60.0);
        assert!(p.crouch > AnimPose::idle().crouch && p.crouch < target.crouch);
        assert!(p.eye_dilate > AnimPose::idle().eye_dilate && p.eye_dilate < target.eye_dilate);
    }
}
