//! `OC_PRUEBA=muertes`: cómo cae quien recibe un tiro. Dispara a varios vecinos
//! de la plaza, por delante, por detrás y de lado, y a uno lo empuja una
//! explosión. Deja `logs/muertes-<caso>-<momento>.png`, una secuencia por caso.

use crate::driving::KnockedDown;
use crate::hud::PlayerHealth;
use crate::player::{CameraMode, MainCamera};
use crate::rocketbox::RocketboxPed;
use crate::weapon::BulletHit;
use avian3d::prelude::SpatialQuery;
use bevy::prelude::*;
use std::collections::HashSet;

/// Nombre y de dónde a dónde va la bala, visto por quien la recibe (+Z, su frente).
const CASOS: [(&str, Vec3); 7] = [
    ("frente", Vec3::NEG_Z),
    ("espalda", Vec3::Z),
    ("izquierda", Vec3::NEG_X),
    ("derecha", Vec3::X),
    ("frente2", Vec3::NEG_Z),
    ("espalda2", Vec3::Z),
    ("explosion", Vec3::new(0.0, 3.0, -5.0)),
];
/// Momentos de las fotos tras el tiro (s).
const FOTOS: [f32; 9] = [0.1, 0.25, 0.4, 0.55, 0.7, 0.85, 1.0, 1.3, 2.4];

pub fn activa() -> bool {
    static A: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *A.get_or_init(|| std::env::var("OC_PRUEBA").is_ok_and(|v| v == "muertes"))
}

#[derive(Resource, Default)]
pub struct Muertes {
    caso: usize,
    foto: usize,
    tiro: f32,
    quien: Option<(Entity, Vec3, Quat)>,
    usados: HashSet<Entity>,
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn probar(
    mut commands: Commands,
    (time, real): (Res<Time>, Res<Time<Real>>),
    mut r: ResMut<Muertes>,
    mut salud: ResMut<PlayerHealth>,
    mut modo: ResMut<CameraMode>,
    mut cam: Query<(&mut MainCamera, &mut Transform), (Without<RocketboxPed>, Without<KnockedDown>)>,
    plaza: Query<(Entity, &Transform, &Name), (With<RocketboxPed>, Without<KnockedDown>)>,
    espacio: SpatialQuery,
    cuerpos: Query<&Transform, (With<KnockedDown>, Without<MainCamera>)>,
    mut balas: MessageWriter<BulletHit>,
    mut salir: MessageWriter<AppExit>,
) {
    if real.elapsed_secs() < 10.0 {
        return;
    }
    let Ok((mut mc, mut ojo)) = cam.single_mut() else { return };
    let r = &mut *r;
    let ahora = time.elapsed_secs();
    salud.hp = 100.0;
    *modo = CameraMode::Fly;
    let Some(&(nombre, hacia)) = CASOS.get(r.caso) else {
        salir.write(AppExit::Success);
        return;
    };
    let Some((e, sitio, giro)) = r.quien else {
        // El más despejado: lejos de los demás.
        let solo = |t: &Transform, e: Entity| plaza.iter().filter(|o| o.0 != e).map(|o| o.1.translation.distance(t.translation)).fold(f32::MAX, f32::min);
        // Y con sitio para la cámara, a un lado y a otro.
        let visto = |t: &Transform| {
            [Vec3::X, Vec3::NEG_X, Vec3::Z, Vec3::NEG_Z].into_iter().all(|d| {
                let dir = Dir3::new(t.rotation * d).unwrap_or(Dir3::X);
                espacio.cast_ray(t.translation + Vec3::Y * 1.2, dir, 4.5, true, &default()).is_none()
            })
        };
        let libres = plaza.iter().filter(|p| !r.usados.contains(&p.0) && p.2.contains("Vecino") && visto(p.1));
        let Some((e, t, quien)) = libres.max_by(|a, b| solo(a.1, a.0).total_cmp(&solo(b.1, b.0))) else { return };
        info!("MUERTES: {nombre} {quien}");
        r.usados.insert(e);
        r.quien = Some((e, t.translation, t.rotation));
        r.tiro = ahora + 0.7;
        r.foto = 0;
        return;
    };
    // La cámara va con él, y luego con el cuerpo.
    let (sitio, giro) = match plaza.get(e) {
        Ok((_, t, _)) => (t.translation, t.rotation),
        Err(_) => (sitio, giro),
    };
    r.quien = Some((e, sitio, giro));
    let hacia = giro * hacia;
    let plano = hacia.with_y(0.0).normalize_or_zero();
    // De lado a la bala, para ver hacia dónde vuelca.
    let centro = cuerpos.get(e).map_or(sitio, |t| t.translation.with_y(sitio.y)) + Vec3::Y * 0.6;
    *ojo = Transform::from_translation(centro + plano.cross(Vec3::Y) * 3.4 - plano * 0.8 + Vec3::Y * 0.75).looking_at(centro, Vec3::Y);
    (mc.yaw, mc.pitch, _) = ojo.rotation.to_euler(EulerRot::YXZ);
    if ahora < r.tiro {
        return;
    }
    if r.foto == 0 {
        if nombre == "explosion" {
            commands.entity(e).insert(KnockedDown::thrown(&Transform::from_translation(sitio).with_rotation(giro), hacia, true));
        } else {
            balas.write(BulletHit { pos: sitio + Vec3::Y * 1.3, dir: plano, target: Some(e), damage: 100.0, zone: 1.0 });
        }
        r.tiro = ahora;
        r.foto = 1;
        return;
    }
    let Some(&cuando) = FOTOS.get(r.foto - 1) else {
        // La última foto tarda un poco en guardarse.
        if ahora - r.tiro > FOTOS[FOTOS.len() - 1] + 0.5 {
            (r.caso, r.quien) = (r.caso + 1, None);
        }
        return;
    };
    if ahora - r.tiro >= cuando {
        use bevy::render::view::screenshot::{save_to_disk, Screenshot};
        let _ = std::fs::create_dir_all("logs");
        commands.spawn(Screenshot::primary_window()).observe(save_to_disk(format!("logs/muertes-{nombre}-{}.png", r.foto)));
        r.foto += 1;
    }
}
