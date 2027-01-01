//! Mediciones de rendimiento. Todas dejan texto y CSV en `bench/` y, con `OC_BENCH_JSON=<ruta>`, el
//! mismo JSON ([`Report`]), para comparar ordenadores y versiones.
//!
//! - `OC_BENCH=1`: entra en el edificio piloto. Es el criterio de la Fase 1 (documento 06 §5 y §6.1):
//!   sin pantalla de carga, con p99 ≤ 16,7 ms y ningún fotograma > 33,3 ms. Cámara libre y
//!   determinista en el tiempo: 2 s en la calle a 28 m de la fachada, 5 s de transición hasta el
//!   vestíbulo por la puerta abierta y 3 s dentro. Se mide desde que las 5 capas del piloto están
//!   cargadas y han pasado 60 fotogramas de calentamiento.
//! - `OC_BENCH=tour`: la ciudad entera, con su gente y su tráfico, vista desde las paradas de
//!   `OC_BENCH_TOUR="x,y,z;lx,ly,lz|…"` (ojo;hacia dónde mira, como `tools/comparar/vistas.json`)
//!   durante `OC_BENCH_SECS` (12). Sin paradas, da una vuelta alrededor de donde empieza la ciudad.
//! - `OC_ROCKETBOX_BENCH=N`: solo gente (`crate::rocketbox`).
//!
//! `OC_BENCH_RES=1920x1080` (por defecto) o `2560x1440` es la resolución, `OC_BENCH_TAG` cambia el
//! nombre del escenario en el JSON y `OC_PERF_GPU=1` añade lo que tarda cada paso de la gráfica. Sin
//! sincronía vertical, para medir el coste real del fotograma. Ejemplo:
//! `OC_BENCH=tour OC_CIUDAD=ejemplo OC_BENCH_JSON=bench/tour.json cargo run --release -p city_app`.

use crate::parcel::parcel_transform;
use crate::player::{CameraMode, MainCamera, ToggleDoor};
use bevy::diagnostic::{Diagnostic, DiagnosticsStore};
use bevy::ecs::system::SystemParam;
use bevy::platform::time::Instant;
use bevy::prelude::*;
use bevy::render::diagnostic::RenderDiagnosticsPlugin;
use bevy::render::renderer::RenderAdapterInfo;
use city_stream::{ActiveChunks, Districts, LayerReady, LayerTagged, LoadedParcels, ParcelCatalog, ParcelLayer, ParcelLayerRoot};
use serde::Serialize;
use std::collections::BTreeMap;
use std::path::Path;

pub const OUTSIDE_S: f32 = 2.0;
pub const TRANSITION_S: f32 = 5.0;
pub const INSIDE_S: f32 = 3.0;
pub const WARMUP_FRAMES: u32 = 60;
/// Criterio (documento 06 §6.1).
pub const P99_LIMIT_MS: f64 = 16.7;
pub const MAX_LIMIT_MS: f64 = 33.3;

/// Recorrido en coordenadas locales de la parcela (fachada hacia −Z, puerta en z = −12).
const PATH_LOCAL: [Vec3; 4] = [Vec3::new(0.0, 1.7, -40.0), Vec3::new(0.0, 1.7, -16.0), Vec3::new(0.0, 1.7, -11.0), Vec3::new(0.0, 1.7, -4.0)];

/// Resolución pedida en `OC_BENCH_RES` (por defecto 1920 × 1080).
pub fn bench_resolution() -> (u32, u32) {
    std::env::var("OC_BENCH_RES")
        .ok()
        .and_then(|s| {
            let (w, h) = s.split_once('x')?;
            Some((w.trim().parse().ok()?, h.trim().parse().ok()?))
        })
        .unwrap_or((1920, 1080))
}

/// Qué mide `OC_BENCH`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BenchMode {
    /// `1`: la entrada al edificio piloto, sin gente ni tráfico.
    Pilot,
    /// `tour`: la ciudad entera, por unas paradas.
    Tour,
}

impl BenchMode {
    fn from_key(s: &str) -> Option<Self> {
        match s {
            "1" => Some(Self::Pilot),
            "tour" => Some(Self::Tour),
            _ => None,
        }
    }
}

pub fn bench_mode() -> Option<BenchMode> {
    std::env::var("OC_BENCH").ok().as_deref().and_then(BenchMode::from_key)
}

/// ¿Se mide el piloto? El recorrido por la ciudad no cuenta: ese la necesita entera.
pub fn bench_enabled() -> bool {
    bench_mode() == Some(BenchMode::Pilot)
}

/// Cuándo ha arrancado el programa. `main` la llama lo primero.
pub fn launched() -> Instant {
    static AT: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
    *AT.get_or_init(Instant::now)
}

/// Milisegundos desde que arrancó el programa: lo que ha tardado la carga, si acaba ahora.
pub fn since_launch_ms() -> f64 {
    launched().elapsed().as_secs_f64() * 1000.0
}

#[derive(Debug, Clone, PartialEq)]
pub struct FrameStats {
    pub frames: usize,
    pub mean_ms: f64,
    pub p50_ms: f64,
    pub p95_ms: f64,
    pub p99_ms: f64,
    pub max_ms: f64,
    /// Fotogramas por encima del presupuesto de 60 FPS (16,7 ms).
    pub over_budget: usize,
    pub over_max: usize,
    pub fps_mean: f64,
    /// FPS del 1 % y del 0,1 % de fotogramas más lentos, por su duración media.
    pub fps_1pct_low: f64,
    pub fps_01pct_low: f64,
}

impl FrameStats {
    /// Percentiles por rango más cercano (índice ⌈p·n⌉ − 1 sobre la serie ordenada).
    pub fn from_ms(samples: &[f64]) -> Option<Self> {
        if samples.is_empty() {
            return None;
        }
        let mut s = samples.to_vec();
        s.sort_by(f64::total_cmp);
        let rank = |p: f64| s[((p * s.len() as f64).ceil() as usize).clamp(1, s.len()) - 1];
        let fps = |ms: &[f64]| 1000.0 * ms.len() as f64 / ms.iter().sum::<f64>();
        // Uno de cada `n`, redondeando hacia arriba: siempre hay al menos uno.
        let slowest = |n: usize| &s[s.len() - s.len().div_ceil(n)..];
        Some(Self {
            frames: s.len(),
            fps_mean: fps(&s),
            fps_1pct_low: fps(slowest(100)),
            fps_01pct_low: fps(slowest(1000)),
            mean_ms: s.iter().sum::<f64>() / s.len() as f64,
            p50_ms: rank(0.50),
            p95_ms: rank(0.95),
            p99_ms: rank(0.99),
            max_ms: *s.last().unwrap(),
            over_budget: s.iter().filter(|&&x| x > P99_LIMIT_MS).count(),
            over_max: s.iter().filter(|&&x| x > MAX_LIMIT_MS).count(),
        })
    }

