//! Jardín de la plaza (fase 2 de docs/PLAN_PLAZA_REALISTA.md): setos, bolas,
//! flores, alcorques y plátanos de sombra.
//!
//! Cada mata es un volumen liso y oscuro con cientos de ramitas clavadas en
//! su superficie. El volumen tapa los huecos y da la sombra; las ramitas
//! (láminas de `tools/vegetation/hojas.py`) solo se dibujan de cerca. Los
//! setos van por tramos y cada tramo es un [`Breakable`].

use super::monument::CENTER;
use super::*;
use crate::facade_materials::repeated_texture;
use bevy::camera::visibility::VisibilityRange;
use bevy::light::NotShadowCaster;
use std::f32::consts::{FRAC_PI_2, TAU};

type P = (f32, f32);

/// Distancia (m) a la que dejan de dibujarse las ramitas de los setos.
const LEAVES_FAR_M: f32 = 65.0;
/// Largo aproximado de un tramo de seto.
const CHUNK_M: f32 = 4.6;
/// Media abertura (rad) del frente sur, por donde se llega a la barandilla.
const FRONT_HALF: f32 = 0.62;
/// Alto con el que se construye la malla del plátano; luego se escala.
const PLANE_M: f32 = 9.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Species {
    Green,
    Dark,
    Lime,
    /// Mata plateada, la que más se ve alrededor del monumento.
    Silver,
}

/// Materiales del jardín: hojas y volumen interior de cada especie.
pub(super) struct GardenMaterials {
    leaves: [Handle<StandardMaterial>; 4],
    core: [Handle<StandardMaterial>; 4],
    flowers: Handle<StandardMaterial>,
    grass: Handle<StandardMaterial>,
    plane: Handle<StandardMaterial>,
    plane_bark: Handle<StandardMaterial>,
    pub(super) soil: Handle<StandardMaterial>,
}

/// Textura de `assets/vegetation/tex`.
fn texture(assets: &AssetServer, name: &str, srgb: bool) -> Handle<Image> {
    repeated_texture(assets, format!("vegetation/tex/{name}.ktx2"), srgb)
}

impl GardenMaterials {
    pub(super) fn new(materials: &mut Assets<StandardMaterial>, assets: &AssetServer) -> Self {
        // Las dos caras se iluminan como el seto entero, no como un papel.
        let mut leaf = |name: &str, r: f32, g: f32, b: f32| {
            materials.add(StandardMaterial {
                base_color: Color::srgb(r, g, b),
                base_color_texture: Some(texture(assets, name, true)),
                alpha_mode: AlphaMode::Mask(0.35),
                perceptual_roughness: 0.72,
                reflectance: 0.35,
                cull_mode: None,
                ..default()
            })
        };
        let leaves = [
            leaf("seto_verde", 0.84, 0.86, 0.82),
            leaf("seto_verde", 0.68, 0.76, 0.72),
            leaf("seto_verde", 0.98, 0.92, 0.55),
            leaf("seto_plata", 0.80, 0.84, 0.80),
        ];
        let flowers = leaf("flores", 1.0, 1.0, 1.0);
        let grass = leaf("hierba", 1.0, 0.98, 0.86);
        let plane = leaf("platano_hojas_diff", 1.0, 1.0, 0.80);
        let core = [(0.26, 0.38, 0.20), (0.17, 0.26, 0.15), (0.34, 0.42, 0.16), (0.36, 0.42, 0.34)]
            .map(|(r, g, b)| tex_mat(materials, assets, "seto_claro", Vec2::ONE, Color::srgb(r, g, b)));
        let mut solid = |name: &str, tint: f32| {
            let arm = texture(assets, &format!("{name}_arm"), false);
            materials.add(StandardMaterial {
                base_color: Color::srgb(tint, tint, tint),
                base_color_texture: Some(texture(assets, &format!("{name}_albedo"), true)),
                normal_map_texture: Some(texture(assets, &format!("{name}_nor"), false)),
                metallic_roughness_texture: Some(arm.clone()),
                occlusion_texture: Some(arm),
                perceptual_roughness: 1.0,
                ..default()
            })
        };
        let (plane_bark, soil) = (solid("platano", 1.0), solid("tierra", 0.74));
        Self { leaves, core, flowers, grass, plane, plane_bark, soil }
    }
}

// ---------------------------------------------------------------- mallas

/// Números estables en [0, 1): el jardín sale igual en cada partida.
struct Rng(u32);

impl Rng {
    fn new(seed: f32) -> Self {
        Self(seed.to_bits() ^ 0x9e37_79b9)
    }

    fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(0x915f_77f5).wrapping_add(0x3c6e_f35f);
        let mut x = self.0;
        x ^= x >> 15;
        x = x.wrapping_mul(0x2c1b_3c6d);
        x ^= x >> 13;
        (x >> 8) as f32 / (1 << 24) as f32
    }

    fn range(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.next()
    }

    fn dir(&mut self) -> Vec3 {
        let (y, a) = (self.range(-1.0, 1.0), self.range(0.0, TAU));
        let r = (1.0 - y * y).sqrt();
        Vec3::new(r * a.cos(), y, r * a.sin())
    }
}

