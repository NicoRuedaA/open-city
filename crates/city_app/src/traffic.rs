//! Tráfico en el juego (Fase 3): dos [`TrafficSim`] en `FixedUpdate` (64 Hz),
//! el del distrito generado (0) y el de la Plaça d'Espanya (1), con vehículos
//! IA como cuerpos cinemáticos (el jugador choca con ellos) y semáforos
//! visibles. El jugador, su vehículo y los peatones (distrito y multitud
//! Rocketbox de la plaza) son obstáculos: los coches ceden el paso en los
//! pasos de peatones.
//!
//! En la plaza circulan además un taxi blanco con cartel y el bus EMT
//! articulado verde/blanco de 12 m, dentro de la simulación (longitud y
//! anchura propias en el IDM), que para unos segundos en las marquesinas de
//! les Avingudes (372/452 sur, 420/348 norte) y da la vuelta por el
//! perímetro. El tren de Sóller (automotor y tres coches de madera
//! procedurales) recorre la vía oeste de la estación, para en el andén y
//! vuelve. Todo procedural del proyecto, CC0 (ver CREDITS.md); sin modelos
//! Meshy, cuya licencia sigue sin confirmar.

use avian3d::prelude::*;
use bevy::prelude::*;
use city_physics::character::PlayerCharacter;
use city_sim::traffic::{LaneGraph, Light, Obstacle, TrafficSim, VEHICLE_LENGTH_M, VEHICLE_WIDTH_M};
use city_types::DistrictCoord;

#[derive(Resource, Clone, Copy)]
pub struct TrafficConfig {
    pub count: usize,
    pub seed: u64,
}

impl Default for TrafficConfig {
    fn default() -> Self {
        Self { count: 30, seed: 42 }
    }
}

/// Simulaciones vivas: [0] distrito generado, [1] Plaça d'Espanya.
#[derive(Resource)]
pub struct Traffic(pub Vec<TrafficSim>);

/// Vehículo de una simulación que representa la entidad.
#[derive(Component)]
pub struct AiCar {
    pub sim: usize,
    pub id: usize,
    /// Cota del origen de la entidad (centro del colisionador).
    pub y: f32,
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

/// Bus EMT de la plaza: parada siguiente y cuenta atrás de la parada actual.
#[derive(Resource)]
struct BusState {
    id: u32,
    stop: usize,
    dwell: f32,
}

/// Tren de Sóller: centro del convoy en z, velocidad con signo y destino.
#[derive(Resource)]
struct TrainState {
    z: f32,
    v: f32,
    target: usize,
    dwell: f32,
}

/// Coche del tren, con su desplazamiento en z respecto al centro del convoy.
#[derive(Component)]
struct TrainCar {
    offset: f32,
}

/// Destinos del tren en z: andén, extremo sur, andén, extremo norte.
const TRAIN_TARGETS: [f32; 4] = [64.0, 88.0, 64.0, 40.0];
/// Vía oeste de la estación: de (370, −2) a (368, 122), junto al andén.
fn track_x(z: f32) -> f32 {
    370.0 - 2.0 * (z + 2.0) / 124.0
}

pub struct TrafficPlugin;

impl Plugin for TrafficPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<TrafficConfig>()
            .add_systems(Startup, spawn_traffic)
            .add_systems(FixedUpdate, (step_traffic, step_train))
            .add_systems(Update, update_lamps);
    }
}

pub const CAR_HEIGHT: f32 = 1.5;
const PLAZA_CARS: usize = 34;
const BUS_LENGTH: f32 = 12.0;
const BUS_WIDTH: f32 = 2.55;

struct CarMeshes {
    body: Handle<Mesh>,
    cabin: Handle<Mesh>,
    roof: Handle<Mesh>,
    wheel: Handle<Mesh>,
    light_bar: Handle<Mesh>,
    bumper: Handle<Mesh>,
    glass: Handle<StandardMaterial>,
    tyre: Handle<StandardMaterial>,
    dark: Handle<StandardMaterial>,
    headlight: Handle<StandardMaterial>,
    taillight: Handle<StandardMaterial>,
}

