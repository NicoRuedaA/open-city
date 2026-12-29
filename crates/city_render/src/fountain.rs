//! Lo que se mueve solo en la calle: chorros de fuente, banderas, barcas que cabecean y lo que solo
//! brilla de noche dentro de un modelo.

use crate::weather::{Ambience, Bulbs};
use bevy::asset::RenderAssetUsages;
use bevy::camera::primitives::Aabb;
use bevy::camera::visibility::VisibilityRange;
use bevy::gltf::GltfMaterialName;
use bevy::light::NotShadowCaster;
use bevy::mesh::{Indices, MeshVertexBufferLayoutRef, PrimitiveTopology, VertexAttributeValues};
use bevy::pbr::{MaterialPipeline, MaterialPipelineKey};
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, RenderPipelineDescriptor, SpecializedMeshPipelineError};
use bevy::shader::ShaderRef;

const GRAVITY: f32 = 9.81;
/// Tramos de cada chorro.
const STEPS: u32 = 10;

/// Agua que vuela. El sitio de cada punto lo calcula jets.wesl; la malla trae de dónde sale, a qué
/// velocidad y cuándo pasa por ahí.
#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct JetWater {
    /// x: noche, de 0 a 1.
    #[uniform(0)]
    pub state: Vec4,
}

impl Material for JetWater {
    fn vertex_shader() -> ShaderRef {
        "embedded://city_render/jets.wesl".into()
    }
    fn fragment_shader() -> ShaderRef {
        "embedded://city_render/jets.wesl".into()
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
    fn specialize(_: &MaterialPipeline, d: &mut RenderPipelineDescriptor, _: &MeshVertexBufferLayoutRef, _: MaterialPipelineKey<Self>) -> Result<(), SpecializedMeshPipelineError> {
        d.primitive.cull_mode = None;
        Ok(())
    }
}

/// Segundos que tarda un chorro en bajar hasta donde acaba.
fn flight(y: f32, vy: f32, end: f32) -> f32 {
    (vy + (vy * vy + 2.0 * GRAVITY * (y - end)).max(0.0).sqrt()) / GRAVITY
}

/// Malla de los chorros y la caja que ocupan de verdad.
fn jets_mesh(streams: &[[f32; 9]]) -> (Mesh, Aabb) {
    let (mut start, mut speed, mut info, mut shape, mut index) = (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let (mut lo, mut hi) = (Vec3::MAX, Vec3::MIN);
    for (n, &[x, y, z, vx, vy, vz, end, wide, more]) in streams.iter().enumerate() {
        let (last, base) = (flight(y, vy, end), start.len() as u32);
        for i in 0..=STEPS {
            let t = last * i as f32 / STEPS as f32;
            let p = Vec3::new(x + vx * t, y + vy * t - GRAVITY / 2.0 * t * t, z + vz * t);
            let w = Vec3::splat(wide + more * t);
            (lo, hi) = (lo.min(p - w), hi.max(p + w));
            for side in [-1.0, 1.0] {
                start.push([x, y, z]);
                speed.push([vx, vy, vz]);
                info.push([t, side]);
                shape.push([wide, more, crate::shape::chance(n as u32 * 7 + 31) * 50.0, i as f32 / STEPS as f32]);
            }
        }
        for q in (0..STEPS).map(|i| base + i * 2) {
            index.extend([q, q + 1, q + 2, q + 1, q + 3, q + 2]);
        }
    }
    let mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, start)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, speed)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, info)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, shape)
        .with_inserted_indices(Indices::U32(index));
    (mesh, Aabb::from_min_max(lo, hi))
}

/// Chorros que aún no tienen su material.
#[derive(Component)]
pub struct Jets;

pub fn spawn_jets(commands: &mut Commands, meshes: &mut Assets<Mesh>, streams: &[[f32; 9]]) {
    if streams.is_empty() {
        return;
    }
    let (mesh, aabb) = jets_mesh(streams);
    commands.spawn((Name::new("chorros"), Jets, Mesh3d(meshes.add(mesh)), aabb, NotShadowCaster, Transform::default(), Visibility::default()));
}

fn dress_jets(mut commands: Commands, mut materials: ResMut<Assets<JetWater>>, amb: Res<Ambience>, q: Query<Entity, (With<Jets>, Without<MeshMaterial3d<JetWater>>)>) {
    for e in &q {
        commands.entity(e).insert(MeshMaterial3d(materials.add(JetWater { state: Vec4::new(amb.night, 0.0, 0.0, 0.0) })));
    }
}

fn light_jets(amb: Res<Ambience>, mut materials: ResMut<Assets<JetWater>>, mut shown: Local<i32>) {
    let step = (amb.night * 48.0).round() as i32;
    if step != *shown {
        *shown = step;
        materials.iter_mut().for_each(|(_, m)| m.state.x = step as f32 / 48.0);
    }
}

