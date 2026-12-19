//! Render (documento 02 §3, regla 7): observa el estado autoritativo sin mutarlo.

pub mod meshy;
pub mod plaza;
pub mod roads;

use bevy::prelude::*;
use bevy::camera::primitives::Aabb;
use city_stream::{
    LayerShown, NavLinkEnd, ParcelLayerRoot, ParcelOf, PortalPart, PortalPartKind, RoomVisible, RoomVolume, StructActive,
    StructMesh, StructSyncSet, WorldAabb, WorldPoint,
};

pub struct CityRenderPlugin;

impl Plugin for CityRenderPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (compute_world_bounds, meshy::lod_swap));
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
/// Visible = nodo no colapsado (si es estructural) y habitación visible (si es contenido interior,
/// oclusión Etapa 1).
pub fn apply_struct_mesh_visibility(
    mut q: Query<
        (Option<&StructActive>, Option<&RoomVisible>, &mut Visibility),
        (Or<(With<StructMesh>, With<RoomVisible>)>, Or<(Changed<StructActive>, Changed<RoomVisible>)>),
    >,
) {
    for (active, room, mut vis) in &mut q {
        let show = active.is_none_or(|a| a.0) && room.is_none_or(|r| r.0);
        let want = if show { Visibility::Inherited } else { Visibility::Hidden };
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
    prims: Query<&MeshMaterial3d<StandardMaterial>, With<Mesh3d>>,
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
        for c in children.iter() {
            // Solo si la primitiva no trae material propio (blanco por defecto de glTF):
            // las parcelas importadas ya colorean marco y hoja.
            let own = prims.get(c).ok().and_then(|h| materials.get(&h.0)).is_some_and(|m| m.base_color != Color::WHITE);
            if prims.contains(c) && !own {
                commands.entity(c).insert(MeshMaterial3d(mat.clone()));
            }
        }
    }
}

/// Cajas y puntos en coordenadas de mundo para la oclusión de Etapa 1 (`city_stream::occlusion`).
/// Usa el `Aabb` de las primitivas (lo calcula Bevy al cargar la malla) y su `GlobalTransform`.
pub fn compute_world_bounds(
    mut commands: Commands,
    boxes: Query<(Entity, &Children), (Or<(With<RoomVolume>, With<ParcelOf>)>, Without<WorldAabb>)>,
    points: Query<(Entity, &GlobalTransform), (With<NavLinkEnd>, Changed<GlobalTransform>)>,
    prims: Query<(&Aabb, &GlobalTransform)>,
) {
    for (e, children) in &boxes {
        let mut min = Vec3::splat(f32::INFINITY);
        let mut max = Vec3::splat(f32::NEG_INFINITY);
        for (aabb, gt) in children.iter().filter_map(|c| prims.get(c).ok()) {
            let (c, h) = (Vec3::from(aabb.center), Vec3::from(aabb.half_extents));
            for i in 0..8 {
                let corner = c + h * Vec3::new([-1., 1.][i & 1], [-1., 1.][(i >> 1) & 1], [-1., 1.][(i >> 2) & 1]);
                let w = gt.transform_point(corner);
                min = min.min(w);
                max = max.max(w);
            }
        }
        if min.x.is_finite() {
            commands.entity(e).insert(WorldAabb { min: min.to_array(), max: max.to_array() });
        }
    }
    for (e, gt) in &points {
        commands.entity(e).insert(WorldPoint(gt.translation().to_array()));
    }
}
