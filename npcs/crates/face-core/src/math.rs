//! Small numeric helpers. Geometry is computed in `f64` and stored in `f32`.

pub(crate) type Vec3 = [f64; 3];

pub(crate) fn smoothstep(low: f64, high: f64, value: f64) -> f64 {
    let t = ((value - low) / (high - low)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

pub(crate) fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

pub(crate) fn add(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

pub(crate) fn sub(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

pub(crate) fn scale(a: Vec3, factor: f64) -> Vec3 {
    a.map(|value| value * factor)
}

pub(crate) fn dot(a: Vec3, b: Vec3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub(crate) fn cross(a: Vec3, b: Vec3) -> Vec3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

pub(crate) fn length(a: Vec3) -> f64 {
    dot(a, a).sqrt()
}

pub(crate) fn lerp3(a: Vec3, b: Vec3, t: f64) -> Vec3 {
    [
        lerp(a[0], b[0], t),
        lerp(a[1], b[1], t),
        lerp(a[2], b[2], t),
    ]
}

/// Unit vector, or `fallback` when `a` has no direction.
pub(crate) fn normalize_or(a: Vec3, fallback: Vec3) -> Vec3 {
    let size = length(a);
    if size > 1e-12 {
        scale(a, 1.0 / size)
    } else {
        fallback
    }
}

pub(crate) fn normalize(a: Vec3) -> Vec3 {
    normalize_or(a, [0.0, 0.0, 1.0])
}

/// Component of `a` orthogonal to the unit `axis`.
pub(crate) fn orthogonal(a: Vec3, axis: Vec3) -> Vec3 {
    sub(a, scale(axis, dot(a, axis)))
}

pub(crate) fn wide(a: [f32; 3]) -> Vec3 {
    a.map(f64::from)
}

pub(crate) fn narrow(a: Vec3) -> [f32; 3] {
    a.map(|value| value as f32)
}

/// Weighted sum of three points.
pub(crate) fn blend(points: [Vec3; 3], weights: Vec3) -> Vec3 {
    let axis = |k: usize| {
        weights[0] * points[0][k] + weights[1] * points[1][k] + weights[2] * points[2][k]
    };
    [axis(0), axis(1), axis(2)]
}

pub(crate) fn round_to(value: f64, places: i32) -> f64 {
    let factor = 10f64.powi(places);
    (value * factor).round() / factor
}

/// sRGB channel (0..1) to linear light.
pub fn srgb_to_linear(value: f64) -> f64 {
    if value <= 0.04045 {
        value / 12.92
    } else {
        ((value + 0.055) / 1.055).powf(2.4)
    }
}

pub(crate) fn linear_to_srgb(value: f64) -> f64 {
    if value <= 0.003_130_8 {
        value * 12.92
    } else {
        1.055 * value.powf(1.0 / 2.4) - 0.055
    }
}

/// Dyed cloth in linear light: it is never as dark, as bright or as pure as a
/// color on a screen. Its luminance stays between 0.025 and 0.72.
pub fn cloth_color(color: Vec3) -> Vec3 {
    const DARK: f64 = 0.025;
    const BRIGHT: f64 = 0.72;
    let light = color.map(srgb_to_linear);
    let [low, high] = [f64::min, f64::max].map(|pick| light.into_iter().reduce(pick).unwrap());
    let purity = (high - low) / high.max(1e-6);
    // A pure color is a dye that takes away most of the light.
    let level = luminance(light) * (1.0 - 0.4 * purity * purity);
    let soft = |value: f64| 1.0 - (-(value + 0.6 * value.powi(3))).exp();
    let span = BRIGHT - DARK;
    let target = DARK + span * soft(level / span) / soft(1.0 / span);
    let kept = 1.0 - 0.12 * purity * purity;
    let scale = target / luminance(light).max(1e-6);
    light.map(|value| target + (value * scale - target) * kept)
}

pub(crate) fn luminance(linear: Vec3) -> f64 {
    dot(linear, [0.2126, 0.7152, 0.0722])
}
