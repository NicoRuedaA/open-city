//! Escombros físicos al colapsar un nodo (documento 03 §5.3) y colapso
//! progresivo (Nico, 2026-12-20): el nodo no desaparece de golpe ni se
//! convierte en cubos grises gigantes.
//!
//! Cómo funciona: al caer `StructActive` se inserta [`Collapsing`] con un
//! retardo según la altura (la planta baja se rompe antes que la cubierta);
//! `city_render` anima el crujido (hundimiento e inclinación) mientras tanto.
//! Al vencer el retardo, los fragmentos se muestrean sobre los triángulos
//! reales de las primitivas del nodo —cada primitiva es toda la geometría de
//! un color: fachada, persianas, balcones, cristal—, así que cada fragmento
//! nace sobre la superficie que rompe, con el color de esa primitiva y un
//! tamaño variado de 0,2 a 0,9 m. Antes se rellenaba la caja envolvente de
//! la primitiva con cubos de ~1,5 m: de ahí los bloques grises flotantes.
//!
//! Coste acotado: techo por nodo, por tanda de colapsos simultáneos y total
//! en escena (al superarlo se retiran los fragmentos dormidos más viejos).
//! Los fragmentos se duermen (`Sleeping`) al asentarse y queda un
//! [`RubbleMound`] permanente bajo el nodo.
//!
//! Solo se generan escombros en un colapso en vivo (paso de
//! `StructActive(true)` a `false`) y si la capa del nodo está visible con
//! detalle (LOD0 o interior). En la recarga de una partida los nodos ya
//! llegan colapsados y no se generan escombros (docs/DECISIONES_FASE1.md §2.13).

use avian3d::prelude::*;
use bevy::camera::primitives::Aabb;
use bevy::mesh::{Indices, VertexAttributeValues};
use bevy::prelude::*;
use city_stream::{
    Collapsing, Debris, LayerShown, MeshLayer, ParcelLayerRoot, RubbleMound, StructActive,
    StructMesh,
};

/// Fragmentos máximos por nodo colapsado.
pub const DEBRIS_MAX_PER_NODE: usize = 128;
/// Fragmentos máximos generados en una misma tanda de colapsos (cascada).
pub const DEBRIS_MAX_PER_BATCH: usize = 600;
/// Fragmentos máximos vivos en escena; al superarlo caen los dormidos viejos.
pub const DEBRIS_MAX_TOTAL: usize = 740;
/// Fragmentos máximos creados en un solo fotograma. Una cascada puede
/// vencer el retardo de decenas de nodos a la vez: crear cientos de
/// cuerpos rígidos (más sus visuales y montículos) en un fotograma es un
/// tirón; los nodos que no caben siguen crujiendo y se rompen en los
/// fotogramas siguientes, con el mismo total de fragmentos.
pub const DEBRIS_MAX_PER_FRAME: usize = 192;
/// Área de superficie (m²) que representa un fragmento típico.
const AREA_PER_FRAGMENT_M2: f32 = 0.45;

/// Retardo del crujido antes de romperse, según la altura del nodo: la
/// planta baja cede primero y la cubierta llega ~0,4 s después. Sin
/// flotación: durante el retardo el nodo sigue visible apoyado (se hunde
/// unos centímetros, lo anima `city_render`).
pub fn collapse_delay_s(height_m: f32, seed: u32) -> f32 {
    // Por partes y con retardo visible: cada planta tarda ~0,14 s más que
    // la de abajo en romperse, con jitter para que no caiga como una losa.
    let jitter = (seed % 90) as f32 / 1000.0;
    0.04 + height_m.clamp(0.0, 18.0) * 0.045 + jitter
}

/// Fragmentos para un nodo de superficie `area_m2`, con techo de tanda.
pub fn fragment_count(area_m2: f32, budget: usize) -> usize {
    ((area_m2 / AREA_PER_FRAGMENT_M2).ceil() as usize).clamp(8, budget.max(8))
}

/// RNG determinista pequeño (xorshift32): misma semilla, mismos fragmentos.
struct Rng(u32);

impl Rng {
    fn next(&mut self) -> u32 {
        let mut x = if self.0 == 0 { 0x9e37_79b9 } else { self.0 };
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x;
        x
    }
    fn f32(&mut self) -> f32 {
        (self.next() >> 8) as f32 / (1 << 24) as f32
    }
    fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.f32()
    }
}

