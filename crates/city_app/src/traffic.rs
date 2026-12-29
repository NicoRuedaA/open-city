//! Tráfico en el juego (Fase 3): un [`TrafficSim`] por red de calles (un
//! distrito, o varios unidos por `link`) en `FixedUpdate` (64 Hz), con vehículos IA como cuerpos cinemáticos (el
//! jugador choca con ellos) y semáforos visibles. El jugador, su vehículo y
//! los peatones (los de la cuadrícula y la gente de paseo) son obstáculos:
//! los coches ceden el paso en los pasos de peatones.
//!
//! En los distritos de calles a mano circulan además un taxi (`taxi`) y buses
//! articulados de 12,2 m, si hay paradas (`bus_stop`), dentro de la simulación
//! (longitud y anchura propias en el IDM), que paran unos segundos en cada una
//! de las de su línea (`bus_line`). El tren va aparte (`train.rs`). Taxi, bus y tren son modelos Meshy de Nico (plan
//! Pro con permiso comercial confirmado el 2026-12-19, `assets/meshy/`, no
//! CC0); el resto de coches sigue procedural CC0 (ver CREDITS.md).

use avian3d::prelude::*;
use bevy::camera::visibility::VisibilityRange;
use bevy::prelude::*;
use crate::driving::Character;
use crate::parcel::AssetsRoot;
use city_physics::character::PlayerCharacter;
use city_physics::tuning::{self, tuned};
use city_physics::vehicle::VehicleSpec;
use city_proto::cars::{Drives, PAINTS, STREET};
use city_render::car_models::RealCars;
use city_stream::{DistrictAwake, Districts, OfDistrict};
use city_sim::traffic::{Lane, LaneGraph, LaneKind, Light, Obstacle, TrafficSim, VEHICLE_LENGTH_M, VEHICLE_WIDTH_M};

#[derive(Resource, Clone, Copy)]
pub struct TrafficConfig {
    /// Coches de la cuadrícula, si no son los que dice la ciudad.
    pub count: Option<usize>,
    pub seed: u64,
}

impl Default for TrafficConfig {
    fn default() -> Self {
        Self { count: None, seed: 42 }
    }
}

/// Una simulación por red de calles ([`crate::city::net`]).
#[derive(Resource)]
pub struct Traffic(pub Vec<TrafficSim>);

/// Vehículo de una simulación que representa la entidad.
#[derive(Component)]
pub struct AiCar {
    pub sim: usize,
    pub id: usize,
    /// Cota del origen de la entidad (centro del colisionador).
    pub y: f32,
    /// Se puede robar con F (MVP GTA): coches y taxi sí; bus y patrullas no.
    pub stealable: bool,
}

#[derive(Component)]
struct SignalLamp {
    sim: usize,
    intersection: usize,
    approach: u8,
    /// 0 verde, 1 ámbar, 2 rojo: se enciende solo si es el estado actual.
    color: u8,
}

#[derive(Resource)]
struct LampMaterials([Handle<StandardMaterial>; 4]); // verde, ámbar, rojo, apagada

/// Piezas de un semáforo: báculo, luz y caja, y la pintura del báculo.
#[derive(Resource)]
struct LampKit {
    pole: Handle<Mesh>,
    lamp: Handle<Mesh>,
    housing: Handle<Mesh>,
    paint: Handle<StandardMaterial>,
}

/// Los buses de todas las líneas.
#[derive(Resource, Default)]
struct Buses(Vec<BusState>);

/// Bus: parada siguiente y cuenta atrás de la parada actual.
struct BusState {
    sim: usize,
    id: u32,
    /// Paradas de su línea, en orden: número en la red de carriles.
    route: Vec<usize>,
    /// Por cuál de ellas va.
    stop: usize,
    dwell: f32,
}

pub struct TrafficPlugin;

impl Plugin for TrafficPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<TrafficConfig>()
            .add_message::<DistrictAwake>()
            .add_systems(Startup, spawn_traffic)
            .add_systems(FixedUpdate, step_traffic.run_if(crate::diag::ia_encendida))
            // Sin orden entre los dos primeros: pedirlo costaría una pausa en cada fotograma para vaciar órdenes.
            .add_systems(Update, (stand_lamps, update_lamps, ((circulate, clear_jams).chain(), keep_around).run_if(crate::diag::ia_encendida)).run_if(crate::hud::not_paused));
    }
}

pub const CAR_HEIGHT: f32 = 1.5;
/// Pinturas de los deportivos (rojo y naranja) en [`PAINTS`].
const SPORT_COLORS: [usize; 2] = [4, 8];
const BUS_LENGTH: f32 = 12.2;
const BUS_WIDTH: f32 = 2.55;

/// Con qué carácter se conduce un coche de la calle, para buscarle modelo entre los de su clase.
pub(crate) fn drives(spec: VehicleSpec) -> Option<Drives> {
    [
        (VehicleSpec::SPORT, Drives::Deportivo),
        (VehicleSpec::COMPACT, Drives::Utilitario),
        (VehicleSpec::SEDAN, Drives::Berlina),
        (VehicleSpec::SUV, Drives::Todoterreno),
        (VehicleSpec::TRUCK, Drives::Camion),
        (VehicleSpec::SCOOTER, Drives::Patinete),
    ]
    .into_iter()
    .find_map(|(s, d)| (s.name == spec.name).then_some(d))
}

