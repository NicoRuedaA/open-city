//! Lo que cambia a quien juega: dónde está, vida, dinero, armas, estrellas y cámara.

use super::super::commands::Success;
use super::*;
use crate::hud::{PlayerHealth, Wallet, MAX_ARMOR, MAX_HEALTH};
use crate::player::{CameraMode, MainCamera, PlayerVisualRoot};
use crate::pursuit::Escape;
use crate::quality::Quality;
use crate::radio::{Radio, RadioRequest};
use crate::respawn::free_spot;
use crate::settings::Settings;
use crate::wanted::{set_level, PendingReports};
use crate::weapon::{Ammo, GripState, WeaponKind, MAX_RESERVE};
use crate::witness::Alert;
use avian3d::prelude::{LinearVelocity, SpatialQuery};
use city_stream::{ActiveChunks, Debris, Districts, LayerTagged, LoadedParcels, ParcelCatalog, ParcelLayerRoot};
use std::time::Instant;

const fn tool(name: &'static str, about: &'static str, effect: Effect, when: When, params: &'static [Param], run: Run) -> Tool {
    Tool { name, about, level: McpLevel::Player, effect, when, patience: QUICK, params, run }
}

const YAW: Param = Param::optional("yaw", DEGREES, "Rumbo de brújula (grados): 0 norte, 90 este. De serie, el que lleve.");
const PITCH: Param = Param::optional("pitch", Kind::Number { min: -68.0, max: 51.0 }, "Inclinación de la cámara (grados): positivo, hacia arriba.");
const WEAPONS: &[&str] = &["launcher", "rifle", "pistol", "sniper"];

pub(super) static TOOLS: &[Tool] = &[
    Tool {
        patience: SLOW,
        ..tool(
            "teleport_player",
            "Lleva a quien juega a un punto de la ciudad, espera a que se cargue y devuelve dónde ha quedado. Sin y, a ras de suelo; si cae dentro de algo, se aparta al hueco más cercano. Conduciendo va también el coche, y entonces el destino tiene que estar cargado.",
            Effect::Set,
            When::InGame,
            &[
                Param::needed("x", METERS, "Metros hacia el este."),
                Param::needed("z", METERS, "Metros hacia el sur."),
                Param::optional("y", METERS, "Altura de los pies (m). Desde muy arriba, la caída hace daño."),
                YAW,
                PITCH,
            ],
            teleport_player,
        )
    },
    tool(
        "set_player_health",
        "Pone la vida o el chaleco de quien juega. La vida se recupera sola a los 7 segundos sin daño.",
        Effect::Set,
        When::Playing,
        &[
            Param::optional("hp", Kind::Number { min: 1.0, max: MAX_HEALTH as f64 }, "Vida, de 1 a 100. Para volver a empezar está respawn_player."),
            Param::optional("armor", Kind::Number { min: 0.0, max: MAX_ARMOR as f64 }, "Chaleco, de 0 a 100."),
        ],
        set_player_health,
    ),
    tool(
        "set_money",
        "Cambia el dinero: set lo deja en esa cantidad y add suma, o resta si es negativa. Si el resultado no cabe, no cambia nada.",
        Effect::Add,
        When::Playing,
        &[
            Param::needed("mode", Kind::Choice(&["set", "add"]), "Dejarlo en esa cantidad o sumarla."),
            Param::needed("amount", Kind::Integer { min: -(u32::MAX as i64), max: u32::MAX as i64 }, "Dólares."),
        ],
        set_money,
    ),
    tool(
        "set_wanted_level",
        "Pone las estrellas de búsqueda, de 0 a 5, en el sitio en el que está quien juega. Con 0 también se olvidan las llamadas en camino y la policía se va. No se puede durante el encargo de aguantar, que las fija.",
        Effect::Set,
        When::Playing,
        &[Param::needed("level", Kind::Integer { min: 0, max: 5 }, "Estrellas.")],
        set_wanted_level,
    ),
    tool(
        "give_weapon",
        "Da un arma con sus balas y la pone en la mano. Sin decir balas, el cargador lleno y cuatro cargadores más, o los que ya hubiera si son más.",
        Effect::Set,
        When::Playing,
        &[
            Param::needed("weapon", Kind::Choice(WEAPONS), "Lanzamisiles, rifle, pistola o francotirador."),
            Param::optional("ammo", Kind::Integer { min: 0, max: 30 }, "Balas en el cargador: como mucho 1, 30, 12 y 5."),
            Param::optional("reserve", Kind::Integer { min: 0, max: MAX_RESERVE as i64 }, "Balas de reserva."),
            Param::optional("equip", Kind::Flag, "Ponerla en la mano. De serie, true."),
        ],
        give_weapon,
    ),
    tool(
        "respawn_player",
        "Vuelve a empezar como al morir: a pie, en el punto de partida, con la vida entera y sin policía. Se pierde el encargo en marcha. Lo demás se conserva.",
        Effect::Destroy,
        When::Running,
        &[],
        respawn_player,
    ),
    tool("set_quality", "Cambia la calidad de la imagen. Se guarda en los ajustes de quien juega.", Effect::Set, When::Always, &[Param::needed("quality", Kind::Choice(&["baja", "media", "alta"]), "Calidad de la imagen.")], set_quality),
    tool(
        "set_camera",
        "Orienta la cámara o cambia entre la de siempre (third_person) y la libre (free), en la que no se anda. Conduciendo, la cámara vuelve sola detrás del coche.",
        Effect::Set,
        When::InGame,
        &[YAW, PITCH, Param::optional("mode", Kind::Choice(&["third_person", "free"]), "Cámara detrás de quien juega, o libre.")],
        set_camera,
    ),
    tool(
        "set_radio",
        "Pone una emisora en la radio del coche, la apaga o pasa de canción. Solo conduciendo. Las que hay están en radio, en get_state.",
        Effect::Add,
        When::Running,
        &[Param::optional("station", Kind::Text { max: 40 }, "El id de una emisora, u off para apagarla."), Param::optional("next_song", Kind::Flag, "true: pasar a la canción siguiente.")],
        set_radio,
    ),
];