fn car_meshes(meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>) -> CarMeshes {
    CarMeshes {
        body: meshes.add(Cuboid::new(VEHICLE_WIDTH_M, 0.72, VEHICLE_LENGTH_M)),
        cabin: meshes.add(Cuboid::new(VEHICLE_WIDTH_M - 0.2, 0.5, 1.95)),
        roof: meshes.add(Cuboid::new(VEHICLE_WIDTH_M - 0.14, 0.08, 2.0)),
        wheel: meshes.add(Cylinder::new(0.34, 0.24)),
        light_bar: meshes.add(Cuboid::new(1.4, 0.14, 0.06)),
        bumper: meshes.add(Cuboid::new(VEHICLE_WIDTH_M + 0.04, 0.22, 0.18)),
        glass: materials.add(Color::srgb(0.1, 0.12, 0.15)),
        tyre: materials.add(Color::srgb(0.05, 0.05, 0.06)),
        dark: materials.add(Color::srgb(0.16, 0.16, 0.18)),
        headlight: materials.add(StandardMaterial {
            base_color: Color::srgb(1.0, 0.97, 0.85),
            emissive: LinearRgba::rgb(2.2, 2.0, 1.5),
            ..default()
        }),
        taillight: materials.add(StandardMaterial {
            base_color: Color::srgb(0.7, 0.08, 0.08),
            emissive: LinearRgba::rgb(1.6, 0.15, 0.15),
            ..default()
        }),
    }
}

/// Carrocería procedural compartida: cuerpo, cabina acristalada con techo,
/// ruedas, faros, pilotos y paragolpes. El frente mira a −Z local.
fn spawn_car_visuals(
    parent: &mut ChildSpawnerCommands,
    m: &CarMeshes,
    body_mat: &Handle<StandardMaterial>,
    taxi_sign: Option<&Handle<StandardMaterial>>,
) {
    parent.spawn((Mesh3d(m.body.clone()), MeshMaterial3d(body_mat.clone()), Transform::from_xyz(0.0, -0.13, 0.0)));
    parent.spawn((Mesh3d(m.cabin.clone()), MeshMaterial3d(m.glass.clone()), Transform::from_xyz(0.0, 0.38, 0.3)));
    parent.spawn((Mesh3d(m.roof.clone()), MeshMaterial3d(body_mat.clone()), Transform::from_xyz(0.0, 0.66, 0.3)));
    for x in [-0.82f32, 0.82] {
        for z in [-1.45f32, 1.45] {
            parent.spawn((
                Mesh3d(m.wheel.clone()),
                MeshMaterial3d(m.tyre.clone()),
                Transform::from_xyz(x, -0.41, z).with_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_2)),
            ));
        }
    }
    for x in [-0.55f32, 0.55] {
        parent.spawn((
            Mesh3d(m.light_bar.clone()),
            MeshMaterial3d(m.headlight.clone()),
            Transform::from_xyz(x, -0.02, -2.26).with_scale(Vec3::new(0.32, 1.0, 1.0)),
        ));
        parent.spawn((
            Mesh3d(m.light_bar.clone()),
            MeshMaterial3d(m.taillight.clone()),
            Transform::from_xyz(x, -0.02, 2.26).with_scale(Vec3::new(0.32, 1.0, 1.0)),
        ));
    }
    for z in [-2.28f32, 2.28] {
        parent.spawn((Mesh3d(m.bumper.clone()), MeshMaterial3d(m.dark.clone()), Transform::from_xyz(0.0, -0.38, z)));
    }
    if let Some(sign) = taxi_sign {
        parent.spawn((
            Mesh3d(m.bumper.clone()),
            MeshMaterial3d(sign.clone()),
            Transform::from_xyz(0.0, 0.82, 0.3).with_scale(Vec3::new(0.42, 1.1, 1.8)),
        ));
    }
}

