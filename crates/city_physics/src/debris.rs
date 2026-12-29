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
//! en escena (al superarlo encogen los quietos más pequeños y viejos).
//! Los fragmentos se duermen (`Sleeping`) al asentarse y queda un
//! [`RubbleMound`] permanente bajo el nodo.
//!
//! Solo se generan escombros en un colapso en vivo (paso de
//! `StructActive(true)` a `false`) y si la capa del nodo está visible con
//! detalle (LOD0 o interior). En la recarga de una partida los nodos ya
//! llegan colapsados y no se generan escombros (docs/DECISIONES_FASE1.md §2.13).
//!
//! La progresión visual (paño a paño, de abajo arriba) vive aquí y en
//! `city_render::destruction`, no en el grafo: `max_collapses_per_tick`
//! sigue sin fijar, pendiente de aprobación de Nico (docs/TIRONES.md), y
//! esta presentación no depende de ese valor ni lo sustituye. Si algún día
//! se fija, la cascada del grafo ya es BFS desde el daño (planta baja
//! primero) y estos retardos se suman a ese reparto, no lo violan.

use avian3d::prelude::*;
use bevy::camera::primitives::Aabb;
use bevy::mesh::{Indices, VertexAttributeValues};
use bevy::prelude::*;
use crate::fracture::panel_frame;
use city_stream::{
    is_concrete, BlastBreaks, Collapsing, Crumb, Debris, LayerShown, Shard, BRICK, CONCRETE, LoadedParcels, MeshLayer, ParcelLayerRoot, RubbleMound,
    StructActive, StructMesh,
};

/// Trozos creados desde el arranque: orden de nacimiento y semilla.
#[derive(Resource, Default, Debug)]
pub struct Born(u32);

/// Trozo encajado que vibraba sin parar y ha quedado fijo. Rebotaba contra la
/// pila y la despertaba entera cada segundo. Se suelta con [`unfreeze`].
#[derive(Component, Debug)]
pub struct Frozen;

/// Trozo enganchado sin nada debajo: cae sin chocar durante `left_s` para
/// soltarse de lo que lo sujeta, y luego vuelve a chocar.
#[derive(Component, Debug)]
pub struct Unhooked {
    left_s: f32,
}

/// Hueco mínimo (m) bajo un trozo enganchado para soltarlo. Con menos parece
/// apoyado de lado.
const HOOKED_GAP_M: f32 = 1.0;
const UNHOOK_MS: f32 = 3.0;

/// Tiempo que tarda en salir del enganche sin llegar a lo que haya debajo.
fn unhook_time(gap_m: f32) -> f32 {
    let fall = gap_m.min(2.3) * 0.9;
    ((UNHOOK_MS * UNHOOK_MS + 2.0 * 9.81 * fall).sqrt() - UNHOOK_MS) / 9.81
}

pub fn finish_unhooking(time: Res<Time>, mut commands: Commands, mut q: Query<(Entity, &mut Unhooked)>) {
    for (e, mut u) in &mut q {
        u.left_s -= time.delta_secs();
        if u.left_s <= 0.0 {
            commands.entity(e).remove::<(Unhooked, ColliderDisabled)>();
        }
    }
}

/// Devuelve un trozo fijo al movimiento.
pub fn unfreeze(commands: &mut Commands, e: Entity) {
    commands.entity(e).remove::<Frozen>().insert(RigidBody::Dynamic);
}

/// Pieza que ha perdido el apoyo: cae entera, con su aspecto, y se rompe al
/// chocar. Sus mallas son hijas.
#[derive(Component, Debug)]
pub struct FallingPiece {
    pub parcel: city_types::ParcelId,
    node: city_types::StructuralNodeId,
    seed: u32,
    age: f32,
    /// Velocidad vertical máxima alcanzada: el golpe se nota al frenar.
    fastest: f32,
    /// Velocidad del fotograma anterior.
    before: Vec3,
    /// Cajas de la pieza respecto a su centro.
    pub panels: Vec<(Transform, Vec3)>,
    broken: bool,
}

/// Los trozos, muebles y objetos rotos no usan detección continua: el suelo es una losa maciza (`ground`) y
/// no se puede atravesar. Con la de serie de Avian se iba más de la mitad del
/// paso de física (23 de 44 ms con 3.000 trozos).
pub const DEBRIS_CCD: SweptCcd = SweptCcd::new().with_filter(CcdFilter::NONE);

/// Frenazo (m/s) que rompe una pieza al chocar.
const IMPACT_MS: f32 = 1.6;

/// Fragmentos máximos por nodo colapsado.
pub const DEBRIS_MAX_PER_NODE: usize = 128;
/// Fragmentos máximos generados en una misma tanda de colapsos (cascada).
pub const DEBRIS_MAX_PER_BATCH: usize = 600;

/// Valores ajustables de los escombros, reunidos para probarlos sin buscar
/// constantes por el código.
#[derive(Resource, Debug, Clone, Copy)]
pub struct DebrisConfig {
    /// Con más fragmentos vivos que estos, cada tramo nuevo solo suelta 8.
    pub full_detail_max: usize,
    /// Fragmentos vivos como máximo; lo que sobra encoge y se hunde
    /// (`trim_debris`). Con 3.000 la pila es más densa: 66 fps en vez de 80
    /// durante un derribo grande en la RTX 4060.
    pub max_total: usize,
    /// Un fragmento más lento que esto (m/s y rad/s) cuenta como quieto.
    /// Avian usa 0,15 y duerme por grupos en contacto: el temblor de un solo
    /// trozo mantenía despierta la pila entera.
    pub sleep_linear: f32,
    pub sleep_angular: f32,
    /// Tiempo quieto antes de dormirse (s). Vale para todos los cuerpos.
    pub sleep_after_s: f32,
    /// Empujones a un trozo sin nada debajo antes de darlo por encajado.
    pub max_nudges: u8,
    /// Un trozo que no sale de este radio (m) durante este tiempo (s) está
    /// quieto a la vista, aunque vibre.
    pub still_radius_m: f32,
    pub still_after_s: f32,
    /// A partir de tantos trozos despiertos se simplifica la física.
    pub busy_bodies: usize,
    /// Velocidad (m/s) con la que sale un trozo pegado al impacto.
    pub blast_speed: f32,
    /// Densidad de los trozos (kg/m³). Ladrillo y hormigón reales: 1.800-2.400;
    /// algo menos para que la pila se asiente estable.
    pub density: f32,
    /// Si tras este tiempo (s) sigue vibrando en su sitio, queda fijo.
    pub freeze_after_s: f32,
    /// Con más trozos despiertos que estos, los que ya no se mueven quedan
    /// fijos tras `busy_freeze_s` en vez de `freeze_after_s`. No se nota:
    /// solo afecta a trozos parados. Una explosión cercana los suelta.
    pub max_awake: usize,
    pub busy_freeze_s: f32,
}

/// Reposo de un fragmento, para la vigilancia de `step_collapsing`.
pub struct Rest {
    at: Vec3,
    still_s: f32,
    nudges: u8,
    relaxed: bool,
}

