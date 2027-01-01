//! Trae al juego a la gente de «Personas 3D de España», de Cdevida, sin tocar los originales.
//!
//! Parte de su modelo ligero (`_LOD2.glb`, de hasta 15 000 triángulos), que se queda como modelo de cerca con
//! todos sus triángulos. Lo que cambia es cómo está hecho por dentro: sus 15 a 52 materiales pasan a una
//! textura de cabeza y otra de cuerpo, se hacen los dos modelos de lejos, y el esqueleto, que es el mismo que
//! el del juego, recibe las animaciones de andar, correr y agacharse. Qué se cambia de cada persona:
//! `docs/PERSONAS_3D.md`.

use crate::esqueleto::Skeleton;
use crate::glb::Glb;
use crate::malla::{self, Part, Shape, Vertex, strongest};
use crate::modelo::{self, Looks, Moved, Piece};
use crate::{Workshop, pintura};
use face_core::srgb_to_linear;
use face_render::{Atlas, Component};
use glam::{DVec3, Mat4, Quat, Vec3};
use meshopt::SimplifyVertex;
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Lado al que se pintan las texturas de cada nivel; el color se guarda a la mitad y el relieve a la cuarta parte.
const HEAD: usize = 2048;
const BODY: [usize; 3] = [2048, 1024, 1024];
const CLOTHES: [&str; 3] = ["body", "mid", "far"];
/// Triángulos de los modelos de lejos: en total, en la cabeza y en el pelo.
const FAR: [[usize; 3]; 2] = [[4900, 1150, 800], [2440, 560, 330]];
/// Lado de la textura del pelo, que se parte en cuatro.
const STRIPS: usize = 1024;
/// Con cuánta opacidad se ve un pelo (`Looks::strips`).
const CUT: f32 = 0.45;

/// Una imagen en luz lineal y sus reducciones.
struct Picture {
    levels: Vec<(usize, usize, Vec<[f32; 4]>)>,
}

impl Picture {
    fn open(bytes: &[u8], srgb: bool) -> Self {
        let (width, height, bands, pixels) = if bytes.starts_with(b"\x89PNG") {
            let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
            decoder
                .set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
            let mut reader = decoder.read_info().expect("PNG");
            let mut pixels = vec![0; reader.output_buffer_size().unwrap()];
            let info = reader.next_frame(&mut pixels).expect("PNG");
            pixels.truncate(info.buffer_size());
            let bands = info.color_type.samples();
            (info.width as usize, info.height as usize, bands, pixels)
        } else {
            let source = zune_jpeg::zune_core::bytestream::ZCursor::new(bytes);
            let mut decoder = zune_jpeg::JpegDecoder::new(source);
            let pixels = decoder.decode().expect("JPEG");
            let (width, height) = decoder.dimensions().unwrap();
            (width, height, pixels.len() / (width * height), pixels)
        };
        let table: Vec<f32> = (0..256)
            .map(|v| f64::from(v) / 255.0)
            .map(|v| if srgb { srgb_to_linear(v) } else { v } as f32)
            .collect();
        let plain = |v: u8| f32::from(v) / 255.0;
        let first = pixels.chunks_exact(bands).map(|own| match *own {
            [v] => vec![table[v as usize], table[v as usize], table[v as usize], 1.0],
            [v, a] => vec![
                table[v as usize],
                table[v as usize],
                table[v as usize],
                plain(a),
            ],
            [r, g, b] => vec![table[r as usize], table[g as usize], table[b as usize], 1.0],
            [r, g, b, a, ..] => vec![
                table[r as usize],
                table[g as usize],
                table[b as usize],
                plain(a),
            ],
            [] => unreachable!(),
        });
        let first: Vec<[f32; 4]> = first.map(|own: Vec<f32>| own.try_into().unwrap()).collect();
        let mut levels = vec![(width, height, first)];
        while levels.last().unwrap().0 > 1 && levels.last().unwrap().1 > 1 {
            let (width, height, data) = levels.last().unwrap();
            let (w, h) = (width / 2, height / 2);
            let small = (0..w * h).map(|at| {
                let (x, y) = (at % w * 2, at / w * 2);
                let four = [0, 1, *width, width + 1].map(|k| data[y * width + x + k]);
                blend(four, [0.25; 4])
            });
            levels.push((w, h, small.collect()));
        }
        Self { levels }
    }

    /// `spread` son los puntos de la imagen que caben en uno de los que se pintan.
    fn at(&self, uv: [f32; 2], spread: f32) -> [f32; 4] {
        let level = spread.max(1.0).log2().round() as usize;
        let (width, height, data) = &self.levels[level.min(self.levels.len() - 1)];
        let [x, y] = [uv[0] * *width as f32 - 0.5, uv[1] * *height as f32 - 0.5];
        let (fx, fy) = (x - x.floor(), y - y.floor());
        let pick = |dx: i64, dy: i64| {
            let x = (x.floor() as i64 + dx).rem_euclid(*width as i64) as usize;
            let y = (y.floor() as i64 + dy).rem_euclid(*height as i64) as usize;
            data[y * width + x]
        };
        blend(
            [pick(0, 0), pick(1, 0), pick(0, 1), pick(1, 1)],
            [
                (1.0 - fx) * (1.0 - fy),
                fx * (1.0 - fy),
                (1.0 - fx) * fy,
                fx * fy,
            ],
        )
    }
}

/// La mezcla de cuatro puntos. Lo que no se ve no da color, o los pelos tendrían un borde claro.
fn blend(four: [[f32; 4]; 4], shares: [f32; 4]) -> [f32; 4] {
    let list = || four.iter().zip(shares);
    let alpha: f32 = list().map(|(own, share)| own[3] * share).sum();
    let color = |k: usize| match alpha > 1e-4 {
        true => (list().map(|(own, share)| own[k] * own[3] * share)).sum::<f32>() / alpha,
        false => list().map(|(own, share)| own[k] * share).sum(),
    };
    [color(0), color(1), color(2), alpha]
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Solid,
    /// Pelo y bordados: se ve lo que pasa de esta opacidad.
    Strips(f32),
    Glass,
}

