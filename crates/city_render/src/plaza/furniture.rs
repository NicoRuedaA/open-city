//! Mobiliario de la plaza (fase 4 de docs/PLAN_PLAZA_REALISTA.md): terrazas,
//! papeleras, mástiles de focos, bolardos, quiosco y carteles de la parada.
//!
//! Las piezas iguales comparten malla y material. La colisión sigue la forma:
//! se puede pasar entre las sillas y la mesa de al lado.

use super::monument::rand01;
use super::{assert_off_roadway, sign_mat, Builder};
use crate::breakable::PropKind;
use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::VisibilityRange;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use std::collections::HashMap;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// Lo menudo (sillas, focos) deja de dibujarse a esta distancia.
const SMALL_M: f32 = 110.0;

pub(super) struct FurnitureMaterials {
    aluminium: Handle<StandardMaterial>,
    woven: Handle<StandardMaterial>,
    canvas: Handle<StandardMaterial>,
    mast: Handle<StandardMaterial>,
    black: Handle<StandardMaterial>,
    pub(super) lens: Handle<StandardMaterial>,
    marble: Handle<StandardMaterial>,
    stripe: Handle<StandardMaterial>,
    painted: Handle<StandardMaterial>,
    inside: Handle<StandardMaterial>,
    tube_light: Handle<StandardMaterial>,
    banner: Handle<StandardMaterial>,
    signs: HashMap<&'static str, Handle<StandardMaterial>>,
}

impl FurnitureMaterials {
    pub(super) fn new(materials: &mut Assets<StandardMaterial>, assets: &AssetServer) -> Self {
        let mut m = |r: f32, g: f32, b: f32, rough: f32, metallic: f32| {
            materials.add(StandardMaterial { base_color: Color::srgb(r, g, b), perceptual_roughness: rough, metallic, ..default() })
        };
        let aluminium = m(0.80, 0.81, 0.83, 0.34, 0.9);
        let woven = m(0.09, 0.09, 0.10, 0.75, 0.0);
        let mast = m(0.47, 0.50, 0.53, 0.48, 0.55);
        let black = m(0.085, 0.09, 0.095, 0.42, 0.3);
        let marble = m(0.86, 0.85, 0.82, 0.35, 0.0);
        let painted = m(0.90, 0.89, 0.85, 0.5, 0.0);
        let inside = m(0.42, 0.33, 0.24, 0.8, 0.0);
        let mut cloth = |r: f32, g: f32, b: f32| materials.add(super::awnings::canvas(assets, Color::srgb(r, g, b)));
        let canvas = cloth(0.90, 0.86, 0.76);
        let stripe = cloth(0.66, 0.13, 0.12);
        let banner = cloth(0.05, 0.36, 0.38);
        let mut glow = |e: LinearRgba| materials.add(StandardMaterial { base_color: Color::srgb(0.92, 0.92, 0.88), perceptual_roughness: 0.15, emissive: e, ..default() });
        let lens = glow(LinearRgba::BLACK);
        let tube_light = glow(LinearRgba::rgb(2.4, 1.9, 1.2));
        let signs = ["rotulo_parada", "rotulo_mapa", "rotulo_horario", "rotulo_cartel_a", "rotulo_cartel_b", "rotulo_totem"]
            .into_iter()
            .map(|n| (n, sign_mat(materials, assets, n)))
            .collect();
        Self { aluminium, woven, canvas, mast, black, lens, marble, stripe, painted, inside, tube_light, banner, signs }
    }
}

// ------------------------------------------------------------------- mallas

/// Malla que se compone a trozos.
#[derive(Default)]
pub(super) struct Shape {
    pos: Vec<[f32; 3]>,
    nor: Vec<[f32; 3]>,
    uv: Vec<[f32; 2]>,
    idx: Vec<u32>,
}

impl Shape {
    /// Cuadrilátero con una normal por esquina; el orden se corrige solo.
    fn quad(&mut self, p: [Vec3; 4], n: [Vec3; 4]) {
        let face = (p[1] - p[0]).cross(p[2] - p[0]) + (p[2] - p[0]).cross(p[3] - p[0]);
        let base = self.pos.len() as u32;
        for k in 0..4 {
            self.pos.push(p[k].to_array());
            self.nor.push(n[k].normalize_or(Vec3::Y).to_array());
            self.uv.push([p[k].x + p[k].z, p[k].y]);
        }
        let order = if face.dot(n[0] + n[1] + n[2] + n[3]) >= 0.0 { [0, 1, 2, 0, 2, 3] } else { [0, 2, 1, 0, 3, 2] };
        self.idx.extend(order.map(|k| base + k));
    }

    fn flat(&mut self, p: [Vec3; 4], n: Vec3) {
        self.quad(p, [n; 4]);
    }

