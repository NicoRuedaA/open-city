//! Generador procedural determinista de edificios (documento 03 §4). Sin Bevy (documento 02 §3).
//!
//! Un edificio `Procedural` produce los mismos datos que uno `Handcrafted`: los 5 `.glb` de la
//! parcela (documento 04 §3 y §5), los nodos estructurales y los portales del `manifest.toml`.
//! La salida es función pura de `(archetype, seed, generator_version, size)`.

pub mod building;
pub mod imported;
pub mod glb;
pub mod mesh;

use city_proto::{ManifestNode, ManifestPortal, ManifestSize, ManifestSource, ParcelManifest};

/// Versión del generador. Se incrementa con todo cambio que altere la salida (documento 03 §4,
/// regla 2). Las parcelas con otra versión se rechazan: su salida ya no es reproducible.
pub const GENERATOR_VERSION: u32 = 1;

/// Arquetipos disponibles en esta versión.
pub const ARCHETYPES: &[&str] = &["bloque_residencial"];

/// Archivos de la parcela, en el orden de [`Generated::files`] (documento 04 §3).
pub const FILES: [&str; 5] = ["exterior_lod0.glb", "exterior_lod1.glb", "exterior_lod2.glb", "interior.glb", "collision.glb"];

#[derive(Debug, Clone, PartialEq)]
pub struct Generated {
    pub nodes: Vec<ManifestNode>,
    pub portals: Vec<ManifestPortal>,
    /// Altura envolvente sobre la cota base (m), para la distancia de LOD.
    pub height_m: f32,
    pub floors: u32,
    /// Contenido de cada archivo de [`FILES`], en el mismo orden.
    pub files: [Vec<u8>; 5],
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProcgenError {
    UnknownArchetype(String),
    VersionMismatch { declared: u32, current: u32 },
}

impl std::fmt::Display for ProcgenError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UnknownArchetype(a) => write!(f, "arquetipo desconocido `{a}` (disponibles: {})", ARCHETYPES.join(", ")),
            Self::VersionMismatch { declared, current } => {
                write!(f, "generator_version {declared} no reproducible: la versión actual es {current} (documento 03 §4, regla 2)")
            }
        }
    }
}

impl std::error::Error for ProcgenError {}

/// Genera el edificio.
pub fn generate(archetype: &str, seed: u64, generator_version: u32, size: ManifestSize) -> Result<Generated, ProcgenError> {
    if generator_version != GENERATOR_VERSION {
        return Err(ProcgenError::VersionMismatch { declared: generator_version, current: GENERATOR_VERSION });
    }
    let out = match archetype {
        "bloque_residencial" => building::generate(seed, size),
        other => return Err(ProcgenError::UnknownArchetype(other.into())),
    };
    let tag = format!("city_procgen v{GENERATOR_VERSION} {archetype} seed={seed}");
    let [a, b, c, d, e] = &out.scenes;
    Ok(Generated {
        nodes: out.nodes,
        portals: out.portals,
        height_m: out.height_m,
        floors: out.floors,
        files: [glb::write(a, &tag), glb::write(b, &tag), glb::write(c, &tag), glb::write(d, &tag), glb::write(e, &tag)],
    })
}

