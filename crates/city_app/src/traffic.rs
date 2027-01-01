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

pub use gameplay::cars::{Traffic, AiCar, unseen};
use avian3d::prelude::*;
use bevy::camera::visibility::VisibilityRange;
use bevy::prelude::*;
use crate::driving::Character;
use crate::parcel::AssetsRoot;
use city_physics::character::PlayerCharacter;
use city_physics::tuning::{self, tuned};
use city_physics::vehicle::VehicleSpec;
use city_proto::cars::{Drives, PAINTS, STREET};
use city_proto::city::City;
use city_proto::data::{detail, loading};
use city_render::car_models::{RealCar, RealCars};
use city_stream::Districts;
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
            .add_systems(Startup, spawn_traffic)
            .add_systems(FixedUpdate, step_traffic.run_if(crate::diag::ia_encendida))
            // Sin orden entre los dos primeros: pedirlo costaría una pausa en cada fotograma para vaciar órdenes.
            .add_systems(Update, (stand_lamps, update_lamps, (circulate, clear_jams).chain().run_if(crate::diag::ia_encendida)).run_if(crate::hud::not_paused));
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
    /// El que pide `OC_DEMO_CAR`: lo lleva el primer coche de su clase, por raro que sea.
    asked: Option<RealCar>,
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

    /// Chapa del color número `color` para ese modelo o, sin él, para los coches de siempre.
    fn coat(&mut self, kind: Option<&RealCar>, color: usize, materials: &mut Assets<StandardMaterial>) -> Handle<StandardMaterial> {
        let color = color % PAINTS.len();
        let Some(kind) = kind else { return self.paints[color].clone() };
        let tint = kind.0.file.tint(color, PAINTS[color].1);
        self.real_paint.entry((kind.name().to_owned(), color)).or_insert_with(|| self.real.paint(kind, tint, materials)).clone()
    }

    /// Le cuelga la carrocería; devuelve `spec` con las medidas del modelo que le ha tocado. `moving`: es
    /// para el tráfico, donde el origen va en el centro de su caja ([`traffic_box`]).
    #[allow(clippy::too_many_arguments)]
    fn dress(&mut self, commands: &mut Commands, materials: &mut Assets<StandardMaterial>, e: Entity, model: city_render::car::CarModel, spec: VehicleSpec, look: CarLook, known: Option<&str>, moving: bool) -> VehicleSpec {
        let color = look.color % PAINTS.len();
        commands.entity(e).insert(CarLook { color, ..look });
        let asked = if moving { self.asked.take_if(|c| Some(c.0.file.drives) == drives(spec)) } else { None };
        let kind = known.and_then(|id| self.real.named(id)).or(asked).or_else(|| self.real.pick(STREET, Some(drives(spec)?), look.id.wrapping_add(self.draw)));
        let Some(kind) = kind.filter(|_| !self.plain) else {
            let paint = self.coat(None, color, materials);
            commands.entity(e).with_children(|p| self.kit.spawn(p, model, &paint, false));
            return spec;
        };
        self.real.ready(&kind, commands, materials);
        let paint = self.coat(Some(&kind), color, materials);
        // Lo mismo que se conduce en car-editor.
        let spec = self.real.size(&kind).map_or(spec, |s| tuned(tuning::stock(spec, &kind.0.file, s), &kind.0.tuning));
        let up = if moving { (CAR_HEIGHT - traffic_box(&spec).y) / 2.0 } else { 0.0 };
        commands.entity(e).with_children(|p| self.real.spawn(p, &kind, &paint, up));
        commands.entity(e).insert(kind);
        spec
    }
}

