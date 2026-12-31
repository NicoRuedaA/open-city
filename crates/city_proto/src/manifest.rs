//! `manifest.toml` de parcela (documentos 03 §3 y 04 §3).

use city_types::*;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ParcelManifest {
    pub district: [i32; 2],
    pub module: [u8; 2],
    pub size: ManifestSize,
    pub facing: Facing,
    pub authors: Vec<String>,
    /// Identificador SPDX: `CC0-1.0` o `CC-BY-4.0` (README, licencia de assets).
    pub license: String,
    pub provenance: String,
    pub source: ManifestSource,
    #[serde(default, rename = "node")]
    pub nodes: Vec<ManifestNode>,
    #[serde(default, rename = "portal")]
    pub portals: Vec<ManifestPortal>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ManifestSize {
    #[serde(rename = "16x16")]
    S16,
    #[serde(rename = "32x32")]
    S32,
    #[serde(rename = "64x64")]
    S64,
}

impl From<ManifestSize> for ParcelSize {
    fn from(s: ManifestSize) -> Self {
        match s {
            ManifestSize::S16 => ParcelSize::S16,
            ManifestSize::S32 => ParcelSize::S32,
            ManifestSize::S64 => ParcelSize::S64,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum ManifestSource {
    Handcrafted,
    /// `city_procgen` (documento 03 §4). Arquetipos: `city_procgen::ARCHETYPES`.
    Procedural { archetype: String, seed: u64, generator_version: u32 },
    /// Manzana/edificio real importado (docs/PLAN_IMPORTAR_MAPA.md): la huella y las plantas
    /// vienen de datos externos (Catastro INSPIRE BU) y la geometría la genera `city_procgen`
    /// como en una parcela procedural. La carpeta contiene solo `manifest.toml`.
    Imported {
        seed: u64,
        generator_version: u32,
        /// Nombre legible del lugar (p. ej. «Hostal Términus, Plaça d'Espanya, Palma»).
        place: String,
        /// Origen geográfico del polígono local: [lon, lat] del centro de la parcela.
        origin_lon_lat: [f64; 2],
        /// Giro aplicado a la huella real para alinear la fachada principal a −Z local (grados).
        rotation_deg: f32,
        buildings: Vec<ImportedBuilding>,
    },
}

/// Un volumen importado (un `BuildingPart` del Catastro INSPIRE BU, o el edificio entero si no
/// hay partes): huella en metros locales de la parcela (x, z; fachada principal hacia −Z),
/// plantas sobre rasante, uso y año según la fuente. Ver docs/FUENTES_Y_LICENCIAS.md.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ImportedBuilding {
    /// Referencia catastral (con sufijo de parte, p. ej. `0511002DD7801B_part2`).
    pub reference: String,
    pub floors: u32,
    /// Uso INSPIRE tal cual (`1_residential`, `4_2_retail`, …).
    #[serde(rename = "use")]
    pub use_: String,
    pub year: Option<u32>,
    /// Polígono de huella simplificado, sin repetir el primer punto al final.
    pub polygon: Vec<[f32; 2]>,
    /// Fachada de máximo detalle en algunas aristas. Sin este campo, el
    /// edificio sale exactamente igual que siempre.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub facade: Option<DetailedFacade>,
}

/// Acabado de máximo detalle. Las aristas de `edges` llevan todo el relieve;
/// el resto del edificio, el mismo estilo en versión ligera.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DetailedFacade {
    pub style: FacadeStyle,
    #[serde(default, skip_serializing_if = "FacadeTone::is_default")]
    pub tone: FacadeTone,
    /// Índices de arista: la `i` va del punto `i` al `i + 1` del polígono en
    /// sentido antihorario en (x, z).
    pub edges: Vec<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FacadeStyle {
    /// Miradores y balcones de forja alternos, con persianas mallorquinas.
    Palma,
    /// Casa sencilla: balcones de forja y ventanas, sin miradores.
    Balcones,
    /// Bloque de los años 60 en adelante: terrazas corridas y persianas enrollables.
    Moderna,
    /// Casa de pueblo: portal de medio punto, cochera y ventanas con persiana, sin tiendas en el bajo.
    Pueblo,
}

/// Colores de una fachada de detalle: muro, persianas y toldos.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FacadeTone {
    /// Sillería vista, persiana verde.
    #[default]
    Sillar,
    Crema,
    Ocre,
    Rosa,
    Blanco,
    /// Piedra sin labrar, con las esquinas de sillar en las casas de pueblo.
    Mamposteria,
    /// La misma, más gris y con las persianas marrones.
    MamposteriaGris,
}

impl FacadeTone {
    fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManifestNode {
    pub id: u32,
    pub max_hp: f32,
    pub is_load_bearing: bool,
    #[serde(default)]
    pub is_ground_anchor: bool,
    #[serde(default)]
    pub supports: Vec<u32>,
    pub mesh: Option<String>,
    pub collider: Option<String>,
    pub fracture_prefab: Option<String>,
    /// Cajas orientadas de la pieza, `[cx, cy, cz, sx, sy, sz, giro]`, en
    /// coordenadas de la parcela: con ellas se calcula qué sostiene a qué.
    /// Sin cajas se usa solo la lista `supports`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub boxes: Vec<[f32; 7]>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManifestPortal {
    pub uid: u32,
    pub local_pos: [f32; 3],
    /// Habitaciones conectadas (TOML no tiene nulo): 1 elemento = exterior (acera) ↔ habitación;
    /// 2 elementos = habitación ↔ habitación; 0 elementos = inválido (`[None, None]`).
    #[serde(default)]
    pub rooms: Vec<u32>,
    #[serde(default)]
    pub is_open: bool,
    pub nav_offmesh_link: Option<[[f32; 3]; 2]>,
}

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum ManifestError {
    #[error("TOML: {0}")]
    Toml(String),
    #[error("coordenadas de módulo fuera de rango")]
    BadModule,
    #[error("la carpeta «{folder}» no coincide con las coordenadas declaradas («{expected}»)")]
    FolderMismatch { folder: String, expected: String },
    #[error("colocación inválida: {0:?}")]
    Placement(PlacementError),
    #[error("portal {0} con connects_rooms == [None, None]")]
    PortalWithoutRooms(u32),
    #[error("no hay portal de acceso desde el exterior en el lado de fachada")]
    NoStreetPortal,
    #[error("licencia no admitida: {0}")]
    License(String),
    #[error("nombre glTF del nodo {0} no corresponde a su id")]
    NodeName(u32),
}

impl ManifestPortal {
    /// `PortalDef::connects_rooms` (documento 03 §3). `None` si hay más de 2 habitaciones.
    pub fn connects_rooms(&self) -> Option<[Option<u32>; 2]> {
        match self.rooms.as_slice() {
            [] => Some([None, None]),
            [r] => Some([None, Some(*r)]),
            [a, b] => Some([Some(*a), Some(*b)]),
            _ => None,
        }
    }
}

impl ParcelManifest {
    pub fn from_toml(s: &str) -> Result<Self, ManifestError> {
        toml::from_str(s).map_err(|e| ManifestError::Toml(e.to_string()))
    }

    pub fn placement(&self) -> Result<ParcelPlacement, ManifestError> {
        Ok(ParcelPlacement {
            district: DistrictCoord::new(self.district[0], self.district[1]),
            module: ModuleCoord::new(self.module[0], self.module[1]).ok_or(ManifestError::BadModule)?,
            size: self.size.into(),
            facing: self.facing,
        })
    }

    /// Nodos estructurales con hp = max_hp y estado `Intact`.
    pub fn structural_nodes(&self) -> Result<Vec<StructuralNode>, ManifestError> {
        self.nodes
            .iter()
            .map(|n| {
                let mesh = n.mesh.clone().unwrap_or_else(|| format!("struct_{}_mesh", n.id));
                let col = n.collider.clone().unwrap_or_else(|| format!("struct_{}_col", n.id));
                let ok = parse_struct_node_name(&mesh) == Some((StructuralNodeId(n.id), StructPart::Mesh))
                    && parse_struct_node_name(&col) == Some((StructuralNodeId(n.id), StructPart::Col));
                if !ok {
                    return Err(ManifestError::NodeName(n.id));
                }
                Ok(StructuralNode {
                    id: StructuralNodeId(n.id),
                    gltf_mesh_node: mesh,
                    gltf_collider_node: col,
                    hp: n.max_hp,
                    max_hp: n.max_hp,
                    is_load_bearing: n.is_load_bearing,
                    is_ground_anchor: n.is_ground_anchor,
                    supports: n.supports.iter().map(|&s| StructuralNodeId(s)).collect(),
                    state: NodeState::Intact,
                    fracture_prefab: n.fracture_prefab.clone(),
                })
            })
            .collect()
    }

    /// Regla de manzana y de fachada. Una casa importada da a la calle de su ciudad, no a los viales
    /// de la cuadrícula: a ella no se le pide fachada.
    pub fn check_placement(&self, p: &ParcelPlacement) -> Result<(), PlacementError> {
        match p.validate() {
            Err(PlacementError::NoRoadFrontage) if matches!(self.source, ManifestSource::Imported { .. }) => Ok(()),
            r => r,
        }
    }

    /// Validación del manifiesto (documentos 03 §2–§3 y 04 §2). La validación del grafo está en `city_sim`.
    pub fn validate(&self, folder_name: &str) -> Result<ParcelPlacement, ManifestError> {
        let p = self.placement()?;
        let expected = parcel_folder_name(p.district, p.module);
        if expected != folder_name {
            return Err(ManifestError::FolderMismatch { folder: folder_name.into(), expected });
        }
        self.check_placement(&p).map_err(ManifestError::Placement)?;
        if !matches!(self.license.as_str(), "CC0-1.0" | "CC-BY-4.0") {
            return Err(ManifestError::License(self.license.clone()));
        }
        for portal in &self.portals {
            if portal.connects_rooms().is_none_or(|r| r == [None, None]) {
                return Err(ManifestError::PortalWithoutRooms(portal.uid));
            }
        }
        // Acceso de calle: portal que conecta con el exterior, umbral en Y = 0,0 y en la mitad −Z local.
        // Convención de origen local de parcela: centro de la huella, a la cota base (ver docs/DECISIONES_FASE1.md).
        let street = self
            .portals
            .iter()
            .any(|pt| pt.rooms.len() == 1 && pt.local_pos[1] == 0.0 && pt.local_pos[2] < 0.0);
        if !street {
            return Err(ManifestError::NoStreetPortal);
        }
        self.structural_nodes()?;
        Ok(p)
    }
}
