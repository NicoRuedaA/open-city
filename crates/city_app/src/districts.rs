//! Monta los distritos hechos a mano que se tienen cerca, en cualquier ciudad ([`city_stream::districts`]
//! dice cuáles y los quita). Lo de cada uno queda apuntado con [`OfDistrict`]: calles, decorado, choques,
//! charcos y luces.

use crate::city;
use crate::player::Driving;
use crate::territory::JUMP_M;
use bevy::ecs::system::SystemState;
use bevy::prelude::*;
use bevy::render::render_asset::RenderAssetBytesPerFrame;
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
        app.init_resource::<RenderAssetBytesPerFrame>().add_systems(PostStartup, wake).add_systems(Last, ration_uploads.after(look_around)).add_systems(Last, (look_around, put_to_sleep, wake).chain().after(crate::parcel::despawn_retired).run_if(resource_exists::<Yard>));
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
    // La luz de cada rincón se calcula con la ciudad entera delante.
    if city_render::skylight::baking() {
        districts.eyes = city::current().zones.iter().map(|z| z.rect()).map(|r| [(r[0] + r[2]) / 2.0, (r[1] + r[3]) / 2.0]).collect();
        return;
    }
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
    for span in &city.spans {
        commands.spawn(city_physics::bridge(span, &|x, z| city.bed(x, z)));
    }
    spawn_raised(commands, raised);
}

/// Los modelos de un distrito llegan en plena partida: decenas de megas que no caben en un fotograma. El tope
/// va por tiempo y no por fotograma: si no, en un ordenador lento la ciudad tardaría además más en llegar.
/// El primer fotograma va sin tope: Bevy necesita entonces su textura de ruido y, si se queda en la cola, el
/// juego se cierra. Lo que sigue depende del sistema (`upload_limit`).
///
/// Tampoco lo hay al aparecer lejos de donde se estaba (el hospital, una partida cargada): el distrito se
/// monta entero en ese fotograma y, con tope, parte se queda sin dibujar: la plaza de Palma, sin suelo.
fn ration_uploads(mut budget: ResMut<RenderAssetBytesPerFrame>, districts: Option<Res<Districts>>, time: Res<Time<Real>>, (mut frame, mut free_s, mut last): (Local<u32>, Local<f32>, Local<Option<Vec2>>)) {
    *frame = frame.saturating_add(1);
    // Montarlo da un parón: contado entero, se comería el rato libre.
    *free_s -= time.delta_secs().min(0.1);
    let me = districts.and_then(|d| d.eyes.first().copied()).map(Vec2::from);
    let before = std::mem::replace(&mut *last, me);
    if me.zip(before).is_some_and(|(now, before)| now.distance(before) > JUMP_M) {
        *free_s = LANDED_S;
    }
    let limit = upload_limit(*frame, time.elapsed_secs(), time.delta_secs(), city_proto::data::loading().upload.mb_per_s);
    budget.max_bytes = limit.filter(|_| *free_s <= 0.0);
}

/// El tope al arrancar. En Linux y Windows no lo hay hasta pasado un rato: así llega antes lo primero que se ve.
fn upload_limit(frame: u32, elapsed: f32, dt: f32, mb_per_s: f32) -> Option<usize> {
    if cfg!(target_os = "macos") {
        // Metal compila los shaders de forma síncrona. Evita que un fotograma largo
        // autorice una subida grande justo en el siguiente. Con 720 MiB/s se empieza
        // con 12 MiB y el techo sube hasta los 72 MiB habituales en doce fotogramas.
        if frame <= 1 {
            return None;
        }
        let ceiling = frame as f32 / 120.0;
        return Some(upload_bytes(dt.min(ceiling), mb_per_s));
    }
    (frame > FREE_FRAMES && elapsed >= FREE_S).then(|| upload_bytes(dt, mb_per_s))
}

