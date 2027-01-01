//! Las herramientas: qué se puede pedir, con qué nivel y en qué momento. De esta tabla salen la lista que
//! ve el agente, los permisos y las comprobaciones. Una nueva es una fila más y su función.
//!
//! Cada función corre en el hilo del juego con el mundo entero, comprueba todo antes de cambiar nada y
//! usa lo que ya hace el juego: aquí no se repite ninguna regla suya.

mod admin;
mod player;
mod read;
mod vehicles;
mod world;

use super::commands::{Code, Step, ToolError};
use super::schema::{self, Args, Kind, Param};
use crate::city;
use crate::hud::Paused;
use crate::menu::Menu;
use crate::player::Driving;
use crate::territory::Outskirts;
use crate::tourist::Tourist;
use bevy::ecs::system::RunSystemOnce;
use bevy::prelude::*;
use city_physics::character::{PlayerCharacter, FLOAT_HEIGHT_M};
use city_proto::territory::{tile_at, TILE_M};
use city_stream::Districts;
use gameplay::settings::McpLevel;
use serde_json::{json, Value};
use std::time::Duration;

pub type Run = fn(&mut World, &Args) -> Result<Step, ToolError>;

/// Qué le hace a la partida.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Effect {
    Read,
    /// Deja algo como se pide: repetirlo no cambia nada más.
    Set,
    /// Añade algo cada vez.
    Add,
    /// Se lleva algo por delante: dinero, coches, la partida que hay…
    Destroy,
}

/// Cuándo se puede usar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum When {
    Always,
    /// Con la partida empezada, también en pausa y de turista.
    InGame,
    /// Y no de turista, que no tiene vida, dinero ni armas.
    Playing,
    /// Y con el juego en marcha: lo hace la simulación.
    Running,
}

pub struct Tool {
    pub name: &'static str,
    pub about: &'static str,
    pub level: McpLevel,
    pub effect: Effect,
    pub when: When,
    /// Lo que se espera como mucho a que acabe.
    pub patience: Duration,
    pub params: &'static [Param],
    pub run: Run,
}

const QUICK: Duration = Duration::from_secs(5);
const SLOW: Duration = Duration::from_secs(8);

impl Tool {
    /// Como la ve el agente.
    pub fn describe(&self) -> Value {
        let read = self.effect == Effect::Read;
        json!({
            "name": self.name,
            "description": self.about,
            "inputSchema": schema::schema(self.params),
            "annotations": {
                "readOnlyHint": read,
                "destructiveHint": self.effect == Effect::Destroy,
                "idempotentHint": read || self.effect == Effect::Set,
                "openWorldHint": false,
            },
        })
    }

    pub fn start(&self, world: &mut World, args: &Args) -> Result<Step, ToolError> {
        allowed_now(world, self.when)?;
        (self.run)(world, args)
    }
}

/// Las de `level` y las de los niveles de debajo.
pub fn allowed(level: McpLevel) -> impl Iterator<Item = &'static Tool> {
    all().filter(move |t| t.level <= level)
}

pub fn find(name: &str) -> Option<&'static Tool> {
    all().find(|t| t.name == name)
}

pub fn all() -> impl Iterator<Item = &'static Tool> {
    [read::TOOLS, player::TOOLS, world::TOOLS, vehicles::TOOLS, admin::TOOLS].into_iter().flatten()
}

/// En qué está el juego.
fn mode(world: &World) -> &'static str {
    let title = world.get_resource::<Menu>().is_some_and(|m| m.in_title() || m.warming);
    if title {
        "titulo"
    } else if world.get_resource::<Paused>().is_some_and(|p| p.active) {
        "pausa"
    } else if world.contains_resource::<Tourist>() {
        "turista"
    } else {
        "jugando"
    }
}

