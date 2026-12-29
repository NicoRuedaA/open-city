//! Trazado urbano: viales, manzanas y colocación de parcelas (documento 03 §1.2–§1.3, §3).

use crate::coords::{DistrictCoord, ModuleCoord, DISTRICT_SIZE_MODULES, MODULE_SIZE_M};
use crate::ids::ParcelId;
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

/// Índices de vial dentro del distrito: 0 (linde Oeste/Norte) y 8 (vial interior).
pub const ROAD_INDICES: [u8; 2] = [0, 8];
/// Sección tipo del vial de 16 m: acera 3 m + calzada 10 m + acera 3 m.
/// Acera ≥ 1,80 m de ancho libre (Orden TMA/851/2021, art. 5).
pub const SIDEWALK_WIDTH_M: f32 = 3.0;
pub const ROADWAY_WIDTH_M: f32 = 10.0;
const _: () = assert!(2.0 * SIDEWALK_WIDTH_M + ROADWAY_WIDTH_M == MODULE_SIZE_M);

pub const fn is_road_index(i: u8) -> bool {
    i == 0 || i == 8
}

/// `mx ∈ {0, 8}` o `mz ∈ {0, 8}`.
pub const fn is_road_module(m: ModuleCoord) -> bool {
    is_road_index(m.mx) || is_road_index(m.mz)
}

/// Tipo de módulo de vial, según la dirección del tráfico.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RoadKind {
    /// Vial con eje Norte-Sur (columna `mx ∈ {0, 8}`).
    NorthSouth,
    /// Vial con eje Este-Oeste (fila `mz ∈ {0, 8}`).
    EastWest,
    /// Cruce de ambos.
    Intersection,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RoadModule {
    pub module: ModuleCoord,
    pub kind: RoadKind,
}

/// Viales generados desde la rejilla de módulos de un distrito, en orden (mz, mx) ascendente.
/// 16 × 16 − 14 × 14 = 60 módulos de vial por distrito.
pub fn district_road_modules() -> Vec<RoadModule> {
    let mut v = Vec::with_capacity(60);
    for mz in 0..DISTRICT_SIZE_MODULES {
        for mx in 0..DISTRICT_SIZE_MODULES {
            let col = is_road_index(mx);
            let row = is_road_index(mz);
            let kind = match (col, row) {
                (true, true) => RoadKind::Intersection,
                (true, false) => RoadKind::NorthSouth,
                (false, true) => RoadKind::EastWest,
                (false, false) => continue,
            };
            v.push(RoadModule { module: ModuleCoord { mx, mz }, kind });
        }
    }
    v
}

/// Índice de la columna y la fila de linde Este y Sur (x o z ∈ [256, 272] m). Ese vial es el vial 0
/// del distrito vecino (+X o +Z); mientras el vecino no exista, lo genera este distrito para dar
/// acceso a las parcelas con fachada a esos lindes (decisión 2.33).
pub const EDGE_ROAD_INDEX: u8 = DISTRICT_SIZE_MODULES;

/// Celda de vial en módulos del distrito, `mx, mz ∈ 0..=16` (16 = vial de linde Este o Sur).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RoadCell {
    pub mx: u8,
    pub mz: u8,
    pub kind: RoadKind,
}

/// Viales del distrito ([`district_road_modules`]) más los de linde Este y Sur: 60 + 33 = 93 celdas.
pub fn district_street_cells() -> Vec<RoadCell> {
    let mut v: Vec<RoadCell> = district_road_modules().into_iter().map(|r| RoadCell { mx: r.module.mx, mz: r.module.mz, kind: r.kind }).collect();
    let road = |i: u8| is_road_index(i) || i == EDGE_ROAD_INDEX;
    for mz in 0..=EDGE_ROAD_INDEX {
        for mx in 0..=EDGE_ROAD_INDEX {
            if mx < EDGE_ROAD_INDEX && mz < EDGE_ROAD_INDEX {
                continue;
            }
            let kind = match (road(mx), road(mz)) {
                (true, true) => RoadKind::Intersection,
                (true, false) => RoadKind::NorthSouth,
                (false, true) => RoadKind::EastWest,
                (false, false) => continue,
            };
            v.push(RoadCell { mx, mz, kind });
        }
    }
    v
}

