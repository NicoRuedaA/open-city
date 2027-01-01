//! El municipio alrededor de los distritos a mano (`ciudades/<id>/territorio/`, [`city_proto::territory`]):
//! qué se dibuja, qué se pisa y en qué casas se entra, según dónde está quien juega.
//!
//! Cada tesela de 256 m pasa por tres niveles. Lejos, los bultos de sus casas y sus copas sobre un relieve
//! grueso; a media distancia, su suelo, sus fachadas y sus árboles; cerca, además, bordillos, mobiliario,
//! coches aparcados, tapias y todo lo que para. Las mallas se hacen en hilos aparte y entran en el juego
//! repartidas entre fotogramas.
//!
//! Las casas de alrededor se convierten en parcelas como las de `parcels/`: el mismo generador, con su
//! interior y sus piezas que se rompen. Mientras tanto se ve su cáscara, y se choca con ella.

use crate::map_art::{chart, Atlas, Chart};
use crate::parcel::ParcelRoots;
use crate::player::MainCamera;
use crate::traffic::{park_car, CarLook, CarLooks};
use avian3d::prelude::*;
use bevy::asset::io::memory::{Dir, MemoryAssetReader};
use bevy::asset::io::{AssetSourceBuilder, ErasedAssetReader};
use bevy::camera::visibility::VisibilityRange;
use bevy::prelude::*;
use bevy::tasks::{block_on, poll_once, AsyncComputeTaskPool, Task};
use city_physics::character::PlayerCharacter;
use city_procgen::imported::ShellDetail;
use city_proto::data::{buildings, detail, loading};
use city_proto::territory::{tile_at, House, Planted, Prop, Territory, Tile, TileId, WallKind, TILE_M};
use city_render::batch::Batches;
use city_render::lawn::LawnMaterial;
use city_render::territory::ground::{self, Slope};
use city_render::territory::{props, shells, trees, Layer, Skin, Skins};
use city_sim::ParcelSim;
use city_stream::{level_at, CatalogEntry, Districts, LayerPart, LayerReady, Level, LoadedParcels, ParcelCatalog, ParcelLayer, ParcelLayerRoot, ParcelStateCache, UnloadParcel, ViewerPos};
use city_types::{ParcelId, ParcelPlacement};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};
use std::path::Path;
use std::sync::{Arc, LazyLock};
use std::time::{Duration, Instant};

/// De dónde se cargan los `.glb` de las casas del territorio: de la memoria, recién hechos.
pub const HOUSES: &str = "casas";
static FILES: LazyLock<Dir> = LazyLock::new(Dir::default);

/// Fuente de ficheros [`HOUSES`]. Va antes que los complementos del motor.
pub fn source() -> AssetSourceBuilder {
    AssetSourceBuilder::new(|| Box::new(MemoryAssetReader { root: FILES.clone() }) as Box<dyn ErasedAssetReader>)
}

/// De un fotograma a otro nadie anda ni conduce tanto (m).
pub(crate) const JUMP_M: f32 = 60.0;
/// Teselas haciéndose a la vez.
const MAKING: usize = 6;
/// Lado de los trozos en que van juntas las fachadas de cerca (m).
const CHUNK_M: f32 = 64.0;
/// Lo que se gasta por fotograma en poner cosas ya hechas, y vértices que se suben como mucho.
const FRAME: Duration = Duration::from_micros(1300);
const FRAME_VERTICES: usize = 70_000;
/// Fotogramas que sigue lo viejo cuando lo nuevo ya está.
const OVERLAP: u8 = 3;

/// Desde aquí se va deprisa: no da tiempo a entrar en ninguna casa.
const FAST_MS: f32 = 9.0;
const HOUSES_MAKING: usize = 3;

/// Trozo de fachadas de una tesela.
struct Chunk {
    houses: Vec<usize>,
    root: Entity,
    /// Las que no lleva dibujadas, porque ya están como parcela.
    without: BTreeSet<usize>,
    making: Option<(BTreeSet<usize>, Task<Vec<Layer>>)>,
}

/// Lo que guarda una tesela de cerca.
struct Close {
    tile: Arc<Tile>,
    chunks: HashMap<(i32, i32), Chunk>,
    /// Suelo, aceras y tapias.
    bodies: Vec<Entity>,
    /// Lo que para cada casa mientras no es parcela.
    houses: Vec<Option<Entity>>,
    /// Rectángulo de cada casa, en el mundo.
    boxes: Vec<Rect>,
    /// Las bombillas: las de las farolas y las de los faroles de pared.
    lamps: [Vec<Vec3>; 2],
}

struct Shown {
    level: Level,
    root: Entity,
    close: Option<Close>,
    /// Su dibujo para el minimapa.
    map: Option<Arc<Chart>>,
}

#[derive(Default)]
struct Slot {
    shown: Option<Shown>,
    making: Option<(Level, Task<Result<Made, String>>)>,
    /// Ya hecho, a la espera de que le toque entrar en el juego.
    entering: Option<Level>,
}

/// Una tesela hecha: todo en metros desde su esquina.
struct Made {
    id: TileId,
    level: Level,
    layers: Vec<Layer>,
    chunks: Vec<((i32, i32), Vec<usize>, Vec<Layer>)>,
    trees: Vec<(Planted, f32)>,
    props: Vec<(Prop, usize, Vec3, f32)>,
    puddles: Vec<(Vec3, Vec3, f32)>,
    bodies: Vec<(Collider, Vec3)>,
    houses: Vec<Option<Collider>>,
    tile: Option<Arc<Tile>>,
    map: Option<Arc<Chart>>,
}

fn corner(id: TileId) -> Vec3 {
    Vec3::new(id.0 as f32 * TILE_M, 0.0, id.1 as f32 * TILE_M)
}

fn chunk_of(h: &House) -> (i32, i32) {
    ((h.module[0] as f32 * 16.0 / CHUNK_M) as i32, (h.module[1] as f32 * 16.0 / CHUNK_M) as i32)
}

