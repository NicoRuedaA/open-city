//! Lo que se puede mirar sin cambiar nada.

use super::super::commands::Success;
use super::super::protocol::VERSIONS;
use super::*;
use crate::blast::Wreck;
use crate::boarding::ENTER_RANGE_M;
use crate::doors::Doors;
use crate::driving::VehicleDamage;
use crate::hud::{Clock, PlayerHealth, Wallet};
use crate::missions::{BestLap, Job, Mission};
use crate::parcel::parcel_transform;
use crate::pedestrian::{Pedestrian, HALF_HEIGHT};
use crate::player::{MainCamera, PlayerVisualRoot};
use crate::police::{Chase, Police, PoliceCar};
use crate::pursuit::Escape;
use crate::radio::Radio;
use crate::rocketbox::RocketboxPed;
use crate::savegame::SaveData;
use crate::settings::Settings;
use crate::shop::Shop;
use crate::sound::SoundBank;
use crate::traffic::{AiCar, CarLook, CarLooks};
use crate::weapon::{Ammo, GripState, WeaponKind, MAX_RESERVE};
use crate::witness::Alert;
use avian3d::prelude::LinearVelocity;
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured};
use city_physics::vehicle::{Vehicle, VehicleSpec};
use city_render::car_models::RealCar;
use city_render::weather::Ambience;
use city_stream::{Districts, LoadedParcels};
use std::sync::mpsc::{sync_channel, TryRecvError};
use std::sync::Mutex;
use std::time::Instant;

const X: Param = Param::optional("x", METERS, "Centro de la búsqueda, hacia el este (m). Sin él, quien juega.");
const Z: Param = Param::optional("z", METERS, "Centro de la búsqueda, hacia el sur (m). Va junto con x.");
const OFFSET: Param = Param::optional("offset", Kind::Integer { min: 0, max: 100_000 }, "Cuántos saltarse, para pedir los siguientes. De serie, 0.");

const CATEGORIES: &[&str] = &["all", "vehicle", "pedestrian", "police", "parcel", "job", "door", "shop"];
/// Lo que se da en una página, si no se dice.
const PAGE: i64 = 20;
const NEAR_M: f32 = 100.0;

const fn read(name: &'static str, about: &'static str, when: When, params: &'static [Param], run: Run) -> Tool {
    Tool { name, about, level: McpLevel::Read, effect: Effect::Read, when, patience: QUICK, params, run }
}

