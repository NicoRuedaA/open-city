//! Controles policiales: desde tres estrellas, huyendo en coche, la policía corta una calle por
//! delante de ti con una patrulla cruzada y una banda de pinchos en el hueco que queda.
//!
//! - **Dónde** ([`choose_site`]): en un tramo recto por el que puedas pasar desde donde vas,
//!   mejor si aún no lo ves. Ocupa la calzada entera; se puede rodear por la acera, embestir la
//!   patrulla o pasar por los pinchos.
//! - **Pinchos** ([`SpikeStrip`]): revientan las ruedas de cualquier coche que los pise, también
//!   de las patrullas. Con las ruedas pinchadas ([`Punctured`]) el coche agarra menos y no pasa de
//!   unos 80 km/h hasta que se arregla en el taller (`crate::shop`) o se cambia de coche.
//! - Se retira cuando lo has dejado atrás y no se ve, o al acabar la persecución.
//!
//! Depuración declarada: `OC_CONTROL="x,z"` monta uno en el carril más cercano a ese punto a los
//! 2 s, sin persecución, para capturas.

use crate::driving::{StolenCar, VehicleDamage};
use crate::player::{Driving, MainCamera, Notice};
use crate::police::{roadblock_groups, CarVisual, Chase};
use crate::pursuit::patrol_spec;
use crate::traffic::{unseen, Traffic, CAR_HEIGHT};
use crate::weapon::{FxRng, SparkAssets};
use crate::witness::Alert;
use avian3d::prelude::*;
use bevy::prelude::*;
use city_physics::vehicle::{Vehicle, VehicleSpec};
use city_render::destruction::Puff;
use city_sim::traffic::{LaneGraph, LaneKind, VEHICLE_LENGTH_M};
use std::collections::HashMap;

/// Estrellas desde las que hay controles.
pub const MIN_LEVEL: u8 = 3;
/// Por la calle, a qué distancia de ti se montan (m).
const AHEAD_M: (f32, f32) = (65.0, 175.0);
/// Lejos de las esquinas (m), para que quepan rectos.
const CORNER_GAP_M: f32 = 13.0;
/// Velocidad (m/s) desde la que se considera que huyes de verdad.
const FLEEING_MS: f32 = 9.0;
/// Se retira a esta distancia si no se ve (m).
const GONE_M: f32 = 60.0;
/// Fondo de la banda de pinchos (m) y separación entre ellos.
const STRIP_DEPTH_M: f32 = 0.36;
/// Cuánto antes que las patrullas están los pinchos (m).
const STRIP_BEFORE_M: f32 = 1.5;
const SPIKE_EVERY_M: f32 = 0.11;

/// Lo que se pierde con las ruedas pinchadas: punta, agarre y empuje.
const FLAT_TOP: f32 = 80.0 / 3.6;
const FLAT_GRIP: f32 = 0.55;
const FLAT_DRIVE: f32 = 0.65;

/// Pieza de un control: patrulla cruzada o banda de pinchos.
#[derive(Component)]
pub struct Barricade;

/// Banda de pinchos a lo largo de su eje X local.
#[derive(Component, Debug)]
pub struct SpikeStrip {
    pub half_m: f32,
}

/// Ruedas pinchadas. Guarda cómo era el coche para devolvérselo al arreglarlo.
#[derive(Component, Debug, Clone, Copy)]
pub struct Punctured {
    whole: VehicleSpec,
    spark_in_s: f32,
}

impl Punctured {
    pub fn new(whole: VehicleSpec) -> Self {
        Self { whole, spark_in_s: 0.0 }
    }
    /// El coche con las ruedas buenas.
    pub fn whole(&self) -> VehicleSpec {
        self.whole
    }
}

/// El mismo coche con las ruedas reventadas.
pub fn flat_tyres(spec: VehicleSpec) -> VehicleSpec {
    VehicleSpec { max_speed_ms: spec.max_speed_ms.min(FLAT_TOP), grip: spec.grip * FLAT_GRIP, drive_ms2: spec.drive_ms2 * FLAT_DRIVE, nitro: (1.0, 0.0), ..spec }
}

#[derive(Resource)]
struct Next {
    wait_s: f32,
}

impl Default for Next {
    fn default() -> Self {
        Self { wait_s: 14.0 }
    }
}

