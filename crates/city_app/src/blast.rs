//! Una explosión que afecta a todo (fase 3 de la destrucción).
//!
//! [`Explosion`] lleva posición, radio, daño y fuerza. Este módulo la aplica
//! a objetos y muebles ([`Breakable`]), escombros, coches y personas; los
//! paños de los edificios los trata `apply_explosions` (main.rs) porque su
//! vida se guarda con la partida. La regla es la misma para todos:
//! distancia al punto MÁS CERCANO, caída al cuadrado, y una pared en medio
//! deja pasar solo una parte (`DestructionConfig::cover_factor`).
//!
//! Las balas no explotan: [`BulletHit`] hace un daño pequeño y local.

use crate::dents::{Dent, Dents, BLAST_RADIUS_M};
use crate::driving::{Character, spec_for, steal_car, KnockedDown, VehicleDamage};
use crate::pedestrian::Pedestrian;
use crate::police::{Police, PoliceCar};
use crate::rocketbox::RocketboxPed;
use crate::traffic::{AiCar, Traffic};
use crate::train::TrainCar;
use crate::wanted::{Crime, CrimeKind};
use crate::weapon::{BulletHit, Explosion, ExplosionSet};
use avian3d::dynamics::solver::islands::WakeBody;
use avian3d::prelude::*;
use bevy::prelude::*;
use city_physics::character::{PlayerCharacter, FOLIAGE};
use city_physics::vehicle::{Vehicle, VehicleSpec};
use city_stream::{Districts, OfDistrict};
use city_render::breakable::{unsupported, Breakable, FacadeSlot, Fallen, PropBox, PropKind, RestsOn, Vida};
use city_render::destruction::Puff;
use city_stream::{Debris, ShardKind, StructCollider};

/// El empuje llega algo más lejos que el daño.
const PUSH_REACH: f32 = 1.4;
/// Empuje (m/s) a partir del cual una persona sale despedida.
const FLUNG_MS: f32 = 4.0;
/// Lo que se para un herido de bala (s).
const FLINCH_S: f32 = 0.45;
/// Daño que deja un coche a cero; el resto de vehículos, según su peso.
const CAR_HP: f32 = 700.0;
/// Un autobús aguanta un misil de lleno; con el segundo arde.
const BUS_HP: f32 = 1400.0;
/// Vida que pierde por segundo un coche en llamas (parte de 1).
const BURN_PER_S: f32 = 0.04;
/// Por debajo de esta salud, un coche alcanzado arde hasta explotar.
const BURN_BELOW: f32 = 0.18;
/// Segundos que humea un coche calcinado.
const WRECK_SMOKE_S: f32 = 25.0;
/// Coches calcinados a la vez; al pasarse se retira el más viejo y lejano.
const MAX_WRECKS: usize = 10;

/// Parte del efecto que llega a `d` metros: 1 en el centro, 0 en el borde.
pub fn falloff(d: f32, radius_m: f32) -> f32 {
    (1.0 - d / radius_m).clamp(0.0, 1.0)
}

/// Daño a `d` metros, con caída cuadrática.
pub fn damage_at(damage: f32, d: f32, radius_m: f32, cover: f32) -> f32 {
    let f = falloff(d, radius_m);
    damage * f * f * cover
}

/// Cambio de velocidad (m/s) por la onda. `force` en N·s; con tope para que
/// lo ligero no salga disparado fuera del barrio.
pub fn push_speed(force: f32, d: f32, radius_m: f32, mass_kg: f32, cover: f32, max: f32) -> f32 {
    (force * falloff(d, radius_m * PUSH_REACH) * cover / mass_kg.max(1.0)).min(max)
}

/// Dirección del empuje: hacia fuera y algo hacia arriba.
fn push_dir(from: Vec3, to: Vec3) -> Vec3 {
    let flat = (to - from).with_y(0.0).normalize_or(Vec3::X);
    (flat + Vec3::Y * 0.45).normalize()
}

/// Número estable en [0, 1) a partir de una posición y un índice.
fn noise(p: Vec3, i: u32) -> f32 {
    let mut x = ((p.x * 100.0) as i32 as u32).wrapping_mul(0x85eb_ca6b)
        ^ ((p.z * 100.0) as i32 as u32).wrapping_mul(0x9e37_79b9)
        ^ i.wrapping_mul(0xc2b2_ae35);
    x ^= x >> 15;
    x = x.wrapping_mul(0x2c1b_3c6d);
    x ^= x >> 13;
    (x >> 8) as f32 / (1 << 24) as f32
}

/// Mira si hay una pared entre la explosión y el objetivo.
#[derive(bevy::ecs::system::SystemParam)]
struct Cover<'w, 's> {
    spatial: SpatialQuery<'w, 's>,
    walls: Query<'w, 's, (), With<StructCollider>>,
    bodies: Query<'w, 's, (&'static RigidBody, Option<&'static Breakable>)>,
    cfg: Res<'w, crate::config::DestructionConfig>,
}

impl Cover<'_, '_> {
    fn factor(&self, ex: &Explosion, target: Entity, at: Vec3) -> f32 {
        // Desde un poco antes del impacto: el punto exacto está pegado (o
        // metido) en la superficie que ha tocado el misil.
        let from = ex.pos - ex.dir * 0.3 + Vec3::Y * 0.3;
        let to = at + Vec3::Y * 0.3;
        let d = to - from;
        let Ok(dir) = Dir3::new(d) else { return 1.0 };
        let blocks = |e: Entity| {
            self.walls.contains(e)
                || self.bodies.get(e).is_ok_and(|(b, prop)| {
                    *b == RigidBody::Static && prop.is_none_or(|p| matches!(p.kind, PropKind::Panel | PropKind::Shelter | PropKind::Facade | PropKind::Roof))
                })
        };
        let filter = SpatialQueryFilter::from_excluded_entities([target]);
        match self.spatial.cast_ray_predicate(from, dir, d.length() - 0.25, true, &filter, &blocks) {
            Some(_) => self.cfg.cover_factor,
            None => 1.0,
        }
    }
}

/// Coche alcanzado que arde hasta explotar.
#[derive(Component)]
pub struct Burning;

/// Coche calcinado: segundos desde que explotó.
#[derive(Component)]
pub struct Wreck(pub f32);

/// Un coche en marcha se lleva por delante un objeto de la calle.
#[derive(Message)]
pub(crate) struct CarHit {
    target: Entity,
    damage: f32,
    dir: Vec3,
    speed: f32,
}

impl CarHit {
    /// Lo que le hace un coche a `vel` (m/s) a algo de esa clase; `None` si lo aguanta.
    pub(crate) fn by_car(target: Entity, kind: PropKind, vel: Vec3) -> Option<Self> {
        let speed = vel.length();
        kind.ram_ms().filter(|v| speed >= *v)?;
        // Lo que se desplaza aguanta un golpe flojo; lo demás se suelta o se rompe.
        let hp = kind.max_hp();
        let damage = if kind.slides() { hp * speed / 16.0 } else { hp * 2.0 };
        // Los cristales caen y los empuja el coche: no salen a su velocidad.
        let share = if kind == PropKind::Glass { 0.45 } else { 0.9 };
        Some(Self { target, damage, dir: (vel / speed + Vec3::Y * 0.2).normalize(), speed: speed * share })
    }
}

/// Luna que un coche está a punto de tocar: ya no lo frena, y se rompe cuando llega a ella.
#[derive(Component)]
struct GivingWay {
    left_s: f32,
    vel: Vec3,
}

fn give_way(time: Res<Time>, mut panes: Query<(Entity, &mut GivingWay)>, mut out: MessageWriter<CarHit>) {
    for (e, mut g) in &mut panes {
        let was = g.left_s;
        g.left_s -= time.delta_secs();
        if g.left_s <= 0.0 && was > 0.0 && let Some(hit) = CarHit::by_car(e, PropKind::Glass, g.vel) {
            out.write(hit);
        }
    }
}

/// Lo anclado se suelta en el mismo golpe: se mira lo que el coche va a tocar
/// en los próximos pasos y se arranca antes, para que no lo pare como un muro.
/// El coche solo pierde la velocidad que corresponde al peso de lo que aparta.
#[allow(clippy::type_complexity)]
fn ram_props(
    mut commands: Commands,
    spatial: SpatialQuery,
    mut cars: Query<(Entity, &Transform, &mut LinearVelocity, &VehicleSpec), (With<Vehicle>, Without<Wreck>)>,
    props: Query<(&Breakable, &Transform, Option<&RigidBody>), (Without<Fallen>, Without<GivingWay>)>,
    mut out: MessageWriter<CarHit>,
) {
    for (car, t, mut lv, spec) in &mut cars {
        let flat = lv.0.with_y(0.0);
        let speed = flat.length();
        if speed < 2.0 {
            continue;
        }
        let ahead = speed * 0.05 + 0.15;
        // Desde casi el suelo: los bolardos y papeleras quedan por debajo del chasis.
        let (low, high) = (0.12 - spec.rest_y_m, spec.size_m.y / 2.0);
        let shape = Collider::cuboid(spec.size_m.x + 0.1, high - low, spec.size_m.z + 0.1);
        let at = t.translation + t.rotation * Vec3::Y * (low + high) / 2.0 + flat / speed * ahead;
        for e in spatial.shape_intersections(&shape, at, t.rotation, &SpatialQueryFilter::from_excluded_entities([car])) {
            let Ok((b, pane, body)) = props.get(e) else { continue };
            let Some(hit) = CarHit::by_car(e, b.kind, flat).filter(|_| body != Some(&RigidBody::Dynamic)) else { continue };
            if b.kind == PropKind::Glass {
                let way = t.rotation.inverse() * flat / speed;
                let nose = t.translation + flat / speed * (way.x.abs() * spec.size_m.x + way.z.abs() * spec.size_m.z) / 2.0;
                let gap = (b.closest_point(pane, nose) - nose).dot(flat / speed).max(0.0);
                commands.entity(e).insert((ColliderDisabled, GivingWay { left_s: (gap / speed).max(1.0e-3), vel: flat }));
            } else {
                out.write(hit);
            }
            // Un seto se atraviesa: son ramas, no un bloque.
            let share = if b.kind == PropKind::Hedge { 0.08 } else { 0.22 };
            lv.0 *= spec.mass_kg / (spec.mass_kg + b.kind.mass_kg() * share);
        }
    }
}

