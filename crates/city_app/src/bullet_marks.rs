//! Huella de las balas: cada superficie se marca y salta a su manera.
//!
//! La física choca con cajas simples. Aquí se busca la malla que se ve en ese
//! sitio, se deduce de qué es por su material y se le amolda la marca
//! ([`city_render::decal`]). La marca cuelga de la pieza: se mueve, se abolla
//! y desaparece con ella.

use crate::blast::Wreck;
use crate::traffic::AiCar;
use crate::train::TrainCar;
use crate::weapon::{FxRng, SparkAssets};
use bevy::asset::AssetPath;
use bevy::gltf::GltfMaterialName;
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use std::collections::{HashMap, VecDeque};
use city_render::breakable::{Breakable, PropKind};
use city_render::decal::{NoMarks, Patch, VisibleMeshes};
use city_render::destruction::{Leaf, Puff};
use city_render::{glass::GlassMaterial, lawn::LawnMaterial, water::WaterMaterial};
use city_physics::vehicle::Vehicle;
use city_stream::{DamageMark, StructCollider, StructMesh};

/// De qué está hecho lo tocado. Las siete primeras son, en este orden, las
/// filas de la lámina de dibujos (`tools/impactos/genera.py`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Surface {
    Stone,
    Asphalt,
    Metal,
    Wood,
    Glass,
    Earth,
    /// Lona, tapicería y goma.
    Cloth,
    Leaf,
    Water,
}

const ROWS: f32 = 7.0;
const VARIANTS: u32 = 4;

impl Surface {
    /// Mitad del lado del dibujo (m). Nada: la bala no deja huella.
    fn mark_half_m(self) -> Option<f32> {
        Some(match self {
            Self::Stone => 0.15,
            Self::Asphalt => 0.15,
            Self::Metal => 0.07,
            Self::Wood => 0.11,
            Self::Glass => 0.26,
            Self::Earth => 0.13,
            Self::Cloth => 0.055,
            Self::Leaf | Self::Water => return None,
        })
    }

    /// Por el nombre del material o de su textura.
    fn from_name(name: &str) -> Option<Self> {
        const WORDS: [(&[&str], Surface); 8] = [
            (&["suelo_parque", "tierra", "soil"], Surface::Earth),
            (&["hojas", "frondas", "seto", "leaf"], Surface::Leaf),
            (&["cristal", "vidrio", "glass", "tienda_"], Surface::Glass),
            (&["toldo", "lona", "sofa", "pillow", "bed_", "rubber"], Surface::Cloth),
            (&["asfalto", "pintura", "bus_"], Surface::Asphalt),
            (&["hierro", "metal", "farola", "tapa_", "barandilla", "enrollable", "marquesina", "estatua", "laurel", "rotulo", "letras"], Surface::Metal),
            (
                &["madera", "tablas", "veta", "parque", "persiana", "banco", "wood", "tronco", "ramas", "nightstand", "bookshelf", "cabinet", "table"],
                Surface::Wood,
            ),
            (
                &["piedra", "revoco", "sillar", "mares", "caliza", "losas", "acera", "hormigon", "ladrillo", "teja", "azulejo", "hidraulica", "pared", "fachada", "crema", "tactil", "pavimento", "roca"],
                Surface::Stone,
            ),
        ];
        let name = name.to_lowercase();
        WORDS.iter().find(|(words, _)| words.iter().any(|w| name.contains(w))).map(|x| x.1)
    }

    /// Por la clase de objeto, si su material no dice nada.
    fn of_prop(kind: PropKind) -> Self {
        match kind {
            PropKind::Tree | PropKind::Bench | PropKind::Furniture => Self::Wood,
            PropKind::Lamp | PropKind::Statue | PropKind::Bin | PropKind::Bollard | PropKind::Shelter | PropKind::Chair | PropKind::Post => Self::Metal,
            PropKind::Hedge => Self::Leaf,
            PropKind::Parasol | PropKind::Awning => Self::Cloth,
            PropKind::Glass => Self::Glass,
            PropKind::Stone | PropKind::Clock | PropKind::Planter | PropKind::Panel | PropKind::Facade | PropKind::Roof => Self::Stone,
        }
    }

