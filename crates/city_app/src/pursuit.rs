//! Persecución en coche (petición de Nico, 2026-12-23): patrullas que corren de
//! verdad, cortan el paso y embisten, y barra de «te atrapan / escapas».
//!
//! - **Patrullas físicas** ([`Pursuer`]): cuando huyes en coche, las patrullas en
//!   camino dejan la simulación del tráfico (60 km/h, sin salirse del carril) y
//!   pasan a ser coches físicos con conductor propio. Corren más con cada
//!   estrella ([`patrol_spec`]). Quién acude, cuándo bajan los agentes y cuándo
//!   se van lo sigue decidiendo `crate::police`.
//! - **Reparto** ([`Role`]): una embiste por detrás, dos te cogen por los lados y
//!   otra se pone delante y frena. Con una estrella solo te siguen; desde dos
//!   embisten. De lejos van por la calle ([`TrafficSim::road_route`]), frenando
//!   antes de las esquinas; de cerca y sin nada en medio, a por ti.
//! - **Fuera de combate**: con la carrocería destrozada, volcada o ardiendo, la
//!   patrulla se queda donde está. Un toque de lado en su parte trasera la hace
//!   perder el control un momento.
//! - **Barra**: a la izquierda se llena de rojo mientras te tienen parado; a la
//!   derecha, de verde mientras no te ve nadie. Llena de verde, la policía se
//!   rinde: la alerta queda a 0 y cobras ([`escape_reward`]).
//!
//! Depuración declarada: `OC_PERSECUCION=1` escribe cada segundo a qué distancia
//! y velocidad va cada patrulla.

use crate::blast::{Burning, Wreck};
use crate::driving::{spec_for, steal_car, StolenCar, VehicleDamage};
use crate::hud::Wallet;
use crate::player::{Driving, MainCamera, Notice};
use crate::police::{CarState, CarVisual, Chase, PoliceCar};
use crate::traffic::{unseen, AiCar, Traffic, CAR_HEIGHT};
use crate::witness::{Alert, CooldownHold};
use avian3d::prelude::*;
use bevy::prelude::*;
use city_physics::character::{PlayerCharacter, FOLIAGE};
use city_physics::vehicle::{Vehicle, VehicleIntent, VehicleSpec};
use city_sim::traffic::{LaneKind, TrafficSim};
use city_sim::witness::MAX_ALERT_LEVEL;

/// Distancia (m) a la que se deja la calle y se va derecho a por ti.
const DIRECT_M: f32 = 45.0;
/// Cada cuánto se rehace el camino por la calle (s) y cuánto se mira (m).
const ROUTE_S: f32 = 0.35;
const ROUTE_AHEAD_M: f32 = 90.0;
/// Agarre lateral con el que se calcula la velocidad de una curva (m/s²) y
/// frenada con la que se prepara.
const CORNER_MS2: f32 = 10.0;
const BRAKE_MS2: f32 = 8.0;
/// Salud por debajo de la que una patrulla ya no sigue.
const OUT_HEALTH: f32 = 0.42;
/// Tiempo volcada antes de darla por perdida (s).
const FLIPPED_S: f32 = 2.5;
/// Lejos o atascada sin que se la vea durante este rato (s): entra por otra calle.
const LOST_S: f32 = 4.0;
const LOST_M: f32 = 105.0;
/// Rato (s) en el que un golpe tuyo cuenta como que la has sacado tú.
const YOUR_HIT_S: f32 = 6.0;
/// Toque lateral por detrás: velocidad (m/s) desde la que la cruza y lo que dura (s).
const SPIN_MIN_MS: f32 = 2.2;
const SPIN_S: f32 = 1.7;

/// Fuerza (rad/s²) con que una patrulla inclinada vuelve a apoyar las ruedas.
const UPRIGHT: f32 = 45.0;
/// Hueco que se dejan entre ellas (m, de centro a centro).
const MATES_M: f32 = 4.2;

/// Qué hace cada patrulla cuando te tiene cerca.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    /// Te da por detrás.
    Ram,
    /// Se pone a tu lado (−1 izquierda, 1 derecha) y se te echa encima.
    Flank(i8),
    /// Te adelanta, se cruza delante y frena.
    Block,
}

impl Role {
    pub fn pick(order: usize) -> Self {
        [Self::Ram, Self::Flank(-1), Self::Block, Self::Flank(1)][order % 4]
    }
}

/// Coche de la policía en persecución: físico y con conductor propio.
#[derive(Component, Debug, Default)]
pub struct Pursuer {
    order: usize,
    level: u8,
    route: Vec<[f32; 2]>,
    route_in_s: f32,
    stuck_s: f32,
    /// Marcha atrás para despegarse (s) y hacia dónde gira.
    back_s: f32,
    back_steer: f32,
    /// Sin control tras un toque (s), con signo del giro.
    spun_s: f32,
    spin: f32,
    ram_in_s: f32,
    lost_s: f32,
    flipped_s: f32,
    /// Lo que queda para que perderla cuente como tuyo (s).
    your_hit_s: f32,
    pub out: bool,
}

/// Cómo va la huida.
#[derive(Resource, Debug, Default, Clone, Copy)]
pub struct Escape {
    /// Barra de escapar [0, 1].
    pub away: f32,
    /// Barra de que te atrapan [0, 1].
    pub caught: f32,
    /// Estrellas más altas de esta persecución.
    pub peak: u8,
    /// Patrullas que has dejado fuera de combate.
    pub downed: u32,
    /// Ya te han visto en esta persecución.
    pub met: bool,
    /// Un encargo fija las estrellas: ni se escapa ni se cobra (`crate::missions`).
    pub held: bool,
}

