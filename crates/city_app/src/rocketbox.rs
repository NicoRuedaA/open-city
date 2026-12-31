//! Personajes con esqueleto Rocketbox (Microsoft, MIT). Al protagonista, la
//! gente de la calle y la policía los inventa el generador de personas de Nico
//! (`npcs/fabrica`, assets en `assets/npcs/`) y se mueven con el esqueleto y
//! las animaciones de Rocketbox. Salen en la multitud de cada ciudad (36
//! peatones por rutas de aceras, parque, pabellones, estación y anillo del
//! monumento, con pausas en marquesinas), los peatones del distrito generado
//! y la policía del sistema de testigos/alerta. Cuántas personas distintas hay
//! lo dice `assets/npcs/manifiesto.json`, dentro del presupuesto de ~216 MB de
//! texturas KTX2/BC7. Variedad por tinte y escala leve por instancia; la
//! identidad se asigna por paso coprimo para no repetir cerca.
//!
//! Animación: mezcla `idle_breathe`/`walk` según la velocidad real del
//! dueño (desplazamiento por fotograma suavizado), con el ritmo del clip
//! sincronizado a esa velocidad. La gente de `npcs/fabrica` trae además `run`
//! (correr, huir, perseguir) y `crouch` (el susto). Los avatares originales de
//! Rocketbox (`assets/rocketbox/`, con `OC_PLAYER_IDENTITY`) no: corren con la marcha acelerada (ritmo ≤ 2,4×) e inclinación hacia
//! delante —a 5 m/s se nota patinaje, declarado—. El salto es marcha rápida
//! en el aire con inclinación, sin clip propio. Giros: el frente visual se suaviza
//! (jugador y peatones), sin corte seco.
//!
//! Assets en `assets/{npcs,rocketbox}/<Id>/lod{0,1,2}.glb` + `tex/*.ktx2`
//! (BC7), generados por `npcs/fabrica` y `city_tools rocketbox` (ver sus README).
//! LOD por distancia a cámara: LOD0 < 18 m, LOD1 < 45 m, LOD2 resto.
//!
//! Variables: `OC_ROCKETBOX=0` apaga solo la gente de paseo;
//! `OC_ROCKETBOX_POSE=1` congela fase (capturas deterministas);
//! `OC_ROCKETBOX_BENCH=40|100` rejilla en la plaza a 1080p sin vsync con
//! LOD0 forzado, mide 10 s tras calentamiento y sale;
//! `OC_PLAYER_IDENTITY=<Id>` identidad del jugador: cualquier carpeta de
//! `assets/rocketbox` o de `assets/npcs`, menos la del niño del combate de aura
//! (`crate::aura`), que solo sale ahí.

pub use gameplay::figures::{Identity, Cast, DEFAULT_PLAYER_IDENTITY, cast, civilian_identity, police_identity, is_police, identity_of, player_identity, bench_count, pose_frozen, variation, Dance, RocketboxAvatar};
use gameplay::figures::{Figures, FiguresMoved, FiguresPlaced, FiguresPlugin, FiguresSet};
pub use gameplay::persons::{RocketboxPed};
use bevy::prelude::*;
use city_proto::city::WalkRoute;
use crate::player::MainCamera;
use city_stream::{Districts, OfDistrict};

mod passers;
mod strollers;
pub use strollers::{radius as stroll_radius, stroll, Strolling};

/// Paseo cerrado de la ciudad (`crowd/`): puntos (x, z) y pausas opcionales por
/// punto (índice, segundos, yaw al parar). Los coches ceden el paso a estos
/// peatones como obstáculos (ver `traffic`).
struct Route {
    pts: Vec<(f32, f32)>,
    pauses: Vec<(usize, f32, f32)>,
    /// Lo que se anda por encima del suelo de la ciudad: en el territorio, la altura de la acera.
    lift: f32,
    /// Metros desde el principio entre los que pasa por debajo de un puente.
    under: Vec<[f32; 2]>,
}

/// Por dónde pasa un paseo cerrado bajo los puentes: los que cruza de lado. Por los que entra por un
/// extremo va por encima.
fn under(spans: &[city_proto::bridge::Span], pts: &[(f32, f32)]) -> Vec<[f32; 2]> {
    let path: Vec<[f32; 2]> = pts.iter().chain(pts.first()).map(|p| [p.0, p.1]).collect();
    spans.iter().flat_map(|s| s.runs(&path)).filter(|r| r.is_under() == Some(true)).map(|r| r.span).collect()
}