    pub(super) fn cuboid(&mut self, center: Vec3, size: Vec3, rot: Quat) {
        let h = size / 2.0;
        for (n, u, v) in [(Vec3::X, Vec3::Y, Vec3::Z), (Vec3::Y, Vec3::Z, Vec3::X), (Vec3::Z, Vec3::X, Vec3::Y)] {
            for s in [-1.0f32, 1.0] {
                let p = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|(a, b): (f32, f32)| center + rot * ((n * s + u * a + v * b) * h));
                self.flat(p, rot * n * s);
            }
        }
    }

    /// Tubo redondo a lo largo de una línea, con las puntas tapadas.
    pub(super) fn tube(&mut self, line: &[Vec3], r: f32, sides: usize) {
        let last = line.len() - 1;
        let dir = |i: usize| (line[(i + 1).min(last)] - line[i.saturating_sub(1)]).normalize_or(Vec3::Y);
        let mut side = dir(0).any_orthonormal_vector();
        let mut prev: Option<Vec<(Vec3, Vec3)>> = None;
        for i in 0..=last {
            let d = dir(i);
            side = (side - d * side.dot(d)).normalize_or(d.any_orthonormal_vector());
            let up = d.cross(side);
            let ring: Vec<(Vec3, Vec3)> = (0..=sides)
                .map(|k| {
                    let a = k as f32 / sides as f32 * TAU;
                    let n = side * a.cos() + up * a.sin();
                    (line[i] + n * r, n)
                })
                .collect();
            if let Some(b) = &prev {
                for k in 0..sides {
                    self.quad([b[k].0, b[k + 1].0, ring[k + 1].0, ring[k].0], [b[k].1, b[k + 1].1, ring[k + 1].1, ring[k].1]);
                }
            }
            if i == 0 || i == last {
                let n = if i == 0 { -d } else { d };
                for k in 0..sides / 2 {
                    self.flat([line[i], ring[2 * k].0, ring[2 * k + 1].0, ring[2 * k + 2].0], n);
                }
            }
            prev = Some(ring);
        }
    }

    /// Pieza torneada: perfil (radio, alto) de abajo arriba, por fuera.
    fn lathe(&mut self, at: Vec3, rot: Quat, profile: &[(f32, f32)], sides: usize) {
        for w in profile.windows(2) {
            let ((r0, y0), (r1, y1)) = (w[0], w[1]);
            let (nr, ny) = (y1 - y0, r0 - r1);
            for k in 0..sides {
                let dirs = [k, k + 1].map(|k| { let a = k as f32 / sides as f32 * TAU; Vec3::new(a.cos(), 0.0, a.sin()) });
                let p = |d: Vec3, r: f32, y: f32| at + rot * (d * r + Vec3::Y * y);
                let n = |d: Vec3| rot * (d * nr + Vec3::Y * ny);
                self.quad([p(dirs[0], r0, y0), p(dirs[1], r0, y0), p(dirs[1], r1, y1), p(dirs[0], r1, y1)], [n(dirs[0]), n(dirs[1]), n(dirs[1]), n(dirs[0])]);
            }
        }
    }

    pub(super) fn mesh(self) -> Mesh {
        let mut m = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
        m.insert_attribute(Mesh::ATTRIBUTE_POSITION, self.pos);
        m.insert_attribute(Mesh::ATTRIBUTE_NORMAL, self.nor);
        m.insert_attribute(Mesh::ATTRIBUTE_UV_0, self.uv);
        m.insert_indices(Indices::U32(self.idx));
        m
    }
}

impl Builder<'_, '_, '_> {
    /// Pieza de malla compartida por clave; `range` es hasta dónde se ve.
    fn furnish(&mut self, key: &str, make: impl FnOnce() -> Mesh, material: &Handle<StandardMaterial>, tf: Transform, range: Option<f32>) {
        let mesh = match self.shared_meshes.get(key) {
            Some(h) => h.clone(),
            None => {
                let h = self.meshes.add(make());
                self.shared_meshes.insert(key.into(), h.clone());
                h
            }
        };
        let e = self.commands.spawn((super::PlazaPiece, Mesh3d(mesh), MeshMaterial3d(material.clone()), tf)).id();
        if let Some(m) = range {
            self.commands.entity(e).insert(VisibilityRange { start_margin: 0.0..0.0, end_margin: m..m + 10.0, use_aabb: false });
        }
        self.adopt(e, tf);
    }
}

// ----------------------------------------------------------------- terrazas

/// Silla de terraza apilable: tubo de aluminio. Mira a −Z (respaldo en +Z).
fn chair_frame(s: &mut Shape, at: Transform) {
    let p = |x: f32, y: f32, z: f32| at.transform_point(Vec3::new(x, y, z));
    // Patas de atrás y arco del respaldo, de una pieza.
    let mut back = vec![p(-0.24, 0.0, 0.30), p(-0.215, 0.44, 0.17), p(-0.21, 0.72, 0.24)];
    for i in 0..=6 {
        let a = PI * (1.0 - i as f32 / 6.0);
        back.push(p(0.21 * a.cos(), 0.78 + 0.08 * a.sin(), 0.262 + 0.02 * a.sin()));
    }
    back.extend([p(0.21, 0.72, 0.24), p(0.215, 0.44, 0.17), p(0.24, 0.0, 0.30)]);
    s.tube(&back, 0.0125, 6);
    // Patas de delante, que suben y se curvan en reposabrazos.
    for x in [-1.0f32, 1.0] {
        s.tube(&[p(x * 0.25, 0.0, -0.26), p(x * 0.26, 0.44, -0.23), p(x * 0.275, 0.61, -0.20), p(x * 0.285, 0.665, -0.13), p(x * 0.28, 0.675, 0.0), p(x * 0.25, 0.67, 0.14), p(x * 0.213, 0.66, 0.225)], 0.0125, 6);
        s.tube(&[p(x * 0.22, 0.43, -0.22), p(x * 0.215, 0.43, 0.17)], 0.010, 5);
    }
    s.tube(&[p(-0.25, 0.42, -0.23), p(0.25, 0.42, -0.23)], 0.010, 5);
}