/// Láminas sueltas con una ramita cada una.
#[derive(Default)]
struct Cards {
    pos: Vec<[f32; 3]>,
    nor: Vec<[f32; 3]>,
    uv: Vec<[f32; 2]>,
    col: Vec<[f32; 4]>,
    idx: Vec<u32>,
}

impl Cards {
    /// Lámina cuadrada de `size` m que nace en `root` y crece hacia `dir`.
    /// `cell` es la ramita (0..4) y `light` la luz en la base y en la punta.
    #[allow(clippy::too_many_arguments)]
    fn push(&mut self, root: Vec3, dir: Vec3, side: Vec3, size: f32, normal: Vec3, cell: u32, mirror: bool, light: (f32, f32)) {
        let base = self.pos.len() as u32;
        let (u0, v0) = ((cell % 2) as f32 * 0.5, (cell / 2) as f32 * 0.5);
        for (s, t) in [(-0.5f32, 0.0f32), (0.5, 0.0), (0.5, 1.0), (-0.5, 1.0)] {
            self.pos.push((root + side * s * size + dir * t * size).to_array());
            self.nor.push(normal.to_array());
            let u = if mirror { 0.5 - s } else { 0.5 + s };
            self.uv.push([u0 + 0.004 + u * 0.492, v0 + 0.004 + (1.0 - t) * 0.492]);
            let c = light.0 + (light.1 - light.0) * t;
            self.col.push([c, c, c, 1.0]);
        }
        self.idx.extend([0, 1, 2, 0, 2, 3].map(|i| base + i));
    }

    fn mesh(self) -> Mesh {
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.pos)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.nor)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uv)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.col)
            .with_inserted_indices(Indices::U32(self.idx))
    }
}

/// Ramitas repartidas por la superficie de `core`, `per_m2` por metro
/// cuadrado, inclinadas hacia fuera. `cells`: ramitas de la lámina que usa.
fn leaf_cards(core: &Mesh, per_m2: f32, size: f32, seed: f32, cells: std::ops::Range<u32>) -> Mesh {
    let read = |a| core.attribute(a).and_then(|v| v.as_float3()).expect("malla con posiciones y normales");
    let (pos, nor) = (read(Mesh::ATTRIBUTE_POSITION), read(Mesh::ATTRIBUTE_NORMAL));
    let idx: Vec<usize> = core.indices().expect("malla con índices").iter().collect();
    let (mut lo, mut hi) = (f32::MAX, f32::MIN);
    for p in pos {
        lo = lo.min(p[1]);
        hi = hi.max(p[1]);
    }
    let mut rng = Rng::new(seed);
    let mut cards = Cards::default();
    let mut due = 0.0;
    for t in idx.chunks_exact(3) {
        let [a, b, c] = [t[0], t[1], t[2]].map(|i| Vec3::from(pos[i]));
        let n = [t[0], t[1], t[2]].map(|i| Vec3::from(nor[i])).iter().sum::<Vec3>().normalize_or(Vec3::Y);
        due += (b - a).cross(c - a).length() / 2.0 * per_m2;
        while due >= 1.0 {
            due -= 1.0;
            let (mut u, mut v) = (rng.next(), rng.next());
            if u + v > 1.0 {
                (u, v) = (1.0 - u, 1.0 - v);
            }
            let p = a + (b - a) * u + (c - a) * v;
            let along = rng.dir();
            let up = ((p.y - lo) / (hi - lo).max(0.01)).clamp(0.0, 1.0);
            if up < 0.10 || n.y < -0.3 {
                continue; // enterrada: no se vería
            }
            let flat = (along - n * along.dot(n)).normalize_or(Vec3::X);
            let dir = (flat * 0.8 + n * rng.range(0.30, 0.95) + Vec3::Y * 0.22).normalize();
            let side = dir.cross(n + rng.dir() * 0.7).normalize_or(flat);
            let s = size * rng.range(0.75, 1.25);
            let light = (0.50 + 0.55 * up) * rng.range(0.84, 1.14);
            let normal = (n + dir * 0.35 + Vec3::Y * 0.15).normalize();
            cards.push(p - dir * s * 0.38, dir, side, s, normal, cells.start + (rng.next() * cells.len() as f32) as u32, rng.next() < 0.5, (light * 0.55, light));
        }
    }
    cards.mesh()
}

