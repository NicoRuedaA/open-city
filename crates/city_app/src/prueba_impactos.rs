//! `OC_PRUEBA=impactos`: qué marca deja una bala en cada superficie. Dispara
//! tres a cada una y deja `logs/impactos-<caso>-<momento>.png`: el golpe, la
//! marca de cerca y la marca a cuatro metros. Anota cuántas marcas quedan.
//! `OC_IMPACTOS=1/2` hace solo una de cada dos, para repartirla en varios juegos.

use crate::hud::PlayerHealth;
use crate::player::{CameraMode, MainCamera};
use crate::rocketbox::RocketboxPed;
use crate::traffic::AiCar;
use avian3d::prelude::*;
use bevy::prelude::*;
use city_render::breakable::{Breakable, PropKind};
use city_render::decal::VisibleMeshes;
use city_render::lawn::LawnGround;
use city_render::water::Pool;
use city_stream::StructCollider;

#[derive(Clone, Copy, PartialEq)]
enum Blanco {
    Objeto(PropKind),
    Edificio,
    Coche,
    Autobus,
    Calzada,
    Jardin,
    Agua,
}

const CASOS: [(&str, Blanco); 21] = [
    ("fachada", Blanco::Objeto(PropKind::Facade)),
    ("edificio", Blanco::Edificio),
    ("piedra", Blanco::Objeto(PropKind::Stone)),
    ("estatua", Blanco::Objeto(PropKind::Statue)),
    ("farola", Blanco::Objeto(PropKind::Lamp)),
    ("papelera", Blanco::Objeto(PropKind::Bin)),
    ("bolardo", Blanco::Objeto(PropKind::Bollard)),
    ("banco", Blanco::Objeto(PropKind::Bench)),
    ("arbol", Blanco::Objeto(PropKind::Tree)),
    ("seto", Blanco::Objeto(PropKind::Hedge)),
    ("jardinera", Blanco::Objeto(PropKind::Planter)),
    ("cristal", Blanco::Objeto(PropKind::Glass)),
    ("toldo", Blanco::Objeto(PropKind::Awning)),
    ("sombrilla", Blanco::Objeto(PropKind::Parasol)),
    ("marquesina", Blanco::Objeto(PropKind::Shelter)),
    ("silla", Blanco::Objeto(PropKind::Chair)),
    ("coche", Blanco::Coche),
    ("bus", Blanco::Autobus),
    ("calzada", Blanco::Calzada),
    ("jardin", Blanco::Jardin),
    ("agua", Blanco::Agua),
];

pub fn activa() -> bool {
    static A: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *A.get_or_init(|| std::env::var("OC_PRUEBA").is_ok_and(|v| v == "impactos"))
}

#[derive(Resource, Default)]
pub struct Impactos {
    caso: usize,
    paso: usize,
    desde: f32,
    tiro: Option<Tiro>,
    antes: usize,
}

#[derive(Clone, Copy)]
struct Tiro {
    boca: Vec3,
    /// Punto y normal, respecto al objeto si lo hay (los coches se mueven).
    punto: Vec3,
    normal: Vec3,
    objeto: Option<Entity>,
}

