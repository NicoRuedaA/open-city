//! Policía en el juego (Fase 3).
//!
//! **Respuesta (decisiones 2.35 y 2.37).** Con alerta de nivel N acuden N coches
//! ([`PoliceCar`]), con [`AGENTS_PER_CAR`] agentes cada uno: aparecen en un carril fuera de la
//! vista (a `witness_sight_radius_m` o más de la última posición denunciada) y circulan como
//! vehículos prioritarios del tráfico (`city_sim::traffic`: hasta 60 km/h y sin detenerse en los
//! semáforos). Al llegar aparcan y los agentes bajan y buscan a pie por las parcelas cercanas. Si
//! la alerta baja, sobran coches: sus agentes vuelven a él y el coche se va, sin sirena, y
//! desaparece fuera de la vista del jugador. Hasta que llega el primer coche, la alerta no baja
//! ([`CooldownHold`]).
//!
//! **Persecución (decisión 2.36).** Con alerta, cada [`SEE_PERIOD_S`] se comprueba qué agentes y
//! qué coches con su dotación a bordo ven al jugador (a `witness_sight_radius_m` o menos, con línea
//! de visión). Mientras alguno le ve, la alerta no baja y su posición pasa a ser la última
//! conocida: los agentes a pie van hacia él y los coches en camino fijan su destino en él. Si
//! ninguno le ve, todos van a la última posición vista y empieza la cuenta atrás.
//!
//! **Detención (decisiones 2.36 y 2.37).** A pie: un agente a [`ARREST_RANGE_M`] o menos durante
//! [`ARREST_TIME_S`]. En coche: con el coche del jugador a menos de [`CAR_STOPPED_MS`] durante
//! [`ARREST_TIME_S`] y un agente o un coche de policía a [`CAR_ARREST_RANGE_M`] o menos. En los
//! dos casos la alerta vuelve a 0, los agentes vuelven a sus coches y el jugador reaparece a pie en
//! [`RespawnPoint`]. Con el coche en marcha no pueden detenerle. Si huye en coche, las patrullas
//! dejan el tráfico y le persiguen como coches físicos, a más velocidad y embistiéndole
//! (`crate::pursuit`): entonces la detención pide [`PINNED_TIME_S`] y basta con ir casi parado
//! ([`PINNED_MS`]), porque los empujones no dejan el coche quieto del todo.
//!
//! Los agentes usan la navegación y el movimiento de los peatones (`crate::pedestrian`) y avatar de policía (`crate::rocketbox`).
//!
//! **Plaza (MVP GTA punto 2).** La respuesta vale en las dos simulaciones de
//! tráfico: distrito generado (0) y Plaça d'Espanya (1), según dónde esté la
//! última posición denunciada. En la plaza no hay red peatonal de parcelas,
//! así que los agentes a pie van en línea recta (búsqueda alrededor del
//! centro, persecución directa al ver al jugador, vuelta al coche). La línea
//! de visión en la plaza no la tapan los edificios importados: provisional,
//! declarado. Con 3+ estrellas los coches apuntan a un punto de
//! interceptación por delante del sospechoso, no a su posición.
//!
//! **Reacciones (MVP GTA punto 4).** Con el sospechoso a la vista los
//! agentes no se dispersan buscando al azar: los dos más cercanos cierran
//! hasta distancia de detención y el resto le rodea en posiciones repartidas
//! alrededor, a una distancia que crece con las estrellas
//! ([`standoff_m`]: con 5 mantienen 9 m en vez de amontonarse encima).
//! Mirando al sospechoso cuando llegan a su posición. Sin verle, buscan
//! alrededor de la última posición conocida en un radio acotado
//! ([`search_radius_m`], antes el radio de vista entero: se alejaban).
//! Llegar a cada posición es por la red peatonal en el distrito
//! ([`NavRequest::ToNearest`], sin atravesar paredes; recta solo en el
//! tramo final con línea de visión) y esquivando vehículos al caminar
//! (`crate::pedestrian`). Con 3+ estrellas y el sospechoso a pie o parado,
//! las patrullas también se reparten en anillo alrededor en vez de apuntar
//! todas al mismo punto. La policía no huye de disparos ni explosiones:
//! mantiene posiciones y sigue cerrando. Desde tres estrellas dispara
//! (`crate::police_fire`).
//!
//! Depuración declarada: `OC_SIN_DETENCION=1` no detiene, para capturas.

use crate::driving::KnockedDown;
use crate::city;
use crate::parcel::AssetsRoot;
use city_render::breakable::Vida;
use city_render::car_models::{RealCar, RealCars};
use std::collections::HashMap;
use crate::pedestrian::{foot, release_door, NavRequest, NavService, Pedestrian, Task, HALF_HEIGHT};
use crate::player::{Driving, MainCamera, Notice};
use crate::traffic::{AiCar, Traffic, CAR_HEIGHT};
use crate::witness::{Alert, CooldownHold, WitnessConfig};
use avian3d::prelude::{Collider, ColliderDisabled, LinearVelocity, RigidBody, RigidBodyDisabled};
use bevy::prelude::*;
use city_physics::character::{PlayerCharacter, FLOAT_HEIGHT_M};
use city_physics::vehicle::VehicleSpec;
use city_physics::vehicle::{Vehicle, CHASSIS_SIZE_M};
use city_sim::traffic::{VEHICLE_LENGTH_M, VEHICLE_WIDTH_M};
use city_sim::witness::{EYE_HEIGHT_M, MAX_ALERT_LEVEL};
use city_stream::DoorHolds;

/// Distancia de detención a pie (m) y tiempo seguido en condición de detención (s). Aprobados el
/// 2026-12-18 (decisión 2.36).
pub const ARREST_RANGE_M: f32 = 1.5;
pub const ARREST_TIME_S: f32 = 2.0;
/// Detención en coche: velocidad por debajo de la que el coche del jugador cuenta como parado
/// (m/s) y distancia entre el agente o el coche de policía y el coche del jugador (m). Aprobados el
/// 2026-12-18 (decisión 2.37).
pub const CAR_STOPPED_MS: f32 = 1.0;
pub const CAR_ARREST_RANGE_M: f32 = 3.0;
/// Con patrullas embistiendo: velocidad por debajo de la que cuentas como parado (m/s) y tiempo
/// hasta la detención (s).
pub const PINNED_MS: f32 = 2.5;
pub const PINNED_TIME_S: f32 = 3.0;
/// Tiempo parado en el coche antes de que la dotación baje (s): un golpe no es rendirse.
const STAYS_STILL_S: f32 = 2.0;
/// Desnivel máximo entre agente y jugador para la detención (m): misma planta.
const ARREST_DY_M: f32 = 1.0;
/// Periodo de la comprobación de visión del jugador (s). Detalle técnico: la línea de visión se
/// calcula en el hilo de navegación.
pub const SEE_PERIOD_S: f32 = 0.2;
/// Desnivel máximo para ir hacia el jugador en línea recta (m); mayor, por la red peatonal.
const DIRECT_CHASE_DY_M: f32 = 0.5;
/// Agentes por coche (decisión 2.37; nivel N: N coches, 2N agentes, como en la decisión 2.35).
pub const AGENTS_PER_CAR: u32 = 2;
/// Velocidad de los agentes a pie (m/s), a la carrera. Provisional, aprobado el 2026-12-18
/// (decisión 2.35).
pub const POLICE_SPEED: f32 = 3.0;
/// Detalles técnicos: los agentes bajan si el jugador (a pie, o con el coche parado) está a esta
/// distancia del coche o menos (m); vuelven al coche si el jugador se aleja en coche más de
/// [`RECALL_RANGE_M`]; el destino del coche se rehace si el objetivo se mueve más de
/// [`RETARGET_M`].
const DISMOUNT_RANGE_M: f32 = 10.0;
/// Con el sospechoso a pie (o su última posición) a esta distancia, la patrulla
/// frena donde está y la dotación baja (m). Antes tenía que alcanzar su punto
/// exacto y, si otra lo ocupaba, daba vueltas a la manzana sin parar.
const DEPLOY_RANGE_M: f32 = 25.0;
/// Antes 30 m: la dotación tardaba en volver al coche y reanudar la
/// persecución en coche cuando el sospechoso huía conduciendo.
const RECALL_RANGE_M: f32 = 20.0;
const RETARGET_M: f32 = 5.0;

/// Radio de búsqueda a pie alrededor de la última posición conocida (m),
/// según estrellas. Antes se buscaba en todo el radio de vista (60 m) y
/// los agentes se alejaban del sospechoso.
pub fn search_radius_m(level: u8) -> f32 {
    12.0 + 3.0 * level.min(MAX_ALERT_LEVEL) as f32
}

/// Distancia del anillo de agentes que cubren alrededor del sospechoso a
/// la vista (m), según estrellas: a más estrellas, más distancia de
/// seguridad mantienen mientras los dos más cercanos cierran a detener.
pub fn standoff_m(level: u8) -> f32 {
    match level {
        0 | 1 => 2.5,
        2 => 3.5,
        3 => 5.0,
        4 => 7.0,
        _ => 9.0,
    }
}

