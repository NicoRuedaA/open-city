//! Pabellones y estación de Sóller: naves de una planta hechas por piezas.
//!
//! Cada pilar, dintel, luna, toldo y tramo de cubierta es un objeto rompible
//! que sabe en cuáles se apoya ([`RestsOn`]): al romper los pilares cae el
//! tejado de encima, y dentro hay un local sencillo.

use city_proto::city::Shop;
use super::furniture::terrace;
use super::monument::rand01;
use super::{shopfront, Builder, MASONRY as STONE};
use crate::breakable::{PropKind, RestsOn};
use bevy::camera::visibility::VisibilityRange;
use bevy::prelude::*;
use std::f32::consts::FRAC_PI_2;

const WALL_M: f32 = 0.3;
/// Desde dónde se ven los muebles de dentro (m).
const INSIDE_M: f32 = 60.0;
/// Inclinación de las cubiertas.
const PITCH: f32 = 0.42;
/// Colores de los trozos.
const TILE: [f32; 3] = [0.58, 0.41, 0.30];

/// Caja suelta de una pieza: material, centro (mundo), tamaño y giro.
pub(super) type Part = (Handle<StandardMaterial>, Vec3, Vec3, Quat);

/// Giro de un faldón con la pendiente `tilt`. El eje X sube siempre por el
/// tejado: así las tejas solapan hacia abajo en las dos aguas.
pub(super) fn uphill(tilt: f32) -> Quat {
    if tilt < 0.0 { Quat::from_rotation_y(std::f32::consts::PI) * Quat::from_rotation_z(-tilt) } else { Quat::from_rotation_z(tilt) }
}

fn color(b: &mut Builder, e: Entity, c: [f32; 3]) {
    b.commands.entity(e).entry::<crate::breakable::Breakable>().and_modify(move |mut p| p.color = c);
}

