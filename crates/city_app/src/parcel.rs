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

/// Crea la raíz de la parcela y una entidad por `.glb` de `parcels/<carpeta>`. Devuelve la raíz.
pub fn spawn_parcel(commands: &mut Commands, assets: &AssetServer, parcel: &ParcelSim, height_m: f32) -> Entity {
    spawn_parcel_from(commands, assets, parcel, &parcel_asset_dir(&parcel.placement), height_m)
}

/// Igual que [`spawn_parcel`], con los `.glb` en `dir` (relativa a `assets/`).
pub fn spawn_parcel_from(commands: &mut Commands, assets: &AssetServer, parcel: &ParcelSim, dir: &str, height_m: f32) -> Entity {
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

/// Entidad raíz de cada parcela instanciada.
#[derive(Resource, Debug, Default)]
pub struct ParcelRoots(pub std::collections::BTreeMap<ParcelId, Entity>);

/// Carpeta raíz de los assets (`assets/`).
#[derive(Resource, Debug, Clone)]
pub struct AssetsRoot(pub std::path::PathBuf);

/// Recorre `assets/parcels/*/manifest.toml` y devuelve las parcelas válidas. Las inválidas se
/// registran como aviso y se omiten.
pub fn build_catalog(assets_root: &std::path::Path) -> city_stream::ParcelCatalog {
    let mut cat = city_stream::ParcelCatalog::default();
    let Ok(dirs) = std::fs::read_dir(assets_root.join("parcels")) else { return cat };
    let mut dirs: Vec<_> = dirs.flatten().collect();
    dirs.sort_by_key(|d| d.file_name());
    for d in dirs {
        let folder = d.file_name().to_string_lossy().into_owned();
        let Ok(text) = std::fs::read_to_string(d.path().join("manifest.toml")) else { continue };
        match catalog_entry(assets_root, &folder, &text) {
            Ok(entry) => {
                cat.0.insert(entry.placement.id(), entry);
            }
            Err(e) => warn!("parcela {folder} omitida: {e}"),
        }
    }
    cat
}

fn catalog_entry(assets_root: &std::path::Path, folder: &str, text: &str) -> Result<city_stream::CatalogEntry, String> {
    let m = city_proto::ParcelManifest::from_toml(text).map_err(|e| e.to_string())?;
    match city_procgen::expand_manifest(&m).map_err(|e| e.to_string())? {
        None => {
            let placement = m.validate(folder).map_err(|e| e.to_string())?;
            Ok(city_stream::CatalogEntry { folder: folder.into(), placement, asset_dir: format!("parcels/{folder}"), height_m: PILOT_HEIGHT_M })
        }
        Some((full, g)) => {
            // Se valida el manifiesto completo: los portales los genera city_procgen.
            let placement = full.validate(folder).map_err(|e| e.to_string())?;
            let rel = format!("generated/{folder}");
            write_generated(&assets_root.join(&rel), &g).map_err(|e| format!("{rel}: {e}"))?;
            Ok(city_stream::CatalogEntry { folder: folder.into(), placement, asset_dir: rel, height_m: g.height_m })
        }
    }
}

/// Escribe los `.glb` generados (solo los que cambian, para no invalidar la caché de assets).
fn write_generated(dir: &std::path::Path, g: &city_procgen::Generated) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    for (name, bytes) in city_procgen::FILES.iter().zip(&g.files) {
        let path = dir.join(name);
        if std::fs::read(&path).ok().as_deref() != Some(bytes.as_slice()) {
            std::fs::write(&path, bytes)?;
        }
    }
    Ok(())
}

/// Estado inicial de una parcela desde su manifiesto.
pub fn load_parcel_sim(assets_root: &std::path::Path, folder: &str) -> Result<ParcelSim, String> {
    let path = assets_root.join("parcels").join(folder).join("manifest.toml");
    let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let m = city_proto::ParcelManifest::from_toml(&text).map_err(|e| e.to_string())?;
    // Parcela procedural: nodos y portales generados (documento 03 §4).
    let m = match city_procgen::expand_manifest(&m).map_err(|e| e.to_string())? {
        Some((full, _)) => full,
        None => m,
    };
    ParcelSim::from_manifest(&m, folder).map_err(|e| e.to_string())
}

