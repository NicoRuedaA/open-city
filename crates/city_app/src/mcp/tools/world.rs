//! Lo que cambia la ciudad: hora, lluvia, policía, gente, encargos y la partida guardada.

use super::super::commands::Success;
use super::player::{set_stars, stars_are_free};
use super::*;
use crate::hud::Clock;
use crate::missions::{Job, JobRequest, Mission};
use crate::player::Notice;
use crate::rocketbox::{stroll, stroll_radius, Strolling};
use crate::savegame::{LoadGameRequest, SaveGameRequest, SaveOutcome};
use crate::weather::Front;
use crate::witness::Alert;
use avian3d::prelude::{Collider, SpatialQuery, SpatialQueryFilter};
use city_render::weather::Ambience;

/// Personas del servidor que puede haber a la vez.
pub const MAX_PEOPLE: usize = 40;
/// Más lejos de quien juega que esto (m) no se saca a nadie: no se vería.
const PEOPLE_WITHIN_M: f32 = 200.0;

const fn tool(name: &'static str, about: &'static str, effect: Effect, when: When, params: &'static [Param], run: Run) -> Tool {
    Tool { name, about, level: McpLevel::World, effect, when, patience: QUICK, params, run }
}

const JOBS: &[&str] = &["delivery", "race", "survive"];

pub(super) static TOOLS: &[Tool] = &[
    tool(
        "set_clock",
        "Pone el reloj del juego a una hora. Con ella anochece y amanece. Sigue corriendo a un minuto por segundo.",
        Effect::Set,
        When::InGame,
        &[Param::needed("hour", Kind::Integer { min: 0, max: 23 }, "Hora."), Param::optional("minute", Kind::Integer { min: 0, max: 59 }, "Minutos. De serie, 0.")],
        set_clock,
    ),
    tool(
        "set_weather",
        "Hace que llueva o que escampe. De serie cambia de golpe; con now en false, poco a poco. Pasado un rato, el tiempo vuelve a cambiar solo.",
        Effect::Set,
        When::InGame,
        &[Param::needed("rain", Kind::Flag, "true: lluvia; false: seco."), Param::optional("now", Kind::Flag, "De golpe. De serie, true.")],
        set_weather,
    ),
    Tool { patience: SLOW, ..tool("save_game", "Guarda la partida, encima de la que hubiera, y espera a que esté escrita.", Effect::Destroy, When::Playing, &[], save_game) },
    Tool { patience: SLOW, ..tool("load_game", "Carga la partida guardada, también desde la pantalla de inicio. Lo que no se haya guardado se pierde.", Effect::Destroy, When::Always, &[], load_game) },
    tool("clear_police", "Quita las estrellas y retira al momento a los agentes y patrullas de la calle.", Effect::Set, When::Running, &[], clear_police),
    tool(
        "dispatch_police",
        "Manda a la policía a un punto, como si alguien hubiera llamado desde allí. Si hay menos estrellas que las pedidas, las sube. Acude en coche: tarda en llegar.",
        Effect::Set,
        When::Running,
        &[
            Param::optional("x", METERS, "Metros hacia el este. Sin punto, donde esté quien juega."),
            Param::optional("z", METERS, "Metros hacia el sur. Va junto con x."),
            Param::optional("level", Kind::Integer { min: 1, max: 5 }, "Estrellas como poco. De serie, 1."),
        ],
        dispatch_police,
    ),
    tool(
        "spawn_pedestrian",
        "Saca gente que pasea dando vueltas alrededor de un punto, a menos de 200 m de quien juega. Como mucho, 40 a la vez.",
        Effect::Add,
        When::Playing,
        &[Param::needed("x", METERS, "Metros hacia el este."), Param::needed("z", METERS, "Metros hacia el sur."), Param::optional("count", Kind::Integer { min: 1, max: 20 }, "Cuántas personas. De serie, 1.")],
        spawn_pedestrian,
    ),
    tool("start_job", "Empieza un encargo sin tener que ir a donde lo dan. No se puede con otro en marcha ni con la policía detrás, y race pide ir en un vehículo.", Effect::Add, When::Running, &[Param::needed("job", Kind::Choice(JOBS), "Reparto, contrarreloj o aguantar.")], start_job),
    tool("cancel_job", "Deja el encargo en marcha: se pierde sin cobrar.", Effect::Destroy, When::Running, &[], cancel_job),
    tool("show_notice", "Enseña un aviso corto a quien juega, abajo a la izquierda, durante tres segundos.", Effect::Add, When::InGame, &[Param::needed("text", Kind::Text { max: 120 }, "Lo que dice, en una línea.")], show_notice),
];