/// Se han rendido: estrellas que llegaste a tener y dinero ganado.
#[derive(Message, Debug, Clone, Copy)]
pub struct Escaped {
    pub peak: u8,
    pub reward: u32,
}

/// Coche patrulla según las estrellas: de 150 a 240 km/h.
pub fn patrol_spec(level: u8) -> VehicleSpec {
    let k = level.clamp(1, MAX_ALERT_LEVEL) as f32;
    VehicleSpec {
        mass_kg: 1800.0,
        drive_ms2: 9.5 + 0.6 * k,
        grip: 1.9,
        rear_drive: 0.5,
        turn_in: 0.45,
        // Más bajo que el todoterreno de la calle: embistiendo a menudo, volcaba.
        mass_y_m: -0.6,
        max_speed_ms: (128.0 + 22.0 * k) / 3.6,
        nitro: (1.7, 3.0),
        name: "coche patrulla",
        ..VehicleSpec::SUV
    }
}

/// Tiempo sin que te vea nadie para que se rindan (s).
pub fn escape_time_s(level: u8) -> f32 {
    8.0 + 4.0 * level.min(MAX_ALERT_LEVEL) as f32
}

/// Lo que se gana al escapar.
pub fn escape_reward(peak: u8, downed: u32) -> u32 {
    let k = peak.min(MAX_ALERT_LEVEL) as u32;
    60 * k * k + 40 * k + 75 * downed.min(12)
}

pub struct PursuitPlugin;

impl Plugin for PursuitPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Escape>()
            .add_message::<Escaped>()
            .add_systems(Startup, spawn_bar)
            .add_systems(FixedUpdate, (clashes, stay_flat).chain())
            .add_systems(
                Update,
                (join_chase, knocked_out, drive, escape, show_bar, trace).chain().run_if(crate::hud::not_paused).run_if(crate::diag::ia_encendida),
            );
    }
}

fn flat(v: Vec3) -> Vec3 {
    v.with_y(0.0)
}

fn xz(v: Vec3) -> [f32; 2] {
    [v.x, v.z]
}

/// Ángulo (rad) que hay que girar para mirar a `to`: positivo a la izquierda.
fn turn_to(fwd: Vec3, to: Vec3) -> f32 {
    fwd.cross(to).y.atan2(flat(fwd).dot(flat(to)))
}

/// Pedales y volante para ir hacia un punto a `angle` rad del morro queriendo
/// ir a `want` m/s.
pub fn steer_to(angle: f32, speed: f32, want: f32) -> VehicleIntent {
    // De lado o detrás: despacio y con el volante a tope.
    let tight = 1.0 - ((angle.abs() - 0.25) / 1.1).clamp(0.0, 1.0);
    let want = want.min(7.0 + 60.0 * tight * tight);
    let throttle = if speed < want - 0.5 {
        1.0
    } else if speed > want + 2.5 && speed > 2.0 {
        -1.0
    } else {
        0.0
    };
    // Muy cruzado y con velocidad, freno de mano.
    let handbrake = angle.abs() > 1.5 && speed > 9.0;
    VehicleIntent { throttle, steer: (angle * 1.7).clamp(-1.0, 1.0), brake: false, handbrake, nitro: false, slow: false }
}

/// Velocidad a la que se puede ir ahora para tomar bien las curvas del camino:
/// cada curva pide la suya y hay que llegar a ella frenando.
pub fn route_speed(from: [f32; 2], route: &[[f32; 2]]) -> f32 {
    let mut best = f32::INFINITY;
    let mut before = from;
    let mut run = 0.0;
    let dir = |a: [f32; 2], b: [f32; 2]| (b[0] - a[0], b[1] - a[1]);
    for w in route.windows(3) {
        let (u, v) = (dir(w[0], w[1]), dir(w[1], w[2]));
        let (lu, lv) = (u.0.hypot(u.1), v.0.hypot(v.1));
        run += (w[0][0] - before[0]).hypot(w[0][1] - before[1]);
        before = w[0];
        if lu < 0.5 || lv < 0.5 {
            continue;
        }
        let bend = (u.0 * v.1 - u.1 * v.0).atan2(u.0 * v.0 + u.1 * v.1).abs();
        if bend < 0.02 {
            continue;
        }
        let corner = (CORNER_MS2 * (lu + lv) * 0.5 / bend).max(36.0);
        best = best.min((corner + 2.0 * BRAKE_MS2 * run).sqrt());
    }
    best
}

/// Un coche en planta: dónde está, hacia dónde mira y a qué velocidad va.
#[derive(Debug, Clone, Copy)]
pub struct Body {
    pub at: Vec3,
    pub fwd: Vec3,
    pub vel: Vec3,
}

