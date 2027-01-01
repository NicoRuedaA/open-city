//! Integración con Avian3D 0.8.0 (documento 02 §4).

mod body_size;
pub mod character;
pub mod debris;
pub mod fracture;
mod still;

pub use body_size::physics_plugins;
pub use car_driving::{tuning, vehicle};

use avian3d::prelude::*;
use bevy::prelude::*;
use city_proto::relief::Relief;
use city_proto::rooms::Room;
use city_proto::territory::Territory;
use city_proto::bridge::Span;
use city_proto::underpass::{carve, Part, Solid, Tunnel};
use city_stream::{door_open, CollapseFxSet, DoorHolds, LoadedParcels, PortalPart, PortalPartKind, StructActive, StructCollider, StructSyncSet};

/// Desactiva en Avian3D el colisionador de los nodos `Collapsed` (documento 03 §5.3).
pub struct CityPhysicsPlugin;

impl Plugin for CityPhysicsPlugin {
    fn build(&self, app: &mut App) {
        let cfg = debris::DebrisConfig::default();
        app.init_resource::<debris::Born>().insert_resource(cfg).insert_resource(TimeToSleep(cfg.sleep_after_s));
        app.add_systems(bevy::app::FixedLast, debris::hold_down);
        app.add_systems(FixedUpdate, lift_sunk.run_if(any_with_component::<Hills>));
        app.add_systems(Update, (debris::shrink_retired, debris::finish_unhooking));
        app.add_systems(PreUpdate, debris::ease_solver.run_if(resource_exists::<SubstepCount>));
        app.add_systems(
            PostUpdate,
            (
                apply_struct_collider_state,
                apply_door_state,
                // Marcar el crujido antes de que render decida visibilidad
                // (CollapseFxSet), y romper en escombros al vencer el retardo.
                (debris::mark_collapsing, debris::step_collapsing, debris::step_falling, debris::trim_debris).chain().in_set(CollapseFxSet),
                debris::sleep_restored_debris,
            )
                .after(StructSyncSet)
                // Los trozos nacen ya colocados en su sitio este fotograma.
                .before(TransformSystems::Propagate),
        );
    }

    fn finish(&self, app: &mut App) {
        still::replace_collider_propagation(app);
    }
}

pub fn apply_struct_collider_state(
    mut commands: Commands,
    q: Query<(Entity, &StructActive, Has<ColliderDisabled>), (With<StructCollider>, Changed<StructActive>)>,
) {
    for (e, active, disabled) in &q {
        match (active.0, disabled) {
            (false, false) => {
                commands.entity(e).insert(ColliderDisabled);
            }
            (true, true) => {
                commands.entity(e).remove::<ColliderDisabled>();
            }
            _ => {}
        }
    }
}

/// Suelo a cota 0: una losa maciza de 60 m de grueso, que nada atraviesa.
///
/// No es un plano infinito (`Collider::half_space`) a propósito: su caja sin
/// límites estropeaba el índice de colisionadores fijos y, en un derrumbe,
/// buscar qué toca a qué costaba ocho veces más (1,1 ms por paso en vez de 0,14).
pub fn ground() -> impl Bundle {
    slab("ground", PLAIN, 0.0)
}

/// Llanura de una ciudad pequeña: 2 km a cada lado del origen.
const PLAIN: [f32; 4] = [-2000.0, -2000.0, 2000.0, 2000.0];

/// Losa de 60 m de grueso con la cara de arriba a cota `top`.
fn slab(name: &'static str, [x0, z0, x1, z1]: [f32; 4], top: f32) -> impl Bundle + use<> {
    (Name::new(name), RigidBody::Static, Collider::cuboid(x1 - x0, 60.0, z1 - z0), Transform::from_xyz((x0 + x1) / 2.0, top - 30.0, (z0 + z1) / 2.0))
}

/// Fondo de la losa de [`ground`].
const GROUND_BOTTOM_M: f32 = -60.0;

/// El suelo de una ciudad, con sus cuestas, si las tiene, sus pasos inferiores, sus casas en las que
/// se entra y sus huecos (contorno y altura del fondo).
/// `plain`: hasta dónde llega la llanura que la rodea ([`city_proto::city::City::plain`]).
/// Sin cuestas: cuatro losas alrededor de los huecos y, en medio, un prisma por trozo.
pub fn spawn_ground(commands: &mut Commands, plain: [f32; 4], relief: Option<&Relief>, tunnels: &[Tunnel], rooms: &[Room], hollows: &[(Vec<Vec2>, f32)]) {
    spawn_ground_within(commands, plain, relief, tunnels, rooms, hollows, None);
}