/// Fotogramas y segundos del principio en los que se sube todo lo que haya.
const FREE_FRAMES: u32 = 10;
const FREE_S: f32 = 15.0;
/// Segundos sin tope al aparecer lejos.
const LANDED_S: f32 = 3.0;

/// Lo que se sube a la gráfica en un fotograma que sigue a otro de `dt` segundos, como mucho y sin partir una
/// malla. Tras un parón no se sube de golpe lo de todo el parón.
fn upload_bytes(dt: f32, mb_per_s: f32) -> usize {
    (dt.clamp(1.0 / 60.0, 0.1) * mb_per_s * 1024.0 * 1024.0) as usize
}

/// Lado de las casillas en las que se juntan las cajas fijas (m).
const CELL_M: f32 = 32.0;

/// Aceras y demás cajas fijas (centro, tamaño, giro). Las de cada casilla van en un solo cuerpo: una ciudad
/// grande tiene decenas de miles, y así cuesta menos ponerlas, quitarlas y llevarlas.
pub fn spawn_raised(commands: &mut Commands, raised: Vec<(Vec3, Vec3, Quat)>) {
    let mut cells: std::collections::BTreeMap<(i32, i32), Vec<(Vec3, Vec3, Quat)>> = Default::default();
    for one in raised {
        cells.entry(((one.0.x / CELL_M).floor() as i32, (one.0.z / CELL_M).floor() as i32)).or_default().push(one);
    }
    for own in cells.into_values() {
        // El origen, cerca: con las cajas lejos de él se pierde precisión.
        let at = own[0].0;
        let shape = if let [(_, size, _)] = own[..] { Collider::cuboid(size.x, size.y, size.z) } else { Collider::compound(own.iter().map(|(c, size, rot)| (*c - at, *rot, Collider::cuboid(size.x, size.y, size.z))).collect()) };
        let turn = if own.len() == 1 { own[0].2 } else { Quat::IDENTITY };
        commands.spawn((RigidBody::Static, shape, Transform::from_translation(at).with_rotation(turn)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn upload_start_keeps_the_noise_texture_and_limits_stalls() {
        let limit = |frame, seconds| upload_limit(frame, seconds, 0.5, 720.0);
        assert_eq!(limit(1, 0.0), None);
        if cfg!(target_os = "macos") {
            assert_eq!(limit(2, 0.5), Some(upload_bytes(1.0 / 60.0, 720.0)));
            assert_eq!(limit(6, 1.0), Some(upload_bytes(1.0 / 20.0, 720.0)));
            assert_eq!(limit(12, 2.0), Some(upload_bytes(0.5, 720.0)));
        } else {
            assert_eq!(limit(10, 16.0), None);
            assert_eq!(limit(11, 14.0), None);
        }
        assert_eq!(limit(100, 16.0), Some(upload_bytes(0.5, 720.0)));
    }

    /// Lo que tarda en llegar un distrito no depende de lo rápido que vaya el ordenador.
    #[test]
    fn a_slow_computer_gets_the_city_as_fast() {
        let per_second = |fps: f32| upload_bytes(1.0 / fps, 720.0) as f32 * fps / (1024.0 * 1024.0);
        for fps in [10.0, 30.0, 60.0] {
            assert!((per_second(fps) - 720.0).abs() < 1.0, "{fps}: {}", per_second(fps));
        }
        assert_eq!(upload_bytes(3.0, 720.0), upload_bytes(0.1, 720.0));
    }

    /// Al aparecer lejos se sube todo de una vez, y luego vuelve el tope. Andando o en coche, siempre hay.
    #[test]
    fn whoever_lands_far_away_gets_everything_at_once() {
        use bevy::time::TimeUpdateStrategy;
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .init_resource::<RenderAssetBytesPerFrame>()
            .insert_resource(TimeUpdateStrategy::ManualDuration(std::time::Duration::from_millis(100)))
            .insert_resource(Districts::new(vec![[0.0, 0.0]]))
            .add_systems(Last, ration_uploads);
        let mut free = |x: f32, frames: usize| {
            (0..frames).map(|_| {
                app.world_mut().resource_mut::<Districts>().eyes = vec![[x, 0.0]];
                app.update();
                app.world().resource::<RenderAssetBytesPerFrame>().max_bytes.is_none()
            }).collect::<Vec<_>>()
        };
        // En macOS lo hay desde el segundo fotograma (`upload_limit`).
        assert_eq!(free(0.0, 170)[..140].iter().all(|f| *f), !cfg!(target_os = "macos"), "al arrancar no hay tope");
        assert!((1..20).all(|i| free(i as f32 * 5.0, 1) == [false]), "en coche, sí");
        let landed = free(900.0, 60);
        assert!(landed[..25].iter().all(|f| *f) && landed[40..].iter().all(|f| !f), "{landed:?}");
    }

    /// Juntas en casillas se choca igual que con las cajas sueltas: mismos rayos, mismas distancias.
    #[test]
    fn boxes_together_are_hit_like_loose_ones() {
        use avian3d::prelude::{PhysicsPlugins, SpatialQuery, SpatialQueryFilter};
        use bevy::ecs::system::RunSystemOnce;
        // Una barriada cualquiera: cajas giradas de todos los tamaños, algunas a caballo de dos casillas.
        let boxes: Vec<(Vec3, Vec3, Quat)> = (0..600).map(|k| {
            let r = |n: u32| { let h = (k * 37u32 + n).wrapping_mul(0x9e37_79b9); ((h ^ (h >> 15)).wrapping_mul(0x85eb_ca6b) >> 8) as f32 / (u32::MAX >> 8) as f32 };
            (Vec3::new(r(1) * 200.0 - 100.0, r(2) * 6.0, r(3) * 200.0 - 100.0), Vec3::new(0.2 + r(4) * 9.0, 0.2 + r(5) * 3.0, 0.2 + r(6) * 4.0), Quat::from_rotation_y(r(7) * 6.0) * Quat::from_rotation_z(r(8) * 0.5))
        }).collect();
        let hits = |loose: bool| {
            let mut app = App::new();
            app.add_plugins((MinimalPlugins, TransformPlugin, bevy::asset::AssetPlugin::default(), bevy::mesh::MeshPlugin, PhysicsPlugins::default()));
            app.finish();
            let own = boxes.clone();
            app.world_mut().run_system_once(move |mut commands: Commands| {
                if loose {
                    own.iter().for_each(|b| spawn_raised(&mut commands, vec![*b]));
                } else {
                    spawn_raised(&mut commands, own.clone());
                }
            }).unwrap();
            (0..3).for_each(|_| app.update());
            let bodies = app.world_mut().query::<&Collider>().iter(app.world()).count();
            let rays = app.world_mut().run_system_once(|s: SpatialQuery| {
                let f = SpatialQueryFilter::default();
                (0..1600).map(|k| {
                    let at = Vec3::new((k % 40) as f32 * 5.0 - 98.0, 20.0, (k / 40) as f32 * 5.0 - 98.0);
                    let down = s.cast_ray(at, Dir3::NEG_Y, 40.0, true, &f).map_or(-1.0, |h| h.distance);
                    let along = s.cast_ray(at.with_y(1.5), Dir3::X, 60.0, true, &f).map_or(-1.0, |h| h.distance);
                    [down, along]
                }).collect::<Vec<_>>()
            }).unwrap();
            (bodies, rays)
        };
        let ((many, a), (few, b)) = (hits(true), hits(false));
        assert!(many == 600 && few < 80, "{many} {few}");
        assert!(a.iter().filter(|r| r[0] > 0.0).count() > 100);
        for (a, b) in a.iter().zip(&b) {
            assert!((a[0] - b[0]).abs() < 1e-2 && (a[1] - b[1]).abs() < 1e-2, "{a:?} y {b:?}");
        }
    }
}
