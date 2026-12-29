//! Noche y lluvia: lo que se ve. Quién decide la hora y cuándo llueve es `city_app::weather`, que
//! escribe [`Ambience`]; aquí se reparte a todo lo que cambia:
//!
//! - **Cielo** ([`Sky`], sky.wesl): estrellas, luna, resplandor de la ciudad y nubes que se mueven,
//!   pintados encima del cielo de día según lo que haya de cada cosa.
//! - **Farolas** ([`StreetLight`]): se encienden una a una al anochecer; tumbadas, se apagan.
//! - **Ventanas** (glass.wesl): de noche, unas casas con luz y otras no.
//! - **Suelo mojado** ([`Wettable`]): más oscuro y pulido, así que los reflejos de pantalla lo
//!   recogen solos, y charcos en la calzada ([`Puddle`]).
//! - **Lluvia** ([`Rain`], rain.wesl): gotas alrededor de la cámara y salpicaduras en el suelo.

use crate::atmosphere::OpenSky;
use crate::glass::GlassMaterial;
use bevy::camera::visibility::NoFrustumCulling;
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use bevy::render::render_resource::AsBindGroup;
use bevy::shader::ShaderRef;

/// Cuánto hay de cada cosa ahora, de 0 a 1.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Default)]
pub struct Ambience {
    pub night: f32,
    pub clouds: f32,
    pub rain: f32,
    /// Lo mojado que está el suelo: tarda en secarse.
    pub wet: f32,
    /// Quien mira está a cubierto.
    pub under_roof: bool,
    /// Altura del suelo bajo quien mira (m).
    pub ground_m: f32,
}

/// Hacia la luna.
pub const TO_MOON: Vec3 = Vec3::new(170.0, 260.0, -140.0);

#[derive(Asset, AsBindGroup, TypePath, Debug, Clone)]
pub struct Sky {
    /// Noche, nubes, y hacia el sol en planta (x, z).
    #[uniform(0)]
    pub state: Vec4,
    /// Hacia la luna.
    #[uniform(0)]
    pub moon: Vec4,
    /// Hacia el sol, y 1 si el día se pinta aquí ([`OpenSky`]) en vez de dejar ver el de fondo.
    #[uniform(0)]
    pub sun: Vec4,
    /// El aire: lo que esparce, lo que tapa la calima y la luz que entra; en el cuarto, brillo y saturación.
    #[uniform(0)]
    pub rayleigh: Vec4,
    #[uniform(0)]
    pub mie: Vec4,
    #[uniform(0)]
    pub sunlight: Vec4,
    #[uniform(0)]
    pub fair: Vec4,
}

impl Sky {
    fn empty() -> Self {
        Self { state: Vec4::ZERO, moon: TO_MOON.normalize().extend(0.0), sun: Vec4::ZERO, rayleigh: Vec4::ZERO, mie: Vec4::ZERO, sunlight: Vec4::ZERO, fair: Vec4::ZERO }
    }
}

impl Material for Sky {
    fn vertex_shader() -> ShaderRef {
        "embedded://city_render/sky.wesl".into()
    }
    fn fragment_shader() -> ShaderRef {
        "embedded://city_render/sky.wesl".into()
    }
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Blend
    }
    /// Lo primero de lo transparente: humo, cristales y agua van delante.
    fn depth_bias(&self) -> f32 {
        -1.0e6
    }
    fn enable_prepass() -> bool {
        false
    }
    fn enable_shadows() -> bool {
        false
    }
    fn specialize(_: &bevy::pbr::MaterialPipeline, d: &mut bevy::render::render_resource::RenderPipelineDescriptor, _: &bevy::mesh::MeshVertexBufferLayoutRef, _: bevy::pbr::MaterialPipelineKey<Self>) -> Result<(), bevy::render::render_resource::SpecializedMeshPipelineError> {
        d.primitive.cull_mode = None;
        Ok(())
    }
}

#[derive(Asset, AsBindGroup, TypePath, Debug, Clone)]
pub struct Rain {
    /// Lluvia, noche, altura del suelo (m) y 1 si son las salpicaduras.
    #[uniform(0)]
    pub state: Vec4,
}

impl Material for Rain {
    fn vertex_shader() -> ShaderRef {
        "embedded://city_render/rain.wesl".into()
    }
    fn fragment_shader() -> ShaderRef {
        "embedded://city_render/rain.wesl".into()
    }
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Blend
    }
    fn enable_prepass() -> bool {
        false
    }
    fn enable_shadows() -> bool {
        false
    }
    fn specialize(_: &bevy::pbr::MaterialPipeline, d: &mut bevy::render::render_resource::RenderPipelineDescriptor, _: &bevy::mesh::MeshVertexBufferLayoutRef, _: bevy::pbr::MaterialPipelineKey<Self>) -> Result<(), bevy::render::render_resource::SpecializedMeshPipelineError> {
        d.primitive.cull_mode = None;
        Ok(())
    }
}

