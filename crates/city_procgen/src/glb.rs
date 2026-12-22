//! Escritor glTF 2.0 binario (`.glb`) determinista (especificación glTF 2.0, §4.4 «GLB File Format
//! Specification», Khronos). Mismos datos de entrada → mismos bytes en cualquier plataforma: el JSON
//! se escribe a mano en un orden fijo y los `f32` con `Display` de Rust (representación decimal más
//! corta que conserva el valor, independiente de la plataforma).

use crate::mesh::{Look, Mesh};
use std::fmt::Write as _;

/// Nodo de la escena.
#[derive(Debug, Clone, PartialEq)]
pub struct Node {
    pub name: String,
    pub translation: Option<[f32; 3]>,
    pub mesh: Option<Mesh>,
    /// Primitivas con material PBR propio: (malla, color base RGBA lineal, escala de emisión).
    pub colored: Vec<(Mesh, [f32; 4], f32)>,
    pub children: Vec<Node>,
}

impl Node {
    pub fn mesh(name: impl Into<String>, mesh: Mesh) -> Self {
        Self { name: name.into(), translation: None, mesh: Some(mesh), colored: Vec::new(), children: Vec::new() }
    }

    pub fn colored(name: impl Into<String>, parts: Vec<(Mesh, [f32; 4], f32)>) -> Self {
        Self { name: name.into(), translation: None, mesh: None, colored: parts, children: Vec::new() }
    }

    pub fn empty(name: impl Into<String>, translation: [f32; 3]) -> Self {
        Self { name: name.into(), translation: Some(translation), mesh: None, colored: Vec::new(), children: Vec::new() }
    }
}

const GLB_MAGIC: u32 = 0x4654_6C67; // "glTF"
const CHUNK_JSON: u32 = 0x4E4F_534A;
const CHUNK_BIN: u32 = 0x004E_4942;
const ARRAY_BUFFER: u32 = 34962;
const ELEMENT_ARRAY_BUFFER: u32 = 34963;

fn f(v: f32) -> String {
    // `-0` → `0`: mismo texto para ±0.
    if v == 0.0 { "0".into() } else { format!("{v}") }
}

fn vec3(v: [f32; 3]) -> String {
    format!("[{},{},{}]", f(v[0]), f(v[1]), f(v[2]))
}

fn escape(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            c if (c as u32) < 0x20 => {
                let _ = write!(o, "\\u{:04x}", c as u32);
            }
            c => o.push(c),
        }
    }
    o
}

#[derive(Default)]
struct Builder {
    bin: Vec<u8>,
    nodes: Vec<String>,
    meshes: Vec<String>,
    accessors: Vec<String>,
    views: Vec<String>,
    materials: Vec<([f32; 4], f32, Option<Look>)>,
}

impl Builder {
    fn view(&mut self, data: &[u8], target: u32) -> usize {
        while !self.bin.len().is_multiple_of(4) {
            self.bin.push(0);
        }
        let offset = self.bin.len();
        self.bin.extend_from_slice(data);
        self.views.push(format!("{{\"buffer\":0,\"byteOffset\":{offset},\"byteLength\":{},\"target\":{target}}}", data.len()));
        self.views.len() - 1
    }

    /// Malla sin nombre: Bevy nombra la entidad de la primitiva con el nombre de la malla, y un
    /// nombre del contrato (p. ej. `struct_<id>_mesh`) la etiquetaría dos veces (documento 04 §5).
    fn material(&mut self, c: [f32; 4], emissive: f32, look: Option<Look>) -> usize {
        if let Some(i) = self.materials.iter().position(|x| *x == (c, emissive, look)) {
            return i;
        }
        self.materials.push((c, emissive, look));
        self.materials.len() - 1
    }

    fn primitive(&mut self, m: &Mesh, material: Option<usize>) -> String {
        let mut pos = Vec::with_capacity(m.positions.len() * 12);
        let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
        for p in &m.positions {
            for i in 0..3 {
                lo[i] = lo[i].min(p[i]);
                hi[i] = hi[i].max(p[i]);
                pos.extend_from_slice(&p[i].to_le_bytes());
            }
        }
        let mut nrm = Vec::with_capacity(m.normals.len() * 12);
        for n in &m.normals {
            for c in n {
                nrm.extend_from_slice(&c.to_le_bytes());
            }
        }
        let wide = m.positions.len() > u16::MAX as usize;
        let mut idx = Vec::with_capacity(m.indices.len() * if wide { 4 } else { 2 });
        for &i in &m.indices {
            if wide { idx.extend_from_slice(&i.to_le_bytes()) } else { idx.extend_from_slice(&(i as u16).to_le_bytes()) }
        }
        let count = m.positions.len();
        let vp = self.view(&pos, ARRAY_BUFFER);
        let vn = self.view(&nrm, ARRAY_BUFFER);
        let vi = self.view(&idx, ELEMENT_ARRAY_BUFFER);
        let a0 = self.accessors.len();
        self.accessors.push(format!(
            "{{\"bufferView\":{vp},\"componentType\":5126,\"count\":{count},\"type\":\"VEC3\",\"min\":{},\"max\":{}}}",
            vec3(lo),
            vec3(hi)
        ));
        self.accessors.push(format!("{{\"bufferView\":{vn},\"componentType\":5126,\"count\":{count},\"type\":\"VEC3\"}}"));
        self.accessors.push(format!(
            "{{\"bufferView\":{vi},\"componentType\":{},\"count\":{},\"type\":\"SCALAR\"}}",
            if wide { 5125 } else { 5123 },
            m.indices.len()
        ));
        // Textura y tangentes, solo en las mallas que las traen.
        let mut extra = String::new();
        if !m.uvs.is_empty() {
            debug_assert!(m.uvs.len() == count && m.tangents.len() == count);
            let bytes = |v: &[f32]| v.iter().flat_map(|c| c.to_le_bytes()).collect::<Vec<u8>>();
            for (name, kind, data) in [
                ("TEXCOORD_0", "VEC2", bytes(m.uvs.as_flattened())),
                ("TANGENT", "VEC4", bytes(m.tangents.as_flattened())),
            ] {
                let v = self.view(&data, ARRAY_BUFFER);
                let _ = write!(extra, ",\"{name}\":{}", self.accessors.len());
                self.accessors.push(format!("{{\"bufferView\":{v},\"componentType\":5126,\"count\":{count},\"type\":\"{kind}\"}}"));
            }
        }
        match material {
            Some(mi) => format!("{{\"attributes\":{{\"POSITION\":{a0},\"NORMAL\":{}{extra}}},\"indices\":{},\"material\":{mi},\"mode\":4}}", a0 + 1, a0 + 2),
            None => format!("{{\"attributes\":{{\"POSITION\":{a0},\"NORMAL\":{}{extra}}},\"indices\":{},\"mode\":4}}", a0 + 1, a0 + 2),
        }
    }