/// Tiempo entre controles (s).
fn pause_s(level: u8) -> f32 {
    match level {
        0..=3 => 34.0,
        4 => 26.0,
        _ => 19.0,
    }
}

pub struct RoadblockPlugin;

impl Plugin for RoadblockPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Next>().add_systems(
            Update,
            (set_up, burst_tyres, limp, clear_away).chain().run_if(crate::hud::not_paused).run_if(crate::diag::ia_encendida),
        );
    }
}

/// Sitio de un control: punto del eje del carril, sentido de la marcha y calzada a cada lado del
/// eje (izquierda, derecha), en m.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Site {
    pub at: Vec3,
    pub dir: Vec3,
    pub left: f32,
    pub right: f32,
}

/// Tramos por los que puedes pasar desde `from` mirando hacia `dir`, con lo que falta por la calle
/// hasta cada uno (m), de cerca a lejos.
pub fn sites_ahead(graph: &LaneGraph, from: Vec3, dir: Vec3) -> Vec<(f32, Site)> {
    let p = [from.x, from.z];
    // El carril en el que vas: el más cercano que lleve tu sentido.
    let mine = graph
        .lanes
        .iter()
        .map(|l| {
            let (s, d) = l.nearest_from(p, crate::city::is_below(from));
            let along = l.pose_at(s).1;
            (d + (1.0 - (along[0] * dir.x + along[1] * dir.z)) * 8.0, l.id, s)
        })
        .min_by(|a, b| a.0.total_cmp(&b.0));
    let Some((_, start, s0)) = mine else { return Vec::new() };
    let mut out = Vec::new();
    let mut seen = vec![f32::INFINITY; graph.lanes.len()];
    let mut queue = std::collections::VecDeque::from([(start, -s0)]);
    while let Some((id, walked)) = queue.pop_front() {
        let l = graph.lane(id);
        if walked > AHEAD_M.1 || walked >= seen[id.0 as usize] {
            continue;
        }
        seen[id.0 as usize] = walked;
        // En un paso inferior no se monta, ni en un puente: los coches no tienen por dónde salir.
        if l.kind == LaneKind::Road && !l.below {
            let mut s = CORNER_GAP_M;
            while s < l.length - CORNER_GAP_M {
                let ahead = walked + s;
                let (c, d) = l.pose_at(s);
                if (AHEAD_M.0..AHEAD_M.1).contains(&ahead) && crate::city::current().deck(c[0], c[1]).is_none() {
                    let site = Site { at: Vec3::new(c[0], 0.0, c[1]), dir: Vec3::new(d[0], 0.0, d[1]), left: l.room[0] + 0.9, right: l.room[1] + 0.9 };
                    out.push((ahead, site));
                }
                s += 9.0;
            }
        }
        queue.extend(l.next_lanes.iter().map(|n| (*n, walked + l.length)));
    }
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    out
}

/// El primero que aún no ves; si todos están a la vista, uno de los lejanos.
pub fn choose_site(sites: &[(f32, Site)], hidden: impl Fn(&Site) -> bool) -> Option<Site> {
    sites.iter().find(|(_, s)| hidden(s)).or_else(|| sites.iter().rev().find(|(d, _)| *d > 110.0)).map(|(_, s)| *s)
}

/// Dónde van las piezas, a lo ancho desde el eje (derecha positiva): patrullas cruzadas y centro y
/// medio largo de la banda. La patrulla ocupa el lado que toque y los pinchos, el resto.
/// `long`: lo que mide la patrulla más larga (m).
pub fn layout(site: &Site, on_left: bool, long: f32) -> (Vec<f32>, (f32, f32)) {
    let (from, to) = (-site.left, site.right);
    let width = to - from;
    let car = long + 0.3;
    // En una calle estrecha, la patrulla sola casi la tapa.
    if width < car + 1.6 {
        return (vec![from + width / 2.0], (from + width / 2.0, width / 2.0));
    }
    let n = if width > 2.0 * car + 3.2 { 2 } else { 1 };
    let cars_m = car * n as f32;
    let first = if on_left { from } else { to - cars_m };
    let cars = (0..n).map(|i| first + car * (i as f32 + 0.5)).collect();
    let (a, b) = if on_left { (from + cars_m, to) } else { (from, to - cars_m) };
    (cars, ((a + b) / 2.0, (b - a) / 2.0))
}