/// Igual. Con un municipio alrededor (`outskirts`), que puede tener sus propios túneles, la losa del fondo va por debajo de todo él.
pub fn spawn_ground_within(commands: &mut Commands, plain: [f32; 4], relief: Option<&Relief>, tunnels: &[Tunnel], rooms: &[Room], hollows: &[(Vec<Vec2>, f32)], outskirts: Option<&Territory>) {
    use city_sim::hollow::{bounds, cut, frame, triangles};
    if let Some(relief) = relief {
        let (tunnels, away): (Vec<Tunnel>, Vec<Tunnel>) = tunnels.iter().cloned().partition(|t| outskirts.is_none() || t.plan.axis.first().is_some_and(|p| relief.contains(p[0], p[1])));
        let tunnels = tunnels.as_slice();
        for t in away {
            commands.spawn(underpass(&|x, z| outskirts.map_or(0.0, |o| o.height(x, z)), &t));
        }
        commands.spawn((hills(relief, tunnels, rooms, hollows), Pits(hollows.to_vec())));
        if outskirts.is_some() {
            commands.spawn(deep_bedrock());
        } else {
            commands.spawn(bedrock(plain, relief, tunnels, hollows));
        }
        for pit in pits(relief, hollows) {
            commands.spawn(pit);
        }
        if let Some(rim) = rim(relief, tunnels, rooms, hollows) {
            commands.spawn(rim);
        }
        for tunnel in tunnels {
            commands.spawn(underpass(&|x, z| relief.height(x, z), tunnel));
        }
        return;
    }
    if let Some(o) = outskirts {
        // Todo es municipio: su suelo lo ponen las teselas.
        commands.spawn(deep_bedrock());
        for tunnel in tunnels {
            commands.spawn(underpass(&|x, z| o.height(x, z), tunnel));
        }
        return;
    }
    if hollows.is_empty() {
        commands.spawn(slab("ground", plain, 0.0));
        return;
    }
    let outlines: Vec<Vec<Vec2>> = hollows.iter().map(|h| h.0.clone()).collect();
    let (lo, hi) = bounds(&outlines);
    for (a, c) in frame(lo, hi, plain) {
        let (size, mid) = (c - a, (a + c) / 2.0);
        commands.spawn((Name::new("ground"), RigidBody::Static, Collider::cuboid(size.x, -GROUND_BOTTOM_M, size.y), Transform::from_xyz(mid.x, GROUND_BOTTOM_M / 2.0, mid.y)));
    }
    let mut prism = |p: &[Vec2], top: f32| {
        let points: Vec<Vec3> = p.iter().flat_map(|q| [Vec3::new(q.x, top, q.y), Vec3::new(q.x, GROUND_BOTTOM_M, q.y)]).collect();
        if let Some(hull) = Collider::convex_hull(&points) {
            commands.spawn((Name::new("ground"), RigidBody::Static, hull, Transform::default()));
        }
    };
    for p in cut(&[lo, Vec2::new(hi.x, lo.y), hi, Vec2::new(lo.x, hi.y)], &outlines) {
        prism(&p, 0.0);
    }
    for (outline, floor) in hollows {
        triangles(outline).iter().for_each(|t| prism(t, *floor));
    }
}

/// Suelo con cuestas. Guarda el relieve del que sale y los pasos inferiores que lo abren.
#[derive(Component)]
pub struct Hills(pub Relief, pub Vec<Tunnel>, pub Vec<Room>);

/// El suelo de una ciudad con cuestas: los mismos triángulos que se dibujan ([`Relief`]). Los cuadros
/// que abre la rampa de un paso inferior, una casa en la que se entra o un hueco faltan: van aparte
/// ([`rim`]).
pub fn hills(relief: &Relief, tunnels: &[Tunnel], rooms: &[Room], hollows: &[(Vec<Vec2>, f32)]) -> impl Bundle {
    use avian3d::parry::{math::Vector, shape::{HeightFieldFlags, SharedShape}, utils::Array2, shape::{HeightField, HeightFieldCellStatus}};
    let (w, h) = relief.size();
    // Parry las guarda por columnas: de oeste a este y, dentro de cada una, de norte a sur.
    let heights = (0..w).flat_map(|j| relief.heights.iter().map(move |row| row[j])).collect();
    let [x0, z0, x1, z1] = relief.rect();
    let mut field = HeightField::with_flags(Array2::new(h, w, heights), Vector::new(x1 - x0, 1.0, z1 - z0), HeightFieldFlags::FIX_INTERNAL_EDGES);
    for (i, j, _) in opened(relief, tunnels, rooms, hollows) {
        field.set_cell_status(i, j, HeightFieldCellStatus::CELL_REMOVED);
    }
    let shape = SharedShape::new(field);
    (Name::new("ground"), Hills(relief.clone(), tunnels.to_vec(), rooms.to_vec()), RigidBody::Static, Collider::from(shape), Transform::from_xyz((x0 + x1) / 2.0, 0.0, (z0 + z1) / 2.0))
}