/// Un minijuego o el periódico llevan ellos la cámara y a quien juega.
fn not_busy(world: &World) -> Result<(), ToolError> {
    match world.get_resource::<CameraMode>() {
        Some(CameraMode::Minigame | CameraMode::Reading) => Err(ToolError::new(Code::Conflict, "Hay un minijuego o un periódico abierto: hay que salir de él")),
        _ => Ok(()),
    }
}

fn look(world: &mut World, args: &Args) {
    for mut c in world.query::<&mut MainCamera>().iter_mut(world) {
        if let Some(y) = args.number("yaw") {
            c.yaw = yaw_rad(y);
        }
        if let Some(p) = args.number("pitch") {
            c.pitch = p.to_radians();
        }
    }
}

/// ¿Está ya puesto lo de alrededor? Lo mismo que se espera al empezar a jugar.
fn is_loaded(world: &mut World) -> bool {
    let tagged = world.query_filtered::<(), (With<ParcelLayerRoot>, Without<LayerTagged>)>().iter(world).next().is_none();
    let districts = world.get_resource::<Districts>().is_none_or(|d| d.settled() && d.wanted().is_empty());
    let (catalog, active, loaded) = (world.get_resource::<ParcelCatalog>(), world.get_resource::<ActiveChunks>(), world.get_resource::<LoadedParcels>());
    let parcels = match (catalog, active, loaded) {
        (Some(c), Some(a), Some(l)) => c.0.iter().all(|(id, e)| !a.0.contains(&e.placement.owner_chunk()) || l.0.contains_key(id)),
        _ => true,
    };
    tagged && districts && parcels && me(world).is_ok_and(|me| built(world, me.at).is_ok())
}

/// Fotogramas para que la física y la carga se enteren del salto, y lo que se espera a lo demás.
const NOTICE_FRAMES: u32 = 4;
const LOAD_FOR: Duration = Duration::from_secs(5);

fn teleport_player(world: &mut World, args: &Args) -> Result<Step, ToolError> {
    not_busy(world)?;
    let (me, to) = (me(world)?, place(args)?);
    if let Some(car) = me.car {
        super::vehicles::put(world, car, to, args.number("yaw"))?;
    } else {
        let feet = to + Vec3::Y * (FLOAT_HEIGHT_M + 0.02);
        if let Some(mut t) = world.get_mut::<Transform>(me.player) {
            t.translation = feet;
        }
        if let Some(mut v) = world.get_mut::<LinearVelocity>(me.player) {
            v.0 = Vec3::ZERO;
        }
        if let Some(y) = args.number("yaw") {
            world.query::<&mut PlayerVisualRoot>().iter_mut(world).for_each(|mut v| v.face(toward(y)));
        }
    }
    look(world, args);
    let (start, mut frames) = (Instant::now(), 0);
    Ok(Step::Wait(Box::new(move |world| {
        frames += 1;
        let paused = mode(world) == "pausa";
        let loaded = !paused && is_loaded(world);
        // En pausa la ciudad no se carga: se dice dónde está y ya se colocará.
        if !paused && (frames < NOTICE_FRAMES || (!loaded && start.elapsed() < LOAD_FOR)) {
            return None;
        }
        if !paused && me.car.is_none() {
            let done = now(world, |spatial: SpatialQuery, debris: Query<(), With<Debris>>, mut player: Query<(Entity, &mut Transform), With<PlayerCharacter>>| {
                let Ok((e, mut t)) = player.single_mut() else { return };
                if let Some(at) = free_spot(&spatial, e, t.translation, |e| debris.contains(e)) {
                    t.translation = at;
                }
            });
            if let Err(e) = done {
                return Some(Err(e));
            }
        }
        Some(self::me(world).map(|me| {
            let data = json!({ "position": point(me.at), "asked": point(to), "off_by": short(me.at.with_y(0.0).distance(to.with_y(0.0))), "in_vehicle": me.car.map(id), "loaded": loaded });
            Success::new(data, if paused { "Ya está allí; la ciudad se cargará al quitar la pausa" } else if loaded { "Ya está allí" } else { "Ya está allí; aún se está cargando lo de alrededor" })
        }))
    })))
}

