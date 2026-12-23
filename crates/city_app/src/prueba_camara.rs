//! `OC_PRUEBA=camara`: coloca al personaje en sitios estrechos, da una vuelta
//! completa con la cámara en cada uno y mide saltos, distancia mínima a la
//! cabeza y cuánto rato lo tapa algo. Deja `logs/camara.txt` y cuatro fotos
//! por sitio.

use crate::hud::PlayerHealth;
use crate::player::{CameraMode, MainCamera};
use avian3d::prelude::*;
use bevy::prelude::*;
use city_physics::character::{PlayerCharacter, FLOAT_HEIGHT_M};

const SITIOS: [(&str, f32, f32); 8] = [
    ("toldo-pabellon", 419.0, 151.1),
    ("entre-pabellones", 413.4, 140.0),
    ("muro-estacion", 359.6, 61.0),
    ("tienda", 380.0, 236.7),
    ("farola", 396.0, 186.0),
    ("reloj", 421.4, 166.2),
    ("muro-intermodal", 402.5, 115.0),
    ("esquina-intermodal", 416.4, 113.0),
];
const VUELTA_S: f32 = 5.0;

pub fn activa() -> bool {
    static A: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *A.get_or_init(|| std::env::var("OC_PRUEBA").is_ok_and(|v| v == "camara"))
}

#[derive(Resource)]
pub struct Camara {
    n: usize,
    t0: Option<f32>,
    fotos: usize,
    antes: Option<f32>,
    saltos: u32,
    peor: f32,
    cerca: f32,
    tapado: f32,
    /// Fotogramas con un objeto a menos de 12 cm: se vería por dentro.
    dentro: u32,
    texto: String,
}

impl Default for Camara {
    fn default() -> Self {
        // `OC_PRUEBA_CASOS=6` empieza por el séptimo sitio.
        let n = std::env::var("OC_PRUEBA_CASOS").ok().and_then(|v| v.parse().ok()).unwrap_or(0);
        Self { n, t0: None, fotos: 0, antes: None, saltos: 0, peor: 0.0, cerca: 0.0, tapado: 0.0, dentro: 0, texto: String::new() }
    }
}

/// Gira la cámara antes de que el juego la coloque.
pub fn girar(
    time: Res<Time>,
    real: Res<Time<Real>>,
    mut r: ResMut<Camara>,
    mut modo: ResMut<CameraMode>,
    mut vida: ResMut<PlayerHealth>,
    mut cam: Query<&mut MainCamera>,
    lamps: Query<(&Transform, &city_render::breakable::Breakable), Without<PlayerCharacter>>,
    mut yo: Query<(&mut Transform, &mut LinearVelocity), With<PlayerCharacter>>,
) {
    *vida = PlayerHealth::default();
    let Some(&(nombre, x, z)) = SITIOS.get(r.n) else { return };
    let (Ok(mut c), Ok((mut y, mut v))) = (cam.single_mut(), yo.single_mut()) else { return };
    *modo = CameraMode::ThirdPerson;
    let mut p = Vec3::new(x, FLOAT_HEIGHT_M + 0.05, z);
    if nombre == "farola" {
        // Al lado de la farola más cercana.
        if let Some(l) = lamps
            .iter()
            .filter(|l| l.1.kind == city_render::breakable::PropKind::Lamp)
            .map(|l| l.0.translation)
            .min_by(|a, b| a.distance(p).total_cmp(&b.distance(p)))
        {
            p = (l + Vec3::Z * 1.3).with_y(p.y);
        }
    }
    if y.translation.xz().distance(p.xz()) > 0.4 {
        y.translation = p;
        v.0 = Vec3::ZERO;
    }
    if real.elapsed_secs_f64() < 12.0 {
        return;
    }
    let ahora = time.elapsed_secs();
    let t0 = *r.t0.get_or_insert(ahora + 1.0);
    let dt = (ahora - t0).max(0.0);
    c.yaw = dt / VUELTA_S * std::f32::consts::TAU;
    c.pitch = if dt < VUELTA_S { -0.32 } else { 0.05 };
}

pub fn medir(
    mut commands: Commands,
    time: Res<Time>,
    mut r: ResMut<Camara>,
    cam: Query<&Transform, With<MainCamera>>,
    yo: Query<(Entity, &Transform), With<PlayerCharacter>>,
    objetos: Query<&city_render::breakable::Breakable>,
    espacio: SpatialQuery,
    estorbos: crate::camera::Obstacles,
    mut salir: MessageWriter<AppExit>,
) {
    use bevy::render::view::screenshot::{save_to_disk, Screenshot};
    let Some(&(nombre, ..)) = SITIOS.get(r.n) else {
        salir.write(AppExit::Success);
        return;
    };
    let (Some(t0), Ok(c), Ok((e, y))) = (r.t0, cam.single(), yo.single()) else { return };
    let dt = time.elapsed_secs() - t0;
    if dt < 0.0 {
        return;
    }
    let cabeza = y.translation + Vec3::Y * 0.6;
    let d = c.translation.distance(cabeza);
    if dt > VUELTA_S / 4.0 * (r.fotos as f32 + 0.5) && r.fotos < 4 {
        commands.spawn(Screenshot::primary_window()).observe(save_to_disk(format!("logs/camara-{nombre}-{}.png", r.fotos)));
        r.fotos += 1;
    }
    // El cambio de inclinación entre vueltas no cuenta.
    if (dt - VUELTA_S).abs() > 0.4
        && let Some(a) = r.antes
    {
        let vel = (d - a).abs() / time.delta_secs().max(1e-3);
        r.peor = r.peor.max((d - a).abs());
        r.saltos += ((d - a).abs() > 0.5 || vel > 60.0) as u32;
    } else {
        r.cerca = d;
    }
    r.antes = Some(d);
    r.cerca = r.cerca.min(d);
    let filtro = SpatialQueryFilter::from_excluded_entities([e]).with_mask(!city_physics::character::FOLIAGE);
    let pegado = espacio.shape_intersections(&Collider::sphere(0.12), c.translation, Quat::IDENTITY, &filtro).into_iter().any(|e| estorbos.blocks(e));
    r.dentro += pegado as u32;
    let ve = Dir3::new(cabeza - c.translation).ok().and_then(|dir| {
        espacio.cast_ray_predicate(c.translation, dir, d, true, &SpatialQueryFilter::from_excluded_entities([e]), &|e| {
            !objetos.get(e).is_ok_and(|b| crate::camera::thin(b.kind) || b.kind == city_render::breakable::PropKind::Hedge)
        })
    });
    if ve.is_some() {
        r.tapado += time.delta_secs();
    }
    if dt > VUELTA_S * 2.0 {
        let l = format!("{nombre}: {} saltos, mayor cambio en un fotograma {:.2} m, lo mas cerca {:.2} m, tapado {:.2} s, metida en algo {} fotogramas\n", r.saltos, r.peor, r.cerca, r.tapado, r.dentro);
        r.texto += &l;
        let _ = std::fs::create_dir_all("logs");
        let _ = std::fs::write("logs/camara.txt", &r.texto);
        let (n, texto) = (r.n + 1, std::mem::take(&mut r.texto));
        *r = Camara { n, texto, ..default() };
    }
}