    pub fn passes(&self) -> bool {
        self.p99_ms <= P99_LIMIT_MS && self.max_ms <= MAX_LIMIT_MS
    }
}

/// Posición y punto de mira del recorrido en el instante `t` (s) desde el inicio de la medida.
pub fn camera_at(t: f32) -> (Vec3, Vec3) {
    let p = PATH_LOCAL;
    if t <= OUTSIDE_S {
        return (p[0], p[1]);
    }
    let u = ((t - OUTSIDE_S) / TRANSITION_S).clamp(0.0, 1.0);
    // Tramos 0→1→2→3 recorridos a velocidad constante.
    let lens = [p[0].distance(p[1]), p[1].distance(p[2]), p[2].distance(p[3])];
    let mut d = u * lens.iter().sum::<f32>();
    for i in 0..3 {
        if d <= lens[i] || i == 2 {
            let pos = p[i].lerp(p[i + 1], (d / lens[i]).min(1.0));
            return (pos, pos + (p[i + 1] - p[i]).normalize());
        }
        d -= lens[i];
    }
    unreachable!()
}

/// Por dónde va una medición: cargar, calentar y medir.
#[derive(Default)]
pub enum Phase {
    #[default]
    Loading,
    Warmup { load_ms: f64, frames: u32 },
    Measuring { load_ms: f64, warmup: u32, start: f64, samples: Vec<f64>, passes: GpuPasses },
    Done,
}

/// Una medición terminada.
pub struct Run {
    pub load_ms: f64,
    pub warmup_frames: u32,
    pub duration_s: f64,
    pub samples: Vec<f64>,
    /// Lo que tarda la gráfica en cada paso (ms por fotograma), de más a menos.
    pub passes: Vec<(String, f64)>,
}

impl Phase {
    /// Segundos medidos hasta este fotograma: 0 mientras se carga y se calienta.
    fn elapsed(&self, time: &Time<Real>) -> f32 {
        match self {
            Self::Measuring { start, .. } => (time.elapsed_secs_f64() - start) as f32,
            _ => 0.0,
        }
    }

    /// Cuenta un fotograma. `loaded`: lo que ha tardado la carga (ms), cuando acaba. Devuelve la medición
    /// en el fotograma en que se cumplen `secs`, y solo en ese.
    pub fn step(&mut self, loaded: Option<f64>, warmup: u32, secs: f64, time: &Time<Real>, gpu: Option<&DiagnosticsStore>) -> Option<Run> {
        let now = time.elapsed_secs_f64();
        match self {
            Self::Loading => {
                if let Some(load_ms) = loaded {
                    *self = Self::Warmup { load_ms, frames: 0 };
                }
            }
            Self::Warmup { load_ms, frames } => {
                *frames += 1;
                if *frames >= warmup {
                    *self = Self::Measuring { load_ms: *load_ms, warmup, start: now, samples: Vec::with_capacity(4096), passes: GpuPasses::from_now(gpu) };
                }
            }
            Self::Measuring { load_ms, warmup, start, samples, passes } => {
                samples.push(time.delta_secs_f64() * 1000.0);
                passes.add(gpu);
                if now - *start >= secs {
                    let run = Run { load_ms: *load_ms, warmup_frames: *warmup, duration_s: now - *start, samples: std::mem::take(samples), passes: passes.per_frame() };
                    *self = Self::Done;
                    return Some(run);
                }
            }
            Self::Done => {}
        }
        None
    }
}

/// Con `OC_PERF_GPU=1`, cronometra lo que tarda la gráfica en cada paso del dibujo. Aparte, porque
/// cronometrar también cuesta un poco. Dice si está puesto.
pub fn time_gpu(app: &mut App) -> bool {
    let on = std::env::var("OC_PERF_GPU").is_ok_and(|v| v == "1");
    if on && !app.is_plugin_added::<RenderDiagnosticsPlugin>() {
        app.add_plugins(RenderDiagnosticsPlugin);
    }
    on
}

/// Nombre del paso de la gráfica que cronometra `d`, si es uno.
fn gpu_pass(d: &Diagnostic) -> Option<&str> {
    d.path().as_str().strip_prefix("render/")?.strip_suffix("/elapsed_gpu")
}

/// Lo que ha tardado la gráfica en cada paso durante toda la medición. Bevy solo guarda lo último, que en un
/// recorrido es nada más que el final.
#[derive(Default)]
pub struct GpuPasses {
    last: Option<Instant>,
    frames: u32,
    total_ms: BTreeMap<String, f64>,
}

impl GpuPasses {
    /// Vacío, y sin contar lo que ya estuviera apuntado.
    fn from_now(gpu: Option<&DiagnosticsStore>) -> Self {
        let mut seen = Self::default();
        seen.add(gpu);
        Self { last: seen.last, ..default() }
    }

    /// Suma lo nuevo. Los tiempos de un fotograma llegan todos a la vez, y un paso que se repite (una vez
    /// por vista) trae varios.
    fn add(&mut self, gpu: Option<&DiagnosticsStore>) {
        let mut newest = self.last;
        for d in gpu.into_iter().flat_map(DiagnosticsStore::iter) {
            let Some(name) = gpu_pass(d) else { continue };
            for m in d.measurements().filter(|m| self.last.is_none_or(|l| m.time > l)) {
                *self.total_ms.entry(name.to_string()).or_default() += m.value;
                newest = newest.max(Some(m.time));
            }
        }
        if newest != self.last {
            self.last = newest;
            self.frames += 1;
        }
    }

    fn per_frame(&self) -> Vec<(String, f64)> {
        let mut rows: Vec<(String, f64)> = self.total_ms.iter().map(|(name, ms)| (name.clone(), ms / f64::from(self.frames.max(1)))).collect();
        rows.sort_by(|a, b| b.1.total_cmp(&a.1));
        rows
    }
}

/// Pone la cámara libre en `eye`, mirando a `look`.
pub fn aim(mode: &mut CameraMode, cam: &mut Query<(&mut MainCamera, &mut Transform)>, eye: Vec3, look: Vec3) {
    let Ok((mut c, mut at)) = cam.single_mut() else { return };
    *mode = CameraMode::Fly;
    *at = Transform::from_translation(eye).looking_at(look, Vec3::Y);
    let (yaw, pitch, _) = at.rotation.to_euler(EulerRot::YXZ);
    (c.yaw, c.pitch) = (yaw, pitch);
}

