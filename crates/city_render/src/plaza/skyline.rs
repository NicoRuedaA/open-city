//! Lo que se ve más allá del barrio: suelo hasta el horizonte, la avenida
//! que sigue, manzanas de casas y la sierra al fondo. Solo decorado; lo más
//! cercano para a los coches y a las personas.

use super::Builder;
use city_proto::city::{Rect, Sea, Skyline};
use crate::shape::{chance, linear, Shape};
use bevy::asset::RenderAssetUsages;
use bevy::image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor};
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

const BLOCK: f32 = 62.0;
const STREET: f32 = 13.0;
/// Metros que ocupa la textura de ventanas: 4 vanos por 4 plantas.
const TILE: Vec2 = Vec2::new(12.0, 13.0);

/// Fachada con ventanas, persianas y juntas de planta, con sus versiones
/// reducidas para que de lejos no parpadee.
fn windows_texture() -> Image {
    const N: usize = 512;
    let mut px = vec![[1.0f32; 3]; N * N];
    let fill = |px: &mut Vec<[f32; 3]>, x: (f32, f32), y: (f32, f32), c: [f32; 3]| {
        for j in (y.0 * N as f32) as usize..((y.1 * N as f32) as usize).min(N) {
            for i in (x.0 * N as f32) as usize..((x.1 * N as f32) as usize).min(N) {
                px[j * N + i] = c;
            }
        }
    };
    for (i, p) in px.iter_mut().enumerate() {
        let v = 0.93 + 0.07 * chance(i as u32);
        *p = [v; 3];
    }
    for f in 0..4 {
        for b in 0..4 {
            let (x, y) = (b as f32 / 4.0, f as f32 / 4.0);
            let r = chance((f * 4 + b) as u32 * 7 + 5);
            let tall = r > 0.35;
            let (top, bottom) = (y + 0.055, y + if tall { 0.215 } else { 0.165 });
            // Imposta de planta y su sombra.
            fill(&mut px, (x, x + 0.25), (y + 0.236, y + 0.250), [1.0, 0.97, 0.90]);
            fill(&mut px, (x, x + 0.25), (y, y + 0.006), [0.62, 0.58, 0.54]);
            // Recercado, persianas, hueco y cristal.
            fill(&mut px, (x + 0.075, x + 0.175), (top - 0.012, bottom + 0.008), [1.0, 0.97, 0.90]);
            let green = [0.10, 0.27, 0.19];
            fill(&mut px, (x + 0.040, x + 0.082), (top, bottom), green);
            fill(&mut px, (x + 0.168, x + 0.210), (top, bottom), green);
            if r > 0.82 {
                fill(&mut px, (x + 0.085, x + 0.165), (top, bottom), green);
            } else {
                fill(&mut px, (x + 0.085, x + 0.165), (top, bottom), [0.07, 0.10, 0.13]);
                fill(&mut px, (x + 0.123, x + 0.127), (top, bottom), [0.70, 0.68, 0.62]);
                fill(&mut px, (x + 0.085, x + 0.165), (top, top + 0.012), [0.03, 0.04, 0.05]);
            }
            if tall && r < 0.75 {
                // Balcón: canto claro, barandilla oscura y sombra debajo.
                fill(&mut px, (x + 0.055, x + 0.195), (bottom - 0.062, bottom - 0.056), [0.08, 0.08, 0.09]);
                for k in 0..14 {
                    let a = x + 0.056 + k as f32 * 0.010;
                    fill(&mut px, (a, a + 0.0025), (bottom - 0.062, bottom), [0.08, 0.08, 0.09]);
                }
                fill(&mut px, (x + 0.050, x + 0.200), (bottom, bottom + 0.010), [0.95, 0.90, 0.82]);
                fill(&mut px, (x + 0.055, x + 0.200), (bottom + 0.010, bottom + 0.020), [0.55, 0.52, 0.49]);
            }
        }
    }
    let mut data = Vec::new();
    let (mut level, mut n, mut levels) = (px, N, 0);
    loop {
        for p in &level {
            let c = Color::linear_rgb(p[0], p[1], p[2]).to_srgba();
            data.extend([c.red, c.green, c.blue, 1.0].map(|v| (v * 255.0).round() as u8));
        }
        levels += 1;
        if n == 1 {
            break;
        }
        let half = n / 2;
        level = (0..half * half)
            .map(|k| {
                let (i, j) = (k % half * 2, k / half * 2);
                std::array::from_fn(|c| (level[j * n + i][c] + level[j * n + i + 1][c] + level[(j + 1) * n + i][c] + level[(j + 1) * n + i + 1][c]) / 4.0)
            })
            .collect();
        n = half;
    }
    let mut image = Image::new_uninit(
        Extent3d { width: N as u32, height: N as u32, depth_or_array_layers: 1 },
        TextureDimension::D2,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.texture_descriptor.mip_level_count = levels;
    image.data = Some(data);
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        anisotropy_clamp: 8,
        ..default()
    });
    image
}

