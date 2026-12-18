//! Carga real de los `.glb` del piloto sin ventana: instanciación, etiquetado del contrato,
//! selección de LOD y colisionadores Avian creados desde `collision.glb` (documento 04 §3 y §5).

use avian3d::prelude::*;
use bevy::asset::AssetPlugin;
use bevy::camera::visibility::InheritedVisibility;
use bevy::prelude::*;
use city_app::parcel::{on_world_instance_ready, spawn_parcel, PILOT_HEIGHT_M};
use city_proto::ParcelManifest;
use city_sim::ParcelSim;
use city_stream::*;

const ASSETS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets");

fn app_at(viewer: [f64; 3]) -> App {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        AssetPlugin { file_path: ASSETS.into(), ..default() },
        TransformPlugin,
        bevy::mesh::MeshPlugin,
        bevy::image::ImagePlugin::default(),
        bevy::camera::visibility::VisibilityPlugin,
        bevy::world_serialization::WorldSerializationPlugin,
        bevy::gltf::GltfPlugin::default(),
        PhysicsPlugins::default(),
    ))
    .add_plugins((CityStreamPlugin, city_physics::CityPhysicsPlugin, city_render::CityRenderPlugin))
    .add_observer(on_world_instance_ready)
    .insert_resource(ViewerPos(viewer));
    let m = std::fs::read_to_string(format!("{ASSETS}/parcels/d0_0_m01_01/manifest.toml")).unwrap();
    let sim = ParcelSim::from_manifest(&ParcelManifest::from_toml(&m).unwrap(), "d0_0_m01_01").unwrap();
    app.add_systems(Startup, move |mut commands: Commands, assets: Res<AssetServer>, mut parcels: ResMut<LoadedParcels>| {
        spawn_parcel(&mut commands, &assets, &sim, PILOT_HEIGHT_M);
        parcels.0.insert(sim.id, sim.clone());
    });
    app.finish();
    app.cleanup();
    app
}

fn run_until_tagged(app: &mut App) {
    for _ in 0..2000 {
        app.update();
        let w = app.world_mut();
        let n = w.query_filtered::<(), With<LayerTagged>>().iter(w).count();
        let c = w.query_filtered::<(), (With<StructCollider>, With<Collider>)>().iter(w).count();
        if n == ParcelLayer::ALL.len() && c > 0 {
            app.update();
            app.update();
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    panic!("los .glb no terminaron de cargarse");
}

fn shown_layers(app: &mut App) -> Vec<ParcelLayer> {
    let w = app.world_mut();
    let mut v: Vec<_> = w
        .query::<(&ParcelLayerRoot, &InheritedVisibility)>()
        .iter(w)
        .filter(|(_, iv)| iv.get())
        .map(|(r, _)| r.layer)
        .collect();
    v.sort_by_key(|l| l.file_name());
    v
}

#[test]
fn pilot_glb_near_shows_lod0_and_interior_with_29_colliders() {
    let mut app = app_at([32.0, 1.7, 10.0]); // en la acera, a 10 m de la fachada
    run_until_tagged(&mut app);
    assert_eq!(shown_layers(&mut app), vec![ParcelLayer::Lod0, ParcelLayer::Interior]);
    let w = app.world_mut();
    assert_eq!(w.query::<&StructMesh>().iter(w).count(), 40);
    assert_eq!(w.query_filtered::<(), (With<StructCollider>, With<Collider>)>().iter(w).count(), 29);
    assert_eq!(w.query::<&RoomVolume>().iter(w).count(), 3);
    let leaf_col = w.query::<(&PortalPart, Has<Collider>)>().iter(w).filter(|(p, c)| p.kind == PortalPartKind::Col && *c).count();
    assert_eq!(leaf_col, 1, "colisionador de la hoja de la puerta");
}

#[test]
fn pilot_glb_far_shows_only_lod2() {
    let mut app = app_at([32.0, 1.7, -400.0]);
    run_until_tagged(&mut app);
    assert_eq!(shown_layers(&mut app), vec![ParcelLayer::Lod2]);
}
