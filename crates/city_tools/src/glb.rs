//! Lectura de los `.glb` de una parcela: nodos con nombre, triángulos, imágenes y cajas.

use std::path::Path;

#[derive(Debug, Clone)]
pub struct GlbNode {
    pub name: String,
    /// Caja de la geometría del nodo en coordenadas de la escena (None si no tiene malla).
    pub aabb: Option<([f32; 3], [f32; 3])>,
}

#[derive(Debug, Clone, Default)]
pub struct GlbInfo {
    pub bytes: u64,
    pub nodes: Vec<GlbNode>,
    pub triangles: u64,
    /// (tipo MIME, ancho, alto) de cada imagen; ancho/alto 0 si no se pudieron leer.
    pub images: Vec<(String, u32, u32)>,
}

type Mat4 = [[f32; 4]; 4];

fn mul(a: &Mat4, b: &Mat4) -> Mat4 {
    // Matrices por columnas (glTF): (a·b)[c][r] = Σk a[k][r]·b[c][k].
    let mut o = [[0.0; 4]; 4];
    for c in 0..4 {
        for r in 0..4 {
            o[c][r] = (0..4).map(|k| a[k][r] * b[c][k]).sum();
        }
    }
    o
}

fn apply(m: &Mat4, p: [f32; 3]) -> [f32; 3] {
    let mut o = [0.0; 3];
    for (r, v) in o.iter_mut().enumerate() {
        *v = m[0][r] * p[0] + m[1][r] * p[1] + m[2][r] * p[2] + m[3][r];
    }
    o
}

pub fn read(path: &Path) -> Result<GlbInfo, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    read_bytes(&bytes).map_err(|e| format!("{}: {e}", path.display()))
}

/// Igual que [`read`], sobre el contenido ya cargado (parcelas procedurales, `city_procgen`).
pub fn read_bytes(bytes: &[u8]) -> Result<GlbInfo, String> {
    let glb = gltf::Gltf::from_slice(bytes).map_err(|e| e.to_string())?;
    let doc = &glb.document;
    let mut info = GlbInfo { bytes: bytes.len() as u64, ..Default::default() };
    let identity: Mat4 = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]];
    let mut stack: Vec<(gltf::Node, Mat4)> = doc.scenes().flat_map(|s| s.nodes()).map(|n| (n, identity)).collect();
    while let Some((node, parent)) = stack.pop() {
        let world = mul(&parent, &node.transform().matrix());
        let mut aabb: Option<([f32; 3], [f32; 3])> = None;
        if let Some(mesh) = node.mesh() {
            for prim in mesh.primitives() {
                if prim.mode() == gltf::mesh::Mode::Triangles {
                    let count = prim.indices().map(|a| a.count()).or_else(|| prim.get(&gltf::Semantic::Positions).map(|a| a.count())).unwrap_or(0);
                    info.triangles += count as u64 / 3;
                }
                let b = prim.bounding_box();
                for i in 0..8 {
                    let c = [
                        if i & 1 == 0 { b.min[0] } else { b.max[0] },
                        if i & 2 == 0 { b.min[1] } else { b.max[1] },
                        if i & 4 == 0 { b.min[2] } else { b.max[2] },
                    ];
                    let p = apply(&world, c);
                    let (lo, hi) = aabb.get_or_insert((p, p));
                    for k in 0..3 {
                        lo[k] = lo[k].min(p[k]);
                        hi[k] = hi[k].max(p[k]);
                    }
                }
            }
        }
        if let Some(name) = node.name() {
            info.nodes.push(GlbNode { name: name.to_string(), aabb });
        }
        for child in node.children() {
            stack.push((child, world));
        }
    }
    let blob = glb.blob.as_deref().unwrap_or(&[]);
    for img in doc.images() {
        let (mime, data): (String, Option<&[u8]>) = match img.source() {
            gltf::image::Source::View { view, mime_type } => {
                let s = view.offset();
                (mime_type.to_string(), blob.get(s..s + view.length()))
            }
            gltf::image::Source::Uri { mime_type, .. } => (mime_type.unwrap_or("desconocido").to_string(), None),
        };
        // KTX2: pixelWidth y pixelHeight (u32 LE) en los bytes 20 y 24 (especificación KTX 2.0 §3).
        let (w, h) = data
            .filter(|d| mime == "image/ktx2" && d.len() >= 28)
            .map(|d| (u32::from_le_bytes(d[20..24].try_into().unwrap()), u32::from_le_bytes(d[24..28].try_into().unwrap())))
            .unwrap_or((0, 0));
        info.images.push((mime, w, h));
    }
    Ok(info)
}

/// Una malla suelta, sin mirar en qué nodo está.
#[derive(Debug, Clone, Copy)]
pub struct MeshInfo {
    pub triangles: u64,
    pub min: [f32; 3],
    pub max: [f32; 3],
}

/// Todas las mallas del archivo, en su orden (los coches no llevan escena).
pub fn meshes(path: &Path) -> Result<Vec<MeshInfo>, String> {
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    let glb = gltf::Gltf::from_slice(&bytes).map_err(|e| e.to_string())?;
    glb.document
        .meshes()
        .map(|m| {
            let p = m.primitives().next().ok_or("hay una malla vacía")?;
            let b = p.bounding_box();
            let count = p.indices().map(|a| a.count()).or_else(|| p.get(&gltf::Semantic::Positions).map(|a| a.count())).unwrap_or(0);
            Ok(MeshInfo { triangles: count as u64 / 3, min: b.min, max: b.max })
        })
        .collect()
}