pub(super) static TOOLS: &[Tool] = &[
    read("get_state", "Cómo está la partida: ciudad, modo, posición y rumbo de quien juega, vehículo, vida, chaleco, arma, dinero, hora, tiempo, estrellas y encargo. En la pantalla de inicio da E_NO_GAME.", When::InGame, &[], get_state),
    read(
        "find_entities",
        "Busca lo que hay cerca, de lo más cercano a lo más lejano: vehículos, peatones, policía, edificios cargados, encargos, puertas y tiendas. Los id de vehículos y personas valen para otras herramientas mientras existan.",
        When::InGame,
        &[
            Param::optional("category", Kind::Choice(CATEGORIES), "Qué buscar. De serie, all."),
            X,
            Z,
            Param::optional("radius", Kind::Number { min: 1.0, max: 5000.0 }, "Radio de la búsqueda (m). De serie, 100."),
            Param::optional("limit", Kind::Integer { min: 1, max: 100 }, "Cuántos dar como mucho. De serie, 20."),
            OFFSET,
        ],
        find_entities,
    ),
    read("get_vehicle", "Un vehículo con detalle: modelo, posición, velocidad, estado, marcha y si lo lleva el tráfico, la policía o quien juega. Sin id, el que se conduce.", When::InGame, &[Param::optional("id", ID, "El de find_entities. Sin él, el que se conduce.")], get_vehicle),
    read("get_weapons", "Las armas: cuáles se tienen, balas en el cargador y de reserva, y cuál va en la mano.", When::Playing, &[], get_weapons),
    read("get_wanted", "La búsqueda policial: estrellas, si ven a quien juega, lo cerca que está de escapar o de que lo detengan, y agentes y patrullas que hay.", When::Playing, &[], get_wanted),
    read("get_mission", "El encargo en marcha: cuál, tiempo que queda y adónde hay que ir. Si no hay ninguno, active es false.", When::Playing, &[], get_mission),
    read("list_jobs", "Los encargos de esta ciudad: dónde se dan, qué hay que hacer y qué hace falta para empezarlos.", When::InGame, &[], list_jobs),
    read(
        "list_vehicle_models",
        "Los modelos de vehículo instalados. Su id vale para spawn_vehicle.",
        When::Always,
        &[
            Param::optional("class", Kind::Choice(super::vehicles::CLASSES), "Solo los de esta clase."),
            Param::optional("limit", Kind::Integer { min: 1, max: 200 }, "Cuántos dar como mucho. De serie, 50."),
            OFFSET,
        ],
        list_vehicle_models,
    ),
    read("get_weather", "El tiempo que hace: si llueve, nubes, suelo mojado y noche, de 0 a 1, y la hora.", When::InGame, &[], |w, _| Ok(Success::new(weather(w), "El tiempo que hace").into())),
    // Nada más arrancar, un solo fotograma puede durar segundos.
    Tool { patience: SLOW, ..read("get_diagnostics", "Cómo va el juego: fotogramas por segundo medidos durante medio segundo, entidades, distritos y edificios cargados, y cuánta gente y vehículos hay.", When::Always, &[], get_diagnostics) },
    read("get_settings", "Los ajustes de quien juega. Del servidor MCP dice si tiene token, nunca cuál es.", When::Always, &[], get_settings),
    read("get_save_info", "Si hay una partida guardada que se pueda cargar y qué lleva: dinero, vida, hora, posición y cuánto hace que se guardó.", When::Always, &[], get_save_info),
    read("get_capabilities", "Qué se puede hacer con este servidor: versión, nivel actual, herramientas de cada nivel, unidades y límites.", When::Always, &[], get_capabilities),
    read("list_cities", "Las ciudades instaladas y cuál está abierta.", When::Always, &[], list_cities),
    Tool {
        patience: SLOW,
        ..read(
            "take_screenshot",
            "Hace una captura de lo que se ve en la ventana y la guarda en la carpeta capturas, junto a las partidas. Con include_image también la devuelve, a 1280 px de ancho como mucho.",
            When::Always,
            &[Param::optional("include_image", Kind::Flag, "Devolver también la imagen. De serie, false.")],
            take_screenshot,
        )
    },
];

// ------------------------------------------------------------------ la partida

fn get_state(world: &mut World, _: &Args) -> Result<Step, ToolError> {
    let me = me(world)?;
    let car = me.car.and_then(|e| vehicle(world, e, false));
    let speed_ms = match me.car.and_then(|e| world.get::<Vehicle>(e)) {
        Some(v) => v.speed_ms.abs(),
        None => world.get::<LinearVelocity>(me.player).map_or(0.0, |v| v.0.length()),
    };
    let facing = match me.car.and_then(|e| world.get::<Transform>(e)) {
        Some(t) => Some(heading_of(t.rotation)),
        None => world.query::<&PlayerVisualRoot>().iter(world).next().map(|v| heading_of(Quat::from_rotation_arc(Vec3::NEG_Z, v.facing().with_y(0.0).normalize_or(Vec3::NEG_Z)))),
    };
    let camera = world.query::<&MainCamera>().iter(world).next().map(|c| json!({ "heading": heading(c.yaw), "pitch": short(c.pitch.to_degrees()) }));
    let c = city::current();
    let zone = c.zone_at([me.at.x, me.at.z]);
    let playing = !world.contains_resource::<Tourist>();
    let mut data = json!({
        "city": { "id": c.id, "name": c.file.name },
        "mode": mode(world),
        "player": {
            "position": point(me.at),
            "heading": facing,
            "speed_kmh": short(speed_ms * 3.6),
            "ground": short(city::ground(me.at)),
            "on_foot": me.car.is_none(),
        },
        "camera": camera,
        "vehicle": car,
        "radio": radio(world),
        "district": {
            "coord": zone.map(|z| [c.zones[z].coord.x, c.zones[z].coord.z]),
            "loaded": built(world, me.at).is_ok(),
        },
        "time": clock(world),
        "weather": weather(world),
    });
    if playing {
        data["health"] = world.get_resource::<PlayerHealth>().map(|h| json!({ "hp": short(h.hp), "armor": short(h.armor) })).into();
        data["money"] = world.get_resource::<Wallet>().map(|w| w.0).into();
        data["weapon"] = in_hand(world);
        data["wanted"] = json!({ "level": world.get_resource::<Alert>().map_or(0, |a| a.0.level), "seen": world.get_resource::<Chase>().is_some_and(|c| c.seen) });
        data["mission"] = mission(world);
    }
    Ok(Success::new(data, format!("{}, {}", c.file.name, mode(world))).into())
}

