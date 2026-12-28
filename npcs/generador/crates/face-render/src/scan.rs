//! Fine skin detail taken from a scanned head.
//!
//! Derived from "Infinite, 3D Head Scan" by Lee Perry-Smith (CC BY 3.0); see
//! `data/LICENSE-SCAN.txt` and `tools/build_skin_scan.py`.

use face_core::Sheet;
use wgpu::{TextureFormat, TextureUsages, TextureView, TextureViewDimension};

const RELIEF: &[u8] = include_bytes!("../data/skin-relief.png");
const TONE: &[u8] = include_bytes!("../data/skin-tone.png");
/// From MakeHuman (CC0); see `tools/build_skin_ages.py`.
const AGES: &[u8] = include_bytes!("../data/skin-ages.png");
/// From generated pictures; see `data/LICENSE-MICRO.txt`.
const MICRO: &[u8] = include_bytes!("../data/skin-micro.png");
const MICRO_AGES: [f64; 3] = [20.0, 40.0, 70.0];
/// From photographs (CC BY); see `data/LICENSE-IRISES.txt`.
const IRISES: &[u8] = include_bytes!("../data/irises.png");
const MORE_IRISES: &[u8] = include_bytes!("../data/irises-more.png");

/// Cloth of the hats: slopes and tone, a layer for each; see
/// `tools/build_accessories.py`.
const HATS: &[u8] = include_bytes!("../data/hats.png");

/// Folds of forehead, brows, eyes and cheeks, and the fine lines of old skin; see `tools/build_wrinkles.py`.
const WRINKLES: &[u8] = include_bytes!("../data/wrinkles.png");
/// Slope, tone and roughness of cloth, a layer for each; see
/// `tools/build_fabrics.py`.
const FABRICS: &[u8] = include_bytes!("../data/fabrics.png");

/// Distance to the outline and shading of numbers, crests and tattoos, a layer
/// for each; see `tools/build_marks.py`.
const MARKS: &[u8] = include_bytes!("../data/marks.png");

/// Height (one channel) and tone (brightness, redness, shine) of the skin.
pub struct SkinScan {
    pub relief: TextureView,
    pub tone: TextureView,
    /// Relative color of the face by tone, sex and age.
    pub ages: TextureView,
    /// Pores of forehead, cheek and nose, and lines of the lips, a layer for
    /// each of [`MICRO_AGES`]; then one for each of the people of
    /// `SkinDetail`, with the chin instead of the lips.
    pub micro: TextureView,
    /// Patterns of four irises.
    pub irises: TextureView,
    /// Three more, for players with extras.
    pub more_irises: TextureView,
    pub hats: TextureView,
    pub wrinkles: TextureView,
    pub fabrics: TextureView,
    pub marks: TextureView,
    /// For figures without garments of their own.
    pub no_garments: TextureView,
}

/// The pictures on some garments: two layers for each.
pub fn garments(device: &wgpu::Device, queue: &wgpu::Queue, sheets: &[&Sheet]) -> TextureView {
    let side = sheets.iter().map(|sheet| sheet.side).max().unwrap_or(1);
    let layers = sheets.iter().flat_map(|sheet| {
        let sheet = sheet.sized(side);
        [sheet.color, sheet.relief].map(|data| Pixels {
            side: side as usize,
            channels: 4,
            data,
        })
    });
    let mut layers: Vec<_> = layers.collect();
    if layers.is_empty() {
        layers.push(Pixels {
            side: 1,
            channels: 4,
            data: vec![128; 4],
        });
    }
    let format = TextureFormat::Rgba8Unorm;
    Pixels::upload_layers(layers, device, queue, format, TextureViewDimension::D2Array)
}

/// The two layers of `micro` next to an age, the share of the second and the
/// gain that keeps a mixture as deep as its parts.
pub fn micro_layers(age: f64) -> [f64; 4] {
    let [young, middle, old] = MICRO_AGES;
    let (first, from, to) = if age < middle {
        (0.0, young, middle)
    } else {
        (1.0, middle, old)
    };
    let share = ((age - from) / (to - from)).clamp(0.0, 1.0);
    // Older people than the last ones have deeper lines.
    let deeper = 1.0 + 0.9 * ((age - 60.0) / 20.0).clamp(0.0, 1.25);
    [first, first + 1.0, share, deeper / share.hypot(1.0 - share)]
}

/// The layer of `micro` with the pores of a person; the gains of those of the
/// age and of the person: with the years the first ones take over; and what is
/// left of the relief of the scan, which is the same for everybody.
pub fn micro_person(person: Option<u8>, age: f64) -> [f64; 4] {
    let Some(person) = person else {
        return [0.0, 1.0, 0.0, 1.0];
    };
    let share = 1.0 - 0.75 * ((age - 30.0) / 35.0).clamp(0.0, 1.0);
    let length = share.hypot(1.0 - share);
    let layer = MICRO_AGES.len() as f64 + f64::from(person);
    [
        layer,
        (1.0 - share) / length,
        1.35 * share / length,
        1.0 - 0.4 * share,
    ]
}

struct Pixels {
    side: usize,
    channels: usize,
    data: Vec<u8>,
}

