//! El municipio alrededor de los distritos dibujados a mano (`ciudades/<id>/territorio/`): suelo,
//! calles, edificios, árboles y mobiliario de cientos de teselas de 256 m, sacados de datos oficiales
//! por un programa (`tools/ciudades/municipio/`, que explica el formato en su LEEME.md).
//!
//! Las alturas y la red de calles se cargan al abrir la ciudad; lo demás, tesela a tesela, cuando el
//! jugador se acerca ([`Territory::tile`]). Una tesela mide lo mismo que un distrito y se numera igual.

use crate::decks::{Deck, Decks, Pier, Sheet};
use crate::manifest::{DetailedFacade, FacadeStyle, FacadeTone, ImportedBuilding, ManifestSize, ManifestSource, ParcelManifest};
use crate::relief::Relief;
use crate::underpass::{carve, Tunnel, Underpass};
use city_types::{DistrictCoord, Facing, ModuleCoord, ParcelId, ParcelPlacement, DISTRICT_SIZE_MODULES};
use std::collections::HashMap;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::RwLock;

/// Lado de una tesela (m).
pub const TILE_M: f32 = 256.0;
/// Cuadros del suelo por lado y su medida (m).
pub const CELLS: usize = 128;
pub const CELL_M: f32 = 2.0;
const POINTS: usize = CELLS + 1;
/// Lo que suben las aceras sobre la calzada.
pub const KERB_M: f32 = 0.15;

pub type TileId = (i32, i32);

/// Tesela en la que cae un punto.
pub fn tile_at(x: f32, z: f32) -> TileId {
    ((x / TILE_M).floor() as i32, (z / TILE_M).floor() as i32)
}

/// De qué es el suelo. El orden es el de `superficies.py`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u8)]
pub enum Surface {
    Road,
    Sidewalk,
    Flagstone,
    Kerb,
    Yard,
    Garden,
    Lot,
    Gravel,
    Field,
    Grass,
    Scrub,
    Forest,
    Sand,
    Rock,
    Runway,
    Rail,
    Paint,
    YellowPaint,
    Pool,
    Sea,
    /// Campo segado: paja sobre tierra clara.
    Stubble,
    /// Tierra caliza, casi blanca.
    Pale,
}

impl Surface {
    pub const ALL: [Surface; 22] = [
        Surface::Road, Surface::Sidewalk, Surface::Flagstone, Surface::Kerb, Surface::Yard, Surface::Garden, Surface::Lot, Surface::Gravel, Surface::Field, Surface::Grass,
        Surface::Scrub, Surface::Forest, Surface::Sand, Surface::Rock, Surface::Runway, Surface::Rail, Surface::Paint, Surface::YellowPaint, Surface::Pool, Surface::Sea,
        Surface::Stubble, Surface::Pale,
    ];

    /// Lo que sube sobre el suelo: las aceras y lo que está a su altura, [`KERB_M`].
    pub fn lift(self) -> f32 {
        match self {
            Surface::Sidewalk | Surface::Flagstone | Surface::Kerb | Surface::Yard | Surface::Garden | Surface::Lot => KERB_M,
            Surface::Paint | Surface::YellowPaint => 0.012,
            Surface::Pool => KERB_M + 0.02,
            _ => 0.0,
        }
    }
}

