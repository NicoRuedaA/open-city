//! Where portraits are taken: a key and a rim light and soft surroundings for
//! each place, and how light spreads under the skin.

use std::f64::consts::PI;

use glam::{DMat4, DVec3, DVec4};

use crate::places::Place;
use crate::uniforms::Uniforms;

/// Sphere that holds everything that casts shadows (m).
#[derive(Clone, Copy, Debug)]
pub struct Volume {
    pub center: DVec3,
    pub radius: f64,
}

impl Volume {
    /// Head and shoulders.
    pub const HEAD: Self = Self {
        center: DVec3::new(0.0, 0.2, 0.0),
        radius: 0.36,
    };
}

/// Where the portrait is taken: lights, surroundings and backdrop.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Lighting {
    /// Dark studio with paper in the color of the jersey.
    #[default]
    Studio,
    /// Even light and a pale wall, like on an identity card.
    Passport,
    /// Floodlights at night.
    Stadium,
    /// Sunny day.
    Daylight,
    /// Soft light under clouds.
    Overcast,
    /// Low, warm sun.
    Sunset,
}

impl Lighting {
    pub const ALL: [Self; 6] = [
        Self::Studio,
        Self::Passport,
        Self::Stadium,
        Self::Daylight,
        Self::Overcast,
        Self::Sunset,
    ];

    /// Stable textual key.
    pub const fn key(self) -> &'static str {
        match self {
            Self::Studio => "studio",
            Self::Passport => "passport",
            Self::Stadium => "stadium",
            Self::Daylight => "daylight",
            Self::Overcast => "overcast",
            Self::Sunset => "sunset",
        }
    }

    pub(crate) const fn setup(self) -> &'static Setup {
        &SETUPS[self as usize]
    }

    /// Share of the color of the light that the camera does not balance away:
    /// all of it under lamps would turn the skin blue.
    fn tint(self) -> f64 {
        match self {
            Self::Studio | Self::Passport | Self::Stadium => 0.25,
            Self::Daylight | Self::Overcast | Self::Sunset => 0.72,
        }
    }

    /// Radius of the blur of what is behind the player, as a share of a turn.
    /// What is farther away, and has lamps to recognize it by, gets less.
    pub(crate) fn blur(self) -> f64 {
        match self {
            Self::Studio | Self::Passport => 0.0042,
            Self::Stadium => 0.0017,
            Self::Daylight => 0.0024,
            Self::Overcast => 0.0026,
            Self::Sunset => 0.0032,
        }
    }

    /// The same place with its lamp or its sun as in the photograph.
    pub(crate) fn photographed(self) -> Setup {
        let lamp = Lamp::of(self);
        let drawn = self.setup();
        let level = luminance(drawn.key_color);
        // Where only the clouds shine, most of the light comes from around.
        let share = if lamp.strength > 0.0 { 1.18 } else { 0.7 };
        Setup {
            // The lowest sun would leave no light on the ground.
            key: DVec3::new(lamp.towards.x, lamp.towards.y.max(0.17), lamp.towards.z),
            key_color: lamp
                .color
                .map(|channel| level * share * lerp(1.0, channel, self.tint())),
            key_size: lamp.size.clamp(0.04, 0.3),
            ..drawn.clone()
        }
    }
}

impl std::str::FromStr for Lighting {
    type Err = String;

    fn from_str(key: &str) -> Result<Self, String> {
        Self::ALL
            .into_iter()
            .find(|lighting| lighting.key() == key)
            .ok_or_else(|| {
                let keys = Self::ALL.map(Self::key).join(", ");
                format!("unknown lighting {key}; choose one of {keys}")
            })
    }
}

/// Soft light source: direction, sharpness and color.
#[derive(Clone, Copy)]
struct Lobe(DVec3, f64, [f64; 3]);

/// Lights of one place. Directions are relative to the camera.
#[derive(Clone)]
pub(crate) struct Setup {
    key: DVec3,
    key_color: [f64; 3],
    /// Apparent size of the key light (tangent of its radius).
    pub key_size: f64,
    rim: DVec3,
    rim_color: [f64; 3],
    ambient: [f64; 3],
    /// The first one is also the second reflection in the eyes.
    lobes: [Lobe; 5],
}

fn lerp(from: f64, to: f64, share: f64) -> f64 {
    from + (to - from) * share
}

fn luminance([red, green, blue]: [f64; 3]) -> f64 {
    0.2126 * red + 0.7152 * green + 0.0722 * blue
}

