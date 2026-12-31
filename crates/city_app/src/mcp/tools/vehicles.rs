//! Sacar, mover, arreglar y conducir vehículos.

use super::super::commands::Success;
use super::*;
use crate::blast::Wreck;
use crate::boarding::{Board, BoardRequest};
use crate::dents::{unbend, OwnMesh};
use crate::driving::VehicleDamage;
use crate::missions::Mission;
use crate::player::{CameraMode, MainCamera};
use crate::police::PoliceCar;
use crate::roadblock::Punctured;
use crate::shop::{fit, Parts, Tuned, MAX_PART};
use crate::traffic::{park_car, repaint, stock, AiCar, CarLook, CarLooks};
use avian3d::prelude::{AngularVelocity, Collider, LinearVelocity, SpatialQuery, SpatialQueryFilter};
use car_files::cars::{Drives, PAINTS, STREET};
use city_render::car_models::RealCar;
use city_physics::vehicle::{Vehicle, VehicleSpec};

/// Los que ha sacado el servidor MCP, para contarlos.
#[derive(Component)]
pub struct Spawned;

/// Vehículos del servidor que puede haber a la vez.
pub const MAX_SPAWNED: usize = 20;

pub const CLASSES: &[&str] = &["utilitario", "berlina", "todoterreno", "deportivo", "camion", "patinete"];

pub fn class_key(d: Drives) -> &'static str {
    Drives::ALL.iter().position(|x| *x == d).map_or("utilitario", |i| CLASSES[i])
}

const fn tool(name: &'static str, about: &'static str, effect: Effect, when: When, params: &'static [Param], run: Run) -> Tool {
    Tool { name, about, level: McpLevel::World, effect, when, patience: QUICK, params, run }
}

const EAST: Param = Param::needed("x", METERS, "Metros hacia el este.");
const SOUTH: Param = Param::needed("z", METERS, "Metros hacia el sur.");
const UP: Param = Param::optional("y", METERS, "Altura de las ruedas (m). De serie, el suelo.");
const YAW: Param = Param::optional("yaw", DEGREES, "Hacia dónde mira el morro (grados): 0 norte, 90 este.");

const DRIVEN: Param = Param::optional("id", ID, "El de find_entities. Sin él, el que se conduce.");
const LEVEL: Kind = Kind::Integer { min: 0, max: MAX_PART as i64 };