/// Volumen de un seto: perfil de cúpula (`width` x `height`) a lo largo de
/// `pts`, con lomo ondulado y extremos que bajan en `taper` metros.
fn hedge_mesh(pts: &[P], width: f32, height: f32, seed: f32, taper: f32) -> Mesh {
    const PROFILE_DEG: [f32; 13] = [-102.0, -88.0, -72.0, -54.0, -36.0, -18.0, 0.0, 18.0, 36.0, 54.0, 72.0, 88.0, 102.0];
    let (n, m) = (pts.len(), PROFILE_DEG.len());
    assert!(n >= 2, "seto sin recorrido");
    let mut arc = vec![0.0f32; n];
    for i in 1..n {
        arc[i] = arc[i - 1] + (pts[i].0 - pts[i - 1].0).hypot(pts[i].1 - pts[i - 1].1);
    }
    let mut grid: Vec<Vec3> = Vec::with_capacity(n * m);
    let (mut uv, mut col) = (Vec::with_capacity(n * m), Vec::with_capacity(n * m));
    for i in 0..n {
        let (a, b) = (pts[i.saturating_sub(1)], pts[(i + 1).min(n - 1)]);
        let t = Vec2::new(b.0 - a.0, b.1 - a.1).normalize_or(Vec2::X);
        let (nx, nz) = (-t.y, t.x);
        let s = arc[i];
        let und_h = 1.0 + 0.09 * (s * 0.85 + seed).sin() + 0.05 * (s * 2.2 + seed * 1.7).sin();
        let und_w = 1.0 + 0.07 * (s * 0.7 + seed * 2.3).sin();
        let e = (s.min(arc[n - 1] - s) / taper).clamp(0.0, 1.0);
        let end = 0.16 + 0.84 * (1.0 - (1.0 - e) * (1.0 - e)).sqrt();
        for deg in PROFILE_DEG {
            let phi = deg.to_radians();
            let off = phi.sin() * width * 0.5 * und_w * end;
            let y = if phi.abs() > FRAC_PI_2 { -0.10 } else { height * und_h * end * phi.cos().max(0.0).powf(0.62) - 0.04 };
            grid.push(Vec3::new(pts[i].0 + nx * off, y, pts[i].1 + nz * off));
            uv.push([s / 0.9, deg / 78.0]);
            let c = 0.45 + 0.55 * phi.cos().max(0.0).powf(0.6);
            col.push([c, c, c, 1.0]);
        }
    }
    let nor: Vec<[f32; 3]> = (0..n * m)
        .map(|k| {
            let (i, j) = (k / m, k % m);
            let along = grid[(i + 1).min(n - 1) * m + j] - grid[i.saturating_sub(1) * m + j];
            let across = grid[i * m + (j + 1).min(m - 1)] - grid[i * m + j.saturating_sub(1)];
            across.cross(along).normalize_or(Vec3::Y).to_array()
        })
        .collect();
    let mut idx = Vec::with_capacity((n - 1) * (m - 1) * 6);
    for i in 0..n - 1 {
        for j in 0..m - 1 {
            let (a, b) = ((i * m + j) as u32, ((i + 1) * m + j) as u32);
            idx.extend_from_slice(&[a, a + 1, b, b, a + 1, b + 1]);
        }
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, grid.iter().map(|v| v.to_array()).collect::<Vec<_>>())
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nor)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, col)
        .with_inserted_indices(Indices::U32(idx))
}

/// Tierra entre dos líneas paralelas, con la textura a tamaño real.
fn ribbon(a: &[P], b: &[P], y: f32) -> Mesh {
    const TILE_M: f32 = 1.8;
    let (mut pos, mut uv, mut idx) = (Vec::new(), Vec::new(), Vec::new());
    for (p, q) in a.iter().zip(b) {
        for (x, z) in [*p, *q] {
            pos.push([x, y, z]);
            uv.push([x / TILE_M, z / TILE_M]);
        }
    }
    for i in 0..a.len() as u32 - 1 {
        let k = i * 2;
        // La cara de arriba mira al cielo sea cual sea el sentido de las líneas.
        let [p, q, r] = [k, k + 1, k + 2].map(|i| Vec3::from(pos[i as usize]));
        if (q - p).cross(r - p).y > 0.0 {
            idx.extend([k, k + 1, k + 2, k + 2, k + 1, k + 3]);
        } else {
            idx.extend([k, k + 2, k + 1, k + 2, k + 3, k + 1]);
        }
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0f32, 1.0, 0.0]; pos.len()])
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
        .with_inserted_indices(Indices::U32(idx))
        .with_generated_tangents()
        .expect("malla con normales y UV")
}

/// Chapa que remata la tierra: dos caras y canto, siguiendo `pts`.
fn edging(pts: &[P], height: f32) -> Mesh {
    const HALF_M: f32 = 0.02;
    let n = pts.len();
    let (mut pos, mut nor, mut idx) = (Vec::new(), Vec::new(), Vec::new());
    for i in 0..n {
        let (a, b) = (pts[i.saturating_sub(1)], pts[(i + 1).min(n - 1)]);
        let t = Vec2::new(b.0 - a.0, b.1 - a.1).normalize_or(Vec2::X);
        let out = Vec3::new(-t.y, 0.0, t.x);
        let c = Vec3::new(pts[i].0, 0.0, pts[i].1);
        for (off, y, normal) in [(HALF_M, 0.0, out), (HALF_M, height, out), (HALF_M, height, Vec3::Y), (-HALF_M, height, Vec3::Y), (-HALF_M, height, -out), (-HALF_M, 0.0, -out)] {
            pos.push((c + out * off + Vec3::Y * y).to_array());
            nor.push(normal.to_array());
        }
    }
    for i in 0..n as u32 - 1 {
        for f in [0, 2, 4] {
            let (a, b) = (i * 6 + f, (i + 1) * 6 + f);
            idx.extend([a, a + 1, b, b, a + 1, b + 1]);
        }
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, vec![[0.0f32; 2]; pos.len()])
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nor)
        .with_inserted_indices(Indices::U32(idx))
}