/// Triángulos de una superficie, vistos desde arriba: metros desde la esquina de la tesela.
#[derive(Debug, Clone, PartialEq)]
pub struct Patch {
    pub surface: Surface,
    pub points: Vec<[f32; 2]>,
    pub triangles: Vec<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tree {
    Plane,
    Pine,
    Palm,
    Ficus,
    Olive,
    Oak,
    Cypress,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Planted {
    pub at: [f32; 2],
    pub height: f32,
    pub kind: Tree,
    /// Para que no haya dos iguales.
    pub seed: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Prop {
    Lamp,
    Bench,
    Bin,
    Container,
    Car,
    CrossingSign,
    YieldSign,
    Bollard,
    Motorbike,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Placed {
    pub kind: Prop,
    pub at: [f32; 2],
    /// Hacia dónde mira, en x y z.
    pub towards: [f32; 2],
    pub variant: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WallKind {
    Plaster,
    DryStone,
    Fence,
    /// De piedra sin labrar y mortero.
    Rubble,
    /// De bloques de marès.
    Ashlar,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Wall {
    pub kind: WallKind,
    pub height: f32,
    pub from: [f32; 2],
    pub to: [f32; 2],
}

/// Qué tiene delante una pared.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Faces {
    /// Otro edificio igual de alto o más: no se ve.
    Neighbour,
    Open,
    Street,
}

/// Cómo es un edificio que se reconoce.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LandmarkStyle {
    /// Contrafuertes, ventanas en punta, almenas y, si tiene nave, rosetón y arbotantes.
    Gothic,
    /// Muro liso con pocos huecos y patio de arcos.
    Castle,
    /// Lo mismo, con almenas.
    Palace,
    /// Cristaleras corridas entre bandas claras.
    Terminal,
    /// Nave de chapa.
    Shed,
    Stadium,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Landmark {
    pub style: LandmarkStyle,
    /// Metros por planta de las que dice el Catastro.
    pub storey: f32,
    /// Lo mínimo que mide cada cuerpo (m).
    pub least: f32,
}

/// Cuerpo de un edificio: su planta (antihoraria en x, z; metros desde la esquina de la tesela).
#[derive(Debug, Clone, PartialEq)]
pub struct Volume {
    pub floors: u32,
    pub outline: Vec<[f32; 2]>,
    pub faces: Vec<Faces>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct House {
    /// Referencia catastral.
    pub reference: String,
    pub use_: u8,
    pub year: u16,
    /// Sin estilo es una nave.
    pub style: Option<FacadeStyle>,
    pub tone: FacadeTone,
    /// Se entra en él y se rompe; los muy grandes, no.
    pub open: bool,
    pub ruin: bool,
    /// Módulo de 16 m dentro de la tesela.
    pub module: [u8; 2],
    /// Cuántas casas en las que se entra hay antes que ella en el mismo módulo.
    pub twin: u8,
    /// Altura del piso bajo.
    pub base: f32,
    /// Los que tienen fachada propia.
    pub look: Option<Landmark>,
    pub volumes: Vec<Volume>,
}

impl House {
    pub fn seed(&self) -> u64 {
        self.reference.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ b as u64).wrapping_mul(0x0100_0000_01b3)) & 0xffff_ffff
    }

    /// Sus cuerpos, como los pide el generador de parcelas, con el origen en `center`.
    pub fn imported(&self, center: [f32; 2]) -> impl Iterator<Item = ImportedBuilding> + '_ {
        let use_ = ["1_residential", "1_residential", "2_agriculture", "3_industrial", "4_2_retail", "4_1_office", "4_3_publicServices"][self.use_.min(6) as usize];
        self.volumes.iter().enumerate().map(move |(i, v)| ImportedBuilding {
            reference: format!("{}_part{}", self.reference, i + 1),
            floors: v.floors,
            use_: use_.into(),
            year: (self.year > 0).then_some(self.year as u32),
            polygon: v.outline.iter().map(|p| [p[0] - center[0], p[1] - center[1]]).collect(),
            facade: self.style.map(|style| DetailedFacade {
                style,
                tone: self.tone,
                edges: v.faces.iter().enumerate().filter(|(_, f)| **f == Faces::Street).map(|(i, _)| i as u32).collect(),
            }),
        })
    }
}

/// Versión del generador de casas importadas que se usa para las del territorio.
pub const HOUSE_GENERATOR: u32 = 19;

impl House {
    /// Hacia dónde da: donde tiene más fachada a la calle o, si no da a ninguna, a cielo abierto.
    pub fn facing(&self) -> Facing {
        let front = |want: Faces| {
            let mut best = (Facing::North, 0.0f32);
            for f in [Facing::North, Facing::East, Facing::South, Facing::West] {
                let d = f.world_dir().map(|v| v as f32);
                let mut long = 0.0;
                for v in &self.volumes {
                    for (i, a) in v.outline.iter().enumerate().filter(|(i, _)| v.faces.get(*i) == Some(&want)) {
                        let b = v.outline[(i + 1) % v.outline.len()];
                        // Hacia fuera, en una planta antihoraria en (x, z).
                        let out = [b[1] - a[1], a[0] - b[0]];
                        let k = (out[0] * d[0] + out[1] * d[1]) / out[0].hypot(out[1]).max(1e-3);
                        if k > 0.5 {
                            long += out[0].hypot(out[1]) * k * k;
                        }
                    }
                }
                if long > best.1 {
                    best = (f, long);
                }
            }
            best
        };
        let street = front(Faces::Street);
        if street.1 > 1.0 { street.0 } else { front(Faces::Open).0 }
    }

    pub fn placement(&self, tile: TileId) -> ParcelPlacement {
        ParcelPlacement {
            district: DistrictCoord::new(tile.0, tile.1),
            module: ModuleCoord { mx: self.module[0] + self.twin * DISTRICT_SIZE_MODULES, mz: self.module[1] },
            size: ManifestSize::S16.into(),
            facing: self.facing(),
        }
    }

    /// La casa como parcela en la que se entra: su planta, girada para que la fachada mire a −Z.
    pub fn manifest(&self, tile: TileId) -> ParcelManifest {
        let p = self.placement(tile);
        let c = p.center_m();
        let center = [(c[0] - tile.0 as f64 * TILE_M as f64) as f32, (c[1] - tile.1 as f64 * TILE_M as f64) as f32];
        // Deshace el giro de la parcela, que es de cuartos de vuelta: sin redondeos.
        let turn = |[x, z]: [f32; 2]| match p.facing {
            Facing::North => [x, z],
            Facing::East => [z, -x],
            Facing::South => [-x, -z],
            Facing::West => [-z, x],
        };
        let buildings = self.imported(center).map(|mut b| {
            b.polygon.iter_mut().for_each(|q| *q = turn(*q));
            b
        });
        ParcelManifest {
            district: [tile.0, tile.1],
            module: self.module,
            size: ManifestSize::S16,
            facing: p.facing,
            authors: vec!["Dirección General del Catastro".into()],
            license: "CC-BY-4.0".into(),
            provenance: format!("Catastro INSPIRE BU, referencia {}", self.reference),
            source: ManifestSource::Imported { seed: self.seed(), generator_version: HOUSE_GENERATOR, place: self.reference.clone(), origin_lon_lat: [0.0; 2], rotation_deg: 0.0, buildings: buildings.collect() },
            nodes: Vec::new(),
            portals: Vec::new(),
        }
    }
}

/// Todo lo que hay en una tesela.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Tile {
    pub patches: Vec<Patch>,
    /// Hay mar.
    pub sea: bool,
    /// Bordillos: de un punto a otro, con lo alto a la izquierda visto desde arriba.
    pub kerbs: Vec<[[f32; 2]; 2]>,
    pub houses: Vec<House>,
    pub trees: Vec<Planted>,
    pub props: Vec<Placed>,
    pub walls: Vec<Wall>,
    /// Vueltas a la manzana por la acera.
    pub walks: Vec<Vec<[f32; 2]>>,
    /// Cantos de muelle: donde la calle o la acera dan al mar, con la tierra al lado de lo alto de un bordillo.
    pub quays: Vec<[[f32; 2]; 2]>,
}

/// Lector de los bytes de una tesela.
struct Bytes<'a>(&'a [u8]);

impl<'a> Bytes<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], String> {
        if self.0.len() < n {
            return Err("el fichero está cortado".into());
        }
        let (a, b) = self.0.split_at(n);
        self.0 = b;
        Ok(a)
    }
    fn array<const N: usize>(&mut self) -> Result<[u8; N], String> {
        Ok(self.take(N)?.try_into().expect("mismo largo"))
    }
    fn u8(&mut self) -> Result<u8, String> {
        Ok(self.array::<1>()?[0])
    }
    fn u16(&mut self) -> Result<u16, String> {
        self.array().map(u16::from_le_bytes)
    }
    fn i16(&mut self) -> Result<i16, String> {
        self.array().map(i16::from_le_bytes)
    }
    fn u32(&mut self) -> Result<u32, String> {
        self.array().map(u32::from_le_bytes)
    }
    fn i32(&mut self) -> Result<i32, String> {
        self.array().map(i32::from_le_bytes)
    }
    fn f32(&mut self) -> Result<f32, String> {
        self.array().map(f32::from_le_bytes)
    }
    /// Metros en unidades de 5 mm.
    fn fine(&mut self) -> Result<f32, String> {
        Ok(self.u16()? as f32 / 200.0)
    }
    fn fine2(&mut self) -> Result<[f32; 2], String> {
        Ok([self.fine()?, self.fine()?])
    }
    /// Metros en centímetros, con signo.
    fn cm2(&mut self) -> Result<[f32; 2], String> {
        Ok([self.i32()? as f32 / 100.0, self.i32()? as f32 / 100.0])
    }
    /// `n` números guardados como diferencia con el anterior, con los bytes bajos primero.
    fn deltas(&mut self, n: usize) -> Result<Vec<u16>, String> {
        let (lo, hi) = (self.take(n)?, self.take(n)?);
        let mut v = 0u16;
        Ok(lo.iter().zip(hi).map(|(l, h)| {
            v = v.wrapping_add(u16::from_le_bytes([*l, *h]));
            v
        }).collect())
    }
}

