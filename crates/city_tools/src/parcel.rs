//! Comprobaciones 2–7 del documento 05 §2 sobre una carpeta de parcela.

use crate::glb::{self, GlbInfo};
use crate::{Report, Status};
use city_proto::{Budgets, ManifestSize, ManifestSource, ParcelManifest};
use city_types::*;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

pub const FILES: [&str; 5] = ["exterior_lod0.glb", "exterior_lod1.glb", "exterior_lod2.glb", "interior.glb", "collision.glb"];

/// Presupuesto de triángulos del exterior por tamaño (documento 04 §2.1): LOD0, LOD1, LOD2.
pub fn exterior_budget(size: ManifestSize) -> [u64; 3] {
    match size {
        ManifestSize::S16 => [6_250, 1_875, 375],
        ManifestSize::S32 => [25_000, 7_500, 1_500],
        ManifestSize::S64 => [100_000, 30_000, 6_000],
    }
}

/// Lado máximo de textura (documento 04 §2.1).
pub const MAX_TEXTURE_PX: u32 = 2048;
/// Tolerancia de la orientación del portal de acceso (m): el marco está a esta distancia como
/// máximo de `local_pos` en planta y de la cara frontal (−Z) de `exterior_lod0.glb`.
pub const PORTAL_TOLERANCE_M: f32 = 1.0;

pub struct Loaded {
    pub folder: String,
    pub manifest: ParcelManifest,
    pub placement: Option<ParcelPlacement>,
}

pub fn load_manifest(dir: &Path, r: &mut Report) -> Option<Loaded> {
    let folder = dir.file_name()?.to_string_lossy().into_owned();
    let text = match std::fs::read_to_string(dir.join("manifest.toml")) {
        Ok(t) => t,
        Err(e) => {
            r.add(&folder, 2, Status::Error, format!("manifest.toml: {e}"));
            return None;
        }
    };
    let manifest = match ParcelManifest::from_toml(&text) {
        Ok(m) => m,
        Err(e) => {
            r.add(&folder, 2, Status::Error, format!("manifest.toml: {e}"));
            return None;
        }
    };
    Some(Loaded { folder, manifest, placement: None })
}

pub fn to_nodes(m: &ParcelManifest) -> Vec<StructuralNode> {
    m.nodes
        .iter()
        .map(|n| StructuralNode {
            id: StructuralNodeId(n.id),
            gltf_mesh_node: n.mesh.clone().unwrap_or_default(),
            gltf_collider_node: n.collider.clone().unwrap_or_default(),
            hp: n.max_hp,
            max_hp: n.max_hp,
            is_load_bearing: n.is_load_bearing,
            is_ground_anchor: n.is_ground_anchor,
            supports: n.supports.iter().map(|&s| StructuralNodeId(s)).collect(),
            state: NodeState::Intact,
            fracture_prefab: n.fracture_prefab.clone(),
        })
        .collect()
}

