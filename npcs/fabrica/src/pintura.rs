//! Texturas: pintar, rellenar los huecos y guardarlas como las lee el juego.

use face_core::srgb_to_linear;
use std::path::Path;
use std::process::Command;

/// Un lienzo cuadrado en luz lineal.
pub struct Canvas {
    pub size: usize,
    pub color: Vec<[f32; 3]>,
    /// Cuánto hay pintado de cada punto.
    pub alpha: Vec<f32>,
    /// Altura de lo pintado: lo más alto tapa lo demás. `None` lo deja en el
    /// orden en que llega.
    height: Option<Vec<f32>>,
}

impl Canvas {
    pub fn new(size: usize) -> Self {
        Self {
            size,
            color: vec![[0.0; 3]; size * size],
            alpha: vec![0.0; size * size],
            height: Some(vec![f32::MIN; size * size]),
        }
    }

    /// Para pintar encima de algo que ya está pintado.
    pub fn over(size: usize, color: Vec<[f32; 3]>, alpha: Vec<f32>) -> Self {
        Self {
            size,
            color,
            alpha,
            height: None,
        }
    }

    /// Una raya con los extremos entre 0 y 1 y el ancho en puntos.
    pub fn line(
        &mut self,
        a: [f32; 2],
        b: [f32; 2],
        width: f32,
        color: [f32; 3],
        opacity: f32,
        height: f32,
    ) {
        let side = self.size as f32;
        let [a, b] = [a, b].map(|p| p.map(|value| value * side - 0.5));
        let half = width / 2.0;
        let way = [b[0] - a[0], b[1] - a[1]];
        let long = (way[0] * way[0] + way[1] * way[1]).max(1e-9);
        let range = |k: usize| {
            let low = (a[k].min(b[k]) - half - 0.5).ceil().max(0.0) as usize;
            let high = (a[k].max(b[k]) + half + 0.5).floor().min(side - 1.0);
            low..(high.max(-1.0) + 1.0) as usize
        };
        for y in range(1) {
            for x in range(0) {
                let from = [x as f32 - a[0], y as f32 - a[1]];
                let t = ((from[0] * way[0] + from[1] * way[1]) / long).clamp(0.0, 1.0);
                let gap = (from[0] - way[0] * t).hypot(from[1] - way[1] * t);
                let cover = (half + 0.5 - gap).clamp(0.0, 1.0) * opacity;
                if cover <= 0.0 {
                    continue;
                }
                let at = y * self.size + x;
                let mut share = cover;
                if let Some(heights) = &mut self.height {
                    if height >= heights[at] {
                        if cover > 0.5 {
                            heights[at] = height;
                        }
                    } else {
                        // Por debajo solo rellena lo que queda sin pintar.
                        share *= 1.0 - self.alpha[at];
                    }
                    if self.alpha[at] <= 0.0 {
                        share = 1.0;
                    }
                }
                let own = &mut self.color[at];
                *own = [0, 1, 2].map(|k| own[k] + (color[k] - own[k]) * share);
                self.alpha[at] += (1.0 - self.alpha[at]) * cover;
            }
        }
    }

    /// Cierra los claros pequeños de lo que está casi lleno. Solo cuentan los
    /// puntos de `used`, y los demás se quedan como el más cercano de ellos.
    pub fn close_gaps(&mut self, rows: std::ops::Range<usize>, reach: usize, used: &[f32]) {
        let size = self.size;
        let blur = |data: &[f32], step: usize| -> Vec<f32> {
            let mut out = vec![0.0; data.len()];
            for y in rows.clone() {
                for x in 0..size {
                    let at = y * size + x;
                    let place = if step == 1 { x } else { y };
                    let (low, high) = (place.saturating_sub(reach), (place + reach).min(size - 1));
                    let sum: f32 = (low..=high)
                        .map(|k| data[at + k * step - place * step])
                        .sum();
                    out[at] = sum / (high - low + 1) as f32;
                }
            }
            out
        };
        let own: Vec<f32> = self
            .alpha
            .iter()
            .zip(used)
            .map(|(alpha, used)| alpha * used)
            .collect();
        let (around, whole) = (blur(&blur(&own, 1), size), blur(&blur(used, 1), size));
        for y in rows.clone() {
            for at in y * size..(y + 1) * size {
                let full = ((around[at] / whole[at].max(1e-6) - 0.45) / 0.15).clamp(0.0, 1.0);
                if self.alpha[at] <= 0.0 && full > 0.0 {
                    self.alpha[at] = 1e-3;
                }
                self.alpha[at] = self.alpha[at].max(full);
            }
        }
        let mut alpha: Vec<[f32; 1]> = self.alpha.iter().map(|&a| [a]).collect();
        fill(size, &mut alpha, used);
        for at in rows.start * size..rows.end * size {
            if used[at] <= 0.0 {
                self.alpha[at] = alpha[at][0];
            }
        }
    }
}

