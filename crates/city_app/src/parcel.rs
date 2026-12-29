//! Instanciación de una parcela a partir de sus `.glb` (documento 04 §3).

use bevy::gltf::GltfAssetLabel;
use bevy::prelude::*;
use bevy::world_serialization::WorldInstanceReady;
use city_sim::ParcelSim;
use city_stream::{LayerReady, ParcelBounds, ParcelLayer, ParcelLayerRoot, ViewerPos};
use city_types::*;
use std::collections::VecDeque;

/// Altura envolvente del piloto para la distancia de LOD (3 plantas de 3,5 m; tools/blender/pilot_build.py).
pub const PILOT_HEIGHT_M: f32 = 10.5;

/// Transform de la parcela: centro de la huella, a la altura del suelo de su puerta, giro según
/// `facing` (documento 03 §1.3).
pub fn parcel_transform(p: &ParcelPlacement) -> Transform {
    let c = p.center_m();
    Transform::from_xyz(c[0] as f32, crate::city::current().parcel_base(p), c[1] as f32)
        .with_rotation(Quat::from_rotation_y(p.facing.yaw_degrees().to_radians()))
}

/// Ruta de la carpeta de la parcela relativa a la de la ciudad.
pub fn parcel_asset_dir(p: &ParcelPlacement) -> String {
    format!("parcels/{}", parcel_folder_name(p.district, p.module))
}

/// Crea la raíz de la parcela y una entidad por `.glb` de `parcels/<carpeta>`. Devuelve la raíz.
pub fn spawn_parcel(commands: &mut Commands, assets: &AssetServer, parcel: &ParcelSim, height_m: f32) -> Entity {
    spawn_parcel_from(commands, assets, parcel, &parcel_asset_dir(&parcel.placement), height_m)
}