pub struct BlastPlugin;

impl Plugin for BlastPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<crate::config::DestructionConfig>()
            .add_message::<Explosion>()
            .add_message::<BulletHit>()
            .add_message::<CarHit>()
            .add_message::<Crime>()
            .add_systems(
                Update,
                (
                    (setup_props, setup_people),
                    burn_cars.in_set(ExplosionSet),
                    ((give_way, ram_props, hit_props, drop_unsupported, loosen_facades, drop_loose, break_landed_panels, crush_props, fall_in_water).chain(), hit_bodies, hit_cars, hit_people).after(ExplosionSet),
                    wrecks,
                    settle,
                    thicken_falling,
                )
                    .run_if(crate::hud::not_paused),
            );
    }
}

fn boxes_collider(boxes: &[PropBox]) -> Option<Collider> {
    (!boxes.is_empty()).then(|| {
        Collider::compound(boxes.iter().map(|b| (b.center, b.rot, Collider::cuboid(b.size.x, b.size.y, b.size.z))).collect())
    })
}

fn setup_props(mut commands: Commands, q: Query<(Entity, &Breakable), Added<Breakable>>) {
    for (e, b) in &q {
        // `try_`: un mueble cuyo suelo ya no está se quita en el mismo fotograma en que aparece.
        let mut c = commands.entity(e);
        c.try_insert(Vida::new(b.kind.max_hp()));
        if b.solid && let Some(col) = boxes_collider(&b.boxes) {
            c.try_insert((RigidBody::Static, col));
            if b.kind == PropKind::Hedge {
                c.try_insert(CollisionLayers::new(FOLIAGE, LayerMask::ALL));
            }
        }
    }
}

#[allow(clippy::type_complexity)]
fn setup_people(mut commands: Commands, q: Query<Entity, (Or<(Added<Pedestrian>, Added<RocketboxPed>)>, Without<Vida>)>) {
    for e in &q {
        commands.entity(e).insert(Vida::new(100.0));
    }
}

/// Mobiliario, árboles, estatuas y muebles.
#[allow(clippy::type_complexity)]
fn hit_props(
    mut commands: Commands,
    mut explosions: MessageReader<Explosion>,
    mut bullets: MessageReader<BulletHit>,
    mut rams: MessageReader<CarHit>,
    cover: Cover,
    mut props: Query<(
        Entity,
        &Transform,
        &Breakable,
        &mut Vida,
        Has<Fallen>,
        Option<&RigidBody>,
        Option<&mut LinearVelocity>,
        Option<&mut AngularVelocity>,
    )>,
) {
    // (objeto, daño, dirección, velocidad de empuje)
    let mut hits: Vec<(Entity, f32, Vec3, f32)> = Vec::new();
    {
        for ex in explosions.read() {
            for (e, t, b, ..) in &props {
                if t.translation.distance(ex.pos) > ex.radius_m * PUSH_REACH + b.height_m + 6.0 {
                    continue; // descarte barato antes de mirar las cajas
                }
                let at = b.closest_point(t, ex.pos);
                let d = at.distance(ex.pos);
                if d >= ex.radius_m * PUSH_REACH {
                    continue;
                }
                let c = cover.factor(ex, e, at);
                let speed = push_speed(ex.force, d, ex.radius_m, b.kind.mass_kg(), c, 9.0);
                hits.push((e, damage_at(ex.damage, d, ex.radius_m, c), push_dir(ex.pos, t.translation + Vec3::Y * 0.1), speed));
            }
        }
        for hit in bullets.read() {
            if let Some(e) = hit.target.filter(|e| props.contains(*e)) {
                hits.push((e, hit.damage, push_dir(Vec3::ZERO, hit.dir), 0.0));
            }
        }
    }
    hits.extend(rams.read().map(|r| (r.target, r.damage, r.dir, r.speed)));
    let mut gone: Vec<Entity> = Vec::new();
    for (e, damage, dir, speed) in hits {
        if gone.contains(&e) {
            continue;
        }
        let Ok((_, t, b, mut vida, fallen, body, lv, av)) = props.get_mut(e) else { continue };
        vida.hp -= damage;
        if vida.hp <= 0.0 {
            if b.kind.topples() && !fallen {
                // Se parte por la base y cae entero hacia fuera.
                commands.entity(e).insert(Fallen);
                vida.hp = b.kind.max_hp() * 0.5;
                topple(&mut commands, e, b, dir);
            } else {
                shatter(&mut commands, t, b, dir, speed);
                commands.entity(e).despawn();
                gone.push(e);
            }
            continue;
        }
        if speed < 0.8 {
            continue;
        }
        let kind = b.kind;
        let vel = dir * speed;
        let spin = Vec3::Y.cross(dir) * speed * 0.35;
        if let (Some(RigidBody::Dynamic), Some(mut lv), Some(mut av)) = (body, lv, av) {
            lv.0 += vel;
            av.0 += spin;
            commands.queue_silenced(WakeBody(e));
        } else if kind.slides() && let Some(col) = boxes_collider(&b.boxes) {
            commands.entity(e).insert((
                RigidBody::Dynamic,
                col,
                Mass(kind.mass_kg()),
                Friction::new(0.8),
                LinearVelocity(vel),
                AngularVelocity(spin),
                city_physics::debris::DEBRIS_CCD,
            ));
        }
    }
}

/// ¿Está entero su distrito? En uno que se está montando o quitando falta la mitad de las cosas sin que
/// nadie las haya roto.
fn in_place(districts: &Option<Res<Districts>>, own: Option<&OfDistrict>) -> bool {
    own.is_none_or(|o| districts.as_ref().is_none_or(|d| d.is_awake(o.0)))
}

/// Lo que ha perdido el apoyo cae, y en los fotogramas siguientes lo que se
/// apoyaba en ello. Solo trabaja cuando algo se ha roto o tumbado.
#[allow(clippy::type_complexity)]
fn drop_unsupported(
    mut commands: Commands,
    mut gone: RemovedComponents<Breakable>,
    tumbled: Query<(), Added<Fallen>>,
    standing: Query<(), (With<Breakable>, Without<Fallen>)>,
    q: Query<(Entity, &RestsOn, &Breakable, Option<&OfDistrict>), Without<Fallen>>,
    districts: Option<Res<Districts>>,
) {
    if gone.read().count() == 0 && tumbled.is_empty() {
        return;
    }
    for (e, rests, b, _) in q.iter().filter(|p| in_place(&districts, p.3)) {
        if !rests.holds(|s| standing.contains(s)) {
            commands.entity(e).insert(Fallen);
            // Cada bloque se vence hacia un lado distinto.
            let turn = noise(Vec3::splat(e.index_u32() as f32), 3) * std::f32::consts::TAU;
            topple(&mut commands, e, b, Vec3::new(turn.cos(), 0.0, turn.sin()));
            if matches!(b.kind, PropKind::Facade | PropKind::Roof) {
                commands.entity(e).insert(FallingPanel(0.0));
            }
        }
    }
}

/// Paño sin apoyo: segundos que aguanta antes de soltarse.
#[derive(Component)]
struct Loose(f32);

/// Paño de fachada en el aire y segundos que lleva cayendo.
#[derive(Component)]
struct FallingPanel(f32);