/// Hace una tesela. Corre fuera del hilo principal.
fn make(territory: &Territory, id: TileId, level: Level, crowns: bool) -> Result<Made, String> {
    let mut tile = territory.tile(id)?;
    // Las rampas de los túneles se abren en el suelo.
    let holes = territory.openings(id);
    if !holes.is_empty() {
        tile.open(&holes);
    }
    let relief = territory.relief(id).ok_or_else(|| format!("la tesela {id:?} no tiene alturas"))?;
    let slope = Slope::new(&relief, 1);
    let height = |x: f32, z: f32| slope.height(x, z);
    let mut out = Made { id, level, layers: Vec::new(), chunks: Vec::new(), trees: Vec::new(), props: Vec::new(), puddles: Vec::new(), bodies: Vec::new(), houses: Vec::new(), tile: None, map: None };
    let origin = corner(id).xz();
    let ends: Vec<[i32; 2]> = ground::SIDES.into_iter().filter(|[x, z]| !territory.has((id.0 + x, id.1 + z))).collect();
    if level > Level::Far {
        out.map = Some(Arc::new(chart(&tile)));
    }
    match level {
        Level::Far => out.layers.extend(shells::massing(&tile.houses, if crowns { &tile.trees } else { &[] }, height)),
        Level::Mid => {
            // Con cuadros grandes, el borde de un muelle bajaría hasta el fondo.
            let step = if tile.quays.is_empty() { ground::COARSE_STEP } else { 1 };
            let slope = Slope::new(&relief, step);
            out.layers = ground::ground(&tile, origin, &slope, false);
            out.layers.extend(ground::edges(&slope, &ends));
            out.layers.extend(shells::houses(&tile.houses, ShellDetail::Mid).finish());
            out.layers.extend(shells::footings(&tile.houses, height).finish());
            let walls: Vec<_> = tile.walls.iter().filter(|w| w.kind != WallKind::Fence).copied().collect();
            out.layers.extend(shells::walls(&walls, height).finish());
            out.layers.extend(trees::groves(tile.trees.iter().map(|t| (*t, height(t.at[0], t.at[1])))));
        }
        Level::Near => {
            out.layers = ground::ground(&tile, origin, &slope, true);
            out.layers.extend(ground::edges(&slope, &ends));
            out.layers.extend(shells::walls(&tile.walls, height).finish());
            out.layers.extend(shells::footings(&tile.houses, height).finish());
            let mut chunks: BTreeMap<(i32, i32), Vec<usize>> = BTreeMap::new();
            for (i, h) in tile.houses.iter().enumerate() {
                chunks.entry(chunk_of(h)).or_default().push(i);
            }
            out.chunks = chunks
                .into_iter()
                .map(|(c, list)| {
                    let layers = shells::houses(list.iter().map(|i| &tile.houses[*i]), ShellDetail::Near).finish();
                    (c, list, layers)
                })
                .collect();
            out.trees = tile.trees.iter().map(|t| (*t, height(t.at[0], t.at[1]))).collect();
            out.puddles = ground::puddles(&tile, origin, &slope);
            out.props = tile
                .props
                .iter()
                .map(|p| {
                    let on_road = matches!(p.kind, Prop::Car | Prop::Container | Prop::Motorbike);
                    let y = height(p.at[0], p.at[1]) + if on_road { 0.0 } else { city_proto::territory::KERB_M };
                    (p.kind, p.variant as usize % props::variants(p.kind), Vec3::new(p.at[0], y, p.at[1]), (-p.towards[1]).atan2(p.towards[0]))
                })
                .collect();
            let shore = ground::seabed(&tile, &relief);
            let (points, faces) = if holes.is_empty() {
                out.bodies.push(city_physics::tile_ground(shore.as_ref().map_or(&relief, |s| &s.0)));
                ground::raised(&tile, &slope, shore.as_ref().map(|s| s.1.as_slice()))
            } else {
                // Con un hueco, el suelo se pisa por sus triángulos y no por la rejilla, que lo taparía.
                ground::raised(&tile, &slope, Some(&vec![true; relief.heights.len().pow(2)]))
            };
            out.bodies.extend(city_physics::sheet(points, faces).map(|c| (c, Vec3::ZERO)));
            let (points, faces) = shells::solid_footings(&tile.houses, height);
            out.bodies.extend(city_physics::sheet(points, faces).map(|c| (c, Vec3::ZERO)));
            // Fuera del mapa no hay suelo que pisar: ahí se para todo.
            out.bodies.extend(ends.iter().map(|[x, z]| {
                let (along, half) = (TILE_M + 2.0, TILE_M / 2.0);
                let size = if *x != 0 { [1.0, along] } else { [along, 1.0] };
                (Collider::cuboid(size[0], 1200.0, size[1]), Vec3::new(half + *x as f32 * (half + 0.5), 0.0, half + *z as f32 * (half + 0.5)))
            }));
            out.bodies.extend(solids(&tile, &out.props, height).map(|c| (c, Vec3::ZERO)));
            out.houses = tile
                .houses
                .iter()
                .map(|h| {
                    let (points, faces) = shells::solid(h);
                    city_physics::sheet(points, faces)
                })
                .collect();
            out.tile = Some(Arc::new(tile));
        }
    }
    Ok(out)
}

/// Tapias, troncos y mobiliario, en una sola pieza. Los coches van aparte: se pueden ir.
fn solids(tile: &Tile, placed: &[(Prop, usize, Vec3, f32)], height: impl Fn(f32, f32) -> f32) -> Option<Collider> {
    let mut parts: Vec<(Vec3, Quat, Collider)> = Vec::new();
    for (center, size, yaw) in tile.walls.iter().flat_map(|w| shells::wall_boxes(w, &height)) {
        parts.push((center, Quat::from_rotation_y(yaw), Collider::cuboid(size.x, size.y, size.z.max(0.12))));
    }
    for t in tile.trees.iter().filter(|t| t.height >= 2.5) {
        let r = trees::trunk_radius(t.kind, t.height).max(0.08);
        parts.push((Vec3::new(t.at[0], height(t.at[0], t.at[1]) + 1.5, t.at[1]), Quat::IDENTITY, Collider::cylinder(r, 3.0)));
    }
    for (kind, variant, at, yaw) in placed.iter().filter(|p| p.0 != Prop::Car) {
        if let Some((size, center)) = props::solid(*kind, *variant) {
            parts.push((*at + center, Quat::from_rotation_y(*yaw), Collider::cuboid(size.x, size.y, size.z)));
        }
    }
    (!parts.is_empty()).then(|| Collider::compound(parts))
}

type Model = Vec<(Skin, Handle<Mesh>)>;

/// Mallas que comparten todos los árboles, el mobiliario y los charcos.
#[derive(Resource)]
struct Models {
    /// Por especie y forma: la de cerca y la ligera.
    trees: HashMap<(u8, usize), [Model; 2]>,
    props: HashMap<(Prop, usize), Model>,
    puddles: Vec<Handle<Mesh>>,
    water: Handle<StandardMaterial>,
}

impl Models {
    fn new(meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>) -> Self {
        let mut keep = |layers: Vec<Layer>| -> Model { layers.into_iter().map(|l| (l.skin, meshes.add(l.mesh))).collect() };
        let mut grown = HashMap::new();
        for kind in trees::KINDS {
            for shape in 0..trees::SHAPES {
                grown.insert((kind as u8, shape), [keep(trees::tree(kind, shape, trees::Detail::Rich)), keep(trees::tree(kind, shape, trees::Detail::Light))]);
            }
        }
        let mut placed = HashMap::new();
        for kind in props::KINDS {
            for v in 0..props::variants(kind) {
                placed.insert((kind, v), keep(props::prop(kind, v)));
            }
        }
        let (puddles, water) = city_render::weather::puddle_assets(meshes, materials);
        Self { trees: grown, props: placed, puddles, water }
    }
}

/// Coche aparcado del decorado: si alguien se acerca, se cambia por uno de verdad.
#[derive(Component)]
struct ParkedProp {
    variant: usize,
    seed: usize,
    towards: Vec3,
    /// El de verdad, mientras lo es.
    real: Option<Entity>,
    /// Modelo que le tocó la primera vez.
    model: Option<String>,
}

/// Una tesela que está entrando en el juego.
struct Entering {
    made: Made,
    root: Entity,
    layers: std::vec::IntoIter<Layer>,
    chunks: std::vec::IntoIter<((i32, i32), Vec<usize>, Vec<Layer>)>,
    trees: std::vec::IntoIter<(Planted, f32)>,
    props: std::vec::IntoIter<(Prop, usize, Vec3, f32)>,
    puddles: std::vec::IntoIter<(Vec3, Vec3, f32)>,
    close: Option<Close>,
}