/// Posiciones del anillo: repartidas por igual alrededor de `center` a
/// `radius_m`, en el mismo orden angular que las orientaciones actuales
/// (`bearings`, rad) para que nadie cruce por delante de otro a su puesto.
pub fn ring_slots(center: Vec3, radius_m: f32, bearings: &[f32]) -> Vec<Vec3> {
    if bearings.is_empty() {
        return Vec::new();
    }
    let base = bearings[0];
    bearings
        .iter()
        .enumerate()
        .map(|(i, _)| {
            let ang = base + i as f32 * std::f32::consts::TAU / bearings.len() as f32;
            center + Vec3::new(ang.cos() * radius_m, 0.0, ang.sin() * radius_m)
        })
        .collect()
}
/// Puestos a cubierto: detrás de cada coche parado (`centro`, orientación y
/// medidas) respecto al sospechoso, dos por coche. Ni encima de él ni lejos.
pub fn cover_points(suspect: Vec3, cars: &[(Vec3, Quat, Vec2)]) -> Vec<Vec3> {
    let mut out = Vec::new();
    for (at, rot, size) in cars {
        let to = (*at - suspect).with_y(0.0);
        let d = to.length();
        if !(5.0..COVER_REACH_M).contains(&d) {
            continue;
        }
        let away = to / d;
        let local = rot.inverse() * away;
        // Hasta dónde llega la chapa por ese lado.
        let reach = size.x * local.x.abs() + size.y * local.z.abs();
        let side = Vec3::Y.cross(away);
        out.extend([-0.55, 0.55].map(|k| suspect.with_y(0.0) + away * (d + reach + 0.6) + side * k));
    }
    out
}
/// Hasta qué distancia del sospechoso se busca un coche tras el que ponerse (m).
const COVER_REACH_M: f32 = 20.0;
/// Separación mínima entre agentes (m).
const AGENT_GAP_M: f32 = 0.95;

/// Altura de los ojos de la dotación sobre la calzada (m). Detalle técnico.
const CAR_EYE_HEIGHT_M: f32 = 1.2;
/// Periodo del destello de las luces (s). Detalle técnico.
const FLASH_PERIOD_S: f32 = 0.25;

/// Pies del jugador al reaparecer tras una detención.
#[derive(Resource, Debug, Clone, Copy)]
pub struct RespawnPoint(pub Vec3);

/// Estado de la persecución.
#[derive(Resource, Debug, Default)]
pub struct Chase {
    /// Algún agente o coche ve al jugador (última comprobación).
    pub seen: bool,
    /// Tiempo seguido en condición de detención (s).
    pub arrest_s: f32,
    /// La última vez que le vieron huía en coche.
    pub fleeing_by_car: bool,
    /// Detenciones (para pruebas y avisos).
    pub arrests: u32,
    /// Hay patrullas físicas persiguiéndole.
    pub pinned: bool,
    /// Tiempo seguido parado en el coche (s).
    pub still_s: f32,
}

impl Chase {
    fn arrest_time_s(&self) -> f32 {
        if self.pinned { PINNED_TIME_S } else { ARREST_TIME_S }
    }
    /// Lo cerca que está la detención [0, 1].
    pub fn caught(&self) -> f32 {
        (self.arrest_s / self.arrest_time_s()).clamp(0.0, 1.0)
    }
}

#[derive(Component, Debug, Default)]
pub struct Police {
    /// Ha llegado a la zona (ha bajado del coche o terminado su primera ruta) o ha visto al jugador.
    pub arrived: bool,
    /// Ve al jugador (última comprobación).
    pub sees_player: bool,
    /// Coche al que pertenece.
    pub car: Option<Entity>,
    /// Última posición asignada alrededor del sospechoso (pies), para no
    /// repedir ruta de navegación cada fotograma.
    slot: Option<[f32; 3]>,
    /// Espera antes de repedir ruta a su posición (s).
    repath_in: f32,
}

/// Parada este rato (s) y a esta distancia del sospechoso (m), la dotación baja y sigue a pie.
const BLOCKED_S: f32 = 5.0;
const ON_FOOT_M: f32 = 60.0;
/// Lo que tarda en salir el relevo de una patrulla sin nadie vivo (s).
const REINFORCE_S: f32 = 20.0;
/// Patrullas a la vez, contando las vacías.
const MAX_PATROLS: usize = 9;
/// Distancia a la que se retira una patrulla sin nadie vivo (m).
const ABANDONED_M: f32 = 45.0;

/// Fase de un coche de policía.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CarState {
    /// En camino con la dotación a bordo (o persiguiendo al coche del jugador).
    Responding,
    /// Aparcado; la dotación busca a pie.
    Deployed,
    /// Esperando a que la dotación vuelva; después se va (`leave`) o vuelve a ponerse en camino.
    Recalling { leave: bool },
    /// Se va, sin sirena; desaparece fuera de la vista del jugador.
    Leaving,
}

#[derive(Component, Debug)]
pub struct PoliceCar {
    /// Vehículo de la simulación de tráfico.
    pub vehicle: u32,
    /// Simulación en la que circula: 0 distrito, 1 plaza.
    pub sim: usize,
    pub state: CarState,
    /// Agentes vivos de la dotación, a bordo o fuera. Sin nadie, el coche se queda donde está.
    pub crew: u32,
    /// Agentes que han bajado y aún no han vuelto.
    pub crew_out: Vec<Entity>,
    /// Ya no circula en el tráfico: es un coche físico (`crate::pursuit`).
    pub physical: bool,
    /// Destino fijado (x, z).
    target: Option<[f32; 2]>,
    /// Segundos esperando a que vuelva la dotación o, sin nadie vivo, desde la última baja.
    recall_s: f32,
}

impl PoliceCar {
    /// Recién salida hacia `target` (x, z) con la dotación completa.
    pub fn sent(vehicle: u32, sim: usize, target: [f32; 2]) -> Self {
        Self { vehicle, sim, state: CarState::Responding, crew: AGENTS_PER_CAR, crew_out: Vec::new(), physical: false, target: Some(target), recall_s: 0.0 }
    }
    /// Fuera de servicio: sin dotación, el coche se queda donde está y al rato sale el relevo.
    pub fn put_out(&mut self) {
        self.crew = 0;
        self.recall_s = 0.0;
    }
}

/// Luz del puente de luces. Las dos son azules y se turnan (`first`: la que abre).
#[derive(Component)]
struct Beacon {
    first: bool,
}

/// Luz que echa el puente sobre la calle: un solo foco por patrulla, que salta de un lado al
/// otro con el destello. Cuánta hay no cambia: solo de dónde viene.
#[derive(Component)]
struct BeaconGlow([Transform; 2]);

/// Luz del puente (lm) y hasta dónde llega (m).
const GLOW_LM: f32 = 2_200_000.0;
const GLOW_REACH_M: f32 = 18.0;

/// Desde cada luz hacia su lado, algo adelante y al suelo: el techo de la patrulla queda detrás.
fn glow_from(lamps: [Vec3; 2]) -> [Transform; 2] {
    lamps.map(|at| {
        let side = at.x.signum();
        let at = at + Vec3::new(side * 0.25, 0.10, 0.0);
        Transform::from_translation(at).looking_to(Vec3::new(side, -0.42, -0.45), Vec3::Y)
    })
}

fn beacon_glow(lamps: [Vec3; 2]) -> impl Bundle {
    let from = glow_from(lamps);
    (
        BeaconGlow(from),
        SpotLight { color: Color::srgb(0.10, 0.32, 1.0), intensity: 0.0, range: GLOW_REACH_M, radius: 0.1, inner_angle: 0.6, outer_angle: 1.35, shadow_maps_enabled: false, ..default() },
        from[0],
    )
}

#[derive(Resource)]
pub struct CarVisual {
    kit: city_render::car::CarKit,
    real: Option<RealCars>,
    real_paint: HashMap<String, Handle<StandardMaterial>>,
    plain: bool,
    /// `OC_POLICIA_MODELO`: siempre esa patrulla.
    forced: Option<RealCar>,
    lamp: Handle<Mesh>,
    pod: Handle<Mesh>,
    bar: Handle<Mesh>,
    white: Handle<StandardMaterial>,
    black: Handle<StandardMaterial>,
    /// Apagada y encendida.
    lamps: [Handle<StandardMaterial>; 2],
}

/// Grupos de patrullas (docs/COCHES.md) para esas estrellas, por orden de preferencia.
pub(crate) fn patrol_groups(level: u8) -> [String; 2] {
    [format!("policia_{}", level.clamp(1, 5)), "policia".into()]
}

impl CarVisual {
    #[cfg(test)]
    fn blank() -> Self {
        Self {
            kit: city_render::car::CarKit::new(&mut default(), &mut default()),
            real: None,
            real_paint: default(),
            plain: true,
            forced: None,
            lamp: default(),
            pod: default(),
            bar: default(),
            white: default(),
            black: default(),
            lamps: default(),
        }
    }

    fn resolve(&self, groups: &[String], seed: usize) -> Option<RealCar> {
        let real = self.real.as_ref().filter(|_| !self.plain)?;
        self.forced.clone().or_else(|| groups.iter().find_map(|g| real.pick(g, None, seed)))
    }

    fn spawn_from(&self, p: &mut ChildSpawnerCommands, groups: &[String], seed: usize) {
        if let (Some(real), Some(kind)) = (self.real.as_ref(), self.resolve(groups, seed)) {
            if let Some(paint) = self.real_paint.get(kind.name()) {
                real.spawn(p, &kind, paint, 0.0);
                let beacons = real.beacons(&kind);
                if beacons.len() >= 2 {
                    for (first, at) in [(true, beacons[0]), (false, beacons[1])] {
                        p.spawn((Beacon { first }, Mesh3d(self.pod.clone()), MeshMaterial3d(self.lamps[0].clone()), Transform::from_translation(at)));
                    }
                    p.spawn(beacon_glow([beacons[0], beacons[1]]));
                }
                return;
            }
        }
        use city_render::car::{CarKit, CarModel};
        self.kit.spawn(p, CarModel::Suv, &self.white, true);
        let y = CarKit::roof_y(CarModel::Suv);
        p.spawn((Mesh3d(self.bar.clone()), MeshMaterial3d(self.black.clone()), Transform::from_xyz(0.0, y + 0.03, 0.2)));
        for (first, x) in [(true, -0.30), (false, 0.30)] {
            p.spawn((Beacon { first }, Mesh3d(self.lamp.clone()), MeshMaterial3d(self.lamps[0].clone()), Transform::from_xyz(x, y + 0.10, 0.2)));
        }
        p.spawn(beacon_glow([-0.30, 0.30].map(|x| Vec3::new(x, y + 0.10, 0.2))));
    }