/// De qué está hecho un trozo.
struct Cloth {
    name: String,
    color: Option<(String, Arc<Picture>)>,
    relief: Option<(Arc<Picture>, f32)>,
    factor: [f32; 4],
    rough: f32,
    metal: f32,
    kind: Kind,
}

/// Un punto del original, con lo que hace falta para pintarlo.
struct Dot {
    uv: [f32; 2],
    normal: Vec3,
    tangent: [f32; 4],
    tint: [f32; 4],
    cloth: usize,
    /// Lo que lo mueve cada gesto.
    moves: Vec<[Vec3; 2]>,
}

/// Un trozo del original. `source` de cada punto es su número en la lista de [`Dot`].
struct Bit {
    cloth: usize,
    shield: bool,
    /// Se mueve con la cara.
    moving: bool,
    shape: Shape,
}

struct Original {
    json: Value,
    cloths: Vec<Cloth>,
    dots: Vec<Dot>,
    bits: Vec<Bit>,
    places: HashMap<String, DVec3>,
}

fn numbers(value: &Value) -> Vec<f32> {
    let list = value.as_array().into_iter().flatten();
    list.map(|v| v.as_f64().unwrap() as f32).collect()
}

/// `bone` da el número en el esqueleto del juego de un hueso por su nombre.
fn open(path: &Path, finer: &Path, bone: &dyn Fn(&str) -> usize) -> Original {
    let glb = Glb::read(path);
    let nodes = glb.json["nodes"].as_array().unwrap();
    let mut above = vec![None; nodes.len()];
    for (k, node) in nodes.iter().enumerate() {
        for child in node["children"].as_array().into_iter().flatten() {
            above[child.as_u64().unwrap() as usize] = Some(k);
        }
    }
    let name = |k: usize| nodes[k]["name"].as_str().unwrap_or("");
    let matrix = |mut k: usize| {
        let mut all = Mat4::IDENTITY;
        loop {
            let own = &nodes[k];
            assert!(own["matrix"].is_null());
            let turn = numbers(&own["rotation"]);
            let place = numbers(&own["translation"]);
            let scale = numbers(&own["scale"]);
            let some = |list: &[f32], usual| match list {
                [] => usual,
                list => Vec3::from_slice(list),
            };
            let turn = match turn[..] {
                [x, y, z, w] => Quat::from_xyzw(x, y, z, w).normalize(),
                _ => Quat::IDENTITY,
            };
            all = Mat4::from_scale_rotation_translation(
                some(&scale, Vec3::ONE),
                turn,
                some(&place, Vec3::ZERO),
            ) * all;
            match above[k] {
                Some(next) => k = next,
                None => return all,
            }
        }
    };
    let bones = (0..nodes.len()).filter(|&k| name(k).starts_with("Bip01 "));
    let places = bones
        .map(|k| {
            (
                name(k)[6..].to_owned(),
                matrix(k).w_axis.truncate().as_dvec3(),
            )
        })
        .collect();
    // Algunos huesos están un poco girados desde que se ató la malla (los hombros de los uniformados): la
    // malla se lleva a esa postura.
    let skin = &glb.json["skins"][0];
    let joints: Vec<usize> = (skin["joints"].as_array().unwrap().iter())
        .map(|v| v.as_u64().unwrap() as usize)
        .collect();
    let inverse = glb.floats(&skin["inverseBindMatrices"]);
    let since: Vec<Mat4> = (joints.iter().zip(inverse.chunks(16)))
        .map(|(&joint, own)| matrix(joint) * Mat4::from_cols_slice(own))
        .collect();
    for (own, &joint) in since.iter().zip(&joints) {
        let name = name(joint);
        assert!(
            own.abs_diff_eq(Mat4::IDENTITY, 0.35),
            "{}: {name} no está en reposo",
            path.display()
        );
    }
    let skeleton: Vec<usize> = joints.iter().map(|&k| bone(name(k))).collect();

    // Las mismas imágenes vienen con más detalle en el modelo siguiente.
    let better = Glb::read(finer);
    let find = |glb: &Glb, name: &str| {
        let images = glb.json["images"].as_array().unwrap().iter();
        images.clone().position(|image| image["name"] == name)
    };
    let mut known: HashMap<(usize, bool), Arc<Picture>> = HashMap::new();
    let mut picture = |texture: &Value, srgb: bool| -> Option<(String, Arc<Picture>)> {
        let texture = texture["index"].as_u64()? as usize;
        let image = glb.json["textures"][texture]["source"].as_u64().unwrap() as usize;
        let name = glb.json["images"][image]["name"].as_str().unwrap_or("");
        let own = known.entry((image, srgb)).or_insert_with(|| {
            let bytes = match find(&better, name) {
                Some(image) if !name.is_empty() => better.image(image),
                _ => glb.image(image),
            };
            Arc::new(Picture::open(bytes, srgb))
        });
        Some((format!("{name}#{image}"), own.clone()))
    };
    let cloths: Vec<Cloth> = (glb.json["materials"].as_array().unwrap().iter())
        .map(|own| {
            let pbr = &own["pbrMetallicRoughness"];
            let color = picture(&pbr["baseColorTexture"], true);
            let name = own["name"].as_str().unwrap_or("").to_owned();
            let kind = match own["alphaMode"].as_str() {
                Some("MASK") => Kind::Strips(own["alphaCutoff"].as_f64().unwrap_or(0.5) as f32),
                // El blanco del ojo no deja pasar la luz.
                Some("BLEND") if name == "ojos" => Kind::Solid,
                Some("BLEND") if name == "pestanas" || name == "bordado" => Kind::Strips(0.4),
                Some("BLEND") => Kind::Glass,
                _ => Kind::Solid,
            };
            let normal = &own["normalTexture"];
            let depth = normal["scale"].as_f64().unwrap_or(1.0) as f32;
            Cloth {
                name,
                color,
                relief: picture(normal, false).map(|(_, own)| (own, depth)),
                factor: numbers(&pbr["baseColorFactor"])
                    .try_into()
                    .unwrap_or([1.0; 4]),
                rough: pbr["roughnessFactor"].as_f64().unwrap_or(1.0) as f32,
                metal: pbr["metallicFactor"].as_f64().unwrap_or(1.0) as f32,
                kind,
            }
        })
        .collect();

    let worn = |own: &str| {
        (0..nodes.len()).any(|k| name(k) == own && matrix(k).determinant().abs() > 1e-6)
    };
    let helmet = worn("casco");
    let (mut dots, mut bits) = (Vec::new(), Vec::new());
    for (k, node) in nodes.iter().enumerate() {
        let Some(mesh) = node["mesh"].as_u64() else {
            continue;
        };
        let mesh = &glb.json["meshes"][mesh as usize];
        let skinned = !node["skin"].is_null();
        let matrix = match skinned {
            true => Mat4::IDENTITY,
            false => matrix(k),
        };
        // Lo que no se lleva puesto está guardado a tamaño cero.
        if matrix.determinant().abs() < 1e-6 {
            continue;
        }
        let names: Vec<&str> = (mesh["extras"]["targetNames"].as_array().into_iter())
            .flatten()
            .map(|v| v.as_str().unwrap())
            .collect();
        // El hueso del que cuelga lo que no está atado a ninguno.
        let mut up = Some(k);
        while up.is_some_and(|k| !name(k).starts_with("Bip01 ")) {
            up = above[up.unwrap()];
        }
        let hook = up.map(|k| bone(name(k)));
        for primitive in mesh["primitives"].as_array().unwrap() {
            let own = &primitive["attributes"];
            let floats = |own: &Value| match own.is_null() {
                true => vec![],
                false => glb.floats(own),
            };
            let vectors = |own: &Value| -> Vec<Vec3> {
                floats(own).chunks(3).map(Vec3::from_slice).collect()
            };
            let mut positions = vectors(&own["POSITION"]);
            let mut normals = vectors(&own["NORMAL"]);
            let uvs = floats(&own["TEXCOORD_0"]);
            let tints = floats(&own["COLOR_0"]);
            let bands = tints.len() / positions.len();
            let targets: Vec<[Vec<Vec3>; 2]> = (primitive["targets"].as_array().into_iter())
                .flatten()
                .map(|own| [vectors(&own["POSITION"]), vectors(&own["NORMAL"])])
                .collect();
            // Bajo el casco, el pelo va recogido.
            if let Some(k) = names.iter().position(|own| *own == "corr_casco")
                && helmet
            {
                for (v, place) in positions.iter_mut().enumerate() {
                    *place += targets[k][0][v];
                    if let Some(step) = targets[k][1].get(v) {
                        normals[v] = (normals[v] + *step).normalize_or(normals[v]);
                    }
                }
            }
            let gestures: Vec<usize> = (crate::cara::GESTURES.iter())
                .filter_map(|(own, _)| names.iter().position(|name| name == own))
                .collect();
            assert!(gestures.is_empty() || gestures.len() == crate::cara::GESTURES.len());
            let cloth = primitive["material"].as_u64().unwrap() as usize;
            let bones = match skinned {
                true => glb.whole(&own["JOINTS_0"]),
                false => vec![],
            };
            let shares = floats(&own["WEIGHTS_0"]);
            let first = dots.len() as u32;
            let mut shape = Shape {
                vertices: vec![],
                indices: glb.whole(&primitive["indices"]),
            };
            for (v, (&place, &normal)) in positions.iter().zip(&normals).enumerate() {
                let weights = match skinned {
                    true => strongest(
                        (v * 4..v * 4 + 4)
                            .map(|at| (skeleton[bones[at] as usize], shares[at]))
                            .collect(),
                    ),
                    false => strongest(vec![(hook.expect("cuelga de un hueso"), 1.0)]),
                };
                let matrix = match skinned {
                    true => (v * 4..v * 4 + 4)
                        .map(|at| since[bones[at] as usize] * shares[at])
                        .fold(Mat4::ZERO, |all, own| all + own),
                    false => matrix,
                };
                shape.vertices.push(Vertex {
                    position: matrix.transform_point3(place),
                    normal: matrix.transform_vector3(normal).normalize_or(Vec3::Y),
                    uv: uvs
                        .get(v * 2..v * 2 + 2)
                        .map_or([0.0; 2], |uv| [uv[0], uv[1]]),
                    tangent: [1.0, 0.0, 0.0, 1.0],
                    source: first + v as u32,
                    weights,
                });
            }
            shape.find_tangents();
            for (v, vertex) in shape.vertices.iter().enumerate() {
                let step =
                    |k: usize, kind: usize| targets[k][kind].get(v).copied().unwrap_or(Vec3::ZERO);
                let mut tint = [1.0; 4];
                for band in 0..bands {
                    tint[band] = tints[v * bands + band];
                }
                dots.push(Dot {
                    uv: vertex.uv,
                    normal: vertex.normal,
                    tangent: vertex.tangent,
                    tint,
                    cloth,
                    moves: gestures.iter().map(|&k| [step(k, 0), step(k, 1)]).collect(),
                });
            }
            // La cabeza entera va con la cara; de lo demás, solo los triángulos que se mueven.
            let moved = |v: u32| {
                let own = &dots[shape.vertices[v as usize].source as usize].moves;
                own.iter().any(|step| step[0].length() > 2e-5)
            };
            let count = (0..shape.vertices.len() as u32)
                .filter(|&v| moved(v))
                .count();
            let whole = count * 10 > shape.vertices.len() * 3 && cloths[cloth].kind == Kind::Solid;
            // Delante del ojo hay una lente que no se ve: en su sitio de la textura no hay nada pintado.
            let seen = |t: &&[u32; 3]| {
                let (true, Some((_, own))) = (cloths[cloth].name == "ojos", &cloths[cloth].color)
                else {
                    return true;
                };
                t.iter()
                    .any(|&v| own.at(shape.vertices[v as usize].uv, 1.0)[3] > 0.5)
            };
            let (face, rest): (Vec<[u32; 3]>, Vec<[u32; 3]>) =
                (shape.indices.as_chunks::<3>().0.iter())
                    .filter(seen)
                    .partition(|t| whole || t.iter().any(|&v| moved(v)));
            for (moving, list) in [(true, face), (false, rest)] {
                if !list.is_empty() {
                    bits.push(Bit {
                        cloth,
                        shield: name(k) == "escudo",
                        moving,
                        shape: shape.only(list.as_flattened()),
                    });
                }
            }
        }
    }
    Original {
        json: glb.json,
        cloths,
        dots,
        bits,
        places,
    }
}