    fn mesh(&mut self, prims: Vec<String>) -> usize {
        self.meshes.push(format!("{{\"primitives\":[{}]}}", prims.join(",")));
        self.meshes.len() - 1
    }

    /// Añade el nodo y sus hijos; devuelve su índice.
    fn node(&mut self, n: &Node) -> usize {
        let children: Vec<usize> = n.children.iter().map(|c| self.node(c)).collect();
        let mut s = format!("{{\"name\":\"{}\"", escape(&n.name));
        if let Some(t) = n.translation {
            let _ = write!(s, ",\"translation\":{}", vec3(t));
        }
        let mut prims: Vec<String> = Vec::new();
        if let Some(m) = n.mesh.as_ref().filter(|m| !m.indices.is_empty()) {
            prims.push(self.primitive(m, None));
        }
        for (m, c, e) in n.colored.iter().filter(|(m, _, _)| !m.indices.is_empty()) {
            let mi = self.material(*c, *e, m.look);
            prims.push(self.primitive(m, Some(mi)));
        }
        if !prims.is_empty() {
            let mi = self.mesh(prims);
            let _ = write!(s, ",\"mesh\":{mi}");
        }
        if !children.is_empty() {
            let list: Vec<String> = children.iter().map(|c| c.to_string()).collect();
            let _ = write!(s, ",\"children\":[{}]", list.join(","));
        }
        s.push('}');
        self.nodes.push(s);
        self.nodes.len() - 1
    }
}

/// Serializa una escena (raíces en el orden dado) a `.glb`.
pub fn write(roots: &[Node], generator: &str) -> Vec<u8> {
    let mut b = Builder::default();
    let scene: Vec<String> = roots.iter().map(|n| b.node(n).to_string()).collect();
    while !b.bin.len().is_multiple_of(4) {
        b.bin.push(0);
    }
    let mut json = format!("{{\"asset\":{{\"version\":\"2.0\",\"generator\":\"{}\"}},\"scene\":0,\"scenes\":[{{\"nodes\":[{}]}}],\"nodes\":[{}]", escape(generator), scene.join(","), b.nodes.join(","));
    if !b.meshes.is_empty() {
        let _ = write!(
            json,
            ",\"meshes\":[{}],\"accessors\":[{}],\"bufferViews\":[{}],\"buffers\":[{{\"byteLength\":{}}}]",
            b.meshes.join(","),
            b.accessors.join(","),
            b.views.join(","),
            b.bin.len()
        );
    }
    if !b.materials.is_empty() {
        let mats: Vec<String> = b.materials.iter().map(|(c, e, look)| {
            // Sin nombre, el texto es el de siempre, letra por letra.
            let (name, rough, mode) = match look {
                Some(l) => (
                    format!("\"name\":\"{}\",", escape(l.name)),
                    f(l.roughness),
                    if l.masked { ",\"alphaMode\":\"MASK\",\"alphaCutoff\":0.5,\"doubleSided\":true" } else { "" },
                ),
                None => (String::new(), "0.9".into(), ""),
            };
            format!(
                "{{{name}\"pbrMetallicRoughness\":{{\"baseColorFactor\":[{},{},{},{}],\"metallicFactor\":0,\"roughnessFactor\":{rough}}},\"emissiveFactor\":[{},{},{}]{mode}}}",
                f(c[0]), f(c[1]), f(c[2]), f(c[3]), f(c[0] * e), f(c[1] * e), f(c[2] * e)
            )
        }).collect();
        let _ = write!(json, ",\"materials\":[{}]", mats.join(","));
    }
    json.push('}');
    let mut jb = json.into_bytes();
    while !jb.len().is_multiple_of(4) {
        jb.push(b' ');
    }
    let has_bin = !b.bin.is_empty();
    let total = 12 + 8 + jb.len() + if has_bin { 8 + b.bin.len() } else { 0 };
    let mut out = Vec::with_capacity(total);
    out.extend_from_slice(&GLB_MAGIC.to_le_bytes());
    out.extend_from_slice(&2u32.to_le_bytes());
    out.extend_from_slice(&(total as u32).to_le_bytes());
    out.extend_from_slice(&(jb.len() as u32).to_le_bytes());
    out.extend_from_slice(&CHUNK_JSON.to_le_bytes());
    out.extend_from_slice(&jb);
    if has_bin {
        out.extend_from_slice(&(b.bin.len() as u32).to_le_bytes());
        out.extend_from_slice(&CHUNK_BIN.to_le_bytes());
        out.extend_from_slice(&b.bin);
    }
    out
}