impl Route {
    fn seg_len(&self, seg: usize) -> f32 {
        let a = self.pts[seg];
        let b = self.pts[(seg + 1) % self.pts.len()];
        ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt()
    }
    fn total(&self) -> f32 {
        (0..self.pts.len()).map(|i| self.seg_len(i)).sum()
    }
    /// (segmento, distancia en el segmento) a `frac` del recorrido total.
    fn at(&self, frac: f32) -> (usize, f32) {
        let mut d = frac.rem_euclid(1.0) * self.total();
        for seg in 0..self.pts.len() {
            let l = self.seg_len(seg);
            if d <= l {
                return (seg, d);
            }
            d -= l;
        }
        (0, 0.0)
    }
    fn pos(&self, seg: usize, dist: f32) -> (Vec3, f32) {
        let a = self.pts[seg];
        let b = self.pts[(seg + 1) % self.pts.len()];
        let l = self.seg_len(seg).max(1e-6);
        let t = (dist / l).clamp(0.0, 1.0);
        let yaw = (b.0 - a.0).atan2(b.1 - a.1);
        let at = [a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t];
        let mut pos = crate::city::spot(at, GROUND_Y + self.lift);
        if !self.under.is_empty() {
            let done = (0..seg).map(|i| self.seg_len(i)).sum::<f32>() + dist;
            if self.under.iter().any(|[from, to]| (*from..=*to).contains(&done)) {
                pos.y = crate::city::current().ground_below(at[0], at[1]) + GROUND_Y;
            }
        }
        (pos, yaw)
    }
}

/// Puntos con los que se dibuja un paseo en óvalo.
const RING_POINTS: usize = 24;

/// Distrito de cada paseo, en el orden de [`walks`].
fn walk_zones() -> Vec<usize> {
    crate::city::current().zones.iter().enumerate().flat_map(|(i, z)| z.crowd.routes.iter().map(move |_| i)).collect()
}

/// Los paseos de todos los distritos, en orden.
fn walks() -> impl Iterator<Item = &'static WalkRoute> {
    crate::city::current().zones.iter().flat_map(|z| &z.crowd.routes)
}

fn city_routes() -> Vec<Route> {
    walks()
        .map(|w| {
            let pts: Vec<(f32, f32)> = match &w.ring {
                // En sentido horario visto desde arriba: al sur se camina hacia el este.
                Some(r) => (0..RING_POINTS)
                    .map(|i| {
                        let a = -(i as f32) * std::f32::consts::TAU / RING_POINTS as f32;
                        (r.center[0] + r.radii[0] * a.cos(), r.center[1] + r.radii[1] * a.sin())
                    })
                    .collect(),
                None => w.points.iter().map(|p| (p[0], p[1])).collect(),
            };
            let under = under(&crate::city::current().spans, &pts);
            let lift = if pts.first().is_some_and(|p| crate::city::current().in_territory(p.0, p.1)) { city_proto::territory::KERB_M } else { 0.0 };
            Route { pts, pauses: w.pauses.iter().map(|p| (p.point, p.seconds, p.facing_deg.to_radians())).collect(), lift, under }
        })
        .collect()
}

/// Quién pasea: paseo, parte del recorrido y persona concreta.
fn city_walkers() -> Vec<(usize, f32, Option<usize>)> {
    let mut out = Vec::new();
    for (route, w) in walks().enumerate() {
        out.extend((0..w.walkers).map(|k| (route, (k as f32 + 0.37 * route as f32) / w.walkers as f32, None)));
    }
    let mut officers = 0;
    for (route, w) in walks().enumerate() {
        for one in &w.placed {
            let own = match &one.who {
                _ if one.police => {
                    officers += 1;
                    Some(police_identity(officers - 1, crate::city::current().file.police.uniform(0)))
                }
                Some(id) => identity_of(id).or_else(|| {
                    warn!("en el paseo «{}» falta «{id}»: no está en assets/npcs", w.name);
                    None
                }),
                None => None,
            };
            out.push((route, one.at, own));
        }
    }
    out
}

#[derive(Resource, Default)]
struct CrowdRoutes {
    routes: Vec<Route>,
    /// Cuántos son de la ciudad a mano: esos no cambian.
    by_hand: usize,
}

