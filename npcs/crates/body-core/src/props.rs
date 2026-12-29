//! What people have in their hands while they do something: how it looks, and
//! how far its surface is, for fingers to close around it.
//!
//! Sizes, colors and places come from `NPC/Visor/personas.mjs` and
//! `NPC/Accion/objetos.mjs` of personas-3d by Cdevida.

use crate::math::{Vec3, conjugate, sub, times, turn_around, turned};

/// Something that is held, or worn to be taken in the hand.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Prop {
    /// Upright, with the screen to -z.
    Phone,
    /// Of coffee, with the rim up.
    Cup,
    /// Open to -z.
    Notebook,
    /// Its tip is at -y.
    Pen,
    /// The barrel goes to z, and the grip down.
    Pistol,
    Magazine,
    Holster,
    /// Goes up from the hand that is higher.
    Bat,
    /// One of the two rings, around z.
    Cuff,
}

/// A simple body. Lengths in meters.
#[derive(Clone, Copy, Debug)]
pub enum Solid {
    /// Half of its sides, and how round its edges are.
    Block { half: Vec3, round: f64 },
    /// Around y: radius below and above, and half of its height.
    Tube { below: f64, above: f64, half: f64 },
    /// Around y: radius and height, from below to above.
    Turned(&'static [[f64; 2]]),
    /// Around z: radius up to the middle of the bar, and of the bar.
    Ring { radius: f64, bar: f64 },
}

/// A part of a thing.
#[derive(Clone, Copy, Debug)]
pub struct Piece {
    pub solid: Solid,
    pub place: Vec3,
    /// Turns around x and z (degrees), first that around z.
    pub tilt: [f64; 2],
    /// As in pictures (sRGB).
    pub color: u32,
    pub metal: bool,
}

const fn block([x, y, z]: Vec3, round: f64, color: u32, place: Vec3) -> Piece {
    Piece {
        solid: Solid::Block {
            half: [x / 2.0, y / 2.0, z / 2.0],
            round,
        },
        place,
        tilt: [0.0; 2],
        color,
        metal: false,
    }
}

const fn tube(radius: f64, height: f64, color: u32, place: Vec3) -> Piece {
    Piece {
        solid: Solid::Tube {
            below: radius,
            above: radius,
            half: height / 2.0,
        },
        place,
        tilt: [0.0; 2],
        color,
        metal: false,
    }
}

const fn steel(piece: Piece) -> Piece {
    Piece {
        metal: true,
        ..piece
    }
}

const fn tilted(piece: Piece, around_x: f64, around_z: f64) -> Piece {
    Piece {
        tilt: [around_x, around_z],
        ..piece
    }
}

const PHONE: &[Piece] = &[
    block([0.072, 0.148, 0.012], 0.003, 0x15_1b20, [0.0; 3]),
    block(
        [0.065, 0.139, 0.001],
        0.0004,
        0x31_6185,
        [0.0, 0.0, -0.0056],
    ),
    block([0.016, 0.002, 0.001], 0.0, 0x0b_141a, [0.0, 0.059, -0.0058]),
    tilted(
        tube(0.006, 0.0008, 0x63_7581, [0.022, 0.055, 0.006]),
        90.0,
        0.0,
    ),
    tilted(
        tube(0.006, 0.0008, 0x63_7581, [0.022, 0.038, 0.006]),
        90.0,
        0.0,
    ),
    tilted(
        tube(0.0048, 0.0008, 0x08_1223, [0.022, 0.055, 0.0063]),
        90.0,
        0.0,
    ),
    tilted(
        tube(0.0048, 0.0008, 0x08_1223, [0.022, 0.038, 0.0063]),
        90.0,
        0.0,
    ),
];

const CUP: &[Piece] = &[
    Piece {
        solid: Solid::Turned(&[
            [0.0, -0.056],
            [0.036, -0.056],
            [0.036, 0.055],
            [0.0355, 0.0565],
            [0.034, 0.0565],
            [0.034, 0.05],
        ]),
        ..tube(0.0, 0.0, 0xea_c9a5, [0.0; 3])
    },
    tube(0.0363, 0.05, 0x94_3f20, [0.0; 3]),
    tube(0.0342, 0.002, 0x37_201a, [0.0, 0.049, 0.0]),
];

const NOTEBOOK: &[Piece] = &[
    block([0.137, 0.18, 0.018], 0.002, 0x21_3847, [0.0; 3]),
    block(
        [0.131, 0.172, 0.002],
        0.0004,
        0xff_efd0,
        [0.0, 0.0, -0.0083],
    ),
    block(
        [0.112, 0.0006, 0.0003],
        0.0,
        0x84_9797,
        [0.0, 0.053, -0.0093],
    ),
    block(
        [0.112, 0.0006, 0.0003],
        0.0,
        0x84_9797,
        [0.0, 0.037, -0.0093],
    ),
    block(
        [0.112, 0.0006, 0.0003],
        0.0,
        0x84_9797,
        [0.0, 0.021, -0.0093],
    ),
    block(
        [0.112, 0.0006, 0.0003],
        0.0,
        0x84_9797,
        [0.0, 0.005, -0.0093],
    ),
    block(
        [0.112, 0.0006, 0.0003],
        0.0,
        0x84_9797,
        [0.0, -0.011, -0.0093],
    ),
    block(
        [0.112, 0.0006, 0.0003],
        0.0,
        0x84_9797,
        [0.0, -0.027, -0.0093],
    ),
    block(
        [0.112, 0.0006, 0.0003],
        0.0,
        0x84_9797,
        [0.0, -0.043, -0.0093],
    ),
];

const PEN: &[Piece] = &[
    tube(0.005, 0.13, 0x14_3348, [0.0; 3]),
    Piece {
        solid: Solid::Tube {
            below: 0.0004,
            above: 0.005,
            half: 0.006,
        },
        ..tube(0.0, 0.0, 0xe5_b770, [0.0, -0.071, 0.0])
    },
    tube(0.0052, 0.004, 0xd6_ac60, [0.0, 0.052, 0.0]),
];

const PISTOL: &[Piece] = &[
    tube(0.014, 0.117, 0x20_2428, [0.0, -0.008, 0.0]),
    block([0.032, 0.009, 0.038], 0.002, 0x17_1b21, [0.0, -0.067, 0.0]),
    steel(block(
        [0.031, 0.029, 0.181],
        0.003,
        0x32_3941,
        [0.0, 0.079, 0.047],
    )),
    block([0.028, 0.018, 0.137], 0.002, 0x20_242a, [0.0, 0.057, 0.032]),
    // Under the guard goes no finger.
    steel(block(
        [0.011, 0.004, 0.046],
        0.001,
        0x32_3941,
        [0.0, 0.017, 0.034],
    )),
    block([0.004, 0.006, 0.007], 0.0, 0x11_1419, [0.0, 0.096, 0.125]),
    block(
        [0.005, 0.007, 0.011],
        0.0,
        0x11_1419,
        [-0.009, 0.097, -0.03],
    ),
    block([0.005, 0.007, 0.011], 0.0, 0x11_1419, [0.009, 0.097, -0.03]),
    steel(tilted(
        tube(0.009, 0.005, 0x17_1a20, [0.0, 0.079, 0.139]),
        90.0,
        0.0,
    )),
    tilted(
        tube(0.006, 0.006, 0x07_0809, [0.0, 0.079, 0.1395]),
        90.0,
        0.0,
    ),
    steel(tilted(
        block([0.011, 0.031, 0.004], 0.001, 0x32_3941, [0.0, 0.033, 0.055]),
        7.5,
        0.0,
    )),
    steel(tilted(
        block([0.005, 0.022, 0.004], 0.001, 0x11_1419, [0.0, 0.036, 0.031]),
        -12.0,
        0.0,
    )),
];

const MAGAZINE: &[Piece] = &[
    steel(block([0.021, 0.104, 0.026], 0.002, 0x45_494c, [0.0; 3])),
    block([0.025, 0.008, 0.034], 0.001, 0x19_1c22, [0.0, -0.055, 0.0]),
];

const HOLSTER: &[Piece] = &[
    block(
        [0.006, 0.071, 0.129],
        0.002,
        0x50_3b31,
        [-0.021, 0.064, 0.076],
    ),
    block(
        [0.006, 0.071, 0.129],
        0.002,
        0x50_3b31,
        [0.021, 0.064, 0.076],
    ),
    block([0.042, 0.007, 0.129], 0.002, 0x36_2a26, [0.0, 0.102, 0.076]),
    block([0.042, 0.007, 0.129], 0.002, 0x36_2a26, [0.0, 0.026, 0.076]),
    block(
        [0.014, 0.113, 0.048],
        0.002,
        0x24_252a,
        [0.03, 0.067, 0.053],
    ),
];

const BAT: &[Piece] = &[
    Piece {
        solid: Solid::Turned(&[
            [0.0, -0.17],
            [0.019, -0.17],
            [0.023, -0.166],
            [0.023, -0.157],
            [0.014, -0.15],
            [0.014, 0.1],
            [0.016, 0.19],
            [0.03, 0.46],
            [0.033, 0.51],
            [0.033, 0.648],
            [0.031, 0.656],
            [0.026, 0.662],
            [0.0, 0.664],
        ]),
        ..tube(0.0, 0.0, 0xc4_8448, [0.0; 3])
    },
    tube(0.0143, 0.232, 0x38_2823, [0.0, -0.033, 0.0]),
    tube(0.0147, 0.005, 0x73_3727, [0.0, 0.086, 0.0]),
    tube(0.0333, 0.005, 0x73_3727, [0.0, 0.545, 0.0]),
];

const CUFF: &[Piece] = &[
    steel(Piece {
        solid: Solid::Ring {
            radius: 0.042,
            bar: 0.005,
        },
        ..tube(0.0, 0.0, 0xc4_cad0, [0.0; 3])
    }),
    steel(block(
        [0.023, 0.026, 0.018],
        0.003,
        0x92_9eab,
        [-0.041, 0.0, 0.0],
    )),
    steel(block(
        [0.021, 0.014, 0.016],
        0.002,
        0x93_9fa8,
        [0.0, -0.042, 0.0],
    )),
    steel(Piece {
        solid: Solid::Ring {
            radius: 0.011,
            bar: 0.0024,
        },
        tilt: [90.0, 0.0],
        ..tube(0.0, 0.0, 0x6b_7780, [-0.062, 0.0, 0.0])
    }),
];

impl Prop {
    pub const ALL: [Self; 9] = [
        Self::Phone,
        Self::Cup,
        Self::Notebook,
        Self::Pen,
        Self::Pistol,
        Self::Magazine,
        Self::Holster,
        Self::Bat,
        Self::Cuff,
    ];