/// Lo contrario de [`drives`].
pub(crate) use city_physics::tuning::class as stock;

/// Caja de un vehículo del tráfico, apoyada en el suelo: un camión choca con todo su alto.
fn traffic_box(spec: &VehicleSpec) -> Vec3 {
    let tall = if spec.is_truck() { spec.rest_y_m + spec.size_m.y / 2.0 } else { CAR_HEIGHT };
    spec.size_m.with_y(tall)
}

/// Lo que corre como mucho en el tráfico (m/s): los coches, lo que deje la calle.
pub(crate) fn cruise(spec: &VehicleSpec) -> f32 {
    if spec.is_truck() || spec.is_scooter() { (spec.max_speed_ms * 0.9).min(12.0) } else { f32::INFINITY }
}

/// De cada diez coches de la calle, uno es un camión y otro, un patinete o una monorrueda.
const EVERY: usize = 10;

/// Hueco libre en un carril para colocar bus/taxi sin solapar el tráfico ya
/// repartido al azar: primer candidato sin vehículos a 20 m en el carril.
fn free_s(sim: &TrafficSim, lane: city_sim::traffic::LaneId, candidates: &[f32]) -> f32 {
    for &s in candidates {
        if sim.vehicles.iter().all(|v| v.lane != lane || (v.s - s).abs() > 20.0) {
            return s;
        }
    }
    candidates[0]
}

/// Saca el taxi cerca de donde dice la ciudad, sin solapar el tráfico.
fn add_taxi(sim: &mut TrafficSim, near: [f32; 2]) -> Option<u32> {
    let lane = sim
        .graph
        .lanes
        .iter()
        .filter(|l| l.kind == LaneKind::Road)
        .min_by_key(|l| {
            let (p, d) = l.pose_at(l.length / 2.0);
            let dist = ((p[0] - near[0]).powi(2) + (p[1] - near[1]).powi(2)) as i32;
            if d[0] > 0.5 { dist } else { dist + 100_000 }
        })?
        .id;
    let s = free_s(sim, lane, &[70.0, 45.0, 95.0, 25.0]);
    Some(sim.add_vehicle(lane, s, VEHICLE_LENGTH_M, VEHICLE_WIDTH_M, f32::INFINITY))
}

/// Saca un bus en la calle de la parada `stop`.
fn add_bus(sim: &mut TrafficSim, stop: usize) -> Option<u32> {
    let stop = *sim.graph.bus_stops.get(stop)?;
    let length = sim.graph.lane(stop.lane).length;
    let fits: Vec<f32> = [55.0, 35.0, 75.0, 15.0].into_iter().filter(|s| *s < length - 1.0).collect();
    let s = if fits.is_empty() { length.min(BUS_LENGTH + 0.5) } else { free_s(sim, stop.lane, &fits) };
    let id = sim.add_vehicle(stop.lane, s, BUS_LENGTH, BUS_WIDTH, 8.0);
    sim.set_destination_lane(id, stop.lane, stop.s);
    Some(id)
}

/// Metros del final de un carril al báculo de su semáforo, hacia la derecha: en la acera, detrás
/// del carril de fuera si hay varios.
fn lamp_offset(graph: &LaneGraph, lane: &Lane, free: bool) -> f32 {
    if !free {
        return 5.5;
    }
    let (p, d) = lane.pose_at(lane.length);
    let outer = graph.lanes.iter().filter(|l| l.kind == LaneKind::Road).filter_map(|l| {
        let (q, e) = l.pose_at(l.length);
        let to = [q[0] - p[0], q[1] - p[1]];
        let (along, right) = (to[0] * d[0] + to[1] * d[1], to[1] * d[0] - to[0] * d[1]);
        (d[0] * e[0] + d[1] * e[1] > 0.95 && along.abs() < 3.0 && (0.5..9.0).contains(&right)).then_some(right)
    });
    outer.reduce(f32::max).map_or(2.9, |right| right + 3.05)
}

/// Pintura y número de un coche: con ellos se puede volver a sacar igual.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct CarLook {
    pub color: usize,
    pub id: usize,
}

/// Carrocerías y pinturas de los coches de la calle.
#[derive(Resource)]
pub struct CarLooks {
    kit: city_render::car::CarKit,
    real: RealCars,
    paints: Vec<Handle<StandardMaterial>>,
    real_paint: std::collections::HashMap<(String, usize), Handle<StandardMaterial>>,
    /// Para comparar con los coches de siempre.
    plain: bool,
    /// Cambia en cada arranque: así van saliendo todos los modelos, también los raros.
    draw: usize,
}

impl CarLooks {
    pub fn models(&self) -> &RealCars {
        &self.real
    }