impl CrowdRoutes {
    /// Apunta un paseo nuevo en el sitio de uno que ya no hace nadie (`used`); los de la ciudad a mano se quedan.
    fn put(&mut self, used: &mut Vec<bool>, route: Route) -> usize {
        match used.iter().enumerate().skip(self.by_hand).find(|(_, u)| !**u).map(|(i, _)| i) {
            Some(i) => {
                (self.routes[i], used[i]) = (route, true);
                i
            }
            None => {
                self.routes.push(route);
                used.push(true);
                self.routes.len() - 1
            }
        }
    }
}

/// Alguien que anda sin pararse por un paseo: cuál, en qué tramo y por dónde va de él.
fn walker(name: String, identity: usize, seed: u64, (route, seg, dist): (usize, usize, f32), (pos, yaw): (Vec3, f32)) -> impl Bundle {
    let (scale, _, pace) = variation(seed);
    (
        Name::new(name),
        Transform::from_translation(pos).with_rotation(Quat::from_rotation_y(yaw)),
        Visibility::default(),
        RocketboxPed { flee: Vec3::ZERO, trail: Vec::new(), route, seg, dist, speed: cast().identities[identity].walk_speed * scale.y * pace, bench: false, pause_timer: 0.0, pause_yaw: yaw, pauses: false },
        RocketboxAvatar::new(identity, seed, 0.0, 0.0),
    )
}

const GROUND_Y: f32 = 0.01;

fn crowd_enabled() -> bool {
    bench_count().is_some() || !std::env::var("OC_ROCKETBOX").is_ok_and(|v| v == "0")
}

/// La gente que ya se ha puesto.
#[derive(Resource, Default)]
struct Crowd {
    spawned: bool,
    /// Distritos cuya gente ya está en la calle.
    peopled: std::collections::BTreeSet<usize>,
}

pub struct RocketboxPlugin;

impl Plugin for RocketboxPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(FiguresPlugin)
            .init_resource::<Crowd>()
            .init_resource::<CrowdRoutes>()
            .configure_sets(Update, FiguresSet.run_if(crate::diag::ia_encendida))
            .add_systems(
                Update,
                (
                    spawn_crowd.before(FiguresPlaced),
                    (crate::pedestrian::steer_crowd, walk_crowd).chain().after(FiguresPlaced).before(FiguresMoved),
                    bench_drive.after(FiguresMoved),
                )
                    .in_set(FiguresSet),
            )
            // Al final, para no quitar a alguien mientras otro sistema aún le pone algo.
            .add_systems(Last, passers::pass_by.run_if(crate::hud::not_paused).run_if(crate::diag::ia_encendida));
    }
}

