//! `OC_PRUEBA=cuestas`: en una ciudad con relieve, busca el tramo de calle más empinado, lo sube y
//! lo baja a pie y en coche con las teclas de siempre, y llama a la policía allí mismo. Mientras,
//! mide cuánto se separan del suelo el tráfico, la gente y los agentes, también en las rampas de un paso
//! inferior. Si hay un paso inferior, anda
//! por dentro y por encima. Dura de uno a dos minutos. Deja `logs/cuestas.txt` y fotos
//! `logs/cuestas-*.png`. `OC_PRUEBA_CASOS=x,z,x,z` prueba ese tramo de 20 m, del pie a la cima, en vez
//! de buscarlo: hay cuestas por las que no pasa el tráfico. Si ese tramo pasa de la cuesta máxima de una
//! calle ([`MAX_STREET_SLOPE`]) es una escalera: el coche no se prueba, y se dice.

use crate::city;
use crate::driving::KnockedDown;
use crate::pedestrian::{Pedestrian, HALF_HEIGHT};
use crate::player::{CameraMode, Driving, MainCamera};
use crate::police::{Police, PoliceCar, ON_FOOT_M};
use crate::rocketbox::RocketboxPed;
use crate::traffic::{park_car, AiCar, CarLook, CarLooks, Traffic};
use crate::witness::Alert;
use avian3d::prelude::{SpatialQuery, SpatialQueryFilter};
use bevy::prelude::*;
use city_physics::character::{PlayerCharacter, FLOAT_HEIGHT_M};
use city_physics::vehicle::VehicleSpec;
use city_physics::Hills;
use city_proto::relief::MAX_STREET_SLOPE;
use city_sim::traffic::LaneKind;

pub fn activa() -> bool {
    static A: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *A.get_or_init(|| std::env::var("OC_PRUEBA").is_ok_and(|v| v == "cuestas"))
}

/// Media longitud del tramo (m).
const HALF_M: f32 = 10.0;
/// A partir de aquí se cuenta como cuesta.
const SLOPE: f32 = 0.04;

/// Separación del suelo de una clase de cosas (m), en llano y en cuesta.
#[derive(Default, Clone, Copy)]
struct Medida {
    veces: u32,
    en_cuesta: u32,
    hundido: f32,
    en_alto: f32,
    /// Veces que estaba metido en una tapia, un tronco o un banco, y la última: ahí no se sabe el suelo.
    metido: u32,
    metido_en: (f32, f32),
    /// Dónde y en qué paso de la prueba se separó más.
    peor: (f32, f32, usize),
}

impl Medida {
    fn suma(&mut self, separa: f32, at: Vec3, paso: usize) {
        if separa.abs() > self.hundido.abs().max(self.en_alto) {
            self.peor = (at.x, at.z, paso);
        }
        self.veces += 1;
        let [e, s] = city::current().slope(at.x, at.z);
        self.en_cuesta += u32::from(e.hypot(s) > SLOPE);
        self.hundido = self.hundido.min(separa);
        self.en_alto = self.en_alto.max(separa);
    }
}

const CLASES: [&str; 6] = ["tráfico", "gente con encargo", "paseantes", "agentes a pie", "jugador", "coche conducido"];

#[derive(Resource, Default)]
pub struct Cuestas {
    /// Pie del tramo y dirección cuesta arriba.
    tramo: Option<(Vec3, Vec3)>,
    /// Las calzadas de los pasos inferiores: en sus rampas, el suelo son ellas.
    pasos: Vec<Entity>,
    /// Tramo pedido a mano por el que no cabe un coche.
    escalera: bool,
    paso: usize,
    desde: f32,
    hecho: u32,
    coche: Option<Entity>,
    partida: Vec3,
    mide_en: f32,
    medidas: [Medida; 6],
    policia_m: f32,
    /// Lo más cerca que llega un agente a pie (m).
    agente_m: f32,
    texto: String,
    fallos: u32,
}