fn set_clock(world: &mut World, args: &Args) -> Result<Step, ToolError> {
    let (hour, minute) = (args.integer("hour").unwrap_or_default(), args.integer("minute").unwrap_or_default());
    need::<Clock>(world, "reloj")?.0 = (hour * 3600 + minute * 60) as f32;
    Ok(Success::new(super::read::clock(world), format!("Son las {hour:02}:{minute:02}")).into())
}

fn set_weather(world: &mut World, args: &Args) -> Result<Step, ToolError> {
    let raining = args.flag("rain").unwrap_or_default();
    let mut front = need::<Front>(world, "tiempo")?;
    front.turn(raining);
    if args.flag("now").unwrap_or(true) {
        let mut sky = need::<Ambience>(world, "tiempo")?;
        let all = f32::from(u8::from(raining));
        (sky.clouds, sky.rain, sky.wet) = (all, all, all);
    }
    Ok(Success::new(super::read::weather(world), if raining { "Llueve" } else { "Escampa" }).into())
}

/// Espera a que el juego diga cómo ha acabado de guardar o de cargar.
fn outcome(world: &mut World, loading: bool) -> Result<Step, ToolError> {
    let mut read = world.get_resource::<Messages<SaveOutcome>>().ok_or_else(|| missing("partidas guardadas"))?.get_cursor_current();
    Ok(Step::Wait(Box::new(move |world| {
        let done = read.read(world.get_resource::<Messages<SaveOutcome>>()?).find(|o| o.loaded == loading).cloned()?;
        if !done.ok {
            return Some(Err(ToolError::new(Code::Internal, done.text)));
        }
        let at = me(world).map(|m| point(m.at)).unwrap_or(Value::Null);
        Some(Ok(Success::new(json!({ "position": at }), done.text)))
    })))
}

fn save_game(world: &mut World, _: &Args) -> Result<Step, ToolError> {
    let wait = outcome(world, false)?;
    world.write_message(SaveGameRequest);
    Ok(wait)
}

fn load_game(world: &mut World, _: &Args) -> Result<Step, ToolError> {
    if world.contains_resource::<Tourist>() {
        return Err(ToolError::new(Code::Conflict, "De turista no se cargan partidas"));
    }
    if !crate::savegame::exists() {
        return Err(ToolError::new(Code::NotFound, "No hay ninguna partida guardada que se pueda cargar"));
    }
    let wait = outcome(world, true)?;
    world.write_message(LoadGameRequest);
    Ok(wait)
}

// ------------------------------------------------------------------ policía y gente

fn clear_police(world: &mut World, _: &Args) -> Result<Step, ToolError> {
    stars_are_free(world)?;
    let at = me(world)?.at;
    set_stars(world, 0, at)?;
    let (agents, cars) = now(world, crate::police::clear_out)?;
    Ok(Success::new(json!({ "level": 0, "agents_removed": agents, "patrol_cars_removed": cars }), "La policía se ha ido").into())
}

fn dispatch_police(world: &mut World, args: &Args) -> Result<Step, ToolError> {
    stars_are_free(world)?;
    let at = match (args.has("x"), args.has("z")) {
        (true, true) => place(args)?,
        (false, false) => me(world)?.at,
        _ => return Err(ToolError::new(Code::InvalidParams, "x y z van juntos: falta uno de los dos")),
    };
    let least = args.integer("level").unwrap_or(1) as u8;
    let level = world.get_resource::<Alert>().ok_or_else(|| missing("policía"))?.0.level.max(least);
    set_stars(world, level, at)?;
    let data = super::read::wanted(world)?;
    Ok(Success::new(data, format!("La policía va hacia allí: nivel {level}")).into())
}