fn health(world: &World) -> Value {
    world.get_resource::<PlayerHealth>().map(|h| json!({ "hp": short(h.hp), "armor": short(h.armor) })).into()
}

fn set_player_health(world: &mut World, args: &Args) -> Result<Step, ToolError> {
    let (hp, armor) = (args.number("hp"), args.number("armor"));
    if hp.is_none() && armor.is_none() {
        return Err(ToolError::new(Code::InvalidParams, "Falta «hp» o «armor»"));
    }
    let mut h = need::<PlayerHealth>(world, "vida")?;
    if let Some(hp) = hp {
        h.hp = hp;
        // Sin recuperarse al momento: cuenta desde ahora.
        h.since_damage_s = if hp < MAX_HEALTH { 0.0 } else { h.since_damage_s };
    }
    if let Some(a) = armor {
        h.armor = a;
    }
    Ok(Success::new(health(world), "Hecho").into())
}

fn set_money(world: &mut World, args: &Args) -> Result<Step, ToolError> {
    let amount = args.integer("amount").unwrap_or_default();
    let mut wallet = need::<Wallet>(world, "dinero")?;
    let before = wallet.0;
    let total = if args.text("mode") == Some("add") { before as i64 + amount } else { amount };
    wallet.0 = u32::try_from(total).map_err(|_| ToolError::new(Code::InvalidParams, format!("No puede quedar en {total}: tiene que estar entre 0 y {}", u32::MAX)).with(json!({ "money": before })))?;
    Ok(Success::new(json!({ "money": total, "before": before }), format!("Ahora hay ${total}")).into())
}

/// Estrellas que fija un encargo: no se tocan.
pub(super) fn stars_are_free(world: &World) -> Result<(), ToolError> {
    if world.get_resource::<Escape>().is_some_and(|e| e.held) {
        return Err(ToolError::new(Code::Conflict, "El encargo en marcha fija las estrellas: hay que acabarlo o dejarlo con cancel_job"));
    }
    Ok(())
}

pub(super) fn set_stars(world: &mut World, level: u8, at: Vec3) -> Result<(), ToolError> {
    now(world, move |mut alert: ResMut<Alert>, mut pending: ResMut<PendingReports>| set_level(&mut alert, &mut pending, level, at))
}

fn set_wanted_level(world: &mut World, args: &Args) -> Result<Step, ToolError> {
    stars_are_free(world)?;
    let (level, at) = (args.integer("level").unwrap_or_default() as u8, me(world)?.at);
    set_stars(world, level, at)?;
    let data = super::read::wanted(world)?;
    Ok(Success::new(data, if level == 0 { "Nadie te busca".to_owned() } else { format!("Te buscan: nivel {level}") }).into())
}

fn give_weapon(world: &mut World, args: &Args) -> Result<Step, ToolError> {
    let kind = args.text("weapon").and_then(WeaponKind::from_name).ok_or_else(|| ToolError::new(Code::InvalidParams, "Esa arma no existe"))?;
    let (mag, most) = (args.integer("ammo").map(|n| n as u32), kind.magazine());
    if mag.is_some_and(|n| n > most) {
        return Err(ToolError::new(Code::InvalidParams, format!("En el cargador de esa arma caben {most}")));
    }
    let mut ammo = need::<Ammo>(world, "armas")?;
    let i = kind.index();
    ammo.owned[i] = true;
    ammo.mag[i] = mag.unwrap_or(most);
    ammo.reserve[i] = args.integer("reserve").map_or(ammo.reserve[i].max(most * 4), |n| n as u32).min(MAX_RESERVE);
    // Una recarga a medias pondría otras balas.
    if ammo.reloading.is_some_and(|r| r.0 == kind) {
        ammo.reloading = None;
    }
    if args.flag("equip").unwrap_or(true) {
        let mut grip = need::<GripState>(world, "armas")?;
        (grip.kind, grip.unarmed) = (kind, false);
    }
    Ok(Success::new(super::read::weapons(world)?, format!("{}: hecho", kind.short_label())).into())
}