/// Una casa que se está convirtiendo en parcela o que ya lo es.
struct Lot {
    tile: TileId,
    house: usize,
    stage: Stage,
}

enum Stage {
    Making(Task<Result<Ready, String>>),
    /// En el catálogo: `city_stream` la carga.
    Listed,
    /// Puesta del todo: la cáscara sobra.
    Live,
    /// Se deja en cuanto vuelva a estar su cáscara.
    Leaving,
}

struct Ready {
    entry: CatalogEntry,
    sim: Box<ParcelSim>,
    base: f32,
}

#[derive(Resource)]
pub struct Outskirts {
    territory: Arc<Territory>,
    slots: HashMap<TileId, Slot>,
    entering: VecDeque<Entering>,
    /// Lo que se quita dentro de unos fotogramas.
    leaving: Vec<(Entity, u8)>,
    lots: BTreeMap<ParcelId, Lot>,
    /// Parcelas descargadas a las que aún hay que quitarles los ficheros.
    dropped: Vec<ParcelId>,
    /// Relieve lejano: por trozos, con las teselas que deja abiertas.
    far: HashMap<(i32, i32), (Option<Entity>, u16)>,
    /// Distritos a mano que ocupan el sitio de una tesela: el relieve lejano tampoco los tapa.
    by_hand: HashSet<TileId>,
    looked_from: Vec<[f32; 2]>,
}

impl Outskirts {
    /// Calles por las que se puede pasear cerca de `p`: vueltas a la manzana de las teselas de cerca, en el
    /// mundo.
    pub fn walks_near(&self, p: Vec2, reach: f32) -> Vec<Vec<Vec2>> {
        let mut out = Vec::new();
        for (id, close) in self.slots.iter().filter_map(|(id, s)| Some((id, s.shown.as_ref()?.close.as_ref()?))) {
            let o = corner(*id).xz();
            for w in &close.tile.walks {
                if w.iter().any(|q| (o + Vec2::from(*q)).distance_squared(p) < reach * reach) {
                    out.push(w.iter().map(|q| o + Vec2::from(*q)).collect());
                }
            }
        }
        out
    }

    /// Teselas y casas que aún se están haciendo o entrando.
    pub fn pending(&self) -> usize {
        self.slots.values().filter(|s| s.making.is_some() || s.entering.is_some()).count() + self.lots.values().filter(|l| matches!(l.stage, Stage::Making(_) | Stage::Listed)).count()
    }

    /// Una casa hecha parcela y puesta del todo: sus volúmenes, en el mundo, y la altura de su piso.
    pub fn live_house(&self, id: ParcelId) -> Option<(Vec<Vec<Vec2>>, f32)> {
        let lot = self.lots.get(&id).filter(|l| matches!(l.stage, Stage::Live))?;
        let h = &self.slots.get(&lot.tile)?.shown.as_ref()?.close.as_ref()?.tile.houses[lot.house];
        let o = corner(lot.tile).xz();
        Some((h.volumes.iter().map(|v| v.outline.iter().map(|p| o + Vec2::from(*p)).collect()).collect(), h.base))
    }

    /// ¿Está puesto el suelo de `p`?
    pub fn is_solid(&self, p: Vec3) -> bool {
        let id = tile_at(p.x, p.z);
        !self.territory.has(id) || self.slots.get(&id).and_then(|s| s.shown.as_ref()).is_some_and(|s| s.close.is_some())
    }
}

fn gap(id: TileId, p: Vec2) -> f32 {
    let lo = corner(id).xz();
    let d = (lo - p).max(p - (lo + Vec2::splat(TILE_M))).max(Vec2::ZERO);
    d.length()
}

pub struct TerritoryPlugin;

impl Plugin for TerritoryPlugin {
    fn build(&self, app: &mut App) {
        let Some(territory) = crate::city::current().territory.clone() else { return };
        app.insert_resource(city_physics::Outskirts(territory.clone()));
        let by_hand = crate::city::current().zones.iter().map(|z| (z.coord.x, z.coord.z)).filter(|id| !territory.has(*id)).collect();
        app.insert_resource(Outskirts { territory, slots: HashMap::new(), entering: VecDeque::new(), leaving: Vec::new(), lots: BTreeMap::new(), dropped: Vec::new(), far: HashMap::new(), by_hand, looked_from: Vec::new() });
        app.add_systems(Startup, prepare)
            .add_systems(PostStartup, (first_ground, bridges, around))
            .add_systems(Update, (choose, collect, enter, far_relief, rebuild_shells).chain())
            .init_resource::<Atlas>()
            .add_systems(Update, (houses, light_lamps, map).after(rebuild_shells))
            .add_systems(PostUpdate, (forget, landed))
            .add_systems(Last, at_the_end());
    }
}

/// En este orden: al revés, `wake_cars` tocaría coches que `sweep` acaba de quitar y el juego se cerraría.
fn at_the_end() -> bevy::ecs::schedule::ScheduleConfigs<bevy::ecs::system::ScheduleSystem> {
    (wake_cars, sweep).chain()
}

fn prepare(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>, mut lawns: ResMut<Assets<LawnMaterial>>, assets: Res<AssetServer>) {
    let pale_slabs = crate::city::current().extent.as_ref().is_some_and(|e| e.pale_slabs);
    let skins = Skins::new(&mut commands, &mut materials, &mut lawns, &assets, pale_slabs);
    commands.insert_resource(skins);
    commands.insert_resource(Models::new(&mut meshes, &mut materials));
    // Unas pocas luces de verdad para muchas farolas: van a las de más cerca.
    for (wall, (lights, lumens, range)) in LIGHTS.into_iter().enumerate() {
        for _ in 0..lights {
            let lamp = commands.spawn((Name::new("farola encendida"), LampSpot(wall), Transform::from_xyz(0.0, -500.0, 0.0), Visibility::default())).id();
            city_render::weather::hang_light(&mut commands, lamp, Vec3::ZERO, lumens, range);
        }
    }
}

/// La costa y las montañas de alrededor, si la ciudad las trae: no cambian nunca.
fn around(out: Res<Outskirts>, mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, skins: Res<Skins>) {
    let Some(horizon) = &out.territory.horizon else { return };
    for (at, layer) in ground::around(horizon, &out.territory.far) {
        let root = commands.spawn((Name::new("horizonte"), Transform::from_xyz(at.x, 0.0, at.y), Visibility::default())).id();
        dress(&mut commands, &mut meshes, &skins, root, layer, false);
    }
}

/// Los puentes están siempre: son pocos y se ven de lejos.
fn bridges(out: Res<Outskirts>, mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, skins: Res<Skins>) {
    let decks = &out.territory.decks;
    for (at, layers) in city_render::territory::decks::chunks(decks) {
        let root = commands.spawn((Name::new("puentes"), Transform::from_translation(at), Visibility::default())).id();
        for l in layers {
            dress(&mut commands, &mut meshes, &skins, root, l, true);
        }
    }
    for d in &decks.list {
        let (points, faces) = city_render::territory::decks::floor(d, decks.thickness);
        let blocks = city_physics::solid_blocks(&city_render::territory::decks::blocks(d, decks.thickness));
        for c in city_physics::sheet(points, faces).into_iter().chain(blocks) {
            commands.spawn((Name::new("ground"), RigidBody::Static, c, Transform::default()));
        }
    }
}