/// Asiento y respaldo trenzados, en una hoja curva con grueso.
fn chair_seat(s: &mut Shape, at: Transform) {
    let line = [(-0.24f32, 0.425f32), (-0.215, 0.452), (-0.05, 0.445), (0.10, 0.440), (0.165, 0.470), (0.195, 0.56), (0.235, 0.72), (0.268, 0.835)];
    let normal = |i: usize| {
        let (a, b) = (line[i.saturating_sub(1)], line[(i + 1).min(line.len() - 1)]);
        Vec3::new(0.0, b.0 - a.0, a.1 - b.1).normalize()
    };
    let half = 0.205;
    for i in 0..line.len() - 1 {
        for side in [1.0f32, -1.0] {
            let v = |j: usize, x: f32| Vec3::new(x, line[j].1, line[j].0) + normal(j) * side * 0.009;
            let p = [v(i, -half), v(i, half), v(i + 1, half), v(i + 1, -half)].map(|q| at.transform_point(q));
            let n = [i, i, i + 1, i + 1].map(|j| at.rotation * normal(j) * side);
            s.quad(p, n);
        }
    }
}

/// Sitio de las sillas alrededor de la mesa, mirando hacia ella y con un
/// pequeño desorden distinto en cada una.
fn chair_spots(count: usize, seed: u32) -> Vec<Transform> {
    (0..count)
        .map(|i| {
            let r = |k: u32| rand01(seed * 31 + i as u32 * 7 + k) - 0.5;
            let a = i as f32 * TAU / count as f32 + r(0) * 0.18;
            let dir = Vec3::new(a.cos(), 0.0, a.sin());
            let turn = dir.x.atan2(dir.z) + r(1) * 0.35;
            Transform::from_translation(dir * (0.74 + r(2) * 0.12)).with_rotation(Quat::from_rotation_y(turn))
        })
        .collect()
}

fn table_mesh() -> Mesh {
    let mut s = Shape::default();
    s.lathe(Vec3::ZERO, Quat::IDENTITY, &[(0.0, 0.0), (0.24, 0.0), (0.24, 0.018), (0.05, 0.045), (0.03, 0.06), (0.03, 0.70), (0.10, 0.715), (0.0, 0.715)], 14);
    // Aro del tablero.
    s.lathe(Vec3::ZERO, Quat::IDENTITY, &[(0.33, 0.712), (0.355, 0.715), (0.355, 0.742), (0.345, 0.746)], 24);
    s.mesh()
}

/// Lona de la sombrilla: ocho gajos algo hundidos y faldón.
fn canopy_mesh() -> Mesh {
    const R: f32 = 1.5;
    let mut s = Shape::default();
    let at = |k: f32, t: f32| {
        let a = k / 8.0 * TAU;
        // Recta entre varillas y con comba hacia abajo en medio del gajo.
        let f = k - k.floor();
        let rib = 1.0 - (1.0 - (PI / 8.0).cos()) * (f * PI).sin();
        Vec3::new(a.cos() * R * t * rib, 2.86 - 0.50 * t - 0.05 * (t * PI).sin() - 0.05 * t * (f * PI).sin(), a.sin() * R * t * rib)
    };
    let lay = |s: &mut Shape, at: [(f32, f32); 4]| {
        let n = s.uv.len();
        s.uv[n - 4..].copy_from_slice(&at.map(|(k, v)| [k / 8.0 * TAU * R, v]));
    };
    for k in 0..16 {
        let (k0, k1) = (k as f32 / 2.0, (k + 1) as f32 / 2.0);
        // Un pelo antes de la varilla, para que `floor` quede en su gajo.
        let k1 = if k % 2 == 1 { k1 - 1e-4 } else { k1 };
        for i in 0..4 {
            let (t0, t1) = (i as f32 / 4.0, (i + 1) as f32 / 4.0);
            let p = [at(k0, t0), at(k1, t0), at(k1, t1), at(k0, t1)];
            let n = (p[2] - p[0]).cross(p[3] - p[1]);
            s.flat(p, if n.y < 0.0 { -n } else { n });
            // La tela sigue a cada gajo, de la punta al borde.
            lay(&mut s, [(k0, t0 * R), (k1, t0 * R), (k1, t1 * R), (k0, t1 * R)]);
        }
        let (a, b) = (at(k0, 1.0), at(k1, 1.0));
        let drop = Vec3::Y * 0.16;
        s.flat([a, b, b - drop, a - drop], (a + b).with_y(0.0));
        lay(&mut s, [(k0, R), (k1, R), (k1, R + 0.16), (k0, R + 0.16)]);
    }
    s.mesh()
}

