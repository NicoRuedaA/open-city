//! `OC_PRUEBA=bajas`: qué pasa con quien cae. Con dos estrellas hiere a un
//! agente de un tiro, mata a los demás y a un civil, se aleja mirándolos y mete
//! otra denuncia. Deja `logs/bajas.txt` con quién se levanta y qué patrullas
//! sacan agentes nuevos, y varias fotos.

use crate::driving::KnockedDown;
use crate::hud::PlayerHealth;
use crate::pedestrian::Pedestrian;
use crate::player::{CameraMode, MainCamera};
use crate::police::{Chase, Police};
use crate::rocketbox::RocketboxPed;
use crate::weapon::{BulletHit, Explosion};
use crate::witness::Alert;
use bevy::prelude::*;
use city_physics::character::PlayerCharacter;
use city_render::breakable::Vida;
use std::collections::HashSet;

const CALLE: Vec3 = Vec3::new(409.0, 1.0, 193.0);
/// A unos 80 m: más allá de donde se retiraban los cuerpos.
const LEJOS: Vec3 = Vec3::new(330.0, 1.0, 200.0);

pub fn activa() -> bool {
    static A: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *A.get_or_init(|| std::env::var("OC_PRUEBA").is_ok_and(|v| v == "bajas"))
}

#[derive(Resource, Default)]
pub struct Bajas {
    fase: u32,
    t: f32,
    muestra: f32,
    texto: String,
    herido: Option<Entity>,
    muertos: Vec<(Entity, Vec3)>,
    civil: Option<Entity>,
    /// Patrullas que se han quedado sin nadie y agentes ya vistos.
    patrullas: HashSet<Entity>,
    vistos: HashSet<Entity>,
    nuevos: usize,
    levantados: HashSet<Entity>,
}