/// Un muro con un hueco se sostiene como un arco; si el hueco es ancho, lo de
/// encima se suelta planta a planta, de abajo arriba.
#[allow(clippy::type_complexity)]
fn loosen_facades(
    mut commands: Commands,
    mut gone: RemovedComponents<FacadeSlot>,
    tumbled: Query<&FacadeSlot, Added<Fallen>>,
    slots: Query<(Entity, &FacadeSlot, Has<Loose>, Has<Fallen>, Option<&OfDistrict>)>,
    districts: Option<Res<Districts>>,
) {
    if gone.read().count() == 0 && tumbled.is_empty() {
        return;
    }
    let mut fronts: std::collections::HashMap<u32, Vec<Vec<Option<(Entity, bool)>>>> = Default::default();
    for (e, s, loose, fallen, _) in slots.iter().filter(|s| in_place(&districts, s.4)) {
        let rows = fronts.entry(s.front).or_default();
        let (r, c) = (s.row as usize, s.col as usize);
        rows.resize(rows.len().max(r + 1), Vec::new());
        let row = &mut rows[r];
        row.resize(row.len().max(c + 1), None);
        if !fallen {
            row[c] = Some((e, loose));
        }
    }
    for rows in fronts.values() {
        let standing: Vec<Vec<bool>> = rows.iter().map(|r| r.iter().map(Option::is_some).collect()).collect();
        let lost = unsupported(&standing);
        let first = lost.iter().map(|x| x.0).min().unwrap_or(0);
        for (r, c) in lost {
            if let Some((e, false)) = rows[r][c] {
                let wait = 0.10 + (r - first) as f32 * 0.24 + noise(Vec3::new(c as f32, 0.0, r as f32), 5) * 0.14;
                commands.entity(e).insert(Loose(wait));
            }
        }
    }
}

fn drop_loose(mut commands: Commands, time: Res<Time>, mut q: Query<(Entity, &Transform, &Breakable, &mut Loose), Without<Fallen>>) {
    for (e, t, b, mut wait) in &mut q {
        wait.0 -= time.delta_secs();
        if wait.0 > 0.0 {
            continue;
        }
        commands.entity(e).remove::<Loose>().insert((Fallen, FallingPanel(0.0)));
        // Se despega hacia la calle y cae entero, con sus balcones.
        topple(&mut commands, e, b, t.rotation * facing(b));
        let (puff, tf) = Puff::dust(t.translation + Vec3::Y * 0.2, Vec3::NEG_Y * 0.6, 1.6, b.color);
        commands.spawn((puff, tf, Visibility::default()));
    }
}

/// Hacia dónde mira un paño: la cara ancha de su caja.
fn facing(b: &Breakable) -> Vec3 {
    b.boxes.first().map_or(Vec3::Z, |x| x.rot * Vec3::Z)
}

/// El paño que cae se rompe al llegar abajo o al quedarse parado.
fn break_landed_panels(
    mut commands: Commands,
    time: Res<Time>,
    mut hits: MessageWriter<city_stream::RubbleHit>,
    mut q: Query<(Entity, &Transform, &Breakable, &LinearVelocity, &mut FallingPanel)>,
) {
    for (e, t, b, v, mut fall) in &mut q {
        fall.0 += time.delta_secs();
        let landed = if b.kind == PropKind::Clock {
            // Su origen está en el pie: cuenta lo tumbado que va.
            (t.rotation * Vec3::Y).y < 0.3 || fall.0 > 3.0
        } else {
            t.translation.y < crate::city::ground(t.translation) + 0.9 || (fall.0 > 0.6 && v.0.y > -1.0)
        };
        if landed || fall.0 > 4.0 {
            hits.write(city_stream::RubbleHit {
                pos: t.translation.to_array(),
                speed: v.0.length().max(3.0),
                mass_kg: b.kind.mass_kg(),
                color: b.color,
                whole: true,
            });
            shatter(&mut commands, t, b, v.0 * Vec3::new(0.4, 0.1, 0.4), 1.0);
            commands.entity(e).despawn();
        }
    }
}

/// Toneladas de escombro encima: árboles, farolas, quioscos y mesas ceden
/// según el peso y la velocidad de lo que les cae.
#[allow(clippy::type_complexity)]
fn crush_props(
    mut commands: Commands,
    time: Res<Time>,
    falling: Query<(&Transform, &LinearVelocity, Option<&Mass>), (Or<(With<Debris>, With<city_physics::debris::FallingPiece>, With<FallingPanel>)>, Without<Sleeping>)>,
    mut props: Query<(Entity, &Transform, &Breakable, &mut Vida, Has<Fallen>), Without<FacadeSlot>>,
) {
    let heavy: Vec<(Vec3, Vec3, f32)> =
        falling.iter().filter(|(_, v, _)| v.0.y < -3.0).map(|(t, v, m)| (t.translation, v.0, m.map_or(40.0, |m| m.0).min(2500.0))).collect();
    if heavy.is_empty() {
        return;
    }
    let dt = time.delta_secs();
    for (e, t, b, mut vida, fallen) in &mut props {
        if matches!(b.kind, PropKind::Statue | PropKind::Stone | PropKind::Panel | PropKind::Hedge | PropKind::Facade | PropKind::Roof) {
            continue;
        }
        // Lo que ya ha caído se queda tendido: si no, el tronco desaparecía al instante.
        if fallen {
            continue;
        }
        let (mut load, mut push) = (0.0, Vec3::ZERO);
        for (p, v, mass) in &heavy {
            if (p.xz() - t.translation.xz()).length_squared() > 16.0 || p.y > t.translation.y + b.height_m + 1.0 {
                continue;
            }
            let near = if b.kind == PropKind::Tree {
                (p.xz() - t.translation.xz()).length() < 1.6
            } else {
                b.closest_point(t, *p).distance(*p) < 0.8
            };
            if near {
                load += mass * v.length() * dt;
                push += *v * *mass;
            }
        }
        if load <= 0.0 {
            continue;
        }
        vida.hp -= load * 0.35;
        if vida.hp > 0.0 {
            continue;
        }
        let dir = push.with_y(0.0).normalize_or(Vec3::X);
        if b.kind.topples() {
            commands.entity(e).insert(Fallen);
            vida.hp = b.kind.max_hp() * 0.5;
            topple(&mut commands, e, b, dir);
        } else {
            shatter(&mut commands, t, b, dir, 1.5);
            commands.entity(e).despawn();
        }
    }
}

/// Lo que cruza la superficie del estanque hacia abajo salpica, y quien anda
/// por él deja ondas.
#[allow(clippy::type_complexity)]
fn fall_in_water(
    time: Res<Time>,
    mut step: Local<f32>,
    mut ponds: Local<Option<Vec<(Vec<Vec2>, f32)>>>,
    mut splashes: MessageWriter<city_render::water::Splash>,
    bodies: Query<(&Transform, &LinearVelocity, Option<&Mass>), (With<RigidBody>, Without<Sleeping>)>,
    player: Query<(&Transform, &LinearVelocity), With<city_physics::character::PlayerCharacter>>,
) {
    use city_render::water::{Splash, LEVEL_M};
    let ponds = ponds.get_or_insert_with(|| {
        let city = crate::city::current();
        let pieces = city.zones.iter().flat_map(|z| z.pieces());
        pieces
            .filter_map(|p| match p {
                city_proto::city::Piece::Monument { at, .. } => {
                    let rim = (0..32).map(|i| Vec2::from(*at) + Vec2::from_angle(i as f32 * std::f32::consts::TAU / 32.0) * city_render::plaza::POND_HALF);
                    Some((rim.collect(), city.ground(at[0], at[1]) + LEVEL_M))
                }
                city_proto::city::Piece::Water { corners, y, look, .. } => Some((city_sim::hollow::outline(corners), city.water_level(corners, *y, *look))),
                _ => None,
            })
            .collect()
    });
    // Altura del agua que hay en `p`.
    let level = |p: Vec3| ponds.iter().find(|(rim, y)| (p.y - y).abs() < 2.0 && city_sim::layout::inside(rim, p.xz())).map(|w| w.1);
    let dt = time.delta_secs();
    for (t, v, mass) in &bodies {
        let p = t.translation;
        if v.0.y < -1.2 && let Some(y) = level(p) && p.y - 0.2 <= y && p.y - 0.2 - v.0.y * dt > y {
            let mass = mass.map_or(20.0, |m| m.0);
            splashes.write(Splash { pos: p.with_y(y), strength: (0.25 + (mass * -v.0.y / 2500.0).sqrt()).min(1.2) });
        }
    }
    *step -= dt;
    if let Ok((t, v)) = player.single()
        && *step <= 0.0
        && v.0.xz().length() > 0.6
        && let Some(y) = level(t.translation)
        && t.translation.y < y + 1.0
    {
        *step = 0.34;
        splashes.write(Splash { pos: t.translation.with_y(y), strength: 0.22 });
    }
}

/// Da grueso a las piezas de edificio que caen.
fn thicken_falling(
    mut commands: Commands,
    fx: Res<city_render::destruction::FxAssets>,
    meshes: Option<ResMut<Assets<Mesh>>>,
    q: Query<(Entity, &city_physics::debris::FallingPiece), Added<city_physics::debris::FallingPiece>>,
) {
    let Some(mut meshes) = meshes else { return };
    for (e, f) in &q {
        // Solo los suelos: las fachadas ya traen su grueso.
        let slabs: Vec<_> = f.panels.iter().copied().filter(|(_, s)| city_stream::is_concrete(s.to_array())).collect();
        if slabs.is_empty() {
            continue;
        }
        let mesh = meshes.add(city_render::destruction::slab_mesh(&slabs));
        commands.spawn((Mesh3d(mesh), MeshMaterial3d(fx.chunk_material.clone()), Transform::default(), ChildOf(e)));
    }
}