/// La radio del coche en el que se va; a pie, nada.
pub(super) fn radio(world: &World) -> Value {
    let Some(r) = world.get_resource::<Radio>().filter(|r| r.car().is_some()) else { return Value::Null };
    let playing = r.playing();
    json!({
        "on": playing.is_some(),
        "station": playing.as_ref().map(|p| p.station.0),
        "song": playing.as_ref().map(|p| json!({ "title": p.title, "artist": p.artist })),
        "muted": world.get_resource::<SoundBank>().is_none_or(|b| b.gain() == 0.0),
        "stations": stations(r),
    })
}

pub(super) fn stations(r: &Radio) -> Vec<Value> {
    r.stations().map(|(id, name)| json!({ "id": id, "name": name })).collect()
}

pub(super) fn clock(world: &World) -> Value {
    let Some(s) = world.get_resource::<Clock>().map(|c| c.0) else { return Value::Null };
    let minutes = (s / 60.0) as u32 % (24 * 60);
    json!({ "hour": minutes / 60, "minute": minutes % 60, "text": format!("{:02}:{:02}", minutes / 60, minutes % 60) })
}

pub(super) fn weather(world: &World) -> Value {
    let Some(a) = world.get_resource::<Ambience>() else { return Value::Null };
    json!({ "raining": a.rain > 0.0, "rain": short(a.rain), "clouds": short(a.clouds), "wet_ground": short(a.wet), "night": short(a.night), "time": clock(world) })
}

fn in_hand(world: &World) -> Value {
    let (Some(grip), Some(ammo)) = (world.get_resource::<GripState>(), world.get_resource::<Ammo>()) else { return Value::Null };
    if grip.unarmed {
        return Value::Null;
    }
    let i = grip.kind.index();
    json!({ "weapon": grip.kind.name(), "name": grip.kind.short_label(), "ammo": ammo.mag[i], "reserve": ammo.reserve[i] })
}

fn get_weapons(world: &mut World, _: &Args) -> Result<Step, ToolError> {
    Ok(Success::new(weapons(world)?, "Tus armas").into())
}

pub(super) const KINDS: [WeaponKind; 4] = [WeaponKind::Launcher, WeaponKind::Rifle, WeaponKind::Pistol, WeaponKind::Sniper];

pub(super) fn weapons(world: &World) -> Result<Value, ToolError> {
    let ammo = world.get_resource::<Ammo>().ok_or_else(|| missing("armas"))?;
    let list: Vec<Value> = KINDS
        .into_iter()
        .map(|k| {
            let i = k.index();
            json!({ "weapon": k.name(), "name": k.short_label(), "owned": ammo.owned[i], "ammo": ammo.mag[i], "magazine": k.magazine(), "reserve": ammo.reserve[i] })
        })
        .collect();
    let reloading = ammo.reloading.map(|(k, left)| json!({ "weapon": k.name(), "left_s": short(left) }));
    Ok(json!({ "in_hand": in_hand(world), "weapons": list, "max_reserve": MAX_RESERVE, "reloading": reloading }))
}

fn get_wanted(world: &mut World, _: &Args) -> Result<Step, ToolError> {
    let data = wanted(world)?;
    let text = format!("Nivel {} de {}", data["level"], data["max"]);
    Ok(Success::new(data, text).into())
}