/// Igual que [`spawn_parcel`], con los `.glb` en `dir` (relativa a la carpeta de la ciudad).
pub fn spawn_parcel_from(commands: &mut Commands, assets: &AssetServer, parcel: &ParcelSim, dir: &str, height_m: f32) -> Entity {
    let root = commands
        .spawn((
            Name::new(parcel_folder_name(parcel.placement.district, parcel.placement.module)),
            ParcelBounds { parcel: parcel.id, height_m },
            parcel_transform(&parcel.placement),
            Visibility::default(),
        ))
        .id();
    // Las casas del territorio traen su propia fuente ([`crate::territory::HOUSES`]).
    let dir = if dir.contains("://") { dir.to_owned() } else { format!("{}://{dir}", city_render::plaza::CITY_SOURCE) };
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

/// Carpeta de lo que es del juego (`assets/`).
#[derive(Resource, Debug, Clone)]
pub struct AssetsRoot(pub std::path::PathBuf);

/// Carpeta de la ciudad (`ciudades/<id>/`), con sus parcelas.
#[derive(Resource, Debug, Clone)]
pub struct CityRoot(pub std::path::PathBuf);

/// Recorre `parcels/*/manifest.toml` de la ciudad y devuelve las parcelas válidas. Las inválidas se
/// registran como aviso y se omiten.
pub fn build_catalog(city_root: &std::path::Path) -> city_stream::ParcelCatalog {
    let mut cat = city_stream::ParcelCatalog::default();
    let Ok(dirs) = std::fs::read_dir(city_root.join("parcels")) else { return cat };
    let mut dirs: Vec<_> = dirs.flatten().collect();
    dirs.sort_by_key(|d| d.file_name());
    for d in dirs {
        let folder = d.file_name().to_string_lossy().into_owned();
        // Con el municipio entero, los distritos a mano que se quitan se llevan sus parcelas.
        let gone = city_types::parse_parcel_folder_name(&folder).is_some_and(|(d, _)| crate::city::current().extent.as_ref().is_some_and(|e| e.without.contains(&[d.x, d.z])));
        if gone {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(d.path().join("manifest.toml")) else { continue };
        match catalog_entry(city_root, &folder, &text) {
            Ok(entry) => {
                cat.0.insert(entry.placement.id(), entry);
            }
            Err(e) => warn!("parcela {folder} omitida: {e}"),
        }
    }
    cat
}

fn catalog_entry(city_root: &std::path::Path, folder: &str, text: &str) -> Result<city_stream::CatalogEntry, String> {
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
            write_generated(&city_root.join(&rel), &g).map_err(|e| format!("{rel}: {e}"))?;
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
pub fn load_parcel_sim(city_root: &std::path::Path, folder: &str) -> Result<ParcelSim, String> {
    let path = city_root.join("parcels").join(folder).join("manifest.toml");
    let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let m = city_proto::ParcelManifest::from_toml(&text).map_err(|e| e.to_string())?;
    // Parcela procedural: nodos y portales generados (documento 03 §4).
    let m = match city_procgen::expand_manifest(&m).map_err(|e| e.to_string())? {
        Some((full, _)) => full,
        None => m,
    };
    ParcelSim::from_manifest(&m, folder).map_err(|e| e.to_string())
}

/// Parcelas que entran/salen por fotograma como mucho. Cargar una parcela
/// es trabajo síncrono en el hilo principal (leer y expandir el manifiesto)
/// más cinco escenas GLB que instanciar y subir a GPU; al cruzar un borde
/// de chunk pueden pedirse decenas a la vez y eso es un tirón seguro. La
/// cola las reparte entre fotogramas, las más cercanas primero.
const MAX_LOADS_PER_FRAME: usize = 2;
const MAX_UNLOADS_PER_FRAME: usize = 2;

#[derive(Default)]
pub struct StreamingQueue {
    loads: VecDeque<ParcelId>,
    unloads: VecDeque<ParcelId>,
}

/// Atiende [`city_stream::LoadParcel`] y [`city_stream::UnloadParcel`],
/// con presupuesto por fotograma (ver [`MAX_LOADS_PER_FRAME`]).
#[allow(clippy::too_many_arguments)]
pub fn apply_streaming(
    mut commands: Commands,
    assets: Res<AssetServer>,
    root: Res<CityRoot>,
    catalog: Res<city_stream::ParcelCatalog>,
    mut cache: ResMut<city_stream::ParcelStateCache>,
    mut loaded: ResMut<city_stream::LoadedParcels>,
    mut roots: ResMut<ParcelRoots>,
    mut to_load: MessageReader<city_stream::LoadParcel>,
    mut to_unload: MessageReader<city_stream::UnloadParcel>,
    debris: Query<(Entity, &city_stream::Debris, &Transform)>,
    mut debris_cache: ResMut<city_stream::DebrisCache>,
    viewer: Option<Res<ViewerPos>>,
    mut queue: Local<StreamingQueue>,
    tuning: Option<Res<crate::config::DestructionConfig>>,
) {
    let tuning = tuning.map(|t| t.clone()).unwrap_or_default();
    // `update_streaming` repite la petición cada fotograma hasta que la
    // parcela consta cargada/descargada: la cola deduplica y una petición
    // contraria cancela la encolada.
    for city_stream::UnloadParcel(id) in to_unload.read() {
        queue.loads.retain(|q| q != id);
        if (loaded.0.contains_key(id) || roots.0.contains_key(id)) && !queue.unloads.contains(id) {
            queue.unloads.push_back(*id);
        }
    }
    for city_stream::LoadParcel(id) in to_load.read() {
        queue.unloads.retain(|q| q != id);
        if !loaded.0.contains_key(id) && !queue.loads.contains(id) {
            queue.loads.push_back(*id);
        }
    }
    if let Some(viewer) = viewer.as_deref() {
        let dist2 = |id: &ParcelId| {
            catalog.0.get(id).map_or(f64::MAX, |e| {
                let c = e.placement.center_m();
                (c[0] - viewer.0[0]).powi(2) + (c[1] - viewer.0[2]).powi(2)
            })
        };
        queue.loads.make_contiguous().sort_by(|a, b| dist2(a).total_cmp(&dist2(b)));
    }
    let mut unloaded = 0;
    while unloaded < MAX_UNLOADS_PER_FRAME {
        let Some(id) = queue.unloads.pop_front() else { break };
        unloaded += 1;
        let id = &id;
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
    let mut loaded_now = 0;
    while loaded_now < MAX_LOADS_PER_FRAME {
        let Some(id) = queue.loads.pop_front() else { break };
        loaded_now += 1;
        let id = &id;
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
        let mut sim = sim;
        // Una oleada del derrumbe cada 0,1 s (la simulación va a 64 Hz).
        sim.graph.set_wave_ticks(tuning.wave_ticks);
        sim.graph.set_stability(tuning.stability);
        for n in &sim.loose_nodes {
            warn!("{}: la pieza {} no toca a ninguna otra; se ata a la más cercana", entry.folder, n.0);
        }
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
