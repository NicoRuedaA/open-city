//! Long hair on the move: it goes on where the head has just been, falls back
//! on it, and trails behind whoever runs.

use face_core::Face;

use crate::math::smoothstep;

/// How a tuft on a spring takes what the head does: how fast (radians per
/// second) it would swing by itself, and how much of it is lost.
const SWING: f64 = 16.0;
const LOSS: f64 = 0.40;
/// Share of it that is seen: hairs hold on to each other.
const FREE: f64 = 0.65;
/// The farthest (m) that hair rises.
const MOST: f64 = 0.045;
/// How far (radians) the air pushes hair back, for the square of a speed of one
/// meter per second, and at most.
const DRAG: [f64; 2] = [0.016, 0.34];

/// What hair does at a moment.
#[derive(Clone, Copy, Debug)]
pub struct Sway {
    /// How far (m) its ends are over where they hang at rest, and those half
    /// way there a bit earlier.
    pub up: [f64; 2],
    /// How far (radians) it trails.
    pub back: f64,
}

/// The way of a tuft on a head that goes up and down: `heights` (m) of all
/// moments of a movement, `step` seconds from each other.
pub fn swing(heights: &[f64], step: f64, loops: bool) -> Vec<f64> {
    const PARTS: usize = 8;
    let count = heights.len();
    let at = |k: isize| match loops {
        true => heights[k.rem_euclid(count as isize) as usize],
        false => heights[k.clamp(0, count as isize - 1) as usize],
    };
    // Feet that touch the ground make corners that no neck passes on.
    let smooth =
        |k: isize| (at(k - 2) + 2.0 * at(k - 1) + 3.0 * at(k) + 2.0 * at(k + 1) + at(k + 2)) / 9.0;
    let pulls: Vec<f64> = (0..count as isize)
        .map(|k| (smooth(k + 1) - 2.0 * smooth(k) + smooth(k - 1)) / (step * step))
        .collect();
    let mut ways = vec![0.0; count];
    let (mut way, mut speed) = (0.0, 0.0);
    let small = step / PARTS as f64;
    // What goes round has always been going round.
    for _ in 0..if loops { 6 } else { 1 } {
        for (k, out) in ways.iter_mut().enumerate() {
            *out = way;
            let next = pulls[if loops {
                (k + 1) % count
            } else {
                (k + 1).min(count - 1)
            }];
            for part in 0..PARTS {
                let pull = pulls[k] + (next - pulls[k]) * part as f64 / PARTS as f64;
                speed += small * (-pull - SWING * SWING * way - 2.0 * LOSS * SWING * speed);
                way += small * speed;
            }
        }
    }
    ways
}

impl Sway {
    /// From the ways of [`swing`], at a moment, for somebody who comes ahead at
    /// a speed (m/s).
    pub fn at(ways: &[f64], step: f64, seconds: f64, loops: bool, speed: f64) -> Self {
        let count = ways.len();
        let way = |seconds: f64| {
            let place = seconds / step;
            let (first, t) = (place.floor(), place - place.floor());
            let at = |k: f64| match loops {
                true => ways[k.rem_euclid(count as f64) as usize % count],
                false => ways[k.clamp(0.0, count as f64 - 1.0) as usize],
            };
            let way = FREE * (at(first) + (at(first + 1.0) - at(first)) * t);
            // It rises, but hangs no lower than it is long.
            match way > 0.0 {
                true => MOST * (way / MOST).tanh(),
                false => 0.25 * MOST * (way / MOST).tanh(),
            }
        };
        Self {
            up: [way(seconds - 0.035), way(seconds)],
            back: (DRAG[0] * speed * speed).min(DRAG[1]),
        }
    }

    /// Moves the hair of a face; `unit` is how many meters one of its units is.
    pub fn apply(&self, face: &mut Face, unit: f64) {
        // Down to the eyes the head holds it.
        let top = face
            .eyes
            .rigs
            .iter()
            .map(|eye| eye.iris_center[1])
            .sum::<f64>()
            / 2.0;
        let middle = face.bust.collar_z;
        for vertex in &mut face.hair.vertices {
            let [x, y, z] = vertex.position.map(f64::from);
            let below = (top - y).max(0.0) * unit;
            if below <= 0.0 {
                continue;
            }
            // Not all of them at the same time, nor as far.
            let own = 0.75 + 0.5 * f64::from(vertex.surface[1]);
            let loose = smoothstep(0.0, 0.11, below) * own;
            let late = smoothstep(0.04, 0.22, below);
            let up = (self.up[1] + (self.up[0] - self.up[1]) * late) * loose;
            // Behind the neck there is room for it; in front lies the chest.
            let room = 0.25 + 0.75 * smoothstep(0.03, -0.05, (z - middle) * unit);
            let turn = self.back * room * loose;
            let back = below * turn.sin();
            let up = up + below * (1.0 - turn.cos());
            // What rises spreads.
            let wide = x.hypot(z - middle).max(1e-6);
            let out = 0.45 * up.max(0.0) / unit / wide;
            vertex.position = [
                x + x * out,
                y + up / unit,
                z + (z - middle) * out - back / unit,
            ]
            .map(|value| value as f32);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Heights of a head that goes up and down.
    fn bounce(count: usize, high: f64) -> Vec<f64> {
        (0..count)
            .map(|k| high * (std::f64::consts::TAU * k as f64 / count as f64).cos())
            .collect()
    }

    #[test]
    fn hair_stays_on_a_head_that_does_not_move() {
        let ways = swing(&[1.7; 24], 0.03, true);
        assert!(ways.iter().all(|way| way.abs() < 1e-9));
        let sway = Sway::at(&ways, 0.03, 0.2, true, 0.0);
        assert_eq!((sway.up, sway.back), ([0.0; 2], 0.0));
    }

    #[test]
    fn hair_goes_against_a_head_that_bounces() {
        // As fast as steps when running.
        let step = 0.36 / 24.0;
        let ways = swing(&bounce(24, 0.04), step, true);
        let most = ways.iter().copied().fold(f64::MIN, f64::max);
        assert!((0.01..0.12).contains(&most), "{most}");
        // While the head falls from under it.
        let high = (0..24)
            .max_by(|&a, &b| ways[a].total_cmp(&ways[b]))
            .unwrap();
        assert!((3..=14).contains(&high), "{high}");
        // It goes round without a jump, and never too far.
        for k in 0..200 {
            let at = |k: i32| Sway::at(&ways, step, f64::from(k) * 0.005, true, 3.0);
            let (now, next) = (at(k), at(k + 1));
            assert!((now.up[1] - next.up[1]).abs() < 0.01);
            assert!(now.up[1] <= MOST && now.up[1] >= -MOST);
        }
    }
}
