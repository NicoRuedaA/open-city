//! Serialización binaria de `ChunkDeltaLog` (documento 03 §6).
//! Formato: cabecera `b"OCDL"` + versión de formato `u16` LE + cuerpo bincode 2 (configuración estándar).

use city_types::ChunkDeltaLog;

pub const DELTA_LOG_MAGIC: [u8; 4] = *b"OCDL";
pub const DELTA_LOG_FORMAT_VERSION: u16 = 1;

#[derive(Debug, thiserror::Error)]
pub enum DeltaLogError {
    #[error("cabecera ChunkDeltaLog inválida")]
    BadMagic,
    #[error("versión de formato ChunkDeltaLog no soportada: {0}")]
    UnsupportedVersion(u16),
    #[error("bincode: {0}")]
    Decode(#[from] bincode::error::DecodeError),
    #[error("bincode: {0}")]
    Encode(#[from] bincode::error::EncodeError),
    #[error("bytes sobrantes tras el ChunkDeltaLog: {0}")]
    TrailingBytes(usize),
    #[error("seq no estrictamente creciente en la posición {0}")]
    NonMonotonicSeq(usize),
}

pub fn encode_delta_log(log: &ChunkDeltaLog) -> Result<Vec<u8>, DeltaLogError> {
    let mut out = Vec::with_capacity(64 + log.records.len() * 32);
    out.extend_from_slice(&DELTA_LOG_MAGIC);
    out.extend_from_slice(&DELTA_LOG_FORMAT_VERSION.to_le_bytes());
    let body = bincode::serde::encode_to_vec(log, bincode::config::standard())?;
    out.extend_from_slice(&body);
    Ok(out)
}

pub fn decode_delta_log(bytes: &[u8]) -> Result<ChunkDeltaLog, DeltaLogError> {
    if bytes.len() < 6 || bytes[0..4] != DELTA_LOG_MAGIC {
        return Err(DeltaLogError::BadMagic);
    }
    let version = u16::from_le_bytes([bytes[4], bytes[5]]);
    if version != DELTA_LOG_FORMAT_VERSION {
        return Err(DeltaLogError::UnsupportedVersion(version));
    }
    let (log, used): (ChunkDeltaLog, usize) =
        bincode::serde::decode_from_slice(&bytes[6..], bincode::config::standard())?;
    if used != bytes.len() - 6 {
        return Err(DeltaLogError::TrailingBytes(bytes.len() - 6 - used));
    }
    if let Some(i) = log.records.windows(2).position(|w| w[1].seq <= w[0].seq) {
        return Err(DeltaLogError::NonMonotonicSeq(i + 1));
    }
    Ok(log)
}

#[cfg(test)]
mod tests {
    use super::*;
    use city_types::*;

    #[test]
    fn roundtrip() {
        let p = ParcelId(42);
        let mut log = ChunkDeltaLog::new(ChunkCoord::new(-1, 3));
        log.push(10, DeltaOrigin::Local, WorldDelta::NodeDamaged { parcel_id: p, node_id: StructuralNodeId(3), hp: 12.5 }, 7).unwrap();
        log.push(11, DeltaOrigin::Client(9), WorldDelta::WallBreached { parcel_id: p, node_id: StructuralNodeId(4), impulse: [1.0, 0.0, -2.0] }, 7).unwrap();
        log.push(12, DeltaOrigin::Server, WorldDelta::DoorStateChanged { parcel_id: p, portal_uid: 1, is_open: true }, 7).unwrap();
        log.push(13, DeltaOrigin::Local, WorldDelta::PropDestroyed { parcel_id: p, prop_uid: u64::MAX }, 7).unwrap();
        log.revision = 5;
        let bytes = encode_delta_log(&log).unwrap();
        assert_eq!(decode_delta_log(&bytes).unwrap(), log);
        assert!(matches!(decode_delta_log(&bytes[..bytes.len() - 1]), Err(DeltaLogError::Decode(_))));
        let mut extra = bytes.clone();
        extra.push(0);
        assert!(matches!(decode_delta_log(&extra), Err(DeltaLogError::TrailingBytes(1))));
        assert!(matches!(decode_delta_log(b"XXXX\x01\x00"), Err(DeltaLogError::BadMagic)));
    }

    #[test]
    fn push_rejects_hash_conflict() {
        let p = ParcelId(1);
        let mut log = ChunkDeltaLog::new(ChunkCoord::new(0, 0));
        log.push(0, DeltaOrigin::Local, WorldDelta::PropDestroyed { parcel_id: p, prop_uid: 1 }, 100).unwrap();
        let e = log.push(1, DeltaOrigin::Local, WorldDelta::PropDestroyed { parcel_id: p, prop_uid: 2 }, 200);
        assert!(e.is_err());
        assert_eq!(log.records.len(), 1);
    }
}
