//! Geometría y enlaces de navegación de una parcela a partir de sus `.glb` (documento 03 §7,
//! documento 04 §5): triángulos de `collision.glb` con su propietario (nodo estructural, hoja de
//! puerta o estática), pares `nav_link_<id>_a/_b` de `interior.glb` y enlaces de los portales.

use crate::contract::{classify_node_name, ContractNode, PortalPartKind};
use city_sim::pednav::{LinkKind, NavLink, NavPiece, PieceOwner};
use std::collections::BTreeMap;

type Mat4 = [[f32; 4]; 4];

fn mul(a: &Mat4, b: &Mat4) -> Mat4 {
    let mut r = [[0.0; 4]; 4];
    for (c, col) in r.iter_mut().enumerate() {
        for (row, v) in col.iter_mut().enumerate() {
            *v = (0..4).map(|k| a[k][row] * b[c][k]).sum();
        }
    }
    r
}

fn apply(m: &Mat4, p: [f32; 3]) -> [f32; 3] {
    let mut o = [0.0; 3];
    for (i, v) in o.iter_mut().enumerate() {
        *v = m[0][i] * p[0] + m[1][i] * p[1] + m[2][i] * p[2] + m[3][i];
    }
    o
}

const IDENTITY: Mat4 = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]];

/// Ancho de acera frontal incluido en el suelo exterior de la parcela (m): el extremo exterior del
/// enlace del portal está en el borde de la parcela (decisión 2.11).
pub const FRONT_SIDEWALK_M: f32 = 4.0;

fn owner_of(name: &str) -> Option<PieceOwner> {
    match classify_node_name(name)? {
        ContractNode::StructCol(n) | ContractNode::StructColPart(n) => Some(PieceOwner::Struct(n.0)),
        ContractNode::Portal(uid, PortalPartKind::Col) => Some(PieceOwner::Door(uid)),
        ContractNode::StaticCol(_) | ContractNode::Prop { col: true, .. } => Some(PieceOwner::Static),
        _ => None,
    }
}

/// Piezas de `collision.glb` más el suelo exterior (parcela de lado `2·parcel_half` y la acera
/// frontal), y enlaces de `interior.glb` y de los portales (`(uid, [a, b])`).
pub fn parcel_nav_source(collision: &[u8], interior: &[u8], portals: &[(u32, [[f32; 3]; 2])], parcel_half: f32) -> Result<(Vec<NavPiece>, Vec<NavLink>), String> {
    let mut pieces = Vec::new();
    let col = gltf::Gltf::from_slice(collision).map_err(|e| format!("collision.glb: {e}"))?;
    let blob = col.blob.as_deref();
    let mut stack: Vec<(gltf::Node, Mat4, Option<PieceOwner>)> =
        col.document.scenes().flat_map(|s| s.nodes()).map(|n| (n, IDENTITY, None)).collect();
    while let Some((node, parent, inherited)) = stack.pop() {
        let world = mul(&parent, &node.transform().matrix());
        let owner = node.name().and_then(owner_of).or(inherited);
        if let (Some(mesh), Some(owner)) = (node.mesh(), owner) {
            for prim in mesh.primitives() {
                let r = prim.reader(|_| blob);
                let Some(pos) = r.read_positions() else { continue };
                let vertices: Vec<[f32; 3]> = pos.map(|p| apply(&world, p)).collect();
                let idx: Vec<u32> = match r.read_indices() {
                    Some(i) => i.into_u32().collect(),
                    None => (0..vertices.len() as u32).collect(),
                };
                let indices = idx.chunks_exact(3).map(|t| [t[0], t[1], t[2]]).collect();
                pieces.push(NavPiece { owner, vertices, indices });
            }
        }
        for c in node.children() {
            stack.push((c, world, owner));
        }
    }
    let h = parcel_half;
    pieces.push(NavPiece {
        owner: PieceOwner::Static,
        vertices: vec![[-h, 0.0, -h - FRONT_SIDEWALK_M], [h, 0.0, -h - FRONT_SIDEWALK_M], [h, 0.0, h], [-h, 0.0, h]],
        indices: vec![[0, 2, 1], [0, 3, 2]],
    });

    let int = gltf::Gltf::from_slice(interior).map_err(|e| format!("interior.glb: {e}"))?;
    let mut ends: BTreeMap<u32, [Option<[f32; 3]>; 2]> = BTreeMap::new();
    let mut stack: Vec<(gltf::Node, Mat4)> = int.document.scenes().flat_map(|s| s.nodes()).map(|n| (n, IDENTITY)).collect();
    while let Some((node, parent)) = stack.pop() {
        let world = mul(&parent, &node.transform().matrix());
        if let Some(ContractNode::NavLink { id, is_b }) = node.name().and_then(classify_node_name) {
            ends.entry(id).or_default()[is_b as usize] = Some(apply(&world, [0.0; 3]));
        }
        for c in node.children() {
            stack.push((c, world));
        }
    }
    let mut links: Vec<NavLink> = portals.iter().map(|(uid, [a, b])| NavLink { kind: LinkKind::Portal(*uid), a: *a, b: *b }).collect();
    for (id, e) in ends {
        match e {
            [Some(a), Some(b)] => links.push(NavLink { kind: LinkKind::Stair(id), a, b }),
            _ => return Err(format!("nav_link_{id}: falta un extremo")),
        }
    }
    Ok((pieces, links))
}