/// Bus EMT articulado procedural (12 m): dos secciones verde/blanco con
/// fuelle, banda de ventanas, puertas a la derecha, ruedas y letrero.
/// El frente mira a −Z local; el origen va a 1,5 m del suelo.
fn spawn_bus_visuals(
    parent: &mut ChildSpawnerCommands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
) {
    let white = materials.add(Color::srgb(0.93, 0.94, 0.92));
    let green = materials.add(Color::srgb(0.05, 0.45, 0.25));
    let glass = materials.add(Color::srgb(0.1, 0.14, 0.18));
    let dark = materials.add(Color::srgb(0.12, 0.12, 0.13));
    let amber = materials.add(StandardMaterial {
        base_color: Color::srgb(0.15, 0.1, 0.02),
        emissive: LinearRgba::rgb(2.4, 1.2, 0.15),
        ..default()
    });
    let section = meshes.add(Cuboid::new(BUS_WIDTH, 2.2, 5.6));
    let skirt = meshes.add(Cuboid::new(BUS_WIDTH + 0.02, 0.75, 5.6));
    let windows = meshes.add(Cuboid::new(BUS_WIDTH + 0.02, 0.9, 5.1));
    let roof = meshes.add(Cuboid::new(BUS_WIDTH - 0.15, 0.18, 5.6));
    for z in [-3.1f32, 3.1] {
        parent.spawn((Mesh3d(section.clone()), MeshMaterial3d(white.clone()), Transform::from_xyz(0.0, 0.35, z)));
        parent.spawn((Mesh3d(skirt.clone()), MeshMaterial3d(green.clone()), Transform::from_xyz(0.0, -0.55, z)));
        parent.spawn((Mesh3d(windows.clone()), MeshMaterial3d(glass.clone()), Transform::from_xyz(0.0, 0.78, z)));
        parent.spawn((Mesh3d(roof.clone()), MeshMaterial3d(white.clone()), Transform::from_xyz(0.0, 1.52, z)));
    }
    // Fuelle de la articulación con costillas.
    let bellows = meshes.add(Cuboid::new(BUS_WIDTH - 0.2, 2.05, 0.85));
    parent.spawn((Mesh3d(bellows), MeshMaterial3d(dark.clone()), Transform::from_xyz(0.0, 0.32, 0.0)));
    let rib = meshes.add(Cuboid::new(BUS_WIDTH - 0.12, 2.1, 0.09));
    for z in [-0.3f32, 0.0, 0.3] {
        parent.spawn((Mesh3d(rib.clone()), MeshMaterial3d(dark.clone()), Transform::from_xyz(0.0, 0.32, z)));
    }
    // Frente: parabrisas, letrero de destino y faros; trasera: pilotos.
    let shield = meshes.add(Cuboid::new(2.3, 1.05, 0.08));
    parent.spawn((Mesh3d(shield), MeshMaterial3d(glass.clone()), Transform::from_xyz(0.0, 0.72, -5.92)));
    let sign = meshes.add(Cuboid::new(1.7, 0.34, 0.08));
    parent.spawn((Mesh3d(sign), MeshMaterial3d(amber), Transform::from_xyz(0.0, 1.38, -5.92)));
    let lamp = meshes.add(Cuboid::new(0.42, 0.2, 0.08));
    let head = materials.add(StandardMaterial {
        base_color: Color::srgb(1.0, 0.97, 0.85),
        emissive: LinearRgba::rgb(2.2, 2.0, 1.5),
        ..default()
    });
    let tail = materials.add(StandardMaterial {
        base_color: Color::srgb(0.7, 0.08, 0.08),
        emissive: LinearRgba::rgb(1.6, 0.15, 0.15),
        ..default()
    });
    for x in [-0.85f32, 0.85] {
        parent.spawn((Mesh3d(lamp.clone()), MeshMaterial3d(head.clone()), Transform::from_xyz(x, -0.35, -5.92)));
        parent.spawn((Mesh3d(lamp.clone()), MeshMaterial3d(tail.clone()), Transform::from_xyz(x, -0.35, 5.92)));
    }
    // Montantes blancos sobre la banda de ventanas.
    let pillar = meshes.add(Cuboid::new(BUS_WIDTH + 0.04, 0.92, 0.14));
    for z in [-5.2f32, -4.0, -2.8, -1.6, 1.6, 2.8, 4.0, 5.2] {
        parent.spawn((Mesh3d(pillar.clone()), MeshMaterial3d(white.clone()), Transform::from_xyz(0.0, 0.78, z)));
    }
    // Puertas del lado derecho (+X local): cristal arriba, verde abajo.
    let door_glass = meshes.add(Cuboid::new(0.06, 1.05, 1.1));
    let door_low = meshes.add(Cuboid::new(0.06, 0.85, 1.1));
    for z in [-4.7f32, 1.7] {
        parent.spawn((Mesh3d(door_glass.clone()), MeshMaterial3d(glass.clone()), Transform::from_xyz(BUS_WIDTH / 2.0 + 0.02, 0.42, z)));
        parent.spawn((Mesh3d(door_low.clone()), MeshMaterial3d(green.clone()), Transform::from_xyz(BUS_WIDTH / 2.0 + 0.02, -0.52, z)));
    }
    // Tres ejes.
    let wheel = meshes.add(Cylinder::new(0.48, 0.32));
    for x in [-1.12f32, 1.12] {
        for z in [-4.3f32, 1.3, 4.4] {
            parent.spawn((
                Mesh3d(wheel.clone()),
                MeshMaterial3d(dark.clone()),
                Transform::from_xyz(x, -1.02, z).with_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_2)),
            ));
        }
    }
}