    /// Cuelga la patrulla con su puente de luces. Origen a [`CAR_HEIGHT`]/2 del suelo.
    pub fn spawn(&self, p: &mut ChildSpawnerCommands, level: u8, seed: usize) {
        self.spawn_from(p, &patrol_groups(level), seed);
    }

    /// Patrulla para un control de carretera: ligera a 3 estrellas, pesada a 4–5.
    pub fn spawn_roadblock(&self, p: &mut ChildSpawnerCommands, level: u8, seed: usize) {
        self.spawn_from(p, &roadblock_groups(level), seed);
    }

    /// `spec` con las medidas del modelo que saldrá con esos grupos y ese número.
    pub fn fit(&self, spec: VehicleSpec, groups: &[String], seed: usize) -> VehicleSpec {
        self.resolve(groups, seed).and_then(|kind| self.real.as_ref()?.size(&kind)).map_or(spec, |s| spec.sized(s.x, s.z))
    }
}

/// Grupos de los que salen las patrullas de un control, por orden.
pub fn roadblock_groups(level: u8) -> [String; 2] {
    let group = if level >= 4 { "policia_control_pesado" } else { "policia_control" };
    [group.into(), "policia".into()]
}

pub struct PolicePlugin;

impl Plugin for PolicePlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<Notice>()
            .init_resource::<Chase>()
            .add_systems(Update, (casualties, dispatch, look_for_player, chase, position_agents, keep_apart, drive_cars, arrest.run_if(not(resource_exists::<crate::diag::EscenaPrueba>)).run_if(|| std::env::var_os("OC_SIN_DETENCION").is_none()), retire, flash).chain().run_if(crate::hud::not_paused).run_if(crate::diag::ia_encendida));
    }
}

fn searching(p: &Pedestrian) -> bool {
    matches!(p.task, Task::Search { .. })
}

/// Cuerpo de un agente muerto. Ya no es [`Police`]: ni ve, ni detiene, ni cuenta.
#[derive(Component, Debug)]
pub struct DeadOfficer;

/// Bajas: el muerto sale de su dotación, y su patrulla no lo repone.
#[allow(clippy::type_complexity)]
fn casualties(
    mut commands: Commands,
    mut holds: ResMut<DoorHolds>,
    mut fallen: Query<(Entity, &mut Pedestrian, &Police, &Vida), With<KnockedDown>>,
    mut cars: Query<&mut PoliceCar>,
) {
    for (e, mut p, pol, vida) in &mut fallen {
        if vida.hp > 0.0 {
            continue;
        }
        release_door(&mut p, &mut holds);
        if let Some(mut car) = pol.car.and_then(|c| cars.get_mut(c).ok()) {
            car.crew_out.retain(|x| *x != e);
            car.crew = car.crew.saturating_sub(1);
            car.recall_s = 0.0;
        }
        commands.entity(e).remove::<Police>().insert(DeadOfficer);
    }
}

/// Va a quedarse (no se va ni vuelve para irse).
fn staying(c: &PoliceCar) -> bool {
    !matches!(c.state, CarState::Leaving | CarState::Recalling { leave: true })
}

fn xz(v: Vec3) -> [f32; 2] {
    [v.x, v.z]
}

/// Punto de acera más cercano a la puerta derecha del coche (pies): la calzada no es parte de la
/// red peatonal (`city_sim::pednav::street_input`).
fn side_point(t: &Transform) -> [f32; 3] {
    door_point(t, 1.0)
}

/// Como [`side_point`], por la puerta derecha (`side` 1) o izquierda (−1).
fn door_point(t: &Transform, side: f32) -> [f32; 3] {
    let right = t.rotation * Vec3::X;
    let p = t.translation + right * side * (VEHICLE_WIDTH_M / 2.0 + 0.6);
    let p = [p.x, city::ground(p), p.z];
    if city::is_free(t.translation) {
        // Distrito libre: sin red peatonal de parcelas; junto al coche.
        return p;
    }
    // Margen: radio del agente y 0,2 m.
    city_sim::pednav::nearest_walkway(city::walk_district(), p, crate::pedestrian::AGENT.radius + 0.2).unwrap_or(p)
}

/// A esta distancia de la carrocería el agente que vuelve ya sube (m).
const BOARD_GAP_M: f32 = 1.6;
/// En el distrito los agentes no pisan la calzada: suben desde el bordillo (m).
const BOARD_FROM_SIDEWALK_M: f32 = 2.6;
/// Lo que espera la patrulla a quien no consigue volver.
const RECALL_MAX_S: f32 = 20.0;
/// Parada tanto tiempo de camino, la patrulla está atascada.
const PATROL_STUCK_S: f32 = 20.0;

/// Ordena a la dotación de un coche que vuelva a él.
fn recall_crew(car: &PoliceCar, car_t: &Transform, police: &mut Query<(Entity, &mut Pedestrian, &mut Police, &Transform)>, holds: &mut DoorHolds) {
    for e in &car.crew_out {
        if let Ok((_, mut p, ..)) = police.get_mut(*e) {
            release_door(&mut p, holds);
            p.task = Task::Return { to: side_point(car_t), sent: false };
            p.next = p.route.len();
            p.rest_s = 0.0;
        }
    }
}

/// Pasa el coche a esperar a su dotación (o a irse, si no hay nadie fuera).
fn recall(car: &mut PoliceCar, leave: bool, traffic: &mut Traffic) {
    if car.crew == 0 {
        // No queda quien conduzca.
        return;
    }
    car.recall_s = 0.0;
    car.state = if car.crew_out.is_empty() && leave { CarState::Leaving } else { CarState::Recalling { leave } };
    if car.state == CarState::Leaving {
        traffic.0[car.sim].set_emergency(car.vehicle, false);
        traffic.0[car.sim].clear_destination(car.vehicle);
    }
}