/// Atiende [`city_stream::LoadParcel`] y [`city_stream::UnloadParcel`].
#[allow(clippy::too_many_arguments)]
pub fn apply_streaming(
    mut commands: Commands,
    assets: Res<AssetServer>,
    root: Res<AssetsRoot>,
    catalog: Res<city_stream::ParcelCatalog>,
    mut cache: ResMut<city_stream::ParcelStateCache>,
    mut loaded: ResMut<city_stream::LoadedParcels>,
    mut roots: ResMut<ParcelRoots>,
    mut to_load: MessageReader<city_stream::LoadParcel>,
    mut to_unload: MessageReader<city_stream::UnloadParcel>,
    debris: Query<(Entity, &city_stream::Debris, &Transform)>,
    mut debris_cache: ResMut<city_stream::DebrisCache>,
) {
    for city_stream::UnloadParcel(id) in to_unload.read() {
        if let Some(sim) = loaded.0.remove(id) {
            cache.0.insert(*id, sim);
        }
        // Escombros de la parcela: a la caché, con su posición (decisión 2.20).
        let mut kept = Vec::new();
        for (e, d, t) in &debris {
            if d.parcel == *id {
                kept.push(city_physics::debris::debris_record(d, t));
                commands.entity(e).despawn();
            }
        }
        if !kept.is_empty() {
            debris_cache.0.entry(*id).or_default().extend(kept);
        }
        if let Some(e) = roots.0.remove(id) {
            retire_parcel(&mut commands, e);
        }
        info!("parcela descargada: {id:?}");
    }
    for city_stream::LoadParcel(id) in to_load.read() {
        if loaded.0.contains_key(id) {
            continue;
        }
        let Some(entry) = catalog.0.get(id) else { continue };
        let sim = match cache.0.remove(id) {
            Some(s) => s,
            None => match load_parcel_sim(&root.0, &entry.folder) {
                Ok(s) => s,
                Err(e) => {
                    error!("no se pudo cargar {}: {e}", entry.folder);
                    continue;
                }
            },
        };
        roots.0.insert(*id, spawn_parcel_from(&mut commands, &assets, &sim, &entry.asset_dir, entry.height_m));
        loaded.0.insert(*id, sim);
        for r in debris_cache.0.remove(id).unwrap_or_default() {
            city_physics::debris::spawn_saved_debris(&mut commands, &r);
        }
        info!("parcela cargada: {}", entry.folder);
    }
}

/// Parcela retirada pendiente de eliminar: se oculta al instante y se elimina cuando Avian ha
/// terminado de construir sus colisionadores. Eliminarla antes provoca que Avian inserte
/// componentes en entidades ya eliminadas (fallo observado en el test de streaming).
#[derive(Component, Debug)]
pub struct Retired;

/// Retira la parcela con raíz `root` (ver [`Retired`]). Sus capas dejan de ser
/// `ParcelLayerRoot` en el mismo instante: así no generan escombros ni se cuentan como cargadas
/// cuando el estado de la parcela cambia (p. ej., la recarga con F9 aplica los colapsos
/// guardados sobre el mismo `ParcelId`).
pub fn retire_parcel(commands: &mut Commands, root: Entity) {
    commands.entity(root).insert((Retired, Visibility::Hidden)).queue(|mut e: EntityWorldMut| {
        let kids: Vec<Entity> = e.get::<Children>().map(|c| c.to_vec()).unwrap_or_default();
        e.world_scope(|w| {
            for k in kids {
                if let Ok(mut ke) = w.get_entity_mut(k) {
                    ke.remove::<(city_stream::ParcelLayerRoot, city_stream::LayerShown)>();
                }
            }
        });
    });
}

/// Elimina las parcelas retiradas cuya capa de colisión ya no tiene construcción pendiente.
pub fn despawn_retired(
    mut commands: Commands,
    retired: Query<(Entity, &Children), With<Retired>>,
    pending: Query<(), With<avian3d::prelude::ColliderConstructorHierarchy>>,
) {
    for (root, children) in &retired {
        if children.iter().all(|c| !pending.contains(c)) {
            commands.entity(root).despawn();
        }
    }
}