pub(super) static TOOLS: &[Tool] = &[
    tool(
        "spawn_vehicle",
        "Pone un vehículo aparcado, vacío y entero, y devuelve su id. El sitio tiene que estar cargado, con suelo y sin nada en medio. Como mucho, 20 a la vez.",
        Effect::Add,
        When::Playing,
        &[
            EAST,
            SOUTH,
            UP,
            YAW,
            Param::optional("model", Kind::Text { max: 120 }, "Una clase (utilitario, berlina, todoterreno, deportivo, camion, patinete) o el id de un modelo de list_vehicle_models. De serie, berlina."),
            Param::optional("color", Kind::Choice(&["blanco", "azul", "gris", "negro", "rojo", "crema", "antracita", "verde", "naranja"]), "Color de la chapa. Muchos modelos solo tienen algunos: están en list_vehicle_models."),
        ],
        spawn_vehicle,
    ),
    tool("teleport_vehicle", "Lleva un vehículo parado a otro sitio cargado y libre, con sus ruedas en el suelo. Si es el que se conduce, quien juega va dentro. Los del tráfico y los de la policía no se pueden mover.", Effect::Set, When::Playing, &[Param::needed("id", ID, "El de find_entities."), EAST, SOUTH, UP, YAW], teleport_vehicle),
    tool("enter_vehicle", "Sube a quien juega a un vehículo, esté cerca o lejos. Sin id, al más cercano a menos de 30 m. Subirse a uno del tráfico es robarlo, con lo que eso trae.", Effect::Add, When::Running, &[Param::optional("id", ID, "El de find_entities. Sin él, el más cercano.")], enter_vehicle),
    tool("exit_vehicle", "Baja a quien juega del vehículo que conduce y lo deja de pie al lado.", Effect::Set, When::Running, &[], exit_vehicle),
    tool("despawn_vehicle", "Quita un vehículo aparcado. No se puede con el que se conduce, el del encargo en marcha, los del tráfico ni los de la policía.", Effect::Destroy, When::Playing, &[Param::needed("id", ID, "El de find_entities.")], despawn_vehicle),
    tool(
        "set_vehicle_damage",
        "Arregla un vehículo o le pone una salud. Con 0,05 o menos ya no arranca. Uno calcinado no tiene arreglo. Si se está conduciendo, bajarla cuenta como un choque: a quien va dentro también le hace daño.",
        Effect::Set,
        When::Playing,
        &[
            DRIVEN,
            Param::optional("health", Kind::Number { min: 0.0, max: 1.0 }, "Salud, de 0 a 1."),
            Param::optional("repair", Kind::Flag, "true: como nuevo, con la chapa lisa."),
        ],
        set_vehicle_damage,
    ),
    tool(
        "set_vehicle_color",
        "Pinta un vehículo de otro de los colores de su modelo, y se guarda con la partida. Muchos modelos solo traen uno: los de cada cual están en colors, en get_vehicle.",
        Effect::Set,
        When::Playing,
        &[DRIVEN, Param::needed("color", Kind::Text { max: 20 }, "Uno de sus colors, escrito igual.")],
        set_vehicle_color,
    ),
    tool(
        "tune_vehicle",
        "Monta en un vehículo las mejoras del taller, sin ir ni pagar. Cada una va de 0, como salió de fábrica, a 3. Lo que no se diga se queda como está.",
        Effect::Set,
        When::Playing,
        &[
            DRIVEN,
            Param::optional("engine", LEVEL, "Motor: más empuje y punta."),
            Param::optional("tyres", LEVEL, "Ruedas deportivas: más agarre."),
            Param::optional("armour", LEVEL, "Blindaje: menos daño."),
            Param::optional("nitro", LEVEL, "Nitro: dura más. Los camiones y los patinetes no llevan."),
        ],
        tune_vehicle,
    ),
    tool(
        "set_vehicle_velocity",
        "Pone un vehículo a una velocidad, hacia donde mira. Con 0 se para en seco, sin que cuente como un golpe. Aparcado lleva el freno puesto y se para enseguida; por encima de su punta, la va perdiendo. Lo que se lleve por delante, se lo lleva.",
        Effect::Set,
        When::Running,
        &[DRIVEN, Param::needed("speed_kmh", Kind::Number { min: -60.0, max: 300.0 }, "Kilómetros por hora. Negativa, marcha atrás.")],
        set_vehicle_velocity,
    ),
];

/// Uno que se puede tocar: físico y sin nadie de la ciudad al volante.
fn own(world: &World, e: Entity) -> Result<Entity, ToolError> {
    let one = world.entity(e);
    if one.contains::<PoliceCar>() {
        return Err(ToolError::new(Code::Unsupported, "Es un coche de la policía"));
    }
    if one.contains::<AiCar>() {
        return Err(ToolError::new(Code::Unsupported, "Lo lleva el tráfico: hay que subirse primero con enter_vehicle"));
    }
    if !one.contains::<Vehicle>() {
        return Err(ToolError::new(Code::NotFound, "Eso no es un vehículo"));
    }
    Ok(e)
}

/// El de `id` o, sin él, el que se conduce. Calcinado no vale: ya no se le puede hacer nada.
fn chosen(world: &World, args: &Args) -> Result<Entity, ToolError> {
    let found = match args.text("id") {
        Some(t) => entity(world, t)?,
        None => world.get_resource::<Driving>().and_then(|d| d.0).ok_or_else(|| ToolError::new(Code::NotFound, "Vas a pie: manda el id de un vehículo"))?,
    };
    let car = own(world, found)?;
    if world.get::<Wreck>(car).is_some() {
        return Err(ToolError::new(Code::Conflict, "Está calcinado: no tiene arreglo"));
    }
    Ok(car)
}

/// Le pone esa velocidad sin que cuente como un golpe.
fn push(world: &mut World, car: Entity, to: Vec3) {
    let mut one = world.entity_mut(car);
    one.insert((LinearVelocity(to), AngularVelocity::ZERO));
    if let Some(mut dmg) = one.get_mut::<VehicleDamage>() {
        dmg.pushed(to);
    }
}