/// Main light of a photographed place, measured by `tools/build_places.py`.
struct Lamp {
    towards: DVec3,
    /// Of luminance 1.
    color: [f64; 3],
    /// Tangent of its apparent radius.
    size: f64,
    /// Light that it adds, over the mean of the place; 0 without a lamp.
    strength: f64,
}

impl Lamp {
    fn of(lighting: Lighting) -> Self {
        const LAMPS: &str = include_str!("../data/places/lamps.txt");
        // Fixed at build time: malformed data is a packaging bug.
        let line = LAMPS
            .lines()
            .find_map(|line| line.strip_prefix(lighting.key()))
            .expect("every place has a lamp");
        let mut numbers = line
            .split_whitespace()
            .map(|number| number.parse::<f64>().expect("lamp"));
        let mut next = || numbers.next().expect("lamp value");
        Self {
            towards: DVec3::new(next(), next(), next()),
            color: [next(), next(), next()],
            size: next(),
            strength: next(),
        }
    }
}

/// In the order of [`Lighting::ALL`].
static SETUPS: [Setup; 6] = [
    Setup {
        key: DVec3::new(-0.45, 0.62, 0.64),
        key_color: [1.28, 1.2, 1.1],
        key_size: 0.14,
        rim: DVec3::new(0.35, 0.55, -0.76),
        rim_color: [0.52, 0.55, 0.58],
        ambient: [0.02, 0.021, 0.025],
        lobes: [
            // Fill softbox
            Lobe(DVec3::new(0.78, 0.1, 0.62), 4.5, [0.7, 0.74, 0.84]),
            // Ceiling
            Lobe(DVec3::new(0.0, 1.0, 0.2), 1.6, [0.16, 0.165, 0.18]),
            // Light bounced off the floor
            Lobe(DVec3::new(0.0, -1.0, 0.45), 2.2, [0.12, 0.095, 0.075]),
            // Rim strips, left and right
            Lobe(DVec3::new(-0.8, 0.25, -0.55), 9.0, [0.3, 0.315, 0.34]),
            Lobe(DVec3::new(0.82, 0.3, -0.5), 9.0, [0.3, 0.315, 0.34]),
        ],
    },
    Setup {
        key: DVec3::new(-0.3, 0.4, 0.86),
        key_color: [0.72, 0.71, 0.7],
        key_size: 0.24,
        rim: DVec3::new(0.3, 0.7, -0.64),
        rim_color: [0.16, 0.16, 0.17],
        ambient: [0.13, 0.13, 0.132],
        lobes: [
            Lobe(DVec3::new(0.6, 0.25, 0.76), 3.0, [0.62, 0.62, 0.64]),
            Lobe(DVec3::new(0.0, 1.0, 0.3), 1.6, [0.24, 0.24, 0.25]),
            Lobe(DVec3::new(0.0, -1.0, 0.5), 2.0, [0.17, 0.165, 0.16]),
            Lobe(DVec3::new(-0.8, 0.1, -0.5), 3.0, [0.24, 0.24, 0.245]),
            Lobe(DVec3::new(0.8, 0.1, -0.5), 3.0, [0.24, 0.24, 0.245]),
        ],
    },
    Setup {
        key: DVec3::new(-0.62, 0.6, 0.5),
        key_color: [1.24, 1.28, 1.34],
        key_size: 0.07,
        rim: DVec3::new(0.62, 0.48, -0.62),
        rim_color: [1.15, 1.2, 1.3],
        ambient: [0.018, 0.022, 0.032],
        lobes: [
            // The floodlights on the other side of the pitch
            Lobe(DVec3::new(0.72, 0.42, 0.55), 9.0, [0.95, 1.0, 1.08]),
            Lobe(DVec3::new(0.0, 1.0, 0.1), 1.6, [0.05, 0.06, 0.09]),
            // Grass
            Lobe(DVec3::new(0.0, -1.0, 0.3), 1.8, [0.06, 0.1, 0.045]),
            Lobe(DVec3::new(-0.75, 0.42, -0.5), 14.0, [0.8, 0.85, 0.95]),
            Lobe(DVec3::new(0.2, 0.05, -1.0), 2.5, [0.06, 0.07, 0.1]),
        ],
    },
    Setup {
        key: DVec3::new(-0.52, 0.72, 0.46),
        key_color: [1.62, 1.5, 1.3],
        key_size: 0.045,
        rim: DVec3::new(0.3, 0.6, -0.74),
        rim_color: [0.3, 0.36, 0.46],
        ambient: [0.05, 0.062, 0.085],
        lobes: [
            // Bright sky in front
            Lobe(DVec3::new(0.55, 0.35, 0.76), 2.0, [0.36, 0.44, 0.58]),
            Lobe(DVec3::new(0.0, 1.0, 0.1), 1.4, [0.26, 0.36, 0.56]),
            Lobe(DVec3::new(0.0, -1.0, 0.4), 1.8, [0.17, 0.18, 0.1]),
            Lobe(DVec3::new(-0.9, 0.15, -0.4), 3.0, [0.22, 0.26, 0.32]),
            Lobe(DVec3::new(0.9, 0.15, -0.4), 3.0, [0.22, 0.26, 0.32]),
        ],
    },
    Setup {
        key: DVec3::new(-0.32, 0.82, 0.5),
        key_color: [0.86, 0.87, 0.89],
        key_size: 0.2,
        rim: DVec3::new(0.2, 0.8, -0.56),
        rim_color: [0.24, 0.25, 0.27],
        ambient: [0.05, 0.053, 0.06],
        lobes: [
            Lobe(DVec3::new(0.35, 0.55, 0.76), 3.0, [0.4, 0.42, 0.46]),
            Lobe(DVec3::new(0.0, 1.0, 0.1), 1.3, [0.56, 0.59, 0.65]),
            Lobe(DVec3::new(0.0, -1.0, 0.4), 1.8, [0.09, 0.095, 0.07]),
            Lobe(DVec3::new(-0.9, 0.2, -0.4), 2.5, [0.22, 0.23, 0.25]),
            Lobe(DVec3::new(0.9, 0.2, -0.4), 2.5, [0.22, 0.23, 0.25]),
        ],
    },
    Setup {
        key: DVec3::new(-0.8, 0.24, 0.55),
        key_color: [1.75, 1.12, 0.62],
        key_size: 0.06,
        rim: DVec3::new(0.7, 0.3, -0.64),
        rim_color: [0.72, 0.42, 0.3],
        ambient: [0.05, 0.045, 0.062],
        lobes: [
            // Blue dusk opposite the sun
            Lobe(DVec3::new(0.7, 0.3, 0.65), 2.2, [0.34, 0.33, 0.48]),
            Lobe(DVec3::new(0.0, 1.0, 0.1), 1.4, [0.2, 0.2, 0.32]),
            Lobe(DVec3::new(0.0, -1.0, 0.4), 1.8, [0.13, 0.09, 0.06]),
            Lobe(DVec3::new(-0.95, 0.1, -0.2), 3.0, [0.6, 0.34, 0.2]),
            Lobe(DVec3::new(0.6, 0.1, -0.8), 2.5, [0.26, 0.17, 0.2]),
        ],
    },
];