/// Coche de madera del tren de Sóller procedural: bajo de caoba, alto crema,
/// banda de ventanas con montantes, techo de claraboya, bogies y ruedas.
/// El automotor lleva pantógrafo y faro. Origen en el suelo, eje z longitudinal.
fn spawn_train_car_visuals(
    parent: &mut ChildSpawnerCommands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    motor: bool,
) {
    let mahogany = materials.add(Color::srgb(0.34, 0.15, 0.08));
    let cream = materials.add(Color::srgb(0.9, 0.82, 0.62));
    let glass = materials.add(Color::srgb(0.12, 0.16, 0.2));
    let roof_mat = materials.add(Color::srgb(0.32, 0.3, 0.3));
    let dark = materials.add(Color::srgb(0.1, 0.1, 0.11));
    fn piece(
        parent: &mut ChildSpawnerCommands,
        meshes: &mut Assets<Mesh>,
        size: Vec3,
        pos: Vec3,
        mat: &Handle<StandardMaterial>,
    ) {
        parent.spawn((Mesh3d(meshes.add(Cuboid::from_size(size))), MeshMaterial3d(mat.clone()), Transform::from_translation(pos)));
    }
    piece(parent, meshes, Vec3::new(1.6, 0.5, 9.6), Vec3::new(0.0, 0.55, 0.0), &dark);
    piece(parent, meshes, Vec3::new(2.7, 1.1, 10.0), Vec3::new(0.0, 1.35, 0.0), &mahogany);
    piece(parent, meshes, Vec3::new(2.7, 1.0, 10.0), Vec3::new(0.0, 2.4, 0.0), &cream);
    piece(parent, meshes, Vec3::new(2.72, 0.72, 9.2), Vec3::new(0.0, 2.48, 0.0), &glass);
    for i in 0..8 {
        let z = -4.0 + i as f32 * 1.14;
        piece(parent, meshes, Vec3::new(2.74, 0.78, 0.16), Vec3::new(0.0, 2.48, z), &cream);
    }
    // Franja y testeros con puerta de intercomunicación.
    piece(parent, meshes, Vec3::new(2.72, 0.14, 10.0), Vec3::new(0.0, 1.92, 0.0), &cream);
    for z in [-5.02f32, 5.02] {
        piece(parent, meshes, Vec3::new(1.1, 2.1, 0.08), Vec3::new(0.0, 1.95, z), &mahogany);
        piece(parent, meshes, Vec3::new(0.8, 0.8, 0.1), Vec3::new(0.0, 2.5, z), &glass);
    }
    // Techo con claraboya.
    piece(parent, meshes, Vec3::new(2.9, 0.16, 10.3), Vec3::new(0.0, 3.0, 0.0), &roof_mat);
    piece(parent, meshes, Vec3::new(1.7, 0.34, 8.4), Vec3::new(0.0, 3.24, 0.0), &cream);
    piece(parent, meshes, Vec3::new(1.82, 0.12, 8.6), Vec3::new(0.0, 3.46, 0.0), &roof_mat);
    // Bogies y ruedas sobre los raíles (±0,72 m).
    let wheel = meshes.add(Cylinder::new(0.42, 0.14));
    for bz in [-3.4f32, 3.4] {
        piece(parent, meshes, Vec3::new(2.0, 0.45, 2.3), Vec3::new(0.0, 0.38, bz), &dark);
        for x in [-0.72f32, 0.72] {
            for dz in [-0.8f32, 0.8] {
                parent.spawn((
                    Mesh3d(wheel.clone()),
                    MeshMaterial3d(dark.clone()),
                    Transform::from_xyz(x, 0.42, bz + dz).with_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_2)),
                ));
            }
        }
    }
    if motor {
        // Pantógrafo de rombo y faro delantero (testero norte, −Z).
        let arm = meshes.add(Cuboid::new(0.07, 1.5, 0.07));
        for (z, tilt) in [(-0.44f32, 0.62f32), (0.44, -0.62), (-0.44, -0.62), (0.44, 0.62)] {
            parent.spawn((
                Mesh3d(arm.clone()),
                MeshMaterial3d(dark.clone()),
                Transform::from_xyz(0.0, 4.15, z).with_rotation(Quat::from_rotation_x(tilt)),
            ));
        }
        piece(parent, meshes, Vec3::new(1.5, 0.07, 0.28), Vec3::new(0.0, 4.82, 0.0), &dark);
        piece(parent, meshes, Vec3::new(0.9, 0.1, 1.6), Vec3::new(0.0, 3.56, 0.0), &dark);
        let lamp = materials.add(StandardMaterial {
            base_color: Color::srgb(1.0, 0.95, 0.8),
            emissive: LinearRgba::rgb(2.5, 2.2, 1.4),
            ..default()
        });
        parent.spawn((
            Mesh3d(meshes.add(Sphere::new(0.17))),
            MeshMaterial3d(lamp),
            Transform::from_xyz(0.0, 2.95, -5.15),
        ));
    }
}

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

