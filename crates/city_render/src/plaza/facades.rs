//! Fachadas de los edificios de la plaza que no son una parcela: los bloques
//! de relleno, el edificio curvo y la torre de cristal.
//!
//! Los paños salen del mismo generador que las parcelas
//! ([`city_stream::facade_module`]). En los frentes que dan a la plaza, cada
//! paño es un objeto rompible que se apoya en el de abajo; los demás van
//! fundidos en una sola malla por material.

use super::Builder;
use crate::breakable::{Breakable, FacadeSlot, PropKind};
use crate::facade_materials::{casts_shadow, dressed};
use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::VisibilityRange;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use city_proto::{FacadeStyle, FacadeTone};
use city_stream::{facade_module, FacadeModule, FACADE_PARAPET_H};
use std::collections::HashMap;

/// Del centro del muro a su cara exterior.
const HALF_WALL: f32 = 0.15;
/// Paño más ancho antes de partirlo en dos.
const PANEL_M: f32 = 3.5;

/// Malla, material y si da sombra.
type Pieces = Vec<(Handle<Mesh>, Handle<StandardMaterial>, bool)>;

/// Mallas y materiales ya creados: los paños iguales comparten los suyos.
#[derive(Default)]
pub(super) struct FacadeKit {
    materials: HashMap<String, Handle<StandardMaterial>>,
    panels: HashMap<String, [Pieces; 2]>,
    /// Frentes rompibles ya colocados: número del siguiente.
    fronts: u32,
}

/// Fondo de las habitaciones que asoman al romper un frente.
pub(super) const ROOM_M: f32 = 2.6;

/// Volumen de un edificio (centro, tamaño) sin el hueco de sus habitaciones
/// en el lado `out`.
pub(super) fn hollow(center: Vec3, size: Vec3, out: Vec2) -> (Vec3, Vec3) {
    let out = Vec3::new(out.x, 0.0, out.y);
    (center - out * ROOM_M / 2.0, size - out.abs() * ROOM_M)
}

/// Plantas y acabado de un edificio.
#[derive(Clone, Copy)]
pub(super) struct Look {
    pub style: FacadeStyle,
    pub tone: FacadeTone,
    pub floors: u32,
    pub ground_m: f32,
    pub upper_m: f32,
}

impl Look {
    /// Reparte una altura total en plantas: el bajo de 4 m y las demás de unos 3,2.
    pub(super) fn of_height(style: FacadeStyle, tone: FacadeTone, height: f32) -> Self {
        let uppers = ((height - 4.0) / 3.2).round().max(1.0);
        Self { style, tone, floors: uppers as u32 + 1, ground_m: 4.0, upper_m: (height - 4.0) / uppers }
    }
    fn base(&self, floor: u32) -> f32 {
        if floor == 0 { 0.0 } else { self.ground_m + self.upper_m * (floor - 1) as f32 }
    }
    fn height(&self, floor: u32) -> f32 {
        if floor == 0 { self.ground_m } else { self.upper_m }
    }
}

/// Un frente recto: centro de su base, ancho y hacia dónde mira.
#[derive(Clone, Copy)]
pub(super) struct Front {
    pub mid: Vec2,
    pub width: f32,
    pub out: Vec2,
    /// Remate de cada extremo: 1 en una esquina recta, 0 si el muro acaba ahí.
    pub miter: (f32, f32),
}

impl Front {
    fn rotation(&self) -> Quat {
        Quat::from_rotation_y(self.out.x.atan2(self.out.y))
    }
}

fn panel(look: &Look, width: f32, miter: (f32, f32), seed: u32, floor: u32, index: usize, count: usize) -> FacadeModule {
    let pick = (seed.wrapping_mul(31) ^ (index as u32).wrapping_mul(0x9e37_79b9) ^ floor.wrapping_mul(0x85eb_ca6b)) >> 7;
    FacadeModule {
        style: look.style,
        tone: look.tone,
        width,
        height: look.height(floor),
        floor,
        floors: look.floors,
        index,
        count,
        pick: pick % 8,
        miter,
    }
}