impl Setup {
    /// Direction towards the key light, relative to the camera.
    pub fn key_direction(&self) -> DVec3 {
        self.key.normalize()
    }

    /// Direction towards the rim light, relative to the camera.
    pub fn rim_direction(&self) -> DVec3 {
        self.rim.normalize()
    }

    /// Set the direct lights, the one behind at a fraction `rim` of its
    /// strength, and the diffuse surroundings.
    pub fn set_lights(&self, uniforms: &mut Uniforms, diffuse: &[f64; 27], rim: f64) {
        uniforms
            .set("uKeyDirection", &self.key_direction().to_array())
            .set("uKeyColor", &self.key_color)
            .set("uRimDirection", &self.rim_direction().to_array())
            .set("uRimColor", &self.rim_color.map(|channel| channel * rim))
            .set("uShDiffuse", diffuse);
    }

    /// Share of the light on the floor that comes straight from the lamp.
    pub fn floor_share(&self, key: DVec3, diffuse: &[f64; 27]) -> [f64; 3] {
        std::array::from_fn(|k| {
            let direct = self.key_color[k] * key.y.max(0.0);
            let around = (diffuse[k] + diffuse[3 + k]).max(1e-3);
            direct / (direct + around)
        })
    }

    /// Set the surroundings that glossy surfaces reflect.
    pub fn set_environment(&self, uniforms: &mut Uniforms) {
        let axes = self
            .lobes
            .each_ref()
            .map(|Lobe(axis, sharpness, _)| axis.normalize().extend(*sharpness).to_array());
        let colors = self.lobes.each_ref().map(|Lobe(_, _, color)| *color);
        uniforms
            .set("uEnvLobes", axes.as_flattened())
            .set("uEnvLobeColors", colors.as_flattened())
            .set("uEnvAmbient", &self.ambient);
    }
}