fn parasol_frame_mesh() -> Mesh {
    let mut s = Shape::default();
    s.lathe(Vec3::ZERO, Quat::IDENTITY, &[(0.021, 0.0), (0.021, 2.88), (0.03, 2.90), (0.0, 2.94)], 8);
    for k in 0..8 {
        let a = k as f32 / 8.0 * TAU;
        let d = Vec3::new(a.cos(), 0.0, a.sin());
        s.tube(&[d * 0.03 + Vec3::Y * 2.83, d * 0.75 + Vec3::Y * 2.545, d * 1.48 + Vec3::Y * 2.34], 0.008, 4);
        s.tube(&[d * 0.03 + Vec3::Y * 2.10, d * 0.75 + Vec3::Y * 2.545], 0.007, 4);
    }
    s.mesh()
}

/// Mesa de terraza con sillas alrededor y, si toca, sombrilla.
pub(super) fn terrace(b: &mut Builder, x: f32, z: f32, yaw: f32, umbrella: bool) {
    let rot = Quat::from_rotation_y(-yaw);
    let count = if umbrella { 4 } else { 2 };
    let seed = ((x * 3.0 + z * 5.0) as u32) % 3;
    let tf = Transform::from_xyz(x, 0.0, z).with_rotation(rot);
    let m = &b.pal.furniture;
    let (alu, woven, marble, canvas) = (m.aluminium.clone(), m.woven.clone(), m.marble.clone(), m.canvas.clone());
    // Cada cosa por su lado: una explosión las separa.
    b.prop(PropKind::Furniture, tf.translation, 0.75, |b| {
        b.furnish("mesa", table_mesh, &alu, tf, Some(SMALL_M));
        b.furnish("mesa_tablero", || Cylinder::new(0.345, 0.03).mesh().resolution(24).build(), &marble, tf * Transform::from_xyz(0.0, 0.73, 0.0), None);
        b.collider_rot(tf.translation + Vec3::Y * 0.375, Vec3::new(0.62, 0.75, 0.62), rot);
    });
    for spot in chair_spots(count, seed) {
        let at = tf * spot;
        b.prop(PropKind::Chair, at.translation, 0.86, |b| {
            let part = |part: fn(&mut Shape, Transform)| {
                move || {
                    let mut s = Shape::default();
                    part(&mut s, Transform::IDENTITY);
                    s.mesh()
                }
            };
            b.furnish("silla_tubo", part(chair_frame), &alu, at, Some(SMALL_M));
            b.furnish("silla_asiento", part(chair_seat), &woven, at, Some(SMALL_M));
            b.collider_rot(at.translation + Vec3::Y * 0.43, Vec3::new(0.52, 0.86, 0.54), at.rotation);
        });
    }
    if umbrella {
        b.prop(PropKind::Parasol, tf.translation, 2.9, |b| {
            b.furnish("sombrilla_lona", canopy_mesh, &canvas, tf, None);
            b.furnish("sombrilla_tubo", parasol_frame_mesh, &alu, tf, Some(SMALL_M));
            b.collider_rot(tf.translation + Vec3::Y * 1.8, Vec3::new(0.06, 2.0, 0.06), rot);
        });
    }
}

// ---------------------------------------------------------------- pequeños

fn bin_mesh() -> Mesh {
    let mut s = Shape::default();
    let y = Quat::IDENTITY;
    s.lathe(Vec3::ZERO, y, &[(0.0, 0.0), (0.20, 0.0), (0.20, 0.03), (0.215, 0.05), (0.215, 0.80), (0.245, 0.80), (0.245, 0.845), (0.20, 0.85), (0.20, 0.70), (0.0, 0.70)], 24);
    s.lathe(Vec3::ZERO, y, &[(0.235, 0.05), (0.245, 0.055), (0.245, 0.09), (0.215, 0.095)], 24);
    // Listones verticales del cuerpo.
    for k in 0..24 {
        let a = k as f32 / 24.0 * TAU;
        s.cuboid(Vec3::new(a.cos() * 0.226, 0.445, a.sin() * 0.226), Vec3::new(0.022, 0.72, 0.030), Quat::from_rotation_y(-a));
    }
    // Tapa abombada sobre cuatro pies: la boca queda alrededor.
    for k in 0..4 {
        let a = (k as f32 + 0.5) / 4.0 * TAU;
        s.cuboid(Vec3::new(a.cos() * 0.215, 0.90, a.sin() * 0.215), Vec3::new(0.02, 0.14, 0.09), Quat::from_rotation_y(-a));
    }
    s.lathe(Vec3::ZERO, y, &[(0.0, 0.955), (0.25, 0.955), (0.25, 0.985), (0.22, 1.015), (0.13, 1.045), (0.0, 1.055)], 24);
    // Cenicero lateral.
    s.cuboid(Vec3::new(0.275, 0.80, 0.0), Vec3::new(0.06, 0.16, 0.10), y);
    s.mesh()
}