pub struct BenchPlugin;

impl Plugin for BenchPlugin {
    fn build(&self, app: &mut App) {
        if bench_mode() == Some(BenchMode::Tour) {
            app.insert_resource(Tour::asked())
                .add_systems(Startup, |mut mode: ResMut<CameraMode>| *mode = CameraMode::Fly)
                // Después de todo lo que mueve la cámara, para que ni el ratón la aparte del recorrido.
                .add_systems(PostUpdate, drive_tour.before(crate::feel::apply_camera).before(TransformSystems::Propagate));
        } else {
            app.add_systems(Last, drive_bench);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn drive_bench(
    mut phase: Local<Phase>,
    time: Res<Time<Real>>,
    catalog: Res<ParcelCatalog>,
    parcels: Res<LoadedParcels>,
    ready: Query<&ParcelLayerRoot, (With<LayerReady>, Without<city_stream::LayerPart>)>,
    mut cam: Query<(&mut MainCamera, &mut Transform)>,
    mut mode: ResMut<CameraMode>,
    mut doors: MessageWriter<ToggleDoor>,
    mut out: Reporter,
) {
    let Some((pid, entry)) = catalog.0.iter().next() else { return };
    let tf = parcel_transform(&entry.placement);
    let (eye, look) = camera_at(phase.elapsed(&time));
    aim(&mut mode, &mut cam, tf.transform_point(eye), tf.transform_point(look));
    let mut loaded = None;
    if matches!(*phase, Phase::Loading) && ready.iter().filter(|r| r.parcel == *pid).count() == ParcelLayer::ALL.len() {
        loaded = Some(since_launch_ms());
        if let Some(p) = parcels.0.get(pid)
            && !p.doors.get(&1).copied().unwrap_or(false)
        {
            doors.write(ToggleDoor { parcel: *pid, uid: 1 });
        }
    }
    let Some(run) = phase.step(loaded, WARMUP_FRAMES, f64::from(OUTSIDE_S + TRANSITION_S + INSIDE_S), &time, out.diagnostics()) else { return };
    out.finish(&run, "interiores", "f1", |s, gpu, [w, h]| {
        format!(
            "Medición F1 (documento 06 §5): calle → interior del piloto\n\
             GPU: {gpu}\nResolución: {w} × {h}\nSistema: {} {}\n\
             Fotogramas: {}\nMedia: {:.2} ms\np50: {:.2} ms\np99: {:.2} ms (límite {P99_LIMIT_MS})\n\
             Máximo: {:.2} ms (límite {MAX_LIMIT_MS})\nFotogramas > {MAX_LIMIT_MS} ms: {}\nResultado: {}\n",
            std::env::consts::OS,
            std::env::consts::ARCH,
            s.frames,
            s.mean_ms,
            s.p50_ms,
            s.p99_ms,
            s.max_ms,
            s.over_max,
            verdict(s),
        )
    });
}

fn verdict(s: &FrameStats) -> &'static str {
    if s.passes() { "CUMPLE" } else { "NO CUMPLE" }
}

// ------------------------------------------------------------ recorrido por la ciudad

/// Dónde está el ojo y hacia dónde mira.
type Stop = (Vec3, Vec3);

/// Lo que dura el recorrido si `OC_BENCH_SECS` no dice otra cosa (s).
const TOUR_S: f64 = 12.0;
/// Vuelta de reserva: a qué distancia del centro y a cuánta altura sobre el suelo más alto (m).
const ORBIT_M: (f32, f32) = (30.0, 18.0);

/// Por dónde va la cámara en `OC_BENCH=tour`.
#[derive(Resource, Debug, Clone, PartialEq)]
struct Tour {
    path: Route,
    secs: f64,
}

#[derive(Debug, Clone, PartialEq)]
enum Route {
    /// Al menos una.
    Stops(Vec<Stop>),
    /// Una vuelta alrededor de `center`, con el ojo a la altura `eye_y`.
    Orbit { center: Vec3, eye_y: f32 },
}

/// Paradas de `OC_BENCH_TOUR`: `ojo;mira` separadas por `|`. Las que están mal escritas se saltan.
fn parse_tour(spec: &str) -> Vec<Stop> {
    let point = |s: &str| {
        let n: Vec<f32> = s.split(',').map(|x| x.trim().parse().ok().filter(|v: &f32| v.is_finite())).collect::<Option<_>>()?;
        <[f32; 3]>::try_from(n).ok().map(Vec3::from)
    };
    spec.split('|')
        .filter_map(|stop| {
            let (eye, look) = stop.split_once(';')?;
            let (eye, look) = (point(eye)?, point(look)?);
            // Mirándose a sí misma, la cámara no tiene hacia dónde girar.
            (eye != look).then_some((eye, look))
        })
        .collect()
}

fn parse_secs(spec: Option<&str>) -> f64 {
    spec.and_then(|s| s.trim().parse().ok()).filter(|s: &f64| s.is_finite() && *s > 0.0).unwrap_or(TOUR_S)
}

impl Tour {
    /// El que piden las variables o, si no hay ninguna parada que valga, la vuelta de reserva.
    fn asked() -> Self {
        let spec = std::env::var("OC_BENCH_TOUR").unwrap_or_default();
        let stops = parse_tour(&spec);
        let written = spec.split('|').filter(|s| !s.trim().is_empty()).count();
        if stops.len() < written {
            warn!("OC_BENCH_TOUR: {} de {written} paradas están mal escritas y se saltan", written - stops.len());
        }
        let path = if stops.is_empty() { Self::around(crate::city::current().file.start.at) } else { Route::Stops(stops) };
        Self { path, secs: parse_secs(std::env::var("OC_BENCH_SECS").ok().as_deref()) }
    }

    /// Vuelta alrededor de `at`. La altura es la misma en toda ella, para que las cuestas no la muevan.
    fn around(at: crate::city::Point) -> Route {
        let center = crate::city::spot(at, 3.0);
        let top = (0..32).map(|i| Self::orbit(center, 0.0, i as f32 / 32.0)).map(|p| crate::city::spot([p.x, p.z], 0.0).y).fold(center.y, f32::max);
        Route::Orbit { center, eye_y: top + ORBIT_M.1 }
    }

    fn orbit(center: Vec3, eye_y: f32, turn: f32) -> Vec3 {
        let (sin, cos) = (turn * std::f32::consts::TAU).sin_cos();
        Vec3::new(center.x + ORBIT_M.0 * sin, eye_y, center.z + ORBIT_M.0 * cos)
    }

    /// Ojo y mira a los `t` segundos. Entre dos paradas arranca y frena suave; todos los tramos duran igual.
    fn at(&self, t: f32) -> Stop {
        let done = (t / self.secs as f32).clamp(0.0, 1.0);
        match &self.path {
            Route::Orbit { center, eye_y } => (Self::orbit(*center, *eye_y, done), *center),
            Route::Stops(stops) if stops.len() < 2 => stops[0],
            Route::Stops(stops) => {
                let along = done * (stops.len() - 1) as f32;
                let leg = (along as usize).min(stops.len() - 2);
                let u = along - leg as f32;
                let u = u * u * (3.0 - 2.0 * u);
                let ((eye, look), (eye2, look2)) = (stops[leg], stops[leg + 1]);
                (eye.lerp(eye2, u), look.lerp(look2, u))
            }
        }
    }
}

/// Lo que la ciudad tiene aún por montar.
#[derive(SystemParam)]
struct Scene<'w, 's> {
    districts: Option<Res<'w, Districts>>,
    outskirts: Option<Res<'w, crate::territory::Outskirts>>,
    catalog: Res<'w, ParcelCatalog>,
    active: Option<Res<'w, ActiveChunks>>,
    loaded: Res<'w, LoadedParcels>,
    untagged: Query<'w, 's, (), (With<ParcelLayerRoot>, Without<LayerTagged>)>,
    apart: Query<'w, 's, &'static ParcelLayerRoot, Without<city_render::batch::Batches>>,
    preparing: Option<Res<'w, crate::quality::Preparing>>,
    figures: Option<Res<'w, gameplay::figures::Figures>>,
}

impl Scene<'_, '_> {
    /// ¿Está puesto todo lo que toca desde donde se mira: distritos, municipio, edificios, gente y programas
    /// de dibujo?
    fn is_ready(&self) -> bool {
        self.districts.as_ref().is_none_or(|d| d.settled() && d.wanted().is_empty())
            && self.outskirts.as_ref().is_none_or(|o| o.pending() == 0)
            && self.active.as_ref().is_none_or(|a| self.catalog.0.iter().all(|(id, e)| !a.0.contains(&e.placement.owner_chunk()) || self.loaded.0.contains_key(id)))
            && self.untagged.is_empty()
            && !self.apart.iter().any(|r| matches!(r.layer, ParcelLayer::Lod0 | ParcelLayer::Lod1))
            && self.preparing.as_ref().is_none_or(|p| !p.busy())
            && self.figures.as_ref().is_none_or(|f| f.ready)
    }

    /// Lo que se espera como mucho (s). Con parcelas, más: un ordenador lento tarda, y medir a medio cargar no
    /// vale para comparar.
    fn cap_s(&self) -> f64 {
        if self.catalog.0.is_empty() { 12.0 } else { 60.0 }
    }
}

/// Cuándo se da por cargada la ciudad: todo puesto y un rato sin que se pida nada más.
#[derive(Default)]
struct Settling {
    began: Option<f64>,
    /// Desde cuándo está todo puesto, los ms de carga que eran entonces y los fotogramas que van.
    calm: Option<(f64, f64, u32)>,
}

impl Settling {
    const CALM: (f64, u32) = (1.0, 30);

    /// `now` y `cap` en segundos; `ms`, los que hace que arrancó el programa. Devuelve lo que ha tardado la
    /// carga, sin contar el rato de comprobación.
    fn tick(&mut self, now: f64, ms: f64, ready: bool, cap: f64) -> Option<f64> {
        let began = *self.began.get_or_insert(now);
        self.calm = ready.then(|| self.calm.map_or((now, ms, 0), |(since, ms, frames)| (since, ms, frames + 1)));
        if let Some((since, ms, frames)) = self.calm
            && now - since >= Self::CALM.0
            && frames >= Self::CALM.1
        {
            return Some(ms);
        }
        if now - began < cap {
            return None;
        }
        warn!("la ciudad sigue cargando a los {cap} s: se mide así");
        Some(ms)
    }
}

#[allow(clippy::too_many_arguments)]
fn drive_tour(
    mut phase: Local<Phase>,
    mut settling: Local<Settling>,
    tour: Res<Tour>,
    time: Res<Time<Real>>,
    scene: Scene,
    mut cam: Query<(&mut MainCamera, &mut Transform)>,
    mut mode: ResMut<CameraMode>,
    mut out: Reporter,
) {
    let (eye, look) = tour.at(phase.elapsed(&time));
    aim(&mut mode, &mut cam, eye, look);
    let loaded = matches!(*phase, Phase::Loading).then(|| settling.tick(time.elapsed_secs_f64(), since_launch_ms(), scene.is_ready(), scene.cap_s())).flatten();
    if let Some(ms) = loaded {
        info!("recorrido: ciudad cargada en {ms:.0} ms");
    }
    let Some(run) = phase.step(loaded, WARMUP_FRAMES, tour.secs, &time, out.diagnostics()) else { return };
    let city = crate::city::current();
    let path = match &tour.path {
        Route::Stops(stops) => format!("{} paradas", stops.len()),
        Route::Orbit { .. } => "vuelta alrededor del inicio".into(),
    };
    out.finish(&run, "tour", &format!("tour_{}", city.id), |s, gpu, [w, h]| {
        format!(
            "Recorrido por {}: {path}\n\
             GPU: {gpu}\nResolución: {w} × {h}\nSistema: {} {}\n\
             Carga: {:.0} ms\nFotogramas: {} en {:.1} s\nFPS: {:.1} de media, {:.1} en el 1 % más lento, {:.1} en el 0,1 %\n\
             Fotograma medio: {:.2} ms · p50 {:.2} · p95 {:.2} · p99 {:.2} · peor {:.2} ms\n\
             Fotogramas > {P99_LIMIT_MS} ms: {} · > {MAX_LIMIT_MS} ms: {}\nObjetivo 60 FPS: {}\n",
            city.file.name,
            std::env::consts::OS,
            std::env::consts::ARCH,
            run.load_ms,
            s.frames,
            run.duration_s,
            s.fps_mean,
            s.fps_1pct_low,
            s.fps_01pct_low,
            s.mean_ms,
            s.p50_ms,
            s.p95_ms,
            s.p99_ms,
            s.max_ms,
            s.over_budget,
            s.over_max,
            verdict(s),
        )
    });
}

// ------------------------------------------------------------------ resultados

/// El JSON de `OC_BENCH_JSON`. Lo lee `tools/benchmark.py`: si cambia un campo, sube `schema_version`.
#[derive(Debug, Serialize)]
pub struct Report {
    schema_version: u32,
    scenario: String,
    city: String,
    quality: String,
    resolution: [u32; 2],
    load_ms: f64,
    warmup_frames: u32,
    duration_s: f64,
    gpu: GpuInfo,
    system: SystemInfo,
    stats: StatsInfo,
    gpu_passes_ms: Vec<PassInfo>,
}

#[derive(Debug, Default, Serialize)]
struct GpuInfo {
    name: String,
    backend: String,
    device_type: String,
    driver: String,
    driver_info: String,
}

#[derive(Debug, Serialize)]
struct SystemInfo {
    os: &'static str,
    arch: &'static str,
}

#[derive(Debug, Serialize)]
struct StatsInfo {
    frames: usize,
    fps_mean: f64,
    fps_1pct_low: f64,
    fps_01pct_low: f64,
    mean_ms: f64,
    p50_ms: f64,
    p95_ms: f64,
    p99_ms: f64,
    max_ms: f64,
    over_16_7ms: usize,
    over_33_3ms: usize,
    passes_60fps: bool,
}

#[derive(Debug, Serialize)]
struct PassInfo {
    name: String,
    ms: f64,
}

/// Con tres decimales: más no los distingue ninguna medida.
fn round(x: f64) -> f64 {
    (x * 1000.0).round() / 1000.0
}

impl Report {
    fn new(run: &Run, s: &FrameStats, scenario: String, city: &str, quality: &str, resolution: [u32; 2], gpu: GpuInfo) -> Self {
        Self {
            schema_version: 1,
            scenario,
            city: city.to_lowercase(),
            quality: quality.into(),
            resolution,
            load_ms: round(run.load_ms),
            warmup_frames: run.warmup_frames,
            duration_s: round(run.duration_s),
            gpu,
            system: SystemInfo { os: std::env::consts::OS, arch: std::env::consts::ARCH },
            stats: StatsInfo {
                frames: s.frames,
                fps_mean: round(s.fps_mean),
                fps_1pct_low: round(s.fps_1pct_low),
                fps_01pct_low: round(s.fps_01pct_low),
                mean_ms: round(s.mean_ms),
                p50_ms: round(s.p50_ms),
                p95_ms: round(s.p95_ms),
                p99_ms: round(s.p99_ms),
                max_ms: round(s.max_ms),
                over_16_7ms: s.over_budget,
                over_33_3ms: s.over_max,
                passes_60fps: s.passes(),
            },
            gpu_passes_ms: run.passes.iter().map(|(name, ms)| PassInfo { name: name.clone(), ms: round(*ms) }).collect(),
        }
    }

    /// Lo escribe en `path`, con las carpetas que falten.
    fn write(&self, path: &Path) -> std::io::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(path, serde_json::to_string_pretty(self)? + "\n")
    }
}

/// Lo que hace falta para contar cómo ha ido una medición y cerrar el juego.
#[derive(SystemParam)]
pub struct Reporter<'w, 's> {
    adapter: Option<Res<'w, RenderAdapterInfo>>,
    windows: Query<'w, 's, &'static Window>,
    settings: Option<Res<'w, crate::settings::Settings>>,
    diagnostics: Option<Res<'w, DiagnosticsStore>>,
    exit: MessageWriter<'w, AppExit>,
}

impl Reporter<'_, '_> {
    pub fn diagnostics(&self) -> Option<&DiagnosticsStore> {
        self.diagnostics.as_deref()
    }

