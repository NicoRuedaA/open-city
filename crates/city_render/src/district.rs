//! Viste los edificios generados del barrio vecino a la plaza.
//!
//! El generador los deja en blanco y sin coordenadas de textura. Al cargar
//! cada uno se le da enfoscado de color, zócalo, cristales, persianas,
//! alféizares y peto de azotea dentro de la malla de cada muro: si el muro
//! cae, sus ventanas caen con él.

use crate::shape::{chance, linear, metres, Shape};
use bevy::mesh::VertexAttributeValues;
use bevy::prelude::*;
use city_stream::{LayerTagged, LoadedParcels, ParcelLayer, ParcelLayerRoot, StructMesh};
use city_types::{ModuleCoord, ParcelId};
use std::collections::HashMap;

/// Enfoscados de Palma.
const WALLS: [(f32, f32, f32); 6] =
    [(0.93, 0.86, 0.72), (0.90, 0.70, 0.45), (0.86, 0.60, 0.50), (0.94, 0.92, 0.87), (0.88, 0.78, 0.58), (0.80, 0.72, 0.62)];
const SHUTTERS: [(f32, f32, f32); 4] = [(0.13, 0.36, 0.27), (0.36, 0.24, 0.16), (0.45, 0.52, 0.55), (0.10, 0.28, 0.24)];

#[derive(Default)]
pub struct Dressing {
    ready: bool,
    parcels: HashMap<ParcelId, u32>,
    materials: Vec<Handle<StandardMaterial>>,
    /// Ancho de ventana de cada edificio, visto en su malla detallada.
    window: HashMap<ParcelId, f32>,
}

pub fn dress_district(
    mut state: Local<Dressing>,
    assets: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    roots: Query<(Entity, &ParcelLayerRoot), Added<LayerTagged>>,
    kids: Query<&Children>,
    nodes: Query<&StructMesh>,
    parcels: Res<LoadedParcels>,
    mut prims: Query<(&Mesh3d, &mut MeshMaterial3d<StandardMaterial>), Without<bevy::gltf::GltfMaterialName>>,
) {
    if roots.is_empty() {
        return;
    }
    if !state.ready {
        state.ready = true;
        for zone in city_proto::city::current().zones.iter().filter(|z| !z.is_free()) {
            for i in 0..256u32 {
                let m = ModuleCoord { mx: (i % 16) as u8, mz: (i / 16) as u8 };
                state.parcels.insert(ParcelId::from_coords(zone.coord, m), i);
            }
        }
        if !state.parcels.is_empty() {
            state.materials = WALLS
                .iter()
                .map(|(r, g, b)| crate::facade_materials::dressed(&assets, "palma_revoco", Color::srgb(*r, *g, *b)).expect("nombre conocido"))
                .map(|m| materials.add(StandardMaterial { normal_map_texture: None, ..m }))
                .collect();
        }
    }
    if state.parcels.is_empty() {
        return;
    }
    for (root, layer) in &roots {
        let Some(&seed) = state.parcels.get(&layer.parcel) else { continue };
        let pick = (chance(seed * 7 + 3) * WALLS.len() as f32) as usize;
        let (r, g, b) = WALLS[pick];
        let paint = Paint { wall: linear(r, g, b), shutter: SHUTTERS[(chance(seed * 5 + 1) * 4.0) as usize], seed };
        match layer.layer {
            ParcelLayer::Lod0 | ParcelLayer::Lod1 => {
                let list: Vec<(Entity, u32)> = kids.iter_descendants(root).filter_map(|e| nodes.get(e).ok().map(|n| (e, n.node.0))).collect();
                // La capa entra a trozos: el último forjado se mira en el edificio.
                let ids = parcels.0.get(&layer.parcel).into_iter().flat_map(|p| p.graph.nodes()).map(|n| n.id.0);
                let roof = ids.chain(list.iter().map(|x| x.1)).filter(|id| id % 1000 == 0).max().unwrap_or(0);
                for (e, id) in list {
                    for c in kids.get(e).into_iter().flatten() {
                        let Ok((mesh, mut mat)) = prims.get_mut(*c) else { continue };
                        let Some(boxes) = meshes.get(&mesh.0).and_then(boxes) else { continue };
                        let width = state.window.entry(layer.parcel).or_insert(1.2);
                        let shape = paint.element(id, id == roof, &boxes, width);
                        let _ = meshes.insert(mesh.0.id(), shape.into_mesh());
                        mat.0 = state.materials[pick].clone();
                    }
                }
            }
            // De lejos, una sola caja: las ventanas van pintadas.
            ParcelLayer::Lod2 => {
                for e in kids.iter_descendants(root) {
                    let Ok((mesh, mut mat)) = prims.get_mut(e) else { continue };
                    let Some(boxes) = meshes.get(&mesh.0).and_then(boxes) else { continue };
                    let _ = meshes.insert(mesh.0.id(), paint.far(&boxes).into_mesh());
                    mat.0 = state.materials[pick].clone();
                }
            }
            _ => {}
        }
    }
}