impl Builder<'_, '_, '_> {
    /// Cajas fundidas en una malla por material. Las piezas iguales comparten malla.
    /// Con `range`, no se dibujan más allá de esos metros.
    pub(super) fn assembly(&mut self, base: Vec3, parts: &[Part], range: Option<f32>) {
        let mut done: Vec<AssetId<StandardMaterial>> = Vec::new();
        for (m, ..) in parts {
            if done.contains(&m.id()) {
                continue;
            }
            done.push(m.id());
            let same: Vec<&Part> = parts.iter().filter(|p| p.0.id() == m.id()).collect();
            let key = same.iter().fold("nave".to_string(), |k, p| k + &format!("{:.2?}{:.2?}{:.2?}", (p.1 - base).to_array(), p.2.to_array(), p.3.to_array()));
            let mesh = match self.shared_meshes.get(&key) {
                Some(h) => h.clone(),
                None => {
                    let mut all: Option<Mesh> = None;
                    for (_, c, size, rot) in same {
                        let one = Self::box_mesh(*size).transformed_by(Transform::from_translation(*c - base).with_rotation(*rot));
                        match &mut all {
                            Some(a) => a.merge(&one).expect("mismos atributos"),
                            none => *none = Some(one),
                        }
                    }
                    let h = self.meshes.add(all.expect("al menos una caja"));
                    self.shared_meshes.insert(key, h.clone());
                    h
                }
            };
            let tf = Transform::from_translation(base);
            let e = self.commands.spawn((super::PlazaPiece, Mesh3d(mesh), MeshMaterial3d(m.clone()), tf)).id();
            if let Some(m) = range {
                self.commands.entity(e).insert(VisibilityRange { start_margin: 0.0..0.0, end_margin: m..m + 5.0, use_aabb: false });
            }
            self.adopt(e, tf);
        }
    }

    /// Paño de muro de `size` (ancho, alto) con el centro en `at`; su cara
    /// mira hacia `yaw`.
    fn masonry(&mut self, at: Vec3, size: Vec2, yaw: f32, mut extra: Vec<Part>) -> Entity {
        let rot = Quat::from_rotation_y(yaw);
        let bx = size.extend(WALL_M);
        extra.push((self.pal.piedra.clone(), at, bx, rot));
        let e = self.prop(PropKind::Facade, at, size.y, |b| {
            b.assembly(at, &extra, None);
            b.collider_rot(at, bx, rot);
        });
        color(self, e, STONE);
        e
    }

    /// Tramo de faldón: `size` es (ancho según la pendiente, largo).
    fn roof_slab(&mut self, at: Vec3, size: Vec2, tilt: f32, thick: f32, mut extra: Vec<Part>) -> Entity {
        let rot = uphill(tilt);
        extra.push((self.pal.teja_tex.clone(), at, Vec3::new(size.x, thick, size.y), rot));
        // Tablazón vista desde abajo.
        extra.push((self.pal.tablas.clone(), at - rot * Vec3::Y * (thick / 2.0 + 0.012), Vec3::new(size.x - 0.04, 0.03, size.y), rot));
        let e = self.prop(PropKind::Roof, at, size.y.min(4.0), |b| {
            b.assembly(at, &extra, None);
            // El lado fino en Z, como los muros: así se parte en trozos planos.
            b.collider_rot(at, size.extend(thick), rot * Quat::from_rotation_x(FRAC_PI_2));
        });
        color(self, e, TILE);
        e
    }

    /// Hastial: triángulo de muro sobre la línea `y`, de medio ancho `half`.
    fn gable(&mut self, at: Vec3, half: f32, height: f32) {
        let mesh = Self::prism_mesh(&[(-half, 0.0), (half, 0.0), (0.0, height)], WALL_M / 2.0, WALL_M).with_generated_tangents().expect("malla con normales y UV");
        let stone = self.pal.piedra.clone();
        self.piece(mesh, &stone, Transform::from_translation(at).with_rotation(Quat::from_rotation_x(-FRAC_PI_2)));
    }

    /// Luna con su marco; se rompe en cristales.
    fn pane(&mut self, foot: Vec3, size: Vec2, yaw: f32, door: f32) -> Entity {
        let at = foot + Vec3::Y * size.y / 2.0;
        self.prop(PropKind::Glass, at, size.y, |b| {
            shopfront(b, foot, size.x, size.y, yaw, door, None);
            b.collider_rot(at, size.extend(0.12), Quat::from_rotation_y(yaw));
        })
    }

    fn rests(&mut self, e: Entity, on: RestsOn) {
        self.commands.entity(e).insert(on);
    }

    /// Estantería con género contra una pared. `yaw` es hacia dónde mira.
    fn shelf(&mut self, foot: Vec3, width: f32, yaw: f32, seed: u32) {
        let rot = Quat::from_rotation_y(yaw);
        let mats = self.room_materials();
        let (h, d) = (2.1, 0.34);
        let mut parts: Vec<Part> = Vec::new();
        let mut put = |m: usize, c: Vec3, s: Vec3| parts.push((mats[m].clone(), foot + rot * c, s, rot));
        for s in [-1.0f32, 1.0] {
            put(5, Vec3::new(s * (width / 2.0 - 0.02), h / 2.0, 0.0), Vec3::new(0.04, h, d));
        }
        put(5, Vec3::new(0.0, h / 2.0, -d / 2.0 + 0.01), Vec3::new(width, h, 0.02));
        for k in 0..5 {
            let y = 0.08 + k as f32 * 0.48;
            put(5, Vec3::new(0.0, y, 0.0), Vec3::new(width, 0.03, d));
            let mut x = -width / 2.0 + 0.08;
            let mut i = 0;
            while k < 4 && x < width / 2.0 - 0.2 {
                let r = |j: u32| rand01(seed * 53 + k * 17 + i * 5 + j);
                let (w, tall) = (0.10 + 0.16 * r(0), 0.18 + 0.16 * r(1));
                let m = [1usize, 2, 3, 4, 6][(r(2) * 5.0) as usize % 5];
                put(m, Vec3::new(x + w / 2.0, y + 0.015 + tall / 2.0, 0.02), Vec3::new(w * 0.94, tall, d * 0.7));
                x += w + if r(3) < 0.2 { 0.14 } else { 0.0 };
                i += 1;
            }
        }
        self.prop(PropKind::Furniture, foot, h, |b| {
            b.assembly(foot, &parts, Some(INSIDE_M));
            b.collider_rot(foot + Vec3::Y * h / 2.0, Vec3::new(width, h, d), rot);
        });
    }

    fn counter(&mut self, foot: Vec3, width: f32, yaw: f32) {
        let rot = Quat::from_rotation_y(yaw);
        let mats = self.room_materials();
        let glass = self.pal.glass_shop.clone();
        let parts = [
            (mats[5].clone(), foot + Vec3::Y * 0.48, Vec3::new(width, 0.96, 0.6), rot),
            (mats[1].clone(), foot + Vec3::Y * 0.99, Vec3::new(width + 0.1, 0.06, 0.7), rot),
            (glass, foot + rot * Vec3::new(width * 0.2, 1.2, 0.0), Vec3::new(width * 0.45, 0.36, 0.45), rot),
            (mats[7].clone(), foot + rot * Vec3::new(-width * 0.3, 1.14, 0.0), Vec3::new(0.34, 0.24, 0.36), rot),
        ];
        self.prop(PropKind::Furniture, foot, 1.0, |b| {
            b.assembly(foot, &parts, Some(INSIDE_M));
            b.collider_rot(foot + Vec3::Y * 0.5, Vec3::new(width, 1.0, 0.65), rot);
        });
    }
}

