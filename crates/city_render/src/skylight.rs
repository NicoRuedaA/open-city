//! Luz de cada rincón: la del cielo que de verdad llega y la del sol que rebota.
//!
//! El motor da a todo la misma luz de cielo, esté en mitad de una plaza o bajo un arco. Aquí cada
//! distrito lleva una rejilla calculada de antemano ([`crate::light_bake`]) que dice cuánta llega a
//! cada punto y de qué color. Vale para cualquier ciudad: el mapa no trae nada.
//!
//! - **Calcularla**: `OC_HORNEAR=1` abre la ciudad, espera a que esté montada, calcula sus distritos y
//!   sale. Queda en `generated/luz/` dentro de la carpeta de la ciudad.
//! - **Usarla**: se carga sola al empezar si está. Sin ella, todo se ve como siempre. `OC_LUZ=0` la apaga.
//! - **Hora y tiempo**: el cielo y el sol van en rejillas separadas y siguen a los de la escena, así que
//!   anochece y se nubla con lo demás.
//! - **Derribos**: no se recalcula; donde cae un edificio queda la luz que había.
//!
//! `irradiance.wesl` sustituye a la pieza del motor que lee las rejillas.

use crate::light_bake::{bake, pack, Grid, Light, Scene, Tri};
use crate::weather::Ambience;
use bevy::asset::io::embedded::EmbeddedAssetRegistry;
use bevy::asset::RenderAssetUsages;
use bevy::image::{ImageFilterMode, ImageSampler, ImageSamplerDescriptor};
use bevy::light::{EnvironmentMapLight, IrradianceVolume, LightProbe};
use bevy::mesh::skinning::SkinnedMesh;
use bevy::mesh::{Indices, VertexAttributeValues};
use bevy::prelude::*;
use bevy::tasks::{futures::check_ready, IoTaskPool, Task};
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::Instant;

/// Metros entre puntos. Si cambia, también `AHEAD` en `irradiance.wesl`.
pub const CELL: f32 = 2.0;
/// Lo que cada rejilla se mete en el distrito de al lado, para que no se note la costura.
const OVERLAP: f32 = 8.0;
/// Alto de una rejilla: lo justo para lo construido, hasta este tope de puntos.
const MAX_ROWS: u32 = 24;
/// Lo que cuenta para la luz de un distrito, más allá de su borde (m).
const AROUND: f32 = 70.0;
const DISTRICT: f32 = 256.0;
/// Distritos con luz a la vez: el motor admite ocho rejillas.
const AT_ONCE: usize = 4;
/// Ni en el rincón más cerrado se queda a oscuras (parte de la luz del cielo abierto).
const DARKEST: f32 = 0.05;
/// El ojo se acostumbra a la sombra y la cámara del juego no: una calle estrecha con la quinta parte del cielo
/// se ve como si tuviera un tercio. 1 sería la luz medida, sin ayuda.
const EYE: f32 = 0.65;

const MAGIC: &[u8; 8] = b"OCLUZ002";
const ENGINE_SHADER: &str = "bevy_pbr/light_probe/irradiance_volume.wesl";

pub fn plugin(app: &mut App) {
    if std::env::var("OC_LUZ").is_ok_and(|v| v == "0") && !baking() {
        return;
    }
    app.world_mut().resource_mut::<EmbeddedAssetRegistry>().insert_asset(
        PathBuf::from(ENGINE_SHADER),
        Path::new(ENGINE_SHADER),
        include_bytes!("irradiance.wesl").as_slice(),
    );
    app.add_systems(Startup, |assets: Res<AssetServer>| assets.reload(format!("embedded://{ENGINE_SHADER}")));
    if baking() {
        app.add_systems(Last, bake_city);
    } else {
        app.add_systems(Update, (place, follow).chain());
    }
}

pub fn baking() -> bool {
    std::env::var("OC_HORNEAR").is_ok_and(|v| v != "0")
}

fn file_of(root: &Path, [x, z]: [i32; 2]) -> PathBuf {
    root.join("generated/luz").join(format!("d{x}_{z}.luz"))
}

// ------------------------------------------------------------------ guardar y leer

struct Saved {
    grid: Grid,
    sky: Vec<u8>,
    sun: Vec<u8>,
}