/// Tramos en los que se parte un frente, con su sitio.
fn columns(front: &Front) -> Vec<Front> {
    let count = (front.width / PANEL_M).ceil().max(1.0) as usize;
    let w = front.width / count as f32;
    (0..count)
        .map(|i| {
            let along = front.rotation() * Vec3::X * (front.width / 2.0 - w * (i as f32 + 0.5));
            let miter = (if i == 0 { front.miter.0 } else { 0.0 }, if i + 1 == count { front.miter.1 } else { 0.0 });
            Front { mid: front.mid + along.xz(), width: w, miter, ..*front }
        })
        .collect()
}

fn bevy_mesh(src: &city_stream::FacadeMesh) -> Mesh {
    let mut m = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    m.insert_attribute(Mesh::ATTRIBUTE_POSITION, src.positions.clone());
    m.insert_attribute(Mesh::ATTRIBUTE_NORMAL, src.normals.clone());
    if !src.uvs.is_empty() {
        m.insert_attribute(Mesh::ATTRIBUTE_UV_0, src.uvs.clone());
        m.insert_attribute(Mesh::ATTRIBUTE_TANGENT, src.tangents.clone());
    }
    m.insert_indices(Indices::U32(src.indices.clone()));
    m
}

impl Builder<'_, '_, '_> {
    fn facade_material(&mut self, src: &city_stream::FacadeMesh, color: [f32; 4]) -> Handle<StandardMaterial> {
        let tint = Color::linear_rgb(color[0], color[1], color[2]);
        let key = src.look.map_or_else(|| format!("{color:?}"), |l| l.name.to_string());
        if let Some(h) = self.facades.materials.get(&key) {
            return h.clone();
        }
        let plain = || StandardMaterial { base_color: tint, perceptual_roughness: 0.6, ..default() };
        let mat = src.look.and_then(|l| dressed(self.assets, l.name, tint)).unwrap_or_else(plain);
        let h = self.materials.add(mat);
        if key == crate::glass::NAME {
            crate::glass::Panes::note(self.commands, &h);
        }
        self.facades.materials.insert(key, h.clone());
        h
    }

    fn facade_pieces(&mut self, module: &FacadeModule) -> [Pieces; 2] {
        let key = format!("{module:?}");
        if let Some(p) = self.facades.panels.get(&key) {
            return p.clone();
        }
        let pieces = facade_module(module).map(|parts| {
            parts
                .iter()
                .filter(|(m, _)| !m.indices.is_empty())
                .map(|(m, c)| (self.meshes.add(bevy_mesh(m)), self.facade_material(m, *c), m.look.is_none_or(|l| casts_shadow(l.name))))
                .collect::<Pieces>()
        });
        self.facades.panels.insert(key, pieces.clone());
        pieces
    }

    /// Frente rompible: un objeto por paño, cada uno apoyado en el de abajo.
    pub(super) fn facade(&mut self, look: &Look, front: &Front, seed: u32) {
        let id = self.new_front();
        self.facade_from(look, front, seed, (id, 0));
    }

    /// Frente que continúa otro: `first` es el número de su primer paño.
    /// Devuelve el del siguiente.
    pub(super) fn facade_from(&mut self, look: &Look, front: &Front, seed: u32, (id, first): (u32, usize)) -> usize {
        let columns = columns(front);
        for (i, column) in columns.iter().enumerate() {
            self.facade_segment(look, column, seed, (id, first + i), |_| (i, columns.len()));
            self.rooms(look, column, i == 0, seed + i as u32 * 7);
        }
        first + columns.len()
    }

    pub(super) fn new_front(&mut self) -> u32 {
        self.facades.fronts += 1;
        self.facades.fronts
    }

    /// Caja puesta en `at` cuya textura sigue el sitio que ocupa: las piezas
    /// vecinas casan y no repiten todas la misma esquina del dibujo. `north`:
    /// la cara que se ve mira a −Z, donde la U corre al revés.
    fn laid(size: Vec3, at: Vec3, shift: Vec2, north: bool) -> Mesh {
        let mut mesh = Self::box_mesh(size).transformed_by(Transform::from_translation(at));
        let (lo, hi) = (at - size / 2.0, at + size / 2.0);
        let from = (Vec2::new(if north { -hi.x } else { lo.x }, lo.y) + shift) / 4.0;
        if let Some(bevy::mesh::VertexAttributeValues::Float32x2(uv)) = mesh.attribute_mut(Mesh::ATTRIBUTE_UV_0) {
            for t in uv {
                *t = [t[0] + from.x, t[1] + from.y];
            }
        }
        mesh
    }

    /// Lo que hay detrás de un tramo de fachada: forjados, tabiques y el
    /// fondo de cada habitación, con su puerta y algún mueble.
    pub(super) fn rooms(&mut self, look: &Look, column: &Front, first: bool, seed: u32) {
        let rnd = |k: u32| super::monument::rand01(seed.wrapping_mul(97) + k);
        let (w, rot) = (column.width, column.rotation());
        let base = Vec3::new(column.mid.x, 0.0, column.mid.y);
        let top = look.base(look.floors - 1) + look.height(look.floors - 1);
        // En el eje del frente: +Z la calle; el edificio empieza en `back`.
        let back = -(HALF_WALL + 0.01) - ROOM_M;
        let depth = ROOM_M - 0.02;
        let mid = back + ROOM_M / 2.0;
        let mut parts: Vec<(usize, Vec3, Vec3)> = Vec::new();
        for floor in 0..look.floors {
            let (y, h) = (look.base(floor), look.height(floor));
            let k = floor * 11;
            // 0 hormigón, 1-4 pinturas, 5 madera, 6 tela, 7 hueco oscuro, 11 techo, 12 parqué, 13 baldosa.
            parts.push((0, Vec3::new(0.0, y + h - 0.13, mid), Vec3::new(w, 0.26, depth)));
            parts.push((11, Vec3::new(0.0, y + h - 0.265, mid), Vec3::new(w, 0.03, depth - 0.03)));
            // Suelo de la planta: baldosa abajo y parqué o baldosa arriba.
            let paving = if floor == 0 || rnd(k + 3) < 0.35 { 13 } else { 12 };
            parts.push((paving, Vec3::new(0.0, y + 0.01, mid), Vec3::new(w, 0.03, depth - 0.03)));
            let paint = 1 + (rnd(k) * 4.0) as usize % 4;
            parts.push((paint, Vec3::new(0.0, y + (h - 0.26) / 2.0, back + 0.03), Vec3::new(w, h - 0.26, 0.06)));
            parts.push((paint, Vec3::new(-w / 2.0 + 0.05, y + (h - 0.26) / 2.0, mid), Vec3::new(0.10, h - 0.26, depth)));
            if first {
                parts.push((paint, Vec3::new(w / 2.0 - 0.05, y + (h - 0.26) / 2.0, mid), Vec3::new(0.10, h - 0.26, depth)));
            }
            let door = (rnd(k + 1) - 0.5) * (w - 1.6);
            parts.push((5, Vec3::new(door, y + 1.06, back + 0.08), Vec3::new(1.02, 2.12, 0.06)));
            parts.push((7, Vec3::new(door, y + 1.02, back + 0.10), Vec3::new(0.84, 2.0, 0.05)));
            let x = if door > 0.0 { -w / 2.0 + 0.85 } else { w / 2.0 - 0.85 };
            match (rnd(k + 2) * 4.0) as u32 {
                0 => parts.push((5, Vec3::new(x, y + 1.0, back + 0.38), Vec3::new(1.2, 2.0, 0.55))),
                1 => {
                    parts.push((6, Vec3::new(x, y + 0.24, back + 0.55), Vec3::new(1.3, 0.42, 0.8)));
                    parts.push((6, Vec3::new(x, y + 0.62, back + 0.22), Vec3::new(1.3, 0.5, 0.2)));
                }
                2 => {
                    parts.push((5, Vec3::new(x, y + 0.72, mid), Vec3::new(1.1, 0.05, 0.7)));
                    for sx in [-0.48, 0.48] {
                        parts.push((5, Vec3::new(x + sx, y + 0.36, mid), Vec3::new(0.05, 0.7, 0.6)));
                    }
                }
                _ => {}
            }
        }
        let materials = self.room_materials();
        let mut merged: Vec<Option<Mesh>> = vec![None; materials.len()];
        for (m, c, size) in parts {
            let mesh = Self::laid(size, c, Vec2::new(rnd(990) * 40.0, 0.0), false);
            match &mut merged[m] {
                Some(all) => all.merge(&mesh).expect("mismos atributos"),
                none => *none = Some(mesh),
            }
        }
        let tf = Transform::from_translation(base).with_rotation(rot);
        for (mesh, material) in merged.into_iter().zip(materials) {
            if let Some(mesh) = mesh {
                self.piece(mesh, &material, tf);
            }
        }
        for floor in 0..look.floors {
            let y = look.base(floor) + look.height(floor);
            self.collider_rot(base + rot * Vec3::new(0.0, y - 0.13, mid), Vec3::new(w, 0.26, depth), rot);
        }
        // Un tabique basta para todas las plantas.
        self.collider_rot(base + rot * Vec3::new(-w / 2.0 + 0.05, top / 2.0, mid), Vec3::new(0.10, top, depth), rot);
    }

    /// Medianera: el muro del vecino que queda a la vista cuando cae el edificio pegado a él, con
    /// la huella de sus pisos (pinturas, azulejo, forjados cortados, tabiques y escalera). Cubre el
    /// lado `front`; `floors` son las alturas de planta.
    pub(super) fn party_wall(&mut self, front: &Front, floors: &[f32], seed: u32) {
        // Se levanta mirando a -Z con la cara en el origen, y luego se lleva a su sitio.
        let x = (-front.width / 2.0, front.width / 2.0);
        let face = front.mid - front.out * (HALF_WALL + 0.01);
        let place = Transform::from_xyz(face.x, 0.0, face.y).with_rotation(Quat::from_rotation_y((-front.out.x).atan2(-front.out.y)));
        let mut k = seed.wrapping_mul(131);
        let mut rnd = || {
            k += 1;
            super::monument::rand01(k)
        };
        // Por material: 0 hormigón, 1-4 pinturas, 5 madera, 7 hueco, 8 ladrillo, 9 azulejo, 10 mortero.
        let mut parts: Vec<(usize, Vec3, Vec3)> = Vec::new();
        // Pieza pegada a la cara: `u` a lo largo, alturas y lo que sobresale.
        let mut stick = |m: usize, u: (f32, f32), y: (f32, f32), out: f32| {
            if u.1 - u.0 > 0.01 && y.1 - y.0 > 0.01 {
                parts.push((m, Vec3::new((u.0 + u.1) / 2.0, (y.0 + y.1) / 2.0, -out / 2.0), Vec3::new(u.1 - u.0, y.1 - y.0, out)));
            }
        };
        let top: f32 = floors.iter().sum();
        stick(8, x, (0.0, top), 0.02);
        // La caja de la escalera ocupa el mismo sitio en todas las plantas.
        let stair = x.0 + (x.1 - x.0) * (0.35 + 0.3 * rnd());
        let mut y = 0.0;
        for (floor, h) in floors.iter().enumerate() {
            let ceil = y + h - 0.26;
            let mut u = x.0;
            while u < x.1 - 0.2 {
                let on_stair = u >= stair && u < stair + 0.05;
                let mut end = if on_stair { u + 2.6 } else { u + 2.6 + 2.0 * rnd() };
                if u < stair && end > stair - 1.2 {
                    end = stair;
                }
                if end > x.1 - 1.4 {
                    end = x.1;
                }
                let bath = !on_stair && rnd() < 0.28;
                let paint = 1 + (rnd() * 4.0) as usize % 4;
                // El enlucido ha saltado a trozos por los bordes y deja ver el ladrillo.
                let mut c = u;
                while c < end {
                    let next = (c + 0.18 + 0.4 * rnd()).min(end);
                    let near = (c - u).min(end - next) < 0.3;
                    let low = y + if near { 0.9 } else { 0.35 } * rnd() * rnd();
                    let high = ceil - if near { 0.9 } else { 0.4 } * rnd() * rnd();
                    let wall = if bath { y + 2.1 - 0.15 * (rnd() * 3.0).floor() * rnd().round() } else { low };
                    if bath {
                        stick(9, (c, next), (low, wall), 0.05);
                    }
                    stick(10, (c, next), (low.max(y), (high + 0.06).min(ceil)), 0.03);
                    stick(paint, (c, next), (wall, high), 0.04);
                    c = next;
                }
                if on_stair {
                    // Zancas de dos tramos, en zigzag.
                    for step in 0..14 {
                        let t = step as f32 / 14.0;
                        let along = if t < 0.5 { t * 2.0 } else { 2.0 - t * 2.0 };
                        let at = u + 0.2 + along * 1.9;
                        stick(0, (at, at + 0.36), (y + t * h, y + t * h + 0.24), 0.10);
                    }
                } else if bath {
                    let pipe = u + 0.4 + (end - u - 0.8) * rnd();
                    stick(7, (pipe, pipe + 0.09), (y, ceil), 0.12);
                } else if end - u > 2.8 {
                    // Rodapié y la marca clara de un cuadro o un armario.
                    stick(5, (u + 0.3, u + 0.3 + (end - u - 0.6) * (0.4 + 0.6 * rnd())), (y + 0.0, y + 0.1), 0.06);
                    let (w, tall) = (0.7 + 0.9 * rnd(), rnd() < 0.5);
                    let at = u + 0.5 + (end - u - 1.0 - w).max(0.0) * rnd();
                    stick(10, (at, at + w), if tall { (y + 0.1, y + 1.95) } else { (y + 1.25, y + 1.95) }, 0.045);
                }
                // El tabique, partido a distinta altura.
                if end < x.1 {
                    let full = rnd() < 0.5;
                    stick(8, (end - 0.06, end + 0.06), (y, if full { ceil } else { y + h * (0.25 + 0.5 * rnd()) }), 0.10 + 0.12 * rnd());
                }
                u = end;
            }
            // Canto del forjado, arrancado a mordiscos.
            if floor + 1 < floors.len() {
                let mut c = x.0;
                while c < x.1 {
                    let next = (c + 0.25 + 0.7 * rnd()).min(x.1);
                    stick(0, (c, next), (ceil + 0.05 * rnd(), y + h - 0.04 * rnd()), 0.07 + 0.16 * rnd());
                    if rnd() < 0.4 {
                        stick(7, (c + 0.08, c + 0.10), (y + h - 0.10, y + h - 0.08), 0.32 + 0.2 * rnd());
                    }
                    c = next;
                }
            }
            y += h;
        }
        let materials = self.room_materials();
        let mut merged: Vec<Option<Mesh>> = vec![None; materials.len()];
        for (m, c, size) in parts {
            let mesh = Self::laid(size, c, Vec2::ZERO, true);
            match &mut merged[m] {
                Some(all) => all.merge(&mesh).expect("mismos atributos"),
                none => *none = Some(mesh),
            }
        }
        for (mesh, material) in merged.into_iter().zip(materials) {
            if let Some(mesh) = mesh {
                self.piece(mesh, &material, place);
            }
        }
    }

    pub(super) fn room_materials(&mut self) -> Vec<Handle<StandardMaterial>> {
        const TINTS: [(&str, [f32; 3], f32); 14] = [
            ("hormigon", [0.52, 0.51, 0.48], 0.95),
            ("pintura1", [0.80, 0.76, 0.68], 0.9),
            ("pintura2", [0.62, 0.72, 0.72], 0.9),
            ("pintura3", [0.80, 0.66, 0.50], 0.9),
            ("pintura4", [0.70, 0.74, 0.62], 0.9),
            ("madera", [0.42, 0.29, 0.19], 0.7),
            ("tela", [0.33, 0.38, 0.47], 1.0),
            ("hueco", [0.05, 0.045, 0.04], 1.0),
            ("ladrillo", [0.55, 0.33, 0.25], 0.95),
            ("azulejo", [0.76, 0.84, 0.86], 0.35),
            ("mortero", [0.70, 0.66, 0.59], 0.95),
            ("techo", [0.86, 0.84, 0.79], 0.95),
            ("parque", [0.52, 0.37, 0.24], 0.5),
            ("hidraulica", [0.92, 0.90, 0.86], 0.5),
        ];
        // Textura y metros que cubre; el resto queda liso.
        let texture = |name: &str| match name {
            "hormigon" => Some(("hormigon", 1.4)),
            "ladrillo" => Some(("ladrillo", 1.4)),
            "madera" => Some(("veta", 1.2)),
            "azulejo" => Some(("azulejo", 2.4)),
            "parque" => Some(("parque", 2.0)),
            "hidraulica" => Some(("hidraulica", 1.6)),
            "tela" | "hueco" => None,
            _ => Some(("pared", 4.0)),
        };
        TINTS
            .iter()
            .map(|(name, c, rough)| {
                let key = format!("interior_{name}");
                if let Some(h) = self.facades.materials.get(&key) {
                    return h.clone();
                }
                let tint = Color::srgb(c[0], c[1], c[2]);
                let h = match texture(name) {
                    Some((set, tile)) => {
                        let h = super::own_mat(self.materials, self.assets, set, tile, tint);
                        // Bajo techo no hay cielo que reflejar.
                        if let Some(mut m) = self.materials.get_mut(&h) {
                            m.reflectance = if *name == "azulejo" { 0.35 } else { 0.15 };
                        }
                        h
                    }
                    None => self.materials.add(StandardMaterial { base_color: tint, perceptual_roughness: *rough, reflectance: 0.2, ..default() }),
                };
                self.facades.materials.insert(key, h.clone());
                h
            })
            .collect()
    }

    /// Un tramo de frente, de abajo arriba; `place` dice qué lugar ocupa y de
    /// cuántos en cada planta (de ahí sale si lleva mirador, balcón o ventana).
    pub(super) fn facade_segment(&mut self, look: &Look, column: &Front, seed: u32, (front, col): (u32, usize), place: impl Fn(u32) -> (usize, usize)) {
        let rot = column.rotation();
        let color = match look.tone {
            FacadeTone::Sillar => [0.80, 0.71, 0.57],
            FacadeTone::Crema => [0.84, 0.77, 0.62],
            FacadeTone::Rosa => [0.80, 0.58, 0.48],
            FacadeTone::Ocre => [0.82, 0.62, 0.36],
            FacadeTone::Blanco => [0.86, 0.85, 0.82],
            FacadeTone::Mamposteria => [0.78, 0.69, 0.55],
            FacadeTone::MamposteriaGris => [0.71, 0.65, 0.55],
        };
        let full = city_proto::data::detail().facades.full;
        for floor in 0..look.floors {
            let (index, count) = place(floor);
            let module = panel(look, column.width, column.miter, seed, floor, index, count);
            let at = Vec3::new(column.mid.x, look.base(floor), column.mid.y);
            let pieces = self.facade_pieces(&module);
            let h = module.height + if floor + 1 == look.floors { FACADE_PARAPET_H } else { 0.0 };
            let e = self.prop(PropKind::Facade, at, h, |b| {
                for (level, parts) in pieces.iter().enumerate() {
                    let range = if level == 0 {
                        VisibilityRange { start_margin: 0.0..0.0, end_margin: full..full, use_aabb: false }
                    } else {
                        VisibilityRange { start_margin: full..full, end_margin: f32::MAX..f32::MAX, use_aabb: false }
                    };
                    for (mesh, material, shadow) in parts {
                        let tf = Transform::from_translation(at).with_rotation(rot);
                        let e = b.commands.spawn((super::PlazaPiece, Mesh3d(mesh.clone()), MeshMaterial3d(material.clone()), tf, range.clone())).id();
                        if !shadow {
                            b.commands.entity(e).insert(NotShadowCaster);
                        }
                        b.adopt(e, tf);
                    }
                }
                b.collider_rot(at + Vec3::Y * h / 2.0, Vec3::new(module.width, h, HALF_WALL * 2.0), rot);
            });
            self.commands.entity(e).insert(FacadeSlot { front, col: col as u16, row: floor as u16 }).entry::<Breakable>().and_modify(move |mut b| b.color = color);
        }
    }

    /// Frente secundario: la versión ligera, fundida en una malla por material.
    pub(super) fn facade_far(&mut self, look: &Look, front: &Front, seed: u32) {
        let columns = columns(front);
        let rot = front.rotation();
        let mut merged: Vec<(Handle<StandardMaterial>, Mesh)> = Vec::new();
        for (index, column) in columns.iter().enumerate() {
            for floor in 0..look.floors {
                let module = panel(look, column.width, column.miter, seed, floor, index, columns.len());
                let at = Vec3::new(column.mid.x, look.base(floor), column.mid.y);
                let [_, far] = facade_module(&module);
                for (src, color) in far.iter().filter(|(m, _)| !m.indices.is_empty()) {
                    let material = self.facade_material(src, *color);
                    let mesh = bevy_mesh(src).transformed_by(Transform::from_translation(at).with_rotation(rot));
                    match merged.iter_mut().find(|(m, _)| *m == material) {
                        Some((_, all)) => all.merge(&mesh).expect("mismos atributos"),
                        None => merged.push((material, mesh)),
                    }
                }
            }
        }
        for (material, mesh) in merged {
            self.piece(mesh, &material, Transform::default());
        }
    }

    /// Rejilla de lamas claras despegada de la fachada.
    pub(super) fn grille(&mut self, front: &Front, height: f32) {
        const STEP: f32 = 0.45;
        let mut all = Mesh::from(Cuboid::new(front.width, 0.05, 0.05)).transformed_by(Transform::from_xyz(0.0, height, 0.0));
        let mut add = |size: Vec3, x: f32, y: f32| {
            all.merge(&Mesh::from(Cuboid::from_size(size)).transformed_by(Transform::from_xyz(x, y, 0.0))).expect("mismos atributos");
        };
        for i in 1..(height / STEP) as usize {
            add(Vec3::new(front.width, 0.05, 0.10), 0.0, i as f32 * STEP);
        }
        let cols = (front.width / STEP).round() as usize;
        for i in 0..=cols {
            add(Vec3::new(0.05, height, 0.10), front.width * (i as f32 / cols as f32 - 0.5), height / 2.0);
        }
        let tf = Transform::from_xyz(front.mid.x, 0.0, front.mid.y).with_rotation(front.rotation());
        self.piece(all, &self.pal.white.clone(), tf);
    }

    /// Muro cortina: cristales con un giro mínimo cada uno, para que no
    /// reflejen todos lo mismo, lamas verticales y banda opaca en cada forjado.
    pub(super) fn curtain_wall(&mut self, front: &Front, height: f32) {
        const FLOOR: f32 = 3.2;
        let rot = front.rotation();
        let base = Vec3::new(front.mid.x, 0.0, front.mid.y);
        let cols = (front.width / 1.6).round().max(1.0) as usize;
        let rows = (height / FLOOR).floor() as usize;
        let (w, h) = (front.width / cols as f32, FLOOR);
        let mut glass: Option<Mesh> = None;
        let mut frame: Option<Mesh> = None;
        let add = |into: &mut Option<Mesh>, m: Mesh| match into {
            Some(all) => all.merge(&m).expect("mismos atributos"),
            None => *into = Some(m),
        };
        for c in 0..cols {
            let x = -front.width / 2.0 + w * (c as f32 + 0.5);
            for r in 0..rows {
                let n = super::monument::rand01((c * 131 + r * 17 + front.mid.x as usize * 7 + front.mid.y as usize) as u32);
                let tilt = Quat::from_euler(EulerRot::XYZ, (n - 0.5) * 0.012, ((n * 7.3).fract() - 0.5) * 0.016, 0.0);
                let y = r as f32 * h + h * 0.62;
                add(&mut glass, Mesh::from(Rectangle::new(w, h * 0.76)).transformed_by(Transform::from_xyz(x, y, 0.03).with_rotation(tilt)));
            }
            add(&mut frame, Mesh::from(Cuboid::new(0.07, height, 0.34)).transformed_by(Transform::from_xyz(x - w / 2.0, height / 2.0, 0.17)));
        }
        for r in 0..=rows {
            let y = (r as f32 * h + h * 0.12).min(height - h * 0.12);
            add(&mut frame, Mesh::from(Cuboid::new(front.width, h * 0.24, 0.10)).transformed_by(Transform::from_xyz(0.0, y, 0.04)));
        }
        let tf = Transform::from_translation(base).with_rotation(rot);
        let pane = self.pal.muro_cortina.clone();
        let iron = self.pal.marco_torre.clone();
        for (mesh, material) in [(glass, pane), (frame, iron)] {
            if let Some(mesh) = mesh {
                self.piece(mesh, &material, tf);
            }
        }
    }
}