/// Casa: cuatro paredes con ventanas, cornisa, peto y azotea o tejado.
fn house(walls: &mut Shape, plain: &mut Shape, tf: Transform, w: f32, d: f32, floors: u32, seed: u32) {
    let h = floors as f32 * TILE.y / 4.0;
    let tint = [(0.86, 0.76, 0.58), (0.80, 0.62, 0.42), (0.74, 0.54, 0.45), (0.88, 0.85, 0.78), (0.74, 0.63, 0.46), (0.70, 0.66, 0.60), (0.84, 0.68, 0.48)]
        [(chance(seed + 1) * 7.0) as usize];
    let c = linear(tint.0, tint.1, tint.2).map(|v| v * 1.05);
    let shift = (chance(seed + 2) * 4.0).floor() / 4.0;
    for (n, along, half_n, half_a) in [(Vec3::X, Vec3::NEG_Z, w / 2.0, d / 2.0), (Vec3::NEG_X, Vec3::Z, w / 2.0, d / 2.0), (Vec3::Z, Vec3::X, d / 2.0, w / 2.0), (Vec3::NEG_Z, Vec3::NEG_X, d / 2.0, w / 2.0)] {
        // Vanos enteros en cada pared.
        let bays = (half_a * 2.0 / 3.0).round().max(1.0) / 4.0;
        let p = |a: f32, y: f32| tf.transform_point(n * half_n + along * a * half_a + Vec3::Y * y);
        let rows = floors as f32 / 4.0;
        let uv = |a: f32, y: f32| Vec2::new(shift + a * bays, -y * rows);
        walls.quad([p(-1.0, 0.0), p(1.0, 0.0), p(1.0, h), p(-1.0, h)], Some([uv(0.0, 0.0), uv(1.0, 0.0), uv(1.0, 1.0), uv(0.0, 1.0)]), c);
    }
    let at = |x: f32, y: f32, z: f32| tf * Transform::from_xyz(x, y, z);
    let stone = linear(0.84, 0.78, 0.67);
    plain.block(at(0.0, h + 0.15, 0.0), Vec3::new(w + 0.7, 0.3, d + 0.7), stone);
    // Bajo comercial oscuro con su toldo.
    let awning = [(0.45, 0.10, 0.08), (0.08, 0.28, 0.20), (0.10, 0.14, 0.32), (0.72, 0.66, 0.54)][(chance(seed + 3) * 4.0) as usize];
    plain.block(at(0.0, 1.45, 0.0), Vec3::new(w + 0.06, 2.7, d + 0.06), linear(0.13, 0.13, 0.14));
    plain.block(at(0.0, 2.95, 0.0), Vec3::new(w + 1.2, 0.22, d + 1.2), linear(awning.0, awning.1, awning.2));
    if chance(seed + 4) < 0.55 {
        // Tejado a cuatro aguas.
        let (a, b) = (w / 2.0 + 0.3, d / 2.0 + 0.3);
        let (top, c) = (h + 0.3 + a.min(b) * 0.42, linear(0.50, 0.33, 0.26));
        let r = (a - b).max(0.0);
        let s = (b - a).max(0.0);
        let q = |x: f32, y: f32, z: f32| tf.transform_point(Vec3::new(x, y, z));
        let y = h + 0.3;
        plain.quad([q(-a, y, b), q(a, y, b), q(r, top, s), q(-r, top, s)], None, c);
        plain.quad([q(a, y, -b), q(-a, y, -b), q(-r, top, -s), q(r, top, -s)], None, c);
        plain.quad([q(a, y, b), q(a, y, -b), q(r, top, -s), q(r, top, s)], None, c);
        plain.quad([q(-a, y, -b), q(-a, y, b), q(-r, top, s), q(-r, top, -s)], None, c);
    } else {
        plain.block(at(0.0, h + 0.6, 0.0), Vec3::new(w, 0.6, d), c);
        plain.block(at(0.0, h + 0.92, 0.0), Vec3::new(w - 0.5, 0.04, d - 0.5), linear(0.50, 0.36, 0.30));
        plain.block(at(w * 0.2, h + 1.9, d * 0.1), Vec3::new(3.4, 2.4, 2.8), stone);
    }
}

