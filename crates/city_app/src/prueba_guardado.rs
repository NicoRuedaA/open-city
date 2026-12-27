//! `OC_PRUEBA=guardado`: comprueba en la partida real que los edificios rotos se guardan. Hacen
//! falta dos arranques seguidos, con la misma carpeta en `OC_SAVES`:
//!
//! - `OC_PRUEBA_CASOS=rompe` rompe dos edificios de la plaza y abre una puerta, guarda, rompe más,
//!   carga y compara: tiene que volver justo lo guardado.
//! - `OC_PRUEBA_CASOS=carga` arranca de cero, carga con la ciudad aún llegando y compara con lo
//!   guardado. Luego se aleja hasta que los edificios se retiran, vuelve a cargar y regresa.
//!
//! Compara piezas caídas y dañadas, puertas, mallas escondidas, choques apagados y escombros. Deja
//! `logs/guardado-<caso>.txt`, fotos, y lo guardado en `logs/guardado-estado.json`.

use crate::hud::PlayerHealth;
use crate::savegame::{LoadGameRequest, SaveGameRequest};
use crate::player::{CameraMode, MainCamera, ToggleDoor};
use crate::weapon::Explosion;
use avian3d::prelude::ColliderDisabled;
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use city_physics::character::PlayerCharacter;
use city_stream::{Debris, LoadedParcels, MeshLayer, ParcelCatalog, StructCollider, StructMesh};
use city_types::{NodeState, ParcelId};
use serde_json::{json, Value};
use std::collections::BTreeSet;

const ESTADO: &str = "logs/guardado-estado.json";
/// Los dos que se rompen antes de guardar y el que solo se rompe después.
const EDIFICIOS: [&str; 3] = ["d1_0_m05_14", "d1_0_m09_14", "d1_0_m05_06"];

pub fn activa() -> bool {
    static A: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *A.get_or_init(|| std::env::var("OC_PRUEBA").is_ok_and(|v| v == "guardado"))
}

fn caso() -> String {
    std::env::var("OC_PRUEBA_CASOS").unwrap_or("rompe".into())
}

#[derive(Resource, Default)]
pub struct Guardado {
    paso: usize,
    /// Segundos reales al empezar el paso.
    desde: f64,
    tiros: usize,
    texto: String,
    fallos: usize,
}

impl Guardado {
    fn anota(&mut self, linea: String) {
        info!("GUARDADO {linea}");
        self.texto += &linea;
        self.texto.push('\n');
        let _ = std::fs::create_dir_all("logs");
        let _ = std::fs::write(format!("logs/guardado-{}.txt", caso()), &self.texto);
    }
}

/// Lo que se ve y se toca de los edificios.
#[derive(SystemParam)]
pub struct Ciudad<'w, 's> {
    parcels: Res<'w, LoadedParcels>,
    catalog: Res<'w, ParcelCatalog>,
    mallas: Query<'w, 's, (&'static StructMesh, &'static Visibility)>,
    choques: Query<'w, 's, (&'static StructCollider, Has<ColliderDisabled>)>,
    escombros: Query<'w, 's, (&'static Debris, &'static Transform), (Without<MainCamera>, Without<PlayerCharacter>)>,
}

impl Ciudad<'_, '_> {
    fn id(&self, carpeta: &str) -> Option<ParcelId> {
        self.catalog.0.iter().find(|(_, e)| e.folder == carpeta).map(|(id, _)| *id)
    }

    /// Paños de la planta baja que miran a la plaza.
    fn blancos(&self, carpeta: &str) -> Vec<Vec3> {
        let Some(p) = self.id(carpeta).and_then(|id| self.parcels.0.get(&id)) else { return Vec::new() };
        let root = crate::parcel::parcel_transform(&p.placement);
        let mut v: Vec<Vec3> = p
            .graph
            .nodes()
            .iter()
            .filter(|n| !n.is_ground_anchor)
            .flat_map(|n| p.graph.boxes(n.id))
            .filter(|b| b[1] - b[4] / 2.0 < 0.5 && b[4] > 1.5)
            .map(|b| root.transform_point(Vec3::new(b[0], 1.8, b[2])))
            .collect();
        v.sort_by(|a, b| a.distance(PLAZA).total_cmp(&b.distance(PLAZA)));
        v
    }

