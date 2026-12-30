//! Monumento a Jaume I (fase 0 de docs/PLAN_PLAZA_REALISTA.md).
//!
//! El pedestal son bloques de piedra tosca a hiladas, como en las fotos
//! libres de docs/PLAZA_FASE0.md. Cada bloque es un [`Breakable`] con su
//! propia colisión y sabe en cuáles se apoya ([`RestsOn`]): al romper los de
//! abajo, lo de encima cae, estatuas incluidas. El bordillo de la lámina de
//! agua y la barandilla también se rompen por tramos.

use super::*;
use crate::breakable::RestsOn;

/// Cota de la isla sobre la que se apoya la primera hilada.
const BASE_Y: f32 = 0.60;
/// (ancho, alto, fondo, piezas a lo ancho) de cada hilada, de abajo arriba.
const COURSES: [(f32, f32, f32, usize); 6] = [
    (6.6, 1.32, 5.4, 4),
    (5.9, 1.38, 4.9, 4),
    (4.9, 1.30, 3.9, 3),
    (4.5, 1.30, 3.5, 3),
    (4.3, 1.30, 3.4, 3),
    (4.2, 1.30, 3.4, 3),
];
/// Hiladas con inscripción: cara más plana para que las letras asienten.
const LETTERED: std::ops::Range<usize> = 4..6;
/// Lado, en metros, que cubre la textura de caliza.
const STONE_TILE_M: f32 = 2.0;

/// Separación de los vértices de una piedra: a menos, más detalle y más coste.
const GRID_M: f32 = 0.11;

/// Bloque del pedestal, relativo al centro del monumento.
#[derive(Debug, Clone, Copy)]
struct Block {
    center: Vec3,
    size: Vec3,
    /// Redondeo de cantos, abombado de las caras y aspereza (m).
    round: f32,
    boss: f32,
    relief: f32,
    /// Lleva letras en su cara exterior (+1 sur, -1 norte).
    letters: f32,
}

impl Block {
    fn rough(x: f32, z: f32, y0: f32, size: Vec3) -> Self {
        Self { center: Vec3::new(x, y0 + size.y / 2.0, z), size, round: 0.17, boss: 0.08, relief: 0.17, letters: 0.0 }
    }

    fn bottom(&self) -> f32 {
        self.center.y - self.size.y / 2.0
    }

    fn top(&self) -> f32 {
        self.center.y + self.size.y / 2.0
    }

    /// Superficie común en planta (m²).
    fn overlap(&self, o: &Block) -> f32 {
        let side = |a: f32, sa: f32, b: f32, sb: f32| ((a + sa / 2.0).min(b + sb / 2.0) - (a - sa / 2.0).max(b - sb / 2.0)).max(0.0);
        side(self.center.x, self.size.x, o.center.x, o.size.x) * side(self.center.z, self.size.z, o.center.z, o.size.z)
    }
}

