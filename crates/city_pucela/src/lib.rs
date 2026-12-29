//! Materiales de las ciudades traídas de Pucela (el juego web de donde viene El Burgo de Osma).
//!
//! Sus casas no llevan una textura por fachada: un sombreador pinta el revoco, las ventanas con su interior, las
//! persianas y las luces a partir de unos números por vértice. Esos sombreadores, traducidos, van con la ciudad
//! (`models/pucela/*.wesl`) junto a la tabla `materiales.toml`, escritos por un programa. Aquí se
//! cambia por ellos cada material de los `.glb` que se llame `pucela:…`. Sin este crate se ven con su color liso.

use bevy::asset::AssetPath;
use bevy::camera::visibility::{VisibilityRange, VisibilitySystems};
use bevy::gltf::{GltfMaterialName, GltfPlugin};
use bevy::image::{ImageAddressMode, ImageFilterMode, ImageLoaderSettings, ImageSampler, ImageSamplerDescriptor};
use bevy::light::NotShadowCaster;
use bevy::mesh::{AttributeQuantization, MeshCompressionArgs, MeshTag, MeshVertexAttribute, MeshVertexBufferLayoutRef};
use bevy::material::OpaqueRendererMethod;
use bevy::pbr::{Material, MaterialPipeline, MaterialPipelineKey};
use bevy::prelude::*;
use bevy::render::render_resource::*;
use bevy::shader::Shader;
use city_render::weather::Ambience;
use serde::Deserialize;
use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// Números de cada material.
const NUMBERS: usize = 64;
/// Materiales que se ponen al día por fotograma cuando cambia la luz.
const PER_FRAME: usize = 10;

/// Datos por vértice que no son de glTF. No significan nada por sí mismos: cada sombreador sabe qué lee en cada uno.
const CHANNELS: [(&str, VertexFormat, u64); 7] = [
    ("PF1", VertexFormat::Float32, 3),
    ("PF2", VertexFormat::Float32x2, 3),
    ("PF3", VertexFormat::Float32x3, 2),
    ("PF4", VertexFormat::Float32x4, 3),
    ("PU4", VertexFormat::Uint8x4, 6),
    ("PN4", VertexFormat::Unorm8x4, 2),
    ("PS4", VertexFormat::Snorm8x4, 2),
];

fn channels() -> &'static HashMap<String, MeshVertexAttribute> {
    static ALL: OnceLock<HashMap<String, MeshVertexAttribute>> = OnceLock::new();
    ALL.get_or_init(|| {
        let each = CHANNELS.iter().enumerate().flat_map(|(k, (kind, format, n))| (0..*n).map(move |i| (format!("{kind}_{i}"), k as u64 * 16 + i, *format)));
        each.map(|(name, id, format)| (name.clone(), MeshVertexAttribute::new(name.leak(), 0x5055_4345_4c41_0000 + id, format))).collect()
    })
}

fn attribute(name: &str) -> Option<MeshVertexAttribute> {
    Some(match name {
        "POSITION" => Mesh::ATTRIBUTE_POSITION,
        "NORMAL" => Mesh::ATTRIBUTE_NORMAL,
        "TEXCOORD_0" => Mesh::ATTRIBUTE_UV_0,
        "COLOR_0" => Mesh::ATTRIBUTE_COLOR,
        _ => *channels().get(name.strip_prefix('_')?)?,
    })
}

/// El lector de `.glb`, avisado de los datos por vértice de estas ciudades. Los colores por vértice ocupan en la gráfica
/// la mitad (16 bits por canal en vez de 32); los sombreadores los leen igual.
pub fn gltf_plugin() -> GltfPlugin {
    let mesh_compression = MeshCompressionArgs { quantize_attributes: (&[(Mesh::ATTRIBUTE_COLOR.id, AttributeQuantization::Unorm16)]).into(), ..MeshCompressionArgs::none() };
    channels().iter().fold(GltfPlugin { mesh_compression, ..default() }, |p, (name, a)| p.add_custom_vertex_attribute(name, *a))
}