fn strip_mesh(half: f32) -> Mesh {
    let mut mesh = Mesh::from(Cuboid::new(half * 2.0, 0.018, STRIP_DEPTH_M)).translated_by(Vec3::Y * 0.009);
    let spike = Mesh::from(Cone { radius: 0.012, height: 0.055 }.mesh().resolution(5));
    let n = (half * 2.0 / SPIKE_EVERY_M) as i32;
    for i in 0..n {
        for row in 0..3 {
            let x = -half + (i as f32 + 0.5 + row as f32 / 3.0) * SPIKE_EVERY_M;
            if x < half {
                let one = spike.clone().translated_by(Vec3::new(x, 0.045, (row as f32 - 1.0) * STRIP_DEPTH_M * 0.32));
                let _ = mesh.merge(&one);
            }
        }
    }
    mesh
}

#[allow(clippy::too_many_arguments)]
fn build(commands: &mut Commands, site: &Site, seed: u32, level: u8, visual: &CarVisual, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>) {
    let right = site.dir.cross(Vec3::Y);
    let specs = [0, 1].map(|i| visual.fit(patrol_spec(level), &roadblock_groups(level), seed as usize + i));
    let (cars, (mid, half)) = layout(site, seed % 2 == 0, specs.iter().map(|s| s.size_m.z).fold(VEHICLE_LENGTH_M, f32::max));
    for (i, x) in cars.iter().enumerate() {
        let spec = specs[i];
        // Cruzada, con el morro algo hacia quien viene.
        let turn = if (seed as usize + i) % 2 == 0 { 0.22 } else { -0.22 };
        let nose = Quat::from_rotation_y(turn) * if i % 2 == 0 { right } else { -right };
        commands
            .spawn((
                Name::new("patrulla de un control"),
                Barricade,
                spec.body(),
                VehicleDamage::default(),
                StolenCar(spec.rest_y_m - CAR_HEIGHT / 2.0),
                crate::city::parked(site.at + right * *x, nose, spec.rest_y_m, crate::city::AXLE_M),
                Visibility::default(),
            ))
            .with_children(|p| visual.spawn_roadblock(p, level, seed as usize + i));
    }
    // Los pinchos, unos metros antes que las patrullas.
    commands.spawn((
        Name::new("banda de pinchos"),
        Barricade,
        SpikeStrip { half_m: half },
        Mesh3d(meshes.add(strip_mesh(half))),
        MeshMaterial3d(materials.add(StandardMaterial { base_color: Color::srgb(0.10, 0.10, 0.11), metallic: 0.7, perceptual_roughness: 0.35, ..default() })),
        crate::city::parked(site.at + right * mid - site.dir * STRIP_BEFORE_M, site.dir, -0.005, STRIP_DEPTH_M / 2.0),
    ));
}