fn seed_of(parcel: city_types::ParcelId, node: city_types::StructuralNodeId) -> u32 {
    let mut h = (parcel.0 as u32) ^ ((parcel.0 >> 32) as u32);
    h ^= node.0.wrapping_mul(0x9e37_79b9);
    h ^= h >> 16;
    h.wrapping_mul(0x85eb_ca6b) ^ (h >> 13)
}

/// Marca los nodos que acaban de colapsar en vivo para que crujan antes de
/// romperse. Los que llegan colapsados (recarga) no crujen: `is_added`.
pub fn mark_collapsing(
    mut commands: Commands,
    nodes: Query<(Entity, Ref<StructActive>, &StructMesh, &Children, &Transform, &GlobalTransform), Without<Collapsing>>,
    prims: Query<(&Aabb, &GlobalTransform)>,
) {
    for (e, active, mesh, children, tf, gt) in &nodes {
        if !active.is_changed() || active.is_added() || active.0 {
            continue;
        }
        // Altura media del nodo: centro de la unión de sus primitivas.
        let mut lo = Vec3::splat(f32::INFINITY);
        let mut hi = Vec3::splat(f32::NEG_INFINITY);
        for &child in children {
            if let Ok((aabb, gt)) = prims.get(child) {
                let c = gt.transform_point(Vec3::from(aabb.center));
                let h = Vec3::from(aabb.half_extents);
                lo = lo.min(c - h);
                hi = hi.max(c + h);
            }
        }
        let centroid = if lo.y.is_finite() { (lo + hi) * 0.5 } else { gt.translation() };
        let seed = seed_of(mesh.parcel, mesh.node);
        commands.entity(e).insert(Collapsing {
            age: 0.0,
            delay: collapse_delay_s(centroid.y, seed),
            seed,
            base_pos: tf.translation.to_array(),
            base_rot: tf.rotation.to_array(),
            pivot: gt.affine().inverse().transform_point3(centroid).to_array(),
            pivot_world: centroid.to_array(),
        });
    }
}

struct Tri {
    p: [Vec3; 3],
    normal: Vec3,
}

struct PrimSurface {
    tris: Vec<Tri>,
    /// Área acumulada por triángulo, para muestrear ponderado por área.
    cumulative: Vec<f32>,
    area: f32,
    color: [f32; 3],
}

impl PrimSurface {
    fn sample(&self, rng: &mut Rng) -> (Vec3, Vec3) {
        let target = rng.f32() * self.area;
        let i = self
            .cumulative
            .partition_point(|&c| c < target)
            .min(self.tris.len() - 1);
        let t = &self.tris[i];
        // Punto uniforme en el triángulo.
        let (r1, r2) = (rng.f32().sqrt(), rng.f32());
        let pos = t.p[0] * (1.0 - r1) + t.p[1] * (r1 * (1.0 - r2)) + t.p[2] * (r1 * r2);
        (pos, t.normal)
    }
}

/// Superficies reales de las primitivas de un nodo, en coordenadas de mundo.
fn node_surfaces(
    children: &Children,
    prims: &Query<(
        &Mesh3d,
        Option<&MeshMaterial3d<StandardMaterial>>,
        &GlobalTransform,
        &Aabb,
    )>,
    meshes: Option<&Assets<Mesh>>,
    materials: Option<&Assets<StandardMaterial>>,
) -> (Vec<PrimSurface>, Vec3, Vec3) {
    let mut surfaces = Vec::new();
    let mut lo = Vec3::splat(f32::INFINITY);
    let mut hi = Vec3::splat(f32::NEG_INFINITY);
    for &child in children {
        let Ok((mesh3d, material, gt, aabb)) = prims.get(child) else { continue };
        let c = gt.transform_point(Vec3::from(aabb.center));
        let h = Vec3::from(aabb.half_extents);
        lo = lo.min(c - h);
        hi = hi.max(c + h);
        let Some(mesh) = meshes.and_then(|m| m.get(&mesh3d.0)) else { continue };
        let Some(VertexAttributeValues::Float32x3(positions)) =
            mesh.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            continue;
        };
        let indices: Vec<u32> = match mesh.indices() {
            Some(Indices::U32(v)) => v.clone(),
            Some(Indices::U16(v)) => v.iter().map(|&i| i as u32).collect(),
            None => (0..positions.len() as u32).collect(),
        };
        let color = material
            .and_then(|m| materials.and_then(|a| a.get(&m.0)))
            .map(|m| {
                let c = m.base_color.to_srgba();
                [c.red, c.green, c.blue]
            })
            .unwrap_or([0.72, 0.66, 0.58]);
        let mut tris = Vec::new();
        let mut cumulative = Vec::new();
        let mut area = 0.0f32;
        for tri in indices.chunks_exact(3) {
            let p = [
                gt.transform_point(Vec3::from_array(positions[tri[0] as usize])),
                gt.transform_point(Vec3::from_array(positions[tri[1] as usize])),
                gt.transform_point(Vec3::from_array(positions[tri[2] as usize])),
            ];
            let cross = (p[1] - p[0]).cross(p[2] - p[0]);
            let a = cross.length() * 0.5;
            if a < 1e-7 {
                continue;
            }
            area += a;
            cumulative.push(area);
            tris.push(Tri { p, normal: cross / (a * 2.0) });
        }
        if area > 0.01 {
            surfaces.push(PrimSurface { tris, cumulative, area, color });
        }
    }
    (surfaces, lo, hi)
}