#[derive(Deserialize)]
struct Table {
    #[serde(default, rename = "programa")]
    programs: Vec<ProgramRow>,
    #[serde(default, rename = "material")]
    materials: Vec<MaterialRow>,
}

#[derive(Deserialize)]
struct ProgramRow {
    #[serde(rename = "nombre")]
    name: String,
    #[serde(rename = "atributos")]
    attributes: Vec<String>,
}

#[derive(Deserialize)]
struct MaterialRow {
    #[serde(rename = "nombre")]
    name: String,
    #[serde(rename = "programa")]
    program: String,
    /// `macizo`, `recorte` o `mezcla`.
    #[serde(rename = "modo")]
    mode: String,
    #[serde(rename = "dos_caras")]
    two_sided: bool,
    #[serde(rename = "sombra")]
    shadow: bool,
    /// Cuánto se adelanta para no parpadear con lo que tiene justo debajo.
    #[serde(rename = "pega")]
    bias: f32,
    #[serde(rename = "texturas")]
    textures: Vec<String>,
    #[serde(rename = "capas")]
    layered: Vec<String>,
    /// Números que cambian con la hora y el tiempo, y su sitio.
    #[serde(rename = "cambia")]
    live: HashMap<String, usize>,
    #[serde(rename = "numeros")]
    numbers: Vec<[f32; 4]>,
}

struct Program {
    vertex: Handle<Shader>,
    fragment: Handle<Shader>,
    attributes: Vec<MeshVertexAttribute>,
}

/// `specialize` no tiene acceso al mundo: los programas de la ciudad en marcha se dejan aquí al empezar.
static PROGRAMS: OnceLock<Vec<Program>> = OnceLock::new();

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Key {
    program: u16,
    two_sided: bool,
    bias: i8,
}

impl From<&PucelaMaterial> for Key {
    fn from(m: &PucelaMaterial) -> Self {
        m.key
    }
}

#[derive(Clone, Copy, ShaderType, Debug)]
struct Numbers {
    all: [Vec4; NUMBERS],
}

/// Un solo tipo para todos: cambian el programa y qué hay en cada sitio.
#[derive(Asset, TypePath, AsBindGroup, Clone, Debug)]
#[bind_group_data(Key)]
pub struct PucelaMaterial {
    key: Key,
    mode: AlphaMode,
    #[uniform(0)]
    numbers: Numbers,
    #[texture(30)]
    #[sampler(1)]
    repeat: Handle<Image>,
    #[texture(31)]
    #[sampler(2)]
    clamp: Handle<Image>,
    #[texture(32)]
    #[sampler(3)]
    nearest: Handle<Image>,
    #[texture(4)]
    t0: Option<Handle<Image>>,
    #[texture(5)]
    t1: Option<Handle<Image>>,
    #[texture(6)]
    t2: Option<Handle<Image>>,
    #[texture(7)]
    t3: Option<Handle<Image>>,
    #[texture(8)]
    t4: Option<Handle<Image>>,
    #[texture(9)]
    t5: Option<Handle<Image>>,
    #[texture(10)]
    t6: Option<Handle<Image>>,
    #[texture(11)]
    t7: Option<Handle<Image>>,
    #[texture(12)]
    t8: Option<Handle<Image>>,
    #[texture(13)]
    t9: Option<Handle<Image>>,
    #[texture(14)]
    t10: Option<Handle<Image>>,
    #[texture(15)]
    t11: Option<Handle<Image>>,
    #[texture(16)]
    t12: Option<Handle<Image>>,
    #[texture(17)]
    t13: Option<Handle<Image>>,
    #[texture(18, dimension = "2d_array")]
    a0: Option<Handle<Image>>,
    #[texture(19, dimension = "2d_array")]
    a1: Option<Handle<Image>>,
    #[texture(20, dimension = "2d_array")]
    a2: Option<Handle<Image>>,
    #[texture(21, dimension = "2d_array")]
    a3: Option<Handle<Image>>,
    #[texture(22, dimension = "2d_array")]
    a4: Option<Handle<Image>>,
}

