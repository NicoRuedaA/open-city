//! Edificio piloto: geometría PROVISIONAL generada desde el grafo del `manifest.toml`
//! hasta disponer de los `.glb` de la plantilla de Blender (documento 06 §1).
//! Cada nodo genera su malla en LOD0 y LOD1 (`struct_<id>_mesh`) y su colisionador (`struct_<id>_col`).

use avian3d::prelude::*;
use bevy::prelude::*;
use city_sim::ParcelSim;
use city_stream::{MeshLayer, ParcelBounds, StructCollider, StructMesh};
use city_types::*;

/// Altura de planta provisional (no aprobada) del marcador del piloto.
pub const FLOOR_HEIGHT_M: f32 = 3.5;
/// Lado provisional de la huella construida dentro de la parcela de 32 m.
pub const FOOTPRINT_M: f32 = 24.0;

/// Caja (centro local, tamaño) del marcador de un nodo. Origen local: centro de la parcela, cota base.
pub fn node_box(id: StructuralNodeId) -> (Vec3, Vec3) {
    let f = FOOTPRINT_M;
    let h = FLOOR_HEIGHT_M;
    let slab_t = 0.3;
    let n = id.0;
    if n == 1 {
        return (Vec3::new(0.0, -0.25, 0.0), Vec3::new(f, 0.5, f));
    }
    let level = (n / 100) as f32; // 0 = PB, 1 = P1, 2 = P2, 3 = cubierta
    let kind = n % 100;
    let y0 = level * h;
    match kind {
        0 => (Vec3::new(0.0, y0 - slab_t / 2.0, 0.0), Vec3::new(f, slab_t, f)),
        10..=13 => {
            let k = kind - 10;
            let sx = if k % 2 == 0 { -1.0 } else { 1.0 };
            let sz = if k < 2 { -1.0 } else { 1.0 };
            let p = f / 2.0 - 0.3;
            (Vec3::new(sx * p, y0 + (h - slab_t) / 2.0, sz * p), Vec3::new(0.6, h - slab_t, 0.6))
        }
        // Muro de fachada (−Z local) con hueco del portal en PB: se modela como dos paños.
        20 => (Vec3::new(0.0, y0 + (h - slab_t) / 2.0, -f / 2.0 + 0.1), Vec3::new(f - 1.2, h - slab_t, 0.2)),
        // Tramo de escalera (caja envolvente provisional; geometría real en tools/blender/pilot_build.py).
        30 => (Vec3::new(-5.34, y0 + h / 2.0, 5.5), Vec3::new(5.32, h, 1.0)),
        _ => (Vec3::ZERO, Vec3::splat(0.5)),
    }
}

/// Transform de la parcela en el mundo (Fase 1: cota 0, distrito cercano al origen).
pub fn parcel_transform(p: &ParcelPlacement) -> Transform {
    let c = p.center_m();
    Transform::from_xyz(c[0] as f32, 0.0, c[1] as f32)
        .with_rotation(Quat::from_rotation_y(p.facing.yaw_degrees().to_radians()))
}

pub fn spawn_pilot_entities(
    commands: &mut Commands,
    meshes: Option<&mut Assets<Mesh>>,
    materials: Option<&mut Assets<StandardMaterial>>,
    parcel: &ParcelSim,
) -> Entity {
    let root = commands
        .spawn((
            Name::new(parcel_folder_name(parcel.placement.district, parcel.placement.module)),
            ParcelBounds { parcel: parcel.id, height_m: 3.0 * FLOOR_HEIGHT_M },
            parcel_transform(&parcel.placement),
            Visibility::default(),
        ))
        .id();
    let mut handles = meshes.zip(materials).map(|(m, mat)| {
        let lod0 = mat.add(StandardMaterial { base_color: Color::srgb(0.75, 0.72, 0.66), ..default() });
        let lod1 = mat.add(StandardMaterial { base_color: Color::srgb(0.70, 0.67, 0.6), ..default() });
        (m, lod0, lod1)
    });
    for node in parcel.graph.nodes() {
        let (center, size) = node_box(node.id);
        for layer in [MeshLayer::ExteriorLod0, MeshLayer::ExteriorLod1] {
            let mut e = commands.spawn((
                Name::new(node.gltf_mesh_node.clone()),
                StructMesh { parcel: parcel.id, node: node.id, layer },
                Transform::from_translation(center),
                Visibility::Inherited,
                ChildOf(root),
            ));
            if let Some((m, l0, l1)) = handles.as_mut() {
                let mat = if layer == MeshLayer::ExteriorLod0 { l0.clone() } else { l1.clone() };
                e.insert((Mesh3d(m.add(Cuboid::from_size(size))), MeshMaterial3d(mat)));
            }
        }
        commands.spawn((
            Name::new(node.gltf_collider_node.clone()),
            StructCollider { parcel: parcel.id, node: node.id },
            RigidBody::Static,
            Collider::cuboid(size.x, size.y, size.z),
            Transform::from_translation(center),
            ChildOf(root),
        ));
    }
    root
}