fn write(path: &Path, grid: &Grid, sky: &[u8], sun: &[u8]) -> std::io::Result<()> {
    let mut out = MAGIC.to_vec();
    for v in grid.origin.to_array().into_iter().chain([grid.cell]) {
        out.extend(v.to_le_bytes());
    }
    for v in grid.size.to_array() {
        out.extend(v.to_le_bytes());
    }
    out.extend(sky);
    out.extend(sun);
    std::fs::create_dir_all(path.parent().expect("dentro de generated/luz"))?;
    // Entero o nada: un corte a medias no deja un fichero roto.
    let part = path.with_extension("parte");
    std::fs::write(&part, out)?;
    std::fs::rename(part, path)
}

fn read(data: &[u8]) -> Option<Saved> {
    let body = data.strip_prefix(MAGIC)?;
    let word = |i: usize| body.get(i * 4..i * 4 + 4).map(|b| <[u8; 4]>::try_from(b).expect("cuatro bytes"));
    let f = |i| word(i).map(f32::from_le_bytes);
    let u = |i| word(i).map(u32::from_le_bytes);
    let grid = Grid { origin: Vec3::new(f(0)?, f(1)?, f(2)?), cell: f(3)?, size: UVec3::new(u(4)?, u(5)?, u(6)?) };
    if grid.cell != CELL || grid.size.max_element() > 512 || grid.size.min_element() < 2 {
        return None;
    }
    let bytes = grid.len() * 6 * 4;
    let rest = &body[28..];
    (rest.len() == bytes * 2).then(|| Saved { grid, sky: rest[..bytes].to_vec(), sun: rest[bytes..].to_vec() })
}

fn texture(grid: &Grid, data: Vec<u8>) -> Image {
    let size = Extent3d { width: grid.size.x, height: grid.size.y * 2, depth_or_array_layers: grid.size.z * 3 };
    let mut image = Image::new(size, TextureDimension::D3, data, TextureFormat::Rgb9e5Ufloat, RenderAssetUsages::RENDER_WORLD);
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor { mag_filter: ImageFilterMode::Linear, min_filter: ImageFilterMode::Linear, ..default() });
    image
}

// ------------------------------------------------------------------ en el juego

#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub(crate) enum Lit {
    Sky,
    Sun,
}

/// Distritos con luz calculada y sus rejillas puestas.
#[derive(Default)]
struct Placed {
    listed: bool,
    known: Vec<([i32; 2], PathBuf)>,
    shown: HashMap<[i32; 2], ([Entity; 2], Grid)>,
    /// Ver [`keep_anchor`]. Segundos con todas las rejillas puestas y la cámara dentro de una.
    anchor: Option<Entity>,
    settled: f32,
    /// El que se está leyendo del disco: de uno en uno, y sin parar el juego.
    reading: Option<([i32; 2], Task<Option<Saved>>)>,
    wait: f32,
}

/// Cada cuánto se mira qué distritos tocan (s).
const CHECK: f32 = 0.2;

/// ¿Está el punto dentro de la rejilla?
fn holds(g: &Grid, p: Vec3) -> bool {
    let far = g.origin + g.size.as_vec3() * g.cell;
    p.cmpge(g.origin).all() && p.cmple(far).all()
}

/// El motor tiene dos versiones de cada dibujo, con y sin rejillas, y elige según haya alguna a la vista. Si
/// aparece la primera a media partida, las prepara todas otra vez y mientras tanto faltan paredes. Para que
/// no cambie nunca, delante de la cámara va una de un milímetro y sin luz desde el principio. Solo sobra
/// cuando la cámara está dentro de una de verdad, que entonces siempre se ve, y hace falta su hueco.
fn keep_anchor(settled: f32) -> bool {
    settled < 2.0
}

