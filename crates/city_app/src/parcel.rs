//! Instanciación de una parcela a partir de sus `.glb` (documento 04 §3).

use bevy::gltf::GltfAssetLabel;
use bevy::prelude::*;
use bevy::world_serialization::WorldInstanceReady;
use city_sim::ParcelSim;
use city_stream::{LayerReady, ParcelBounds, ParcelLayer, ParcelLayerRoot};
use city_types::*;

/// Altura envolvente del piloto para la distancia de LOD (3 plantas de 3,5 m; tools/blender/pilot_build.py).
pub const PILOT_HEIGHT_M: f32 = 10.5;

/// Transform de la parcela: centro de la huella, cota base, giro según `facing` (documento 03 §1.3).
pub fn parcel_transform(p: &ParcelPlacement) -> Transform {
    let c = p.center_m();
    Transform::from_xyz(c[0] as f32, 0.0, c[1] as f32)
        .with_rotation(Quat::from_rotation_y(p.facing.yaw_degrees().to_radians()))
}

/// Ruta de la carpeta de la parcela relativa a la raíz de assets.
pub fn parcel_asset_dir(p: &ParcelPlacement) -> String {
    format!("parcels/{}", parcel_folder_name(p.district, p.module))
}

/// Crea la raíz de la parcela y una entidad por `.glb`. Devuelve la raíz.
pub fn spawn_parcel(commands: &mut Commands, assets: &AssetServer, parcel: &ParcelSim, height_m: f32) -> Entity {
    let dir = parcel_asset_dir(&parcel.placement);
    let root = commands
        .spawn((
            Name::new(parcel_folder_name(parcel.placement.district, parcel.placement.module)),
            ParcelBounds { parcel: parcel.id, height_m },
            parcel_transform(&parcel.placement),
            Visibility::default(),
        ))
        .id();
    for layer in ParcelLayer::ALL {
        let scene = assets.load(GltfAssetLabel::Scene(0).from_asset(format!("{dir}/{}", layer.file_name())));
        let mut e = commands.spawn((
            Name::new(layer.file_name()),
            ParcelLayerRoot { parcel: parcel.id, layer },
            WorldAssetRoot(scene),
            Transform::default(),
            Visibility::default(),
            ChildOf(root),
        ));
        if layer == ParcelLayer::Collision {
            e.insert(city_physics::collision_layer_components());
        }
    }
    root
}

/// Marca [`LayerReady`] cuando la instancia del `.glb` está completa.
pub fn on_world_instance_ready(ev: On<WorldInstanceReady>, mut commands: Commands, roots: Query<&ParcelLayerRoot>) {
    if let Ok(r) = roots.get(ev.entity) {
        info!("capa lista: {:?} {}", r.parcel, r.layer.file_name());
        commands.entity(ev.entity).insert(LayerReady);
    }
}
