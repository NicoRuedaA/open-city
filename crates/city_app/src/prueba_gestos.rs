//! `OC_PRUEBA=gestos`: fotos de cerca de la gente en lo que no es pasear.
//! Andando, agachados y corriendo por una explosión, cayendo y tendidos, y la policía
//! apuntando y caída. Deja `logs/gestos-*.png` y dice cuánto pisa setos y
//! jardineras la gente que huye. `OC_PRUEBA_CASOS=Vecino_20,…`
//! elige a quién seguir por la plaza.

use crate::driving::KnockedDown;
use crate::hud::PlayerHealth;
use crate::pedestrian::{Panic, Pedestrian};
use crate::player::{CameraMode, MainCamera};
use crate::police::Police;
use crate::rocketbox::RocketboxPed;
use crate::weapon::Explosion;
use crate::witness::Alert;
use avian3d::prelude::{Collider, SpatialQuery};
use bevy::prelude::*;
use city_physics::character::PlayerCharacter;
use city_render::breakable::{Breakable, PropKind};

const CALLE: Vec3 = Vec3::new(409.0, 1.0, 193.0);
/// Lo que se está con cada persona de la plaza (s).
const TURNO_S: f32 = 8.2;

pub fn activa() -> bool {
    static A: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *A.get_or_init(|| std::env::var("OC_PRUEBA").is_ok_and(|v| v == "gestos"))
}

#[derive(Resource, Default)]
pub struct Gestos {
    turno: usize,
    t: f32,
    /// Siguiente paso dentro del turno.
    paso: usize,
    agentes: Vec<Entity>,
    quien: Option<Entity>,
    /// Cuándo vio venir al primer policía.
    visto: f32,
    /// Fotogramas de gente huyendo, y cuántos de ellos dentro de una planta.
    huyendo: u32,
    pisando: u32,
}