    /// Un modelo de esa clase de los que ya hay por la calle.
    pub fn at_hand(&self, spec: VehicleSpec, seed: usize) -> Option<String> {
        self.real.pick_loaded(STREET, Some(drives(spec)?), seed).map(|c| c.name().to_owned())
    }

    /// ¿Hay algún modelo de esa clase para la calle?
    fn has(&self, spec: VehicleSpec) -> bool {
        !self.plain && self.real.pick(STREET, drives(spec), 0).is_some()
    }

    /// Le cuelga la carrocería; devuelve `spec` con las medidas del modelo que le ha tocado. `moving`: es
    /// para el tráfico, donde el origen va en el centro de su caja ([`traffic_box`]).
    #[allow(clippy::too_many_arguments)]
    fn dress(&mut self, commands: &mut Commands, materials: &mut Assets<StandardMaterial>, e: Entity, model: city_render::car::CarModel, spec: VehicleSpec, look: CarLook, known: Option<&str>, moving: bool) -> VehicleSpec {
        let color = look.color % PAINTS.len();
        commands.entity(e).insert(CarLook { color, ..look });
        let kind = known.and_then(|id| self.real.named(id)).or_else(|| self.real.pick(STREET, Some(drives(spec)?), look.id.wrapping_add(self.draw)));
        let Some(kind) = kind.filter(|_| !self.plain) else {
            commands.entity(e).with_children(|p| self.kit.spawn(p, model, &self.paints[color], false));
            return spec;
        };
        self.real.ready(&kind, commands, materials);
        let tint = kind.0.file.tint(color, PAINTS[color].1);
        let paint = self.real_paint.entry((kind.name().to_owned(), color)).or_insert_with(|| self.real.paint(&kind, tint, materials)).clone();
        // Lo mismo que se conduce en car-editor.
        let spec = self.real.size(&kind).map_or(spec, |s| tuned(tuning::stock(spec, &kind.0.file, s), &kind.0.tuning));
        let up = if moving { (CAR_HEIGHT - traffic_box(&spec).y) / 2.0 } else { 0.0 };
        commands.entity(e).with_children(|p| self.real.spawn(p, &kind, &paint, up));
        commands.entity(e).insert(kind);
        spec
    }
}

/// Coche vacío y aparcado, ya físico: los de los encargos y el de la partida guardada, que dice de qué
/// modelo era (`known`). Devuelve también sus medidas.
#[allow(clippy::too_many_arguments)]
pub fn park_car(commands: &mut Commands, looks: &mut CarLooks, materials: &mut Assets<StandardMaterial>, spec: VehicleSpec, look: CarLook, known: Option<&str>, at: Vec3, dir: Vec3) -> (Entity, VehicleSpec) {
    use city_render::car::CarModel;
    let model = match spec.name {
        n if n == VehicleSpec::SUV.name => CarModel::Suv,
        n if n == VehicleSpec::SEDAN.name => CarModel::Sedan,
        _ => CarModel::Compact,
    };
    let e = commands
        .spawn((
            Name::new("coche aparcado"),
            crate::driving::VehicleDamage::default(),
            Visibility::default(),
        ))
        .id();
    let spec = looks.dress(commands, materials, e, model, spec, look, known, false);
    commands.entity(e).insert((
        spec.body(),
        crate::driving::StolenCar(spec.rest_y_m - CAR_HEIGHT / 2.0),
        at_rest(at, dir, spec.rest_y_m),
    ));
    (e, spec)
}

/// Sitio de un coche del tráfico en `at` mirando a `dir`, con su origen a `y` del suelo y el morro
/// siguiendo la cuesta. El autobús y los camiones, que son los altos, tienen los ejes más separados. `lane`: por
/// dónde va, que en un paso inferior dice cuál de los dos suelos es el suyo.
pub fn ride(lane: &Lane, at: [f32; 2], dir: [f32; 2], y: f32) -> Transform {
    let half = if y > 1.5 { BUS_LENGTH * 0.3 } else { crate::city::AXLE_M };
    crate::city::parked(crate::city::on_lane(lane, at), Vec3::new(dir[0], 0.0, dir[1]), y, half)
}

/// Coche parado en `at`, que ya trae su altura; en cuesta, inclinado como ella.
fn at_rest(at: Vec3, dir: Vec3, rest_y_m: f32) -> Transform {
    let lifted = at.y - crate::city::ground(at);
    crate::city::parked(at, dir, rest_y_m + lifted, crate::city::AXLE_M)
}

/// Sorteo de modelos de este arranque. `OC_SORTEO=<número>` lo fija, para repetir una prueba.
fn draw() -> usize {
    std::env::var("OC_SORTEO").ok().and_then(|v| v.parse().ok()).unwrap_or_else(|| std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as usize))
}