fn allowed_now(world: &World, when: When) -> Result<(), ToolError> {
    if when == When::Always {
        return Ok(());
    }
    if mode(world) == "titulo" {
        let details = json!({ "mode": "titulo", "city": city::current().file.name });
        return Err(ToolError::new(Code::NoGame, "Aún no hay ninguna partida empezada: está la pantalla de inicio").with(details));
    }
    if when != When::InGame && world.contains_resource::<Tourist>() {
        return Err(ToolError::new(Code::Conflict, "Se está paseando de turista: no hay partida que cambiar"));
    }
    if when == When::Running && world.get_resource::<Paused>().is_some_and(|p| p.active) {
        return Err(ToolError::new(Code::Paused, "El juego está en pausa y esto lo hace la simulación: hay que cerrar el menú"));
    }
    Ok(())
}

// ------------------------------------------------------------------ lo común

/// Coordenadas que se admiten (m). Si caen en el mapa lo dice la ciudad.
const FAR_M: f64 = 100_000.0;
const METERS: Kind = Kind::Number { min: -FAR_M, max: FAR_M };
const DEGREES: Kind = Kind::Number { min: -360.0, max: 360.0 };
const ID: Kind = Kind::Text { max: 24 };

/// Quien juega, a pie o al volante.
#[derive(Debug, Clone, Copy)]
struct Me {
    player: Entity,
    car: Option<Entity>,
    /// Los pies o, si conduce, el centro del coche.
    at: Vec3,
}

fn me(world: &mut World) -> Result<Me, ToolError> {
    let car = world.get_resource::<Driving>().and_then(|d| d.0);
    let mut players = world.query_filtered::<(Entity, &Transform), With<PlayerCharacter>>();
    let (player, at) = players.single(world).map(|(e, t)| (e, t.translation)).map_err(|_| ToolError::new(Code::NoGame, "Quien juega aún no está en la ciudad"))?;
    let car_at = car.and_then(|c| world.get::<Transform>(c)).map(|t| t.translation);
    Ok(Me { player, car, at: car_at.unwrap_or(at - Vec3::Y * FLOAT_HEIGHT_M) })
}

/// Corre un sistema ahora mismo. Solo falla si al juego le falta una pieza.
fn now<T: IntoSystem<(), Out, M>, Out, M>(world: &mut World, system: T) -> Result<Out, ToolError> {
    world.run_system_once(system).map_err(|e| {
        warn!("mcp: {e}");
        ToolError::new(Code::Internal, "Al juego le falta una pieza para hacer esto")
    })
}

fn missing(what: &str) -> ToolError {
    ToolError::new(Code::Unsupported, format!("Ahora mismo no hay {what} en el juego"))
}

/// Un recurso que tiene que estar.
fn need<'w, R: Resource<Mutability = bevy::ecs::component::Mutable>>(world: &'w mut World, what: &str) -> Result<Mut<'w, R>, ToolError> {
    world.get_resource_mut::<R>().ok_or_else(|| missing(what))
}

fn id(e: Entity) -> String {
    e.to_bits().to_string()
}

/// La entidad de un identificador, si sigue existiendo.
fn entity(world: &World, text: &str) -> Result<Entity, ToolError> {
    let gone = || ToolError::new(Code::NotFound, "Eso ya no está: vuelve a buscarlo con find_entities");
    let bits: u64 = text.trim().parse().map_err(|_| ToolError::new(Code::InvalidParams, "Ese identificador no es de los que da find_entities"))?;
    Entity::try_from_bits(bits).filter(|e| world.get_entity(*e).is_ok()).ok_or_else(gone)
}

/// Con dos decimales: más no dicen nada y ocupan.
fn short(x: f32) -> f64 {
    (x as f64 * 100.0).round() / 100.0
}

fn point(p: Vec3) -> Value {
    json!({ "x": short(p.x), "y": short(p.y), "z": short(p.z) })
}

/// Rumbo de brújula: 0 norte (−z), 90 este (+x).
fn heading(yaw_rad: f32) -> f64 {
    short((-yaw_rad).to_degrees().rem_euclid(360.0)) % 360.0
}

