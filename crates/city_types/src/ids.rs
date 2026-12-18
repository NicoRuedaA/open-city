//! Identificadores deterministas (documento 03 §2).

use crate::coords::{DistrictCoord, ModuleCoord};
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use xxhash_rust::xxh64::xxh64;

/// XXH64 (semilla 0) sobre los bytes en little-endian de
/// (district.x: i32, district.z: i32, mx: u8, mz: u8), en ese orden.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct ParcelId(pub u64);

impl ParcelId {
    pub fn canonical_bytes(district: DistrictCoord, module: ModuleCoord) -> [u8; 10] {
        let mut b = [0u8; 10];
        b[0..4].copy_from_slice(&district.x.to_le_bytes());
        b[4..8].copy_from_slice(&district.z.to_le_bytes());
        b[8] = module.mx;
        b[9] = module.mz;
        b
    }

    pub fn from_coords(district: DistrictCoord, module: ModuleCoord) -> Self {
        ParcelId(xxh64(&Self::canonical_bytes(district, module), 0))
    }
}

/// Nombre de carpeta y código de reserva: `d<district.x>_<district.z>_m<mx:02>_<mz:02>`.
pub fn parcel_folder_name(district: DistrictCoord, module: ModuleCoord) -> String {
    format!("d{}_{}_m{:02}_{:02}", district.x, district.z, module.mx, module.mz)
}

/// Inversa de [`parcel_folder_name`]. Exige la forma canónica (relleno de 2 dígitos).
pub fn parse_parcel_folder_name(name: &str) -> Option<(DistrictCoord, ModuleCoord)> {
    let rest = name.strip_prefix('d')?;
    let (dist, module) = rest.split_once("_m")?;
    let (dx, dz) = dist.split_once('_')?;
    let (mx, mz) = module.split_once('_')?;
    if mx.len() != 2 || mz.len() != 2 {
        return None;
    }
    let d = DistrictCoord::new(dx.parse().ok()?, dz.parse().ok()?);
    let m = ModuleCoord::new(mx.parse().ok()?, mz.parse().ok()?)?;
    (parcel_folder_name(d, m) == name).then_some((d, m))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Vectores de prueba (documento 03 §2; criterio de aceptación F1 «ParcelId»).
    /// Valores esperados calculados con una implementación independiente de XXH64
    /// (Python puro, especificación de xxHash: https://github.com/Cyan4973/xxHash/blob/dev/doc/xxhash_spec.md)
    /// y no con esta crate, para que el test no sea autorreferente.
    const VECTORS: &[(i32, i32, u8, u8, u64)] = include!("parcel_id_vectors.in");

    #[test]
    fn xxh64_reference_vectors() {
        // Vectores de la especificación de xxHash (entrada vacía y "a", semilla 0).
        assert_eq!(xxh64(b"", 0), 0xEF46DB3751D8E999);
        assert_eq!(xxh64(b"a", 0), 0xD24EC4F1A98C6E5B);
    }

    #[test]
    fn parcel_id_vectors() {
        for &(dx, dz, mx, mz, expected) in VECTORS {
            let id = ParcelId::from_coords(DistrictCoord::new(dx, dz), ModuleCoord::new(mx, mz).unwrap());
            assert_eq!(id.0, expected, "ParcelId d{dx}_{dz}_m{mx:02}_{mz:02}");
        }
    }

    #[test]
    fn folder_names() {
        let d = DistrictCoord::new(0, 0);
        let m = ModuleCoord::new(1, 1).unwrap();
        assert_eq!(parcel_folder_name(d, m), "d0_0_m01_01");
        let d2 = DistrictCoord::new(-1, 2);
        let m2 = ModuleCoord::new(9, 3).unwrap();
        assert_eq!(parcel_folder_name(d2, m2), "d-1_2_m09_03");
        assert_eq!(parse_parcel_folder_name("d-1_2_m09_03"), Some((d2, m2)));
        assert_eq!(parse_parcel_folder_name("d0_0_m1_01"), None);
        assert_eq!(parse_parcel_folder_name("d0_0_m16_01"), None);
        assert_eq!(parse_parcel_folder_name("d00_0_m01_01"), None);
    }
}