/// Luz de una farola, colgada del objeto: si lo tumban, cae con él y se apaga.
#[derive(Component, Debug, Clone, Copy)]
pub struct StreetLight {
    /// Lúmenes con la noche cerrada.
    pub lumens: f32,
    /// Cuándo se enciende dentro del anochecer, de 0 a 1.
    pub turn: f32,
}

/// Materiales que brillan más de noche (bombillas, faros, pilotos), con su brillo de día y de noche.
#[derive(Resource, Default)]
pub struct Bulbs(pub Vec<(Handle<StandardMaterial>, LinearRgba, LinearRgba)>);

const LAMP_COLOR: Color = Color::srgb(1.0, 0.74, 0.44);

/// Cuelga una luz de `parent`, a `at` de su origen.
pub fn hang_light(commands: &mut Commands, parent: Entity, at: Vec3, lumens: f32, range: f32) {
    commands.spawn((
        Name::new("luz de farola"),
        PointLight { color: LAMP_COLOR, intensity: 0.0, range, radius: 0.15, shadow_maps_enabled: false, ..default() },
        // Repartidas al azar, siempre igual para la misma farola.
        StreetLight { lumens, turn: ((parent.to_bits().wrapping_mul(0x9E37_79B9) >> 7) % 1000) as f32 / 1000.0 },
        Transform::from_translation(at),
        Visibility::Hidden,
        ChildOf(parent),
    ));
}

/// Suelos que se mojan, con su aspecto en seco (color y rugosidad).
#[derive(Resource, Default)]
pub struct Wettable(Vec<(Handle<StandardMaterial>, Option<(LinearRgba, f32)>)>);

impl Wettable {
    /// Apunta un material de suelo mientras se monta la ciudad.
    pub fn note(commands: &mut Commands, ground: &Handle<StandardMaterial>) {
        let ground = ground.clone();
        commands.queue(move |w: &mut World| w.get_resource_or_insert_with(Wettable::default).0.push((ground, None)));
    }
}

/// Apunta la bombilla `mat`, con su brillo de día y de noche.
pub fn note_bulb(commands: &mut Commands, mat: &Handle<StandardMaterial>, day: LinearRgba, night: LinearRgba) {
    let mat = mat.clone();
    commands.queue(move |w: &mut World| w.get_resource_or_insert_with(Bulbs::default).0.push((mat, day, night)));
}

/// Aspecto de un suelo según lo mojado que esté: el agua lo oscurece y lo pule.
pub fn soaked((color, rough): (LinearRgba, f32), wet: f32) -> (LinearRgba, f32) {
    let k = 1.0 - 0.36 * wet;
    (LinearRgba::rgb(color.red * k, color.green * k, color.blue * k).with_alpha(color.alpha), rough * (1.0 - 0.62 * wet))
}

/// Charco: su tamaño sigue a lo mojado que está el suelo.
#[derive(Component, Debug, Clone, Copy)]
pub struct Puddle(pub f32);

/// Disco de borde irregular, tumbado, de 1 m de radio más o menos.
fn puddle_mesh(seed: u32) -> Mesh {
    const N: u32 = 36;
    let r = |k: u32| (seed.wrapping_mul(0x9e37_79b9) ^ k.wrapping_mul(0x85eb_ca6b)).wrapping_mul(0xc2b2_ae35) as f32 / u32::MAX as f32;
    let phase = [r(1), r(2), r(3)].map(|x| x * std::f32::consts::TAU);
    let mut pos = vec![[0.0, 0.0, 0.0]];
    for i in 0..N {
        let a = i as f32 / N as f32 * std::f32::consts::TAU;
        let d = 0.78 + 0.16 * (2.0 * a + phase[0]).sin() + 0.11 * (3.0 * a + phase[1]).sin() + 0.06 * (7.0 * a + phase[2]).sin();
        pos.push([a.cos() * d, 0.0, a.sin() * d]);
    }
    let n = pos.len();
    let index = (0..N).flat_map(|i| [0, 1 + (i + 1) % N, 1 + i]).collect();
    Mesh::new(bevy::mesh::PrimitiveTopology::TriangleList, bevy::asset::RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 1.0, 0.0]; n])
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, vec![[0.0, 0.0]; n])
        .with_inserted_indices(bevy::mesh::Indices::U32(index))
}