impl Material for PucelaMaterial {
    fn alpha_mode(&self) -> AlphaMode {
        self.mode
    }

    fn opaque_render_method(&self) -> OpaqueRendererMethod {
        OpaqueRendererMethod::Deferred
    }

    fn specialize(_: &MaterialPipeline, d: &mut RenderPipelineDescriptor, layout: &MeshVertexBufferLayoutRef, key: MaterialPipelineKey<Self>) -> Result<(), SpecializedMeshPipelineError> {
        let k = key.bind_group_data;
        let Some(p) = PROGRAMS.get().and_then(|all| all.get(k.program as usize)) else { return Ok(()) };
        d.primitive.cull_mode = if k.two_sided { None } else { Some(Face::Back) };
        // Las sombras de lo macizo solo piden la posición: vale el sombreador del motor, que además no recibe el material.
        if d.fragment.is_none() {
            return Ok(());
        }
        let at: Vec<_> = p.attributes.iter().zip(0..).map(|(a, l)| a.at_shader_location(l)).collect();
        d.vertex.buffers = vec![layout.0.get_layout(&at)?];
        d.vertex.shader = p.vertex.clone();
        if let Some(f) = &mut d.fragment {
            f.shader = p.fragment.clone();
        }
        // La profundidad va al revés (1, cerca): adelantar es sumar.
        if let (Some(depth), true) = (&mut d.depth_stencil, k.bias != 0) {
            depth.bias.constant += k.bias as i32 * 8;
            depth.bias.slope_scale += k.bias as f32 * 0.5;
        }
        Ok(())
    }
}

/// Un material de la tabla, ya listo para usar.
struct Ready {
    material: Handle<PucelaMaterial>,
    shadow: bool,
    live: HashMap<String, usize>,
}

#[derive(Resource, Default)]
struct Wardrobe {
    all: HashMap<String, Ready>,
    /// Los que cambian con la luz, y por cuál se va.
    live: Vec<String>,
    next: usize,
    seen: Option<[i32; 5]>,
}

/// Hora del juego (0 a 24); la pone `city_app`.
#[derive(Resource, Debug, Clone, Copy)]
pub struct Hour(pub f32);

/// Hacia el sol; la cambia `city_app` si la ciudad tiene `[sky]`.
#[derive(Resource, Debug, Clone, Copy, PartialEq)]
pub struct ToSun(pub Vec3);

/// Carpeta de la ciudad y hacia dónde está el sol al empezar.
pub struct CityPucelaPlugin {
    pub city: PathBuf,
    pub to_sun: Vec3,
}

#[derive(Resource)]
struct Source {
    table: Option<Table>,
    /// Carpeta de los modelos, para mirar de qué clase es cada textura.
    models: PathBuf,
}

impl Plugin for CityPucelaPlugin {
    fn build(&self, app: &mut App) {
        // Las ciudades que no vienen de Pucela no tienen tabla, y aquí no se hace nada.
        let Ok(text) = std::fs::read_to_string(self.city.join("models/pucela/materiales.toml")) else { return };
        let table = match toml::from_str::<Table>(&text) {
            Ok(t) => t,
            Err(e) => {
                error!("materiales de Pucela: {e}");
                return;
            }
        };
        app.add_plugins(MaterialPlugin::<PucelaMaterial>::default())
            .insert_resource(Hour(13.0))
            .insert_resource(Source { table: Some(table), models: self.city.join("models/pucela") })
            .insert_resource(ToSun(self.to_sun.normalize()))
            .init_resource::<Wardrobe>()
            .add_systems(PreStartup, prepare)
            .add_systems(Update, (dress, light_up, look_again))
            // Después de que `city_render` ponga las distancias que dicen los nombres: las de los árboles son otras.
            .add_systems(PostUpdate, plant.before(VisibilitySystems::CheckVisibility));
    }
}