    /// Stable textual key.
    pub const fn key(self) -> &'static str {
        match self {
            Self::Phone => "phone",
            Self::Cup => "cup",
            Self::Notebook => "notebook",
            Self::Pen => "pen",
            Self::Pistol => "pistol",
            Self::Magazine => "magazine",
            Self::Holster => "holster",
            Self::Bat => "bat",
            Self::Cuff => "cuff",
        }
    }

    pub const fn pieces(self) -> &'static [Piece] {
        match self {
            Self::Phone => PHONE,
            Self::Cup => CUP,
            Self::Notebook => NOTEBOOK,
            Self::Pen => PEN,
            Self::Pistol => PISTOL,
            Self::Magazine => MAGAZINE,
            Self::Holster => HOLSTER,
            Self::Bat => BAT,
            Self::Cuff => CUFF,
        }
    }

    /// How many of the pieces, from the first one, hands can touch. The others
    /// are only seen.
    const fn solid(self) -> usize {
        match self {
            Self::Pistol => 5,
            Self::Holster => 5,
            _ => 1,
        }
    }

    /// How far (m) a point is from the surface, less than 0 inside.
    pub fn distance(self, point: Vec3) -> f64 {
        let own = self.pieces()[..self.solid()].iter();
        let own = own.map(|piece| piece.distance(point));
        own.fold(f64::MAX, f64::min)
    }
}