#[allow(clippy::too_many_arguments)]
fn dispatch(
    mut commands: Commands,
    alert: Res<Alert>,
    cfg: Option<Res<WitnessConfig>>,
    traffic: Option<ResMut<Traffic>>,
    service: Res<NavService>,
    mut hold: ResMut<CooldownHold>,
    mut holds: ResMut<DoorHolds>,
    mut notice: MessageWriter<Notice>,
    chase_state: Res<Chase>,
    (mut last_reports, mut told): (Local<u32>, Local<usize>),
    mut reached: Local<bool>,
    visual: Option<Res<CarVisual>>,
    (meshes, materials, assets, root): (
        Option<ResMut<Assets<Mesh>>>,
        Option<ResMut<Assets<StandardMaterial>>>,
        Option<Res<AssetServer>>,
        Option<Res<AssetsRoot>>,
    ),
    mut cars: Query<(Entity, &mut PoliceCar, &Transform)>,
    mut police: Query<(Entity, &mut Pedestrian, &mut Police, &Transform)>,
) {
    let (Some(cfg), Some(mut traffic)) = (cfg, traffic) else { return };
    let radius_m = cfg.0.sight_m;
    let a = &alert.0;
    if a.level == 0 {
        *told = 0;
    }
    if visual.is_none() {
        if let (Some(mut meshes), Some(mut materials)) = (meshes, materials) {
            let lamp = |m: &mut Assets<StandardMaterial>, c: Color, e: LinearRgba| m.add(StandardMaterial { base_color: c, emissive: e, ..default() });
            let kit = city_render::car::CarKit::new(&mut meshes, &mut materials);
            kit.note_lamps(&mut commands);
            let mut real_paint = HashMap::new();
            let real = assets.as_deref().map(|srv| {
                let (mut loaded, notes) = RealCars::load(root.as_deref().map_or(std::path::Path::new("assets"), |r| &r.0), &city::current().root, true, srv, &mut materials);
                notes.iter().for_each(|n| warn!("{n}"));
                for kind in loaded.all().collect::<Vec<_>>() {
                    loaded.ready(&kind, &mut commands, &mut materials);
                    let paint = loaded.paint(&kind, kind.0.file.tint(0, [1.0; 3]), &mut materials);
                    real_paint.insert(kind.name().to_owned(), paint);
                }
                loaded
            });
            let forced = std::env::var("OC_POLICIA_MODELO").ok().and_then(|n| real.as_ref()?.named(&n));
            commands.insert_resource(CarVisual {
                kit,
                real,
                real_paint,
                plain: std::env::var_os("OC_SIN_MODELOS").is_some(),
                forced,
                lamp: meshes.add(Cuboid::new(0.42, 0.11, 0.22)),
                pod: meshes.add(Cuboid::new(0.28, 0.055, 0.12)),
                bar: meshes.add(Cuboid::new(1.10, 0.035, 0.26)),
                white: materials.add(city_render::car::car_paint(0.90, 0.91, 0.93)),
                black: materials.add(Color::srgb(0.06, 0.06, 0.07)),
                lamps: [
                    lamp(&mut materials, Color::srgb(0.05, 0.14, 0.45), LinearRgba::BLACK),
                    // Más luz y la cámara la quema: el azul sale blanco.
                    lamp(&mut materials, Color::srgb(0.02, 0.08, 1.0), LinearRgba::rgb(0.05, 0.55, 14.0)),
                ],
            });
        }
    }
    // Llegadas de los agentes a pie: primera ruta de búsqueda terminada.
    for (_, p, mut pol, _) in &mut police {
        if !pol.arrived && searching(&p) && p.placed && !p.pending && p.next >= p.route.len() && !p.route.is_empty() {
            pol.arrived = true;
        }
    }
    // La alerta no baja hasta que llega el primer coche (o alguien ve al jugador), ni mientras
    // alguien le ve.
    *reached = a.level > 0
        && (*reached || chase_state.seen || cars.iter().any(|(_, c, _)| c.state == CarState::Deployed) || police.iter().any(|(_, p, pol, _)| searching(p) && pol.arrived));
    hold.0 = a.level > 0 && (chase_state.seen || !*reached);
    let moved = a.last_position.is_some() && a.reports != *last_reports;
    *last_reports = a.reports;
    let Some(center) = a.last_position else {
        // Sin alerta: todos se van.
        for (_, mut c, t) in &mut cars {
            if staying(&c) {
                recall_crew(&c, t, &mut police, &mut holds);
                recall(&mut c, true, &mut traffic);
            }
        }
        return;
    };
    if moved {
        // Denuncia nueva: los agentes a pie van a ella; si queda lejos, vuelven al coche.
        for (_, mut c, t) in &mut cars {
            match c.state {
                CarState::Deployed if t.translation.with_y(0.0).distance(Vec3::new(center[0], 0.0, center[2])) > radius_m => {
                    recall_crew(&c, t, &mut police, &mut holds);
                    recall(&mut c, false, &mut traffic);
                }
                CarState::Deployed => {
                    for e in &c.crew_out {
                        if let Ok((e, mut p, _, pt)) = police.get_mut(*e) {
                            if searching(&p) {
                                p.task = Task::Search { center, radius_m: search_radius_m(a.level), first: true };
                                if p.placed && city::is_free(pt.translation) {
                                    // Distrito libre: van en línea recta (`walk`). El hilo de rutas solo conoce el
                                    // otro distrito: sin respuesta suya, se quedaban invisibles.
                                    p.next = p.route.len();
                                    p.rest_s = 0.0;
                                } else if p.placed && !p.pending {
                                    if let Some(req) = p.request(e, Some(foot(pt))) {
                                        p.pending = true;
                                        let _ = service.tx.send(req);
                                    }
                                }
                            }
                        }
                    }
                }
                _ => {}
            }
        }
    }
    // Tráfico de la zona denunciada.
    let sim_idx = city::net(center.into());
    let under = city::is_below(center.into());
    // Coches de otra red de calles: se retiran; la respuesta es local.
    for (_, mut c, t) in &mut cars {
        if c.sim != sim_idx && !c.physical && staying(&c) {
            recall_crew(&c, t, &mut police, &mut holds);
            recall(&mut c, true, &mut traffic);
        }
    }
    let wanted = (a.level.min(MAX_ALERT_LEVEL)) as usize;
    let active: Vec<Entity> = cars.iter().filter(|(_, c, _)| staying(c) && (c.physical || c.sim == sim_idx) && (c.crew > 0 || c.recall_s < REINFORCE_S)).map(|(e, ..)| e).collect();
    // Con muchas patrullas vacías por la calle no cabe otra: esperan a que se retiren.
    let wanted = wanted.min(active.len() + MAX_PATROLS.saturating_sub(cars.iter().count()));
    if active.len() < wanted {
        let mut n = 0;
        for _ in active.len()..wanted {
            let Some(id) = traffic.0[sim_idx].spawn_emergency_for([center[0], center[2]], under, radius_m) else { break };
            traffic.0[sim_idx].set_destination_at(id, [center[0], center[2]], under);
            let size = visual.as_ref().map(|vis| vis.fit(VehicleSpec::CAR.sized(VEHICLE_WIDTH_M, VEHICLE_LENGTH_M), &patrol_groups(a.level), id as usize).size_m);
            let size = size.unwrap_or(Vec3::new(VEHICLE_WIDTH_M, 0.0, VEHICLE_LENGTH_M));
            traffic.0[sim_idx].resize(id, size.z, size.x);
            let v = traffic.0[sim_idx].vehicles[traffic.0[sim_idx].index_of(id).unwrap()];
            let (c, d) = traffic.0[sim_idx].pose(&v);
            let mut e = commands.spawn((
                Name::new(format!("coche de policía {id}")),
                AiCar { sim: sim_idx, id: id as usize, y: CAR_HEIGHT / 2.0, stealable: false },
                PoliceCar::sent(id, sim_idx, [center[0], center[2]]),
                RigidBody::Kinematic,
                Collider::cuboid(size.x, CAR_HEIGHT, size.z),
                crate::traffic::ride(traffic.0[sim_idx].graph.lane(v.lane), c, d, CAR_HEIGHT / 2.0),
                Visibility::default(),
            ));
            if let Some(vis) = visual.as_ref() {
                e.with_children(|p| vis.spawn(p, a.level, id as usize));
            }
            n += 1;
        }
        // Reponer un coche perdido no es noticia: solo si vienen más.
        if n > 0 && active.len() + n > *told {
            *told = active.len() + n;
            notice.write(Notice(format!("Policía en camino: {} coches", *told)));
        }
    } else if active.len() > wanted {
        // Sobran: se van los últimos en llegar que tengan quien conduzca.
        let manned: Vec<Entity> = active.iter().copied().filter(|e| cars.get(*e).is_ok_and(|(_, c, _)| c.crew > 0)).collect();
        for e in manned.iter().rev().take(active.len() - wanted) {
            if let Ok((_, mut c, t)) = cars.get_mut(*e) {
                recall_crew(&c, t, &mut police, &mut holds);
                recall(&mut c, true, &mut traffic);
            }
        }
    }
}

/// Centro del jugador o, si conduce, del vehículo; si conduce; y su velocidad.
fn suspect(
    player: &Query<&Transform, (With<PlayerCharacter>, Without<Police>, Without<Vehicle>, Without<PoliceCar>)>,
    driving: Option<&Driving>,
    vehicles: &Query<(&Transform, Option<&LinearVelocity>), (With<Vehicle>, Without<Police>, Without<PlayerCharacter>, Without<PoliceCar>)>,
) -> Option<(Vec3, bool, Vec3)> {
    match driving.and_then(|d| d.0) {
        Some(v) => vehicles.get(v).ok().map(|(t, vel)| (t.translation, true, vel.map_or(Vec3::ZERO, |v| v.0))),
        None => player.single().ok().map(|t| (t.translation, false, Vec3::ZERO)),
    }
}

#[allow(clippy::too_many_arguments)]
fn look_for_player(
    time: Res<Time>,
    mut acc: Local<f32>,
    alert: Res<Alert>,
    cfg: Option<Res<WitnessConfig>>,
    service: Res<NavService>,
    driving: Option<Res<Driving>>,
    player: Query<&Transform, (With<PlayerCharacter>, Without<Police>, Without<Vehicle>, Without<PoliceCar>)>,
    vehicles: Query<(&Transform, Option<&LinearVelocity>), (With<Vehicle>, Without<Police>, Without<PlayerCharacter>, Without<PoliceCar>)>,
    police: Query<(Entity, &Pedestrian, &Transform), (With<Police>, Without<KnockedDown>)>,
    cars: Query<(Entity, &PoliceCar, &Transform)>,
    mut state: ResMut<Chase>,
) {
    let Some(cfg) = cfg else { return };
    if alert.0.level == 0 {
        *acc = 0.0;
        return;
    }
    *acc += time.delta_secs();
    if *acc < SEE_PERIOD_S {
        return;
    }
    *acc = 0.0;
    let Some((target, ..)) = suspect(&player, driving.as_deref(), &vehicles) else { return };
    let mut eyes: Vec<(Entity, [f32; 3])> = police
        .iter()
        .filter(|(_, p, _)| p.placed && searching(p))
        .map(|(e, _, t)| {
            let f = foot(t);
            (e, [f[0], f[1] + EYE_HEIGHT_M, f[2]])
        })
        .collect();
    // Coches con la dotación a bordo.
    eyes.extend(cars.iter().filter(|(_, c, _)| c.state == CarState::Responding).map(|(e, _, t)| (e, city::on_ground(t.translation, CAR_EYE_HEIGHT_M).to_array())));
    // Las paredes de las casas del decorado tapan: desde la calle solo se ve por la puerta.
    eyes.retain(|(_, eye)| city::in_sight(*eye, target.to_array()));
    if eyes.is_empty() {
        // Nadie vivo que mire, o hay una pared por medio: le han perdido de vista.
        state.seen = false;
    } else {
        let _ = service.tx.send(NavRequest::SeePlayer { target: target.to_array(), sight_m: cfg.0.sight_m, eyes });
    }
}

