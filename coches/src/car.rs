//! El coche que se está probando: ponerlo, cambiarlo por otro y mantener su física y su dibujo al día
//! con lo que se edita.

use crate::cars::paint;
use crate::convoy::{inertia, rehang, Boxes, Extra, Towed};
use crate::dents::{unbend, Dent, Dents, OwnMesh};
use crate::models::{mirrored, range_of, Detail, Garage, Look, Piece, Wheel, HEAD, ORIGIN_M, PIECES, TAIL};
use crate::track::{facing, Loose};
use crate::vehicle::{Vehicle, VehicleIntent, VehicleSpec};
use crate::view::View;
use avian3d::prelude::*;
use bevy::prelude::*;
use car_effects::sound::Bump;

/// Lo que se le puede pedir al programa, venga del panel, de una tecla o de un guion.
#[derive(Message, Debug, Clone)]
pub enum Order {
    /// Poner el coche número `n` de la lista donde está el de ahora.
    Pick(usize),
    /// El siguiente o el anterior.
    Step(i32),
    /// Llevarlo a un sitio, parado, mirando a tantos grados del norte.
    Go(Vec3, f32),
    /// Enderezarlo donde está.
    Upright,
    /// Quitarle los golpes.
    Repair,
    /// Volver a colocar conos y cajas.
    Tidy,
    /// Volver a leer el modelo del disco.
    Reload,
    /// Escribir en disco lo cambiado.
    Save,
}

/// Aviso breve en pantalla.
#[derive(Message, Debug, Clone)]
pub struct Notice(pub String);

#[derive(Resource, Default)]
pub struct Current {
    pub index: usize,
    pub entity: Option<Entity>,
    pub look: Option<Look>,
    /// Lo que lleva enganchado, y sus orugas.
    pub extra: Extra,
    /// Color de la chapa que se ve.
    pub tint: [f32; 3],
    /// Todo cargado; o no se ha podido.
    pub ready: bool,
    pub failed: bool,
}

#[derive(Component)]
pub struct TestCar;

/// De aquí cuelgan las piezas. En un patinete se inclina hacia dentro en las curvas.
#[derive(Component, Default)]
pub struct Chassis {
    lean: f32,
}

/// Velocidad del fotograma anterior y tiempo que queda atendiendo al último contacto (s).
#[derive(Component, Default)]
struct Hits {
    before: Vec3,
    left_s: f32,
}

pub struct CarPlugin;

/// Cuando el coche ya está puesto y movido.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct Placed;

impl Plugin for CarPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<Order>()
            .add_message::<Notice>()
            .init_resource::<Current>()
            .add_systems(FixedPreUpdate, exact_pose)
            .add_systems(Update, (obey, place, watch_load, follow_edits, crash, wheels, lean, detail, lamps).chain().in_set(Placed));
    }
}

/// Pone la posición del coche al día antes de cada paso de física. Lo que se ve va suavizado, un poco por
/// detrás, y la conducción (la misma del juego, que no suaviza) lee de ahí dónde está.
pub fn exact_pose(mut cars: Query<(&Position, &Rotation, &mut GlobalTransform), With<Vehicle>>) {
    for (at, turn, mut pose) in &mut cars {
        *pose = Transform { translation: at.0, rotation: turn.0, ..default() }.into();
    }
}

/// Lo más que se inclina un patinete (rad).
const MOST_LEAN: f32 = 0.42;
/// Lo más que separan sus ruedas del centro los que se inclinan (m).
const NARROW_M: f32 = 0.2;
/// Impacto mínimo (m/s) que abolla, y tiempo (s) tras un contacto en el que un frenazo cuenta como golpe.
const DENT_MIN_MS: f32 = 3.5;
const HIT_WINDOW_S: f32 = 0.12;

/// Cuánto hay que subir las piezas para que las ruedas toquen el suelo con el coche en reposo. Sale de su
/// clase y no de lo editado: si se alarga la suspensión, el coche sube y las ruedas se quedan abajo.
fn raise(stock: &VehicleSpec) -> f32 {
    ORIGIN_M - stock.rest_y_m
}

