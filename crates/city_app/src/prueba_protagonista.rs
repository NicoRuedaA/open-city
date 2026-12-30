//! `OC_PRUEBA=protagonista`: fotos del personaje del jugador con cada arma,
//! parado, andando, corriendo y apuntando, de frente y de los dos lados. Deja
//! `logs/protagonista-*.png` y `logs/protagonista.jsonl`. Sirve para ver si un cuerpo nuevo atraviesa las
//! armas (`OC_PLAYER_IDENTITY` elige otro).

use crate::hud::PlayerHealth;
use crate::player::{CameraMode, MainCamera, PlayerVisualRoot};
use crate::weapon::{GripState, WeaponKind};
use bevy::prelude::*;
use city_physics::character::{MoveIntent, PlayerCharacter};

const CALLE: Vec3 = Vec3::new(401.0, 1.0, 193.2);
const ARMAS: [WeaponKind; 4] = [WeaponKind::Pistol, WeaponKind::Rifle, WeaponKind::Sniper, WeaponKind::Launcher];
/// Nombre, si se mueve, si corre y adónde apunta (rad).
const POSTURAS: [(&str, bool, bool, Option<f32>); 7] = [
    ("parado", false, false, None),
    ("anda", true, false, None),
    ("corre", true, true, None),
    ("apunta", false, false, Some(0.0)),
    ("apunta-abajo", false, false, Some(-0.6)),
    ("apunta-arriba", false, false, Some(0.6)),
    ("corre-apuntando", true, true, Some(0.0)),
];
/// Desde dónde mira la cámara: derecha, altura y delante (m).
const VISTAS: [(&str, Vec3); 3] = [("1", Vec3::new(0.7, 0.35, 1.7)), ("2", Vec3::new(1.9, 0.3, 0.2)), ("3", Vec3::new(-1.9, 0.3, 0.2))];
/// Lo que tarda en asentarse la postura y lo que dura cada vista (s).
const ESPERA_S: f32 = 0.9;
const VISTA_S: f32 = 0.2;
/// Fotos de cada vista cuando se piden posturas sueltas, y lo que las separa (s).
const TIRA: usize = 6;
const PASO_S: f32 = 0.1;

/// `OC_PRUEBA_CASOS=corre,anda`: solo esas posturas, y de cada vista una tira de
/// fotos seguidas, para juzgar el movimiento.
fn elegidas() -> Option<&'static str> {
    static E: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();
    E.get_or_init(|| std::env::var("OC_PRUEBA_CASOS").ok()).as_deref()
}

/// Cuántas fotos se hacen por vista y cuánto dura (s).
fn tira() -> (usize, f32) {
    if elegidas().is_some() { (TIRA, TIRA as f32 * PASO_S) } else { (1, VISTA_S) }
}

pub fn activa() -> bool {
    static A: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *A.get_or_init(|| std::env::var("OC_PRUEBA").is_ok_and(|v| v == "protagonista"))
}

#[derive(Resource, Default)]
pub struct Protagonista {
    caso: usize,
    desde: Option<f32>,
    fotos: usize,
    /// Dónde está cada hueso y cada arma, un renglón por momento.
    medidas: String,
    medido: f32,
}

/// Coloca al personaje después de leer el teclado.
pub fn posar(
    (time, real): (Res<Time>, Res<Time<Real>>),
    mut r: ResMut<Protagonista>,
    mut salud: ResMut<PlayerHealth>,
    mut modo: ResMut<CameraMode>,
    mut agarre: ResMut<GripState>,
    mut yo: Query<(&mut Transform, &mut MoveIntent), With<PlayerCharacter>>,
    mut cam: Query<&mut MainCamera>,
    mut salir: MessageWriter<AppExit>,
) {
    let (Ok((mut yo, mut intent)), Ok(mut cam)) = (yo.single_mut(), cam.single_mut()) else { return };
    *salud = PlayerHealth::default();
    *modo = CameraMode::ThirdPerson;
    if real.elapsed_secs() < 10.0 {
        return;
    }
    while elegidas().is_some_and(|e| r.caso < POSTURAS.len() * ARMAS.len() && !e.split(',').any(|e| e == POSTURAS[r.caso % POSTURAS.len()].0)) {
        r.caso += 1;
    }
    let Some(&(_, anda, corre, apunta)) = POSTURAS.get(r.caso % POSTURAS.len()).filter(|_| r.caso < POSTURAS.len() * ARMAS.len()) else {
        let _ = std::fs::write("logs/protagonista.jsonl", &r.medidas);
        salir.write(AppExit::Success);
        return;
    };
    let ahora = time.elapsed_secs();
    let empieza = r.desde.is_none();
    let pasa = ahora - *r.desde.get_or_insert(ahora);
    if empieza {
        yo.translation = CALLE;
        agarre.kind = ARMAS[r.caso / POSTURAS.len()];
    }
    agarre.demo = apunta.is_some();
    // Siempre hacia el oeste, también al apuntar.
    (cam.yaw, cam.pitch) = (std::f32::consts::FRAC_PI_2, apunta.unwrap_or(0.0));
    // Un paso basta para que el que está quieto mire al frente.
    let mueve = anda || pasa < 0.1;
    *intent = MoveIntent { direction: if mueve { Vec3::NEG_X } else { Vec3::ZERO }, run: corre, jump: false, crouch: false };
    if pasa > ESPERA_S + tira().1 * VISTAS.len() as f32 {
        (r.caso, r.desde, r.fotos) = (r.caso + 1, None, 0);
    }
}