/// La gente de paseo de cada distrito hecho a mano, según se monta. La que se duerme con el suyo vuelve a empezar su paseo al despertar.
fn spawn_crowd(mut commands: Commands, figures: Res<Figures>, mut state: ResMut<Crowd>, mut routes: ResMut<CrowdRoutes>, districts: Option<Res<Districts>>) {
    let bench = bench_count();
    let parts = districts.filter(|_| bench.is_none());
    if !figures.ready || !crowd_enabled() || (state.spawned && parts.is_none()) {
        return;
    }
    let mut new = std::collections::BTreeSet::new();
    if let Some(d) = &parts {
        state.peopled.retain(|z| d.is_awake(*z));
        new.extend(d.awake().filter(|z| !state.peopled.contains(z)));
        // La primera vez hay más que hacer, aunque se empiece lejos de todos.
        if new.is_empty() && state.spawned {
            return;
        }
        state.peopled.extend(&new);
    }
    let first = !std::mem::replace(&mut state.spawned, true);
    if first {
        routes.routes = city_routes();
        routes.by_hand = routes.routes.len();
    }
    let zones = if parts.is_some() { walk_zones() } else { Vec::new() };
    // Identidades civiles reutilizadas con tinte por instancia.
    let crowd = if bench.is_none() { city_walkers() } else { Vec::new() };
    let count = bench.unwrap_or(crowd.len());
    for i in 0..count {
        let (mut identity, route_idx, frac) = match bench {
            Some(_) => (civilian_identity(i), 0, 0.0),
            None => {
                let (r, f, id) = crowd[i];
                (id.unwrap_or_else(|| civilian_identity(i)), r, f)
            }
        };
        if parts.is_some() && !new.contains(&zones[route_idx]) {
            continue;
        }
        // El que combate en el centro no pasea además.
        if bench.is_none() && cast().identities[identity].id == crate::aura::FURRY {
            identity = civilian_identity(count + i);
        }
        let seed = 0x5000 + i as u64;
        let (scale, _, pace) = variation(seed);
        let clip_speed = cast().identities[identity].walk_speed;
        let (pos, yaw, is_bench, seg, dist) = match bench {
            Some(n) => {
                // Rejilla centrada en el paseo (388, 229), mirando al sur
                // (a cámara), marcha en sitio: coste de skinning/animación/
                // dibujo/sombras con LOD0 forzado.
                let cols = (n as f32).sqrt().ceil() as usize;
                let (cx, cz) = (i % cols, i / cols);
                let x = 375.0 + (cx as f32 - (cols - 1) as f32 / 2.0) * 1.5;
                let z = 163.0 + (cz as f32 - (cols - 1) as f32 / 2.0) * 1.7;
                (Vec3::new(x, GROUND_Y, z), 0.0, true, 0, 0.0)
            }
            None => {
                let route = &routes.routes[route_idx];
                let (seg, dist) = route.at(frac);
                let (pos, yaw) = route.pos(seg, dist);
                (pos, yaw, false, seg, dist)
            }
        };
        let mut avatar = RocketboxAvatar::new(identity, seed, 0.0, 0.0);
        if is_bench {
            avatar = avatar.with_forced_speed(clip_speed * scale.y * pace);
        }
        let mut one = commands.spawn((
            Name::new(format!("rocketbox {} #{i}", cast().identities[identity].id)),
            Transform::from_translation(pos).with_rotation(Quat::from_rotation_y(yaw)),
            Visibility::default(),
            RocketboxPed {
                flee: Vec3::ZERO,
                trail: Vec::new(),
                route: route_idx,
                seg,
                dist,
                speed: clip_speed * scale.y * pace,
                bench: is_bench,
                pause_timer: 0.0,
                pause_yaw: yaw,
                // Pausas solo para parte de la multitud: no se apelotonan
                // todos en la misma marquesina.
                pauses: i % 2 == 0,
            },
            avatar,
        ));
        if parts.is_some() {
            one.insert(OfDistrict(zones[route_idx]));
        }
    }
    if !first {
        return;
    }
    // Los dos del combate de aura y su corro: gente como la demás, que se queda en su sitio.
    if bench.is_none() && crate::aura::enabled() {
        let places = crate::aura::audience();
        let fighters = crate::aura::Fighter::BOTH;
        routes.routes.push(Route { pts: places.iter().copied().chain(fighters.map(|who| who.place())).map(|at| (at.x, at.z)).collect(), pauses: vec![], lift: 0.0, under: vec![] });
        routes.by_hand += 1;
        let route = routes.by_hand - 1;
        for (k, who) in fighters.into_iter().enumerate() {
            let Some(identity) = identity_of(who.id()) else { continue };
            commands.spawn((
                Name::new(format!("combate de aura: {}", who.id())),
                who,
                Transform::from_translation(who.place()).with_rotation(Quat::from_rotation_y(who.yaw())),
                Visibility::default(),
                RocketboxPed::watching(route, places.len() + k, who.yaw()),
                RocketboxAvatar::new(identity, 0, 0.0, 0.0).plain(),
            ))
            .insert_if(crate::pedestrian::Fearless, crate::aura::unmoved)
            .insert_if(crate::pedestrian::Stunt, || crate::aura::unmoved() && !crate::aura::flying())
            .insert_if(who.flight(), crate::aura::flying);
        }
        let faces = (count..).map(civilian_identity).filter(|&own| cast().identities[own].id != crate::aura::FURRY);
        for (seg, (at, identity)) in places.into_iter().zip(faces).enumerate() {
            let to = crate::aura::center() - at;
            let yaw = to.x.atan2(to.z);
            commands.spawn((
                Name::new(format!("público {} #{seg}", cast().identities[identity].id)),
                Transform::from_translation(at).with_rotation(Quat::from_rotation_y(yaw)),
                Visibility::default(),
                RocketboxPed::watching(route, seg, yaw),
                RocketboxAvatar::new(identity, 0x6700 + seg as u64, 0.0, 0.0),
            )).insert_if(crate::pedestrian::Stunt, crate::aura::unmoved);
        }
    }
    info!("rocketbox: {count} personas de paseo{}", if bench.is_some() { " (bench)" } else { "" });
}