/// Suelo o mar hasta el horizonte y, si la ciudad los pide, casas y montes.
pub(super) fn skyline(b: &mut Builder, view: Option<&Skyline>, sea: Option<&Sea>, hollows: &[Vec<Vec2>]) {
    if let Some(sea) = sea {
        // El mar pasa por debajo de la ciudad: que no inunde los pasos inferiores.
        let holes: Vec<_> = b.city.tunnels.iter().flat_map(|t| t.sections().map(|i| t.quad(i, 0.3))).collect();
        b.commands.spawn((super::PlazaPiece, crate::scenic::sea(b.meshes, b.materials, b.assets, sea.level, &holes)));
        return;
    }
    // `near`: entre los distritos y la llanura, el suelo del relieve.
    let (mut ground, mut near) = (Shape::default(), Shape::default());
    let [x0, z0, x1, z1] = b.city.plain(2600.0);
    let mut flat = |lo: Vec2, hi: Vec2| ground.quad([Vec3::new(lo.x, -0.14, hi.y), Vec3::new(hi.x, -0.14, hi.y), Vec3::new(hi.x, -0.14, lo.y), Vec3::new(lo.x, -0.14, lo.y)], None, [1.0; 3]);
    let brought = !b.city.zones.is_empty() && b.city.zones.iter().all(|z| z.streets.as_ref().is_some_and(|m| m.hidden));
    if brought {
        // Con `hidden` en todos los distritos el suelo lo traen los modelos, también el de alrededor.
    } else if hollows.is_empty() && b.city.relief.is_none() {
        flat(Vec2::new(x0, z0), Vec2::new(x1, z1));
    } else {
        // Alrededor de los huecos y del relieve, cuatro losas; entre ellas, lo que dejan. Los distritos
        // ya traen su suelo.
        let (mut hollows, hills) = (hollows.to_vec(), b.city.relief.as_ref().map(|r| r.rect()));
        let (lo, hi) = hills.map_or_else(|| city_sim::hollow::bounds(&hollows), |[x0, z0, x1, z1]| (Vec2::new(x0, z0), Vec2::new(x1, z1)));
        let square = |[x0, z0, x1, z1]: Rect| vec![Vec2::new(x0, z0), Vec2::new(x1, z0), Vec2::new(x1, z1), Vec2::new(x0, z1)];
        hollows.extend(b.city.zones.iter().filter(|_| hills.is_some()).map(|z| square(z.rect())));
        for (a, c) in city_sim::hollow::frame(lo, hi, [x0, z0, x1, z1]) {
            flat(a, c);
        }
        for p in city_sim::hollow::cut(&[lo, Vec2::new(hi.x, lo.y), hi, Vec2::new(lo.x, hi.y)], &hollows) {
            for t in city_sim::hollow::triangles(&p) {
                let [a, b, c] = [t[0], t[1], t[2]].map(|p| Vec3::new(p.x, -0.14, p.y));
                if hills.is_some() { &mut near } else { &mut ground }.quad([a, c, b, b], None, [1.0; 3]);
            }
        }
    }
    let tiles = b.pal.baldosa.clone();
    if !ground.pos.is_empty() {
        b.backdrop(tiled(ground), &tiles);
    }
    if !near.pos.is_empty() {
        b.piece(tiled(near), &tiles, Transform::default());
    }
    let Some(view) = view else { return };
    let corners = |[x0, z0, x1, z1]: Rect| (Vec2::new(x0, z0), Vec2::new(x1, z1));
    let (built, reach) = (corners(view.built), corners(view.reach));
    let center = Vec2::from(view.center);
    // Final de la avenida y su dirección.
    let avenue = view.avenue.as_ref().map(|a| (Vec2::from(a.from), Vec2::from(a.direction).normalize()));
    // ¿Taparía la avenida algo de `half` metros puesto en `c`?
    let in_the_way = |c: Vec2, behind: f32, half: f32| avenue.is_some_and(|(end, dir)| (c - end).dot(dir) > -behind && (c - end).dot(dir.perp()).abs() < half);
    let mut shapes = [Shape::default(), Shape::default(), Shape::default()];
    let [walls, plain, far] = &mut shapes;
    let mut solid: Vec<(Vec3, Vec3, Quat)> = Vec::new();
    // La avenida sigue: dos filas de casas a sus lados.
    if let Some((end, dir)) = avenue {
        let side = dir.perp();
        let turn = Quat::from_rotation_y(-dir.y.atan2(dir.x));
        for s in [-1.0f32, 1.0] {
            let mut along = 24.0;
            for i in 0..22u32 {
                let seed = 9000 + i * 11 + if s > 0.0 { 700 } else { 0 };
                let w = 15.0 + 3.0 * (chance(seed + 8) * 4.0).floor();
                let c = end + dir * (along + w / 2.0) + side * s * 24.5;
                along += w + if i % 4 == 3 { 11.0 } else { 0.0 };
                let floors = 5 + (chance(seed + 9) * 3.5) as u32;
                house(walls, plain, Transform::from_xyz(c.x, -0.1, c.y).with_rotation(turn), w, 15.0, floors, seed);
                if i < 3 {
                    solid.push((Vec3::new(c.x, 10.0, c.y), Vec3::new(w, 20.0, 15.0), turn));
                }
            }
        }
    }
    // Manzanas en cuadrícula, con casas pegadas por los cuatro lados.
    let step = BLOCK + STREET;
    let (nx, nz) = (((reach.1.x - reach.0.x) / step) as i32, ((reach.1.y - reach.0.y) / step) as i32);
    for gx in 0..nx {
        for gz in 0..nz {
            let c = reach.0 + Vec2::new(gx as f32 + 0.5, gz as f32 + 0.5) * step;
            let h = BLOCK / 2.0;
            let (lo, hi) = (c - h, c + h);
            if lo.x < built.1.x && hi.x > built.0.x && lo.y < built.1.y && hi.y > built.0.y {
                continue;
            }
            if in_the_way(c, 20.0, h + 38.0) {
                continue;
            }
            let near = (c - (built.0 + built.1) / 2.0).abs() - (built.1 - built.0) / 2.0;
            let near = near.max_element() < 160.0;
            let seed = (gx * 97 + gz * 1013) as u32;
            if !near {
                // De lejos basta una casa por lado.
                for (k, (x, z, w, d)) in [(0.0, -h + 7.0, BLOCK, 14.0), (0.0, h - 7.0, BLOCK, 14.0), (-h + 7.0, 0.0, 14.0, BLOCK - 28.0), (h - 7.0, 0.0, 14.0, BLOCK - 28.0)].into_iter().enumerate() {
                    let s = seed * 31 + k as u32 * 7;
                    house(walls, far, Transform::from_xyz(c.x + x, -0.1, c.y + z), w, d, 4 + (chance(s) * 5.0) as u32, s);
                }
                continue;
            }
            for k in 0..4u32 {
                let w = BLOCK / 4.0;
                let x = -h + w * (k as f32 + 0.5);
                for (z, q) in [(-h + 7.0, 0), (h - 7.0, 1)] {
                    let s = seed * 31 + k * 17 + q * 5;
                    house(walls, plain, Transform::from_xyz(c.x + x, -0.1, c.y + z), w, 14.0, 4 + (chance(s) * 4.0) as u32, s);
                }
            }
            for (k, x) in [-h + 7.0, h - 7.0].into_iter().enumerate() {
                for (j, z) in [-8.5f32, 8.5].into_iter().enumerate() {
                    let s = seed * 37 + k as u32 * 19 + j as u32 * 3;
                    house(walls, plain, Transform::from_xyz(c.x + x, -0.1, c.y + z), 14.0, 17.0, 4 + (chance(s) * 4.0) as u32, s);
                }
            }
            solid.push((Vec3::new(c.x, 10.0, c.y), Vec3::new(BLOCK, 20.0, BLOCK), Quat::IDENTITY));
        }
    }
    // Torres sueltas, para romper la línea.
    for i in 0..9u32 {
        let a = i as f32 * 0.7 + chance(i * 5) * 0.4;
        let r = 420.0 + 260.0 * chance(i * 9 + 2);
        let c = center + Vec2::new(a.cos(), a.sin()) * r;
        if in_the_way(c, 0.0, 45.0) {
            continue;
        }
        house(walls, far, Transform::from_xyz(c.x, -0.1, c.y), 18.0, 18.0, 11 + (chance(i * 3) * 5.0) as u32, i * 71 + 5);
    }

    let texture = b.assets.add(windows_texture());
    let wall = b.materials.add(StandardMaterial { base_color_texture: Some(texture), perceptual_roughness: 0.9, reflectance: 0.3, ..default() });
    let smooth = b.materials.add(StandardMaterial { perceptual_roughness: 0.92, reflectance: 0.3, ..default() });
    let [walls, plain, far] = shapes;
    let hills = if view.hills { hills(center) } else { Shape::default() };
    for (s, m) in [(walls, &wall), (plain, &smooth), (far, &smooth), (hills, &smooth)] {
        b.backdrop(s.into_mesh(), m);
    }
    for (c, s, r) in solid {
        b.raised.push((c, s, r));
    }

    // La avenida, encima del suelo.
    let Some((end, dir)) = avenue else { return };
    let side = dir.perp();
    let mut lane = Shape::default();
    let mut paint = Shape::default();
    let p = |along: f32, off: f32, y: f32| {
        let q = end + dir * along + side * off;
        Vec3::new(q.x, y, q.y)
    };
    let strip = |s: &mut Shape, a: (f32, f32), o: (f32, f32), y: f32| s.quad([p(a.0, o.1, y), p(a.1, o.1, y), p(a.1, o.0, y), p(a.0, o.0, y)], None, [1.0; 3]);
    strip(&mut lane, (2.0, 560.0), (-8.5, 8.5), -0.10);
    for off in [-4.6f32, 4.6] {
        for i in 0..60 {
            let a = 10.0 + i as f32 * 9.0;
            strip(&mut paint, (a, a + 3.0), (off - 0.07, off + 0.07), -0.07);
        }
    }
    for off in [-8.2f32, 8.2, -1.0, 1.0] {
        strip(&mut paint, (6.0, 560.0), (off - 0.07, off + 0.07), -0.07);
    }
    let tarmac = b.pal.asfalto.clone();
    b.backdrop(tiled(lane), &tarmac);
    b.backdrop(paint.into_mesh(), &smooth);
}