impl Cuestas {
    fn anota(&mut self, bien: bool, linea: &str) {
        self.fallos += u32::from(!bien);
        let linea = format!("{} {linea}", if bien { "OK   " } else { "FALLO" });
        info!("CUESTAS {linea}");
        self.texto += &linea;
        self.texto.push('\n');
        let _ = std::fs::create_dir_all("logs");
        let _ = std::fs::write("logs/cuestas.txt", &self.texto);
    }

    /// Una sola vez por paso, al llegar a los `t` segundos.
    fn toca(&mut self, k: u32, pasa: f32, t: f32) -> bool {
        let ya = self.hecho & (1 << k) != 0;
        if !ya && pasa >= t {
            self.hecho |= 1 << k;
            return true;
        }
        false
    }

    fn sigue(&mut self, ahora: f32) {
        (self.paso, self.desde, self.hecho) = (self.paso + 1, ahora, 0);
    }
}

fn foto(commands: &mut Commands, nombre: &str) {
    use bevy::render::view::screenshot::{save_to_disk, Screenshot};
    let _ = std::fs::create_dir_all("logs");
    commands.spawn(Screenshot::primary_window()).observe(save_to_disk(format!("logs/cuestas-{nombre}.png")));
}

/// El tramo de calle que más sube: su pie, hacia dónde sube y cuánto (m).
fn peor_tramo(traffic: &Traffic) -> Option<(Vec3, Vec3, f32)> {
    let casos = std::env::var("OC_PRUEBA_CASOS").unwrap_or_default();
    if let [x0, z0, x1, z1] = casos.split(',').filter_map(|v| v.trim().parse().ok()).collect::<Vec<f32>>()[..] {
        let dir = Vec3::new(x1 - x0, 0.0, z1 - z0).normalize_or(Vec3::X);
        let low = city::on_ground(Vec3::new(x0, 0.0, z0), 0.0);
        return Some((low, dir, city::on_ground(low + dir * HALF_M * 2.0, 0.0).y - low.y));
    }
    let mut best: Option<(Vec3, Vec3, f32)> = None;
    for lane in traffic.0.iter().flat_map(|s| &s.graph.lanes).filter(|l| l.kind == LaneKind::Road && l.length > HALF_M * 2.0 + 2.0) {
        for i in 0..((lane.length - HALF_M * 2.0) / 2.0) as i32 {
            let ends = [i as f32 * 2.0 + 1.0, i as f32 * 2.0 + 1.0 + HALF_M * 2.0].map(|s| city::on_lane(lane, lane.pose_at(s).0));
            // Las rampas de un paso inferior cuentan; lo que va bajo techo tiene su propia prueba.
            if ends.iter().any(|p| city::is_below(*p)) {
                continue;
            }
            let (low, high) = if ends[0].y < ends[1].y { (ends[0], ends[1]) } else { (ends[1], ends[0]) };
            if best.is_none_or(|b| high.y - low.y > b.2) {
                best = Some((low, (high - low).with_y(0.0).normalize_or(Vec3::X), high.y - low.y));
            }
        }
    }
    best
}