/// Una de las 4 manzanas del distrito: módulos 1–7 o 9–15 de cada eje.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BlockIndex {
    pub bx: u8,
    pub bz: u8,
}

pub const BLOCK_SIZE_MODULES: u8 = 7;

impl BlockIndex {
    pub const fn min_module(self) -> ModuleCoord {
        ModuleCoord { mx: 1 + 8 * self.bx, mz: 1 + 8 * self.bz }
    }
    pub fn all() -> [BlockIndex; 4] {
        [
            BlockIndex { bx: 0, bz: 0 },
            BlockIndex { bx: 1, bz: 0 },
            BlockIndex { bx: 0, bz: 1 },
            BlockIndex { bx: 1, bz: 1 },
        ]
    }
}

pub fn block_of(m: ModuleCoord) -> Option<BlockIndex> {
    if is_road_module(m) {
        return None;
    }
    Some(BlockIndex { bx: m.mx / 8, bz: m.mz / 8 })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum ParcelSize {
    S16,
    S32,
    S64,
}

impl ParcelSize {
    pub const fn modules(self) -> u8 {
        match self {
            ParcelSize::S16 => 1,
            ParcelSize::S32 => 2,
            ParcelSize::S64 => 4,
        }
    }
    pub const fn meters(self) -> f32 {
        self.modules() as f32 * MODULE_SIZE_M
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum Facing {
    North,
    East,
    South,
    West,
}

impl Facing {
    /// Rotación sobre +Y (regla de la mano derecha): North 0°, East −90°, South 180°, West +90°.
    pub const fn yaw_degrees(self) -> f32 {
        match self {
            Facing::North => 0.0,
            Facing::East => -90.0,
            Facing::South => 180.0,
            Facing::West => 90.0,
        }
    }

    /// Dirección del mundo (x, z) a la que apunta −Z local tras la rotación.
    pub const fn world_dir(self) -> [i8; 2] {
        match self {
            Facing::North => [0, -1],
            Facing::East => [1, 0],
            Facing::South => [0, 1],
            Facing::West => [-1, 0],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct ParcelPlacement {
    pub district: DistrictCoord,
    /// Esquina de mínimos
    pub module: ModuleCoord,
    pub size: ParcelSize,
    pub facing: Facing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlacementError {
    OutOfDistrict,
    OnRoad,
    CrossesBlocks,
    NoRoadFrontage,
    Overlap { other: usize },
}

impl ParcelPlacement {
    pub fn id(&self) -> ParcelId {
        ParcelId::from_coords(self.district, self.module)
    }

    /// Chunk propietario: el que contiene la esquina de mínimos (documento 03 §1.3).
    pub fn owner_chunk(&self) -> crate::coords::ChunkCoord {
        self.district.chunk_of_module(self.module)
    }

    /// Centro de la huella en metros globales (x, z). Origen local de la parcela.
    pub fn center_m(&self) -> [f64; 2] {
        let o = self.district.min_chunk().origin_m();
        let m = MODULE_SIZE_M as f64;
        let half = self.size.meters() as f64 / 2.0;
        [o[0] + (self.module.mx % DISTRICT_SIZE_MODULES) as f64 * m + half, o[1] + self.module.mz as f64 * m + half]
    }

    /// Módulos ocupados (mz, mx ascendente).
    pub fn modules(&self) -> impl Iterator<Item = ModuleCoord> + '_ {
        let n = self.size.modules();
        (0..n).flat_map(move |dz| {
            (0..n).map(move |dx| ModuleCoord { mx: self.module.mx + dx, mz: self.module.mz + dz })
        })
    }

    /// Comprueba la regla de manzana y la regla de fachada (documento 03 §1.3).
    pub fn validate(&self) -> Result<(), PlacementError> {
        let n = self.size.modules();
        let (mx, mz) = (self.module.mx, self.module.mz);
        let max_x = mx as u16 + n as u16 - 1;
        let max_z = mz as u16 + n as u16 - 1;
        if max_x >= DISTRICT_SIZE_MODULES as u16 || max_z >= DISTRICT_SIZE_MODULES as u16 {
            return Err(PlacementError::OutOfDistrict);
        }
        let mut block = None;
        for m in self.modules() {
            let b = block_of(m).ok_or(PlacementError::OnRoad)?;
            if *block.get_or_insert(b) != b {
                return Err(PlacementError::CrossesBlocks);
            }
        }
        // Lado de fachada: la fila/columna contigua es de vial en toda su longitud.
        // Dentro de una manzana, la fila/columna contigua es completa de vial si su índice es 0, 8 o 16
        // (16 = fila/columna 0 del distrito vecino al Este/Sur, que es vial: documento 03 §1.2).
        let adjacent = match self.facing {
            Facing::North => mz as i16 - 1,
            Facing::West => mx as i16 - 1,
            Facing::South => max_z as i16 + 1,
            Facing::East => max_x as i16 + 1,
        };
        if matches!(adjacent, 0 | 8 | 16) {
            Ok(())
        } else {
            Err(PlacementError::NoRoadFrontage)
        }
    }
}

/// Valida un conjunto de parcelas de un mismo distrito (manzana y solapes). La fachada la mira cada
/// manifiesto (`ParcelManifest::check_placement`), que sabe si la casa es importada.
pub fn validate_layout(parcels: &[ParcelPlacement]) -> Result<(), (usize, PlacementError)> {
    let mut owner = [[None::<usize>; 16]; 16];
    for (i, p) in parcels.iter().enumerate() {
        match p.validate() {
            Ok(()) | Err(PlacementError::NoRoadFrontage) => {}
            Err(e) => return Err((i, e)),
        }
        for m in p.modules() {
            let cell = &mut owner[m.mz as usize][m.mx as usize];
            if let Some(other) = *cell {
                return Err((i, PlacementError::Overlap { other }));
            }
            *cell = Some(i);
        }
    }
    Ok(())
}

/// Disposición de referencia por manzana (documento 03 §1.2): 8 parcelas 32×32 m y 4 de 16×16 m,
/// patio interior de 13 módulos. Para el distrito: 32 + 16 parcelas.
pub fn reference_layout(district: DistrictCoord) -> Vec<ParcelPlacement> {
    use Facing::*;
    use ParcelSize::*;
    // (dx, dz, tamaño, fachada) relativos a la esquina de mínimos de la manzana.
    const BLOCK: [(u8, u8, ParcelSize, Facing); 12] = [
        (0, 0, S32, North), // esquina NO
        (5, 0, S32, East),  // esquina NE
        (5, 5, S32, South), // esquina SE
        (0, 5, S32, West),  // esquina SO
        (2, 0, S32, North), // intermedia N
        (5, 2, S32, East),  // intermedia E
        (3, 5, S32, South), // intermedia S
        (0, 3, S32, West),  // intermedia O
        (4, 0, S16, North),
        (6, 4, S16, East),
        (2, 6, S16, South),
        (0, 2, S16, West),
    ];
    let mut v = Vec::with_capacity(48);
    for b in BlockIndex::all() {
        let o = b.min_module();
        for &(dx, dz, size, facing) in &BLOCK {
            v.push(ParcelPlacement {
                district,
                module: ModuleCoord { mx: o.mx + dx, mz: o.mz + dz },
                size,
                facing,
            });
        }
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn road_grid() {
        let roads = district_road_modules();
        assert_eq!(roads.len(), 60);
        assert_eq!(roads.iter().filter(|r| r.kind == RoadKind::Intersection).count(), 4);
        assert!(roads.iter().all(|r| is_road_module(r.module)));
    }

    /// Viales de linde: columna 16 (17 celdas) y fila 16 (16 celdas más), sin repetir; cruces donde
    /// llegan los viales 0 y 8 y en la esquina (16, 16).
    #[test]
    fn edge_streets() {
        let cells = district_street_cells();
        assert_eq!(cells.len(), 93);
        let set: std::collections::BTreeSet<(u8, u8)> = cells.iter().map(|c| (c.mx, c.mz)).collect();
        assert_eq!(set.len(), 93, "sin celdas repetidas");
        let edge: Vec<&RoadCell> = cells.iter().filter(|c| c.mx == EDGE_ROAD_INDEX || c.mz == EDGE_ROAD_INDEX).collect();
        assert_eq!(edge.len(), 33);
        let crossings: std::collections::BTreeSet<(u8, u8)> = edge.iter().filter(|c| c.kind == RoadKind::Intersection).map(|c| (c.mx, c.mz)).collect();
        assert_eq!(crossings, [(0, 16), (8, 16), (16, 0), (16, 8), (16, 16)].into_iter().collect());
    }

    #[test]
    fn block_area() {
        let area = BLOCK_SIZE_MODULES as f32 * MODULE_SIZE_M;
        assert_eq!(area * area, 12_544.0);
    }

    #[test]
    fn reference_layout_is_valid() {
        let d = DistrictCoord::new(0, 0);
        let l = reference_layout(d);
        validate_layout(&l).unwrap();
        assert_eq!(l.iter().filter(|p| p.size == ParcelSize::S32).count(), 32);
        assert_eq!(l.iter().filter(|p| p.size == ParcelSize::S16).count(), 16);
        let occupied: usize = l.iter().map(|p| (p.size.modules() as usize).pow(2)).sum();
        assert_eq!(16 * 16 - 60 - occupied, 4 * 13); // patio de 13 módulos por manzana
        let area: f32 = l.iter().map(|p| p.size.meters().powi(2)).sum::<f32>() / 4.0;
        assert_eq!(area, 8_192.0 + 1_024.0);
    }

    #[test]
    fn placement_errors() {
        let d = DistrictCoord::new(0, 0);
        let p = |mx, mz, size, facing| ParcelPlacement { district: d, module: ModuleCoord { mx, mz }, size, facing };
        assert_eq!(p(0, 1, ParcelSize::S16, Facing::North).validate(), Err(PlacementError::OnRoad));
        assert_eq!(p(7, 1, ParcelSize::S32, Facing::North).validate(), Err(PlacementError::OnRoad));
        assert_eq!(p(3, 3, ParcelSize::S16, Facing::North).validate(), Err(PlacementError::NoRoadFrontage));
        assert_eq!(p(15, 15, ParcelSize::S16, Facing::South).validate(), Ok(()));
        assert_eq!(p(15, 15, ParcelSize::S32, Facing::South).validate(), Err(PlacementError::OutOfDistrict));
        assert_eq!(p(1, 1, ParcelSize::S64, Facing::West).validate(), Ok(()));
        let overlap = [p(1, 1, ParcelSize::S32, Facing::North), p(2, 1, ParcelSize::S16, Facing::North)];
        assert_eq!(validate_layout(&overlap), Err((1, PlacementError::Overlap { other: 0 })));
    }

    #[test]
    fn facing_rotation_matches_world_dir() {
        // −Z local = (0, −1). Rotación θ sobre +Y: (x, z) -> (x cosθ + z sinθ, −x sinθ + z cosθ).
        for f in [Facing::North, Facing::East, Facing::South, Facing::West] {
            let t = f.yaw_degrees().to_radians();
            let (x, z) = (-t.sin(), -t.cos());
            let d = f.world_dir();
            assert!((x - d[0] as f32).abs() < 1e-6 && (z - d[1] as f32).abs() < 1e-6, "{f:?}");
        }
    }
}