    /// Guarda `bench/<prefix>_<ancho>x<alto>_<fecha>.csv` y `.txt` (lo que diga `text` con las cuentas, la
    /// gráfica y la resolución) y el JSON si se pide, con `scenario` de nombre salvo que `OC_BENCH_TAG` diga
    /// otro. Luego cierra el juego.
    pub fn finish(&mut self, run: &Run, scenario: &str, prefix: &str, text: impl FnOnce(&FrameStats, &str, [u32; 2]) -> String) {
        self.exit.write(AppExit::Success);
        let Some(s) = FrameStats::from_ms(&run.samples) else { return };
        let size = self.windows.single().map(|w| [w.physical_width(), w.physical_height()]).unwrap_or_default();
        let gpu = self.adapter.as_ref().map(|a| format!("{} ({:?})", a.name, a.backend)).unwrap_or_else(|| "desconocida".into());
        let ts = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        let dir = Path::new("bench");
        let _ = std::fs::create_dir_all(dir);
        let base = dir.join(format!("{prefix}_{}x{}_{ts}", size[0], size[1]));
        let csv: String = std::iter::once("frame,ms\n".to_string()).chain(run.samples.iter().enumerate().map(|(i, ms)| format!("{i},{ms:.4}\n"))).collect();
        let txt = text(&s, &gpu, size);
        let _ = std::fs::write(base.with_extension("csv"), csv);
        let _ = std::fs::write(base.with_extension("txt"), &txt);
        println!("{txt}Archivos: {}.csv / .txt", base.display());
        let env = |k: &str| std::env::var(k).ok().filter(|v| !v.is_empty());
        let Some(path) = env("OC_BENCH_JSON") else { return };
        let gpu = self.adapter.as_ref().map_or_else(GpuInfo::default, |a| GpuInfo {
            name: a.name.clone(),
            backend: format!("{:?}", a.backend),
            device_type: format!("{:?}", a.device_type),
            driver: a.driver.clone(),
            driver_info: a.driver_info.clone(),
        });
        let quality = self.settings.as_ref().map(|s| s.quality).unwrap_or_default().key();
        let report = Report::new(run, &s, env("OC_BENCH_TAG").unwrap_or_else(|| scenario.into()), &crate::city::current().id, quality, size, gpu);
        match report.write(Path::new(&path)) {
            Ok(()) => println!("JSON: {path}"),
            Err(e) => error!("no se ha podido escribir {path}: {e}"),
        }
    }
}

/// Rendimiento jugable (`tools/rendimiento.sh`): con `OC_PERF=1` el juego
/// arranca normal, sin rutas ni demos, con un overlay en pantalla (FPS,
/// fotograma medio, p95/p99 de los últimos ~600 fotogramas y peor de la
/// sesión; F3 lo oculta/muestra) y graba el resumen de la sesión libre en
/// `OC_PERF_LOG` (si no se da, `logs/rendimiento-<epoch>.log`). El log se
/// reescribe cada 5 s y al salir, para que quede aunque se cierre de golpe.
/// Los 3 primeros segundos no cuentan (carga de la escena).
pub fn perf_enabled() -> bool {
    std::env::var("OC_PERF").is_ok_and(|v| v == "1")
}

const PERF_WARMUP_S: f64 = 3.0;
const PERF_WINDOW_FRAMES: usize = 600;

#[derive(Component)]
struct PerfOverlay;

#[derive(Component)]
struct PerfOverlayText;

#[derive(Resource)]
struct PerfSession {
    start: Option<f64>,
    samples: Vec<f64>,
    last_flush: f64,
    last_overlay: f64,
    visible: bool,
    written: bool,
}

impl Default for PerfSession {
    fn default() -> Self {
        Self { start: None, samples: Vec::new(), last_flush: 0.0, last_overlay: 0.0, visible: true, written: false }
    }
}

pub struct PerfPlugin;

impl Plugin for PerfPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<PerfSession>()
            .add_systems(Startup, spawn_perf_overlay)
            .add_systems(Last, drive_perf);
        // Lo que tarda la gráfica en cada paso del dibujo, en el mismo log.
        // Aparte, porque cronometrar también cuesta un poco.
        if time_gpu(app) {
            app.add_systems(Last, write_gpu_passes.after(drive_perf));
        }
    }
}

