//! Generación procedural de peatones (MakeHuman CC0): malla base diezmada con morphs
//! (sexo, edad, peso, músculo) y prendas reales de los *system assets* de MakeHuman,
//! ajustadas al cuerpo con el *fitting* `.mhclo` horneado a morphs. Cada peatón se
//! genera por semilla en una sola malla con colores por vértice (piel, parte superior,
//! parte inferior, calzado y pelo), a presupuesto de multitud.
//!
//! Datos en `assets/pedestrians/` (procedencia y licencia CC0 en su `README.md`):
//! - `peatones.bin`: `[u32 jsonLen][manifest][bloques]`. Por pieza: base y 6 deltas
//!   de morph `i16` en milímetros, UV `u16` normalizadas ya remapeadas al atlas,
//!   zona por vértice (0 superior / 1 inferior) e índices `u32`. El cuerpo va por
//!   conjunto (`cuerpo_<conjunto>`, caras bajo la ropa eliminadas con el
//!   `delete_verts` del `.mhclo`) diezmado con meshoptimizer desde la malla héroe
//!   de 26.756 triángulos, no por clustering: la versión anterior (760 vértices)
//!   deformaba los contornos a distancia de juego.
//! - `atlas.png` (4096²): pieles a 1024² en la fila superior y conjuntos (10),
//!   calzado (3), pelo (5) y ojo a 768² debajo; el binario codifica la tesela
//!   en rejilla 5×5 y `mesh` remapea al rectángulo real. La tesela anterior de
//!   384² para todo el cuerpo dejaba la cara en ~150 px: borrosa de cerca.
//!   En las pieles van borrados los párpados pintados y las cuencas rojas del
//!   original (doble ojo con el globo procedural) y suavizados los labios.
//!
//! La malla lleva pesos de hueso (`crate::pedestrian_anim`) para caminar con
//! skinning en GPU. Sin simulación de tela: la ropa sigue al cuerpo vía morphs.

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use std::collections::BTreeMap;
use std::path::Path;

/// Conjuntos masculinos CC0 incluidos en `ropa.bin`.
pub const OUTFITS_M: [&str; 6] = [
    "male_casualsuit01",
    "male_casualsuit02",
    "male_casualsuit03",
    "male_casualsuit04",
    "male_casualsuit05",
    "male_casualsuit06",
];
/// Conjuntos femeninos CC0 incluidos en `ropa.bin`.
pub const OUTFITS_F: [&str; 4] = [
    "female_casualsuit01",
    "female_casualsuit02",
    "female_sportsuit01",
    "female_elegantsuit01",
];
/// Calzado CC0 incluido en `ropa.bin`.
pub const SHOES: [&str; 3] = ["shoes01", "shoes03", "shoes05"];
/// Peinados CC0 incluidos en `ropa.bin`.
pub const HAIR_F: [&str; 5] = ["bob01", "long01", "ponytail01", "afro01", "short01"];
pub const HAIR_M: [&str; 3] = ["short01", "afro01", "ponytail01"];

const SKINS: [[f32; 3]; 5] = [
    [0.949, 0.788, 0.643],
    [0.890, 0.675, 0.494],
    [0.788, 0.541, 0.353],
    [0.612, 0.396, 0.259],
    [0.435, 0.271, 0.165],
];
const SHIRTS: [[f32; 3]; 10] = [
    [0.788, 0.310, 0.188],
    [0.878, 0.643, 0.345],
    [0.306, 0.478, 0.353],
    [0.200, 0.314, 0.431],
    [0.478, 0.306, 0.494],
    [0.722, 0.690, 0.627],
    [0.659, 0.196, 0.196],
    [0.180, 0.431, 0.420],
    [0.890, 0.827, 0.761],
    [0.267, 0.329, 0.420],
];
const PANTS: [[f32; 3]; 7] = [
    [0.200, 0.314, 0.431],
    [0.169, 0.169, 0.188],
    [0.431, 0.353, 0.267],
    [0.290, 0.333, 0.282],
    [0.478, 0.231, 0.180],
    [0.541, 0.561, 0.588],
    [0.243, 0.227, 0.361],
];
const HAIRS: [[f32; 3]; 7] = [
    [0.165, 0.114, 0.071],
    [0.290, 0.196, 0.125],
    [0.478, 0.353, 0.204],
    [0.690, 0.553, 0.341],
    [0.851, 0.788, 0.659],
    [0.541, 0.541, 0.541],
    [0.361, 0.180, 0.118],
];

