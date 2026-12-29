//! El día, la noche y la lluvia: cuándo toca cada cosa y qué cambia en el juego. Lo que se ve
//! (cielo, farolas, suelo mojado, gotas) lo pinta `city_render::weather` a partir de [`Ambience`].
//!
//! - **Hora**: un segundo de verdad es un minuto del juego ([`CLOCK_RATE`]), así que el día entero
//!   dura 24 minutos. Anochece de 20:15 a 21:30 y amanece de 6:00 a 7:15.
//! - **Sol**: de día está quieto donde siempre, porque el cielo de fondo es una foto con su sol. Se
//!   apaga al anochecer y la misma luz hace después de luna. En una ciudad con `[sky]` va por donde va de
//!   verdad ese día, anochece cuando toca, y el cielo se calcula ([`city_render::atmosphere`]).
//! - **Lluvia**: ratos secos de 5 a 9 minutos y chaparrones de 2,5 a 4. Las nubes llegan antes que
//!   el agua y el suelo tarda en secarse.
//! - **Conducir**: con el suelo empapado las ruedas agarran un 18 % menos.
//! - **Faros**: se encienden de noche o lloviendo en los coches con conductor. Solo los
//!   [`HEADLIGHTS`] más cercanos alumbran; los demás solo brillan.
//!
//! Para probar: `OC_HORA=22.5` empieza a esa hora; `OC_RELOJ=0` para el reloj; `OC_LLUVIA=1` llueve siempre y `0`, nunca.

use crate::hud::Clock;
use crate::look::{SKY_LUMINANCE, TO_SUN};
use crate::player::{Driving, MainCamera};
use crate::pursuit::Pursuer;
use crate::traffic::AiCar;
use avian3d::prelude::*;
use bevy::light::{EnvironmentMapLight, Skybox};
use bevy::pbr::{DistanceFog, FogFalloff};
use bevy::prelude::*;
use bevy::tasks::{block_on, poll_once, AsyncComputeTaskPool, Task};
use city_physics::vehicle::RoadGrip;
use city_proto::sky::{Sky, SunAt};
use city_render::atmosphere::{self, Air, Ambient, Daylight, OpenSky};
use city_render::weather::{smooth, Ambience, TO_MOON};

/// Segundos del juego por segundo de verdad.
pub const CLOCK_RATE: f32 = 60.0;

/// El ritmo del reloj, o el que diga `OC_RELOJ` (0, parado: para comparar imágenes a la misma hora).
pub fn clock_rate() -> f32 {
    static RATE: std::sync::OnceLock<f32> = std::sync::OnceLock::new();
    *RATE.get_or_init(|| std::env::var("OC_RELOJ").ok().and_then(|v| v.parse().ok()).unwrap_or(CLOCK_RATE))
}
/// Anochecer y amanecer (h): cuándo empiezan y cuándo acaban.
const DUSK_H: (f32, f32) = (20.25, 21.5);
const DAWN_H: (f32, f32) = (6.0, 7.25);
/// Duración de lo seco y de los chaparrones (s).
const DRY_S: (f32, f32) = (300.0, 540.0);
const RAIN_S: (f32, f32) = (150.0, 240.0);
/// Agarre que se pierde con el suelo empapado.
const GRIP_LOSS: f32 = 0.18;
/// Coches que alumbran la calle a la vez.
const HEADLIGHTS: usize = 10;

const SUN_LUX: f32 = 15_000.0;
const MOON_LUX: f32 = 480.0;

pub struct WeatherPlugin;

impl Plugin for WeatherPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Ambience>()
            .init_resource::<RoadGrip>()
            .insert_resource(Front::from_env())
            .add_systems(Startup, (set_hour, spawn_headlights))
            .init_resource::<SunNow>()
            .add_systems(Update, (turn_sky, shelter, light_sky.run_if(|| sky().is_none()), light_open_sky.run_if(|| sky().is_some())).chain())
            .add_systems(PostUpdate, headlights.before(TransformSystems::Propagate));
    }
}

/// Lo cerrada que está la noche a esa hora (s desde medianoche), de 0 a 1.
pub fn night_at(clock_s: f32) -> f32 {
    let h = clock_s / 3600.0;
    let along = |(from, to): (f32, f32)| smooth((h - from) / (to - from));
    if h > 12.0 { along(DUSK_H) } else { 1.0 - along(DAWN_H) }
}