/// Tronco y ramas de un plátano y su copa, para un árbol de [`PLANE_M`] m.
fn plane_meshes(variant: u32) -> (Mesh, Mesh) {
    let mut rng = Rng::new(variant as f32 + 3.7);
    let mut bark = Tubes::default();
    let fork = Vec3::new(rng.range(-0.15, 0.15), PLANE_M * 0.36, rng.range(-0.15, 0.15));
    bark.tube(&[Vec3::new(0.0, -0.1, 0.0), fork * 0.5 + Vec3::X * 0.05, fork], 0.27, 0.19);
    let mut tips = Vec::new();
    let turn = rng.range(0.0, TAU);
    for i in 0..6 {
        let a = turn + i as f32 * TAU / 6.0 + rng.range(-0.25, 0.25);
        let (reach, top) = (PLANE_M * rng.range(0.20, 0.30), PLANE_M * rng.range(0.66, 0.86));
        let end = Vec3::new(a.cos() * reach, top, a.sin() * reach);
        let knee = fork.lerp(end, 0.45) + Vec3::Y * 0.25 + rng.dir() * 0.22;
        bark.tube(&[fork, knee, end], 0.13, 0.04);
        tips.push(end);
        for _ in 0..2 {
            let out = (rng.dir() + Vec3::new(a.cos(), 0.35, a.sin())).normalize();
            let twig = knee + out * rng.range(1.0, 1.7);
            bark.tube(&[knee, (knee + twig) / 2.0 + Vec3::Y * 0.12, twig], 0.06, 0.02);
            tips.push(twig);
        }
    }
    tips.push(Vec3::new(0.0, PLANE_M * 0.90, 0.0));
    let middle = Vec3::Y * PLANE_M * 0.62;
    let mut cards = Cards::default();
    for tip in tips {
        for _ in 0..34 {
            let p = tip + rng.dir() * Vec3::new(1.25, 0.95, 1.25) * rng.next().sqrt();
            let out = (p - middle) / Vec3::new(3.6, 3.0, 3.6);
            let (dir, face) = (rng.dir(), rng.dir());
            let side = dir.cross(face).normalize_or(Vec3::X);
            let size = rng.range(0.75, 1.15);
            // Por dentro y por debajo llega menos luz.
            let light = (0.42 + 0.45 * out.length().min(1.2) + 0.18 * out.y) * rng.range(0.85, 1.15);
            let normal = (out.normalize_or(Vec3::Y) + Vec3::Y * 0.25).normalize();
            cards.push(p - dir * size / 2.0, dir, side, size, normal, (rng.next() * 4.0) as u32, rng.next() < 0.5, (light, light));
        }
    }
    (bark.mesh(), cards.mesh())
}

/// Ramas redondas que se afinan, con la corteza a tamaño real.
#[derive(Default)]
struct Tubes {
    pos: Vec<[f32; 3]>,
    nor: Vec<[f32; 3]>,
    uv: Vec<[f32; 2]>,
    idx: Vec<u32>,
}

impl Tubes {
    fn tube(&mut self, line: &[Vec3], r0: f32, r1: f32) {
        const SIDES: u32 = 9;
        let n = line.len();
        let mut run = 0.0;
        for i in 0..n {
            if i > 0 {
                run += line[i].distance(line[i - 1]);
            }
            let dir = (line[(i + 1).min(n - 1)] - line[i.saturating_sub(1)]).normalize_or(Vec3::Y);
            let x = dir.any_orthonormal_vector();
            let z = dir.cross(x);
            let r = r0 + (r1 - r0) * i as f32 / (n - 1) as f32;
            for k in 0..=SIDES {
                let a = k as f32 / SIDES as f32 * TAU;
                let out = x * a.cos() + z * a.sin();
                self.pos.push((line[i] + out * r).to_array());
                self.nor.push(out.to_array());
                self.uv.push([k as f32 / SIDES as f32, run / 1.4]);
            }
        }
        let base = self.pos.len() as u32 - n as u32 * (SIDES + 1);
        for i in 0..n as u32 - 1 {
            for k in 0..SIDES {
                let (a, b) = (base + i * (SIDES + 1) + k, base + (i + 1) * (SIDES + 1) + k);
                idx_quad(&mut self.idx, a, b);
            }
        }
    }

    fn mesh(self) -> Mesh {
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.pos)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.nor)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uv)
            .with_inserted_indices(Indices::U32(self.idx))
            .with_generated_tangents()
            .expect("malla con normales y UV")
    }
}