/// Color, hacia dónde mira, aspereza y metal de un sitio del original.
struct Look {
    color: [f32; 3],
    normal: Vec3,
    rough: f32,
    metal: f32,
}

impl Original {
    /// `spread` es el lado de un punto pintado, medido en la textura del original (de 0 a 1).
    fn look(&self, dots: [&Dot; 3], shares: [f32; 3], spread: f32) -> Look {
        let mix = |f: &dyn Fn(&Dot) -> f32| -> f32 {
            dots.iter()
                .zip(shares)
                .map(|(dot, share)| f(dot) * share)
                .sum()
        };
        let three = |f: &dyn Fn(&Dot) -> Vec3| -> Vec3 {
            dots.iter()
                .zip(shares)
                .map(|(dot, share)| f(dot) * share)
                .sum()
        };
        let cloth = &self.cloths[dots[0].cloth];
        let uv = [mix(&|dot| dot.uv[0]), mix(&|dot| dot.uv[1])];
        let size = |own: &Picture| spread * ((own.levels[0].0 * own.levels[0].1) as f32).sqrt();
        let mut color = [0, 1, 2].map(|k| cloth.factor[k] * mix(&|dot| dot.tint[k]));
        if let Some((_, own)) = &cloth.color {
            let own_color = own.at(uv, size(own));
            for k in 0..3 {
                color[k] *= own_color[k];
            }
        }
        let mut normal = three(&|dot| dot.normal).normalize_or(Vec3::Y);
        if let Some((own, depth)) = &cloth.relief {
            let [x, y, z, _] = own.at(uv, size(own)).map(|v| v * 2.0 - 1.0);
            let along = three(&|dot| Vec3::from_slice(&dot.tangent));
            let along = (along - normal * normal.dot(along)).normalize_or_zero();
            // En el original el relieve se lee de abajo arriba.
            let down = normal.cross(along) * dots[0].tangent[3];
            normal = (along * x * depth - down * y * depth + normal * z).normalize_or(normal);
        }
        Look {
            color,
            normal,
            rough: cloth.rough,
            metal: cloth.metal,
        }
    }
}