/// Cambia la chapa de `car` por la de su color número `color`, y se guarda con la partida. Nada si no lleva
/// chapa de la que se pinta, como un taxi.
#[allow(clippy::type_complexity)]
pub fn repaint(
    In((car, color)): In<(Entity, usize)>,
    mut looks: ResMut<CarLooks>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut cars: Query<(&mut CarLook, Option<&RealCar>)>,
    children: Query<&Children>,
    mut pieces: Query<&mut MeshMaterial3d<StandardMaterial>>,
) -> bool {
    let Ok((mut look, real)) = cars.get_mut(car) else { return false };
    let (old, new) = (looks.coat(real, look.color, &mut materials), looks.coat(real, color, &mut materials));
    let mut done = false;
    for e in children.iter_descendants(car) {
        if let Ok(mut m) = pieces.get_mut(e)
            && m.0 == old
        {
            m.0 = new.clone();
            done = true;
        }
    }
    if done {
        look.color = color;
    }
    done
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
    // Donde está quien juega; en una prueba sin ciudad montada, en ninguna parte.
    let me = districts.as_deref().and_then(|d| d.eyes.first()).copied();
    let near = loading().cars.around.on;
    let (mut sims, mut buses, mut taxis) = (Vec::new(), Vec::new(), Vec::new());
    let city = crate::city::current();
    for (i, network) in city.networks.iter().enumerate() {
        let zones = || network.iter().map(|z| &city.zones[*z]);
        // Los que hacen falta donde más se juntan. Van y vienen con quien juega ([`circulate`]).
        let count = match me {
            None => network.iter().map(|z| cars_of(&cfg, city, *z)).sum(),
            Some(_) => zones().flat_map(|z| spots(z.rect())).map(|p| cars_around(&cfg, city, i, p)).max().unwrap_or(0),
        };
        let (graph, seed) = (LaneGraph::network(city, i), cfg.seed.wrapping_add(i as u64));
        let mut sim = TrafficSim::among(graph, count, seed, |l| me.is_none_or(|p| Vec2::from(l.waypoints[0]).distance(p.into()) < near));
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
    let asked = std::env::var("OC_DEMO_CAR").ok().and_then(|id| real.named(&id));
    let mut looks = CarLooks {
        kit: city_render::car::CarKit::new(&mut meshes, &mut materials),
        real,
        paints: PAINTS.iter().map(|&(_, [r, g, b])| materials.add(city_render::car::car_paint(r, g, b))).collect(),
        real_paint: default(),
        plain: std::env::var_os("OC_SIN_MODELOS").is_some(),
        draw: draw(),
        asked,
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
                let (model, lod) = if is_bus { ("bus", detail().buses.full) } else { ("taxi", detail().taxis.full) };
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
            // Los que aquí no hacen falta esperan apartados.
            if me.is_some_and(|p| !is_bus && !is_taxi && v.id as usize >= cars_around(&cfg, city, sim_idx, p)) {
                sim.rest(v.id);
                commands.entity(entity).insert((garage(sim_idx, v.id), Visibility::Hidden));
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

/// Coches que pide un distrito hecho a mano.
fn cars_of(cfg: &TrafficConfig, city: &City, zone: usize) -> usize {
    cfg.count.filter(|_| !city.zones[zone].is_free()).unwrap_or(city.zones[zone].cars)
}

/// Esquinas, lados y centro de un rectángulo.
fn spots([x0, z0, x1, z1]: [f32; 4]) -> impl Iterator<Item = [f32; 2]> {
    (0..9).map(move |k| [x0 + (x1 - x0) * (k % 3) as f32 / 2.0, z0 + (z1 - z0) * (k / 3) as f32 / 2.0])
}

/// Coches que tocan alrededor de `p` por la red de calles `network`: los de cada distrito, por la parte de él
/// que se tiene cerca. Un municipio dice cuántos quiere en total.
fn cars_around(cfg: &TrafficConfig, city: &City, network: usize, p: [f32; 2]) -> usize {
    if let Some(e) = city.extent.as_ref().filter(|_| network == 0) {
        return e.cars;
    }
    const SIDE: usize = 8;
    let near = loading().cars.around.on;
    let share = |[x0, z0, x1, z1]: [f32; 4]| {
        let inside = |k: &usize| {
            let at = |low: f32, high: f32, n: usize| low + (high - low) * (n as f32 + 0.5) / SIDE as f32;
            (at(x0, x1, k % SIDE) - p[0]).hypot(at(z0, z1, k / SIDE) - p[1]) < near
        };
        (0..SIDE * SIDE).filter(inside).count() as f32 / (SIDE * SIDE) as f32
    };
    city.networks[network].iter().map(|z| cars_of(cfg, city, *z) as f32 * share(city.zones[*z].rect())).sum::<f32>().round() as usize
}

/// Plaza en la que espera un coche apartado.
fn garage(sim: usize, id: u32) -> Transform {
    Transform::from_xyz(id as f32 * 14.0, GARAGE_Y, sim as f32 * 14.0)
}

/// Pone los semáforos de los cruces que se tienen cerca y quita los demás.
fn stand_lamps(
    time: Res<Time>,
    mut wait: Local<f32>,
    mut commands: Commands,
    traffic: Res<Traffic>,
    kit: Res<LampKit>,
    mats: Res<LampMaterials>,
    districts: Option<Res<Districts>>,
    mut standing: Local<std::collections::HashMap<(usize, usize), Vec<Entity>>>,
) {
    *wait -= time.delta_secs();
    if *wait > 0.0 {
        return;
    }
    *wait = 0.25;
    let LampKit { pole, lamp, housing, paint: pole_mat } = &*kit;
    let lamp_mats = &mats.0;
    let reach = loading().squares.mid;
    for (sim_idx, sim) in traffic.0.iter().enumerate() {
        for (ix, inter) in sim.graph.intersections.iter().enumerate().filter(|x| x.1.signalized) {
            let Some(at) = inter.approaches.first().map(|l| sim.graph.lane(*l)).map(|l| l.pose_at(l.length).0) else { continue };
            let d = districts.as_ref().and_then(|d| d.eyes.iter().map(|e| Vec2::from(*e).distance(at.into())).min_by(f32::total_cmp)).unwrap_or(0.0);
            let there = standing.contains_key(&(sim_idx, ix));
            if there == reach.holds(d, there) {
                continue;
            }
            if there {
                standing.remove(&(sim_idx, ix)).into_iter().flatten().for_each(|e| commands.entity(e).try_despawn());
                continue;
            }
            let mut own = Vec::new();
            for (ap, lane) in inter.approaches.iter().enumerate() {
                let l = sim.graph.lane(*lane);
                let (p, d) = l.pose_at(l.length);
                // Derecha del sentido de marcha: (−dz, dx).
                let side = [-d[1], d[0]];
                let off = lamp_offset(&sim.graph, l, crate::city::is_free(Vec3::new(p[0], 0.0, p[1])));
                let base = crate::city::spot([p[0] + side[0] * off, p[1] + side[1] * off], 0.0);
                let seen = VisibilityRange::abrupt(0.0, detail().street.signals);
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
            }
            standing.insert((sim_idx, ix), own);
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
    // `y`: donde hay dos alturas, dice si estorba arriba o abajo.
    let mut push = |o: Obstacle, y: f32| {
        let [x, z] = o.pos;
        let split = city.split(x, z);
        for (i, [x0, z0, x1, z1]) in areas.iter().enumerate() {
            if (x0 - x).max(x - x1).max(0.0).hypot((z0 - z).max(z - z1).max(0.0)) < 35.0 {
                match split {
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

/// El tráfico acompaña a quien juega: por las calles de alrededor hay los coches que piden
/// ([`cars_around`]). El que se queda lejos vuelve a salir en otra, siempre donde no se le vea, y el que
/// sobra se aparta. Los autobuses siguen con su línea por toda la ciudad.
#[allow(clippy::type_complexity)]
fn circulate(
    time: Res<Time>,
    mut wait: Local<f32>,
    cfg: Res<TrafficConfig>,
    mut traffic: ResMut<Traffic>,
    districts: Option<Res<Districts>>,
    cam: Query<&Transform, (With<crate::player::MainCamera>, Without<AiCar>)>,
    mut cars: Query<(&AiCar, &mut Transform, &mut Visibility, &Character), Without<crate::police::PoliceCar>>,
) {
    *wait -= time.delta_secs();
    let (Some(me), Ok(cam)) = (districts.and_then(|d| d.eyes.first().copied()), cam.single()) else { return };
    if *wait > 0.0 {
        return;
    }
    *wait = CIRCULATE_S;
    let city = crate::city::current();
    let reach = loading();
    let far = |p: Vec3| Vec2::from(me).distance(p.xz());
    // Tampoco al lado de quien juega, aunque mire a otra parte.
    const APART_M: f32 = 70.0;
    let hidden = |p: Vec3| far(p) > APART_M && unseen(cam, p);
    let suits = |p: [f32; 2]| hidden(crate::city::spot(p, 0.0));
    for (i, sim) in traffic.0.iter_mut().enumerate() {
        sim.set_reach(me, reach.squares.mid.on);
        // El taxi es de más.
        let taxis = cars.iter().filter(|c| c.0.sim == i && c.3.0 == VehicleSpec::TAXI).count();
        let wanted = cars_around(&cfg, city, i, me) + taxis;
        let mut going = cars.iter().filter(|c| c.0.sim == i && sim.index_of(c.0.id as u32).is_some()).count();
        let mut out = OUT_AT_ONCE;
        for (car, mut t, mut vis, _) in cars.iter_mut().filter(|c| c.0.sim == i) {
            let id = car.id as u32;
            let mut bring = |sim: &mut TrafficSim| out > 0 && sim.bring_back(id, me, reach.cars.around.on, suits) && { out -= 1; true };
            if sim.index_of(id).is_some() {
                let lost = far(t.translation) > reach.cars.around.off;
                if !(lost || going > wanted) || !hidden(t.translation) || (going <= wanted && bring(sim)) {
                    continue;
                }
                sim.rest(id);
                going -= 1;
                *t = garage(i, id);
                vis.set_if_neq(Visibility::Hidden);
            } else if going < wanted && *vis == Visibility::Hidden && bring(sim) {
                going += 1;
                vis.set_if_neq(Visibility::Inherited);
            }
        }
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

    /// Los coches de un distrito son los que dice su ciudad si se tiene todo a mano, y menos si solo se tiene
    /// un trozo. Un municipio los dice en total.
    #[test]
    fn cars_go_with_the_part_of_the_city_at_hand() {
        let root = city_proto::city::cities_dir();
        let cfg = TrafficConfig::default();
        let mut city = City::load(&root.join("ejemplo")).unwrap();
        let (i, z) = city.networks.iter().enumerate().find_map(|(i, n)| (n.len() == 1).then(|| (i, n[0]))).expect("una red de un solo distrito");
        let [x0, z0, x1, z1] = city.zones[z].rect();
        city.zones[z].cars = 100;
        let from = |p| cars_around(&cfg, &city, i, p);
        let mid = [(x0 + x1) / 2.0, (z0 + z1) / 2.0];
        assert_eq!(from(mid), 100);
        assert!((60..100).contains(&from([x0, z0])), "{}", from([x0, z0]));
        assert_eq!(from([x0 - 2000.0, z0]), 0);
        assert!(spots(city.zones[z].rect()).any(|p| p == mid));
    }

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