/// Quien aparece lejos de donde estaba (un barco, el hospital) también encuentra suelo en el acto.
fn landed(out: ResMut<Outskirts>, player: Query<&Transform, With<PlayerCharacter>>, commands: Commands, meshes: ResMut<Assets<Mesh>>, (skins, models): (Res<Skins>, Res<Models>), mut last: Local<Option<Vec2>>) {
    let Ok(p) = player.single().map(|t| t.translation.xz()) else { return };
    if last.replace(p).is_some_and(|l| l.distance(p) > JUMP_M) {
        first_ground(out, player, commands, meshes, skins, models);
    }
}

/// El suelo de donde se empieza se pone de una vez, antes del primer fotograma.
fn first_ground(mut out: ResMut<Outskirts>, player: Query<&Transform, With<PlayerCharacter>>, mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, skins: Res<Skins>, models: Res<Models>) {
    let Ok(at) = player.single() else { return };
    let p = at.translation.xz();
    let around: Vec<TileId> = (-1..=1).flat_map(|x| (-1..=1).map(move |z| (x, z))).map(|(x, z)| (tile_at(p.x, p.y).0 + x, tile_at(p.x, p.y).1 + z)).filter(|id| out.territory.has(*id) && gap(*id, p) < 30.0 && !out.slots.get(id).and_then(|s| s.shown.as_ref()).is_some_and(|s| s.level == Level::Near)).collect();
    for id in around {
        match make(&out.territory, id, Level::Near, true) {
            Ok(made) => {
                let mut e = begin(&mut commands, made);
                while !step(&mut e, &mut commands, &mut meshes, &skins, &models, &mut usize::MAX.clone()) {}
                finish(&mut out, e, &mut commands);
            }
            Err(e) => error!("{e}"),
        }
    }
}

/// Encarga las teselas que hacen falta, las más cercanas primero, y quita las que sobran.
fn choose(mut out: ResMut<Outskirts>, around: Res<Districts>) {
    let out = &mut *out;
    let busy = out.slots.values().filter(|s| s.making.is_some()).count();
    // Con la cámara quieta y todo puesto no hay nada que mirar.
    let still = || out.looked_from.len() == around.eyes.len() && out.looked_from.iter().zip(&around.eyes).all(|(a, b)| Vec2::from(*a).distance(Vec2::from(*b)) < 2.0);
    if around.eyes.is_empty() || busy >= MAKING || (busy == 0 && out.entering.is_empty() && still()) {
        return;
    }
    let far = |id: TileId| around.gap(corner(id).xz().into());
    let mut todo: Vec<(f32, TileId, Level)> = Vec::new();
    let mut gone = Vec::new();
    let reach = (loading().squares.far.off / TILE_M) as i32 + 1;
    let from: HashSet<TileId> = around.eyes.iter().map(|p| tile_at(p[0], p[1])).collect();
    let ids: HashSet<TileId> = from
        .into_iter()
        .flat_map(|(cx, cz)| (cx - reach..=cx + reach).flat_map(move |x| (cz - reach..=cz + reach).map(move |z| (x, z))))
        .filter(|id| out.territory.has(*id))
        .chain(out.slots.keys().copied())
        .collect();
    for id in ids {
        let d = far(id);
        let slot = out.slots.get(&id);
        let now = slot.and_then(|s| s.entering.or(s.making.as_ref().map(|m| m.0)).or(s.shown.as_ref().map(|s| s.level)));
        match level_at(d, now) {
            Some(l) if now != Some(l) => {
                // Mientras una se hace o entra, se espera: luego se mira otra vez.
                if slot.is_none_or(|s| s.making.is_none() && s.entering.is_none()) && !(l < Level::Near && holds_houses(&out.lots, id)) {
                    todo.push((d, id, l));
                }
            }
            None if slot.is_some_and(|s| s.making.is_none() && s.entering.is_none()) && !holds_houses(&out.lots, id) => gone.push(id),
            _ => {}
        }
    }
    for id in gone {
        if let Some(s) = out.slots.remove(&id).and_then(|s| s.shown) {
            retire(&mut out.leaving, s);
        }
    }
    if todo.is_empty() {
        out.looked_from.clone_from(&around.eyes);
        return;
    }
    todo.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (d, id, level) in todo.into_iter().take(MAKING - busy) {
        let territory = out.territory.clone();
        let task = AsyncComputeTaskPool::get().spawn(async move { make(&territory, id, level, d < loading().squares.crowns) });
        out.slots.entry(id).or_default().making = Some((level, task));
    }
}

/// ¿Hay casas de la tesela hechas parcela? Hasta que se dejen no se le puede quitar la cáscara.
fn holds_houses(lots: &BTreeMap<ParcelId, Lot>, id: TileId) -> bool {
    lots.values().any(|l| l.tile == id)
}

fn retire(leaving: &mut Vec<(Entity, u8)>, old: Shown) {
    leaving.push((old.root, OVERLAP));
    if let Some(close) = old.close {
        leaving.extend(close.bodies.into_iter().chain(close.houses.into_iter().flatten()).map(|e| (e, 1)));
    }
}

/// Recoge las teselas hechas.
fn collect(mut out: ResMut<Outskirts>, mut commands: Commands) {
    let out = &mut *out;
    let mut done = Vec::new();
    for (id, slot) in &mut out.slots {
        let Some((level, task)) = &mut slot.making else { continue };
        let Some(made) = block_on(poll_once(task)) else { continue };
        slot.entering = Some(*level);
        slot.making = None;
        match made {
            Ok(m) => done.push(m),
            Err(e) => {
                // Se queda como si estuviera: volver a leerla daría lo mismo.
                error!("tesela {id:?}: {e}");
            }
        }
    }
    // Las de cerca, antes.
    done.sort_by_key(|m| std::cmp::Reverse(m.level));
    for made in done {
        let first = made.level == Level::Near;
        let e = begin(&mut commands, made);
        if first { out.entering.push_front(e) } else { out.entering.push_back(e) }
    }
}

/// Quita lo que ya sobra. Al final del fotograma: si otro sistema aún le estuviera poniendo algo, el juego
/// se cerraría.
fn sweep(mut out: ResMut<Outskirts>, mut commands: Commands) {
    out.leaving.retain_mut(|(e, left)| {
        *left -= 1;
        if *left == 0 {
            commands.entity(*e).try_despawn();
        }
        *left > 0
    });
}

/// Lo que para y la raíz de la tesela, escondida hasta que lo tenga todo.
fn begin(commands: &mut Commands, mut made: Made) -> Entering {
    let o = corner(made.id);
    let root = commands.spawn((Name::new(format!("tesela {} {}", made.id.0, made.id.1)), Transform::from_translation(o), Visibility::Hidden)).id();
    let close = made.tile.clone().map(|tile| Close {
        chunks: HashMap::new(),
        bodies: std::mem::take(&mut made.bodies).into_iter().map(|(c, at)| commands.spawn((Name::new("ground"), RigidBody::Static, c, Transform::from_translation(o + at))).id()).collect(),
        houses: std::mem::take(&mut made.houses).into_iter().map(|c| Some(commands.spawn((Name::new("casa"), RigidBody::Static, c?, Transform::from_translation(o))).id())).collect(),
        boxes: tile
            .houses
            .iter()
            .map(|h| {
                let all = h.volumes.iter().flat_map(|v| &v.outline).map(|p| Vec2::from(*p) + o.xz());
                all.fold(Rect { min: Vec2::MAX, max: Vec2::MIN }, |r, p| Rect { min: r.min.min(p), max: r.max.max(p) })
            })
            .collect(),
        lamps: [0, 1].map(|wall| made.props.iter().filter(|p| p.0 == Prop::Lamp && usize::from(p.1 == props::WALL_LAMP) == wall).map(|p| o + p.2 + Quat::from_rotation_y(p.3) * BULB[wall]).collect()),
        tile,
    });
    let layers = std::mem::take(&mut made.layers).into_iter();
    let chunks = std::mem::take(&mut made.chunks).into_iter();
    let trees = std::mem::take(&mut made.trees).into_iter();
    let props = std::mem::take(&mut made.props).into_iter();
    let puddles = std::mem::take(&mut made.puddles).into_iter();
    Entering { root, close, layers, chunks, trees, props, puddles, made }
}