fn chase(
    service: Res<NavService>,
    cfg: Option<Res<WitnessConfig>>,
    mut alert: ResMut<Alert>,
    mut state: ResMut<Chase>,
    mut holds: ResMut<DoorHolds>,
    mut police: Query<(Entity, &mut Pedestrian, &mut Police, &Transform)>,
) {
    if cfg.is_none() {
        return;
    }
    let Ok(rx) = service.seen_rx.lock() else { return };
    while let Ok(r) = rx.try_recv() {
        let was_seen = state.seen;
        state.seen = !r.seen.is_empty() && alert.0.level > 0;
        let target_foot = [r.target[0], r.target[1] - FLOAT_HEIGHT_M, r.target[2]];
        for (e, mut p, mut pol, _) in &mut police {
            pol.sees_player = r.seen.contains(&e);
            if !searching(&p) {
                continue;
            }
            if state.seen {
                // La búsqueda pasa a la posición del jugador; el movimiento
                // (cerrar, rodear, mantener distancia) lo pone
                // `position_agents` cada fotograma.
                p.task = Task::Search { center: target_foot, radius_m: search_radius_m(alert.0.level), first: true };
                if pol.sees_player {
                    pol.arrived = true;
                }
            } else if was_seen {
                // Le han perdido de vista: todos a la última posición conocida.
                if let Some(c) = alert.0.last_position {
                    p.task = Task::Search { center: c, radius_m: search_radius_m(alert.0.level), first: true };
                }
                if !p.pending {
                    release_door(&mut p, &mut holds);
                    p.next = p.route.len();
                    p.rest_s = 0.0;
                }
            }
        }
        if state.seen {
            alert.0.sighting(target_foot);
        }
    }
}

/// Corriendo se apunta solo para tirar, y de cerca: de lejos no daría a nada y
/// nadie corre media calle con los brazos estirados.
fn aims_on_the_run(level: u8, distance_m: f32) -> bool {
    level >= crate::police_fire::MIN_LEVEL && distance_m < 15.0
}

/// Con el sospechoso a la vista, posiciones alrededor de él (punto 4):
/// los dos agentes más cercanos cierran hasta distancia de detención; el
/// resto le rodea a [`standoff_m`] según estrellas, mirándole al llegar.
/// Sin verle no toca nada (sigue la búsqueda acotada). Si el sospechoso
/// huye en coche, los agentes a pie mantienen posición y le miran (la
/// vuelta al coche y la persecución en coche son de `drive_cars`); la
/// evitación de vehículos al caminar impide que el coche les atraviese.
#[allow(clippy::too_many_arguments)]
fn position_agents(
    time: Res<Time>,
    alert: Res<Alert>,
    state: Res<Chase>,
    service: Res<NavService>,
    mut holds: ResMut<DoorHolds>,
    driving: Option<Res<Driving>>,
    player: Query<&Transform, (With<PlayerCharacter>, Without<Police>, Without<Vehicle>, Without<PoliceCar>)>,
    vehicles: Query<(&Transform, Option<&LinearVelocity>), (With<Vehicle>, Without<Police>, Without<PlayerCharacter>, Without<PoliceCar>)>,
    parked: Query<(&Transform, &Collider, Option<&PoliceCar>, Option<&LinearVelocity>), (Or<(With<PoliceCar>, With<Vehicle>)>, Without<Police>, Without<PlayerCharacter>)>,
    mut police: Query<(Entity, &mut Pedestrian, &mut Police, &mut Transform, Option<&mut crate::weapon::Sidearm>), Without<KnockedDown>>,
) {
    let level = alert.0.level;
    let target = suspect(&player, driving.as_deref(), &vehicles);
    for (_, p, pol, t, arm) in &mut police {
        if let Some(mut arm) = arm {
            // Desde dos estrellas, pistola en mano; apuntan al verle.
            arm.drawn = level >= 2 && searching(&p);
            let far = target.map_or(f32::MAX, |(at, ..)| at.distance(t.translation));
            arm.aim = arm.drawn && state.seen && pol.sees_player && (!p.moving() || aims_on_the_run(level, far));
        }
    }
    if level == 0 || !state.seen {
        return;
    }
    let Some((suspect_pos, in_car, suspect_vel)) = target else { return };
    let dt = time.delta_secs();
    let suspect_foot = suspect_pos - Vec3::Y * FLOAT_HEIGHT_M;
    let driving_fast = in_car && suspect_vel.with_y(0.0).length() >= CAR_STOPPED_MS;
    // Agentes en búsqueda y colocados, por distancia al sospechoso.
    let mut agents: Vec<(Entity, f32)> = police
        .iter()
        .filter(|(_, p, ..)| p.placed && searching(p))
        .map(|(e, _, _, t, _)| (e, t.translation.with_y(0.0).distance(suspect_pos.with_y(0.0))))
        .collect();
    agents.sort_by(|a, b| a.1.total_cmp(&b.1));
    let arresters = if agents.len() <= 2 { agents.len() } else { 2 };
    // Anillo: puestos repartidos en orden angular de los agentes que cubren.
    let mut ring: Vec<(Entity, f32)> = agents[arresters.min(agents.len())..]
        .iter()
        .filter_map(|(e, _)| {
            police.get(*e).ok().map(|(_, _, _, t, _)| {
                let d = t.translation - suspect_pos;
                (*e, d.z.atan2(d.x))
            })
        })
        .collect();
    ring.sort_by(|a, b| a.1.total_cmp(&b.1));
    let bearings: Vec<f32> = ring.iter().map(|(_, b)| *b).collect();
    let slots = ring_slots(suspect_foot, standoff_m(level), &bearings);
    // Con tres estrellas o más, quien pueda se cubre tras un coche parado.
    let mut cover = if level >= 3 && !in_car {
        let cars: Vec<_> = parked
            .iter()
            .filter(|(_, _, pc, v)| pc.map_or(v.is_none_or(|v| v.0.length() < 0.3), |c| c.state == CarState::Deployed))
            .filter_map(|(t, col, ..)| {
                let half = col.shape_scaled().as_cuboid()?.half_extents;
                Some((t.translation, t.rotation, Vec2::new(half.x, half.z)))
            })
            .collect();
        cover_points(suspect_foot, &cars)
    } else {
        Vec::new()
    };
    let mut first_bearing: Option<Vec3> = None;
    let speed = (POLICE_SPEED + 0.22 * (level.saturating_sub(1)) as f32).min(4.0);
    for (i, (e, _)) in agents.iter().enumerate() {
        let Ok((_, mut p, mut pol, mut t, _)) = police.get_mut(*e) else { continue };
        p.speed = speed;
        pol.repath_in -= dt;
        let face_suspect = |t: &mut Transform| {
            let flat = (suspect_pos - t.translation).with_y(0.0);
            if flat.length_squared() > 0.04 {
                t.rotation = Quat::from_rotation_arc(Vec3::NEG_Z, flat.normalize());
            }
        };
        if driving_fast {
            // No perseguir un coche en marcha a pie ni meterse delante:
            // mantener posición mirándole hasta volver al coche.
            p.next = p.route.len();
            p.rest_s = 0.5;
            face_suspect(&mut t);
            continue;
        }
        let slot = if i < arresters {
            // Cierre a detención desde su propia orientación (sin cruzar).
            let bearing = (t.translation - suspect_pos).with_y(0.0).normalize_or_zero();
            let bearing = if bearing == Vec3::ZERO { Vec3::X } else { bearing };
            // El segundo entra por otro lado, no detrás del primero.
            let bearing = match first_bearing {
                Some(f) if f.dot(bearing) > 0.4 => Quat::from_rotation_y(if f.cross(bearing).y >= 0.0 { 1.2 } else { -1.2 }) * f,
                _ => bearing,
            };
            first_bearing = first_bearing.or(Some(bearing));
            let dist = if in_car { 2.6 } else { 1.1 };
            let slot = suspect_foot + bearing * dist;
            // Con la pared de una casa por medio, o desde la escalera, no se detiene a nadie.
            if city::same_floor(slot, suspect_foot) { slot } else { suspect_foot - bearing * 0.6 }
        } else {
            // El sitio a cubierto más a mano; si ya tenía uno, ese.
            let here = t.translation.with_y(0.0);
            let cost = |c: &Vec3| c.distance(here) - if pol.slot.is_some_and(|s| Vec3::from_array(s).with_y(0.0).distance(*c) < 1.2) { 6.0 } else { 0.0 };
            let best = (0..cover.len()).filter(|k| cover[*k].distance(here) < 25.0).min_by(|a, b| cost(&cover[*a]).total_cmp(&cost(&cover[*b])));
            if let Some(k) = best {
                cover.swap_remove(k).with_y(suspect_foot.y)
            } else {
                let k = ring.iter().position(|(re, _)| re == e).unwrap_or(0);
                slots.get(k).copied().unwrap_or(suspect_foot)
            }
        };
        let slot = Vec3::from_array(city::current().beside(suspect_foot.to_array(), slot.to_array()));
        let f = foot(&t);
        let dist_slot = Vec3::from_array(f).with_y(0.0).distance(slot.with_y(0.0));
        if dist_slot < 0.35 && city::is_below(f.into()) == city::is_below(slot) {
            // En su puesto: quieto, mirando al sospechoso, sin pedir
            // búsqueda que le aleje.
            p.next = p.route.len();
            p.rest_s = 0.5;
            face_suspect(&mut t);
            continue;
        }
        let open = city::is_free(slot);
        let direct = open || (pol.sees_player && dist_slot <= 8.0 && (slot.y - f[1]).abs() <= DIRECT_CHASE_DY_M);
        if direct {
            // Tramo final con línea de visión (o distrito libre): recta al
            // puesto, esquivando coches al caminar (`walk`).
            release_door(&mut p, &mut holds);
            p.pending = false;
            p.route = city::way(f, slot.to_array());
            p.doors.clear();
            p.parcels.clear();
            p.next = 1;
            p.rest_s = 0.5;
            pol.slot = Some(slot.to_array());
        } else if !p.pending && pol.repath_in <= 0.0 {
            // Por la red peatonal hasta el puesto o lo más cerca posible:
            // sin atravesar paredes ni quedarse sin ruta.
            let moved = pol.slot.is_none_or(|s| Vec3::from_array(s).with_y(0.0).distance(slot.with_y(0.0)) > 3.0);
            if moved || p.next >= p.route.len() {
                pol.slot = Some(slot.to_array());
                pol.repath_in = 1.4;
                p.pending = true;
                let _ = service.tx.send(NavRequest::ToNearest { ped: *e, from: f, to: slot.to_array() });
            }
        }
    }
}