pub(super) fn wanted(world: &mut World) -> Result<Value, ToolError> {
    let agents = world.query_filtered::<(), With<Police>>().iter(world).count();
    let cars = world.query_filtered::<(), With<PoliceCar>>().iter(world).count();
    let alert = &world.get_resource::<Alert>().ok_or_else(|| missing("búsqueda policial"))?.0;
    let escape = world.get_resource::<Escape>().copied().unwrap_or_default();
    Ok(json!({
        "level": alert.level,
        "max": city_sim::witness::MAX_ALERT_LEVEL,
        "seen": world.get_resource::<Chase>().is_some_and(|c| c.seen),
        "escaping": short(escape.away),
        "being_caught": short(escape.caught),
        "fixed_by_mission": escape.held,
        "last_report": alert.last_position.map(|p| point(p.into())),
        "agents": agents,
        "patrol_cars": cars,
    }))
}

// ------------------------------------------------------------------ encargos

pub(super) fn job_key(job: Job) -> &'static str {
    match job {
        Job::Delivery => "delivery",
        Job::Race => "race",
        Job::Survive => "survive",
    }
}

pub(super) fn mission(world: &World) -> Value {
    let Some(m) = world.get_resource::<Mission>().and_then(|m| m.0.as_ref()) else { return json!({ "active": false }) };
    let goal = m.goal().and_then(|g| world.get::<Transform>(g)).map(|t| point(t.translation));
    json!({ "active": true, "job": job_key(m.job), "name": m.job.name(), "left_s": short(m.left_s), "elapsed_s": short(m.clock_s), "goal": goal, "vehicle": m.car().map(id) })
}

fn get_mission(world: &mut World, _: &Args) -> Result<Step, ToolError> {
    let data = mission(world);
    let text = if data["active"] == true { "Hay un encargo en marcha" } else { "No hay ningún encargo en marcha" };
    Ok(Success::new(data, text).into())
}

fn jobs() -> impl Iterator<Item = (Job, Vec3, f32)> {
    Job::ALL.into_iter().filter_map(|j| j.place().map(|(at, radius)| (j, at, radius)))
}

fn list_jobs(world: &mut World, _: &Args) -> Result<Step, ToolError> {
    let best = world.get_resource::<BestLap>().and_then(|b| b.0).map(short);
    let list: Vec<Value> = jobs()
        .map(|(j, at, radius)| {
            let mut v = json!({ "job": job_key(j), "name": j.name(), "about": j.pitch(), "position": point(at), "radius": short(radius), "needs_vehicle": j == Job::Race });
            if j == Job::Race {
                v["best_s"] = best.into();
            }
            v
        })
        .collect();
    let text = format!("{} encargos en esta ciudad", list.len());
    Ok(Success::new(json!({ "jobs": list, "current": mission(world) }), text).into())
}

// ------------------------------------------------------------------ lo que hay cerca