fn dress(commands: &mut Commands, meshes: &mut Assets<Mesh>, skins: &Skins, parent: Entity, layer: Layer, shadows: bool) -> usize {
    let n = layer.mesh.count_vertices();
    let mut e = commands.spawn((Mesh3d(meshes.add(layer.mesh)), Transform::default(), Visibility::default(), ChildOf(parent)));
    skins.dress(&mut e, layer.skin);
    if !shadows {
        e.insert(bevy::light::NotShadowCaster);
    }
    n
}

/// Pone un poco más de la tesela y descuenta sus vértices de `left`. Cierto si ya está entera.
fn step(e: &mut Entering, commands: &mut Commands, meshes: &mut Assets<Mesh>, skins: &Skins, models: &Models, left: &mut usize) -> bool {
    let near = e.made.level == Level::Near;
    if let Some(l) = e.layers.next() {
        *left = left.saturating_sub(dress(commands, meshes, skins, e.root, l, near));
        return false;
    }
    if let Some((at, houses, layers)) = e.chunks.next() {
        let root = commands.spawn((Name::new("fachadas"), Transform::default(), Visibility::default(), ChildOf(e.root))).id();
        for l in layers {
            *left = left.saturating_sub(dress(commands, meshes, skins, root, l, true));
        }
        if let Some(c) = &mut e.close {
            c.chunks.insert(at, Chunk { houses, root, without: BTreeSet::new(), making: None });
        }
        return false;
    }
    if let Some((t, y)) = e.trees.next() {
        plant(commands, skins, models, e.root, &t, y);
        *left = left.saturating_sub(60);
        return false;
    }
    if let Some((kind, variant, at, yaw)) = e.props.next() {
        place(commands, skins, models, e.root, (kind, variant, at, yaw), corner(e.made.id));
        *left = left.saturating_sub(60);
        return false;
    }
    if let Some((at, along, size)) = e.puddles.next() {
        let pick = ((at.x * 3.0 + at.z * 7.0).abs() as usize) % models.puddles.len();
        commands.spawn((
            Name::new("charco"),
            city_render::weather::Puddle(size),
            Mesh3d(models.puddles[pick].clone()),
            MeshMaterial3d(models.water.clone()),
            bevy::light::NotShadowCaster,
            Transform::from_translation(at).looking_to(along, Vec3::Y).with_scale(Vec3::splat(0.001)),
            Visibility::Hidden,
            ChildOf(e.root),
        ));
        *left = left.saturating_sub(40);
        return false;
    }
    true
}

fn plant(commands: &mut Commands, skins: &Skins, models: &Models, root: Entity, t: &Planted, y: f32) {
    let tf = trees::stand(t, y);
    let Some([rich, light]) = models.trees.get(&(t.kind as u8, t.seed as usize % trees::SHAPES)) else { return };
    let full = detail().trees.full;
    for (model, range) in [(rich, VisibilityRange::abrupt(0.0, full)), (light, VisibilityRange::abrupt(full, f32::MAX))] {
        for (skin, mesh) in model {
            let mut e = commands.spawn((Mesh3d(mesh.clone()), tf, Visibility::default(), range.clone(), ChildOf(root)));
            skins.dress(&mut e, *skin);
        }
    }
}

fn place(commands: &mut Commands, skins: &Skins, models: &Models, root: Entity, (kind, variant, at, yaw): (Prop, usize, Vec3, f32), origin: Vec3) {
    let Some(model) = models.props.get(&(kind, variant)) else { return };
    let turn = Quat::from_rotation_y(yaw);
    // Lo largo sigue la cuesta.
    let tf = if matches!(kind, Prop::Car | Prop::Motorbike | Prop::Container) {
        let world = at + origin;
        Transform::from_translation(at).with_rotation(crate::city::tilt(world) * turn)
    } else {
        Transform::from_translation(at).with_rotation(turn)
    };
    let street = &detail().street;
    let far = match kind {
        Prop::Lamp => street.lamps,
        Prop::Car => street.parked_cars,
        Prop::Container => street.containers,
        Prop::CrossingSign | Prop::YieldSign => street.signs,
        Prop::Motorbike => street.motorbikes,
        Prop::Bench => street.benches,
        Prop::Bin => street.bins,
        Prop::Bollard => street.bollards,
    };
    let piece = commands.spawn((Name::new(format!("{kind:?}")), tf, Visibility::default(), ChildOf(root))).id();
    for (skin, mesh) in model {
        let mut e = commands.spawn((Mesh3d(mesh.clone()), Transform::default(), Visibility::default(), VisibilityRange::abrupt(0.0, far), ChildOf(piece)));
        skins.dress(&mut e, *skin);
    }
    if kind == Prop::Car {
        let seed = (at.x * 7.0 + at.z * 13.0 + origin.x + origin.z * 3.0).abs() as usize;
        commands.entity(piece).insert(ParkedProp { variant, seed, towards: turn * Vec3::X, real: None, model: None });
        if let Some((size, center)) = props::solid(kind, variant) {
            commands.entity(piece).insert((RigidBody::Static, Collider::compound(vec![(center, Quat::IDENTITY, Collider::cuboid(size.x, size.y, size.z))])));
        }
    }
}

/// La tesela ya está entera: se enseña y se quita la que había.
fn finish(out: &mut Outskirts, e: Entering, commands: &mut Commands) {
    commands.entity(e.root).insert(Visibility::Inherited);
    let slot = out.slots.entry(e.made.id).or_default();
    slot.entering = None;
    let old = slot.shown.replace(Shown { level: e.made.level, root: e.root, close: e.close, map: e.made.map });
    if let Some(old) = old {
        retire(&mut out.leaving, old);
    }
}

/// Va metiendo en el juego lo que ya está hecho, sin pasarse de [`FRAME`] por fotograma.
fn enter(mut out: ResMut<Outskirts>, mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, skins: Res<Skins>, models: Res<Models>) {
    let out = &mut *out;
    let (start, mut left) = (Instant::now(), FRAME_VERTICES);
    while start.elapsed() < FRAME && left > 0 {
        let Some(e) = out.entering.front_mut() else { return };
        if step(e, &mut commands, &mut meshes, &skins, &models, &mut left)
            && let Some(e) = out.entering.pop_front()
        {
            finish(out, e, &mut commands);
        }
    }
}