/// Mira si en `at` hay suelo de verdad y sitio para algo de `size`, sin contar `except`.
fn room(world: &mut World, at: Vec3, dir: Vec3, size: Vec3, except: Vec<Entity>) -> Result<(), ToolError> {
    built(world, at)?;
    let (floor, free) = now(world, move |spatial: SpatialQuery| {
        let filter = SpatialQueryFilter::from_excluded_entities(except.iter().copied());
        let floor = spatial.cast_ray(at + Vec3::Y * 1.5, Dir3::NEG_Y, 4.0, true, &filter).is_some();
        // Algo más que el coche y por encima del bordillo, como al aparcar los de los encargos.
        let body = Collider::cuboid(size.x + 0.5, 0.8, size.z + 0.6);
        let turn = city::parked(at, dir, 0.0, city::AXLE_M).rotation;
        (floor, spatial.shape_intersections(&body, at + city::up(at), turn, &filter).is_empty())
    })?;
    if !floor {
        return Err(ToolError::new(Code::NotLoaded, "Ese sitio no está cargado: hay que acercar antes a quien juega"));
    }
    if !free {
        return Err(ToolError::new(Code::Conflict, "Ahí no cabe: hay algo en medio. Prueba unos metros más allá"));
    }
    Ok(())
}

/// Deja el vehículo `car` en `to`, quieto y apoyado en el suelo. Sin rumbo, sigue con el que tenía.
pub(super) fn put(world: &mut World, car: Entity, to: Vec3, yaw: Option<f32>) -> Result<(), ToolError> {
    own(world, car)?;
    let (at, spec) = (world.get::<Transform>(car).copied(), world.get::<VehicleSpec>(car).copied());
    let (Some(at), Some(spec)) = (at, spec) else { return Err(ToolError::new(Code::NotFound, "Eso no es un vehículo")) };
    let dir = yaw.map_or_else(|| (at.rotation * Vec3::NEG_Z).with_y(0.0).normalize_or(Vec3::NEG_Z), toward);
    let player = me(world)?.player;
    room(world, to, dir, spec.size_m, vec![car, player])?;
    let lifted = to.y - city::ground(to);
    world.entity_mut(car).insert(city::parked(to, dir, spec.rest_y_m + lifted + 0.1, city::AXLE_M));
    push(world, car, Vec3::ZERO);
    Ok(())
}

/// Los colores que puede llevar: los de su ficha o, si no trae, los de la calle.
pub(super) fn colors(car: Option<&RealCar>) -> Vec<&str> {
    match car {
        Some(c) if !c.0.file.paints.is_empty() => c.0.file.paints.iter().map(String::as_str).collect(),
        _ => PAINTS.iter().map(|p| p.0).collect(),
    }
}

/// Cómo se llama el color que lleva el que tiene ese número en [`CarLook`].
pub(super) fn color_name(car: Option<&RealCar>, number: usize) -> String {
    let all = colors(car);
    all[number % all.len()].to_owned()
}

/// Modelos que se sortean para dar con uno del color pedido.
const DRAWS: usize = 64;