/// Bloques de abajo arriba y los índices del saliente de la estatua a pie y
/// de la losa de remate.
fn blocks() -> (Vec<Block>, usize, usize) {
    let mut out = Vec::new();
    let mut y = BASE_Y;
    let mut ledge = 0;
    for (i, (w, h, d, n)) in COURSES.into_iter().enumerate() {
        let lettered = LETTERED.contains(&i);
        for row in [1.0f32, -1.0] {
            // Juntas desplazadas de una hilada a otra, como un aparejo real.
            let mut x = -w / 2.0;
            for k in 0..n {
                let r = rand01(i as u32 * 31 + k as u32 * 7 + if row > 0.0 { 3 } else { 17 });
                let next = if k + 1 == n { w / 2.0 } else { -w / 2.0 + w * ((k + 1) as f32 + (r - 0.5) * 0.44) / n as f32 };
                let size = Vec3::new(next - x, h, d / 2.0);
                out.push(Block {
                    center: Vec3::new((x + next) / 2.0, y + h / 2.0, row * d / 4.0),
                    size,
                    round: if lettered { 0.05 } else { 0.13 - i as f32 * 0.01 },
                    boss: if lettered { 0.0 } else { 0.03 + 0.12 * r },
                    relief: if lettered { 0.045 } else { 0.15 },
                    letters: if lettered { row } else { 0.0 },
                });
                x = next;
            }
        }
        // Saliente del frente sur para la estatua a pie, en dos hiladas.
        if i < 2 {
            let size = if i == 0 { Vec3::new(3.2, h, 1.9) } else { Vec3::new(2.5, h, 1.6) };
            ledge = out.len();
            out.push(Block { boss: 0.04, ..Block::rough(-0.25, 2.35 + size.z * 0.12, y, size) });
        }
        y += h;
    }
    // Peñas sueltas a los lados: rompen la silueta como en las fotos.
    for (x, z, y0, size) in [
        (-3.7, 1.1, BASE_Y, Vec3::new(2.1, 1.35, 2.0)),
        (-3.35, 0.9, BASE_Y + 1.35, Vec3::new(1.6, 1.25, 1.6)),
        (3.75, -0.9, BASE_Y, Vec3::new(2.2, 1.45, 2.2)),
        (3.35, -0.7, BASE_Y + 1.45, Vec3::new(2.0, 1.0, 2.0)),
        (3.05, -0.55, BASE_Y + 2.45, Vec3::new(1.9, 0.85, 1.9)),
        (4.15, 1.3, BASE_Y, Vec3::new(1.5, 0.85, 1.4)),
        (-4.3, -1.2, BASE_Y, Vec3::new(1.6, 0.8, 1.5)),
        (0.9, -3.1, BASE_Y, Vec3::new(2.2, 0.95, 1.3)),
    ] {
        out.push(Block::rough(x, z, y0, size));
    }
    let cap = out.len();
    out.push(Block { round: 0.09, boss: 0.0, relief: 0.05, ..Block::rough(0.0, 0.0, y, Vec3::new(3.9, 0.42, 3.1)) });
    (out, ledge, cap)
}

/// Sobre qué bloques descansa cada uno, con los m² de apoyo.
fn supports(blocks: &[Block]) -> Vec<Vec<(usize, f32)>> {
    blocks
        .iter()
        .map(|b| {
            blocks
                .iter()
                .enumerate()
                .filter(|(_, o)| (o.top() - b.bottom()).abs() < 0.15)
                .map(|(j, o)| (j, b.overlap(o)))
                .filter(|(_, a)| *a > 0.05)
                .collect()
        })
        .collect()
}

/// Número estable en [0, 1).
pub(super) fn rand01(seed: u32) -> f32 {
    let mut x = seed.wrapping_mul(0x9e37_79b9) ^ 0x5bd1_e995;
    x ^= x >> 15;
    x = x.wrapping_mul(0x2c1b_3c6d);
    x ^= x >> 12;
    x = x.wrapping_mul(0x297a_2d39);
    x ^= x >> 15;
    (x >> 8) as f32 / (1 << 24) as f32
}

/// Ruido de valor 3D suave en [-1, 1].
fn noise3(p: Vec3) -> f32 {
    let c = p.floor();
    let f = p - c;
    let f = f * f * (Vec3::splat(3.0) - 2.0 * f);
    let h = |dx: f32, dy: f32, dz: f32| {
        let q = (c + Vec3::new(dx, dy, dz)).as_ivec3();
        rand01((q.x as u32).wrapping_mul(73_856_093) ^ (q.y as u32).wrapping_mul(19_349_663) ^ (q.z as u32).wrapping_mul(83_492_791))
    };
    let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
    let face = |z: f32| mix(mix(h(0., 0., z), h(1., 0., z), f.x), mix(h(0., 1., z), h(1., 1., z), f.x), f.y);
    mix(face(0.0), face(1.0), f.z) * 2.0 - 1.0
}