/// De cerca: punto al que ir, velocidad y si toca nitro. `ram` dice si ya puede
/// volver a embestir.
pub fn tactic(role: Role, me: &Body, prey: &Body, level: u8, ram: bool) -> (Vec3, f32, bool) {
    let speed = flat(prey.vel).length();
    let along = if speed > 3.0 { flat(prey.vel) / speed } else { flat(prey.fwd).normalize_or(Vec3::NEG_Z) };
    let right = along.cross(Vec3::Y);
    let gap = flat(prey.at - me.at);
    let d = gap.length();
    // Parado: se le tapa la salida sin seguir empujándolo.
    if speed < 2.0 {
        let spot = match role {
            Role::Ram => prey.at - along * 5.2,
            Role::Block => prey.at + along * 5.2,
            Role::Flank(s) => prey.at + right * 2.6 * s as f32,
        };
        let left = flat(spot - me.at).length();
        return (if left > 3.0 { spot } else { prey.at }, (left * 0.9).min(14.0), false);
    }
    // Con una estrella solo te siguen de cerca.
    if level < 2 {
        let room = gap.dot(along) - (7.5 + speed * 0.35);
        return (prey.at - along * 3.0, (speed + room.clamp(-8.0, 12.0)).max(0.0), false);
    }
    // Lo que adelanta al otro (m) y a qué lado queda.
    let ahead = -gap.dot(along);
    match role {
        Role::Block => {
            if ahead > 4.0 && gap.dot(right).abs() < 3.5 {
                // Ya está delante: se cruza en su camino y frena.
                (me.at + along * 12.0 + right * gap.dot(right), (speed - 6.0).max(0.0), false)
            } else {
                // Lo pasa por el lado en el que ya está.
                let side = if gap.dot(right) > 0.0 { -1.0 } else { 1.0 };
                let pass = if ahead > -9.0 { 2.7 } else { 1.2 };
                (prey.at + along * (9.0 + speed * 0.7) + right * side * pass, speed + 16.0, d < 25.0)
            }
        }
        Role::Flank(s) => {
            let s = s as f32;
            let side = -gap.dot(right) * s;
            if ahead.abs() < 3.2 && side > 0.8 && side < 4.5 && ram {
                // A su altura: volantazo contra él.
                (prey.at + along * (speed * 0.35 + 1.0) - right * s * 1.5, speed + 3.0, false)
            } else {
                (prey.at + right * s * 2.9 + along * (2.0 + speed * 0.35), speed + (3.0 - ahead).clamp(-4.0, 14.0), ahead < -8.0 && d < 30.0)
            }
        }
        Role::Ram => {
            let closing = (flat(me.vel).length() - speed).max(5.0);
            let hit = prey.at + prey.vel * (d / closing).min(0.7);
            if ram {
                (hit, speed + 13.0, (4.0..22.0).contains(&d))
            } else {
                // Coge carrerilla antes de volver a dar.
                (hit, if d < 9.0 { speed - 1.5 } else { speed + 6.0 }, false)
            }
        }
    }
}

/// Las patrullas en camino pasan a coche físico en cuanto huyes en coche.
fn join_chase(
    mut commands: Commands,
    alert: Res<Alert>,
    driving: Res<Driving>,
    traffic: Option<ResMut<Traffic>>,
    mut cars: Query<(Entity, &mut PoliceCar, &AiCar, &Transform, &Collider)>,
) {
    let Some(mut traffic) = traffic else { return };
    if alert.0.level == 0 || driving.0.is_none() {
        return;
    }
    for (e, mut car, ai, t, col) in &mut cars {
        if car.state != CarState::Responding || car.crew == 0 {
            continue;
        }
        let own = spec_for(col).size_m;
        if steal_car(&mut commands, &mut traffic, e, ai.sim, ai.id, t, patrol_spec(alert.0.level).sized(own.x, own.z), f32::INFINITY).is_some() {
            car.physical = true;
            commands.entity(e).insert(Pursuer { level: alert.0.level, ram_in_s: 1.5, ..default() });
        }
    }
}

/// Una patrulla ya en persecución, por los suelos en `at` y a `speed_ms`: para rodar (`crate::film`).
pub(crate) fn spawn_patrol(commands: &mut Commands, visual: &CarVisual, level: u8, at: Transform, speed_ms: f32) {
    let seed = at.translation.x.to_bits() as usize;
    let spec = visual.fit(patrol_spec(level), &crate::police::patrol_groups(level), seed);
    let mut car = PoliceCar::sent(u32::MAX, crate::city::net(at.translation), xz(at.translation));
    car.physical = true;
    commands
        .spawn((
            Name::new("patrulla de rodaje"),
            car,
            Pursuer { level, ram_in_s: 0.3, ..default() },
            spec.body(),
            VehicleDamage::default(),
            StolenCar(spec.rest_y_m - CAR_HEIGHT / 2.0),
            LinearVelocity(at.rotation * Vec3::NEG_Z * speed_ms),
            crate::city::parked(at.translation, at.rotation * Vec3::NEG_Z, spec.rest_y_m, crate::city::AXLE_M),
            Visibility::default(),
        ))
        .with_children(|p| visual.spawn(p, level, seed));
}

/// Da por perdida la patrulla destrozada, volcada o en llamas: se queda sin
/// dotación y `crate::police` manda otra al rato.
#[allow(clippy::type_complexity)]
fn knocked_out(
    time: Res<Time>,
    mut escape: ResMut<Escape>,
    mut notice: MessageWriter<Notice>,
    mut cars: Query<(&mut Pursuer, &mut PoliceCar, &Transform, &VehicleDamage, Has<Burning>, Has<Wreck>)>,
) {
    let dt = time.delta_secs();
    for (mut p, mut car, t, dmg, burning, wreck) in &mut cars {
        p.your_hit_s = (p.your_hit_s - dt).max(0.0);
        p.flipped_s = if (t.rotation * Vec3::Y).y < 0.35 { p.flipped_s + dt } else { 0.0 };
        if p.out || !(dmg.health < OUT_HEALTH || burning || wreck || p.flipped_s > FLIPPED_S) {
            continue;
        }
        p.out = true;
        // Quien ya ha bajado sigue a pie; el coche no vuelve a moverse.
        car.put_out();
        if p.your_hit_s > 0.0 {
            escape.downed += 1;
            notice.write(Notice("Patrulla fuera de combate".into()));
        }
    }
}