fn topple(commands: &mut Commands, e: Entity, b: &Breakable, dir: Vec3) {
    let flat = dir.with_y(0.0).normalize_or(Vec3::X);
    // La estatua conserva sus cajas; árboles y farolas caen como un poste
    // tan largo como se ven (de pie solo chocaba la base del tronco).
    let col = if matches!(b.kind, PropKind::Statue | PropKind::Stone | PropKind::Facade | PropKind::Roof | PropKind::Awning) {
        boxes_collider(&b.boxes)
    } else {
        let len = (b.height_m * 0.9).max(1.0);
        let w = match b.kind {
            PropKind::Tree => 0.5,
            PropKind::Parasol => 0.10,
            _ => 0.25,
        };
        Some(Collider::compound(vec![(Vec3::Y * (0.3 + len / 2.0), Quat::IDENTITY, Collider::cuboid(w, len, w))]))
    };
    let Some(col) = col else { return };
    if b.kind == PropKind::Clock {
        // Es de piedra: se hace trozos al dar en el suelo.
        commands.entity(e).insert(FallingPanel(0.0));
    }
    // El paño, algo encogido, sale sin rozar a sus vecinos.
    let panel = matches!(b.kind, PropKind::Facade | PropKind::Roof);
    let col = if panel {
        let small: Vec<PropBox> = b.boxes.iter().map(|x| PropBox { size: x.size * Vec3::new(0.86, 0.86, 1.0), ..*x }).collect();
        boxes_collider(&small).unwrap_or(col)
    } else {
        col
    };
    let omega = match b.kind {
        PropKind::Facade => 0.55,
        PropKind::Roof | PropKind::Awning => 0.2,
        _ => 0.9,
    };
    commands.entity(e).insert((
        RigidBody::Dynamic,
        col,
        Mass(b.kind.mass_kg()),
        Friction::new(0.9),
        AngularDamping(0.4),
        Settling(0.0),
        LinearVelocity(flat * omega * b.height_m * 0.5),
        AngularVelocity(Vec3::Y.cross(flat) * omega),
        city_physics::debris::DEBRIS_CCD,
    ));
}

/// Segundos desde que se tumbó un objeto entero.
#[derive(Component)]
struct Settling(f32);

/// Lo tumbado cae suelto y, ya en el suelo, se frena y se queda quieto: el
/// mástil de una farola seguía girando sobre su banderola. Lo que aún está de
/// pie no se frena: una palmera sujeta un instante caería a cámara lenta.
fn settle(time: Res<Time>, mut commands: Commands, mut q: Query<(Entity, &Transform, &mut Settling)>) {
    for (e, t, mut s) in &mut q {
        s.0 += time.delta_secs();
        if s.0 > 2.2 && t.up().y.abs() < 0.5 {
            commands.entity(e).remove::<Settling>().insert((AngularDamping(4.0), LinearDamping(2.5)));
        }
    }
}

/// Marco de una luna de `size` en perfiles sueltos: centro y medidas de cada uno. Montantes, zócalo,
/// travesaño y dintel, partidos a trozos.
fn frame_bars(size: Vec2, rnd: &mut impl FnMut() -> f32) -> Vec<(Vec2, Vec2)> {
    let mut bars = Vec::new();
    let mut split = |from: Vec2, to: Vec2, wide: f32, piece: f32| {
        let run = to - from;
        let n = (run.length() / piece).round().max(1.0) as usize;
        let mut cuts: Vec<f32> = (0..=n).map(|i| i as f32 / n as f32).collect();
        for c in &mut cuts[1..n] {
            *c += (rnd() - 0.5) * 0.5 / n as f32;
        }
        for c in cuts.windows(2) {
            let (a, b) = (from + run * c[0], from + run * c[1]);
            let along = (b - a).abs();
            bars.push(((a + b) / 2.0, if along.x > along.y { Vec2::new(along.x, wide) } else { Vec2::new(wide, along.y) }));
        }
    };
    let (w, h) = (size.x / 2.0, size.y / 2.0);
    let posts = (size.x / 1.35).round().max(1.0) as usize;
    for i in 0..=posts {
        let x = (-w + 0.04) + (size.x - 0.08) * i as f32 / posts as f32;
        split(Vec2::new(x, -h), Vec2::new(x, h - 0.1), 0.07, 1.3);
    }
    split(Vec2::new(-w, h - 0.05), Vec2::new(w, h - 0.05), 0.10, 1.1);
    if size.y > 2.6 {
        split(Vec2::new(-w, 2.2 - h), Vec2::new(w, 2.2 - h), 0.07, 1.0);
    }
    // Las lunas anchas llevan zócalo; las puertas, solo el rodapié.
    let sill = if size.x > 2.0 { 0.40 } else { 0.16 };
    split(Vec2::new(-w, sill / 2.0 - h), Vec2::new(w, sill / 2.0 - h), sill, 0.9);
    bars
}

/// Color del marco de las lunas.
const FRAME: [f32; 3] = [0.075, 0.078, 0.085];

/// El marco y las esquirlas de una luna rota.
fn shatter_frame(commands: &mut Commands, frame: &Transform, pane: Vec2, dir: Vec3, speed: f32, rnd: &mut impl FnMut() -> f32) {
    for (at, bar) in frame_bars(pane, rnd) {
        let vel = (dir * (0.5 + 0.5 * rnd()) + (Vec3::new(rnd(), rnd(), rnd()) - 0.5) * 0.5) * speed.max(2.0);
        let half = bar / 2.0;
        let deep = 0.09;
        commands.spawn((
            Name::new("debris"),
            Debris { size: bar.extend(deep).to_array(), parcel: city_types::ParcelId(u64::MAX), node: city_types::StructuralNodeId(0), color: FRAME, seed: (rnd() * u32::MAX as f32) as u32 },
            city_stream::Shard {
                outline: vec![[-half.x, -half.y], [half.x, -half.y], [half.x, half.y], [-half.x, half.y]],
                thick: deep,
                front: FRAME,
                back: FRAME,
                side: FRAME,
                kind: ShardKind::Metal,
            },
            Transform::from_translation(frame.transform_point(at.extend(0.04))).with_rotation(frame.rotation),
            Visibility::default(),
            (RigidBody::Dynamic, Collider::cuboid(bar.x * 0.94, bar.y * 0.94, deep * 0.9), Mass((bar.x * bar.y * 22.0).clamp(2.0, 12.0))),
            LinearVelocity(vel),
            AngularVelocity((Vec3::new(rnd(), rnd(), rnd()) - 0.5) * 9.0),
            Friction::new(0.8),
            AngularDamping(0.35),
            city_physics::debris::DEBRIS_CCD,
        ));
    }
    for _ in 0..(pane.x * pane.y * 7.0) as usize {
        let at = (Vec2::new(rnd(), rnd()) - 0.5) * pane * 0.95;
        let vel = (dir * (0.3 + 0.9 * rnd()) + (Vec3::new(rnd(), rnd(), rnd()) - 0.5) * 0.9) * speed.max(2.0);
        let size = 0.018 + 0.035 * rnd() * rnd();
        commands.spawn((
            city_stream::Crumb { vel: vel.to_array(), spin: [rnd() * 14.0, rnd() * 14.0, rnd() * 14.0], size, color: [0.70, 0.84, 0.80], seed: (rnd() * u32::MAX as f32) as u32, age: 0.0 },
            // Ya a su tamaño: el primer fotograma saldrían de un metro.
            Transform::from_translation(frame.transform_point(at.extend(0.0))).with_scale(Vec3::splat(size)),
            Visibility::default(),
        ));
    }
}

/// Trozos en que se rompe un paño de fachada.
const FACADE_SHARDS: usize = 11;