    /// Pieza de un coche.
    fn of_car(piece: &str) -> Self {
        match piece {
            "vidrio" | "cristales" => Self::Glass,
            "rueda" => Self::Cloth,
            _ => Self::Metal,
        }
    }
}

/// Bala que ha tocado algo que no es una persona.
#[derive(Message, Debug, Clone, Copy)]
pub struct Impact {
    pub pos: Vec3,
    pub dir: Vec3,
    /// De la caja de choque, no de lo que se ve.
    pub normal: Vec3,
    pub target: Option<Entity>,
    /// Lo que ha volado (m): antes de eso no hay nada que marcar.
    pub flown: f32,
}

/// Marca puesta; se limita el número total.
#[derive(Component)]
pub struct BulletHole {
    /// Lo que paró la bala.
    pub target: Option<Entity>,
}
const MAX_BULLET_HOLES: usize = 260;

/// Cuánto se busca lo que se ve, antes y después del choque (m).
const BEFORE_M: f32 = 0.35;
const BEHIND_M: f32 = 0.9;
/// La carrocería queda más hundida en su caja.
const BEHIND_CAR_M: f32 = 2.2;
/// El agua no frena la bala hasta el fondo: su lámina está más atrás.
const BEFORE_FLOOR_M: f32 = 3.0;

/// Hasta dónde sigue la bala que pasa por un hueco.
const THROUGH_M: f32 = 12.0;

/// Esquirla: trocito que salta y cae.
#[derive(Component)]
struct Chip {
    vel: Vec3,
    spin: Vec3,
    size: Vec3,
    age: f32,
    life: f32,
}

#[derive(Resource, Default)]
pub(crate) struct MarkAssets {
    /// Marcas puestas, de la más vieja a la más nueva.
    placed: VecDeque<Entity>,
    sheet: Option<Handle<StandardMaterial>>,
    chip: Option<Handle<Mesh>>,
    chips: HashMap<Surface, Handle<StandardMaterial>>,
}

impl MarkAssets {
    fn sheet(&mut self, assets: &AssetServer, materials: &mut Assets<StandardMaterial>) -> Handle<StandardMaterial> {
        let load = |map: &str, srgb: bool| {
            assets
                .load_builder()
                .with_settings(move |s: &mut bevy::image::ImageLoaderSettings| s.is_srgb = srgb)
                .load(AssetPath::from(format!("materials/impactos/impactos_{map}.ktx2")))
        };
        self.sheet
            .get_or_insert_with(|| {
                materials.add(StandardMaterial {
                    base_color_texture: Some(load("albedo", true)),
                    normal_map_texture: Some(load("nor", false)),
                    alpha_mode: AlphaMode::Blend,
                    perceptual_roughness: 0.8,
                    reflectance: 0.3,
                    cull_mode: None,
                    // Encima de los cristales, que también son transparentes.
                    depth_bias: 1.5,
                    ..default()
                })
            })
            .clone()
    }
}

pub struct BulletMarksPlugin;

impl Plugin for BulletMarksPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<MarkAssets>().add_message::<Impact>().add_systems(
            Update,
            (step_chips, clean_wrecks).run_if(crate::hud::not_paused),
        );
    }
}

type Materials<'a> = (
    Option<&'a MeshMaterial3d<StandardMaterial>>,
    Has<MeshMaterial3d<GlassMaterial>>,
    Has<MeshMaterial3d<LawnMaterial>>,
    Has<MeshMaterial3d<WaterMaterial>>,
    Option<&'a GltfMaterialName>,
    Option<&'a Name>,
);

type Seen<'a> = <Materials<'static> as bevy::ecs::query::QueryData>::Item<'a, 'a>;

/// Texturas transparentes de suciedad: se ve lo de debajo, y eso se marca.
fn is_veil(m: &StandardMaterial) -> bool {
    matches!(m.alpha_mode, AlphaMode::Blend) && m.base_color_texture.is_some()
}