    fn estado(&self) -> Value {
        let mut todo = serde_json::Map::new();
        for carpeta in EDIFICIOS {
            let Some((id, p)) = self.id(carpeta).and_then(|id| Some((id, self.parcels.0.get(&id)?))) else { continue };
            let caidas: BTreeSet<u32> = p.collapsed().iter().map(|n| n.0).collect();
            let danadas: Vec<Value> = p.graph.nodes().iter().filter(|n| n.state != NodeState::Collapsed && n.hp < n.max_hp).map(|n| json!([n.id.0, n.hp.round()])).collect();
            let puertas: Vec<u32> = p.doors.iter().filter(|d| *d.1).map(|d| *d.0).collect();
            let ocultas: BTreeSet<u32> = self.mallas.iter().filter(|(m, v)| m.parcel == id && m.layer == MeshLayer::ExteriorLod0 && **v == Visibility::Hidden).map(|(m, _)| m.node.0).collect();
            let apagados: BTreeSet<u32> = self.choques.iter().filter(|(c, off)| c.parcel == id && *off).map(|(c, _)| c.node.0).collect();
            let trozos: Vec<Vec3> = self.escombros.iter().filter(|(d, _)| d.parcel == id).map(|(_, t)| t.translation).collect();
            let medio = trozos.iter().sum::<Vec3>() / trozos.len().max(1) as f32;
            todo.insert(
                carpeta.into(),
                json!({ "caidas": caidas, "danadas": danadas, "puertas": puertas, "ocultas": ocultas, "sin_choque": apagados,
                        "escombros": trozos.len(), "centro": medio.to_array().map(|x| (x * 10.0).round() / 10.0) }),
            );
        }
        Value::Object(todo)
    }
}

const PLAZA: Vec3 = Vec3::new(388.0, 0.0, 190.0);

fn resumen(v: &Value) -> String {
    let n = |c: &Value, k: &str| c[k].as_array().map_or(0, Vec::len);
    v.as_object()
        .into_iter()
        .flatten()
        .map(|(k, c)| {
            format!(
                "\n    {k}: {} caidas, {} danadas, {} puertas abiertas, {} mallas ocultas, {} sin choque, {} escombros",
                n(c, "caidas"), n(c, "danadas"), n(c, "puertas"), n(c, "ocultas"), n(c, "sin_choque"), c["escombros"]
            )
        })
        .collect()
}

/// Diferencias entre lo guardado y lo que hay. Los escombros pueden acomodarse un poco.
///
/// `lleno`: la plaza está en el tope de trozos (`DebrisConfig::max_total`), que también cuenta los de
/// farolas y bancos. Entonces el juego retira los pequeños, y puede haber menos que al guardar.
fn diferencias(antes: &Value, ahora: &Value, lleno: bool) -> Vec<String> {
    let mut out = Vec::new();
    for carpeta in EDIFICIOS {
        let (a, b) = (&antes[carpeta], &ahora[carpeta]);
        for k in ["caidas", "danadas", "puertas", "ocultas", "sin_choque", "escombros"] {
            let retirados = lleno && k == "escombros" && a[k].as_u64().zip(b[k].as_u64()).is_some_and(|(a, b)| b < a && b * 10 >= a * 9);
            if a[k] != b[k] && !retirados {
                let n = |v: &Value| v.as_array().map_or(v.to_string(), |l| l.len().to_string());
                out.push(format!("{carpeta}: {k} era {} y ahora {}", n(&a[k]), n(&b[k])));
            }
        }
        let p = |v: &Value| Vec3::from_array(std::array::from_fn(|i| v["centro"][i].as_f64().unwrap_or(f64::NAN) as f32));
        if a["escombros"] != 0 && p(a).distance(p(b)) > 0.5 {
            out.push(format!("{carpeta}: los escombros se han movido {:.1} m", p(a).distance(p(b))));
        }
    }
    out
}

fn foto(commands: &mut Commands, nombre: &str) {
    use bevy::render::view::screenshot::{save_to_disk, Screenshot};
    let _ = std::fs::create_dir_all("logs");
    commands.spawn(Screenshot::primary_window()).observe(save_to_disk(format!("logs/guardado-{nombre}.png")));
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn probar(
    mut commands: Commands,
    real: Res<Time<Real>>,
    mut r: ResMut<Guardado>,
    cfg: Res<crate::config::DestructionConfig>,
    (mut vida, mut modo): (ResMut<PlayerHealth>, ResMut<CameraMode>),
    ciudad: Ciudad,
    mut cam: Query<(&mut MainCamera, &mut Transform), Without<PlayerCharacter>>,
    mut yo: Query<&mut Transform, With<PlayerCharacter>>,
    (mut explosiones, mut puertas): (MessageWriter<Explosion>, MessageWriter<ToggleDoor>),
    (mut guardar, mut cargar, mut salir): (MessageWriter<SaveGameRequest>, MessageWriter<LoadGameRequest>, MessageWriter<AppExit>),
) {
    let r = &mut *r;
    let ahora = real.elapsed_secs_f64();
    *vida = PlayerHealth::default();
    let rompe = caso() == "rompe";
    // De lejos, los edificios se retiran de la partida.
    let lejos = !rompe && (3..=4).contains(&r.paso);
    let (ojo, mira) = if lejos { (Vec3::new(388.0, 30.0, 900.0), Vec3::new(388.0, 0.0, 1000.0)) } else { (Vec3::new(372.0, 13.0, 192.0), Vec3::new(346.0, 5.0, 246.0)) };
    if let Ok((mut mc, mut t)) = cam.single_mut() {
        *modo = CameraMode::Fly;
        *t = Transform::from_translation(ojo).looking_at(mira, Vec3::Y);
        let (yaw, pitch, _) = t.rotation.to_euler(EulerRot::YXZ);
        (mc.yaw, mc.pitch) = (yaw, pitch);
    }
    if lejos && let Ok(mut t) = yo.single_mut() {
        t.translation = Vec3::new(388.0, 1.0, 900.0);
    }
    let pasa = ahora - r.desde;
    let sigue = |r: &mut Guardado| {
        (r.paso, r.desde, r.tiros) = (r.paso + 1, ahora, 0);
    };
    let explota = |w: &mut MessageWriter<Explosion>, pos: Vec3| {
        w.write(Explosion { pos, dir: Vec3::ZERO, radius_m: cfg.blast_radius_m, damage: cfg.blast_damage, force: cfg.blast_force });
    };
    let compara = |r: &mut Guardado, que: &str| {
        let antes: Value = std::fs::read_to_string(ESTADO).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or(Value::Null);
        let hay = ciudad.estado();
        let (total, tope) = (ciudad.escombros.iter().count(), cfg.debris.max_total);
        r.anota(format!("{que}: {total} trozos en toda la plaza, tope {tope}"));
        let mal = diferencias(&antes, &hay, total + 5 >= tope);
        r.anota(format!("{que}: {}{}", if mal.is_empty() { "OK, igual que lo guardado" } else { "FALLO" }, resumen(&hay)));
        r.fallos += mal.len();
        for l in mal {
            r.anota(format!("    {l}"));
        }
    };
    let acaba = |r: &mut Guardado, w: &mut MessageWriter<AppExit>| {
        let n = r.fallos;
        r.anota(if n == 0 { "RESULTADO: OK".into() } else { format!("RESULTADO: FALLO ({n} diferencias)") });
        w.write(AppExit::Success);
        r.paso = 99;
    };
    if rompe {
        match r.paso {
            0 if ahora > 14.0 => sigue(r),
            // Los tiros van más seguidos de lo que tarda en caer lo de encima.
            1 => {
                let tiro = r.tiros;
                if tiro < 12 && pasa > tiro as f64 * 0.35 {
                    let v = ciudad.blancos(EDIFICIOS[usize::from(tiro % 3 == 2)]);
                    if let Some(at) = v.get(tiro * 2 % v.len().max(1)) {
                        explota(&mut explosiones, *at + Vec3::Y * if tiro % 4 == 3 { 3.0 } else { 0.0 });
                    }
                    r.tiros += 1;
                } else if tiro == 12 {
                    r.tiros += 1;
                    if let Some(p) = ciudad.id(EDIFICIOS[2]).and_then(|id| ciudad.parcels.0.get(&id))
                        && let Some(uid) = p.doors.keys().next()
                    {
                        puertas.write(ToggleDoor { parcel: p.id, uid: *uid });
                    }
                } else if pasa > 20.0 {
                    sigue(r);
                }
            }
            2 => {
                let hay = ciudad.estado();
                let _ = std::fs::create_dir_all("logs");
                let _ = std::fs::write(ESTADO, hay.to_string());
                r.anota(format!("guardado:{}", resumen(&hay)));
                foto(&mut commands, "1-guardado");
                guardar.write(SaveGameRequest);
                sigue(r);
            }
            3 if pasa > 1.0 => {
                let tiro = r.tiros;
                if tiro < 8 && pasa > 1.0 + tiro as f64 * 0.5 {
                    let v = ciudad.blancos(EDIFICIOS[if tiro % 2 == 0 { 0 } else { 2 }]);
                    if let Some(at) = v.get((tiro * 3 + 1) % v.len().max(1)) {
                        explota(&mut explosiones, *at);
                    }
                    r.tiros += 1;
                } else if pasa > 9.0 {
                    r.anota(format!("roto despues:{}", resumen(&ciudad.estado())));
                    foto(&mut commands, "2-roto-despues");
                    sigue(r);
                }
            }
            4 if pasa > 0.7 => {
                cargar.write(LoadGameRequest);
                sigue(r);
            }
            // Recién cargado, antes de que el tope retire nada: tienen que estar todos.
            5 if r.tiros == 0 && pasa > 0.0 => {
                r.tiros = 1;
                let (antes, hay): (Value, Value) = (std::fs::read_to_string(ESTADO).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or(Value::Null), ciudad.estado());
                for c in EDIFICIOS {
                    let bien = antes[c]["escombros"] == hay[c]["escombros"];
                    r.fallos += usize::from(!bien);
                    r.anota(format!("recien cargado, {c}: {} trozos de {} ({})", hay[c]["escombros"], antes[c]["escombros"], if bien { "OK" } else { "FALLO" }));
                }
            }
            5 if pasa > 6.0 => {
                compara(r, "cargar sin salir");
                foto(&mut commands, "3-cargado");
                sigue(r);
            }
            6 if pasa > 1.5 => acaba(r, &mut salir),
            _ => {}
        }
        return;
    }
    match r.paso {
        // Cuanto antes: la ciudad está a medio llegar.
        0 if !ciudad.parcels.0.is_empty() => {
            r.anota(format!("se carga a los {ahora:.1} s, con {} edificios puestos", ciudad.parcels.0.len()));
            cargar.write(LoadGameRequest);
            sigue(r);
        }
        1 if pasa > 16.0 => {
            compara(r, "cargar nada mas arrancar");
            foto(&mut commands, "4-otro-arranque");
            sigue(r);
        }
        2 if pasa > 1.0 => sigue(r),
        3 if ciudad.id(EDIFICIOS[0]).is_some_and(|id| !ciudad.parcels.0.contains_key(&id)) && pasa > 4.0 => {
            r.anota(format!("lejos: quedan {} edificios puestos", ciudad.parcels.0.len()));
            cargar.write(LoadGameRequest);
            sigue(r);
        }
        4 if pasa > 1.0 => sigue(r),
        5 if pasa > 10.0 => {
            compara(r, "cargar de lejos y volver");
            foto(&mut commands, "5-vuelta");
            sigue(r);
        }
        6 if pasa > 1.5 => acaba(r, &mut salir),
        _ => {}
    }
    if r.paso != 99 && ahora > 90.0 {
        r.fallos += 1;
        r.anota(format!("se ha quedado en el paso {}", r.paso));
        acaba(r, &mut salir);
    }
}