impl Default for DebrisConfig {
    fn default() -> Self {
        Self { full_detail_max: 740, max_total: 1500, sleep_linear: 0.4, sleep_angular: 0.8, sleep_after_s: 1.0, max_nudges: 3, still_radius_m: 0.1, still_after_s: 2.0, busy_bodies: 500, blast_speed: 9.0, density: 1500.0, freeze_after_s: 4.0, max_awake: 400, busy_freeze_s: 0.8 }
    }
}
/// Fragmentos máximos creados en un solo fotograma. Una cascada puede
/// vencer el retardo de decenas de nodos a la vez: crear cientos de
/// cuerpos rígidos (más sus visuales y montículos) en un fotograma es un
/// tirón; los nodos que no caben siguen crujiendo y se rompen en los
/// fotogramas siguientes, con el mismo total de fragmentos.
pub const DEBRIS_MAX_PER_FRAME: usize = 192;
/// Área de superficie (m²) que representa un fragmento típico.
const AREA_PER_FRAGMENT_M2: f32 = 0.45;

/// Retardo del crujido antes de romperse, según la cota **base** del nodo
/// (su punto más bajo, no el centroide): la planta baja cede primero y
/// cada planta tarda ~0,17 s más que la de abajo. Usar la base es lo que
/// sincroniza las capas del mismo nodo: el interior de un tramo de planta
/// baja contiene el forjado y los muebles de la planta de arriba, así que
/// con el centroide su retardo era mayor que el de la fachada y la losa
/// con los muebles quedaba flotando intacta tras romperse el paño
/// (Nico, 2026-12-20). Con la base, LOD0/LOD1/interior comparten retardo
/// (misma semilla por nodo) y además se rompen en el mismo fotograma
/// (agrupación en `step_collapsing`).
pub fn collapse_delay_s(base_height_m: f32, seed: u32) -> f32 {
    let jitter = (seed % 70) as f32 / 1000.0;
    0.03 + base_height_m.clamp(0.0, 18.0) * 0.055 + jitter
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
    mut blast: Option<ResMut<BlastBreaks>>,
    parcels: Option<Res<LoadedParcels>>,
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
        // Cota base del nodo: sincroniza fachada, losa y muebles del
        // mismo tramo (ver `collapse_delay_s`).
        let base_y = if lo.y.is_finite() { lo.y.max(0.0) } else { centroid.y.max(0.0) };
        let seed = seed_of(mesh.parcel, mesh.node);
        let hit = blast.as_ref().and_then(|b| b.0.get(&(mesh.parcel, mesh.node)).copied());
        commands.entity(e).insert(Collapsing {
            age: 0.0,
            // Con contactos reales, las oleadas del grafo ya dan el ritmo.
            delay: hit.map(|h| h.delay).unwrap_or_else(|| {
                let waves = parcels.as_ref().and_then(|p| p.0.get(&mesh.parcel)).is_some_and(|p| !p.graph.boxes(mesh.node).is_empty());
                if waves { (seed % 60) as f32 / 1000.0 } else { collapse_delay_s(base_y, seed) }
            }),
            blast: hit.is_some(),
            impact: hit.map(|h| (h.pos, h.dir)),
            seed,
            base_pos: tf.translation.to_array(),
            base_rot: tf.rotation.to_array(),
            pivot: gt.affine().inverse().transform_point3(centroid).to_array(),
            pivot_world: centroid.to_array(),
        });
    }
    if let Some(b) = blast.as_mut().filter(|b| !b.0.is_empty()) {
        b.0.clear();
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
        // Los adornos (el grueso de las losas) viven solo en la gráfica: no
        // son superficie que romper.
        let Ok(VertexAttributeValues::Float32x3(positions)) = mesh.try_attribute(Mesh::ATTRIBUTE_POSITION) else {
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
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn step_collapsing(
    time: Res<Time>,
    mut commands: Commands,
    // En una tupla: un sistema admite 16 parámetros como mucho.
    (mut born, parcels): (ResMut<Born>, Option<Res<LoadedParcels>>),
    cfg: Res<DebrisConfig>,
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
    roots: Query<(&LayerShown, &GlobalTransform), With<ParcelLayerRoot>>,
    existing: Query<(Entity, &Debris, Has<Sleeping>, Has<Frozen>)>,
    // Opcional: hay tests ECS sin Avian montado (f1_ecs_collapse).
    spatial: Option<SpatialQuery>,
    debris_q: Query<(Entity, &Debris, &Transform, &LinearVelocity, Has<Sleeping>, Has<Frozen>), Without<Collapsing>>,
    mut still_s: Local<std::collections::HashMap<Entity, f32>>,
    mut watchdog: Local<(f32, u32)>,
    mut rest: Local<std::collections::HashMap<Entity, Rest>>,
) {
    let dt = time.delta_secs();
    // Vigilante anti-levitación: un fragmento dormido (o casi parado) en
    // alto sin nada debajo en 0,3 m se despierta y la gravedad lo baja.
    // Pasa al guardar/recargar a media caída (`spawn_saved_debris` duerme
    // en el sitio) y cuando una isla de Avian se duerme encajada contra
    // la fachada. Apoyado en una repisa o en la pila, el rayo encuentra
    // apoyo y se queda. Revisión acotada: cada fragmento 2,5 veces por
    // segundo, repartidos en 8 turnos para no lanzar miles de rayos en un
    // mismo fotograma.
    watchdog.0 += dt;
    if watchdog.0 >= 0.05 {
        watchdog.0 = 0.0;
        watchdog.1 = (watchdog.1 + 1) % 8;
        let awake = debris_q.iter().filter(|q| !q.4 && !q.5).count();
        let freeze_after = if awake > cfg.max_awake { cfg.busy_freeze_s } else { cfg.freeze_after_s };
        for (e, d, tf, vel, sleeping, frozen) in &debris_q {
            if (d.seed >> 8) % 8 != watchdog.1 {
                continue;
            }
            // Unos pocos trozos vibran encajados y no dejan dormir a su grupo.
            // Si no se desplazan, cuentan como quietos aunque vibren.
            let r = rest.entry(e).or_insert(Rest { at: tf.translation, still_s: 0.0, nudges: 0, relaxed: false });
            if r.at.distance(tf.translation) > cfg.still_radius_m {
                if r.at.distance(tf.translation) > 0.3 {
                    r.nudges = 0;
                }
                r.at = tf.translation;
                r.still_s = 0.0;
                if std::mem::take(&mut r.relaxed) {
                    commands.entity(e).insert(SleepThreshold { linear: cfg.sleep_linear, angular: cfg.sleep_angular });
                }
            } else if !sleeping && !frozen {
                r.still_s += 0.4;
                if r.still_s >= freeze_after {
                    commands.entity(e).insert((RigidBody::Static, Frozen, LinearVelocity::ZERO, AngularVelocity::ZERO));
                    continue;
                }
                if r.still_s >= cfg.still_after_s && !r.relaxed {
                    r.relaxed = true;
                    commands.entity(e).insert(SleepThreshold { linear: 2.0, angular: 12.0 });
                }
            }
            let half_diag = Vec3::from_array(d.size).length() * 0.5;
            let slow = frozen || vel.length_squared() < 0.02;
            if tf.translation.y <= ground(tf.translation) + half_diag + 0.15 || (!sleeping && !slow) {
                still_s.remove(&e);
                continue;
            }
            let t = still_s.entry(e).or_insert(0.0);
            *t += 0.4;
            if *t < 0.8 {
                continue;
            }
            let filter = SpatialQueryFilter::from_excluded_entities([e]);
            let supported = spatial.as_ref().is_none_or(|spatial| {
                spatial
                    .cast_ray(tf.translation, Dir3::NEG_Y, half_diag + 0.30, true, &filter)
                    .is_some()
            });
            // Un trozo encajado de lado no tiene nada justo debajo, pero está
            // apoyado. Empujarlo sin fin mantenía despierto a todo su grupo
            // (1.000 trozos): tras tres intentos sin moverse, se deja.
            if !supported && r.nudges < cfg.max_nudges {
                r.nudges += 1;
                r.still_s = 0.0;
                if frozen {
                    unfreeze(&mut commands, e);
                }
                commands
                    .queue_silenced(avian3d::dynamics::solver::islands::WakeBody(e));
                if !sleeping {
                    // Despierto pero encajado: empujón hacia abajo para
                    // que no siga suspendido contra la fachada.
                    commands
                        .entity(e)
                        .insert(LinearVelocity(Vec3::new(vel.x, -1.5, vel.z)));
                }
                still_s.remove(&e);
            } else if !supported && let Some(spatial) = &spatial {
                // Enganchado en el borde de un piso, con el vacío debajo: antes
                // se quedaba flotando para siempre.
                let below = spatial.cast_ray(tf.translation, Dir3::NEG_Y, 100.0, true, &filter).map_or(100.0, |h| h.distance);
                let gap = below - half_diag;
                if gap > HOOKED_GAP_M {
                    if frozen {
                        unfreeze(&mut commands, e);
                    }
                    commands.queue_silenced(avian3d::dynamics::solver::islands::WakeBody(e));
                    commands.entity(e).insert((Unhooked { left_s: unhook_time(gap) }, ColliderDisabled, LinearVelocity(Vec3::NEG_Y * UNHOOK_MS)));
                    r.still_s = 0.0;
                    still_s.remove(&e);
                }
            }
        }
        still_s.retain(|e, _| debris_q.contains(*e));
        rest.retain(|e, _| debris_q.contains(*e));
    }
    // Nodos cuyo retardo venció, agrupados por (parcela, nodo): todas las
    // capas del tramo (LOD0, LOD1 e interior con su losa y muebles) se
    // rompen en el mismo fotograma. Antes cada capa competía por separado
    // en la cola del presupuesto por fotograma y el interior llegaba
    // tarde: losas y muebles flotando donde ya no había fachada.
    struct Group {
        parcel: city_types::ParcelId,
        node: city_types::StructuralNodeId,
        entities: Vec<Entity>,
        /// Cota del centroide más bajo del grupo: prioridad de rotura.
        base_y: f32,
        overdue: f32,
        /// Retardo si lo rompió la explosión: esos van primero.
        blast: Option<f32>,
        debris_exterior: bool,
        debris_interior: bool,
    }
    let mut groups: Vec<Group> = Vec::new();
    for (e, mesh, children, mut col, _) in &mut nodes {
        col.age += dt;
        if col.age < col.delay {
            continue;
        }
        let shown = children.first().is_some_and(|&child| {
            parents
                .iter_ancestors(child)
                .find_map(|a| roots.get(a).ok())
                .is_some_and(|s| s.0.0)
        });
        let overdue = col.age - col.delay;
        match groups
            .iter_mut()
            .find(|g| g.parcel == mesh.parcel && g.node == mesh.node)
        {
            Some(g) => {
                g.entities.push(e);
                g.base_y = g.base_y.min(col.pivot_world[1]);
                g.overdue = g.overdue.max(overdue);
                g.debris_exterior |= shown && mesh.layer == MeshLayer::ExteriorLod0;
                g.debris_interior |= shown && mesh.layer == MeshLayer::Interior;
            }
            None => groups.push(Group {
                parcel: mesh.parcel,
                node: mesh.node,
                entities: vec![e],
                base_y: col.pivot_world[1],
                overdue,
                blast: col.blast.then_some(col.delay),
                debris_exterior: shown && mesh.layer == MeshLayer::ExteriorLod0,
                debris_interior: shown && mesh.layer == MeshLayer::Interior,
            }),
        }
    }
    if groups.is_empty() {
        return;
    }
    // De abajo arriba: la planta baja se fragmenta antes que la cubierta
    // aunque la cola del presupuesto retrase parte de la cascada; a igual
    // cota, el que más lleva esperando. Nada de bloque rígido inclinándose
    // entero: cada paño rompe en su turno por altura.
    groups.sort_by(|a, b| {
        // Antes que nada, lo que rompió la explosión, del más cercano al
        // más lejano: debe verse roto a la vez que la luz.
        let blast = |g: &Group| g.blast.unwrap_or(f32::INFINITY);
        blast(a)
            .total_cmp(&blast(b))
            .then_with(|| a.base_y.total_cmp(&b.base_y))
            .then_with(|| b.overdue.total_cmp(&a.overdue))
    });
    // Presupuesto de la tanda: una cascada grande reparte, no multiplica.
    // Cuenta nodos exteriores visibles, no capas: el interior ya tiene su
    // presupuesto reducido y LOD1 no genera fragmentos.
    let exterior_groups = groups.iter().filter(|g| g.debris_exterior).count().max(1);
    let budget = (DEBRIS_MAX_PER_BATCH / exterior_groups).clamp(24, DEBRIS_MAX_PER_NODE);
    let interior_budget = (budget / 3).clamp(8, 18);
    // Presupuesto por fotograma sin tocar (docs/TIRONES.md): entran los
    // grupos que caben en orden de altura; el resto sigue crujiendo y
    // cayendo (lo anima `city_render`, sin quedarse congelado inclinado).
    // Un grupo sin escombros (LOD1 o capa oculta) cuesta 0: se oculta ya.
    let mut finishing: Vec<Entity> = Vec::new();
    let mut frame_cost = 0usize;
    for g in &groups {
        // Lo que solo ha perdido el apoyo cae entero: es un cuerpo, no
        // decenas. Con el coste de una rotura, medio edificio esperaba en
        // el aire a que le tocase el turno.
        let whole = g.blast.is_none()
            && parcels.as_ref().and_then(|p| p.0.get(&g.parcel)).is_some_and(|p| !p.graph.boxes(g.node).is_empty());
        let cost = if whole { 4 } else { 0 } + if whole { 0 } else { 1 } * ((if g.debris_exterior { budget } else { 0 })
            + (if g.debris_interior { interior_budget } else { 0 }));
        if cost > 0 && !finishing.is_empty() && frame_cost + cost > DEBRIS_MAX_PER_FRAME {
            break;
        }
        frame_cost += cost;
        finishing.extend_from_slice(&g.entities);
    }
    let mut alive = existing.iter().count();
    let split_exterior: std::collections::HashSet<(city_types::ParcelId, city_types::StructuralNodeId)> =
        groups.iter().filter(|g| g.debris_exterior).map(|g| (g.parcel, g.node)).collect();
    let mut falling: std::collections::HashMap<(city_types::ParcelId, city_types::StructuralNodeId), (Entity, Transform)> =
        std::collections::HashMap::new();
    for e in finishing {
        let Ok((_, mesh, children, col, mut tf)) = nodes.get_mut(e) else { continue };
        let (mesh, col) = (*mesh, *col);
        // Restaurar el transform original: la malla queda oculta, no torcida.
        tf.translation = Vec3::from_array(col.base_pos);
        tf.rotation = Quat::from_array(col.base_rot);
        commands.entity(e).remove::<Collapsing>();
        // Sin apoyo pero sin impacto: no se rompe aquí, cae entera.
        if !col.blast && let Some(p) = parcels.as_ref().and_then(|p| p.0.get(&mesh.parcel)) {
            let boxes = p.graph.boxes(mesh.node);
            if !boxes.is_empty() {
                if mesh.layer != MeshLayer::ExteriorLod1 {
                    let root = children
                        .first()
                        .and_then(|&c| parents.iter_ancestors(c).find_map(|a| roots.get(a).ok()))
                        .filter(|s| s.0.0)
                        .map(|s| *s.1);
                    if let Some(root) = root {
                        let body = *falling.entry((mesh.parcel, mesh.node)).or_insert_with(|| {
                            alive += 1;
                            spawn_falling(&mut commands, boxes, &root, mesh.parcel, mesh.node, col.seed)
                        });
                        for &c in children {
                            if let Ok((m, mat, gt, _)) = prims.get(c) {
                                let mut e = commands.spawn((
                                    Mesh3d(m.0.clone()),
                                    Transform::from_matrix((body.1.to_matrix().inverse()) * gt.to_matrix()),
                                    Visibility::default(),
                                    ChildOf(body.0),
                                ));
                                if let Some(mat) = mat {
                                    e.insert(MeshMaterial3d(mat.0.clone()));
                                }
                            }
                        }
                    }
                }
                continue;
            }
        }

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
            .is_some_and(|s| s.0.0);
        if !shown {
            continue;
        }
        let (surfaces, lo, hi) = node_surfaces(
            children,
            &prims,
            meshes.as_deref(),
            materials.as_deref(),
        );
        let boxed = parcels.as_ref().and_then(|p| p.0.get(&mesh.parcel)).map(|p| p.graph.boxes(mesh.node)).filter(|b| !b.is_empty());
        if let Some(boxes) = boxed {
            // Fachada: se rompe con su capa exterior. Suelos y tabiques, que
            // solo existen por dentro, con la interior.
            if interior && split_exterior.contains(&(mesh.parcel, mesh.node)) {
                continue;
            }
            let Some(root) = parents.iter_ancestors(child).find_map(|a| roots.get(a).ok()).map(|r| r.1.compute_transform()) else { continue };
            let panels: Vec<(Transform, Vec3)> = boxes.iter().map(|b| (root * box_transform(b), Vec3::new(b[3], b[4], b[5]))).collect();
            let impact = col.impact.map(|(p, d)| (Vec3::from_array(p), Vec3::from_array(d)));
            alive += shatter_panels(
                &mut commands, &cfg, &mut born, &panels, surfaces, (lo, hi), impact, Vec3::ZERO, alive, col.seed, mesh.parcel, mesh.node, true,
            );
            continue;
        }
        let budget = if interior { (budget / 3).clamp(8, 18) } else { budget };
        let count = |area: f32| fragment_count(area, budget).min(cfg.full_detail_max.saturating_sub(alive).max(8));
        alive += shatter(
            &mut commands, &cfg, &mut born, surfaces, lo, hi, interior, &count, col.seed, mesh.parcel, mesh.node, Vec3::ZERO, true,
        );
    }
}

/// Cuerpo de una pieza que cae, con la forma de sus cajas algo encogidas
/// para que no se quede encajada entre las vecinas que siguen en pie.
fn spawn_falling(
    commands: &mut Commands,
    boxes: &[city_sim::PieceBox],
    root: &GlobalTransform,
    parcel: city_types::ParcelId,
    node: city_types::StructuralNodeId,
    seed: u32,
) -> (Entity, Transform) {
    let n = boxes.len() as f32;
    let center = boxes.iter().map(|b| Vec3::new(b[0], b[1], b[2])).sum::<Vec3>() / n;
    let tf = root.compute_transform() * Transform::from_translation(center);
    let shrink = |s: f32| (s - 0.24).max(s * 0.6);
    // Una cubierta puede traer decenas de celdas: con ocho basta.
    let step = boxes.len().div_ceil(8);
    let shapes: Vec<(Vec3, Quat, Collider)> = boxes
        .iter()
        .step_by(step)
        .map(|b| {
            (
                Vec3::new(b[0], b[1], b[2]) - center,
                Quat::from_rotation_y(b[6]),
                Collider::cuboid(shrink(b[3]), shrink(b[4]), shrink(b[5])),
            )
        })
        .collect();
    let panels = boxes
        .iter()
        .map(|b| {
            let mut t = box_transform(b);
            t.translation -= center;
            (t, Vec3::new(b[3], b[4], b[5]))
        })
        .collect();
    let volume: f32 = boxes.iter().map(|b| b[3] * b[4] * b[5]).sum();
    let mut rng = Rng(seed ^ 0x0fa1_1e4d);
    // Vuelca un poco hacia un lado al azar: nada cae a plomo.
    let spin = Vec3::new(rng.range(-0.5, 0.5), rng.range(-0.15, 0.15), rng.range(-0.5, 0.5));
    let e = commands
        .spawn((
            Name::new("pieza que cae"),
            FallingPiece { parcel, node, seed, age: 0.0, fastest: 0.0, before: Vec3::ZERO, panels, broken: false },
            tf,
            Visibility::default(),
            RigidBody::Dynamic,
            Collider::compound(shapes),
            (Mass((volume * 700.0).clamp(80.0, 6000.0)), SweptCcd::new().with_filter(CcdFilter::NONE)),
            LinearVelocity(Vec3::new(rng.range(-0.2, 0.2), -0.4, rng.range(-0.2, 0.2))),
            AngularVelocity(spin),
            Friction::new(0.8),
        ))
        .id();
    (e, tf)
}

/// Con miles de trozos en movimiento, cada paso de física se subdivide menos:
/// el reparto fino solo se aprecia con pocos cuerpos. Con la calma vuelve al
/// valor normal de Avian (6).
pub fn ease_solver(
    cfg: Res<DebrisConfig>,
    awake: Query<(), (With<RigidBody>, Without<Sleeping>, Or<(With<Debris>, With<FallingPiece>)>, Without<Frozen>)>,
    mut substeps: ResMut<SubstepCount>,
) {
    let n = awake.iter().count();
    let want = if n > cfg.busy_bodies * 2 { 3 } else if n > cfg.busy_bodies { 4 } else { 6 };
    if substeps.0 != want {
        substeps.0 = want;
    }
}

/// Trozo recién roto en una caída (segundos que le quedan de vigilancia).
#[derive(Component)]
pub struct JustBroken(f32);

/// Al romperse una pieza encajada entre otras, la física separaba los trozos
/// a empujones y algunos salían volando hacia el cielo. Lo que cae no sube.
pub fn hold_down(time: Res<Time>, mut commands: Commands, mut q: Query<(Entity, &mut JustBroken, &mut LinearVelocity)>) {
    for (e, mut left, mut v) in &mut q {
        if v.y > 0.8 {
            v.y = 0.8;
        }
        left.0 -= time.delta_secs();
        if left.0 <= 0.0 {
            commands.entity(e).remove::<JustBroken>();
        }
    }
}

/// Altura del suelo de la calle bajo `p`.
fn ground(p: Vec3) -> f32 {
    city_proto::city::ground(p.x, p.z)
}

/// Vigila las piezas que caen y las rompe donde chocan.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn step_falling(
    time: Res<Time>,
    mut commands: Commands,
    cfg: Res<DebrisConfig>,
    mut born: ResMut<Born>,
    meshes: Option<Res<Assets<Mesh>>>,
    materials: Option<Res<Assets<StandardMaterial>>>,
    mut pieces: Query<(Entity, &mut FallingPiece, &Transform, &mut LinearVelocity, &Children)>,
    prims: Query<(&Mesh3d, Option<&MeshMaterial3d<StandardMaterial>>, &GlobalTransform, &Aabb)>,
    existing: Query<(Entity, &Debris, Has<Sleeping>, Has<Frozen>)>,
    mut hits: MessageWriter<city_stream::RubbleHit>,
) {
    let dt = time.delta_secs();
    let mut ready: Vec<(f32, Entity)> = Vec::new();
    for (e, mut f, t, mut v, _) in &mut pieces {
        f.age += dt;
        // Frenazo: iba cayendo y ha perdido velocidad de golpe.
        f.fastest = f.fastest.max(-v.y);
        let hit = f.age > 0.08 && (f.before - v.0).length() > IMPACT_MS + 9.81 * dt;
        let stuck = f.age > 0.7 && v.length() < 0.35;
        if hit || stuck || f.age > 7.0 || t.translation.y < ground(t.translation) - 3.0 {
            f.broken = true;
        }
        if f.broken {
            ready.push((t.translation.y, e));
        } else {
            // Al desencajarse de sus vecinas, alguna salía disparada hacia
            // arriba: una losa que cae no sube.
            if v.y > 0.5 {
                v.y = 0.5;
            }
            f.before = v.0;
        }
    }
    if ready.is_empty() {
        return;
    }
    ready.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut alive = existing.iter().count();
    let mut made = 0usize;
    for (_, e) in ready {
        if made >= DEBRIS_MAX_PER_FRAME {
            break;
        }
        let Ok((_, f, t, _, children)) = pieces.get(e) else { continue };
        let (surfaces, lo, hi) = node_surfaces(children, &prims, meshes.as_deref(), materials.as_deref());
        let on_ground = t.translation.y < ground(t.translation) + 3.0;
        let panels: Vec<(Transform, Vec3)> = f.panels.iter().map(|(p, size)| (*t * *p, *size)).collect();
        let volume: f32 = f.panels.iter().map(|(_, s)| s.x * s.y * s.z).sum();
        hits.write(city_stream::RubbleHit {
            pos: t.translation.to_array(),
            speed: f.fastest,
            mass_kg: volume * cfg.density,
            color: surfaces.first().map_or([0.7, 0.66, 0.6], |s| s.color),
            whole: true,
        });
        // Conserva parte de lo que llevaba; lo demás se pierde en el golpe.
        let n = shatter_panels(
            &mut commands, &cfg, &mut born, &panels, surfaces, (lo, hi), None,
            f.before * Vec3::new(0.7, 0.15, 0.7), alive, f.seed, f.parcel, f.node, on_ground,
        );
        alive += n;
        made += n;
        commands.entity(e).despawn();
    }
}

#[allow(clippy::too_many_arguments)]
fn spawn_mound(commands: &mut Commands, parcel: city_types::ParcelId, lo: Vec3, hi: Vec3, mean: Vec3, center: Vec3, spawned: usize, seed0: u32) {
        // Montículo asentado bajo el nodo: huella del nodo, color medio
        // apagado hacia gris parduzco. Lo hace crecer `city_render`.
        let extent = Vec2::new(
            (hi.x - lo.x).clamp(1.6, 13.0),
            (hi.z - lo.z).clamp(1.6, 13.0),
        );
        let mound_color = mean.lerp(Vec3::new(0.47, 0.41, 0.35), 0.42);
        commands.spawn((
            Name::new("montículo de escombros"),
            RubbleMound {
                parcel,
                extent: extent.to_array(),
                height_m: (0.30 + spawned as f32 * 0.005).clamp(0.34, 0.85),
                color: mound_color.to_array(),
                seed: seed0,
            },
            Transform::from_xyz(center.x, ground(center) + (seed0 % 40) as f32 / 1000.0, center.z),
            Visibility::default(),
        ));
}

/// Colocación de una caja del grafo en coordenadas de la parcela.
fn box_transform(b: &city_sim::PieceBox) -> Transform {
    Transform::from_xyz(b[0], b[1], b[2]).with_rotation(Quat::from_rotation_y(b[6]))
}

/// Punto del triángulo más cercano a `p` (Ericson, «Real-Time Collision
/// Detection», 5.1.5).
fn closest_on_triangle(p: Vec3, [a, b, c]: [Vec3; 3]) -> Vec3 {
    let (ab, ac, ap) = (b - a, c - a, p - a);
    let (d1, d2) = (ab.dot(ap), ac.dot(ap));
    if d1 <= 0.0 && d2 <= 0.0 {
        return a;
    }
    let bp = p - b;
    let (d3, d4) = (ab.dot(bp), ac.dot(bp));
    if d3 >= 0.0 && d4 <= d3 {
        return b;
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        return a + ab * (d1 / (d1 - d3));
    }
    let cp = p - c;
    let (d5, d6) = (ab.dot(cp), ac.dot(cp));
    if d6 >= 0.0 && d5 <= d6 {
        return c;
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        return a + ac * (d2 / (d2 - d6));
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && d4 - d3 >= 0.0 && d5 - d6 >= 0.0 {
        return b + (c - b) * ((d4 - d3) / ((d4 - d3) + (d5 - d6)));
    }
    let k = 1.0 / (va + vb + vc);
    a + ab * (vb * k) + ac * (vc * k)
}

/// Color de la superficie que se ve en `p` mirando desde `out`.
fn color_at(surfaces: &[PrimSurface], p: Vec3, out: Vec3, reach_m: f32) -> Option<[f32; 3]> {
    let mut best: Option<(f32, [f32; 3])> = None;
    for s in surfaces {
        for t in &s.tris {
            if t.normal.dot(out) < 0.3 {
                continue;
            }
            let d = closest_on_triangle(p, t.p).distance_squared(p);
            if best.is_none_or(|b| d < b.0) {
                best = Some((d, s.color));
            }
        }
    }
    best.filter(|b| b.0 < reach_m * reach_m).map(|b| b.1)
}

/// Persianas, cristales y toldos: astillas finas, no bloques de muro.
fn is_trim(c: [f32; 3]) -> bool {
    let (hi, lo) = (c[0].max(c[1]).max(c[2]), c[0].min(c[1]).min(c[2]));
    hi - lo > 0.20 || c[2] > c[0] + 0.06
}

/// Rompe los paneles de una pieza en trozos irregulares que encajan entre sí.
/// Con impacto salen despedidos desde él: más cuanto más cerca, los pequeños
/// más rápido, y un tercio rebota hacia la calle. Devuelve cuántos cuerpos.
#[allow(clippy::too_many_arguments)]
fn shatter_panels(
    commands: &mut Commands,
    cfg: &DebrisConfig,
    born: &mut Born,
    panels: &[(Transform, Vec3)],
    surfaces: Vec<PrimSurface>,
    (lo, hi): (Vec3, Vec3),
    impact: Option<(Vec3, Vec3)>,
    carried: Vec3,
    alive: usize,
    seed0: u32,
    parcel: city_types::ParcelId,
    node: city_types::StructuralNodeId,
    mound: bool,
) -> usize {
    if !lo.x.is_finite() {
        return 0;
    }
    let mut rng = Rng(seed0 ^ 0x51ab_cdef);
    // Con mucho escombro ya en el suelo, menos trozos y más grandes.
    let crowded = alive > cfg.full_detail_max;
    let (mut spawned, mut centroid, mut colors) = (0usize, Vec3::ZERO, Vec3::ZERO);
    for (tf, size) in panels {
        let (turn, dims) = panel_frame(*size);
        let frame = Transform { translation: tf.translation, rotation: tf.rotation * turn, scale: Vec3::ONE };
        let (w, h, thick) = (dims.x, dims.y, dims.z);
        let side = if is_concrete(size.to_array()) { CONCRETE } else { BRICK };
        let hit = impact.map(|(p, _)| frame.compute_affine().inverse().transform_point3(p));
        let near = hit.filter(|l| l.z.abs() < 2.5 && l.x.abs() < w / 2.0 + 1.0 && l.y.abs() < h / 2.0 + 1.0);
        let area = w * h;
        let n = match (near.is_some(), crowded) {
            (true, false) => (area * 2.4).clamp(5.0, 32.0),
            (true, true) => (area * 1.6).clamp(4.0, 20.0),
            (false, false) => (area * 1.2).clamp(1.0, 16.0),
            (false, true) => (area * 0.75).clamp(1.0, 9.0),
        } as usize;
        let at = near.map(|l| l.truncate().clamp(-dims.truncate() / 2.0, dims.truncate() / 2.0));
        // Sin impacto, el golpe contra el suelo también machaca una zona:
        // así salen mezclados trozos grandes y pequeños.
        let crushed = at.unwrap_or_else(|| Vec2::new(rng.range(-0.5, 0.5) * w, rng.range(-0.5, 0.5) * h));
        let seeds = crate::fracture::seeds(w, h, n, Some(crushed), || rng.f32());
        for cell in crate::fracture::voronoi(w, h, &seeds) {
            let pos = frame.transform_point(cell.center.extend(0.0));
            let out = frame.rotation * Vec3::Z;
            // La caja de un suelo recortado sobresale de su contorno real:
            // donde no hay suelo no salen trozos.
            let slab = out.y.abs() > 0.9;
            let reach_m = if slab { 0.3 } else { 0.8 };
            let front = color_at(&surfaces, pos + out * thick / 2.0, out, reach_m);
            let back = color_at(&surfaces, pos - out * thick / 2.0, -out, reach_m);
            if slab && front.or(back).is_none() && !surfaces.is_empty() {
                continue;
            }
            // Hueco de ventana: ahí no hay muro.
            if front.or(back).is_some_and(is_trim) {
                continue;
            }
            let (min, max) = cell.outline.iter().fold((Vec2::MAX, Vec2::MIN), |(a, b), p| (a.min(*p), b.max(*p)));
            let extent = max - min;
            let reach = extent.max_element();
            let shade = 0.86 + 0.22 * rng.f32();
            let tone = |c: [f32; 3]| c.map(|x| (x * shade).min(1.0));
            let (front, back, side) = (tone(front.unwrap_or(side)), tone(back.unwrap_or(side)), tone(side));
            let small = (0.45 / reach.max(0.08)).clamp(0.4, 1.7);
            let mut vel = carried + out * rng.range(-0.5, 0.5) + Vec3::Y * rng.range(-0.8, 0.0);
            let mut speed = carried.length() * 0.25;
            if let Some((from, dir)) = impact {
                let d = pos.distance(from);
                speed = cfg.blast_speed * (-d / 1.9).exp() * small * rng.range(0.7, 1.3);
                let along = if rng.f32() < 0.35 { -dir } else { dir };
                let away = (pos - from).normalize_or(dir);
                vel += (away * 0.6 + along * 0.7 + Vec3::Y * 0.25) * speed;
            }
            let axis = Vec3::new(rng.range(-1.0, 1.0), rng.range(-1.0, 1.0), rng.range(-1.0, 1.0)).normalize_or_zero();
            let spin = axis * (rng.range(0.2, 1.4) + speed * small * 0.8).min(9.0);
            born.0 += 1;
            let seed = born.0.wrapping_mul(0x9e37_79b9) ^ seed0;
            if reach < 0.24 {
                commands.spawn((
                    Crumb { vel: (vel * 1.2).to_array(), spin: spin.to_array(), size: reach * 0.9, color: side, seed, age: 0.0 },
                    Transform::from_translation(pos).with_rotation(frame.rotation),
                    Visibility::default(),
                ));
                continue;
            }
            // Algo encogido: los vecinos nacen sin tocarse.
            let hull: Vec<Vec3> = cell.outline.iter().flat_map(|p| {
                let p = *p * 0.94;
                [p.extend(thick * 0.46), p.extend(-thick * 0.46)]
            }).collect();
            let Some(collider) = Collider::convex_hull(&hull) else { continue };
            centroid += pos;
            colors += Vec3::from_array(front);
            let id = commands.spawn((
                Name::new("debris"),
                Debris { size: [extent.x, extent.y, thick], parcel, node, color: front, seed },
                Shard { outline: cell.outline.iter().map(|p| p.to_array()).collect(), thick, front, back, side, kind: Default::default() },
                Transform::from_translation(pos).with_rotation(frame.rotation),
                Visibility::default(),
                (RigidBody::Dynamic, collider, Mass((cell.area * thick * cfg.density).clamp(3.0, 900.0))),
                LinearVelocity(vel),
                AngularVelocity(spin),
                Friction::new(0.9),
                Restitution::new(0.05),
                LinearDamping(0.04),
                AngularDamping(0.35),
                (SleepThreshold { linear: cfg.sleep_linear, angular: cfg.sleep_angular }, DEBRIS_CCD),
            )).id();
            if impact.is_none() {
                commands.entity(id).insert(JustBroken(1.5));
            }
            spawned += 1;
        }
        // Polvo de ladrillo que salta del punto de impacto.
        if let (Some(at), Some((from, dir))) = (at, impact) {
            for _ in 0..14 {
                let away = Vec3::new(rng.range(-1.0, 1.0), rng.range(-0.2, 1.0), rng.range(-1.0, 1.0));
                born.0 += 1;
                commands.spawn((
                    Crumb {
                        vel: ((away - dir * rng.range(0.2, 1.4)) * rng.range(2.0, 7.0)).to_array(),
                        spin: (away * 9.0).to_array(),
                        size: rng.range(0.04, 0.13),
                        color: side,
                        seed: born.0.wrapping_mul(0x9e37_79b9),
                        age: 0.0,
                    },
                    Transform::from_translation(frame.transform_point(at.extend(0.0)).lerp(from, 0.4)),
                    Visibility::default(),
                ));
            }
        }
    }
    let trim: Vec<PrimSurface> = surfaces.into_iter().filter(|s| is_trim(s.color)).collect();
    if !trim.is_empty() {
        let count = |area: f32| ((area * 1.2) as usize).clamp(2, if crowded { 4 } else { 9 });
        spawned += shatter(commands, cfg, born, trim, lo, hi, false, &count, seed0 ^ 0x77, parcel, node, carried, false);
    }
    if mound && spawned > 0 && centroid != Vec3::ZERO {
        let n = spawned as f32;
        spawn_mound(commands, parcel, lo, hi, colors / n, centroid / n, spawned, seed0);
    }
    spawned
}

/// Imagen de un trozo retirado: encoge y se hunde. No tiene física.
#[derive(Component, Debug)]
pub struct Shrinking {
    left_s: f32,
    scale: Vec3,
    vel: Vec3,
    /// En el aire sigue cayendo; en la pila solo se hunde.
    falls: bool,
}

/// Lo que tarda en desaparecer un trozo retirado (s).
const SHRINK_S: f32 = 0.8;

/// Tope total de trozos. Salen primero los que están en reposo y fuera de
/// cámara, y entre ellos los más pequeños y viejos. Si no basta, los más
/// viejos de los que se mueven.
#[allow(clippy::type_complexity)]
pub fn trim_debris(
    mut commands: Commands,
    cfg: Res<DebrisConfig>,
    debris: Query<(Entity, Ref<Debris>, &GlobalTransform, &Transform, Option<&LinearVelocity>, Has<Sleeping>, Has<Frozen>, Option<&Children>)>,
    looks: Query<(&Mesh3d, &MeshMaterial3d<StandardMaterial>, Option<&ChildOf>, &Transform)>,
    cameras: Query<&GlobalTransform, With<Camera3d>>,
) {
    let excess = debris.iter().count().saturating_sub(cfg.max_total);
    if excess == 0 {
        return;
    }
    let seen = |p: Vec3| {
        cameras.iter().any(|c| {
            let d = p - c.translation();
            d.length() < 3.0 || c.forward().dot(d.normalize_or_zero()) > 0.5
        })
    };
    let mut order: Vec<(bool, bool, u32, u32, Entity)> = debris
        .iter()
        .map(|(e, d, _, t, _, asleep, frozen, _)| {
            let moving = !asleep && !frozen;
            // Por escalones de tamaño (cm³): dentro de cada uno manda la edad.
            let size = if moving { 0 } else { ((d.size.iter().product::<f32>() * 1.0e6) as u32).max(1).ilog2() };
            (moving, seen(t.translation), size, d.added().get(), e)
        })
        .collect();
    order.sort_unstable();
    for (moving, _, _, _, e) in order.into_iter().take(excess) {
        let Ok((_, _, _, t, v, _, _, children)) = debris.get(e) else { continue };
        let vel = if moving { v.map_or(Vec3::ZERO, |v| v.0) } else { Vec3::NEG_Y * 0.25 };
        for part in std::iter::once(e).chain(children.into_iter().flatten().copied()) {
            let Ok((mesh, mat, _, local)) = looks.get(part) else { continue };
            let tf = if part == e { *t } else { *t * *local };
            commands.spawn((
                Name::new("trozo que se retira"),
                Shrinking { left_s: SHRINK_S, scale: tf.scale, vel, falls: moving },
                Mesh3d(mesh.0.clone()),
                MeshMaterial3d(mat.0.clone()),
                tf,
                Visibility::default(),
            ));
        }
        commands.entity(e).despawn();
    }
}

pub fn shrink_retired(time: Res<Time>, mut commands: Commands, mut q: Query<(Entity, &mut Shrinking, &mut Transform)>) {
    let dt = time.delta_secs();
    for (e, mut s, mut t) in &mut q {
        s.left_s -= dt;
        if s.left_s <= 0.0 {
            commands.entity(e).despawn();
            continue;
        }
        if s.falls {
            s.vel.y -= 9.81 * dt;
        }
        t.translation += s.vel * dt;
        t.scale = s.scale * (s.left_s / SHRINK_S);
    }
}

/// Rompe unas superficies en trozos y deja su montículo. Devuelve cuántos.
#[allow(clippy::too_many_arguments)]
fn shatter(
    commands: &mut Commands,
    cfg: &DebrisConfig,
    born: &mut Born,
    surfaces: Vec<PrimSurface>,
    lo: Vec3,
    hi: Vec3,
    interior: bool,
    count: &dyn Fn(f32) -> usize,
    seed0: u32,
    parcel: city_types::ParcelId,
    node: city_types::StructuralNodeId,
    carried: Vec3,
    mound: bool,
) -> usize {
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
            return 0;
        }
        let count = count(total_area);
        let mut rng = Rng(seed0 ^ 0x51ab_cdef);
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
                // Centro fuera de la superficie: nacer hundido en el paño
                // vecino intacto (balcón, losa) lo dejaba encajado y
                // dormido contra la fachada, suspendido a media altura.
                let mut pos = point + normal * (thick * 0.55);
                // Que ningún fragmento nazca hundido en el suelo.
                pos.y = pos.y.max(ground(pos) + 0.32 * sx.max(sy) + 0.03);
                centroid += pos;
                color_sum += Vec3::from_array(surface.color);
                // Empujón inicial hacia fuera y ya cayendo: nada de
                // velocidad hacia arriba, que dejaba fragmentos
                // flotando un instante sobre la brecha. En forjados
                // (normal vertical) casi solo cae.
                let outward = if normal.y.abs() > 0.7 { 0.25 } else { 1.0 };
                let vel = normal * rng.range(0.3, 1.6) * outward
                    + tangent * rng.range(-0.4, 0.4)
                    + Vec3::Y * rng.range(-1.2, -0.2);
                let ang_axis = Vec3::new(
                    rng.range(-1.0, 1.0),
                    rng.range(-1.0, 1.0),
                    rng.range(-1.0, 1.0),
                )
                .normalize_or_zero();
                born.0 += 1;
                let seed = born.0.wrapping_mul(0x9e37_79b9) ^ seed0;
                let volume = sx * sy * thick;
                commands.spawn((
                    Name::new("debris"),
                    Debris {
                        size: [sx, sy, thick],
                        parcel,
                        node,
                        color: frag_color,
                        seed,
                    },
                    Transform::from_translation(pos).with_rotation(rot),
                    Visibility::default(),
                    RigidBody::Dynamic,
                    Collider::cuboid(sx * 0.92, sy * 0.92, thick * 0.92),
                    LinearVelocity(vel + carried),
                    AngularVelocity(ang_axis * rng.range(0.4, 2.6)),
                    Friction::new(0.95),
                    Restitution::new(0.04),
                    LinearDamping(0.04),
                    AngularDamping(0.35),
                    Mass((volume * 900.0).clamp(2.0, 220.0)),
                    (SleepThreshold { linear: cfg.sleep_linear, angular: cfg.sleep_angular }, DEBRIS_CCD),
                ));
                spawned += 1;
            }
        }
        if spawned == 0 || !mound {
            return spawned;
        }
        spawn_mound(commands, parcel, lo, hi, color_sum / spawned as f32, centroid / spawned as f32, spawned, seed0);
        spawned
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn delay_grows_with_height_and_is_capped() {
        // Cota base: planta baja (base 0) casi inmediata; cada planta
        // (~3 m de base) rompe ~0,17 s después que la de abajo.
        let ground = collapse_delay_s(0.0, 7);
        let first = collapse_delay_s(3.0, 7);
        let roof = collapse_delay_s(15.0, 7);
        assert!(ground < 0.11, "planta baja casi inmediata: {ground}");
        assert!(first > ground + 0.12, "planta 1 después: {first}");
        assert!(roof > ground + 0.6, "la cubierta llega después: {roof}");
        assert!(collapse_delay_s(60.0, 7) < 1.1, "techo de retardo");
        // Misma semilla y misma base = mismo retardo en todas las capas
        // del nodo (fachada, losa y muebles rompen a la vez).
        assert_eq!(collapse_delay_s(3.0, 42), collapse_delay_s(3.0, 42));
    }

    #[test]
    fn fragment_count_scales_and_caps() {
        assert_eq!(fragment_count(3.0, DEBRIS_MAX_PER_NODE), 8);
        assert_eq!(fragment_count(40.0, DEBRIS_MAX_PER_NODE), 89);
        assert_eq!(fragment_count(1200.0, DEBRIS_MAX_PER_NODE), DEBRIS_MAX_PER_NODE);
        assert_eq!(fragment_count(1200.0, 24), 24, "presupuesto de cascada");
    }

    /// Partida mínima con física, suelo y un trozo dormido a 6 m.
    fn sleeping_piece(size: [f32; 3]) -> (App, Entity) {
        let mut app = App::new();
        app.add_plugins((
                MinimalPlugins,
                bevy::asset::AssetPlugin::default(),
                TransformPlugin,
                bevy::mesh::MeshPlugin,
                bevy::image::ImagePlugin::default(),
                bevy::camera::visibility::VisibilityPlugin,
                PhysicsPlugins::default(),
            ))
            .add_plugins((city_stream::CityStreamPlugin, crate::CityPhysicsPlugin))
            .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                std::time::Duration::from_secs_f64(1.0 / 60.0),
            ));
        app.finish();
        app.cleanup();
        app.world_mut()
            .spawn((RigidBody::Static, Collider::half_space(Vec3::Y)));
        let record = city_types::DebrisRecord {
            parcel_id: city_types::ParcelId(1),
            node_id: city_types::StructuralNodeId(1),
            pos: [0.0, 6.0, 0.0],
            rot: [0.0, 0.0, 0.0, 1.0],
            size,
            color: [0.7, 0.6, 0.5],
        };
        let e = spawn_saved_debris(&mut app.world_mut().commands(), &record);
        app.world_mut().flush();
        (app, e)
    }

    fn height_after(app: &mut App, e: Entity, seconds: usize) -> f32 {
        for _ in 0..60 * seconds {
            app.update();
        }
        app.world().get::<Transform>(e).unwrap().translation.y
    }

    /// Un fragmento restaurado dormido a media caída no se queda
    /// suspendido: el vigilante lo despierta y la gravedad lo asienta.
    #[test]
    fn restored_debris_sleeping_mid_air_falls_to_ground() {
        let (mut app, e) = sleeping_piece([0.4, 0.4, 0.4]);
        let y = height_after(&mut app, e, 6);
        assert!(y < 0.6, "asentado en el suelo, no suspendido: y={y}");
    }

    /// Un trozo enganchado por los extremos, con el vacío debajo, acaba
    /// soltándose y cae al suelo sin atravesarlo.
    #[test]
    fn hooked_debris_over_the_void_lets_go() {
        let (mut app, e) = sleeping_piece([1.4, 0.2, 0.6]);
        for x in [-0.65, 0.65] {
            app.world_mut().spawn((RigidBody::Static, Collider::cuboid(0.2, 0.2, 2.0), Transform::from_xyz(x, 5.8, 0.0)));
        }
        let y = height_after(&mut app, e, 1);
        assert!(y > 5.5, "al principio lo sujetan: y={y}");
        let y = height_after(&mut app, e, 14);
        assert!((0.0..0.8).contains(&y), "en el suelo: y={y}");
        assert!(!app.world().entity(e).contains::<ColliderDisabled>());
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
            DEBRIS_CCD,
        ))
        .id()
}

