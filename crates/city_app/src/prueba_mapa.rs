//! `OC_PRUEBA=mapa`: mide la ciudad desde arriba para dibujar el minimapa.
//! Va por cuadros de 64 m y deja `logs/mapa.bin` (alturas de lo que no se
//! mueve, un `f32` cada medio metro, filas de oeste a este y de norte a sur) y
//! `logs/mapa-<x>-<z>.png`. Con eso `tools/ui/mapa.py` pinta `ciudades/palma/mapa.png`.

use crate::hud::PlayerHealth;
use crate::player::{CameraMode, MainCamera};
use avian3d::prelude::*;
use bevy::prelude::*;
use city_physics::character::PlayerCharacter;

/// Esquina noroeste (m), tamaño en cuadros y muestras por metro.
const ORIGEN: (f32, f32) = (0.0, 0.0);
const CUADROS: (usize, usize) = (8, 5);
const LADO_M: f32 = 64.0;
const POR_METRO: usize = 2;
/// Desde dónde se mira hacia abajo, y nada que medir.
const TECHO_M: f32 = 90.0;
/// Lo que tarda en cargarse la ciudad en cada cuadro (s).
const ESPERA_S: f32 = 1.2;

pub fn activa() -> bool {
    static A: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *A.get_or_init(|| std::env::var("OC_PRUEBA").is_ok_and(|v| v == "mapa"))
}

#[derive(Resource, Default)]
pub struct Mapa {
    cuadro: usize,
    desde: Option<f32>,
    alturas: Vec<f32>,
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn probar(
    mut commands: Commands,
    real: Res<Time<Real>>,
    mut r: ResMut<Mapa>,
    mut salud: ResMut<PlayerHealth>,
    mut modo: ResMut<CameraMode>,
    mut cam: Query<(&mut MainCamera, &mut Transform), Without<PlayerCharacter>>,
    mut jugador: Query<&mut Transform, With<PlayerCharacter>>,
    espacio: SpatialQuery,
    fijos: Query<&RigidBody>,
    mut salir: MessageWriter<AppExit>,
) {
    let ahora = real.elapsed_secs();
    if ahora < 10.0 {
        return;
    }
    let Ok((mut mc, mut ojo)) = cam.single_mut() else { return };
    let r = &mut *r;
    salud.hp = 100.0;
    *modo = CameraMode::Fly;
    let lado = LADO_M as usize * POR_METRO;
    let ancho = CUADROS.0 * lado;
    r.alturas.resize(ancho * CUADROS.1 * lado, 0.0);
    if r.cuadro >= CUADROS.0 * CUADROS.1 {
        let datos: Vec<u8> = r.alturas.iter().flat_map(|h| h.to_le_bytes()).collect();
        match std::fs::write("logs/mapa.bin", datos) {
            Ok(()) => info!("MAPA: {ancho} x {} alturas en logs/mapa.bin", CUADROS.1 * lado),
            Err(e) => error!("MAPA: {e}"),
        }
        salir.write(AppExit::Success);
        return;
    }
    let (cx, cz) = (r.cuadro % CUADROS.0, r.cuadro / CUADROS.0);
    let esquina = Vec2::new(ORIGEN.0 + cx as f32 * LADO_M, ORIGEN.1 + cz as f32 * LADO_M);
    let centro = esquina + LADO_M / 2.0;
    // El jugador también viaja: la ciudad se carga a su alrededor.
    if let Ok(mut t) = jugador.single_mut() {
        t.translation = Vec3::new(centro.x, TECHO_M + 20.0, centro.y);
    }
    *ojo = Transform::from_xyz(centro.x, TECHO_M, centro.y).looking_to(Vec3::NEG_Y, Vec3::NEG_Z);
    (mc.yaw, mc.pitch) = (0.0, -std::f32::consts::FRAC_PI_2);
    let desde = *r.desde.get_or_insert(ahora);
    if ahora - desde < ESPERA_S {
        return;
    }
    // Los edificios cuelgan de otra entidad: sin cuerpo propio también valen.
    let quieto = |e: Entity| fijos.get(e).map_or(true, |b| *b == RigidBody::Static);
    let paso = 1.0 / POR_METRO as f32;
    for j in 0..lado {
        for i in 0..lado {
            let p = esquina + (Vec2::new(i as f32, j as f32) + 0.5) * paso;
            let desde = Vec3::new(p.x, TECHO_M, p.y);
            let golpe = espacio.cast_ray_predicate(desde, Dir3::NEG_Y, TECHO_M + 5.0, true, &default(), &quieto);
            r.alturas[(cz * lado + j) * ancho + cx * lado + i] = golpe.map_or(-9.0, |g| TECHO_M - g.distance);
        }
    }
    use bevy::render::view::screenshot::{save_to_disk, Screenshot};
    let _ = std::fs::create_dir_all("logs");
    commands.spawn(Screenshot::primary_window()).observe(save_to_disk(format!("logs/mapa-{cx}-{cz}.png")));
    (r.cuadro, r.desde) = (r.cuadro + 1, None);
}
