//! Photographs of real places that light the portraits.
//!
//! Derived from Poly Haven (CC0); see `data/places/LICENSE.txt` and
//! `tools/build_places.py`.

use std::f64::consts::{PI, TAU};

use glam::DVec3;
use wgpu::{TextureFormat, TextureUsages, TextureView};

use crate::lighting::Lighting;

/// In the order of [`Lighting::ALL`].
const PHOTOGRAPHS: [&[u8]; Lighting::ALL.len()] = [
    include_bytes!("../data/places/studio.png"),
    include_bytes!("../data/places/passport.png"),
    include_bytes!("../data/places/stadium.png"),
    include_bytes!("../data/places/daylight.png"),
    include_bytes!("../data/places/overcast.png"),
    include_bytes!("../data/places/sunset.png"),
];

/// Surroundings of the camera; the middle of the picture is ahead of it.
pub struct Place {
    pub texture: TextureView,
    /// Reduced copies of the picture, for soft reflections.
    pub levels: u32,
    width: usize,
    /// Linear color, top row first. The average brightness is 1.
    pixels: Vec<[f32; 3]>,
}

fn half(value: f32) -> u16 {
    // Positive, and small enough for the format.
    let bits = value.clamp(0.0, 60000.0).to_bits();
    let exponent = (bits >> 23) as i32 - 112;
    match exponent {
        ..=0 => 0,
        _ => (((exponent as u32) << 10) | ((bits >> 13) & 0x3ff)) as u16,
    }
}

impl Place {
    pub fn load(device: &wgpu::Device, queue: &wgpu::Queue, lighting: Lighting) -> Self {
        // The pictures are fixed at build time: malformed data is a packaging bug.
        let picture = std::io::Cursor::new(PHOTOGRAPHS[lighting as usize]);
        let mut reader = png::Decoder::new(picture).read_info().expect("place");
        let mut data = vec![0; reader.output_buffer_size().expect("place size")];
        let info = reader.next_frame(&mut data).expect("place data");
        let width = info.width as usize;
        let pixels: Vec<[f32; 3]> = data
            .as_chunks::<4>()
            .0
            .iter()
            .map(|&[r, g, b, exponent]| {
                let scale = 2f32.powi(i32::from(exponent) - 136);
                [r, g, b].map(|channel| f32::from(channel) * scale)
            })
            .collect();
        // Down to 8 x 4: smaller ones would mix the sky with the ground.
        let levels = width.ilog2() - 2;
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("face place"),
            size: wgpu::Extent3d {
                width: info.width,
                height: info.height,
                depth_or_array_layers: 1,
            },
            mip_level_count: levels,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: TextureFormat::Rgba16Float,
            usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let mut level = (width, pixels.clone());
        let mut finer = None;
        for mip_level in 0..levels {
            let (width, pixels) = &level;
            let size = wgpu::Extent3d {
                width: *width as u32,
                height: (pixels.len() / width) as u32,
                depth_or_array_layers: 1,
            };
            // Softer reflections than a mean of squares gives.
            let rough = (*width <= SOFT).then(|| {
                let source = finer.as_ref().unwrap_or(&level);
                reflected(source, *width, roughness_of(mip_level, levels))
            });
            let halves: Vec<[u16; 4]> = rough
                .as_ref()
                .unwrap_or(pixels)
                .iter()
                .map(|&[r, g, b]| [half(r), half(g), half(b), half(1.0)])
                .collect();
            queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    mip_level,
                    ..texture.as_image_copy()
                },
                bytemuck::cast_slice(&halves),
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(size.width * 8),
                    rows_per_image: None,
                },
                size,
            );
            let next = halved(*width, pixels);
            finer = Some(std::mem::replace(&mut level, next));
        }
        Self {
            texture: texture.create_view(&Default::default()),
            levels,
            width,
            pixels,
        }
    }

    /// Light from a direction relative to the camera.
    pub fn radiance(&self, direction: DVec3) -> DVec3 {
        let height = self.pixels.len() / self.width;
        // Inverse of `towards`.
        let u = direction.x.atan2(-direction.z) / TAU + 0.5;
        let v = direction.y.clamp(-1.0, 1.0).acos() / PI;
        let at = |t: f64, size: usize| ((t * size as f64) as usize).min(size - 1);
        let pixel = self.pixels[at(v, height) * self.width + at(u, self.width)];
        DVec3::from(pixel.map(f64::from))
    }
}

/// Widest copy of the picture that is blurred like a reflection.
const SOFT: usize = 64;

/// Roughness (GGX alpha) that a reduced copy stands for; `environmentSpecular`
/// in mesh.frag reads them the same way.
fn roughness_of(level: u32, levels: u32) -> f64 {
    2f64.powi(level as i32 + 1 - levels as i32) / 1.3
}

/// Direction of the middle of a pixel, relative to the camera, and the solid
/// angle of the pixel.
fn towards(index: usize, width: usize) -> (DVec3, f64) {
    let height = width / 2;
    let down = ((index / width) as f64 + 0.5) / height as f64 * PI;
    let around = ((index % width) as f64 + 0.5) / width as f64 * TAU - PI;
    let (rim, up) = down.sin_cos();
    (
        DVec3::new(rim * around.sin(), up, -rim * around.cos()),
        rim * PI / height as f64 * TAU / width as f64,
    )
}

/// What a rough surface reflects in every direction, for a view along the
/// normal (Karis 2013, "Real Shading in Unreal Engine 4").
fn reflected((from, pixels): &(usize, Vec<[f32; 3]>), width: usize, alpha: f64) -> Vec<[f32; 3]> {
    let source: Vec<_> = pixels
        .iter()
        .enumerate()
        .map(|(index, &color)| {
            let (way, solid) = towards(index, *from);
            (way.as_vec3(), solid as f32, glam::Vec3::from(color))
        })
        .collect();
    let square = (alpha * alpha) as f32;
    (0..width * width / 2)
        .map(|index| {
            let normal = towards(index, width).0.as_vec3();
            let (mut sum, mut total) = (glam::Vec3::ZERO, 0.0);
            for &(way, solid, color) in &source {
                let cosine = normal.dot(way);
                if cosine > 0.0 {
                    // Squared cosine to the half vector.
                    let half = 0.5 + 0.5 * cosine;
                    let spread = half * (square - 1.0) + 1.0;
                    let weight = cosine * solid / (spread * spread);
                    sum += color * weight;
                    total += weight;
                }
            }
            (sum / total).to_array()
        })
        .collect()
}

fn halved(width: usize, pixels: &[[f32; 3]]) -> (usize, Vec<[f32; 3]>) {
    let half = width / 2;
    let small = (0..pixels.len() / 4)
        .map(|index| {
            let corner = index / half * 2 * width + index % half * 2;
            let around = [corner, corner + 1, corner + width, corner + width + 1];
            [0, 1, 2].map(|k| around.iter().map(|&at| pixels[at][k]).sum::<f32>() / 4.0)
        })
        .collect();
    (half, small)
}