/// Pabellón de 11 × 19 m con el frente al sur, en `z1`.
pub(super) fn pavilion(b: &mut Builder, x: f32, z1: f32, shop: Shop) {
    let kind = shop as usize;
    let z0 = z1 - 19.0;
    const H: f32 = 3.9;
    let wood = b.pal.wood.clone();
    let white = b.pal.white.clone();
    b.slab(x - 5.4, z0 + 0.1, x + 5.4, z1 - 0.1, 0.05, 0.05, &b.pal.baldosa.clone());

    // Costados: cuatro pilares y tres ventanas con antepecho y dintel.
    let mut piers = [[Entity::PLACEHOLDER; 4]; 2];
    for (s, side) in [-1.0f32, 1.0].into_iter().enumerate() {
        let (px, yaw) = (x + side * (5.5 - WALL_M / 2.0), side * FRAC_PI_2);
        for (i, (pz, w)) in [(z0 + 1.025, 2.05), (z0 + 6.5, 3.1), (z0 + 12.5, 3.1), (z0 + 17.975, 2.05)].into_iter().enumerate() {
            piers[s][i] = b.masonry(Vec3::new(px, H / 2.0, pz), Vec2::new(w, H), yaw, vec![]);
        }
        for i in 0..3 {
            let wz = z0 + 3.5 + 6.0 * i as f32;
            let trim = |y: f32, h: f32| (white.clone(), Vec3::new(px + side * 0.16, y, wz), Vec3::new(3.1, h, 0.08), Quat::from_rotation_y(yaw));
            b.masonry(Vec3::new(px, 0.3, wz), Vec2::new(2.9, 0.6), yaw, vec![trim(0.56, 0.12)]);
            b.pane(Vec3::new(px, 0.6, wz), Vec2::new(2.9, 2.6), yaw, 0.0);
            let lintel = b.masonry(Vec3::new(px, (3.2 + H) / 2.0, wz), Vec2::new(2.9, H - 3.2), yaw, vec![trim(3.24, 0.12)]);
            b.rests(lintel, RestsOn::all(vec![(piers[s][i], 1.0), (piers[s][i + 1], 1.0)]));
        }
    }

    // Fondo: tres paños, el del medio con la puerta de servicio.
    let back: Vec<Entity> = (0..3)
        .map(|i| {
            let at = Vec3::new(x + (i as f32 - 1.0) * 3.47, H / 2.0, z0 + WALL_M / 2.0);
            let door = |z: f32| (wood.clone(), at.with_y(1.05) + Vec3::Z * z, Vec3::new(1.0, 2.1, 0.06), Quat::IDENTITY);
            b.masonry(at, Vec2::new(3.47, H), std::f32::consts::PI, if i == 1 { vec![door(0.16), door(-0.16)] } else { vec![] })
        })
        .collect();
    let gable = |b: &mut Builder, at: Vec3, w: f32, h: f32, f: &mut dyn FnMut(&mut Builder)| {
        let stone = b.pal.piedra.clone();
        let e = b.prop(PropKind::Facade, at, 2.0, |b| {
            if h > 0.0 {
                let lintel = at - Vec3::Y * (h / 2.0);
                b.assembly(at, &[(stone, lintel, Vec3::new(w, h, WALL_M), Quat::IDENTITY)], None);
                b.collider(lintel, Vec3::new(w, h, WALL_M));
            }
            b.gable(at, 5.3, 2.36);
            b.collider(at + Vec3::Y * 0.7, Vec3::new(5.6, 1.4, WALL_M));
            f(b);
        });
        color(b, e, STONE);
        e
    };
    let e = gable(b, Vec3::new(x, H, z0 + WALL_M / 2.0), 0.0, 0.0, &mut |_| ());
    b.rests(e, RestsOn::half(back.iter().map(|e| (*e, 1.0)).collect()));

    // Frente: dos pilares, tres lunas y el frontón con el rótulo.
    let zf = z1 - WALL_M / 2.0;
    let corners = [-1.0f32, 1.0].map(|s| b.masonry(Vec3::new(x + s * 4.4, H / 2.0, zf), Vec2::new(1.6, H), 0.0, vec![]));
    for (dx, w, door) in [(-2.25f32, 2.7, 0.0), (0.0, 1.8, 1.8), (2.25, 2.7, 0.0)] {
        b.pane(Vec3::new(x + dx, 0.0, zf), Vec2::new(w, 2.9), 0.0, door);
    }
    let sign = b.sign(["rotulo_cafe", "rotulo_forn", "rotulo_llibreria"][kind]);
    let front = gable(b, Vec3::new(x, H, zf), 7.2, H - 2.9, &mut |b| {
        b.panel(Vec3::new(x, 3.85, z1 + 0.02), 6.4, 1.05, Quat::IDENTITY, &sign);
    });
    b.rests(front, RestsOn::all(corners.iter().map(|e| (*e, 1.0)).collect()));
    let cloth = if kind == 1 { super::awnings::GREEN } else { super::awnings::RED };
    let awning = b.awning(Vec3::new(x, 3.15, z0 + 19.95), Vec2::new(8.6, 2.0), 0.32, cloth);
    b.rests(awning, RestsOn::all(vec![(front, 1.0)]));

    // Cubierta: tres tramos por faldón, con sus tirantes de madera.
    let mut slabs = [[Entity::PLACEHOLDER; 3]; 2];
    for i in 0..3 {
        let (z, len) = [(z0 + 2.9, 7.2), (z0 + 9.5, 6.0), (z0 + 16.1, 7.2)][i];
        for (s, side) in [-1.0f32, 1.0].into_iter().enumerate() {
            let beams = [-1.6f32, 1.6]
                .iter()
                .flat_map(|dz| {
                    let at = Vec3::new(x + side * 2.6, H - 0.12, z + dz);
                    [(wood.clone(), at, Vec3::new(5.2, 0.2, 0.16), Quat::IDENTITY), (wood.clone(), at + Vec3::new(-side * 2.55, 1.05, 0.0), Vec3::new(0.12, 2.1, 0.12), Quat::IDENTITY)]
                })
                .collect();
            slabs[s][i] = b.roof_slab(Vec3::new(x + side * 2.9, 5.15, z), Vec2::new(6.8, len), -side * PITCH, 0.26, beams);
        }
        for s in 0..2 {
            let on = vec![(piers[s][i], 1.0), (piers[s][i + 1], 1.0), (slabs[1 - s][i], 1.0)];
            b.rests(slabs[s][i], RestsOn::all(on));
        }
        let cap = b.roof_slab(Vec3::new(x, 6.35, z), Vec2::new(0.7, len), 0.0, 0.3, vec![]);
        b.rests(cap, RestsOn::all(vec![(slabs[0][i], 1.0), (slabs[1][i], 1.0)]));
    }

    // Dentro: mostrador, estanterías al fondo y mesas o más estantes.
    for i in 0..3 {
        b.shelf(Vec3::new(x - 3.6 + i as f32 * 1.7 + if i > 1 { 1.9 } else { 0.0 }, 0.05, z0 + 0.5), 1.6, 0.0, 31 * kind as u32 + i);
    }
    b.counter(Vec3::new(x - 2.4, 0.05, z0 + 2.7), 3.6, 0.0);
    if kind == 2 {
        for (i, (dx, z)) in [(-1.9f32, z0 + 6.9), (1.9, z0 + 6.9), (-1.9, z0 + 10.5), (1.9, z0 + 10.5), (-1.9, z0 + 14.1)].into_iter().enumerate() {
            b.shelf(Vec3::new(x + dx, 0.05, z), 2.4, if i % 2 == 0 { 0.0 } else { std::f32::consts::PI }, 7 + i as u32);
        }
    } else {
        for (dx, z) in [(-3.2f32, z0 + 7.5), (0.4, z0 + 8.5), (3.4, z0 + 6.5), (-2.6, z0 + 13.1), (2.6, z0 + 13.7)] {
            terrace(b, x + dx, z, dx, false);
        }
    }
}

