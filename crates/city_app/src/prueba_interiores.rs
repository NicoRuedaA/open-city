//! `OC_PRUEBA=interiores`: entra andando, con las teclas de siempre, en las casas del decorado
//! (`rooms.toml`), sube al último piso, vuelve a bajar y sale. Al acabar llama a la policía desde el
//! piso de arriba de la última y comprueba que un agente sube; mientras, no deja que se dé al jugador
//! por escapado, que es lo que pasa a los pocos segundos de que nadie le vea. Prueba seis casas
//! repartidas (alrededor de un minuto y medio); `OC_PRUEBA_CASOS=0-21` prueba esas, y con `,sola` detrás
//! no llama a la policía. Deja `logs/interiores.txt` y fotos `logs/interiores-*.png`.

use crate::city;
use crate::driving::KnockedDown;
use crate::pedestrian::{Pedestrian, HALF_HEIGHT};
use crate::player::{CameraMode, MainCamera};
use crate::police::Police;
use crate::witness::Alert;
use bevy::prelude::*;
use city_physics::character::{PlayerCharacter, FLOAT_HEIGHT_M};
use city_proto::rooms::way;

pub fn activa() -> bool {
    static A: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *A.get_or_init(|| std::env::var("OC_PRUEBA").is_ok_and(|v| v == "interiores"))
}

/// Lo que se acelera el reloj mientras se anda: la física da los mismos pasos, solo que más seguidos.
const PRISA: f32 = 2.5;
/// Para ir y para volver, como mucho (s).
const LIMITE_S: f32 = 30.0;

#[derive(Resource, Default)]
pub struct Interiores {
    casas: Vec<usize>,
    n: usize,
    /// 0, colocarse; 1, a entrar y subir; 2, a bajar y salir; 3, la policía; 4, la foto.
    paso: usize,
    desde: f32,
    camino: Vec<Vec3>,
    foto: bool,
    /// Fotogramas con el jugador bien dentro y la cámara al otro lado de una pared, y de cuántos.
    fuera: (u32, u32),
    agente: (f32, f32),
    texto: String,
    fallos: u32,
}

impl Interiores {
    fn anota(&mut self, bien: bool, linea: &str) {
        self.fallos += u32::from(!bien);
        let linea = format!("{} {linea}", if bien { "OK   " } else { "FALLO" });
        info!("INTERIORES {linea}");
        self.texto += &linea;
        self.texto.push('\n');
        let _ = std::fs::create_dir_all("logs");
        let _ = std::fs::write("logs/interiores.txt", &self.texto);
    }

    fn sigue(&mut self, paso: usize, ahora: f32, camino: Vec<[f32; 3]>) {
        (self.paso, self.desde, self.foto) = (paso, ahora, false);
        self.camino = camino.into_iter().skip(1).map(Vec3::from).collect();
    }
}