fn walk_crowd(time: Res<Time>, routes: Res<CrowdRoutes>, mut peds: Query<(&mut RocketboxPed, &mut Transform, Has<crate::pedestrian::Panic>), (Without<crate::driving::KnockedDown>, Without<crate::pedestrian::Busy>)>) {
    if pose_frozen() {
        return;
    }
    let dt = time.delta_secs().min(0.05);
    for (mut ped, mut tf, panicked) in &mut peds {
        if ped.bench {
            continue;
        }
        let Some(route) = routes.routes.get(ped.route) else { continue };
        // Con miedo no sigue su ruta (lo llevaría otra vez hacia el peligro);
        // al calmarse vuelve andando por donde se fue.
        if panicked || ped.flee != Vec3::ZERO {
            let (pos, _) = route.pos(ped.seg, ped.dist);
            if !panicked {
                let to = ped.trail.last().copied().unwrap_or(Vec3::ZERO) - ped.flee;
                let step = ped.speed * dt;
                if to.length() <= step {
                    ped.flee += to;
                    ped.trail.pop();
                } else {
                    ped.flee += to.normalize() * step;
                    let target = Quat::from_rotation_y(to.x.atan2(to.z));
                    tf.rotation = tf.rotation.slerp(target, (dt * 6.0).min(1.0));
                }
            }
            tf.translation = pos + ped.flee;
            tf.translation.y += crate::city::ground(tf.translation) - crate::city::ground(pos);
            continue;
        }
        if ped.pause_timer > 0.0 {
            ped.pause_timer -= dt;
            let target = Quat::from_rotation_y(ped.pause_yaw);
            tf.rotation = tf.rotation.slerp(target, (dt * 6.0).min(1.0));
            continue;
        }
        ped.dist += ped.speed * dt;
        loop {
            let l = route.seg_len(ped.seg);
            if ped.dist < l {
                break;
            }
            ped.dist -= l;
            ped.seg = (ped.seg + 1) % route.pts.len();
            // Pausa breve al llegar a marquesina/banco/frente marcado.
            if ped.pauses
                && let Some(&(_, secs, yaw)) = route.pauses.iter().find(|(idx, _, _)| *idx == ped.seg)
            {
                ped.dist = 0.0;
                ped.pause_timer = secs;
                ped.pause_yaw = yaw;
                break;
            }
        }
        let (pos, yaw) = route.pos(ped.seg, ped.dist);
        tf.translation = pos;
        let target = Quat::from_rotation_y(yaw);
        tf.rotation = tf.rotation.slerp(target, (dt * 6.0).min(1.0));
    }
}

#[derive(Default)]
enum BenchPhase {
    #[default]
    Waiting,
    Warmup(u32),
    Measuring { start: f64, samples: Vec<f64> },
    Done,
}

/// Bench OC_ROCKETBOX_BENCH=N: cámara fija al sur de la rejilla, espera a que
/// todos animen, calienta 120 fotogramas, mide 10 s y sale con estadísticas.
#[allow(clippy::too_many_arguments)]
fn bench_drive(
    mut phase: Local<BenchPhase>,
    time: Res<Time<Real>>,
    peds: Query<&RocketboxAvatar, With<RocketboxPed>>,
    mut cam: Query<(&mut MainCamera, &mut Transform)>,
    mut mode: ResMut<crate::player::CameraMode>,
    adapter: Option<Res<bevy::render::renderer::RenderAdapterInfo>>,
    windows: Query<&Window>,
    mut exit: MessageWriter<AppExit>,
) {
    let Some(count) = bench_count() else { return };
    if let Ok((mut c, mut tf)) = cam.single_mut() {
        *mode = crate::player::CameraMode::Fly;
        *tf = Transform::from_xyz(375.0, 2.4, 178.0).looking_at(Vec3::new(375.0, 1.1, 163.0), Vec3::Y);
        let (yaw, pitch, _) = tf.rotation.to_euler(EulerRot::YXZ);
        (c.yaw, c.pitch) = (yaw, pitch);
    }
    match &mut *phase {
        BenchPhase::Waiting => {
            if peds.iter().count() == count && peds.iter().all(|p| p.configured) {
                *phase = BenchPhase::Warmup(0);
            }
        }
        BenchPhase::Warmup(n) => {
            *n += 1;
            if *n >= 120 {
                *phase = BenchPhase::Measuring { start: time.elapsed_secs_f64(), samples: Vec::with_capacity(4096) };
            }
        }
        BenchPhase::Measuring { start, samples } => {
            samples.push(time.delta_secs_f64() * 1000.0);
            if time.elapsed_secs_f64() - *start >= 10.0 {
                let (w, h) = windows.single().map(|win| (win.physical_width(), win.physical_height())).unwrap_or((0, 0));
                let gpu = adapter.as_ref().map(|a| format!("{} ({:?})", a.name, a.backend)).unwrap_or_else(|| "desconocida".into());
                report_bench(count, samples, w, h, &gpu);
                *phase = BenchPhase::Done;
                exit.write(AppExit::Success);
            }
        }
        BenchPhase::Done => {}
    }
}