/// De qué es una pieza, por orden: coche, material propio, nombre, aspecto.
fn surface_of(piece: Option<Seen>, car: bool, prop: Option<PropKind>, floor: bool, materials: &Assets<StandardMaterial>, assets: &AssetServer) -> Surface {
    let fallback = prop.map_or(if floor { Surface::Asphalt } else { Surface::Stone }, Surface::of_prop);
    let Some((mat, glass, lawn, water, gltf, name)) = piece else { return if car { Surface::Metal } else { fallback } };
    if car {
        return Surface::of_car(name.map_or("", |n| n.as_str()));
    }
    for (yes, what) in [(glass, Surface::Glass), (lawn, Surface::Earth), (water, Surface::Water)] {
        if yes {
            return what;
        }
    }
    if let Some(s) = gltf.and_then(|n| Surface::from_name(&n.0)) {
        return s;
    }
    let Some(m) = mat.and_then(|m| materials.get(&m.0)) else { return fallback };
    let file = m.base_color_texture.as_ref().and_then(|t| assets.get_path(t.id()));
    let stem = file.as_ref().and_then(|p| p.path().file_stem()).map(|s| s.to_string_lossy().into_owned());
    if let Some(s) = stem.and_then(|s| Surface::from_name(&s)) {
        return s;
    }
    let clear = !matches!(m.alpha_mode, AlphaMode::Opaque | AlphaMode::Mask(_));
    if m.perceptual_roughness < 0.2 && (clear || m.metallic < 0.45) {
        return Surface::Glass;
    }
    if m.metallic >= 0.45 { Surface::Metal } else { fallback }
}

type IsCar = Or<(With<AiCar>, With<Vehicle>, With<Wreck>, With<TrainCar>)>;