/// Los agentes no se meten unos dentro de otros.
fn keep_apart(time: Res<Time>, mut police: Query<(&Pedestrian, &mut Transform), (With<Police>, Without<KnockedDown>)>) {
    // Más deprisa de lo que andan, o al llegar varios al mismo puesto se pisan.
    let step = 4.5 * time.delta_secs().min(0.05);
    let mut pairs = police.iter_combinations_mut();
    while let Some([(pa, mut a), (pb, mut b)]) = pairs.fetch_next() {
        let d = (b.translation - a.translation).with_y(0.0);
        let len = d.length();
        if !pa.placed || !pb.placed || len >= AGENT_GAP_M || (a.translation.y - b.translation.y).abs() > 1.0 {
            continue;
        }
        let push = if len > 0.01 { d / len } else { Vec3::X } * ((AGENT_GAP_M - len) / 2.0).min(step);
        a.translation = city::pushed(a.translation, a.translation - push);
        b.translation = city::pushed(b.translation, b.translation + push);
    }
}

#[allow(clippy::too_many_arguments)]
fn drive_cars(
    mut commands: Commands,
    alert: Res<Alert>,
    cfg: Option<Res<WitnessConfig>>,
    traffic: Option<ResMut<Traffic>>,
    service: Res<NavService>,
    mut state: ResMut<Chase>,
    mut holds: ResMut<DoorHolds>,
    visual: Option<Res<CarVisual>>,
    (time, cam, lying): (Res<Time>, Query<&Transform, (With<MainCamera>, Without<Police>, Without<PoliceCar>)>, Query<(), With<KnockedDown>>),
    mut spawned: Local<u64>,
    driving: Option<Res<Driving>>,
    player: Query<&Transform, (With<PlayerCharacter>, Without<Police>, Without<Vehicle>, Without<PoliceCar>)>,
    vehicles: Query<(&Transform, Option<&LinearVelocity>), (With<Vehicle>, Without<Police>, Without<PlayerCharacter>, Without<PoliceCar>)>,
    mut cars: Query<(Entity, &mut PoliceCar, &Transform, Option<&LinearVelocity>), Without<Police>>,
    mut police: Query<(Entity, &mut Pedestrian, &mut Police, &Transform)>,
) {
    let (Some(cfg), Some(mut traffic)) = (cfg, traffic) else { return };
    let radius_m = cfg.0.sight_m;
    let suspect = suspect(&player, driving.as_deref(), &vehicles);
    state.pinned = cars.iter().any(|(_, c, ..)| c.physical && c.crew > 0 && staying(c));
    let slow = suspect.is_some_and(|(_, in_car, v)| in_car && v.length() < if state.pinned { PINNED_MS } else { CAR_STOPPED_MS });
    state.still_s = if slow { state.still_s + time.delta_secs() } else { 0.0 };
    let given_up = slow && (!state.pinned || state.still_s >= STAYS_STILL_S);
    let chasing_car = state.seen && suspect.is_some_and(|(_, in_car, _)| in_car) && !given_up;
    if state.seen || alert.0.level == 0 {
        state.fleeing_by_car = chasing_car;
    }
    // Orden estable de las patrullas en camino, para repartirlas en anillo
    // alrededor del sospechoso con 3+ estrellas.
    // Cuentan también las que ya han llegado: así nadie cambia de sitio.
    let mut responding: Vec<Entity> = cars.iter().filter(|(_, c, ..)| staying(c)).map(|(e, ..)| e).collect();
    responding.sort_by_key(|e| e.to_bits());
    for (ce, mut car, t, vel) in &mut cars {
        // Dotación que ya no existe (retirada por otro sistema).
        car.crew_out.retain(|e| police.contains(*e));
        let here = t.translation;
        let dist = suspect.map(|(p, ..)| city::apart(p, here));
        if car.crew == 0 {
            car.recall_s += time.delta_secs();
            // Patrulla sin nadie: se queda aparcada y se retira lejos y sin que se vea.
            if car.state != CarState::Deployed {
                traffic.0[car.sim].park(car.vehicle);
                car.state = CarState::Deployed;
            }
            if dist.is_none_or(|d| d > ABANDONED_M) && cam.single().map_or(true, |c| crate::traffic::unseen(c, t.translation)) {
                traffic.0[car.sim].remove(car.vehicle);
                commands.entity(ce).despawn();
            }
            continue;
        }
        match car.state {
            CarState::Responding => {
                let target = match (state.seen, suspect) {
                    // 3+ estrellas y sospechoso conduciendo: interceptación
                    // por delante.
                    (true, Some((p, true, vel))) if alert.0.level >= 3 && vel.with_y(0.0).length() >= CAR_STOPPED_MS => {
                        Some(xz(p + vel.with_y(0.0) * 1.6))
                    }
                    // 3+ estrellas y sospechoso a pie o parado: las patrullas
                    // se reparten en anillo alrededor (desde ahí baja la
                    // dotación y rodea a pie), no todas al mismo punto.
                    (true, Some((p, ..))) if alert.0.level >= 3 => {
                        let n = responding.len().max(1);
                        let k = responding.iter().position(|e| *e == ce).unwrap_or(0);
                        let ang = 0.6 + k as f32 * std::f32::consts::TAU / n as f32;
                        let r = 8.0 + alert.0.level as f32;
                        Some(xz(p + Vec3::new(ang.cos() * r, 0.0, ang.sin() * r)))
                    }
                    (true, Some((p, ..))) => Some(xz(p)),
                    _ => alert.0.last_position.map(|c| [c[0], c[2]]),
                };
                if let Some(target) = target {
                    let far = car.target.is_none_or(|c| ((c[0] - target[0]).powi(2) + (c[1] - target[1]).powi(2)).sqrt() > RETARGET_M);
                    let under = match (state.seen, suspect) {
                        (true, Some((p, ..))) => city::is_below(p),
                        _ => alert.0.last_position.is_some_and(|c| city::is_below(c.into())),
                    };
                    if far && traffic.0[car.sim].set_destination_at(car.vehicle, target, under) {
                        car.target = Some(target);
                    }
                }
                // La que persigue de verdad se conduce en `crate::pursuit`; aquí solo se decide si bajan.
                let index = traffic.0[car.sim].index_of(car.vehicle);
                if index.is_none() && !car.physical {
                    continue;
                }
                // Atascada donde no se la ve: entra por otra calle.
                if traffic.0[car.sim].waiting_s(car.vehicle) > PATROL_STUCK_S
                    && cam.single().is_ok_and(|c| crate::traffic::unseen(c, t.translation))
                    && suspect.is_some_and(|(p, ..)| traffic.0[car.sim].relocate(car.vehicle, xz(p), 70.0))
                {
                    car.target = None;
                    continue;
                }
                let v = index.map_or_else(|| vel.map_or(0.0, |v| v.0.length()), |i| traffic.0[car.sim].vehicles[i].v);
                let arrived = traffic.0[car.sim].to_destination(car.vehicle).is_some_and(|d| d < 4.0) && v < 0.05;
                let stopped_player = state.seen && dist.is_some_and(|d| d <= DISMOUNT_RANGE_M * 1.6) && suspect.is_some_and(|(_, in_car, _)| !in_car || given_up);
                // Sospechoso parado a la vista: bajan aunque la patrulla aun ruede
                // despacio (si esta fuera del carril, el destino nunca se alcanza
                // y pasarian de largo en bucle, visto en la plaza).
                let focus = match (state.seen, suspect) {
                    (true, Some((p, ..))) => Some(p),
                    _ => alert.0.last_position.map(Vec3::from_array),
                };
                let on_road = index.is_none_or(|i| traffic.0[car.sim].graph.lane(traffic.0[car.sim].vehicles[i].lane).kind == city_sim::traffic::LaneKind::Road);
                // La física tarda en frenar: que no bajen en marcha.
                let close = !chasing_car && on_road && (!car.physical || v < 5.0) && focus.is_some_and(|f| {
                    // Lejos de la calzada (en mitad de la plaza) cuenta desde donde se puede llegar.
                    let off_road = traffic.0[car.sim].nearest_road_point_from(xz(f), city::is_below(f)).map_or(0.0, |r| r.2);
                    // Si huía en coche y le pierden un momento, siguen hasta donde le vieron: al
                    // bajar antes se pasaban la persecución subiendo y bajando.
                    let range = if state.fleeing_by_car { DISMOUNT_RANGE_M } else { DEPLOY_RANGE_M };
                    // Con la calle cortada (otra patrulla vacía, un atasco) y él a pie, bajan y siguen andando.
                    let blocked = suspect.is_some_and(|(_, in_car, _)| !in_car) && traffic.0[car.sim].waiting_s(car.vehicle) > BLOCKED_S;
                    let range = if blocked { range.max(ON_FOOT_M) } else { range };
                    city::apart(f, here) <= range.max(off_road + 12.0)
                });
                if close || (arrived && !chasing_car) || (stopped_player && v < 6.0) {
                    traffic.0[car.sim].park(car.vehicle);
                    let center = match (state.seen, suspect) {
                        (true, Some((p, ..))) => [p.x, p.y - FLOAT_HEIGHT_M, p.z],
                        _ => alert.0.last_position.unwrap_or(city::on_ground(here, 0.0).to_array()),
                    };
                    for k in 0..car.crew {
                        // Uno por cada puerta: no salen en fila india.
                        let from = door_point(t, if k % 2 == 0 { 1.0 } else { -1.0 });
                        *spawned += 1;
                        let mut p = Pedestrian::new(0x9_0000 ^ *spawned, Task::Search { center, radius_m: search_radius_m(alert.0.level), first: true }, POLICE_SPEED);
                        let mut e = commands.spawn((
                            Name::new(format!("policía {}", *spawned)),
                            Police { arrived: true, sees_player: false, car: Some(ce), ..default() },
                            crate::weapon::Sidearm::new(-HALF_HEIGHT, crate::rocketbox::cast().identities[crate::rocketbox::police_identity(*spawned)].paunch),
                            Transform::from_xyz(from[0], from[1] + HALF_HEIGHT, from[2]),
                            Visibility::Hidden,
                        ));
                        if visual.is_some() {
                            // Los policías de `assets/npcs`, por turno.
                            e.insert(crate::rocketbox::RocketboxAvatar::new(
                                crate::rocketbox::police_identity(*spawned),
                                0x9_0000 ^ *spawned,
                                -HALF_HEIGHT,
                                std::f32::consts::PI,
                            ));
                        }
                        let id = e.id();
                        if city::is_free(here) {
                            // Calles a mano: directo al centro buscado, sin navegación
                            // de parcelas (el hilo solo conoce el distrito en cuadrícula).
                            p.placed = true;
                            p.pending = false;
                            p.route = city::way(from, center);
                            p.next = 1;
                            e.insert(Visibility::Inherited);
                        } else if let Some(req) = p.request(id, Some(from)) {
                            p.pending = true;
                            let _ = service.tx.send(req);
                        }
                        e.insert(p);
                        car.crew_out.push(id);
                    }
                    car.state = CarState::Deployed;
                }
            }
            CarState::Deployed => {
                // El jugador huye en coche: la dotación vuelve para seguirle.
                if chasing_car && dist.is_some_and(|d| d > RECALL_RANGE_M) {
                    recall_crew(&car, t, &mut police, &mut holds);
                    recall(&mut car, false, &mut traffic);
                }
            }
            CarState::Recalling { leave } => {
                // Han subido al llegar a la chapa, aunque otro coche tape la puerta. Quien no
                // consigue volver (caído, encerrado) se da por subido cuando no se le ve.
                car.recall_s += time.delta_secs();
                let (a, b) = axis(t, VEHICLE_LENGTH_M, VEHICLE_WIDTH_M);
                for e in &car.crew_out {
                    let Ok((_, mut p, _, pt)) = police.get_mut(*e) else { continue };
                    let gap = point_segment(pt.translation.xz(), a, b) - VEHICLE_WIDTH_M / 2.0;
                    let late = car.recall_s > RECALL_MAX_S && cam.single().is_ok_and(|c| crate::traffic::unseen(c, pt.translation));
                    let reach = if city::is_free(t.translation) { BOARD_GAP_M } else { BOARD_FROM_SIDEWALK_M };
                    if !p.done && ((gap < reach && !lying.contains(*e)) || late) {
                        release_door(&mut p, &mut holds);
                        p.next = p.route.len();
                        p.pending = false;
                        p.done = true;
                    }
                }
                if car.crew_out.is_empty() {
                    if leave {
                        recall(&mut car, true, &mut traffic);
                    } else {
                        car.state = CarState::Responding;
                        car.target = None;
                    }
                }
            }
            CarState::Leaving => {
                // Desaparece fuera de la vista del jugador.
                let gone = car.physical && dist.is_some_and(|d| d > 30.0) && cam.single().is_ok_and(|c| crate::traffic::unseen(c, t.translation));
                if gone || dist.is_none_or(|d| d >= radius_m) {
                    traffic.0[car.sim].remove(car.vehicle);
                    commands.entity(ce).despawn();
                }
            }
        }
    }
}