/// Comprobaciones 2 (salvo solapes, que se hacen por distrito), 3, 4, 5, 6 y 7.
pub fn check(dir: &Path, p: &mut Loaded, budgets: &Budgets, r: &mut Report) {
    let f = p.folder.clone();
    // 6. Parcelas procedurales: se regenera el edificio y se valida su salida con las mismas
    // comprobaciones que una parcela manual (documento 05 §2).
    let mut generated: Option<city_procgen::Generated> = None;
    let generated_source = match &p.manifest.source {
        ManifestSource::Procedural { archetype, seed, generator_version } => Some(format!("{archetype} seed={seed} generator_version={generator_version}")),
        ManifestSource::Imported { seed, generator_version, place, buildings, .. } => {
            Some(format!("importado «{place}» seed={seed} generator_version={generator_version}: {} volúmenes", buildings.len()))
        }
        ManifestSource::Handcrafted => None,
    };
    if let Some(source_desc) = generated_source {
        if !p.manifest.nodes.is_empty() || !p.manifest.portals.is_empty() {
            r.add(&f, 6, Status::Error, "parcela generada con [[node]] o [[portal]]: los genera city_procgen".into());
        }
        let stray: Vec<&str> = FILES.iter().copied().filter(|x| dir.join(x).exists()).collect();
        if !stray.is_empty() {
            r.add(&f, 6, Status::Error, format!("parcela generada con archivos propios ({}): los genera city_procgen", stray.join(", ")));
        }
        match city_procgen::expand_manifest(&p.manifest) {
            Ok(Some((full, g))) => {
                r.add(
                    &f,
                    6,
                    Status::Ok,
                    format!("{source_desc}: {} plantas, {} nodos", g.floors, g.nodes.len()),
                );
                p.manifest = full;
                generated = Some(g);
            }
            Ok(None) => unreachable!(),
            Err(e) => {
                r.add(&f, 6, Status::Error, e.to_string());
                return;
            }
        }
    }
    let m = &p.manifest;

    // 7. Licencia (se informa antes porque manifest.validate la incluye).
    let lic_ok = matches!(m.license.as_str(), "CC0-1.0" | "CC-BY-4.0");
    let authors_ok = !m.authors.is_empty() && m.authors.iter().all(|a| !a.trim().is_empty());
    let prov_ok = !m.provenance.trim().is_empty();
    if lic_ok && authors_ok && prov_ok {
        r.add(&f, 7, Status::Ok, format!("{}; autores: {}", m.license, m.authors.join(", ")));
    } else {
        if !lic_ok {
            r.add(&f, 7, Status::Error, format!("licencia «{}» no admitida (CC0-1.0 o CC-BY-4.0)", m.license));
        }
        if !authors_ok {
            r.add(&f, 7, Status::Error, "falta autor".into());
        }
        if !prov_ok {
            r.add(&f, 7, Status::Error, "falta procedencia".into());
        }
    }

    // 2. Carpeta, colocación en manzana y regla de fachada.
    match m.validate(&f) {
        Ok(pl) => {
            match m.check_placement(&pl) {
                Ok(()) => r.add(&f, 2, Status::Ok, format!("carpeta y coordenadas coinciden; manzana y fachada {:?} correctas", pl.facing)),
                Err(e) => r.add(&f, 2, Status::Error, format!("colocación: {e:?} (documento 03 §1.3)")),
            }
            p.placement = Some(pl);
        }
        Err(e) if lic_ok => r.add(&f, 2, Status::Error, format!("manifest: {e}")),
        Err(_) => {}
    }
    // Reserva (2) y cotas (3): en main, con los registros de distrito (crate::district).

    if generated.is_none() {
        r.add(&f, 6, Status::NotApplicable, "parcela manual".into());
    }

    // Lectura de los .glb (de la carpeta, o generados).
    let mut glbs: BTreeMap<&str, GlbInfo> = BTreeMap::new();
    for (i, file) in FILES.into_iter().enumerate() {
        let read = match &generated {
            Some(g) => glb::read_bytes(&g.files[i]),
            None => glb::read(&dir.join(file)),
        };
        match read {
            Ok(g) => {
                glbs.insert(file, g);
            }
            Err(e) => r.add(&f, 5, Status::Error, format!("{file}: {e}")),
        }
    }
    if glbs.len() != FILES.len() {
        return;
    }

    // 4. Presupuestos.
    let ext = exterior_budget(m.size);
    for (i, file) in FILES[..3].iter().enumerate() {
        let t = glbs[file].triangles;
        let st = if t <= ext[i] { Status::Ok } else { Status::Error };
        r.add(&f, 4, st, format!("{file}: {t} triángulos (límite {}, documento 04 §2.1)", ext[i]));
    }
    let empty = city_proto::SizeBudgets::default();
    let pb = budgets.parcel.for_size(m.size).unwrap_or(&empty);
    let section = match m.size {
        ManifestSize::S16 => "parcel.s16",
        ManifestSize::S32 => "parcel.s32",
        ManifestSize::S64 => "parcel.s64",
    };
    let mut limit = |file: &str, what: &str, value: u64, max: Option<u64>, key: &str| match max {
        Some(max) => {
            let st = if value <= max { Status::Ok } else { Status::Error };
            r.add(&f, 4, st, format!("{file}: {value} {what} (límite {max})"));
        }
        None => r.add(&f, 4, Status::Error, format!("{file}: {value} {what}; falta `[{section}] {key}` en budgets.toml (documento 04 §2.2: se rechaza sin límite)")),
    };
    limit("interior.glb", "triángulos", glbs["interior.glb"].triangles, pb.interior_max_triangles.map(u64::from), "interior_max_triangles");
    limit("interior.glb", "bytes", glbs["interior.glb"].bytes, pb.interior_max_bytes, "interior_max_bytes");
    limit("collision.glb", "triángulos", glbs["collision.glb"].triangles, pb.collision_max_triangles.map(u64::from), "collision_max_triangles");
    limit("collision.glb", "bytes", glbs["collision.glb"].bytes, pb.collision_max_bytes, "collision_max_bytes");
    limit("manifest.toml", "nodos estructurales", m.nodes.len() as u64, pb.max_structural_nodes.map(u64::from), "max_structural_nodes");
    for (file, g) in &glbs {
        for (mime, w, h) in &g.images {
            if mime != "image/ktx2" {
                r.add(&f, 4, Status::Error, format!("{file}: textura {mime}; se exige KTX2 (documento 04 §2.1)"));
            } else if *w > MAX_TEXTURE_PX || *h > MAX_TEXTURE_PX || *w == 0 {
                r.add(&f, 4, Status::Error, format!("{file}: textura {w}×{h}; máximo {MAX_TEXTURE_PX}×{MAX_TEXTURE_PX}"));
            }
        }
    }

    // 5. Nomenclatura y estructura.
    let before = r.errors();
    let mut by_file: BTreeMap<&str, Vec<(ContractNode, &glb::GlbNode)>> = BTreeMap::new();
    for (file, g) in &glbs {
        for n in &g.nodes {
            let Some(c) = classify_node_name(&n.name) else {
                r.add(&f, 5, Status::Error, format!("{file}: nombre fuera del contrato «{}» (documento 04 §5)", n.name));
                continue;
            };
            // Nodos admitidos en cada archivo (documento 04 §5).
            let ok = matches!(
                (*file, c),
                ("exterior_lod0.glb" | "exterior_lod1.glb", ContractNode::StructMesh(_))
                    | ("exterior_lod0.glb" | "exterior_lod1.glb" | "interior.glb", ContractNode::Portal(_, PortalPartKind::Frame | PortalPartKind::Leaf))
                    | ("exterior_lod2.glb", ContractNode::Lod2Proxy)
                    | ("interior.glb", ContractNode::StructMesh(_) | ContractNode::Room { .. } | ContractNode::NavLink { .. } | ContractNode::Prop { col: false, .. })
                    | ("collision.glb", ContractNode::StructCol(_) | ContractNode::StructColPart(_) | ContractNode::StaticCol(_) | ContractNode::Prop { col: true, .. })
                    | ("collision.glb", ContractNode::Portal(_, PortalPartKind::Col))
            );
            if !ok {
                r.add(&f, 5, Status::Error, format!("{file}: «{}» no pertenece a este archivo (documento 04 §5)", n.name));
            }
            by_file.entry(file).or_default().push((c, n));
        }
    }
    let ids = |file: &str, want_col: bool| -> BTreeSet<u32> {
        by_file
            .get(file)
            .into_iter()
            .flatten()
            .filter_map(|(c, _)| match (c, want_col) {
                (ContractNode::StructMesh(id), false) | (ContractNode::StructCol(id), true) => Some(id.0),
                _ => None,
            })
            .collect()
    };
    let lod0 = ids("exterior_lod0.glb", false);
    let lod1 = ids("exterior_lod1.glb", false);
    let meshes: BTreeSet<u32> = lod0.union(&ids("interior.glb", false)).copied().collect();
    let cols = ids("collision.glb", true);
    let declared: BTreeSet<u32> = m.nodes.iter().map(|n| n.id).collect();
    let diff = |a: &BTreeSet<u32>, b: &BTreeSet<u32>| a.difference(b).copied().collect::<Vec<_>>();
    if meshes != cols {
        r.add(&f, 5, Status::Error, format!("regla 5: mallas sin colisionador {:?}; colisionadores sin malla {:?}", diff(&meshes, &cols), diff(&cols, &meshes)));
    }
    if lod0 != lod1 {
        r.add(&f, 5, Status::Error, format!("LOD0 ≠ LOD1: solo LOD0 {:?}; solo LOD1 {:?}", diff(&lod0, &lod1), diff(&lod1, &lod0)));
    }
    if meshes != declared {
        r.add(&f, 5, Status::Error, format!("nodos del manifest sin malla {:?}; mallas sin nodo en el manifest {:?}", diff(&declared, &meshes), diff(&meshes, &declared)));
    }
    // Portales.
    let portal_parts = |kind: PortalPartKind| -> BTreeSet<u32> {
        by_file
            .values()
            .flatten()
            .filter_map(|(c, _)| match c {
                ContractNode::Portal(u, k) if *k == kind => Some(*u),
                _ => None,
            })
            .collect()
    };
    let frames = portal_parts(PortalPartKind::Frame);
    let pcols = portal_parts(PortalPartKind::Col);
    let declared_portals: BTreeSet<u32> = m.portals.iter().map(|p| p.uid).collect();
    if frames != declared_portals || !pcols.is_subset(&declared_portals) {
        r.add(&f, 5, Status::Error, format!("portales: manifest {declared_portals:?}, marcos {frames:?}, colisionadores {pcols:?}"));
    }
    // Habitaciones y enlaces de navegación.
    let mut rooms = BTreeSet::new();
    let mut links: BTreeMap<u32, [bool; 2]> = BTreeMap::new();
    for (c, n) in by_file.get("interior.glb").into_iter().flatten() {
        match c {
            ContractNode::Room { id, .. } => {
                if !rooms.insert(*id) {
                    r.add(&f, 5, Status::Error, format!("«{}»: id de habitación repetido (decisión 2.16)", n.name));
                }
            }
            ContractNode::NavLink { id, is_b } => links.entry(*id).or_default()[*is_b as usize] = true,
            _ => {}
        }
    }
    for (id, ends) in &links {
        if ends != &[true, true] {
            r.add(&f, 5, Status::Error, format!("nav_link_{id}: falta un extremo (_a/_b)"));
        }
    }
    for p in &m.portals {
        for room in &p.rooms {
            if !rooms.contains(room) {
                r.add(&f, 5, Status::Error, format!("portal {}: la habitación {room} no tiene room_vol", p.uid));
            }
        }
    }
    // Orientación de los portales de acceso (fachada hacia −Z, documento 04 §2).
    let front_z = glbs["exterior_lod0.glb"].nodes.iter().filter_map(|n| n.aabb).map(|(lo, _)| lo[2]).fold(f32::INFINITY, f32::min);
    for p in m.portals.iter().filter(|p| p.rooms.len() == 1) {
        let frame = by_file.values().flatten().find(|(c, _)| *c == ContractNode::Portal(p.uid, PortalPartKind::Frame)).and_then(|(_, n)| n.aabb);
        let Some((lo, hi)) = frame else { continue };
        let c = [(lo[0] + hi[0]) / 2.0, (lo[2] + hi[2]) / 2.0];
        let near_pos = (c[0] - p.local_pos[0]).hypot(c[1] - p.local_pos[2]) <= PORTAL_TOLERANCE_M;
        // En una manzana importada irregular la fachada principal no tiene por qué ser el punto
        // más frontal de la parcela (un ala puede adelantarse): basta que mire a −Z local.
        let imported = matches!(m.source, ManifestSource::Imported { .. });
        let on_front = c[1] < 0.0 && (imported || (c[1] - front_z).abs() <= PORTAL_TOLERANCE_M);
        if !(near_pos && on_front) {
            r.add(&f, 5, Status::Error, format!("portal de acceso {}: marco en ({:.2}, {:.2}); se espera en la fachada −Z (z ≈ {front_z:.2}) junto a local_pos", p.uid, c[0], c[1]));
        }
    }
    // Grafo estructural.
    let nodes = to_nodes(m);
    match validate_structure(&nodes) {
        Ok(()) => {}
        Err(e) => r.add(&f, 5, Status::Error, format!("grafo: {e} (documento 03 §5.2)")),
    }
    if r.errors() == before {
        r.add(&f, 5, Status::Ok, format!("{} nodos, {} portales, {} habitaciones; structural_hash = {:#018x}", nodes.len(), m.portals.len(), rooms.len(), structural_hash(&nodes)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PILOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../ciudades/ejemplo/parcels/d0_0_m01_01");

    fn budgets_full() -> Budgets {
        Budgets::from_toml(
            "[simulation]\ndamaged_hp_ratio = 0.5\n[parcel.s32]\nmax_structural_nodes = 100\ninterior_max_triangles = 10000\n\
             interior_max_bytes = 1000000\ncollision_max_triangles = 10000\ncollision_max_bytes = 1000000\n",
        )
        .unwrap()
    }

    /// Copia el piloto a una carpeta temporal con el mismo nombre y aplica `patch` a un archivo.
    fn run(patch: Option<(&str, &[u8], &[u8])>) -> Report {
        let base = std::env::temp_dir().join(format!("city_tools_test_{}_{}", std::process::id(), patch.map(|p| p.0.len() + p.1.len() * 7).unwrap_or(0)));
        let dir = base.join("d0_0_m01_01");
        std::fs::create_dir_all(&dir).unwrap();
        for f in FILES.iter().chain(["manifest.toml"].iter()) {
            let mut b = std::fs::read(Path::new(PILOT).join(f)).unwrap();
            if let Some((file, from, to)) = patch
                && file == *f
            {
                assert_eq!(from.len(), to.len(), "el parche conserva la longitud");
                let i = b.windows(from.len()).position(|w| w == from).expect("texto a parchear");
                b[i..i + from.len()].copy_from_slice(to);
            }
            std::fs::write(dir.join(f), b).unwrap();
        }
        let mut r = Report::default();
        let mut p = load_manifest(&dir, &mut r).unwrap();
        check(&dir, &mut p, &budgets_full(), &mut r);
        std::fs::remove_dir_all(&base).ok();
        r
    }

    fn errors(r: &Report) -> Vec<String> {
        r.rows.iter().filter(|x| x.2 == Status::Error).map(|x| format!("{}: {}", x.1, x.3)).collect()
    }

    /// Edificios procedurales de los 3 tamaños y 48 semillas (todas las alturas) con el `budgets.toml`
    /// real: sin errores en las comprobaciones 2–7.
    #[test]
    fn procedural_parcels_pass_with_repository_budgets() {
        let budgets = Budgets::from_toml(&std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/budgets.toml")).unwrap()).unwrap();
        let base = std::env::temp_dir().join(format!("city_tools_procgen_{}", std::process::id()));
        for (folder, module, size) in [("d0_0_m05_01", [5, 1], "16x16"), ("d0_0_m03_01", [3, 1], "32x32"), ("d0_0_m01_01", [1, 1], "64x64")] {
            let dir = base.join(folder);
            std::fs::create_dir_all(&dir).unwrap();
            for seed in 0..48u64 {
                let text = format!(
                    "district = [0, 0]\nmodule = [{}, {}]\nsize = \"{size}\"\nfacing = \"North\"\nauthors = [\"T\"]\nlicense = \"CC0-1.0\"\n\
                     provenance = \"test\"\n[source]\nkind = \"procedural\"\narchetype = \"bloque_residencial\"\nseed = {seed}\ngenerator_version = {}\n",
                    module[0],
                    module[1],
                    city_procgen::GENERATOR_VERSION
                );
                std::fs::write(dir.join("manifest.toml"), text).unwrap();
                let mut r = Report::default();
                let mut p = load_manifest(&dir, &mut r).unwrap();
                check(&dir, &mut p, &budgets, &mut r);
                assert!(errors(&r).is_empty(), "{size} seed {seed}: {:?}", errors(&r));
            }
        }
        std::fs::remove_dir_all(&base).ok();
    }

    #[test]
    fn pilot_passes_with_all_budgets() {
        let r = run(None);
        assert!(errors(&r).is_empty(), "{:?}", errors(&r));
    }

    #[test]
    fn missing_budget_is_an_error() {
        let dir = Path::new(PILOT);
        let mut r = Report::default();
        let mut p = load_manifest(dir, &mut r).unwrap();
        check(dir, &mut p, &Budgets::from_toml("[simulation]\ndamaged_hp_ratio = 0.5\n").unwrap(), &mut r);
        assert_eq!(errors(&r).len(), 5, "{:?}", errors(&r));
    }

    #[test]
    fn detects_lod1_mismatch_unknown_name_and_bad_license() {
        let e = errors(&run(Some(("exterior_lod1.glb", b"\"struct_300_mesh\"", b"\"struct_399_mesh\""))));
        assert!(e.iter().any(|x| x.contains("LOD0 ≠ LOD1")), "{e:?}");
        let e = errors(&run(Some(("collision.glb", b"\"portal_1_col\"", b"\"portal_1_cXl\""))));
        assert!(e.iter().any(|x| x.contains("fuera del contrato")), "{e:?}");
        let e = errors(&run(Some(("manifest.toml", b"license = \"CC0-1.0\"", b"license = \"CC0-9.9\""))));
        assert!(e.iter().any(|x| x.starts_with("7:")), "{e:?}");
    }

    /// Criterio F2 (documento 06 §5), disparo manual: una parcela con nodo huérfano
    /// (apoyo inexistente), ciclo en supports, nodo no anclado, presupuesto excedido,
    /// solape, vial pisado o sin fachada a vial es rechazada.
    #[test]
    #[ignore = "manual: tools/tests-manuales.sh"]
    fn manual_f2_parcelas_invalidas_rechazadas() {
        use city_types::{
            validate_layout, validate_structure, DistrictCoord, Facing, GraphError, ModuleCoord,
            ParcelPlacement, ParcelSize, PlacementError, StructuralNode, StructuralNodeId,
        };
        // Huérfano en el piloto real: el nodo 1 apoya a un nodo inexistente.
        let e = errors(&run(Some(("manifest.toml", b"supports = [10, 11", b"supports = [99, 11"))));
        assert!(e.iter().any(|x| x.contains("inexistente")), "huérfano: {e:?}");
        // Presupuesto excedido: límites ridículos sobre el piloto válido.
        let tiny = Budgets::from_toml(
            "[simulation]\ndamaged_hp_ratio = 0.5\n[parcel.s32]\nmax_structural_nodes = 1\n\
             interior_max_triangles = 1\ninterior_max_bytes = 1\ncollision_max_triangles = 1\n\
             collision_max_bytes = 1\n",
        )
        .unwrap();
        let dir = Path::new(PILOT);
        let mut r = Report::default();
        let mut p = load_manifest(dir, &mut r).unwrap();
        check(dir, &mut p, &tiny, &mut r);
        assert!(errors(&r).iter().filter(|x| x.starts_with("4:")).count() >= 5, "presupuesto: {:?}", errors(&r));
        // Ciclo y no anclado en el grafo.
        let mk = |id: u32, anchor: bool, sup: &[u32]| StructuralNode {
            id: StructuralNodeId(id),
            gltf_mesh_node: format!("struct_{id}_mesh"),
            gltf_collider_node: format!("struct_{id}_col"),
            hp: 10.0,
            max_hp: 10.0,
            is_load_bearing: true,
            is_ground_anchor: anchor,
            supports: sup.iter().map(|&s| StructuralNodeId(s)).collect(),
            state: city_types::NodeState::Intact,
            fracture_prefab: None,
        };
        assert_eq!(
            validate_structure(&[mk(1, true, &[2]), mk(2, false, &[3]), mk(3, false, &[2])]),
            Err(GraphError::Cycle)
        );
        assert_eq!(
            validate_structure(&[mk(1, true, &[]), mk(2, false, &[])]),
            Err(GraphError::Unanchored(StructuralNodeId(2)))
        );
        // Solape, vial pisado y sin fachada a vial en la colocación.
        let d = DistrictCoord::new(0, 0);
        let pl = |mx, mz, size, facing| ParcelPlacement { district: d, module: ModuleCoord { mx, mz }, size, facing };
        assert_eq!(pl(0, 1, ParcelSize::S16, Facing::North).validate(), Err(PlacementError::OnRoad));
        assert_eq!(pl(3, 3, ParcelSize::S16, Facing::North).validate(), Err(PlacementError::NoRoadFrontage));
        let overlap = [pl(1, 1, ParcelSize::S32, Facing::North), pl(2, 1, ParcelSize::S16, Facing::North)];
        assert_eq!(validate_layout(&overlap), Err((1, PlacementError::Overlap { other: 0 })));
    }

    #[test]
    fn hash_matches_game() {
        let text = std::fs::read_to_string(Path::new(PILOT).join("manifest.toml")).unwrap();
        let m = ParcelManifest::from_toml(&text).unwrap();
        let sim = city_sim::ParcelSim::from_manifest(&m, "d0_0_m01_01").unwrap();
        assert_eq!(structural_hash(&to_nodes(&m)), sim.structural_hash);
    }
}
