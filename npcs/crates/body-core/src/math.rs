//! Vectors in meters.

pub type Vec3 = [f64; 3];

pub fn add(a: Vec3, b: Vec3) -> Vec3 {
    std::array::from_fn(|k| a[k] + b[k])
}

pub fn sub(a: Vec3, b: Vec3) -> Vec3 {
    std::array::from_fn(|k| a[k] - b[k])
}

pub fn scale(a: Vec3, by: f64) -> Vec3 {
    a.map(|value| value * by)
}

pub fn dot(a: Vec3, b: Vec3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub fn length(a: Vec3) -> f64 {
    dot(a, a).sqrt()
}

pub fn lerp(a: Vec3, b: Vec3, t: f64) -> Vec3 {
    std::array::from_fn(|k| a[k] + (b[k] - a[k]) * t)
}

pub fn smoothstep(low: f64, high: f64, value: f64) -> f64 {
    let t = ((value - low) / (high - low)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn unit(quaternion: [f64; 4]) -> [f64; 4] {
    let size = quaternion.iter().map(|value| value * value).sum::<f64>();
    quaternion.map(|value| value / size.sqrt())
}

/// The turn `b` and then the turn `a`, as quaternions (x, y, z, w).
pub fn times([ax, ay, az, aw]: [f64; 4], [bx, by, bz, bw]: [f64; 4]) -> [f64; 4] {
    [
        aw * bx + ax * bw + ay * bz - az * by,
        aw * by - ax * bz + ay * bw + az * bx,
        aw * bz + ax * by - ay * bx + az * bw,
        aw * bw - ax * bx - ay * by - az * bz,
    ]
}

/// Turn around x (0), y (1) or z (2), as a quaternion.
pub fn turn_around(axis: usize, angle: f64) -> [f64; 4] {
    let (sin, cos) = (angle / 2.0).sin_cos();
    let mut turn = [0.0, 0.0, 0.0, cos];
    turn[axis] = sin;
    turn
}

pub fn normalize(a: Vec3) -> Vec3 {
    scale(a, 1.0 / length(a).max(1e-12))
}

/// Turn around any axis of length 1.
pub fn turn_about(axis: Vec3, angle: f64) -> [f64; 4] {
    let (sin, cos) = (angle / 2.0).sin_cos();
    [axis[0] * sin, axis[1] * sin, axis[2] * sin, cos]
}

/// The turn back.
pub fn conjugate([x, y, z, w]: [f64; 4]) -> [f64; 4] {
    [-x, -y, -z, w]
}

pub fn turned(turn: [f64; 4], [x, y, z]: Vec3) -> Vec3 {
    let [x, y, z, _] = times(times(turn, [x, y, z, 0.0]), conjugate(turn));
    [x, y, z]
}

/// The part of a turn that goes around an axis of length 1.
pub fn twist_around([x, y, z, w]: [f64; 4], axis: Vec3) -> [f64; 4] {
    let along = dot([x, y, z], axis);
    // The short way round.
    let (along, w) = if w < 0.0 { (-along, -w) } else { (along, w) };
    turn_about(axis, 2.0 * along.atan2(w))
}

/// Some of a turn, around the same axis.
pub fn part_of_turn([x, y, z, w]: [f64; 4], share: f64) -> [f64; 4] {
    let sign = if w < 0.0 { -1.0 } else { 1.0 };
    let way = [x * sign, y * sign, z * sign];
    let sin = length(way);
    if sin < 1e-9 {
        return [0.0, 0.0, 0.0, 1.0];
    }
    turn_about(scale(way, 1.0 / sin), 2.0 * sin.atan2(w * sign) * share)
}

/// A turn followed by a movement: the rows of the matrix, moved by the last column.
#[derive(Clone, Copy, Debug)]
pub struct Transform(pub [[f64; 4]; 3]);

impl Transform {
    /// Turn (quaternion x, y, z, w) that takes `from` to `to`.
    pub fn around(turn: [f32; 4], from: Vec3, to: Vec3) -> Self {
        let [x, y, z, w] = turn.map(f64::from);
        let turn = [
            [
                1.0 - 2.0 * (y * y + z * z),
                2.0 * (x * y - z * w),
                2.0 * (x * z + y * w),
            ],
            [
                2.0 * (x * y + z * w),
                1.0 - 2.0 * (x * x + z * z),
                2.0 * (y * z - x * w),
            ],
            [
                2.0 * (x * z - y * w),
                2.0 * (y * z + x * w),
                1.0 - 2.0 * (x * x + y * y),
            ],
        ];
        Self(std::array::from_fn(|k| {
            let [a, b, c] = turn[k];
            [a, b, c, to[k] - dot(turn[k], from)]
        }))
    }

    pub fn direction(&self, [x, y, z]: Vec3) -> Vec3 {
        self.0.map(|[a, b, c, _]| a * x + b * y + c * z)
    }

    pub fn point(&self, [x, y, z]: Vec3) -> Vec3 {
        self.0.map(|[a, b, c, d]| a * x + b * y + c * z + d)
    }

    /// The turn of a transform, as a quaternion.
    pub fn turn(&self) -> [f64; 4] {
        let m = &self.0;
        let [x, y, z] = [0, 1, 2].map(|k| m[k][k]);
        let trace = x + y + z;
        // The largest part first: the others follow from it.
        let quaternion = if trace > 0.0 {
            [
                m[2][1] - m[1][2],
                m[0][2] - m[2][0],
                m[1][0] - m[0][1],
                1.0 + trace,
            ]
        } else if x >= y && x >= z {
            [
                1.0 + x - y - z,
                m[0][1] + m[1][0],
                m[0][2] + m[2][0],
                m[2][1] - m[1][2],
            ]
        } else if y >= z {
            [
                m[0][1] + m[1][0],
                1.0 + y - x - z,
                m[1][2] + m[2][1],
                m[0][2] - m[2][0],
            ]
        } else {
            [
                m[0][2] + m[2][0],
                m[1][2] + m[2][1],
                1.0 + z - x - y,
                m[1][0] - m[0][1],
            ]
        };
        unit(quaternion)
    }

    /// Mean of turns and movements that keeps the volume of the joints: dual
    /// quaternion blending (Kavan et al. 2008, "Geometric Skinning with
    /// Approximate Dual Quaternion Blending"). The weights add up to one.
    pub fn skin(parts: impl IntoIterator<Item = (Self, f64)>) -> Self {
        let (mut real, mut dual) = ([0.0; 4], [0.0; 4]);
        for (part, weight) in parts {
            if weight <= 0.0 {
                continue;
            }
            let turn = part.turn();
            let [x, y, z] = part.0.map(|row| row[3]);
            let moved = times([x, y, z, 0.0], turn).map(|value| value * 0.5);
            let same: f64 = (0..4).map(|k| real[k] * turn[k]).sum();
            let weight = if same < 0.0 { -weight } else { weight };
            for k in 0..4 {
                real[k] += weight * turn[k];
                dual[k] += weight * moved[k];
            }
        }
        let size = real.iter().map(|value| value * value).sum::<f64>().sqrt();
        let real = real.map(|value| value / size);
        let dual = dual.map(|value| value / size);
        let [x, y, z, w] = real;
        let [mx, my, mz, _] = times(dual, [-x, -y, -z, w]).map(|value| value * 2.0);
        let mut result = Self::around(real.map(|value| value as f32), [0.0; 3], [0.0; 3]);
        for (row, moved) in result.0.iter_mut().zip([mx, my, mz]) {
            row[3] = moved;
        }
        result
    }

    /// Sum of transforms with weights that add up to one.
    pub fn blend(parts: impl IntoIterator<Item = (Self, f64)>) -> Self {
        let mut sum = [[0.0; 4]; 3];
        for (Self(part), weight) in parts {
            for (row, own) in sum.iter_mut().zip(part) {
                for (value, own) in row.iter_mut().zip(own) {
                    *value += own * weight;
                }
            }
        }
        Self(sum)
    }
}

pub fn cross(a: Vec3, b: Vec3) -> Vec3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
