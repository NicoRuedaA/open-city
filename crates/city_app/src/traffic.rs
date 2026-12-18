//! Tráfico en el juego (Fase 3): [`TrafficSim`] en `FixedUpdate` (64 Hz), vehículos IA como
//! cuerpos cinemáticos (el jugador choca con ellos) y semáforos visibles. El jugador, su vehículo
//! y los peatones son obstáculos para los vehículos IA.

use avian3d::prelude::*;
use bevy::prelude::*;
use city_physics::character::PlayerCharacter;
use city_sim::traffic::{LaneGraph, Light, Obstacle, TrafficSim, LANE_OFFSET_M, VEHICLE_LENGTH_M, VEHICLE_WIDTH_M};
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

#[derive(Resource)]
pub struct Traffic(pub TrafficSim);

/// Vehículo de la simulación (`city_sim::traffic::Vehicle::id`) que representa la entidad.
#[derive(Component)]
pub struct AiCar(pub usize);

#[derive(Component)]
struct SignalLamp {
    intersection: usize,
    approach: u8,
}

#[derive(Resource)]
struct LampMaterials([Handle<StandardMaterial>; 3]);

pub struct TrafficPlugin;

impl Plugin for TrafficPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<TrafficConfig>()
            .add_systems(Startup, spawn_traffic)
            .add_systems(FixedUpdate, step_traffic)
            .add_systems(Update, update_lamps);
    }
}

pub const CAR_HEIGHT: f32 = 1.5;

fn spawn_traffic(
    mut commands: Commands,
    cfg: Res<TrafficConfig>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let sim = TrafficSim::new(LaneGraph::district(DistrictCoord::new(0, 0)), cfg.count, cfg.seed);
    let body = meshes.add(Cuboid::new(VEHICLE_WIDTH_M, CAR_HEIGHT - 0.4, VEHICLE_LENGTH_M));
    let cabin = meshes.add(Cuboid::new(VEHICLE_WIDTH_M - 0.2, 0.5, VEHICLE_LENGTH_M * 0.5));
    let glass = materials.add(Color::srgb(0.1, 0.12, 0.15));
    let colors = [(0.2, 0.3, 0.6), (0.85, 0.85, 0.8), (0.15, 0.15, 0.15), (0.6, 0.6, 0.62), (0.3, 0.5, 0.3), (0.8, 0.6, 0.2)];
    let mats: Vec<_> = colors.iter().map(|&(r, g, b)| materials.add(Color::srgb(r, g, b))).collect();
    for (i, v) in sim.vehicles.iter().enumerate() {
        let (c, d) = sim.pose(v);
        commands
            .spawn((
                Name::new(format!("vehículo IA {i}")),
                AiCar(i),
                RigidBody::Kinematic,
                Collider::cuboid(VEHICLE_WIDTH_M, CAR_HEIGHT, VEHICLE_LENGTH_M),
                Transform::from_xyz(c[0], CAR_HEIGHT / 2.0, c[1]).looking_to(Vec3::new(d[0], 0.0, d[1]), Vec3::Y),
                Visibility::default(),
            ))
            .with_children(|p| {
                p.spawn((Mesh3d(body.clone()), MeshMaterial3d(mats[i % mats.len()].clone()), Transform::from_xyz(0.0, -0.2, 0.0)));
                p.spawn((Mesh3d(cabin.clone()), MeshMaterial3d(glass.clone()), Transform::from_xyz(0.0, 0.5, 0.3)));
            });
    }
    // Semáforos: un báculo por acceso, a la derecha del carril, junto a la línea de detención.
    let lamp_mats = [
        materials.add(StandardMaterial { base_color: Color::srgb(0.1, 0.9, 0.2), emissive: LinearRgba::rgb(0.2, 3.0, 0.4), ..default() }),
        materials.add(StandardMaterial { base_color: Color::srgb(1.0, 0.7, 0.1), emissive: LinearRgba::rgb(3.0, 2.0, 0.2), ..default() }),
        materials.add(StandardMaterial { base_color: Color::srgb(0.9, 0.1, 0.1), emissive: LinearRgba::rgb(3.0, 0.2, 0.2), ..default() }),
    ];
    let pole = meshes.add(Cylinder::new(0.08, 3.0));
    let pole_mat = materials.add(Color::srgb(0.25, 0.25, 0.27));
    let lamp = meshes.add(Sphere::new(0.2));
    for (ix, inter) in sim.graph.intersections.iter().enumerate() {
        for (ap, lane) in inter.approaches.iter().enumerate() {
            let l = sim.graph.lane(*lane);
            let (p, d) = l.pose_at(l.length);
            // Derecha del sentido de marcha: (−dz, dx).
            let side = [-d[1], d[0]];
            let off = LANE_OFFSET_M + 3.0;
            let base = Vec3::new(p[0] + side[0] * off, 0.0, p[1] + side[1] * off);
            commands.spawn((Mesh3d(pole.clone()), MeshMaterial3d(pole_mat.clone()), Transform::from_translation(base + Vec3::Y * 1.5)));
            commands.spawn((
                SignalLamp { intersection: ix, approach: ap as u8 },
                Mesh3d(lamp.clone()),
                MeshMaterial3d(lamp_mats[2].clone()),
                Transform::from_translation(base + Vec3::Y * 3.1),
            ));
        }
    }
    commands.insert_resource(LampMaterials(lamp_mats));
    commands.insert_resource(Traffic(sim));
}

fn step_traffic(
    time: Res<Time>,
    mut traffic: ResMut<Traffic>,
    player: Query<&GlobalTransform, With<PlayerCharacter>>,
    player_cars: Query<&GlobalTransform, With<city_physics::vehicle::Vehicle>>,
    peds: Query<(&Transform, &crate::pedestrian::Pedestrian)>,
    mut cars: Query<(&AiCar, &mut Transform), Without<crate::pedestrian::Pedestrian>>,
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
    let sim = &mut traffic.0;
    sim.step(time.delta_secs(), &obstacles);
    for (car, mut t) in &mut cars {
        let Some(i) = sim.index_of(car.0 as u32) else { continue };
        let v = &sim.vehicles[i];
        let (c, d) = sim.pose(v);
        t.translation = Vec3::new(c[0], CAR_HEIGHT / 2.0, c[1]);
        t.look_to(Vec3::new(d[0], 0.0, d[1]), Vec3::Y);
    }
}

fn update_lamps(traffic: Res<Traffic>, mats: Res<LampMaterials>, mut lamps: Query<(&SignalLamp, &mut MeshMaterial3d<StandardMaterial>)>) {
    for (lamp, mut m) in &mut lamps {
        let light = traffic.0.signals[lamp.intersection].light_for(lamp.approach);
        let h = &mats.0[match light {
            Light::Green => 0,
            Light::Yellow => 1,
            Light::Red => 2,
        }];
        if m.0 != *h {
            m.0 = h.clone();
        }
    }
}