/// Papelera negra de listones con tapa abombada, como las de la plaza.
pub(super) fn litter_bin(b: &mut Builder, x: f32, z: f32) {
    let base = Vec3::new(x, 0.0, z);
    b.prop(PropKind::Bin, base, 1.05, |b| {
        let black = b.pal.furniture.black.clone();
        let turn = Quat::from_rotation_y(rand01((x * 7.0 + z) as u32) * TAU);
        b.furnish("papelera", bin_mesh, &black, Transform::from_translation(base).with_rotation(turn), None);
        b.collider(base + Vec3::Y * 0.52, Vec3::new(0.48, 1.04, 0.48));
    });
}

/// Bolardo de fundición con banda clara.
pub(super) fn bollard(b: &mut Builder, x: f32, z: f32) {
    let base = Vec3::new(x, 0.0, z);
    b.prop(PropKind::Bollard, base, 0.9, |b| {
        let m = &b.pal.furniture;
        let (black, alu) = (m.black.clone(), m.aluminium.clone());
        let body = || {
            let mut s = Shape::default();
            s.lathe(Vec3::ZERO, Quat::IDENTITY, &[(0.105, 0.0), (0.105, 0.05), (0.075, 0.09), (0.065, 0.72), (0.082, 0.74), (0.082, 0.77), (0.06, 0.785), (0.075, 0.82), (0.07, 0.86), (0.04, 0.89), (0.0, 0.90)], 16);
            s.mesh()
        };
        b.furnish("bolardo", body, &black, Transform::from_translation(base), None);
        b.furnish("bolardo_banda", || Cylinder::new(0.071, 0.09).mesh().resolution(16).build(), &alu, Transform::from_translation(base + Vec3::Y * 0.62), Some(SMALL_M));
        b.collider(base + Vec3::Y * 0.45, Vec3::new(0.18, 0.9, 0.18));
    });
}

// ----------------------------------------------------------------- mástiles

/// Focos del mástil: alto, giro y cuánto miran hacia abajo.
const SPOTS: [(f32, f32, f32); 6] = [(10.6, 0.3, 0.75), (10.5, 3.3, 0.9), (9.5, 1.9, 0.8), (9.4, 5.2, 0.7), (8.3, 0.8, 0.95), (8.2, 3.9, 0.8)];

fn spot(i: usize) -> Transform {
    let (y, a, tilt) = SPOTS[i];
    let out = Quat::from_rotation_y(-a);
    Transform::from_translation(Vec3::Y * y + out * Vec3::X * 0.42).with_rotation(out * Quat::from_rotation_z(-(PI - tilt)))
}

fn mast_mesh() -> Mesh {
    let mut s = Shape::default();
    s.lathe(Vec3::ZERO, Quat::IDENTITY, &[(0.24, 0.0), (0.24, 0.025), (0.14, 0.03), (0.13, 0.30), (0.125, 0.31), (0.12, 7.6), (0.095, 7.65), (0.085, 11.2), (0.0, 11.22)], 16);
    // Trampilla de registro.
    s.cuboid(Vec3::new(0.0, 0.95, 0.122), Vec3::new(0.11, 0.42, 0.02), Quat::IDENTITY);
    for i in 0..SPOTS.len() {
        let t = spot(i);
        // Campana y horquilla.
        s.lathe(t.translation, t.rotation, &[(0.0, -0.16), (0.07, -0.16), (0.10, -0.13), (0.19, 0.02), (0.20, 0.06), (0.185, 0.06)], 14);
        s.tube(&[Vec3::Y * (t.translation.y - 0.02) + t.translation.with_y(0.0) * 0.15, t.translation - t.rotation * Vec3::Y * 0.13], 0.025, 6);
    }
    s.mesh()
}

/// Mástil gris de 11 m con tres parejas de focos; algunos llevan banderolas.
pub(super) fn kit_mast_lamp(b: &mut Builder, x: f32, z: f32) {
    assert_off_roadway(x, z, "farola mástil del kit");
    let base = Vec3::new(x, 0.0, z);
    let root = b.prop(PropKind::Lamp, base, 11.0, |b| {
        let m = &b.pal.furniture;
        let (mast, lens, cloth) = (m.mast.clone(), m.lens.clone(), m.banner.clone());
        let turn = rand01((x * 3.0 + z * 11.0) as u32) * TAU;
        let tf = Transform::from_translation(base).with_rotation(Quat::from_rotation_y(turn));
        b.furnish("mastil", mast_mesh, &mast, tf, None);
        let faces = || {
            let mut s = Shape::default();
            for i in 0..SPOTS.len() {
                let t = spot(i);
                s.lathe(t.translation, t.rotation, &[(0.19, 0.045), (0.10, 0.058), (0.0, 0.06)], 14);
            }
            s.mesh()
        };
        b.furnish("mastil_lentes", faces, &lens, tf, Some(SMALL_M));
        if (x as i32) % 4 == 2 {
            let flags = || {
                let mut s = Shape::default();
                for side in [-1.0f32, 1.0] {
                    // Lona con una onda suave, sujeta por arriba y por abajo.
                    let at = |t: f32, y: f32| Vec3::new(side * (0.16 + t * 0.75), y, 0.05 * (t * PI).sin() * (1.0 + 0.4 * side));
                    for i in 0..5 {
                        let (t0, t1) = (i as f32 / 5.0, (i + 1) as f32 / 5.0);
                        let p = [at(t0, 4.6), at(t1, 4.6), at(t1, 6.3), at(t0, 6.3)];
                        s.flat(p, (p[1] - p[0]).cross(p[2] - p[0]) * side);
                    }
                }
                s.mesh()
            };
            let arms = || {
                let mut s = Shape::default();
                for y in [4.58f32, 6.32] {
                    s.tube(&[Vec3::new(-0.95, y, 0.0), Vec3::new(0.95, y, 0.0)], 0.014, 6);
                }
                s.mesh()
            };
            b.furnish("mastil_banderola", flags, &cloth, tf, None);
            b.furnish("mastil_banderola_barra", arms, &mast, tf, Some(SMALL_M));
        }
        b.collider(base + Vec3::Y * 1.2, Vec3::new(0.3, 2.4, 0.3));
    });
    crate::weather::hang_light(b.commands, root, Vec3::Y * 10.4, 4_000_000.0, 44.0);
}