fn spawn_traffic(
    mut commands: Commands,
    cfg: Res<TrafficConfig>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let mut sims = vec![
        TrafficSim::new(LaneGraph::district(DistrictCoord::new(0, 0)), cfg.count, cfg.seed),
        TrafficSim::new(LaneGraph::plaza(), PLAZA_CARS, cfg.seed.wrapping_add(1)),
    ];
    // Taxi y bus de la plaza, colocados en les Avingudes sin solapar.
    let plaza = &mut sims[1];
    let taxi_lane = plaza
        .graph
        .lanes
        .iter()
        .filter(|l| l.kind == city_sim::traffic::LaneKind::Road)
        .min_by_key(|l| {
            let (p, d) = l.pose_at(l.length / 2.0);
            // Carril interior sentido este a la altura de x 330.
            let target = [330.0, 177.25];
            let dist = ((p[0] - target[0]).powi(2) + (p[1] - target[1]).powi(2)) as i32;
            if d[0] > 0.5 { dist } else { dist + 100_000 }
        })
        .map(|l| l.id)
        .expect("carril de taxi");
    let taxi_s = free_s(plaza, taxi_lane, &[70.0, 45.0, 95.0, 25.0]);
    let taxi_id = plaza.add_vehicle(taxi_lane, taxi_s, VEHICLE_LENGTH_M, VEHICLE_WIDTH_M, f32::INFINITY);
    let stop0 = plaza.graph.bus_stops[0];
    let bus_s = free_s(plaza, stop0.lane, &[55.0, 35.0, 75.0, 15.0]);
    let bus_id = plaza.add_vehicle(stop0.lane, bus_s, BUS_LENGTH, BUS_WIDTH, 8.0);
    plaza.set_destination_lane(bus_id, stop0.lane, stop0.s);
    commands.insert_resource(BusState { id: bus_id, stop: 0, dwell: 0.0 });

    let car = car_meshes(&mut meshes, &mut materials);
    let colors = [(0.2, 0.3, 0.6), (0.85, 0.85, 0.8), (0.15, 0.15, 0.15), (0.6, 0.6, 0.62), (0.3, 0.5, 0.3), (0.8, 0.6, 0.2)];
    let mats: Vec<_> = colors.iter().map(|&(r, g, b)| materials.add(Color::srgb(r, g, b))).collect();
    let taxi_mat = materials.add(Color::srgb(0.96, 0.96, 0.94));
    let taxi_sign = materials.add(StandardMaterial {
        base_color: Color::srgb(0.95, 0.9, 0.6),
        emissive: LinearRgba::rgb(1.4, 1.2, 0.5),
        ..default()
    });
    for (sim_idx, sim) in sims.iter().enumerate() {
        for v in &sim.vehicles {
            let (c, d) = sim.pose(v);
            let is_bus = sim_idx == 1 && v.id == bus_id;
            let is_taxi = sim_idx == 1 && v.id == taxi_id;
            let (y, size) = if is_bus {
                (1.5, Vec3::new(BUS_WIDTH, 3.0, BUS_LENGTH))
            } else {
                (CAR_HEIGHT / 2.0, Vec3::new(VEHICLE_WIDTH_M, CAR_HEIGHT, VEHICLE_LENGTH_M))
            };
            let name = if is_bus {
                "bus EMT".to_string()
            } else if is_taxi {
                "taxi".to_string()
            } else {
                format!("vehículo IA {}-{}", sim_idx, v.id)
            };
            let mut e = commands.spawn((
                Name::new(name),
                AiCar { sim: sim_idx, id: v.id as usize, y },
                RigidBody::Kinematic,
                Collider::cuboid(size.x, size.y, size.z),
                Transform::from_xyz(c[0], y, c[1]).looking_to(Vec3::new(d[0], 0.0, d[1]), Vec3::Y),
                Visibility::default(),
            ));
            if is_bus {
                e.with_children(|p| spawn_bus_visuals(p, &mut meshes, &mut materials));
            } else {
                let mat = if is_taxi { &taxi_mat } else { &mats[(v.id as usize + sim_idx * 3) % mats.len()] };
                e.with_children(|p| spawn_car_visuals(p, &car, mat, is_taxi.then_some(&taxi_sign)));
            }
        }
    }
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
    for (sim_idx, sim) in sims.iter().enumerate() {
        for (ix, inter) in sim.graph.intersections.iter().enumerate() {
            if !inter.signalized {
                continue;
            }
            for (ap, lane) in inter.approaches.iter().enumerate() {
                let l = sim.graph.lane(*lane);
                let (p, d) = l.pose_at(l.length);
                // Derecha del sentido de marcha: (−dz, dx). En la avenida el
                // acceso representativo es el carril interior: el báculo va
                // tras el carril exterior, en la acera.
                let side = [-d[1], d[0]];
                let off = if sim_idx == 1 && l.speed_limit > 10.0 {
                    10.6
                } else if sim_idx == 1 {
                    4.2
                } else {
                    5.5
                };
                let base = Vec3::new(p[0] + side[0] * off, 0.0, p[1] + side[1] * off);
                commands.spawn((Mesh3d(pole.clone()), MeshMaterial3d(pole_mat.clone()), Transform::from_translation(base + Vec3::Y * 1.5)));
                commands.spawn((
                    Mesh3d(housing.clone()),
                    MeshMaterial3d(pole_mat.clone()),
                    Transform::from_translation(base + Vec3::Y * 3.15)
                        .looking_to(Vec3::new(-d[0], 0.0, -d[1]), Vec3::Y),
                ));
                for (color, y) in [(2u8, 3.48f32), (1, 3.15), (0, 2.82)] {
                    commands.spawn((
                        SignalLamp { sim: sim_idx, intersection: ix, approach: ap as u8, color },
                        Mesh3d(lamp.clone()),
                        MeshMaterial3d(lamp_mats[3].clone()),
                        Transform::from_translation(base + Vec3::Y * y + Vec3::new(-d[0], 0.0, -d[1]) * 0.18),
                    ));
                }
            }
        }
    }
    commands.insert_resource(LampMaterials(lamp_mats));
    // Tren de Sóller parado en el andén al arrancar.
    for (i, offset) in [-16.2f32, -5.4, 5.4, 16.2].iter().enumerate() {
        let z = TRAIN_TARGETS[0] + offset;
        let mut e = commands.spawn((
            Name::new(if i == 0 { "automotor de Sóller".to_string() } else { format!("coche de Sóller {i}") }),
            TrainCar { offset: *offset },
            RigidBody::Kinematic,
            Collider::cuboid(2.7, 3.4, 10.0),
            Transform::from_xyz(track_x(z), 1.7, z).with_rotation(Quat::from_rotation_y(-0.016)),
            Visibility::default(),
        ));
        e.with_children(|p| {
            // Los visuales van con origen en el suelo: bajar 1,7 m del centro.
            let mut child = p.spawn((Transform::from_xyz(0.0, -1.7, 0.0), Visibility::default()));
            child.with_children(|p| spawn_train_car_visuals(p, &mut meshes, &mut materials, i == 0));
        });
    }
    commands.insert_resource(TrainState { z: TRAIN_TARGETS[0], v: 0.0, target: 0, dwell: 6.0 });
    commands.insert_resource(Traffic(sims));
}