/// Cuadros del relieve que toca algún hueco (fila y columna) y lo que queda de sus dos triángulos.
fn opened(relief: &Relief, tunnels: &[Tunnel], rooms: &[Room], hollows: &[(Vec<Vec2>, f32)]) -> Vec<(usize, usize, Vec<Vec<Vec3>>)> {
    let (w, h) = relief.size();
    let [x0, z0] = relief.at;
    // Los huecos que puede tocar cada cuadro.
    let mut near: std::collections::BTreeMap<(usize, usize), Vec<[[f32; 2]; 4]>> = Default::default();
    for hole in tunnels.iter().flat_map(Tunnel::openings).chain(rooms.iter().map(|r| r.corners)).chain(hollows.iter().flat_map(|h| city_sim::hollow::quads(&h.0))) {
        let reach = |k: usize, n: usize| {
            let all = hole.iter().map(|p| (p[k] - relief.at[k]) / relief.cell);
            let (lo, hi) = all.fold((f32::MAX, 0.0f32), |(lo, hi), v| (lo.min(v), hi.max(v)));
            (lo.max(0.0) as usize)..(hi.ceil() as usize).min(n - 1)
        };
        for i in reach(1, h) {
            for j in reach(0, w) {
                near.entry((i, j)).or_default().push(hole);
            }
        }
    }
    let mut out = Vec::new();
    for ((i, j), holes) in near {
        {
            let corner = |di: usize, dj: usize| Vec3::new(x0 + (j + dj) as f32 * relief.cell, relief.heights[i + di][j + dj], z0 + (i + di) as f32 * relief.cell);
            let (nw, ne, sw, se) = (corner(0, 0), corner(0, 1), corner(1, 0), corner(1, 1));
            let halves = [[nw, sw, ne], [ne, sw, se]];
            let cut = halves.map(|t| carve(&t, &holes, |p| [p.x, p.z], |a, b, t| a.lerp(*b, t)));
            if cut.iter().any(Option::is_some) {
                let left = cut.into_iter().zip(halves).flat_map(|(c, whole)| c.unwrap_or_else(|| vec![whole.to_vec()]))
                    // Entre dos triángulos del mismo hueco puede quedar una astilla.
                    .filter(|piece| {
                        let mid = piece.iter().sum::<Vec3>().xz() / piece.len() as f32;
                        !hollows.iter().any(|h| city_sim::layout::inside(&h.0, mid))
                    })
                    .collect();
                out.push((i, j, left));
            }
        }
    }
    out
}

/// El suelo que queda alrededor de las rampas de los pasos inferiores, de las casas en las que se
/// entra y de los huecos, dentro de los cuadros que le faltan a [`hills`].
pub fn rim(relief: &Relief, tunnels: &[Tunnel], rooms: &[Room], hollows: &[(Vec<Vec2>, f32)]) -> Option<impl Bundle> {
    let (mut points, mut faces) = (Vec::new(), Vec::new());
    for piece in opened(relief, tunnels, rooms, hollows).into_iter().flat_map(|c| c.2) {
        let first = points.len() as u32;
        for k in 1..piece.len() - 1 {
            // Sin las astillas que dejan los recortes.
            if (piece[k] - piece[0]).cross(piece[k + 1] - piece[0]).length_squared() > 1e-8 {
                faces.push([first, first + k as u32, first + k as u32 + 1]);
            }
        }
        points.extend(piece);
    }
    (!faces.is_empty()).then(|| (Name::new("borde de rampa"), RigidBody::Static, Collider::trimesh_with_config(points, faces, TrimeshFlags::FIX_INTERNAL_EDGES)))
}

/// Huecos del suelo (contorno y altura del fondo) de una ciudad con cuestas: dentro, el suelo es su fondo.
#[derive(Component)]
pub struct Pits(pub Vec<(Vec<Vec2>, f32)>);

/// Grueso de las paredes de un hueco (m).
const PIT_WALL_M: f32 = 0.3;

/// Fondo y paredes de los huecos, estas hasta el suelo de alrededor.
pub fn pits(relief: &Relief, hollows: &[(Vec<Vec2>, f32)]) -> Vec<impl Bundle + use<>> {
    use city_sim::hollow::{sides, triangles};
    let mut out = Vec::new();
    let mut solid = |points: Vec<Vec3>| out.extend(Collider::convex_hull(&points).map(|hull| (Name::new("ground"), RigidBody::Static, hull, Transform::default())));
    for (outline, floor) in hollows {
        for t in triangles(outline) {
            solid(t.iter().flat_map(|q| [Vec3::new(q.x, *floor, q.y), Vec3::new(q.x, floor - 2.0, q.y)]).collect());
        }
        // Un trozo por cuadro del relieve: el canto sigue la cuesta.
        for (a, b, outward) in sides(outline) {
            let cuts = relief.crossings(a.into(), b.into());
            for w in cuts.windows(2) {
                let ends = [a.lerp(b, w[0]), a.lerp(b, w[1])];
                solid(ends.iter().flat_map(|p| [Vec2::ZERO, outward * PIT_WALL_M].map(|o| (*p, *p + o))).flat_map(|(p, q)| {
                    // Por fuera no asoma aunque la orilla baje.
                    let top = relief.height(p.x, p.y).min(relief.height(q.x, q.y)) - 0.01;
                    [Vec3::new(q.x, top, q.y), Vec3::new(q.x, floor - 2.0, q.y)]
                }).collect());
            }
        }
    }
    out
}

/// Largo de cada trozo de acera de un paso inferior (m).
const WALKWAY_PIECE_M: f32 = 1.0;

/// Calzada, muros y techo de un paso inferior. La acera va a trozos: contra una pieza de 100 m de largo un
/// rayo es aproximado, y daba en ella hasta 12 cm antes del bordillo.
pub fn underpass(surface: &dyn Fn(f32, f32) -> f32, tunnel: &Tunnel) -> impl Bundle + use<> {
    let parts = tunnel.solids(surface).into_iter().flat_map(|s| if s.part == Part::Walkway { sliced(&s, WALKWAY_PIECE_M) } else { vec![s.corners.map(Vec3::from)] });
    let hulls = parts.filter_map(|c| Some((Vec3::ZERO, Quat::IDENTITY, Collider::convex_hull(&c)?))).collect();
    (Name::new("paso inferior"), RigidBody::Static, Collider::compound(hulls))
}

