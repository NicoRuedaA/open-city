//! Monta los distritos que se tienen cerca, en una ciudad demasiado grande para tenerla entera
//! ([`city_stream::districts`] dice cuáles y los quita). Lo de cada uno queda apuntado con
//! [`OfDistrict`]: calles, decorado, choques, charcos y luces.
//!
//! `OC_DISTRITOS=<metros>` cambia la distancia: con `0` se carga entera cualquier ciudad, y con poca
//! también una pequeña va por partes.

use crate::city;
use crate::player::Driving;
use bevy::ecs::system::SystemState;
use bevy::prelude::*;
use avian3d::prelude::{Collider, RigidBody};
use city_render::plaza::{Kit, Work};
use city_stream::{on_budget, put_to_sleep, DistrictAwake, Districts, OfDistrict, DISTRICT_LOAD_M};
use std::time::Instant;

/// Distritos de la ciudad abierta, vistos desde donde se empieza.
pub fn plan(start: Vec3) -> Districts {
    let load = std::env::var("OC_DISTRITOS").ok().and_then(|v| v.trim().parse::<f32>().ok()).unwrap_or(DISTRICT_LOAD_M);
    let mut districts = split(city::current(), load);
    districts.eyes = vec![[start.x, start.z]];
    districts
}

/// Los distritos de una ciudad, que se montan a `load` metros (`0`, siempre). En un municipio con
/// `territorio/` lo que va por partes es lo de alrededor ([`crate::territory`]): los hechos a mano se
/// quedan, y el tráfico lo reparte solo uno de los dos sistemas.
fn split(city: &city::City, load: f32) -> Districts {
    let load = if load > 0.0 && city.extent.is_none() { load } else { f32::INFINITY };
    Districts::new(city.zones.iter().map(|z| [z.rect()[0], z.rect()[1]]).collect(), load)
}

/// Se ponen después de lo que quita y pone edificios, al final del fotograma.
pub struct DistrictsPlugin;

impl Plugin for DistrictsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(PostStartup, wake).add_systems(Last, (look_around, put_to_sleep, wake).chain().after(crate::parcel::despawn_retired).run_if(resource_exists::<Yard>));
    }
}

/// El taller y el distrito que se está montando.
#[derive(Resource)]
pub struct Yard {
    kit: Kit,
    work: Option<Work>,
    /// Ya tiene puesto lo que no sale del taller.
    begun: bool,
    /// Aún no se ha montado nada: lo primero va de una vez, antes del primer fotograma.
    opening: bool,
}

impl Yard {
    pub fn new(kit: Kit) -> Self {
        Self { kit, work: None, begun: false, opening: true }
    }
}

/// Primero, quien juega: al volante es el coche, porque su cuerpo se queda donde subió. Luego, la cámara.
#[allow(clippy::type_complexity)]
fn look_around(mut districts: ResMut<Districts>, driving: Option<Res<Driving>>, all: Query<&Transform>, player: Query<Entity, With<city_physics::character::PlayerCharacter>>, cam: Query<Entity, With<crate::player::MainCamera>>) {
    let me = driving.and_then(|d| d.0).filter(|car| all.contains(*car)).or(player.iter().next());
    let eyes: Vec<[f32; 2]> = me.into_iter().chain(&cam).filter_map(|e| all.get(e).ok()).map(|t| [t.translation.x, t.translation.z]).collect();
    if !eyes.is_empty() {
        districts.eyes = eyes;
    }
}