fn unpack(bytes: &[u8]) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    ruzstd::decoding::StreamingDecoder::new(bytes).map_err(|e| e.to_string())?.read_to_end(&mut out).map_err(|e| e.to_string())?;
    Ok(out)
}

const TREES: [Tree; 7] = [Tree::Plane, Tree::Pine, Tree::Palm, Tree::Ficus, Tree::Olive, Tree::Oak, Tree::Cypress];
const PROPS: [Prop; 9] = [Prop::Lamp, Prop::Bench, Prop::Bin, Prop::Container, Prop::Car, Prop::CrossingSign, Prop::YieldSign, Prop::Bollard, Prop::Motorbike];
const WALLS: [WallKind; 5] = [WallKind::Plaster, WallKind::DryStone, WallKind::Fence, WallKind::Rubble, WallKind::Ashlar];
/// El 3 es una nave, que no lleva fachada.
const STYLES: [Option<FacadeStyle>; 5] = [Some(FacadeStyle::Palma), Some(FacadeStyle::Balcones), Some(FacadeStyle::Moderna), None, Some(FacadeStyle::Pueblo)];
const TONES: [FacadeTone; 7] =
    [FacadeTone::Sillar, FacadeTone::Crema, FacadeTone::Ocre, FacadeTone::Rosa, FacadeTone::Blanco, FacadeTone::Mamposteria, FacadeTone::MamposteriaGris];
const FACES: [Faces; 3] = [Faces::Neighbour, Faces::Open, Faces::Street];

fn pick<T: Copy>(list: &[T], i: u8) -> Result<T, String> {
    list.get(i as usize).copied().ok_or_else(|| format!("código {i} desconocido"))
}