fn sky() -> Option<&'static Sky> {
    crate::city::current().file.sky.as_ref()
}

/// Hacia el sol de verdad, también cuando ya se ha puesto. Sin `[sky]`, el de siempre.
#[derive(Resource, Debug, Clone, Copy, PartialEq)]
pub struct SunNow(pub Vec3);

impl Default for SunNow {
    fn default() -> Self {
        Self(TO_SUN.normalize())
    }
}

/// Giro mínimo del sol (grados): cada paso rehace las sombras, y menos no se ve.
const SUN_STEP_DEG: f32 = 0.1;

/// El sol a esa hora, a pasos.
fn sun_at(sky: &Sky, clock_s: f32) -> SunAt {
    let step_s = SUN_STEP_DEG * 240.0;
    sky.sun((clock_s / step_s).round() * step_s / 3600.0)
}

/// En qué rato estamos, seco o de lluvia, y cuánto le queda.
#[derive(Resource, Debug)]
pub struct Front {
    raining: bool,
    left_s: f32,
    /// `OC_LLUVIA`: fijo, sin turnos.
    forced: bool,
    rng: u32,
}

impl Front {
    fn new(raining: bool, forced: bool) -> Self {
        Self { raining, left_s: DRY_S.0, forced, rng: 0x5EED_1234 }
    }

    fn from_env() -> Self {
        match std::env::var("OC_LLUVIA").ok().as_deref() {
            Some("0") => Self::new(false, true),
            Some(_) => Self::new(true, true),
            // Las pruebas automáticas, siempre con el mismo suelo.
            None => Self::new(false, crate::diag::prueba_activa()),
        }
    }

    fn tick(&mut self, dt: f32) {
        self.left_s -= dt;
        if self.forced || self.left_s > 0.0 {
            return;
        }
        self.raining = !self.raining;
        self.rng = self.rng.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let (min, max) = if self.raining { RAIN_S } else { DRY_S };
        self.left_s = min + (max - min) * (self.rng >> 8) as f32 / (u32::MAX >> 8) as f32;
    }
}

/// Un paso del tiempo: las nubes van delante de la lluvia y el agua del suelo, detrás.
fn advance(a: &mut Ambience, raining: bool, dt: f32) {
    let toward = |x: f32, goal: f32, s: f32| if goal > x { (x + dt / s).min(goal) } else { (x - dt / s).max(goal) };
    a.clouds = toward(a.clouds, if raining || a.rain > 0.0 { 1.0 } else { 0.0 }, if raining { 25.0 } else { 60.0 });
    a.rain = toward(a.rain, if raining && a.clouds > 0.8 { 1.0 } else { 0.0 }, 14.0);
    a.wet = if a.rain > 0.0 { toward(a.wet, 1.0, 30.0 / a.rain.max(0.1)) } else { toward(a.wet, 0.0, 100.0) };
}

fn set_hour(mut clock: ResMut<Clock>, mut amb: ResMut<Ambience>, front: Res<Front>) {
    if let Some(h) = std::env::var("OC_HORA").ok().and_then(|v| v.parse::<f32>().ok()) {
        clock.0 = (h * 3600.0).rem_euclid(86_400.0);
    }
    // Lluvia fijada: ya empapado, sin esperar a que se nuble.
    if front.forced && front.raining {
        (amb.clouds, amb.rain, amb.wet) = (1.0, 1.0, 1.0);
    }
}

fn turn_sky(time: Res<Time>, clock: Res<Clock>, mut front: ResMut<Front>, mut amb: ResMut<Ambience>, mut sun: ResMut<SunNow>, mut grip: ResMut<RoadGrip>) {
    let dt = time.delta_secs();
    front.tick(dt);
    let mut now = *amb;
    advance(&mut now, front.raining, dt);
    now.night = match sky() {
        Some(s) => {
            let at = sun_at(s, clock.0);
            sun.set_if_neq(SunNow(at.direction().into()));
            atmosphere::night(at.elevation)
        }
        None => night_at(clock.0),
    };
    amb.set_if_neq(now);
    grip.set_if_neq(RoadGrip(1.0 - GRIP_LOSS * now.wet));
}