fn spawn_pedestrian(world: &mut World, args: &Args) -> Result<Step, ToolError> {
    let (at, count) = (place(args)?, args.integer("count").unwrap_or(1) as usize);
    let far = me(world)?.at.with_y(0.0).distance(at.with_y(0.0));
    if far > PEOPLE_WITHIN_M {
        return Err(ToolError::new(Code::NotLoaded, format!("Está a {far:.0} m de quien juega: como mucho, {PEOPLE_WITHIN_M:.0}")));
    }
    built(world, at)?;
    let here = me(world)?;
    // Los que se han quedado lejos ya no se ven: dejan sitio a los nuevos.
    let gone: Vec<Entity> = world.query_filtered::<(Entity, &Transform), With<Strolling>>().iter(world).filter(|(_, t)| t.translation.distance(here.at) > 1.5 * PEOPLE_WITHIN_M).map(|(e, _)| e).collect();
    for e in gone {
        world.despawn(e);
    }
    let out = world.query_filtered::<(), With<Strolling>>().iter(world).count();
    if out + count > MAX_PEOPLE {
        return Err(ToolError::new(Code::Conflict, format!("Ya hay {out} personas de este servidor y caben {MAX_PEOPLE}")));
    }
    let around = stroll_radius(count) + 0.4;
    let (floor, free) = now(world, move |spatial: SpatialQuery| {
        let filter = SpatialQueryFilter::from_excluded_entities([here.player]);
        let floor = spatial.cast_ray(at + Vec3::Y * 1.5, Dir3::NEG_Y, 4.0, true, &filter).map(|h| 1.5 - h.distance);
        // Por encima del bordillo y de las cuestas.
        (floor, spatial.shape_intersections(&Collider::cylinder(around, 1.0), at + Vec3::Y * 1.2, Quat::IDENTITY, &filter).is_empty())
    })?;
    let lift = floor.ok_or_else(|| ToolError::new(Code::NotLoaded, "Ese sitio no está cargado: hay que acercar antes a quien juega"))?;
    if !free {
        return Err(ToolError::new(Code::Conflict, format!("Hacen falta {around:.1} m libres alrededor para que paseen: prueba un sitio más abierto")));
    }
    let people = stroll(world, at, count, lift).ok_or_else(|| ToolError::new(Code::NotLoaded, "La gente aún se está cargando"))?;
    let ids: Vec<String> = people.into_iter().map(id).collect();
    Ok(Success::new(json!({ "ids": ids, "position": point(at) }), format!("{count} de paseo")).into())
}

// ------------------------------------------------------------------ encargos

/// Fotogramas que se espera a que el juego lo empiece o lo dé por acabado.
const FRAMES: u32 = 10;

fn start_job(world: &mut World, args: &Args) -> Result<Step, ToolError> {
    let job = match args.text("job") {
        Some("delivery") => Job::Delivery,
        Some("race") => Job::Race,
        _ => Job::Survive,
    };
    let conflict = |why: &str| Err(ToolError::new(Code::Conflict, why));
    let me = me(world)?;
    if job.place().is_none() {
        return Err(ToolError::new(Code::Unsupported, "En esta ciudad no hay ese encargo"));
    }
    if world.get_resource::<Mission>().ok_or_else(|| missing("encargos"))?.0.is_some() {
        return conflict("Ya hay un encargo en marcha: hay que acabarlo o dejarlo con cancel_job");
    }
    if world.get_resource::<Alert>().is_some_and(|a| a.0.level > 0) {
        return conflict("Con la policía detrás nadie da trabajo");
    }
    if job == Job::Race && me.car.is_none() {
        return conflict("La contrarreloj se hace en un vehículo: súbete antes con enter_vehicle");
    }
    world.insert_resource(JobRequest(job));
    let mut frames = 0;
    Ok(Step::Wait(Box::new(move |world| {
        frames += 1;
        let started = world.get_resource::<Mission>().is_some_and(|m| m.0.is_some());
        if !started && frames < FRAMES {
            return None;
        }
        world.remove_resource::<JobRequest>();
        Some(if started { Ok(Success::new(super::read::mission(world), "En marcha")) } else { Err(ToolError::new(Code::Conflict, "Ahora mismo no se puede empezar: no hay sitio cerca donde ponerlo")) })
    })))
}

fn cancel_job(world: &mut World, _: &Args) -> Result<Step, ToolError> {
    let mut mission = need::<Mission>(world, "encargos")?;
    let Some(m) = &mut mission.0 else { return Err(ToolError::new(Code::NotFound, "No hay ningún encargo en marcha")) };
    // Como al cargar una partida: el propio encargo recoge lo suyo.
    m.give_up();
    let mut frames = 0;
    Ok(Step::Wait(Box::new(move |world| {
        frames += 1;
        let over = world.get_resource::<Mission>().is_none_or(|m| m.0.is_none());
        (over || frames >= FRAMES).then(|| if over { Ok(Success::new(super::read::mission(world), "Encargo dejado")) } else { Err(ToolError::new(Code::Internal, "El encargo no ha acabado")) })
    })))
}

fn show_notice(world: &mut World, args: &Args) -> Result<Step, ToolError> {
    // En una línea y sin nada que no se pueda escribir.
    let text: String = args.text("text").unwrap_or_default().chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
    let text = text.trim().to_owned();
    if text.is_empty() {
        return Err(ToolError::new(Code::InvalidParams, "El aviso está vacío"));
    }
    world.write_message(Notice(text.clone())).ok_or_else(|| missing("avisos"))?;
    Ok(Success::new(json!({ "text": text }), "Aviso puesto").into())
}