/// Los triángulos del modelo de cerca, para buscar el que está más próximo.
struct Close<'a> {
    from: &'a Original,
    triangles: Vec<[&'a Vertex; 3]>,
    cells: HashMap<[i32; 3], Vec<u32>>,
}

const CELL: f32 = 0.02;

impl<'a> Close<'a> {
    fn new(from: &'a Original, shapes: impl Iterator<Item = &'a Shape>) -> Self {
        let triangles: Vec<[&Vertex; 3]> = shapes
            .flat_map(|shape| {
                let list = shape.indices.as_chunks::<3>().0.iter();
                list.map(|t| t.map(|v| &shape.vertices[v as usize]))
            })
            .collect();
        let mut cells: HashMap<[i32; 3], Vec<u32>> = HashMap::new();
        for (k, t) in triangles.iter().enumerate() {
            let [a, b, c] = t.map(|v| v.position);
            let low = (a.min(b).min(c) / CELL).floor().as_ivec3();
            let high = (a.max(b).max(c) / CELL).floor().as_ivec3();
            for x in low.x..=high.x {
                for y in low.y..=high.y {
                    for z in low.z..=high.z {
                        cells.entry([x, y, z]).or_default().push(k as u32);
                    }
                }
            }
        }
        Self {
            from,
            triangles,
            cells,
        }
    }

    fn look(&self, place: Vec3, normal: Vec3, spread: f32) -> Option<Look> {
        let [x, y, z] = (place / CELL).floor().as_ivec3().to_array();
        let mut best: Option<(f32, u32, [f32; 3])> = None;
        for ring in 0..=4i32 {
            if best.is_some_and(|(gap, ..)| gap.sqrt() <= (ring - 1) as f32 * CELL) {
                break;
            }
            for dx in -ring..=ring {
                for dy in -ring..=ring {
                    for dz in -ring..=ring {
                        if dx.abs().max(dy.abs()).max(dz.abs()) != ring {
                            continue;
                        }
                        let list = self.cells.get(&[x + dx, y + dy, z + dz]);
                        for &k in list.into_iter().flatten() {
                            let own = self.triangles[k as usize];
                            let shares = nearest(place, own.map(|v| v.position));
                            let at: Vec3 =
                                own.iter().zip(shares).map(|(v, s)| v.position * s).sum();
                            // Lo que mira a otro lado es la cara de dentro o la prenda de al lado.
                            let away = own[0].normal.dot(normal) < 0.2;
                            let gap = at.distance_squared(place) + f32::from(away) * 4e-4;
                            if best.is_none_or(|(least, ..)| gap < least) {
                                best = Some((gap, k, shares));
                            }
                        }
                    }
                }
            }
        }
        best.map(|(_, k, shares)| {
            let own = self.triangles[k as usize];
            let dots = own.map(|v| &self.from.dots[v.source as usize]);
            self.from.look(dots, shares, spread * stretch(own, dots))
        })
    }
}

/// Cuánto avanza la textura del original por cada metro.
fn stretch(own: [&Vertex; 3], dots: [&Dot; 3]) -> f32 {
    let [a, b, c] = own.map(|v| v.position);
    let real = (b - a).cross(c - a).length();
    let [a, b, c] = dots.map(|dot| dot.uv);
    let flat = ((b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])).abs();
    (flat / real.max(1e-12)).sqrt()
}