/// Piedra tosca: caja de cantos redondeados, caras abombadas y desconchones.
/// Sin costuras: la deformación depende solo de la posición.
fn rough_block(b: &Block, seed: u32) -> Mesh {
    let h = b.size / 2.0;
    let round = b.round.min(h.min_element() * 0.8);
    let off = Vec3::new(rand01(seed), rand01(seed + 1), rand01(seed + 2)) * 90.0;
    let (mut pos, mut uv, mut idx) = (Vec::<Vec3>::new(), Vec::<[f32; 2]>::new(), Vec::<u32>::new());
    let mut keys: Vec<[i32; 3]> = Vec::new();
    for (n, u, v) in [
        (Vec3::X, Vec3::NEG_Z, Vec3::Y),
        (Vec3::NEG_X, Vec3::Z, Vec3::Y),
        (Vec3::Y, Vec3::X, Vec3::NEG_Z),
        (Vec3::NEG_Y, Vec3::X, Vec3::Z),
        (Vec3::Z, Vec3::X, Vec3::Y),
        (Vec3::NEG_Z, Vec3::NEG_X, Vec3::Y),
    ] {
        let (hu, hv, hn) = (h.dot(u.abs()), h.dot(v.abs()), h.dot(n.abs()));
        let (nu, nv) = ((hu * 2.0 / GRID_M).ceil() as u32, (hv * 2.0 / GRID_M).ceil() as u32);
        let base = pos.len() as u32;
        for j in 0..=nv {
            for i in 0..=nu {
                let (a, c) = (i as f32 / nu as f32 * 2.0 - 1.0, j as f32 / nv as f32 * 2.0 - 1.0);
                let p = n * hn + u * a * hu + v * c * hv;
                let inner = p.clamp(-(h - round), h - round);
                let dir = (p - inner).normalize_or(n);
                let q = p + off;
                let broad = noise3(q * 0.9) * 0.6 + noise3(q * 2.1) * 0.4;
                // Desconchones: aristas donde el ruido cruza por cero.
                let chip = 1.0 - 2.0 * noise3(q * 3.7).abs();
                // Planos de cantera: escalones suaves en vez de lomas.
                let split = noise3(q * 1.5 + Vec3::splat(31.0)) * 2.6;
                let step = (split.floor() + ((split.fract() - 0.72) / 0.28).clamp(0.0, 1.0)) / 2.6;
                let out = b.relief * (0.45 * broad + 0.75 * step + 0.30 * chip) + b.boss * (1.0 - a * a) * (1.0 - c * c);
                pos.push(inner + dir * (round + out));
                // V hacia abajo, como en glTF.
                uv.push([(a * hu + off.x) / STONE_TILE_M, (-c * hv + off.y) / STONE_TILE_M]);
                keys.push((p * 1000.0).round().as_ivec3().to_array());
            }
        }
        for j in 0..nv {
            for i in 0..nu {
                let k = base + j * (nu + 1) + i;
                idx.extend_from_slice(&[k, k + 1, k + nu + 2, k, k + nu + 2, k + nu + 1]);
            }
        }
    }
    // Normales suaves soldadas entre caras.
    let mut sum: std::collections::HashMap<[i32; 3], Vec3> = Default::default();
    for t in idx.chunks_exact(3) {
        let [a, b, c] = [t[0], t[1], t[2]].map(|i| i as usize);
        let n = (pos[b] - pos[a]).cross(pos[c] - pos[a]);
        for i in [a, b, c] {
            *sum.entry(keys[i]).or_default() += n;
        }
    }
    let normal: Vec<[f32; 3]> = keys.iter().map(|k| sum[k].normalize_or(Vec3::Y).to_array()).collect();
    textured_mesh(pos.into_iter().map(|p| p.to_array()).collect(), normal, uv, idx)
}

/// Malla lista para materiales con relieve (necesitan tangentes).
fn textured_mesh(pos: Vec<[f32; 3]>, normal: Vec<[f32; 3]>, uv: Vec<[f32; 2]>, idx: Vec<u32>) -> Mesh {
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normal)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
        .with_inserted_indices(Indices::U32(idx))
        .with_generated_tangents()
        .expect("malla con normales y UV")
}