/// Una pieza cortada a lo largo en trozos de `max_m` como mucho.
fn sliced(s: &Solid, max_m: f32) -> Vec<[Vec3; 8]> {
    let c = s.corners.map(Vec3::from);
    let n = (c[0].distance(c[3]).max(c[1].distance(c[2])) / max_m).ceil().max(1.0) as usize;
    let cut = |k: usize| [(0, 3), (1, 2), (4, 7), (5, 6)].map(|(a, b)| c[a].lerp(c[b], k as f32 / n as f32));
    (0..n).map(|k| {
        let ([a, b, e, f], [d, c, h, g]) = (cut(k), cut(k + 1));
        [a, b, c, d, e, f, g, h]
    }).collect()
}

/// Tablero, rampas, barandillas y pilas de un puente. `bed`: altura de lo que tiene debajo en cada punto.
pub fn bridge(span: &Span, bed: &dyn Fn(f32, f32) -> f32) -> impl Bundle + use<> {
    let parts = span.solids(bed).into_iter().filter(|s| s.part.is_solid());
    let hulls = parts.filter_map(|s| Some((Vec3::ZERO, Quat::IDENTITY, Collider::convex_hull(&s.corners.map(Vec3::from))?))).collect();
    (Name::new("puente"), RigidBody::Static, Collider::compound(hulls))
}

/// Losa bajo el relieve y alrededor: nada cae para siempre.
pub fn bedrock(plain: [f32; 4], relief: &Relief, tunnels: &[Tunnel], hollows: &[(Vec<Vec2>, f32)]) -> impl Bundle {
    let lowest = tunnels.iter().map(Tunnel::lowest).chain(hollows.iter().map(|h| h.1)).fold(relief.range().0, f32::min);
    slab("fondo", plain, lowest - 2.0)
}

/// El municipio de alrededor: su suelo se va poniendo y quitando por teselas ([`tile_ground`]).
#[derive(Resource, Clone)]
pub struct Outskirts(pub std::sync::Arc<Territory>);

/// El suelo de una tesela, con el origen en su esquina: los mismos triángulos que se dibujan.
pub fn tile_ground(relief: &Relief) -> (Collider, Vec3) {
    use avian3d::parry::{math::Vector, shape::{HeightField, HeightFieldFlags, SharedShape}, utils::Array2};
    let (w, h) = relief.size();
    let heights = (0..w).flat_map(|j| relief.heights.iter().map(move |row| row[j])).collect();
    let [x0, z0, x1, z1] = relief.rect();
    let field = HeightField::with_flags(Array2::new(h, w, heights), Vector::new(x1 - x0, 1.0, z1 - z0), HeightFieldFlags::FIX_INTERNAL_EDGES);
    (Collider::from(SharedShape::new(field)), Vec3::new((x1 - x0) / 2.0, 0.0, (z1 - z0) / 2.0))
}

/// Lámina de triángulos; `None` si no queda ninguno que sirva.
pub fn sheet(points: Vec<Vec3>, mut faces: Vec<[u32; 3]>) -> Option<Collider> {
    faces.retain(|f| {
        let [a, b, c] = f.map(|i| points[i as usize]);
        (b - a).cross(c - a).length_squared() > 1e-8
    });
    if faces.is_empty() {
        return None;
    }
    Collider::try_trimesh_with_config(points, faces, TrimeshFlags::FIX_INTERNAL_EDGES).ok()
}

/// Piezas macizas, cada una por sus ocho esquinas, en un solo cuerpo.
pub fn solid_blocks(blocks: &[[Vec3; 8]]) -> Option<Collider> {
    let hulls: Vec<_> = blocks.iter().filter_map(|b| Some((Vec3::ZERO, Quat::IDENTITY, Collider::convex_hull(b)?))).collect();
    (!hulls.is_empty()).then(|| Collider::compound(hulls))
}

/// Losa bajo todo el municipio, por si algo cae donde aún no se ha puesto el suelo.
pub fn deep_bedrock() -> impl Bundle {
    (Name::new("fondo"), RigidBody::Static, Collider::cuboid(40_000.0, 60.0, 40_000.0), Transform::from_xyz(0.0, -90.0, 0.0))
}

/// Más hondo que esto (m) no se queda nada que se apoye en el suelo.
const SUNK_M: f32 = 1.5;