/// Golpes entre tu coche y las patrullas: quién la ha sacado, si pierde el
/// control y cuándo puede volver a embestir.
fn clashes(
    mut hits: MessageReader<CollisionStart>,
    driving: Option<Res<Driving>>,
    mut crimes: MessageWriter<crate::wanted::Crime>,
    prey: Query<(&Transform, &LinearVelocity), (With<Vehicle>, Without<Pursuer>)>,
    mut cars: Query<(&mut Pursuer, &Transform, &LinearVelocity, &mut AngularVelocity)>,
) {
    let Some(mine) = driving.and_then(|d| d.0) else {
        hits.clear();
        return;
    };
    for hit in hits.read() {
        let other = if hit.collider1 == mine { hit.collider2 } else { hit.collider1 };
        if hit.collider1 != mine && hit.collider2 != mine {
            continue;
        }
        let (Ok((pt, pv)), Ok((mut p, t, v, mut spin))) = (prey.get(mine), cars.get_mut(other)) else { continue };
        p.ram_in_s = 2.2;
        let to_me = flat(pt.translation - t.translation);
        // Lo que pone cada uno en el golpe.
        let (yours, theirs) = (-pv.0.dot(to_me.normalize_or_zero()), v.0.dot(to_me.normalize_or_zero()));
        if yours.max(theirs) > 1.5 {
            p.your_hit_s = YOUR_HIT_S;
        }
        if yours > 7.0 && yours > theirs {
            crimes.write(crate::wanted::Crime { kind: crate::wanted::CrimeKind::Collision, pos: pt.translation });
        }
        if let Some(turn) = loses_grip(t, pt.translation, pv.0 - v.0) {
            (p.spun_s, p.spin) = (SPIN_S, turn);
            spin.0.y += turn * 2.6;
        }
    }
}

/// ¿El toque la cruza? Tiene que venir de lado y dar detrás del centro. Devuelve
/// hacia dónde gira.
fn loses_grip(car: &Transform, from: Vec3, meet: Vec3) -> Option<f32> {
    let local = car.rotation.inverse() * (from - car.translation);
    let push = (car.rotation.inverse() * meet).x;
    let side = local.x.signum();
    // El otro está a ese lado y va hacia ella.
    (local.z > 0.5 && local.z < 4.8 && local.x.abs() > 0.7 && -push * side > SPIN_MIN_MS).then_some(side * -1.0)
}

/// Apretadas unas contra otras se subían encima y volcaban: pegadas al suelo se
/// enderezan solas. Lanzadas por los aires, no.
fn stay_flat(time: Res<Time>, mut cars: Query<(&Pursuer, &Transform, &Vehicle, &mut AngularVelocity)>) {
    let dt = time.delta_secs();
    for (p, t, v, mut spin) in &mut cars {
        let up = t.rotation * Vec3::Y;
        if p.out || !(0.3..0.985).contains(&up.y) || !v.grounded.contains(&true) {
            continue;
        }
        let turn = up * spin.0.dot(up);
        let tilt = spin.0 - turn;
        spin.0 = turn + tilt * (1.0 - 6.0 * dt).max(0.0) + up.cross(Vec3::Y) * UPRIGHT * dt;
    }
}

/// Hueco delante (m) mirando `angle` rad a la izquierda del morro.
fn clear_ahead(spatial: &SpatialQuery, at: Vec3, fwd: Vec3, angle: f32, reach: f32, filter: &SpatialQueryFilter) -> f32 {
    let dir = Quat::from_rotation_y(angle) * fwd;
    let Ok(d) = Dir3::new(dir) else { return reach };
    let nose = Collider::cuboid(1.7, 0.5, 0.6);
    let rot = Quat::from_rotation_arc(Vec3::NEG_Z, dir);
    let config = ShapeCastConfig { max_distance: reach, ignore_origin_penetration: true, ..default() };
    spatial.cast_shape(&nose, at + Vec3::Y * 0.25, rot, d, &config, filter).map_or(reach, |h| h.distance)
}

/// Sitio por el que vuelve a entrar una patrulla perdida: un carril libre, fuera
/// de la vista y, si puede ser, por delante de ti.
fn way_in(sim: &TrafficSim, cam: &Transform, prey: &Body, taken: &[Vec3]) -> Option<(Vec3, Vec3)> {
    let mut best: Option<(f32, Vec3, Vec3)> = None;
    for l in sim.graph.lanes.iter().filter(|l| l.kind == LaneKind::Road && l.length > 16.0) {
        for k in 1..(l.length / 14.0) as i32 {
            let (p, d) = l.pose_at(k as f32 * 14.0);
            let (at, dir) = (crate::city::on_lane(l, p), Vec3::new(d[0], 0.0, d[1]));
            let to = flat(prey.at - at);
            let far = to.length();
            if !(50.0..100.0).contains(&far) || !unseen(cam, crate::city::on_ground(at, 1.0)) || taken.iter().any(|t| flat(*t - at).length() < 12.0) {
                continue;
            }
            // Que venga hacia ti, y mejor desde donde vas.
            let score = far * 0.3 - dir.dot(to / far) * 30.0 + to.dot(flat(prey.vel).normalize_or_zero()) * 0.4;
            if best.is_none_or(|b| score < b.0) {
                best = Some((score, at, dir));
            }
        }
    }
    best.map(|(_, at, dir)| (at, dir))
}

