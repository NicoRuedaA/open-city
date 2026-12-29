//! Carga y descarga de parcelas por chunk (documento 06 §1: streaming de una cuadrícula de 4 × 4
//! chunks). Este módulo decide qué chunks están activos y emite [`LoadParcel`] / [`UnloadParcel`];
//! `city_app` instancia o retira las entidades. El estado de una parcela descargada se conserva en
//! [`ParcelStateCache`] para que sus colapsos y puertas persistan al volver a cargarla.
//! Radios provisionales (docs/DECISIONES_FASE1.md §4).

use crate::{ActiveChunks, LoadedParcels, ViewerPos};
use bevy_ecs::prelude::*;
use city_sim::ParcelSim;
use city_types::*;
use std::collections::BTreeMap;

/// Radio de carga (m): distancia en planta del observador al cuadrado del chunk.
pub const LOAD_RADIUS_M: f32 = 256.0;
/// Radio de descarga (m): histéresis de 32 m sobre el de carga.
pub const UNLOAD_RADIUS_M: f32 = 288.0;

/// Parcela disponible en disco.
#[derive(Debug, Clone)]
pub struct CatalogEntry {
    /// Carpeta bajo `parcels/` de la ciudad.
    pub folder: String,
    pub placement: ParcelPlacement,
    /// Carpeta de los `.glb` relativa a `assets/`: `parcels/<folder>` (manual) o
    /// `generated/<folder>` (procedural, escrita por `city_procgen` al crear el catálogo).
    pub asset_dir: String,
    /// Altura envolvente sobre la cota base (m), para la distancia de LOD.
    pub height_m: f32,
}

/// Parcelas disponibles, por id.
#[derive(Resource, Debug, Default, Clone)]
pub struct ParcelCatalog(pub BTreeMap<ParcelId, CatalogEntry>);

/// Estado de las parcelas descargadas (caché de deltas, documento 02 §2).
#[derive(Resource, Debug, Default, Clone)]
pub struct ParcelStateCache(pub BTreeMap<ParcelId, ParcelSim>);

#[derive(Message, Debug, Clone, Copy, PartialEq, Eq)]
pub struct LoadParcel(pub ParcelId);

#[derive(Message, Debug, Clone, Copy, PartialEq, Eq)]
pub struct UnloadParcel(pub ParcelId);

/// Distancia en planta (m) de `p` al cuadrado del chunk.
pub fn distance_to_chunk(c: ChunkCoord, p: [f64; 3]) -> f32 {
    let o = c.origin_m();
    let s = CHUNK_SIZE_M as f64;
    let dx = (o[0] - p[0]).max(p[0] - (o[0] + s)).max(0.0);
    let dz = (o[1] - p[2]).max(p[2] - (o[1] + s)).max(0.0);
    (dx * dx + dz * dz).sqrt() as f32
}

/// Chunks que deben quedar activos: los ya activos a ≤ [`UNLOAD_RADIUS_M`] y los nuevos a
/// ≤ [`LOAD_RADIUS_M`]. Solo se consideran chunks con alguna parcela en el catálogo.
pub fn wanted_chunks<'a>(
    candidates: impl IntoIterator<Item = ChunkCoord>,
    active: &'a ActiveChunks,
    viewer: [f64; 3],
) -> impl Iterator<Item = ChunkCoord> + 'a {
    let list: Vec<ChunkCoord> = candidates.into_iter().collect();
    list.into_iter().filter(move |c| {
        let d = distance_to_chunk(*c, viewer);
        d <= LOAD_RADIUS_M || (active.0.contains(c) && d <= UNLOAD_RADIUS_M)
    })
}

pub fn update_streaming(
    viewer: Res<ViewerPos>,
    catalog: Res<ParcelCatalog>,
    loaded: Res<LoadedParcels>,
    mut active: ResMut<ActiveChunks>,
    mut load: MessageWriter<LoadParcel>,
    mut unload: MessageWriter<UnloadParcel>,
    mut last_viewer: Local<Option<[f64; 3]>>,
    mut chunks: Local<std::collections::BTreeSet<ChunkCoord>>,
    mut wanted: Local<std::collections::BTreeSet<ChunkCoord>>,
) {
    // Los radios son de 256/288 m: recomputar los chunks activos (con sus
    // asignaciones) cada fotograma no aporta nada si el observador apenas
    // se ha movido. Los mensajes de carga/descarga sí se emiten siempre,
    // para que una carga fallida se reintente.
    let moved = last_viewer.is_none_or(|p| {
        (viewer.0[0] - p[0]).powi(2) + (viewer.0[2] - p[2]).powi(2) >= 1.0
    });
    // También si hay casas nuevas: las de un territorio entran y salen del catálogo.
    if moved || catalog.is_changed() {
        *last_viewer = Some(viewer.0);
        chunks.clear();
        chunks.extend(catalog.0.values().map(|e| e.placement.owner_chunk()));
        wanted.clear();
        wanted.extend(wanted_chunks(chunks.iter().copied(), &active, viewer.0));
        if *wanted != active.0 {
            active.0.clone_from(&wanted);
        }
    }
    for (id, e) in &catalog.0 {
        let want = active.0.contains(&e.placement.owner_chunk());
        let has = loaded.0.contains_key(id);
        if want && !has {
            load.write(LoadParcel(*id));
        } else if !want && has {
            unload.write(UnloadParcel(*id));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hysteresis() {
        let c = ChunkCoord::new(0, 0); // x, z ∈ [0, 64]
        let mut active = ActiveChunks::default();
        let at = |x: f64| [x, 0.0, 32.0];
        assert_eq!(distance_to_chunk(c, at(32.0)), 0.0);
        assert_eq!(distance_to_chunk(c, at(64.0 + 270.0)), 270.0);
        // A 270 m: fuera del radio de carga, no se activa.
        assert_eq!(wanted_chunks([c], &active, at(334.0)).count(), 0);
        // A 250 m se activa; una vez activo, a 270 m sigue activo y a 300 m se desactiva.
        assert_eq!(wanted_chunks([c], &active, at(314.0)).count(), 1);
        active.0.insert(c);
        assert_eq!(wanted_chunks([c], &active, at(334.0)).count(), 1);
        assert_eq!(wanted_chunks([c], &active, at(364.0)).count(), 0);
    }
}