/// Si el manifiesto es procedural, devuelve una copia con los nodos y portales generados, y la
/// salida del generador. `Ok(None)` para parcelas manuales.
pub fn expand_manifest(m: &ParcelManifest) -> Result<Option<(ParcelManifest, Generated)>, ProcgenError> {
    let g = match &m.source {
        ManifestSource::Handcrafted => return Ok(None),
        ManifestSource::Procedural { archetype, seed, generator_version } => generate(archetype, *seed, *generator_version, m.size)?,
        ManifestSource::Imported { seed, generator_version, buildings, .. } => {
            if *generator_version != imported::IMPORTED_GENERATOR_VERSION {
                return Err(ProcgenError::VersionMismatch { declared: *generator_version, current: imported::IMPORTED_GENERATOR_VERSION });
            }
            let out = imported::generate(*seed, buildings);
            let tag = format!("city_procgen importado v{} seed={seed}", imported::IMPORTED_GENERATOR_VERSION);
            let [a, b, c, d, e] = &out.scenes;
            Generated {
                nodes: out.nodes,
                portals: out.portals,
                height_m: out.height_m,
                floors: out.floors,
                files: [glb::write(a, &tag), glb::write(b, &tag), glb::write(c, &tag), glb::write(d, &tag), glb::write(e, &tag)],
            }
        }
    };
    let mut full = m.clone();
    full.nodes = g.nodes.clone();
    full.portals = g.portals.clone();
    Ok(Some((full, g)))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// XXH64 de cada archivo (city_types usa la misma función para `ParcelId`). Si cambia la salida,
    /// este test falla: hay que incrementar `GENERATOR_VERSION` y actualizar los valores.
    fn digest(g: &Generated) -> Vec<u64> {
        g.files.iter().map(|f| xxhash_rust::xxh64::xxh64(f, 0)).collect()
    }

    #[test]
    fn deterministic_and_valid_for_all_sizes() {
        for size in [ManifestSize::S16, ManifestSize::S32, ManifestSize::S64] {
            for seed in [0, 1, 42, u64::MAX] {
                let a = generate("bloque_residencial", seed, GENERATOR_VERSION, size).unwrap();
                let b = generate("bloque_residencial", seed, GENERATOR_VERSION, size).unwrap();
                assert_eq!(a, b);
                let nodes: Vec<city_types::StructuralNode> = a
                    .nodes
                    .iter()
                    .map(|n| city_types::StructuralNode {
                        id: city_types::StructuralNodeId(n.id),
                        gltf_mesh_node: format!("struct_{}_mesh", n.id),
                        gltf_collider_node: format!("struct_{}_col", n.id),
                        hp: n.max_hp,
                        max_hp: n.max_hp,
                        is_load_bearing: n.is_load_bearing,
                        is_ground_anchor: n.is_ground_anchor,
                        supports: n.supports.iter().map(|&s| city_types::StructuralNodeId(s)).collect(),
                        state: city_types::NodeState::Intact,
                        fracture_prefab: None,
                    })
                    .collect();
                city_types::validate_structure(&nodes).unwrap_or_else(|e| panic!("{size:?} seed {seed}: {e}"));
                assert!(a.files.iter().all(|f| &f[0..4] == b"glTF"));
            }
        }
    }

    #[test]
    fn rejects_unknown_archetype_and_version() {
        assert_eq!(generate("x", 0, GENERATOR_VERSION, ManifestSize::S32), Err(ProcgenError::UnknownArchetype("x".into())));
        assert!(matches!(generate("bloque_residencial", 0, GENERATOR_VERSION + 1, ManifestSize::S32), Err(ProcgenError::VersionMismatch { .. })));
    }

    #[test]
    fn golden_digests() {
        let g = generate("bloque_residencial", 7, GENERATOR_VERSION, ManifestSize::S32).unwrap();
        assert_eq!(g.floors, 5);
        assert_eq!(digest(&g), [0x47c089c7ed2f1218, 0x59a91f2cd2900881, 0xa52c0dd4a76b21e3, 0x09da8bc0cae028b0, 0x54a45bc78e9662f4]);
    }
    /// Criterio F2 (documento 06 §5), disparo manual: la salida es idéntica byte a
    /// byte con los mismos (archetype, seed, generator_version, size). La igualdad
    /// entre plataformas la vigila `golden_digests` (automático); este test amplía
    /// la cobertura a los 3 tamaños y varias semillas cuando Nico lo dispara.
    #[test]
    #[ignore = "manual: tools/tests-manuales.sh"]
    fn manual_f2_procgen_byte_a_byte() {
        for size in [ManifestSize::S16, ManifestSize::S32, ManifestSize::S64] {
            for seed in [0u64, 1, 42, 123_456] {
                let a = generate("bloque_residencial", seed, GENERATOR_VERSION, size).unwrap();
                let b = generate("bloque_residencial", seed, GENERATOR_VERSION, size).unwrap();
                assert_eq!(a, b, "{size:?} seed {seed}");
                for (i, f) in a.files.iter().enumerate() {
                    assert_eq!(f, &b.files[i], "{} {size:?} seed {seed}", FILES[i]);
                }
            }
        }
    }
}