/// Charcos en `spots`: centro, hacia dónde se alarga y tamaño (m).
pub fn spawn_puddles(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, spots: &[(Vec3, Vec3, f32)]) {
    let shapes: Vec<_> = (0..6).map(|i| meshes.add(puddle_mesh(i * 31 + 5))).collect();
    let water = materials.add(StandardMaterial { base_color: Color::srgb(0.13, 0.13, 0.135), perceptual_roughness: 0.03, reflectance: 0.5, ..default() });
    for (i, (at, along, size)) in spots.iter().enumerate() {
        commands.spawn((
            Name::new("charco"),
            Puddle(*size),
            Mesh3d(shapes[i % shapes.len()].clone()),
            MeshMaterial3d(water.clone()),
            NotShadowCaster,
            Transform::from_translation(*at).looking_to(*along, Vec3::Y).with_scale(Vec3::splat(0.001)),
            Visibility::Hidden,
        ));
    }
}

/// Cuesta a partir de la que no se hacen charcos.
const PUDDLE_SLOPE: f32 = 0.03;

/// Charcos junto a los bordillos, siguiendo los carriles, y donde diga la ciudad, en unos distritos.
pub fn spawn_street_puddles(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, city: &city_proto::city::City, zones: &[city_proto::city::Zone]) {
    use city_sim::traffic::{LaneGraph, LaneKind};
    let r = |i: usize, k: u32| crate::shape::chance(i as u32 * 13 + k);
    let mut spots = Vec::new();
    // Un par de milímetros por encima de la pintura de cada calzada.
    for zone in zones {
        let y = if zone.is_free() { -0.048 } else { -0.026 };
        let graph = LaneGraph::of(zone);
        for lane in graph.lanes.iter().filter(|l| l.kind == LaneKind::Road && l.length > 10.0 && !l.below) {
            let mut s = 4.0;
            while s < lane.length - 4.0 {
                let i = spots.len();
                let (p, d) = lane.pose_at(s);
                let (along, side) = (Vec3::new(d[0], 0.0, d[1]), Vec3::new(-d[1], 0.0, d[0]));
                let at = Vec3::new(p[0], y, p[1]) + side * (r(i, 1) * 2.6 - 1.0);
                s += 9.0 + 16.0 * r(i, 3);
                // En un puente el agua se va, y debajo no llueve.
                if city.deck(at.x, at.z).is_some() {
                    continue;
                }
                let [east, south] = city.slope(at.x, at.z);
                // En una cuesta el agua no se para.
                if Vec2::new(east, south).length() < PUDDLE_SLOPE {
                    let along = along + Vec3::Y * (east * d[0] + south * d[1]);
                    spots.push((at + Vec3::Y * city.ground(at.x, at.z), along, 0.45 + 0.85 * r(i, 2)));
                }
            }
        }
    }
    for [x, z] in zones.iter().flat_map(|z| &z.scenery.puddles) {
        let i = spots.len();
        spots.push((Vec3::new(*x, city.ground(*x, *z) + 0.012, *z), Vec3::new(r(i, 1) - 0.5, 0.0, 0.6), 0.6 + 0.9 * r(i, 2)));
    }
    spawn_puddles(commands, meshes, materials, &spots);
}

/// Mallas de gotas: posición al azar en [0, 1]³ y la esquina en la UV.
fn drops_mesh(n: u32) -> Mesh {
    let (mut pos, mut uv, mut index) = (Vec::new(), Vec::new(), Vec::new());
    let mut s = 0x1234_5678u32;
    let mut r = || {
        s ^= s << 13;
        s ^= s >> 17;
        s ^= s << 5;
        s as f32 / u32::MAX as f32
    };
    for i in 0..n {
        let p = [r(), r(), r()];
        for c in [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]] {
            pos.push(p);
            uv.push(c);
        }
        index.extend([0, 1, 2, 0, 2, 3].map(|k| i * 4 + k));
    }
    let n = pos.len();
    Mesh::new(bevy::mesh::PrimitiveTopology::TriangleList, bevy::asset::RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 1.0, 0.0]; n])
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
        .with_inserted_indices(bevy::mesh::Indices::U32(index))
}

#[derive(Component)]
pub(crate) struct Overlay;