/// Pone la luz de los distritos más cercanos y quita la de los que quedan lejos.
fn place(mut commands: Commands, mut state: Local<Placed>, time: Res<Time>, cam: Query<(Entity, &GlobalTransform), With<EnvironmentMapLight>>, mut images: ResMut<Assets<Image>>) {
    let Ok((camera, eye)) = cam.single() else { return };
    if !state.listed {
        state.listed = true;
        let city = city_proto::city::current();
        state.known = city.zones.iter().map(|z| [z.coord.x, z.coord.z]).map(|c| (c, file_of(&city.root, c))).filter(|(_, f)| f.is_file()).collect();
        info!("luz calculada: {} de {} distritos", state.known.len(), city.zones.len());
    }
    state.wait -= time.delta_secs();
    if state.known.is_empty() || state.wait > 0.0 {
        return;
    }
    state.wait = CHECK;
    let eye = eye.translation();
    let away = |c: [i32; 2]| {
        let mid = Vec2::new(c[0] as f32 + 0.5, c[1] as f32 + 0.5) * DISTRICT;
        ((eye.xz() - mid).abs() - DISTRICT / 2.0).max(Vec2::ZERO).length()
    };
    let mut order: Vec<_> = state.known.iter().map(|(c, f)| (away(*c), *c, f.clone())).collect();
    order.sort_by(|a, b| a.0.total_cmp(&b.0));
    let inside = state.shown.values().any(|(_, g)| holds(g, eye));
    order.truncate(if inside { AT_ONCE } else { AT_ONCE - 1 });
    let gone: Vec<_> = state.shown.keys().filter(|c| !order.iter().any(|o| o.1 == **c)).copied().collect();
    for c in gone {
        for e in state.shown.remove(&c).into_iter().flat_map(|s| s.0) {
            commands.entity(e).despawn();
        }
    }
    state.settled = if inside && state.shown.len() == AT_ONCE { state.settled + CHECK } else { 0.0 };
    match (keep_anchor(state.settled), state.anchor) {
        (true, None) => {
            let grid = Grid { origin: Vec3::ZERO, cell: CELL, size: UVec3::splat(2) };
            let voxels = images.add(texture(&grid, vec![0; grid.len() * 6 * 4]));
            let at = Transform::from_xyz(0.0, 0.0, -0.5).with_scale(Vec3::splat(0.001));
            let e = commands.spawn((Name::new("luz: ancla"), ChildOf(camera), LightProbe { falloff: Vec3::splat(0.1) }, IrradianceVolume { voxels, intensity: 0.0, affects_lightmapped_meshes: false }, at)).id();
            state.anchor = Some(e);
        }
        (false, Some(e)) => {
            commands.entity(e).despawn();
            state.anchor = None;
        }
        _ => {}
    }
    if let Some((c, task)) = &mut state.reading {
        let c = *c;
        let Some(found) = check_ready(task) else { return };
        state.reading = None;
        let Some(saved) = found else {
            warn!("luz: la del distrito {c:?} no se puede leer; se calcula otra vez con OC_HORNEAR=1");
            state.known.retain(|k| k.0 != c);
            return;
        };
        let size = saved.grid.size.as_vec3() * CELL;
        let at = Transform::from_translation(saved.grid.origin - CELL / 2.0 + size / 2.0).with_scale(size);
        // En los bordes, cada una cede el paso a la vecina en el ancho en que se pisan.
        let fade = 2.0 * OVERLAP / size;
        let probe = LightProbe { falloff: Vec3::new(fade.x, CELL / size.y, fade.z) };
        let grid = saved.grid;
        let pair = [(Lit::Sky, saved.sky), (Lit::Sun, saved.sun)].map(|(kind, data)| {
            let voxels = images.add(texture(&grid, data));
            commands.spawn((Name::new("luz de un distrito"), kind, probe, IrradianceVolume { voxels, intensity: 0.0, affects_lightmapped_meshes: false }, at)).id()
        });
        state.shown.insert(c, (pair, grid));
    }
    if let Some((_, c, path)) = order.into_iter().find(|o| !state.shown.contains_key(&o.1)) {
        state.reading = Some((c, IoTaskPool::get().spawn(async move { read(&std::fs::read(path).ok()?) })));
    }
}