/// Color con el que sale un coche: el primero de su ficha.
pub fn first_tint(paints: &[String]) -> [f32; 3] {
    paints.first().and_then(|p| paint(p)).unwrap_or([0.55, 0.56, 0.58])
}

fn obey(
    mut orders: MessageReader<Order>,
    mut commands: Commands,
    mut garage: ResMut<Garage>,
    mut current: ResMut<Current>,
    mut notice: MessageWriter<Notice>,
    assets: Res<AssetServer>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    cars: Query<(&Transform, &VehicleSpec), With<TestCar>>,
    (children, own): (Query<&Children>, Query<&OwnMesh>),
    mut loose: Query<(&Loose, &mut Transform, &mut Position, &mut Rotation, &mut LinearVelocity, &mut AngularVelocity), (Without<Vehicle>, Without<TestCar>)>,
) {
    let mut pick = None;
    for order in orders.read() {
        match order {
            Order::Pick(i) => pick = Some(*i),
            Order::Step(n) if !garage.cars.is_empty() => pick = Some((pick.unwrap_or(current.index) as i32 + n).rem_euclid(garage.cars.len() as i32) as usize),
            Order::Repair => {
                if let Some(e) = current.entity {
                    unbend(&mut commands, e, &children, &own);
                }
            }
            Order::Tidy => {
                for (home, mut t, mut p, mut r, mut v, mut w) in &mut loose {
                    *t = home.0;
                    (p.0, r.0, v.0, w.0) = (home.0.translation, home.0.rotation, Vec3::ZERO, Vec3::ZERO);
                }
            }
            Order::Save => {
                let i = current.index;
                notice.write(Notice(match garage.save(i) {
                    Ok(()) => format!("Guardado: {}", garage.cars[i].file.name),
                    Err(e) => format!("No se ha guardado: {e}"),
                }));
            }
            Order::Reload => {
                let i = current.index;
                match garage.refresh(i) {
                    Ok(()) => {
                        let (id, m) = (&garage.cars[i].id, &garage.cars[i].model);
                        for file in [Some("coche.glb"), Some(m.images.0.as_str()), Some(m.images.1.as_str()), m.images.2.as_deref()].into_iter().flatten() {
                            assets.reload(format!("{}://{id}/{file}", car_files::SOURCE));
                        }
                        for (l, m) in garage.cars[i].convoy.links.iter().zip(&garage.cars[i].parts) {
                            for file in [Some("coche.glb"), Some(m.images.0.as_str()), Some(m.images.1.as_str()), m.images.2.as_deref()].into_iter().flatten() {
                                assets.reload(format!("{}://{id}/{}/{file}", car_files::SOURCE, l.folder));
                            }
                        }
                        pick = Some(i);
                    }
                    Err(e) => drop(notice.write(Notice(format!("No se puede leer el modelo: {e}")))),
                }
            }
            _ => {}
        }
    }
    let Some(i) = pick.filter(|i| *i < garage.cars.len()) else { return };
    let same = current.entity.is_some() && current.index == i;
    let entry = &garage.cars[i];
    let (stock, spec) = (entry.stock(), entry.spec());
    // Donde estaba el otro y mirando igual, para poder compararlos.
    let at = current.entity.and_then(|e| cars.get(e).ok()).map_or(Transform::IDENTITY, |(t, _)| {
        let f = t.rotation * Vec3::NEG_Z;
        Transform::from_translation(t.translation).with_rotation(Quat::from_rotation_y((-f.x).atan2(-f.z)))
    });
    // Desde el aire o encima de algo se busca el suelo al asentarse: se deja caer unos centímetros.
    let ground = current.entity.and_then(|e| cars.get(e).ok()).map_or(0.0, |(t, was)| (t.translation.y - was.rest_y_m.max(ORIGIN_M) - 0.3).max(0.0));
    if let Some(e) = current.entity.take() {
        commands.entity(e).despawn();
    }
    if !same {
        current.tint = first_tint(&entry.file.paints);
    }
    let look = Look::load(&entry.id, &entry.model, current.tint, &assets, &mut materials);
    let extra = Extra::load(entry, current.tint, &assets, &mut materials);
    let car = commands
        .spawn((Name::new(entry.id.clone()), TestCar, Hits::default(), spec.body(), TransformInterpolation, Transform { translation: at.translation.with_y(ground + spec.rest_y_m + 0.02), ..at }, Visibility::default()))
        .with_children(|p| {
            p.spawn((Chassis::default(), Transform::default(), Visibility::default())).with_children(|p| {
                look.spawn(p, &entry.model, raise(&stock));
                extra.spawn(p, entry, raise(&stock));
            });
        })
        .id();
    if !entry.convoy.is_plain() {
        commands.entity(car).insert((Boxes::default(), inertia(&spec)));
    }
    *current = Current { index: i, entity: Some(car), look: Some(look), extra, tint: current.tint, ready: false, failed: false };
}

