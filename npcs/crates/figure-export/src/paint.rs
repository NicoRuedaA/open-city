//! Pictures: filling their gaps, making them smaller and packing them.

use face_core::srgb_to_linear;

/// Spread what is painted over the gaps, so that nothing else shows at the
/// edges of the pieces.
pub fn fill<const N: usize>(size: usize, data: &mut [[f32; N]], cover: &[f32]) {
    let mut levels = vec![(size, data.to_vec(), cover.to_vec())];
    while levels[levels.len() - 1].0 > 1 {
        let (size, data, cover) = &levels[levels.len() - 1];
        let half = size / 2;
        let mut small = vec![[0.0; N]; half * half];
        let mut own = vec![0.0; half * half];
        for y in 0..half {
            for x in 0..half {
                let (mut sum, mut total) = ([0.0; N], 0.0);
                for at in [0, 1, *size, size + 1].map(|k| y * 2 * size + x * 2 + k) {
                    for k in 0..N {
                        sum[k] += data[at][k] * cover[at];
                    }
                    total += cover[at];
                }
                if total > 1e-6 {
                    small[y * half + x] = sum.map(|value| value / total);
                    own[y * half + x] = (total / 4.0f32).clamp(0.05, 1.0);
                }
            }
        }
        levels.push((half, small, own));
    }
    for k in (0..levels.len() - 1).rev() {
        let (fine, coarse) = levels.split_at_mut(k + 1);
        let (size, data, cover) = &mut fine[k];
        for (at, own) in data.iter_mut().enumerate() {
            if cover[at] <= 1e-6 {
                let (x, y) = (at % *size, at / *size);
                *own = coarse[0].1[y / 2 * (*size / 2) + x / 2];
            }
        }
    }
    data.copy_from_slice(&levels[0].1);
}

/// The mean of every square of pixels.
pub fn reduce<const N: usize>(size: usize, data: &[[f32; N]], to: usize) -> Vec<[f32; N]> {
    let by = size / to;
    (0..to * to)
        .map(|at| {
            let (x, y) = (at % to * by, at / to * by);
            let mut sum = [0.0; N];
            for row in 0..by {
                for own in &data[(y + row) * size + x..][..by] {
                    for k in 0..N {
                        sum[k] += own[k];
                    }
                }
            }
            sum.map(|value| value / (by * by) as f32)
        })
        .collect()
}

fn byte(value: f32) -> u8 {
    (value.clamp(0.0, 1.0) * 255.0).round() as u8
}

fn to_srgb(value: f32) -> f32 {
    let value = value.clamp(0.0, 1.0);
    let sharp = if value <= 0.003_130_8 {
        value * 12.92
    } else {
        1.055 * value.powf(1.0 / 2.4) - 0.055
    };
    debug_assert!((srgb_to_linear(sharp.into()) - f64::from(value)).abs() < 1e-3);
    sharp
}

pub fn color_bytes(data: &[[f32; 3]]) -> Vec<[u8; 3]> {
    let own = data.iter();
    own.map(|color| color.map(|value| byte(to_srgb(value))))
        .collect()
}

pub fn plain_bytes(data: &[[f32; 3]]) -> Vec<[u8; 3]> {
    data.iter().map(|own| own.map(byte)).collect()
}

/// Two axes of a normal (-1 to 1) as textures have them.
pub fn relief_bytes(data: &[[f32; 2]]) -> Vec<[u8; 3]> {
    let whole = data.iter().map(|&[x, y]| {
        let z = (1.0 - x * x - y * y).max(0.0).sqrt();
        [x, y, z].map(|value| byte(value * 0.5 + 0.5))
    });
    whole.collect()
}

pub fn png<const N: usize>(size: usize, pixels: &[[u8; N]]) -> Result<Vec<u8>, png::EncodingError> {
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, size as u32, size as u32);
    encoder.set_color(if N == 4 {
        png::ColorType::Rgba
    } else {
        png::ColorType::Rgb
    });
    encoder.set_compression(png::Compression::Balanced);
    encoder
        .write_header()?
        .write_image_data(pixels.as_flattened())?;
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gaps_take_the_color_next_to_them() {
        let mut data = vec![[0.0; 1]; 64];
        let mut cover = vec![0.0; 64];
        for at in [0, 1, 8, 9] {
            (data[at], cover[at]) = ([0.5], 1.0);
        }
        fill(8, &mut data, &cover);
        assert!(data.iter().all(|&[value]| (value - 0.5).abs() < 1e-6));
        assert_eq!(reduce(8, &data, 2).len(), 4);
    }
}