/// Un paño se rompe como un muro: trozos irregulares que encajan entre sí.
fn shatter_facade(commands: &mut Commands, t: &Transform, b: &Breakable, bx: &PropBox, dir: Vec3, speed: f32) {
    let frame = *t * Transform::from_translation(bx.center).with_rotation(bx.rot);
    let mut k = 0;
    let mut rnd = || {
        k += 1;
        noise(t.translation, 100 + k)
    };
    let at = Vec2::new(rnd() - 0.5, rnd() - 0.5) * bx.size.truncate() * 0.6;
    let glass = b.kind == PropKind::Glass;
    // Un paño normal ronda los 9 m²; los pequeños, menos trozos.
    let shards = match b.kind {
        PropKind::Glass => ((bx.size.x * bx.size.y * 3.4) as usize).clamp(14, 26),
        PropKind::Roof => ((bx.size.x * bx.size.y * 0.55) as usize).clamp(4, 20),
        _ => ((bx.size.x * bx.size.y * 1.2) as usize).clamp(4, FACADE_SHARDS),
    };
    let (back, side, kind) = match b.kind {
        PropKind::Glass => (b.color, [0.62, 0.76, 0.78], ShardKind::Glass),
        PropKind::Roof => ([0.40, 0.27, 0.17], [0.55, 0.47, 0.38], ShardKind::Roof),
        _ if b.color == city_render::plaza::MASONRY => ([0.74, 0.70, 0.62], b.color, ShardKind::Masonry),
        _ => ([0.74, 0.70, 0.62], city_stream::BRICK, ShardKind::Wall),
    };
    let seeds = city_physics::fracture::seeds(bx.size.x, bx.size.y, shards, Some(at), &mut rnd);
    let thick = if glass { 0.03 } else { bx.size.z * 0.8 };
    let mass = b.kind.mass_kg() / (bx.size.x * bx.size.y).max(0.1);
    for cell in city_physics::fracture::voronoi(bx.size.x, bx.size.y, &seeds) {
        let (min, max) = cell.outline.iter().fold((Vec2::MAX, Vec2::MIN), |(a, b), p| (a.min(*p), b.max(*p)));
        let size = (max - min).extend(thick);
        let pos = frame.transform_point(cell.center.extend(0.0));
        let small = (0.6 / size.max_element().max(0.1)).clamp(0.4, 1.6);
        let vel = (dir + (Vec3::new(rnd(), rnd(), rnd()) - 0.5) * 0.9) * speed.max(2.6) * small.max(0.7) * (0.6 + 0.8 * rnd());
        let spin = (Vec3::new(rnd(), rnd(), rnd()) - 0.5) * 7.0 * small.max(0.6);
        let hull: Vec<Vec3> = cell.outline.iter().flat_map(|p| [(*p * 0.94).extend(thick * 0.46), (*p * 0.94).extend(-thick * 0.46)]).collect();
        let Some(collider) = Collider::convex_hull(&hull) else { continue };
        let shade = 0.88 + 0.2 * rnd();
        let front = b.color.map(|c| (c * shade).min(1.0));
        commands.spawn((
            Name::new("debris"),
            Debris {
                size: size.to_array(),
                parcel: city_types::ParcelId(u64::MAX),
                node: city_types::StructuralNodeId(0),
                color: front,
                seed: (rnd() * u32::MAX as f32) as u32,
            },
            city_stream::Shard {
                outline: cell.outline.iter().map(|p| p.to_array()).collect(),
                // El choque necesita algo de grueso; la luna no lo enseña.
                thick: if glass { 0.014 } else { thick },
                front,
                back,
                side, kind },
            Transform::from_translation(pos).with_rotation(frame.rotation),
            Visibility::default(),
            (RigidBody::Dynamic, collider, Mass((cell.area * mass).clamp(4.0, 600.0))),
            LinearVelocity(vel),
            AngularVelocity(spin),
            Friction::new(0.9),
            Restitution::new(0.05),
            AngularDamping(0.35),
            city_physics::debris::DEBRIS_CCD,
        ));
    }
    if glass {
        shatter_frame(commands, &frame, bx.size.truncate(), dir, speed, &mut rnd);
    }
    for i in 0..4 {
        let p = frame.transform_point(Vec3::new(rnd() - 0.5, rnd() - 0.5, 0.3) * bx.size);
        let (mut puff, tf) = Puff::dust(p, dir * 1.2 + Vec3::Y * 0.3, 1.5 + rnd(), b.color);
        puff.life = 2.0 + i as f32 * 0.3;
        commands.spawn((puff, tf, Visibility::default()));
    }
}

/// Un seto o la mata de un macetero revientan en hojas y ramitas.
/// Bloque de piedra en cascotes: se parte en capas y cada capa en trozos
/// irregulares, con el canto mordido y tonos distintos.
fn shatter_stone(commands: &mut Commands, t: &Transform, b: &Breakable, bx: &PropBox, dir: Vec3, speed: f32) {
    // El lado más corto, en Z.
    let s = bx.size;
    let (turn, dims) = if s.x <= s.y && s.x <= s.z {
        (Quat::from_rotation_y(std::f32::consts::FRAC_PI_2), Vec3::new(s.z, s.y, s.x))
    } else if s.y <= s.z {
        (Quat::from_rotation_x(std::f32::consts::FRAC_PI_2), Vec3::new(s.x, s.z, s.y))
    } else {
        (Quat::IDENTITY, s)
    };
    let frame = *t * Transform::from_translation(bx.center).with_rotation(bx.rot * turn);
    let mut k = 0;
    let mut rnd = || {
        k += 1;
        noise(t.translation + bx.center, 300 + k)
    };
    let layers = ((dims.z / 0.55).round() as usize).clamp(1, 2);
    let count = ((dims.x * dims.y * 1.6) as usize).clamp(3, 8);
    let thick = dims.z / layers as f32;
    let mass = b.kind.mass_kg() / (dims.x * dims.y * layers as f32).max(0.1);
    for layer in 0..layers {
        let z = (layer as f32 + 0.5) * thick - dims.z / 2.0;
        let seeds = city_physics::fracture::seeds(dims.x, dims.y, count, None, &mut rnd);
        for cell in city_physics::fracture::voronoi(dims.x, dims.y, &seeds) {
            // Cada lado, partido en dos y algo comido hacia dentro.
            let n = cell.outline.len();
            let outline: Vec<Vec2> = (0..n)
                .flat_map(|i| {
                    let (a, c) = (cell.outline[i], cell.outline[(i + 1) % n]);
                    [a * (0.86 + 0.12 * rnd()), a.lerp(c, 0.35 + 0.3 * rnd()) * (0.90 + 0.09 * rnd())]
                })
                .collect();
            let (min, max) = outline.iter().fold((Vec2::MAX, Vec2::MIN), |(a, b), p| (a.min(*p), b.max(*p)));
            let thick = thick * (0.7 + 0.28 * rnd());
            let hull: Vec<Vec3> = outline.iter().flat_map(|p| [(*p * 0.92).extend(thick * 0.45), (*p * 0.92).extend(-thick * 0.45)]).collect();
            let Some(collider) = Collider::convex_hull(&hull) else { continue };
            let mut tone = |k: f32| {
                let shade = k * (0.86 + 0.24 * rnd());
                b.color.map(|c| (c * shade).min(1.0))
            };
            let (front, back, side) = (tone(1.0), tone(0.92), tone(1.08));
            let vel = (dir + (Vec3::new(rnd(), rnd(), rnd()) - 0.5) * 0.9) * speed.max(1.5) * (0.5 + 0.7 * rnd());
            commands.spawn((
                Name::new("debris"),
                Debris {
                    size: (max - min).extend(thick).to_array(),
                    parcel: city_types::ParcelId(u64::MAX),
                    node: city_types::StructuralNodeId(0),
                    color: front,
                    seed: (rnd() * u32::MAX as f32) as u32,
                },
                city_stream::Shard { outline: outline.iter().map(|p| p.to_array()).collect(), thick, front, back, side, kind: ShardKind::Rock },
                Transform::from_translation(frame.transform_point(cell.center.extend(z))).with_rotation(frame.rotation),
                Visibility::default(),
                (RigidBody::Dynamic, collider, Mass((cell.area * mass).clamp(6.0, 900.0))),
                LinearVelocity(vel),
                AngularVelocity((Vec3::new(rnd(), rnd(), rnd()) - 0.5) * 5.0),
                Friction::new(0.95),
                Restitution::new(0.03),
                AngularDamping(0.35),
                city_physics::debris::DEBRIS_CCD,
            ));
        }
    }
    for _ in 0..3 {
        let p = frame.transform_point(Vec3::new(rnd() - 0.5, rnd() - 0.5, rnd() - 0.5) * dims);
        let (puff, tf) = Puff::dust(p, dir * 0.8 + Vec3::Y * 0.3, 1.2 + rnd() * 0.6, b.color);
        commands.spawn((puff, tf, Visibility::default()));
    }
}

fn burst_leaves(commands: &mut Commands, t: &Transform, b: &Breakable, dir: Vec3, speed: f32) {
    let volume: f32 = b.boxes.iter().map(|x| x.size.element_product()).sum();
    let n = ((volume * 26.0) as u32).clamp(40, 130);
    for i in 0..n {
        let bx = b.boxes[i as usize % b.boxes.len()];
        let r = |k: u32| noise(t.translation, i * 11 + k);
        let local = (Vec3::new(r(0), r(1), r(2)) - 0.5) * bx.size;
        let pos = t.transform_point(bx.center + bx.rot * local);
        let pos = pos.with_y(pos.y.max(crate::city::ground(pos) + 0.1));
        let twig = i % 7 == 0;
        let out = (dir * 0.7 + (Vec3::new(r(3), r(4), r(5)) - 0.5) * 1.6 + Vec3::Y * 0.5) * (2.0 + speed.min(9.0)) * (0.4 + r(6));
        commands.spawn((
            city_render::destruction::Leaf { vel: out, size: if twig { 0.10 + 0.12 * r(7) } else { 0.09 + 0.13 * r(7) }, twig, seed: (r(8) * 1.0e6) as u32, age: 0.0 },
            Transform::from_translation(pos).with_rotation(Quat::from_euler(EulerRot::YXZ, r(9) * 6.3, r(10) * 3.0, 0.0)).with_scale(Vec3::ZERO),
            Visibility::default(),
        ));
    }
    let (puff, tf) = Puff::dust(t.translation + Vec3::Y * 0.6, dir * 0.6, 1.4, [0.34, 0.34, 0.20]);
    commands.spawn((puff, tf, Visibility::default()));
}