/// Marca cada impacto y hace saltar lo que toque.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(crate) fn mark(
    mut commands: Commands,
    mut impacts: MessageReader<Impact>,
    visible: VisibleMeshes,
    (pieces, parents, batched): (Query<Materials>, Query<&ChildOf>, Query<(), With<city_render::batch::InBatch>>),
    (cars, props, walls): (Query<(), IsCar>, Query<(&Breakable, &Transform)>, Query<&StructCollider>),
    nodes: Query<&StructMesh>,
    assets: Option<Res<AssetServer>>,
    (mut kit, mut sparks): (ResMut<MarkAssets>, ResMut<SparkAssets>),
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut splashes: MessageWriter<city_render::water::Splash>,
) {
    let Some(assets) = assets else { return };
    for hit in impacts.read() {
        let car = hit.target.is_some_and(|t| cars.contains(t));
        let (prop, place) = hit.target.and_then(|t| props.get(t).ok()).unzip();
        let floor = hit.target.is_none() || hit.normal.y > 0.7;
        let water = |e: Entity| pieces.get(e).is_ok_and(|p| p.3);
        let of_target = |e: Entity| hit.target.is_some_and(|t| e == t || parents.iter_ancestors(e).any(|a| a == t));
        let solid = |e: Entity| {
            !pieces.get(e).is_ok_and(|p| p.0.and_then(|m| materials.get(&m.0)).is_some_and(is_veil))
        };
        let back = |m: f32| hit.pos - hit.dir * m.min(hit.flown);
        let on = floor
            .then(|| visible.between(back(BEFORE_FLOOR_M), hit.pos, water))
            .flatten()
            .or_else(|| visible.between(back(BEFORE_M), hit.pos + hit.dir * if car { BEHIND_CAR_M } else { BEHIND_M }, |e| (!car || of_target(e)) && solid(e)));
        // Por un hueco de una silla o por encima del capó: da en lo de detrás.
        let through = on.is_none() && (car || prop.is_some());
        let on = if through { visible.between(hit.pos, hit.pos + hit.dir * THROUGH_M, solid) } else { on };
        if through && on.is_none() {
            continue;
        }
        let own = on.is_none_or(|c| of_target(c.entity));
        let (car, prop) = (car && own, prop.filter(|_| own));
        let surface = surface_of(on.and_then(|c| pieces.get(c.entity).ok()), car, prop.map(|p| p.kind), floor, &materials, &assets);
        let (point, normal) = on.map_or((hit.pos, hit.normal), |c| (c.point, c.normal));
        let mut rng = FxRng::at(point);
        debug!("bala en {point:?}: {surface:?}, objeto {:?}, pieza {:?}", hit.target, on.map(|c| c.entity));
        burst(&mut commands, &mut kit, &mut sparks, &mut materials, &assets, &mut rng, surface, prop, point, normal, hit.dir);
        if surface == Surface::Water {
            splashes.write(city_render::water::Splash { pos: point, strength: 0.2 });
        }
        let Some(half) = surface.mark_half_m() else { continue };
        let turn = if surface == Surface::Wood { rng.range(-0.08, 0.08) } else { rng.range(0.0, std::f32::consts::TAU) };
        // La veta de la madera corre a lo largo de la pieza: casi siempre de pie.
        let grain = prop.zip(place).filter(|p| p.0.kind == PropKind::Bench).and_then(|(b, t)| long_axis(b, t)).filter(|g| g.dot(normal).abs() < 0.8);
        let up = Quat::from_axis_angle(normal, turn) * grain.unwrap_or(if normal.y.abs() > 0.9 { Vec3::X } else { Vec3::Y });
        let cell = Vec2::new(1.0 / VARIANTS as f32, 1.0 / ROWS);
        let corner = Vec2::new((rng.u32() % VARIANTS) as f32, surface as u8 as f32) * cell;
        let patch = Patch { point, normal, up, half: half * rng.range(0.88, 1.15), tile: Rect::from_corners(corner, corner + cell) };
        let worn = on.and_then(|c| visible.wrap(&c, &patch).map(|m| (m, Some(c.entity))));
        // Sin malla que recortar solo vale lo que es plano y no se mueve.
        let flat = || (!car && prop.is_none()).then(|| patch.flat().map(|m| (m, None))).flatten();
        let Some((mesh, piece)) = worn.or_else(flat) else { continue };
        let hole = commands
            .spawn((
                Name::new("agujero de bala"),
                BulletHole { target: hit.target.filter(|_| own) },
                NoMarks,
                NotShadowCaster,
                Mesh3d(assets.add(mesh)),
                MeshMaterial3d(kit.sheet(&assets, &mut materials)),
                Transform::default(),
            ))
            .id();
        if let Some(piece) = piece {
            commands.entity(hole).insert(ChildOf(piece));
            // Su pieza se dibuja unida a las demás y ella misma está oculta.
            if parents.get(piece).is_ok_and(|p| batched.contains(p.0)) {
                commands.entity(hole).insert(Visibility::Visible);
            }
        }
        // En un edificio, cae con su trozo de pared.
        let node = piece.and_then(|p| parents.iter_ancestors(p).find_map(|a| nodes.get(a).ok())).map(|n| (n.parcel, n.node));
        let wall = || hit.target.filter(|_| !through).and_then(|t| walls.get(t).ok()).map(|w| (w.parcel, w.node));
        if let Some((parcel, node)) = node.or_else(wall) {
            commands.entity(hole).insert(DamageMark { parcel, node });
        }
        kit.placed.push_back(hole);
        // La más vieja deja sitio a la nueva.
        if kit.placed.len() > MAX_BULLET_HOLES && let Some(old) = kit.placed.pop_front() {
            commands.entity(old).try_despawn();
        }
    }
}

/// Sentido de las tablas de un banco: a lo largo de su caja mayor.
fn long_axis(b: &Breakable, t: &Transform) -> Option<Vec3> {
    let big = b.boxes.iter().max_by(|a, b| a.size.element_product().total_cmp(&b.size.element_product()))?;
    let axis = if big.size.x >= big.size.z { Vec3::X } else { Vec3::Z };
    Some(t.rotation * big.rot * axis)
}

