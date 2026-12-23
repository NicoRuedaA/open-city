//! `OC_PRUEBA=flotan`: derriba uno tras otro los edificios de la plaza con
//! explosiones en la planta baja, espera a que se pose todo y cuenta lo que
//! queda en el aire: cascotes, muebles y lámparas sin nada debajo. Deja
//! `logs/flotan.txt` y dos fotos por edificio.
//! `OC_PRUEBA_CASOS=<carpeta,carpeta>` limita la lista.

use crate::hud::PlayerHealth;
use crate::player::{CameraMode, MainCamera};
use crate::weapon::Explosion;
use avian3d::prelude::*;
use bevy::prelude::*;
use city_physics::character::PlayerCharacter;
use city_render::breakable::Breakable;
use city_stream::{Debris, LoadedParcels};
use city_types::NodeState;

const EXPLOSIONES: usize = 16;
const CADA_S: f32 = 0.7;
const REPOSO_S: f32 = 15.0;
/// Hueco vacío bajo algo parado para darlo por flotando (m).
const HUECO_M: f32 = 1.0;

pub fn activa() -> bool {
    static A: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *A.get_or_init(|| std::env::var("OC_PRUEBA").is_ok_and(|v| v == "flotan"))
}

#[derive(Resource, Default)]
pub struct Flotan {
    casos: Option<Vec<String>>,
    n: usize,
    t0: Option<f32>,
    tiros: usize,
    fotos: usize,
    blancos: Vec<Vec3>,
    vista: Option<Transform>,
    texto: String,
    peor_ms: f32,
    pausa: f32,
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn probar(
    mut commands: Commands,
    time: Res<Time>,
    real: Res<Time<Real>>,
    mut r: ResMut<Flotan>,
    cfg: Res<crate::config::DestructionConfig>,
    mut vida: ResMut<PlayerHealth>,
    mut modo: ResMut<CameraMode>,
    mut cam: Query<(&mut MainCamera, &mut Transform), Without<PlayerCharacter>>,
    mut yo: Query<&mut Transform, With<PlayerCharacter>>,
    parcels: Res<LoadedParcels>,
    catalog: Res<city_stream::ParcelCatalog>,
    mut explosiones: MessageWriter<Explosion>,
    sueltos: Query<(Entity, &Transform, &ColliderAabb, Has<Debris>, Option<&Breakable>, Option<&LinearVelocity>, Option<&crate::furniture::Loose>, Option<&RigidBody>), (Or<(With<Debris>, With<Breakable>)>, Without<MainCamera>, Without<PlayerCharacter>)>,
    espacio: SpatialQuery,
    mut salir: MessageWriter<AppExit>,
) {
    use bevy::render::view::screenshot::{save_to_disk, Screenshot};
    *vida = PlayerHealth::default();
    let casos = r
        .casos
        .get_or_insert_with(|| match std::env::var("OC_PRUEBA_CASOS") {
            Ok(v) => v.split(',').map(str::to_string).collect(),
            Err(_) => {
                let mut v: Vec<String> = catalog.0.values().map(|e| e.folder.clone()).filter(|f| f.starts_with("d1_0")).collect();
                v.sort();
                v
            }
        })
        .clone();
    if let (Some(v), Ok((mut mc, mut t))) = (r.vista, cam.single_mut()) {
        *modo = CameraMode::Fly;
        *t = v;
        let (yaw, pitch, _) = t.rotation.to_euler(EulerRot::YXZ);
        (mc.yaw, mc.pitch) = (yaw, pitch);
    }
    if real.elapsed_secs_f64() < 12.0 {
        return;
    }
    let ahora = time.elapsed_secs();
    if ahora < r.pausa {
        return; // la última foto tarda un instante en guardarse
    }
    let Some(carpeta) = casos.get(r.n).cloned() else {
        salir.write(AppExit::Success);
        return;
    };
    let Some(id) = catalog.0.iter().find(|(_, e)| e.folder == carpeta).map(|(id, _)| *id) else {
        r.n += 1;
        return;
    };
    let Some(t0) = r.t0 else {
        // Primero acercarse, para que cargue.
        let Some(p) = parcels.0.get(&id) else {
            if let Some(e) = catalog.0.get(&id) {
                let c = crate::parcel::parcel_transform(&e.placement).translation;
                if let Ok(mut y) = yo.single_mut() {
                    y.translation = Vec3::new(c.x, 1.0, c.z).lerp(Vec3::new(388.0, 1.0, 190.0), 0.5);
                }
                r.vista = Some(Transform::from_xyz(c.x, 40.0, c.z + 1.0).looking_at(c, Vec3::Y));
            }
            return;
        };
        let root = crate::parcel::parcel_transform(&p.placement);
        // La cara que mira a la plaza.
        let bajos: Vec<Vec3> = p
            .graph
            .nodes()
            .iter()
            .filter(|n| !n.is_ground_anchor)
            .flat_map(|n| p.graph.boxes(n.id))
            .filter(|b| b[1] - b[4] / 2.0 < 0.5 && b[4] > 1.5)
            .map(|b| root.transform_point(Vec3::new(b[0], 1.8, b[2])))
            .collect();
        let c = bajos.iter().sum::<Vec3>() / bajos.len().max(1) as f32;
        let hacia = (Vec3::new(388.0, 0.0, 190.0) - c.with_y(0.0)).normalize_or(Vec3::Z);
        let lejos = bajos.iter().map(|b| (*b - c).dot(hacia)).fold(0.0, f32::max);
        let mut frente: Vec<Vec3> = bajos.into_iter().filter(|b| (*b - c).dot(hacia) > lejos - 7.0).collect();
        let lado = hacia.cross(Vec3::Y);
        frente.sort_by(|a, b| a.dot(lado).total_cmp(&b.dot(lado)));
        // Media fachada, para que el resto quede en pie y se vea qué cuelga.
        frente.truncate(frente.len().div_ceil(2).max(1));
        let medio = frente.iter().sum::<Vec3>() / frente.len() as f32;
        r.vista = Some(Transform::from_translation(medio + hacia * 30.0 + Vec3::Y * 9.0).looking_at(medio + Vec3::Y * 6.5, Vec3::Y));
        if let Ok(mut y) = yo.single_mut() {
            y.translation = (medio + hacia * 34.0).with_y(1.0);
        }
        r.blancos = frente;
        (r.t0, r.tiros, r.fotos, r.peor_ms) = (Some(ahora + 3.0), 0, 0, 0.0);
        return;
    };
    let dt = ahora - t0;
    if dt > 0.0 {
        r.peor_ms = r.peor_ms.max(real.delta_secs() * 1000.0);
    }
    if r.tiros < EXPLOSIONES && dt > r.tiros as f32 * CADA_S {
        let at = r.blancos[(r.tiros as f32 * 0.618).fract().mul_add(r.blancos.len() as f32, 0.0) as usize % r.blancos.len()];
        let alto = if r.tiros % 4 == 3 { 3.4 } else { 0.0 };
        explosiones.write(Explosion { pos: at + Vec3::Y * alto, dir: Vec3::ZERO, radius_m: cfg.blast_radius_m, damage: cfg.blast_damage, force: cfg.blast_force });
        r.tiros += 1;
    }
    let fin = EXPLOSIONES as f32 * CADA_S;
    let foto = |c: &mut Commands, s: &str| {
        c.spawn(Screenshot::primary_window()).observe(save_to_disk(format!("logs/flotan-{carpeta}-{s}.png")));
    };
    if r.fotos == 0 && dt > fin + 1.0 {
        r.fotos = 1;
        foto(&mut commands, "cae");
    }
    if dt > fin + REPOSO_S {
        foto(&mut commands, "fin");
        let (mut cascotes, mut muebles) = (Vec::new(), Vec::new());
        for (e, t, caja, cascote, mueble, v, suelto, cuerpo) in &sueltos {
            if v.is_some_and(|v| v.length() > 0.3) || mueble.is_some_and(|m| m.kind != city_render::breakable::PropKind::Furniture) {
                continue;
            }
            if r.blancos.iter().all(|b| b.xz().distance(t.translation.xz()) > 25.0) {
                continue;
            }
            // Nada en ninguno de estos puntos de su planta: flota.
            let (lo, hi) = (caja.min, caja.max);
            let hueco = [(0.5, 0.5), (0.2, 0.2), (0.8, 0.2), (0.2, 0.8), (0.8, 0.8)]
                .into_iter()
                .map(|(a, b)| Vec3::new(lo.x + (hi.x - lo.x) * a, (lo.y + hi.y) / 2.0, lo.z + (hi.z - lo.z) * b))
                .map(|p| {
                    espacio
                        .cast_ray(p, Dir3::NEG_Y, 100.0, true, &SpatialQueryFilter::from_excluded_entities([e]))
                        .map_or(100.0, |h| h.distance - (p.y - lo.y))
                })
                .fold(f32::MAX, f32::min);
            if hueco > HUECO_M {
                let l = format!("({:.1} {:.1} {:.1}) hueco {hueco:.1} m tam {:.1} {suelto:?} {cuerpo:?}", t.translation.x, t.translation.y, t.translation.z, hi - lo);
                if cascote { cascotes.push(l) } else { muebles.push(l) }
            }
        }
        let (pie, total) = parcels.0.get(&id).map_or((0, 0), |p| {
            (p.graph.nodes().iter().filter(|n| n.state != NodeState::Collapsed).count(), p.graph.nodes().len())
        });
        let peor = r.peor_ms;
        r.texto += &format!("{carpeta}: quedan {pie} de {total} piezas; flotan {} cascotes y {} muebles; peor fotograma {peor:.0} ms\n", cascotes.len(), muebles.len());
        for l in cascotes.iter().take(6) {
            r.texto += &format!("    cascote {l}\n");
        }
        for l in muebles.iter().take(6) {
            r.texto += &format!("    mueble {l}\n");
        }
        let _ = std::fs::create_dir_all("logs");
        let _ = std::fs::write("logs/flotan.txt", &r.texto);
        r.n += 1;
        r.t0 = None;
        r.pausa = ahora + 1.0;
    }
}