/// Cambia el objeto por trozos y polvo de su color.
fn shatter(commands: &mut Commands, t: &Transform, b: &Breakable, dir: Vec3, speed: f32) {
    match b.kind {
        PropKind::Facade | PropKind::Roof | PropKind::Glass => {
            for bx in &b.boxes {
                shatter_facade(commands, t, b, bx, dir, speed);
            }
            return;
        }
        PropKind::Stone | PropKind::Statue | PropKind::Clock => {
            for (i, bx) in b.boxes.iter().enumerate() {
                // El tercer cuerpo del reloj es su tejadillo de pizarra.
                let color = if b.kind == PropKind::Clock && i == 2 { [0.27, 0.28, 0.31] } else { b.color };
                shatter_stone(commands, t, &Breakable { color, ..b.clone() }, bx, dir, speed);
            }
            return;
        }
        PropKind::Hedge => return burst_leaves(commands, t, b, dir, speed),
        PropKind::Planter => burst_leaves(commands, t, b, dir, speed),
        _ => {}
    }
    let volume: f32 = b.boxes.iter().map(|x| x.size.element_product()).sum();
    let n = ((volume * 6.0) as usize).clamp(6, 16);
    let color = b.color;
    for i in 0..n {
        let bx = b.boxes[i % b.boxes.len()];
        let r = |k: u32| noise(t.translation, i as u32 * 7 + k);
        let local = (Vec3::new(r(0), r(1), r(2)) - 0.5) * bx.size * 0.8;
        let side = (bx.size.max_element() * 0.22).clamp(0.12, 0.5);
        let size = Vec3::new(side * (0.6 + r(3)), side * (0.3 + 0.4 * r(4)), side * (0.6 + r(5)));
        let pos = t.transform_point(bx.center + bx.rot * local);
        let seed = (r(6) * u32::MAX as f32) as u32;
        let out = (dir + (Vec3::new(r(1), r(3), r(5)) - 0.5) * 0.9) * speed.max(1.5) * (0.5 + r(2));
        commands.spawn((
            Name::new("debris"),
            Debris {
                size: size.to_array(),
                // No es de ninguna parcela: ni se guarda ni se retira con ella.
                parcel: city_types::ParcelId(u64::MAX),
                node: city_types::StructuralNodeId(0),
                color,
                seed,
            },
            Transform::from_translation(pos).with_rotation(t.rotation * Quat::from_rotation_y(r(4) * std::f32::consts::TAU)),
            Visibility::default(),
            RigidBody::Dynamic,
            Collider::cuboid(size.x * 0.92, size.y * 0.92, size.z * 0.92),
            Friction::new(0.95),
            Restitution::new(0.04),
            LinearVelocity(out),
            AngularVelocity((Vec3::new(r(5), r(0), r(3)) - 0.5) * 10.0),
            city_physics::debris::DEBRIS_CCD,
        ));
        if i % 2 == 0 {
            let (puff, tf) = Puff::dust(pos, out * 0.25, 0.8, color);
            commands.spawn((puff, tf, Visibility::default()));
        }
    }
}

/// Escombros sueltos: se despiertan y salen empujados.
fn hit_bodies(
    mut commands: Commands,
    mut explosions: MessageReader<Explosion>,
    cover: Cover,
    mut q: Query<(Entity, &Transform, &Debris, &mut LinearVelocity, &mut AngularVelocity, Has<city_physics::debris::Frozen>), Without<RigidBodyDisabled>>,
) {
    for ex in explosions.read() {
        for (e, t, debris, mut lv, mut av, frozen) in &mut q {
            let size = Vec3::from_array(debris.size);
            let d = (t.translation.distance(ex.pos) - size.max_element() * 0.5).max(0.0);
            if d >= ex.radius_m * PUSH_REACH {
                continue;
            }
            let mass = (size.element_product() * 900.0).clamp(2.0, 220.0);
            let c = cover.factor(ex, e, t.translation);
            let speed = push_speed(ex.force, d, ex.radius_m, mass, c, 11.0) * falloff(d, ex.radius_m * PUSH_REACH).sqrt();
            if speed < 0.3 {
                continue;
            }
            let vary = 0.7 + 0.6 * noise(t.translation, debris.seed);
            lv.0 += push_dir(ex.pos, t.translation) * speed * vary;
            av.0 += (Vec3::new(noise(t.translation, 1), noise(t.translation, 2), noise(t.translation, 3)) - 0.5) * speed * 1.6;
            if frozen {
                city_physics::debris::unfreeze(&mut commands, e);
            }
            commands.queue_silenced(WakeBody(e));
        }
    }
}

/// Coches, taxis, patrullas y autobús. Un golpe serio saca al coche de la
/// simulación de tráfico y lo convierte en físico, igual que al robarlo.
#[allow(clippy::type_complexity)]
fn hit_cars(
    mut commands: Commands,
    mut explosions: MessageReader<Explosion>,
    mut bullets: MessageReader<BulletHit>,
    cover: Cover,
    mut traffic: ResMut<Traffic>,
    mut q: Query<(
        Entity,
        &Transform,
        &Collider,
        Option<&AiCar>,
        Option<&mut VehicleDamage>,
        &mut LinearVelocity,
        &mut AngularVelocity,
        Has<TrainCar>,
        Option<&mut Dents>,
        Option<&Character>,
    ), Or<(With<AiCar>, With<Vehicle>, With<Wreck>, With<TrainCar>)>>,
) {
    // (coche, parte de salud que pierde, dirección, empuje, punto alcanzado)
    let mut hits: Vec<(Entity, f32, Vec3, f32)> = Vec::new();
    let mut dents: std::collections::HashMap<Entity, Vec<Dent>> = default();
    for ex in explosions.read() {
        for (e, t, col, .., who) in &q {
            if t.translation.distance(ex.pos) > ex.radius_m * PUSH_REACH + 8.0 {
                continue;
            }
            let (at, _) = col.project_point(t.translation, t.rotation, ex.pos, true);
            let d = at.distance(ex.pos);
            if d >= ex.radius_m * PUSH_REACH {
                continue;
            }
            let c = cover.factor(ex, e, at);
            let loss = damage_at(ex.damage, d, ex.radius_m, c) / hp(&whole(who, col));
            if loss > 0.06 {
                // Se hunde hacia el eje del vehículo, a la altura del golpe.
                let local = t.rotation.inverse() * (at - t.translation);
                let inward = t.rotation * Vec3::new(-local.x, -local.y * 0.4, if local.x.abs() < 0.8 { -local.z } else { 0.0 });
                dents.entry(e).or_default().push(Dent { at, inward: inward.normalize_or(Vec3::NEG_Y), depth: (loss * 1.1).clamp(0.15, 0.55), radius: BLAST_RADIUS_M, folds: 0.22 });
            }
            hits.push((e, loss, push_dir(ex.pos, t.translation), push_speed(ex.force, d, ex.radius_m, whole(who, col).mass_kg, c, 9.0)));
        }
    }
    for hit in bullets.read() {
        if let Some((e, _, col, .., who)) = hit.target.and_then(|e| q.get(e).ok()) {
            hits.push((e, hit.damage / hp(&whole(who, col)), hit.dir, 0.0));
        }
    }
    let mut converted: Vec<Entity> = Vec::new();
    for (e, loss, dir, speed) in hits {
        let Ok((_, t, col, ai, dmg, mut lv, mut av, train, own, who)) = q.get_mut(e) else { continue };
        let vel = dir * speed;
        let spin = Vec3::Y.cross(dir) * speed * 0.25;
        let new = if loss >= 0.12 || dmg.is_some() { dents.remove(&e) } else { None };
        if let Some(new) = new {
            match own {
                Some(mut d) => d.0.extend(new),
                None => {
                    commands.entity(e).insert(Dents(new));
                }
            }
        }
        if let Some(mut dmg) = dmg {
            dmg.hurt(loss);
            // El tren pesa demasiado para que lo mueva la onda.
            if !train {
                lv.0 += vel;
                av.0 += spin;
                commands.queue_silenced(WakeBody(e));
            }
            if dmg.health < BURN_BELOW {
                commands.entity(e).insert(Burning);
            }
            continue;
        }
        // Un roce no saca al coche de su ruta.
        let Some(ai) = ai else { continue };
        if loss < 0.12 || converted.contains(&e) {
            continue;
        }
        let Some(v0) = steal_car(&mut commands, &mut traffic, e, ai.sim, ai.id, t, whole(who, col), f32::INFINITY) else { continue };
        converted.push(e);
        let mut dmg = VehicleDamage::default();
        dmg.hurt(loss);
        let burning = dmg.health < BURN_BELOW;
        let forward = t.rotation * Vec3::NEG_Z;
        commands.entity(e).remove::<PoliceCar>().insert((dmg, LinearVelocity(forward * v0 * 0.6 + vel), AngularVelocity(spin)));
        if burning {
            commands.entity(e).insert(Burning);
        }
    }
}

/// Qué vehículo es: lo dice él; al autobús y a las patrullas se les saca por el tamaño.
fn whole(who: Option<&Character>, col: &Collider) -> VehicleSpec {
    who.map_or_else(|| spec_for(col), |w| w.0)
}

fn hp(spec: &VehicleSpec) -> f32 {
    if *spec == VehicleSpec::BUS || spec.is_truck() { BUS_HP } else { CAR_HP }
}