#[allow(clippy::too_many_arguments)]
fn step_traffic(
    time: Res<Time>,
    mut traffic: ResMut<Traffic>,
    mut bus: ResMut<BusState>,
    player: Query<&GlobalTransform, With<PlayerCharacter>>,
    player_cars: Query<&GlobalTransform, With<city_physics::vehicle::Vehicle>>,
    peds: Query<(&Transform, &crate::pedestrian::Pedestrian)>,
    crowd: Query<&Transform, With<crate::rocketbox::RocketboxPed>>,
    mut cars: Query<(&AiCar, &mut Transform), (Without<crate::pedestrian::Pedestrian>, Without<crate::rocketbox::RocketboxPed>)>,
) {
    let mut obstacles: Vec<Obstacle> = Vec::new();
    for t in &player {
        obstacles.push(Obstacle { pos: [t.translation().x, t.translation().z], radius: 0.4 });
    }
    for t in &player_cars {
        obstacles.push(Obstacle { pos: [t.translation().x, t.translation().z], radius: 2.4 });
    }
    for (t, p) in &peds {
        if p.placed && t.translation.y < 2.0 {
            obstacles.push(Obstacle { pos: [t.translation.x, t.translation.z], radius: 0.35 });
        }
    }
    for t in &crowd {
        obstacles.push(Obstacle { pos: [t.translation.x, t.translation.z], radius: 0.35 });
    }
    let dt = time.delta_secs();
    for sim in &mut traffic.0 {
        sim.step(dt, &obstacles);
    }
    // Paradas del bus: al llegar a la marquesina espera unos segundos y
    // sigue a la siguiente (la ruta da la vuelta por el perímetro).
    {
        let plaza = &mut traffic.0[1];
        if bus.dwell > 0.0 {
            bus.dwell -= dt;
            if bus.dwell <= 0.0 {
                let stop = plaza.graph.bus_stops[bus.stop];
                plaza.set_destination_lane(bus.id, stop.lane, stop.s);
            }
        } else if plaza.to_destination(bus.id).is_some_and(|d| d < 2.6)
            && plaza.index_of(bus.id).is_some_and(|i| plaza.vehicles[i].v < 0.05)
        {
            bus.stop = (bus.stop + 1) % plaza.graph.bus_stops.len();
            bus.dwell = 7.0;
        }
    }
    for (car, mut t) in &mut cars {
        let sim = &traffic.0[car.sim];
        let Some(i) = sim.index_of(car.id as u32) else { continue };
        let v = &sim.vehicles[i];
        let (c, d) = sim.pose(v);
        t.translation = Vec3::new(c[0], car.y, c[1]);
        t.look_to(Vec3::new(d[0], 0.0, d[1]), Vec3::Y);
    }
}