fn report_bench(count: usize, samples: &[f64], w: u32, h: u32, gpu: &str) {
    let Some(s) = crate::bench::FrameStats::from_ms(samples) else { return };
    let ts = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let dir = std::path::PathBuf::from("bench");
    let _ = std::fs::create_dir_all(&dir);
    let base = dir.join(format!("rocketbox_{count}_{w}x{h}_{ts}"));
    let csv: String = std::iter::once("frame,ms\n".to_string()).chain(samples.iter().enumerate().map(|(i, ms)| format!("{i},{ms:.4}\n"))).collect();
    let fps = 1000.0 / s.mean_ms;
    let txt = format!(
        "Bench Rocketbox fase 2: {count} peatones LOD0 caminando en rejilla en la plaza (marcha en sitio, mezcla idle/walk, sombras activas, sin vsync)\n\
         GPU: {gpu}\nResolución: {w} × {h}\nIdentidades residentes: {} (texturas KTX2/BC7 compartidas por instancia)\n\
         Fotogramas: {} en 10 s\nMedia: {:.2} ms ({fps:.1} FPS)\np50: {:.2} ms\np99: {:.2} ms\nMáximo: {:.2} ms\nFotogramas > 33.3 ms: {}\n",
        cast().identities.len(), s.frames, s.mean_ms, s.p50_ms, s.p99_ms, s.max_ms, s.over_max
    );
    let _ = std::fs::write(base.with_extension("csv"), csv);
    let _ = std::fs::write(base.with_extension("txt"), &txt);
    println!("{txt}Archivos: {}.csv / .txt", base.display());
}

#[cfg(test)]
mod tests {
    use super::*;

    /// En la ciudad de los puentes, solo el paseo que los cruza de lado va por debajo, y dos veces.
    #[test]
    fn walks_go_over_and_under_the_bridges() {
        let root = std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../tools/ciudades/prueba_puentes"));
        let city = city_proto::city::City::load(root).unwrap();
        let below: Vec<_> = city.zones[0].crowd.routes.iter().map(|r| under(&city.spans, &r.points.iter().map(|p| (p[0], p[1])).collect::<Vec<_>>())).collect();
        assert_eq!(below.iter().map(Vec::len).collect::<Vec<_>>(), [0, 0, 2]);
        // De (67, 90) hacia el sur, el tablero va de z = 186 a z = 198.
        assert!((below[2][0][0] - 96.0).abs() < 0.05 && (below[2][0][1] - 108.0).abs() < 0.05, "{below:?}");
    }