/// Malla con la textura repetida cada 5 m.
fn tiled(mut s: Shape) -> Mesh {
    for uv in &mut s.uv {
        *uv = [uv[0] / 5.0, uv[1] / 5.0];
    }
    s.into_mesh()
}

/// Sierra al norte y oeste; lomas bajas hacia el sur.
fn hills(center: Vec2) -> Shape {
    let mut s = Shape::default();
    const N: usize = 180;
    const R: [f32; 4] = [1500.0, 1850.0, 2150.0, 2500.0];
    let ridge = |a: f32, k: usize| {
        let (x, z) = (a.cos(), a.sin());
        let north = ((-z * 0.8 - x * 0.6) * 0.5 + 0.5).clamp(0.0, 1.0).powi(2);
        let wavy = 0.55 + 0.22 * (a * 7.0 + k as f32 * 1.7).sin() + 0.14 * (a * 17.0 + k as f32).sin() + 0.09 * (a * 41.0 + k as f32 * 2.3).sin();
        (18.0 + 330.0 * north) * wavy * [0.0, 0.42, 0.85, 1.05][k]
    };
    let at = |i: usize, k: usize| {
        let a = i as f32 * std::f32::consts::TAU / N as f32;
        Vec3::new(center.x + a.cos() * R[k], ridge(a, k) - 0.5, center.y + a.sin() * R[k])
    };
    for i in 0..N {
        for k in 0..3 {
            let c = linear(0.34 + 0.05 * k as f32, 0.39 + 0.03 * k as f32, 0.28 + 0.06 * k as f32);
            s.quad([at(i, k), at(i + 1, k), at(i + 1, k + 1), at(i, k + 1)], None, c);
        }
    }
    s
}

impl Builder<'_, '_, '_> {
    /// Decorado lejano: no da sombra ni se rompe.
    fn backdrop(&mut self, mesh: Mesh, material: &Handle<StandardMaterial>) {
        self.commands.spawn((
            super::PlazaPiece,
            Name::new("horizonte"),
            Mesh3d(self.meshes.add(mesh)),
            MeshMaterial3d(material.clone()),
            Transform::default(),
            NotShadowCaster,
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn window_texture_carries_every_mip_level() {
        let t = windows_texture();
        assert_eq!(t.texture_descriptor.mip_level_count, 10);
        let texels: usize = (0..10).map(|k| (512usize >> k).pow(2)).sum();
        assert_eq!(t.data.unwrap().len(), texels * 4);
    }

    #[test]
    fn hills_face_the_city() {
        let s = hills(Vec2::new(256.0, 128.0));
        for (p, n) in s.pos.iter().zip(&s.nor).step_by(4) {
            assert!(n[1] >= 0.0, "ladera del revés en {p:?}");
        }
    }
}