/// Trozos del relieve lejano: se rehacen cuando una tesela suya pasa a tener suelo de verdad o lo pierde.
fn far_relief(mut out: ResMut<Outskirts>, mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, skins: Res<Skins>) {
    const N: i32 = ground::CHUNK_TILES;
    let out = &mut *out;
    let far = &out.territory.far;
    let open = |c: (i32, i32)| {
        let mut bits = 0u16;
        for k in 0..N * N {
            let id = (c.0 * N + k % N, c.1 * N + k / N);
            if out.by_hand.contains(&id) || out.slots.get(&id).and_then(|s| s.shown.as_ref()).is_some_and(|s| s.level > Level::Far) {
                bits |= 1 << k;
            }
        }
        bits
    };
    let side = N as f32 * TILE_M;
    let cell = |v: f32| (v / side).floor() as i32;
    let [_, _, end_x, end_z] = far.rect();
    let mut made = 0;
    for cz in cell(far.at[1])..=cell(end_z - 1.0) {
        for cx in cell(far.at[0])..=cell(end_x - 1.0) {
            let (c, bits) = ((cx, cz), open((cx, cz)));
            if out.far.get(&c).is_some_and(|(_, b)| *b == bits) {
                continue;
            }
            // Al arrancar se hacen todos; luego, los pocos que cambian.
            made += 1;
            if made > 24 {
                return;
            }
            let skip = |t: (i32, i32)| bits >> ((t.1 - cz * N) * N + (t.0 - cx * N)) & 1 == 1;
            let e = ground::far(far, c, skip).map(|layer| {
                let root = commands.spawn((Name::new("relieve lejano"), Transform::from_xyz(cx as f32 * side, 0.0, cz as f32 * side), Visibility::default())).id();
                dress(&mut commands, &mut meshes, &skins, root, layer, false);
                root
            });
            if let Some((Some(old), _)) = out.far.insert(c, (e, bits)) {
                out.leaving.push((old, OVERLAP));
            }
        }
    }
}

/// Rehace los trozos de fachadas a los que les sobra o les falta alguna casa.
fn rebuild_shells(mut out: ResMut<Outskirts>, mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, skins: Res<Skins>) {
    let out = &mut *out;
    let mut gone: HashMap<TileId, BTreeSet<usize>> = HashMap::new();
    for l in out.lots.values().filter(|l| matches!(l.stage, Stage::Live)) {
        gone.entry(l.tile).or_default().insert(l.house);
    }
    for (id, slot) in &mut out.slots {
        let Some(Shown { root, close: Some(close), .. }) = &mut slot.shown else { continue };
        for (at, chunk) in &mut close.chunks {
            if let Some((without, task)) = &mut chunk.making {
                let Some(layers) = block_on(poll_once(task)) else { continue };
                let new = commands.spawn((Name::new("fachadas"), Transform::default(), Visibility::default(), ChildOf(*root))).id();
                for l in layers {
                    dress(&mut commands, &mut meshes, &skins, new, l, true);
                }
                out.leaving.push((std::mem::replace(&mut chunk.root, new), OVERLAP));
                chunk.without = std::mem::take(without);
                chunk.making = None;
            }
            let want: BTreeSet<usize> = gone.get(id).map(|g| g.iter().copied().filter(|h| chunk_of(&close.tile.houses[*h]) == *at).collect()).unwrap_or_default();
            if want != chunk.without {
                let (tile, houses, without) = (close.tile.clone(), chunk.houses.clone(), want.clone());
                let task = AsyncComputeTaskPool::get().spawn(async move { shells::houses(houses.iter().filter(|h| !without.contains(*h)).map(|h| &tile.houses[*h]), ShellDetail::Near).finish() });
                chunk.making = Some((want, task));
            }
        }
    }
}

/// Hace la parcela de una casa: el mismo generador que las de `parcels/`.
fn build_house(tile: TileId, h: &House) -> Result<Ready, String> {
    let m = h.manifest(tile);
    let placement = h.placement(tile);
    let (full, g) = city_procgen::expand_manifest(&m).map_err(|e| e.to_string())?.ok_or("no es una casa importada")?;
    let sim = ParcelSim::build(&full, placement).map_err(|e| e.to_string())?;
    let folder = folder(&placement);
    for (name, bytes) in city_procgen::FILES.iter().zip(g.files) {
        FILES.insert_asset(&Path::new(&folder).join(name), bytes);
    }
    let entry = CatalogEntry { asset_dir: format!("{HOUSES}://{folder}"), folder, placement, height_m: g.height_m };
    Ok(Ready { entry, sim: Box::new(sim), base: h.base })
}

fn folder(p: &ParcelPlacement) -> String {
    city_types::parcel_folder_name(p.district, p.module)
}

/// Una casa del territorio recién construida, para rehacer lo que dice una partida guardada: en qué tesela
/// está lo dice el trozo de ciudad del que sale.
pub fn pristine(id: ParcelId, tile: TileId) -> Option<ParcelSim> {
    let t = crate::city::current().territory.as_ref()?;
    let houses = t.tile(tile).ok()?.houses;
    let house = houses.iter().find(|h| h.open && h.placement(tile).id() == id)?;
    let m = house.manifest(tile);
    let (full, _) = city_procgen::expand_manifest(&m).ok()??;
    ParcelSim::build(&full, house.placement(tile)).ok()
}

