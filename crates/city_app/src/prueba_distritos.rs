//! `OC_PRUEBA=distritos`: cruza la ciudad de oeste a este a pie, a 100 km/h y con la cámara libre, y
//! vuelve de un salto al principio. Dice lo que tarda cada fotograma y la memoria, para ver si cargar
//! la ciudad por partes ([`city_stream::districts`]) da tirones o se deja algo sin quitar. Resultado
//! en el registro y en `logs/distritos.txt`. Una ciudad donde probarla:
//! `tools/ciudades/prueba_grande/genera.py`.

use crate::bench::FrameStats;
use crate::hud::PlayerHealth;
use crate::player::{CameraMode, MainCamera};
use avian3d::prelude::LinearVelocity;
use bevy::prelude::*;
use city_physics::character::PlayerCharacter;

/// Lo que se espera antes de empezar y tras cada salto (s): carga la gente y se asienta todo.
const ESPERA_S: f32 = 25.0;
/// Nombre, velocidad (m/s) y duración (s) de cada paseo. El último, a 40 m de altura.
const PASEOS: [(&str, f32, f32); 3] = [("a pie", 5.0, 60.0), ("a 100 km/h", 27.8, 45.0), ("cámara libre", 60.0, 30.0)];

pub fn activa() -> bool {
    static A: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *A.get_or_init(|| std::env::var("OC_PRUEBA").is_ok_and(|v| v == "distritos"))
}

#[derive(Resource, Default)]
pub struct Distritos {
    paseo: usize,
    desde: Option<f32>,
    salida: Option<Vec3>,
    andando: bool,
    muestras: Vec<f64>,
    informe: Vec<String>,
}

/// Memoria del proceso (MB).
fn memoria() -> u64 {
    let estado = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    estado.lines().find_map(|l| l.strip_prefix("VmRSS:")?.trim().split(' ').next()?.parse::<u64>().ok()).unwrap_or(0) / 1024
}

#[allow(clippy::too_many_arguments)]
pub fn probar(
    real: Res<Time<Real>>,
    mut r: ResMut<Distritos>,
    mut salud: ResMut<PlayerHealth>,
    mut modo: ResMut<CameraMode>,
    mut cam: Query<(&mut MainCamera, &mut Transform), Without<PlayerCharacter>>,
    mut jugador: Query<(&mut Transform, &mut LinearVelocity), With<PlayerCharacter>>,
    todo: Query<()>,
    (mallas, materiales, imagenes): (Res<Assets<Mesh>>, Res<Assets<StandardMaterial>>, Res<Assets<Image>>),
    mut salir: MessageWriter<AppExit>,
) {
    let ahora = real.elapsed_secs();
    let (Ok((mut mc, mut ojo)), Ok((mut yo, mut v))) = (cam.single_mut(), jugador.single_mut()) else { return };
    let r = &mut *r;
    if r.salida.is_none() {
        info!("DISTRITOS: primer fotograma");
    }
    let salida = *r.salida.get_or_insert(yo.translation);
    salud.hp = 100.0;
    let desde = *r.desde.get_or_insert(ahora);
    let t = ahora - desde;
    let mut di = |linea: String| {
        info!("DISTRITOS: {linea}");
        r.informe.push(linea);
    };
    if !r.andando {
        yo.translation = crate::city::on_ground(salida, 1.0);
        v.0 = Vec3::ZERO;
        if t < ESPERA_S {
            return;
        }
        di(format!("quieto: {} MB, {} entidades, {} mallas, {} materiales, {} imágenes", memoria(), todo.iter().len(), mallas.len(), materiales.len(), imagenes.len()));
        if r.paseo == PASEOS.len() {
            let _ = std::fs::create_dir_all("logs");
            let _ = std::fs::write("logs/distritos.txt", r.informe.join("\n") + "\n");
            salir.write(AppExit::Success);
            r.desde = Some(f32::MAX);
            return;
        }
        (r.andando, r.desde) = (true, Some(ahora));
        r.muestras.clear();
        return;
    }
    let ms = real.delta_secs_f64() * 1000.0;
    r.muestras.push(ms);
    #[cfg(feature = "perfil")]
    if let Some(t) = crate::perfil::fotograma(ms, 40.0) {
        info!("{t}");
    }
    let (nombre, prisa, dura) = PASEOS[r.paseo];
    // Se sale por el oeste y, al llegar al borde, se da la vuelta.
    let ciudad = crate::city::current();
    let (x0, x1) = ciudad.zones.iter().map(|z| z.rect()).fold((f32::MAX, f32::MIN), |(a, b), q| (a.min(q[0]), b.max(q[2])));
    let largo = (x1 - x0 - 40.0).max(1.0);
    let s = (salida.x - x0 - 20.0 + t * prisa).rem_euclid(2.0 * largo);
    let (x, rumbo) = if s < largo { (x0 + 20.0 + s, Vec3::X) } else { (x0 + 20.0 + 2.0 * largo - s, Vec3::NEG_X) };
    let sitio = crate::city::on_ground(Vec3::new(x, 0.0, salida.z), 1.0);
    if r.paseo + 1 == PASEOS.len() {
        *modo = CameraMode::Fly;
        *ojo = Transform::from_translation(sitio + Vec3::Y * 40.0).looking_to(rumbo - Vec3::Y * 0.35, Vec3::Y);
        (mc.yaw, mc.pitch) = ((-rumbo.x).atan2(-rumbo.z), -0.34);
    } else {
        yo.translation = sitio;
        v.0 = Vec3::ZERO;
        (mc.yaw, mc.pitch) = ((-rumbo.x).atan2(-rumbo.z), -0.1);
    }
    if t >= dura
        && let Some(f) = FrameStats::from_ms(&r.muestras)
    {
        let peores = {
            let mut m = r.muestras.clone();
            m.sort_by(|a, b| b.total_cmp(a));
            m.iter().take(5).map(|v| format!("{v:.1}")).collect::<Vec<_>>().join(" ")
        };
        let linea = format!("{nombre}: {:.0} m, {} fotogramas, medio {:.2} ms, p99 {:.2}, peor {:.2} ({peores}), más de 33 ms: {}, {} MB, {} entidades", prisa * dura, f.frames, f.mean_ms, f.p99_ms, f.max_ms, f.over_max, memoria(), todo.iter().len());
        info!("DISTRITOS: {linea}");
        r.informe.push(linea);
        *modo = CameraMode::ThirdPerson;
        (r.andando, r.desde, r.paseo) = (false, Some(ahora), r.paseo + 1);
    }
}