#[allow(clippy::too_many_arguments)]
fn set_up(
    time: Res<Time>,
    mut commands: Commands,
    mut next: ResMut<Next>,
    (alert, chase, driving): (Res<Alert>, Res<Chase>, Res<Driving>),
    traffic: Option<Res<Traffic>>,
    visual: Option<Res<CarVisual>>,
    (meshes, materials): (Option<ResMut<Assets<Mesh>>>, Option<ResMut<Assets<StandardMaterial>>>),
    spatial: SpatialQuery,
    cam: Query<&Transform, With<MainCamera>>,
    cars: Query<(&Transform, &LinearVelocity), With<Vehicle>>,
    standing: Query<&Transform, With<Barricade>>,
    mut notice: MessageWriter<Notice>,
    mut built: Local<u32>,
) {
    let (Some(traffic), Some(visual), Some(mut meshes), Some(mut materials)) = (traffic, visual, meshes, materials) else { return };
    if let Ok(spot) = std::env::var("OC_CONTROL") {
        let v: Vec<f32> = spot.split(',').filter_map(|x| x.trim().parse().ok()).collect();
        if *built == 0 && time.elapsed_secs() > 2.0 && v.len() == 2 {
            *built = 1;
            let sim = &traffic.0[crate::city::net(Vec3::new(v[0], 0.0, v[1]))];
            if let Some((lane, s, _)) = sim.nearest_road_point([v[0], v[1]]) {
                let l = sim.graph.lane(lane);
                let (c, d) = l.pose_at(s);
                let site = Site { at: Vec3::new(c[0], 0.0, c[1]), dir: Vec3::new(d[0], 0.0, d[1]), left: l.room[0] + 0.9, right: l.room[1] + 0.9 };
                let (mid, half) = layout(&site, true, VEHICLE_LENGTH_M).1;
                let strip = site.at + site.dir.cross(Vec3::Y) * mid - site.dir * STRIP_BEFORE_M;
                info!("OC_CONTROL: control en {:.1},{:.1} hacia {:.2},{:.2}; pinchos en {:.1},{:.1}, medio largo {half:.1}", c[0], c[1], d[0], d[1], strip.x, strip.z);
                build(&mut commands, &site, 0, 3, &visual, &mut meshes, &mut materials);
            }
        }
        return;
    }
    let level = alert.0.level;
    if level < MIN_LEVEL {
        *next = Next::default();
        return;
    }
    let Some((t, v)) = driving.0.and_then(|e| cars.get(e).ok()) else { return };
    if !chase.seen {
        return;
    }
    next.wait_s -= time.delta_secs();
    let flat = v.0.with_y(0.0);
    if next.wait_s > 0.0 || !standing.is_empty() || flat.length() < FLEEING_MS {
        return;
    }
    let (Ok(cam), Some(sim)) = (cam.single(), traffic.0.get(crate::city::net(t.translation))) else { return };
    let sites = sites_ahead(&sim.graph, t.translation, flat.normalize());
    // Que no caiga encima de un coche ni se vea aparecer.
    let free = |s: &Site| cars.iter().all(|(c, _)| c.translation.with_y(0.0).distance(s.at) > 11.0) && sim.vehicles.iter().all(|v| {
        let p = sim.pose(v).0;
        Vec3::new(p[0], 0.0, p[1]).distance(s.at) > 9.0
    });
    let sites: Vec<(f32, Site)> = sites.into_iter().filter(|(_, s)| free(s)).collect();
    let hidden = |s: &Site| {
        let at = crate::city::on_ground(s.at, 0.0);
        let to = at + Vec3::Y * 1.2 - cam.translation;
        unseen(cam, at) || Dir3::new(to).is_ok_and(|d| spatial.cast_ray(cam.translation, d, to.length() - 4.0, true, &SpatialQueryFilter::default()).is_some_and(|h| h.distance > 8.0))
    };
    let Some(site) = choose_site(&sites, hidden) else {
        next.wait_s = 2.0;
        return;
    };
    *built += 1;
    build(&mut commands, &site, *built, level, &visual, &mut meshes, &mut materials);
    next.wait_s = pause_s(level);
    notice.write(Notice("La policía ha montado un control más adelante".into()));
}

/// ¿Ha pasado una rueda por la banda entre `before` y `now`? Puntos en el espacio de la banda.
fn crossed(before: Vec3, now: Vec3, half: f32) -> bool {
    let deep = STRIP_DEPTH_M / 2.0 + 0.1;
    if now.z.abs() < deep {
        return now.x.abs() < half && now.y.abs() < 1.2;
    }
    if before.z * now.z >= 0.0 {
        return false;
    }
    let x = before.x + (now.x - before.x) * (before.z / (before.z - now.z));
    x.abs() < half && now.y.abs() < 1.2
}

#[allow(clippy::type_complexity)]
fn burst_tyres(
    mut commands: Commands,
    driving: Res<Driving>,
    strips: Query<(&Transform, &SpikeStrip)>,
    mut cars: Query<(Entity, &Transform, &LinearVelocity, &mut VehicleSpec), (With<Vehicle>, Without<Punctured>, Without<Barricade>)>,
    mut before: Local<HashMap<Entity, [Vec3; 4]>>,
    mut notice: MessageWriter<Notice>,
    bank: Option<Res<crate::sound::SoundBank>>,
    (mut sparks, assets, mut materials): (Option<ResMut<SparkAssets>>, Option<Res<AssetServer>>, Option<ResMut<Assets<StandardMaterial>>>),
) {
    if strips.is_empty() {
        before.clear();
        return;
    }
    for (e, t, vel, mut spec) in &mut cars {
        let wheels = spec.anchors.map(|a| t.transform_point(a));
        let old = before.insert(e, wheels).unwrap_or(wheels);
        let hit = strips.iter().any(|(s, strip)| {
            let to = s.to_matrix().inverse();
            (0..4).any(|i| old[i].distance(wheels[i]) < 6.0 && crossed(to.transform_point3(old[i]), to.transform_point3(wheels[i]), strip.half_m))
        });
        if !hit {
            continue;
        }
        for (i, at) in wheels.into_iter().enumerate() {
            let (Some(sparks), Some(assets), Some(materials)) = (&mut sparks, &assets, &mut materials) else { break };
            blow_out(&mut commands, sparks, assets, materials, at.with_y(t.translation.y - spec.rest_y_m + 0.12), vel.0, i as u32);
        }
        commands.entity(e).insert(Punctured::new(*spec));
        *spec = flat_tyres(*spec);
        if let Some(bank) = &bank {
            bank.play_burst(&mut commands);
        }
        if driving.0 == Some(e) {
            notice.write(Notice("¡Ruedas pinchadas! Cambia de coche o ve al taller".into()));
        }
    }
    before.retain(|e, _| cars.contains(*e));
}