/// Parámetros de un peatón generado. Rangos: sexo 0 (hombre) – 1 (mujer),
/// edad 0 (joven) – 1 (mayor), peso y músculo −1..1, altura como escala uniforme.
#[derive(Clone, Debug, PartialEq)]
pub struct PedestrianParams {
    pub sexo: f32,
    pub edad: f32,
    pub peso: f32,
    pub musculo: f32,
    pub escala: f32,
    pub piel: [f32; 3],
    pub superior: [f32; 3],
    pub inferior: [f32; 3],
    pub calzado: [f32; 3],
    pub pelo: [f32; 3],
    pub conjunto: &'static str,
    pub zapatos: &'static str,
    pub peinado: &'static str,
}

/// RNG determinista propio (SplitMix64): la generación no depende de crates de azar
/// ni del orden de spawn, solo de la semilla del peatón.
struct Rng(u64);

impl Rng {
    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    fn f32(&mut self) -> f32 {
        (self.next_u64() >> 40) as f32 / (1u64 << 24) as f32
    }
    fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + self.f32() * (hi - lo)
    }
    fn pick<'a, T>(&mut self, xs: &'a [T]) -> &'a T {
        &xs[(self.next_u64() as usize) % xs.len()]
    }
}

impl PedestrianParams {
    /// Parámetros variados y reproducibles desde una semilla.
    pub fn from_seed(seed: u64) -> Self {
        let mut rng = Rng(seed ^ 0x5045_4154_4F4E_2026);
        let mujer = rng.f32() < 0.5;
        let conjunto = if mujer {
            *rng.pick(&OUTFITS_F)
        } else {
            *rng.pick(&OUTFITS_M)
        };
        let peinado = if mujer {
            *rng.pick(&HAIR_F)
        } else {
            *rng.pick(&HAIR_M)
        };
        Self {
            sexo: if mujer {
                rng.range(0.75, 1.0)
            } else {
                rng.range(0.0, 0.25)
            },
            edad: rng.f32().powf(1.4),
            peso: rng.range(-0.8, 0.9),
            musculo: rng.range(-0.6, 0.8),
            escala: rng.range(0.92, 1.05),
            piel: *rng.pick(&SKINS),
            superior: *rng.pick(&SHIRTS),
            inferior: *rng.pick(&PANTS),
            calzado: *rng.pick(&PANTS),
            pelo: *rng.pick(&HAIRS),
            conjunto,
            zapatos: *rng.pick(&SHOES),
            peinado,
        }
    }
}

/// Una pieza (cuerpo o prenda) con base, 6 deltas de morph y zonas de color.
struct Piece {
    base: Vec<[f32; 3]>,
    /// sexo, edad, peso máx, peso mín, músculo máx, músculo mín.
    deltas: [Vec<[f32; 3]>; 6],
    uv: Vec<[f32; 2]>,
    zones: Vec<u8>,
    index: Vec<u32>,
}