fn idx_quad(idx: &mut Vec<u32>, a: u32, b: u32) {
    idx.extend([a, b, a + 1, a + 1, b, b + 1]);
}

// ---------------------------------------------------------------- piezas

impl Builder<'_, '_, '_> {
    /// Ramitas: sin sombra propia (la da el volumen) y solo de cerca.
    fn foliage(&mut self, mesh: Handle<Mesh>, material: &Handle<StandardMaterial>, tf: Transform) {
        let e = self
            .commands
            .spawn((
                PlazaPiece,
                Mesh3d(mesh),
                MeshMaterial3d(material.clone()),
                tf,
                NotShadowCaster,
                VisibilityRange { start_margin: 0.0..0.0, end_margin: LEAVES_FAR_M..LEAVES_FAR_M, use_aabb: true },
            ))
            .id();
        self.adopt(e, tf);
    }

    /// Malla compartida del kit, creada la primera vez que se pide.
    fn shared(&mut self, key: &'static str, make: impl FnOnce() -> Mesh) -> Handle<Mesh> {
        if let Some(h) = self.kit_meshes.get(key) {
            return h.clone();
        }
        let h = self.meshes.add(make());
        self.kit_meshes.insert(key, h.clone());
        h
    }

    /// Mata redonda de radio 1 en `tf`: volumen y ramitas.
    fn ball(&mut self, species: Species, tf: Transform) {
        let core = Sphere::new(0.90).mesh().ico(4).expect("esfera pequeña");
        let leaves = self.shared("bola_hojas", || leaf_cards(&Sphere::new(0.93).mesh().ico(4).expect("esfera pequeña"), 48.0, 0.34, 4.1, 0..4));
        let core = self.shared("bola", || core);
        let (m, n) = (self.pal.garden.core[species as usize].clone(), self.pal.garden.leaves[species as usize].clone());
        let e = self.commands.spawn((PlazaPiece, Mesh3d(core), MeshMaterial3d(m), tf)).id();
        self.adopt(e, tf);
        self.foliage(leaves, &n, tf);
    }

    /// Flor sobre una mata: solo ramitas floridas, en un casquete.
    fn blossom(&mut self, red: bool, tf: Transform) {
        let (key, cells) = if red { ("flor_roja", 2..4) } else { ("flor_magenta", 0..2) };
        let mesh = self.shared(key, || leaf_cards(&Sphere::new(0.92).mesh().ico(4).expect("esfera pequeña"), 22.0, 0.42, 8.3, cells));
        let m = self.pal.garden.flowers.clone();
        self.foliage(mesh, &m, tf);
    }
}

/// Un tramo de seto rompible que sigue `pts`. `extra` añade lo suyo (flores).
fn hedge_chunk(b: &mut Builder, pts: &[P], width: f32, height: f32, species: Species, taper: f32, extra: impl FnOnce(&mut Builder, Vec3)) {
    let mid = pts[pts.len() / 2];
    let (p, q) = (pts[0], pts[pts.len() - 1]);
    let (dx, dz) = (q.0 - p.0, q.1 - p.1);
    let seed = mid.0 * 0.37 + mid.1 * 0.61;
    let at = Vec3::new(mid.0, 0.0, mid.1);
    b.prop(PropKind::Hedge, at, height, |b| {
        let local: Vec<P> = pts.iter().map(|(x, z)| (x - mid.0, z - mid.1)).collect();
        let core = hedge_mesh(&local, width - 0.16, height - 0.08, seed, taper);
        // La hoja plateada es estrecha y tapa menos: van más y más cortas.
        let (size, per_m2) = match (species, width > 1.6) {
            (Species::Silver, _) => (0.29, 88.0),
            (_, true) => (0.34, 48.0),
            (_, false) => (0.26, 58.0),
        };
        let leaves = b.meshes.add(leaf_cards(&core, per_m2, size, seed, 0..4));
        let (m, n) = (b.pal.garden.core[species as usize].clone(), b.pal.garden.leaves[species as usize].clone());
        b.piece(core, &m, Transform::from_translation(at));
        b.foliage(leaves, &n, Transform::from_translation(at));
        extra(b, at);
        let c = Vec3::new((p.0 + q.0) / 2.0, height * 0.45, (p.1 + q.1) / 2.0);
        b.collider_rot(c, Vec3::new((dx.hypot(dz) - 0.3).max(0.5), height * 0.9, width * 0.84), Quat::from_rotation_y((-dz).atan2(dx)));
    });
}

/// Seto recto de `a` a `b`, por tramos que se pisan para no dejar hueco.
pub(super) fn hedge_line(b: &mut Builder, from: P, to: P, width: f32, height: f32, species: Species) {
    let (d, e) = (Vec2::new(from.0, from.1), Vec2::new(to.0, to.1));
    let len = d.distance(e);
    let n = (len / CHUNK_M).round().max(1.0) as usize;
    let taper = 0.45;
    for i in 0..n {
        let t0 = (i as f32 / n as f32 - 0.16 / len).max(0.0);
        let t1 = ((i + 1) as f32 / n as f32 + 0.16 / len).min(1.0);
        let pts: Vec<P> = (0..=12).map(|k| d.lerp(e, t0 + (t1 - t0) * k as f32 / 12.0)).map(|p| (p.x, p.y)).collect();
        hedge_chunk(b, &pts, width, height, species, taper, |_, _| {});
    }
}