    #[test]
    fn panicked_crowd_never_walks_past_the_shooter() {
        use crate::pedestrian::{panic_for_tests, Panic};
        let routes = city_routes();
        let (pos, _) = routes[0].pos(0, 0.0);
        // El que dispara está justo en su camino, unos metros más adelante.
        let (threat, _) = routes[0].pos(0, 6.0);
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(std::time::Duration::from_millis(50)))
            .insert_resource(CrowdRoutes { by_hand: routes.len(), routes })
            .add_message::<crate::wanted::Crime>()
            .add_message::<crate::weapon::Explosion>()
            .add_message::<crate::weapon::ShotFired>();
        panic_for_tests(&mut app);
        app.add_systems(Update, walk_crowd);
        let e = app.world_mut().spawn((RocketboxPed::standing(), Transform::from_translation(pos))).id();
        let far = |app: &App| app.world().get::<Transform>(e).unwrap().translation.distance(threat);
        let mut last = far(&app);
        for i in 0..300 {
            if i % 10 == 0 {
                app.world_mut().write_message(crate::wanted::Crime { kind: crate::wanted::CrimeKind::Shot, pos: threat });
            }
            app.update();
            assert!(far(&app) >= last - 0.02, "se acerca al tiroteo: {last} -> {}", far(&app));
            last = far(&app);
        }
        assert!(last > 35.0, "a {last} m");
        // Calmado, vuelve a su ruta y no se queda perdido.
        for _ in 0..2400 {
            app.update();
        }
        assert!(app.world().get::<Panic>(e).is_none());
        assert_eq!(app.world().get::<RocketboxPed>(e).unwrap().flee, Vec3::ZERO);
    }

    #[test]
    fn everyone_starts_on_a_walk_that_exists() {
        let routes = city_routes();
        let walkers = city_walkers();
        assert!(!walkers.is_empty());
        for (route, at, _) in walkers {
            let (seg, dist) = routes[route].at(at);
            assert!(routes[route].pos(seg, dist).0.is_finite());
        }
    }

    #[test]
    fn both_fighters_know_every_dance() {
        let manifest: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(crate::city::assets_dir().join("npcs/manifiesto.json")).unwrap()).unwrap();
        for id in [crate::aura::KID, crate::aura::FURRY] {
            let own = manifest["identities"].as_array().unwrap().iter().find(|own| own["id"] == id).unwrap();
            for dance in Dance::ALL {
                assert!(own["clips"].as_array().unwrap().iter().any(|clip| clip == dance.clip().0), "a {id} le falta {dance:?}");
            }
        }
    }
}

#[cfg(test)]
mod route_tests {
    use super::*;

    /// En Palma las rutas no atraviesan lámina/setos del monumento, pabellones,
    /// estación ni boca del Intermodal, y la calzada de la avenida solo se
    /// cruza por los pasos señalizados. Lo que vale para cualquier ciudad lo
    /// mira `city_sim::layout`.
    #[test]
    fn palma_routes_stay_on_pedestrian_ground() {
        if crate::city::current().id != "palma" {
            return;
        }
        let axis = |x: f32| {
            if x < 430.0 {
                166.0 + (x - 256.0) * 20.0 / 174.0
            } else {
                186.0 + (x - 430.0) * 10.0 / 82.0
            }
        };
        for route in city_routes() {
            for seg in 0..route.pts.len() {
                let l = route.seg_len(seg);
                let steps = (l / 0.5).ceil() as usize;
                for k in 0..=steps {
                    let (p, _) = route.pos(seg, l * k as f32 / steps.max(1) as f32);
                    let e = ((p.x - 388.0) / 23.2).powi(2) + ((p.z - 212.0) / 15.2).powi(2);
                    assert!(e > 1.0, "ruta sobre la lámina en ({:.1}, {:.1})", p.x, p.z);
                    if (p.z - axis(p.x)).abs() < 11.0 {
                        assert!(
                            [352.0, 406.0, 462.0].iter().any(|cx| (p.x - cx).abs() < 4.5),
                            "cruce de avenida fuera de paso en ({:.1}, {:.1})",
                            p.x,
                            p.z
                        );
                    }
                    if (p.x - 429.5).abs() < 4.0 && p.z < axis(p.x) {
                        assert!((170.4..174.0).contains(&p.z), "cruce de la calle del parque fuera de paso en ({:.1}, {:.1})", p.x, p.z);
                    }
                    for px in [379.0f32, 399.0, 419.0] {
                        assert!(
                            !((p.x - px).abs() < 5.5 && (p.z - 140.0).abs() < 9.5),
                            "ruta dentro de pabellón en ({:.1}, {:.1})",
                            p.x,
                            p.z
                        );
                    }
                    assert!(
                        !((p.x - 352.0).abs() < 7.0 && (p.z - 64.0).abs() < 36.0),
                        "ruta dentro de la estación en ({:.1}, {:.1})",
                        p.x,
                        p.z
                    );
                    assert!(
                        !((p.x - 402.5).abs() < 13.0 && (p.z - 108.0).abs() < 6.0),
                        "ruta dentro de la boca del Intermodal en ({:.1}, {:.1})",
                        p.x,
                        p.z
                    );
                }
            }
        }
    }
}