impl Tile {
    fn read(raw: &[u8]) -> Result<Self, String> {
        let mut b = Bytes(raw);
        let format = b.u8()?;
        if !(1..=2).contains(&format) {
            return Err(format!("es del formato {format}, y este juego lee hasta el 2"));
        }
        let (patches, sea) = (b.u8()?, b.u8()? != 0);
        let mut out = Tile { sea, ..Default::default() };
        for _ in 0..patches {
            let surface = pick(&Surface::ALL, b.u8()?)?;
            let (n, m) = (b.u32()? as usize, b.u32()? as usize);
            let axis = |b: &mut Bytes| -> Result<Vec<f32>, String> { Ok(b.take(n * 2)?.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]]) as f32 / 200.0).collect()) };
            let (x, z) = (axis(&mut b)?, axis(&mut b)?);
            let triangles: Vec<u32> = if n < 65536 { b.take(m * 2)?.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]]) as u32).collect() } else { b.take(m * 4)?.chunks_exact(4).map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect() };
            if m % 3 != 0 || triangles.iter().any(|i| *i as usize >= n) {
                return Err("una superficie tiene triángulos sin vértices".into());
            }
            out.patches.push(Patch { surface, points: x.into_iter().zip(z).map(|(x, z)| [x, z]).collect(), triangles });
        }
        for _ in 0..b.u32()? {
            out.kerbs.push([b.fine2()?, b.fine2()?]);
        }
        let mut twins = [[0u8; 16]; 16];
        for _ in 0..b.u16()? {
            let n = b.u8()? as usize;
            let reference = String::from_utf8_lossy(b.take(n)?).into_owned();
            let (use_, year, style, tone, flags) = (b.u8()?, b.u16()?, b.u8()?, pick(&TONES, b.u8()?)?, b.u8()?);
            let (mx, mz, base) = (b.i16()?, b.i16()?, b.f32()?);
            let mut volumes = Vec::new();
            for _ in 0..b.u8()? {
                let (floors, n) = (b.u8()? as u32, b.u8()?);
                let outline = (0..n).map(|_| b.cm2()).collect::<Result<_, _>>()?;
                let faces = (0..n).map(|_| pick(&FACES, b.u8()?)).collect::<Result<_, _>>()?;
                volumes.push(Volume { floors, outline, faces });
            }
            let (open, module) = (flags & 1 != 0, [mx.rem_euclid(16) as u8, mz.rem_euclid(16) as u8]);
            let count = &mut twins[module[1] as usize][module[0] as usize];
            let twin = *count;
            *count += open as u8;
            if twin > 14 {
                return Err(format!("hay demasiadas casas en el módulo {module:?}"));
            }
            out.houses.push(House {
                reference,
                use_,
                year,
                style: STYLES.get(style as usize).copied().flatten(),
                tone,
                open,
                ruin: flags & 2 != 0,
                module,
                twin,
                base,
                look: None,
                volumes,
            });
        }
        for _ in 0..b.u16()? {
            out.trees.push(Planted { at: b.fine2()?, height: b.u8()? as f32 / 10.0, kind: pick(&TREES, b.u8()?)?, seed: b.u8()? });
        }
        for _ in 0..b.u16()? {
            let (kind, at) = (pick(&PROPS, b.u8()?)?, b.fine2()?);
            let turn = b.u8()? as f32 / 256.0 * std::f32::consts::TAU;
            out.props.push(Placed { kind, at, towards: [turn.cos(), turn.sin()], variant: b.u8()? });
        }
        for _ in 0..b.u16()? {
            out.walls.push(Wall { kind: pick(&WALLS, b.u8()?)?, height: b.u8()? as f32 / 10.0, from: b.fine2()?, to: b.fine2()? });
        }
        for _ in 0..b.u16()? {
            out.walks.push((0..b.u16()?).map(|_| b.cm2()).collect::<Result<_, _>>()?);
        }
        if format >= 2 {
            for _ in 0..b.u16()? {
                out.quays.push([b.fine2()?, b.fine2()?]);
            }
        }
        if !b.0.is_empty() {
            return Err(format!("sobran {} bytes", b.0.len()));
        }
        Ok(out)
    }
}

impl Tile {
    /// Le quita al suelo unos huecos convexos, y con ellos lo que tuvieran plantado.
    pub fn open(&mut self, holes: &[[[f32; 2]; 4]]) {
        for p in &mut self.patches {
            let (mut points, mut triangles) = (Vec::new(), Vec::new());
            for t in p.triangles.chunks_exact(3) {
                let tri = [t[0], t[1], t[2]].map(|i| p.points[i as usize]);
                let mix = |a: &[f32; 2], b: &[f32; 2], t: f32| [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
                for piece in carve(&tri, holes, |q| *q, mix).unwrap_or_else(|| vec![tri.to_vec()]) {
                    let first = points.len() as u32;
                    triangles.extend((2..piece.len() as u32).flat_map(|k| [first, first + k - 1, first + k]));
                    points.extend(piece);
                }
            }
            (p.points, p.triangles) = (points, triangles);
        }
        let inside = |p: &[f32; 2]| {
            holes.iter().any(|h| {
                let side = |k: usize| { let (a, b) = (h[k], h[(k + 1) % 4]); (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0]) };
                (0..4).all(|k| side(k) >= 0.0) || (0..4).all(|k| side(k) <= 0.0)
            })
        };
        self.trees.retain(|t| !inside(&t.at));
        self.props.retain(|p| !inside(&p.at));
        self.walls.retain(|w| !inside(&w.from) && !inside(&w.to));
        self.kerbs.retain(|k| !inside(&k[0]) && !inside(&k[1]));
    }
}

/// Alturas de una tesela, en centímetros sobre la más baja.
#[derive(Debug, Clone, PartialEq)]
struct Heights {
    base: f32,
    cm: Box<[u16]>,
}

impl Heights {
    fn at(&self, i: usize, j: usize) -> f32 {
        self.base + self.cm[i * POINTS + j] as f32 / 100.0
    }
}

/// El relieve de todo lo que se ve, con menos detalle: también lo que queda fuera del municipio.
#[derive(Debug, Clone, PartialEq)]
pub struct Far {
    pub at: [f32; 2],
    pub cell: f32,
    /// Puntos de oeste a este y de norte a sur.
    pub size: (usize, usize),
    pub heights: Vec<f32>,
    pub surface: Vec<Surface>,
}