/// Distancia de `p` al segmento `a`–`b` (en planta).
fn point_segment(p: Vec2, a: Vec2, b: Vec2) -> f32 {
    let ab = b - a;
    let t = if ab.length_squared() > 0.0 { ((p - a).dot(ab) / ab.length_squared()).clamp(0.0, 1.0) } else { 0.0 };
    p.distance(a + ab * t)
}

/// Eje (en planta) de una cápsula que envuelve un vehículo de `length` × `width` orientado por `t`.
fn axis(t: &Transform, length: f32, width: f32) -> (Vec2, Vec2) {
    let f = t.rotation * Vec3::NEG_Z;
    let f = Vec2::new(f.x, f.z).normalize_or_zero() * (length - width) / 2.0;
    let c = Vec2::new(t.translation.x, t.translation.z);
    (c - f, c + f)
}

/// Distancia entre dos segmentos en planta (0 si se cortan).
fn segment_segment(a: (Vec2, Vec2), b: (Vec2, Vec2)) -> f32 {
    let cross = |o: Vec2, p: Vec2, q: Vec2| (p - o).perp_dot(q - o);
    let (d1, d2, d3, d4) = (cross(b.0, b.1, a.0), cross(b.0, b.1, a.1), cross(a.0, a.1, b.0), cross(a.0, a.1, b.1));
    if d1 * d2 < 0.0 && d3 * d4 < 0.0 {
        return 0.0;
    }
    point_segment(a.0, b.0, b.1).min(point_segment(a.1, b.0, b.1)).min(point_segment(b.0, a.0, a.1)).min(point_segment(b.1, a.0, a.1))
}

#[allow(clippy::too_many_arguments)]
fn arrest(
    mut commands: Commands,
    time: Res<Time>,
    mut state: ResMut<Chase>,
    mut alert: ResMut<Alert>,
    (respawn, grace): (Option<Res<RespawnPoint>>, Option<ResMut<crate::respawn::RespawnGrace>>),
    driving: Option<ResMut<Driving>>,
    mut notice: MessageWriter<Notice>,
    mut player: Query<(Entity, &mut Transform, Option<&mut LinearVelocity>, Option<&mut Visibility>), (With<PlayerCharacter>, Without<Police>, Without<PoliceCar>, Without<Vehicle>)>,
    vehicles: Query<(&Transform, Option<&LinearVelocity>), (With<Vehicle>, Without<PlayerCharacter>, Without<Police>, Without<PoliceCar>)>,
    police: Query<(&Pedestrian, &Transform), (With<Police>, Without<PoliceCar>, Without<KnockedDown>)>,
    cars: Query<(&PoliceCar, &Transform), Without<Police>>,
) {
    let Ok((pe, mut pt, vel, vis)) = player.single_mut() else { return };
    if alert.0.level == 0 {
        state.arrest_s = 0.0;
        return;
    }
    let car = driving.as_ref().and_then(|d| d.0).and_then(|v| vehicles.get(v).ok());
    let near = match car {
        // En coche: parado, con un agente o un coche de policía al lado (decisión 2.37).
        Some((vt, vv)) => {
            let me = axis(vt, CHASSIS_SIZE_M.z, CHASSIS_SIZE_M.x);
            let r = CHASSIS_SIZE_M.x / 2.0;
            vv.map_or(0.0, |v| v.0.length()) < if state.pinned { PINNED_MS } else { CAR_STOPPED_MS }
                && (police.iter().any(|(p, t)| p.placed && point_segment(Vec2::new(t.translation.x, t.translation.z), me.0, me.1) - r <= CAR_ARREST_RANGE_M)
                    || cars.iter().filter(|(c, _)| c.crew > 0).any(|(_, t)| segment_segment(me, axis(t, VEHICLE_LENGTH_M, VEHICLE_WIDTH_M)) - r - VEHICLE_WIDTH_M / 2.0 <= CAR_ARREST_RANGE_M))
        }
        None if driving.as_ref().is_some_and(|d| d.0.is_some()) => false,
        None => {
            let pf = pt.translation - Vec3::Y * FLOAT_HEIGHT_M;
            police.iter().any(|(p, t)| {
                let f = Vec3::from_array(foot(t));
                p.placed && f.with_y(0.0).distance(pf.with_y(0.0)) <= ARREST_RANGE_M && (f.y - pf.y).abs() <= ARREST_DY_M
            })
        }
    };
    let dt = time.delta_secs();
    // Soltarse baja la barra; no la vacía de golpe si te siguen encima.
    state.arrest_s = if near {
        state.arrest_s + dt
    } else if state.pinned {
        (state.arrest_s - 1.5 * dt).max(0.0)
    } else {
        0.0
    };
    if state.arrest_s < state.arrest_time_s() {
        return;
    }
    state.arrest_s = 0.0;
    state.seen = false;
    state.arrests += 1;
    alert.0.clear();
    // Sale del coche (como al bajar con F) y reaparece a pie.
    if let Some(mut d) = driving {
        if d.0.take().is_some() {
            commands.entity(pe).remove::<(RigidBodyDisabled, ColliderDisabled)>();
            if let Some(mut vis) = vis {
                *vis = Visibility::Inherited;
            }
        }
    }
    if let Some(r) = respawn {
        pt.translation = r.0 + Vec3::Y * FLOAT_HEIGHT_M;
        if let Some(mut g) = grace {
            g.start();
        }
        if let Some(mut v) = vel {
            v.0 = Vec3::ZERO;
        }
    }
    notice.write(Notice("Detenido. La alerta queda a 0".into()));
}

/// Retira a los agentes que han terminado: los que vuelven a su coche suben a él.
fn retire(mut commands: Commands, police: Query<(Entity, &Pedestrian, &Police)>, mut cars: Query<&mut PoliceCar>) {
    for (e, p, pol) in &police {
        if p.done {
            if let Some(mut car) = pol.car.and_then(|c| cars.get_mut(c).ok()) {
                car.crew_out.retain(|x| *x != e);
            }
            commands.entity(e).despawn();
        }
    }
}