/// Tela atada a un mástil por el lado x = 0, colgando desde y = 0.
#[derive(Component, Debug, Clone, Copy)]
pub struct Flag {
    pub size: Vec2,
}

const FOLDS: usize = 24;

/// Dónde está un punto de la tela (de 0 a 1 a lo largo y a lo alto) en un momento dado.
fn waved(size: Vec2, u: f32, v: f32, t: f32) -> Vec3 {
    // Junto al mástil no se mueve; en la punta, lo que más.
    let k = u * size.x;
    let sway = (k * 2.1 - t * 4.2 + v * 0.7).sin() * 0.12 + (k * 4.3 - t * 6.7 - v * 1.3).sin() * 0.045;
    let droop = 0.05 * size.y * u * u;
    Vec3::new(k * 0.97, -v * size.y - droop, sway * size.x * 0.5 * u)
}

pub fn spawn_flag(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, tf: Transform, size: Vec2, stripes: &[([f32; 3], f32)]) {
    let (mut at, mut color, mut index) = (Vec::new(), Vec::new(), Vec::new());
    let mut top = 0.0;
    for (c, part) in stripes {
        let c = Color::srgb(c[0], c[1], c[2]).to_linear();
        let base = at.len() as u32;
        for v in [top, top + part] {
            for i in 0..=FOLDS {
                at.push([i as f32 / FOLDS as f32, v]);
                color.push([c.red, c.green, c.blue, 1.0]);
            }
        }
        top += part;
        let n = FOLDS as u32 + 1;
        for i in 0..FOLDS as u32 {
            let q = base + i;
            index.extend([q, q + n, q + 1, q + 1, q + n, q + n + 1]);
        }
    }
    let n = at.len();
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, at.iter().map(|p| waved(size, p[0], p[1], 0.0).to_array()).collect::<Vec<_>>())
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 0.0, 1.0]; n])
        // Qué punto de la tela es cada uno: con eso se vuelve a colocar en cada fotograma.
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, at)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, color)
        .with_inserted_indices(Indices::U32(index));
    mesh.asset_usage = RenderAssetUsages::default();
    let cloth = materials.add(StandardMaterial { perceptual_roughness: 0.85, reflectance: 0.2, cull_mode: None, double_sided: true, ..default() });
    let reach = Vec3::new(size.x, size.y * 0.6, size.x * 0.3);
    let aabb = Aabb { center: Vec3::new(size.x / 2.0, -size.y / 2.0, 0.0).into(), half_extents: reach.into() };
    commands.spawn((Name::new("bandera"), Flag { size }, Mesh3d(meshes.add(mesh)), MeshMaterial3d(cloth), aabb, tf, Visibility::default()));
}

/// De lejos no se nota que esté quieta.
fn wave_flags(time: Res<Time>, mut meshes: ResMut<Assets<Mesh>>, cam: Query<&GlobalTransform, With<Camera3d>>, flags: Query<(&Flag, &GlobalTransform, &Mesh3d)>) {
    let t = time.elapsed_secs_wrapped();
    let seen = city_proto::data::detail().flags.to;
    for (flag, at, mesh) in &flags {
        if !cam.iter().any(|c| c.translation().distance_squared(at.translation()) < seen * seen) {
            continue;
        }
        let Some(mut mesh) = meshes.get_mut(&mesh.0) else { continue };
        let Some(VertexAttributeValues::Float32x2(uv)) = mesh.attribute(Mesh::ATTRIBUTE_UV_0) else { continue };
        let (pos, nor): (Vec<_>, Vec<_>) = uv
            .iter()
            .map(|&[u, v]| {
                let p = waved(flag.size, u, v, t);
                let along = waved(flag.size, u + 0.01, v, t) - p;
                let down = p - waved(flag.size, u, v + 0.01, t);
                (p.to_array(), along.cross(down).normalize_or(Vec3::Z).to_array())
            })
            .unzip();
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, pos);
        mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, nor);
    }
}

/// Flota: sube y baja `swing` metros alrededor de `y`.
#[derive(Component, Debug, Clone, Copy)]
pub struct Afloat {
    pub y: f32,
    pub swing: f32,
}

fn float(time: Res<Time>, mut q: Query<(&Afloat, &mut Transform)>) {
    for (a, mut t) in &mut q {
        t.translation.y = a.y + (time.elapsed_secs() * 0.9).sin() * a.swing;
    }
}

/// Final del nombre de los materiales que en un modelo solo brillan de noche.
pub const NIGHT_SUFFIX: &str = "@noche";