/// Tren de Sóller: va y viene por la vía oeste, parando en el andén (z 64)
/// y en los extremos, con aceleración y frenada suaves.
fn step_train(time: Res<Time>, mut train: ResMut<TrainState>, mut cars: Query<(&TrainCar, &mut Transform)>) {
    let dt = time.delta_secs().min(0.05);
    if train.dwell > 0.0 {
        train.dwell -= dt;
        train.v = 0.0;
        if train.dwell <= 0.0 {
            train.target = (train.target + 1) % TRAIN_TARGETS.len();
        }
    } else {
        let goal = TRAIN_TARGETS[train.target];
        let dist = goal - train.z;
        let desired = dist.signum() * (2.0 * 0.45 * dist.abs()).sqrt().min(5.5);
        let dv = (desired - train.v).clamp(-0.45 * dt, 0.45 * dt);
        train.v += dv;
        train.z += train.v * dt;
        if dist.abs() < 0.35 && train.v.abs() < 0.25 {
            train.z = goal;
            train.v = 0.0;
            // En el andén para más que en los extremos.
            train.dwell = if goal == 64.0 { 9.0 } else { 6.0 };
        }
    }
    for (car, mut t) in &mut cars {
        let z = train.z + car.offset;
        t.translation = Vec3::new(track_x(z), 1.7, z);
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