fn spawn_vehicle(world: &mut World, args: &Args) -> Result<Step, ToolError> {
    if world.query_filtered::<(), With<Spawned>>().iter(world).count() >= MAX_SPAWNED {
        return Err(ToolError::new(Code::Conflict, format!("Ya hay {MAX_SPAWNED} vehículos de este servidor: quita alguno con despawn_vehicle")));
    }
    let at = place(args)?;
    let dir = toward(args.number("yaw").unwrap_or(0.0));
    let model = args.text("model").unwrap_or("berlina").trim().to_owned();
    let looks = world.get_resource::<CarLooks>().ok_or_else(|| missing("modelos de vehículo"))?;
    let wanted = args.text("color");
    let luck = world.get_resource::<Time<Real>>().map_or(0, |t| t.elapsed().as_millis() as usize);
    let (spec, known) = match Drives::ALL.into_iter().find(|d| class_key(*d) == model) {
        Some(d) => {
            let draw = |i: usize| looks.models().pick(STREET, Some(d), luck.wrapping_add(i));
            let found = (0..DRAWS).filter_map(draw).find(|c| wanted.is_none_or(|w| colors(Some(c)).contains(&w)));
            if let (None, Some(_), Some(w)) = (&found, draw(0), wanted) {
                return Err(ToolError::new(Code::Unsupported, format!("No hay ningún {model} de calle en {w}: prueba otro color, o un modelo de list_vehicle_models")));
            }
            (stock(d), found)
        }
        None => {
            let car = looks.models().named(&model).ok_or_else(|| ToolError::new(Code::NotFound, "Ese modelo no está: míralos con list_vehicle_models"))?;
            (stock(car.0.file.drives), Some(car))
        }
    };
    let size = known.as_ref().and_then(|c| looks.models().size(c)).unwrap_or(spec.size_m);
    let color = match wanted {
        Some(w) => Some(colors(known.as_ref()).iter().position(|c| *c == w).ok_or_else(|| {
            ToolError::new(Code::Unsupported, format!("Ese modelo no viene en {w}")).with(json!({ "colors": colors(known.as_ref()) }))
        })?),
        None => None,
    };
    room(world, at, dir, size, Vec::new())?;
    let made = world.query_filtered::<(), With<Vehicle>>().iter(world).count();
    let color = color.unwrap_or(made % PAINTS.len());
    let known = known.map(|c| c.name().to_owned());
    let e = now(world, move |mut commands: Commands, mut looks: ResMut<CarLooks>, mut materials: ResMut<Assets<StandardMaterial>>| {
        let (e, _) = park_car(&mut commands, &mut looks, &mut materials, spec, CarLook { color, id: made }, known.as_deref(), at + Vec3::Y * 0.15, dir);
        commands.entity(e).insert(Spawned);
        e
    })?;
    let data = super::read::vehicle(world, e, true).unwrap_or_else(|| json!({ "id": id(e) }));
    Ok(Success::new(data, "Vehículo aparcado").into())
}

fn teleport_vehicle(world: &mut World, args: &Args) -> Result<Step, ToolError> {
    let car = entity(world, args.text("id").unwrap_or_default())?;
    let to = place(args)?;
    put(world, car, to, args.number("yaw"))?;
    // La cámara de quien va dentro mira hacia el morro, como al subir.
    if let (true, Some(y)) = (world.get_resource::<Driving>().is_some_and(|d| d.0 == Some(car)), args.number("yaw")) {
        world.query::<&mut MainCamera>().iter_mut(world).for_each(|mut c| c.yaw = yaw_rad(y));
    }
    let data = super::read::vehicle(world, car, true).unwrap_or(Value::Null);
    Ok(Success::new(data, "Vehículo colocado").into())
}

/// Hasta dónde se busca uno al que subirse si no se dice cuál (m).
const NEAR_M: f32 = 30.0;
/// Fotogramas que se espera a que el juego haga lo pedido.
const FRAMES: u32 = 10;

/// Se lo pide a quien lleva la tecla F y espera a ver qué pasa.
fn board(world: &mut World, what: Board) -> Result<Step, ToolError> {
    if world.get_resource::<CameraMode>().is_some_and(|m| *m != CameraMode::ThirdPerson) {
        return Err(ToolError::new(Code::Conflict, "Con la cámara libre, un minijuego o el periódico no se puede: vuelve antes con set_camera"));
    }
    world.insert_resource(BoardRequest { asked: Some(what), refused: None });
    let mut frames = 0;
    Ok(Step::Wait(Box::new(move |world| {
        frames += 1;
        let request = world.get_resource::<BoardRequest>();
        let refused = request.and_then(|r| r.refused);
        let pending = request.is_some_and(|r| r.asked.is_some());
        let driving = world.get_resource::<Driving>().and_then(|d| d.0);
        let done = !pending && refused.is_none() && match what {
            Board::Enter(e) => driving == Some(e),
            Board::Leave => driving.is_none(),
        };
        if !done && refused.is_none() && frames < FRAMES {
            return None;
        }
        world.remove_resource::<BoardRequest>();
        if !done {
            return Some(Err(ToolError::new(Code::Conflict, refused.unwrap_or("El juego no ha podido hacerlo ahora"))));
        }
        let at = me(world).map(|m| point(m.at)).unwrap_or(Value::Null);
        let car = driving.and_then(|e| super::read::vehicle(world, e, true));
        Some(Ok(Success::new(json!({ "vehicle": car, "position": at }), if driving.is_some() { "Al volante" } else { "A pie" })))
    })))
}