/// Trozo de la inscripción que cae en un bloque: rectángulo vertical con las
/// UV de su parte del texto. `sgn` = +1 mira al sur, -1 al norte.
fn letter_panel(b: &Block, sgn: f32) -> Mesh {
    let (w, d) = (COURSES[LETTERED.start].0, b.size.z / 2.0);
    let y0 = BASE_Y + COURSES[..LETTERED.start].iter().map(|c| c.1).sum::<f32>();
    let height: f32 = COURSES[LETTERED].iter().map(|c| c.1).sum();
    let (mut pos, mut uv) = (Vec::new(), Vec::new());
    for (a, c) in [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        let p = Vec3::new(a * sgn * b.size.x / 2.0, c * b.size.y / 2.0, sgn * d);
        let world = b.center + p;
        pos.push(p.to_array());
        uv.push([world.x * sgn / w + 0.5, 1.0 - (world.y - y0) / height]);
    }
    textured_mesh(pos, vec![[0.0, 0.0, sgn]; 4], uv, vec![0, 1, 2, 0, 2, 3])
}

/// Bordillo de la lámina entre dos ángulos, con el canto superior redondeado,
/// relativo a `base`.
fn kerb(center: Vec2, a0: f32, a1: f32, base: Vec3) -> Mesh {
    // Perfil de fuera a dentro: (posición entre los dos óvalos, altura).
    const PROFILE: [(f32, f32); 7] = [(0.0, 0.0), (0.0, 0.38), (0.10, 0.45), (0.5, 0.47), (0.90, 0.45), (1.0, 0.38), (1.0, 0.0)];
    const STEPS: usize = 4;
    let (mut pos, mut nor, mut uv, mut idx) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let at = |a: f32, (t, y): (f32, f32)| {
        let (rx, rz) = (16.5 - 0.95 * t, 10.1 - 0.85 * t);
        Vec3::new(center.x + rx * a.cos(), y, center.y + rz * a.sin()) - base
    };
    let angle = |i: usize| a0 + (a1 - a0) * i as f32 / STEPS as f32;
    let mut run = 0.0;
    for w in PROFILE.windows(2) {
        let len = (at(a0, w[0]) - at(a0, w[1])).length();
        for i in 0..STEPS {
            let q = [at(angle(i), w[0]), at(angle(i + 1), w[0]), at(angle(i + 1), w[1]), at(angle(i), w[1])];
            // Hacia fuera de la piedra: de abajo arriba por fuera, y al revés dentro.
            let n = (q[3] - q[0]).cross(q[1] - q[0]).normalize_or(Vec3::Y);
            let k = pos.len() as u32;
            let (u0, u1) = (angle(i) * 13.5, angle(i + 1) * 13.5);
            for (p, t) in q.into_iter().zip([[u0, run], [u1, run], [u1, run + len], [u0, run + len]]) {
                pos.push(p.to_array());
                nor.push(n.to_array());
                uv.push(t.map(|x| x / STONE_TILE_M));
            }
            idx.extend_from_slice(&[k, k + 2, k + 1, k, k + 3, k + 2]);
        }
        run += len;
    }
    // Testas: el tramo se ve macizo cuando falta el vecino.
    for (a, flip) in [(a0, false), (a1, true)] {
        let k = pos.len() as u32;
        let along = Vec3::new(-a.sin(), 0.0, a.cos()) * if flip { 1.0 } else { -1.0 };
        for p in PROFILE {
            pos.push(at(a, p).to_array());
            nor.push(along.to_array());
            uv.push([p.0 * 0.45, p.1 / STONE_TILE_M]);
        }
        for i in 1..PROFILE.len() as u32 - 1 {
            idx.extend_from_slice(&if flip { [k, k + i, k + i + 1] } else { [k, k + i + 1, k + i] });
        }
    }
    textured_mesh(pos, nor, uv, idx)
}