/// Un neumático que revienta: fogonazo del acero, bocanada de polvo, jirones de goma y chispas de la llanta.
fn blow_out(commands: &mut Commands, sparks: &mut SparkAssets, assets: &AssetServer, materials: &mut Assets<StandardMaterial>, at: Vec3, vel: Vec3, wheel: u32) {
    let mut rng = FxRng::at(at + Vec3::X * wheel as f32);
    let back = -vel.normalize_or_zero();
    sparks.throw(commands, assets, materials, &mut rng, 45, at, (back + Vec3::Y * 0.6).normalize_or(Vec3::Y));
    let mut puff = |p: Puff| {
        commands.spawn((p, Transform::from_translation(at), Visibility::default()));
    };
    let mut flash = Puff::new(vel * 0.5, 0.16, 0.8, 0.05, [1.0, 0.80, 0.50], 0.8);
    flash.additive = true;
    puff(flash);
    for k in 0..21u32 {
        let out = Vec3::new(rng.range(-0.5, 0.5), rng.range(0.0, 0.7), rng.range(-0.5, 0.5));
        let mut p = if k < 8 {
            Puff::new(vel * 0.35 + out * 4.5, 0.2, 1.6, 0.6, [0.72, 0.70, 0.67], 0.3)
        } else {
            Puff::new(vel * 0.7 + out * 7.0, rng.range(0.04, 0.11), 0.0, 0.9, [0.02, 0.02, 0.022], 1.0)
        };
        p.seed = rng.u32();
        if k >= 8 {
            (p.rise, p.drag, p.spin) = (-9.0, 0.6, 14.0 * out.x);
        }
        puff(p);
    }
}

/// Las llantas rozan el asfalto y sueltan chispas.
fn limp(time: Res<Time>, mut commands: Commands, mut cars: Query<(&mut Punctured, &Transform, &Vehicle, &VehicleSpec, &LinearVelocity)>) {
    for (mut p, t, v, spec, vel) in &mut cars {
        p.spark_in_s -= time.delta_secs();
        if p.spark_in_s > 0.0 || v.speed_ms.abs() < 6.0 {
            continue;
        }
        p.spark_in_s = 0.05;
        let seed = (time.elapsed_secs() * 997.0) as u32;
        let i = seed as usize % 4;
        if !v.grounded[i] {
            continue;
        }
        let at = t.transform_point(spec.anchors[i].with_y(0.04 - spec.rest_y_m));
        let r = |k: u32| (seed.wrapping_mul(0x9e37_79b9 ^ k).wrapping_mul(0x85eb_ca6b) >> 8) as f32 / (1 << 24) as f32;
        let mut s = Puff::new(vel.0 * 0.45 + Vec3::new(r(1) - 0.5, r(2) * 0.8, r(3) - 0.5) * 3.0, 0.02, 0.0, 0.25, [1.0, 0.72, 0.32], 1.0);
        (s.additive, s.rise, s.drag, s.seed) = (true, -9.0, 0.8, seed);
        commands.spawn((s, Transform::from_translation(at), Visibility::default()));
    }
}