/// El conductor de cada patrulla.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn drive(
    mut commands: Commands,
    time: Res<Time>,
    alert: Res<Alert>,
    (chase, driving): (Res<Chase>, Res<Driving>),
    traffic: Option<Res<Traffic>>,
    spatial: SpatialQuery,
    bodies: Query<&RigidBody>,
    cam: Query<&Transform, (With<MainCamera>, Without<Pursuer>)>,
    player: Query<&Transform, (With<PlayerCharacter>, Without<Pursuer>)>,
    prey: Query<(&Transform, &LinearVelocity), (With<Vehicle>, Without<Pursuer>)>,
    others: Query<&Transform, (Or<(With<AiCar>, With<Vehicle>)>, Without<Pursuer>)>,
    mut cars: Query<(Entity, &mut Pursuer, &mut PoliceCar, &mut Transform, &mut LinearVelocity, &mut AngularVelocity, &Vehicle, &mut VehicleIntent, &mut VehicleSpec)>,
) {
    let Some(traffic) = traffic else { return };
    let dt = time.delta_secs();
    let level = alert.0.level;
    let mine = driving.0.and_then(|e| Some((e, prey.get(e).ok()?)));
    // A quién se persigue: a ti si te ven y, si no, el último sitio donde te vieron.
    let target = match (&mine, player.single()) {
        (Some((_, (t, v))), _) if chase.seen => Some(Body { at: t.translation, fwd: t.rotation * Vec3::NEG_Z, vel: v.0 }),
        (None, Ok(t)) if chase.seen => Some(Body { at: t.translation, fwd: t.rotation * Vec3::NEG_Z, vel: Vec3::ZERO }),
        _ => alert.0.last_position.map(|p| Body { at: Vec3::from_array(p), fwd: Vec3::NEG_Z, vel: Vec3::ZERO }),
    };
    let hunting = chase.seen && mine.is_some();
    // Orden estable: quien se va deja su sitio al siguiente.
    let mut order: Vec<Entity> = cars.iter().filter(|c| c.2.crew > 0 && c.2.state == CarState::Responding).map(|c| c.0).collect();
    order.sort();
    let mut taken: Vec<Vec3> = others.iter().map(|t| t.translation).chain(cars.iter().map(|c| c.3.translation)).collect();
    let mates: Vec<(Entity, Vec3)> = cars.iter().map(|c| (c.0, c.3.translation)).collect();
    for (e, mut p, mut car, mut t, mut vel, mut spin, vehicle, mut intent, mut spec) in &mut cars {
        // Va donde está: al cruzar de barrio cambian la red de calles y la de aceras.
        car.sim = crate::city::net(t.translation);
        if level > 0 && p.level != level {
            p.level = level;
            let next = patrol_spec(level).sized(spec.size_m.x, spec.size_m.z);
            // Con las ruedas pinchadas no recupera la punta.
            if spec.max_speed_ms > 20.0 {
                *spec = next;
            }
        }
        p.ram_in_s = (p.ram_in_s - dt).max(0.0);
        let parked = VehicleIntent { brake: true, ..default() };
        if car.crew == 0 || matches!(car.state, CarState::Deployed | CarState::Recalling { .. }) {
            *intent = parked;
            (p.stuck_s, p.lost_s, p.back_s) = (0.0, 0.0, 0.0);
            continue;
        }
        let me = Body { at: t.translation, fwd: t.rotation * Vec3::NEG_Z, vel: vel.0 };
        let speed = vehicle.speed_ms;
        if p.spun_s > 0.0 {
            p.spun_s -= dt;
            *intent = VehicleIntent { throttle: 0.2, steer: p.spin, handbrake: true, ..default() };
            continue;
        }
        if p.back_s > 0.0 {
            p.back_s -= dt;
            *intent = VehicleIntent { throttle: -1.0, steer: p.back_steer, ..default() };
            continue;
        }
        p.order = order.iter().position(|o| *o == e).unwrap_or(p.order);
        let sim = &traffic.0[car.sim];
        let leaving = car.state == CarState::Leaving;
        let goal = if leaving {
            // Lejos de ti, por donde sea.
            let away = flat(me.at - cam.single().map_or(me.at, |c| c.translation)).normalize_or(me.fwd);
            Body { at: me.at + away * 90.0, fwd: away, vel: Vec3::ZERO }
        } else if let Some(b) = target {
            b
        } else {
            *intent = parked;
            continue;
        };
        let gap = flat(goal.at - me.at).length();
        // Se ha quedado atrás: entra por otra calle, sin que se la vea.
        let behind = hunting && !leaving && (gap > LOST_M || p.stuck_s > 1.5) && cam.single().is_ok_and(|c| unseen(c, me.at));
        p.lost_s = if behind { p.lost_s + dt } else { 0.0 };
        if p.lost_s > LOST_S
            && let Some((at, dir)) = cam.single().ok().and_then(|c| way_in(&traffic.0[crate::city::net(goal.at)], c, &goal, &taken))
        {
            let place = crate::city::parked(at, dir, spec.rest_y_m + 0.05, crate::city::AXLE_M);
            (t.translation, t.rotation) = (place.translation, place.rotation);
            // También en el motor físico: si no, la suspensión empuja durante un paso desde el
            // sitio antiguo y el coche sale volando.
            commands.entity(e).insert((Position(t.translation), Rotation(t.rotation)));
            (vel.0, spin.0) = (dir * 12.0, Vec3::ZERO);
            (p.lost_s, p.stuck_s, p.route_in_s) = (0.0, 0.0, 0.0);
            taken.push(at);
            continue;
        }
        let mut skip = vec![e];
        skip.extend(mine.iter().map(|m| m.0));
        let filter = SpatialQueryFilter::from_excluded_entities(skip).with_mask(!FOLIAGE);
        let open = hunting && gap < DIRECT_M && {
            let from = me.at + Vec3::Y * 0.4;
            let to = goal.at.with_y(from.y) - from;
            Dir3::new(to).is_ok_and(|d| {
                spatial.cast_ray_predicate(from, d, to.length(), true, &filter, &|hit| bodies.get(hit).is_ok_and(|b| *b == RigidBody::Static)).is_none()
            })
        };
        let (aim, mut want, mut nitro) = if open {
            p.route_in_s = 0.0;
            tactic(Role::pick(p.order), &me, &goal, level, p.ram_in_s <= 0.0)
        } else {
            p.route_in_s -= dt;
            if p.route_in_s <= 0.0 {
                p.route_in_s = ROUTE_S;
                // Quien corta el paso apunta a donde vas a estar.
                let lead = if hunting && Role::pick(p.order) != Role::Ram { (gap / 30.0).min(2.5) } else { 0.6 };
                p.route = sim.road_route_from((xz(me.at), crate::city::is_below(me.at)), xz(me.fwd), (xz(goal.at + flat(goal.vel) * lead), crate::city::is_below(goal.at)), ROUTE_AHEAD_M).unwrap_or_default();
            }
            // Los puntos ya pasados sobran.
            while p.route.len() > 1 {
                let to = Vec3::new(p.route[0][0], 0.0, p.route[0][1]) - flat(me.at);
                if to.dot(me.fwd) > 2.0 || to.length() > 14.0 {
                    break;
                }
                p.route.remove(0);
            }
            let look = (speed.max(0.0) * 0.5).clamp(6.0, 20.0);
            let next = p.route.iter().map(|q| Vec3::new(q[0], 0.0, q[1])).find(|q| q.distance(flat(me.at)) > look);
            let aim = next.or_else(|| p.route.last().map(|q| Vec3::new(q[0], 0.0, q[1]))).unwrap_or(goal.at);
            let cruise = if leaving {
                11.0
            } else if hunting {
                spec.max_speed_ms
            } else {
                // Buscando donde te vieron: llega frenando.
                (2.0 * 5.0 * (gap - 8.0).max(0.0)).sqrt().min(spec.max_speed_ms * 0.7)
            };
            (aim, cruise.min(route_speed(xz(me.at), &p.route)), false)
        };
        // Sin empujarse entre ellas.
        let apart = mates.iter().filter(|(o, _)| *o != e).fold(Vec3::ZERO, |sum, (_, at)| {
            let off = flat(me.at - *at);
            let d = off.length();
            if d < MATES_M && d > 0.1 { sum + off / d * (MATES_M - d) * 1.6 } else { sum }
        });
        let mut angle = turn_to(me.fwd, flat(aim + apart - me.at));
        // Rodea lo que tenga delante: primero mira hacia donde quiere ir.
        if speed > 3.0 && angle.abs() < 1.2 {
            let reach = (4.0 + speed * 0.8).min(gap.max(6.0));
            let straight = clear_ahead(&spatial, me.at, me.fwd, angle.clamp(-0.5, 0.5), reach, &filter);
            if straight < reach {
                let base = angle.clamp(-0.5, 0.5);
                let (mut free, mut pick) = (straight, base);
                for off in [0.16f32, -0.16, 0.34, -0.34, 0.6, -0.6] {
                    let room = clear_ahead(&spatial, me.at, me.fwd, base + off, reach, &filter) - off.abs() * 6.0;
                    if room > free + 0.5 {
                        (free, pick) = (room, base + off);
                    }
                }
                angle = pick;
                nitro = false;
                want = want.min((2.0 * BRAKE_MS2 * (free - 2.0).max(0.6)).sqrt().max(6.0));
            }
        }
        let mut next = steer_to(angle, speed, want);
        next.nitro = nitro && next.throttle > 0.0 && angle.abs() < 0.25;
        // Encajada: marcha atrás girando al revés. Pegada a ti y parado tú, no.
        let pinning = hunting && gap < 6.5 && goal.vel.length() < 2.0;
        p.stuck_s = if want > 2.0 && speed.abs() < 0.8 && !pinning { p.stuck_s + dt } else { (p.stuck_s - dt * 2.0).max(0.0) };
        if p.stuck_s > 0.9 && p.back_s <= 0.0 {
            p.back_s = 1.0;
            p.back_steer = if angle >= 0.0 { -1.0 } else { 1.0 };
            // El tiempo atascada sigue contando para entrar por otra calle.
            p.stuck_s = 0.9;
        }
        *intent = next;
    }
}