/// Un vehículo, si lo es. `full`: con lo que solo interesa de uno en uno.
pub(super) fn vehicle(world: &World, e: Entity, full: bool) -> Option<Value> {
    let one = world.get_entity(e).ok()?;
    let (body, traffic) = (one.get::<Vehicle>(), one.get::<AiCar>());
    if body.is_none() && traffic.is_none() {
        return None;
    }
    let (at, spec, real) = (one.get::<Transform>()?, one.get::<VehicleSpec>(), one.get::<RealCar>());
    let class = real.map(|r| super::vehicles::class_key(r.0.file.drives)).or_else(|| spec.map(|s| s.name));
    let by = if world.get_resource::<Driving>().is_some_and(|d| d.0 == Some(e)) {
        "player"
    } else if one.contains::<PoliceCar>() {
        "police"
    } else if traffic.is_some() {
        "traffic"
    } else {
        "nobody"
    };
    let mut v = json!({
        "id": id(e),
        "category": if by == "police" { "police" } else { "vehicle" },
        "class": class,
        "name": real.map(|r| r.0.file.name.as_str()).or_else(|| spec.map(|s| s.name)),
        "position": point(at.translation),
        "heading": heading_of(at.rotation),
        "driven_by": by,
        "health": one.get::<VehicleDamage>().map(|d| short(d.health)),
        "burnt": one.contains::<Wreck>(),
    });
    if let Some(b) = body {
        v["speed_kmh"] = short(b.speed_ms * 3.6).into();
    }
    if full {
        v["model"] = real.map(|r| r.name()).into();
        v["paint"] = one.get::<CarLook>().map(|l| super::vehicles::color_name(real, l.color)).into();
        v["colors"] = one.get::<CarLook>().map(|_| super::vehicles::colors(real)).into();
        v["upgrades"] = body.and_then(|_| super::vehicles::upgrades(world, e)).into();
        v["stealable"] = traffic.map(|t| t.stealable).into();
        v["spawned_by_mcp"] = one.contains::<super::vehicles::Spawned>().into();
        if let Some(b) = body {
            v["gear"] = b.gear.into();
            v["nitro"] = short(b.nitro).into();
            v["wheels_on_ground"] = b.grounded.iter().filter(|g| **g).count().into();
        }
        if let Some(s) = spec {
            v["size"] = json!({ "width": short(s.size_m.x), "height": short(s.size_m.y), "length": short(s.size_m.z) });
            v["top_speed_kmh"] = short(s.max_speed_ms * 3.6).into();
        }
    }
    Some(v)
}

fn get_vehicle(world: &mut World, args: &Args) -> Result<Step, ToolError> {
    let e = match args.text("id") {
        Some(t) => entity(world, t)?,
        None => world.get_resource::<Driving>().and_then(|d| d.0).ok_or_else(|| ToolError::new(Code::NotFound, "Vas a pie: no estás conduciendo nada. Manda un id de find_entities"))?,
    };
    let data = vehicle(world, e, true).ok_or_else(|| ToolError::new(Code::NotFound, "Eso no es un vehículo"))?;
    let text = format!("{}, a {} de salud", data["name"].as_str().unwrap_or("vehículo"), data["health"]);
    Ok(Success::new(data, text).into())
}