fn respawn_player(world: &mut World, _: &Args) -> Result<Step, ToolError> {
    not_busy(world)?;
    me(world)?;
    // Lo hace la propia vida al acabarse: así pasa todo lo que pasa al morir.
    need::<PlayerHealth>(world, "vida")?.hp = 0.0;
    let mut frames = 0;
    Ok(Step::Wait(Box::new(move |world| {
        frames += 1;
        let alive = world.get_resource::<PlayerHealth>().is_some_and(|h| h.hp > 0.0);
        if !alive || frames < 3 {
            return None;
        }
        Some(self::me(world).map(|me| Success::new(json!({ "position": point(me.at), "health": health(world) }), "Vuelve a empezar")))
    })))
}

fn set_quality(world: &mut World, args: &Args) -> Result<Step, ToolError> {
    let quality = args.text("quality").and_then(Quality::from_key).ok_or_else(|| ToolError::new(Code::InvalidParams, "Esa calidad no existe"))?;
    let mut settings = need::<Settings>(world, "ajustes")?;
    settings.quality = quality;
    Ok(Success::new(json!({ "quality": quality.key() }), format!("Calidad {}", quality.label().to_lowercase())).into())
}

fn set_camera(world: &mut World, args: &Args) -> Result<Step, ToolError> {
    if !["yaw", "pitch", "mode"].iter().any(|k| args.has(k)) {
        return Err(ToolError::new(Code::InvalidParams, "Falta «yaw», «pitch» o «mode»"));
    }
    not_busy(world)?;
    if let Some(m) = args.text("mode") {
        *need::<CameraMode>(world, "cámara")? = if m == "free" { CameraMode::Fly } else { CameraMode::ThirdPerson };
    }
    look(world, args);
    let free = world.get_resource::<CameraMode>() == Some(&CameraMode::Fly);
    let data = world.query::<&MainCamera>().iter(world).next().map(|c| json!({ "heading": heading(c.yaw), "pitch": short(c.pitch.to_degrees()), "mode": if free { "free" } else { "third_person" } }));
    data.map(|d| Success::new(d, "Cámara puesta").into()).ok_or_else(|| missing("cámara"))
}

/// Fotogramas que se espera a que la radio haga lo pedido.
const FRAMES: u32 = 10;

fn set_radio(world: &mut World, args: &Args) -> Result<Step, ToolError> {
    let skip = args.flag("next_song").unwrap_or(false);
    let ask = match (args.text("station").map(str::trim), skip) {
        (Some("off"), false) => RadioRequest::Off,
        (Some(id), false) => RadioRequest::Station(id.to_owned()),
        (None, true) => RadioRequest::Skip,
        _ => return Err(ToolError::new(Code::InvalidParams, "Manda «station» o «next_song: true», uno de los dos")),
    };
    let Some(car) = me(world)?.car else { return Err(ToolError::new(Code::Conflict, "Vas a pie: la radio es la del coche")) };
    let radio = world.get_resource::<Radio>().filter(|r| r.stations().next().is_some()).ok_or_else(|| missing("emisoras"))?;
    if let RadioRequest::Station(id) = &ask
        && !radio.stations().any(|s| s.0 == id)
    {
        return Err(ToolError::new(Code::NotFound, "Esa emisora no está").with(json!({ "stations": super::read::stations(radio) })));
    }
    let (mut ask, mut frames) = (Some(ask), 0);
    Ok(Step::Wait(Box::new(move |world| {
        frames += 1;
        // Recién subido, la radio tarda un fotograma en enterarse de en qué coche va.
        let (here, on) = world.get_resource::<Radio>().map_or((false, false), |r| (r.car() == Some(car), r.playing().is_some()));
        if here && ask == Some(RadioRequest::Skip) && !on {
            return Some(Err(ToolError::new(Code::Conflict, "La radio está apagada: pon antes una emisora")));
        }
        if here && let Some(ask) = ask.take() {
            world.insert_resource(ask);
            return None;
        }
        if ask.is_none() && !world.contains_resource::<RadioRequest>() {
            let data = super::read::radio(world);
            return Some(Ok(Success::new(data, if on { "Radio puesta" } else { "Radio apagada" })));
        }
        if frames < FRAMES {
            return None;
        }
        world.remove_resource::<RadioRequest>();
        Some(Err(ToolError::new(Code::Conflict, "La radio de ese coche no funciona")))
    })))
}