/// Las rejillas siguen al cielo y al sol de la escena.
fn follow(amb: Res<Ambience>, sky: Query<&EnvironmentMapLight>, sun: Query<&DirectionalLight>, mut lit: Query<(&Lit, &mut IrradianceVolume)>) {
    let sky = sky.iter().next().map_or(0.0, |s| s.intensity);
    // De noche la misma luz hace de luna, que viene de otro lado.
    let sun = if amb.night > 0.5 { 0.0 } else { sun.iter().next().map_or(0.0, |s| s.illuminance) };
    for (kind, mut volume) in &mut lit {
        let want = if *kind == Lit::Sky { sky } else { sun };
        if volume.intensity != want {
            volume.intensity = want;
        }
    }
}

// ------------------------------------------------------------------ calcular

/// Color con el que rebota la luz lo que va en una textura comprimida, por su nombre de fichero. Las
/// demás se miran por dentro.
const KNOWN: [(&str, [f32; 3]); 12] = [
    ("asfalto", [0.09, 0.09, 0.09]),
    ("losas", [0.13, 0.13, 0.14]),
    ("acera", [0.33, 0.31, 0.29]),
    ("caliza", [0.45, 0.40, 0.33]),
    ("suelo_parque", [0.10, 0.12, 0.05]),
    ("fachada", [0.75, 0.75, 0.75]),
    ("sillar", [0.70, 0.68, 0.64]),
    ("revoco", [0.70, 0.70, 0.70]),
    ("persiana", [0.60, 0.60, 0.60]),
    ("teja", [0.33, 0.16, 0.09]),
    ("pintura", [0.60, 0.60, 0.58]),
    ("agua", [0.04, 0.06, 0.07]),
];

/// Color medio de una textura, en luz.
fn mean_colour(image: &Image, path: Option<String>) -> Vec3 {
    let named = || path.as_deref().and_then(|p| KNOWN.iter().find(|k| p.contains(k.0))).map_or(Vec3::splat(0.45), |k| k.1.into());
    let (Some(data), srgb) = (&image.data, image.texture_descriptor.format.is_srgb()) else { return named() };
    if !matches!(image.texture_descriptor.format, TextureFormat::Rgba8UnormSrgb | TextureFormat::Rgba8Unorm) {
        return named();
    }
    let step = (data.len() / 4 / 4096).max(1) * 4;
    let (mut sum, mut n) = (Vec3::ZERO, 0.0);
    // Solo el tamaño completo: detrás pueden ir las versiones reducidas.
    for p in data.chunks_exact(4).step_by(step / 4).filter(|p| p[3] > 127) {
        let c = [p[0], p[1], p[2]].map(|v| v as f32 / 255.0);
        sum += if srgb { let l = Color::srgb(c[0], c[1], c[2]).to_linear(); Vec3::new(l.red, l.green, l.blue) } else { c.into() };
        n += 1.0;
    }
    if n > 0.0 { sum / n } else { named() }
}

type Shapes<'w, 's> = Query<
    'w,
    's,
    (
        Entity,
        &'static Mesh3d,
        &'static GlobalTransform,
        &'static InheritedVisibility,
        Has<crate::batch::InBatch>,
        Option<&'static MeshMaterial3d<StandardMaterial>>,
        Option<&'static MeshMaterial3d<crate::weathered::WeatheredMaterial>>,
        Option<&'static MeshMaterial3d<crate::lawn::LawnMaterial>>,
        Option<&'static MeshMaterial3d<crate::painted::PaintedMaterial>>,
    ),
    Without<SkinnedMesh>,
>;