fn find_entities(world: &mut World, args: &Args) -> Result<Step, ToolError> {
    let center = match (args.number("x"), args.number("z")) {
        (Some(x), Some(z)) => city::spot([x, z], 0.0),
        (None, None) => me(world)?.at,
        _ => return Err(ToolError::new(Code::InvalidParams, "x y z van juntos: faltan uno de los dos")),
    };
    let category = args.text("category").unwrap_or("all");
    let radius = args.number("radius").unwrap_or(NEAR_M);
    let wants = |c: &str| category == "all" || category == c;
    // Lo que está en el plano: la altura no cuenta para buscar.
    let gap = |p: Vec3| (p - center).with_y(0.0).length();
    let mut found: Vec<(f32, Value)> = Vec::new();
    let mut add = |p: Vec3, v: Value| {
        let d = gap(p);
        if d <= radius {
            found.push((d, v));
        }
    };
    if wants("vehicle") || wants("police") {
        let cars: Vec<(Entity, Vec3, bool)> = world.query_filtered::<(Entity, &Transform, Has<PoliceCar>), Or<(With<Vehicle>, With<AiCar>)>>().iter(world).map(|(e, t, p)| (e, t.translation, p)).collect();
        for (e, at, patrol) in cars {
            if gap(at) <= radius
                && wants(if patrol { "police" } else { "vehicle" })
                && let Some(v) = vehicle(world, e, false)
            {
                add(at, v);
            }
        }
    }
    if wants("pedestrian") || wants("police") {
        let people = world.query_filtered::<(Entity, &Transform, Option<&Name>, Has<Pedestrian>, Has<Police>, Has<crate::driving::KnockedDown>), Or<(With<Pedestrian>, With<RocketboxPed>)>>().iter(world).map(|(e, t, n, center, police, down)| {
            // Unos tienen el origen en el centro y otros en los pies.
            let feet = t.translation - Vec3::Y * if center { HALF_HEIGHT } else { 0.0 };
            (police, feet, json!({ "id": id(e), "category": if police { "police" } else { "pedestrian" }, "name": n.map(Name::as_str), "position": point(feet), "knocked_down": down }))
        }).collect::<Vec<_>>();
        for (police, at, v) in people {
            if wants(if police { "police" } else { "pedestrian" }) {
                add(at, v);
            }
        }
    }
    if wants("parcel")
        && let Some(loaded) = world.get_resource::<LoadedParcels>()
    {
        for p in loaded.0.values() {
            let at = parcel_transform(&p.placement).translation;
            add(at, json!({ "id": p.id.0.to_string(), "category": "parcel", "position": point(at), "doors": p.doors.len(), "open_doors": p.doors.values().filter(|o| **o).count() }));
        }
    }
    if wants("job") {
        for (j, at, r) in jobs() {
            add(at, json!({ "id": job_key(j), "category": "job", "name": j.name(), "position": point(at), "radius": short(r) }));
        }
    }
    if wants("door")
        && let Some(doors) = world.get_resource::<Doors>()
    {
        for d in &doors.0 {
            let at = Vec3::from(d.door.outside.at);
            add(at, json!({ "id": d.door.name, "category": "door", "name": d.door.name, "boat": d.boat, "position": point(at), "leads_to": point(d.door.inside.at.into()) }));
        }
    }
    if wants("shop") {
        let shops: Vec<(Shop, Vec3)> = world.query::<(&Shop, &Transform)>().iter(world).map(|(s, t)| (*s, t.translation)).collect();
        for (s, at) in shops {
            let (key, name) = match s {
                Shop::Garage => ("garage", "Taller"),
                Shop::Guns => ("guns", "Armería"),
            };
            add(at, json!({ "id": key, "category": "shop", "name": name, "position": point(at) }));
        }
    }
    found.sort_by(|a, b| a.0.total_cmp(&b.0));
    let total = found.len();
    let (offset, limit) = page(args, PAGE);
    let items: Vec<Value> = found
        .into_iter()
        .skip(offset)
        .take(limit)
        .map(|(d, mut v)| {
            v["distance"] = short(d).into();
            v
        })
        .collect();
    let next = (offset + items.len() < total).then_some(offset + items.len());
    let text = format!("{} de {total} a menos de {radius:.0} m", items.len());
    Ok(Success::new(json!({ "center": point(center), "radius": short(radius), "total": total, "items": items, "next_offset": next, "enter_range": short(ENTER_RANGE_M) }), text).into())
}

fn page(args: &Args, usual: i64) -> (usize, usize) {
    (args.integer("offset").unwrap_or(0).max(0) as usize, args.integer("limit").unwrap_or(usual).max(1) as usize)
}

fn list_vehicle_models(world: &mut World, args: &Args) -> Result<Step, ToolError> {
    let looks = world.get_resource::<CarLooks>().ok_or_else(|| missing("modelos de vehículo"))?;
    let class = args.text("class");
    let all: Vec<RealCar> = looks.models().all().filter(|c| class.is_none_or(|k| super::vehicles::class_key(c.0.file.drives) == k)).collect();
    let (offset, limit) = page(args, 50);
    let items: Vec<Value> = all.iter().skip(offset).take(limit).map(|c| json!({ "id": c.name(), "name": c.0.file.name, "class": super::vehicles::class_key(c.0.file.drives), "colors": c.0.file.paints, "author": c.0.file.author, "license": c.0.file.license })).collect();
    let next = (offset + items.len() < all.len()).then_some(offset + items.len());
    let text = format!("{} de {} modelos", items.len(), all.len());
    let paints: Vec<&str> = car_files::cars::PAINTS.iter().map(|p| p.0).collect();
    Ok(Success::new(json!({ "total": all.len(), "models": items, "next_offset": next, "classes": super::vehicles::CLASSES, "paints": paints }), text).into())
}

// ------------------------------------------------------------------ el juego por dentro

/// Lo que se mide como mucho: fotogramas y segundos.
const MEASURE: (u32, f32) = (30, 0.5);