fn spawn_perf_overlay(mut commands: Commands) {
    commands
        .spawn((
            PerfOverlay,
            Node {
                position_type: PositionType::Absolute,
                left: Val::Percent(50.0),
                top: Val::Px(14.0),
                width: Val::Px(360.0),
                margin: UiRect::left(Val::Px(-180.0)),
                padding: UiRect::all(Val::Px(10.0)),
                border: UiRect::all(Val::Px(1.0)),
                border_radius: BorderRadius::all(Val::Px(8.0)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.04, 0.06, 0.09, 0.78)),
            BorderColor::all(Color::srgba(1.0, 1.0, 1.0, 0.22)),
            ZIndex(30),
        ))
        .with_children(|p| {
            p.spawn((
                PerfOverlayText,
                Text::new("Rendimiento: calentando…"),
                TextFont { font_size: bevy::text::FontSize::Px(17.0), ..default() },
                TextColor(Color::srgb(0.95, 0.96, 0.94)),
            ));
        });
}

fn perf_log_path() -> std::path::PathBuf {
    if let Ok(path) = std::env::var("OC_PERF_LOG")
        && !path.is_empty()
    {
        return std::path::PathBuf::from(path);
    }
    let ts = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    std::path::PathBuf::from(format!("logs/rendimiento-{ts}.log"))
}