impl Piece {
    fn triangles(&self) -> usize {
        self.index.len() / 3
    }
    fn morph(&self, p: &PedestrianParams, out: &mut Vec<[f32; 3]>) {
        let (dp, wp) = if p.peso >= 0.0 {
            (&self.deltas[2], p.peso)
        } else {
            (&self.deltas[3], -p.peso)
        };
        let (dm, wm) = if p.musculo >= 0.0 {
            (&self.deltas[4], p.musculo)
        } else {
            (&self.deltas[5], -p.musculo)
        };
        out.clear();
        out.reserve(self.base.len());
        for i in 0..self.base.len() {
            let b = self.base[i];
            out.push([
                (b[0]
                    + self.deltas[0][i][0] * p.sexo
                    + self.deltas[1][i][0] * p.edad
                    + dp[i][0] * wp
                    + dm[i][0] * wm)
                    * p.escala,
                (b[1]
                    + self.deltas[0][i][1] * p.sexo
                    + self.deltas[1][i][1] * p.edad
                    + dp[i][1] * wp
                    + dm[i][1] * wm)
                    * p.escala,
                (b[2]
                    + self.deltas[0][i][2] * p.sexo
                    + self.deltas[1][i][2] * p.edad
                    + dp[i][2] * wp
                    + dm[i][2] * wm)
                    * p.escala,
            ]);
        }
    }
}

/// Biblioteca de peatones cargada de `assets/pedestrians/`.
pub struct PedestrianLibrary {
    pieces: BTreeMap<String, Piece>,
    atlas_png: Vec<u8>,
}

fn u32le(b: &[u8], off: usize) -> Result<u32, String> {
    b.get(off..off + 4)
        .map(|s| u32::from_le_bytes(s.try_into().unwrap()))
        .ok_or_else(|| "binario truncado".to_string())
}
fn i16le(b: &[u8], off: usize) -> Result<i16, String> {
    b.get(off..off + 2)
        .map(|s| i16::from_le_bytes(s.try_into().unwrap()))
        .ok_or_else(|| "binario truncado".to_string())
}
fn u16le(b: &[u8], off: usize) -> Result<u16, String> {
    b.get(off..off + 2)
        .map(|s| u16::from_le_bytes(s.try_into().unwrap()))
        .ok_or_else(|| "binario truncado".to_string())
}

fn parse_pieces(b: &[u8]) -> Result<BTreeMap<String, Piece>, String> {
    let json_len = u32le(b, 0)? as usize;
    let manifest: serde_json::Value =
        serde_json::from_slice(b.get(4..4 + json_len).ok_or("manifest truncado")?)
            .map_err(|e| e.to_string())?;
    let bin = &b[4 + json_len..];
    let mut pieces = BTreeMap::new();
    for (name, m) in manifest.as_object().ok_or("manifest no es un objeto")? {
        let nv = m["nv"].as_u64().ok_or("pieza sin nv")? as usize;
        let ni = m["ni"].as_u64().ok_or("pieza sin ni")? as usize;
        let mut off = m["off"].as_u64().ok_or("pieza sin off")? as usize;
        let mut arrays = Vec::with_capacity(7);
        for _ in 0..7 {
            let mut a = Vec::with_capacity(nv);
            for _ in 0..nv {
                a.push([
                    i16le(bin, off)? as f32 / 1000.0,
                    i16le(bin, off + 2)? as f32 / 1000.0,
                    i16le(bin, off + 4)? as f32 / 1000.0,
                ]);
                off += 6;
            }
            arrays.push(a);
        }
        let mut uv = Vec::with_capacity(nv);
        for _ in 0..nv {
            uv.push([
                u16le(bin, off)? as f32 / 65535.0,
                u16le(bin, off + 2)? as f32 / 65535.0,
            ]);
            off += 4;
        }
        let zones = bin.get(off..off + nv).ok_or("binario truncado")?.to_vec();
        off += nv + (nv % 2);
        let mut index = Vec::with_capacity(ni);
        for _ in 0..ni {
            index.push(u32le(bin, off)?);
            off += 4;
        }
        let mut it = arrays.into_iter();
        let base = it.next().unwrap();
        let deltas: [Vec<[f32; 3]>; 6] = std::array::from_fn(|_| it.next().unwrap());
        pieces.insert(
            name.clone(),
            Piece { base, deltas, uv, zones, index },
        );
    }
    Ok(pieces)
}