/// Reparte los disparos: al centro, a un lado y al otro (m).
const REPARTO: [Vec2; 3] = [Vec2::ZERO, Vec2::new(-0.2, -0.1), Vec2::new(0.19, 0.14)];

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn probar(
    mut commands: Commands,
    (time, real): (Res<Time>, Res<Time<Real>>),
    mut r: ResMut<Impactos>,
    mut salud: ResMut<PlayerHealth>,
    mut modo: ResMut<CameraMode>,
    mut cam: Query<(&mut MainCamera, &mut Transform)>,
    objetos: Query<(Entity, &Transform, &Breakable), Without<MainCamera>>,
    coches: Query<(Entity, &Transform, &AiCar), Without<MainCamera>>,
    muros: Query<(Entity, &ColliderAabb), With<StructCollider>>,
    sitios: Query<&Transform, (Without<MainCamera>, Without<RocketboxPed>)>,
    (cesped, agua): (Query<(), With<LawnGround>>, Query<(), With<Pool>>),
    visible: VisibleMeshes,
    espacio: SpatialQuery,
    marcas: Query<&Name>,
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
    let Some(&(nombre, blanco)) = CASOS.get(r.caso) else {
        salir.write(AppExit::Success);
        return;
    };
    // Reparto entre varios juegos: resto y divisor.
    let parte = std::env::var("OC_IMPACTOS").ok().and_then(|v| v.split_once('/').and_then(|(a, b)| Some((a.parse::<usize>().ok()?, b.parse::<usize>().ok()?))));
    if parte.is_some_and(|(a, b)| b > 0 && r.caso % b != a % b) {
        r.caso += 1;
        return;
    }
    let cuantas = || marcas.iter().filter(|n| n.as_str() == "agujero de bala").count();
    let Some(tiro) = r.tiro else {
        // Desde alguno de los lados, el primer choque tiene que ser el blanco.
        let de_lado = |e: Entity, centro: Vec3, lejos: f32| {
            (0..16).find_map(|i| {
                let d = Quat::from_rotation_y(i as f32 * std::f32::consts::TAU / 16.0) * Vec3::X;
                let boca = centro + d * lejos + Vec3::Y * 0.25;
                let dir = Dir3::new(centro - boca).ok()?;
                let h = espacio.cast_ray(boca, dir, lejos + 1.0, true, &default())?;
                (h.entity == e && h.distance > 1.6).then(|| {
                    let punto = boca + *dir * h.distance;
                    let t = sitios.get(e).copied().unwrap_or_default();
                    let dentro = |v: Vec3| t.rotation.inverse() * v;
                    Tiro { boca, punto: dentro(punto - t.translation), normal: dentro(h.normal), objeto: Some(e) }
                })
            })
        };
        let suelo = |p: Vec3| Some(Tiro { boca: p + Vec3::new(1.6, 2.2, 0.0), punto: p, normal: Vec3::Y, objeto: None });
        let rejilla = || (0..4000).map(|i| Vec3::new(300.0 + (i % 80) as f32 * 2.0, 0.0, 130.0 + (i / 80) as f32 * 3.0));
        let arriba = |p: Vec3| (p + Vec3::new(1.6, 2.2, 0.0), p - Vec3::new(0.32, 0.44, 0.0));
        let elegido = match blanco {
            Blanco::Objeto(k) => objetos.iter().filter(|o| o.2.kind == k).find_map(|(e, t, b)| {
                // A media altura de la caja más grande.
                let caja = b.boxes.iter().max_by(|a, b| a.size.element_product().total_cmp(&b.size.element_product()))?;
                let mut centro = t.transform_point(caja.center);
                if centro.y > 3.0 && k != PropKind::Awning {
                    centro.y = t.translation.y + 1.3;
                }
                (centro.y < 5.0).then(|| de_lado(e, centro, 3.5 + caja.size.xz().max_element() / 2.0))?
            }),
            Blanco::Edificio => muros.iter().find_map(|(e, b)| (b.min.y < 1.0 && b.max.y > 2.0).then(|| de_lado(e, b.center().with_y(1.5), 4.0 + b.size().xz().max_element() / 2.0))?),
            Blanco::Coche => coches.iter().filter(|c| c.2.stealable).find_map(|(e, t, _)| de_lado(e, t.translation, 5.0)),
            Blanco::Autobus => coches.iter().filter(|c| !c.2.stealable).find_map(|(e, t, _)| de_lado(e, t.translation, 5.0)),
            Blanco::Calzada => coches.iter().find_map(|(_, t, _)| suelo((t.translation - t.forward() * 5.0).with_y(0.02))),
            Blanco::Jardin => rejilla().find(|p| visible.between(arriba(*p).0, arriba(*p).1, |_| true).is_some_and(|c| cesped.contains(c.entity))).and_then(suelo),
            Blanco::Agua => rejilla().find_map(|p| {
                let c = visible.between(arriba(p).0, arriba(p).1, |_| true).filter(|c| agua.contains(c.entity))?;
                suelo(c.point)
            }),
        };
        let Some(t) = elegido else {
            if ahora - r.desde > 3.0 {
                warn!("IMPACTOS: {nombre}: no hay ninguno a tiro");
                (r.caso, r.desde) = (r.caso + 1, ahora);
            }
            return;
        };
        (r.tiro, r.desde, r.paso, r.antes) = (Some(t), ahora, 0, cuantas());
        return;
    };
    let base = tiro.objeto.and_then(|e| sitios.get(e).ok()).copied().unwrap_or_default().with_scale(Vec3::ONE);
    let (punto, normal) = (base.transform_point(tiro.punto), base.rotation * tiro.normal);
    let lado = normal.cross(if normal.y.abs() > 0.9 { Vec3::Z } else { Vec3::Y }).normalize_or(Vec3::X);
    // Las hojas no se dibujan pegadas a la cámara.
    let cerca = blanco != Blanco::Objeto(PropKind::Hedge);
    let lejos = if r.paso < 5 && cerca { 1.0 } else { 4.0 };
    *ojo = Transform::from_translation(punto + normal * lejos + lado * lejos * 0.35 + Vec3::Y * 0.12 * lejos).looking_at(punto, Vec3::Y);
    (mc.yaw, mc.pitch, _) = ojo.rotation.to_euler(EulerRot::YXZ);
    // Tiempo para que lleguen las texturas del sitio nuevo.
    let t = ahora - r.desde - 0.8;
    let mut foto = |i: usize| {
        use bevy::render::view::screenshot::{save_to_disk, Screenshot};
        let _ = std::fs::create_dir_all("logs");
        commands.spawn(Screenshot::primary_window()).observe(save_to_disk(format!("logs/impactos-{nombre}-{i}.png")));
    };
    match r.paso {
        // El tercer tiro rompe la luna.
        2 if blanco == Blanco::Objeto(PropKind::Glass) => r.paso = 3,
        i @ 0..=2 if t > i as f32 * 0.12 => {
            let boca = if tiro.objeto.is_some() { punto + normal * 2.5 } else { tiro.boca };
            let en = if normal.y > 0.9 { Vec3::new(REPARTO[i].x, 0.0, REPARTO[i].y) } else { lado * REPARTO[i].x + Vec3::Y * REPARTO[i].y };
            crate::weapon::spawn_test_bullet(&mut commands, boca, (punto + en * 0.8 - boca).normalize());
            r.paso += 1;
        }
        3 if t > 0.30 => {
            foto(1);
            r.paso += 1;
        }
        4 if t > 1.5 => {
            foto(2);
            info!("IMPACTOS: {nombre}: {} marcas de 3 balas", cuantas() - r.antes.min(cuantas()));
            r.paso += 1;
        }
        5 if t > 1.8 => {
            foto(3);
            r.paso += 1;
        }
        6 if t > 2.1 => (r.caso, r.tiro, r.desde) = (r.caso + 1, None, ahora),
        _ => {}
    }
}
