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
    pub p99_ms: f64,
    pub max_ms: f64,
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
            p99_ms: rank(0.99),
            max_ms: *s.last().unwrap(),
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
    ready: Query<&ParcelLayerRoot, With<LayerReady>>,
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stats_nearest_rank() {
        let mut v: Vec<f64> = (1..=100).map(f64::from).collect();
        v.reverse();
        let s = FrameStats::from_ms(&v).unwrap();
        assert_eq!((s.p50_ms, s.p99_ms, s.max_ms, s.frames), (50.0, 99.0, 100.0, 100));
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
