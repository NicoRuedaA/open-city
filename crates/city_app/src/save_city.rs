//! Los edificios en la partida guardada (documento 03 §6).
//!
//! Al guardar se escribe el estado de cada edificio tocado, esté cargado o en la caché del
//! streaming, en el registro de su chunk (`ParcelPlacement::owner_chunk`). Al cargar se rehacen
//! todos los que cambian: los que tienen daño en la partida y los que lo tienen ahora, que vuelven
//! a como estaban. Los que no están cargados se dejan listos en la caché y aparecerán así cuando
//! el streaming los traiga.

use crate::config::{DestructionConfig, SimConfig};
use crate::parcel::{load_parcel_sim, retire_parcel, spawn_parcel_from, CityRoot, ParcelRoots};
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use city_physics::character::PlayerCharacter;
use city_physics::debris::{debris_record, spawn_saved_debris, FallingPiece};
use city_proto::ChunkSave;
use city_sim::{replay_chunk_log, ParcelSim};
use city_stream::{BlastBreaks, DamageMark, Debris, DebrisCache, LoadedParcels, ParcelCatalog, ParcelStateCache, RubbleMound};
use city_types::*;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// Un edificio como tiene que quedar.
#[derive(Debug, Clone)]
pub struct SavedParcel {
    pub sim: ParcelSim,
    pub debris: Vec<DebrisRecord>,
}

/// Un [`ChunkSave`] por cada chunk con edificios cambiados.
pub fn capture<'a>(parcels: impl Iterator<Item = &'a ParcelSim>, debris: impl Iterator<Item = DebrisRecord>) -> Vec<ChunkSave> {
    let mut chunks: BTreeMap<ChunkCoord, ChunkSave> = BTreeMap::new();
    let mut owner: BTreeMap<ParcelId, ChunkCoord> = BTreeMap::new();
    for p in parcels {
        let chunk = p.placement.owner_chunk();
        for delta in p.changes() {
            owner.insert(p.id, chunk);
            let save = chunks.entry(chunk).or_insert_with(|| ChunkSave { log: ChunkDeltaLog::new(chunk), debris: Vec::new() });
            // Es el estado de ahora, no la historia: el instante de cada golpe no consta.
            if let Err(e) = save.log.push(0, DeltaOrigin::Local, delta, p.structural_hash) {
                error!("dos edificios con el mismo identificador: {e:?}");
            }
        }
    }
    for d in debris {
        // Sin dueño: trozos de farolas, coches y demás, que no se guardan.
        if let Some(save) = owner.get(&d.parcel_id).and_then(|c| chunks.get_mut(c)) {
            save.debris.push(d);
        }
    }
    chunks.into_values().collect()
}

/// Rehace desde su manifiesto los edificios de la partida. Los que hayan cambiado de estructura
/// desde que se guardó se descartan enteros; los demás no se ven afectados. Vale cualquier
/// reparto por archivos: las partidas viejas lo llevaban todo en `chunk_0_0`.
pub fn rebuild(saves: &[ChunkSave], catalog: &ParcelCatalog, assets: &Path, cfg: SimConfig, tuning: &DestructionConfig) -> BTreeMap<ParcelId, SavedParcel> {
    let ids: BTreeSet<ParcelId> = saves.iter().flat_map(|s| s.log.records.iter().map(|r| r.delta.parcel_id())).collect();
    let chunks: BTreeMap<ParcelId, ChunkCoord> = saves.iter().flat_map(|s| s.log.records.iter().map(|r| (r.delta.parcel_id(), s.log.chunk))).collect();
    let mut sims: BTreeMap<ParcelId, ParcelSim> = BTreeMap::new();
    for id in ids {
        if let Some(sim) = pristine(id, chunks.get(&id).copied(), catalog, assets, tuning) {
            sims.insert(id, sim);
        }
    }
    for s in saves {
        let report = replay_chunk_log(&s.log, &mut sims, cfg.damaged_hp_ratio);
        for (id, reason, n) in &report.discarded {
            warn!("{n} cambios de {id:?} descartados: {reason:?}");
            sims.remove(id);
        }
        for (seq, e) in &report.errors {
            warn!("cambio {seq} sin aplicar: {e}");
        }
    }
    let mut out: BTreeMap<ParcelId, SavedParcel> = sims.into_iter().map(|(id, sim)| (id, SavedParcel { sim, debris: Vec::new() })).collect();
    for d in saves.iter().flat_map(|s| &s.debris) {
        if let Some(p) = out.get_mut(&d.parcel_id) {
            p.debris.push(*d);
        }
    }
    out
}