/// Lo que salta con el golpe: polvo, chispas, astillas, esquirlas u hojas.
#[allow(clippy::too_many_arguments)]
fn burst(
    commands: &mut Commands,
    kit: &mut MarkAssets,
    sparks: &mut SparkAssets,
    materials: &mut Assets<StandardMaterial>,
    assets: &AssetServer,
    rng: &mut FxRng,
    surface: Surface,
    prop: Option<&Breakable>,
    at: Vec3,
    normal: Vec3,
    dir: Vec3,
) {
    // Rebota hacia fuera, algo ladeado según venía.
    let bounce = (normal + (dir - 2.0 * dir.dot(normal) * normal) * 0.5).normalize_or(normal);
    let dust = match surface {
        // Los muros sueltan polvo de su color.
        Surface::Stone => Some((5, 0.17, prop.map_or([0.72, 0.67, 0.60], |p| p.color))),
        Surface::Asphalt => Some((4, 0.14, [0.42, 0.41, 0.40])),
        Surface::Earth => Some((5, 0.15, [0.30, 0.22, 0.14])),
        Surface::Wood => Some((2, 0.10, [0.55, 0.43, 0.30])),
        Surface::Cloth => Some((2, 0.08, [0.6, 0.58, 0.55])),
        Surface::Glass => Some((2, 0.09, [0.85, 0.90, 0.92])),
        Surface::Metal | Surface::Leaf | Surface::Water => None,
    };
    for _ in 0..dust.map_or(0, |d| d.0) {
        let (_, size, color) = dust.unwrap_or_default();
        let vel = bounce * rng.range(0.7, 2.6) + rng.dir() * 0.5;
        let (mut puff, tf) = Puff::dust(at + normal * 0.04, vel, size * rng.range(0.7, 1.3), color);
        puff.life = rng.range(0.45, 0.9);
        puff.alpha = 0.55;
        puff.seed = rng.u32();
        commands.spawn((puff, tf, Visibility::default()));
    }
    if surface == Surface::Metal {
        sparks.throw(commands, assets, materials, rng, 9, at + normal * 0.01, bounce);
        // Destello de un instante.
        let mut flash = Puff::new(Vec3::ZERO, 0.10, 0.8, 0.07, [1.0, 0.78, 0.42], 0.9);
        flash.additive = true;
        commands.spawn((flash, Transform::from_translation(at + normal * 0.03), Visibility::default()));
    }
    if surface == Surface::Leaf {
        for i in 0..5 {
            commands.spawn((
                Leaf { vel: (bounce * 0.6 + rng.dir()) * rng.range(0.6, 2.0), size: rng.range(0.07, 0.13), twig: i == 4, seed: rng.u32(), age: 0.0 },
                Transform::from_translation(at).with_rotation(Quat::from_axis_angle(rng.dir(), rng.range(0.0, 3.0))).with_scale(Vec3::ZERO),
                Visibility::default(),
            ));
        }
    }
    // Cuántas, de qué tamaño (m) y de qué color.
    let (count, size, color) = match surface {
        Surface::Stone => (6, Vec3::new(0.016, 0.011, 0.013), [0.70, 0.66, 0.59]),
        Surface::Asphalt => (6, Vec3::new(0.013, 0.010, 0.012), [0.20, 0.20, 0.20]),
        Surface::Earth => (7, Vec3::new(0.018, 0.015, 0.016), [0.20, 0.14, 0.09]),
        Surface::Wood => (7, Vec3::new(0.005, 0.045, 0.006), [0.62, 0.46, 0.28]),
        Surface::Glass => (9, Vec3::new(0.016, 0.022, 0.002), [0.80, 0.90, 0.92]),
        _ => return,
    };
    let mesh = kit.chip.get_or_insert_with(|| assets.add(Cuboid::new(1.0, 1.0, 1.0).into())).clone();
    let material = kit
        .chips
        .entry(surface)
        .or_insert_with(|| {
            let rough = if surface == Surface::Glass { 0.1 } else { 0.9 };
            materials.add(StandardMaterial { base_color: Color::srgb(color[0], color[1], color[2]), perceptual_roughness: rough, ..default() })
        })
        .clone();
    for _ in 0..count {
        let chip = Chip {
            vel: (bounce + rng.dir() * 0.7) * rng.range(1.0, 4.0) + Vec3::Y * rng.range(0.0, 1.2),
            spin: rng.dir() * rng.range(5.0, 25.0),
            size: size * rng.range(0.5, 1.5),
            age: 0.0,
            life: rng.range(0.5, 1.0),
        };
        let tf = Transform::from_translation(at + normal * 0.02).with_rotation(Quat::from_axis_angle(rng.dir(), rng.range(0.0, 3.0))).with_scale(chip.size);
        commands.spawn((chip, NoMarks, NotShadowCaster, Mesh3d(mesh.clone()), MeshMaterial3d(material.clone()), tf));
    }
}