fn place(mut orders: MessageReader<Order>, mut cars: Query<(&VehicleSpec, &mut Transform, &mut Position, &mut Rotation, &mut LinearVelocity, &mut AngularVelocity, &mut Vehicle, &mut Hits)>) {
    for order in orders.read() {
        for (spec, mut t, mut p, mut r, mut v, mut w, mut vehicle, mut hits) in &mut cars {
            let to = match order {
                Order::Go(at, heading) => Transform::from_translation(*at + Vec3::Y * (spec.rest_y_m + 0.02)).with_rotation(facing(*heading)),
                Order::Upright => {
                    let f = t.rotation * Vec3::NEG_Z;
                    Transform::from_translation(t.translation.with_y(t.translation.y.max(0.0) + spec.rest_y_m * 0.6 + 0.3)).with_rotation(Quat::from_rotation_y((-f.x).atan2(-f.z)))
                }
                _ => continue,
            };
            *t = to;
            (p.0, r.0, v.0, w.0) = (to.translation, to.rotation, Vec3::ZERO, Vec3::ZERO);
            (*vehicle, *hits) = (Vehicle::default(), Hits::default());
        }
    }
}

fn watch_load(mut current: ResMut<Current>, assets: Res<AssetServer>, garage: Res<Garage>, mut notice: MessageWriter<Notice>) {
    if current.ready || current.failed {
        return;
    }
    // Falla si falla algo; está si está todo.
    let extra = current.extra.loaded(&assets);
    match current.look.as_ref().map(|l| Some(l.loaded(&assets)? && extra?)) {
        Some(Some(true)) => current.ready = true,
        Some(None) => {
            current.failed = true;
            notice.write(Notice(format!("No se ha podido cargar {}", garage.cars[current.index].id)));
        }
        _ => {}
    }
}

/// Lleva al coche lo que se cambia en el panel, sin pararlo.
#[allow(clippy::type_complexity)]
fn follow_edits(
    mut commands: Commands,
    garage: Res<Garage>,
    current: Res<Current>,
    mut cars: Query<(Entity, &mut VehicleSpec, &mut Mass, &mut CenterOfMass, &mut Collider, Option<&mut Boxes>, &Children), With<TestCar>>,
    chassis: Query<(), With<Chassis>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut shown: Local<Option<(Entity, f32)>>,
) {
    let (Some(entry), Some(look)) = (garage.cars.get(current.index), &current.look) else { return };
    let color = Color::srgb(current.tint[0], current.tint[1], current.tint[2]);
    let painted = entry.convoy.links.iter().zip(&current.extra.looks).filter(|(l, _)| l.painted).map(|(_, look)| &look.paint);
    for paint in painted.chain([&look.paint]) {
        if materials.get(paint).is_some_and(|m| m.base_color != color)
            && let Some(mut m) = materials.get_mut(paint)
        {
            m.base_color = color;
        }
    }
    let (stock, want) = (entry.stock(), entry.spec());
    for (e, mut spec, mut mass, mut center, mut collider, boxes, children) in &mut cars {
        if *spec != want {
            // Con varias cajas, las rehace `convoy`.
            if let Some(mut boxes) = boxes {
                boxes.0.clear();
                commands.entity(e).insert(inertia(&want));
            } else if spec.size_m != want.size_m {
                *collider = Collider::cuboid(want.size_m.x, want.size_m.y, want.size_m.z);
            }
            mass.0 = want.mass_kg;
            center.0 = Vec3::Y * want.mass_y_m;
            *spec = want;
        }
        // Cambiar de clase puede cambiar la altura de las piezas: se cuelgan de nuevo.
        let up = raise(&stock);
        let was = shown.filter(|(old, _)| *old == e).map_or(up, |s| s.1);
        if (was - up).abs() > 1e-4 {
            for c in children.iter().filter(|c| chassis.contains(*c)) {
                rehang(&mut commands, c, look, &current.extra, entry, up);
            }
        }
        *shown = Some((e, up));
    }
}