/// Cuánto cuenta cada esquina en el punto del triángulo más cercano a `p`.
fn nearest(p: Vec3, [a, b, c]: [Vec3; 3]) -> [f32; 3] {
    let (ab, ac, ap) = (b - a, c - a, p - a);
    let (d1, d2) = (ab.dot(ap), ac.dot(ap));
    if d1 <= 0.0 && d2 <= 0.0 {
        return [1.0, 0.0, 0.0];
    }
    let bp = p - b;
    let (d3, d4) = (ab.dot(bp), ac.dot(bp));
    if d3 >= 0.0 && d4 <= d3 {
        return [0.0, 1.0, 0.0];
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        let v = d1 / (d1 - d3).max(1e-20);
        return [1.0 - v, v, 0.0];
    }
    let cp = p - c;
    let (d5, d6) = (ab.dot(cp), ac.dot(cp));
    if d6 >= 0.0 && d5 <= d6 {
        return [0.0, 0.0, 1.0];
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        let w = d2 / (d2 - d6).max(1e-20);
        return [1.0 - w, 0.0, w];
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && d4 - d3 >= 0.0 && d5 - d6 >= 0.0 {
        let w = (d4 - d3) / ((d4 - d3) + (d5 - d6)).max(1e-20);
        return [0.0, 1.0 - w, w];
    }
    let all = (va + vb + vc).max(1e-30);
    [va / all, vb / all, vc / all]
}

/// Pinta las piezas ya repartidas en su textura. De cerca, cada punto sale de su mismo triángulo; de lejos,
/// del sitio más próximo del modelo de cerca.
fn bake(original: &Original, shapes: &[&Shape], size: usize, close: Option<&Close>) -> Atlas {
    let mut atlas = Atlas {
        color: vec![[0.0; 4]; size * size],
        relief: vec![[0.0; 4]; size * size],
    };
    let side = size as f32;
    for shape in shapes {
        for t in shape.indices.as_chunks::<3>().0 {
            let own = t.map(|v| &shape.vertices[v as usize]);
            let dots = own.map(|v| &original.dots[v.source as usize]);
            let [a, b, c] = own.map(|v| v.uv.map(|value| value * side - 0.5));
            let area = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
            if area.abs() < 1e-9 {
                continue;
            }
            // Metros que mide el lado de un punto pintado.
            let [pa, pb, pc] = own.map(|v| v.position);
            let metres = ((pb - pa).cross(pc - pa).length() / area.abs()).sqrt();
            let spread = metres * stretch(own, dots);
            let range = |k: usize| {
                let low = (a[k].min(b[k]).min(c[k]) - 1.0).ceil().max(0.0) as usize;
                let high = (a[k].max(b[k]).max(c[k]) + 1.0).floor().min(side - 1.0);
                low..(high + 1.0) as usize
            };
            for y in range(1) {
                for x in range(0) {
                    let p = [x as f32, y as f32];
                    let cross = |a: [f32; 2], b: [f32; 2]| {
                        ((b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0])) / area
                    };
                    let mut shares = [cross(b, c), cross(c, a), cross(a, b)];
                    let least = shares.into_iter().fold(f32::MAX, f32::min);
                    // Un punto más allá del borde, si no hay nada mejor, para que no asome el fondo.
                    let out = -least * area.abs() / {
                        let long = |a: [f32; 2], b: [f32; 2]| (b[0] - a[0]).hypot(b[1] - a[1]);
                        long(a, b).max(long(b, c)).max(long(c, a))
                    };
                    let at = y * size + x;
                    if out > 1.0 || (least < 0.0 && atlas.color[at][3] > 0.0) {
                        continue;
                    }
                    if least < 0.0 {
                        shares = shares.map(|share| share.max(0.0));
                        let sum: f32 = shares.iter().sum();
                        shares = shares.map(|share| share / sum);
                    }
                    let mix = |f: &dyn Fn(&Vertex) -> Vec3| -> Vec3 {
                        own.iter().zip(shares).map(|(v, share)| f(v) * share).sum()
                    };
                    let normal = mix(&|v| v.normal).normalize_or(Vec3::Y);
                    let look = match close {
                        Some(close) => match close.look(mix(&|v| v.position), normal, metres) {
                            Some(look) => look,
                            None => original.look(dots, shares, spread),
                        },
                        None => original.look(dots, shares, spread),
                    };
                    let along = mix(&|v| Vec3::from_slice(&v.tangent));
                    let along = (along - normal * normal.dot(along)).normalize_or_zero();
                    let down = normal.cross(along) * own[0].tangent[3];
                    let [r, g, b] = look.color;
                    atlas.color[at] = [r, g, b, 1.0 + look.metal];
                    // Lo que mirase hacia dentro no se puede contar: se tumba.
                    let flat = [look.normal.dot(along), look.normal.dot(down)];
                    let long = flat[0].hypot(flat[1]).max(1e-6);
                    let keep = if look.normal.dot(normal) < 0.2 {
                        0.5f32.min(long) / long
                    } else {
                        1.0
                    };
                    atlas.relief[at] = [flat[0] * keep, flat[1] * keep, look.rough, 1.0];
                }
            }
        }
    }
    atlas
}

/// Un solo punto por sitio, para poder quitar triángulos sin abrir la tela.
fn weld(shape: &Shape) -> Shape {
    let mut names: HashMap<[u32; 3], Vec<u32>> = HashMap::new();
    let mut out = Shape::default();
    let mut number = Vec::new();
    for vertex in &shape.vertices {
        let list = (names.entry(vertex.position.to_array().map(f32::to_bits))).or_default();
        let twin = (list.iter().copied()).find(|&v| {
            out.vertices[v as usize]
                .normal
                .normalize_or(Vec3::Y)
                .dot(vertex.normal)
                > 0.3
        });
        number.push(match twin {
            Some(v) => {
                out.vertices[v as usize].normal += vertex.normal;
                v
            }
            None => {
                let v = out.vertices.len() as u32;
                list.push(v);
                out.vertices.push(Vertex {
                    uv: [0.0; 2],
                    ..*vertex
                });
                v
            }
        });
    }
    for vertex in &mut out.vertices {
        vertex.normal = vertex.normal.normalize_or(Vec3::Y);
    }
    let list = shape.indices.as_chunks::<3>().0.iter();
    out.indices = list
        .map(|t| t.map(|v| number[v as usize]))
        .filter(|[a, b, c]| a != b && b != c && c != a)
        .flatten()
        .collect();
    out
}