type Tools<'w, 's> = (Commands<'w, 's>, ResMut<'w, Assets<Mesh>>, ResMut<'w, Assets<StandardMaterial>>, Res<'w, AssetServer>);

/// Da pasos mientras quede tiempo. Al empezar, y si quien juega aparece en un distrito sin montar
/// (partida cargada, hospital), no se mira el reloj.
fn wake(world: &mut World, tools: &mut SystemState<Tools<'static, 'static>>) {
    if !world.contains_resource::<Yard>() {
        return;
    }
    world.resource_scope(|world, mut yard: Mut<Yard>| {
        let start = Instant::now();
        loop {
            let districts = world.resource::<Districts>();
            let wanted = districts.wanted();
            // Se pisa: no puede esperar. Lo que esté a medias se acaba antes.
            let underfoot = wanted.iter().find(|i| districts.is_underfoot(**i));
            let urgent = yard.opening || underfoot.is_some();
            if yard.work.is_none() {
                let Some(next) = underfoot.or(wanted.first()).copied() else { break };
                world.resource_mut::<Districts>().begin(next);
                let work = Work::new(city::current(), next);
                yard.work = Some(if urgent { work } else { work.aside() });
            }
            if !urgent && (yard.work.as_ref().is_some_and(Work::waiting) || !on_budget(start)) {
                break;
            }
            advance(world, tools, &mut yard, |steps| urgent || (steps < STEPS_AT_ONCE && on_budget(start)));
            if !urgent && yard.work.is_none() {
                break;
            }
        }
        yard.opening = false;
    });
}

/// Pasos que se apuntan antes de poner nada en el mundo: ponerlo también cuesta.
const STEPS_AT_ONCE: usize = 6;

/// Da los pasos que deje `more` y pone lo suyo en el mundo, apuntado a su distrito.
fn advance(world: &mut World, tools: &mut SystemState<Tools<'static, 'static>>, yard: &mut Yard, more: impl Fn(usize) -> bool) {
    let Some(mut work) = yard.work.take() else { return };
    let (city, i) = (city::current(), work.zone);
    let zone = &city.zones[i];
    let mut raised = Vec::new();
    let before = world.increment_change_tick();
    let Ok((mut commands, mut meshes, mut materials, assets)) = tools.get_mut(world) else { return };
    let mut done = false;
    let mut steps = 0;
    if !yard.begun {
        yard.begun = true;
        // Las calles de la cuadrícula las pone el juego; lo demás sale de los ficheros de la ciudad.
        if !zone.is_free() {
            raised.extend(city_render::roads::spawn_district_roads(&mut commands, &mut meshes, &mut materials, &assets, zone.coord));
        }
        city_render::weather::spawn_street_puddles(&mut commands, &mut meshes, &mut materials, city, std::slice::from_ref(zone));
        steps += 1;
    }
    while !done && !work.waiting() && more(steps) {
        done = work.step(&mut yard.kit, &mut commands, &mut meshes, &mut materials, &assets, city, &mut raised);
        steps += 1;
    }
    spawn_raised(&mut commands, raised);
    tools.apply(world);
    // Lo recién puesto que no cuelga de nada es suyo.
    let new: Vec<Entity> = world.last_change_tick_scope(before, |w| w.query_filtered::<Entity, (Added<Transform>, Without<ChildOf>, Without<OfDistrict>)>().iter(w).collect());
    for e in new {
        world.entity_mut(e).insert(OfDistrict(i));
    }
    if done {
        yard.begun = false;
        world.resource_mut::<Districts>().finish(i);
        world.write_message(DistrictAwake(i));
    } else {
        yard.work = Some(work);
    }
}

/// Pone la ciudad abierta al empezar: entera o, si va por partes, lo que no es de ningún distrito y el
/// [`Yard`] que monta los demás. Y el suelo, que está siempre entero.
pub fn lay_out(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, assets: &AssetServer, districts: &Districts) {
    let city = city::current();
    // Las calles de la cuadrícula las pone el juego; lo demás sale de los ficheros de la ciudad.
    let mut raised = Vec::new();
    if districts.whole() {
        for zone in city.zones.iter().filter(|z| !z.is_free()) {
            raised.extend(city_render::roads::spawn_district_roads(commands, meshes, materials, assets, zone.coord));
        }
        raised.extend(city_render::plaza::spawn_scenery(commands, meshes, materials, assets, city));
        city_render::weather::spawn_street_puddles(commands, meshes, materials, city, &city.zones);
    } else {
        // Demasiado grande: cada distrito, cuando se tiene cerca.
        let (kit, own) = city_render::plaza::Kit::new(commands, meshes, materials, assets, city, false);
        raised.extend(own);
        commands.insert_resource(Yard::new(kit));
    }
    // Suelo, con las cuestas de la ciudad o a cota 0, y aceras elevadas como cuerpos estáticos.
    let hollows: Vec<_> = city.zones.iter().flat_map(|z| &z.scenery.hollows).map(|h| (city_sim::hollow::outline(&h.corners), h.floor)).collect();
    city_physics::spawn_ground_within(commands, city.plain(2000.0), city.relief.as_ref(), &city.tunnels, &city.rooms, &hollows, city.territory.as_deref());
    spawn_raised(commands, raised);
}

/// Aceras y demás cajas fijas (centro, tamaño, giro).
pub fn spawn_raised(commands: &mut Commands, raised: Vec<(Vec3, Vec3, Quat)>) {
    for (c, size, rot) in raised {
        commands.spawn((RigidBody::Static, Collider::cuboid(size.x, size.y, size.z), Transform::from_translation(c).with_rotation(rot)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Las cuatro ciudades del proyecto caben enteras: para ellas no cambia nada.
    #[test]
    fn the_cities_of_the_project_are_loaded_whole() {
        let mut seen = 0;
        for id in ["ejemplo", "murcia", "palma", "santander"] {
            let root = std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../ciudades")).join(id);
            if !root.join("city.toml").is_file() {
                continue;
            }
            let city = city::City::load(&root).unwrap();
            assert!(split(&city, DISTRICT_LOAD_M).whole(), "{id}");
            seen += 1;
        }
        assert!(seen > 0);
    }

    /// Palma lleva su propia carga por teselas: por lejos que estén, no se le quitan los distritos hechos
    /// a mano.
    #[test]
    fn a_municipality_keeps_its_own_districts() {
        let root = std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../ciudades/palma"));
        let mut city = city::City::load(root).unwrap().whole().unwrap();
        let mut far = city.zones[0].clone();
        far.coord.x += 10;
        city.zones.push(far);
        assert!(city.extent.is_some() && split(&city, DISTRICT_LOAD_M).whole());
        city.extent = None;
        assert!(!split(&city, DISTRICT_LOAD_M).whole(), "sin municipio, sí va por partes");
    }
}