fn foto(commands: &mut Commands, nombre: &str) {
    use bevy::render::view::screenshot::{save_to_disk, Screenshot};
    commands.spawn(Screenshot::primary_window()).observe(save_to_disk(format!("logs/interiores-{nombre}.png")));
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn probar(
    mut commands: Commands,
    (mut time, real): (ResMut<Time<Virtual>>, Res<Time<Real>>),
    mut c: ResMut<Interiores>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    (mut modo, mut salud, mut alert): (ResMut<CameraMode>, ResMut<crate::hud::PlayerHealth>, ResMut<Alert>),
    mut cam: Query<(&mut MainCamera, &GlobalTransform)>,
    mut yo: Query<&mut Transform, With<PlayerCharacter>>,
    agentes: Query<(&Transform, &Pedestrian), (With<Police>, Without<PlayerCharacter>, Without<KnockedDown>)>,
    mut escape: ResMut<crate::pursuit::Escape>,
    mut salir: MessageWriter<AppExit>,
) {
    *modo = CameraMode::ThirdPerson;
    *salud = default();
    if real.elapsed_secs() < 10.0 {
        return;
    }
    let rooms = &city::current().rooms;
    let c = &mut *c;
    let (Ok(mut yo), Ok((mut cam, ojo))) = (yo.single_mut(), cam.single_mut()) else { return };
    let casos = std::env::var("OC_PRUEBA_CASOS").unwrap_or_default();
    if c.casas.is_empty() {
        let tramo = casos.split(',').next().and_then(|t| t.split_once('-')).and_then(|(a, b)| Some((a.parse().ok()?, b.parse::<usize>().ok()?)));
        c.casas = match tramo {
            Some((a, b)) => (a..(b + 1).min(rooms.len())).collect(),
            None => (0..rooms.len()).step_by((rooms.len() / 6).max(1)).collect(),
        };
        if c.casas.is_empty() {
            c.anota(false, "en esta ciudad no hay casas en las que entrar");
            salir.write(AppExit::error());
            return;
        }
        c.texto.clear();
    }
    let ahora = time.elapsed_secs();
    keys.release(KeyCode::KeyW);
    let Some(room) = c.casas.get(c.n).map(|i| &rooms[*i]) else {
        let (mal, total) = c.fuera;
        c.anota(mal == 0 && total > 0, &format!("cámara: {mal} fotogramas de {total} con una pared entre ella y el jugador"));
        let fallos = c.fallos;
        c.anota(fallos == 0, &format!("{} casas, {fallos} fallos", c.casas.len()));
        salir.write(if fallos == 0 { AppExit::Success } else { AppExit::error() });
        // Que no se repita mientras se cierra.
        c.casas = vec![usize::MAX];
        c.n = 0;
        return;
    };
    let fuera = [room.door[0][0], room.floors[0], room.door[0][1]];
    let arriba = *room.tour().last().unwrap();
    let pie = yo.translation - Vec3::Y * FLOAT_HEIGHT_M;
    let ultima = c.n + 1 == c.casas.len();
    // Recién colocado, el jugador salta de una casa a otra y la cámara llega un fotograma después.
    if c.paso > 0 && ahora - c.desde > 0.5 && room.contains(pie.x, pie.z) {
        let ojo = ojo.translation();
        c.fuera.1 += 1;
        c.fuera.0 += u32::from(!city_proto::rooms::in_sight(std::slice::from_ref(room), ojo.to_array(), (pie + Vec3::Y * 1.5).to_array()));
    }
    match c.paso {
        0 => {
            time.set_relative_speed(PRISA);
            if c.desde == 0.0 || ahora < c.desde {
                yo.translation = city::spot(room.door[0], FLOAT_HEIGHT_M + 0.05);
                c.desde = if c.desde == 0.0 { ahora + 1.0 } else { c.desde };
                return;
            }
            c.sigue(1, ahora, way(rooms, fuera, arriba));
        }
        1 | 2 => {
            let meta = Vec3::from(if c.paso == 1 { arriba } else { fuera });
            while c.camino.first().is_some_and(|p| (*p - pie).with_y(0.0).length() < 0.22) {
                c.camino.remove(0);
            }
            if let Some(p) = c.camino.first() {
                let dir = (*p - pie).with_y(0.0);
                (cam.yaw, cam.pitch) = ((-dir.x).atan2(-dir.z), -0.15);
                keys.press(KeyCode::KeyW);
            }
            if c.n == 0 && c.paso == 1 && !c.foto && c.camino.len() == 2 && pie.y > room.floors[0] + 1.2 {
                c.foto = true;
                foto(&mut commands, "1-escalera");
            }
            let tarda = ahora - c.desde;
            if !c.camino.is_empty() && tarda < LIMITE_S {
                return;
            }
            // En la calle el suelo no está justo a la altura del de dentro.
            let bien = c.camino.is_empty() && (pie.y - meta.y).abs() < 0.35;
            let que = if c.paso == 1 { "entra y sube" } else { "baja y sale" };
            c.anota(bien, &format!("{}: {que} en {tarda:.0} s; queda en ({:.1}, {:.1}) a {:+.2} m de donde iba", room.name, pie.x, pie.z, pie.y - meta.y));
            if c.paso == 1 {
                if c.n == 0 {
                    foto(&mut commands, "2-piso");
                }
                if ultima && !casos.contains("sola") {
                    time.set_relative_speed(1.0);
                    for i in 0..3 {
                        alert.0.report(4_000_000 + i, pie.to_array());
                    }
                    c.agente = (f32::MAX, f32::MAX);
                    c.sigue(3, ahora, Vec::new());
                } else {
                    c.sigue(2, ahora, way(rooms, arriba, fuera));
                }
            } else {
                (c.n, c.desde) = (c.n + 1, 0.0);
                c.paso = 0;
            }
        }
        3 => {
            alert.0.sighting(pie.to_array());
            escape.held = true;
            for (t, _) in agentes.iter().filter(|(_, p)| p.placed) {
                let f = t.translation - Vec3::Y * HALF_HEIGHT * t.scale.y;
                let d = f.distance(pie);
                // Primero, que esté en el mismo piso; entre esos, el más cercano.
                let lejos = |(d, y): (f32, f32)| d + if y.abs() < 0.3 { 0.0 } else { 100.0 };
                if lejos((d, f.y - pie.y)) < lejos(c.agente) {
                    c.agente = (d, f.y - pie.y);
                }
            }
            let espera = ahora - c.desde;
            if (c.agente.0 < 2.0 && c.agente.1.abs() < 0.3) || espera > 60.0 {
                foto(&mut commands, "3-policia");
                let (d, y) = c.agente;
                c.anota(d < 2.0 && y.abs() < 0.3, &format!("policía: el agente más cercano llega a {d:.1} m, a {y:+.2} m de altura, en {espera:.0} s"));
                c.sigue(4, ahora, Vec::new());
            }
        }
        // Que dé tiempo a guardar la foto.
        _ if ahora - c.desde > 1.0 => c.n += 1,
        _ => {}
    }
}