/// Convierte en parcelas las casas de alrededor y deja las que quedan lejos.
#[allow(clippy::too_many_arguments)]
fn houses(
    mut out: ResMut<Outskirts>,
    time: Res<Time>,
    cam: Query<&Transform, With<MainCamera>>,
    player: Query<&Transform, (With<PlayerCharacter>, Without<MainCamera>)>,
    ready: Query<&ParcelLayerRoot, (With<LayerReady>, Without<LayerPart>)>,
    apart: Query<&ParcelLayerRoot, Without<Batches>>,
    loaded: Res<LoadedParcels>,
    mut catalog: ResMut<ParcelCatalog>,
    mut cache: ResMut<ParcelStateCache>,
    mut unload: MessageWriter<UnloadParcel>,
    mut commands: Commands,
    mut last: Local<Option<(Vec2, f32)>>,
) {
    let out = &mut *out;
    let (Ok(cam), Ok(player)) = (cam.single(), player.single()) else { return };
    let here = player.translation.xz();
    // Velocidad suavizada de quien juega, a pie o en coche.
    let (before, mut speed) = last.unwrap_or((here, 0.0));
    let now = (here.distance(before) / time.delta_secs().max(1e-3)).min(60.0);
    speed += (now - speed) * (time.delta_secs() * 2.0).min(1.0);
    *last = Some((here, speed));
    let far = &buildings().houses;
    let reach = if speed > FAST_MS { far.fast } else { far.made.on };
    let look = cam.forward();
    let aimed: Vec<Vec3> = (1..=17).map(|k| cam.translation + look * (far.aim * k as f32 / 17.0)).collect();

    let distance = |r: &Rect| (r.min - here).max(here - r.max).max(Vec2::ZERO).length();
    let mut full: BTreeMap<ParcelId, usize> = BTreeMap::new();
    for r in &ready {
        *full.entry(r.parcel).or_default() += 1;
    }
    // Hasta que su fachada no está unida no se ve: la cáscara sigue puesta mientras tanto.
    for r in apart.iter().filter(|r| matches!(r.layer, ParcelLayer::Lod0 | ParcelLayer::Lod1)) {
        full.remove(&r.parcel);
    }
    let mut finished = Vec::new();
    for (id, lot) in &mut out.lots {
        let close = out.slots.get(&lot.tile).and_then(|s| s.shown.as_ref()?.close.as_ref());
        let d = close.map_or(f32::MAX, |c| distance(&c.boxes[lot.house]));
        let body = close.and_then(|c| c.houses[lot.house]);
        let next = match &mut lot.stage {
            Stage::Making(task) => match block_on(poll_once(task)) {
                None => None,
                Some(Ok(r)) => {
                    out.territory.set_base(*id, Some(r.base));
                    // Si ya se estuvo en ella, sigue como se dejó.
                    cache.0.entry(*id).or_insert(*r.sim);
                    catalog.0.insert(*id, r.entry);
                    Some(Stage::Listed)
                }
                Some(Err(e)) => {
                    warn!("casa {id:?} de la tesela {:?}: {e}", lot.tile);
                    finished.push((*id, false));
                    None
                }
            },
            Stage::Listed if loaded.0.contains_key(id) && full.get(id) == Some(&ParcelLayer::ALL.len()) => {
                if let Some(e) = body {
                    commands.entity(e).insert(ColliderDisabled);
                }
                Some(Stage::Live)
            }
            // Se ha ido muy deprisa: ni llegó a cargarse.
            Stage::Listed if d > far.made.off && !loaded.0.contains_key(id) => {
                catalog.0.remove(id);
                finished.push((*id, true));
                None
            }
            Stage::Live if !loaded.0.contains_key(id) => Some(Stage::Leaving),
            Stage::Live => {
                let broken = loaded.0.get(id).is_some_and(|p| !p.changes().is_empty());
                (d > if broken { far.broken } else { far.made.off } && !aimed_at(&aimed, close, lot.house)).then_some(Stage::Leaving)
            }
            Stage::Leaving => {
                let covered = close.is_none_or(|c| c.chunks.get(&chunk_of(&c.tile.houses[lot.house])).is_none_or(|k| !k.without.contains(&lot.house) && k.making.is_none()));
                if covered {
                    if let Some(e) = body {
                        commands.entity(e).remove::<ColliderDisabled>();
                    }
                    catalog.0.remove(id);
                    unload.write(UnloadParcel(*id));
                    finished.push((*id, true));
                }
                None
            }
            Stage::Listed => None,
        };
        if let Some(s) = next {
            lot.stage = s;
        }
    }
    for (id, was_loaded) in finished {
        out.lots.remove(&id);
        if was_loaded {
            out.dropped.push(id);
        }
    }

    let mut making = out.lots.values().filter(|l| matches!(l.stage, Stage::Making(_))).count();
    if making >= HOUSES_MAKING || out.lots.len() >= far.most {
        return;
    }
    let mut todo: Vec<(f32, TileId, usize)> = Vec::new();
    for (tile, slot) in &out.slots {
        let Some(close) = slot.shown.as_ref().and_then(|s| s.close.as_ref()) else { continue };
        if gap(*tile, here) > far.aim {
            continue;
        }
        for (i, h) in close.tile.houses.iter().enumerate().filter(|(_, h)| h.open && !h.ruin) {
            let d = if aimed_at(&aimed, Some(close), i) { 0.0 } else { distance(&close.boxes[i]) };
            if d < reach && !out.lots.contains_key(&h.placement(*tile).id()) {
                todo.push((d, *tile, i));
            }
        }
    }
    todo.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (_, tile, house) in todo {
        if making >= HOUSES_MAKING || out.lots.len() >= far.most {
            break;
        }
        let Some(close) = out.slots.get(&tile).and_then(|s| s.shown.as_ref()?.close.as_ref()) else { continue };
        let id = close.tile.houses[house].placement(tile).id();
        // Aún se está quitando la de antes.
        if out.dropped.contains(&id) {
            continue;
        }
        let data = close.tile.clone();
        let task = AsyncComputeTaskPool::get().spawn(async move { build_house(tile, &data.houses[house]) });
        out.lots.insert(id, Lot { tile, house, stage: Stage::Making(task) });
        making += 1;
    }
}

/// ¿Pasa por la casa la línea de mira?
fn aimed_at(line: &[Vec3], close: Option<&Close>, house: usize) -> bool {
    let Some(c) = close else { return false };
    let (r, h) = (&c.boxes[house], &c.tile.houses[house]);
    let floors = h.volumes.iter().map(|v| v.floors).max().unwrap_or(1) as f32;
    let top = h.base + 5.0 + floors * 3.2;
    line.iter().any(|p| r.contains(p.xz()) && p.y > h.base - 2.0 && p.y < top)
}

/// Suelta de la memoria las casas que ya se han quitado. Solo se recuerda la que ha cambiado.
fn forget(mut out: ResMut<Outskirts>, roots: Res<ParcelRoots>, loaded: Res<LoadedParcels>, retired: Query<&city_stream::ParcelBounds>, catalog: Res<ParcelCatalog>, mut cache: ResMut<ParcelStateCache>) {
    if out.dropped.is_empty() {
        return;
    }
    let out = &mut *out;
    let still: BTreeSet<ParcelId> = retired.iter().map(|b| b.parcel).collect();
    out.dropped.retain(|id| {
        if roots.0.contains_key(id) || loaded.0.contains_key(id) || still.contains(id) || catalog.0.contains_key(id) {
            return true;
        }
        if let Some(sim) = cache.0.get(id) {
            let name = folder(&sim.placement);
            for f in city_procgen::FILES {
                FILES.remove_asset(&Path::new(&name).join(f));
            }
            if sim.changes().is_empty() {
                cache.0.remove(id);
            }
        }
        out.territory.set_base(*id, None);
        false
    });
}

/// Coches aparcados que se pueden coger a la vez.
const CARS_MAX: usize = 14;

/// Cambia por coches que se conducen los del decorado que quedan a mano.
fn wake_cars(
    time: Res<Time>,
    mut wait: Local<f32>,
    player: Query<&Transform, With<PlayerCharacter>>,
    mut parked: Query<(Entity, &mut ParkedProp, &GlobalTransform)>,
    cars: Query<(&Transform, &crate::driving::VehicleDamage), Without<PlayerCharacter>>,
    driving: Option<Res<crate::player::Driving>>,
    looks: Option<ResMut<CarLooks>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut commands: Commands,
) {
    *wait -= time.delta_secs();
    let Ok(at) = player.single() else { return };
    if *wait > 0.0 {
        return;
    }
    *wait = 0.25;
    let (here, reach) = (at.translation, loading().cars.parked);
    let mut awake = 0;
    let mut near = Vec::new();
    for (e, mut p, tf) in &mut parked {
        let d = tf.translation().distance(here);
        match p.real {
            Some(car) => {
                let Ok((now, damage)) = cars.get(car) else {
                    // Se lo han llevado o ya no existe: su sitio queda libre.
                    commands.entity(e).despawn();
                    continue;
                };
                let used = now.translation.xz().distance(tf.translation().xz()) > 0.8 || damage.health < 0.999 || driving.as_ref().is_some_and(|d| d.0 == Some(car));
                if used {
                    commands.entity(e).despawn();
                } else if d > reach.off {
                    commands.entity(car).despawn();
                    commands.entity(e).insert(Visibility::Inherited).remove::<ColliderDisabled>();
                    p.real = None;
                } else {
                    awake += 1;
                }
            }
            None if d < reach.on => near.push((d, e)),
            None => {}
        }
    }
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    // De uno en uno: montar un coche cuesta.
    if let Some(mut looks) = looks
        && let Some((_, e)) = near.first().filter(|_| awake < CARS_MAX)
        && let Ok((_, mut p, tf)) = parked.get_mut(*e)
    {
        use city_physics::vehicle::VehicleSpec;
        let spec = [VehicleSpec::COMPACT, VehicleSpec::SEDAN, VehicleSpec::COMPACT, VehicleSpec::SUV][p.seed % 4];
        let look = CarLook { color: props::PAINT_OF[p.variant % props::PAINT_OF.len()], id: p.seed };
        let place = tf.translation();
        // Siempre el mismo, aunque se vaya y se vuelva.
        let model = p.model.take().or_else(|| looks.at_hand(spec, p.seed));
        let (car, _) = park_car(&mut commands, &mut looks, &mut materials, spec, look, model.as_deref(), place.with_y(crate::city::ground(place)), p.towards);
        (p.real, p.model) = (Some(car), model);
        commands.entity(*e).insert((Visibility::Hidden, ColliderDisabled));
    }
}