/// Quita triángulos hasta no pasar de `target`, pidiendo menos si hace falta.
fn shrink(shape: &Shape, target: usize, keep: impl Fn(&Vertex) -> SimplifyVertex) -> Shape {
    let mut ask = target;
    let mut own = shape.clone();
    for _ in 0..8 {
        own = shape.simplified(ask, &keep);
        if own.triangles() <= target {
            break;
        }
        ask = ask * 4 / 5;
    }
    own
}

fn join<'a>(shapes: impl Iterator<Item = &'a Shape>) -> Shape {
    let mut all = Shape::default();
    for shape in shapes {
        all.append(shape);
    }
    all
}

/// El oficio con el que las cuenta el juego si dejan la reserva, y el nombre de su uniforme.
fn trade(id: &str) -> Option<(&'static str, &'static str)> {
    match id.split('_').next().unwrap() {
        "Policia" => Some(("police", "guardia-civil")),
        "UIP" => Some(("police", "uip")),
        "GEO" => Some(("police", "geo")),
        "Militar" => Some(("military", "militar")),
        "Sanitario" | "Sanitaria" => Some(("paramedic", "sanitario")),
        _ => None,
    }
}

/// Los modelos ligeros que hay en una carpeta y en las de dentro.
pub fn found(folder: &Path) -> Vec<PathBuf> {
    let mut list = Vec::new();
    let mut pending = vec![folder.to_owned()];
    while let Some(folder) = pending.pop() {
        let entries =
            std::fs::read_dir(&folder).unwrap_or_else(|e| panic!("{}: {e}", folder.display()));
        for path in entries.map(|entry| entry.unwrap().path()) {
            if path.is_dir() {
                pending.push(path);
            } else if path.to_string_lossy().ends_with("_LOD2.glb") {
                list.push(path);
            }
        }
    }
    list.sort_by_key(|path| path.file_name().unwrap().to_owned());
    list
}

pub fn name(path: &Path) -> String {
    let name = path.file_stem().unwrap().to_string_lossy();
    name.trim_end_matches("_LOD2").to_owned()
}