/// Se lleva las piezas cuando ya no pintan nada y nadie las ve.
fn clear_away(
    mut commands: Commands,
    alert: Res<Alert>,
    driving: Res<Driving>,
    cam: Query<&Transform, With<MainCamera>>,
    pieces: Query<(Entity, &Transform), With<Barricade>>,
) {
    let Ok(cam) = cam.single() else { return };
    let over = alert.0.level < MIN_LEVEL;
    for (e, t) in &pieces {
        let far = t.translation.distance(cam.translation);
        if driving.0 != Some(e) && unseen(cam, t.translation) && (far > GONE_M || (over && far > 25.0)) && std::env::var_os("OC_CONTROL").is_none() {
            commands.entity(e).despawn();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use city_types::DistrictCoord;

    #[test]
    fn a_roadblock_leaves_only_the_spikes_open() {
        for (left, right) in [(7.3, 2.3), (4.0, 2.3), (2.2, 2.3), (9.0, 5.0)] {
            let site = Site { at: Vec3::ZERO, dir: Vec3::NEG_Z, left, right };
            for (on_left, long) in [(true, VEHICLE_LENGTH_M), (false, VEHICLE_LENGTH_M), (true, 7.4), (false, 6.0)] {
                let (cars, (mid, half)) = layout(&site, on_left, long);
                let mut covered: Vec<(f32, f32)> = cars.iter().map(|x| (x - long / 2.0, x + long / 2.0)).collect();
                covered.push((mid - half, mid + half));
                covered.sort_by(|a, b| a.0.total_cmp(&b.0));
                // De lado a lado no queda hueco por el que quepa un coche.
                let mut at = -left;
                for (a, b) in covered {
                    assert!(a - at < 1.0, "hueco de {at} a {a} con {left}/{right}");
                    at = at.max(b);
                }
                assert!(right - at < 1.0, "hueco al final con {left}/{right}");
            }
        }
    }

    #[test]
    fn sites_are_ahead_and_away_from_corners() {
        let example = city_proto::city::City::load(&city_proto::city::cities_dir().join("ejemplo")).unwrap();
        for (graph, from) in [(LaneGraph::of(&example.zones[1]), Vec3::new(290.0, 0.0, 138.5)), (LaneGraph::district(DistrictCoord::new(0, 0)), Vec3::new(60.0, 0.0, 8.0))] {
            let sites = sites_ahead(&graph, from, Vec3::X);
            assert!(!sites.is_empty());
            for (d, s) in &sites {
                assert!((AHEAD_M.0..AHEAD_M.1).contains(d), "{d}");
                // Por la calle nunca hay menos que en línea recta.
                assert!(s.at.distance(from) < d + 15.0, "{s:?} a {d}");
                assert!(s.left > 1.5 && s.right > 1.5);
            }
        }
    }

    #[test]
    fn hidden_sites_come_first() {
        let site = |x: f32| Site { at: Vec3::X * x, dir: Vec3::X, left: 5.0, right: 2.0 };
        let sites = [(70.0, site(70.0)), (90.0, site(90.0)), (130.0, site(130.0))];
        assert_eq!(choose_site(&sites, |s| s.at.x > 80.0).unwrap().at.x, 90.0);
        assert_eq!(choose_site(&sites, |_| false).unwrap().at.x, 130.0, "a la vista, el lejano");
        assert!(choose_site(&sites[..2], |_| false).is_none());
    }

    #[test]
    fn wheels_burst_even_when_a_step_jumps_over_the_strip() {
        assert!(crossed(Vec3::new(0.5, 0.2, 1.2), Vec3::new(0.6, 0.2, -1.1), 2.0), "la salta en un paso");
        assert!(crossed(Vec3::new(0.0, 0.2, 0.3), Vec3::new(0.0, 0.2, 0.05), 2.0));
        assert!(!crossed(Vec3::new(3.0, 0.2, 1.0), Vec3::new(3.0, 0.2, -1.0), 2.0), "por fuera");
        assert!(!crossed(Vec3::new(0.0, 0.2, 5.0), Vec3::new(0.0, 0.2, 3.0), 2.0), "aún no llega");
    }

    #[test]
    fn flat_tyres_are_much_slower_and_can_be_undone() {
        let flat = flat_tyres(VehicleSpec::SPORT);
        assert!(flat.max_speed_ms * 3.6 < 81.0 && flat.grip < VehicleSpec::SPORT.grip * 0.6);
        assert_eq!(Punctured::new(VehicleSpec::SPORT).whole(), VehicleSpec::SPORT);
    }
}
