//! `OC_PRUEBA=coches`: pasa revista a los coches de `assets/coches`. Aparca cada uno en la calle, lo
//! fotografía, se sube con la tecla de siempre, lo conduce y se baja. Deja `logs/coche-<carpeta>-*.png` y
//! `logs/coches.txt`, con las vueltas que dan las ruedas y lo que falle.
//!
//! `OC_PRUEBA_CASOS=seat_ibiza,…` elige coches; si no, todos los que ha cargado el juego. De noche
//! (`OC_HORA=23`) solo hace fotos, de frente y por detrás.

use crate::player::{CameraMode, Driving, MainCamera};
use crate::traffic::{stock, AiCar, park_car, CarLook, CarLooks, Traffic};
use bevy::prelude::*;
use city_physics::character::PlayerCharacter;
use city_physics::vehicle::VehicleSpec;
use city_proto::cars::Drives;
use city_render::car::Wheel;

/// Cerca de aquí se busca el carril (la calle norte del barrio, en Palma).
const CALLE: [f32; 2] = [409.0, 193.0];

pub fn activa() -> bool {
    static A: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *A.get_or_init(|| std::env::var("OC_PRUEBA").is_ok_and(|v| v == "coches"))
}

/// Desde dónde se mira, en los ejes del coche (−Z es el morro), y a qué altura.
type Vista = (Vec3, Vec3);
const FRENTE: Vista = (Vec3::new(2.6, 0.7, -4.2), Vec3::new(0.0, -0.1, 0.0));
const LADO: Vista = (Vec3::new(5.2, 0.35, 0.0), Vec3::new(0.0, -0.1, 0.0));
const DETRAS: Vista = (Vec3::new(-2.6, 0.9, 4.2), Vec3::new(0.0, -0.1, 0.0));
const VOLANTE: Vista = (Vec3::new(-2.0, 0.75, -1.5), Vec3::new(-0.3, 0.25, 0.1));
const DELANTE: Vista = (Vec3::new(0.0, 0.5, -5.6), Vec3::new(0.0, -0.1, 0.0));