/// Evenly spread unit directions (spherical Fibonacci lattice).
pub fn directions(count: usize) -> impl Iterator<Item = DVec3> {
    let golden = PI * (3.0 - 5f64.sqrt());
    (0..count).map(move |index| {
        let y = 1.0 - (2 * index + 1) as f64 / count as f64;
        let radius = (1.0 - y * y).max(0.0).sqrt();
        let (sin, cos) = (index as f64 * golden).sin_cos();
        DVec3::new(radius * cos, y, radius * sin)
    })
}

/// Diffuse light from the surroundings as spherical harmonics, in the order
/// and scale the shaders evaluate them.
fn diffuse_harmonics(surroundings: impl Fn(DVec3) -> DVec3) -> [f64; 27] {
    const SAMPLES: usize = 8192;
    const BASIS: [f64; 9] = [
        0.282095, 0.488603, 0.488603, 0.488603, 1.092548, 1.092548, 0.315392, 1.092548, 0.546274,
    ];
    let mut sums = [0.0; 27];
    for direction in directions(SAMPLES) {
        let DVec3 { x, y, z } = direction;
        let radiance = surroundings(direction);
        let shape = [
            1.0,
            y,
            z,
            x,
            x * y,
            y * z,
            3.0 * z * z - 1.0,
            x * z,
            x * x - y * y,
        ];
        for k in 0..27 {
            sums[k] += radiance[k % 3] * shape[k / 3];
        }
    }
    std::array::from_fn(|k| {
        // Spread by the cosine law, per harmonic band.
        let spread = [1.0, 2.0 / 3.0, 0.25][[0, 1, 1, 1, 2, 2, 2, 2, 2][k / 3]];
        sums[k] * 4.0 * PI / SAMPLES as f64 * BASIS[k / 3].powi(2) * spread
    })
}

/// [`diffuse_harmonics`] of every place.
pub fn all_harmonics() -> [[f64; 27]; Lighting::ALL.len()] {
    Lighting::ALL.map(|lighting| {
        let setup = lighting.setup();
        let lobes = setup
            .lobes
            .each_ref()
            .map(|Lobe(axis, sharpness, color)| (axis.normalize(), *sharpness, *color));
        diffuse_harmonics(|direction| {
            let mut radiance = DVec3::from(setup.ambient);
            for (axis, sharpness, color) in lobes {
                radiance += DVec3::from(color) * (sharpness * (axis.dot(direction) - 1.0)).exp();
            }
            radiance
        })
    })
}

/// Diffuse light of a photographed place, as bright on average as the drawn
/// one (`drawn`), and how much brighter than the photograph that is.
pub fn place_harmonics(lighting: Lighting, place: &Place, drawn: &[f64; 27]) -> ([f64; 27], f64) {
    // The camera balances part of the color of the place away.
    let real = diffuse_harmonics(|direction| {
        let light = place.radiance(direction);
        light.lerp(
            DVec3::splat(luminance(light.to_array())),
            1.0 - lighting.tint(),
        )
    });
    let level = |light: &[f64; 27]| 0.2126 * light[0] + 0.7152 * light[1] + 0.0722 * light[2];
    let scale = level(drawn) / level(&real);
    // Photographers fill the shadows in with a reflector: a little light from
    // everywhere, and of the drawn one, which reaches the side away from the key.
    let light = std::array::from_fn(|k| {
        let reflector = if k < 3 { 0.24 * drawn[k] } else { 0.0 };
        0.92 * scale * real[k] + 0.22 * drawn[k] + reflector
    });
    (light, scale)
}

/// Matrix of a parallel light that covers the whole volume.
pub fn light_matrix(towards: DVec3, volume: &Volume) -> DMat4 {
    let DVec3 { x, y, z } = towards;
    // Must match `basis` in occlusion.frag.
    let sign = if z >= 0.0 { 1.0 } else { -1.0 };
    let a = -1.0 / (sign + z);
    let b = x * y * a;
    let tangent = DVec3::new(1.0 + sign * x * x * a, sign * b, -sign * x);
    let bitangent = DVec3::new(b, sign + y * y * a, -y);
    let Volume { center, radius } = *volume;
    let row = |axis: DVec3| (axis / radius).extend(-axis.dot(center) / radius);
    DMat4::from_cols(row(tangent), row(bitangent), row(-towards), DVec4::W).transpose()
}

/// Side of the skin light table.
pub const SKIN_TABLE: usize = 64;

