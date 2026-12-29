//! Modo de medición del criterio de rendimiento de la Fase 1 (documento 06 §5 y §6.1): entrar en
//! el edificio piloto sin pantalla de carga con p99 ≤ 16,7 ms y ningún fotograma > 33,3 ms.
//!
//! Activación: `OC_BENCH=1 cargo run --release -p city_app`. Resolución: `OC_BENCH_RES=1920x1080`
//! (criterio, por defecto) o `2560x1440` (informativa). Sin sincronía vertical, para medir el
//! coste real del fotograma.
//!
//! Recorrido (cámara libre, determinista en el tiempo): 2 s en la calle a 28 m de la fachada,
//! 5 s de transición hasta el vestíbulo por la puerta abierta y 3 s dentro. Se mide desde que las
//! 5 capas del piloto están cargadas y han pasado 60 fotogramas de calentamiento.

use crate::parcel::parcel_transform;
use crate::player::{CameraMode, MainCamera, ToggleDoor};
use bevy::prelude::*;
use city_stream::{LayerReady, LoadedParcels, ParcelCatalog, ParcelLayerRoot};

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

pub fn bench_enabled() -> bool {
    std::env::var("OC_BENCH").is_ok_and(|v| v == "1")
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
        Some(Self {
            frames: s.len(),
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

#[derive(Default)]
enum Phase {
    #[default]
    Loading,
    Warmup(u32),
    Measuring { start: f64, samples: Vec<f64> },
    Done,
}

pub struct BenchPlugin;

impl Plugin for BenchPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Last, drive_bench);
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
    adapter: Option<Res<bevy::render::renderer::RenderAdapterInfo>>,
    windows: Query<&Window>,
    mut exit: MessageWriter<AppExit>,
) {
    let Some((pid, entry)) = catalog.0.iter().next() else { return };
    let tf = parcel_transform(&entry.placement);
    let mut place = |t: f32| {
        let (p, look) = camera_at(t);
        if let Ok((mut c, mut ct)) = cam.single_mut() {
            *mode = CameraMode::Fly;
            *ct = Transform::from_translation(tf.transform_point(p)).looking_at(tf.transform_point(look), Vec3::Y);
            let (yaw, pitch, _) = ct.rotation.to_euler(EulerRot::YXZ);
            (c.yaw, c.pitch) = (yaw, pitch);
        }
    };
    match &mut *phase {
        Phase::Loading => {
            place(0.0);
            if ready.iter().filter(|r| r.parcel == *pid).count() == city_stream::ParcelLayer::ALL.len() {
                if let Some(p) = parcels.0.get(pid)
                    && !p.doors.get(&1).copied().unwrap_or(false)
                {
                    doors.write(ToggleDoor { parcel: *pid, uid: 1 });
                }
                *phase = Phase::Warmup(0);
            }
        }
        Phase::Warmup(n) => {
            place(0.0);
            *n += 1;
            if *n >= WARMUP_FRAMES {
                *phase = Phase::Measuring { start: time.elapsed_secs_f64(), samples: Vec::with_capacity(4096) };
            }
        }
        Phase::Measuring { start, samples } => {
            let t = (time.elapsed_secs_f64() - *start) as f32;
            samples.push(time.delta_secs_f64() * 1000.0);
            place(t);
            if t >= OUTSIDE_S + TRANSITION_S + INSIDE_S {
                let (w, h) = windows.single().map(|w| (w.physical_width(), w.physical_height())).unwrap_or((0, 0));
                let gpu = adapter.as_ref().map(|a| format!("{} ({:?})", a.name, a.backend)).unwrap_or_else(|| "desconocida".into());
                report(samples, w, h, &gpu);
                *phase = Phase::Done;
                exit.write(AppExit::Success);
            }
        }
        Phase::Done => {}
    }
}

fn report(samples: &[f64], w: u32, h: u32, gpu: &str) {
    let Some(s) = FrameStats::from_ms(samples) else { return };
    let ts = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let dir = std::path::PathBuf::from("bench");
    let _ = std::fs::create_dir_all(&dir);
    let base = dir.join(format!("f1_{w}x{h}_{ts}"));
    let csv: String = std::iter::once("frame,ms\n".to_string()).chain(samples.iter().enumerate().map(|(i, ms)| format!("{i},{ms:.4}\n"))).collect();
    let verdict = if s.passes() { "CUMPLE" } else { "NO CUMPLE" };
    let txt = format!(
        "Medición F1 (documento 06 §5): calle → interior del piloto\n\
         GPU: {gpu}\nResolución: {w} × {h}\nSistema: {} {}\n\
         Fotogramas: {}\nMedia: {:.2} ms\np50: {:.2} ms\np99: {:.2} ms (límite {P99_LIMIT_MS})\n\
         Máximo: {:.2} ms (límite {MAX_LIMIT_MS})\nFotogramas > {MAX_LIMIT_MS} ms: {}\nResultado: {verdict}\n",
        std::env::consts::OS,
        std::env::consts::ARCH,
        s.frames,
        s.mean_ms,
        s.p50_ms,
        s.p99_ms,
        s.max_ms,
        s.over_max
    );
    let _ = std::fs::write(base.with_extension("csv"), csv);
    let _ = std::fs::write(base.with_extension("txt"), &txt);
    println!("{txt}Archivos: {}.csv / .txt", base.display());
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
        if std::env::var("OC_PERF_GPU").is_ok_and(|v| v == "1") {
            app.add_plugins(bevy::render::diagnostic::RenderDiagnosticsPlugin).add_systems(Last, write_gpu_passes.after(drive_perf));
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
fn write_gpu_passes(time: Res<Time<Real>>, passes: Res<bevy::diagnostic::DiagnosticsStore>, mut last: Local<f64>) {
    let now = time.elapsed_secs_f64();
    if now - *last < 5.0 {
        return;
    }
    *last = now;
    let mut rows: Vec<(f64, String)> = passes
        .iter()
        .filter_map(|d| Some((d.average()?, d.path().as_str().strip_prefix("render/")?.strip_suffix("/elapsed_gpu")?.to_string())))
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
}
