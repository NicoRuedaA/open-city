//! Muelle amortiguado en forma cerrada (exacto para cualquier paso de tiempo, port de `FloatSpring.cs`).

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct FloatSpring {
    pub value: f32,
    pub velocity: f32,
}

impl FloatSpring {
    pub fn new(value: f32) -> Self {
        Self {
            value,
            velocity: 0.0,
        }
    }

    pub fn step(&mut self, target: f32, frequency_hz: f32, damping_ratio: f32, dt: f32) -> f32 {
        self.value = Self::step_value(
            self.value,
            &mut self.velocity,
            target,
            frequency_hz,
            damping_ratio,
            dt,
        );
        self.value
    }

    pub fn step_value(
        mut value: f32,
        velocity: &mut f32,
        target: f32,
        frequency_hz: f32,
        damping_ratio: f32,
        dt: f32,
    ) -> f32 {
        let h = dt.clamp(0.0, 0.05);
        if h <= 0.0 {
            return value;
        }
        let omega = std::f32::consts::TAU * frequency_hz.max(0.1);
        let zeta = damping_ratio.max(0.0);
        let x0 = value - target;
        let v0 = *velocity;
        if !x0.is_finite() || !v0.is_finite() {
            *velocity = 0.0;
            return target;
        }
        let (mut new_x, mut new_v) = if zeta < 0.9999 {
            let omega_d = omega * (1.0 - zeta * zeta).sqrt();
            let exp = (-zeta * omega * h).exp();
            let cos = (omega_d * h).cos();
            let sin = (omega_d * h).sin();
            let c2 = (v0 + zeta * omega * x0) / omega_d;
            let nx = exp * (x0 * cos + c2 * sin);
            let nv = exp
                * ((c2 * omega_d - x0 * zeta * omega) * cos
                    - (x0 * omega_d + c2 * zeta * omega) * sin);
            (nx, nv)
        } else if zeta <= 1.0001 {
            let exp = (-omega * h).exp();
            let c2 = v0 + omega * x0;
            (exp * (x0 + c2 * h), exp * (v0 - c2 * omega * h))
        } else {
            let root = (zeta * zeta - 1.0).sqrt();
            let r1 = -omega * (zeta - root);
            let r2 = -omega * (zeta + root);
            let c2 = (v0 - r1 * x0) / (r2 - r1);
            let c1 = x0 - c2;
            (
                c1 * (r1 * h).exp() + c2 * (r2 * h).exp(),
                c1 * r1 * (r1 * h).exp() + c2 * r2 * (r2 * h).exp(),
            )
        };
        if new_x.abs() < 1e-6 && new_v.abs() < 1e-5 {
            new_v = 0.0;
            new_x = 0.0;
        }
        *velocity = new_v;
        value = target + new_x;
        value
    }

    pub fn reset(&mut self, value: f32) {
        self.value = value;
        self.velocity = 0.0;
    }

    pub fn set(&mut self, value: f32) {
        self.reset(value);
    }

    pub fn impulse(&mut self, delta: f32) {
        self.velocity += delta;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spring_is_frame_rate_independent() {
        let run = |fps: f32| {
            let mut s = FloatSpring::new(0.0);
            let dt = 1.0 / fps;
            for _ in 0..(fps * 1.5) as usize {
                s.step(1.0, 3.0, 0.7, dt);
            }
            s.value
        };
        let (a, b, c) = (run(30.0), run(60.0), run(120.0));
        assert!((a - b).abs() < 1e-4 && (b - c).abs() < 1e-4, "{a} {b} {c}");
        assert!((a - 1.0).abs() < 0.02, "debe acercarse al objetivo: {a}");
    }

    #[test]
    fn overdamped_and_nan_are_safe() {
        let mut s = FloatSpring::new(0.5);
        s.impulse(2.0);
        s.step(0.0, 4.0, 2.5, 0.016);
        assert!(s.value.is_finite() && s.velocity.is_finite());
        s.velocity = f32::NAN;
        assert_eq!(s.step(0.25, 4.0, 1.0, 0.016), 0.25);
    }
}
