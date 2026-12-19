//! Persistencia y red mediante deltas (documento 03 §6).

use crate::{coords::ChunkCoord, ids::ParcelId, structural::StructuralNodeId};
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum WorldDelta {
    /// hp absoluto (idempotente)
    NodeDamaged { parcel_id: ParcelId, node_id: StructuralNodeId, hp: f32 },
    /// Colapso directo por daño
    WallBreached { parcel_id: ParcelId, node_id: StructuralNodeId, impulse: [f32; 3] },
    PropDestroyed { parcel_id: ParcelId, prop_uid: u64 },
    DoorStateChanged { parcel_id: ParcelId, portal_uid: u32, is_open: bool },
}

impl WorldDelta {
    pub fn parcel_id(&self) -> ParcelId {
        match *self {
            WorldDelta::NodeDamaged { parcel_id, .. }
            | WorldDelta::WallBreached { parcel_id, .. }
            | WorldDelta::PropDestroyed { parcel_id, .. }
            | WorldDelta::DoorStateChanged { parcel_id, .. } => parcel_id,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum DeltaOrigin {
    Local,
    Server,
    Client(u64),
}

#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct DeltaRecord {
    /// Secuencia monótona creciente dentro del chunk
    pub seq: u64,
    /// Tick de simulación del evento
    pub tick: u64,
    pub origin: DeltaOrigin,
    pub delta: WorldDelta,
}

#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct ChunkDeltaLog {
    pub chunk: ChunkCoord,
    pub revision: u64,
    /// structural_hash de cada parcela con registros
    pub structural_hashes: Vec<(ParcelId, u64)>,
    pub records: Vec<DeltaRecord>,
}

impl ChunkDeltaLog {
    pub fn new(chunk: ChunkCoord) -> Self {
        Self { chunk, revision: 0, structural_hashes: Vec::new(), records: Vec::new() }
    }

    pub fn stored_hash(&self, parcel: ParcelId) -> Option<u64> {
        self.structural_hashes.iter().find(|(p, _)| *p == parcel).map(|(_, h)| *h)
    }

    /// Añade un registro con `seq` = último + 1 y registra la huella de la parcela.
    /// Devuelve `Err` si la huella difiere de la ya registrada para esa parcela.
    pub fn push(
        &mut self,
        tick: u64,
        origin: DeltaOrigin,
        delta: WorldDelta,
        parcel_structural_hash: u64,
    ) -> Result<u64, StructuralHashConflict> {
        let parcel = delta.parcel_id();
        match self.stored_hash(parcel) {
            Some(h) if h != parcel_structural_hash => {
                return Err(StructuralHashConflict { parcel, stored: h, current: parcel_structural_hash });
            }
            Some(_) => {}
            None => {
                self.structural_hashes.push((parcel, parcel_structural_hash));
                self.structural_hashes.sort_by_key(|(p, _)| *p);
            }
        }
        let seq = self.records.last().map_or(0, |r| r.seq + 1);
        self.records.push(DeltaRecord { seq, tick, origin, delta });
        Ok(seq)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StructuralHashConflict {
    pub parcel: ParcelId,
    pub stored: u64,
    pub current: u64,
}

/// Fragmento de escombro en el momento de guardar (decisión 2.20, docs/DECISIONES_FASE1.md).
/// Estado físico y visual local: no forma parte de `ChunkDeltaLog` ni se sincroniza por red.
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct DebrisRecord {
    pub parcel_id: ParcelId,
    pub node_id: StructuralNodeId,
    /// Posición global (m).
    pub pos: [f32; 3],
    /// Rotación global (cuaternión x, y, z, w).
    pub rot: [f32; 4],
    /// Aristas aproximadas del fragmento (m).
    pub size: [f32; 3],
    /// Color sRGB de la primitiva de origen (fachada, persiana…).
    pub color: [f32; 3],
}
