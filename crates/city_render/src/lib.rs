//! Render (documento 02 §3, regla 7): observa el estado autoritativo sin mutarlo.

pub mod roads;

use bevy::prelude::*;
use city_stream::{LayerShown, ParcelLayerRoot, PortalPart, PortalPartKind, RoomVolume, StructActive, StructMesh, StructSyncSet};

pub struct CityRenderPlugin;

impl Plugin for CityRenderPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            PostUpdate,
            (apply_struct_mesh_visibility, apply_layer_visibility, hide_room_volumes, add_debris_visuals, door_materials)
                .after(StructSyncSet)
                .before(bevy::camera::visibility::VisibilitySystems::VisibilityPropagate),
        );
    }
}

/// Un nodo `Collapsed` queda oculto en todas las capas (LOD0, LOD1, interior). El LOD lo decide la
/// visibilidad de la raíz de capa ([`apply_layer_visibility`]).
pub fn apply_struct_mesh_visibility(mut q: Query<(&StructActive, &mut Visibility), (With<StructMesh>, Changed<StructActive>)>) {
    for (active, mut vis) in &mut q {
        let want = if active.0 { Visibility::Inherited } else { Visibility::Hidden };
        if *vis != want {
            *vis = want;
        }
    }
}

/// Capa de parcela (`.glb`) visible según la selección de LOD/interior. La de colisión nunca es visible.
pub fn apply_layer_visibility(
    mut q: Query<(&LayerShown, &mut Visibility), (With<ParcelLayerRoot>, Changed<LayerShown>)>,
) {
    for (shown, mut vis) in &mut q {
        let want = if shown.0 { Visibility::Inherited } else { Visibility::Hidden };
        if *vis != want {
            *vis = want;
        }
    }
}

/// Los volúmenes de habitación son datos de oclusión, no geometría visible (documento 04 §5).
pub fn hide_room_volumes(mut q: Query<&mut Visibility, Added<RoomVolume>>) {
    for mut vis in &mut q {
        *vis = Visibility::Hidden;
    }
}

/// Malla y material de los escombros que crea `city_physics::debris`.
pub fn add_debris_visuals(
    mut commands: Commands,
    mut material: Local<Option<Handle<StandardMaterial>>>,
    mut meshes: Option<ResMut<Assets<Mesh>>>,
    mut materials: Option<ResMut<Assets<StandardMaterial>>>,
    q: Query<(Entity, &city_stream::Debris), Added<city_stream::Debris>>,
) {
    let (Some(meshes), Some(materials)) = (meshes.as_deref_mut(), materials.as_deref_mut()) else { return };
    let mat = material
        .get_or_insert_with(|| {
            materials.add(StandardMaterial { base_color: Color::srgb(0.55, 0.53, 0.5), perceptual_roughness: 1.0, ..default() })
        })
        .clone();
    for (e, d) in &q {
        commands.entity(e).insert((Mesh3d(meshes.add(Cuboid::from_size(Vec3::from_array(d.size)))), MeshMaterial3d(mat.clone())));
    }
}

/// Material provisional de puerta (hoja y marco) para distinguirla de los muros.
pub fn door_materials(
    mut commands: Commands,
    mut material: Local<Option<Handle<StandardMaterial>>>,
    mut materials: Option<ResMut<Assets<StandardMaterial>>>,
    parts: Query<(&PortalPart, &Children), Added<PortalPart>>,
    prims: Query<(), With<Mesh3d>>,
) {
    let Some(materials) = materials.as_deref_mut() else { return };
    for (part, children) in &parts {
        if !matches!(part.kind, PortalPartKind::Leaf | PortalPartKind::Frame) {
            continue;
        }
        let mat = material
            .get_or_insert_with(|| {
                materials.add(StandardMaterial { base_color: Color::srgb(0.45, 0.28, 0.14), perceptual_roughness: 0.8, ..default() })
            })
            .clone();
        for c in children.iter().filter(|c| prims.contains(*c)) {
            commands.entity(c).insert(MeshMaterial3d(mat.clone()));
        }
    }
}