/// Barra de escapar y rendición.
fn escape(
    time: Res<Time>,
    chase: Res<Chase>,
    hold: Option<Res<CooldownHold>>,
    mut alert: ResMut<Alert>,
    mut escape: ResMut<Escape>,
    wallet: Option<ResMut<Wallet>>,
    mut out: MessageWriter<Escaped>,
    mut notice: MessageWriter<Notice>,
) {
    if alert.0.level == 0 {
        if escape.peak > 0 {
            *escape = Escape::default();
        }
        return;
    }
    if escape.held {
        *escape = Escape { held: true, caught: chase.caught(), ..default() };
        return;
    }
    let dt = time.delta_secs();
    escape.peak = escape.peak.max(alert.0.level);
    escape.met |= chase.seen;
    escape.caught = chase.caught();
    if chase.seen {
        escape.away = (escape.away - dt / 2.5).max(0.0);
    } else if !hold.is_some_and(|h| h.0) {
        escape.away += dt / escape_time_s(alert.0.level);
    }
    if escape.away < 1.0 {
        return;
    }
    let (peak, met) = (escape.peak, escape.met);
    // Sin que te lleguen a ver no hay de qué escapar: la alerta se apaga sin premio.
    let reward = if met { escape_reward(peak, escape.downed) } else { 0 };
    alert.0.clear();
    *escape = Escape::default();
    if let Some(mut w) = wallet {
        w.0 = w.0.saturating_add(reward);
    }
    notice.write(Notice(if reward > 0 { format!("Has escapado de la policía: +${reward}") } else { "La policía ha dejado de buscarte".into() }));
    out.write(Escaped { peak, reward });
}

// ------------------------------------------------------------------- barra