/// How light falls off on skin (sRGB-like square roots, RGBA): columns by the
/// angle to the light, rows by curvature from 0 to 1/mm.
pub fn skin_table() -> Vec<u8> {
    // How far red, green and blue travel under the skin: variance (mm2) and weights.
    const PROFILE: [(f64, [f64; 3]); 6] = [
        (0.0064, [0.233, 0.455, 0.649]),
        (0.0484, [0.1, 0.336, 0.344]),
        (0.187, [0.118, 0.198, 0.0]),
        (0.567, [0.113, 0.007, 0.007]),
        (1.99, [0.358, 0.004, 0.0]),
        (7.41, [0.078, 0.0, 0.0]),
    ];
    const SAMPLES: usize = 96;
    let fraction = |index: usize| index as f64 / (SKIN_TABLE - 1) as f64;
    let mut table = Vec::with_capacity(SKIN_TABLE * SKIN_TABLE * 4);
    for row in 0..SKIN_TABLE {
        let curvature = fraction(row);
        // Weight of each angle around the ring of skin, per color.
        let mut kernel: Vec<(f64, [f64; 3])> = Vec::new();
        if row > 0 {
            for (variance, weights) in PROFILE {
                let extent = (6.0 * variance.sqrt() * curvature * 1.05).min(PI);
                let step = 2.0 * extent / (SAMPLES - 1) as f64;
                for index in 0..SAMPLES {
                    let angle = -extent + index as f64 * step;
                    let distance = 2.0 / curvature * (angle.abs() / 2.0).sin();
                    let end = if index == 0 || index == SAMPLES - 1 {
                        0.5
                    } else {
                        1.0
                    };
                    let weight = end * step * (-distance * distance / (2.0 * variance)).exp()
                        / (2.0 * PI * variance);
                    kernel.push((angle, weights.map(|channel| channel * weight)));
                }
            }
        }
        for column in 0..SKIN_TABLE {
            let cosine = fraction(column) * 2.0 - 1.0;
            let theta = cosine.acos();
            let mut light = DVec3::ZERO;
            let mut total = DVec3::ZERO;
            for &(angle, weights) in &kernel {
                let weights = DVec3::from(weights);
                light += weights * (theta + angle).cos().max(0.0);
                total += weights;
            }
            let light = if row > 0 {
                light / total
            } else {
                DVec3::splat(cosine.max(0.0))
            };
            let encode = |value: f64| (value.clamp(0.0, 1.0).sqrt() * 255.0).round() as u8;
            table.extend([encode(light.x), encode(light.y), encode(light.z), 255]);
        }
    }
    table
}

/// Taps of the light spreading under the skin, along one direction.
const SCATTER_TAPS: usize = 25;
/// Distance (mm) of the outermost taps.
const SCATTER_REACH: f64 = 5.0;

/// Shares of red, green and blue, and distance (mm), of every tap.
///
/// Sum of Gaussians for skin by d'Eon and Luebke (GPU Gems 3, chapter 14):
/// variances in mm2 and weights.
pub fn scatter_kernel() -> Vec<f64> {
    const PROFILE: [(f64, [f64; 3]); 6] = [
        (0.0064, [0.233, 0.455, 0.649]),
        (0.0484, [0.100, 0.336, 0.344]),
        (0.187, [0.118, 0.198, 0.0]),
        (0.567, [0.113, 0.007, 0.007]),
        (1.99, [0.358, 0.004, 0.0]),
        (7.41, [0.078, 0.0, 0.0]),
    ];
    const STEPS: usize = 200;
    let half = (SCATTER_TAPS / 2) as f64;
    // Closer together in the middle.
    let place = |tap: f64| {
        let along = (tap - half) / half;
        SCATTER_REACH * along * along.abs()
    };
    (0..SCATTER_TAPS)
        .flat_map(|tap| {
            let tap = tap as f64;
            let (from, to) = (place(tap - 0.5), place(tap + 0.5));
            let mut share = [0.0; 3];
            for step in 0..STEPS {
                let x = from + (to - from) * (step as f64 + 0.5) / STEPS as f64;
                for (variance, weights) in PROFILE {
                    let density = (-x * x / (2.0 * variance)).exp()
                        / (2.0 * std::f64::consts::PI * variance).sqrt();
                    for (share, weight) in share.iter_mut().zip(weights) {
                        *share += weight * density * (to - from) / STEPS as f64;
                    }
                }
            }
            let [red, green, blue] = share;
            [red, green, blue, place(tap)]
        })
        .collect()
}