/// Rehace el dibujo del minimapa: las nueve teselas de alrededor, cuando cambian.
fn map(out: Res<Outskirts>, mut atlas: ResMut<Atlas>, player: Query<&Transform, With<PlayerCharacter>>, mut images: ResMut<Assets<Image>>, mut materials: ResMut<Assets<crate::minimap::MapMaterial>>) {
    let Ok(at) = player.single() else { return };
    // La tesela de un distrito a mano está vacía: de él se enseña su propio dibujo.
    let chart = |id| (!out.by_hand.contains(&id)).then(|| out.slots.get(&id)?.shown.as_ref()?.map.clone()).flatten();
    atlas.update(tile_at(at.translation.x, at.translation.z), chart, &mut images, &mut materials);
}

/// Cuántas luces hay para las farolas y para los faroles de pared, con sus lúmenes y su alcance (m).
const LIGHTS: [(usize, f32, f32); 2] = [(14, 1_500_000.0, 32.0), (12, 260_000.0, 15.0)];
/// Dónde va la luz de cada una, desde su pie: la del farol, algo separada de la pared.
const BULB: [Vec3; 2] = [Vec3::new(0.0, 7.4, 0.0), Vec3::new(0.85, props::WALL_LAMP_M - 0.2, 0.0)];

/// Una luz que va de farola en farola; dice de cuál de los dos tipos.
#[derive(Component)]
struct LampSpot(usize);

/// Lleva las luces a las farolas más cercanas.
fn light_lamps(time: Res<Time>, mut wait: Local<f32>, out: Res<Outskirts>, viewer: Res<ViewerPos>, mut spots: Query<(&mut Transform, &LampSpot)>) {
    *wait -= time.delta_secs();
    if *wait > 0.0 {
        return;
    }
    *wait = 0.4;
    let eye = Vec3::new(viewer.0[0] as f32, viewer.0[1] as f32, viewer.0[2] as f32);
    for (wall, (lights, ..)) in LIGHTS.into_iter().enumerate() {
        let mut near: Vec<Vec3> = out.slots.values().filter_map(|s| s.shown.as_ref()?.close.as_ref()).flat_map(|c| c.lamps[wall].iter().copied()).filter(|p| p.distance_squared(eye) < 120.0 * 120.0).collect();
        near.sort_by(|a, b| a.distance_squared(eye).total_cmp(&b.distance_squared(eye)));
        near.truncate(lights);
        // Las que ya alumbran una de ellas no se mueven, para que no parpadeen.
        let mut free = Vec::new();
        for (t, _) in spots.iter_mut().filter(|(_, spot)| spot.0 == wall) {
            match near.iter().position(|p| p.distance_squared(t.translation) < 0.01) {
                Some(i) => {
                    near.swap_remove(i);
                }
                None => free.push(t),
            }
        }
        for (i, t) in free.iter_mut().enumerate() {
            let want = near.get(i).copied().unwrap_or(Vec3::Y * -500.0);
            if t.translation != want {
                t.translation = want;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_gap_to_a_tile_is_zero_inside() {
        assert_eq!(gap((-1, 2), Vec2::new(-10.0, 600.0)), 0.0);
        assert_eq!(gap((-1, 2), Vec2::new(30.0, 600.0)), 30.0);
    }

    /// Una casa de verdad de cada barrio se construye con su puerta, sus piezas y sus ficheros.
    #[test]
    fn real_houses_become_parcels() {
        let root = crate::city::current().root.join("territorio");
        let Some(t) = Territory::open(&root).unwrap() else { return };
        let mut built = 0;
        for id in [(2, 4), (-3, 1), (40, -2), (1, 3)] {
            let Ok(tile) = t.tile(id) else { continue };
            for h in tile.houses.iter().filter(|h| h.open && !h.ruin).take(4) {
                let r = build_house(id, h).unwrap_or_else(|e| panic!("{}: {e}", h.reference));
                assert!(!r.sim.doors.is_empty(), "{}: sin puerta", h.reference);
                assert_eq!(r.entry.placement.id(), h.placement(id).id());
                let file = Path::new(&r.entry.folder).join("collision.glb");
                assert!(FILES.get_asset(&file).is_some_and(|d| d.value().starts_with(b"glTF")));
                built += 1;
            }
        }
        assert!(built >= 4, "{built}");
    }

    /// Quien se va lejos de golpe deja un coche cogido en una tesela que se quita en ese mismo fotograma.
    #[test]
    fn a_tile_leaves_with_a_car_awake() {
        let root = crate::city::current().root.join("territorio");
        let Some(territory) = Territory::open(&root).unwrap().map(Arc::new) else { return };
        let mut app = App::new();
        app.init_resource::<Time>().init_resource::<Assets<StandardMaterial>>().add_systems(Last, at_the_end());
        app.world_mut().spawn((PlayerCharacter, Transform::from_xyz(5000.0, 0.0, 0.0)));
        let car = app.world_mut().spawn((Transform::default(), crate::driving::VehicleDamage::default())).id();
        let parked = app.world_mut().spawn((ParkedProp { variant: 0, seed: 0, towards: Vec3::X, real: Some(car), model: None }, GlobalTransform::default())).id();
        app.insert_resource(Outskirts {
            territory,
            slots: HashMap::new(),
            entering: VecDeque::new(),
            leaving: vec![(parked, 1)],
            lots: BTreeMap::new(),
            dropped: Vec::new(),
            far: HashMap::new(),
            by_hand: HashSet::new(),
            looked_from: Vec::new(),
        });
        app.update();
        assert!(app.world().get_entity(parked).is_err(), "la tesela se ha ido");
        assert!(app.world().get_entity(car).is_err(), "y el coche con ella");
    }

    #[test]
    fn a_tile_is_made_at_every_level() {
        let root = crate::city::current().root.join("territorio");
        let Some(t) = Territory::open(&root).unwrap() else { return };
        for level in [Level::Far, Level::Mid, Level::Near] {
            let made = make(&t, (2, 4), level, true).unwrap();
            assert!(!made.layers.is_empty());
            assert_eq!(made.tile.is_some(), level == Level::Near);
            let n: usize = made.layers.iter().chain(made.chunks.iter().flat_map(|c| &c.2)).map(|l| l.mesh.count_vertices()).sum();
            println!("{level:?}: {n} vértices, {} trozos, {} árboles, {} cosas", made.chunks.len(), made.trees.len(), made.props.len());
            assert!(n < 3_000_000);
        }
    }
}