// ------------------------------------------------------------------ parada

/// Banda y carteles nítidos sobre los de la marquesina de Nico. `tf` es el
/// sitio del modelo; los paneles se han medido en su malla.
pub(super) fn shelter_signs(b: &mut Builder, tf: Transform) {
    let sign = |b: &Builder, n: &str| b.pal.furniture.signs[n].clone();
    for (side, z) in [(1.0f32, -0.028f32), (-1.0, -0.152)] {
        let turn = Quat::from_rotation_y(if side > 0.0 { 0.0 } else { PI });
        let put = |b: &mut Builder, name: &str, x: f32, y: f32, w: f32, h: f32, z: f32| {
            let material = sign(b, name);
            let local = Transform::from_xyz(x, y, z).with_rotation(turn);
            b.furnish(&format!("cartel_{w}_{h}"), move || Rectangle::new(w, h).into(), &material, tf * local, Some(SMALL_M));
        };
        put(b, "rotulo_parada", -2.2, 2.155, 3.04, 0.19, z);
        for (i, x) in [-2.17f32, 0.0, 1.55, 3.4].into_iter().enumerate() {
            let name = match (i, side > 0.0) {
                (0, _) => "rotulo_mapa",
                (1, _) => "rotulo_horario",
                (2, true) | (3, false) => "rotulo_cartel_a",
                _ => "rotulo_cartel_b",
            };
            put(b, name, x, 1.30, 1.0, 1.2, z - side * 0.002);
        }
    }
    // Tótem de la punta: la cara de fuera es algo curva y la de dentro, plana.
    let material = sign(b, "rotulo_totem");
    for (x, yaw) in [(-4.803, -FRAC_PI_2), (-4.584, FRAC_PI_2)] {
        let local = Transform::from_xyz(x, 1.28, 0.23).with_rotation(Quat::from_rotation_y(yaw));
        b.furnish("cartel_totem", || Rectangle::new(0.56, 1.72).into(), &material, tf * local, Some(SMALL_M));
    }
}

// ------------------------------------------------------------------ quiosco