fn step_chips(time: Res<Time>, mut commands: Commands, mut chips: Query<(Entity, &mut Chip, &mut Transform)>) {
    let dt = time.delta_secs();
    for (e, mut c, mut t) in &mut chips {
        c.age += dt;
        if c.age > c.life {
            commands.entity(e).despawn();
            continue;
        }
        c.vel.y -= 9.8 * dt;
        t.translation += c.vel * dt;
        let floor = crate::city::ground(t.translation) + 0.02;
        if t.translation.y < floor {
            t.translation.y = floor;
            c.vel *= Vec3::new(0.4, -0.25, 0.4);
        }
        t.rotate(Quat::from_scaled_axis(c.spin * dt));
        // Encoge al final en vez de borrarse de golpe.
        t.scale = c.size * ((c.life - c.age) / 0.15).clamp(0.01, 1.0);
    }
}

/// Un coche calcinado cambia toda su chapa: las marcas se van con ella.
fn clean_wrecks(mut commands: Commands, burnt: Query<Entity, Added<Wreck>>, holes: Query<(Entity, &BulletHole)>) {
    for car in &burnt {
        for (hole, _) in holes.iter().filter(|h| h.1.target == Some(car)) {
            commands.entity(hole).try_despawn();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn materials_are_recognised_by_name() {
        for (name, what) in [
            ("palma_cristal", Surface::Glass),
            ("palma_revoco_ocre", Surface::Stone),
            ("palma_persiana_gris", Surface::Wood),
            ("palma_hierro", Surface::Metal),
            ("palma_toldo_verde", Surface::Cloth),
            ("palma_rotulo_3", Surface::Metal),
            ("asfalto_albedo", Surface::Asphalt),
            ("pintura_albedo", Surface::Asphalt),
            ("acera_albedo", Surface::Stone),
            ("tapa_albedo", Surface::Metal),
            ("suelo_parque_albedo", Surface::Earth),
            ("interior_parque_albedo", Surface::Wood),
            ("ficus_tronco1", Surface::Wood),
            ("ficus_hojas", Surface::Leaf),
            ("wooden_bookshelf_worn", Surface::Wood),
            ("LightMetal", Surface::Metal),
        ] {
            assert_eq!(Surface::from_name(name), Some(what), "{name}");
        }
        assert_eq!(Surface::from_name("White"), None);
    }

    #[test]
    fn cars_are_metal_glass_and_rubber() {
        assert_eq!(["pintura", "vidrio", "cristales", "rueda", "faros"].map(Surface::of_car), [Surface::Metal, Surface::Glass, Surface::Glass, Surface::Cloth, Surface::Metal]);
    }

    /// Cada fila de la lámina tiene su superficie; hojas y agua no se marcan.
    #[test]
    fn every_marked_surface_has_its_row() {
        let rows = [Surface::Stone, Surface::Asphalt, Surface::Metal, Surface::Wood, Surface::Glass, Surface::Earth, Surface::Cloth];
        assert_eq!(rows.len(), ROWS as usize);
        for (i, s) in rows.into_iter().enumerate() {
            assert_eq!(s as usize, i);
            assert!(s.mark_half_m().is_some());
        }
        assert!(Surface::Leaf.mark_half_m().is_none() && Surface::Water.mark_half_m().is_none());
    }

    fn world() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, TransformPlugin, AssetPlugin::default(), bevy::image::ImagePlugin::default(), bevy::mesh::MeshPlugin))
            .init_asset::<StandardMaterial>()
            .init_resource::<MarkAssets>()
            .init_resource::<SparkAssets>()
            .add_message::<Impact>()
            .add_message::<city_render::water::Splash>()
            .add_systems(Update, mark);
        app
    }

    fn holes(app: &mut App) -> Vec<(Entity, Option<Entity>)> {
        app.world_mut().query_filtered::<(Entity, Option<&ChildOf>), With<BulletHole>>().iter(app.world()).map(|(e, p)| (e, p.map(|p| p.0))).collect()
    }

    /// Un banco: la caja de choque sobresale 10 cm de lo que se ve.
    fn bench(app: &mut App) -> (Entity, Entity) {
        let mesh = app.world_mut().resource_mut::<Assets<Mesh>>().add(Cuboid::new(1.0, 1.0, 1.0));
        let aabb = bevy::camera::primitives::Aabb::from_min_max(Vec3::splat(-0.5), Vec3::splat(0.5));
        let seen = InheritedVisibility::VISIBLE;
        let root = app.world_mut().spawn((Transform::default(), Breakable::new(PropKind::Bench, 1.0, Vec::new()))).id();
        let piece = app.world_mut().spawn((Mesh3d(mesh), aabb, GlobalTransform::default(), Transform::default(), seen, ChildOf(root))).id();
        app.world_mut().entity_mut(piece).insert(InheritedVisibility::VISIBLE);
        (root, piece)
    }

    #[test]
    fn a_mark_sticks_to_the_visible_piece_and_goes_away_with_it() {
        let mut app = world();
        let (root, piece) = bench(&mut app);
        let hit = Impact { pos: Vec3::Z * 0.6, dir: Vec3::NEG_Z, normal: Vec3::Z, target: Some(root), flown: 5.0 };
        app.world_mut().write_message(hit);
        app.update();
        let found = holes(&mut app);
        assert_eq!(found.iter().map(|h| h.1).collect::<Vec<_>>(), [Some(piece)]);
        app.world_mut().entity_mut(root).despawn();
        assert!(holes(&mut app).is_empty());
    }

    #[test]
    fn old_marks_make_room_for_new_ones() {
        let mut app = world();
        for i in 0..MAX_BULLET_HOLES + 15 {
            app.world_mut().write_message(Impact { pos: Vec3::new(i as f32, 0.0, 0.0), dir: Vec3::NEG_Y, normal: Vec3::Y, target: None, flown: 5.0 });
            app.update();
        }
        assert_eq!(holes(&mut app).len(), MAX_BULLET_HOLES);
    }

    /// Por el hueco de una silla: marca lo de detrás, que no se va con ella.
    #[test]
    fn a_bullet_through_a_gap_marks_what_is_behind() {
        let mut app = world();
        let (_, piece) = bench(&mut app);
        let chair = app.world_mut().spawn((Transform::from_xyz(0.0, 0.0, 5.0), Breakable::new(PropKind::Chair, 1.0, Vec::new()))).id();
        app.world_mut().write_message(Impact { pos: Vec3::Z * 5.0, dir: Vec3::NEG_Z, normal: Vec3::Z, target: Some(chair), flown: 5.0 });
        app.update();
        assert_eq!(holes(&mut app).iter().map(|h| h.1).collect::<Vec<_>>(), [Some(piece)]);
        assert!(app.world_mut().query::<&BulletHole>().iter(app.world()).all(|h| h.target.is_none()));
    }

    #[test]
    fn a_burnt_car_loses_its_marks_and_the_others_keep_theirs() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins).add_systems(Update, clean_wrecks);
        let [burnt, whole] = [(); 2].map(|_| app.world_mut().spawn_empty().id());
        for car in [burnt, whole] {
            app.world_mut().spawn(BulletHole { target: Some(car) });
        }
        app.world_mut().entity_mut(burnt).insert(Wreck(0.0));
        app.update();
        let left: Vec<_> = app.world_mut().query::<&BulletHole>().iter(app.world()).map(|h| h.target).collect();
        assert_eq!(left, [Some(whole)]);
    }
}
