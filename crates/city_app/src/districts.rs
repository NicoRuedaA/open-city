//! Monta los distritos hechos a mano que se tienen cerca, en cualquier ciudad ([`city_stream::districts`]
//! dice cuáles y los quita). Lo de cada uno queda apuntado con [`OfDistrict`]: calles, decorado, choques,
//! charcos y luces.

use crate::city;
use crate::player::Driving;
use bevy::ecs::system::SystemState;
use bevy::prelude::*;
use avian3d::prelude::{Collider, RigidBody};
use city_render::plaza::{Kit, Work};
use city_stream::{on_budget, put_to_sleep, DistrictAwake, Districts, OfDistrict};
use std::time::Instant;

/// Distritos de la ciudad abierta, vistos desde donde se empieza.
pub fn plan(start: Vec3) -> Districts {
    let mut districts = Districts::new(city::current().zones.iter().map(|z| [z.rect()[0], z.rect()[1]]).collect());
    districts.eyes = vec![[start.x, start.z]];
    districts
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
        if let Some(work) = &mut yard.work {
            work.refresh();
        }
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
            if let Some(work) = yard.work.as_mut().filter(|_| urgent) {
                work.refresh();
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

/// Pone lo que está siempre: lo que no es de ningún distrito, el [`Yard`] que monta los demás y el suelo.
pub fn lay_out(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, assets: &AssetServer) {
    let city = city::current();
    let (kit, raised) = Kit::new(commands, meshes, materials, assets, city);
    commands.insert_resource(Yard::new(kit));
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