/// Bola recortada. También va en la mediana, así que aquí no se mira si cae en
/// la avenida: `nothing_solid_on_the_lanes` vigila los carriles.
pub(super) fn topiary(b: &mut Builder, x: f32, z: f32, r: f32, species: Species) {
    b.prop(PropKind::Hedge, Vec3::new(x, 0.0, z), r * 1.9, |b| {
        let tf = Transform::from_xyz(x, r * 0.86, z).with_rotation(Quat::from_rotation_y(veg_yaw(x, z)));
        b.ball(species, tf.with_scale(Vec3::new(r, r * 0.95, r)));
        b.collider(Vec3::new(x, r * 0.9, z), Vec3::new(r * 1.6, r * 1.8, r * 1.6));
    });
}

/// Alcorque: tierra con hojas caídas y cerco de chapa. Uno de cada dos lleva
/// hiedra.
pub(super) fn tree_pit(b: &mut Builder, x: f32, z: f32, r: f32) {
    let at = Vec3::new(x, 0.0, z);
    let ring = |r: f32| -> Vec<P> { (0..=28).map(|i| i as f32 * TAU / 28.0).map(|a| (r * a.cos(), r * a.sin())).collect() };
    let big = r > 1.2;
    let soil = b.shared(if big { "alcorque" } else { "alcorque_s" }, || ribbon(&ring(0.0), &ring(r), 0.05));
    let rim = b.shared(if big { "alcorque_chapa" } else { "alcorque_chapa_s" }, || edging(&ring(r), 0.09));
    let (m, iron) = (b.pal.garden.soil.clone(), b.pal.iron.clone());
    for (mesh, mat) in [(soil, m), (rim, iron)] {
        b.commands.spawn((PlazaPiece, Mesh3d(mesh), MeshMaterial3d(mat), Transform::from_translation(at)));
    }
    if big && veg_yaw(x, z) > TAU / 2.0 {
        let ivy = b.shared("alcorque_hiedra", || leaf_cards(&ribbon(&ring(0.45), &ring(1.18), 0.10), 42.0, 0.30, 6.6, 0..4));
        let dark = b.pal.garden.leaves[Species::Dark as usize].clone();
        b.foliage(ivy, &dark, Transform::from_translation(at).with_rotation(Quat::from_rotation_y(veg_yaw(z, x))));
    }
}

/// Plátano de sombra de alto `h`.
pub(super) fn plane_tree(b: &mut Builder, x: f32, z: f32, h: f32) {
    assert_off_roadway(x, z, "plátano");
    tree_pit(b, x, z, 1.05);
    const KEYS: [(&str, &str); 3] = [("platano0", "platano0_copa"), ("platano1", "platano1_copa"), ("platano2", "platano2_copa")];
    let v = (veg_yaw(x, z) * 10.0) as usize % 3;
    b.prop(PropKind::Tree, Vec3::new(x, 0.0, z), h, |b| {
        b.collider(Vec3::new(x, 1.1, z), Vec3::new(0.7, 2.2, 0.7));
        let tf = Transform::from_xyz(x, 0.0, z).with_rotation(Quat::from_rotation_y(veg_yaw(x, z))).with_scale(Vec3::splat(h / PLANE_M));
        let bark = b.shared(KEYS[v].0, || plane_meshes(v as u32).0);
        let crown = b.shared(KEYS[v].1, || plane_meshes(v as u32).1);
        let (wood, leaf) = (b.pal.garden.plane_bark.clone(), b.pal.garden.plane.clone());
        for (mesh, mat) in [(bark, wood), (crown, leaf)] {
            let e = b.commands.spawn((PlazaPiece, Mesh3d(mesh), MeshMaterial3d(mat), tf)).id();
            b.adopt(e, tf);
        }
    });
}

/// Macetero negro grande con ruedas y un arbusto que desborda.
pub(super) fn planter(b: &mut Builder, x: f32, z: f32, yaw: f32, flower: bool) {
    assert_off_roadway(x, z, "macetero del kit");
    b.prop(PropKind::Planter, Vec3::new(x, 0.0, z), 1.8, |b| {
        let black = b.pal.macetero.clone();
        b.kit_piece("macetero_cuenco", Cylinder::new(1.12, 0.62).into(), &black, Transform::from_xyz(x, 0.52, z));
        b.kit_piece("macetero_borde", Torus::new(1.06, 1.16).into(), &black, Transform::from_xyz(x, 0.83, z));
        let soil = b.pal.garden.soil.clone();
        b.kit_piece("macetero_tierra", Cylinder::new(1.05, 0.04).into(), &soil, Transform::from_xyz(x, 0.82, z));
        for i in 0..3 {
            let a = yaw + i as f32 * TAU / 3.0;
            b.kit_piece("macetero_rueda", Sphere::new(0.13).into(), &black, Transform::from_xyz(x + 0.78 * a.cos(), 0.13, z + 0.78 * a.sin()));
        }
        let tf = Transform::from_xyz(x, 1.10, z).with_rotation(Quat::from_rotation_y(yaw));
        b.ball(if flower { Species::Green } else { Species::Dark }, tf.with_scale(Vec3::new(1.02, 0.66, 1.02)));
        if flower {
            b.blossom(false, tf.with_scale(Vec3::new(1.0, 0.68, 1.0)));
        }
        b.collider(Vec3::new(x, 0.6, z), Vec3::new(2.3, 1.2, 2.3));
    });
}