/// ¿Hay techo encima de la cámara? ¿Y a qué altura está el suelo? Cuatro veces por segundo.
fn shelter(
    time: Res<Time>,
    mut wait: Local<f32>,
    spatial: SpatialQuery,
    bodies: Query<&RigidBody>,
    cam: Query<&Transform, With<MainCamera>>,
    mut amb: ResMut<Ambience>,
) {
    *wait -= time.delta_secs();
    let Ok(eye) = cam.single() else { return };
    if *wait > 0.0 || amb.rain <= 0.0 {
        return;
    }
    *wait = 0.25;
    let ray = |dir: Dir3, far: f32| {
        spatial
            .cast_ray_predicate(eye.translation, dir, far, true, &SpatialQueryFilter::default(), &|e| bodies.get(e).is_ok_and(|b| *b == RigidBody::Static))
            .map(|h| h.distance)
    };
    let mut now = *amb;
    now.under_roof = ray(Dir3::Y, 60.0).is_some();
    now.ground_m = ray(Dir3::NEG_Y, 60.0).map_or(crate::city::ground(eye.translation), |d| eye.translation.y - d);
    amb.set_if_neq(now);
}

/// Luz del cielo en un momento dado.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Light {
    lux: f32,
    color: Vec3,
    /// La luz ya es la de la luna.
    moon: bool,
    /// Luz que llega del cielo entero, respecto a la de una tarde despejada.
    sky: f32,
    fog: Vec4,
    fog_density: f32,
}

fn light(a: &Ambience) -> Light {
    let day = 1.0 - smooth(a.night / 0.45);
    let moon = smooth((a.night - 0.55) / 0.45);
    let is_moon = a.night > 0.5;
    let dusk = smooth(a.night / 0.35);
    let fog_day = Vec4::new(0.66, 0.70, 0.78, 0.88).lerp(Vec4::new(0.47, 0.50, 0.54, 0.95), a.clouds);
    let fog_night = Vec4::new(0.020, 0.023, 0.034, 0.90).lerp(Vec4::new(0.026, 0.026, 0.030, 0.95), a.clouds);
    Light {
        lux: if is_moon { MOON_LUX * moon * (1.0 - 0.55 * a.clouds) } else { SUN_LUX * day * (1.0 - 0.95 * a.clouds) },
        color: if is_moon { Vec3::new(0.62, 0.74, 1.0) } else { Vec3::new(1.0, 0.84, 0.62).lerp(Vec3::new(1.0, 0.52, 0.27), dusk).lerp(Vec3::new(0.86, 0.90, 0.96), a.clouds) },
        moon: is_moon,
        sky: (1.0 - 0.25 * a.clouds) * (1.0 - smooth(a.night / 0.8) * 0.90),
        fog: fog_day.lerp(fog_night, smooth(a.night / 0.75)),
        fog_density: 0.0012 + 0.0004 * a.night + 0.0024 * a.rain,
    }
}

/// Sol, luna, luz del cielo y bruma.
fn light_sky(
    amb: Res<Ambience>,
    mut sun: Query<(&mut DirectionalLight, &mut Transform)>,
    mut cam: Query<(&mut EnvironmentMapLight, &mut Skybox, &mut DistanceFog), With<MainCamera>>,
) {
    if !amb.is_changed() {
        return;
    }
    let l = light(&amb);
    for (mut lamp, mut at) in &mut sun {
        lamp.illuminance = l.lux;
        lamp.color = Color::srgb(l.color.x, l.color.y, l.color.z);
        let to = Transform::from_translation(if l.moon { TO_MOON } else { TO_SUN }).looking_at(Vec3::ZERO, Vec3::Y);
        at.set_if_neq(to);
    }
    for (mut env, mut sky, mut fog) in &mut cam {
        env.intensity = SKY_LUMINANCE * l.sky;
        sky.brightness = SKY_LUMINANCE * 5.0 * (1.0 - smooth(amb.night / 0.55));
        fog.color = Color::srgba(l.fog.x, l.fog.y, l.fog.z, l.fog.w);
        // El fulgor hacia el sol, solo mientras lo hay.
        fog.directional_light_color = Color::srgba(1.0, 0.78, 0.50, 0.5 * (l.lux / SUN_LUX).min(1.0));
        fog.falloff = FogFalloff::Exponential { density: l.fog_density };
    }
}

