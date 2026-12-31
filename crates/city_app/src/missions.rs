//! Encargos cortos, para ganar dinero. Hay tres sitios donde los dan, con su número en el minimapa;
//! se aceptan con E dentro del aro. Los sitios los pone cada ciudad (`jobs` en `city.toml`).
//!
//! 1. **Reparto**: recoger un deportivo aparcado y llevarlo a otro punto. Se cobra según cómo llegue.
//! 2. **Contrarreloj**: una vuelta pasando por todos los aros. Oro, plata o bronce.
//! 3. **Aguantar**: dos minutos con cinco estrellas sin que te cojan.
//!
//! Se pierden si se acaba el tiempo, te matan, te detienen o el coche queda destrozado. Con la
//! policía buscándote no te dan ninguno.
//!
//! Depuración declarada: `OC_ENCARGO=1|2|3` empieza ese encargo a los 3 s.

use crate::blast::Wreck;
use crate::city;
use crate::driving::VehicleDamage;
use crate::hud::Wallet;
use crate::marker::{spawn_marker, Blip, Marker};
use crate::player::{Driving, Notice};
use crate::pursuit::Escape;
use crate::respawn::RespawnGrace;
use crate::shop::Counter;
use crate::traffic::{park_car, unseen, CarLook, CarLooks, Traffic};
use crate::witness::Alert;
use avian3d::prelude::*;
use bevy::prelude::*;
use city_physics::character::PlayerCharacter;
use city_physics::vehicle::{Vehicle, VehicleSpec};
use city_sim::traffic::{LaneGraph, LaneKind, TrafficSim, VEHICLE_LENGTH_M, VEHICLE_WIDTH_M};

#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub enum Job {
    Delivery,
    Race,
    Survive,
}

impl Job {
    pub const ALL: [Self; 3] = [Self::Delivery, Self::Race, Self::Survive];

    pub fn name(self) -> &'static str {
        match self {
            Self::Delivery => "Reparto",
            Self::Race => "Contrarreloj",
            Self::Survive => "Aguantar",
        }
    }
    pub fn pitch(self) -> &'static str {
        match self {
            Self::Delivery => "lleva un deportivo a su dueño; cuanto más entero, más cobras",
            Self::Race => "una vuelta contra el reloj",
            Self::Survive => "aguanta dos minutos con cinco estrellas",
        }
    }
    /// Dónde lo dan y radio del aro (m).
    pub fn place(self) -> Option<(Vec3, f32)> {
        let jobs = &city::current().file.jobs;
        let (at, radius) = match self {
            Self::Delivery => (jobs.delivery, 1.6),
            // Hay que ir en coche.
            Self::Race => (jobs.race.as_ref().map(|r| r.at), 3.6),
            Self::Survive => (jobs.survive, 1.6),
        };
        at.map(|p| (city::spot(p, 0.02), radius))
    }
}

const TINT: Color = Color::srgb(1.0, 0.80, 0.22);
const GOAL_TINT: Color = Color::srgb(0.36, 0.95, 0.48);
/// Velocidad media (m/s) de cada medalla.
const MEDAL_MS: [f32; 3] = [16.5, 13.0, 9.0];
const MEDALS: [(&str, u32); 3] = [("oro", 600), ("plata", 350), ("bronce", 150)];
pub const SURVIVE_S: f32 = 120.0;
const SURVIVE_REWARD: u32 = 1500;
/// Para ir a recoger el coche (s).
const PICKUP_S: f32 = 100.0;
/// Fuera del coche, en un encargo que se hace en coche (s).
const ON_FOOT_S: f32 = 12.0;

/// Mejor vuelta (s), para el guardado.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq)]
pub struct BestLap(pub Option<f32>);

/// Encargo en marcha.
#[derive(Resource, Debug, Default)]
pub struct Mission(pub Option<Running>);

#[derive(Debug)]
pub struct Running {
    pub job: Job,
    pub left_s: f32,
    pub clock_s: f32,
    /// Coche del reparto.
    car: Option<Entity>,
    /// Aro al que hay que ir ahora.
    goal: Option<Entity>,
    /// Sitios que faltan, del último al primero.
    todo: Vec<Vec3>,
    /// Aros de la contrarreloj.
    rings: usize,
    /// Metros de recorrido, para el tiempo y el precio.
    length_m: f32,
    on_foot_s: f32,
    /// Lo ha dejado quien juega.
    given_up: bool,
}