/// Lado de una caja en planta.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Side {
    North,
    South,
    East,
    West,
}

/// Frente que cubre un lado entero de una caja (centro y tamaño en planta).
pub(super) fn box_front(center: Vec2, size: Vec2, side: Side) -> Front {
    let (out, width, depth) = match side {
        Side::North => (Vec2::NEG_Y, size.x, size.y),
        Side::South => (Vec2::Y, size.x, size.y),
        Side::East => (Vec2::X, size.y, size.x),
        Side::West => (Vec2::NEG_X, size.y, size.x),
    };
    let gap = HALF_WALL + 0.01;
    Front { mid: center + out * (depth / 2.0 + gap), width: width + gap * 2.0, out, miter: (1.0, 1.0) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fronts_look_outwards_and_reach_the_top() {
        let (center, size) = (Vec2::new(10.0, 20.0), Vec2::new(12.0, 6.0));
        for side in [Side::North, Side::South, Side::East, Side::West] {
            let f = box_front(center, size, side);
            assert!((f.mid - center).dot(f.out) > 0.0);
            let look = Look::of_height(FacadeStyle::Palma, FacadeTone::Crema, 19.0);
            let top = look.base(look.floors - 1) + look.height(look.floors - 1);
            assert!((top - 19.0).abs() < 1e-3);
            // Los paños cubren el ancho y su cara mira hacia fuera.
            let c = columns(&f);
            assert!((c[0].mid.distance(c[c.len() - 1].mid) + c[0].width - f.width).abs() < 1e-3);
            assert!((f.rotation() * Vec3::Z).xz().distance(f.out) < 1e-3);
        }
    }

    #[test]
    fn every_panel_is_dressed_and_has_a_light_version() {
        for style in [FacadeStyle::Palma, FacadeStyle::Balcones, FacadeStyle::Moderna, FacadeStyle::Pueblo] {
            for floor in 0..4 {
                let look = Look::of_height(style, FacadeTone::Ocre, 14.0);
                let f = box_front(Vec2::ZERO, Vec2::new(20.0, 10.0), Side::South);
                for index in 0..6 {
                    let [near, far] = facade_module(&panel(&look, 3.4, f.miter, 3, floor, index, 6));
                    let count = |p: &[(city_stream::FacadeMesh, [f32; 4])]| p.iter().map(|(m, _)| m.triangles()).sum::<usize>();
                    assert!(count(&near) > count(&far) && count(&far) > 0);
                    assert!(near.iter().all(|(m, _)| m.look.is_none() || m.uvs.len() == m.positions.len()));
                }
            }
        }
    }
}