fn write_perf_log(session: &PerfSession, w: u32, h: u32, gpu: &str, elapsed_s: f64) {
    let Some(s) = FrameStats::from_ms(&session.samples) else { return };
    let path = perf_log_path();
    if let Some(dir) = path.parent()
        && !dir.as_os_str().is_empty()
    {
        let _ = std::fs::create_dir_all(dir);
    }
    // El script deja la cabecera (fecha, commit, máquina) en el mismo archivo;
    // aquí solo se añade/reemplaza el bloque de la sesión entre marcadores.
    let block = format!(
        "== Sesión de juego libre ==\n\
         GPU: {gpu}\nResolución: {w} × {h}\n\
         Duración medida: {elapsed_s:.0} s (sin los {PERF_WARMUP_S:.0} s de calentamiento)\n\
         Fotogramas: {}\nFPS medio: {:.1}\n\
         Fotograma medio: {:.2} ms · p50 {:.2} · p95 {:.2} · p99 {:.2} · peor {:.2} ms\n\
         Fotogramas > {P99_LIMIT_MS} ms: {} · > {MAX_LIMIT_MS} ms: {}\n\
         Objetivo 60 FPS (p99 ≤ {P99_LIMIT_MS} ms): {}\n",
        s.frames,
        1000.0 / s.mean_ms,
        s.mean_ms,
        s.p50_ms,
        s.p95_ms,
        s.p99_ms,
        s.max_ms,
        s.over_budget,
        s.over_max,
        if s.passes() { "CUMPLE" } else { "NO CUMPLE" },
    );
    let existing = std::fs::read_to_string(&path).unwrap_or_default();
    let head = existing.split("== Sesión de juego libre ==").next().unwrap_or("");
    // Lo que tarda la gráfica lo escribe [`write_gpu_passes`] detrás.
    let passes = existing.find(GPU_HEAD).map_or("", |i| &existing[i..]);
    let _ = std::fs::write(&path, format!("{head}{block}{passes}"));
}

const GPU_HEAD: &str = "== Gráfica por pasos (ms) ==";

/// Añade al log, cada 5 s, los pasos de la gráfica de más a menos lentos.
fn write_gpu_passes(time: Res<Time<Real>>, passes: Res<DiagnosticsStore>, mut last: Local<f64>) {
    let now = time.elapsed_secs_f64();
    if now - *last < 5.0 {
        return;
    }
    *last = now;
    let mut rows: Vec<(f64, String)> = passes
        .iter()
        .filter_map(|d| Some((d.average()?, gpu_pass(d)?.to_string())))
        .collect();
    rows.sort_by(|a, b| b.0.total_cmp(&a.0));
    let total: f64 = rows.iter().map(|r| r.0).sum();
    let lines: String = rows.iter().map(|(ms, name)| format!("{ms:7.3}  {name}\n")).collect();
    let path = perf_log_path();
    let log = std::fs::read_to_string(&path).unwrap_or_default();
    let head = log.split(GPU_HEAD).next().unwrap_or("").to_string();
    let _ = std::fs::write(path, format!("{head}{GPU_HEAD}\n{total:7.3}  TOTAL\n{lines}"));
}