/// Las ruedas ruedan, giran con el volante y suben y bajan con la suspensión.
fn wheels(time: Res<Time>, garage: Res<Garage>, current: Res<Current>, cars: Query<(&Vehicle, &VehicleSpec, &VehicleIntent)>, mut wheels: Query<(&mut Wheel, &mut Transform, &ChildOf)>, towed: Query<&Towed>, mut drop: Local<[f32; 4]>) {
    let Some((entry, (v, spec, intent))) = garage.cars.get(current.index).zip(current.entity.and_then(|e| cars.get(e).ok())) else { return };
    let stock = entry.stock();
    let dt = time.delta_secs();
    for (now, w) in drop.iter_mut().zip(&v.wheels) {
        // Sin contacto cuelga del todo. Un poco suavizado: el rayo salta de golpe en los bordes.
        let length = if w.length_m == 0.0 { spec.travel_m - spec.sag_m } else { w.length_m.clamp(0.0, spec.travel_m) };
        let want = (stock.travel_m - stock.sag_m + stock.wheel_radius_m) - (length + spec.wheel_radius_m);
        *now += (want - *now) * (1.0 - (-dt * 40.0).exp());
    }
    let (front, rear) = (spec.anchors[0].z, spec.anchors[2].z);
    let rides = spec.is_scooter();
    let bends = entry.convoy.bends();
    for (mut w, mut t, parent) in &mut wheels {
        // Las de un remolque solo ruedan.
        if let Ok(part) = towed.get(parent.parent()) {
            w.rolled = (w.rolled + part.speed * dt / w.radius.max(0.05)).rem_euclid(std::f32::consts::TAU);
            t.rotation = Quat::from_rotation_x(-w.rolled) * mirrored(w.at.x);
            continue;
        }
        let locked = intent.handbrake && w.at.z > 0.0;
        if !locked {
            w.rolled = (w.rolled + v.speed_ms * dt / w.radius.max(0.05)).rem_euclid(std::f32::consts::TAU);
        }
        // Un camión tiene ruedas entre los dos ejes de la física: van a medias.
        let side = (w.at.x > 0.0) as usize;
        let back = ((w.at.z - front) / (rear - front).max(0.1)).clamp(0.0, 1.0);
        let up = if rides { 0.0 } else { drop[side] + (drop[side + 2] - drop[side]) * back };
        let turn = if !rides && !bends && entry.model.steers(w.index) && !entry.convoy.on_belt(w.at) { Quat::from_rotation_y(v.steer_angle) } else { Quat::IDENTITY };
        t.translation = w.at + Vec3::Y * up;
        t.rotation = turn * Quat::from_rotation_x(-w.rolled) * mirrored(w.at.x);
    }
}