impl PedestrianLibrary {
    /// Carga `peatones.bin` y `atlas.png` desde `assets_root/pedestrians/`.
    pub fn load(assets_root: &Path) -> Result<Self, String> {
        let dir = assets_root.join("pedestrians");
        let pieces =
            parse_pieces(&std::fs::read(dir.join("peatones.bin")).map_err(|e| e.to_string())?)?;
        let atlas_png = std::fs::read(dir.join("atlas.png")).map_err(|e| e.to_string())?;
        for name in OUTFITS_M.iter().chain(&OUTFITS_F) {
            for key in [name.to_string(), format!("cuerpo_{name}")] {
                if !pieces.contains_key(&key) {
                    return Err(format!("falta la pieza {key} en peatones.bin"));
                }
            }
        }
        for name in SHOES.iter().chain(&HAIR_F) {
            if !pieces.contains_key(*name) {
                return Err(format!("falta la pieza {name} en peatones.bin"));
            }
        }
        Ok(Self { pieces, atlas_png })
    }

    /// PNG del atlas de texturas difusas CC0 (piel, ropa, calzado, pelo).
    pub fn atlas_png(&self) -> &[u8] {
        &self.atlas_png
    }

    /// Parámetros de una semilla. Presupuesto provisional ≤ 14.500 triángulos
    /// (pendiente de aprobación en `budgets.toml`): si la combinación se pasa,
    /// peinado corto.
    pub fn params(&self, seed: u64) -> PedestrianParams {
        let mut p = PedestrianParams::from_seed(seed);
        if self.triangles(&p) > 14_500 {
            p.peinado = "short01";
        }
        p
    }

    /// Triángulos de un peatón vestido con estos parámetros.
    pub fn triangles(&self, p: &PedestrianParams) -> usize {
        self.pieces[&format!("cuerpo_{}", p.conjunto)].triangles()
            + self.pieces[p.conjunto].triangles()
            + self.pieces[p.zapatos].triangles()
            + self.pieces[p.peinado].triangles()
            + 480 // ojos procedurales (2 elipsoides 12x20)
    }