/// El edificio recién construido. `chunk`: en qué trozo de ciudad está, si no lo dice el catálogo.
fn pristine(id: ParcelId, chunk: Option<ChunkCoord>, catalog: &ParcelCatalog, assets: &Path, tuning: &DestructionConfig) -> Option<ParcelSim> {
    let entry = catalog.0.get(&id);
    // Las casas del territorio no están en el catálogo hasta que alguien se acerca, ni tienen carpeta.
    if entry.is_none_or(|e| e.asset_dir.contains("://")) {
        let chunk = entry.map(|e| e.placement.owner_chunk()).or(chunk)?;
        let mut sim = crate::territory::pristine(id, (chunk.x.div_euclid(DISTRICT_SIZE_CHUNKS), chunk.z.div_euclid(DISTRICT_SIZE_CHUNKS)))?;
        sim.graph.set_stability(tuning.stability);
        return Some(sim);
    }
    let entry = entry?;
    match load_parcel_sim(assets, &entry.folder) {
        Ok(mut sim) => {
            sim.graph.set_stability(tuning.stability);
            Some(sim)
        }
        Err(e) => {
            error!("no se pudo rehacer {}: {e}", entry.folder);
            None
        }
    }
}

/// Todo lo que forma el estado de los edificios en marcha.
#[derive(SystemParam)]
pub struct City<'w, 's> {
    parcels: ResMut<'w, LoadedParcels>,
    cache: ResMut<'w, ParcelStateCache>,
    debris_cache: ResMut<'w, DebrisCache>,
    roots: ResMut<'w, ParcelRoots>,
    blast: ResMut<'w, BlastBreaks>,
    catalog: Res<'w, ParcelCatalog>,
    folder: Res<'w, CityRoot>,
    assets: Res<'w, AssetServer>,
    cfg: Res<'w, SimConfig>,
    tuning: Res<'w, DestructionConfig>,
    debris: Query<'w, 's, (Entity, &'static Debris, &'static Transform), Without<PlayerCharacter>>,
    marks: Query<'w, 's, (Entity, &'static DamageMark)>,
    mounds: Query<'w, 's, (Entity, &'static RubbleMound)>,
    falling: Query<'w, 's, (Entity, &'static FallingPiece)>,
}

impl City<'_, '_> {
    pub fn capture(&self) -> Vec<ChunkSave> {
        let live = self.debris.iter().map(|(_, d, t)| debris_record(d, t));
        capture(self.parcels.0.values().chain(self.cache.0.values()), live.chain(self.debris_cache.0.values().flatten().copied()))
    }

    /// Deja la ciudad como en `saves`. Devuelve cuántos edificios quedan con cambios.
    pub fn restore(&mut self, commands: &mut Commands, saves: &[ChunkSave]) -> usize {
        let mut saved = rebuild(saves, &self.catalog, &self.folder.0, *self.cfg, &self.tuning);
        let damaged = saved.len();
        // Los tocados ahora también se rehacen, aunque la partida no los nombre.
        let touched = self.parcels.0.values().chain(self.cache.0.values()).filter(|p| !p.changes().is_empty()).map(|p| p.id);
        let all: BTreeSet<ParcelId> = touched.chain(saved.keys().copied()).collect();

        let debris = self.debris.iter().map(|(e, d, _)| (e, d.parcel));
        let marks = self.marks.iter().map(|(e, m)| (e, m.parcel));
        let mounds = self.mounds.iter().map(|(e, m)| (e, m.parcel));
        let falling = self.falling.iter().map(|(e, f)| (e, f.parcel));
        for (e, _) in debris.chain(marks).chain(mounds).chain(falling).filter(|(_, p)| all.contains(p)) {
            commands.entity(e).despawn();
        }
        self.blast.0.retain(|(p, _), _| !all.contains(p));

        for id in all {
            self.cache.0.remove(&id);
            self.debris_cache.0.remove(&id);
            let target = saved.remove(&id);
            if let Some(t) = &target {
                crate::wall_marks::mark_loaded(commands, &t.sim);
            }
            if self.parcels.0.remove(&id).is_none() {
                // Sin cargar: si queda intacto, el streaming lo leerá del manifiesto.
                if let Some(t) = target {
                    self.cache.0.insert(id, t.sim);
                    self.debris_cache.0.insert(id, t.debris);
                }
                continue;
            }
            if let Some(root) = self.roots.0.remove(&id) {
                retire_parcel(commands, root);
            }
            let Some(t) = target.or_else(|| Some(SavedParcel { sim: pristine(id, None, &self.catalog, &self.folder.0, &self.tuning)?, debris: Vec::new() })) else { continue };
            let (mut sim, entry) = (t.sim, &self.catalog.0[&id]);
            // Las oleadas, después de reproducir: el derrumbe guardado sale hecho, no otra vez.
            sim.graph.set_wave_ticks(self.tuning.wave_ticks);
            self.roots.0.insert(id, spawn_parcel_from(commands, &self.assets, &sim, &entry.asset_dir, entry.height_m));
            self.parcels.0.insert(id, sim);
            for d in &t.debris {
                spawn_saved_debris(commands, d);
            }
        }
        damaged
    }
}