/// Cambios de sol (grados) y de nubes a partir de los que se vuelve a calcular la luz del cielo.
const REBAKE: (f32, f32) = (1.5, 0.06);
/// El sol no alumbra más de lado que esto (seno de su altura): las sombras no se acaban nunca.
const LOWEST_SUN: f32 = 0.06;

/// La luz del cielo que se está calculando, y para qué sol y qué nubes es la que hay puesta.
#[derive(Default)]
struct Baking {
    task: Option<Task<(Ambient, f32)>>,
    done: Option<(Vec3, f32)>,
    /// Lux que echa el cielo puesto por cada uno pedido.
    gain: f32,
}

/// Sol, cielo, luz de las sombras, bruma y exposición en una ciudad con `[sky]`.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn light_open_sky(
    mut commands: Commands,
    amb: Res<Ambience>,
    now: Res<SunNow>,
    mut baking: Local<Baking>,
    mut images: ResMut<Assets<Image>>,
    mut sun: Query<(&mut DirectionalLight, &mut Transform)>,
    mut cam: Query<(&mut EnvironmentMapLight, &mut DistanceFog, &mut bevy::camera::Exposure), With<MainCamera>>,
    eye: Query<&GlobalTransform, With<MainCamera>>,
    mut height: Local<f32>,
) {
    let (Some(sky), false) = (sky(), cam.is_empty()) else { return };
    let to_sun = now.0;
    let elevation = to_sun.y.asin().to_degrees();
    let l = Daylight::at(elevation, amb.clouds, amb.rain, &sky.tune);

    let stale = baking.done.is_none_or(|(at, clouds)| at.angle_between(to_sun).to_degrees() > REBAKE.0 || (clouds - amb.clouds).abs() > REBAKE.1);
    if stale && baking.task.is_none() {
        let (clouds, floor) = (amb.clouds, atmosphere::floor_bounce(&l, to_sun));
        let first = baking.done.is_none();
        baking.done = Some((to_sun, clouds));
        let mut task = AsyncComputeTaskPool::get().spawn(async move {
            let air = Air::new(to_sun);
            (Ambient::new(&air, clouds, floor), atmosphere::gain(&air, clouds))
        });
        // La primera se espera: si no, el primer fotograma sale negro.
        let ready = if first { Some(block_on(&mut task)) } else { None };
        match ready {
            Some(r) => put_on(&mut baking, r, &mut images, &mut cam),
            None => baking.task = Some(task),
        }
    }
    if let Some(ready) = baking.task.as_mut().and_then(|t| block_on(poll_once(t))) {
        baking.task = None;
        put_on(&mut baking, ready, &mut images, &mut cam);
    }

    // A saltos de 5 m: solo se nota desde un helicóptero o una azotea.
    let up = eye.iter().next().map_or(0.0, |t| ((t.translation().y - crate::city::ground(t.translation())) / 5.0).max(0.0).floor() * 5.0);
    if !amb.is_changed() && !now.is_changed() && *height == up {
        return;
    }
    *height = up;
    for (mut lamp, mut at) in &mut sun {
        lamp.illuminance = l.lux;
        lamp.color = Color::linear_rgb(l.color.x, l.color.y, l.color.z);
        let to = if l.moon { TO_MOON } else { to_sun.with_y(to_sun.y.max(LOWEST_SUN)) };
        at.set_if_neq(Transform::from_translation(to.normalize() * 400.0).looking_at(Vec3::ZERO, Vec3::Y));
    }
    for (mut env, mut fog, mut exposure) in &mut cam {
        env.intensity = l.sky_lux;
        exposure.ev100 = l.ev100;
        fog.color = Color::linear_rgb(l.haze.x, l.haze.y, l.haze.z);
        fog.directional_light_color = LinearRgba::from_vec4(l.haze_sun.extend(if l.moon { 0.0 } else { 1.0 })).into();
        fog.directional_light_exponent = 6.0;
        let thick = l.haze_density * atmosphere::haze_from(up) * atmosphere::HAZE_TINT;
        fog.falloff = FogFalloff::Atmospheric { extinction: thick, inscattering: thick };
    }
    let open = OpenSky { air: Air::new(to_sun), gain: atmosphere::visible_gain(baking.gain, amb.clouds) * l.sky_lux * l.exposure(), saturation: atmosphere::sky_saturation(amb.clouds), fair: atmosphere::fair_cloud(&l) };
    commands.insert_resource(open);
}