/// Mitad de la barra que se llena: escapar o que te atrapan.
#[derive(Component, Clone, Copy, PartialEq)]
enum Fill {
    Caught,
    Away,
}

#[derive(Component)]
struct ChaseBar;

const BAR_W: f32 = 210.0;
const CAUGHT_RED: Color = Color::srgb(0.90, 0.14, 0.10);
/// Más claro que la barra: el rojo se lee mal sobre el panel oscuro.
const CAUGHT_TEXT: Color = Color::srgb(1.0, 0.56, 0.50);
const AWAY_GREEN: Color = Color::srgb(0.30, 0.78, 0.30);

fn spawn_bar(mut commands: Commands) {
    if std::env::var_os("OC_HIDE_HUD").is_some() {
        return;
    }
    let label = |text: &str, color: Color| (Text::new(text), TextFont { font_size: bevy::text::FontSize::Px(16.0), ..default() }, TextColor(color));
    commands
        .spawn((
            ChaseBar,
            Node { position_type: PositionType::Absolute, top: Val::Px(34.0), width: Val::Percent(100.0), justify_content: JustifyContent::Center, ..default() },
            Visibility::Hidden,
            ZIndex(20),
        ))
        .with_children(|root| {
            root.spawn((
                Node { align_items: AlignItems::Center, column_gap: Val::Px(12.0), padding: UiRect::axes(Val::Px(14.0), Val::Px(9.0)), border_radius: BorderRadius::all(Val::Px(8.0)), ..default() },
                BackgroundColor(Color::srgba(0.04, 0.06, 0.09, 0.78)),
            ))
            .with_children(|row| {
                row.spawn(label("TE ATRAPAN", CAUGHT_TEXT));
                for (fill, color, side) in [(Fill::Caught, CAUGHT_RED, JustifyContent::FlexEnd), (Fill::Away, AWAY_GREEN, JustifyContent::FlexStart)] {
                    row.spawn((
                        Node { width: Val::Px(BAR_W), height: Val::Px(14.0), justify_content: side, border_radius: BorderRadius::all(Val::Px(3.0)), ..default() },
                        BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.14)),
                    ))
                    .with_children(|half| {
                        half.spawn((fill, Node { width: Val::Percent(0.0), height: Val::Percent(100.0), border_radius: BorderRadius::all(Val::Px(3.0)), ..default() }, BackgroundColor(color)));
                    });
                }
                row.spawn(label("ESCAPAS", AWAY_GREEN));
            });
        });
}

fn show_bar(
    alert: Res<Alert>,
    escape: Res<Escape>,
    mut bar: Query<&mut Visibility, With<ChaseBar>>,
    mut fills: Query<(&Fill, &mut Node)>,
) {
    let Ok(mut vis) = bar.single_mut() else { return };
    let on = alert.0.level > 0 && (escape.met || escape.away > 0.0);
    vis.set_if_neq(if on { Visibility::Inherited } else { Visibility::Hidden });
    for (fill, mut node) in &mut fills {
        let k = if *fill == Fill::Caught { escape.caught } else { escape.away };
        // De medio en medio por ciento: sin rehacer la interfaz por nada.
        let want = Val::Percent((k.clamp(0.0, 1.0) * 200.0).round() / 2.0);
        if node.width != want {
            node.width = want;
        }
    }
}