// ---------------------------------------------------------------- monumento

/// Jardín del monumento: macizo profundo por el lado de la avenida, frente
/// sur abierto hasta la barandilla, parterre de flor al este y hiedra al pie
/// de la roca.
pub(super) fn monument_garden(b: &mut Builder) {
    use Species::*;
    let at = |rx: f32, rz: f32, a: f32| (CENTER.x + rx * a.cos(), CENTER.y + rz * a.sin());
    let (start, end) = (FRAC_PI_2 + FRONT_HALF, FRAC_PI_2 + TAU - FRONT_HALF);
    let arc = |rx: f32, rz: f32, a0: f32, a1: f32, n: usize| -> Vec<P> { (0..=n).map(|k| at(rx, rz, a0 + (a1 - a0) * k as f32 / n as f32)).collect() };

    // Tierra y chapa que la remata.
    let (soil, iron) = (b.pal.garden.soil.clone(), b.pal.iron.clone());
    let (outer, inner) = (arc(22.55, 15.15, start, end, 90), arc(18.75, 12.05, start, end, 90));
    b.piece(ribbon(&inner, &outer, 0.04), &soil, Transform::default());
    let mut rim = outer.clone();
    rim.extend(inner.iter().rev());
    rim.push(outer[0]);
    b.piece(edging(&rim, 0.09), &iron, Transform::default());

    // Fila de fuera: matas plateadas y verdes de altos distintos.
    const OUTER: [(Species, f32); 7] = [(Silver, 0.92), (Silver, 1.08), (Green, 0.98), (Silver, 0.86), (Dark, 1.12), (Green, 0.90), (Silver, 1.02)];
    let n = 21;
    let step = (end - start) / n as f32;
    for i in 0..n {
        let (species, height) = OUTER[i % OUTER.len()];
        let a = start + i as f32 * step;
        let lap = step * 0.14;
        let pts = arc(21.35, 14.0, (a - lap).max(start), (a + step + lap).min(end), 14);
        let bloom = species == Green;
        hedge_chunk(b, &pts, 2.25, height, species, 1.1, |b, at| {
            if bloom {
                let tf = Transform::from_translation(at + Vec3::Y * (height - 0.32)).with_rotation(Quat::from_rotation_y(-(a + FRAC_PI_2)));
                b.blossom(false, tf.with_scale(Vec3::new(1.25, 0.46, 0.85)));
            }
        });
    }
    // Fila de dentro: seto oscuro y alto hacia la avenida y bolas en todo el
    // macizo, que asoman por encima.
    let (north0, north1) = (TAU / 2.0 + 0.45, TAU - 0.45);
    let m = 8;
    for i in 0..m {
        let s = (north1 - north0) / m as f32;
        let a = north0 + i as f32 * s;
        hedge_chunk(b, &arc(19.5, 12.65, a - s * 0.08, a + s * 1.08, 12), 1.35, 1.22 + 0.10 * (i % 3) as f32, if i % 3 == 1 { Lime } else { Dark }, 0.8, |_, _| {});
    }
    for i in 0..15 {
        let a = start + 0.16 + i as f32 * (end - start - 0.32) / 14.0;
        let (x, z) = at(20.0, 13.0, a);
        let r = 0.74 + 0.13 * ((i * 29) % 3) as f32;
        topiary(b, x, z, r, [Dark, Green, Lime, Dark][i % 4]);
    }

    // Parterre de flor roja y gramíneas, al este y fuera del paseo.
    let (p0, p1) = (-0.15f32, 0.90f32);
    b.piece(ribbon(&arc(24.85, 16.85, p0, p1, 40), &arc(26.6, 18.5, p0, p1, 40), 0.04), &soil, Transform::default());
    let mut rim = arc(24.85, 16.85, p0, p1, 40);
    rim.extend(arc(26.6, 18.5, p0, p1, 40).iter().rev());
    rim.push(at(24.85, 16.85, p0));
    b.piece(edging(&rim, 0.09), &iron, Transform::default());
    let grass = b.pal.garden.grass.clone();
    for i in 0..8 {
        let s = (p1 - p0) / 8.0;
        let a = p0 + i as f32 * s;
        let pts = arc(25.7, 17.65, a + s * 0.02, a + s * 0.98, 8);
        hedge_chunk(b, &pts, 1.35, 0.34, Green, 0.5, |b, at| {
            let turn = Quat::from_rotation_y(-(a + FRAC_PI_2));
            for k in [-0.85f32, 0.85] {
                let p = at + turn * Vec3::X * k + Vec3::Y * 0.10;
                b.blossom(true, Transform::from_translation(p).with_rotation(turn).with_scale(Vec3::new(0.80, 0.36, 0.52)));
            }
            let tuft = b.shared("gramineas", tuft_mesh);
            b.foliage(tuft, &grass, Transform::from_translation(at).with_rotation(turn).with_scale(Vec3::splat(0.85 + 0.15 * (i % 3) as f32)));
        });
    }

    // Hiedra al pie de la roca, más alta bajo la estatua de a pie.
    for i in 0..9 {
        let s = TAU / 9.0;
        let a = FRAC_PI_2 - s / 2.0 + i as f32 * s;
        let pts = arc(5.45, 3.65, a - 0.05, a + s + 0.05, 8);
        let mid = pts[4];
        let base = Vec3::new(mid.0, 0.60, mid.1);
        let height = if i == 0 { 0.80 } else { 0.38 + 0.10 * (i % 3) as f32 };
        b.prop(PropKind::Hedge, base, height, |b| {
            let local: Vec<P> = pts.iter().map(|(x, z)| (x - mid.0, z - mid.1)).collect();
            let core = hedge_mesh(&local, 1.0, height, i as f32, 0.6);
            let leaves = b.meshes.add(leaf_cards(&core, 52.0, 0.30, i as f32 + 0.5, 0..4));
            let (m, n) = (b.pal.garden.core[Dark as usize].clone(), b.pal.garden.leaves[Dark as usize].clone());
            b.piece(core, &m, Transform::from_translation(base));
            b.foliage(leaves, &n, Transform::from_translation(base));
            b.collider(base + Vec3::Y * height * 0.4, Vec3::new(1.2, height * 0.8, 1.2));
        });
    }
}