/// Las cajas de una malla del generador (24 vértices cada una).
fn boxes(mesh: &Mesh) -> Option<Vec<(Vec3, Vec3)>> {
    let Ok(VertexAttributeValues::Float32x3(pos)) = mesh.try_attribute(Mesh::ATTRIBUTE_POSITION) else { return None };
    if pos.is_empty() || pos.len() % 24 != 0 {
        return None;
    }
    Some(
        pos.chunks_exact(24)
            .map(|c| c.iter().map(|p| Vec3::from_array(*p)).fold((Vec3::MAX, Vec3::MIN), |(a, b), p| (a.min(p), b.max(p))))
            .collect(),
    )
}

struct Paint {
    wall: [f32; 3],
    shutter: (f32, f32, f32),
    seed: u32,
}

/// Lado exterior de un muro: a lo largo `t`, en alto `y`, hacia fuera `d`.
struct Face {
    x_wall: bool,
    sign: f32,
    outer: f32,
}

impl Face {
    fn put(&self, s: &mut Shape, t: (f32, f32), y: (f32, f32), d: (f32, f32), c: [f32; 3]) {
        let at = |t: f32, y: f32, d: f32| {
            let o = self.outer + self.sign * d;
            if self.x_wall { Vec3::new(o, y, t) } else { Vec3::new(t, y, o) }
        };
        let (a, b) = (at(t.0, y.0, d.0), at(t.1, y.1, d.1));
        s.cuboid(a.min(b), a.max(b), c);
    }
}

impl Paint {
    /// Color real a color relativo al del material, que ya tiñe.
    fn rel(&self, (r, g, b): (f32, f32, f32)) -> [f32; 3] {
        let c = linear(r, g, b);
        std::array::from_fn(|i| c[i] / self.wall[i])
    }

    /// Las cajas de siempre: por fuera del color de la casa, por dentro
    /// blancas, y los suelos de baldosa.
    fn base(&self, boxes: &[(Vec3, Vec3)], center: Vec3, slab: bool, roof: bool) -> Shape {
        let mut s = Shape::default();
        let (inside, floor) = (self.rel((0.90, 0.89, 0.86)), self.rel(if roof { (0.62, 0.45, 0.36) } else { (0.58, 0.44, 0.33) }));
        for (a, b) in boxes {
            let first = s.pos.len();
            s.cuboid(*a, *b, [1.0; 3]);
            for i in first..s.pos.len() {
                let (p, n) = (Vec3::from_array(s.pos[i]), Vec3::from_array(s.nor[i]));
                let out = n.with_y(0.0).dot(p - center) > 0.0 || n.y != 0.0 && !slab;
                let c = if slab && n.y > 0.0 { floor } else if out { [1.0; 3] } else { inside };
                s.col[i] = [c[0], c[1], c[2], 1.0];
            }
        }
        s
    }