/// El coche en llamas pierde salud; a cero, explota y queda calcinado.
fn burn_cars(
    time: Res<Time>,
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut sparks: ResMut<crate::weapon::SparkAssets>,
    mut explosions: MessageWriter<Explosion>,
    mut cars: Query<(Entity, &Transform, &mut VehicleDamage), (With<Burning>, Without<Wreck>)>,
    children: Query<&Children>,
    painted: Query<(), Or<(With<MeshMaterial3d<StandardMaterial>>, With<city_render::car::CarGlass>)>>,
    glass: Query<(), With<city_render::car::CarGlass>>,
    images: Option<ResMut<Assets<Image>>>,
    (names, assets): (Query<&Name>, Option<Res<AssetServer>>),
    (mut charred, mut charred_bus): (Local<Option<Handle<StandardMaterial>>>, Local<Option<Handle<StandardMaterial>>>),
) {
    // La chapa quemada se prepara antes de que haga falta, sin tirón.
    if charred.is_none()
        && let Some(mut images) = images
    {
        *charred = Some(materials.add(city_render::destruction::burnt_metal(&mut images)));
        if let Some(assets) = &assets {
            *charred_bus = Some(materials.add(city_render::meshy::burnt_bus(assets)));
        }
    }
    for (e, t, mut dmg) in &mut cars {
        dmg.hurt(BURN_PER_S * time.delta_secs());
        if dmg.health > 0.0 {
            continue;
        }
        let pos = t.translation + Vec3::Y * 0.3;
        explosions.write(Explosion { pos, dir: Vec3::ZERO, radius_m: 4.5, damage: 700.0, force: 5000.0 });
        crate::weapon::spawn_blast_fx(&mut commands, &mut meshes, &mut materials, &mut sparks, pos, Vec3::NEG_Y);
        let mat = charred
            .get_or_insert_with(|| {
                materials.add(StandardMaterial { base_color: Color::srgb(0.045, 0.04, 0.038), perceptual_roughness: 0.95, ..default() })
            })
            .clone();
        let bus = names.get(e).is_ok_and(|n| n.as_str() == "bus");
        let mat = if bus { charred_bus.clone().unwrap_or(mat) } else { mat };
        for part in std::iter::once(e).chain(children.iter_descendants(e)).filter(|p| painted.contains(*p)) {
            // Los letreros del autobús arden del todo.
            if names.get(part).is_ok_and(|n| n.as_str().starts_with("rotulo_bus")) {
                commands.entity(part).insert(Visibility::Hidden);
                continue;
            }
            // Las lunas saltan con el fuego.
            if glass.contains(part) {
                commands.entity(part).insert(Visibility::Hidden);
                continue;
            }
            commands.entity(part).insert(MeshMaterial3d(mat.clone()));
        }
        commands.entity(e).remove::<Burning>().insert(Wreck(0.0));
    }
}

/// Tiempo tras el que la grúa se lleva un calcinado, si nadie lo ve (s).
const TOWED_S: f32 = 80.0;

/// Los calcinados dejan de humear y se retiran al rato, cuando no se les ve. Si
/// hay demasiados, antes: el más viejo que esté lejos del jugador.
fn wrecks(
    time: Res<Time>,
    mut commands: Commands,
    driving: Res<crate::player::Driving>,
    player: Query<&Transform, With<PlayerCharacter>>,
    cam: Query<&Transform, With<crate::player::MainCamera>>,
    mut q: Query<(Entity, &Transform, &mut Wreck, &mut VehicleDamage), (Without<PlayerCharacter>, Without<TrainCar>)>,
) {
    for (e, t, mut w, mut dmg) in &mut q {
        w.0 += time.delta_secs();
        dmg.burnt_out = w.0 > WRECK_SMOKE_S;
        if w.0 > TOWED_S && driving.0 != Some(e) && cam.single().is_ok_and(|c| crate::traffic::unseen(c, t.translation)) {
            commands.entity(e).despawn();
            return;
        }
    }
    if q.iter().len() <= MAX_WRECKS {
        return;
    }
    let Ok(p) = player.single() else { return };
    let oldest = q
        .iter()
        .filter(|(e, t, ..)| driving.0 != Some(*e) && t.translation.distance(p.translation) > 60.0)
        .max_by(|a, b| a.2.0.total_cmp(&b.2.0));
    if let Some((e, ..)) = oldest {
        commands.entity(e).despawn();
    }
}