impl Piece {
    pub fn turn(&self) -> [f64; 4] {
        let [x, z] = self.tilt.map(f64::to_radians);
        times(turn_around(0, x), turn_around(2, z))
    }

    fn distance(&self, point: Vec3) -> f64 {
        let [x, y, z] = turned(conjugate(self.turn()), sub(point, self.place));
        // Outside of two borders at right angles, or inside of both.
        let corner = |a: f64, b: f64| {
            let out = a.max(0.0).hypot(b.max(0.0));
            out + a.max(b).min(0.0)
        };
        match self.solid {
            Solid::Block { half, round } => {
                let [a, b, c] = [
                    x.abs() - half[0] + round,
                    y.abs() - half[1] + round,
                    z.abs() - half[2] + round,
                ];
                corner(corner(a, b), c) - round
            }
            Solid::Tube { below, above, half } => {
                let share = ((y + half) / (2.0 * half)).clamp(0.0, 1.0);
                let radius = below + (above - below) * share;
                corner(x.hypot(z) - radius, y.abs() - half)
            }
            Solid::Turned(line) => {
                let (low, high) = (line[0][1], line[line.len() - 1][1]);
                let at = y.clamp(low.min(high), high.max(low));
                // The widest of what is at that height.
                let radius = line.windows(2).filter_map(|pair| {
                    let ([from, a], [to, b]) = (pair[0], pair[1]);
                    let inside = (a.min(b)..=a.max(b)).contains(&at);
                    let share = if (b - a).abs() < 1e-9 {
                        f64::from(from < to)
                    } else {
                        (at - a) / (b - a)
                    };
                    inside.then_some(from + (to - from) * share)
                });
                let top = line.iter().map(|own| own[1]).fold(f64::MIN, f64::max);
                let radius = radius.fold(0.0, f64::max);
                corner(x.hypot(z) - radius, (y - top).max(low - y))
            }
            Solid::Ring { radius, bar } => (x.hypot(y) - radius).hypot(z) - bar,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn surfaces_are_where_they_should_be() {
        let near = |a: f64, b: f64| (a - b).abs() < 1e-9;
        assert!(near(Prop::Phone.distance([0.046, 0.0, 0.0]), 0.01));
        assert!(near(Prop::Cup.distance([0.0, 0.0, -0.046]), 0.01));
        assert!(near(Prop::Pen.distance([0.0, -0.08, 0.0]), 0.015));
        assert!(near(Prop::Bat.distance([0.044, -0.03, 0.0]), 0.03));
        assert!(near(Prop::Cuff.distance([0.0, 0.052, 0.0]), 0.005));
        for prop in Prop::ALL {
            // Distances never change faster than places.
            let mut before = prop.distance([-0.3, 0.01, 0.02]);
            for k in 1..=600 {
                let now = prop.distance([-0.3 + 0.001 * f64::from(k), 0.01, 0.02]);
                assert!((now - before).abs() < 0.001_01, "{prop:?} at {k}");
                before = now;
            }
            let first = prop.pieces()[0];
            let inside = match first.solid {
                Solid::Ring { radius, .. } => [0.0, radius, 0.0],
                _ => first.place,
            };
            assert!(prop.distance(inside) < 0.0, "{prop:?}");
        }
    }
}