pub(crate) fn spawn_overlays(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut skies: ResMut<Assets<Sky>>, mut rains: ResMut<Assets<Rain>>) {
    let common = || (Overlay, NoFrustumCulling, NotShadowCaster, Transform::default(), Visibility::Hidden);
    commands.spawn((Name::new("cielo de noche y nubes"), Mesh3d(meshes.add(Sphere::new(10.0).mesh().uv(48, 24))), MeshMaterial3d(skies.add(Sky::empty())), common()));
    for (name, n, splash) in [("lluvia", 7000, 0.0), ("salpicaduras", 2200, 1.0)] {
        commands.spawn((Name::new(name), Mesh3d(meshes.add(drops_mesh(n))), MeshMaterial3d(rains.add(Rain { state: Vec4::new(0.0, 0.0, 0.0, splash) })), common()));
    }
}

/// Lleva el estado del cielo y la lluvia a sus materiales y los esconde cuando no pintan nada.
pub(crate) fn update_overlays(
    amb: Res<Ambience>,
    open: Option<Res<OpenSky>>,
    sun: Query<&GlobalTransform, With<DirectionalLight>>,
    mut skies: ResMut<Assets<Sky>>,
    mut rains: ResMut<Assets<Rain>>,
    mut q: Query<(&mut Visibility, Option<&MeshMaterial3d<Sky>>, Option<&MeshMaterial3d<Rain>>), With<Overlay>>,
    mut west: Local<Vec2>,
) {
    if !amb.is_changed() && !open.as_ref().is_some_and(|o| o.is_changed()) {
        return;
    }
    // El resplandor del ocaso se queda donde se puso el sol, aunque ya alumbre la luna.
    if amb.night < 0.45 && let Some(t) = sun.iter().next() {
        *west = t.back().xz().normalize_or(Vec2::X);
    }
    for (mut vis, sky, rain) in &mut q {
        let on = if sky.is_some() { open.is_some() || amb.night > 0.002 || amb.clouds > 0.002 } else { amb.rain > 0.01 && !amb.under_roof };
        vis.set_if_neq(if on { Visibility::Inherited } else { Visibility::Hidden });
        if !on {
            continue;
        }
        if let Some(mut m) = sky.and_then(|h| skies.get_mut(&h.0)) {
            m.state = Vec4::new(amb.night, amb.clouds, west.x, west.y);
            if let Some(o) = &open {
                (m.sun, m.rayleigh) = (o.air.to_sun.extend(1.0), o.air.rayleigh.extend(o.gain));
                (m.mie, m.sunlight) = (o.air.mie.extend(o.saturation), o.air.sun.extend(0.0));
                m.fair = o.fair.extend(0.0);
            }
        }
        if let Some(mut m) = rain.and_then(|h| rains.get_mut(&h.0)) {
            m.state = Vec4::new(amb.rain, amb.night, amb.ground_m, m.state.w);
        }
    }
}

/// Farolas y bombillas.
pub(crate) fn light_lamps(
    amb: Res<Ambience>,
    bulbs: Option<Res<Bulbs>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut lamps: Query<(&StreetLight, &GlobalTransform, &mut PointLight, &mut Visibility)>,
    mut spots: Query<(&StreetLight, &mut SpotLight, &mut Visibility), Without<PointLight>>,
    mut shown: Local<i32>,
) {
    // Con tormenta de día también se encienden.
    let dark = amb.night.max(amb.clouds * 0.55);
    for (lamp, at, mut light, mut vis) in &mut lamps {
        let on = smooth((dark - 0.35 - 0.25 * lamp.turn) / 0.06) * if at.up().y > 0.9 { 1.0 } else { 0.0 };
        vis.set_if_neq(if on > 0.0 { Visibility::Inherited } else { Visibility::Hidden });
        let want = lamp.lumens * on;
        if (light.intensity - want).abs() > 1.0 {
            light.intensity = want;
        }
    }
    for (lamp, mut light, mut vis) in &mut spots {
        let on = smooth((dark - 0.35 - 0.25 * lamp.turn) / 0.06);
        vis.set_if_neq(if on > 0.0 { Visibility::Inherited } else { Visibility::Hidden });
        if (light.intensity - lamp.lumens * on).abs() > 1.0 {
            light.intensity = lamp.lumens * on;
        }
    }
    let step = (smooth((dark - 0.35) / 0.3) * 24.0).round() as i32;
    let Some(bulbs) = bulbs else { return };
    // También cuando llega un modelo con bombillas nuevas.
    if step != *shown || bulbs.is_changed() {
        *shown = step;
        let k = step as f32 / 24.0;
        for (mat, day, night) in &bulbs.0 {
            if let Some(mut m) = materials.get_mut(mat) {
                m.emissive = *day * (1.0 - k) + *night * k;
            }
        }
    }
}