    /// Malla única del peatón: cuerpo + conjunto + calzado + pelo, con UV al
    /// atlas de texturas y tinte suave por vértice, origen en el suelo y frente
    /// hacia −Z (convención de `crate::pedestrian`).
    pub fn mesh(&self, p: &PedestrianParams) -> Mesh {
        // Tinte: la textura ya trae el color; el vértice solo varía el tono.
        fn tint(c: [f32; 3], k: f32) -> [f32; 3] {
            [1.0 - (1.0 - c[0]) * k, 1.0 - (1.0 - c[1]) * k, 1.0 - (1.0 - c[2]) * k]
        }
        // Tesela de piel en el atlas 5×5: el binario trae la clara masculina
        // (tesela 0); se desplaza según sexo y tono.
        let luminancia = 0.2126 * p.piel[0] + 0.7152 * p.piel[1] + 0.0722 * p.piel[2];
        let tesela_piel = match (p.sexo > 0.5, luminancia < 0.45) {
            (false, false) => 0,
            (true, false) => 1,
            (false, true) => 2,
            (true, true) => 3,
        };
        let cuerpo = &self.pieces[&format!("cuerpo_{}", p.conjunto)];
        let parts: [(&Piece, [f32; 3], Option<[f32; 3]>, Option<usize>); 4] = [
            (cuerpo, tint(p.piel, 0.30), None, Some(tesela_piel)),
            (
                &self.pieces[p.conjunto],
                tint(p.superior, 0.20),
                Some(tint(p.inferior, 0.20)),
                None,
            ),
            (&self.pieces[p.zapatos], tint(p.calzado, 0.20), None, None),
            (
                &self.pieces[p.peinado],
                [p.pelo[0] * p.pelo[0] * 0.9, p.pelo[1] * p.pelo[1] * 0.9, p.pelo[2] * p.pelo[2] * 0.9],
                None,
                None,
            ),
        ];
        let total_v: usize = parts.iter().map(|(piece, _, _, _)| piece.base.len()).sum();
        let total_i: usize = parts.iter().map(|(piece, _, _, _)| piece.index.len()).sum();
        let mut positions: Vec<[f32; 3]> = Vec::with_capacity(total_v);
        let mut colors: Vec<[f32; 4]> = Vec::with_capacity(total_v);
        let mut kinds: Vec<u8> = Vec::with_capacity(total_v);
        let mut uvs: Vec<[f32; 2]> = Vec::with_capacity(total_v);
        let mut indices: Vec<u32> = Vec::with_capacity(total_i);
        let mut tmp = Vec::new();
        for (pi, (piece, rgb, rgb2, tile)) in parts.into_iter().enumerate() {
            let v_off = positions.len() as u32;
            piece.morph(p, &mut tmp);
            // El bob01 trae flequillo diagonal que tapaba media cara (visto en
            // captura): se sube y se retrasa para despejar los ojos.
            if pi == 3 && p.peinado == "bob01" {
                for v in tmp.iter_mut() {
                    v[1] += 0.032 * p.escala;
                    v[2] -= 0.052 * p.escala;
                }
            }
            bajar_brazos(&mut tmp, p);
            if pi == 1 {
                // Holgura radial de la prenda: ajustada al cuerpo, la piel
                // asomaba en parches por manga, pantalón y falda al andar.
                let cz = -0.02 * p.escala;
                for (i, v) in tmp.iter_mut().enumerate() {
                    v[0] *= 1.035;
                    v[2] = cz + (v[2] - cz) * 1.05;
                    // Falda del conjunto elegante: más vuelo, si no el muslo
                    // la atraviesa al dar el paso.
                    if p.conjunto == "female_elegantsuit01"
                        && piece.zones.get(i) == Some(&1)
                    {
                        v[0] *= 1.10;
                        v[2] = cz + (v[2] - cz) * 1.12;
                    }
                }
            }
            if pi == 2 {
                // Calcetín del calzado: mismo radio que la pantorrilla y
                // pocos vértices, así que la piel asomaba en picos negros
                // sobre el tobillo (captura de Nico). Se ensancha el tubo
                // desde el eje de la pierna y se acorta e iguala el borde
                // superior dentado (y 0.20..0.25 -> ~0.19). Coordenadas
                // previas al giro: frente +Z, eje z = -0.095.
                let cx = (0.20 - 0.025 * p.sexo) * p.escala;
                let cz = -0.095 * p.escala;
                for v in tmp.iter_mut() {
                    let y = v[1] / p.escala;
                    if y > 0.11 {
                        let k = ((y - 0.11) / 0.05).clamp(0.0, 1.0);
                        let r = 1.0 + 0.20 * k;
                        let side = if v[0] >= 0.0 { cx } else { -cx };
                        v[0] = side + (v[0] - side) * r;
                        v[2] = cz + (v[2] - cz) * r;
                    }
                    if y > 0.14 {
                        v[1] = (0.14 + (y - 0.14) * 0.5) * p.escala;
                    }
                }
            }
            positions.extend_from_slice(&tmp);
            for i in 0..piece.base.len() {
                let c = match rgb2 {
                    Some(c2) if piece.zones.get(i) == Some(&1) => c2,
                    _ => rgb,
                };
                colors.push([c[0], c[1], c[2], 1.0]);
                kinds.push(match pi {
                    0 => crate::pedestrian_anim::KIND_BODY,
                    1 if piece.zones.get(i) == Some(&1) => crate::pedestrian_anim::KIND_LOWER,
                    1 => crate::pedestrian_anim::KIND_UPPER,
                    2 => crate::pedestrian_anim::KIND_SHOES,
                    _ => crate::pedestrian_anim::KIND_HAIR,
                });
                uvs.push(uv_atlas(piece.uv[i], tile));
            }
            // Los pies del cuerpo asoman por la puntera del calzado (visto en
            // captura de cerca): se omiten los triángulos del cuerpo bajo el
            // tobillo; el zapato los cubre.
            if pi == 0 {
                for tri in piece.index.chunks_exact(3) {
                    if tri.iter().all(|&i| tmp[i as usize][1] < 0.10 * p.escala) {
                        continue;
                    }
                    indices.extend(tri.iter().map(|i| i + v_off));
                }
            } else {
                indices.extend(piece.index.iter().map(|i| i + v_off));
            }
        }

        // Ojos procedurales: la malla MakeHuman no trae globo ocular.
        // Elipsoides en la órbita real medida sobre la malla (centro
        // y=1,671 joven, z=0,023; la versión anterior iba 16 mm alta y
        // enterrada: se veía un segundo par de ojos sobre el párpado).
        {
            let cy = (1.671 - 0.144 * p.sexo - 0.038 * p.edad) * p.escala;
            let cz = (0.019 - 0.017 * p.sexo - 0.009 * p.edad) * p.escala;
            let (rx, ry, rz) = (0.0125 * p.escala, 0.0088 * p.escala, 0.0080 * p.escala);
            let (ex, ey, ew, eh) = rect_atlas(24);
            for side in [-1.0f32, 1.0] {
                let cx = side * 0.033 * p.escala * (1.0 - 0.06 * p.sexo);
                let start = positions.len() as u32;
                let (rings, sectors) = (12usize, 20usize);
                for ri in 0..=rings {
                    let phi = std::f32::consts::PI * ri as f32 / rings as f32;
                    for si in 0..=sectors {
                        let th = 2.0 * std::f32::consts::PI * si as f32 / sectors as f32;
                        let lx = phi.sin() * th.cos();
                        let ly = phi.cos();
                        let lz = phi.sin() * th.sin();
                        positions.push([cx + lx * rx, cy + lz * ry, cz + ly * rz]);
                        colors.push([0.78, 0.76, 0.72, 1.0]);
                        kinds.push(crate::pedestrian_anim::KIND_HAIR);
                        let (mut uu, mut vv) = (lx * 0.5 + 0.5, lz * 0.5 + 0.5);
                        if ly < 0.0 {
                            uu = 0.02;
                            vv = 0.5;
                        }
                        uvs.push([
                            (ex + (0.04 + 0.92 * uu) * ew) / 4096.0,
                            (ey + (0.04 + 0.92 * (1.0 - vv)) * eh) / 4096.0,
                        ]);
                    }
                }
                for ri in 0..rings {
                    for si in 0..sectors {
                        let a = start + (ri * (sectors + 1) + si) as u32;
                        let b = a + (sectors + 1) as u32;
                        indices.extend([a, b, a + 1, b, b + 1, a + 1]);
                    }
                }
            }
        }
        // La geometría MakeHuman mira a +Z y la convención del juego es
        // frente -Z: sin este giro los peatones caminaban de espaldas.
        for v in positions.iter_mut() {
            v[0] = -v[0];
            v[2] = -v[2];
        }
        // Normales suaves, soldadas entre vértices duplicados en la misma
        // posición (costuras del diezmado: sin soldar se ven facetas).
        let mut normals = vec![[0.0f32; 3]; positions.len()];
        for tri in indices.chunks_exact(3) {
            let (a, b, c) = (
                positions[tri[0] as usize],
                positions[tri[1] as usize],
                positions[tri[2] as usize],
            );
            let u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
            let v = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
            let n = [
                u[1] * v[2] - u[2] * v[1],
                u[2] * v[0] - u[0] * v[2],
                u[0] * v[1] - u[1] * v[0],
            ];
            for &i in tri {
                let acc = &mut normals[i as usize];
                acc[0] += n[0];
                acc[1] += n[1];
                acc[2] += n[2];
            }
        }
        {
            use std::collections::HashMap;
            let mut soldadas: HashMap<[i32; 3], [f32; 3]> = HashMap::new();
            for (v, n) in positions.iter().zip(normals.iter()) {
                let clave = [
                    (v[0] * 1000.0).round() as i32,
                    (v[1] * 1000.0).round() as i32,
                    (v[2] * 1000.0).round() as i32,
                ];
                let acc = soldadas.entry(clave).or_insert([0.0; 3]);
                acc[0] += n[0];
                acc[1] += n[1];
                acc[2] += n[2];
            }
            for (v, n) in positions.iter().zip(normals.iter_mut()) {
                let clave = [
                    (v[0] * 1000.0).round() as i32,
                    (v[1] * 1000.0).round() as i32,
                    (v[2] * 1000.0).round() as i32,
                ];
                *n = soldadas[&clave];
            }
        }
        for n in &mut normals {
            let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt().max(1e-9);
            *n = [n[0] / len, n[1] / len, n[2] / len];
        }
        let (joint_index, joint_weight) =
            crate::pedestrian_anim::joint_weights(&positions, &kinds, &indices, p);
        let mut mesh = Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        );
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
        mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
        mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
        mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
        mesh.insert_attribute(
            Mesh::ATTRIBUTE_JOINT_INDEX,
            bevy::mesh::VertexAttributeValues::Uint16x4(joint_index),
        );
        mesh.insert_attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT, joint_weight);
        mesh.insert_indices(Indices::U32(indices));
        mesh
    }
}