/// Quiosco de xurros con doble cubierta blanca y reloj, como el de la foto
/// (posición aproximada, sureste de la banda peatonal).
pub(super) fn kiosk(b: &mut Builder, x: f32, z: f32) {
    let base = Vec3::new(x, 0.0, z);
    let tf = Transform::from_translation(base);
    b.prop(PropKind::Shelter, base, 6.2, |b| {
        let m = &b.pal.furniture;
        let (painted, inside, alu, light, black) = (m.painted.clone(), m.inside.clone(), m.aluminium.clone(), m.tube_light.clone(), m.black.clone());
        let (red, cream, lens) = (m.stripe.clone(), m.canvas.clone(), m.lens.clone());
        let (stone, roof) = (b.pal.stone.clone(), b.pal.white.clone());
        let sign = b.pal.rotulo_xurreria.clone();
        b.raised_box(base + Vec3::Y * 0.06, Vec3::new(5.2, 0.12, 4.4), &stone);

        // Cuerpo: tres paredes con molduras y el frente abierto sobre el mostrador.
        let mut s = Shape::default();
        let q = Quat::IDENTITY;
        s.cuboid(Vec3::new(0.0, 1.40, -1.85), Vec3::new(4.6, 2.56, 0.10), q);
        for side in [-1.0f32, 1.0] {
            s.cuboid(Vec3::new(side * 2.25, 1.40, 0.0), Vec3::new(0.10, 2.56, 3.8), q);
            s.cuboid(Vec3::new(side * 2.2, 1.40, 1.80), Vec3::new(0.26, 2.56, 0.26), q);
            s.cuboid(Vec3::new(side * 2.2, 1.40, -1.80), Vec3::new(0.26, 2.56, 0.26), q);
            // Cuarterones.
            for dz in [-0.85f32, 0.85] {
                for (y, h) in [(0.62f32, 0.72f32), (1.72, 1.20)] {
                    s.cuboid(Vec3::new(side * 2.31, y, dz), Vec3::new(0.03, h, 1.30), q);
                }
            }
        }
        for dx in [-1.4f32, 0.0, 1.4] {
            s.cuboid(Vec3::new(dx, 1.72, -1.915), Vec3::new(1.15, 1.20, 0.03), q);
            s.cuboid(Vec3::new(dx, 0.62, -1.915), Vec3::new(1.15, 0.72, 0.03), q);
            s.cuboid(Vec3::new(dx, 0.60, 1.90), Vec3::new(1.15, 0.66, 0.03), q);
        }
        // Antepecho, dintel y cornisa bajo el alero.
        s.cuboid(Vec3::new(0.0, 0.60, 1.85), Vec3::new(4.3, 0.96, 0.10), q);
        s.cuboid(Vec3::new(0.0, 2.50, 1.85), Vec3::new(4.3, 0.36, 0.10), q);
        s.cuboid(Vec3::new(0.0, 2.72, 0.0), Vec3::new(5.0, 0.10, 4.2), q);
        s.cuboid(Vec3::new(0.0, 2.84, 0.0), Vec3::new(5.7, 0.16, 4.9), q);
        b.piece(s.mesh(), &painted, tf);

        // Dentro: suelo, fondo de madera con estantes y luz bajo el dintel.
        let mut s = Shape::default();
        s.cuboid(Vec3::new(0.0, 1.45, -1.78), Vec3::new(4.4, 2.4, 0.04), q);
        for y in [1.35f32, 1.75, 2.15] {
            s.cuboid(Vec3::new(0.0, y, -1.62), Vec3::new(3.9, 0.04, 0.30), q);
        }
        b.piece(s.mesh(), &inside, tf);
        let mut s = Shape::default();
        s.cuboid(Vec3::new(0.0, 2.36, 1.60), Vec3::new(3.6, 0.05, 0.07), q);
        b.piece(s.mesh(), &light, tf);

        // Mostrador, freidora y botes, de metal.
        let mut s = Shape::default();
        s.cuboid(Vec3::new(0.0, 1.10, 1.85), Vec3::new(4.5, 0.05, 0.75), q);
        s.cuboid(Vec3::new(1.2, 1.25, 1.35), Vec3::new(1.0, 0.35, 0.5), q);
        for i in 0..14 {
            let r = |k: u32| rand01(i * 9 + k);
            let (h, y) = (0.14 + 0.14 * r(0), [1.37f32, 1.77][(i % 2) as usize]);
            s.lathe(Vec3::new(-1.8 + i as f32 * 0.27, y, -1.60), q, &[(0.05 + 0.02 * r(1), 0.0), (0.05 + 0.02 * r(1), h), (0.0, h + 0.01)], 10);
        }
        b.piece(s.mesh(), &alu, tf);

        // Doble cubierta y remate.
        b.pyramid(base + Vec3::Y * 2.92, 5.9, 5.1, 1.35, &roof);
        b.box_at(base + Vec3::Y * 4.10, Vec3::new(2.3, 0.62, 2.0), &roof);
        b.pyramid(base + Vec3::Y * 4.41, 3.1, 2.7, 1.15, &roof);
        let mut s = Shape::default();
        s.lathe(Vec3::Y * 5.50, q, &[(0.05, 0.0), (0.03, 0.10), (0.02, 0.45), (0.09, 0.52), (0.09, 0.60), (0.0, 0.68)], 12);
        // Aro, horas y agujas del reloj (las diez y diez).
        let clock = Transform::from_xyz(0.0, 3.62, 2.42).with_rotation(Quat::from_rotation_x(FRAC_PI_2));
        s.lathe(clock.translation, clock.rotation, &[(0.0, -0.30), (0.50, -0.30), (0.50, 0.03), (0.44, 0.03), (0.44, 0.0)], 32);
        let mark = |s: &mut Shape, turns: f32, r0: f32, r1: f32, w: f32| {
            let spin = Quat::from_rotation_z(-turns * TAU);
            s.cuboid(Vec3::new(0.0, 3.62, 2.437) + spin * Vec3::Y * (r0 + r1) / 2.0, Vec3::new(w, r1 - r0, 0.012), spin);
        };
        for h in 0..12 {
            mark(&mut s, h as f32 / 12.0, 0.33, 0.41, if h % 3 == 0 { 0.035 } else { 0.018 });
        }
        mark(&mut s, 10.17 / 12.0, -0.05, 0.22, 0.032);
        mark(&mut s, 10.0 / 60.0, -0.06, 0.34, 0.022);
        b.piece(s.mesh(), &black, tf);
        let face = Mesh::from(Circle::new(0.45)).transformed_by(Transform::from_xyz(0.0, 3.62, 2.425));
        b.piece(face, &lens, tf);

        // Rótulo en el mostrador y en los costados, donde no lo tapa el toldo.
        for (at, w, yaw) in [(Vec3::new(0.0, 0.60, 1.93), 3.2, 0.0f32), (Vec3::new(-2.34, 2.42, 0.0), 1.9, -FRAC_PI_2), (Vec3::new(2.34, 2.42, 0.0), 1.9, FRAC_PI_2)] {
            b.panel(base + at, w, w * 168.0 / 1024.0, Quat::from_rotation_y(yaw), &sign);
        }
        for (material, odd) in [(&red, 0), (&cream, 1)] {
            let mut s = Shape::default();
            for i in (odd..18).step_by(2) {
                let (x0, x1) = (-2.7 + i as f32 * 0.3, -2.4 + i as f32 * 0.3);
                // Toldo corto inclinado y su faldón.
                let p = [Vec3::new(x0, 2.76, 2.45), Vec3::new(x1, 2.76, 2.45), Vec3::new(x1, 2.52, 3.05), Vec3::new(x0, 2.52, 3.05)];
                s.flat(p, Vec3::new(0.0, 0.93, 0.37));
                s.flat([p[3], p[2], p[2] - Vec3::Y * 0.17, p[3] - Vec3::Y * 0.17], Vec3::Z);
            }
            b.piece(s.mesh(), material, tf);
        }
        for (c, size) in [
            (Vec3::new(0.0, 0.55, 1.85), Vec3::new(4.6, 1.1, 0.75)),
            (Vec3::new(0.0, 1.4, -1.85), Vec3::new(4.6, 2.6, 0.2)),
            (Vec3::new(-2.25, 1.4, 0.0), Vec3::new(0.25, 2.6, 3.8)),
            (Vec3::new(2.25, 1.4, 0.0), Vec3::new(0.25, 2.6, 3.8)),
            (Vec3::new(0.0, 3.1, 0.0), Vec3::new(5.4, 0.7, 4.6)),
            // Cubierta en escalones: los escombros resbalan por fuera.
            (Vec3::new(0.0, 3.75, 0.0), Vec3::new(3.4, 0.7, 3.0)),
            (Vec3::new(0.0, 4.7, 0.0), Vec3::new(2.2, 1.2, 1.9)),
        ] {
            b.collider(base + c, size);
        }
    });
    terrace(b, x - 4.2, z + 4.8, 0.0, true);
    terrace(b, x + 4.2, z + 4.8, 0.0, false);
}