/// Apunta con las farolas los materiales [`NIGHT_SUFFIX`] de los modelos recién puestos.
pub fn note_night_glow(
    materials: Res<Assets<StandardMaterial>>,
    mut bulbs: ResMut<Bulbs>,
    fresh: Query<(&GltfMaterialName, &MeshMaterial3d<StandardMaterial>), Added<GltfMaterialName>>,
) {
    for (name, mat) in &fresh {
        if name.0.ends_with(NIGHT_SUFFIX)
            && !bulbs.0.iter().any(|b| b.0 == mat.0)
            && let Some(m) = materials.get(&mat.0)
        {
            let night = m.emissive;
            bulbs.0.push((mat.0.clone(), LinearRgba::BLACK, night));
        }
    }
}

/// Metros a los que deja de verse un nodo de un modelo, si su nombre lo dice: `rejas@150m`.
fn reach(name: &str) -> Option<f32> {
    name.rsplit_once('@')?.1.strip_suffix('m')?.parse().ok().filter(|m| *m > 0.0)
}

/// Esconde de lejos los nodos con distancia ([`reach`]) de los modelos recién puestos.
fn hide_far_parts(mut commands: Commands, fresh: Query<(Entity, &ChildOf), Added<GltfMaterialName>>, names: Query<&Name>) {
    for (e, parent) in &fresh {
        if let Some(m) = names.get(parent.parent()).ok().and_then(|n| reach(n)) {
            commands.entity(e).insert(VisibilityRange { start_margin: 0.0..0.0, end_margin: m..m + 10.0, use_aabb: true });
        }
    }
}

pub(crate) fn plugin(app: &mut App) {
    bevy::asset::embedded_asset!(app, "jets.wesl");
    app.add_plugins(MaterialPlugin::<JetWater>::default())
        .init_resource::<Bulbs>()
        .add_systems(Update, (dress_jets, light_jets, wave_flags, float, hide_far_parts, note_night_glow.before(crate::weather::light_lamps)));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Un chorro recto hacia arriba sube v²/2g y vuelve; su caja lo abarca.
    #[test]
    fn a_jet_goes_up_and_comes_back_inside_its_box() {
        let t = flight(0.5, 6.0, 0.5);
        assert!((t - 12.0 / GRAVITY).abs() < 1e-4);
        let (mesh, aabb) = jets_mesh(&[[10.0, 0.5, 20.0, 0.0, 6.0, 0.0, 0.5, 0.05, 0.1]]);
        assert_eq!(mesh.count_vertices(), 22);
        assert!((aabb.max().y - (0.5 + 36.0 / (2.0 * GRAVITY))).abs() < 0.2, "{aabb:?}");
        assert!(aabb.min().x < 10.0 && aabb.max().z > 20.0);
    }

    #[test]
    fn the_flag_stays_tied_to_its_pole() {
        for t in [0.0, 0.7, 31.0] {
            for v in [0.0, 0.5, 1.0] {
                assert_eq!(waved(Vec2::new(3.0, 2.0), 0.0, v, t), Vec3::new(0.0, -v * 2.0, 0.0));
            }
        }
        assert_ne!(waved(Vec2::new(3.0, 2.0), 1.0, 0.5, 0.0), waved(Vec2::new(3.0, 2.0), 1.0, 0.5, 0.4));
    }

    #[test]
    fn parts_with_a_distance_in_their_name_hide_from_afar() {
        assert_eq!(reach("medio 0_1@280m"), Some(280.0));
        for name in ["cuerpo 0_1", "ventanas@noche", "@m", "x@-3m"] {
            assert_eq!(reach(name), None, "{name}");
        }
        let mut app = App::new();
        app.add_plugins(MinimalPlugins).add_systems(Update, hide_far_parts);
        let [near, always] = ["rejas@150m", "muro"].map(|n| {
            let node = app.world_mut().spawn(Name::new(n)).id();
            app.world_mut().spawn((GltfMaterialName("piedra".into()), ChildOf(node))).id()
        });
        app.update();
        assert_eq!(app.world().get::<VisibilityRange>(near).unwrap().end_margin, 150.0..160.0);
        assert!(app.world().get::<VisibilityRange>(always).is_none());
    }

    #[test]
    fn night_parts_of_a_model_are_noted_once() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, bevy::asset::AssetPlugin::default())).init_asset::<StandardMaterial>().init_resource::<Bulbs>().add_systems(Update, note_night_glow);
        let glow = LinearRgba::rgb(5.0, 4.0, 3.0);
        let mat = app.world_mut().resource_mut::<Assets<StandardMaterial>>().add(StandardMaterial { emissive: glow, ..default() });
        for name in ["ventanas@noche", "ventanas@noche", "muro"] {
            app.world_mut().spawn((GltfMaterialName(name.into()), MeshMaterial3d(mat.clone())));
        }
        app.update();
        let bulbs = &app.world().resource::<Bulbs>().0;
        assert_eq!(bulbs.len(), 1);
        assert_eq!((bulbs[0].1, bulbs[0].2), (LinearRgba::BLACK, glow));
    }
}