/// Rectángulo (x, y, ancho, alto) de una tesela en el atlas 4096²: pieles
/// (0-3) a 1024² arriba; resto a 768² en rejilla 5×4; ojo (24) en el hueco 18.
fn rect_atlas(tesela: usize) -> (f32, f32, f32, f32) {
    if tesela < 4 {
        (tesela as f32 * 1024.0, 0.0, 1024.0, 1024.0)
    } else {
        let hueco = if tesela == 24 { 18 } else { tesela - 4 };
        (
            128.0 + (hueco % 5) as f32 * 768.0,
            1024.0 + (hueco / 5) as f32 * 768.0,
            768.0,
            768.0,
        )
    }
}

/// UV del binario (tesela en rejilla 5×5, fila en convención OpenGL desde
/// abajo, interior en espacio imagen) al atlas 4096², con margen anti-sangrado.
fn uv_atlas(uv: [f32; 2], tesela_forzada: Option<usize>) -> [f32; 2] {
    let u5 = uv[0] * 5.0;
    let v5 = uv[1] * 5.0;
    let col = (u5.floor() as i32).clamp(0, 4) as usize;
    let fila = (4 - v5.floor() as i32).clamp(0, 4) as usize;
    let tesela = tesela_forzada.unwrap_or(fila * 5 + col);
    let (x, y, w, h) = rect_atlas(tesela);
    let pad = 3.0;
    [
        (x + pad + u5.fract() * (w - 2.0 * pad)) / 4096.0,
        (y + pad + v5.fract() * (h - 2.0 * pad)) / 4096.0,
    ]
}

