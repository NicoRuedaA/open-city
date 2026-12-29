//! Direccionamiento espacial (documento 03 §1.1).
//! Ejes: +Y arriba, +X Este, −Z Norte. 1 unidad = 1 m.

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

pub const CHUNK_SIZE_M: f32 = 64.0;
pub const DISTRICT_SIZE_CHUNKS: i32 = 4; // 256 m por lado
pub const MODULE_SIZE_M: f32 = 16.0;
pub const DISTRICT_SIZE_MODULES: u8 = 16; // 256 m / 16 m
pub const DISTRICT_SIZE_M: f32 = CHUNK_SIZE_M * DISTRICT_SIZE_CHUNKS as f32;
pub const MODULES_PER_CHUNK: u8 = 4; // 64 m / 16 m

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct DistrictCoord {
    pub x: i32,
    pub z: i32,
}

/// Coordenada global de chunk (64 m).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct ChunkCoord {
    pub x: i32,
    pub z: i32,
}

/// Módulo de 16 m dentro de su distrito. Rango 0..=15 en cada eje,
/// con origen en la esquina de x y z mínimos del distrito (noroeste).
///
/// Las casas de un territorio pueden ser varias en el mismo: la segunda lleva `mx + 16`, la tercera
/// `mx + 32`… Cambia su identificador, no su sitio.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct ModuleCoord {
    pub mx: u8,
    pub mz: u8,
}

#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct WorldPos {
    pub chunk: ChunkCoord,
    /// Metros dentro del chunk; X y Z en [0.0, 64.0).
    pub local: [f32; 3],
}

impl ChunkCoord {
    pub const fn new(x: i32, z: i32) -> Self {
        Self { x, z }
    }

    /// `district = (chunk.x.div_euclid(4), chunk.z.div_euclid(4))` (documento 03 §1.1).
    pub const fn district(self) -> DistrictCoord {
        DistrictCoord {
            x: self.x.div_euclid(DISTRICT_SIZE_CHUNKS),
            z: self.z.div_euclid(DISTRICT_SIZE_CHUNKS),
        }
    }

    /// Esquina de mínimos del chunk en metros globales (f64 para no perder precisión).
    pub fn origin_m(self) -> [f64; 2] {
        [self.x as f64 * CHUNK_SIZE_M as f64, self.z as f64 * CHUNK_SIZE_M as f64]
    }
}

impl DistrictCoord {
    pub const fn new(x: i32, z: i32) -> Self {
        Self { x, z }
    }

    /// Chunk de mínimos del distrito.
    pub const fn min_chunk(self) -> ChunkCoord {
        ChunkCoord {
            x: self.x * DISTRICT_SIZE_CHUNKS,
            z: self.z * DISTRICT_SIZE_CHUNKS,
        }
    }

    /// Chunk que contiene el módulo indicado del distrito.
    pub const fn chunk_of_module(self, m: ModuleCoord) -> ChunkCoord {
        let base = self.min_chunk();
        ChunkCoord {
            x: base.x + (m.mx % DISTRICT_SIZE_MODULES / MODULES_PER_CHUNK) as i32,
            z: base.z + (m.mz / MODULES_PER_CHUNK) as i32,
        }
    }

    /// Los 4 × 4 chunks del distrito, en orden (z, x) ascendente.
    pub fn chunks(self) -> impl Iterator<Item = ChunkCoord> {
        let base = self.min_chunk();
        (0..DISTRICT_SIZE_CHUNKS).flat_map(move |dz| {
            (0..DISTRICT_SIZE_CHUNKS).map(move |dx| ChunkCoord::new(base.x + dx, base.z + dz))
        })
    }
}

impl ModuleCoord {
    pub const fn new(mx: u8, mz: u8) -> Option<Self> {
        if mx < DISTRICT_SIZE_MODULES && mz < DISTRICT_SIZE_MODULES {
            Some(Self { mx, mz })
        } else {
            None
        }
    }
}

impl WorldPos {
    /// Construye a partir de metros globales en f64. Normaliza `local` a [0, 64).
    pub fn from_global(x: f64, y: f64, z: f64) -> Self {
        let size = CHUNK_SIZE_M as f64;
        let cx = (x / size).floor();
        let cz = (z / size).floor();
        let mut lx = (x - cx * size) as f32;
        let mut lz = (z - cz * size) as f32;
        let (mut cx, mut cz) = (cx as i32, cz as i32);
        // El redondeo a f32 puede dar exactamente 64.0: se pasa al chunk siguiente.
        if lx >= CHUNK_SIZE_M {
            lx -= CHUNK_SIZE_M;
            cx += 1;
        }
        if lz >= CHUNK_SIZE_M {
            lz -= CHUNK_SIZE_M;
            cz += 1;
        }
        Self {
            chunk: ChunkCoord::new(cx, cz),
            local: [lx, y as f32, lz],
        }
    }

    pub fn to_global(self) -> [f64; 3] {
        let o = self.chunk.origin_m();
        [o[0] + self.local[0] as f64, self.local[1] as f64, o[1] + self.local[2] as f64]
    }

    /// Posición relativa a otro chunk (para render con origen flotante).
    pub fn relative_to(self, origin: ChunkCoord) -> [f32; 3] {
        let dx = (self.chunk.x - origin.x) as f32 * CHUNK_SIZE_M;
        let dz = (self.chunk.z - origin.z) as f32 * CHUNK_SIZE_M;
        [self.local[0] + dx, self.local[1], self.local[2] + dz]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn district_from_chunk_uses_euclidean_division() {
        assert_eq!(ChunkCoord::new(0, 0).district(), DistrictCoord::new(0, 0));
        assert_eq!(ChunkCoord::new(3, 3).district(), DistrictCoord::new(0, 0));
        assert_eq!(ChunkCoord::new(4, -1).district(), DistrictCoord::new(1, -1));
        assert_eq!(ChunkCoord::new(-4, -5).district(), DistrictCoord::new(-1, -2));
    }

    #[test]
    fn world_pos_roundtrip_and_normalisation() {
        let p = WorldPos::from_global(-0.5, 2.0, 130.25);
        assert_eq!(p.chunk, ChunkCoord::new(-1, 2));
        assert_eq!(p.local, [63.5, 2.0, 2.25]);
        assert_eq!(p.to_global(), [-0.5, 2.0, 130.25]);
        let q = WorldPos::from_global(-1e-9, 0.0, 0.0);
        assert!(q.local[0] < CHUNK_SIZE_M);
    }

    #[test]
    fn district_chunks_and_module_chunk() {
        let d = DistrictCoord::new(-1, 2);
        let v: Vec<_> = d.chunks().collect();
        assert_eq!(v.len(), 16);
        assert_eq!(v[0], ChunkCoord::new(-4, 8));
        assert_eq!(v[15], ChunkCoord::new(-1, 11));
        assert_eq!(d.chunk_of_module(ModuleCoord::new(9, 3).unwrap()), ChunkCoord::new(-2, 8));
        assert!(ModuleCoord::new(16, 0).is_none());
    }
}