fn trace(
    time: Res<Time>,
    mut wait: Local<f32>,
    alert: Res<Alert>,
    (chase, escape, driving): (Res<Chase>, Res<Escape>, Res<Driving>),
    prey: Query<(&Transform, &Vehicle), Without<Pursuer>>,
    cars: Query<(&Pursuer, &PoliceCar, &Transform, &Vehicle, &VehicleDamage)>,
) {
    if std::env::var_os("OC_PERSECUCION").is_none() {
        return;
    }
    *wait -= time.delta_secs();
    let Some((t, v)) = driving.0.and_then(|e| prey.get(e).ok()).filter(|_| *wait <= 0.0) else { return };
    *wait = 1.0;
    let each: Vec<String> = cars
        .iter()
        .map(|(p, c, at, car, dmg)| {
            format!("{:?}/{:?} {:.0} m {:.0} km/h {:.0}%{}", Role::pick(p.order), c.state, at.translation.distance(t.translation), car.speed_ms * 3.6, dmg.health * 100.0, if p.out { " fuera" } else { "" })
        })
        .collect();
    info!(
        "PERSECUCION t={:.0} nivel={} vista={} tu={:.0} km/h en ({:.0},{:.0}) atrapan={:.2} escapas={:.2} | {}",
        time.elapsed_secs(), alert.0.level, chase.seen, v.speed_ms * 3.6, t.translation.x, t.translation.z, escape.caught, escape.away, each.join(" | ")
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn body(x: f32, z: f32, speed: f32) -> Body {
        // Mirando al norte (−z).
        Body { at: Vec3::new(x, 0.85, z), fwd: Vec3::NEG_Z, vel: Vec3::NEG_Z * speed }
    }

    #[test]
    fn patrols_get_faster_with_each_star() {
        for k in 1..5 {
            assert!(patrol_spec(k + 1).max_speed_ms > patrol_spec(k).max_speed_ms);
        }
        assert!(patrol_spec(1).max_speed_ms * 3.6 > 140.0, "ya no van a 60");
        assert!(patrol_spec(5).max_speed_ms < VehicleSpec::SPORT.max_speed_ms, "en recta larga aún se le gana");
    }

    #[test]
    fn steering_turns_towards_the_target_and_slows_for_it() {
        let left = steer_to(turn_to(Vec3::NEG_Z, Vec3::new(-10.0, 0.0, -10.0)), 5.0, 30.0);
        assert!(left.steer > 0.5, "positivo, a la izquierda: {}", left.steer);
        assert_eq!(steer_to(0.0, 10.0, 30.0).throttle, 1.0);
        assert_eq!(steer_to(0.0, 30.0, 10.0).throttle, -1.0);
        assert_eq!(steer_to(1.4, 20.0, 60.0).throttle, -1.0, "hacia un lado no se va a tope");
        assert_eq!(steer_to(0.0, 0.5, 0.0).throttle, 0.0, "casi parado no mete la marcha atrás");
    }

    #[test]
    fn corners_ahead_ask_for_braking() {
        let line: Vec<[f32; 2]> = (1..20).map(|i| [0.0, -4.0 * i as f32]).collect();
        assert_eq!(route_speed([0.0, 0.0], &line), f32::INFINITY);
        let corner = |n: usize| -> Vec<[f32; 2]> {
            let end = -4.0 * n as f32;
            (1..=n).map(|i| [0.0, -4.0 * i as f32]).chain([[2.0, end - 2.8], [6.0, end - 3.5], [10.0, end - 3.5]]).collect()
        };
        let (near, far) = (route_speed([0.0, 0.0], &corner(3)), route_speed([0.0, 0.0], &corner(15)));
        assert!(near < 18.0, "esquina encima: {near}");
        assert!(far > near + 8.0, "lejos aún se corre: {far}");
    }

    #[test]
    fn one_star_follows_and_two_ram() {
        let (prey, me) = (body(0.0, 0.0, 20.0), body(0.0, 12.0, 22.0));
        let (aim, want, _) = tactic(Role::Ram, &me, &prey, 1, true);
        assert!(aim.z > prey.at.z, "se queda detrás");
        assert!(want < 26.0);
        let (aim, want, nitro) = tactic(Role::Ram, &me, &prey, 2, true);
        assert!(aim.z <= prey.at.z && want > 30.0 && nitro, "a por él");
    }

    #[test]
    fn blockers_brake_once_ahead_and_flankers_swerve_in() {
        let prey = body(0.0, 0.0, 20.0);
        let (_, want, _) = tactic(Role::Block, &body(0.5, -8.0, 24.0), &prey, 3, true);
        assert!(want < 20.0, "delante frena: {want}");
        let (_, want, _) = tactic(Role::Block, &body(2.5, 10.0, 24.0), &prey, 3, true);
        assert!(want > 30.0, "detrás, adelanta: {want}");
        // A la derecha y a su altura: el punto queda a la izquierda del suyo.
        let me = body(2.6, 0.5, 20.0);
        let (aim, ..) = tactic(Role::Flank(1), &me, &prey, 3, true);
        assert!(aim.x < prey.at.x, "volantazo: {aim}");
        let (aim, ..) = tactic(Role::Flank(1), &me, &prey, 3, false);
        assert!(aim.x > prey.at.x, "se separa para volver a dar: {aim}");
    }

    #[test]
    fn a_side_tap_on_the_tail_spins_them_but_a_shunt_does_not() {
        let car = Transform::default();
        // A su derecha y por detrás del centro, viniendo hacia ella.
        assert_eq!(loses_grip(&car, Vec3::new(1.9, 0.0, 1.8), Vec3::new(-4.0, 0.0, 0.0)), Some(-1.0));
        assert_eq!(loses_grip(&car, Vec3::new(-1.9, 0.0, 1.8), Vec3::new(4.0, 0.0, 0.0)), Some(1.0));
        assert_eq!(loses_grip(&car, Vec3::new(1.9, 0.0, -1.8), Vec3::new(-4.0, 0.0, 0.0)), None, "por delante no");
        assert_eq!(loses_grip(&car, Vec3::new(1.9, 0.0, 1.8), Vec3::new(4.0, 0.0, 0.0)), None, "se aleja");
        assert_eq!(loses_grip(&car, Vec3::new(0.0, 0.0, 4.5), Vec3::new(0.0, 0.0, -8.0)), None, "por detrás solo empuja");
    }

    #[test]
    fn escaping_pays_more_the_harder_it_was() {
        assert!(escape_reward(1, 0) >= 100);
        for k in 1..5 {
            assert!(escape_reward(k + 1, 0) > escape_reward(k, 0));
            assert!(escape_time_s(k + 1) > escape_time_s(k));
        }
        assert!(escape_reward(3, 2) > escape_reward(3, 0));
    }

    /// Fuera de la vista el tiempo que toca: se rinden, pagan y la alerta queda a 0.
    #[test]
    fn staying_out_of_sight_ends_the_chase() {
        use bevy::time::TimeUpdateStrategy;
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(TimeUpdateStrategy::ManualDuration(std::time::Duration::from_millis(100)))
            .init_resource::<Chase>()
            .init_resource::<Escape>()
            .init_resource::<Alert>()
            .insert_resource(Wallet(100))
            .add_message::<Escaped>()
            .add_message::<Notice>()
            .add_systems(Update, escape);
        for i in 0..3 {
            app.world_mut().resource_mut::<Alert>().0.report(i, [0.0; 3]);
        }
        app.world_mut().resource_mut::<Chase>().seen = true;
        for _ in 0..400 {
            app.update();
        }
        assert_eq!(app.world().resource::<Alert>().0.level, 3, "a la vista no se escapa");
        app.world_mut().resource_mut::<Chase>().seen = false;
        let mut n = 0;
        while app.world().resource::<Alert>().0.level > 0 && n < 1000 {
            app.update();
            n += 1;
        }
        assert!((n as f32 * 0.1 - escape_time_s(3)).abs() < 1.0, "{} s", n as f32 * 0.1);
        assert_eq!(app.world().resource::<Wallet>().0, 100 + escape_reward(3, 0));
    }
}