fn sampler(address: ImageAddressMode, filter: ImageFilterMode) -> Image {
    let soft = matches!(filter, ImageFilterMode::Linear);
    Image {
        sampler: ImageSampler::Descriptor(ImageSamplerDescriptor {
            address_mode_u: address,
            address_mode_v: address,
            mag_filter: filter,
            min_filter: filter,
            mipmap_filter: filter,
            anisotropy_clamp: if soft { 8 } else { 1 },
            ..default()
        }),
        ..default()
    }
}

/// Si la textura es de color, según su propio fichero (`vkFormat`, tras los 12 bytes de la marca de KTX2). Hay que decirlo al
/// cargarla: el motor no lo mira y toma por color las normales, el ruido y las tablas de números.
fn holds_color(file: &Path) -> bool {
    let mut head = [0; 16];
    let read = std::fs::File::open(file).and_then(|mut f| f.read_exact(&mut head));
    read.is_ok() && is_srgb_format(u32::from_le_bytes([head[12], head[13], head[14], head[15]]))
}

/// Los formatos de Vulkan que acaban en `_SRGB` y que usan estas ciudades: RGBA de 8 bits y BC1 a BC7.
fn is_srgb_format(vk: u32) -> bool {
    matches!(vk, 43 | 132 | 134 | 136 | 138 | 146)
}

fn prepare(mut source: ResMut<Source>, mut wardrobe: ResMut<Wardrobe>, assets: Res<AssetServer>, mut images: ResMut<Assets<Image>>, mut materials: ResMut<Assets<PucelaMaterial>>) {
    let Some(table) = source.table.take() else { return };
    let path = |file: &str| AssetPath::from(format!("ciudad://models/pucela/{file}"));
    let index: HashMap<String, u16> = table.programs.iter().zip(0..).map(|(p, i)| (p.name.clone(), i)).collect();
    let programs = table.programs.iter().map(|p| Program {
        vertex: assets.load(path(&format!("{}_v.wesl", p.name))),
        fragment: assets.load(path(&format!("{}_f.wesl", p.name))),
        attributes: p.attributes.iter().map(|a| attribute(a).unwrap_or_else(|| panic!("materiales.toml: no hay ningún dato por vértice «{a}»"))).collect(),
    });
    let _ = PROGRAMS.set(programs.collect());
    let [repeat, clamp, nearest] = [(ImageAddressMode::Repeat, ImageFilterMode::Linear), (ImageAddressMode::ClampToEdge, ImageFilterMode::Linear), (ImageAddressMode::ClampToEdge, ImageFilterMode::Nearest)].map(|(a, f)| images.add(sampler(a, f)));
    for row in table.materials {
        let Some(&program) = index.get(&row.program) else {
            error!("materiales.toml: «{}» pide un sombreador que no está", row.name);
            continue;
        };
        let mut all = [Vec4::ZERO; NUMBERS];
        all.iter_mut().zip(&row.numbers).for_each(|(to, from)| *to = Vec4::from_array(*from));
        let pick = |list: &[String], k: usize| {
            let file = list.get(k).filter(|f| !f.is_empty())?;
            let srgb = holds_color(&source.models.join(file));
            Some(assets.load_builder().with_settings(move |s: &mut ImageLoaderSettings| s.is_srgb = srgb).load(path(file)))
        };
        let (t, a) = (|k| pick(&row.textures, k), |k| pick(&row.layered, k));
        let mode = match row.mode.as_str() {
            "mezcla" => AlphaMode::Blend,
            "recorte" => AlphaMode::Mask(0.5),
            _ => AlphaMode::Opaque,
        };
        let material = materials.add(PucelaMaterial {
            key: Key { program, two_sided: row.two_sided, bias: row.bias as i8 },
            mode,
            numbers: Numbers { all },
            repeat: repeat.clone(),
            clamp: clamp.clone(),
            nearest: nearest.clone(),
            t0: t(0), t1: t(1), t2: t(2), t3: t(3), t4: t(4), t5: t(5), t6: t(6), t7: t(7), t8: t(8), t9: t(9), t10: t(10), t11: t(11), t12: t(12), t13: t(13),
            a0: a(0), a1: a(1), a2: a(2), a3: a(3), a4: a(4),
        });
        if !row.live.is_empty() {
            wardrobe.live.push(row.name.clone());
        }
        wardrobe.all.insert(row.name, Ready { material, shadow: row.shadow && mode != AlphaMode::Blend, live: row.live });
    }
}