fn heading_of(rotation: Quat) -> f64 {
    let f = rotation * Vec3::NEG_Z;
    heading((-f.x).atan2(-f.z))
}

/// Giro (rad) de un rumbo de brújula.
fn yaw_rad(degrees: f32) -> f32 {
    -degrees.to_radians()
}

/// Hacia dónde se mira con ese rumbo.
fn toward(degrees: f32) -> Vec3 {
    Quat::from_rotation_y(yaw_rad(degrees)) * Vec3::NEG_Z
}

/// ¿Es parte del mapa?
fn in_world(x: f32, z: f32) -> bool {
    let c = city::current();
    c.zone_at([x, z]).is_some() || c.territory.as_ref().is_some_and(|t| t.has(tile_at(x, z)))
}

/// Hasta dónde llega el mapa: los distritos y, si lo hay, el rectángulo del municipio de alrededor, que
/// puede tener huecos.
fn extent() -> Value {
    let c = city::current();
    let around = c.territory.as_ref().and_then(|t| {
        let (lo, hi) = t.tiles().fold(None, |b: Option<(IVec2, IVec2)>, (x, z)| {
            let p = IVec2::new(x, z);
            Some(b.map_or((p, p), |(lo, hi)| (lo.min(p), hi.max(p))))
        })?;
        let (lo, hi) = (lo.as_vec2() * TILE_M, (hi + 1).as_vec2() * TILE_M);
        Some([lo.x, lo.y, hi.x, hi.y])
    });
    json!({ "districts": c.zones.iter().map(|z| z.rect()).collect::<Vec<_>>(), "around": around })
}

/// `x`, `z` y, si se manda, `y`: un sitio de la ciudad, con los pies en el suelo si no se dice altura.
fn place(args: &Args) -> Result<Vec3, ToolError> {
    let (x, z) = (args.number("x").unwrap_or_default(), args.number("z").unwrap_or_default());
    if !in_world(x, z) {
        return Err(ToolError::new(Code::OutOfBounds, "Ese punto cae fuera del mapa").with(extent()));
    }
    let Some(y) = args.number("y") else { return Ok(city::spot([x, z], 0.0)) };
    // Donde hay dos suelos, el que toque por la altura.
    let floor = city::ground(Vec3::new(x, y, z));
    if y < floor - 0.5 || y > floor + TALLEST_M {
        let details = json!({ "ground": short(floor), "highest": short(floor + TALLEST_M) });
        return Err(ToolError::new(Code::OutOfBounds, "Esa altura está bajo tierra o demasiado arriba").with(details));
    }
    Ok(Vec3::new(x, y.max(floor), z))
}

/// ¿Está montada la ciudad en `at`? No basta con que haya suelo: está siempre, también sin casas encima.
fn built(world: &World, at: Vec3) -> Result<(), ToolError> {
    let zone = city::current().zone_at([at.x, at.z]);
    let awake = zone.is_none_or(|z| world.get_resource::<Districts>().is_none_or(|d| d.is_awake(z)));
    if awake && world.get_resource::<Outskirts>().is_none_or(|o| o.is_solid(at)) {
        return Ok(());
    }
    Err(ToolError::new(Code::NotLoaded, "Ese sitio no está cargado: hay que acercar antes a quien juega"))
}