type Persona<'a> = (Entity, &'a Transform, &'a Name, Has<KnockedDown>);

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn probar(
    mut commands: Commands,
    (time, real): (Res<Time>, Res<Time<Real>>),
    mut r: ResMut<Gestos>,
    mut salud: ResMut<PlayerHealth>,
    mut modo: ResMut<CameraMode>,
    mut alert: ResMut<Alert>,
    mut yo: Query<&mut Transform, With<PlayerCharacter>>,
    mut cam: Query<(&mut MainCamera, &mut Transform), Without<PlayerCharacter>>,
    plaza: Query<Persona, (With<RocketboxPed>, Without<PlayerCharacter>, Without<MainCamera>)>,
    agentes: Query<(Entity, &Transform, &Pedestrian), (With<Police>, Without<PlayerCharacter>, Without<MainCamera>)>,
    huidos: Query<(&Transform, &Name, &Panic), (With<RocketboxPed>, Without<PlayerCharacter>, Without<MainCamera>)>,
    (espacio, plantas): (SpatialQuery, Query<&Breakable>),
    mut misiles: MessageWriter<Explosion>,
    mut salir: MessageWriter<AppExit>,
) {
    if real.elapsed_secs() < 10.0 {
        return;
    }
    let (Ok(mut yo), Ok((mut mc, mut ojo))) = (yo.single_mut(), cam.single_mut()) else { return };
    let r = &mut *r;
    let ahora = time.elapsed_secs();
    if r.t == 0.0 {
        r.t = ahora;
    }
    let pasa = ahora - r.t;
    salud.hp = 100.0;
    *modo = CameraMode::Fly;
    for (t, nombre, panico) in &huidos {
        if panico.crouching() {
            continue;
        }
        r.huyendo += 1;
        let mut dentro = None;
        espacio.shape_intersections_callback(&Collider::sphere(0.1), t.translation + Vec3::Y * 0.42, Quat::IDENTITY, &default(), |e| {
            dentro = plantas.get(e).ok().filter(|b| matches!(b.kind, PropKind::Hedge | PropKind::Planter)).map(|b| b.kind);
            dentro.is_none()
        });
        if let Some(kind) = dentro {
            if r.pisando.is_multiple_of(30) {
                info!("GESTOS: {nombre} pisa {kind:?} en {:.1}", t.translation);
            }
            r.pisando += 1;
        }
    }
    let mut mirar = |a: Vec3, desde: Vec3| {
        *ojo = Transform::from_translation(a + desde).looking_at(a, Vec3::Y);
        (mc.yaw, mc.pitch, _) = ojo.rotation.to_euler(EulerRot::YXZ);
    };
    let foto = |commands: &mut Commands, n: String| {
        use bevy::render::view::screenshot::{save_to_disk, Screenshot};
        let _ = std::fs::create_dir_all("logs");
        commands.spawn(Screenshot::primary_window()).observe(save_to_disk(format!("logs/gestos-{n}.png")));
    };
    let casos = std::env::var("OC_PRUEBA_CASOS").unwrap_or_else(|_| "Vecino_20,Vecino_22,Vecino_09,Vecino_01".into());
    let casos: Vec<&str> = casos.split(',').collect();
    if let Some(caso) = casos.get(r.turno) {
        // Un ruido sin daño: cerca se agachan, más lejos corren.
        let mut ruido = |pos: Vec3| {
            misiles.write(Explosion { pos, dir: Vec3::ZERO, radius_m: 0.1, damage: 0.0, force: 0.0 });
        };
        let Some((e, t, _, caido)) = plaza.iter().find(|p| r.quien.map_or(p.2.as_str().contains(caso), |e| e == p.0)) else {
            warn!("GESTOS: {caso} no está en la plaza");
            r.quien = None;
            (r.turno, r.t, r.paso) = (r.turno + 1, ahora, 0);
            return;
        };
        r.quien = Some(e);
        let al_lado = t.rotation * Vec3::new(2.0, 0.0, 1.2);
        if caido {
            mirar(t.translation + Vec3::Y * 0.3, Vec3::new(1.4, 1.9, 1.4));
        } else {
            mirar(t.translation + Vec3::Y * 0.95, al_lado + Vec3::Y * 0.4);
        }
        const PASOS: [(f32, &str); 10] = [
            (0.3, "0-anda"),
            (0.7, "0-anda-b"),
            (0.8, "ruido"),
            (1.9, "1-agachado"),
            (3.7, "2-corre"),
            (3.9, "3-corre"),
            (4.1, "4-corre"),
            (4.2, "empujón"),
            (4.55, "5-cae"),
            (7.4, "6-tendido"),
        ];
        let Some(&(cuando, nombre)) = PASOS.get(r.paso) else {
            if pasa > TURNO_S {
                r.quien = None;
                (r.turno, r.t, r.paso) = (r.turno + 1, ahora, 0);
            }
            return;
        };
        if pasa < cuando {
            return;
        }
        match nombre {
            "ruido" => ruido(t.translation + t.rotation * Vec3::Z * -8.0),
            "empujón" => {
                commands.entity(e).insert(KnockedDown::thrown(t, t.rotation * Vec3::new(0.5, 2.0, 3.0), true));
            }
            _ => foto(&mut commands, format!("{caso}-{nombre}")),
        }
        r.paso += 1;
        return;
    }
    // La policía: tres estrellas y a esperar a que rodeen al jugador.
    yo.translation = CALLE;
    if alert.0.level < 3 {
        alert.0.report(9_000_000 + (ahora * 10.0) as u64, CALLE.to_array());
    }
    alert.0.level = alert.0.level.min(3);
    if r.agentes.is_empty() {
        // Mientras llegan, el que viene corriendo más cerca.
        let vienen = agentes.iter().filter(|a| a.2.placed && a.2.moving() && a.1.translation.distance(CALLE) > 6.0);
        match vienen.min_by(|a, b| a.1.translation.distance(CALLE).total_cmp(&b.1.translation.distance(CALLE))) {
            Some((_, t, _)) => {
                mirar(t.translation, t.rotation * Vec3::new(2.2, 0.5, -0.8));
                if r.paso < 4 && ahora > r.visto + 2.0 + r.paso as f32 * 0.4 && r.quien.is_some() {
                    r.paso += 1;
                    foto(&mut commands, format!("policia-corre-{}", r.paso));
                } else if r.quien.is_none() {
                    // Primero baja del coche.
                    (r.quien, r.visto) = (Some(Entity::PLACEHOLDER), ahora);
                }
            }
            None => mirar(CALLE, Vec3::new(-5.0, 3.2, 4.0)),
        }
        let cerca: Vec<_> = agentes.iter().filter(|a| a.2.placed && a.1.translation.distance(CALLE) < 14.0).map(|a| a.0).collect();
        if cerca.len() >= 4 || pasa > 45.0 {
            info!("GESTOS: {} agentes; huyendo, dentro de plantas {} de {} fotogramas", cerca.len(), r.pisando, r.huyendo);
            if cerca.is_empty() {
                salir.write(AppExit::Success);
            }
            r.agentes = cerca;
            (r.t, r.paso) = (ahora, 0);
        }
        return;
    }
    // Un rato con cada agente: de frente, de lado y caído.
    let (quien, dentro) = ((pasa / 5.5) as usize, pasa % 5.5);
    let Some(Ok((e, t, _))) = r.agentes.get(quien).map(|&e| agentes.get(e)) else {
        if quien >= r.agentes.len() {
            salir.write(AppExit::Success);
        }
        return;
    };
    let vista = if dentro < 0.8 { Vec3::new(0.9, 0.6, 1.9) } else { Vec3::new(2.0, 0.6, 0.3) };
    // Caído gira con el cuerpo: la cámara, no.
    let desde = if dentro < 1.5 { t.rotation * vista } else { Vec3::new(1.8, 1.9, 1.2) };
    mirar(t.translation + Vec3::Y * if dentro < 1.5 { 0.3 } else { 0.0 }, desde);
    let paso = quien * 4 + r.paso % 4;
    let toca = [0.6, 1.4, 1.5, 5.2][paso % 4];
    if r.paso / 4 == quien && dentro >= toca {
        match r.paso % 4 {
            0 => foto(&mut commands, format!("policia{quien}-1-frente")),
            1 => foto(&mut commands, format!("policia{quien}-2-lado")),
            2 => {
                commands.entity(e).insert(KnockedDown::thrown(t, t.rotation * Vec3::new(0.5, 2.0, -3.0), false));
            }
            _ => foto(&mut commands, format!("policia{quien}-3-caido")),
        }
        r.paso += 1;
    }
}