/// Moja y seca el suelo. A pasos, para no tocar los materiales en cada fotograma.
pub(crate) fn soak(
    amb: Res<Ambience>,
    wettable: Option<ResMut<Wettable>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut puddles: Query<(&Puddle, &mut Transform, &mut Visibility)>,
    mut shown: Local<i32>,
) {
    let step = (amb.wet * 32.0).round() as i32;
    if step == *shown {
        return;
    }
    *shown = step;
    let wet = step as f32 / 32.0;
    if let Some(mut wettable) = wettable {
        for (mat, dry) in &mut wettable.0 {
            let Some(mut m) = materials.get_mut(&*mat) else { continue };
            let dry = *dry.get_or_insert((m.base_color.to_linear(), m.perceptual_roughness));
            let (color, rough) = soaked(dry, wet);
            (m.base_color, m.perceptual_roughness) = (color.into(), rough);
        }
    }
    // Los charcos salen cuando ya está todo mojado y son lo último que se seca.
    let grown = smooth((wet - 0.45) / 0.5);
    for (p, mut t, mut vis) in &mut puddles {
        vis.set_if_neq(if grown > 0.02 { Visibility::Inherited } else { Visibility::Hidden });
        t.scale = Vec3::new(p.0, 1.0, p.0 * 1.7) * Vec3::new(grown.max(0.001), 1.0, grown.max(0.001));
    }
}

/// Luz en las ventanas.
pub(crate) fn light_windows(amb: Res<Ambience>, mut glass: ResMut<Assets<GlassMaterial>>, mut shown: Local<i32>, mut count: Local<usize>) {
    let step = (amb.night * 48.0).round() as i32;
    if step == *shown && glass.len() == *count {
        return;
    }
    (*shown, *count) = (step, glass.len());
    for (_, m) in glass.iter_mut() {
        m.extension.night = Vec4::splat(step as f32 / 48.0);
    }
}

pub fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

pub(crate) fn plugin(app: &mut App) {
    bevy::asset::embedded_asset!(app, "sky.wesl");
    bevy::asset::embedded_asset!(app, "rain.wesl");
    app.add_plugins((MaterialPlugin::<Sky>::default(), MaterialPlugin::<Rain>::default()))
        .add_systems(Startup, spawn_overlays)
        .add_systems(Update, (update_overlays, light_lamps, soak, light_windows));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wet_ground_is_darker_and_shinier_and_dries_back() {
        let dry = (LinearRgba::rgb(0.5, 0.5, 0.5), 1.0);
        assert_eq!(soaked(dry, 0.0), dry);
        let (color, rough) = soaked(dry, 1.0);
        assert!(color.red < 0.35 && rough < 0.45, "los reflejos de pantalla llegan hasta 0,5");
    }

    #[test]
    fn soaking_twice_does_not_darken_twice() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default())).init_asset::<StandardMaterial>().init_resource::<Ambience>().add_systems(Update, soak);
        let mat = app.world_mut().resource_mut::<Assets<StandardMaterial>>().add(StandardMaterial { base_color: Color::linear_rgb(0.4, 0.4, 0.4), perceptual_roughness: 1.0, ..default() });
        app.world_mut().resource_scope(|w, _: Mut<Ambience>| Wettable::note(&mut w.commands(), &mat));
        app.world_mut().flush();
        let look = |app: &App| {
            let m = app.world().resource::<Assets<StandardMaterial>>().get(&mat).unwrap();
            (m.base_color.to_linear().red, m.perceptual_roughness)
        };
        let before = look(&app);
        for wet in [0.3, 1.0, 0.5, 0.0] {
            app.world_mut().resource_mut::<Ambience>().wet = wet;
            app.update();
        }
        let after = look(&app);
        assert!((before.0 - after.0).abs() < 1e-4 && (before.1 - after.1).abs() < 1e-4, "{before:?} {after:?}");
    }

    #[test]
    fn a_fallen_lamp_goes_dark() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, TransformPlugin, AssetPlugin::default())).init_asset::<StandardMaterial>().insert_resource(Ambience { night: 1.0, ..default() }).add_systems(Update, light_lamps);
        let pole = app.world_mut().spawn(Transform::default()).id();
        hang_light(&mut app.world_mut().commands(), pole, Vec3::Y * 7.0, 1000.0, 20.0);
        app.world_mut().flush();
        (0..2).for_each(|_| app.update());
        let lit = |app: &mut App| app.world_mut().query::<&PointLight>().single(app.world()).unwrap().intensity;
        assert!(lit(&mut app) > 900.0);
        app.world_mut().get_mut::<Transform>(pole).unwrap().rotation = Quat::from_rotation_x(1.5);
        (0..2).for_each(|_| app.update());
        assert_eq!(lit(&mut app), 0.0);
    }
}