/// Estrena la luz del cielo recién calculada.
#[allow(clippy::type_complexity)]
fn put_on(baking: &mut Baking, (ambient, gain): (Ambient, f32), images: &mut Assets<Image>, cam: &mut Query<(&mut EnvironmentMapLight, &mut DistanceFog, &mut bevy::camera::Exposure), With<MainCamera>>) {
    baking.gain = gain;
    let (diffuse, specular) = (images.add(ambient.diffuse), images.add(ambient.specular));
    for (mut env, ..) in cam {
        (env.diffuse_map, env.specular_map) = (diffuse.clone(), specular.clone());
    }
}

/// Foco que se presta al coche que toque.
#[derive(Component)]
struct Headlight;

fn spawn_headlights(mut commands: Commands) {
    for _ in 0..HEADLIGHTS {
        commands.spawn((
            Name::new("faros"),
            Headlight,
            SpotLight {
                color: Color::srgb(1.0, 0.93, 0.80),
                intensity: 0.0,
                range: 48.0,
                radius: 0.1,
                inner_angle: 0.10,
                outer_angle: 0.46,
                // Sin sombras: solo la del coche propio ya se notaba en el fotograma.
                shadow_maps_enabled: false,
                ..default()
            },
            Transform::default(),
            Visibility::Hidden,
        ));
    }
}

/// ¿Se conduce con los faros puestos?
fn lights_on(a: &Ambience) -> bool {
    a.night > 0.3 || a.rain > 0.3
}