/// Lleva la cámara a su sitio cuando el juego ya la ha colocado.
pub fn retratar(
    mut commands: Commands,
    time: Res<Time>,
    mut r: ResMut<Protagonista>,
    yo: Query<&Transform, (With<PlayerCharacter>, Without<MainCamera>)>,
    mut cam: Query<&mut Transform, With<MainCamera>>,
) {
    use bevy::render::view::screenshot::{save_to_disk, Screenshot};
    let (Some(desde), Ok(yo), Ok(mut cam)) = (r.desde, yo.single(), cam.single_mut()) else { return };
    let pasa = time.elapsed_secs() - desde - ESPERA_S;
    let (fotos, dura) = tira();
    let vista = ((pasa / dura).max(0.0) as usize).min(VISTAS.len() - 1);
    let (nombre, lugar) = VISTAS[vista];
    // Mira al oeste: su derecha es el norte.
    let ojo = yo.translation + Vec3::new(-lugar.z, lugar.y, -lugar.x);
    *cam = Transform::from_translation(ojo).looking_at(yo.translation + Vec3::Y * 0.1, Vec3::Y);
    let foto = r.fotos % fotos;
    if pasa > dura * (vista as f32 + (foto as f32 + 0.6) / fotos as f32) && r.fotos / fotos == vista {
        r.fotos += 1;
        let arma = ARMAS[r.caso / POSTURAS.len()].name();
        let postura = POSTURAS[r.caso % POSTURAS.len()].0;
        commands.spawn(Screenshot::primary_window()).observe(save_to_disk(format!("logs/protagonista-{arma}-{postura}-{nombre}{}.png", if fotos > 1 { format!("-{foto}") } else { String::new() })));
    }
}

/// Apunta la postura entera varias veces por caso, para que
/// `npcs/fabrica/choques.py` mida cuánto se meten las armas en el cuerpo.
pub fn anotar(
    time: Res<Time>,
    mut r: ResMut<Protagonista>,
    raiz: Query<(Entity, &GlobalTransform), With<PlayerVisualRoot>>,
    hijos: Query<&Children>,
    nombres: Query<(&Name, &GlobalTransform, &InheritedVisibility)>,
) {
    let (Some(desde), Ok((e, raiz))) = (r.desde, raiz.single()) else { return };
    let ahora = time.elapsed_secs();
    if ahora - desde < ESPERA_S || ahora - r.medido < 0.04 || r.caso >= POSTURAS.len() * ARMAS.len() {
        return;
    }
    r.medido = ahora;
    let vuelta = raiz.affine().inverse();
    let sitios: serde_json::Map<String, serde_json::Value> = hijos
        .iter_descendants(e)
        .filter_map(|e| nombres.get(e).ok())
        .filter(|(_, _, visible)| visible.get())
        .map(|(nombre, sitio, _)| (nombre.to_string(), Mat4::from(vuelta * sitio.affine()).to_cols_array().to_vec().into()))
        .collect();
    let caso = format!("{} {}", ARMAS[r.caso / POSTURAS.len()].name(), POSTURAS[r.caso % POSTURAS.len()].0);
    r.medidas += &format!("{}\n", serde_json::json!({ "caso": caso, "sitios": sitios }));
}