fn spawn_traffic(
    mut commands: Commands,
    cfg: Res<TrafficConfig>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    assets: Res<AssetServer>,
    root: Option<Res<AssetsRoot>>,
    districts: Option<Res<Districts>>,
) {
    let parts = districts.as_deref().filter(|d| !d.whole());
    let (mut sims, mut buses, mut taxis) = (Vec::new(), Vec::new(), Vec::new());
    let city = crate::city::current();
    for (i, network) in city.networks.iter().enumerate() {
        let zones = || network.iter().map(|z| &city.zones[*z]);
        let cars = |z: usize| cfg.count.filter(|_| !city.zones[z].is_free()).unwrap_or(city.zones[z].cars);
        // Por partes: los que hacen falta donde más coches se juntan. Van y vienen con quien juega
        // ([`circulate`]).
        let count = match parts {
            None => network.iter().map(|z| cars(*z)).sum(),
            Some(d) => {
                let own: std::collections::HashSet<usize> = network.iter().copied().collect();
                network.iter().map(|at| d.around(*at).filter(|z| own.contains(z)).map(cars).sum()).max().unwrap_or(0)
            }
        };
        let (graph, seed) = (LaneGraph::network(city, i), cfg.seed.wrapping_add(i as u64));
        let mut sim = match city.extent.as_ref().filter(|_| i == 0) {
            // En un municipio entero los coches van alrededor de quien juega ([`keep_around`]).
            Some(e) => {
                let start = Vec2::from(city.file.start.at);
                TrafficSim::among(graph, e.cars, seed, |l| Vec2::from(l.waypoints[0]).distance(start) < AROUND_M)
            }
            None => TrafficSim::among(graph, count, seed, |l| parts.is_none_or(|d| d.is_near(zone_of(l)))),
        };
        for near in zones().filter_map(|z| z.streets.as_ref()?.taxi) {
            taxis.extend(add_taxi(&mut sim, near).map(|id| (i, id)));
        }
        for (n, route) in city.bus_routes(i) {
            // Repartidos por la línea, para que no vayan en fila.
            for stop in (0..n).map(|k| k * route.len() / n) {
                buses.extend(add_bus(&mut sim, route[stop]).map(|id| BusState { sim: i, id, route: route.clone(), stop, dwell: 0.0 }));
            }
        }
        sims.push(sim);
    }

    let (real, notes) = RealCars::load(root.as_deref().map_or(std::path::Path::new("assets"), |r| &r.0), &crate::city::current().root, false, &assets, &mut materials);
    notes.iter().for_each(|n| warn!("{n}"));
    let mut looks = CarLooks {
        kit: city_render::car::CarKit::new(&mut meshes, &mut materials),
        real,
        paints: PAINTS.iter().map(|&(_, [r, g, b])| materials.add(city_render::car::car_paint(r, g, b))).collect(),
        real_paint: default(),
        plain: std::env::var_os("OC_SIN_MODELOS").is_some(),
        draw: draw(),
    };
    looks.kit.note_lamps(&mut commands);
    for (sim_idx, sim) in sims.iter_mut().enumerate() {
        for v in sim.vehicles.clone() {
            let v = &v;
            let (c, d) = sim.pose(v);
            let is_bus = buses.iter().any(|b| b.sim == sim_idx && b.id == v.id);
            let is_taxi = taxis.contains(&(sim_idx, v.id));
            // Cota del origen y colisionador según el modelo: bus Meshy de
            // 3,32 m de alto, taxi Meshy de 4,35 × 1,89 × 1,55 m, resto
            // procedural. La simulación IDM conserva sus longitudes.
            let (y, size) = if is_bus {
                (1.66, Vec3::new(BUS_WIDTH, 3.32, BUS_LENGTH))
            } else if is_taxi {
                (0.78, Vec3::new(1.89, 1.55, 4.35))
            } else {
                (CAR_HEIGHT / 2.0, Vec3::new(VEHICLE_WIDTH_M, CAR_HEIGHT, VEHICLE_LENGTH_M))
            };
            let name = if is_bus {
                "bus".to_string()
            } else if is_taxi {
                "taxi".to_string()
            } else {
                format!("vehículo IA {}-{}", sim_idx, v.id)
            };
            let entity = commands.spawn((
                Name::new(name),
                AiCar { sim: sim_idx, id: v.id as usize, y, stealable: true },
                RigidBody::Kinematic,
                Collider::cuboid(size.x, size.y, size.z),
                ride(sim.graph.lane(v.lane), c, d, y),
                Visibility::default(),
            )).id();
            if is_taxi {
                commands.entity(entity).insert(Character(VehicleSpec::TAXI));
            }
            if is_bus || is_taxi {
                // Modelo Meshy hijo del cuerpo: origen en el suelo y frente
                // a +X, así que se baja a cota 0 y se gira para que el
                // frente mire a −Z local (sentido de marcha) y las puertas
                // queden a la derecha (+X local), hacia la marquesina.
                let (model, lod) = if is_bus { ("bus", 60.0) } else { ("taxi", 45.0) };
                let root = Transform::from_xyz(0.0, -y, 0.0).with_rotation(Quat::from_rotation_y(std::f32::consts::FRAC_PI_2));
                city_render::meshy::spawn_meshy_child(
                    &mut commands,
                    &assets,
                    entity,
                    model,
                    root,
                    lod,
                );
                if is_bus {
                    city_render::meshy::bus_front(&mut commands, &mut meshes, &mut materials, &assets, entity, root);
                }
            } else {
                use city_render::car::CarModel;
                let color = (v.id as usize + sim_idx * 3) % PAINTS.len();
                let model = CarModel::pick(v.id as usize / 2 + sim_idx);
                // Rojo o naranja y bajo: deportivo. Se reconoce de lejos.
                let spec = match model {
                    CarModel::Suv => VehicleSpec::SUV,
                    _ if SPORT_COLORS.contains(&color) => VehicleSpec::SPORT,
                    CarModel::Sedan => VehicleSpec::SEDAN,
                    CarModel::Compact => VehicleSpec::COMPACT,
                };
                let spec = match v.id as usize % EVERY {
                    3 if looks.has(VehicleSpec::TRUCK) => VehicleSpec::TRUCK,
                    7 if looks.has(VehicleSpec::SCOOTER) => VehicleSpec::SCOOTER,
                    _ => spec,
                };
                let own = looks.dress(&mut commands, &mut materials, entity, model, spec, CarLook { color, id: v.id as usize }, None, true);
                commands.entity(entity).insert(Character(own));
                if own != spec {
                    sim.resize(v.id, own.size_m.z, own.size_m.x);
                    sim.limit(v.id, cruise(&own));
                    let size = traffic_box(&own);
                    let y = size.y / 2.0;
                    commands.entity(entity).insert((
                        AiCar { sim: sim_idx, id: v.id as usize, y, stealable: true },
                        Collider::cuboid(size.x, size.y, size.z),
                        ride(sim.graph.lane(v.lane), c, d, y),
                    ));
                }
            }
        }
    }
    commands.insert_resource(looks);
    // Semáforos: un báculo por acceso semaforizado, a la derecha del carril,
    // junto a la línea de detención y fuera de la calzada.
    let lamp_mats = [
        materials.add(StandardMaterial { base_color: Color::srgb(0.1, 0.9, 0.2), emissive: LinearRgba::rgb(0.2, 3.0, 0.4), ..default() }),
        materials.add(StandardMaterial { base_color: Color::srgb(1.0, 0.7, 0.1), emissive: LinearRgba::rgb(3.0, 2.0, 0.2), ..default() }),
        materials.add(StandardMaterial { base_color: Color::srgb(0.9, 0.1, 0.1), emissive: LinearRgba::rgb(3.0, 0.2, 0.2), ..default() }),
        materials.add(Color::srgb(0.12, 0.12, 0.13)),
    ];
    let pole = meshes.add(Cylinder::new(0.08, 3.0));
    let pole_mat = materials.add(Color::srgb(0.25, 0.25, 0.27));
    let lamp = meshes.add(Sphere::new(0.11));
    let housing = meshes.add(Cuboid::new(0.34, 1.15, 0.3));
    commands.insert_resource(LampKit { pole, lamp, housing, paint: pole_mat });
    commands.insert_resource(LampMaterials(lamp_mats));
    commands.insert_resource(Buses(buses));
    commands.insert_resource(Traffic(sims));
}