/// Lo más alto que se puede poner algo sobre el suelo (m).
const TALLEST_M: f32 = 300.0;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_tool_is_well_described() {
        let names: Vec<&str> = all().map(|t| t.name).collect();
        for t in all() {
            assert_eq!(names.iter().filter(|n| **n == t.name).count(), 1, "{} está dos veces", t.name);
            assert!(t.name.chars().all(|c| c.is_ascii_lowercase() || c == '_'), "{}", t.name);
            assert!(t.about.len() > 20 && t.params.iter().all(|p| p.about.len() > 3), "{} no se explica", t.name);
            assert_eq!(t.level == McpLevel::Read, t.effect == Effect::Read, "{}: solo lo que no cambia nada va en lectura", t.name);
            let d = t.describe();
            assert_eq!(d["inputSchema"]["additionalProperties"], json!(false));
            assert_eq!(d["annotations"]["readOnlyHint"], json!(t.effect == Effect::Read));
        }
    }

    /// `docs/MCP.md` es lo que lee quien lo usa: mismas herramientas, mismos parámetros y mismo nivel.
    #[test]
    fn the_guide_tells_every_tool() {
        let guide = include_str!("../../../../docs/MCP.md").replace("\r\n", "\n");
        let (now, later) = guide.split_once("## Próximas herramientas").unwrap();
        for t in all() {
            let title = match t.level {
                McpLevel::Read => "\n### Lectura\n",
                McpLevel::Player => "\n### Jugador\n",
                McpLevel::World => "\n### Mundo\n",
                McpLevel::Admin => "\n### Administrador\n",
            };
            let section = now.split_once(title).unwrap().1.split("\n### ").next().unwrap();
            let start = format!("| `{}` |", t.name);
            let row = section.lines().find(|l| l.starts_with(&start)).unwrap_or_else(|| panic!("falta {} en su nivel", t.name));
            let cell = row.split('|').nth(2).unwrap();
            for p in t.params {
                let name = format!("`{}{}`", p.name, if p.required { "" } else { "?" });
                assert!(cell.contains(&name), "{}: falta {name}", t.name);
            }
            assert!(!later.contains(&format!("`{}`,", t.name)) && !later.contains(&start), "{} ya está hecha", t.name);
        }
    }

    #[test]
    fn headings_are_like_a_compass() {
        for (deg, dir) in [(0.0, Vec3::NEG_Z), (90.0, Vec3::X), (180.0, Vec3::Z), (270.0, Vec3::NEG_X), (-90.0, Vec3::NEG_X)] {
            assert!(toward(deg).distance(dir) < 1e-5, "{deg}");
            let back = heading(yaw_rad(deg));
            assert!((back - (deg as f64).rem_euclid(360.0)).abs() < 0.02, "{deg}: {back}");
            assert!((heading_of(Quat::from_rotation_y(yaw_rad(deg))) - back).abs() < 0.02, "{deg}");
        }
    }

    #[test]
    fn identifiers_come_back_and_old_ones_are_refused() {
        let mut world = World::new();
        let e = world.spawn_empty().id();
        assert_eq!(entity(&world, &id(e)), Ok(e));
        world.despawn(e);
        assert_eq!(entity(&world, &id(e)).unwrap_err().code, Code::NotFound);
        world.spawn_empty();
        assert_eq!(entity(&world, &id(e)).unwrap_err().code, Code::NotFound, "otro en el mismo hueco no es el mismo");
        for bad in ["", "coche", "-1", "1.5", "99999999999999999999"] {
            assert_eq!(entity(&world, bad).unwrap_err().code, Code::InvalidParams, "{bad}");
        }
    }

    #[test]
    fn each_tool_waits_for_its_moment() {
        let mut world = World::new();
        assert_eq!(mode(&world), "jugando");
        let mut menu = Menu::default();
        menu.open(crate::menu::Screen::Title);
        world.insert_resource(menu);
        assert_eq!(allowed_now(&world, When::Always), Ok(()));
        assert_eq!(allowed_now(&world, When::InGame).unwrap_err().code, Code::NoGame);
        world.insert_resource(Menu::default());
        world.insert_resource(Paused { active: true });
        assert_eq!((mode(&world), allowed_now(&world, When::Playing)), ("pausa", Ok(())));
        assert_eq!(allowed_now(&world, When::Running).unwrap_err().code, Code::Paused);
        world.insert_resource(Paused::default());
        world.init_resource::<Tourist>();
        assert_eq!((mode(&world), allowed_now(&world, When::InGame)), ("turista", Ok(())));
        assert_eq!(allowed_now(&world, When::Playing).unwrap_err().code, Code::Conflict);
    }
}
