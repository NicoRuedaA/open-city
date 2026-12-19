//! Archivo de guardado de un chunk (decisión 2.20, docs/DECISIONES_FASE1.md).
//! Formato: cabecera `b"OCSV"` + versión `u16` LE + cuerpo bincode 2 (configuración estándar) con
//! el `ChunkDeltaLog` y los escombros. El formato `OCDL` del registro de cambios no cambia.

use crate::delta_io::DeltaLogError;
use city_types::{ChunkDeltaLog, DebrisRecord};

pub const SAVE_MAGIC: [u8; 4] = *b"OCSV";
/// v2: `DebrisRecord` lleva el color de la primitiva de origen. La v1 se
/// sigue leyendo, con color de escombro genérico.
pub const SAVE_FORMAT_VERSION: u16 = 2;

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ChunkSave {
    pub log: ChunkDeltaLog,
    pub debris: Vec<DebrisRecord>,
}

pub fn encode_chunk_save(save: &ChunkSave) -> Result<Vec<u8>, DeltaLogError> {
    let mut out = Vec::with_capacity(64 + save.log.records.len() * 32 + save.debris.len() * 48);
    out.extend_from_slice(&SAVE_MAGIC);
    out.extend_from_slice(&SAVE_FORMAT_VERSION.to_le_bytes());
    out.extend_from_slice(&bincode::serde::encode_to_vec(save, bincode::config::standard())?);
    Ok(out)
}

/// Lee un `OCSV`; por compatibilidad, también un `OCDL` anterior (sin escombros).
pub fn decode_chunk_save(bytes: &[u8]) -> Result<ChunkSave, DeltaLogError> {
    if bytes.len() >= 4 && bytes[0..4] == crate::delta_io::DELTA_LOG_MAGIC {
        return Ok(ChunkSave { log: crate::delta_io::decode_delta_log(bytes)?, debris: Vec::new() });
    }
    if bytes.len() < 6 || bytes[0..4] != SAVE_MAGIC {
        return Err(DeltaLogError::BadMagic);
    }
    let version = u16::from_le_bytes([bytes[4], bytes[5]]);
    let (save, used): (ChunkSave, usize) = match version {
        SAVE_FORMAT_VERSION => bincode::serde::decode_from_slice(&bytes[6..], bincode::config::standard())?,
        1 => {
            #[derive(serde::Deserialize)]
            struct DebrisRecordV1 {
                parcel_id: city_types::ParcelId,
                node_id: city_types::StructuralNodeId,
                pos: [f32; 3],
                rot: [f32; 4],
                size: [f32; 3],
            }
            #[derive(serde::Deserialize)]
            struct ChunkSaveV1 {
                log: city_types::ChunkDeltaLog,
                debris: Vec<DebrisRecordV1>,
            }
            let (v1, used): (ChunkSaveV1, usize) =
                bincode::serde::decode_from_slice(&bytes[6..], bincode::config::standard())?;
            let save = ChunkSave {
                log: v1.log,
                debris: v1
                    .debris
                    .into_iter()
                    .map(|r| DebrisRecord {
                        parcel_id: r.parcel_id,
                        node_id: r.node_id,
                        pos: r.pos,
                        rot: r.rot,
                        size: r.size,
                        color: [0.62, 0.58, 0.52],
                    })
                    .collect(),
            };
            (save, used)
        }
        v => return Err(DeltaLogError::UnsupportedVersion(v)),
    };
    if used != bytes.len() - 6 {
        return Err(DeltaLogError::TrailingBytes(bytes.len() - 6 - used));
    }
    if let Some(i) = save.log.records.windows(2).position(|w| w[1].seq <= w[0].seq) {
        return Err(DeltaLogError::NonMonotonicSeq(i + 1));
    }
    Ok(save)
}

#[cfg(test)]
mod tests {
    use super::*;
    use city_types::*;

    #[test]
    fn roundtrip_and_legacy_ocdl() {
        let p = ParcelId(7);
        let mut log = ChunkDeltaLog::new(ChunkCoord::new(0, 0));
        log.push(3, DeltaOrigin::Local, WorldDelta::WallBreached { parcel_id: p, node_id: StructuralNodeId(100), impulse: [0.0; 3] }, 9).unwrap();
        let debris = vec![DebrisRecord { parcel_id: p, node_id: StructuralNodeId(100), pos: [1.0, 0.2, -3.5], rot: [0.0, 0.38268343, 0.0, 0.9238795], size: [1.4, 0.3, 1.5], color: [0.9, 0.8, 0.6] }];
        let save = ChunkSave { log: log.clone(), debris };
        let bytes = encode_chunk_save(&save).unwrap();
        assert_eq!(&bytes[0..4], b"OCSV");
        assert_eq!(decode_chunk_save(&bytes).unwrap(), save);
        let mut extra = bytes.clone();
        extra.push(0);
        assert!(matches!(decode_chunk_save(&extra), Err(DeltaLogError::TrailingBytes(1))));
        // Guardado anterior (OCDL): se lee sin escombros.
        let legacy = crate::delta_io::encode_delta_log(&log).unwrap();
        assert_eq!(decode_chunk_save(&legacy).unwrap(), ChunkSave { log, debris: vec![] });
    }
}