/// Distrito por el que va un carril.
fn zone_of(l: &Lane) -> usize {
    crate::city::current().nearest_zone(l.pose_at(l.length / 2.0).0)
}

/// Pone los semáforos: todos al empezar o, si la ciudad se carga por partes, los de cada distrito cuando
/// se monta.
fn stand_lamps(mut commands: Commands, traffic: Res<Traffic>, kit: Res<LampKit>, mats: Res<LampMaterials>, districts: Option<Res<Districts>>, mut awake: MessageReader<DistrictAwake>, mut done: Local<bool>) {
    let parts = districts.is_some_and(|d| !d.whole());
    let new: Vec<usize> = awake.read().map(|a| a.0).collect();
    if if parts { new.is_empty() } else { std::mem::replace(&mut *done, true) } {
        return;
    }
    let LampKit { pole, lamp, housing, paint: pole_mat } = &*kit;
    let lamp_mats = &mats.0;
    for (sim_idx, sim) in traffic.0.iter().enumerate() {
        for (ix, inter) in sim.graph.intersections.iter().enumerate() {
            if !inter.signalized {
                continue;
            }
            let zone = inter.approaches.first().filter(|_| parts).map(|l| sim.graph.lane(*l)).map_or(0, |l| crate::city::current().nearest_zone(l.pose_at(l.length).0));
            if parts && !new.contains(&zone) {
                continue;
            }
            for (ap, lane) in inter.approaches.iter().enumerate() {
                let l = sim.graph.lane(*lane);
                let (p, d) = l.pose_at(l.length);
                // Derecha del sentido de marcha: (−dz, dx).
                let side = [-d[1], d[0]];
                let off = lamp_offset(&sim.graph, l, crate::city::is_free(Vec3::new(p[0], 0.0, p[1])));
                let base = crate::city::spot([p[0] + side[0] * off, p[1] + side[1] * off], 0.0);
                // En un municipio hay cientos: de lejos no se ven.
                let seen = VisibilityRange::abrupt(0.0, 260.0);
                let mut own = Vec::new();
                own.push(commands.spawn((Mesh3d(pole.clone()), MeshMaterial3d(pole_mat.clone()), Transform::from_translation(base + Vec3::Y * 1.5), seen.clone())).id());
                own.push(commands.spawn((
                    seen.clone(),
                    Mesh3d(housing.clone()),
                    MeshMaterial3d(pole_mat.clone()),
                    Transform::from_translation(base + Vec3::Y * 3.15)
                        .looking_to(Vec3::new(-d[0], 0.0, -d[1]), Vec3::Y),
                )).id());
                for (color, y) in [(2u8, 3.48f32), (1, 3.15), (0, 2.82)] {
                    own.push(commands.spawn((
                        seen.clone(),
                        SignalLamp { sim: sim_idx, intersection: ix, approach: ap as u8, color },
                        Mesh3d(lamp.clone()),
                        MeshMaterial3d(lamp_mats[3].clone()),
                        Transform::from_translation(base + Vec3::Y * y + Vec3::new(-d[0], 0.0, -d[1]) * 0.18),
                    )).id());
                }
                for e in own.into_iter().filter(|_| parts) {
                    commands.entity(e).insert(OfDistrict(zone));
                }
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn step_traffic(
    time: Res<Time>,
    mut traffic: ResMut<Traffic>,
    mut buses: ResMut<Buses>,
    player: Query<&GlobalTransform, With<PlayerCharacter>>,
    player_cars: Query<(Entity, &GlobalTransform, &city_physics::vehicle::VehicleSpec, Option<&LinearVelocity>)>,
    driving: Option<Res<crate::player::Driving>>,
    peds: Query<(&Transform, &crate::pedestrian::Pedestrian)>,
    crowd: Query<&Transform, With<crate::rocketbox::RocketboxPed>>,
    mut cars: Query<(&AiCar, &mut Transform), (Without<crate::pedestrian::Pedestrian>, Without<crate::rocketbox::RocketboxPed>)>,
    mut obstacles: Local<Vec<Vec<Obstacle>>>,
    mut areas: Local<Vec<[f32; 4]>>,
    mut swerve: Local<std::collections::HashMap<(usize, usize), (f32, f32)>>,
) {
    // Obstáculos repartidos por red de calles con margen de 35 m sobre su
    // borde: cada simulación solo comprueba los suyos (antes, todas comprobaban
    // todos, a 64 Hz). El margen cubre el alcance de `obstacle_gap` (30 m).
    let city = crate::city::current();
    if areas.len() != traffic.0.len() {
        *areas = traffic.0.iter().map(|s| area(&s.graph)).collect();
    }
    obstacles.resize_with(traffic.0.len(), Vec::new);
    for v in obstacles.iter_mut() {
        v.clear();
    }
    for sim in &mut traffic.0 {
        sim.above.clear();
        sim.under.clear();
    }
    // `y`: donde hay un paso inferior, dice si estorba arriba o abajo.
    let mut push = |o: Obstacle, y: f32| {
        let [x, z] = o.pos;
        let ceiling = city.dip(x, z).and_then(|d| d.ceiling);
        for (i, [x0, z0, x1, z1]) in areas.iter().enumerate() {
            if (x0 - x).max(x - x1).max(0.0).hypot((z0 - z).max(z - z1).max(0.0)) < 35.0 {
                match ceiling {
                    None => obstacles[i].push(o),
                    Some(c) if y < c => traffic.0[i].under.push(o),
                    Some(_) => traffic.0[i].above.push(o),
                }
            }
        }
    };
    for t in &player {
        push(Obstacle { pos: [t.translation().x, t.translation().z], radius: 0.4, fixed: false }, t.translation().y);
    }
    // Los vehículos físicos ocupan lo que miden: una fila de círculos a lo largo.
    for (e, t, spec, vel) in &player_cars {
        // Quemado o abandonado: no se va a mover, hay que rodearlo.
        let fixed = driving.as_ref().is_none_or(|d| d.0 != Some(e)) && vel.is_none_or(|v| v.0.length() < 0.3);
        let half = spec.size_m / 2.0;
        let n = ((half.z - half.x) / half.x).ceil().max(1.0) as i32;
        for i in -n..=n {
            let p = t.transform_point(Vec3::Z * (half.z - half.x) * i as f32 / n as f32);
            push(Obstacle { pos: [p.x, p.z], radius: half.x, fixed }, p.y);
        }
    }
    for (t, p) in &peds {
        if p.placed && t.translation.y - crate::city::ground(t.translation) < 2.0 {
            push(Obstacle { pos: [t.translation.x, t.translation.z], radius: 0.35, fixed: false }, t.translation.y);
        }
    }
    for t in &crowd {
        push(Obstacle { pos: [t.translation.x, t.translation.z], radius: 0.35, fixed: false }, t.translation.y);
    }
    let dt = time.delta_secs();
    for (sim, own) in traffic.0.iter_mut().zip(obstacles.iter()) {
        sim.step(dt, own);
    }
    // Paradas del bus: al llegar a la marquesina espera unos segundos y
    // sigue a la siguiente; de la última vuelve a la primera.
    for bus in &mut buses.0 {
        let sim = &mut traffic.0[bus.sim];
        if bus.dwell > 0.0 {
            bus.dwell -= dt;
            if bus.dwell <= 0.0 {
                let stop = sim.graph.bus_stops[bus.route[bus.stop]];
                sim.set_destination_lane(bus.id, stop.lane, stop.s);
            }
        } else if sim.to_destination(bus.id).is_some_and(|d| d < 2.6)
            && sim.index_of(bus.id).is_some_and(|i| sim.vehicles[i].v < 0.05)
        {
            bus.stop = (bus.stop + 1) % bus.route.len();
            bus.dwell = 7.0;
        }
    }
    for (car, mut t) in &mut cars {
        let sim = &traffic.0[car.sim];
        let Some(i) = sim.index_of(car.id as u32) else { continue };
        let v = &sim.vehicles[i];
        let (c, d) = sim.pose(v);
        // Al cambiar de lado gira el morro hacia donde va.
        let (lateral, yaw) = swerve.entry((car.sim, car.id)).or_insert((v.lateral, 0.0));
        let side = (v.lateral - *lateral) / dt.max(1e-4);
        *lateral = v.lateral;
        let want = if v.v > 0.2 && side.abs() < 10.0 { side.atan2(v.v.max(1.5)).clamp(-0.45, 0.45) } else { 0.0 };
        *yaw += (want - *yaw) * (dt * 5.0).min(1.0);
        *t = ride(sim.graph.lane(v.lane), c, d, car.y);
        t.rotate_local_y(-*yaw);
    }
}

/// Rectángulo que ocupa una red de calles.
fn area(graph: &LaneGraph) -> [f32; 4] {
    graph.lanes.iter().flat_map(|l| &l.waypoints).fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |[x0, z0, x1, z1], [x, z]| [x0.min(*x), z0.min(*z), x1.max(*x), z1.max(*z)])
}

/// Lejos y a la espalda de la cámara (o muy lejos): se puede quitar o mover
/// algo sin que se note.
pub fn unseen(cam: &Transform, p: Vec3) -> bool {
    let to = p - cam.translation;
    let d = to.length();
    d > 130.0 || (d > 18.0 && cam.forward().dot(to / d.max(0.1)) < 0.3)
}

/// Más que la espera de cualquier semáforo.
const STUCK_S: f32 = 50.0;

/// Atasco sin salida: el coche que lleva mucho parado pasa a otra calle libre,
/// cuando no se le ve. El autobús, que va por su ruta, se queda.
fn clear_jams(time: Res<Time>, mut wait: Local<f32>, mut traffic: ResMut<Traffic>, cam: Query<&Transform, With<crate::player::MainCamera>>, cars: Query<(&AiCar, &Transform, Has<Character>), Without<crate::police::PoliceCar>>) {
    *wait -= time.delta_secs();
    let Ok(cam) = cam.single() else { return };
    if *wait > 0.0 {
        return;
    }
    *wait = 0.7;
    let at = [cam.translation.x, cam.translation.z];
    for (car, t, own) in &cars {
        let sim = &mut traffic.0[car.sim];
        let id = car.id as u32;
        if sim.waiting_s(id) > STUCK_S && unseen(cam, t.translation) && (own || sim.index_of(id).is_some_and(|i| sim.vehicles[i].length < crate::driving::BUS_HALF_M * 2.0)) && sim.relocate(id, at, 70.0) {
            return;
        }
    }
}

/// Hondura (m) a la que esperan los coches apartados, cada uno en su plaza.
const GARAGE_Y: f32 = -3000.0;
/// Cada cuánto se reparte el tráfico (s) y cuántos coches se sacan cada vez.
const CIRCULATE_S: f32 = 0.25;
const OUT_AT_ONCE: usize = 3;

/// En una ciudad que se carga por partes, el tráfico acompaña a quien juega: hay tantos coches como piden
/// los distritos montados. El que entra en uno dormido vuelve a salir en otra calle, siempre donde no se
/// le vea, y el que sobra se aparta. Los autobuses siguen con su línea por toda la ciudad.
#[allow(clippy::type_complexity)]
fn circulate(
    time: Res<Time>,
    mut wait: Local<f32>,
    mut traffic: ResMut<Traffic>,
    districts: Option<Res<Districts>>,
    mut known: Local<Vec<usize>>,
    mut zones: Local<Vec<Vec<usize>>>,
    cam: Query<&Transform, (With<crate::player::MainCamera>, Without<AiCar>)>,
    mut cars: Query<(&AiCar, &mut Transform, &mut Visibility), (With<Character>, Without<crate::police::PoliceCar>)>,
) {
    *wait -= time.delta_secs();
    let (Some(districts), Ok(cam)) = (districts.filter(|d| !d.whole()), cam.single()) else { return };
    if *wait > 0.0 {
        return;
    }
    *wait = CIRCULATE_S;
    let city = crate::city::current();
    if zones.is_empty() {
        *zones = traffic.0.iter().map(|s| s.graph.lanes.iter().map(zone_of).collect()).collect();
    }
    let now: Vec<usize> = districts.awake().collect();
    if now != *known {
        for (sim, zones) in traffic.0.iter_mut().zip(zones.iter()) {
            sim.set_asleep(|l| !districts.is_awake(zones[l.id.0 as usize]));
        }
        *known = now;
    }
    // Tampoco al lado de quien juega, aunque mire a otra parte.
    const APART_M: f32 = 70.0;
    let hidden = |p: Vec3| unseen(cam, p) && districts.eyes.first().is_none_or(|me| Vec2::from(*me).distance(p.xz()) > APART_M);
    let suits = |p: [f32; 2]| hidden(crate::city::spot(p, 0.0));
    for (i, sim) in traffic.0.iter_mut().enumerate() {
        let wanted: usize = city.networks[i].iter().filter(|z| districts.is_awake(**z)).map(|z| city.zones[*z].cars).sum();
        let mut going = cars.iter().filter(|c| c.0.sim == i && sim.index_of(c.0.id as u32).is_some()).count();
        let mut out = OUT_AT_ONCE;
        for (car, mut t, mut vis) in cars.iter_mut().filter(|c| c.0.sim == i) {
            let id = car.id as u32;
            let on = sim.index_of(id).map(|k| sim.vehicles[k].lane);
            let lost = on.is_some_and(|l| sim.is_asleep(l));
            match on {
                Some(_) if (lost || going > wanted) && hidden(t.translation) => {
                    if going <= wanted && out > 0 && sim.bring_back(id, suits) {
                        out -= 1;
                        continue;
                    }
                    sim.rest(id);
                    going -= 1;
                    t.translation = Vec3::new(id as f32 * 14.0, GARAGE_Y, i as f32 * 14.0);
                    vis.set_if_neq(Visibility::Hidden);
                }
                None if going < wanted && out > 0 && *vis == Visibility::Hidden && sim.bring_back(id, suits) => {
                    out -= 1;
                    going += 1;
                    vis.set_if_neq(Visibility::Inherited);
                }
                _ => {}
            }
        }
    }
}

/// Radio en que se reparten los coches de un municipio (m), y a partir de cuál se traen de vuelta.
const AROUND_M: f32 = 260.0;
const ASTRAY_M: f32 = 330.0;

/// En un municipio, el coche que se queda lejos vuelve a salir en otra calle cerca de quien juega, donde
/// no se le ve aparecer.
fn keep_around(time: Res<Time>, mut wait: Local<f32>, mut traffic: ResMut<Traffic>, buses: Res<Buses>, player: Query<&Transform, With<PlayerCharacter>>, cars: Query<(&AiCar, &Transform), (Without<crate::police::PoliceCar>, Without<PlayerCharacter>)>) {
    *wait -= time.delta_secs();
    let Ok(player) = player.single() else { return };
    if *wait > 0.0 || crate::city::current().extent.is_none() {
        return;
    }
    *wait = 0.2;
    let at = player.translation;
    let mut astray: Vec<_> = cars
        .iter()
        .filter(|(c, t)| t.translation.xz().distance(at.xz()) > ASTRAY_M && !buses.0.iter().any(|b| b.sim == c.sim && b.id == c.id as u32))
        .map(|(c, t)| (t.translation.distance_squared(at), c.sim, c.id as u32))
        .collect();
    astray.sort_by(|a, b| b.0.total_cmp(&a.0));
    for (_, sim, id) in astray.into_iter().take(3) {
        traffic.0[sim].relocate(id, [at.x, at.z], 140.0);
    }
}

fn update_lamps(traffic: Res<Traffic>, mats: Res<LampMaterials>, mut lamps: Query<(&SignalLamp, &mut MeshMaterial3d<StandardMaterial>)>) {
    for (lamp, mut m) in &mut lamps {
        let light = traffic.0[lamp.sim].signals[lamp.intersection].light_for(lamp.approach);
        let active = match light {
            Light::Green => 0,
            Light::Yellow => 1,
            Light::Red => 2,
        };
        let h = &mats.0[if active == lamp.color { lamp.color as usize } else { 3 }];
        if m.0 != *h {
            m.0 = h.clone();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_class_has_its_character_and_a_truck_stands_on_the_ground() {
        for d in [Drives::Utilitario, Drives::Berlina, Drives::Todoterreno, Drives::Deportivo, Drives::Camion, Drives::Patinete] {
            assert_eq!(drives(stock(d)), Some(d));
        }
        let truck = VehicleSpec::TRUCK.fitted(Vec3::new(2.5, 3.6, 9.0));
        assert!((traffic_box(&truck).y - 3.6).abs() < 1e-4, "{}", traffic_box(&truck));
        assert_eq!(traffic_box(&VehicleSpec::SCOOTER).y, CAR_HEIGHT);
        assert!(cruise(&VehicleSpec::SCOOTER) < 7.0 && cruise(&truck) <= 12.0 && cruise(&VehicleSpec::SUV).is_infinite());
    }
}