/// Baja los brazos de la pose en A de MakeHuman: rotación suave alrededor
/// del hombro con peso creciente según la distancia lateral, y retrasa las
/// manos. Solo zona de brazo (sin tocar cadera, piernas ni calzado: el
/// primer intento por |x| a secas deformaba pantalón y zapatos).
fn bajar_brazos(pos: &mut [[f32; 3]], p: &PedestrianParams) {
    let py = (1.44 - 0.13 * p.sexo - 0.03 * p.edad) * p.escala;
    let px = 0.185 * p.escala;
    let ang = 38.0f32.to_radians();
    let orig: Vec<[f32; 3]> = pos.to_vec();
    for (v, o) in pos.iter_mut().zip(orig.iter()) {
        if o[1] > py + 0.06 * p.escala || o[1] < py - 0.62 * p.escala {
            continue;
        }
        let side = if o[0] >= 0.0 { 1.0 } else { -1.0 };
        let w = ((o[0].abs() - 0.19 * p.escala) / (0.13 * p.escala)).clamp(0.0, 1.0);
        let w = w * w * (3.0 - 2.0 * w);
        if w <= 0.0 {
            continue;
        }
        let a = -side * ang * w;
        let (ca, sa) = (a.cos(), a.sin());
        let dx = o[0] - side * px;
        let dy = o[1] - py;
        v[0] = side * px + dx * ca - dy * sa;
        v[1] = py + dx * sa + dy * ca;
        v[2] = o[2] - 0.10 * p.escala * w;
    }
}