impl Far {
    fn read(raw: &[u8]) -> Result<Self, String> {
        let mut b = Bytes(raw);
        if b.u8()? != 1 {
            return Err("es de otro formato".into());
        }
        let at = [b.f32()?, b.f32()?];
        let (cell, w, h) = (b.u16()? as f32, b.u16()? as usize, b.u16()? as usize);
        let heights = b.deltas(w * h)?.into_iter().map(|v| v as i16 as f32 / 10.0).collect();
        let surface = b.take(w * h)?.iter().map(|s| pick(&Surface::ALL, *s)).collect::<Result<_, _>>()?;
        Ok(Self { at, cell, size: (w, h), heights, surface })
    }

    /// Lo que cubre: x y z de una esquina y de la contraria.
    pub fn rect(&self) -> [f32; 4] {
        let [x, z] = self.at;
        [x, z, x + (self.size.0 - 1) as f32 * self.cell, z + (self.size.1 - 1) as f32 * self.cell]
    }

    /// Altura entre los cuatro puntos de alrededor. Fuera, la del borde.
    pub fn height(&self, x: f32, z: f32) -> f32 {
        let split = |v: f32, n: usize| {
            let v = v.clamp(0.0, (n - 1) as f32);
            let i = (v as usize).min(n - 2);
            (i, v - i as f32)
        };
        let ((j, u), (i, v)) = (split((x - self.at[0]) / self.cell, self.size.0), split((z - self.at[1]) / self.cell, self.size.1));
        let p = |di: usize, dj: usize| self.heights[(i + di) * self.size.0 + j + dj];
        (p(0, 0) * (1.0 - u) + p(0, 1) * u) * (1.0 - v) + (p(1, 0) * (1.0 - u) + p(1, 1) * u) * v
    }
}

/// Nudo de la red de calles.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RoadNode {
    pub at: [f32; 2],
    pub lights: bool,
}

/// Tramo de calle con coches, de un nudo a otro.
#[derive(Debug, Clone, PartialEq)]
pub struct RoadEdge {
    pub from: u32,
    pub to: u32,
    pub urban: bool,
    /// Pasa por debajo de un puente o por un túnel.
    pub below: bool,
    /// Límite (m/s).
    pub speed: f32,
    /// Metros antes de cada nudo a los que para el coche.
    pub stop: [f32; 2],
    /// Del eje al bordillo, a izquierda y derecha.
    pub sides: [f32; 2],
    /// Distancia de cada carril al eje, a la derecha de su marcha: los que van y los que vuelven.
    pub forth: Vec<f32>,
    pub back: Vec<f32>,
    pub line: Vec<[f32; 2]>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Roads {
    pub nodes: Vec<RoadNode>,
    pub edges: Vec<RoadEdge>,
}

impl Roads {
    fn read(raw: &[u8]) -> Result<Self, String> {
        let mut b = Bytes(raw);
        if !(1..=2).contains(&b.u8()?) {
            return Err("es de otro formato".into());
        }
        let nodes = (0..b.u32()?).map(|_| Ok(RoadNode { at: [b.f32()?, b.f32()?], lights: b.u8()? != 0 })).collect::<Result<Vec<_>, String>>()?;
        let mut edges = Vec::new();
        for _ in 0..b.u32()? {
            let (from, to) = (b.u32()?, b.u32()?);
            let (forth, back, flags) = (b.u8()?, b.u8()?, b.u8()?);
            let (speed, stop, sides) = (b.f32()?, [b.f32()?, b.f32()?], [b.f32()?, b.f32()?]);
            let mut lanes = |n: u8| (0..n).map(|_| b.f32()).collect::<Result<Vec<_>, _>>();
            let (forth, back) = (lanes(forth)?, lanes(back)?);
            let line = (0..b.u16()?).map(|_| Ok([b.f32()?, b.f32()?])).collect::<Result<Vec<_>, String>>()?;
            if from as usize >= nodes.len() || to as usize >= nodes.len() || line.len() < 2 {
                return Err("un tramo de calle no tiene sus dos puntas".into());
            }
            edges.push(RoadEdge { from, to, urban: flags & 1 != 0, below: flags & 2 != 0, speed, stop, sides, forth, back, line });
        }
        Ok(Self { nodes, edges })
    }
}

/// Lee `puentes.zst`.
fn read_decks(raw: &[u8]) -> Result<Decks, String> {
    let mut b = Bytes(raw);
    if b.u8()? != 1 {
        return Err("es de otro formato".into());
    }
    let thickness = b.f32()?;
    let mut list = Vec::new();
    for _ in 0..b.u32()? {
        let mut deck = Deck { rail: b.u8()? != 0, ..Default::default() };
        for sheet in [&mut deck.road, &mut deck.edge, &mut deck.paint] {
            let (points, faces) = (b.u32()?, b.u32()?);
            *sheet = Sheet {
                points: (0..points).map(|_| Ok([b.f32()?, b.f32()?, b.f32()?])).collect::<Result<_, String>>()?,
                faces: (0..faces).map(|_| Ok([b.u32()?, b.u32()?, b.u32()?])).collect::<Result<_, String>>()?,
            };
            if sheet.faces.iter().flatten().any(|i| *i >= points) {
                return Err("un triángulo no tiene sus tres puntas".into());
            }
        }
        for lines in [&mut deck.parapets, &mut deck.mouths] {
            *lines = (0..b.u32()?).map(|_| Ok([[b.f32()?, b.f32()?, b.f32()?], [b.f32()?, b.f32()?, b.f32()?]])).collect::<Result<_, String>>()?;
        }
        deck.piers = (0..b.u32()?).map(|_| Ok(Pier { at: [b.f32()?, b.f32()?], from: b.f32()?, to: b.f32()?, across: [b.f32()?, b.f32()?], half: b.f32()? })).collect::<Result<_, String>>()?;
        list.push(deck);
    }
    Ok(Decks::new(thickness, list))
}

/// `tuneles.toml`.
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Tunnels {
    #[serde(default, rename = "underpass")]
    list: Vec<Underpass>,
}

/// Dónde está guardada una tesela.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Slot {
    region: (i32, i32),
    at: u32,
    len: u32,
}