fn enter_vehicle(world: &mut World, args: &Args) -> Result<Step, ToolError> {
    let me = me(world)?;
    if me.car.is_some() {
        return Err(ToolError::new(Code::Conflict, "Ya estás conduciendo: baja antes con exit_vehicle"));
    }
    let car = match args.text("id") {
        Some(t) => entity(world, t)?,
        None => {
            let mut cars = world.query_filtered::<(Entity, &Transform, Option<&AiCar>), (Or<(With<Vehicle>, With<AiCar>)>, Without<PoliceCar>, Without<Wreck>)>();
            let near = cars.iter(world).filter(|(_, _, ai)| ai.is_none_or(|a| a.stealable)).map(|(e, t, _)| (t.translation.distance(me.at), e)).filter(|(d, _)| *d <= NEAR_M).min_by(|a, b| a.0.total_cmp(&b.0));
            near.map(|n| n.1).ok_or_else(|| ToolError::new(Code::NotFound, "No hay ningún vehículo a menos de 30 m"))?
        }
    };
    if world.get::<Vehicle>(car).is_none() && world.get::<AiCar>(car).is_none() {
        return Err(ToolError::new(Code::NotFound, "Eso no es un vehículo"));
    }
    board(world, Board::Enter(car))
}

fn exit_vehicle(world: &mut World, _: &Args) -> Result<Step, ToolError> {
    if me(world)?.car.is_none() {
        return Ok(Success::new(json!({ "vehicle": null }), "Ya ibas a pie").into());
    }
    board(world, Board::Leave)
}

fn despawn_vehicle(world: &mut World, args: &Args) -> Result<Step, ToolError> {
    let found = entity(world, args.text("id").unwrap_or_default())?;
    let car = own(world, found)?;
    if world.get_resource::<Driving>().is_some_and(|d| d.0 == Some(car)) {
        return Err(ToolError::new(Code::Conflict, "Lo estás conduciendo: baja antes con exit_vehicle"));
    }
    if world.get_resource::<Mission>().and_then(|m| m.0.as_ref()?.car()) == Some(car) {
        return Err(ToolError::new(Code::Conflict, "Es el coche del encargo en marcha"));
    }
    world.despawn(car);
    Ok(Success::new(json!({ "id": id(car) }), "Vehículo retirado").into())
}

fn set_vehicle_damage(world: &mut World, args: &Args) -> Result<Step, ToolError> {
    let repair = args.flag("repair").unwrap_or(false);
    let health = args.number("health");
    if repair == health.is_some() {
        return Err(ToolError::new(Code::InvalidParams, "Manda «health» o «repair: true», uno de los dos"));
    }
    let car = chosen(world, args)?;
    let mut dmg = world.get_mut::<VehicleDamage>(car).ok_or_else(|| ToolError::new(Code::Unsupported, "Ese vehículo no se estropea"))?;
    let goal = health.unwrap_or(1.0);
    if repair || goal > dmg.health {
        dmg.repair();
    }
    // El blindaje se lleva parte de cada golpe: aquí se pide lo que queda.
    let loss = (dmg.health - goal) / (1.0 - dmg.armour).max(0.01);
    if loss > 0.0 {
        dmg.hurt(loss);
    }
    if repair {
        now(world, move |mut commands: Commands, children: Query<&Children>, own: Query<&OwnMesh>| unbend(&mut commands, car, &children, &own))?;
    }
    let data = super::read::vehicle(world, car, true).unwrap_or(Value::Null);
    Ok(Success::new(data, if repair { "Como nuevo" } else { "Hecho" }).into())
}

fn set_vehicle_color(world: &mut World, args: &Args) -> Result<Step, ToolError> {
    let car = chosen(world, args)?;
    if !world.contains_resource::<CarLooks>() {
        return Err(missing("modelos de vehículo"));
    }
    let wanted = args.text("color").unwrap_or_default().trim();
    let list = colors(world.get::<RealCar>(car));
    let Some(color) = list.iter().position(|c| *c == wanted) else {
        return Err(ToolError::new(Code::Unsupported, "Ese modelo no viene en ese color").with(json!({ "colors": list })));
    };
    if !now(world, (move || (car, color)).pipe(repaint))? {
        return Err(ToolError::new(Code::Unsupported, "A ese vehículo no se le puede cambiar el color"));
    }
    let data = super::read::vehicle(world, car, true).unwrap_or(Value::Null);
    Ok(Success::new(data, "Pintado").into())
}