/// El relieve es una lámina sin grosor, no una losa: lo que la atraviese de un golpe muy fuerte
/// vuelve arriba. Dentro de un paso inferior, el suelo es su calzada.
fn lift_sunk(hills: Query<(&Hills, Option<&Pits>)>, outskirts: Option<Res<Outskirts>>, mut bodies: Query<(&RigidBody, &mut Position, &mut LinearVelocity), Without<Sleeping>>, mut tick: Local<u32>) {
    *tick += 1;
    if !tick.is_multiple_of(16) {
        return;
    }
    let hills = hills.single().ok();
    if hills.is_none() && outskirts.is_none() {
        return;
    }
    for (body, mut at, mut v) in &mut bodies {
        if *body != RigidBody::Dynamic {
            continue;
        }
        let Some((Hills(relief, tunnels, rooms), pits)) = hills.filter(|(h, _)| h.0.contains(at.x, at.z)) else {
            let Some(o) = outskirts.as_ref().map(|o| &o.0) else { continue };
            let dip = o.tunnels.iter().find_map(|t| t.dip(at.x, at.z)).filter(|d| d.ceiling.is_none_or(|c| at.y < c));
            let ground = dip.map_or_else(|| o.height(at.x, at.z), |d| d.floor);
            if at.y < ground - SUNK_M {
                at.y = ground + 0.6;
                v.0 = Vec3::ZERO;
            }
            continue;
        };
        let dip = tunnels.iter().find_map(|t| t.dip(at.x, at.z)).filter(|d| d.ceiling.is_none_or(|c| at.y < c));
        let room = || rooms.iter().find(|r| r.contains(at.x, at.z)).map(|r| r.floors[0]);
        let pit = || pits?.0.iter().find(|h| city_sim::layout::inside(&h.0, at.0.xz())).map(|h| h.1);
        let ground = dip.map(|d| d.floor).or_else(room).or_else(pit).unwrap_or_else(|| relief.height(at.x, at.z));
        if at.y < ground - SUNK_M {
            at.y = ground + 0.6;
            v.0 = Vec3::ZERO;
        }
    }
}

/// Componentes de la raíz de `collision.glb`: cuerpo estático y una envolvente convexa por malla
/// (las piezas ya son convexas: documento 04 §3).
pub fn collision_layer_components() -> impl Bundle {
    (RigidBody::Static, ColliderConstructorHierarchy::new(ColliderConstructor::ConvexHullFromMesh))
}

/// Ángulo de apertura de la hoja (rad). Valor provisional de presentación.
pub const DOOR_OPEN_ANGLE: f32 = std::f32::consts::FRAC_PI_2;