#[derive(Debug)]
pub struct Territory {
    root: PathBuf,
    /// Altura del piso bajo de las casas que tiene cargadas el juego.
    bases: RwLock<HashMap<ParcelId, f32>>,
    slots: HashMap<TileId, Slot>,
    heights: HashMap<TileId, Heights>,
    pub far: Far,
    /// La costa y las montañas de alrededor, más allá de `far`.
    pub horizon: Option<Far>,
    pub roads: Roads,
    pub decks: Decks,
    pub tunnels: Vec<Tunnel>,
    /// Edificios con fachada propia, por su referencia catastral.
    pub landmarks: HashMap<String, Landmark>,
}

/// Dos territorios son iguales si salen de la misma carpeta con las mismas teselas.
impl PartialEq for Territory {
    fn eq(&self, other: &Self) -> bool {
        self.root == other.root && self.slots == other.slots
    }
}

impl Territory {
    /// Abre la carpeta `territorio/` de una ciudad; `None` si no tiene.
    pub fn open(root: &Path) -> Result<Option<Self>, String> {
        if !root.is_dir() {
            return Ok(None);
        }
        let file = |name: &str| std::fs::read(root.join(name)).map_err(|e| format!("territorio/{name}: {e}"));
        let wrong = |name: &str| { let name = name.to_string(); move |e: String| format!("territorio/{name}: {e}") };
        let mut names: Vec<String> = std::fs::read_dir(root).map_err(|e| format!("territorio: {e}"))?.flatten().map(|d| d.file_name().to_string_lossy().into_owned()).collect();
        names.sort();
        let mut slots = HashMap::new();
        for name in names.iter().filter(|n| n.ends_with(".pal")) {
            let region = name.trim_start_matches("r_").trim_end_matches(".pal").split_once('_').and_then(|(x, z)| Some((x.parse().ok()?, z.parse().ok()?))).ok_or_else(|| format!("territorio/{name}: nombre raro"))?;
            let mut head = Vec::new();
            let mut f = std::fs::File::open(root.join(name)).map_err(|e| format!("territorio/{name}: {e}"))?;
            f.by_ref().take(6).read_to_end(&mut head).map_err(|e| e.to_string())?;
            if head.len() < 6 || &head[..4] != b"PALM" {
                return Err(format!("territorio/{name}: no es un fichero de teselas (¿falta `git lfs pull`?)"));
            }
            let n = u16::from_le_bytes([head[4], head[5]]) as u64;
            let mut list = Vec::new();
            f.take(n * 12).read_to_end(&mut list).map_err(|e| e.to_string())?;
            let mut b = Bytes(&list);
            for _ in 0..n {
                let id = (b.i16().map_err(wrong(name))? as i32, b.i16().map_err(wrong(name))? as i32);
                slots.insert(id, Slot { region, at: b.u32().map_err(wrong(name))?, len: b.u32().map_err(wrong(name))? });
            }
        }
        // Las alturas, en paralelo: son lo que más ocupa.
        let parts: Vec<&String> = names.iter().filter(|n| n.starts_with("a_")).collect();
        let next = std::sync::atomic::AtomicUsize::new(0);
        let workers = std::thread::available_parallelism().map_or(4, |n| n.get()).min(8);
        let done: Vec<Result<Vec<(TileId, Heights)>, String>> = std::thread::scope(|s| {
            let work = || {
                let mut out = Vec::new();
                while let Some(name) = parts.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
                    let raw = unpack(&file(name)?).map_err(wrong(name))?;
                    let mut b = Bytes(&raw);
                    while !b.0.is_empty() {
                        let id = (b.i16()? as i32, b.i16()? as i32);
                        out.push((id, Heights { base: b.i32()? as f32 / 100.0, cm: b.deltas(POINTS * POINTS)?.into() }));
                    }
                }
                Ok(out)
            };
            let hands: Vec<_> = (0..workers).map(|_| s.spawn(work)).collect();
            hands.into_iter().map(|h| h.join().unwrap_or_else(|_| Err("no se pudieron leer las alturas".into()))).collect()
        });
        let mut heights = HashMap::new();
        for part in done {
            heights.extend(part?);
        }
        if let Some(id) = slots.keys().find(|id| !heights.contains_key(id)) {
            return Err(format!("territorio: la tesela {id:?} no tiene alturas"));
        }
        let far = Far::read(&unpack(&file("lejos.zst")?)?).map_err(wrong("lejos.zst"))?;
        let roads = Roads::read(&unpack(&file("viario.zst")?)?).map_err(wrong("viario.zst"))?;
        // Un municipio puede no tener ni puentes ni túneles, ni llevar lo que lo rodea.
        let has = |name: &str| root.join(name).is_file();
        let horizon = has("horizonte.zst").then(|| Far::read(&unpack(&file("horizonte.zst")?)?).map_err(wrong("horizonte.zst"))).transpose()?;
        let decks = if has("puentes.zst") { read_decks(&unpack(&file("puentes.zst")?)?).map_err(wrong("puentes.zst"))? } else { Decks::default() };
        let tunnels = if has("tuneles.toml") {
            let text = String::from_utf8(file("tuneles.toml")?).map_err(|e| format!("territorio/tuneles.toml: {e}"))?;
            toml::from_str::<Tunnels>(&text).map_err(|e| format!("territorio/tuneles.toml: {e}"))?.list.into_iter().map(Tunnel::new).collect()
        } else {
            Vec::new()
        };
        Ok(Some(Self { root: root.to_path_buf(), bases: Default::default(), slots, heights, far, horizon, roads, decks, tunnels, landmarks: HashMap::new() }))
    }

    /// Apunta a qué altura se apoya la casa de una parcela, o la olvida.
    pub fn set_base(&self, parcel: ParcelId, base: Option<f32>) {
        let mut bases = self.bases.write().unwrap_or_else(|e| e.into_inner());
        match base {
            Some(y) => bases.insert(parcel, y),
            None => bases.remove(&parcel),
        };
    }

    pub fn base_of(&self, parcel: ParcelId) -> Option<f32> {
        self.bases.read().unwrap_or_else(|e| e.into_inner()).get(&parcel).copied()
    }

    pub fn has(&self, id: TileId) -> bool {
        self.slots.contains_key(&id)
    }

    pub fn tiles(&self) -> impl Iterator<Item = TileId> + '_ {
        self.slots.keys().copied()
    }

    /// Lee una tesela del disco.
    pub fn tile(&self, id: TileId) -> Result<Tile, String> {
        let slot = self.slots.get(&id).ok_or_else(|| format!("no hay tesela {id:?}"))?;
        let path = self.root.join(format!("r_{}_{}.pal", slot.region.0, slot.region.1));
        let read = || -> std::io::Result<Vec<u8>> {
            let mut f = std::fs::File::open(&path)?;
            f.seek(SeekFrom::Start(slot.at as u64))?;
            let mut raw = vec![0; slot.len as usize];
            f.read_exact(&mut raw)?;
            Ok(raw)
        };
        let mut tile = read().map_err(|e| e.to_string()).and_then(|raw| Tile::read(&unpack(&raw)?)).map_err(|e| format!("{}, tesela {id:?}: {e}", path.display()))?;
        for h in &mut tile.houses {
            h.look = self.landmarks.get(&h.reference).copied();
            // Por dentro no hay nada suyo que enseñar.
            h.open &= h.look.is_none();
        }
        Ok(tile)
    }

    /// Lo que abren en una tesela las bocas de los túneles, en metros desde su esquina.
    pub fn openings(&self, id: TileId) -> Vec<[[f32; 2]; 4]> {
        let o = [id.0 as f32 * TILE_M, id.1 as f32 * TILE_M];
        let all = self.tunnels.iter().flat_map(Tunnel::openings).map(|q| q.map(|p| [p[0] - o[0], p[1] - o[1]]));
        all.filter(|q| (0..2).all(|k| q.iter().any(|p| p[k] > 0.0) && q.iter().any(|p| p[k] < TILE_M))).collect()
    }

    /// Altura del suelo, sin contar los puentes: la de la calzada. Donde no hay tesela, la del relieve lejano.
    pub fn height(&self, x: f32, z: f32) -> f32 {
        let id = tile_at(x, z);
        let Some(h) = self.heights.get(&id) else { return self.far.height(x, z) };
        let split = |v: f32| {
            let i = (v as usize).min(CELLS - 1);
            (i, (v - i as f32).clamp(0.0, 1.0))
        };
        let ((j, u), (i, v)) = (split((x - id.0 as f32 * TILE_M) / CELL_M), split((z - id.1 as f32 * TILE_M) / CELL_M));
        // Los mismos dos triángulos que `Relief`: la diagonal va del suroeste al noreste.
        let (nw, ne, sw, se) = (h.at(i, j), h.at(i, j + 1), h.at(i + 1, j), h.at(i + 1, j + 1));
        if u + v <= 1.0 { nw + (ne - nw) * u + (sw - nw) * v } else { se + (sw - se) * (1.0 - u) + (ne - se) * (1.0 - v) }
    }

    pub fn slope(&self, x: f32, z: f32) -> [f32; 2] {
        let e = CELL_M;
        [(self.height(x + e, z) - self.height(x - e, z)) / (2.0 * e), (self.height(x, z + e) - self.height(x, z - e)) / (2.0 * e)]
    }

    /// El suelo de una tesela, como una rejilla suelta.
    pub fn relief(&self, id: TileId) -> Option<Relief> {
        let h = self.heights.get(&id)?;
        Some(Relief { at: [id.0 as f32 * TILE_M, id.1 as f32 * TILE_M], cell: CELL_M, heights: (0..POINTS).map(|i| (0..POINTS).map(|j| h.at(i, j)).collect()).collect() })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// La fachada a la calle queda mirando a −Z, y al girar la parcela la casa vuelve a su sitio.
    #[test]
    fn houses_become_parcels_that_face_their_street() {
        for (street, facing) in [Facing::North, Facing::East, Facing::South, Facing::West].into_iter().enumerate() {
            // Antihoraria en (x, z), empezando por el lado norte.
            let outline = vec![[34.0, 66.0], [46.0, 66.0], [46.0, 78.0], [34.0, 78.0]];
            let side = street;
            let faces = (0..4).map(|i| if i == side { Faces::Street } else { Faces::Open }).collect();
            let h = House { reference: "X".into(), use_: 0, year: 1960, style: Some(FacadeStyle::Balcones), tone: FacadeTone::Crema, open: true, ruin: false, module: [2, 4], twin: 0, base: 3.0, look: None, volumes: vec![Volume { floors: 3, outline: outline.clone(), faces }] };
            assert_eq!(h.facing(), facing);
            let ManifestSource::Imported { buildings, .. } = h.manifest((-3, 5)).source else { panic!() };
            let (s, c) = facing.yaw_degrees().to_radians().sin_cos();
            for (local, real) in buildings[0].polygon.iter().zip(&outline) {
                let back = [40.0 + local[0] * c + local[1] * s, 72.0 - local[0] * s + local[1] * c];
                assert!((back[0] - real[0]).abs() < 1e-3 && (back[1] - real[1]).abs() < 1e-3, "{facing:?}: {back:?} y {real:?}");
            }
            let edge = &buildings[0].polygon;
            assert!(edge[side][1] < 0.0 && (edge[side][1] - edge[(side + 1) % 4][1]).abs() < 1e-3, "{facing:?}: la fachada no mira a −Z");
        }
    }

    fn deltas(v: &[u16]) -> Vec<u8> {
        let d: Vec<u16> = v.iter().scan(0u16, |last, v| { let d = v.wrapping_sub(*last); *last = *v; Some(d) }).collect();
        d.iter().map(|d| d.to_le_bytes()[0]).chain(d.iter().map(|d| d.to_le_bytes()[1])).collect()
    }

    #[test]
    fn deltas_go_up_and_down() {
        let v = [5u16, 300, 2, 65535, 0, 77];
        assert_eq!(Bytes(&deltas(&v)).deltas(v.len()).unwrap(), v);
        assert!(Bytes(&[1, 2, 3]).deltas(2).unwrap_err().contains("cortado"));
    }

    /// La altura sale de los mismos triángulos que dibuja y pisa el juego.
    #[test]
    fn heights_match_the_loose_grid() {
        let cm: Vec<u16> = (0..POINTS * POINTS).map(|k| ((k * 37 % 101) + k / POINTS) as u16).collect();
        let far = Far { at: [-512.0, -512.0], cell: 512.0, size: (3, 3), heights: vec![3.0; 9], surface: vec![Surface::Grass; 9] };
        let t = Territory { root: PathBuf::new(), decks: Default::default(), tunnels: Default::default(), landmarks: Default::default(), bases: Default::default(), slots: HashMap::new(), heights: HashMap::from([((-1, 2), Heights { base: 12.5, cm: cm.into() })]), far, horizon: None, roads: Roads::default() };
        let relief = t.relief((-1, 2)).unwrap();
        for k in 0..400 {
            let (x, z) = (-256.0 + (k as f32 * 7.31) % 256.0, 512.0 + (k as f32 * 3.77) % 256.0);
            assert!((t.height(x, z) - relief.height(x, z)).abs() < 1e-3, "({x}, {z})");
        }
        assert_eq!(t.height(40.0, 40.0), 3.0, "fuera de las teselas, el relieve lejano");
    }

    /// El territorio instalado se lee entero y sus números son razonables.
    #[test]
    fn the_installed_territory_is_sound() {
        let root = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../ciudades/palma/territorio"));
        let Some(t) = Territory::open(root).unwrap() else { return };
        assert!(t.tiles().count() > 40);
        let mut ids: Vec<_> = t.tiles().collect();
        ids.sort();
        let mut parcels = std::collections::HashSet::new();
        for id in ids {
            let tile = t.tile(id).unwrap();
            for p in &tile.patches {
                assert!(p.points.iter().flatten().all(|v| (0.0..=TILE_M + 0.01).contains(v)), "{id:?} {:?}", p.surface);
            }
            for h in &tile.houses {
                assert!(!h.volumes.is_empty() && h.volumes.iter().all(|v| v.floors >= 1 && v.outline.len() >= 3), "{id:?} {}", h.reference);
                assert!((-5.0..700.0).contains(&h.base), "{id:?} {}: base {}", h.reference, h.base);
                if h.open {
                    let p = h.placement(id);
                    assert!(parcels.insert(p.id()), "{id:?} {}: otra casa tiene su identificador", h.reference);
                    let (c, near) = (p.center_m(), h.volumes[0].outline[0]);
                    assert!((c[0] - (id.0 as f64 * 256.0 + near[0] as f64)).abs() < 80.0 && city_types::ChunkCoord::district(p.owner_chunk()) == p.district);
                }
            }
        }
        assert!(parcels.len() > 1000);
        for (i, e) in t.roads.edges.iter().enumerate() {
            assert!(!e.forth.is_empty() && e.speed > 1.0, "tramo {i}");
        }
        // De una tesela a la de al lado no hay escalón.
        for (x, z) in [(0.0, 300.0), (-256.0, 77.0), (300.0, 512.0), (-100.0, -256.0)] {
            let (a, b) = (t.height(x - 0.01, z - 0.01), t.height(x + 0.01, z + 0.01));
            assert!((a - b).abs() < 0.05, "({x}, {z}): {a} y {b}");
        }
    }
}
