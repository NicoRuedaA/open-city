//! Reproducción de `ChunkDeltaLog` (documento 03 §6).

use crate::parcel::{ApplyError, ParcelSim};
use city_types::*;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiscardReason {
    /// La huella guardada no coincide con la de la parcela cargada.
    HashMismatch { stored: u64, loaded: u64 },
    /// El log no guarda huella para la parcela.
    MissingHash,
    /// La parcela no está cargada.
    NotLoaded,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ReplayReport {
    pub applied: usize,
    /// Parcelas cuyos registros se descartan (aviso al registro).
    pub discarded: Vec<(ParcelId, DiscardReason, usize)>,
    pub errors: Vec<(u64, ApplyError)>,
    pub cascade_collapses: Vec<(ParcelId, StructuralNodeId)>,
}

/// (1) descarta parcelas con huella distinta; (2) aplica por `seq` ascendente;
/// (3) resuelve todas las cascadas sin presupuesto por tick.
pub fn replay_chunk_log(
    log: &ChunkDeltaLog,
    parcels: &mut BTreeMap<ParcelId, ParcelSim>,
    damaged_hp_ratio: f32,
) -> ReplayReport {
    let mut report = ReplayReport::default();
    let mut accepted: BTreeSet<ParcelId> = BTreeSet::new();
    let mut rejected: BTreeMap<ParcelId, (DiscardReason, usize)> = BTreeMap::new();
    for r in &log.records {
        let pid = r.delta.parcel_id();
        if accepted.contains(&pid) {
            continue;
        }
        if let Some((_, n)) = rejected.get_mut(&pid) {
            *n += 1;
            continue;
        }
        let reason = match (log.stored_hash(pid), parcels.get(&pid)) {
            (_, None) => Some(DiscardReason::NotLoaded),
            (None, Some(_)) => Some(DiscardReason::MissingHash),
            (Some(s), Some(p)) if s != p.structural_hash => {
                Some(DiscardReason::HashMismatch { stored: s, loaded: p.structural_hash })
            }
            _ => None,
        };
        match reason {
            Some(reason) => {
                rejected.insert(pid, (reason, 1));
            }
            None => {
                accepted.insert(pid);
            }
        }
    }
    report.discarded = rejected.into_iter().map(|(p, (r, n))| (p, r, n)).collect();

    let mut records: Vec<&DeltaRecord> = log.records.iter().filter(|r| accepted.contains(&r.delta.parcel_id())).collect();
    records.sort_by_key(|r| r.seq);
    for r in records {
        let p = parcels.get_mut(&r.delta.parcel_id()).expect("aceptada => cargada");
        match p.apply(&r.delta, damaged_hp_ratio) {
            Ok(()) => report.applied += 1,
            Err(e) => report.errors.push((r.seq, e)),
        }
    }
    for pid in accepted {
        let p = parcels.get_mut(&pid).expect("cargada");
        for n in p.graph.resolve_cascades(None) {
            report.cascade_collapses.push((pid, n));
        }
    }
    report
}
