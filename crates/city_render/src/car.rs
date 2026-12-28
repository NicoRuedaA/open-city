//! Coches y patrullas: carrocería curva, cristales, ruedas con llanta y luces.
//!
//! Origen en el centro de la caja de choque (0,75 m sobre el suelo), frente
//! hacia −Z. Las piezas van separadas por cómo se abollan: morro, cabina y
//! carrocería (`city_app::driving`).

use crate::shape::{linear, Shape};
use bevy::prelude::*;
use std::collections::HashMap;

/// Radio de rueda y dónde van: a los lados, abajo y a lo largo.
const WHEEL_R: f32 = 0.34;
const WHEEL_AT: Vec3 = Vec3::new(0.785, -0.41, 1.45);
/// Hueco de la aleta alrededor de la rueda.
const ARCH_R: f32 = 0.405;
/// Altura de la cabina como pieza aparte.
const CABIN_Y: f32 = 0.4;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CarModel {
    Compact,
    Sedan,
    Suv,
}

impl CarModel {
    pub fn pick(seed: usize) -> Self {
        [Self::Compact, Self::Sedan, Self::Suv, Self::Compact][seed % 4]
    }
    /// Altura del capó, z de la cabina (base y techo del parabrisas, techo y
    /// base de la luneta) y altura del techo.
    fn lines(self) -> (f32, [f32; 4], f32) {
        match self {
            Self::Compact => (0.10, [-0.98, -0.28, 1.50, 2.02], 0.72),
            Self::Sedan => (0.07, [-0.92, -0.20, 0.98, 1.62], 0.66),
            Self::Suv => (0.17, [-1.00, -0.42, 1.72, 2.10], 0.86),
        }
    }
}

/// Cristal: salta cuando el coche arde.
#[derive(Component)]
pub struct CarGlass;

/// Rueda que gira con el avance del coche.
#[derive(Component)]
pub struct Wheel {
    before: Option<Vec3>,
    radius: f32,
}

impl Wheel {
    pub fn new(radius: f32) -> Self {
        Self { before: None, radius }
    }
}

struct ModelMeshes {
    body: Handle<Mesh>,
    cabin: Handle<Mesh>,
    glass: Handle<Mesh>,
    trim: Handle<Mesh>,
    front: Handle<Mesh>,
    head: Handle<Mesh>,
    tail: Handle<Mesh>,
    livery: Handle<Mesh>,
}

/// Mallas y materiales compartidos por todos los coches.
pub struct CarKit {
    models: HashMap<CarModel, ModelMeshes>,
    wheel: Handle<Mesh>,
    glass: Handle<StandardMaterial>,
    trim: Handle<StandardMaterial>,
    head: Handle<StandardMaterial>,
    tail: Handle<StandardMaterial>,
}

/// Pintura de coche: color brillante con algo de metal. La capa de barniz de
/// Bevy (`clearcoat`) no sirve aquí: sin mapa de relieve lo deja todo blanco.
pub fn car_paint(r: f32, g: f32, b: f32) -> StandardMaterial {
    StandardMaterial { base_color: Color::srgb(r, g, b), metallic: 0.30, perceptual_roughness: 0.20, reflectance: 0.65, ..default() }
}

impl CarKit {
    pub fn new(meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>) -> Self {
        let mut glow = |r: f32, g: f32, b: f32, k: f32| {
            materials.add(StandardMaterial {
                base_color: Color::srgb(r, g, b),
                emissive: LinearRgba::rgb(r * r * k, g * g * k, b * b * k),
                perceptual_roughness: 0.12,
                ..default()
            })
        };
        let (head, tail) = (glow(1.0, 0.96, 0.86, 2600.0), glow(0.62, 0.01, 0.01, 3.0));
        Self {
            models: [CarModel::Compact, CarModel::Sedan, CarModel::Suv].into_iter().map(|m| (m, build(m, meshes))).collect(),
            wheel: meshes.add(wheel().into_mesh()),
            glass: materials.add(StandardMaterial {
                base_color: Color::srgb(0.035, 0.045, 0.055),
                perceptual_roughness: 0.05,
                reflectance: 0.75,
                ..default()
            }),
            trim: materials.add(StandardMaterial { perceptual_roughness: 0.55, ..default() }),
            head,
            tail,
        }
    }