fn get_diagnostics(_: &mut World, _: &Args) -> Result<Step, ToolError> {
    let (start, mut frames) = (Instant::now(), 0u32);
    Ok(Step::Wait(Box::new(move |world| {
        frames += 1;
        let took = start.elapsed().as_secs_f32();
        if frames < 2 || (frames < MEASURE.0 && took < MEASURE.1) {
            return None;
        }
        let count = |world: &mut World| {
            let cars = world.query_filtered::<(), With<Vehicle>>().iter(world).count();
            let traffic = world.query_filtered::<(), With<AiCar>>().iter(world).count();
            let people = world.query_filtered::<(), Or<(With<Pedestrian>, With<RocketboxPed>)>>().iter(world).count();
            (cars, traffic, people)
        };
        let (cars, traffic, people) = count(world);
        let entities = world.query::<Entity>().iter(world).count();
        let data = json!({
            "version": env!("CARGO_PKG_VERSION"),
            "mode": mode(world),
            "fps": short(frames as f32 / took.max(1e-3)),
            "frame_ms": short(took * 1000.0 / frames as f32),
            "time_scale": world.get_resource::<Time<Virtual>>().map(|t| short(t.relative_speed())),
            "running_s": world.get_resource::<Time<Real>>().map(|t| short(t.elapsed_secs())),
            "entities": entities,
            "districts": { "loaded": world.get_resource::<Districts>().map(|d| d.awake().count()), "total": city::current().zones.len() },
            "parcels_loaded": world.get_resource::<LoadedParcels>().map(|p| p.0.len()),
            "physical_vehicles": cars,
            "traffic_vehicles": traffic,
            "people": people,
        });
        let text = format!("{} fotogramas por segundo", data["fps"]);
        Some(Ok(Success::new(data, text)))
    })))
}

/// Los ajustes tal y como se guardan, menos el token.
fn get_settings(world: &mut World, _: &Args) -> Result<Step, ToolError> {
    let settings = world.get_resource::<Settings>().ok_or_else(|| missing("ajustes"))?;
    let mut data = settings.to_json();
    if let Some(o) = data.as_object_mut() {
        o.remove("mcp_token");
        o.insert("mcp_tiene_token".into(), settings.mcp_token.is_some().into());
    }
    Ok(Success::new(data, "Los ajustes de quien juega").into())
}

fn get_save_info(_: &mut World, _: &Args) -> Result<Step, ToolError> {
    let file = crate::save_files::source().join(crate::save_files::PLAYER_FILE);
    let Some(d) = std::fs::read_to_string(&file).ok().and_then(|s| SaveData::from_json(&s)) else {
        return Ok(Success::new(json!({ "exists": false }), "No hay ninguna partida que se pueda cargar").into());
    };
    let ago = std::fs::metadata(&file).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).map(|d| d.as_secs());
    let minutes = (d.clock_s / 60.0) as u32 % (24 * 60);
    let data = json!({
        "exists": true,
        "city": city::current().id,
        "saved_s_ago": ago,
        "money": d.money,
        "hp": short(d.health),
        "armor": short(d.armor),
        "time": format!("{:02}:{:02}", minutes / 60, minutes % 60),
        "position": point(d.pos.into()),
        "wanted_level": d.alert_level,
        "weapon": d.weapon.name(),
        "vehicle": d.car.map(|c| c.stock.name),
    });
    Ok(Success::new(data, "Hay una partida guardada").into())
}

fn get_capabilities(world: &mut World, _: &Args) -> Result<Step, ToolError> {
    let level = world.get_resource::<Settings>().map_or(McpLevel::Read, |s| s.mcp_level);
    let levels: serde_json::Map<String, Value> = McpLevel::ALL.into_iter().map(|l| (l.key().to_owned(), all().filter(|t| t.level == l).map(|t| t.name).collect::<Vec<_>>().into())).collect();
    let data = json!({
        "game": "Open City",
        "version": env!("CARGO_PKG_VERSION"),
        "protocol_versions": VERSIONS,
        "mode": mode(world),
        "level": level.key(),
        "tools_by_level": levels,
        "units": { "distance": "m", "x": "este", "y": "arriba", "z": "sur", "angles": "grados; rumbo 0 = norte, 90 = este; inclinación positiva = hacia arriba", "speed": "km/h" },
        "limits": { "spawned_vehicles": super::vehicles::MAX_SPAWNED, "spawned_people": super::world::MAX_PEOPLE, "body_bytes": super::super::server::MAX_BODY },
    });
    Ok(Success::new(data, format!("Nivel {}", level.key())).into())
}