#[allow(clippy::too_many_arguments)]
fn drive_perf(
    mut session: ResMut<PerfSession>,
    time: Res<Time<Real>>,
    keys: Res<ButtonInput<KeyCode>>,
    adapter: Option<Res<bevy::render::renderer::RenderAdapterInfo>>,
    windows: Query<&Window>,
    mut panel: Query<&mut Visibility, With<PerfOverlay>>,
    mut overlay: Query<&mut Text, With<PerfOverlayText>>,
    mut exits: MessageReader<AppExit>,
) {
    if keys.just_pressed(KeyCode::F3) {
        session.visible = !session.visible;
        if let Ok(mut vis) = panel.single_mut() {
            *vis = if session.visible { Visibility::Inherited } else { Visibility::Hidden };
        }
    }
    let now = time.elapsed_secs_f64();
    let t0 = *session.start.get_or_insert(now);
    let elapsed = now - t0;
    if elapsed >= PERF_WARMUP_S {
        let delta_ms = time.delta_secs_f64() * 1000.0;
        if delta_ms > 0.0 && delta_ms < 1000.0 {
            session.samples.push(delta_ms);
        }
    }
    let exiting = exits.read().next().is_some();
    if (exiting && !session.written) || (elapsed - session.last_flush >= 5.0 && !session.samples.is_empty()) {
        session.last_flush = elapsed;
        session.written = exiting;
        let (w, h) = windows.single().map(|win| (win.physical_width(), win.physical_height())).unwrap_or((0, 0));
        let gpu = adapter.as_ref().map(|a| format!("{} ({:?})", a.name, a.backend)).unwrap_or_else(|| "desconocida".into());
        write_perf_log(&session, w, h, &gpu, (elapsed - PERF_WARMUP_S).max(0.0));
    }
    if elapsed - session.last_overlay < 0.25 {
        return;
    }
    session.last_overlay = elapsed;
    let Ok(mut text) = overlay.single_mut() else { return };
    if elapsed < PERF_WARMUP_S {
        **text = "Rendimiento: calentando…".into();
        return;
    }
    let tail = &session.samples[session.samples.len().saturating_sub(PERF_WINDOW_FRAMES)..];
    if let Some(win) = FrameStats::from_ms(tail)
        && let Some(all) = FrameStats::from_ms(&session.samples)
    {
        **text = format!(
            "{:.0} FPS · {:.2} ms · p95 {:.2} · p99 {:.2}\nSesión: peor {:.2} ms · >33,3 ms: {} · F3 ocultar",
            1000.0 / win.mean_ms,
            win.mean_ms,
            win.p95_ms,
            win.p99_ms,
            all.max_ms,
            all.over_max,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stats_nearest_rank() {
        let mut v: Vec<f64> = (1..=100).map(f64::from).collect();
        v.reverse();
        let s = FrameStats::from_ms(&v).unwrap();
        assert_eq!((s.p50_ms, s.p95_ms, s.p99_ms, s.max_ms, s.frames), (50.0, 95.0, 99.0, 100.0, 100));
        assert_eq!(s.over_budget, 84);
        assert_eq!(s.over_max, 67);
        assert!(!s.passes());
        let ok = FrameStats::from_ms(&[8.0; 600]).unwrap();
        assert!(ok.passes());
    }

    #[test]
    fn path_crosses_the_door() {
        assert_eq!(camera_at(0.0).0, PATH_LOCAL[0]);
        let end = camera_at(OUTSIDE_S + TRANSITION_S + INSIDE_S).0;
        assert!(end.distance(PATH_LOCAL[3]) < 1e-4);
        // Algún instante pasa por el plano de la puerta (z = −12) en x = 0.
        let crosses = (0..=500).map(|i| camera_at(OUTSIDE_S + TRANSITION_S * i as f32 / 500.0).0).any(|p| (p.z + 12.0).abs() < 0.1 && p.x.abs() < 0.01);
        assert!(crosses);
    }

    #[test]
    fn lows_are_the_mean_of_the_slowest_frames() {
        // 990 de 10 ms y 10 lentos: nueve de 20 ms y uno de 40 ms.
        let mut v = vec![10.0; 990];
        v.extend([20.0; 9]);
        v.insert(300, 40.0);
        let s = FrameStats::from_ms(&v).unwrap();
        assert!((s.fps_mean - 1000.0 / s.mean_ms).abs() < 1e-9);
        // El 1 % son 10 fotogramas: (9 · 20 + 40) / 10 = 22 ms. El 0,1 %, solo el de 40 ms.
        assert!((s.fps_1pct_low - 1000.0 / 22.0).abs() < 1e-9, "{}", s.fps_1pct_low);
        assert!((s.fps_01pct_low - 25.0).abs() < 1e-9, "{}", s.fps_01pct_low);
        // Con pocos, el peor.
        let few = FrameStats::from_ms(&[10.0, 20.0]).unwrap();
        assert_eq!((few.fps_1pct_low, few.fps_01pct_low), (50.0, 50.0));
        assert_eq!(FrameStats::from_ms(&[]), None);
    }

    #[test]
    fn bench_mode_knows_the_pilot_and_the_tour() {
        assert_eq!(BenchMode::from_key("1"), Some(BenchMode::Pilot));
        assert_eq!(BenchMode::from_key("tour"), Some(BenchMode::Tour));
        for other in ["", "0", "Tour", "true"] {
            assert_eq!(BenchMode::from_key(other), None, "{other}");
        }
        // Lo que lee del entorno y lo que decide el resto del juego van a la par.
        assert_eq!(bench_mode(), std::env::var("OC_BENCH").ok().as_deref().and_then(BenchMode::from_key));
        assert_eq!(bench_enabled(), bench_mode() == Some(BenchMode::Pilot));
    }

    #[test]
    fn tour_stops_are_read_and_bad_ones_skipped() {
        let stops = parse_tour("1,2,3;4,5,6| -7.5, 8,9 ;10,11,12|1,2;3,4,5|1,2,x;3,4,5|1,2,3|1,2,3;1,2,3|1,2,NaN;0,0,0|1,2,3,4;5,6,7|");
        assert_eq!(stops, [(Vec3::new(1.0, 2.0, 3.0), Vec3::new(4.0, 5.0, 6.0)), (Vec3::new(-7.5, 8.0, 9.0), Vec3::new(10.0, 11.0, 12.0))]);
        assert!(parse_tour("").is_empty() && parse_tour("basura").is_empty());
        assert_eq!([None, Some("30"), Some(" 4.5 "), Some("0"), Some("-3"), Some("inf"), Some("x")].map(parse_secs), [12.0, 30.0, 4.5, 12.0, 12.0, 12.0, 12.0]);
    }

    #[test]
    fn tour_goes_smoothly_from_stop_to_stop() {
        let stop = |x: f32| (Vec3::new(x, 2.0, 0.0), Vec3::new(x, 0.0, -10.0 - x));
        let tour = Tour { path: Route::Stops(vec![stop(0.0), stop(10.0), stop(40.0)]), secs: 12.0 };
        let near = |t: f32, x: f32| {
            let ((eye, look), (eye2, look2)) = (tour.at(t), stop(x));
            assert!(eye.distance(eye2) < 1e-3 && look.distance(look2) < 1e-3, "{t}: {eye} {look}");
        };
        // Empieza y acaba en las de los extremos, también fuera de tiempo, y pasa por la de en medio.
        [(-1.0, 0.0), (0.0, 0.0), (3.0, 5.0), (6.0, 10.0), (9.0, 25.0), (12.0, 40.0), (99.0, 40.0)].iter().for_each(|&(t, x)| near(t, x));
        // Arranca y frena: a un cuarto de tramo lleva 5/32 y no 1/4.
        near(1.5, 10.0 * 5.0 / 32.0);
        let one = Tour { path: Route::Stops(vec![stop(3.0)]), secs: 12.0 };
        assert!([0.0, 5.0, 12.0].iter().all(|t| one.at(*t) == stop(3.0)));
    }

    #[test]
    fn without_stops_the_tour_circles_the_start() {
        let at = crate::city::current().file.start.at;
        let tour = Tour { path: Tour::around(at), secs: 12.0 };
        let mut last = tour.at(0.0).0;
        assert!(last.distance(tour.at(12.0).0) < 1e-2, "la vuelta se cierra");
        for i in 0..=240 {
            let (eye, look) = tour.at(i as f32 * 0.05);
            assert!((eye.xz().distance(Vec2::from(at)) - ORBIT_M.0).abs() < 1e-2 && look.xz() == Vec2::from(at));
            assert!(eye.y > crate::city::spot([eye.x, eye.z], 0.0).y + 10.0 && eye.y > look.y);
            assert!(eye.distance(last) < 1.0, "sin saltos");
            last = eye;
        }
    }

    #[test]
    fn loading_ends_when_everything_stays_put() {
        let mut s = Settling::default();
        let mut tick = |i: u32, ready: bool| s.tick(f64::from(i) * 0.05, 500.0 + f64::from(i) * 50.0, ready, 12.0);
        // Una calma corta no vale.
        assert!((0..10).all(|i| tick(i, true).is_none()));
        assert_eq!(tick(10, false), None);
        // La que vale se cuenta desde que empezó, y dura 30 fotogramas aunque ya haya pasado un segundo.
        assert!((11..41).all(|i| tick(i, true).is_none()));
        assert_eq!(tick(41, true), Some(500.0 + 11.0 * 50.0));
        // Si no se asienta nunca, hay un tope.
        let mut s = Settling::default();
        assert_eq!(s.tick(1.0, 900.0, false, 12.0), None);
        assert_eq!(s.tick(12.9, 12_800.0, false, 12.0), None);
        assert_eq!(s.tick(13.0, 12_900.0, false, 12.0), Some(12_900.0));
    }

    #[test]
    fn a_run_loads_warms_up_and_measures() {
        let mut time = Time::<Real>::default();
        let mut phase = Phase::default();
        let mut run = None;
        let mut frames = 0;
        // Siete fotogramas cargando, tres calentando y medio segundo medido a 50 FPS.
        while run.is_none() && frames < 1000 {
            time.advance_by(std::time::Duration::from_millis(20));
            run = phase.step((frames >= 7).then_some(140.0), 3, 0.5, &time, None);
            frames += 1;
        }
        let run = run.unwrap();
        assert_eq!((run.load_ms, run.warmup_frames, run.samples.len(), frames), (140.0, 3, 25, 7 + 1 + 3 + 25));
        assert!((run.duration_s - 0.5).abs() < 1e-6 && (run.samples.iter().sum::<f64>() - 500.0).abs() < 1e-6);
        assert!(run.passes.is_empty());
        assert!(phase.step(Some(1.0), 3, 0.5, &time, None).is_none(), "solo una vez");
    }

    #[test]
    fn gpu_passes_are_averaged_over_the_whole_run() {
        use bevy::diagnostic::{DiagnosticMeasurement, DiagnosticPath};
        let mut store = DiagnosticsStore::default();
        let add = |store: &mut DiagnosticsStore, name: &'static str, time: Instant, value: f64| {
            let path = DiagnosticPath::new(name);
            if store.get(&path).is_none() {
                store.add(Diagnostic::new(path.clone()));
            }
            store.get_mut(&path).unwrap().add_measurement(DiagnosticMeasurement { time, value });
        };
        let t0 = Instant::now();
        let at = |ms: u64| t0 + std::time::Duration::from_millis(ms);
        add(&mut store, "render/sombras/elapsed_gpu", at(0), 99.0);
        let mut passes = GpuPasses::from_now(Some(&store));
        for (frame, main) in [(1, 4.0), (2, 6.0)] {
            // Las sombras se dibujan dos veces por fotograma; lo de la CPU no cuenta.
            add(&mut store, "render/sombras/elapsed_gpu", at(frame), 1.0);
            add(&mut store, "render/sombras/elapsed_gpu", at(frame), 1.0);
            add(&mut store, "render/main_opaque_pass_3d/elapsed_gpu", at(frame), main);
            add(&mut store, "render/main_opaque_pass_3d/elapsed_cpu", at(frame), 50.0);
            passes.add(Some(&store));
            // Un fotograma sin datos nuevos no cambia nada.
            passes.add(Some(&store));
        }
        assert_eq!(passes.per_frame(), [("main_opaque_pass_3d".to_string(), 5.0), ("sombras".to_string(), 2.0)]);
        assert!(GpuPasses::from_now(None).per_frame().is_empty());
    }

    #[test]
    fn json_has_exactly_the_agreed_fields() {
        let run = Run { load_ms: 1420.50004, warmup_frames: 60, duration_s: 0.04, samples: vec![10.0, 30.0], passes: vec![("main_opaque_pass_3d".into(), 4.21)] };
        let stats = FrameStats::from_ms(&run.samples).unwrap();
        let gpu = GpuInfo { name: "Apple M5".into(), backend: "Metal".into(), device_type: "IntegratedGpu".into(), ..default() };
        let report = Report::new(&run, &stats, "tour".into(), "Ejemplo", "alta", [1920, 1080], gpu);
        let wanted = serde_json::json!({
            "schema_version": 1,
            "scenario": "tour",
            "city": "ejemplo",
            "quality": "alta",
            "resolution": [1920, 1080],
            "load_ms": 1420.5,
            "warmup_frames": 60,
            "duration_s": 0.04,
            "gpu": { "name": "Apple M5", "backend": "Metal", "device_type": "IntegratedGpu", "driver": "", "driver_info": "" },
            "system": { "os": std::env::consts::OS, "arch": std::env::consts::ARCH },
            "stats": {
                "frames": 2, "fps_mean": 50.0, "fps_1pct_low": 33.333, "fps_01pct_low": 33.333,
                "mean_ms": 20.0, "p50_ms": 10.0, "p95_ms": 30.0, "p99_ms": 30.0, "max_ms": 30.0,
                "over_16_7ms": 1, "over_33_3ms": 0, "passes_60fps": false
            },
            "gpu_passes_ms": [{ "name": "main_opaque_pass_3d", "ms": 4.21 }]
        });
        assert_eq!(serde_json::to_value(&report).unwrap(), wanted);
        // Y se escribe aunque falten carpetas.
        let dir = std::env::temp_dir().join(format!("oc_bench_{}", std::process::id()));
        let path = dir.join("a/b/informe.json");
        report.write(&path).unwrap();
        assert_eq!(serde_json::from_str::<serde_json::Value>(&std::fs::read_to_string(&path).unwrap()).unwrap(), wanted);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