/// Avanza el crujido; al vencer el retardo rompe el nodo en fragmentos con
/// el color de su primitiva y deja el montículo.
#[allow(clippy::too_many_arguments)]
pub fn step_collapsing(
    time: Res<Time>,
    mut commands: Commands,
    mut born: Local<u32>,
    meshes: Option<Res<Assets<Mesh>>>,
    materials: Option<Res<Assets<StandardMaterial>>>,
    mut nodes: Query<(Entity, &StructMesh, &Children, &mut Collapsing, &mut Transform)>,
    prims: Query<(
        &Mesh3d,
        Option<&MeshMaterial3d<StandardMaterial>>,
        &GlobalTransform,
        &Aabb,
    )>,
    parents: Query<&ChildOf>,
    roots: Query<&LayerShown, With<ParcelLayerRoot>>,
    existing: Query<(Entity, &Debris, Has<Sleeping>)>,
) {
    let dt = time.delta_secs();
    // (entidad, exceso sobre el retardo): los que más llevan esperando, primero.
    let mut finishing: Vec<(Entity, f32)> = Vec::new();
    for (e, _, _, mut col, _) in &mut nodes {
        col.age += dt;
        if col.age >= col.delay {
            finishing.push((e, col.age - col.delay));
        }
    }
    if finishing.is_empty() {
        return;
    }
    // Presupuesto de la tanda: una cascada grande reparte, no multiplica.
    let budget = (DEBRIS_MAX_PER_BATCH / finishing.len()).clamp(24, DEBRIS_MAX_PER_NODE);
    // Y presupuesto por fotograma: solo se rompen los nodos que caben; el
    // resto conserva su `Collapsing` y entra en fotogramas siguientes.
    finishing.sort_by(|a, b| b.1.total_cmp(&a.1));
    let per_frame = (DEBRIS_MAX_PER_FRAME / budget).max(1);
    let finishing: Vec<Entity> = finishing.into_iter().take(per_frame).map(|(e, _)| e).collect();
    let mut alive = existing.iter().count();
    // Techo total: fuera los dormidos más viejos antes de crear más.
    if alive + budget * finishing.len() > DEBRIS_MAX_TOTAL {
        let mut sleeping: Vec<(u32, Entity)> =
            existing.iter().filter(|(_, _, s)| *s).map(|(e, d, _)| (d.seed, e)).collect();
        sleeping.sort_unstable();
        let excess = alive + budget * finishing.len() - DEBRIS_MAX_TOTAL;
        for (_, e) in sleeping.into_iter().take(excess) {
            commands.entity(e).despawn();
            alive -= 1;
        }
    }

    for e in finishing {
        let Ok((_, mesh, children, col, mut tf)) = nodes.get_mut(e) else { continue };
        let (mesh, col) = (*mesh, *col);
        // Restaurar el transform original: la malla queda oculta, no torcida.
        tf.translation = Vec3::from_array(col.base_pos);
        tf.rotation = Quat::from_array(col.base_rot);
        commands.entity(e).remove::<Collapsing>();

        // LOD0 genera los fragmentos del paño; el nodo interior solo los
        // de sus superficies horizontales (celdas de forjado segmentado,
        // v6): el revestimiento vertical duplicaba escombros crema.
        if mesh.layer == MeshLayer::ExteriorLod1 {
            continue;
        }
        let interior = mesh.layer == MeshLayer::Interior;
        let Some(&child) = children.first() else { continue };
        let shown = parents
            .iter_ancestors(child)
            .find_map(|a| roots.get(a).ok())
            .is_some_and(|s| s.0);
        if !shown {
            continue;
        }
        let (surfaces, lo, hi) = node_surfaces(
            children,
            &prims,
            meshes.as_deref(),
            materials.as_deref(),
        );
        let surfaces: Vec<PrimSurface> = if interior {
            surfaces
                .into_iter()
                .filter_map(|s| {
                    let tris: Vec<Tri> =
                        s.tris.into_iter().filter(|t| t.normal.y.abs() > 0.7).collect();
                    if tris.is_empty() {
                        return None;
                    }
                    let mut cumulative = Vec::with_capacity(tris.len());
                    let mut area = 0.0f32;
                    for t in &tris {
                        area += (t.p[1] - t.p[0]).cross(t.p[2] - t.p[0]).length() * 0.5;
                        cumulative.push(area);
                    }
                    (area > 0.05).then_some(PrimSurface { tris, cumulative, area, color: s.color })
                })
                .collect()
        } else {
            surfaces
        };
        let total_area: f32 = surfaces.iter().map(|s| s.area).sum();
        if total_area < 0.05 || !lo.x.is_finite() {
            continue;
        }
        let budget = if interior { (budget / 3).clamp(8, 18) } else { budget };
        let count = fragment_count(total_area, budget).min(DEBRIS_MAX_TOTAL.saturating_sub(alive).max(8));
        let mut rng = Rng(col.seed ^ 0x51ab_cdef);
        // Reparto por primitiva proporcional a su superficie (mínimo 1 si se ve).
        let mut per_prim: Vec<usize> = surfaces
            .iter()
            .map(|s| {
                let n = (count as f32 * s.area / total_area).round() as usize;
                if s.area > 0.2 { n.max(1) } else { n }
            })
            .collect();
        // Ajuste fino al total pedido, quitando/poniendo en la primitiva mayor.
        let biggest = (0..surfaces.len())
            .max_by(|&a, &b| surfaces[a].area.total_cmp(&surfaces[b].area))
            .unwrap_or(0);
        while per_prim.iter().sum::<usize>() > count && per_prim[biggest] > 1 {
            per_prim[biggest] -= 1;
        }
        while per_prim.iter().sum::<usize>() < count {
            per_prim[biggest] += 1;
        }

        let base_size = (total_area / count as f32).sqrt().clamp(0.30, 0.95);
        let mut centroid = Vec3::ZERO;
        let mut color_sum = Vec3::ZERO;
        let mut spawned = 0usize;
        for (surface, &n) in surfaces.iter().zip(&per_prim) {
            for _ in 0..n {
                let (point, normal) = surface.sample(&mut rng);
                // Tamaño muy dispar: cascote pequeño más de la mitad de
                // las veces, bloque mediano, y rara vez uno grande. Nada
                // de losas-sábana de 1 m: en captura dominaban como
                // cartones crema (Nico, 2026-12-20).
                let roll = rng.f32();
                let mut f = if roll < 0.55 {
                    rng.range(0.15, 0.42)
                } else if roll < 0.90 {
                    rng.range(0.42, 0.90)
                } else {
                    rng.range(0.90, 1.40)
                };
                // Persiana/cristal (color saturado) no rompe en bloques:
                // astillas pequeñas y finas, no losas verdes/azules.
                let sat = surface.color.iter().copied().fold(f32::MIN, f32::max)
                    - surface.color.iter().copied().fold(f32::MAX, f32::min);
                let saturated = sat > 0.20;
                if saturated {
                    f *= 0.38;
                }
                // Forma variada sin cuñas ni sábanas: grosor mínimo del
                // 34 % del lado mayor (18 % en astillas).
                let cap = if saturated { 0.45 } else { 0.88 };
                let sx = (base_size * f * rng.range(0.60, 1.45)).clamp(0.07, cap);
                let sy = (base_size * f * rng.range(0.50, 1.25))
                    .clamp(sx * 0.45, sx * 1.7)
                    .clamp(0.07, cap);
                let thick = if saturated {
                    (base_size * rng.range(0.14, 0.30) * f)
                        .clamp(0.04, 0.18)
                        .max(sx.max(sy) * 0.18)
                } else {
                    (base_size * rng.range(0.30, 0.62) * f)
                        .clamp(0.05, 0.40)
                        .max(sx.max(sy) * 0.34)
                };
                // Tono por fragmento, cuantizado para acotar la caché de
                // mallas: solo un tercio conserva el tono de fachada; el
                // resto es mortero, ladrillo u hormigón, y más oscuro que
                // en v7 (la pila salía crema casi uniforme).
                let shade = 0.60 + (rng.next() % 7) as f32 * 0.07;
                let base_c = surface.color.map(|c| (c * shade).min(1.0));
                let mix_to = |target: [f32; 3], t: f32| {
                    [
                        base_c[0] + (target[0] - base_c[0]) * t,
                        base_c[1] + (target[1] - base_c[1]) * t,
                        base_c[2] + (target[2] - base_c[2]) * t,
                    ]
                };
                let mut frag_color = match rng.next() % 20 {
                    0..=7 => base_c,
                    8..=12 => mix_to([0.48, 0.44, 0.38], 0.6),
                    13..=15 => mix_to([0.54, 0.35, 0.26], 0.5),
                    _ => mix_to([0.37, 0.36, 0.35], 0.6),
                };
                if saturated {
                    // Astilla de persiana/cristal apagada hacia gris.
                    frag_color = frag_color
                        .iter()
                        .zip([0.45, 0.46, 0.45])
                        .map(|(c, g)| c + (g - c) * 0.55)
                        .collect::<Vec<_>>()
                        .try_into()
                        .unwrap_or(frag_color);
                }
                // Base local: +Z hacia fuera de la superficie (cara de fachada).
                let tangent = if normal.y.abs() > 0.9 {
                    Vec3::X
                } else {
                    Vec3::Y.cross(normal).normalize_or_zero()
                };
                let bitangent = normal.cross(tangent).normalize_or_zero();
                let roll = Quat::from_axis_angle(normal, rng.range(0.0, std::f32::consts::TAU));
                let rot = Quat::from_mat3(&Mat3::from_cols(
                    roll * tangent,
                    roll * bitangent,
                    normal,
                ));
                let mut pos = point - normal * (thick * 0.35);
                // Que ningún fragmento nazca hundido en el suelo.
                pos.y = pos.y.max(0.32 * sx.max(sy) + 0.03);
                centroid += pos;
                color_sum += Vec3::from_array(surface.color);
                // Empujón inicial: hacia fuera y un poco al azar; la gravedad
                // hace el resto. En forjados (normal vertical) casi solo cae.
                let outward = if normal.y.abs() > 0.7 { 0.25 } else { 1.0 };
                let vel = normal * rng.range(0.5, 2.4) * outward
                    + tangent * rng.range(-0.4, 0.4)
                    + Vec3::Y * rng.range(-0.1, 0.7);
                let ang_axis = Vec3::new(
                    rng.range(-1.0, 1.0),
                    rng.range(-1.0, 1.0),
                    rng.range(-1.0, 1.0),
                )
                .normalize_or_zero();
                *born += 1;
                let seed = (*born).wrapping_mul(0x9e37_79b9) ^ col.seed;
                let volume = sx * sy * thick;
                commands.spawn((
                    Name::new("debris"),
                    Debris {
                        size: [sx, sy, thick],
                        parcel: mesh.parcel,
                        node: mesh.node,
                        color: frag_color,
                        seed,
                    },
                    Transform::from_translation(pos).with_rotation(rot),
                    Visibility::default(),
                    RigidBody::Dynamic,
                    Collider::cuboid(sx * 0.92, sy * 0.92, thick * 0.92),
                    LinearVelocity(vel),
                    AngularVelocity(ang_axis * rng.range(0.4, 2.6)),
                    Friction::new(0.95),
                    Restitution::new(0.04),
                    LinearDamping(0.04),
                    AngularDamping(0.35),
                    Mass((volume * 900.0).clamp(2.0, 220.0)),
                ));
                spawned += 1;
            }
        }
        alive += spawned;
        if spawned == 0 {
            continue;
        }
        // Montículo asentado bajo el nodo: huella del nodo, color medio
        // apagado hacia gris parduzco. Lo hace crecer `city_render`.
        let extent = Vec2::new(
            (hi.x - lo.x).clamp(1.6, 13.0),
            (hi.z - lo.z).clamp(1.6, 13.0),
        );
        let mean = color_sum / spawned as f32;
        let mound_color = mean.lerp(Vec3::new(0.47, 0.41, 0.35), 0.42);
        let center = centroid / spawned as f32;
        commands.spawn((
            Name::new("montículo de escombros"),
            RubbleMound {
                extent: extent.to_array(),
                height_m: (0.30 + spawned as f32 * 0.005).clamp(0.34, 0.85),
                color: mound_color.to_array(),
                seed: col.seed,
            },
            Transform::from_xyz(center.x, (col.seed % 40) as f32 / 1000.0, center.z),
            Visibility::default(),
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn delay_grows_with_height_and_is_capped() {
        let ground = collapse_delay_s(1.5, 7);
        let roof = collapse_delay_s(15.0, 7);
        assert!(ground < 0.15, "planta baja casi inmediata: {ground}");
        assert!(roof > ground + 0.25, "la cubierta llega después: {roof}");
        assert!(collapse_delay_s(60.0, 7) < 0.95, "techo de retardo");
    }

    #[test]
    fn fragment_count_scales_and_caps() {
        assert_eq!(fragment_count(3.0, DEBRIS_MAX_PER_NODE), 8);
        assert_eq!(fragment_count(40.0, DEBRIS_MAX_PER_NODE), 89);
        assert_eq!(fragment_count(1200.0, DEBRIS_MAX_PER_NODE), DEBRIS_MAX_PER_NODE);
        assert_eq!(fragment_count(1200.0, 24), 24, "presupuesto de cascada");
    }

    #[test]
    fn rng_is_deterministic() {
        let (mut a, mut b) = (Rng(42), Rng(42));
        for _ in 0..16 {
            assert_eq!(a.next(), b.next());
        }
    }
}

/// Registro guardable de un fragmento (decisión 2.20).
pub fn debris_record(d: &Debris, t: &Transform) -> city_types::DebrisRecord {
    city_types::DebrisRecord {
        parcel_id: d.parcel,
        node_id: d.node,
        pos: t.translation.to_array(),
        rot: t.rotation.to_array(),
        size: d.size,
        color: d.color,
    }
}

/// Recrea un fragmento guardado en su posición y lo duerme con `SleepBody` (insertar `Sleeping`
/// al crearlo falla en Avian 0.8 porque el cuerpo aún no está en una isla). Despierto, una pieza
/// apilada se desplazaba hasta 0,17 m al reacomodarse (test `resting_debris_survives_save_and_reload`).
pub fn spawn_saved_debris(commands: &mut Commands, r: &city_types::DebrisRecord) -> Entity {
    let s = Vec3::from_array(r.size);
    let seed = seed_of(r.parcel_id, r.node_id)
        ^ ((r.pos[0] * 100.0) as i32 as u32).wrapping_mul(0x85eb_ca6b)
        ^ ((r.pos[2] * 100.0) as i32 as u32);
    commands
        .spawn((
            Name::new("debris"),
            Debris {
                size: r.size,
                parcel: r.parcel_id,
                node: r.node_id,
                color: r.color,
                seed,
            },
            Transform::from_translation(Vec3::from_array(r.pos))
                .with_rotation(Quat::from_array(r.rot)),
            Visibility::default(),
            RigidBody::Dynamic,
            Collider::cuboid(s.x * 0.92, s.y * 0.92, s.z * 0.92),
            Friction::new(0.95),
            Restitution::new(0.04),
            SleepOnRestore,
        ))
        .id()
}

/// Fragmento recreado pendiente de dormir.
#[derive(Component, Debug)]
pub struct SleepOnRestore;

/// Duerme los fragmentos recreados en cuanto Avian les ha asignado isla.
pub fn sleep_restored_debris(
    mut commands: Commands,
    q: Query<Entity, (With<SleepOnRestore>, With<avian3d::dynamics::solver::islands::BodyIslandNode>)>,
) {
    for e in &q {
        commands.queue_silenced(avian3d::dynamics::solver::islands::SleepBody(e));
        commands.entity(e).remove::<SleepOnRestore>();
    }
}