impl Running {
    /// Coche del reparto.
    pub fn car(&self) -> Option<Entity> {
        self.car
    }

    /// Aro al que hay que ir ahora.
    pub fn goal(&self) -> Option<Entity> {
        self.goal
    }

    /// Se deja: se pierde sin cobrar.
    pub fn give_up(&mut self) {
        self.given_up = true;
    }
}

/// Petición de empezar un encargo sin estar en su sitio, con las mismas condiciones.
#[derive(Resource, Debug, Clone, Copy)]
pub struct JobRequest(pub Job);

/// Coche de un encargo terminado: se retira cuando ya no lo usas ni lo ves.
#[derive(Component)]
struct Returned;

#[derive(Component)]
struct MissionText;

pub struct MissionsPlugin;

impl Plugin for MissionsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Mission>()
            .init_resource::<BestLap>()
            .add_systems(Startup, (open_jobs, spawn_text))
            .add_systems(Update, (offer, run, show, take_back).chain().run_if(crate::hud::not_paused));
    }
}

fn open_jobs(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    for (job, letter) in Job::ALL.into_iter().zip(['1', '2', '3']) {
        let Some((at, radius)) = job.place() else { continue };
        let e = spawn_marker(&mut commands, &mut meshes, &mut materials, at, radius, Blip { letter, tint: TINT, guide: false });
        commands.entity(e).insert(job);
    }
}

fn spawn_text(mut commands: Commands) {
    if std::env::var_os("OC_HIDE_HUD").is_some() {
        return;
    }
    commands
        .spawn((Node { position_type: PositionType::Absolute, top: Val::Px(84.0), width: Val::Percent(100.0), justify_content: JustifyContent::Center, ..default() }, ZIndex(20)))
        .with_child((
            MissionText,
            Text::new(""),
            TextFont { font_size: bevy::text::FontSize::Px(18.0), ..default() },
            TextColor(Color::srgb(0.98, 0.95, 0.82)),
            Node { padding: UiRect::axes(Val::Px(14.0), Val::Px(8.0)), border_radius: BorderRadius::all(Val::Px(8.0)), ..default() },
            BackgroundColor(Color::srgba(0.04, 0.06, 0.09, 0.78)),
            Visibility::Hidden,
        ));
}

fn sim_at(traffic: &Traffic, p: Vec3) -> &TrafficSim {
    &traffic.0[city::net(p)]
}

/// Metros por la calle de `a` a `b`; si no hay camino, en línea recta y un poco más.
fn road_m(sim: &TrafficSim, a: Vec3, b: Vec3) -> f32 {
    let straight = (b - a).with_y(0.0);
    let dir = straight.normalize_or(Vec3::X);
    sim.road_route_from(([a.x, a.z], city::is_below(a)), [dir.x, dir.z], ([b.x, b.z], city::is_below(b)), 900.0).map_or(straight.length() * 1.4, |r| r.len() as f32 * city_sim::traffic::ROUTE_STEP_M)
}

/// Junto al bordillo, fuera del carril: sitios donde aparcar, con el sentido de la marcha.
fn kerbs(graph: &LaneGraph) -> Vec<(Vec3, Vec3)> {
    let mut out = Vec::new();
    for l in graph.lanes.iter().filter(|l| l.kind == LaneKind::Road && l.length > 24.0 && !l.below) {
        for i in 1..(l.length / 12.0) as i32 {
            let (c, d) = l.pose_at(i as f32 * 12.0);
            let (dir, right) = (Vec3::new(d[0], 0.0, d[1]), Vec3::new(-d[1], 0.0, d[0]));
            let center = Vec3::new(c[0], 0.0, c[1]);
            let at = center + right * (l.room[1] + 2.3);
            // Junto a un puente no hay bordillo: está el aire, el río o la calle de debajo.
            if [center, at, at + right * 1.5].iter().any(|p| city::current().deck(p.x, p.z).is_some()) {
                continue;
            }
            out.push((city::on_ground(at, 0.0), dir));
        }
    }
    out
}