    /// Los pilotos brillan de verdad de noche.
    pub fn note_lamps(&self, commands: &mut Commands) {
        crate::weather::note_bulb(commands, &self.tail, LinearRgba::rgb(1.15, 0.0003, 0.0003), LinearRgba::rgb(300.0, 2.5, 1.5));
    }

    /// Cuelga las piezas de un coche. `police` le pone la librea.
    pub fn spawn(&self, parent: &mut ChildSpawnerCommands, model: CarModel, paint: &Handle<StandardMaterial>, police: bool) {
        let m = &self.models[&model];
        parent.spawn((Name::new("carrocería"), Mesh3d(m.body.clone()), MeshMaterial3d(paint.clone()), Transform::default()));
        parent.spawn((Name::new("bajos"), Mesh3d(m.trim.clone()), MeshMaterial3d(self.trim.clone()), Transform::default()));
        if police {
            parent.spawn((Name::new("librea"), Mesh3d(m.livery.clone()), MeshMaterial3d(self.trim.clone()), Transform::default()));
        }
        let up = Transform::from_xyz(0.0, CABIN_Y, 0.0);
        parent.spawn((Name::new("cabina"), Mesh3d(m.cabin.clone()), MeshMaterial3d(paint.clone()), up));
        parent.spawn((Name::new("cristales"), CarGlass, Mesh3d(m.glass.clone()), MeshMaterial3d(self.glass.clone()), up));
        for (name, mesh, mat, z) in [("frente", &m.front, &self.trim, -2.0), ("faros", &m.head, &self.head, -2.0), ("pilotos", &m.tail, &self.tail, 2.0)] {
            parent.spawn((Name::new(name), Mesh3d(mesh.clone()), MeshMaterial3d(mat.clone()), Transform::from_xyz(0.0, 0.0, z)));
        }
        for x in [-1.0f32, 1.0] {
            for z in [-1.0f32, 1.0] {
                parent.spawn((
                    Name::new("rueda"),
                    Wheel::new(WHEEL_R),
                    Mesh3d(self.wheel.clone()),
                    MeshMaterial3d(self.trim.clone()),
                    Transform::from_translation(WHEEL_AT * Vec3::new(x, 1.0, z)),
                ));
            }
        }
    }

    /// Altura del techo de un modelo, para el puente de luces.
    pub fn roof_y(model: CarModel) -> f32 {
        model.lines().2
    }
}

/// Las ruedas ruedan lo que avanza el coche.
pub fn spin_wheels(mut wheels: Query<(&mut Wheel, &mut Transform, &ChildOf)>, cars: Query<&GlobalTransform>) {
    for (mut w, mut t, parent) in &mut wheels {
        let Ok(car) = cars.get(parent.parent()) else { continue };
        let now = car.translation();
        if let Some(before) = w.before {
            let ahead = (now - before).dot(car.forward().as_vec3());
            if ahead.abs() < 1e-4 {
                continue;
            }
            if ahead.abs() < 5.0 {
                t.rotation = (Quat::from_rotation_x(-ahead / w.radius) * t.rotation).normalize();
            }
        }
        w.before = Some(now);
    }
}

/// De aquí cuelgan las piezas de un patinete. Está en el suelo, y se inclina hacia dentro en las curvas.
#[derive(Component, Debug, Default)]
pub struct Leaning {
    before: Option<(Vec3, f32)>,
    angle: f32,
}

/// Lo que queda [`Leaning`] por debajo del origen de las piezas (m).
pub const LEAN_PIVOT_M: f32 = 0.75;

/// Lo más que se inclina (rad).
const MOST_LEAN: f32 = 0.42;

