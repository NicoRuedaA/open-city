//! Pabellones: naves de una planta hechas por piezas.
//!
//! Cada pilar, dintel, luna, toldo y tramo de cubierta es un objeto rompible
//! que sabe en cuáles se apoya ([`RestsOn`]): al romper los pilares cae el
//! tejado de encima, y dentro hay un local sencillo.

use super::furniture::terrace;
use super::monument::rand01;
use super::{shopfront, Builder};
use crate::breakable::{PropKind, RestsOn};
use bevy::prelude::*;
use std::f32::consts::FRAC_PI_2;

const WALL_M: f32 = 0.3;
/// Inclinación de las cubiertas.
const PITCH: f32 = 0.42;
/// Colores de los trozos.
const STONE: [f32; 3] = [0.66, 0.55, 0.40];
const TILE: [f32; 3] = [0.43, 0.25, 0.19];

/// Caja suelta de una pieza: material, centro (mundo), tamaño y giro.
type Part = (Handle<StandardMaterial>, Vec3, Vec3, Quat);

fn color(b: &mut Builder, e: Entity, c: [f32; 3]) {
    b.commands.entity(e).entry::<crate::breakable::Breakable>().and_modify(move |mut p| p.color = c);
}

impl Builder<'_, '_, '_> {
    /// Cajas fundidas en una malla por material. Las piezas iguales comparten malla.
    fn assembly(&mut self, base: Vec3, parts: &[Part]) {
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
            b.assembly(at, &extra);
            b.collider_rot(at, bx, rot);
        });
        color(self, e, STONE);
        e
    }

    /// Tramo de faldón: `size` es (ancho según la pendiente, largo).
    fn roof_slab(&mut self, at: Vec3, size: Vec2, tilt: f32, thick: f32, mut extra: Vec<Part>) -> Entity {
        let rot = Quat::from_rotation_z(tilt);
        extra.push((self.pal.teja_tex.clone(), at, Vec3::new(size.x, thick, size.y), rot));
        let e = self.prop(PropKind::Roof, at, size.y.min(4.0), |b| {
            b.assembly(at, &extra);
            // El lado fino en Z, como los muros: así se parte en trozos planos.
            b.collider_rot(at, size.extend(thick), rot * Quat::from_rotation_x(FRAC_PI_2));
        });
        color(self, e, TILE);
        e
    }

    /// Hastial: triángulo de muro sobre la línea `y`, de medio ancho `half`.
    fn gable(&mut self, at: Vec3, half: f32, height: f32) {
        let mesh = Self::prism_mesh(&[(-half, 0.0), (half, 0.0), (0.0, height)], WALL_M / 2.0, WALL_M);
        let stone = self.pal.piedra.clone();
        self.piece(mesh, &stone, Transform::from_translation(at).with_rotation(Quat::from_rotation_x(-FRAC_PI_2)));
    }

    /// Luna con su marco; se rompe en cristales.
    fn pane(&mut self, foot: Vec3, size: Vec2, yaw: f32, door: f32) -> Entity {
        let at = foot + Vec3::Y * size.y / 2.0;
        self.prop(PropKind::Glass, at, size.y, |b| {
            shopfront(b, foot, size.x, size.y, yaw, door);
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
            b.assembly(foot, &parts);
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
            b.assembly(foot, &parts);
            b.collider_rot(foot + Vec3::Y * 0.5, Vec3::new(width, 1.0, 0.65), rot);
        });
    }
}