fn lean(time: Res<Time>, garage: Res<Garage>, current: Res<Current>, cars: Query<(&Vehicle, &VehicleSpec, &AngularVelocity)>, mut chassis: Query<(&mut Chassis, &mut Transform, &ChildOf)>) {
    // Con ruedas a los lados (un quad, un triciclo, un carro) no se inclina.
    let narrow = garage.cars.get(current.index).is_some_and(|c| c.model.half_track() < NARROW_M);
    for (mut c, mut t, parent) in &mut chassis {
        let Ok((v, spec, w)) = cars.get(parent.parent()) else { continue };
        let want = if narrow && spec.is_scooter() { (v.speed_ms * w.y / 9.81).atan().clamp(-MOST_LEAN, MOST_LEAN) } else { 0.0 };
        c.lean += (want - c.lean) * (1.0 - (-6.0 * time.delta_secs()).exp());
        // Alrededor del suelo, no del centro.
        let turn = Quat::from_rotation_z(c.lean);
        let foot = Vec3::NEG_Y * spec.rest_y_m;
        *t = Transform::from_translation(foot - turn * foot).with_rotation(turn);
    }
}

/// Qué nivel de detalle y qué piezas se ven.
fn detail(mut commands: Commands, view: Res<View>, garage: Res<Garage>, current: Res<Current>, new: Query<(), Added<Detail>>, mut pieces: Query<(Entity, &Detail, &Piece, &mut Visibility)>) {
    if !view.is_changed() && new.is_empty() {
        return;
    }
    let far = garage.cars.get(current.index).map_or(1.0, |c| c.sight());
    for (e, level, piece, mut seen) in &mut pieces {
        let (range, on) = range_of(*level, view.detail, far);
        let hidden = PIECES.iter().position(|p| *p == piece.0).is_some_and(|i| view.hidden[i]);
        commands.entity(e).insert(range);
        *seen = if on && !hidden { Visibility::Inherited } else { Visibility::Hidden };
    }
}

fn lamps(view: Res<View>, current: Res<Current>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let Some(look) = &current.look else { return };
    for (handle, (off, on)) in [(&look.head, HEAD), (&look.tail, TAIL)] {
        let k = if view.lamps { on } else { off };
        let want = LinearRgba::rgb(k, k, k);
        if materials.get(handle).is_some_and(|m| m.emissive != want)
            && let Some(mut m) = materials.get_mut(handle)
        {
            m.emissive = want;
        }
    }
}

/// Avisa de los choques y abolla la chapa por donde ha entrado el golpe, como en el juego.
fn crash(time: Res<Time>, view: Res<View>, mut commands: Commands, mut hits: MessageReader<CollisionStart>, mut bumps: MessageWriter<Bump>, mut cars: Query<(Entity, &Transform, &VehicleSpec, &LinearVelocity, &mut Hits)>, mut dents: Query<&mut Dents>) {
    for hit in hits.read() {
        for e in [hit.collider1, hit.collider2] {
            if let Ok((.., mut h)) = cars.get_mut(e) {
                h.left_s = HIT_WINDOW_S;
            }
        }
    }
    for (e, t, spec, vel, mut h) in &mut cars {
        let push = (h.before - vel.0).with_y(0.0);
        if h.left_s > 0.0 {
            bumps.write(Bump { car: e, at: t.translation, push_ms: push.length() });
        }
        if view.dents && h.left_s > 0.0 && push.length() > DENT_MIN_MS && !spec.is_scooter() {
            let half = spec.size_m / 2.0;
            let side = (t.rotation.inverse() * push).with_y(0.0).normalize_or(Vec3::NEG_Z);
            let dent = Dent {
                at: t.transform_point(Vec3::new(side.x * half.x, 0.0, side.z * half.z)),
                inward: t.rotation * -side,
                depth: (0.06 + (push.length() - DENT_MIN_MS) * 0.0144).min(0.34),
                radius: 1.0,
                folds: 0.24,
            };
            match dents.get_mut(e) {
                Ok(mut d) => d.0.push(dent),
                Err(_) => drop(commands.entity(e).insert(Dents(vec![dent]))),
            }
        }
        h.left_s = (h.left_s - time.delta_secs()).max(0.0);
        h.before = vel.0;
    }
}