/// Espera a que la ciudad esté montada, calcula cada distrito, lo guarda y cierra.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn bake_city(
    time: Res<Time<Real>>,
    mut calm: Local<(usize, f32)>,
    shapes: Shapes,
    parents: Query<&ChildOf>,
    moving: Query<(), Or<(With<crate::car_models::RealCar>, With<crate::car::Leaning>, With<Camera>, With<crate::fountain::Afloat>)>>,
    meshes: Res<Assets<Mesh>>,
    materials: Res<Assets<StandardMaterial>>,
    (weathered, painted): (Res<Assets<crate::weathered::WeatheredMaterial>>, Option<Res<Assets<crate::painted::PaintedMaterial>>>),
    images: Res<Assets<Image>>,
    assets: Res<AssetServer>,
    sky: Query<&EnvironmentMapLight>,
    sun: Query<(&DirectionalLight, &GlobalTransform)>,
    mut exit: MessageWriter<AppExit>,
) {
    // Montada: ocho segundos sin que aparezca nada nuevo.
    let count = shapes.iter().len();
    if count.abs_diff(calm.0) > 8 {
        *calm = (count, 0.0);
    }
    calm.1 += time.delta_secs().min(0.2);
    if calm.1 < 8.0 && time.elapsed_secs() < 90.0 || time.elapsed_secs() < 12.0 {
        return;
    }
    let (Ok(sky), Ok((lamp, sun_at))) = (sky.single(), sun.single()) else { return };
    let Some(sky_map) = images.get(&sky.diffuse_map) else { return };

    let start = Instant::now();
    let mut colours: HashMap<AssetId<Image>, Vec3> = HashMap::new();
    let mut tris: Vec<Tri> = Vec::new();
    let mut unread = 0;
    for (e, mesh, at, seen, batched, plain, aged, lawn, paint) in &shapes {
        // Lo que está escondido no cuenta, salvo las piezas que se dibujan dentro de un grupo.
        if !(seen.get() || batched) || moving.contains(e) || parents.iter_ancestors(e).any(|p| moving.contains(p)) {
            continue;
        }
        let base = match (plain, aged, lawn, paint) {
            (Some(m), ..) => materials.get(&m.0).cloned(),
            (_, Some(m), ..) => weathered.get(&m.0).map(|m| m.base.clone()),
            (_, _, Some(_), _) => Some(StandardMaterial { base_color: Color::linear_rgb(0.10, 0.12, 0.05), ..default() }),
            // Su color sale de un programa de la gráfica: aquí, uno medio.
            (.., Some(m)) => painted.as_ref().and_then(|all| all.get(&m.0)).map(|m| m.surface()).map(|(alpha_mode, double_sided)| StandardMaterial { base_color: Color::linear_rgb(0.4, 0.37, 0.33), alpha_mode, double_sided, ..default() }),
            // Cristales, agua y cielo: ni paran la luz ni la rebotan.
            _ => None,
        };
        let Some(m) = base else { continue };
        let cover = match m.alpha_mode {
            AlphaMode::Opaque => 1.0,
            AlphaMode::Mask(_) => 0.55,
            _ => continue,
        };
        if m.unlit {
            continue;
        }
        let Some(mesh) = meshes.get(&mesh.0) else { continue };
        if !mesh.asset_usage.contains(RenderAssetUsages::MAIN_WORLD) {
            unread += 1;
            continue;
        }
        let Some(VertexAttributeValues::Float32x3(pos)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION) else { continue };
        let tint = m.base_color.to_linear();
        let mut albedo = Vec3::new(tint.red, tint.green, tint.blue);
        if let Some(t) = &m.base_color_texture {
            albedo *= *colours.entry(t.id()).or_insert_with(|| images.get(t).map_or(Vec3::splat(0.45), |i| mean_colour(i, assets.get_path(t.id()).map(|p| p.to_string()))));
        }
        // En los pintados por programa, esos números no son colores.
        let tones = crate::drape::vertex_colors(mesh).filter(|_| lawn.is_none() && paint.is_none());
        let two_sided = m.double_sided || m.cull_mode.is_none() || cover < 1.0;
        let mut add = |i: [usize; 3]| {
            let tone = tones.as_ref().map_or(Vec3::ONE, |c| i.iter().map(|k| Vec3::new(c[*k][0], c[*k][1], c[*k][2])).sum::<Vec3>() / 3.0);
            // El color de una textura es el de la cámara, más vivo que el de la calle.
            let c = albedo * tone;
            let c = Vec3::splat(c.element_sum() / 3.0).lerp(c, 0.75);
            tris.push(Tri { p: i.map(|k| at.transform_point(pos[k].into())), albedo: c.clamp(Vec3::splat(0.02), Vec3::splat(0.85)), cover, double_sided: two_sided });
        };
        match mesh.indices() {
            Some(Indices::U16(ix)) => ix.chunks_exact(3).for_each(|t| add([t[0] as usize, t[1] as usize, t[2] as usize])),
            Some(Indices::U32(ix)) => ix.chunks_exact(3).for_each(|t| add([t[0] as usize, t[1] as usize, t[2] as usize])),
            None => (0..pos.len() / 3).for_each(|t| add([t * 3, t * 3 + 1, t * 3 + 2])),
        }
    }
    info!("luz: {} triángulos ({unread} mallas sin leer), {:.1} s", tris.len(), start.elapsed().as_secs_f32());

    let c = lamp.color.to_linear();
    let above = SkyMap::of(sky_map);
    let to_sun = sun_at.back().as_vec3();
    let city = city_proto::city::current();
    let threads = std::thread::available_parallelism().map_or(4, |n| (n.get() * 2 / 3).max(1));
    for zone in &city.zones {
        let at = [zone.coord.x, zone.coord.z];
        let start = Instant::now();
        let lo = Vec2::new(at[0] as f32, at[1] as f32) * DISTRICT;
        let hi = lo + DISTRICT;
        let near = |t: &Tri, more: f32| t.p.iter().any(|p| p.xz().cmpge(lo - more).all() && p.xz().cmple(hi + more).all());
        let part: Vec<Tri> = tris.iter().filter(|t| near(t, AROUND)).copied().collect();
        if part.is_empty() {
            continue;
        }
        // Del suelo más bajo a lo más alto que se construye en el distrito.
        let steps = (0..=16).flat_map(|i| (0..=16).map(move |j| lo + Vec2::new(i as f32, j as f32) * DISTRICT / 16.0));
        let ground = steps.map(|p| city.ground(p.x, p.y)).fold(f32::MAX, f32::min) - 1.0;
        let top = part.iter().filter(|t| near(t, 0.0)).flat_map(|t| t.p).map(|p| p.y).fold(ground, f32::max);
        let across = ((DISTRICT + 2.0 * OVERLAP) / CELL) as u32;
        let rows = (((top - ground) / CELL).ceil() as u32 + 2).clamp(6, MAX_ROWS);
        let corner = Vec3::new(lo.x - OVERLAP, ground, lo.y - OVERLAP);
        let grid = Grid { origin: corner + CELL / 2.0, cell: CELL, size: UVec3::new(across, rows, across) };
        let scene = Scene::new(&part);
        let light = Light { to_sun, sun_color: Vec3::new(c.red, c.green, c.blue), sky: &|d| above.toward(d) };
        let mut baked = bake(&scene, &grid, &light, threads);
        for cube in &mut baked.sky {
            for (v, side) in cube.iter_mut().zip(crate::light_bake::SIDES) {
                let open = above.toward(side.into());
                let seen = (v.element_sum() / open.element_sum().max(1e-6)).clamp(DARKEST, 1.0);
                *v = v.max(open * DARKEST) * seen.powf(EYE - 1.0);
            }
        }
        let path = file_of(&city.root, at);
        match write(&path, &grid, &pack(&grid, &baked.sky), &pack(&grid, &baked.sun)) {
            Ok(()) => info!("luz: distrito {at:?}, {} triángulos, {} puntos, {:.1} s → {}", scene.len(), grid.len(), start.elapsed().as_secs_f32(), path.display()),
            Err(e) => error!("luz: no se puede guardar {}: {e}", path.display()),
        }
    }
    exit.write(AppExit::Success);
}