impl Workshop {
    pub fn bring(&self, path: &Path) -> Value {
        let id = &name(path);
        let tex = self.out.join(id).join("tex");
        std::fs::create_dir_all(tex).unwrap();
        // Los huesos van por orden de lista, y los dos de la tela que cuelga, al final.
        let glb = Glb::read(path);
        let female = glb.json["scenes"][0]["extras"]["sexo"] == "M";
        let donor = if female { &self.female } else { &self.male };
        let order = Skeleton::names();
        let bone = |name: &str| {
            let name = name.strip_prefix("Bip01 ").expect("un hueso");
            order
                .iter()
                .position(|own| own == name)
                .unwrap_or_else(|| panic!("{id}: hueso {name}"))
        };
        let finer = PathBuf::from(path.to_string_lossy().replace("_LOD2.glb", "_LOD1.glb"));
        let original = open(path, &finer, &bone);
        let mut skeleton = Skeleton::stand(donor, &|name| original.places[name]);
        skeleton.add_drapes();
        assert!((skeleton.bones.iter().zip(&order)).all(|(own, name)| own.name[6..] == **name));

        let kind = |bit: &Bit| original.cloths[bit.cloth].kind;
        let solid = |moving: bool| {
            let own = original.bits.iter();
            own.filter(move |bit| bit.moving == moving && kind(bit) == Kind::Solid)
        };
        let mouth = |bit: &Bit| {
            let name = original.cloths[bit.cloth].name.as_str();
            ["esmalte_dental", "dientes", "paladar", "lengua"].contains(&name)
        };
        // Lo que se mira de cerca lleva más textura: ojos, insignias y letreros.
        let detail = |bit: &Bit| {
            let cloth = &original.cloths[bit.cloth];
            let sign = bit.shape.triangles() <= 8 && cloth.color.is_some();
            match cloth.name.as_str() {
                "ojos" => 3.0,
                "cabeza" => 1.0,
                _ if mouth(bit) => 0.6,
                _ if bit.moving => 0.7,
                _ if sign => 3.0,
                _ => 1.0,
            }
        };
        let part = |bit: &Bit| Part {
            component: Component::Body,
            shape: bit.shape.clone(),
            detail: detail(bit),
        };
        let mut head: Vec<Part> = solid(true).map(part).collect();
        let mut body: Vec<Part> = solid(false).map(part).collect();
        for (parts, size) in [(&mut head, HEAD), (&mut body, BODY[0])] {
            malla::unfold(parts, size as u32);
            for part in parts {
                part.shape.find_tangents();
            }
        }
        let list =
            |parts: &[Part]| -> Vec<Shape> { parts.iter().map(|p| p.shape.clone()).collect() };
        let (head, body) = (list(&head), list(&body));
        let atlas = |shapes: &[Shape], size, close: Option<&Close>| {
            bake(&original, &shapes.iter().collect::<Vec<_>>(), size, close)
        };
        let mut textures = self.textures(
            id,
            &format!("{id}_head"),
            HEAD,
            atlas(&head, HEAD, None),
            1.0,
            |_| {},
        );
        textures.extend(self.textures(
            id,
            &format!("{id}_body"),
            BODY[0],
            atlas(&body, BODY[0], None),
            1.0,
            |_| {},
        ));

        // Pelo, pestañas, bordados y cristales comparten una textura partida en cuatro. El último
        // cuarto es blanco, para el cristal liso.
        let mut slots: Vec<(String, f32)> = Vec::new();
        let slot = |cloth: &Cloth, slots: &mut Vec<(String, f32)>| {
            let Some((name, _)) = &cloth.color else {
                return 3;
            };
            let gain = match cloth.kind {
                Kind::Strips(cut) => CUT / cut,
                _ => 1.0,
            };
            let own = (name.clone(), gain);
            slots.iter().position(|one| *one == own).unwrap_or_else(|| {
                slots.push(own);
                slots.len() - 1
            })
        };
        let half = STRIPS / 2;
        let mut color = vec![[1.0f32; 3]; STRIPS * STRIPS];
        let mut alpha = vec![1.0f32; STRIPS * STRIPS];
        let mut places: HashMap<usize, usize> = HashMap::new();
        for bit in original.bits.iter().filter(|bit| kind(bit) != Kind::Solid) {
            let cloth = &original.cloths[bit.cloth];
            let before = slots.len();
            let own = slot(cloth, &mut slots);
            places.insert(bit.cloth, own);
            if slots.len() == before {
                continue;
            }
            assert!(own < 3, "{id}: demasiadas texturas con transparencia");
            let (_, picture) = cloth.color.as_ref().unwrap();
            let spread = picture.levels[0].0 as f32 / half as f32;
            let mut part = Vec::with_capacity(half * half);
            for at in 0..half * half {
                let uv = [at % half, at / half].map(|v| (v as f32 + 0.5) / half as f32);
                part.push(picture.at(uv, spread));
            }
            let gain = slots[own].1;
            let cover: Vec<f32> = part
                .iter()
                .map(|c| if c[3] > 0.05 { c[3] } else { 0.0 })
                .collect();
            let mut plain: Vec<[f32; 3]> = part.iter().map(|c| [c[0], c[1], c[2]]).collect();
            // Alrededor de cada pelo, su mismo color: si no, se le vería un borde negro.
            pintura::fill(half, &mut plain, &cover);
            for at in 0..half * half {
                let to = (own / 2 * half + at / half) * STRIPS + own % 2 * half + at % half;
                color[to] = plain[at];
                alpha[to] = (part[at][3] * gain).min(1.0);
            }
        }
        let pixels = pintura::color_bytes(&color, Some(&alpha));
        textures.push(self.save(id, format!("{id}_opacity_color"), STRIPS, &pixels, true));
        let transparent = |shield: bool, glass: bool, moving: Option<bool>| {
            let own = original.bits.iter().filter(|bit| {
                bit.shield == shield
                    && kind(bit) != Kind::Solid
                    && (kind(bit) == Kind::Glass) == glass
                    && moving.is_none_or(|moving| bit.moving == moving)
            });
            let mut all = join(own.map(|bit| &bit.shape));
            for vertex in &mut all.vertices {
                let own = places[&original.dots[vertex.source as usize].cloth];
                let edge = 1.0 / half as f32;
                let uv = match own {
                    3 => [0.5; 2],
                    _ => vertex.uv.map(|v| v.clamp(edge, 1.0 - edge)),
                };
                vertex.uv = [(own % 2) as f32 + uv[0], (own / 2) as f32 + uv[1]].map(|v| v / 2.0);
            }
            all
        };
        let tinted = |shape: Shape, material: usize| {
            let tints = shape.vertices.iter().map(|vertex| {
                let dot = &original.dots[vertex.source as usize];
                let factor = original.cloths[dot.cloth].factor;
                let glass = original.cloths[dot.cloth].kind == Kind::Glass;
                let mut tint = [0, 1, 2, 3].map(|k| factor[k] * dot.tint[k]);
                if !glass {
                    tint[3] = 1.0;
                }
                tint
            });
            Piece {
                tints: tints.collect(),
                ..Piece::plain(shape, material, false)
            }
        };
        let gestures = |shape: &Shape| -> Vec<Moved> {
            let of = |k: usize, kind: usize| {
                let list = shape.vertices.iter();
                list.map(|v| original.dots[v.source as usize].moves[k][kind])
                    .collect()
            };
            (0..crate::cara::GESTURES.len())
                .map(|k| Moved {
                    places: of(k, 0),
                    normals: of(k, 1),
                })
                .collect()
        };

        // Las piezas de cuerpo que son del escudo.
        let shields: Vec<bool> = solid(false).map(|bit| bit.shield).collect();
        let pick = |shield: bool| {
            let own = body.iter().zip(&shields);
            join(
                own.filter(|(_, own)| **own == shield)
                    .map(|(shape, _)| shape),
            )
        };
        let near_head = join(head.iter());
        let mouths: Vec<bool> = solid(true).map(&mouth).collect();
        let outside = join(
            (head.iter().zip(&mouths))
                .filter(|(_, inside)| !**inside)
                .map(|(own, _)| own),
        );
        let eyes: HashSet<u32> = (original.dots.iter().enumerate())
            .filter(|(_, dot)| original.cloths[dot.cloth].name == "ojos")
            .map(|(k, _)| k as u32)
            .collect();
        // Por donde se juntan cabeza y cuerpo no se quita nada, o se abriría el cuello.
        let bits = |v: &Vertex| v.position.to_array().map(f32::to_bits);
        let [ours, theirs] = [&near_head, &pick(false)]
            .map(|shape| shape.vertices.iter().map(bits).collect::<HashSet<_>>());
        let seam: HashSet<_> = ours.intersection(&theirs).copied().collect();
        let close = Close::new(&original, head.iter().chain(&body));

        struct Level {
            head: Shape,
            body: [Shape; 2],
            strips: [Shape; 2],
            glass: [Shape; 2],
        }
        let mut levels = vec![Level {
            head: near_head,
            body: [pick(false), pick(true)],
            strips: [
                transparent(false, false, Some(false)),
                transparent(true, false, None),
            ],
            glass: [
                transparent(false, true, None),
                transparent(true, true, None),
            ],
        }];
        let welded = [false, true].map(|shield| {
            let own = solid(false).filter(|bit| bit.shield == shield);
            weld(&join(own.map(|bit| &bit.shape)))
        });
        for (k, [most, face, hair]) in FAR.into_iter().enumerate() {
            let plain = |_: &Vertex| SimplifyVertex::None;
            let head = shrink(&outside, face, |v| match v {
                v if seam.contains(&bits(v)) => SimplifyVertex::Lock,
                v if eyes.contains(&v.source) => SimplifyVertex::Priority,
                _ => SimplifyVertex::None,
            });
            let shares = [hair, hair / 4];
            let strips =
                [0, 1].map(|s| shrink(&transparent(s == 1, false, Some(false)), shares[s], plain));
            let glass = [0, 1].map(|s| shrink(&transparent(s == 1, true, None), 60, plain));
            let used = [&head, &strips[0], &strips[1], &glass[0], &glass[1]];
            let left = most - used.iter().map(|shape| shape.triangles()).sum::<usize>();
            let shield = left / if welded[1].triangles() > 0 { 10 } else { left };
            let mut parts: Vec<Part> = (welded.iter().zip([left - shield, shield]))
                .map(|(shape, target)| Part {
                    component: Component::Body,
                    shape: shrink(shape, target, |v| match seam.contains(&bits(v)) {
                        true => SimplifyVertex::Lock,
                        false => SimplifyVertex::None,
                    }),
                    detail: 1.0,
                })
                .collect();
            malla::unfold(&mut parts, BODY[k + 1] as u32);
            for part in &mut parts {
                part.shape.find_tangents();
            }
            let shapes = list(&parts);
            let name = format!("{id}_{}", CLOTHES[k + 1]);
            let sheet = atlas(&shapes, BODY[k + 1], Some(&close));
            textures.extend(self.textures(id, &name, BODY[k + 1], sheet, 1.0, |_| {}));
            let [own, shield] = shapes.try_into().ok().unwrap();
            levels.push(Level {
                head,
                body: [own, shield],
                strips,
                glass,
            });
        }

        crate::clear_arms(&mut skeleton, &levels[0].body[0], None, id);
        crate::settle(
            &mut skeleton,
            &[
                Shape::default(),
                levels[1].body[0].clone(),
                Shape::default(),
            ],
        );
        let belly = crate::belly(&skeleton, &levels[0].body[0]);

        let mut lods = Vec::new();
        for (lod, level) in levels.into_iter().enumerate() {
            let mut looks = Looks::default();
            let skin = looks.solid(&format!("{id}_head"), true);
            let cloth = looks.solid(&format!("{id}_{}", CLOTHES[lod]), true);
            let hair = looks.strips(&format!("{id}_opacity"));
            let glass = looks.glass(&format!("{id}_glass"), hair);
            let head = Piece {
                gestures: if lod == 0 {
                    gestures(&level.head)
                } else {
                    vec![]
                },
                ..Piece::plain(level.head, skin, true)
            };
            let [own, shield] = level.body;
            let [own_hair, shield_hair] = level.strips;
            let [own_glass, shield_glass] = level.glass;
            let mut main = vec![
                Piece::plain(own, cloth, true),
                tinted(own_hair, hair),
                tinted(own_glass, glass),
            ];
            let mut meshes = Vec::new();
            if lod == 0 {
                let lashes = transparent(false, false, Some(true));
                let lashes = Piece {
                    gestures: gestures(&lashes),
                    ..tinted(lashes, hair)
                };
                meshes.push((id.clone(), main));
                meshes.push((crate::cara::MESH.to_owned(), vec![head, lashes]));
            } else {
                main.insert(0, head);
                meshes.push((id.clone(), main));
            }
            if shield.triangles() > 0 {
                let own = vec![
                    Piece::plain(shield, cloth, true),
                    tinted(shield_hair, hair),
                    tinted(shield_glass, glass),
                ];
                meshes.push(("escudo".to_owned(), own));
            }
            let pieces = || {
                (meshes.iter())
                    .flat_map(|(_, own)| own)
                    .filter(|own| own.shape.triangles() > 0)
            };
            let triangles: usize = pieces().map(|own| own.shape.triangles()).sum();
            let vertices: usize = pieces().map(|own| own.shape.vertices.len()).sum();
            let count = pieces().count();
            let file = format!("lod{lod}.glb");
            let path = self.out.join(id).join(&file);
            modelo::save(&path, &skeleton, &meshes, looks);
            lods.push(json!({
                "name": format!("lod{lod}"),
                "file": file,
                "bytes": std::fs::metadata(&path).unwrap().len(),
                "tris": triangles,
                "verts": vertices,
                "prims": count,
            }));
        }
        let gpu = |t: &Value| t["width"].as_u64().unwrap() * t["height"].as_u64().unwrap() * 4 / 3;
        let walk = if female {
            crate::FEMALE_WALK
        } else {
            crate::MALE_WALK
        };
        let extras = &original.json["scenes"][0]["extras"];
        let millis = |v: f64| (v * 1e3).round() / 1e3;
        json!({
            "id": id,
            "source": "personas-3D",
            "original": path.file_name().unwrap().to_string_lossy(),
            // En `assets`, pero sin usar todavía (`docs/PERSONAS_3D.md`).
            "reserve": true,
            "trade": trade(id).map(|own| own.0),
            "uniform": trade(id).map(|own| own.1),
            "age": extras["edad"],
            "sex": if female { "female" } else { "male" },
            "walk_speed": millis(walk * skeleton.stride),
            "run_speed": millis(donor.run_speed * skeleton.stride),
            "pelvis_m": (skeleton.bones[0].place.y * 1e4).round() / 1e4,
            "belly_m": millis(f64::from(belly)),
            "clips": skeleton.clips.iter().map(|clip| clip.name.clone()).collect::<Vec<_>>(),
            "lods": lods,
            "texture_bytes": textures.iter().map(|t| t["bytes"].as_u64().unwrap()).sum::<u64>(),
            "texture_gpu_bytes": textures.iter().map(gpu).sum::<u64>(),
            "textures": textures,
        })
    }
}