/// Puerta: la hoja gira sobre su pivote (bisagra) y el colisionador `portal_<uid>_col` se desactiva
/// cuando `is_open` (documento 04 §5, `DoorStateChanged`) o mientras un peatón la cruza ([`DoorHolds`]).
pub fn apply_door_state(
    parcels: Res<LoadedParcels>,
    holds: Option<Res<DoorHolds>>,
    mut commands: Commands,
    mut q: Query<(Entity, &PortalPart, Option<&mut Transform>, Has<ColliderDisabled>)>,
) {
    for (e, part, tf, disabled) in &mut q {
        let Some(open) = parcels.0.get(&part.parcel).filter(|p| p.doors.contains_key(&part.uid)).map(|p| door_open(p, holds.as_deref(), part.uid)) else { continue };
        match part.kind {
            PortalPartKind::Leaf => {
                if let Some(mut tf) = tf {
                    let want = Quat::from_rotation_y(if open { DOOR_OPEN_ANGLE } else { 0.0 });
                    if tf.rotation != want {
                        tf.rotation = want;
                    }
                }
            }
            PortalPartKind::Col => match (open, disabled) {
                (true, false) => {
                    commands.entity(e).insert(ColliderDisabled);
                }
                (false, true) => {
                    commands.entity(e).remove::<ColliderDisabled>();
                }
                _ => {}
            },
            PortalPartKind::Frame => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bumpy() -> Relief {
        let h = |i: usize, j: usize| ((i * 7 + j * 3) as f32 * 0.7).sin() * 0.25 + j as f32 * 0.15 - i as f32 * 0.05;
        Relief { at: [-30.0, 12.0], cell: 2.0, heights: (0..76).map(|i| (0..46).map(|j| h(i, j)).collect()).collect() }
    }

    fn physics() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, TransformPlugin, AssetPlugin::default(), bevy::mesh::MeshPlugin, PhysicsPlugins::default()));
        app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(std::time::Duration::from_secs_f64(1.0 / 64.0)));
        app.finish();
        app
    }

    /// Lo que se pisa está donde dice el relieve en cualquier punto, no solo en las esquinas. Se
    /// dibuja con esa misma altura (`city_render::drape`), así que nada flota ni se hunde.
    #[test]
    fn the_hills_you_step_on_are_the_ones_in_the_relief() {
        let relief = bumpy();
        let mut app = physics();
        let e = app.world_mut().spawn(hills(&relief, &[], &[], &[])).id();
        let (tf, collider) = (*app.world().get::<Transform>(e).unwrap(), app.world().get::<Collider>(e).unwrap().clone());
        let [x0, z0, x1, z1] = relief.rect();
        for i in 1..2000 {
            let part = |k: f32| (i as f32 * k).fract() * 0.998 + 0.001;
            let (x, z) = (x0 + (x1 - x0) * part(0.618_034), z0 + (z1 - z0) * part(0.414_214));
            let (d, n) = collider.cast_ray(tf.translation, tf.rotation, Vec3::new(x, 50.0, z), Vec3::NEG_Y, 200.0, true).unwrap_or_else(|| panic!("agujero en ({x}, {z})"));
            assert!((50.0 - d - relief.height(x, z)).abs() < 2e-3, "({x}, {z}): pisa a {} y el relieve dice {}", 50.0 - d, relief.height(x, z));
            assert!(n.y > 0.5, "mira hacia abajo en ({x}, {z})");
        }
    }

    /// En una cuesta las cosas se quedan encima; lo que cae a toda velocidad, también.
    /// El terreno sobra por el sur: una caja que da de esquina a 90 m/s rebota 25 m.
    #[test]
    fn things_stay_on_the_hills() {
        let relief = bumpy();
        let mut app = physics();
        app.add_systems(FixedUpdate, lift_sunk);
        app.world_mut().spawn(hills(&relief, &[], &[], &[]));
        app.world_mut().spawn(bedrock(PLAIN, &relief, &[], &[]));
        let boxes: Vec<Entity> = (0..30)
            .map(|i| {
                let (x, z) = (-20.0 + (i % 6) as f32 * 11.0, 20.0 + (i / 6) as f32 * 9.0);
                let fast = if i % 3 == 0 { -90.0 } else { 0.0 };
                let tf = Transform::from_xyz(x, relief.height(x, z) + 6.0, z).with_rotation(Quat::from_rotation_x(i as f32));
                app.world_mut().spawn((RigidBody::Dynamic, Collider::cuboid(0.6, 0.2, 0.4), Friction::new(0.95), Restitution::new(0.04), LinearVelocity(Vec3::Y * fast), tf)).id()
            })
            .collect();
        for _ in 0..64 * 6 {
            app.update();
        }
        for b in boxes {
            let (p, v) = (app.world().get::<Position>(b).unwrap().0, app.world().get::<LinearVelocity>(b).unwrap().length());
            let above = p.y - relief.height(p.x, p.z);
            assert!((0.05..0.45).contains(&above) && v < 0.2, "a {above} del suelo en {p}, velocidad {v}");
        }
    }

    /// En la planta de una casa no hay terreno, y alrededor sigue donde estaba.
    #[test]
    fn a_room_opens_the_ground_under_it() {
        let relief = bumpy();
        let [x0, z0, x1, z1] = relief.rect();
        let (cx, cz) = ((x0 + x1) / 2.0 + 0.3, (z0 + z1) / 2.0 - 0.7);
        let corners = [[cx - 5.0, cz - 2.0], [cx + 3.0, cz - 5.0], [cx + 5.0, cz + 2.0], [cx - 3.0, cz + 5.0]];
        let room = Room { name: "Prueba".into(), corners, floors: vec![1.0], door: [[cx, cz]; 2], stairs: None };
        let rooms = [room];
        let mut app = physics();
        let pieces = [app.world_mut().spawn(hills(&relief, &[], &rooms, &[])).id(), app.world_mut().spawn(rim(&relief, &[], &rooms, &[]).unwrap()).id()];
        let shapes = pieces.map(|e| (*app.world().get::<Transform>(e).unwrap(), app.world().get::<Collider>(e).unwrap().clone()));
        let mut inside = 0;
        for i in 1..6000 {
            let part = |k: f32| (i as f32 * k).fract() * 0.998 + 0.001;
            // La mitad, por todo el terreno; la otra, alrededor de la casa.
            let (x, z) = if i % 2 == 0 { (x0 + (x1 - x0) * part(0.618_034), z0 + (z1 - z0) * part(0.414_214)) } else { (cx + 16.0 * part(0.618_034) - 8.0, cz + 16.0 * part(0.414_214) - 8.0) };
            let near = |m: f32| [[m, 0.0], [-m, 0.0], [0.0, m], [0.0, -m]].iter().any(|d| rooms[0].contains(x + d[0], z + d[1]) != rooms[0].contains(x, z));
            if near(0.02) {
                continue;
            }
            let hit = shapes.iter().filter_map(|(tf, c)| c.cast_ray(tf.translation, tf.rotation, Vec3::new(x, 50.0, z), Vec3::NEG_Y, 200.0, true)).map(|(d, _)| 50.0 - d).reduce(f32::max);
            if rooms[0].contains(x, z) {
                inside += 1;
                assert_eq!(hit, None, "queda terreno dentro, en ({x}, {z})");
            } else {
                assert!(hit.is_some_and(|y| (y - relief.height(x, z)).abs() < 2e-3), "({x}, {z}): pisa a {hit:?}");
            }
        }
        assert!(inside > 50, "solo {inside} puntos dentro");
    }

    /// Un túnel que baja 6 m, gira y vuelve a salir, en un terreno con una loma encima.
    fn tunnel() -> (Relief, Vec<Tunnel>) {
        let hill = |i: usize, j: usize| {
            let (x, z) = (j as f32 * 2.0 - 40.0, i as f32 * 2.0 - 40.0);
            (1.0 - (x - 75.0).hypot(z - 12.0) / 18.0).max(0.0) * 3.0
        };
        let relief = Relief { at: [-40.0, -40.0], cell: 2.0, heights: (0..90).map(|i| (0..80).map(|j| hill(i, j)).collect()).collect() };
        let plan = city_proto::underpass::Underpass {
            name: "Prueba".into(),
            axis: vec![[0.0, 0.0, 0.0], [30.0, 0.0, -3.0], [60.0, 0.0, -6.0], [80.0, 10.0, -6.0], [80.0, 40.0, -6.0], [80.0, 100.0, 0.0]],
            half_width: 6.0,
            walkway: 1.0,
            barrier: false,
            covered: [2, 4],
            clearance: 5.0,
        };
        (relief, vec![Tunnel::new(plan)])
    }

    /// Por la rampa se baja, por encima del techo se pasea, y alrededor el suelo sigue donde estaba:
    /// ni agujeros junto a los muros ni terreno que tape la boca.
    #[test]
    fn an_underpass_opens_the_ground_only_on_its_ramps() {
        let (relief, tunnels) = tunnel();
        let mut app = physics();
        let pieces = [app.world_mut().spawn(hills(&relief, &tunnels, &[], &[])).id(), app.world_mut().spawn(rim(&relief, &tunnels, &[], &[]).unwrap()).id(), app.world_mut().spawn(underpass(&|x, z| relief.height(x, z), &tunnels[0])).id()];
        let shapes = pieces.map(|e| (*app.world().get::<Transform>(e).unwrap(), app.world().get::<Collider>(e).unwrap().clone()));
        let below = |x: f32, y: f32, z: f32| {
            let hits = shapes.iter().filter_map(|(tf, c)| c.cast_ray(tf.translation, tf.rotation, Vec3::new(x, y, z), Vec3::NEG_Y, 60.0, true));
            hits.map(|(d, _)| y - d).fold(f32::MIN, f32::max)
        };
        let t = &tunnels[0];
        for k in 0..6000 {
            let part = |f: f32| (k as f32 * f).fract();
            let (x, z) = (-30.013 + 140.0 * part(0.618_034), -30.017 + 145.0 * part(0.414_214));
            let near = |m: f32| [[m, 0.0], [-m, 0.0], [0.0, m], [0.0, -m]].iter().any(|d| t.dip(x + d[0], z + d[1]).is_some() != t.dip(x, z).is_some());
            // Los muros y el frente de las bocas tienen su propio alto.
            if near(0.6) || [2, 4].iter().any(|i| (x - t.plan.axis[*i][0]).hypot(z - t.plan.axis[*i][1]) < 7.0) {
                continue;
            }
            let y = below(x, 40.0, z);
            match t.dip(x, z) {
                Some(d) if d.ceiling.is_none() => {
                    assert!((-0.03..0.10).contains(&(y - d.floor)), "rampa en ({x}, {z}): pisa a {y} y su suelo está a {}", d.floor);
                }
                other => {
                    assert!((y - relief.height(x, z)).abs() < 2e-3, "suelo en ({x}, {z}): pisa a {y}");
                    if let Some(d) = other {
                        let y = below(x, d.floor + 2.0, z);
                        assert!((-0.03..0.10).contains(&(y - d.floor)), "túnel en ({x}, {z}): pisa a {y}");
                    }
                }
            }
        }
    }

    /// El bordillo está donde dice la cota, también en un tramo de 117 m y lejos del origen.
    #[test]
    fn the_kerb_of_a_long_underpass_is_where_it_should() {
        let axis = vec![[590.0, 164.0, -5.64], [583.0, 169.54, -6.0], [566.0, 182.98, -6.0], [473.8, 255.9, -6.0], [456.0, 268.5, -6.0]];
        let t = Tunnel::new(city_proto::underpass::Underpass { name: "Largo".into(), axis, half_width: 8.75, walkway: 1.2, barrier: true, covered: [1, 3], clearance: 5.0 });
        let mut app = physics();
        let e = app.world_mut().spawn(underpass(&|_, _| 0.0, &t)).id();
        let shape = app.world().get::<Collider>(e).unwrap();
        let (a, b) = (Vec2::new(566.0, 182.98), Vec2::new(473.8, 255.9));
        let along = (b - a).normalize();
        for k in 0..8000 {
            let (i, cm) = (k / 16, k % 8 * 2 + 1);
            let side = if k % 16 < 8 { 1.0 } else { -1.0 };
            for off in [7.55 - cm as f32 / 100.0, 7.55 + cm as f32 / 100.0] {
                let p = a + along * (3.0 + i as f32 * 0.22) + along.perp() * off * side;
                let floor = t.dip(p.x, p.y).unwrap().floor;
                let (d, _) = shape.cast_ray(Vec3::ZERO, Quat::IDENTITY, Vec3::new(p.x, floor + 1.5, p.y), Vec3::NEG_Y, 60.0, true).unwrap();
                assert!((d - 1.5).abs() < 0.01, "a {off:.2} m del eje pisa a {:+.3} m de su suelo", 1.5 - d);
            }
        }
    }

    /// Lo que está en el túnel se queda en él, lo de encima no se cae dentro, y lo que atraviese la
    /// calzada vuelve a ella y no a la calle de arriba.
    #[test]
    fn each_thing_stays_on_its_own_level() {
        let (relief, tunnels) = tunnel();
        let mut app = physics();
        app.add_systems(FixedUpdate, lift_sunk);
        app.world_mut().spawn(hills(&relief, &tunnels, &[], &[]));
        app.world_mut().spawn(bedrock(PLAIN, &relief, &tunnels, &[]));
        app.world_mut().spawn(rim(&relief, &tunnels, &[], &[]).unwrap());
        app.world_mut().spawn(underpass(&|x, z| relief.height(x, z), &tunnels[0]));
        let mut drop = |x: f32, y: f32, z: f32| app.world_mut().spawn((RigidBody::Dynamic, Collider::cuboid(0.6, 0.3, 0.4), Friction::new(0.95), Transform::from_xyz(x, y, z))).id();
        let cases = [(drop(80.0, -4.0, 25.0), -6.0), (drop(80.0, 2.5, 25.0), relief.height(80.0, 25.0)), (drop(78.0, -8.5, 30.0), -6.0), (drop(70.0, 4.0, 5.0), relief.height(70.0, 5.0)), (drop(30.0, 1.0, 2.0), -3.0), (drop(30.0, -5.5, 2.0), -3.0), (drop(30.0, -4.0, 12.0), 0.0)];
        for _ in 0..64 * 4 {
            app.update();
        }
        for (i, (e, ground)) in cases.iter().enumerate() {
            let p = app.world().get::<Position>(*e).unwrap().0;
            assert!((0.05..0.6).contains(&(p.y - ground)), "caso {i}: acaba en {p} y su suelo está a {ground}");
        }
    }

    /// Los trozos se posan en la cota 0 sin hundirse ni temblar, también lejos
    /// del origen, y el suelo tiene una caja finita.
    #[test]
    fn debris_rests_on_the_ground() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, TransformPlugin, AssetPlugin::default(), bevy::mesh::MeshPlugin, PhysicsPlugins::default()));
        app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(std::time::Duration::from_secs_f64(1.0 / 64.0)));
        app.finish();
        let ground = app.world_mut().spawn(ground()).id();
        let boxes: Vec<Entity> = (0..40)
            .map(|i| {
                let tf = Transform::from_xyz(20.0 * i as f32, 1.0 + i as f32 * 0.4, 13.0 * i as f32).with_rotation(Quat::from_rotation_x(i as f32));
                app.world_mut().spawn((RigidBody::Dynamic, Collider::cuboid(0.6, 0.2, 0.4), Friction::new(0.95), Restitution::new(0.04), debris::DEBRIS_CCD, tf)).id()
            })
            .collect();
        for _ in 0..64 * 8 {
            app.update();
        }
        let aabb = app.world().get::<ColliderAabb>(ground).unwrap();
        assert!(aabb.max.max_element() < 1.0e4 && aabb.max.y.abs() < 0.1, "{aabb:?}");
        for b in boxes {
            let (y, v) = (app.world().get::<Position>(b).unwrap().y, app.world().get::<LinearVelocity>(b).unwrap().length());
            assert!((0.08..0.32).contains(&y) && v < 0.05, "altura {y}, velocidad {v}");
        }
    }

    /// Un río cóncavo entre lomas: dentro se pisa el fondo, fuera el suelo sigue donde estaba hasta el
    /// mismo borde, y nada de lo que hay en el agua vuelve a la calle.
    #[test]
    fn a_river_opens_the_hills_only_inside_its_banks() {
        let relief = bumpy();
        let river = vec![Vec2::new(-20.3, 40.1), Vec2::new(10.7, 44.9), Vec2::new(30.2, 41.0), Vec2::new(33.1, 70.4), Vec2::new(9.6, 60.8), Vec2::new(-18.9, 66.2)];
        let hollows = vec![(river.clone(), -9.0)];
        let mut app = physics();
        app.add_systems(FixedUpdate, lift_sunk);
        app.world_mut().spawn((hills(&relief, &[], &[], &hollows), Pits(hollows.clone())));
        app.world_mut().spawn(bedrock(PLAIN, &relief, &[], &hollows));
        app.world_mut().spawn(rim(&relief, &[], &[], &hollows).unwrap());
        for p in pits(&relief, &hollows) {
            app.world_mut().spawn(p);
        }
        let mut q = app.world_mut().query::<(&Transform, &Collider)>();
        let shapes: Vec<_> = q.iter(app.world()).map(|(t, c)| (*t, c.clone())).collect();
        let to_bank = |p: Vec2| (0..river.len()).map(|i| { let (a, b) = (river[i], river[(i + 1) % river.len()]); p.distance(a + (b - a) * ((p - a).dot(b - a) / (b - a).length_squared()).clamp(0.0, 1.0)) }).fold(f32::MAX, f32::min);
        for k in 0..4000 {
            let part = |f: f32| (k as f32 * f).fract();
            let p = Vec2::new(-28.0 + 80.0 * part(0.618_034), 20.0 + 70.0 * part(0.414_214));
            if to_bank(p) < 0.03 {
                continue;
            }
            let y = shapes.iter().filter_map(|(tf, c)| c.cast_ray(tf.translation, tf.rotation, Vec3::new(p.x, 40.0, p.y), Vec3::NEG_Y, 90.0, true)).map(|(d, _)| 40.0 - d).fold(f32::MIN, f32::max);
            let ground = if city_sim::layout::inside(&river, p) { -9.0 } else { relief.height(p.x, p.y) };
            assert!((y - ground).abs() < 0.012, "en {p} pisa a {y} y el suelo está a {ground}");
        }
        let mut drop = |x: f32, y: f32, z: f32| app.world_mut().spawn((RigidBody::Dynamic, Collider::cuboid(0.6, 0.3, 0.4), Friction::new(0.95), Transform::from_xyz(x, y, z))).id();
        let cases = [(drop(0.0, 2.0, 52.0), -9.0), (drop(28.0, -8.0, 50.0), -9.0), (drop(0.0, 5.0, 30.0), relief.height(0.0, 30.0))];
        for _ in 0..64 * 4 {
            app.update();
        }
        for (e, ground) in cases {
            let p = app.world().get::<Position>(e).unwrap().0;
            assert!((0.05..0.6).contains(&(p.y - ground)), "acaba en {p} y su suelo está a {ground}");
        }
    }
}