pub fn lean(time: Res<Time>, mut tilted: Query<(&mut Leaning, &mut Transform, &ChildOf)>, cars: Query<&GlobalTransform>) {
    let dt = time.delta_secs();
    if dt <= 0.0 {
        return;
    }
    for (mut l, mut t, parent) in &mut tilted {
        let Ok(car) = cars.get(parent.parent()) else { continue };
        let fwd = car.forward().as_vec3();
        let (at, yaw) = (car.translation(), (-fwd.x).atan2(-fwd.z));
        let mut want = 0.0;
        if let Some((old, old_yaw)) = l.before {
            let (speed, turn) = ((at - old).dot(fwd) / dt, ((yaw - old_yaw + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI) / dt);
            // Más es un salto de sitio.
            if speed.abs() < 40.0 {
                want = (speed * turn / 9.81).atan().clamp(-MOST_LEAN, MOST_LEAN);
            }
        }
        l.before = Some((at, yaw));
        l.angle += (want - l.angle) * (1.0 - (-6.0 * dt).exp());
        t.rotation = Quat::from_rotation_z(l.angle);
    }
}

/// Valor de una línea quebrada en `z`.
fn at(line: &[(f32, f32)], z: f32) -> f32 {
    let i = line.partition_point(|p| p.0 <= z).clamp(1, line.len() - 1);
    let (a, b) = (line[i - 1], line[i]);
    a.1 + (b.1 - a.1) * ((z - a.0) / (b.0 - a.0)).clamp(0.0, 1.0)
}

struct Hull {
    top: Vec<(f32, f32)>,
}

impl Hull {
    fn new(model: CarModel) -> Self {
        let (hood, cab, _) = model.lines();
        let belt = hood + 0.03;
        Self {
            top: vec![
                (-2.25, -0.24), (-2.21, -0.15), (-2.10, -0.07), (-1.85, -0.005), (-1.4, hood - 0.045), (cab[0], hood),
                (cab[0] + 0.4, belt), (cab[3].min(2.0), belt), (2.13, belt - 0.05), (2.21, belt - 0.16), (2.25, belt - 0.28),
            ],
        }
    }
    fn half_width(z: f32) -> f32 {
        at(&[(-2.25, 0.64), (-2.21, 0.74), (-2.10, 0.82), (-1.9, 0.865), (-1.45, 0.893), (0.0, 0.90), (1.45, 0.893), (1.95, 0.865), (2.13, 0.82), (2.21, 0.76), (2.25, 0.68)], z)
    }
    fn bottom(z: f32) -> f32 {
        let d = z.abs() - WHEEL_AT.z;
        if d.abs() < ARCH_R { WHEEL_AT.y + (ARCH_R * ARCH_R - d * d).sqrt() } else { at(&[(-2.25, -0.47), (-2.0, -0.55), (2.0, -0.55), (2.25, -0.45)], z) }
    }
    /// Medio contorno en `z`, del centro del techo al bajo.
    fn ring(&self, z: f32) -> [Vec2; 8] {
        let (w, top, low) = (Self::half_width(z), at(&self.top, z), Self::bottom(z));
        let hip = (top - 0.13).min(-0.13);
        [(0.0, top + 0.03), (0.5 * w, top + 0.024), (w - 0.18, top), (w - 0.07, top - 0.03), (w - 0.018, top - 0.09), (w, hip), (w - 0.02, (hip - 0.08).min(-0.33)), (w - 0.04, low)]
            // Lo que se come el paso de rueda se pega a su borde.
            .map(|(x, y): (f32, f32)| if y < low { Vec2::new(w - 0.02, low) } else { Vec2::new(x, y) })
    }
    fn stations(&self) -> Vec<f32> {
        let mut z: Vec<f32> = self.top.iter().map(|p| p.0).collect();
        z.extend((0..=22).map(|i| -2.2 + i as f32 * 0.2));
        for c in [-WHEEL_AT.z, WHEEL_AT.z] {
            z.extend((0..=14).map(|i| c - ARCH_R * (i as f32 / 14.0 * std::f32::consts::PI).cos()));
            z.extend([c - ARCH_R - 0.002, c + ARCH_R + 0.002]);
        }
        z.sort_by(f32::total_cmp);
        z.dedup_by(|a, b| (*a - *b).abs() < 0.001);
        z
    }
}

/// Superficie suave a partir de filas de puntos.
fn loft(s: &mut Shape, rows: &[Vec<Vec3>], color: [f32; 3], flip: bool) {
    let (n, m) = (rows.len(), rows[0].len());
    let mut nor = vec![vec![Vec3::ZERO; m]; n];
    for i in 0..n - 1 {
        for j in 0..m - 1 {
            let c = (rows[i + 1][j + 1] - rows[i][j]).cross(rows[i + 1][j] - rows[i][j + 1]) * if flip { -1.0 } else { 1.0 };
            for (a, b) in [(i, j), (i + 1, j), (i, j + 1), (i + 1, j + 1)] {
                nor[a][b] += c;
            }
        }
    }
    let base = s.pos.len() as u32;
    for (row, nrow) in rows.iter().zip(&nor) {
        for (p, v) in row.iter().zip(nrow) {
            s.vertex(*p, v.normalize_or(Vec3::Y), Vec2::new(p.z, p.x + p.y), color);
        }
    }
    let m = m as u32;
    for i in 0..n as u32 - 1 {
        for j in 0..m - 1 {
            let (a, b, c, d) = (base + i * m + j, base + i * m + j + 1, base + (i + 1) * m + j + 1, base + (i + 1) * m + j);
            s.idx.extend(if flip { [a, c, b, a, d, c] } else { [a, b, c, a, c, d] });
        }
    }
}

fn build(model: CarModel, meshes: &mut Assets<Mesh>) -> ModelMeshes {
    let hull = Hull::new(model);
    let (_, cab, roof) = model.lines();
    let black = linear(0.05, 0.05, 0.055);
    let rubber = linear(0.10, 0.10, 0.11);

    // Carrocería: las dos mitades del contorno, tapas y bajos.
    let mut body = Shape::default();
    let stations = hull.stations();
    let rings: Vec<[Vec2; 8]> = stations.iter().map(|z| hull.ring(*z)).collect();
    let full: Vec<Vec<Vec3>> = stations
        .iter()
        .zip(&rings)
        .map(|(z, r)| r.iter().rev().map(|p| Vec3::new(-p.x, p.y, *z)).chain(r.iter().skip(1).map(|p| Vec3::new(p.x, p.y, *z))).collect())
        .collect();
    loft(&mut body, &full, [1.0; 3], true);
    for (row, n) in [(&full[0], Vec3::NEG_Z), (&full[full.len() - 1], Vec3::Z)] {
        let c = row.iter().sum::<Vec3>() / row.len() as f32;
        let base = body.vertex(c, n, Vec2::ZERO, [1.0; 3]);
        for p in row {
            body.vertex(*p, n, Vec2::ZERO, [1.0; 3]);
        }
        for i in 1..row.len() as u32 {
            body.idx.extend(if n.z > 0.0 { [base, base + i + 1, base + i] } else { [base, base + i, base + i + 1] });
        }
    }
    let mut trim = Shape::default();
    let under: Vec<Vec<Vec3>> = full.iter().map(|r| vec![r[0], Vec3::new(-0.60, r[0].y, r[0].z), Vec3::new(0.60, r[0].y, r[0].z), r[r.len() - 1]]).collect();
    loft(&mut trim, &under, linear(0.02, 0.02, 0.02), false);

    // Juntas de puertas, taloneras, manillas y retrovisores.
    let door = [cab[0] + 0.42, (cab[1] + cab[2]) / 2.0 - 0.08, cab[2].min(1.02)];
    for side in [-1.0f32, 1.0] {
        let on = |z: f32, j: usize| {
            let p = hull.ring(z)[j];
            Vec3::new((p.x + 0.003) * side, p.y, z)
        };
        for z in door {
            for j in 3..7 {
                let q = [on(z - 0.006, j), on(z + 0.006, j), on(z + 0.006, j + 1), on(z - 0.006, j + 1)];
                trim.quad(if side > 0.0 { [q[0], q[1], q[2], q[3]].map(|p| p) } else { [q[1], q[0], q[3], q[2]] }, None, black);
            }
        }
        for z in [door[1] - 0.16, door[2] - 0.14] {
            trim.block(Transform::from_xyz(0.895 * side, -0.02, z), Vec3::new(0.035, 0.028, 0.15), linear(0.55, 0.56, 0.58));
        }
        trim.block(Transform::from_xyz(0.872 * side, -0.52, 0.0), Vec3::new(0.05, 0.10, 2.05), rubber);
        let belt = at(&hull.top, cab[0] + 0.3);
        trim.block(Transform::from_xyz(0.90 * side, belt + 0.09, cab[0] + 0.40).with_rotation(Quat::from_rotation_y(0.2 * side)), Vec3::new(0.19, 0.13, 0.09), black);
    }
    trim.block(Transform::from_xyz(0.0, -0.44, 2.20), Vec3::new(1.42, 0.18, 0.13), rubber);
    trim.block(Transform::from_xyz(0.0, -0.24, 2.262), Vec3::new(0.52, 0.115, 0.02), linear(0.92, 0.92, 0.90));

    // Frente: parrilla, toma de aire y matrícula, colgados de z = −2.
    let mut front = Shape::default();
    front.block(Transform::from_xyz(0.0, -0.285, -0.250), Vec3::new(0.92, 0.12, 0.03), black);
    for k in 0..3 {
        front.block(Transform::from_xyz(0.0, -0.250 - 0.035 * k as f32, -0.268), Vec3::new(0.88, 0.009, 0.012), linear(0.62, 0.63, 0.65));
    }
    front.block(Transform::from_xyz(0.0, -0.46, -0.205), Vec3::new(1.40, 0.15, 0.13), rubber);
    front.block(Transform::from_xyz(0.0, -0.415, -0.276), Vec3::new(0.52, 0.115, 0.02), linear(0.92, 0.92, 0.90));
    let (mut head, mut tail) = (Shape::default(), Shape::default());
    let rear = at(&hull.top, 2.13);
    for x in [-1.0f32, 1.0] {
        let yaw = Quat::from_rotation_y(-0.42 * x);
        front.block(Transform::from_xyz(0.625 * x, -0.180, -0.150).with_rotation(yaw), Vec3::new(0.36, 0.135, 0.13), black);
        head.block(Transform::from_xyz(0.635 * x, -0.180, -0.162).with_rotation(yaw), Vec3::new(0.29, 0.080, 0.13), [1.0; 3]);
        tail.block(Transform::from_xyz(0.665 * x, rear - 0.11, 0.150).with_rotation(Quat::from_rotation_y(0.40 * x)), Vec3::new(0.30, 0.13, 0.13), [1.0; 3]);
    }

    // Cabina: cristales entre montantes y techo abombado.
    let (mut cabin, mut glass) = (Shape::default(), Shape::default());
    let low = |z: f32| at(&hull.top, z) - 0.015 - CABIN_Y;
    let high = roof - 0.05 - CABIN_Y;
    let (wb, wt) = (0.80, 0.62);
    // Cada cara va de la base al techo; `cuts` alterna montante y cristal.
    let mut face = |a: Vec3, b: Vec3, c: Vec3, d: Vec3, cuts: &[(f32, f32, bool)]| {
        for &(u, v, clear) in cuts {
            let part = |k: f32, up: f32| a.lerp(b, k).lerp(d.lerp(c, k), up);
            if clear {
                glass.quad([part(u, 0.04), part(v, 0.04), part(v, 0.95), part(u, 0.95)], None, [1.0; 3]);
                cabin.quad([part(u, 0.0), part(v, 0.0), part(v, 0.04), part(u, 0.04)], None, black);
                cabin.quad([part(u, 0.95), part(v, 0.95), part(v, 1.0), part(u, 1.0)], None, [1.0; 3]);
            } else {
                cabin.quad([part(u, 0.0), part(v, 0.0), part(v, 1.0), part(u, 1.0)], None, [1.0; 3]);
            }
        }
    };
    let corner = |x: f32, k: usize| {
        if k == 0 || k == 3 { Vec3::new(wb * x, low(cab[k]), cab[k]) } else { Vec3::new(wt * x, high, cab[k]) }
    };
    let side = [(0.0, 0.075, false), (0.075, 0.47, true), (0.47, 0.51, false), (0.51, 0.86, true), (0.86, 1.0, false)];
    let back: Vec<_> = side.iter().rev().map(|(u, v, g)| (1.0 - v, 1.0 - u, *g)).collect();
    face(corner(-1.0, 0), corner(-1.0, 3), corner(-1.0, 2), corner(-1.0, 1), &side);
    face(corner(1.0, 3), corner(1.0, 0), corner(1.0, 1), corner(1.0, 2), &back);
    let shield = [(0.0, 0.045, false), (0.045, 0.955, true), (0.955, 1.0, false)];
    face(corner(1.0, 0), corner(-1.0, 0), corner(-1.0, 1), corner(1.0, 1), &shield);
    face(corner(-1.0, 3), corner(1.0, 3), corner(1.0, 2), corner(-1.0, 2), &shield);
    let rows: Vec<Vec<Vec3>> = [(cab[1] - 0.035, -0.012), (cab[1] + 0.05, 0.022), (cab[1] + 0.35, 0.042), ((cab[1] + cab[2]) / 2.0, 0.05), (cab[2] - 0.35, 0.042), (cab[2] - 0.05, 0.022), (cab[2] + 0.035, -0.012)]
        .into_iter()
        .map(|(z, up)| {
            [(-0.645, -0.012), (-0.60, 0.4), (-0.35, 0.85), (0.0, 1.0), (0.35, 0.85), (0.60, 0.4), (0.645, -0.012)]
                .into_iter()
                .map(|(x, k): (f32, f32)| Vec3::new(x, high + if k < 0.0 || up < 0.0 { -0.012 } else { up * k + 0.012 }, z))
                .collect()
        })
        .collect();
    loft(&mut cabin, &rows, [1.0; 3], true);

    // Librea de patrulla: franja de cuadros azules y amarillos y capó azul.
    let mut livery = Shape::default();
    let (blue, yellow) = (linear(0.05, 0.16, 0.52), linear(0.93, 0.82, 0.10));
    for x in [-1.0f32, 1.0] {
        let p = |z: f32, y: f32| {
            let r = hull.ring(z);
            let k = (0..7).find(|k| r[*k].y >= y && r[k + 1].y <= y).unwrap_or(5);
            let t = if r[k].y - r[k + 1].y > 1e-4 { (r[k].y - y) / (r[k].y - r[k + 1].y) } else { 0.0 };
            Vec3::new((r[k].x + (r[k + 1].x - r[k].x) * t + 0.006) * x, y, z)
        };
        for i in 0..16 {
            let (z0, z1) = (-1.92 + i as f32 * 0.24, -1.92 + (i + 1) as f32 * 0.24);
            for (j, (y0, y1)) in [(-0.115, -0.045), (-0.045, 0.025)].into_iter().enumerate() {
                if y1 > at(&hull.top, z0).min(at(&hull.top, z1)) - 0.035 {
                    continue;
                }
                let c = if (i + j) % 2 == 0 { blue } else { yellow };
                let q = [p(z1, y0), p(z0, y0), p(z0, y1), p(z1, y1)];
                livery.quad(if x > 0.0 { q } else { [q[1], q[0], q[3], q[2]] }, None, c);
            }
        }
    }
    let mut add = |s: Shape| meshes.add(s.into_mesh());
    ModelMeshes { body: add(body), cabin: add(cabin), glass: add(glass), trim: add(trim), front: add(front), head: add(head), tail: add(tail), livery: add(livery) }
}

/// Neumático con hombro redondo y llanta de cinco radios, eje en X.
fn wheel() -> Shape {
    let mut s = Shape::default();
    let (tyre, metal, dark) = (linear(0.075, 0.075, 0.08), linear(0.66, 0.67, 0.70), linear(0.06, 0.06, 0.065));
    const N: usize = 28;
    let lathe = |s: &mut Shape, line: &[(f32, f32)], c: [f32; 3]| {
        let rows: Vec<Vec<Vec3>> = (0..=N)
            .map(|i| {
                let a = i as f32 * std::f32::consts::TAU / N as f32;
                line.iter().map(|(r, x)| Vec3::new(*x, r * a.cos(), r * a.sin())).collect()
            })
            .collect();
        loft(s, &rows, c, true);
    };
    lathe(&mut s, &[(0.225, -0.115), (0.30, -0.122), (0.332, -0.095), (WHEEL_R, -0.05), (WHEEL_R, 0.05), (0.332, 0.095), (0.30, 0.122), (0.225, 0.115)], tyre);
    for x in [-1.0f32, 1.0] {
        let mut line = vec![(0.232, 0.116), (0.215, 0.112), (0.200, 0.080)];
        let mut disc = vec![(0.202, 0.060), (0.001, 0.060)];
        if x < 0.0 {
            line.iter_mut().chain(&mut disc).for_each(|p| p.1 = -p.1);
            line.reverse();
            disc.reverse();
        }
        lathe(&mut s, &line, metal);
        lathe(&mut s, &disc, dark);
        for k in 0..5 {
            let turn = Quat::from_rotation_x(k as f32 * std::f32::consts::TAU / 5.0);
            let tf = Transform::from_translation(turn * Vec3::new(0.088 * x, 0.115, 0.0)).with_rotation(turn);
            s.block(tf, Vec3::new(0.022, 0.19, 0.055), metal);
        }
        s.block(Transform::from_xyz(0.092 * x, 0.0, 0.0), Vec3::new(0.03, 0.07, 0.07), metal);
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn surfaces_face_outwards_and_fit_the_collision_box() {
        let mut meshes = Assets::<Mesh>::default();
        for m in [CarModel::Compact, CarModel::Sedan, CarModel::Suv] {
            let car = build(m, &mut meshes);
            let body = meshes.get(&car.body).unwrap();
            let p = body.attribute(Mesh::ATTRIBUTE_POSITION).unwrap().as_float3().unwrap();
            let n = body.attribute(Mesh::ATTRIBUTE_NORMAL).unwrap().as_float3().unwrap();
            let idx: Vec<usize> = body.indices().unwrap().iter().collect();
            for t in idx.chunks_exact(3) {
                let [a, b, c] = [0, 1, 2].map(|k| Vec3::from_array(p[t[k]]));
                let face = (b - a).cross(c - a);
                if face.length() > 1e-5 {
                    let mean: Vec3 = t.iter().map(|k| Vec3::from_array(n[*k])).sum();
                    assert!(face.dot(mean) > 0.0, "{m:?}: triángulo del revés en {a:?}");
                    // Los costados, hacia su lado (los cantos del paso de rueda no cuentan).
                    let dir = face.normalize();
                    assert!(dir.x.abs() < 0.5 || dir.x * (a + b + c).x > 0.0, "{m:?}: mira hacia dentro en {a:?}");
                }
            }
            assert!(p.iter().all(|p| p[0].abs() <= 0.91 && p[2].abs() <= 2.26 && p[1] > -0.75));
        }
    }

    #[test]
    fn wheels_touch_the_ground_and_fit_under_the_arch() {
        assert!((WHEEL_AT.y - WHEEL_R + 0.75).abs() < 0.001);
        assert!(ARCH_R > WHEEL_R + 0.05);
        assert!(Hull::bottom(WHEEL_AT.z) > WHEEL_AT.y + WHEEL_R);
    }
}

#[cfg(test)]
mod lean_tests {
    use super::*;

    #[test]
    fn a_scooter_leans_into_the_bend_and_straightens_up() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, TransformPlugin)).add_systems(Update, lean);
        app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(std::time::Duration::from_secs_f64(1.0 / 60.0)));
        let car = app.world_mut().spawn(Transform::default()).id();
        let node = app.world_mut().spawn((Leaning::default(), Transform::from_xyz(0.0, -LEAN_PIVOT_M, 0.0), ChildOf(car))).id();
        // Un segundo girando a la izquierda a 6 m/s, y otro recto.
        for (turn, sign) in [(1.0f32, 1.0f32), (0.0, 0.0)] {
            for _ in 0..90 {
                let mut t = app.world_mut().get_mut::<Transform>(car).unwrap();
                t.rotate_y(turn / 60.0);
                let step = t.forward() * 0.1;
                t.translation += step;
                app.update();
            }
            let up = app.world().get::<GlobalTransform>(node).unwrap().up().as_vec3();
            let left = app.world().get::<GlobalTransform>(car).unwrap().left().as_vec3();
            let over = up.dot(left);
            assert!(if sign > 0.0 { (0.3..0.65).contains(&over) } else { over.abs() < 0.02 }, "se inclina {over}");
            assert_eq!(app.world().get::<Transform>(node).unwrap().translation, Vec3::NEG_Y * LEAN_PIVOT_M);
        }
    }
}