/// Peatones, multitud y policías: con vida cero salen despedidos y ya no se
/// levantan. Los que sobreviven siguen en pie y huyen (`react_to_threats`).
/// Herir a alguien es delito.
#[allow(clippy::type_complexity)]
fn hit_people(
    mut commands: Commands,
    mut explosions: MessageReader<Explosion>,
    mut bullets: MessageReader<BulletHit>,
    cover: Cover,
    mut crimes: MessageWriter<Crime>,
    mut q: Query<(Entity, &Transform, &mut Vida, Option<&mut Pedestrian>, Option<&mut KnockedDown>, Has<Police>, Option<&crate::pedestrian::Launched>), (Or<(With<Pedestrian>, With<RocketboxPed>)>, Without<crate::pedestrian::Stunt>)>,
) {
    let mut hits: Vec<(Entity, f32, Vec3, bool)> = Vec::new();
    for ex in explosions.read() {
        for (e, t, _, ped, .., launched) in &q {
            if ped.is_some_and(|p| !p.placed) {
                continue;
            }
            // Punto más cercano del eje del cuerpo, de pies a cabeza.
            let (feet, head) = crate::people::body(t, ped.is_none());
            let axis = head - feet;
            let at = feet + axis * ((ex.pos - feet).dot(axis) / axis.length_squared().max(1e-6)).clamp(0.0, 1.0);
            let d = (at.distance(ex.pos) - 0.25).max(0.0);
            if d >= ex.radius_m * PUSH_REACH {
                continue;
            }
            let c = cover.factor(ex, e, at);
            let speed = push_speed(ex.force, d, ex.radius_m, 75.0, c, 9.0);
            if speed > 1.0 {
                // Salir por los aires sin nada que tape mata, aunque la onda ya llegue floja.
                let flung = if speed >= FLUNG_MS { 100.0 * c } else { 0.0 };
                let vel = launched.map_or(push_dir(ex.pos, at) * speed, |l| l.vel);
                hits.push((e, damage_at(ex.damage, d, ex.radius_m, c) + flung, vel, true));
            }
        }
    }
    for hit in bullets.read() {
        if let Some(e) = hit.target.filter(|e| q.contains(*e)) {
            hits.push((e, hit.damage * crate::people::BULLET_ON_PERSON * hit.zone, hit.dir.with_y(0.0).normalize_or_zero() * 1.2 + Vec3::Y * 0.6, false));
        }
    }
    for (e, damage, vel, blast) in hits {
        let Ok((_, t, mut vida, ped, down, police, _)) = q.get_mut(e) else { continue };
        if vida.hp > 0.0 {
            crimes.write(Crime { kind: if police { CrimeKind::AssaultPolice } else { CrimeKind::Assault }, pos: t.translation });
        }
        vida.hp -= damage;
        let crowd = ped.is_none();
        if blast && vida.hp <= 0.0 {
            commands.entity(e).insert_if_new(crate::charred::Charred::default());
        }
        // Un herido deja la llamada a medias y se para un momento.
        if let Some(mut ped) = ped {
            ped.witness = None;
            ped.door_wait_s = ped.door_wait_s.max(FLINCH_S);
        }
        match down {
            Some(mut kd) => kd.again(vel),
            // Solo cae quien muere: el herido que caía y se levantaba parecía resucitar.
            None if vida.hp <= 0.0 => {
                commands.entity(e).insert(KnockedDown::thrown(t, vel, crowd));
            }
            None => {}
        }
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    /// Al cargar una partida, el mueble del piso que ya no está se quita según aparece.
    #[test]
    fn furniture_that_goes_as_it_arrives_does_not_stop_the_game() {
        let mut app = App::new();
        let quita = |mut c: Commands, q: Query<Entity, With<Breakable>>| q.iter().for_each(|e| c.entity(e).despawn());
        app.add_systems(Update, (quita, setup_props).chain_ignore_deferred());
        let caja = PropBox { center: Vec3::ZERO, size: Vec3::ONE, rot: Quat::IDENTITY };
        app.world_mut().spawn(Breakable::new(PropKind::Furniture, 1.0, vec![caja]));
        app.update();
        assert_eq!(app.world_mut().query::<&Breakable>().iter(app.world()).count(), 0);
    }

    #[test]
    fn only_what_lies_down_is_slowed() {
        let mut app = App::new();
        app.init_resource::<Time>().add_systems(Update, settle);
        let standing = app.world_mut().spawn((Transform::from_rotation(Quat::from_rotation_x(0.2)), Settling(0.0))).id();
        let lying = app.world_mut().spawn((Transform::from_rotation(Quat::from_rotation_x(1.5)), Settling(0.0))).id();
        app.world_mut().resource_mut::<Time>().advance_by(std::time::Duration::from_secs(3));
        app.update();
        assert!(!app.world().entity(standing).contains::<LinearDamping>(), "de pie caería a cámara lenta");
        assert!(app.world().entity(lying).contains::<LinearDamping>());
    }

    #[test]
    fn damage_drops_with_distance_and_cover() {
        assert_eq!(damage_at(1100.0, 0.0, 5.5, 1.0), 1100.0);
        assert_eq!(damage_at(1100.0, 5.5, 5.5, 1.0), 0.0);
        assert_eq!(damage_at(1100.0, 9.0, 5.5, 1.0), 0.0);
        let (near, far) = (damage_at(1100.0, 1.0, 5.5, 1.0), damage_at(1100.0, 3.0, 5.5, 1.0));
        assert!(near > far && far > 0.0);
        assert!((damage_at(1100.0, 1.0, 5.5, 0.35) / near - 0.35).abs() < 1e-5);
    }

    #[test]
    fn heavy_things_move_less_and_light_ones_are_capped() {
        let v = |m| push_speed(6000.0, 1.0, 5.5, m, 1.0, 11.0);
        assert_eq!(v(2.0), 11.0);
        assert!(v(1200.0) < v(300.0) || v(300.0) == 11.0);
        assert!(v(11000.0) < 1.0);
        assert_eq!(push_speed(6000.0, 20.0, 5.5, 50.0, 1.0, 11.0), 0.0);
    }

    /// Un seto se arranca antes de tocarlo y el coche sigue; un árbol lo para.
    #[test]
    fn cars_plough_through_hedges_but_not_trees() {
        let run = |kind: PropKind| {
            let mut app = App::new();
            app.add_plugins((MinimalPlugins, TransformPlugin, AssetPlugin::default(), bevy::mesh::MeshPlugin, PhysicsPlugins::default()))
                .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(std::time::Duration::from_secs_f64(1.0 / 60.0)))
                .add_message::<CarHit>()
                .add_systems(Update, (ram_props, |mut commands: Commands, mut hits: MessageReader<CarHit>| {
                    hits.read().for_each(|h| commands.entity(h.target).try_despawn());
                }).chain());
            app.finish();
            app.world_mut().spawn(city_physics::ground());
            let size = Vec3::new(1.0, 1.5, 6.0);
            let boxes = vec![PropBox { center: Vec3::Y * 0.75, size, rot: Quat::IDENTITY }];
            app.world_mut().spawn((
                Breakable::new(kind, 1.5, boxes.clone()),
                RigidBody::Static,
                boxes_collider(&boxes).unwrap(),
                Transform::from_xyz(0.0, 0.0, -12.0).with_rotation(Quat::from_rotation_y(std::f32::consts::FRAC_PI_2)),
            ));
            let spec = VehicleSpec::CAR;
            let car = app.world_mut().spawn((spec.body(), GravityScale(0.0), Transform::from_xyz(0.0, spec.rest_y_m, 0.0), LinearVelocity(Vec3::NEG_Z * 17.0))).id();
            for _ in 0..90 {
                app.update();
            }
            -app.world().get::<LinearVelocity>(car).unwrap().z
        };
        let (hedge, tree) = (run(PropKind::Hedge), run(PropKind::Tree));
        assert!(hedge > 14.0 && hedge < 17.0, "tras el seto: {hedge} m/s");
        assert!(tree < 2.0, "contra el árbol: {tree} m/s");
    }

    /// La luna no se esfuma antes de tiempo: aguanta hasta que llega el morro, y no frena al coche.
    #[test]
    fn a_shop_window_breaks_when_the_car_reaches_it() {
        #[derive(Resource, Default)]
        struct Broke(Option<f32>);
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, TransformPlugin, AssetPlugin::default(), bevy::mesh::MeshPlugin, PhysicsPlugins::default()))
            .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(std::time::Duration::from_secs_f64(1.0 / 60.0)))
            .init_resource::<Broke>()
            .add_message::<CarHit>()
            .add_systems(Update, (give_way, ram_props, |mut commands: Commands, mut hits: MessageReader<CarHit>, car: Query<&Transform, With<Vehicle>>, mut broke: ResMut<Broke>| {
                for h in hits.read() {
                    commands.entity(h.target).try_despawn();
                    broke.0 = car.single().ok().map(|t| t.translation.z);
                }
            }).chain());
        app.finish();
        let boxes = vec![PropBox { center: Vec3::ZERO, size: Vec3::new(2.7, 2.9, 0.12), rot: Quat::IDENTITY }];
        app.world_mut().spawn((Breakable::new(PropKind::Glass, 2.9, boxes.clone()), RigidBody::Static, boxes_collider(&boxes).unwrap(), Transform::from_xyz(0.0, 1.45, -12.0)));
        let spec = VehicleSpec::CAR;
        let car = app.world_mut().spawn((spec.body(), GravityScale(0.0), Transform::from_xyz(0.0, spec.rest_y_m, 0.0), LinearVelocity(Vec3::NEG_Z * 23.0))).id();
        for _ in 0..60 {
            app.update();
        }
        let gap = app.world().resource::<Broke>().0.expect("no se rompió") - spec.size_m.z / 2.0 + 12.0;
        assert!((-0.45..0.45).contains(&gap), "el morro estaba a {gap} m");
        assert!(-app.world().get::<LinearVelocity>(car).unwrap().z > 21.0);
    }

    /// El marco sale en trozos que caben en el hueco y lo cubren de lado a lado.
    #[test]
    fn the_frame_breaks_into_bars_that_fit_the_window() {
        for size in [Vec2::new(2.7, 2.9), Vec2::new(1.8, 2.9), Vec2::new(2.8, 1.6)] {
            let mut k = 0;
            let bars = frame_bars(size, &mut || {
                k += 1;
                noise(Vec3::splat(1.7), k)
            });
            assert!((8..40).contains(&bars.len()), "{} trozos", bars.len());
            let reach = bars.iter().fold(Vec2::ZERO, |m, (at, bar)| m.max(at.abs() + bar / 2.0));
            assert!((reach - size / 2.0).abs().max_element() < 0.06, "{reach} en {size}");
            assert!(bars.iter().all(|(_, bar)| bar.min_element() > 0.03));
        }
    }

    /// Los del combate de aura reciben lo mismo que cualquiera de la plaza.
    #[test]
    fn aura_fighters_are_hurt_like_anyone_else() {
        use crate::aura::Fighter;
        let hurt = |who: Option<Fighter>, zone: f32| {
            let mut app = App::new();
            app.add_plugins((MinimalPlugins, TransformPlugin, AssetPlugin::default(), bevy::mesh::MeshPlugin, PhysicsPlugins::default()))
                .init_resource::<crate::config::DestructionConfig>()
                .add_message::<Explosion>()
                .add_message::<BulletHit>()
                .add_message::<Crime>()
                .add_systems(Update, (setup_people, hit_people).chain());
            app.finish();
            let e = app.world_mut().spawn((RocketboxPed::standing(), Transform::default())).id();
            if let Some(who) = who {
                app.world_mut().entity_mut(e).insert(who);
            }
            app.update();
            app.world_mut().write_message(BulletHit { pos: Vec3::Y, dir: Vec3::X, target: Some(e), damage: 10.0, zone });
            app.update();
            app.update();
            let vida = app.world().get::<Vida>(e).unwrap();
            assert!(vida.hp < vida.max);
            (vida.hp, app.world().entity(e).contains::<KnockedDown>())
        };
        for zone in [1.0, 4.0] {
            let usual = hurt(None, zone);
            assert!(Fighter::BOTH.into_iter().all(|who| hurt(Some(who), zone) == usual));
        }
        assert!(hurt(Some(Fighter::Kid), 4.0).1, "con la vida a cero cae");
    }

    #[test]
    fn push_goes_outwards_and_up() {
        let d = push_dir(Vec3::ZERO, Vec3::new(3.0, 0.0, 0.0));
        assert!(d.x > 0.5 && d.y > 0.1);
        assert!(push_dir(Vec3::ONE, Vec3::ONE).is_finite());
    }

    /// El hormigón que cae tumba la palmera y deshace el quiosco; una esquirla, no.
    #[test]
    fn falling_concrete_topples_palms_and_breaks_kiosks() {
        for (kind, mass, survives) in [(PropKind::Tree, 900.0, false), (PropKind::Shelter, 900.0, false), (PropKind::Tree, 2.0, true)] {
            let mut app = App::new();
            app.init_resource::<Time>().add_systems(Update, crush_props);
            let bx = PropBox { center: Vec3::Y * 1.5, size: Vec3::new(0.5, 3.0, 0.5), rot: Quat::IDENTITY };
            let prop = app.world_mut().spawn((Transform::default(), Breakable::new(kind, 3.0, vec![bx]), Vida::new(kind.max_hp()))).id();
            let piece = Debris { size: [1.0; 3], parcel: city_types::ParcelId(1), node: city_types::StructuralNodeId(1), color: [0.5; 3], seed: 1 };
            app.world_mut().spawn((piece, Transform::from_xyz(0.6, 2.0, 0.0), LinearVelocity(Vec3::new(0.0, -9.0, 0.0)), Mass(mass)));
            for _ in 0..30 {
                app.world_mut().resource_mut::<Time>().advance_by(std::time::Duration::from_millis(16));
                app.update();
            }
            // La palmera no se esfuma: queda tendida.
            assert!(kind != PropKind::Tree || app.world().get_entity(prop).is_ok());
            let stands = app.world().get_entity(prop).is_ok_and(|e| !e.contains::<Fallen>());
            assert_eq!(stands, survives, "{kind:?} con {mass} kg");
        }
    }
}