// ---------------------------------------------------------------- maceteros

/// Cuenco del macetero, con borde vuelto y tres ruedas con su horquilla.
pub(super) fn planter_bowl() -> Mesh {
    let mut s = Shape::default();
    s.lathe(Vec3::ZERO, Quat::IDENTITY, &[(0.0, 0.17), (0.86, 0.17), (0.94, 0.22), (1.10, 0.76), (1.16, 0.78), (1.17, 0.84), (1.06, 0.85), (1.04, 0.70)], 36);
    for k in 0..4 {
        let a = (k as f32 + 0.5) / 4.0 * TAU;
        let (d, out) = (Vec3::new(a.cos(), 0.0, a.sin()) * 0.74, Quat::from_rotation_y(-a));
        s.lathe(d + Vec3::Y * 0.075 + out * Vec3::X * -0.03, out * Quat::from_rotation_z(-FRAC_PI_2), &[(0.0, 0.0), (0.075, 0.0), (0.075, 0.06), (0.0, 0.06)], 14);
        s.cuboid(d + Vec3::Y * 0.14, Vec3::new(0.12, 0.07, 0.13), out);
    }
    s.mesh()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Toda malla mira hacia fuera y no sale del suelo hacia abajo.
    #[test]
    fn meshes_are_sound() {
        let mut chair = Shape::default();
        chair_frame(&mut chair, Transform::IDENTITY);
        let mut seat = Shape::default();
        chair_seat(&mut seat, Transform::IDENTITY);
        for (name, m) in [
            ("silla", chair.mesh()),
            ("asiento", seat.mesh()),
            ("mesa", table_mesh()),
            ("lona", canopy_mesh()),
            ("sombrilla", parasol_frame_mesh()),
            ("papelera", bin_mesh()),
            ("mastil", mast_mesh()),
            ("macetero", planter_bowl()),
        ] {
            let pos = m.attribute(Mesh::ATTRIBUTE_POSITION).unwrap().as_float3().unwrap();
            let nor = m.attribute(Mesh::ATTRIBUTE_NORMAL).unwrap().as_float3().unwrap();
            assert!(pos.iter().flatten().chain(nor.iter().flatten()).all(|v| v.is_finite()), "{name}");
            assert!(pos.iter().all(|p| p[1] > -0.03), "{name}: bajo el suelo");
            let idx: Vec<usize> = m.indices().unwrap().iter().collect();
            for t in idx.chunks(3) {
                let [a, b, c] = [t[0], t[1], t[2]].map(|i| Vec3::from(pos[i]));
                let n = (b - a).cross(c - a);
                if n.length() > 1e-6 {
                    assert!(n.normalize().dot(Vec3::from(nor[t[0]])) > -0.2, "{name}: cara del revés");
                }
            }
        }
    }

    /// La sombrilla deja pasar por debajo y las sillas no pisan la mesa.
    #[test]
    fn terraces_leave_room() {
        let m = canopy_mesh();
        let low = m.attribute(Mesh::ATTRIBUTE_POSITION).unwrap().as_float3().unwrap().iter().map(|p| p[1]).fold(f32::MAX, f32::min);
        assert!(low > 2.05, "faldón a {low} m");
        for seed in 0..3 {
            for t in chair_spots(4, seed) {
                assert!(t.translation.length() > 0.62 && t.translation.length() < 0.86);
                // Mira a la mesa: el frente de la silla (−Z) apunta al centro.
                assert!((t.rotation * Vec3::NEG_Z).dot(-t.translation.normalize()) > 0.95);
            }
        }
    }
}