/// Uno de `spots` a entre `near` y `far` m de `from`, distinto cada vez según `seed`.
fn pick(spots: &[(Vec3, Vec3)], from: Vec3, near: f32, far: f32, seed: u32, free: impl Fn(Vec3, Vec3) -> bool) -> Option<(Vec3, Vec3)> {
    let ok: Vec<_> = spots.iter().filter(|(p, _)| (near..far).contains(&p.distance(from))).collect();
    let n = ok.len();
    (0..n).map(|i| *ok[(seed as usize).wrapping_mul(7919).wrapping_add(i * 31) % n]).find(|(p, d)| free(*p, *d))
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn offer(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    mut commands: Commands,
    mut mission: ResMut<Mission>,
    mut counter: ResMut<Counter>,
    (driving, traffic, mut alert, mut escape): (Res<Driving>, Option<Res<Traffic>>, ResMut<Alert>, ResMut<Escape>),
    (mut meshes, mut materials, looks): (ResMut<Assets<Mesh>>, ResMut<Assets<StandardMaterial>>, Option<ResMut<CarLooks>>),
    spatial: SpatialQuery,
    player: Query<&Transform, With<PlayerCharacter>>,
    cars: Query<&Transform, With<Vehicle>>,
    mut jobs: Query<(&Job, &Marker, &Transform, &mut Visibility)>,
    mut notice: MessageWriter<Notice>,
    (mut said, mut forced, asked): (Local<Option<Job>>, Local<bool>, Option<Res<JobRequest>>),
) {
    for (.., mut vis) in &mut jobs {
        vis.set_if_neq(if mission.0.is_some() { Visibility::Hidden } else { Visibility::Inherited });
    }
    counter.offer = false;
    if mission.0.is_some() {
        return;
    }
    let car = driving.0.and_then(|e| cars.get(e).ok());
    let Some(me) = car.or(player.single().ok()).map(|t| t.translation) else { return };
    let demo = std::env::var("OC_ENCARGO").ok().and_then(|v| v.parse::<usize>().ok()).and_then(|n| Job::ALL.get(n.wrapping_sub(1)).copied()).filter(|_| !*forced && time.elapsed_secs() > 3.0);
    let here = jobs.iter().find(|(_, m, t, _)| m.holds(t, me)).map(|(j, ..)| *j);
    if here != *said {
        *said = here;
        if let Some(job) = here {
            notice.write(Notice(format!("E: {}: {}", job.name(), job.pitch())));
        }
    }
    counter.offer = here.is_some();
    if asked.is_some() {
        commands.remove_resource::<JobRequest>();
    }
    let Some(job) = demo.or(asked.map(|j| j.0)).or(here.filter(|_| keys.just_pressed(KeyCode::KeyE))) else { return };
    *forced |= demo.is_some();
    if alert.0.level > 0 && demo.is_none() {
        notice.write(Notice("Con la policía buscándote, nadie te da trabajo".into()));
        return;
    }
    if job == Job::Race && car.is_none() && demo.is_none() {
        notice.write(Notice("Contrarreloj: ven con un coche".into()));
        return;
    }
    let Some(traffic) = traffic else { return };
    let mut run = Running { job, left_s: 0.0, clock_s: 0.0, car: None, goal: None, todo: Vec::new(), rings: 0, length_m: 0.0, on_foot_s: 0.0, given_up: false };
    match job {
        Job::Delivery => {
            let Some(mut looks) = looks else { return };
            let spots: Vec<_> = traffic.0.iter().flat_map(|s| kerbs(&s.graph)).collect();
            let seed = (time.elapsed_secs() * 1000.0) as u32;
            // Con sitio de sobra y sin nada en medio.
            let body = Collider::cuboid(VEHICLE_WIDTH_M + 0.5, 0.8, VEHICLE_LENGTH_M + 0.6);
            let free = |p: Vec3, d: Vec3| spatial.shape_intersections(&body, p + city::up(p), city::parked(p, d, 0.0, city::AXLE_M).rotation, &SpatialQueryFilter::default()).is_empty();
            let Some((from, dir)) = pick(&spots, me, 70.0, 170.0, seed, free) else {
                notice.write(Notice("Ahora mismo no hay ningún coche que llevar".into()));
                return;
            };
            // Entrega en la misma red de calles, para que haya camino.
            let near: Vec<_> = spots.iter().filter(|(p, _)| city::net(*p) == city::net(from)).copied().collect();
            let Some((to, _)) = pick(&near, from, 130.0, 260.0, seed / 7 + 3, |_, _| true) else { return };
            let (e, _) = park_car(&mut commands, &mut looks, &mut materials, VehicleSpec::SPORT, CarLook { color: if seed % 2 == 0 { 4 } else { 8 }, id: seed as usize % 100 }, None, from + Vec3::Y * 0.15, dir);
            run.car = Some(e);
            run.length_m = road_m(sim_at(&traffic, from), from, to);
            run.left_s = PICKUP_S;
            run.todo = vec![to + Vec3::Y * 0.02];
            run.goal = Some(spawn_marker(&mut commands, &mut meshes, &mut materials, from + Vec3::Y * 0.02, 3.2, Blip { letter: 'C', tint: GOAL_TINT, guide: true }));
        }
        Job::Race => {
            let (Some((start, _)), Some(race)) = (job.place(), &city::current().file.jobs.race) else { return };
            let sim = sim_at(&traffic, start);
            let mut stops: Vec<Vec3> = race
                .lap
                .iter()
                .filter_map(|p| {
                    let (lane, s, _) = sim.nearest_road_point(*p)?;
                    let c = sim.graph.lane(lane).pose_at(s).0;
                    Some(city::spot(c, 0.02))
                })
                .collect();
            run.length_m = std::iter::once(&start).chain(&stops).zip(&stops).map(|(a, b)| road_m(sim, *a, *b)).sum();
            run.left_s = run.length_m / MEDAL_MS[2];
            stops.reverse();
            run.rings = stops.len();
            run.todo = stops;
        }
        Job::Survive => {
            run.left_s = SURVIVE_S;
            escape.held = true;
            for i in 0..5 {
                alert.0.report(u64::MAX - i, me.to_array());
            }
            alert.0.level = 5;
        }
    }
    notice.write(Notice(format!("{}: ¡en marcha!", job.name())));
    info!("ENCARGO {:?}: {:.0} m, {:.0} s", job, run.length_m, run.left_s);
    mission.0 = Some(run);
}

/// Medalla de una vuelta de `length_m` en `clock_s`: 0 oro, 1 plata, 2 bronce.
fn medal(length_m: f32, clock_s: f32) -> Option<usize> {
    MEDAL_MS.iter().position(|v| clock_s <= length_m / v)
}

/// Lo que se cobra por el reparto según los metros y la salud con la que llega.
fn delivery_pay(length_m: f32, health: f32) -> u32 {
    ((180.0 + length_m * 0.9) * (0.25 + 0.75 * health.clamp(0.0, 1.0)) / 10.0).round() as u32 * 10
}

enum End {
    Won(String, u32),
    Lost(&'static str),
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn run(
    time: Res<Time>,
    mut commands: Commands,
    mut mission: ResMut<Mission>,
    (mut wallet, mut best, mut alert, mut escape): (ResMut<Wallet>, ResMut<BestLap>, ResMut<Alert>, ResMut<Escape>),
    (driving, grace): (Res<Driving>, Option<Res<RespawnGrace>>),
    (mut meshes, mut materials): (ResMut<Assets<Mesh>>, ResMut<Assets<StandardMaterial>>),
    player: Query<&Transform, With<PlayerCharacter>>,
    cars: Query<(&Transform, &Vehicle, &VehicleDamage, Has<Wreck>)>,
    goals: Query<(&Marker, &Transform)>,
    bank: Option<Res<crate::sound::SoundBank>>,
    mut notice: MessageWriter<Notice>,
) {
    let Some(m) = &mut mission.0 else { return };
    let dt = time.delta_secs();
    m.left_s -= dt;
    m.clock_s += dt;
    let car = driving.0.and_then(|e| cars.get(e).ok());
    let Some(me) = car.map(|c| c.0).or(player.single().ok()).map(|t| t.translation) else { return };
    // Reaparecer (muerte o detención) acaba con cualquier encargo.
    let fell = grace.is_some_and(|g| g.is_changed() && g.left_s > 3.5) && m.clock_s > 0.2;
    let inside = |goal: Option<Entity>| goal.and_then(|g| goals.get(g).ok()).is_some_and(|(k, t)| k.holds(t, me));
    let mut next = |m: &mut Running, commands: &mut Commands, letter: char, radius: f32| {
        if let Some(old) = m.goal.take() {
            commands.entity(old).despawn();
        }
        if let Some(at) = m.todo.pop() {
            m.goal = Some(spawn_marker(commands, &mut meshes, &mut materials, at, radius, Blip { letter, tint: GOAL_TINT, guide: true }));
        }
    };
    let end = if fell {
        Some(End::Lost("te han cogido"))
    } else if m.given_up {
        Some(End::Lost("lo has dejado"))
    } else {
        match m.job {
            Job::Delivery => {
                let it = m.car.and_then(|e| cars.get(e).ok());
                let aboard = m.car.is_some() && driving.0 == m.car;
                m.on_foot_s = if aboard { 0.0 } else { m.on_foot_s + dt };
                match it {
                    // El coche tarda un fotograma en aparecer.
                    None if m.clock_s < 1.0 => None,
                    None => Some(End::Lost("el coche ya no existe")),
                    Some((_, _, d, wreck)) if wreck || d.health <= 0.05 => Some(End::Lost("el coche está destrozado")),
                    Some((_, v, d, _)) => {
                        if aboard && !m.todo.is_empty() {
                            // Subido: ahora, a entregarlo.
                            next(m, &mut commands, 'E', 4.5);
                            m.left_s = 22.0 + m.length_m / 11.0;
                            notice.write(Notice("Llévalo a la E del mapa".into()));
                            None
                        } else if aboard && inside(m.goal) && v.speed_ms.abs() < 2.0 {
                            Some(End::Won(format!("Coche entregado al {:.0} %", d.health * 100.0), delivery_pay(m.length_m, d.health)))
                        } else {
                            None
                        }
                    }
                }
            }
            Job::Race => {
                if m.goal.is_none() && !m.todo.is_empty() {
                    next(m, &mut commands, '>', 6.0);
                }
                m.on_foot_s = if car.is_some() { 0.0 } else { m.on_foot_s + dt };
                if m.on_foot_s > ON_FOOT_S {
                    Some(End::Lost("la vuelta se hace en coche"))
                } else if car.is_some() && inside(m.goal) {
                    next(m, &mut commands, '>', 6.0);
                    m.goal.is_none().then(|| {
                        let (medal, pay) = MEDALS[medal(m.length_m, m.clock_s).unwrap_or(2)];
                        let record = best.0.is_none_or(|b| m.clock_s < b);
                        if record {
                            best.0 = Some(m.clock_s);
                        }
                        End::Won(format!("{:.1} s, {medal}{}", m.clock_s, if record { ", tu mejor vuelta" } else { "" }), pay)
                    })
                } else {
                    None
                }
            }
            Job::Survive => {
                alert.0.level = 5;
                (m.left_s <= 0.0).then(|| End::Won("Has aguantado".into(), SURVIVE_REWARD))
            }
        }
    };
    let end = end.or_else(|| (m.left_s <= 0.0).then_some(End::Lost("se acabó el tiempo")));
    let Some(end) = end else { return };
    if m.job == Job::Survive {
        escape.held = false;
        // Ganado, la policía se retira; perdido, ya lo hace quien te detiene.
        alert.0.clear();
    }
    if let Some(g) = m.goal {
        commands.entity(g).despawn();
    }
    if let Some(e) = m.car.filter(|e| cars.contains(*e)) {
        commands.entity(e).insert(Returned);
    }
    match end {
        End::Won(what, pay) => {
            wallet.0 = wallet.0.saturating_add(pay);
            if let Some(bank) = &bank {
                bank.play_coins(&mut commands);
            }
            notice.write(Notice(format!("{what}: +${pay}")));
            info!("ENCARGO ganado: {what}, {pay} $");
        }
        End::Lost(why) => {
            notice.write(Notice(format!("{}: perdido, {why}", m.job.name())));
            info!("ENCARGO perdido: {why}");
        }
    }
    mission.0 = None;
}

fn clock(s: f32) -> String {
    let s = s.max(0.0);
    format!("{}:{:02}", s as u32 / 60, s as u32 % 60)
}

/// Qué hay que hacer ahora, arriba en el centro.
fn show(mission: Res<Mission>, best: Res<BestLap>, driving: Res<Driving>, mut text: Query<(&mut Text, &mut Visibility), With<MissionText>>) {
    let Ok((mut text, mut vis)) = text.single_mut() else { return };
    let want = mission.0.as_ref().map(|m| {
        let what = match m.job {
            Job::Delivery if m.car == driving.0 => "entrega el coche en la E".into(),
            Job::Delivery if m.todo.is_empty() => "vuelve al coche".into(),
            Job::Delivery => "recoge el deportivo en la C".into(),
            Job::Race => {
                let done = m.rings - m.todo.len() - m.goal.is_some() as usize;
                format!("aro {done} de {} - {:.1} s{}", m.rings, m.clock_s, best.0.map_or(String::new(), |b| format!(" (mejor {b:.1})")))
            }
            Job::Survive => "que no te cojan".into(),
        };
        format!("{}: {what} - quedan {}", m.job.name(), clock(m.left_s))
    });
    vis.set_if_neq(if want.is_some() { Visibility::Inherited } else { Visibility::Hidden });
    if let Some(want) = want
        && text.0 != want
    {
        text.0 = want;
    }
}

fn take_back(mut commands: Commands, driving: Res<Driving>, cam: Query<&Transform, With<crate::player::MainCamera>>, cars: Query<(Entity, &Transform), With<Returned>>) {
    let Ok(cam) = cam.single() else { return };
    for (e, t) in &cars {
        if driving.0 != Some(e) && unseen(cam, t.translation) && t.translation.distance(cam.translation) > 45.0 {
            commands.entity(e).despawn();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::time::TimeUpdateStrategy;
    use std::time::Duration;

    /// La ciudad entera sin coches.
    fn empty_streets() -> Traffic {
        Traffic((0..city::current().networks.len()).map(|n| TrafficSim::new(LaneGraph::network(city::current(), n), 0, 7)).collect())
    }

    fn at(job: Job) -> Vec3 {
        job.place().expect("la ciudad de las pruebas tiene los tres encargos").0
    }

    fn app() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, TransformPlugin, bevy::asset::AssetPlugin::default(), bevy::mesh::MeshPlugin, PhysicsPlugins::default()))
            .init_asset::<StandardMaterial>()
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<Driving>()
            .init_resource::<Alert>()
            .init_resource::<Escape>()
            .init_resource::<Counter>()
            .init_resource::<RespawnGrace>()
            .insert_resource(Wallet(0))
            .insert_resource(empty_streets())
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(0.1)))
            .add_message::<Notice>()
            .add_plugins(MissionsPlugin);
        app.finish();
        app.cleanup();
        app
    }

    /// Coche del jugador, quieto y sin física, en `at`.
    fn car(app: &mut App, at: Vec3) -> Entity {
        let e = app.world_mut().spawn((Vehicle::default(), VehicleDamage::default(), VehicleSpec::SPORT, Transform::from_translation(at))).id();
        app.insert_resource(Driving(Some(e)));
        app.update();
        e
    }

    fn accept(app: &mut App) {
        app.update();
        app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(KeyCode::KeyE);
        app.update();
        app.world_mut().resource_mut::<ButtonInput<KeyCode>>().reset_all();
    }

    fn goal(app: &App) -> Option<Vec3> {
        let g = app.world().resource::<Mission>().0.as_ref()?.goal?;
        Some(app.world().get::<Transform>(g)?.translation)
    }

    #[test]
    fn a_lap_through_every_ring_pays_by_time() {
        let mut app = app();
        let me = car(&mut app, at(Job::Race));
        accept(&mut app);
        let (mut rings, lap) = (0, city::current().file.jobs.race.as_ref().unwrap().lap.len());
        app.update();
        while let Some(at) = goal(&app) {
            app.world_mut().get_mut::<Transform>(me).unwrap().translation = at;
            app.update();
            app.update();
            rings += 1;
            assert!(rings <= lap, "no acaba nunca");
        }
        assert_eq!(rings, lap);
        assert!(app.world().resource::<Mission>().0.is_none());
        assert_eq!(app.world().resource::<Wallet>().0, MEDALS[0].1);
        assert!(app.world().resource::<BestLap>().0.is_some());
    }

    #[test]
    fn surviving_keeps_five_stars_and_then_calls_them_off() {
        let mut app = app();
        app.world_mut().spawn((PlayerCharacter, Transform::from_translation(at(Job::Survive))));
        accept(&mut app);
        assert!(app.world().resource::<Escape>().held);
        for _ in 0..(SURVIVE_S / 0.1) as usize - 5 {
            app.update();
            assert_eq!(app.world().resource::<Alert>().0.level, 5);
        }
        (0..12).for_each(|_| app.update());
        assert!(app.world().resource::<Mission>().0.is_none());
        assert_eq!(app.world().resource::<Alert>().0.level, 0);
        assert!(!app.world().resource::<Escape>().held);
        assert_eq!(app.world().resource::<Wallet>().0, SURVIVE_REWARD);
    }

    #[test]
    fn dying_or_running_out_of_time_loses_the_job() {
        for die in [true, false] {
            let mut app = app();
            app.world_mut().spawn((PlayerCharacter, Transform::from_translation(at(Job::Survive))));
            accept(&mut app);
            (0..10).for_each(|_| app.update());
            if die {
                app.world_mut().resource_mut::<RespawnGrace>().start();
            } else {
                let mut m = app.world_mut().resource_mut::<Mission>();
                let m = m.0.as_mut().unwrap();
                (m.job, m.left_s) = (Job::Race, 0.05);
            }
            (0..3).for_each(|_| app.update());
            assert!(app.world().resource::<Mission>().0.is_none());
            assert_eq!(app.world().resource::<Wallet>().0, 0);
        }
    }

    #[test]
    fn leaving_a_job_never_pays() {
        for job in Job::ALL {
            let mut app = app();
            app.world_mut().spawn((PlayerCharacter, Transform::from_translation(at(Job::Survive))));
            app.update();
            app.insert_resource(Mission(Some(Running { job, left_s: 50.0, clock_s: 5.0, car: None, goal: None, todo: Vec::new(), rings: 0, length_m: 0.0, on_foot_s: 0.0, given_up: false })));
            app.world_mut().resource_mut::<Mission>().0.as_mut().unwrap().give_up();
            app.update();
            assert!(app.world().resource::<Mission>().0.is_none(), "{job:?}");
            assert_eq!(app.world().resource::<Wallet>().0, 0, "{job:?}");
        }
    }

    /// Lo que pide `crate::mcp`: lejos del aro, pero con las mismas condiciones.
    #[test]
    fn a_job_can_be_asked_for_from_anywhere() {
        let far = at(Job::Survive) + Vec3::X * 60.0;
        let mut app = app();
        app.world_mut().spawn((PlayerCharacter, Transform::from_translation(far)));
        app.update();
        app.insert_resource(JobRequest(Job::Race));
        app.update();
        assert!(app.world().resource::<Mission>().0.is_none(), "a pie no hay contrarreloj");
        assert!(!app.world().contains_resource::<JobRequest>(), "no se queda pendiente");
        app.insert_resource(JobRequest(Job::Survive));
        app.update();
        assert_eq!(app.world().resource::<Mission>().0.as_ref().map(|m| m.job), Some(Job::Survive));
    }

    #[test]
    fn no_work_while_the_police_are_after_you() {
        let mut app = app();
        app.world_mut().resource_mut::<Alert>().0.report(1, [0.0; 3]);
        app.world_mut().spawn((PlayerCharacter, Transform::from_translation(at(Job::Survive))));
        accept(&mut app);
        assert!(app.world().resource::<Mission>().0.is_none());
    }

    #[test]
    fn pay_follows_care_distance_and_time() {
        assert!(delivery_pay(400.0, 1.0) > delivery_pay(400.0, 0.4));
        assert!(delivery_pay(500.0, 1.0) > delivery_pay(200.0, 1.0));
        assert_eq!(medal(800.0, 40.0), Some(0));
        assert_eq!(medal(800.0, 60.0), Some(1));
        assert_eq!(medal(800.0, 200.0), None);
    }

    #[test]
    fn there_are_kerbs_to_park_near_every_job() {
        let spots: Vec<_> = empty_streets().0.iter().flat_map(|s| kerbs(&s.graph)).collect();
        for seed in 0..40 {
            let (from, _) = pick(&spots, at(Job::Delivery), 70.0, 170.0, seed, |_, _| true).expect("sitio");
            assert!(pick(&spots, from, 130.0, 260.0, seed, |_, _| true).is_some());
        }
    }
}