    fn element(&self, id: u32, roof: bool, boxes: &[(Vec3, Vec3)], window: &mut f32) -> Shape {
        let (lo, hi) = boxes.iter().fold((Vec3::MAX, Vec3::MIN), |(a, b), x| (a.min(x.0), b.max(x.1)));
        let stone = self.rel((0.86, 0.80, 0.69));
        let kind = id % 1000;
        if kind == 0 {
            let mut s = self.base(boxes, (lo + hi) / 2.0, true, roof);
            if id == 0 {
                return s;
            }
            // Imposta en cada planta; en la última, cornisa y peto.
            let (out, top) = if roof { (0.22, hi.y + 0.75) } else { (0.07, hi.y) };
            let y = (lo.y, hi.y);
            for (a, b) in [
                (Vec3::new(lo.x - out, y.0, lo.z - out), Vec3::new(hi.x + out, y.1, lo.z)),
                (Vec3::new(lo.x - out, y.0, hi.z), Vec3::new(hi.x + out, y.1, hi.z + out)),
                (Vec3::new(lo.x - out, y.0, lo.z), Vec3::new(lo.x, y.1, hi.z)),
                (Vec3::new(hi.x, y.0, lo.z), Vec3::new(hi.x + out, y.1, hi.z)),
            ] {
                s.cuboid(a, b, stone);
            }
            if roof {
                let t = 0.2;
                for (a, b) in [
                    (Vec3::new(lo.x, hi.y, lo.z), Vec3::new(hi.x, top, lo.z + t)),
                    (Vec3::new(lo.x, hi.y, hi.z - t), Vec3::new(hi.x, top, hi.z)),
                    (Vec3::new(lo.x, hi.y, lo.z + t), Vec3::new(lo.x + t, top, hi.z - t)),
                    (Vec3::new(hi.x - t, hi.y, lo.z + t), Vec3::new(hi.x, top, hi.z - t)),
                ] {
                    s.cuboid(a, b, [1.0; 3]);
                }
            }
            return s;
        }
        let size = hi - lo;
        if !(200..204).contains(&kind) || size.x.min(size.z) > 0.3 {
            // Pilar: hacia fuera es la cara que da la espalda al centro.
            return self.base(boxes, Vec3::ZERO, false, false);
        }
        let x_wall = size.x < size.z;
        let mid = (lo + hi) / 2.0;
        let sign = if x_wall { mid.x } else { mid.z }.signum();
        let outer = match (x_wall, sign > 0.0) {
            (true, true) => hi.x,
            (true, false) => lo.x,
            (false, true) => hi.z,
            (false, false) => lo.z,
        };
        let mut s = self.base(boxes, Vec3::ZERO, false, false);
        let face = Face { x_wall, sign, outer };
        let span = |b: &(Vec3, Vec3)| if x_wall { (b.0.z, b.1.z) } else { (b.0.x, b.1.x) };
        // Con detalle, el antepecho dice dónde está cada ventana; sin él, se
        // reparten como hace el generador.
        let sills: Vec<(f32, f32)> = boxes.iter().filter(|b| (b.0.y - lo.y).abs() < 0.01 && (b.1.y - lo.y - 0.9).abs() < 0.02).map(span).collect();
        let hollow = !sills.is_empty();
        let list = if hollow {
            *window = sills[0].1 - sills[0].0;
            sills
        } else {
            boxes
                .iter()
                .filter(|b| b.1.y - b.0.y > 3.0)
                .map(span)
                .flat_map(|(a, b)| {
                    let (len, w) = (b - a, *window);
                    let n = ((len - 0.8) / (w + 1.4)).floor().max(0.0) as u32;
                    (0..n).map(move |j| a + len * (j as f32 + 0.5) / n as f32).map(move |c| (c - w / 2.0, c + w / 2.0))
                })
                .collect()
        };
        let (white, glass, shutter) = (self.rel((0.88, 0.87, 0.83)), self.rel((0.16, 0.20, 0.24)), self.rel(self.shutter));
        for (i, (t0, t1)) in list.into_iter().enumerate() {
            let (y0, y1, w) = (lo.y + 0.9, lo.y + 2.1, t1 - t0);
            let d = if hollow { (-0.14, -0.11) } else { (-0.02, 0.01) };
            face.put(&mut s, (t0, t1), (y0, y1), d, glass);
            let f = (d.1, d.1 + 0.03);
            for (a, b) in [(t0, t0 + 0.06), (t1 - 0.06, t1), ((t0 + t1) / 2.0 - 0.03, (t0 + t1) / 2.0 + 0.03)] {
                face.put(&mut s, (a, b), (y0, y1), f, white);
            }
            face.put(&mut s, (t0, t1), (y0, y0 + 0.06), f, white);
            face.put(&mut s, (t0, t1), (y1 - 0.06, y1), f, white);
            face.put(&mut s, (t0 - 0.08, t1 + 0.08), (y0 - 0.09, y0), (0.0, 0.09), stone);
            // Persianas mallorquinas: abiertas, o cerradas a la hora del sol.
            if chance(self.seed * 131 + id * 17 + i as u32) < 0.28 {
                for (a, b) in [(t0, t0 + w / 2.0 - 0.01), (t0 + w / 2.0 + 0.01, t1)] {
                    face.put(&mut s, (a, b), (y0, y1), (0.0, 0.045), shutter);
                }
            } else {
                for (a, b) in [(t0 - w / 2.0, t0 - 0.02), (t1 + 0.02, t1 + w / 2.0)] {
                    face.put(&mut s, (a, b), (y0, y1), (0.0, 0.045), shutter);
                }
            }
        }
        if id < 1000 {
            for b in boxes.iter().filter(|b| (b.0.y - lo.y).abs() < 0.01) {
                face.put(&mut s, span(b), (lo.y, lo.y + 0.6), (0.0, 0.04), stone);
            }
        }
        s
    }