/// Qué puntos de la textura usa una malla.
pub fn used(size: usize, triangles: impl Iterator<Item = [[f32; 2]; 3]>) -> Vec<f32> {
    let mut mask = vec![0.0; size * size];
    for triangle in triangles {
        let [a, b, c] = triangle.map(|p| p.map(|value| value * size as f32 - 0.5));
        let area = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
        let range = |k: usize| {
            let low = a[k].min(b[k]).min(c[k]).ceil().max(0.0) as usize;
            low..(a[k].max(b[k]).max(c[k]).floor().min(size as f32 - 1.0) + 1.0).max(0.0) as usize
        };
        for y in range(1) {
            for x in range(0) {
                let p = [x as f32, y as f32];
                let side = |a: [f32; 2], b: [f32; 2]| {
                    ((b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0])) * area.signum()
                };
                if side(a, b).min(side(b, c)).min(side(c, a)) >= 0.0 {
                    mask[y * size + x] = 1.0;
                }
            }
        }
    }
    mask
}

/// Extiende lo pintado por los huecos, para que al reducir no asome el fondo.
pub fn fill<const N: usize>(size: usize, data: &mut [[f32; N]], cover: &[f32]) {
    let mut levels = vec![(size, data.to_vec(), cover.to_vec())];
    while levels.last().unwrap().0 > 1 {
        let (size, data, cover) = levels.last().unwrap();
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

/// La mitad de lado, tantas veces como haga falta.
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

pub fn color_bytes(data: &[[f32; 3]], alpha: Option<&[f32]>) -> Vec<u8> {
    let byte = |value: f32| (value.clamp(0.0, 1.0) * 255.0).round() as u8;
    (data.iter().enumerate())
        .flat_map(|(at, color)| {
            let [r, g, b] = color.map(|value| byte(to_srgb(value)));
            [r, g, b, alpha.map_or(255, |alpha| byte(alpha[at]))]
        })
        .collect()
}

pub fn plain_bytes(data: &[[f32; 3]]) -> Vec<u8> {
    data.iter()
        .flat_map(|own| {
            let [r, g, b] = own.map(|value| (value.clamp(0.0, 1.0) * 255.0).round() as u8);
            [r, g, b, 255]
        })
        .collect()
}

/// Dos ejes del relieve (−1 a 1) como los guarda una textura.
pub fn relief_bytes(data: &[[f32; 2]]) -> Vec<u8> {
    let whole: Vec<[f32; 3]> = data
        .iter()
        .map(|&[x, y]| {
            let z = (1.0 - x * x - y * y).max(0.0).sqrt();
            [x * 0.5 + 0.5, y * 0.5 + 0.5, z * 0.5 + 0.5]
        })
        .collect();
    plain_bytes(&whole)
}

pub fn write_png(path: &Path, size: usize, pixels: &[u8]) {
    let file = std::io::BufWriter::new(std::fs::File::create(path).unwrap());
    let mut encoder = png::Encoder::new(file, size as u32, size as u32);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_compression(png::Compression::Fast);
    encoder
        .write_header()
        .unwrap()
        .write_image_data(pixels)
        .unwrap();
}

/// PNG a KTX2 (BC7 con zstd), igual que `tools/rocketbox/import.mjs`.
/// Devuelve lo que ocupa el archivo.
pub fn to_ktx2(tools: &Path, png: &Path, out: &Path, srgb: bool) -> u64 {
    let run = |name: &str, args: &[&str]| {
        let done = Command::new(tools.join(name)).args(args).output();
        let done = done.unwrap_or_else(|e| panic!("{name}: {e}"));
        assert!(
            done.status.success(),
            "{name}: {}",
            String::from_utf8_lossy(&done.stderr)
        );
    };
    let text = |path: &Path| path.to_str().expect("ruta en UTF-8").to_owned();
    let [first, second] = ["uastc.ktx2", "bc7.ktx2"].map(|end| png.with_extension(end));
    let (oetf, primaries) = if srgb {
        ("srgb", "srgb")
    } else {
        ("linear", "none")
    };
    run(
        "toktx",
        &[
            "--t2",
            "--encode",
            "uastc",
            "--uastc_quality",
            "2",
            "--genmipmap",
            "--threads",
            "2",
            "--assign_oetf",
            oetf,
            "--assign_primaries",
            primaries,
            &text(&first),
            &text(png),
        ],
    );
    run(
        "ktx",
        &[
            "transcode",
            "--target",
            "bc7",
            &text(&first),
            &text(&second),
        ],
    );
    run(
        "ktx",
        &["deflate", "--zstd", "10", &text(&second), &text(out)],
    );
    for path in [&first, &second] {
        std::fs::remove_file(path).unwrap();
    }
    std::fs::metadata(out).unwrap().len()
}