/// Lo que dice el nombre de un árbol: `arbol#rrggbbaa@45m` (tono, luz y hasta dónde se ve) o `…+45@130m` (entre dónde y dónde).
fn tree(name: &str) -> Option<(u32, f32, f32)> {
    let (tag, range) = name.strip_prefix("arbol#")?.split_at_checked(8)?;
    let (from, to) = range.split_once('@')?;
    let from = from.strip_prefix('+').map_or(Some(0.0), |f| f.parse().ok())?;
    Some((hex(tag)?, from, to.strip_suffix('m')?.parse().ok()?))
}

/// El color de una pieza repetida: `tono#rrggbbaa`, con lo que siga detrás.
fn tint(name: &str) -> Option<u32> {
    hex(name.strip_prefix("tono#")?.get(..8)?)
}

fn hex(tag: &str) -> Option<u32> {
    u32::from_str_radix(tag, 16).ok().map(u32::swap_bytes)
}

type Fresh<'w, 's> = Query<'w, 's, (Entity, &'static GltfMaterialName, Option<&'static ChildOf>), Added<GltfMaterialName>>;

/// A cada árbol, su tinte y las distancias entre las que se ve; a lo demás que lo pida, su color.
fn plant(mut commands: Commands, fresh: Fresh, names: Query<&Name>) {
    for (e, _, parent) in &fresh {
        let Some(name) = parent.and_then(|p| names.get(p.parent()).ok()) else { continue };
        if let Some((tag, from, to)) = tree(name) {
            commands.entity(e).insert((MeshTag::new(tag), VisibilityRange::abrupt(from, to)));
        } else if let Some(tag) = tint(name) {
            commands.entity(e).insert(MeshTag::new(tag));
        }
    }
}

fn dress(mut commands: Commands, wardrobe: Res<Wardrobe>, fresh: Fresh) {
    for (e, material, _) in &fresh {
        let Some(ready) = wardrobe.all.get(&material.0) else { continue };
        let mut e = commands.entity(e);
        e.remove::<MeshMaterial3d<StandardMaterial>>().insert(MeshMaterial3d(ready.material.clone()));
        if !ready.shadow {
            e.insert(NotShadowCaster);
        }
    }
}

/// Fotogramas tras los que se vuelve a mirar cada pieza vestida.
const LOOK_AGAIN: [u32; 2] = [20, 90];

/// Da por cambiado el material de lo recién vestido, un poco después. Cuando la pieza, su malla y su material nuevo
/// llegan a la vez, el dibujo a veces se queda sin apuntarla y ya no vuelve a mirarla: faltaban casas y suelos enteros.
fn look_again(mut waiting: Local<Vec<(u32, Entity)>>, mut all: ParamSet<(Query<Entity, Added<MeshMaterial3d<PucelaMaterial>>>, Query<&mut MeshMaterial3d<PucelaMaterial>>)>) {
    waiting.retain_mut(|(frames, e)| {
        *frames += 1;
        if LOOK_AGAIN.contains(frames)
            && let Ok(mut m) = all.p1().get_mut(*e)
        {
            m.set_changed();
        }
        *frames < LOOK_AGAIN[1]
    });
    waiting.extend(all.p0().iter().map(|e| (0, e)));
}