fn list_cities(_: &mut World, _: &Args) -> Result<Step, ToolError> {
    let list: Vec<Value> = city::cards()
        .into_iter()
        .map(|c| {
            // El porqué de una que no abre puede traer rutas de este PC.
            let about = if c.works { c.about } else { "No se puede abrir".into() };
            json!({ "id": c.id, "name": c.name, "about": about, "works": c.works, "open": c.id == city::current().id })
        })
        .collect();
    let text = format!("{} ciudades instaladas", list.len());
    Ok(Success::new(json!({ "cities": list }), text).into())
}

// ------------------------------------------------------------------ capturas

/// Carpeta de las capturas, junto a las partidas.
const SHOTS: &str = "capturas";
/// Ancho (px) de la que se manda por la red.
const SENT_WIDTH: u32 = 1280;

type Shot = Result<(std::path::PathBuf, u32, u32, Option<Vec<u8>>), &'static str>;

fn png(image: &image::RgbImage) -> Result<Vec<u8>, &'static str> {
    let mut out = std::io::Cursor::new(Vec::new());
    image.write_to(&mut out, image::ImageFormat::Png).map_err(|_| "no se ha podido convertir")?;
    Ok(out.into_inner())
}

fn keep(captured: Image, dir: std::path::PathBuf, send: bool) -> Shot {
    let picture = captured.try_into_dynamic().map_err(|_| "la ventana tiene un formato que no se puede guardar")?.to_rgb8();
    let (width, height) = picture.dimensions();
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis());
    let file = dir.join(format!("mcp-{stamp}.png"));
    std::fs::create_dir_all(&dir).and_then(|()| std::fs::write(&file, png(&picture).map_err(std::io::Error::other)?)).map_err(|_| "no se ha podido escribir el archivo")?;
    let small = match (send, width > SENT_WIDTH) {
        (false, _) => None,
        (true, false) => Some(png(&picture)?),
        (true, true) => Some(png(&image::imageops::thumbnail(&picture, SENT_WIDTH, (height * SENT_WIDTH / width).max(1)))?),
    };
    Ok((file, width, height, small))
}

fn take_screenshot(world: &mut World, args: &Args) -> Result<Step, ToolError> {
    if world.query::<&Window>().iter(world).next().is_none() {
        return Err(missing("ventana"));
    }
    let send = args.flag("include_image").unwrap_or(false);
    let dir = crate::save_files::folder().join(SHOTS);
    let (out, done) = sync_channel::<Shot>(1);
    world.spawn(Screenshot::primary_window()).observe(move |shot: On<ScreenshotCaptured>| {
        // Comprimirla tarda: en su hilo, para que no se note jugando.
        let (image, dir, out) = (shot.image.clone(), dir.clone(), out.clone());
        std::thread::spawn(move || {
            let _ = out.try_send(keep(image, dir, send));
        });
    });
    let done = Mutex::new(done);
    Ok(Step::Wait(Box::new(move |_| {
        let answer = done.lock().unwrap_or_else(std::sync::PoisonError::into_inner).try_recv();
        let failed = |why: &str| Some(Err(ToolError::new(Code::Internal, format!("No hay captura: {why}"))));
        match answer {
            Ok(Ok((file, width, height, small))) => {
                let data = json!({ "path": file.to_string_lossy(), "width": width, "height": height, "included": small.is_some() });
                Some(Ok(Success { data, message: "Captura guardada".into(), png: small }))
            }
            Ok(Err(why)) => failed(why),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => failed("se ha perdido por el camino"),
        }
    })))
}