/// Un carril bajo techo: el punto de en medio, a la altura de su suelo, y hacia dónde va.
fn bajo_techo(traffic: &Traffic) -> Option<(Vec3, Vec3)> {
    let lanes = traffic.0.iter().flat_map(|s| &s.graph.lanes);
    let (lane, [a, b]) = lanes.filter_map(|l| Some((l, l.roof.first().copied()?))).max_by(|p, q| (p.1[1] - p.1[0]).total_cmp(&(q.1[1] - q.1[0])))?;
    let (p, d) = lane.pose_at((a + b) / 2.0);
    Some((Vec3::new(p[0], city::current().ground_below(p[0], p[1]), p[1]), Vec3::new(d[0], 0.0, d[1])))
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn probar(
    mut commands: Commands,
    (time, real): (Res<Time>, Res<Time<Real>>),
    mut c: ResMut<Cuestas>,
    (mut keys, mut looks, mut materials): (ResMut<ButtonInput<KeyCode>>, ResMut<CarLooks>, ResMut<Assets<StandardMaterial>>),
    (mut modo, mut salud, mut alert): (ResMut<CameraMode>, ResMut<crate::hud::PlayerHealth>, ResMut<Alert>),
    (traffic, driving, spatial): (Res<Traffic>, Res<Driving>, SpatialQuery),
    mut cam: Query<&mut MainCamera>,
    (suelo, fijos): (Query<Entity, With<Hills>>, Query<(Entity, &Name), With<avian3d::prelude::RigidBody>>),
    mut yo: Query<&mut Transform, With<PlayerCharacter>>,
    trafico: Query<(Entity, &Transform, &AiCar), Without<PlayerCharacter>>,
    gente: Query<(&Transform, &Pedestrian, Has<Police>), (Without<PlayerCharacter>, Without<KnockedDown>)>,
    paseantes: Query<&Transform, (With<RocketboxPed>, Without<PlayerCharacter>, Without<KnockedDown>)>,
    coches: Query<(&Transform, &VehicleSpec), Without<PlayerCharacter>>,
    patrullas: Query<&Transform, (With<PoliceCar>, Without<PlayerCharacter>)>,
    mut salir: MessageWriter<AppExit>,
) {
    *modo = CameraMode::ThirdPerson;
    *salud = default();
    if real.elapsed_secs() < 10.0 {
        return;
    }
    let c = &mut *c;
    let ahora = time.elapsed_secs();
    let (Ok(mut yo), Ok(mut cam)) = (yo.single_mut(), cam.single_mut()) else { return };
    let Ok(suelo) = suelo.single() else {
        c.anota(false, "esta ciudad no tiene cuestas");
        salir.write(AppExit::error());
        return;
    };
    let Some((pie, sube)) = c.tramo else {
        let Some((pie, sube, alto)) = peor_tramo(&traffic) else { return };
        c.pasos = fijos.iter().filter(|(_, n)| n.as_str() == "paso inferior").map(|(e, _)| e).collect();
        c.anota(true, &format!("tramo más empinado: desde ({:.0}, {:.0}), sube {alto:.2} m en {:.0} m ({:.1} %)", pie.x, pie.z, HALF_M * 2.0, alto / HALF_M / 2.0 * 100.0));
        c.escalera = std::env::var_os("OC_PRUEBA_CASOS").is_some() && alto / HALF_M / 2.0 > MAX_STREET_SLOPE;
        (c.tramo, c.desde, c.policia_m, c.agente_m) = (Some((pie, sube)), ahora, f32::MAX, f32::MAX);
        return;
    };
    let cima = city::on_ground(pie + sube * HALF_M * 2.0, 0.0);

    // --- medir, contra el suelo que pisa la física
    if ahora >= c.mide_en {
        c.mide_en = ahora + 0.1;
        // En un municipio el suelo va por teselas, que se ponen y se quitan.
        let pasos: Vec<Entity> = c.pasos.iter().copied().chain(fijos.iter().filter(|(_, n)| n.as_str() == "ground").map(|(e, _)| e)).collect();
        // Un rayo a plomo sobre la raya entre dos cuadros del relieve no toca ninguno, y encima de un túnel da
        // en su techo. Van dos, a un pelo de cada lado, y vale el que menos se separa: solo uno cae en la raya.
        let hasta = |p: Vec3, y: f32| {
            let lado = Vec3::new(0.007, 0.0, 0.011);
            let baja = |from: Vec3| spatial.cast_ray_predicate(from + Vec3::Y * 1.5, Dir3::NEG_Y, 60.0, true, &SpatialQueryFilter::default(), &|e| e == suelo || pasos.contains(&e)).map(|h| h.distance);
            [baja(p + lado), baja(p - lado)].into_iter().flatten().min_by(|a, b| (a - 1.5 - y).abs().total_cmp(&(b - 1.5 - y).abs()))
        };
        let mut suma = |k: usize, p: Vec3, y: f32| {
            // Lo que va por el aire o dentro de una casa no cuenta.
            let Some(d) = hasta(p, y) else { return };
            if d == 0.0 {
                (c.medidas[k].metido, c.medidas[k].metido_en) = (c.medidas[k].metido + 1, (p.x, p.z));
            } else if let Some(d) = Some(d - 1.5 - y).filter(|d| d.abs() < 2.0) {
                c.medidas[k].suma(d, p, c.paso);
            }
        };
        trafico.iter().for_each(|(_, t, car)| suma(0, t.translation, car.y));
        for (t, _, agente) in gente.iter().filter(|(_, p, _)| p.placed) {
            suma(if agente { 3 } else { 1 }, t.translation, HALF_HEIGHT * t.scale.y);
        }
        paseantes.iter().for_each(|t| suma(2, t.translation, 0.0));
        if let Some((t, spec)) = driving.0.and_then(|e| coches.get(e).ok()) {
            suma(5, t.translation, spec.rest_y_m);
        } else if c.hecho > 1 && !matches!(c.paso, 2 | 3) {
            // Al subir y bajar del coche va por el aire: ahí no se mide.
            suma(4, yo.translation, FLOAT_HEIGHT_M);
        }
        for (t, ..) in gente.iter().filter(|(_, p, agente)| *agente && p.placed) {
            c.agente_m = c.agente_m.min(t.translation.distance(yo.translation));
        }
        for t in &patrullas {
            c.policia_m = c.policia_m.min(t.translation.distance(yo.translation));
        }
    }

    // Que nadie se cruce en el tramo mientras se prueba.
    if c.paso < 4 {
        for (e, t, _) in &trafico {
            if t.translation.distance(pie.lerp(cima, 0.5)) < 26.0 {
                commands.entity(e).despawn();
            }
        }
    }
    let techo = bajo_techo(&traffic);
    if let (5, Some((p, _))) = (c.paso, techo) {
        for (e, t, _) in &trafico {
            if t.translation.distance(p) < 45.0 {
                commands.entity(e).despawn();
            }
        }
    }
    for k in [KeyCode::KeyF, KeyCode::KeyW, KeyCode::ShiftLeft, KeyCode::Space] {
        keys.release(k);
    }
    let pasa = ahora - c.desde;
    let arriba = c.paso.is_multiple_of(2);
    let (at, dir) = if arriba { (pie, sube) } else { (cima, -sube) };
    let nombre = ["1-a-pie-subiendo", "2-a-pie-bajando", "3-coche-subiendo", "4-coche-bajando", "5-policia"];
    match c.paso {
        0 | 1 => {
            (cam.yaw, cam.pitch) = ((-dir.x).atan2(-dir.z), -0.12);
            if c.toca(0, pasa, 0.0) {
                yo.translation = at + Vec3::Y * (FLOAT_HEIGHT_M + 0.1);
                c.partida = at;
            }
            if (0.8..4.4).contains(&pasa) {
                c.hecho |= 2;
                keys.press(KeyCode::KeyW);
                keys.press(KeyCode::ShiftLeft);
            }
            if c.toca(2, pasa, 2.6) {
                foto(&mut commands, nombre[c.paso]);
            }
            if pasa > 5.2 {
                let (m, h) = ((yo.translation - at).dot(dir), yo.translation.y - FLOAT_HEIGHT_M - at.y);
                // Medio metro o, en una ciudad casi llana, la mitad de lo que sube el tramo.
                let notable = (cima.y - pie.y).min(1.0) / 2.0;
                c.anota(m > 12.0 && (h > notable) == arriba, &format!("a pie, cuesta {}: anda {m:.1} m y cambia de altura {h:+.2} m", if arriba { "arriba" } else { "abajo" }));
                c.sigue(ahora);
            }
        }
        2 | 3 if c.escalera => {
            if c.paso == 2 {
                c.anota(true, &format!("SIN PROBAR el coche: el tramo pasa del {:.0} %, la cuesta máxima de una calle", MAX_STREET_SLOPE * 100.0));
            }
            c.sigue(ahora);
        }
        2 | 3 => {
            if c.toca(0, pasa, 0.0) {
                let (e, _) = park_car(&mut commands, &mut looks, &mut materials, VehicleSpec::SEDAN, CarLook { color: 2, id: 3 }, None, at + Vec3::Y * 0.1, dir);
                (c.coche, c.partida) = (Some(e), at);
                yo.translation = city::on_ground(at - dir.cross(Vec3::Y) * 1.8, FLOAT_HEIGHT_M + 0.1);
                (cam.yaw, cam.pitch) = ((-dir.x).atan2(-dir.z), -0.12);
            }
            let coche = c.coche.and_then(|e| coches.get(e).ok()).map(|(t, _)| *t);
            if c.toca(2, pasa, 1.8) {
                // Aparcado en la cuesta, sin nadie: no rueda solo.
                let rueda = coche.map_or(9.9, |t| (t.translation - at).with_y(0.0).length());
                c.anota(rueda < 0.5, &format!("coche aparcado en cuesta: se mueve {rueda:.2} m en 1,8 s"));
                keys.press(KeyCode::KeyF);
            }
            if (4.2..6.4).contains(&pasa) {
                keys.press(KeyCode::KeyW);
            }
            if c.toca(3, pasa, 5.6) {
                foto(&mut commands, nombre[c.paso]);
            }
            if pasa > 6.4 {
                keys.press(KeyCode::Space);
            }
            if c.toca(4, pasa, 6.4) {
                let (m, h, morro) = coche.map_or((0.0, 0.0, 0.0), |t| ((t.translation - at).dot(dir), t.translation.y - city::ground(at), (t.rotation * Vec3::NEG_Z).y));
                let dentro = driving.0.is_some() && driving.0 == c.coche;
                // Un camino de tierra puede pasar de la cuesta máxima de una calle: se sube, pero más despacio.
                let least = if arriba && (cima.y - pie.y) / HALF_M / 2.0 > MAX_STREET_SLOPE { 4.0 } else { 8.0 };
                c.anota(dentro && m > least, &format!("en coche, cuesta {}: {m:.1} m, altura {h:+.2} m, morro {:+.1}°", if arriba { "arriba" } else { "abajo" }, morro.asin().to_degrees()));
            }
            if c.toca(5, pasa, 8.6) {
                keys.press(KeyCode::KeyF);
            }
            if pasa > 10.4 {
                if driving.0.is_some() {
                    c.anota(false, "no se baja del coche");
                }
                c.coche.take().into_iter().for_each(|e| commands.entity(e).despawn());
                c.sigue(ahora);
            }
        }
        4 => {
            if c.toca(0, pasa, 0.0) {
                let medio = city::on_ground(pie.lerp(cima, 0.5), 0.0);
                yo.translation = medio + Vec3::Y * (FLOAT_HEIGHT_M + 0.1);
                (cam.yaw, cam.pitch) = ((-sube.x).atan2(-sube.z), -0.10);
                for i in 0..3 {
                    alert.0.report(3_000_000 + i, medio.to_array());
                }
            }
            c.hecho |= 2;
            if c.toca(2, pasa, 14.0) {
                foto(&mut commands, nombre[4]);
            }
            // Hasta que un agente llega a su lado, o tres cuartos de minuto.
            if pasa > 45.0 || (pasa > 15.0 && c.agente_m < 6.0) {
                let (m, n, a, en) = (c.policia_m, c.medidas[3].veces, c.agente_m, c.medidas[3].en_cuesta);
                // Se bajan a 25 m, o donde acaba la calzada si está más lejos. En un atasco, antes, y siguen a pie.
                let calzada = traffic.0[city::net(yo.translation)].nearest_road_point([yo.translation.x, yo.translation.z]).map_or(0.0, |r| r.2);
                let hasta = 30.0f32.max(calzada + 12.0);
                c.anota(m < hasta || (m < ON_FOOT_M && a < 6.0), &format!("policía: la patrulla se acerca a {m:.0} m, y vale {hasta:.0}; {n} medidas de agentes a pie"));
                c.anota(a < 6.0, &format!("policía: el agente más cercano llega a {a:.1} m en {pasa:.0} s; {en} medidas suyas en cuesta"));
                c.sigue(ahora);
            }
        }
        5 => {
            let Some((p, d)) = techo else {
                c.sigue(ahora);
                return;
            };
            let aqui = city::current();
            let alto = |t: Vec3, suelo: f32| t.y - FLOAT_HEIGHT_M - suelo;
            if c.toca(0, pasa, 0.0) {
                yo.translation = p + Vec3::Y * (FLOAT_HEIGHT_M + 0.1);
                (cam.yaw, cam.pitch) = ((-d.x).atan2(-d.z), -0.10);
            }
            if c.toca(2, pasa, 1.8) {
                let h = alto(yo.translation, aqui.ground_below(yo.translation.x, yo.translation.z));
                c.anota(h.abs() < 0.25, &format!("parado dentro del túnel: a {h:+.2} m de su suelo"));
            }
            if (2.0..5.0).contains(&pasa) {
                keys.press(KeyCode::KeyW);
                keys.press(KeyCode::ShiftLeft);
            }
            if c.toca(3, pasa, 3.6) {
                foto(&mut commands, "6-tunel");
            }
            if c.toca(4, pasa, 5.6) {
                let (m, h) = ((yo.translation - p).dot(d), alto(yo.translation, aqui.ground_below(yo.translation.x, yo.translation.z)));
                c.anota(m > 8.0 && h.abs() < 0.25, &format!("a pie por el túnel: anda {m:.1} m y queda a {h:+.2} m de su suelo"));
                let top = city::on_ground(yo.translation, 0.0);
                yo.translation = top + Vec3::Y * (FLOAT_HEIGHT_M + 0.1);
            }
            if pasa > 7.6 {
                let h = alto(yo.translation, city::ground(yo.translation));
                c.anota(h.abs() < 0.25, &format!("parado encima del túnel: a {h:+.2} m del suelo"));
                c.sigue(ahora);
            }
        }
        _ => {
            // Un coche es rígido y el suelo no: en un cambio de cuesta su centro se aparta un poco.
            // Los paseantes de un municipio van siempre a la altura de la acera: donde su paseo pisa la calzada
            // les sobra el bordillo.
            let kerb = if city::current().territory.is_some() { city_proto::territory::KERB_M + 0.02 } else { 0.10 };
            let hasta: [f32; 6] = [0.15, 0.10, kerb, 0.10, 0.20, 0.35];
            for k in 0..6 {
                let m = c.medidas[k];
                // Rozar un tronco pasa; andar por dentro de las tapias, no.
                let bien = m.hundido > -hasta[k] && m.en_alto < hasta[k] && m.metido * 100 <= m.veces;
                // El jugador siempre está: si no hay medidas, la prueba no ha mirado.
                if k == 5 && c.escalera {
                    continue;
                }
                c.anota(if m.veces == 0 { k != 4 } else { bien }, &format!("{}: {} medidas, {} en cuesta; de {:+.3} a {:+.3} m del suelo (lo peor, en ({:.0}, {:.0}), paso {}){}", CLASES[k], m.veces, m.en_cuesta, m.hundido, m.en_alto, m.peor.0, m.peor.1, m.peor.2, if m.metido == 0 { String::new() } else { format!("; {} dentro de algo, como en ({:.0}, {:.0})", m.metido, m.metido_en.0, m.metido_en.1) }));
            }
            let fallos = c.fallos;
            c.anota(fallos == 0, &format!("{fallos} fallos"));
            salir.write(if fallos == 0 { AppExit::Success } else { AppExit::error() });
        }
    }
}