/// Estación de Sóller: nave de 14 × 72 m de este a oeste, con once huecos por
/// lado, y el andén cubierto con sus postes.
pub(super) fn station(b: &mut Builder, x: f32, z: f32, sign: Option<&str>) {
    const H: f32 = 6.4;
    /// Alto de la planta de puertas; encima, el paño con la ventana alta.
    const LOW: f32 = 4.2;
    const BAYS: usize = 11;
    let (white, glass, wood) = (b.pal.white.clone(), b.pal.glass_shop.clone(), b.pal.wood.clone());
    b.slab(x - 6.9, z - 35.9, x + 6.9, z + 35.9, 0.05, 0.05, &b.pal.baldosa.clone());
    let bay = |i: usize| z - 30.0 + 6.0 * i as f32;
    let mut upper = [[Entity::PLACEHOLDER; BAYS]; 2];
    for (s, side) in [-1.0f32, 1.0].into_iter().enumerate() {
        let (px, yaw) = (x + side * (7.0 - WALL_M / 2.0), side * FRAC_PI_2);
        let rot = Quat::from_rotation_y(yaw);
        let out = |d: f32| px + side * d;
        let piers: Vec<Entity> = (0..=BAYS)
            .map(|i| {
                let (pz, w) = match i {
                    0 => (z - 33.7, 4.6),
                    BAYS => (z + 33.7, 4.6),
                    _ => (bay(i) - 3.0, 3.2),
                };
                let plinth = (b.pal.piedra.clone(), Vec3::new(out(0.17), 0.95, pz), Vec3::new(w, 1.9, 0.12), rot);
                b.masonry(Vec3::new(px, LOW / 2.0, pz), Vec2::new(w, LOW), yaw, vec![plinth])
            })
            .collect();
        for i in 0..BAYS {
            let wz = bay(i);
            // Al andén, puertas; a la calle, ventanas con antepecho.
            let sill = if side > 0.0 { 0.0 } else { 1.0 };
            if sill > 0.0 {
                b.masonry(Vec3::new(px, sill / 2.0, wz), Vec2::new(2.8, sill), yaw, vec![]);
            }
            b.pane(Vec3::new(px, sill, wz), Vec2::new(2.8, LOW - sill), yaw, 0.0);
            let (uz, w) = match i {
                0 => (wz - 1.5, 9.0),
                _ if i == BAYS - 1 => (wz + 1.5, 9.0),
                _ => (wz, 6.0),
            };
            let trim = vec![
                (white.clone(), Vec3::new(out(0.17), LOW + 0.06, wz), Vec3::new(3.1, 0.14, 0.1), rot),
                (white.clone(), Vec3::new(out(0.15), 5.3, wz), Vec3::new(2.0, 1.7, 0.06), rot),
                (glass.clone(), Vec3::new(out(0.17), 5.3, wz), Vec3::new(1.8, 1.5, 0.08), rot),
            ];
            upper[s][i] = b.masonry(Vec3::new(px, (LOW + H) / 2.0, uz), Vec2::new(w, H - LOW), yaw, trim);
            b.rests(upper[s][i], RestsOn::all(vec![(piers[i], 1.0), (piers[i + 1], 1.0)]));
        }
    }

    // Testeros con su hastial.
    for (gz, yaw) in [(z - 36.0 + WALL_M / 2.0, std::f32::consts::PI), (z + 36.0 - WALL_M / 2.0, 0.0)] {
        let cols: Vec<(Entity, f32)> =
            (0..4).map(|i| (b.masonry(Vec3::new(x + (i as f32 - 1.5) * 3.35, H / 2.0, gz), Vec2::new(3.35, H), yaw, vec![]), 1.0)).collect();
        let at = Vec3::new(x, H, gz);
        let e = b.prop(PropKind::Facade, at, 3.0, |b| {
            b.gable(at, 6.9, 3.08);
            b.collider(at + Vec3::Y * 0.85, Vec3::new(7.4, 1.7, WALL_M));
        });
        color(b, e, STONE);
        b.rests(e, RestsOn::half(cols));
    }

    // Cubierta: un tramo por hueco y lado, con sus tirantes.
    for i in 0..BAYS {
        let (rz, len) = match i {
            0 => (bay(0) - 2.0, 10.0),
            _ if i == BAYS - 1 => (bay(i) + 2.0, 10.0),
            _ => (bay(i), 6.0),
        };
        let halves = [0usize, 1].map(|s| {
            let side = s as f32 * 2.0 - 1.0;
            let at = Vec3::new(x + side * 3.4, H - 0.15, rz);
            let beams = vec![
                (wood.clone(), at, Vec3::new(6.8, 0.24, 0.2), Quat::IDENTITY),
                (wood.clone(), Vec3::new(x + side * 0.08, H + 1.4, rz), Vec3::new(0.14, 2.9, 0.16), Quat::IDENTITY),
            ];
            let e = b.roof_slab(Vec3::new(x + side * 3.4, 8.15, rz), Vec2::new(8.2, len), -side * PITCH, 0.28, beams);
            b.rests(e, RestsOn::all(vec![(upper[s][i], 1.0)]));
            e
        });
        let cap = b.roof_slab(Vec3::new(x, 9.55, rz), Vec2::new(0.8, len), 0.0, 0.35, vec![]);
        b.rests(cap, RestsOn::all(halves.iter().map(|e| (*e, 1.0)).collect()));
    }

    // Andén: cada tramo de marquesina cuelga de la pared y de un poste.
    let iron = b.pal.iron.clone();
    let sign = sign.map(|s| b.sign(s));
    const POSTS: usize = 12;
    for i in 0..POSTS {
        let pz = z - 34.0 + i as f32 * 6.2;
        let foot = Vec3::new(x + 14.5, 0.5, pz);
        let post = b.prop(PropKind::Post, foot, 4.6, |b| {
            b.cylinder(foot + Vec3::Y * 2.3, 0.11, 4.6, &iron);
            b.collider(foot + Vec3::Y * 2.3, Vec3::new(0.26, 4.6, 0.26));
        });
        let z0 = if i == 0 { z - 39.0 } else { pz - 3.1 };
        let z1 = if i == POSTS - 1 { z + 39.0 } else { pz + 3.1 };
        let at = Vec3::new(x + 11.5, 4.95, (z0 + z1) / 2.0);
        let canopy = b.roof_slab(at, Vec2::new(8.6, z1 - z0), 0.14, 0.18, vec![(wood.clone(), Vec3::new(x + 11.0, 4.72, pz), Vec3::new(7.4, 0.16, 0.14), Quat::from_rotation_z(0.14))]);
        // Trozo de rótulo que lleva este tramo: mide 19 m, centrado en `z`.
        let (a, c) = (z0.max(z - 9.5), z1.min(z + 9.5));
        if let Some(sign) = sign.as_ref().filter(|_| c > a) {
            let u = |v: f32| (z + 9.5 - v) / 19.0;
            let e = b.sign_strip(Vec3::new(x + 15.95, 4.12, (a + c) / 2.0), Vec2::new(c - a, 1.55), FRAC_PI_2, (u(c), u(a)), sign);
            b.commands.entity(e).insert((Transform::from_translation(Vec3::new(x + 15.95, 4.12, (a + c) / 2.0) - at).with_rotation(Quat::from_rotation_y(FRAC_PI_2)), ChildOf(canopy)));
        }
        let near = ((pz - bay(0)) / 6.0).round().clamp(0.0, BAYS as f32 - 1.0) as usize;
        b.rests(canopy, RestsOn::all(vec![(post, 1.0), (upper[1][near], 1.0)]));
    }

    // Dentro: dos tabiques, taquillas, bancos y estantes de equipaje.
    let plaster = b.room_materials()[1].clone();
    for wz in [z - 12.0, z + 12.0] {
        for side in [-1.0f32, 1.0] {
            let at = Vec3::new(x + side * 3.95, 2.1, wz);
            b.prop(PropKind::Panel, at, 4.2, |b| {
                b.assembly(at, &[(plaster.clone(), at, Vec3::new(5.4, 4.2, 0.16), Quat::IDENTITY)], None);
                b.collider(at, Vec3::new(5.4, 4.2, 0.16));
            });
        }
    }
    for (i, dz) in [-30.0f32, -20.0, 18.0, 29.0].into_iter().enumerate() {
        b.counter(Vec3::new(x - 3.0, 0.05, z + dz), 4.0, if dz < 0.0 { 0.0 } else { std::f32::consts::PI });
        b.shelf(Vec3::new(x + 3.0, 0.05, z + dz), 2.0, FRAC_PI_2, 60 + i as u32);
    }
    for i in 0..6 {
        super::bench(b, x + if i % 2 == 0 { -2.4 } else { 2.4 }, z - 8.0 + (i / 2) as f32 * 7.0, if i % 2 == 0 { 90.0 } else { -90.0 });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// En las dos aguas, la textura de la teja sube por la pendiente.
    #[test]
    fn tiles_run_uphill_on_both_sides() {
        for tilt in [0.14f32, 0.5, -0.14, -0.5] {
            let (new, old) = (uphill(tilt), Quat::from_rotation_z(tilt));
            assert!((new * Vec3::X).y > 0.0);
            // El faldón sigue en el mismo plano.
            assert!((new * Vec3::Y).distance(old * Vec3::Y) < 1e-5);
        }
    }

    /// Las tangentes puestas a mano valen lo mismo que las calculadas.
    #[test]
    fn box_tangents_match_the_generated_ones() {
        use bevy::mesh::VertexAttributeValues::Float32x4;
        let mesh = Builder::box_mesh(Vec3::new(3.0, 2.0, 0.5));
        let made = mesh.clone().with_generated_tangents().unwrap();
        let (Some(Float32x4(a)), Some(Float32x4(b))) = (mesh.attribute(Mesh::ATTRIBUTE_TANGENT), made.attribute(Mesh::ATTRIBUTE_TANGENT)) else {
            panic!("sin tangentes")
        };
        for (a, b) in a.iter().zip(b) {
            assert!(Vec4::from_array(*a).distance(Vec4::from_array(*b)) < 1e-3, "{a:?} {b:?}");
        }
    }
}