impl Bajas {
    fn anota(&mut self, linea: String) {
        info!("BAJAS {linea}");
        self.texto += &linea;
        self.texto.push('\n');
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn probar(
    mut commands: Commands,
    (time, real): (Res<Time>, Res<Time<Real>>),
    mut r: ResMut<Bajas>,
    mut salud: ResMut<PlayerHealth>,
    mut modo: ResMut<CameraMode>,
    mut alert: ResMut<Alert>,
    chase: Res<Chase>,
    mut yo: Query<&mut Transform, With<PlayerCharacter>>,
    mut cam: Query<(&mut MainCamera, &mut Transform), Without<PlayerCharacter>>,
    agentes: Query<(Entity, &Transform, &Pedestrian, &Police, &Vida, Has<KnockedDown>), (Without<PlayerCharacter>, Without<MainCamera>)>,
    multitud: Query<(Entity, &Transform), (With<RocketboxPed>, Without<PlayerCharacter>, Without<MainCamera>)>,
    cuerpos: Query<(&Transform, &Vida, Has<KnockedDown>), (Or<(With<Pedestrian>, With<RocketboxPed>)>, Without<PlayerCharacter>, Without<MainCamera>)>,
    (mut balas, mut misiles): (MessageWriter<BulletHit>, MessageWriter<Explosion>),
    (patrullas, traffic): (Query<(&crate::police::PoliceCar, &Transform), (Without<PlayerCharacter>, Without<MainCamera>)>, Res<crate::traffic::Traffic>),
    cfg: Res<crate::config::DestructionConfig>,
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
    if r.fase < 3 || r.fase == 6 {
        yo.translation = CALLE;
    } else {
        yo.translation = LEJOS;
    }
    if alert.0.level < 2 {
        let donde = yo.translation.to_array();
        alert.0.report(9_000_000 + (ahora * 10.0) as u64, donde);
    }
    alert.0.level = alert.0.level.min(2);
    let mira = r.herido.filter(|_| r.fase == 1).and_then(|e| cuerpos.get(e).ok()).map(|c| c.0.translation).or(r.muertos.first().map(|m| m.1)).unwrap_or(CALLE);
    let desde = if r.fase == 1 { Vec3::new(-3.0, 2.4, 3.0) } else { Vec3::new(-5.0, 3.2, 4.0) };
    // Lejos, la cámara se queda donde el jugador y mira hacia los cuerpos.
    let desde = if (3..6).contains(&r.fase) { (LEJOS - mira) + Vec3::Y * 4.0 } else { desde };
    *ojo = Transform::from_translation(mira + desde).looking_at(mira, Vec3::Y);
    (mc.yaw, mc.pitch, _) = ojo.rotation.to_euler(EulerRot::YXZ);
    let foto = |commands: &mut Commands, n: String| {
        use bevy::render::view::screenshot::{save_to_disk, Screenshot};
        let _ = std::fs::create_dir_all("logs");
        commands.spawn(Screenshot::primary_window()).observe(save_to_disk(format!("logs/bajas-{n}.png")));
    };
    let mut tiro = |e: Entity, pos: Vec3| {
        balas.write(BulletHit { pos, dir: Vec3::X, target: Some(e), damage: 16.0, zone: 1.0 });
    };
    // Un agente nuevo de una patrulla cuya dotación había muerto.
    for (e, _, p, pol, ..) in agentes.iter().filter(|a| a.2.placed) {
        let _ = p;
        if r.vistos.insert(e) && pol.car.is_some_and(|c| r.patrullas.contains(&c)) {
            r.nuevos += 1;
            r.anota(format!("  a los {pasa:.0} s: sale un agente nuevo de una patrulla sin nadie vivo"));
        }
    }
    for (e, _) in r.muertos.clone() {
        if let Ok((t, v, false)) = cuerpos.get(e) && r.levantados.insert(e) {
            r.anota(format!("  a los {pasa:.0} s: SE LEVANTA un muerto en {:.0?}, vida {:.0}, a {:.0} m", t.translation, v.hp, t.translation.distance(yo.translation)));
        }
    }
    match r.fase {
        0 => {
            let cerca: Vec<_> = agentes.iter().filter(|a| a.2.placed && !a.5 && a.1.translation.distance(CALLE) < 40.0).collect();
            if cerca.len() < 4 && pasa < 60.0 {
                return;
            }
            r.anota(format!("agentes cerca: {}", cerca.len()));
            let Some(a) = cerca.first() else {
                salir.write(AppExit::Success);
                return;
            };
            tiro(a.0, a.1.translation);
            r.herido = Some(a.0);
            (r.fase, r.t) = (1, ahora);
        }
        // Un tiro de rifle en el cuerpo: qué hace.
        1 => {
            if ahora - r.muestra > 1.0 && pasa > 0.4 {
                r.muestra = ahora;
                if let Some((_, v, caido)) = r.herido.and_then(|e| cuerpos.get(e).ok()) {
                    let linea = format!("herido a los {pasa:.1} s: vida {:.0}, {}", v.hp, if caido { "TENDIDO" } else { "en pie" });
                    r.anota(linea);
                    foto(&mut commands, format!("1-herido-{pasa:.0}s"));
                }
            }
            if pasa > 6.0 {
                for (e, t, _, pol, ..) in agentes.iter().filter(|a| a.2.placed) {
                    for _ in 0..3 {
                        tiro(e, t.translation);
                    }
                    r.muertos.push((e, t.translation));
                    r.patrullas.extend(pol.car);
                }
                // A un civil, un misil a 6,3 m: el borde de la onda.
                if let Some((e, t)) = multitud.iter().filter(|c| c.1.translation.distance(CALLE) > 15.0).min_by(|a, b| a.1.translation.distance(CALLE).total_cmp(&b.1.translation.distance(CALLE))) {
                    misiles.write(Explosion { pos: t.translation + Vec3::new(6.3, 0.8, 0.0), dir: Vec3::ZERO, radius_m: cfg.blast_radius_m, damage: cfg.blast_damage, force: cfg.blast_force });
                    r.civil = Some(e);
                    r.muertos.push((e, t.translation));
                }
                r.anota(format!("mueren {} (con un civil), de {} patrullas", r.muertos.len(), r.patrullas.len()));
                (r.fase, r.t) = (2, ahora);
            }
        }
        // Muertos al lado: ¿siguen viendo al jugador?
        2 => {
            if pasa > 9.0 {
                let vivos = agentes.iter().filter(|a| a.4.hp > 0.0).count();
                if let Some((_, v, caido)) = r.civil.and_then(|e| cuerpos.get(e).ok()) {
                    let linea = format!("civil a 6,3 m del misil: vida {:.0}, {}", v.hp, if caido { "tendido" } else { "en pie" });
                    r.anota(linea);
                }
                r.anota(format!("9 s después: {vivos} agentes vivos, {} cuerpos contados como policía, me ven: {}", agentes.iter().count() - vivos, chase.seen));
                foto(&mut commands, "2-muertos".into());
                (r.fase, r.t) = (6, ahora);
            }
        }
        // Sin moverse de allí: el relevo llega de fuera, no de los coches vacíos.
        6 => {
            if ahora - r.muestra > 8.0 {
                r.muestra = ahora;
                let coches: Vec<_> = patrullas.iter().map(|(c, t)| (c.vehicle, c.state, c.crew, t.translation.xz().round().to_array(), traffic.0[c.sim].waiting_s(c.vehicle).round())).collect();
                r.anota(format!("  {pasa:.0} s, nivel {}, patrullas (id, estado, vivos, sitio, parada s): {coches:?}", alert.0.level));
            }
            let relevo = agentes.iter().filter(|a| a.2.placed && a.4.hp > 0.0).count();
            if relevo > 0 || pasa > 75.0 {
                r.anota(format!("relevo a los {:.0} s de las bajas: {relevo} agentes", pasa + 9.0));
                foto(&mut commands, "2b-relevo".into());
                (r.fase, r.t) = (3, ahora);
            }
        }
        // Lejos, mirándolos, con otra denuncia aquí.
        _ => {
            if r.fase == 3 && pasa > 1.5 {
                alert.0.report(9_500_000, LEJOS.to_array());
                r.fase = 4;
            }
            if r.fase == 4 && pasa > 3.0 {
                foto(&mut commands, "3-lejos".into());
                r.fase = 5;
            }
            if pasa > 45.0 {
                let quedan = r.muertos.iter().filter(|m| cuerpos.contains(m.0)).count();
                r.anota(format!("fin: se levantan {}, agentes nuevos de patrullas muertas {}, cuerpos que quedan {quedan}", r.levantados.len(), r.nuevos));
                let _ = std::fs::create_dir_all("logs");
                let _ = std::fs::write("logs/bajas.txt", &r.texto);
                salir.write(AppExit::Success);
            }
        }
    }
}