    fn far(&self, boxes: &[(Vec3, Vec3)]) -> Shape {
        let mut s = self.base(boxes, Vec3::ZERO, true, true);
        let (glass, shutter) = (self.rel((0.16, 0.20, 0.24)), self.rel(self.shutter));
        for (lo, hi) in boxes {
            if (*hi - *lo).min_element() < 3.0 {
                continue;
            }
            let floors = ((hi.y - lo.y) / 3.5).round() as u32;
            for (x_wall, sign, outer, a, b) in
                [(true, 1.0, hi.x, lo.z, hi.z), (true, -1.0, lo.x, lo.z, hi.z), (false, 1.0, hi.z, lo.x, hi.x), (false, -1.0, lo.z, lo.x, hi.x)]
            {
                let face = Face { x_wall, sign, outer };
                let n = ((b - a) / 2.8).floor().max(1.0) as u32;
                for l in 0..floors {
                    for i in 0..n {
                        let t = a + (b - a) * (i as f32 + 0.5) / n as f32;
                        let y = lo.y + l as f32 * 3.5;
                        face.put(&mut s, (t - 1.1, t + 1.1), (y + 0.9, y + 2.1), (0.0, 0.03), shutter);
                        face.put(&mut s, (t - 0.6, t + 0.6), (y + 0.9, y + 2.1), (0.0, 0.05), glass);
                    }
                }
            }
        }
        s
    }
}

/// Coordenadas de textura en metros de mundo para una pieza plana.
pub(crate) fn world_uv(mesh: Mesh, at: Vec3, tile: f32) -> Mesh {
    let (Some(VertexAttributeValues::Float32x3(p)), Some(VertexAttributeValues::Float32x3(n))) =
        (mesh.attribute(Mesh::ATTRIBUTE_POSITION), mesh.attribute(Mesh::ATTRIBUTE_NORMAL))
    else {
        return mesh;
    };
    let uv: Vec<[f32; 2]> = p.iter().zip(n).map(|(p, n)| (metres(Vec3::from_array(*p) + at, Vec3::from_array(*n)) / tile).to_array()).collect();
    mesh.with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wall_with_a_hole_gets_glass_inside_it() {
        // Muro frontal (−Z) de una planta con una ventana de 1 m centrada.
        let z = (-8.0, -7.8);
        let bx = |t0: f32, t1: f32, y0: f32, y1: f32| (Vec3::new(t0, y0, z.0), Vec3::new(t1, y1, z.1));
        let boxes = [bx(-3.0, -0.5, 0.0, 3.2), bx(-0.5, 0.5, 0.0, 0.9), bx(-0.5, 0.5, 2.1, 3.2), bx(0.5, 3.0, 0.0, 3.2)];
        let paint = Paint { wall: [0.5; 3], shutter: SHUTTERS[0], seed: 1 };
        let mut w = 1.2;
        let s = paint.element(200, false, &boxes, &mut w);
        assert_eq!(w, 1.0);
        // Hay cristal detrás de la cara exterior y nada atraviesa el muro.
        assert!(s.pos.iter().any(|p| p[0].abs() < 0.51 && p[1] > 0.9 && p[1] < 2.2 && p[2] > -7.95 && p[2] < -7.8));
        assert!(s.pos.iter().all(|p| p[2] <= -7.8 + 1e-4 && p[2] >= -8.2));
        assert_eq!(s.pos.len(), s.col.len());
    }

    /// Los edificios con nombre de material (parcelas importadas o del territorio) no se tocan.
    #[test]
    fn named_primitives_are_never_overwritten() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, bevy::asset::AssetPlugin::default(), bevy::image::ImagePlugin::default()))
            .init_asset::<StandardMaterial>()
            .init_asset::<Mesh>()
            .init_resource::<LoadedParcels>()
            .add_systems(Update, dress_district);
        let mesh = app.world_mut().resource_mut::<Assets<Mesh>>().add(Cuboid::new(2.0, 2.0, 2.0));
        let mat = app.world_mut().resource_mut::<Assets<StandardMaterial>>().add(StandardMaterial::default());
        let parcel = ParcelId::from_coords(city_types::DistrictCoord::new(0, 0), ModuleCoord { mx: 0, mz: 0 });
        let root = app.world_mut().spawn((ParcelLayerRoot { parcel, layer: ParcelLayer::Lod2 }, LayerTagged)).id();
        let prim = app
            .world_mut()
            .spawn((bevy::gltf::GltfMaterialName("palma_sillar".into()), Mesh3d(mesh.clone()), MeshMaterial3d(mat.clone()), ChildOf(root)))
            .id();
        app.update();
        assert_eq!(app.world().get::<MeshMaterial3d<StandardMaterial>>(prim).unwrap().0, mat);
    }
}