/// Destello alterno mientras la sirena está activa. Solo azul: es el color de la señal V-1
/// de vehículo prioritario (Reglamento General de Vehículos, anexo XI).
fn flash(
    time: Res<Time>,
    visual: Option<Res<CarVisual>>,
    cars: Query<(Option<&PoliceCar>, &Children), Or<(With<PoliceCar>, With<crate::roadblock::Barricade>)>>,
    mut beacons: Query<(&Beacon, &mut MeshMaterial3d<StandardMaterial>)>,
    mut glows: Query<(&BeaconGlow, &mut SpotLight, &mut Transform)>,
) {
    let Some(vis) = visual else { return };
    let phase = (time.elapsed_secs() / FLASH_PERIOD_S) as u32 % 2 == 0;
    for (car, children) in &cars {
        let on = car.is_none_or(|c| c.state != CarState::Leaving);
        for c in children.iter() {
            if let Ok((b, mut m)) = beacons.get_mut(c) {
                let k = usize::from(on && b.first == phase);
                if m.0 != vis.lamps[k] {
                    m.0 = vis.lamps[k].clone();
                }
            }
            if let Ok((glow, mut light, mut at)) = glows.get_mut(c) {
                light.intensity = if on { GLOW_LM } else { 0.0 };
                at.set_if_neq(glow.0[usize::from(!phase)]);
            }
        }
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    /// El foco del puente salta de lado con el destello, apunta hacia fuera y al suelo, y se apaga con la sirena.
    #[test]
    fn the_light_bar_throws_blue_light_to_one_side_and_the_other() {
        let from = glow_from([Vec3::new(-0.4, 1.2, 0.1), Vec3::new(0.4, 1.2, 0.1)]);
        for (at, side) in from.iter().zip([-1.0, 1.0]) {
            let way = at.forward();
            assert!(at.translation.x * side > 0.4 && way.x * side > 0.7 && way.y < -0.2 && way.z < 0.0, "{at:?}");
        }
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(std::time::Duration::from_secs_f32(FLASH_PERIOD_S)))
            .insert_resource(CarVisual::blank())
            .add_systems(Update, flash);
        let car = app.world_mut().spawn(PoliceCar::sent(0, 0, default())).with_children(|p| {
            p.spawn(beacon_glow([Vec3::new(-0.4, 1.2, 0.1), Vec3::new(0.4, 1.2, 0.1)]));
        }).id();
        let look = |app: &mut App| {
            app.update();
            let (light, at) = app.world_mut().query::<(&SpotLight, &Transform)>().single(app.world()).unwrap();
            (light.intensity, at.translation.x)
        };
        let (a, b) = (look(&mut app), look(&mut app));
        assert_eq!((a.0, b.0), (GLOW_LM, GLOW_LM));
        assert!(a.1 * b.1 < 0.0, "{a:?} {b:?}");
        app.world_mut().get_mut::<PoliceCar>(car).unwrap().state = CarState::Leaving;
        assert_eq!(look(&mut app).0, 0.0);
    }

    #[test]
    fn runners_only_aim_when_close_enough_to_shoot() {
        assert!(aims_on_the_run(3, 10.0));
        assert!(!aims_on_the_run(3, 25.0));
        assert!(!aims_on_the_run(2, 5.0));
    }

    #[test]
    fn standoff_and_search_radius_scale_with_stars() {
        assert_eq!(standoff_m(1), 2.5);
        assert_eq!(standoff_m(5), 9.0);
        assert!(standoff_m(5) > standoff_m(3) && standoff_m(3) > standoff_m(1));
        // Buscar ya no es alejarse 60 m: radio acotado según estrellas.
        assert!(search_radius_m(5) <= 30.0 && search_radius_m(1) < search_radius_m(5));
        // Anillo: puestos sobre el círculo, repartidos y distintos.
        let slots = ring_slots(Vec3::new(300.0, 0.0, 0.0), 9.0, &[0.0, 1.0, 2.0, 3.0]);
        assert_eq!(slots.len(), 4);
        for s in &slots {
            assert!((s.with_y(0.0).distance(Vec3::new(300.0, 0.0, 0.0)) - 9.0).abs() < 1e-4);
        }
        assert!(slots[0].distance(slots[1]) > 5.0);
    }

    /// Un muerto deja de ser policía y su patrulla no saca a otro en su lugar.
    #[test]
    fn the_dead_leave_their_crew_for_good() {
        let mut app = App::new();
        app.init_resource::<DoorHolds>().add_systems(Update, casualties);
        let patrol = PoliceCar { vehicle: 1, sim: 1, state: CarState::Deployed, crew: AGENTS_PER_CAR, crew_out: Vec::new(), physical: false, target: None, recall_s: 0.0 };
        let car = app.world_mut().spawn(patrol).id();
        let agents: Vec<Entity> = [0.0, 46.0]
            .map(|hp| {
                let ped = Pedestrian::new(1, Task::Search { center: [300.0, 0.0, 0.0], radius_m: 9.0, first: false }, POLICE_SPEED);
                let mut vida = Vida::new(100.0);
                vida.hp = hp;
                app.world_mut().spawn((ped, Police { car: Some(car), ..default() }, vida, KnockedDown::thrown(&Transform::default(), Vec3::ZERO, false))).id()
            })
            .to_vec();
        app.world_mut().get_mut::<PoliceCar>(car).unwrap().crew_out = agents.clone();
        app.update();
        let w = app.world();
        assert!(w.get::<Police>(agents[0]).is_none() && w.get::<DeadOfficer>(agents[0]).is_some());
        assert!(w.get::<Police>(agents[1]).is_some(), "el herido sigue de servicio");
        let c = w.get::<PoliceCar>(car).unwrap();
        assert_eq!((c.crew, c.crew_out.as_slice()), (1, &agents[1..]), "queda uno en la patrulla");
    }

    #[test]
    fn cover_is_behind_the_car() {
        let suspect = Vec3::new(300.0, 0.0, 50.0);
        let size = Vec2::new(0.9, 2.25);
        for yaw in [0.0, 0.6, 1.57] {
            let car = suspect + Vec3::new(9.0, 0.75, 3.0);
            let rot = Quat::from_rotation_y(yaw);
            let points = cover_points(suspect, &[(car, rot, size)]);
            assert_eq!(points.len(), 2);
            for p in points {
                assert!(p.distance(suspect) > car.distance(suspect), "más lejos que el coche");
                let local = rot.inverse() * (p - car);
                assert!(local.x.abs() > size.x + 0.2 || local.z.abs() > size.y + 0.2, "fuera de la chapa: {local}");
            }
        }
        // Encima del sospechoso o muy lejos no vale.
        assert!(cover_points(suspect, &[(suspect + Vec3::X * 2.0, Quat::IDENTITY, size), (suspect + Vec3::X * 40.0, Quat::IDENTITY, size)]).is_empty());
    }

    /// Con 5 estrellas y el sospechoso a la vista (plaza): los dos agentes
    /// más cercanos cierran a distancia de detención y el resto rodea a
    /// 9 m, nadie sale buscando al azar lejos.
    #[test]
    fn agents_close_in_and_surround_at_five_stars() {
        use bevy::time::TimeUpdateStrategy;
        let (service, _req_rx) = crate::pedestrian::test_nav_service();
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(TimeUpdateStrategy::ManualDuration(std::time::Duration::from_millis(100)))
            .insert_resource(service)
            .init_resource::<DoorHolds>()
            .insert_resource(Driving(None))
            .add_systems(Update, position_agents);
        let mut alert = Alert::default();
        alert.0.level = 5;
        app.insert_resource(alert);
        app.insert_resource(Chase { seen: true, ..default() });
        // Sospechoso a pie en la plaza (x >= 256: puestos directos).
        app.world_mut().spawn((PlayerCharacter, Transform::from_xyz(300.0, FLOAT_HEIGHT_M, 0.0)));
        let mut agents = Vec::new();
        for i in 0..6 {
            let ang = i as f32 * std::f32::consts::TAU / 6.0;
            let pos = Vec3::new(300.0 + ang.cos() * 20.0, HALF_HEIGHT, ang.sin() * 20.0);
            let mut ped = Pedestrian::new(i as u64, Task::Search { center: [300.0, 0.0, 0.0], radius_m: search_radius_m(5), first: false }, POLICE_SPEED);
            ped.placed = true;
            ped.pending = false;
            let pol = Police { arrived: true, sees_player: true, ..default() };
            agents.push(app.world_mut().spawn((ped, pol, Transform::from_translation(pos))).id());
        }
        app.update();
        app.update();
        let mut slot_dists: Vec<f32> = agents
            .iter()
            .map(|e| {
                let p = app.world().get::<Pedestrian>(*e).unwrap();
                let slot = *p.route.last().expect("puesto asignado");
                Vec3::from_array(slot).with_y(0.0).distance(Vec3::new(300.0, 0.0, 0.0))
            })
            .collect();
        slot_dists.sort_by(|a, b| a.total_cmp(b));
        assert!(slot_dists[0] <= ARREST_RANGE_M && slot_dists[1] <= ARREST_RANGE_M, "dos cierran a detener: {slot_dists:?}");
        for d in &slot_dists[2..] {
            assert!((d - standoff_m(5)).abs() < 0.01, "anillo a 9 m: {slot_dists:?}");
        }
        // Velocidad según estrellas, sin huir: todos con puesto cerca.
        for e in &agents {
            assert!(app.world().get::<Pedestrian>(*e).unwrap().speed > POLICE_SPEED);
        }
    }
}