/// Las mejoras que lleva, como se piden en `tune_vehicle`.
pub(super) fn upgrades(world: &World, car: Entity) -> Option<Value> {
    let Parts { engine, tyres, armour, nitro } = tuned(world, car)?.parts;
    Some(json!({ "engine": engine, "tyres": tyres, "armour": armour, "nitro": nitro }))
}

fn tuned(world: &World, car: Entity) -> Option<Tuned> {
    world.get::<VehicleSpec>(car).map(|spec| Tuned::of(spec, world.get::<Punctured>(car), world.get::<Tuned>(car)))
}

fn tune_vehicle(world: &mut World, args: &Args) -> Result<Step, ToolError> {
    let car = chosen(world, args)?;
    let level = |name: &str| args.integer(name).map(|n| n as u8);
    let (engine, tyres, armour, nitro) = (level("engine"), level("tyres"), level("armour"), level("nitro"));
    if [engine, tyres, armour, nitro].iter().all(Option::is_none) {
        return Err(ToolError::new(Code::InvalidParams, "Falta «engine», «tyres», «armour» o «nitro»"));
    }
    let mut t = tuned(world, car).ok_or_else(|| ToolError::new(Code::Unsupported, "Ese vehículo no admite mejoras"))?;
    if nitro.is_some_and(|n| n > 0) && t.stock.nitro.1 <= 0.0 {
        return Err(ToolError::new(Code::Unsupported, "Ese vehículo no lleva nitro"));
    }
    let old = t.parts;
    t.parts = Parts { engine: engine.unwrap_or(old.engine), tyres: tyres.unwrap_or(old.tyres), armour: armour.unwrap_or(old.armour), nitro: nitro.unwrap_or(old.nitro) };
    let done = now(world, move |mut commands: Commands, mut cars: Query<(&mut VehicleSpec, &mut VehicleDamage, Has<Punctured>)>| {
        cars.get_mut(car).map(|(mut spec, mut dmg, flat)| fit(&mut commands, car, t, &mut spec, &mut dmg, flat)).is_ok()
    })?;
    if !done {
        return Err(ToolError::new(Code::Unsupported, "Ese vehículo no admite mejoras"));
    }
    let data = super::read::vehicle(world, car, true).unwrap_or(Value::Null);
    Ok(Success::new(data, "Mejoras montadas").into())
}

fn set_vehicle_velocity(world: &mut World, args: &Args) -> Result<Step, ToolError> {
    let car = chosen(world, args)?;
    let goal = args.number("speed_kmh").unwrap_or_default() / 3.6;
    let nose = world.get::<Transform>(car).map_or(Vec3::NEG_Z, |t| t.rotation * Vec3::NEG_Z);
    push(world, car, nose * goal);
    let mut frames = 0;
    Ok(Step::Wait(Box::new(move |world| {
        frames += 1;
        // Se cuenta la que lleva de verdad, cuando la física ya ha pasado por él.
        let speed = world.get::<Vehicle>(car).map(|v| v.speed_ms);
        if speed.is_some_and(|s| (s - goal).abs() > 1.0 + goal.abs() * 0.1) && frames < FRAMES {
            return None;
        }
        let data = super::read::vehicle(world, car, true).ok_or_else(|| ToolError::new(Code::NotFound, "El vehículo ya no está"));
        Some(data.map(|d| Success::new(d, "Hecho")))
    })))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_colour_is_called_by_its_name() {
        assert_eq!((color_name(None, 4), color_name(None, 13)), ("rojo".into(), "rojo".into()));
        let looks = car_files::cars::Garage::read(&crate::city::assets_dir().join("..").join(car_files::DIR), None).0;
        let own = looks.cars.iter().find(|c| c.file.paints.len() > 2).expect("alguno trae varios colores");
        let car = RealCar(own.clone());
        for (i, name) in own.file.paints.iter().enumerate() {
            assert_eq!(color_name(Some(&car), i), *name);
            // Y es con el que se pinta.
            assert_eq!(own.file.tint(i, [0.0; 3]), car_files::cars::paint(name).unwrap());
        }
    }

    #[test]
    fn every_class_has_its_own_name() {
        assert_eq!(CLASSES.len(), Drives::ALL.len());
        for (d, key) in Drives::ALL.into_iter().zip(CLASSES) {
            assert_eq!(class_key(d), *key);
        }
        assert_eq!(class_key(Drives::Deportivo), "deportivo");
        assert_eq!(class_key(Drives::Patinete), "patinete");
    }
}