/// Pabellón de 11 × 19 m con el frente al sur (z 149,5). `kind`: 0 café,
/// 1 horno, 2 librería.
pub(super) fn pavilion(b: &mut Builder, x: f32, kind: usize) {
    const Z0: f32 = 130.5;
    const Z1: f32 = 149.5;
    const H: f32 = 3.9;
    let wood = b.pal.wood.clone();
    let white = b.pal.white.clone();
    b.slab(x - 5.4, Z0 + 0.1, x + 5.4, Z1 - 0.1, 0.05, 0.05, &b.pal.baldosa.clone());

    // Costados: cuatro pilares y tres ventanas con antepecho y dintel.
    let mut piers = [[Entity::PLACEHOLDER; 4]; 2];
    for (s, side) in [-1.0f32, 1.0].into_iter().enumerate() {
        let (px, yaw) = (x + side * (5.5 - WALL_M / 2.0), side * FRAC_PI_2);
        for (i, (pz, w)) in [(131.525, 2.05), (137.0, 3.1), (143.0, 3.1), (148.475, 2.05)].into_iter().enumerate() {
            piers[s][i] = b.masonry(Vec3::new(px, H / 2.0, pz), Vec2::new(w, H), yaw, vec![]);
        }
        for i in 0..3 {
            let wz = 134.0 + 6.0 * i as f32;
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
            let at = Vec3::new(x + (i as f32 - 1.0) * 3.47, H / 2.0, Z0 + WALL_M / 2.0);
            let door = |z: f32| (wood.clone(), at.with_y(1.05) + Vec3::Z * z, Vec3::new(1.0, 2.1, 0.06), Quat::IDENTITY);
            b.masonry(at, Vec2::new(3.47, H), std::f32::consts::PI, if i == 1 { vec![door(0.16), door(-0.16)] } else { vec![] })
        })
        .collect();
    let gable = |b: &mut Builder, at: Vec3, w: f32, h: f32, f: &mut dyn FnMut(&mut Builder)| {
        let stone = b.pal.piedra.clone();
        let e = b.prop(PropKind::Facade, at, 2.0, |b| {
            if h > 0.0 {
                let lintel = at - Vec3::Y * (h / 2.0);
                b.assembly(at, &[(stone, lintel, Vec3::new(w, h, WALL_M), Quat::IDENTITY)]);
                b.collider(lintel, Vec3::new(w, h, WALL_M));
            }
            b.gable(at, 5.3, 2.36);
            b.collider(at + Vec3::Y * 0.7, Vec3::new(5.6, 1.4, WALL_M));
            f(b);
        });
        color(b, e, STONE);
        e
    };
    let e = gable(b, Vec3::new(x, H, Z0 + WALL_M / 2.0), 0.0, 0.0, &mut |_| ());
    b.rests(e, RestsOn::half(back.iter().map(|e| (*e, 1.0)).collect()));

    // Frente: dos pilares, tres lunas y el frontón con el rótulo.
    let zf = Z1 - WALL_M / 2.0;
    let corners = [-1.0f32, 1.0].map(|s| b.masonry(Vec3::new(x + s * 4.4, H / 2.0, zf), Vec2::new(1.6, H), 0.0, vec![]));
    for (dx, w, door) in [(-2.25f32, 2.7, 0.0), (0.0, 1.8, 1.8), (2.25, 2.7, 0.0)] {
        b.pane(Vec3::new(x + dx, 0.0, zf), Vec2::new(w, 2.9), 0.0, door);
    }
    let sign = [&b.pal.rotulo_cafe, &b.pal.rotulo_forn, &b.pal.rotulo_llibreria][kind].clone();
    let front = gable(b, Vec3::new(x, H, zf), 7.2, H - 2.9, &mut |b| {
        b.panel(Vec3::new(x, 3.85, Z1 + 0.02), 6.4, 1.05, Quat::IDENTITY, &sign);
    });
    b.rests(front, RestsOn::all(corners.iter().map(|e| (*e, 1.0)).collect()));
    let cloth = if kind == 1 { b.pal.awning_green.clone() } else { b.pal.awning_red.clone() };
    let awning = b.awning(Vec3::new(x, 3.15, 150.45), Vec3::new(8.6, 0.06, 2.0), Quat::from_rotation_x(0.32), &cloth);
    b.rests(awning, RestsOn::all(vec![(front, 1.0)]));

    // Cubierta: tres tramos por faldón, con sus tirantes de madera.
    let mut slabs = [[Entity::PLACEHOLDER; 3]; 2];
    for i in 0..3 {
        let (z, len) = [(133.4, 7.2), (140.0, 6.0), (146.6, 7.2)][i];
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
        b.shelf(Vec3::new(x - 3.6 + i as f32 * 1.7 + if i > 1 { 1.9 } else { 0.0 }, 0.05, Z0 + 0.5), 1.6, 0.0, 31 * kind as u32 + i);
    }
    b.counter(Vec3::new(x - 2.4, 0.05, 133.2), 3.6, 0.0);
    if kind == 2 {
        for (i, (dx, z)) in [(-1.9f32, 137.4), (1.9, 137.4), (-1.9, 141.0), (1.9, 141.0), (-1.9, 144.6)].into_iter().enumerate() {
            b.shelf(Vec3::new(x + dx, 0.05, z), 2.4, if i % 2 == 0 { 0.0 } else { std::f32::consts::PI }, 7 + i as u32);
        }
    } else {
        for (dx, z) in [(-3.2f32, 138.0), (0.4, 139.0), (3.4, 137.0), (-2.6, 143.6), (2.6, 144.2)] {
            terrace(b, x + dx, z, dx, false);
        }
    }
}