/// Mata de gramíneas: láminas verticales cruzadas.
fn tuft_mesh() -> Mesh {
    let mut rng = Rng::new(9.2);
    let mut cards = Cards::default();
    for i in 0..9 {
        let a = i as f32 * TAU / 9.0 + rng.range(-0.2, 0.2);
        let out = Vec3::new(a.cos(), 0.0, a.sin());
        let dir = (Vec3::Y + out * 0.32).normalize();
        let side = Vec3::Y.cross(out);
        cards.push(out * 0.10 + Vec3::Y * 0.02, dir, side, rng.range(0.72, 0.95), (Vec3::Y + out * 0.4).normalize(), i % 4, i % 2 == 0, (0.6, 1.1));
    }
    cards.mesh()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn heights(m: &Mesh) -> (f32, f32) {
        let p = m.attribute(Mesh::ATTRIBUTE_POSITION).and_then(|p| p.as_float3()).unwrap();
        p.iter().fold((f32::MAX, f32::MIN), |(a, b), p| (a.min(p[1]), b.max(p[1])))
    }

    #[test]
    fn leaves_follow_the_hedge_and_stay_the_same() {
        let core = hedge_mesh(&[(0.0, 0.0), (1.5, 0.0), (3.0, 0.0), (4.5, 0.0)], 2.0, 1.0, 1.0, 0.5);
        let make = || leaf_cards(&core, 40.0, 0.3, 2.0, 0..4);
        let (lo, hi) = heights(&make());
        assert!(lo > -0.35 && hi < 1.6 && hi > 0.9, "hojas entre {lo} y {hi}");
        let pos = |m: Mesh| m.attribute(Mesh::ATTRIBUTE_POSITION).unwrap().as_float3().unwrap().to_vec();
        assert_eq!(pos(make()), pos(make()));
        let n = make().count_vertices() / 4;
        assert!((200..900).contains(&n), "{n} ramitas en 4,5 m de seto");
    }

    #[test]
    fn soil_faces_the_sky_either_way() {
        let (a, b) = ([(0.0, 0.0), (1.0, 0.0), (2.0, 0.0)], [(0.0, 1.0), (1.0, 1.0), (2.0, 1.0)]);
        for m in [ribbon(&a, &b, 0.0), ribbon(&b, &a, 0.0)] {
            let p = m.attribute(Mesh::ATTRIBUTE_POSITION).and_then(|p| p.as_float3()).unwrap();
            let idx: Vec<usize> = m.indices().unwrap().iter().collect();
            for t in idx.chunks_exact(3) {
                let [a, b, c] = [t[0], t[1], t[2]].map(|i| Vec3::from(p[i]));
                assert!((b - a).cross(c - a).y > 0.0);
            }
        }
    }

    #[test]
    fn plane_tree_fits_its_height() {
        for v in 0..3 {
            let (bark, crown) = plane_meshes(v);
            assert!(bark.attribute(Mesh::ATTRIBUTE_TANGENT).is_some());
            let (lo, hi) = heights(&crown);
            assert!(lo > 2.2 && hi < PLANE_M + 1.5, "copa entre {lo} y {hi}");
        }
    }
}