impl Pixels {
    /// The images are fixed at build time, so malformed data is a packaging bug.
    fn decode(bytes: &[u8]) -> Self {
        let decoder = png::Decoder::new(std::io::Cursor::new(bytes));
        let mut reader = decoder.read_info().expect("skin image");
        let mut data = vec![0; reader.output_buffer_size().expect("skin image size")];
        let info = reader.next_frame(&mut data).expect("skin image data");
        Self {
            side: info.width as usize,
            channels: info.color_type.samples(),
            data,
        }
    }

    /// Graphics cards have no three-channel images.
    fn opaque(self) -> Self {
        let data = self.data.as_chunks::<3>().0;
        Self {
            channels: 4,
            data: data.iter().flat_map(|&[r, g, b]| [r, g, b, 255]).collect(),
            ..self
        }
    }

    /// Squares below each other.
    fn layers(self) -> Vec<Self> {
        self.data
            .chunks_exact(self.side * self.side * self.channels)
            .map(|data| Self {
                data: data.to_vec(),
                ..self
            })
            .collect()
    }

    /// Half the size, for skin seen from further away.
    fn halved(&self) -> Self {
        let side = self.side / 2;
        let at = |x: usize, y: usize, channel: usize| {
            u32::from(self.data[(y * self.side + x) * self.channels + channel])
        };
        let mut data = Vec::with_capacity(side * side * self.channels);
        for y in 0..side {
            for x in 0..side {
                for channel in 0..self.channels {
                    let sum = at(2 * x, 2 * y, channel)
                        + at(2 * x + 1, 2 * y, channel)
                        + at(2 * x, 2 * y + 1, channel)
                        + at(2 * x + 1, 2 * y + 1, channel);
                    data.push(((sum + 2) / 4) as u8);
                }
            }
        }
        Self {
            side,
            data,
            ..*self
        }
    }

    fn upload(
        self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: TextureFormat,
    ) -> TextureView {
        Self::upload_layers(vec![self], device, queue, format, TextureViewDimension::D2)
    }

    /// All `layers` have the same size.
    fn upload_layers(
        layers: Vec<Self>,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: TextureFormat,
        dimension: TextureViewDimension,
    ) -> TextureView {
        let side = layers[0].side as u32;
        let levels = side.ilog2() + 1;
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("face skin scan"),
            size: wgpu::Extent3d {
                width: side,
                height: side,
                depth_or_array_layers: layers.len() as u32,
            },
            mip_level_count: levels,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
            view_formats: &[],
        });
        for (layer, mut pixels) in layers.into_iter().enumerate() {
            for level in 0..levels {
                let side = pixels.side as u32;
                queue.write_texture(
                    wgpu::TexelCopyTextureInfo {
                        mip_level: level,
                        origin: wgpu::Origin3d {
                            x: 0,
                            y: 0,
                            z: layer as u32,
                        },
                        ..texture.as_image_copy()
                    },
                    &pixels.data,
                    wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(side * pixels.channels as u32),
                        rows_per_image: None,
                    },
                    wgpu::Extent3d {
                        width: side,
                        height: side,
                        depth_or_array_layers: 1,
                    },
                );
                if side > 1 {
                    pixels = pixels.halved();
                }
            }
        }
        texture.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(dimension),
            ..Default::default()
        })
    }
}

impl SkinScan {
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Self {
        Self {
            no_garments: garments(device, queue, &[]),
            relief: Pixels::decode(RELIEF).upload(device, queue, TextureFormat::R8Unorm),
            tone: Pixels::decode(TONE)
                .opaque()
                .upload(device, queue, TextureFormat::Rgba8Unorm),
            ages: Pixels::decode(AGES)
                .opaque()
                .upload(device, queue, TextureFormat::Rgba8Unorm),
            micro: Pixels::upload_layers(
                Pixels::decode(MICRO).layers(),
                device,
                queue,
                TextureFormat::Rgba8Unorm,
                TextureViewDimension::D2Array,
            ),
            hats: Pixels::upload_layers(
                Pixels::decode(HATS).opaque().layers(),
                device,
                queue,
                TextureFormat::Rgba8Unorm,
                TextureViewDimension::D2Array,
            ),
            wrinkles: Pixels::upload_layers(
                Pixels::decode(WRINKLES).layers(),
                device,
                queue,
                TextureFormat::Rgba8Unorm,
                TextureViewDimension::D2Array,
            ),
            fabrics: Pixels::upload_layers(
                Pixels::decode(FABRICS).layers(),
                device,
                queue,
                TextureFormat::Rgba8Unorm,
                TextureViewDimension::D2Array,
            ),
            marks: Pixels::upload_layers(
                Pixels::decode(MARKS).layers(),
                device,
                queue,
                TextureFormat::Rg8Unorm,
                TextureViewDimension::D2Array,
            ),
            irises: Pixels::decode(IRISES).opaque().upload(
                device,
                queue,
                TextureFormat::Rgba8Unorm,
            ),
            more_irises: Pixels::decode(MORE_IRISES).opaque().upload(
                device,
                queue,
                TextureFormat::Rgba8Unorm,
            ),
        }
    }
}