/// Reparte los focos: el primero al coche del jugador y los demás a los coches con conductor más
/// cercanos. Apuntan bastante al suelo: de refilón, la calzada no recogería luz y el coche de
/// delante, toda.
#[allow(clippy::type_complexity)]
fn headlights(
    amb: Res<Ambience>,
    mut dim: Local<Option<f32>>,
    driving: Res<Driving>,
    cam: Query<&Transform, (With<MainCamera>, Without<Headlight>)>,
    cars: Query<&Transform, Without<Headlight>>,
    driven: Query<(Entity, &Transform, Option<&Pursuer>), (Or<(With<AiCar>, With<Pursuer>)>, Without<Headlight>)>,
    mut lamps: Query<(&mut SpotLight, &mut Transform, &mut Visibility), With<Headlight>>,
) {
    let on = lights_on(&amb);
    let dim = *dim.get_or_insert_with(|| std::env::var("OC_FAROS").ok().and_then(|v| v.parse().ok()).unwrap_or(1.0));
    let mut near: Vec<(f32, Transform)> = Vec::new();
    if let (true, Ok(eye)) = (on, cam.single()) {
        near.extend(driven.iter().filter(|(e, _, p)| Some(*e) != driving.0 && !p.is_some_and(|p| p.out)).map(|(_, t, _)| (t.translation.distance_squared(eye.translation), *t)));
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
    }
    let mine = driving.0.filter(|_| on).and_then(|e| cars.get(e).ok().copied());
    let mut near = near.into_iter().map(|x| x.1);
    for (i, (mut lamp, mut at, mut vis)) in lamps.iter_mut().enumerate() {
        let car = if i == 0 { mine } else { near.next().filter(|t| cam.single().is_ok_and(|c| c.translation.distance(t.translation) < 110.0)) };
        vis.set_if_neq(if car.is_some() { Visibility::Inherited } else { Visibility::Hidden });
        let Some(car) = car else { continue };
        lamp.intensity = 24_000_000.0 * (0.35 + 0.65 * amb.night) * dim;
        *at = Transform { translation: car.transform_point(Vec3::new(0.0, 0.85, -2.25)), rotation: car.rotation * Quat::from_rotation_x(-0.22), scale: Vec3::ONE };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_is_day_at_the_start_and_dark_at_midnight() {
        assert_eq!(night_at(Clock::default().0), 0.0);
        assert_eq!((night_at(0.0), night_at(23.0 * 3600.0), night_at(5.0 * 3600.0)), (1.0, 1.0, 1.0));
        assert_eq!(night_at(9.0 * 3600.0), 0.0);
        let dusk = night_at(20.9 * 3600.0);
        assert!(dusk > 0.3 && dusk < 0.7, "{dusk}");
    }

    #[test]
    fn sun_and_moon_swap_only_in_the_dark() {
        // El sol se da la vuelta para hacer de luna: solo se puede sin luz.
        let at = |night: f32| light(&Ambience { night, ..default() });
        let (before, after) = (at(0.4999), at(0.5001));
        assert!(before.lux < 1.0 && after.lux < 1.0 && !before.moon && after.moon, "{before:?} {after:?}");
        assert_eq!(at(0.0).lux, SUN_LUX);
        assert!(at(1.0).lux > 100.0);
        // Y nunca hay un salto de luz.
        for i in 0..200 {
            let (a, b) = (at(i as f32 / 200.0), at((i + 1) as f32 / 200.0));
            assert!((a.lux - b.lux).abs() < 0.03 * SUN_LUX && (a.sky - b.sky).abs() < 0.03);
        }
    }

    #[test]
    fn a_clear_afternoon_looks_as_always() {
        let l = light(&Ambience::default());
        assert_eq!((l.sky, l.fog, l.fog_density), (1.0, Vec4::new(0.66, 0.70, 0.78, 0.88), 0.0012));
        assert_eq!(l.color, Vec3::new(1.0, 0.84, 0.62));
    }

    #[test]
    fn clouds_come_before_rain_and_the_ground_dries_last() {
        let mut a = Ambience::default();
        let mut first = (None, None);
        for i in 0..1200 {
            advance(&mut a, true, 0.1);
            first.0 = first.0.or((a.clouds > 0.5).then_some(i));
            first.1 = first.1.or((a.rain > 0.0).then_some(i));
        }
        assert!(first.0 < first.1, "{first:?}");
        assert_eq!((a.clouds, a.rain, a.wet), (1.0, 1.0, 1.0));
        for _ in 0..400 {
            advance(&mut a, false, 0.1);
        }
        assert!(a.rain == 0.0 && a.wet > 0.5, "{a:?}");
        for _ in 0..1500 {
            advance(&mut a, false, 0.1);
        }
        assert_eq!((a.clouds, a.wet), (0.0, 0.0));
    }

    #[test]
    fn at_night_the_nearest_driven_cars_light_the_road_ahead() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, TransformPlugin))
            .insert_resource(Ambience { night: 1.0, ..default() })
            .add_systems(Startup, spawn_headlights)
            .add_systems(PostUpdate, headlights.before(TransformSystems::Propagate));
        app.world_mut().spawn((MainCamera { yaw: 0.0, pitch: 0.0 }, Transform::from_xyz(0.0, 2.0, 6.0)));
        let mine = app.world_mut().spawn(Transform::from_xyz(0.0, 0.7, 0.0)).id();
        app.insert_resource(Driving(Some(mine)));
        for i in 0..15 {
            app.world_mut().spawn((AiCar { sim: 0, id: i, y: 0.7, stealable: true }, Transform::from_xyz(10.0 * i as f32, 0.7, -8.0)));
        }
        (0..2).for_each(|_| app.update());
        let mut q = app.world_mut().query::<(&SpotLight, &GlobalTransform, &Visibility)>();
        let lit: Vec<_> = q.iter(app.world()).filter(|x| *x.2 != Visibility::Hidden).collect();
        assert_eq!(lit.len(), HEADLIGHTS);
        assert!(lit.iter().all(|(l, t, _)| l.intensity > 1e6 && t.forward().z < -0.9 && t.forward().y < 0.0));
        app.world_mut().resource_mut::<Ambience>().night = 0.0;
        app.update();
        let mut q = app.world_mut().query::<(&SpotLight, &Visibility)>();
        assert!(q.iter(app.world()).all(|x| *x.1 == Visibility::Hidden));
    }

    #[test]
    fn rain_takes_turns_and_can_be_pinned() {
        let mut f = Front::new(false, false);
        let (mut rain, mut dry) = (0, 0);
        for _ in 0..7200 {
            f.tick(1.0);
            if f.raining { rain += 1 } else { dry += 1 }
        }
        let share = rain as f32 / (rain + dry) as f32;
        assert!((0.2..0.45).contains(&share), "llueve el {share} del tiempo");
        let mut never = Front::new(false, true);
        (0..7200).for_each(|_| never.tick(1.0));
        assert!(!never.raining);
    }
}