/// El cielo difuso del juego (`cielo_difusa.ktx2`, seis caras en coma flotante de 16 bits).
struct SkyMap {
    side: usize,
    texels: Vec<Vec3>,
}

impl SkyMap {
    fn of(image: &Image) -> Self {
        let side = image.width() as usize;
        let data = image.data.as_deref().unwrap_or_default();
        let half = |b: &[u8]| half_to_f32(u16::from_le_bytes([b[0], b[1]]));
        let texels: Vec<Vec3> = match image.texture_descriptor.format {
            TextureFormat::Rgba16Float => data.chunks_exact(8).take(side * side * 6).map(|t| Vec3::new(half(t), half(&t[2..]), half(&t[4..]))).collect(),
            _ => Vec::new(),
        };
        if texels.len() < side * side * 6 {
            warn!("luz: el cielo no está en el formato esperado; se usa uno gris");
            return Self { side: 1, texels: vec![Vec3::splat(0.8); 6] };
        }
        Self { side, texels }
    }

    /// Mismo reparto de caras que la gráfica, con el eje z del revés como en el motor.
    fn toward(&self, d: Vec3) -> Vec3 {
        let d = Vec3::new(d.x, d.y, -d.z);
        let a = d.abs();
        let (face, u, v, m) = if a.x >= a.y && a.x >= a.z {
            if d.x > 0.0 { (0, -d.z, -d.y, a.x) } else { (1, d.z, -d.y, a.x) }
        } else if a.y >= a.z {
            if d.y > 0.0 { (2, d.x, d.z, a.y) } else { (3, d.x, -d.z, a.y) }
        } else if d.z > 0.0 {
            (4, d.x, -d.y, a.z)
        } else {
            (5, -d.x, -d.y, a.z)
        };
        let k = |t: f32| (((t / m.max(1e-6)) * 0.5 + 0.5) * self.side as f32).clamp(0.0, self.side as f32 - 1.0) as usize;
        self.texels[face * self.side * self.side + k(v) * self.side + k(u)]
    }
}