enum Paso {
    Foto(&'static str, Vista),
    /// Pulsa la tecla de subir o bajar.
    Tecla,
    /// Gas a fondo hasta el paso siguiente.
    Gas,
    Mira(Vista),
}

/// Segundos desde que aparece el coche, y qué toca.
const DIA: [(f32, Paso); 9] = [
    (1.2, Paso::Foto("1-frente", FRENTE)),
    (1.5, Paso::Foto("2-lado", LADO)),
    (1.8, Paso::Foto("3-detras", DETRAS)),
    (2.0, Paso::Tecla),
    (2.1, Paso::Mira(VOLANTE)),
    (3.0, Paso::Foto("4-conductor", VOLANTE)),
    (3.1, Paso::Gas),
    (5.1, Paso::Foto("5-en-marcha", LADO)),
    (5.4, Paso::Tecla),
];
const NOCHE: [(f32, Paso); 2] = [(1.4, Paso::Foto("6-noche-frente", DELANTE)), (1.8, Paso::Foto("7-noche-detras", DETRAS))];

#[derive(Resource, Default)]
pub struct Revista {
    casos: Option<Vec<String>>,
    turno: usize,
    desde: f32,
    paso: usize,
    coche: Option<Entity>,
    vista: Option<Vista>,
    /// Por cuánto se aleja la cámara.
    lejos: f32,
    foto: Option<String>,
    /// Ángulo girado por cada rueda (rad) y su última postura.
    ruedas: std::collections::HashMap<Entity, (f32, Quat)>,
    salida: Vec3,
    subido: bool,
    punta: f32,
    informe: String,
}

#[allow(clippy::too_many_arguments)]
pub fn probar(
    mut commands: Commands,
    (time, real): (Res<Time>, Res<Time<Real>>),
    mut r: ResMut<Revista>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut looks: ResMut<CarLooks>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut modo: ResMut<CameraMode>,
    mut salud: ResMut<crate::hud::PlayerHealth>,
    traffic: Res<Traffic>,
    driving: Res<Driving>,
    mut yo: Query<&mut Transform, With<PlayerCharacter>>,
    coches: Query<&Transform, (With<VehicleSpec>, Without<PlayerCharacter>)>,
    trafico: Query<Entity, With<AiCar>>,
    hijos: Query<&Children>,
    ruedas: Query<&Transform, (With<Wheel>, Without<PlayerCharacter>, Without<VehicleSpec>)>,
    mut salir: MessageWriter<AppExit>,
) {
    *modo = CameraMode::ThirdPerson;
    *salud = default();
    if real.elapsed_secs() < 10.0 {
        return;
    }
    let r = &mut *r;
    let casos = r.casos.get_or_insert_with(|| match std::env::var("OC_PRUEBA_CASOS") {
        Ok(v) => v.split(',').map(str::to_owned).collect(),
        Err(_) => looks.models().all().map(|c| c.name().to_owned()).collect(),
    });
    let Ok(mut yo) = yo.single_mut() else { return };
    // La calle, para ellos solos.
    trafico.iter().for_each(|e| commands.entity(e).despawn());
    let ahora = time.elapsed_secs();
    let Some(id) = casos.get(r.turno).cloned() else {
        if !r.informe.is_empty() {
            let _ = std::fs::create_dir_all("logs");
            let _ = std::fs::write("logs/coches.txt", &r.informe);
        }
        info!("COCHES: {} revisados\n{}", casos.len(), r.informe);
        salir.write(AppExit::Success);
        return;
    };
    let noche = std::env::var("OC_HORA").ok().and_then(|h| h.parse::<f32>().ok()).is_some_and(|h| !(7.0..20.0).contains(&h));
    let pasos: &[(f32, Paso)] = if noche { &NOCHE } else { &DIA };
    let Some(coche) = r.coche else {
        let Some(kind) = looks.models().named(&id) else {
            r.informe += &format!("{id}: MAL, el juego no lo ha cargado\n");
            r.turno += 1;
            return;
        };
        let sim = &traffic.0[crate::city::zone(Vec3::new(CALLE[0], 0.0, CALLE[1]))];
        let Some((lane, ..)) = sim.nearest_road_point(CALLE) else { return };
        let (p, d) = sim.graph.lane(lane).pose_at(8.0);
        let at = Vec3::new(p[0], 0.05, p[1]);
        let spec = stock(kind.0.file.drives);
        // Los camiones, de más lejos, y los patinetes, de más cerca.
        r.lejos = match (kind.0.file.drives, looks.models().size(&kind)) {
            (Drives::Camion, Some(s)) => s.z / 4.6,
            (Drives::Patinete, Some(s)) => (s.max_element() / 3.0).max(0.6),
            _ => 1.0,
        };
        let dir = Vec3::new(d[0], 0.0, d[1]);
        // El color 0 es el primero de la ficha: el suyo.
        r.coche = Some(park_car(&mut commands, &mut looks, &mut materials, spec, CarLook { color: 0, id: r.turno }, Some(&id), at, dir).0);
        yo.translation = at + Vec3::Y * 1.0 - dir.cross(Vec3::Y) * 1.7;
        (r.desde, r.paso, r.subido, r.punta, r.salida) = (ahora, 0, false, 0.0, at);
        r.vista = Some(FRENTE);
        r.ruedas.clear();
        return;
    };
    let pasa = ahora - r.desde;
    if let Ok(t) = coches.get(coche) {
        r.punta = r.punta.max(t.translation.distance(r.salida));
    }
    for e in hijos.iter_descendants(coche) {
        if let Ok(t) = ruedas.get(e) {
            let (giro, antes) = r.ruedas.entry(e).or_insert((0.0, t.rotation));
            *giro += antes.angle_between(t.rotation);
            *antes = t.rotation;
        }
    }
    r.subido |= driving.0 == Some(coche);
    let gas = matches!(r.paso.checked_sub(1).map(|i| &pasos[i].1), Some(Paso::Gas));
    if gas { keys.press(KeyCode::KeyW) } else { keys.release(KeyCode::KeyW) }
    if keys.pressed(KeyCode::KeyF) {
        keys.release(KeyCode::KeyF);
    }
    let Some((cuando, paso)) = pasos.get(r.paso) else {
        if pasa < pasos.last().unwrap().0 + 0.5 {
            return;
        }
        if !noche {
            // Las de cerca y las de media distancia van sueltas: cuenta la que menos gira.
            let vueltas = r.ruedas.values().map(|v| v.0 / std::f32::consts::TAU).fold(f32::MAX, f32::min);
            let mut mal = Vec::new();
            if !r.subido {
                mal.push("no se sube");
            }
            if driving.0.is_some() {
                mal.push("no se baja");
            }
            if r.punta < 3.0 {
                mal.push("no anda");
            }
            if !(0.5..1e6).contains(&vueltas) {
                mal.push("las ruedas no giran");
            }
            let queda = if mal.is_empty() { "bien".into() } else { format!("MAL, {}", mal.join(", ")) };
            r.informe += &format!("{id}: {queda}; {:.0} m, {vueltas:.1} vueltas de rueda\n", r.punta);
        }
        commands.entity(coche).despawn();
        (r.coche, r.turno) = (None, r.turno + 1);
        return;
    };
    if pasa < *cuando {
        // La cámara llega antes que la foto.
        if let Paso::Foto(_, vista) = paso {
            r.vista = Some(*vista);
        }
        return;
    }
    match paso {
        Paso::Foto(nombre, vista) => (r.vista, r.foto) = (Some(*vista), Some(format!("logs/coche-{id}-{nombre}.png"))),
        Paso::Tecla => keys.press(KeyCode::KeyF),
        Paso::Gas => {}
        Paso::Mira(vista) => r.vista = Some(*vista),
    }
    r.paso += 1;
}

/// Lleva la cámara a su sitio cuando el juego ya la ha colocado, y dispara.
pub fn retratar(mut commands: Commands, mut r: ResMut<Revista>, coches: Query<&Transform, (With<VehicleSpec>, Without<MainCamera>)>, mut cam: Query<&mut Transform, With<MainCamera>>) {
    use bevy::render::view::screenshot::{save_to_disk, Screenshot};
    let (Some((desde, a)), Some(Ok(coche)), Ok(mut cam)) = (r.vista, r.coche.map(|e| coches.get(e)), cam.single_mut()) else { return };
    *cam = Transform::from_translation(coche.transform_point(desde * r.lejos)).looking_at(coche.transform_point(a), Vec3::Y);
    if let Some(foto) = r.foto.take() {
        let _ = std::fs::create_dir_all("logs");
        commands.spawn(Screenshot::primary_window()).observe(save_to_disk(foto));
    }
}