/// Parte de las casas con luz según la hora, como en Pucela: pocas de madrugada, casi todas a la cena.
fn homes_lit(hour: f32) -> f32 {
    const AT: [(f32, f32); 15] = [(0.0, 0.14), (1.0, 0.06), (2.5, 0.02), (5.5, 0.03), (7.2, 0.30), (8.8, 0.14), (10.0, 0.05), (16.8, 0.12), (17.8, 0.38), (19.0, 0.56), (20.5, 0.64), (22.0, 0.58), (23.0, 0.30), (24.0, 0.14), (25.0, 0.14)];
    let h = hour.rem_euclid(24.0);
    let k = AT.iter().rposition(|p| p.0 <= h).unwrap_or(0).min(AT.len() - 2);
    let ((h0, a), (h1, b)) = (AT[k], AT[k + 1]);
    a + (b - a) * (h - h0) / (h1 - h0)
}

/// Pasa la noche, la hora y la lluvia a los materiales, unos pocos por fotograma.
fn light_up(mut wardrobe: ResMut<Wardrobe>, mut materials: ResMut<Assets<PucelaMaterial>>, amb: Option<Res<Ambience>>, hour: Res<Hour>, sun: Res<ToSun>) {
    let Some(amb) = amb else { return };
    let now = [amb.night * 32.0, amb.wet * 16.0, amb.rain * 8.0, amb.clouds * 8.0, hour.0 * 4.0].map(|v| v.round() as i32);
    let w = &mut *wardrobe;
    let first = w.seen.is_none();
    if w.seen != Some(now) && w.next == 0 {
        w.seen = Some(now);
        w.next = w.live.len();
    }
    for _ in 0..if first { usize::MAX } else { PER_FRAME } {
        let Some(k) = w.next.checked_sub(1) else { return };
        w.next = k;
        let ready = &w.all[&w.live[k]];
        let Some(mut m) = materials.get_mut(&ready.material) else { continue };
        for (name, slot) in &ready.live {
            m.numbers.all[*slot] = match name.as_str() {
                "uNight" => Vec4::splat(amb.night),
                "uHora" => Vec4::splat(hour.0),
                "uWet" => Vec4::splat(amb.wet),
                "uRain" => Vec4::splat(amb.rain),
                "uCielo" => Vec4::splat(amb.clouds),
                "uCasas" => Vec4::splat(homes_lit(hour.0)),
                "uSol" => sun.0.extend(0.0),
                _ => continue,
            };
        }
        // De noche no hay sol que se cuele por los huecos.
        m.numbers.all[2].z = amb.night.max(amb.clouds);
        // Bombillas y letreros: el color y la luz de noche van en los sitios 61 y 62.
        m.numbers.all[2].w = amb.night;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tree_names_say_tint_light_and_range() {
        assert_eq!(tree("arbol#010203ff@45m"), Some((0xff03_0201, 0.0, 45.0)));
        assert_eq!(tree("arbol#010203ff+45@130m"), Some((0xff03_0201, 45.0, 130.0)));
        assert_eq!(tree("c1,2@260m"), None);
        assert_eq!((tint("tono#010203ff@45m"), tint("n@45m")), (Some(0xff03_0201), None));
    }

    #[test]
    fn homes_follow_the_day() {
        assert!(homes_lit(3.5) < 0.05 && homes_lit(21.0) > 0.55 && homes_lit(24.0) == homes_lit(0.0));
    }

    #[test]
    fn only_color_textures_are_read_as_color() {
        // R8G8B8A8_SRGB y BC7_SRGB; R8G8B8A8_UNORM, R32G32B32A32_SFLOAT y BC7_UNORM.
        assert!([43, 146].into_iter().all(is_srgb_format) && ![37, 109, 145].into_iter().any(is_srgb_format));
        assert!(!holds_color(Path::new("no-existe.ktx2")));
    }

    /// Los datos por vértice de la tabla son los que conoce el lector de `.glb`.
    #[test]
    fn channels_have_names_without_repeats() {
        let ids: std::collections::HashSet<_> = channels().values().map(|a| a.id).collect();
        assert_eq!(ids.len(), CHANNELS.iter().map(|c| c.2 as usize).sum::<usize>());
        assert!(attribute("_PU4_5").is_some() && attribute("_PU4_6").is_none() && attribute("NORMAL").is_some());
    }
}