fn half_to_f32(h: u16) -> f32 {
    let (sign, e, m) = (if h >> 15 == 1 { -1.0 } else { 1.0 }, (h >> 10 & 31) as i32, (h & 1023) as f32);
    sign * match e {
        0 => m * (2.0f32).powi(-24),
        31 => f32::MAX,
        _ => (1.0 + m / 1024.0) * (2.0f32).powi(e - 15),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_saved_light_reads_back_the_same_and_a_broken_one_does_not() {
        let dir = std::env::temp_dir().join(format!("luz-{}", std::process::id()));
        let path = file_of(&dir, [-1, 0]);
        let grid = Grid { origin: Vec3::new(-263.0, -1.0, 5.0), cell: CELL, size: UVec3::new(2, 3, 2) };
        let (sky, sun) = (vec![7u8; grid.len() * 24], vec![9u8; grid.len() * 24]);
        write(&path, &grid, &sky, &sun).unwrap();
        let data = std::fs::read(&path).unwrap();
        let back = read(&data).unwrap();
        assert_eq!((back.grid, back.sky, back.sun), (grid, sky, sun));
        assert!(read(&data[..data.len() - 1]).is_none() && read(b"otra cosa").is_none());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_grid_holds_what_is_inside_it() {
        let g = Grid { origin: Vec3::new(-8.0, -1.0, -8.0), cell: CELL, size: UVec3::new(137, 24, 137) };
        assert!(holds(&g, Vec3::new(100.0, 10.0, 100.0)));
        assert!(!holds(&g, Vec3::new(100.0, 90.0, 100.0)) && !holds(&g, Vec3::new(-20.0, 10.0, 100.0)));
    }

    #[test]
    fn neighbours_add_up_to_one_across_their_border() {
        // Mismo peso que en `light_probe.wesl`: rampa lineal en el ancho en que se pisan.
        let size = DISTRICT + 2.0 * OVERLAP;
        let fade = 2.0 * OVERLAP / size;
        let weight = |x: f32, first: f32| ((1.0 - 2.0 * ((x - first + OVERLAP) / size - 0.5).abs()) / (2.0 * fade)).clamp(0.0, 1.0);
        for i in -9..=9 {
            let x = 256.0 + i as f32;
            assert!((weight(x, 0.0) + weight(x, 256.0) - 1.0).abs() < 1e-4, "{x}");
        }
        assert_eq!(weight(100.0, 0.0), 1.0);
    }

    #[test]
    fn halves_and_sky_faces_are_read_right() {
        for (h, f) in [(0x3C00u16, 1.0f32), (0x3800, 0.5), (0xC000, -2.0), (0, 0.0)] {
            assert_eq!(half_to_f32(h), f);
        }
        let map = SkyMap { side: 1, texels: (0..6).map(|i| Vec3::splat(i as f32)).collect() };
        for (d, face) in [(Vec3::X, 0.0), (Vec3::NEG_X, 1.0), (Vec3::Y, 2.0), (Vec3::NEG_Y, 3.0), (Vec3::NEG_Z, 4.0), (Vec3::Z, 5.0)] {
            assert_eq!(map.toward(d).x, face, "{d}");
        }
    }
}