pub(super) fn monument(b: &mut Builder, center: Vec2, lettering: Option<&[String; 2]>) {
    let (cx, cz) = (center.x, center.y);
    let origin = Vec3::new(cx, 0.0, cz);
    let stones = b.pal.caliza.clone();
    let (soil, iron, letters) = (
        b.pal.soil.clone(),
        b.pal.iron.clone(),
        // Letras de metal: cara sur y cara norte.
        lettering.map(|names| {
            names.each_ref().map(|name| {
                b.materials.add(StandardMaterial {
                    base_color: Color::srgb(0.10, 0.09, 0.08),
                    base_color_texture: Some(super::sign_texture(b.assets, name)),
                    alpha_mode: AlphaMode::Mask(0.5),
                    metallic: 0.6,
                    perceptual_roughness: 0.55,
                    ..default()
                })
            })
        }),
    );

    // Lámina de agua, isla de tierra y su cerco.
    let water = b.pal.agua_tex.clone();
    let mesh = Builder::prism_mesh(&ellipse_pts(cx, cz, 15.8, 9.45, 48), crate::water::LEVEL_M, 0.28);
    let tf = Transform::from_xyz(0.0, b.lift(Vec3::new(cx, 0.0, cz)), 0.0);
    b.commands.spawn((PlazaPiece, Name::new("agua"), crate::water::Pool { level: tf.translation.y + crate::water::LEVEL_M, look: None, color: None }, Mesh3d(b.meshes.add(mesh)), MeshMaterial3d(water), tf));
    b.prism(&ellipse_pts(cx, cz, 6.6, 4.5, 40), 0.52, 0.52, &b.pal.stone.clone());
    b.prism(&ellipse_pts(cx, cz, 6.2, 4.1, 40), 0.60, 0.20, &soil);
    b.collider(Vec3::new(cx, 0.26, cz), Vec3::new(9.4, 0.52, 6.2));

    let (list, ledge, cap) = blocks();
    let rests = supports(&list);
    let mut built: Vec<Entity> = Vec::with_capacity(list.len());
    for (i, block) in list.iter().enumerate() {
        let at = origin + block.center;
        let stone = stones[(rand01(i as u32 * 13 + 5) * 3.0) as usize % 3].clone();
        let e = b.prop(PropKind::Stone, at, block.size.y, |b| {
            let shape = *block;
            let mesh = b.brew(move |_| rough_block(&shape, i as u32 * 101 + 9));
            b.brewed(mesh, &stone, Transform::from_translation(at));
            b.collider(at, block.size * 0.98);
            if let Some(letters) = letters.as_ref().filter(|_| block.letters != 0.0) {
                // Tres láminas seguidas dan grueso al metal de las letras.
                for k in 0..3 {
                    let out = Vec3::Z * block.letters * (0.05 + k as f32 * 0.016);
                    b.piece(letter_panel(block, block.letters), &letters[usize::from(block.letters < 0.0)], Transform::from_translation(at + out));
                }
            }
            if i == cap {
                // Peana de bronce bajo el caballo: remata a la cota 9,09.
                b.box_at(at + Vec3::Y * (block.size.y / 2.0 + 0.08), Vec3::new(3.1, 0.17, 2.4), &iron);
            }
        });
        built.push(e);
    }
    for (e, on) in built.iter().zip(&rests) {
        if !on.is_empty() {
            b.commands.entity(*e).insert(RestsOn::half(on.iter().map(|(j, a)| (built[*j], *a)).collect()));
        }
    }

    // Estatua ecuestre Meshy de Nico, con el giro que la deja mirando al
    // oeste-suroeste (el modelo trae el caballo en diagonal).
    let statue = b.prop(PropKind::Statue, Vec3::new(cx, 9.09, cz), 4.6, |b| {
        let rot = Quat::from_rotation_y(2.25);
        b.meshy("estatua", Transform::from_xyz(cx, 9.09, cz).with_rotation(rot), 60.0);
        b.collider_rot(Vec3::new(cx, 9.09 + 1.5, cz), Vec3::new(3.2, 3.0, 1.1), rot);
        b.collider_rot(Vec3::new(cx, 9.09 + 3.7, cz), Vec3::new(1.0, 1.7, 0.9), rot);
    });
    b.commands.entity(statue).insert(RestsOn::half(vec![(built[cap], 1.0)]));
    // Estatua a pie (Laurel Bearer, Meshy de Nico) sobre el saliente sur,
    // con el brazo del laurel hacia el oeste, como en la foto.
    let foot = Vec3::new(cx - 0.45, list[ledge].top() + 0.02, cz + 2.55);
    let laurel = b.prop(PropKind::Statue, foot, 3.3, |b| {
        let tf = Transform::from_translation(foot).with_rotation(Quat::from_rotation_y(-0.38)).with_scale(Vec3::splat(1.18));
        b.meshy("laurel", tf, 40.0);
        b.collider(foot + Vec3::new(0.1, 1.75, 0.0), Vec3::new(1.3, 3.5, 0.9));
    });
    b.commands.entity(laurel).insert(RestsOn::half(vec![(built[ledge], 1.0)]));

    // Bordillo de piedra de la lámina, por tramos.
    const KERBS: usize = 28;
    for i in 0..KERBS {
        let step = std::f32::consts::TAU / KERBS as f32;
        let (a0, a1) = (i as f32 * step + 0.0015, (i + 1) as f32 * step - 0.0015);
        let mid = (a0 + a1) / 2.0;
        let base = Vec3::new(cx + 16.0 * mid.cos(), 0.0, cz + 9.7 * mid.sin());
        let (p0, p1) = ((cx + 16.0 * a0.cos(), cz + 9.7 * a0.sin()), (cx + 16.0 * a1.cos(), cz + 9.7 * a1.sin()));
        let (dx, dz) = (p1.0 - p0.0, p1.1 - p0.1);
        let stone = stones[i % 3].clone();
        b.prop(PropKind::Stone, base, 0.47, |b| {
            b.piece(kerb(center, a0, a1, base), &stone, Transform::from_translation(base));
            b.collider_rot(base + Vec3::Y * 0.23, Vec3::new(dx.hypot(dz), 0.46, 0.92), Quat::from_rotation_y(-dz.atan2(dx)));
        });
    }

    // Barandilla metálica alrededor de la lámina, por tramos de dos vanos.
    let ring = ellipse_pts(cx, cz, 17.6, 11.2, 36);
    for i in (0..ring.len()).step_by(2) {
        let pts: Vec<Vec3> = (0..3).map(|k| ring[(i + k) % ring.len()]).map(|(x, z)| Vec3::new(x, 0.0, z)).collect();
        b.prop(PropKind::Bollard, pts[1], 1.1, |b| {
            for p in &pts[..2] {
                b.cylinder(*p + Vec3::Y * 0.55, 0.045, 1.1, &iron);
            }
            for w in pts.windows(2) {
                for y in [0.62f32, 1.08] {
                    b.limb(w[0] + Vec3::Y * y, w[1] + Vec3::Y * y, 0.035, &iron);
                }
                let d = w[1] - w[0];
                b.collider_rot((w[0] + w[1]) / 2.0 + Vec3::Y * 0.56, Vec3::new(d.length(), 1.12, 0.10), Quat::from_rotation_y(-d.z.atan2(d.x)));
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_block_rests_on_the_island_or_on_another_block() {
        let (list, ledge, cap) = blocks();
        let rests = supports(&list);
        for (b, on) in list.iter().zip(&rests) {
            assert!((b.bottom() - BASE_Y).abs() < 1e-3 || !on.is_empty(), "bloque en el aire: {b:?}");
        }
        // Cotas que esperan las estatuas y el colisionador del saliente.
        assert!((list[cap].top() - 8.92).abs() < 1e-3);
        assert!((list[ledge].top() - 3.30).abs() < 1e-3);
        assert!(!rests[cap].is_empty() && !rests[ledge].is_empty());
    }

    #[test]
    fn blocks_stay_near_their_collision_box() {
        for (i, b) in blocks().0.iter().enumerate() {
            let mesh = rough_block(b, i as u32);
            let pos = mesh.attribute(Mesh::ATTRIBUTE_POSITION).and_then(|p| p.as_float3()).unwrap();
            let far = pos.iter().map(|p| (Vec3::from(*p).abs() - b.size / 2.0).max_element()).fold(f32::MIN, f32::max);
            assert!(far < 0.35, "bloque {i} sobresale {far} m de su caja");
            assert!(mesh.attribute(Mesh::ATTRIBUTE_TANGENT).is_some());
        }
    }
}