/// Fragmento recreado pendiente de dormir.
#[derive(Component, Debug)]
pub struct SleepOnRestore;

/// Duerme los fragmentos recreados en cuanto Avian les ha asignado isla.
///
/// Dormir un cuerpo puede partir su isla. Si justo antes se ha quitado una pieza que la tocaba, ese contacto
/// ya no está en el grafo pero sigue apuntado en la isla hasta el paso siguiente, y Avian 0.8 deja su lista
/// rota: el juego se cerraba más tarde con «Next contact has no island». Por eso antes se ponen al día.
pub fn sleep_restored_debris(
    mut commands: Commands,
    q: Query<Entity, (With<SleepOnRestore>, With<avian3d::dynamics::solver::islands::BodyIslandNode>)>,
) {
    if !q.is_empty() {
        commands.queue(avian3d::dynamics::solver::FlushContactStatusChangeQueue);
    }
    for e in &q {
        commands.queue_silenced(avian3d::dynamics::solver::islands::SleepBody(e));
        commands.entity(e).remove::<SleepOnRestore>();
    }
}

#[cfg(test)]
mod trim_tests {
    use super::*;

    #[test]
    fn over_the_cap_small_resting_pieces_shrink_away() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(DebrisConfig { max_total: 2, ..default() })
            .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(std::time::Duration::from_millis(100)))
            .add_systems(Update, (trim_debris, shrink_retired).chain());
        let mut piece = |side: f32, still: bool| {
            let d = Debris { size: [side; 3], parcel: city_types::ParcelId(1), node: city_types::StructuralNodeId(1), color: [0.5; 3], seed: 3 };
            let mut e = app.world_mut().spawn((d, Transform::default(), Mesh3d(default()), MeshMaterial3d::<StandardMaterial>(default())));
            if still {
                e.insert(Frozen);
            }
            e.id()
        };
        let (big, small, moving) = (piece(0.9, true), piece(0.2, true), piece(0.1, false));
        app.update();
        let w = app.world_mut();
        assert!(w.get_entity(small).is_err(), "sale el pequeño que está quieto");
        assert!(w.get_entity(big).is_ok() && w.get_entity(moving).is_ok());
        app.update();
        let w = app.world_mut();
        let t = *w.query_filtered::<&Transform, With<Shrinking>>().single(w).expect("se ve encoger");
        assert!(t.scale.x < 1.0 && t.translation.y < 0.0);
        for _ in 0..10 {
            app.update();
        }
        let w = app.world_mut();
        assert_eq!(w.query::<&Shrinking>().iter(w).count(), 0);
    }

    /// Un trozo recolocado se duerme justo cuando desaparece otro que lo tocaba: al volver a una casa rota.
    #[test]
    fn restoring_debris_while_its_neighbours_vanish_does_not_break_the_islands() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, TransformPlugin, bevy::asset::AssetPlugin::default(), bevy::mesh::MeshPlugin, avian3d::prelude::PhysicsPlugins::default()))
            .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(std::time::Duration::from_secs_f64(1.0 / 64.0)));
        app.finish();
        app.world_mut().spawn(crate::ground());
        let row: Vec<Entity> = (0..9).map(|i| app.world_mut().spawn((RigidBody::Dynamic, Collider::cuboid(1.0, 1.0, 1.0), Transform::from_xyz(i as f32 * 0.995, 0.5, 0.0))).id()).collect();
        for _ in 0..12 {
            app.update();
        }
        // Uno se ha ido hace un paso, y la isla está por partir; el otro se va ahora mismo.
        app.world_mut().entity_mut(row[8]).despawn();
        app.update();
        app.world_mut().entity_mut(row[3]).despawn();
        app.world_mut().entity_mut(row[0]).insert(SleepOnRestore);
        app.world_mut().run_system_cached(sleep_restored_debris).unwrap();
        app.world_mut().flush();
        for e in [2, 4, 1, 0, 5, 6, 7] {
            app.world_mut().entity_mut(row[e]).despawn();
            app.update();
        }
    }
}
