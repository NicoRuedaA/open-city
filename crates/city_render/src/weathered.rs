//! Materiales de los modelos de las ciudades, gastados por el tiempo.
//!
//! Los modelos traen el dibujo de la pared o del suelo, pero casi ninguno dice qué brilla y qué no, y
//! están limpios como recién pintados. Aquí se reconoce de qué es cada pieza por el nombre de su
//! material ([`Kind::of`]) y se le da lo que le falta: relieve en las juntas, brillo desigual, tono que
//! cambia de un paño a otro, churretes bajo los aleros y suciedad de las salpicaduras junto al suelo.
//!
//! El dibujo se calcula en metros del mundo (`weathered.wesl`): no usa texturas, vale para el modelo de
//! cualquier ciudad y no se repite. `OC_DESGASTE=0` lo quita para comparar.

use bevy::gltf::GltfMaterialName;
use bevy::image::ImageSampler;
use bevy::pbr::{ExtendedMaterial, MaterialExtension};
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, Extent3d, ShaderType, TextureDimension, TextureFormat};
use bevy::shader::ShaderRef;

pub type WeatheredMaterial = ExtendedMaterial<StandardMaterial, Wear>;

/// Raíz de un modelo puesto por la ciudad.
#[derive(Component)]
pub struct CityModel;

/// Lo que lleva cada material además de lo del motor. Va en las tablas compartidas (`bindless`), como los
/// del motor: con un paquete por material, Murcia perdía 3 ms por fotograma.
#[derive(Asset, AsBindGroup, TypePath, Debug, Clone)]
#[data(50, WearNumbers, binding_array(101))]
#[bindless(index_table(range(50..53), binding(100)))]
pub struct Wear {
    /// Altura del suelo de la ciudad, para saber qué queda a ras de calle.
    #[texture(51)]
    #[sampler(52)]
    pub ground: Handle<Image>,
    pub numbers: WearNumbers,
}

#[derive(ShaderType, Debug, Clone, Copy, Default)]
pub struct WearNumbers {
    /// Esquina de la rejilla del suelo (x, z) y lado de su celda (m).
    pub field: Vec4,
    /// Relieve de las juntas (m), cambio de tono, churretes y suciedad a ras de suelo.
    pub wear: Vec4,
    /// Rugosidad de lo gastado y de lo sano, 1 si es un suelo y 1 si ya trae relieve.
    pub finish: Vec4,
}

impl From<&Wear> for WearNumbers {
    fn from(w: &Wear) -> Self {
        w.numbers
    }
}

impl MaterialExtension for Wear {
    fn fragment_shader() -> ShaderRef {
        "embedded://city_render/weathered.wesl".into()
    }

    fn deferred_fragment_shader() -> ShaderRef {
        "embedded://city_render/weathered.wesl".into()
    }
}

/// De qué está hecha una pieza.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Brick,
    Tile,
    Stone,
    Plaster,
    Paving,
    Asphalt,
}

/// Trozos de nombre que delatan cada cosa. Gana el primero que aparece en la lista: «teja» antes que
/// «piedra», y el suelo de losas antes que la piedra.
const NAMES: [(Kind, &[&str]); 6] = [
    (Kind::Tile, &["teja", "tejado", "tile_roof", "roof"]),
    (Kind::Asphalt, &["asfalto", "asphalt", "calzada"]),
    (Kind::Paving, &["adoquin", "paseo", "ejidos", "acera", "pasos", "losa", "pavimento", "paving", "baldosa"]),
    (Kind::Brick, &["ladrillo", "brick"]),
    (Kind::Stone, &["piedra", "sillar", "granito", "caliza", "stone"]),
    (Kind::Plaster, &["revoco", "fachada", "enfoscado", "azotea", "cubierta", "bajos", "bloque", "ensanche", "mirador", "plaster"]),
];

impl Kind {
    /// `None` si no se sabe o no se gasta así: cristales, hierros, plantas, luces y rótulos.
    pub fn of(name: &str) -> Option<Self> {
        let name = name.to_lowercase();
        // Lo que se enciende de noche cambia su material en marcha (`weather::Bulbs`).
        if name.contains("@noche") || name.starts_with("palma_") {
            return None;
        }
        NAMES.iter().find(|(_, words)| words.iter().any(|w| name.contains(w))).map(|k| k.0)
    }

    fn wear(self, has_relief: bool) -> (Vec4, Vec4) {
        let (wear, rough) = match self {
            Self::Brick => ([0.006, 0.13, 0.45, 0.60], [0.97, 0.80]),
            Self::Tile => ([0.010, 0.22, 0.0, 0.0], [0.95, 0.68]),
            Self::Stone => ([0.006, 0.12, 0.60, 0.65], [0.95, 0.70]),
            Self::Plaster => ([0.002, 0.08, 0.50, 0.70], [0.98, 0.82]),
            Self::Paving => ([0.004, 0.16, 0.0, 0.0], [0.97, 0.78]),
            Self::Asphalt => ([0.003, 0.14, 0.0, 0.0], [0.98, 0.86]),
        };
        let floor = f32::from(matches!(self, Self::Paving | Self::Asphalt));
        (Vec4::from_array(wear), Vec4::new(rough[0], rough[1], floor, f32::from(has_relief)))
    }
}

/// Alturas del suelo de la ciudad en una imagen: un valor por esquina de celda. Una ciudad llana cabe en
/// un punto.
fn ground_map(city: &city_proto::city::City) -> (Image, Vec4) {
    const STEP: f32 = 4.0;
    let flat = || (vec![0.0f32], UVec2::ONE, Vec4::new(0.0, 0.0, STEP, 0.0));
    let (heights, size, field) = if city.relief.is_none() || city.zones.is_empty() {
        flat()
    } else {
        let corners = city.zones.iter().map(|z| Vec2::new(z.coord.x as f32, z.coord.z as f32) * 256.0);
        let (lo, hi) = corners.fold((Vec2::MAX, Vec2::MIN), |(a, b), c| (a.min(c), b.max(c + 256.0)));
        let size = ((hi - lo) / STEP).as_uvec2() + 1;
        // Una ciudad enorme no necesita el detalle: sin él, solo falta la suciedad a ras de suelo.
        if size.max_element() > 2048 {
            flat()
        } else {
            let at = |i: u32| lo + Vec2::new((i % size.x) as f32, (i / size.x) as f32) * STEP;
            ((0..size.x * size.y).map(|i| city.ground(at(i).x, at(i).y)).collect(), size, Vec4::new(lo.x, lo.y, STEP, 0.0))
        }
    };
    let bytes = heights.iter().flat_map(|h| f32_to_half(*h).to_le_bytes()).collect();
    let mut image = Image::new(
        Extent3d { width: size.x, height: size.y, depth_or_array_layers: 1 },
        TextureDimension::D2,
        bytes,
        TextureFormat::R16Float,
        bevy::asset::RenderAssetUsages::RENDER_WORLD,
    );
    image.sampler = ImageSampler::nearest();
    (image, field)
}

/// A 16 bits, que es lo que cabe en las tablas compartidas. Precisión: 6 cm a 100 m de altura.
fn f32_to_half(v: f32) -> u16 {
    let (sign, a) = (if v < 0.0 { 0x8000 } else { 0 }, v.abs().min(65504.0));
    if a < 6.104e-5 {
        return sign;
    }
    let bits = a.to_bits() + 0x1000; // redondeo
    sign | ((((bits >> 23) - 112) << 10) | (bits >> 13 & 0x3FF)) as u16
}

/// Mallas de los modelos de la ciudad recién montadas, menos las que ya van pintadas ([`crate::painted`]).
/// `made` no retiene los materiales: al quitar un distrito se van con él, y sus texturas también.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub fn dress(
    mut commands: Commands,
    mut made: Local<HashMap<AssetId<StandardMaterial>, Option<AssetId<WeatheredMaterial>>>>,
    mut ground: Local<Option<(Handle<Image>, Vec4)>>,
    materials: Res<Assets<StandardMaterial>>,
    mut aged: ResMut<Assets<WeatheredMaterial>>,
    mut images: ResMut<Assets<Image>>,
    new: Query<(Entity, &GltfMaterialName, &MeshMaterial3d<StandardMaterial>), (Added<GltfMaterialName>, Without<MeshMaterial3d<crate::painted::PaintedMaterial>>)>,
    parents: Query<&ChildOf>,
    models: Query<(), With<CityModel>>,
) {
    for (e, name, mat) in &new {
        if models.is_empty() || !parents.iter_ancestors(e).any(|p| models.contains(p)) {
            continue;
        }
        let known = match made.get(&mat.0.id()) {
            Some(None) => continue,
            Some(Some(id)) => aged.get_strong_handle(*id),
            None => None,
        };
        let dressed = known.or_else(|| {
            let base = materials.get(&mat.0)?;
            if !matches!(base.alpha_mode, AlphaMode::Opaque) || base.unlit || base.metallic > 0.5 && base.metallic_roughness_texture.is_none() {
                return None;
            }
            let kind = Kind::of(&name.0)?;
            let (map, field) = ground
                .get_or_insert_with(|| {
                    let (image, field) = ground_map(city_proto::city::current());
                    (images.add(image), field)
                })
                .clone();
            let (wear, finish) = kind.wear(base.normal_map_texture.is_some());
            Some(aged.add(WeatheredMaterial { base: base.clone(), extension: Wear { ground: map, numbers: WearNumbers { field, wear, finish } } }))
        });
        made.insert(mat.0.id(), dressed.as_ref().map(Handle::id));
        if let Some(m) = dressed {
            commands.entity(e).remove::<MeshMaterial3d<StandardMaterial>>().insert(MeshMaterial3d(m));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pieces_are_told_by_the_name_of_their_material() {
        for (name, kind) in [
            ("ladrillo-puerta", Kind::Brick),
            ("teja_lejos", Kind::Tile),
            ("sillar_suave_2", Kind::Stone),
            ("fachada_8", Kind::Plaster),
            ("Asfalto", Kind::Asphalt),
            ("paseo", Kind::Paving),
        ] {
            assert_eq!(Kind::of(name), Some(kind), "{name}");
        }
        for name in ["cristal", "luces_8@noche", "hierro", "palma_piedra", "hoja", "flores70_0", "lisa"] {
            assert_eq!(Kind::of(name), None, "{name}");
        }
    }

    #[test]
    fn ground_heights_fit_in_sixteen_bits() {
        for (v, h) in [(0.0, 0), (1.0, 0x3C00), (-2.0, 0xC000), (0.5, 0x3800), (100.0, 0x5640), (1.9999999, 0x4000)] {
            assert_eq!(f32_to_half(v), h, "{v}");
        }
    }

    #[test]
    fn only_city_models_are_worn_and_equal_pieces_share_a_material() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default(), bevy::image::ImagePlugin::default()))
            .init_asset::<StandardMaterial>()
            .init_asset::<WeatheredMaterial>()
            .add_systems(Update, dress);
        let mut mats = app.world_mut().resource_mut::<Assets<StandardMaterial>>();
        let (wall, leaf) = (mats.add(StandardMaterial::default()), mats.add(StandardMaterial { alpha_mode: AlphaMode::Mask(0.5), ..default() }));
        let model = app.world_mut().spawn(CityModel).id();
        let mut put = |m: &Handle<StandardMaterial>, under: Option<Entity>| {
            let e = app.world_mut().spawn((GltfMaterialName("revoco".into()), MeshMaterial3d(m.clone()))).id();
            if let Some(p) = under {
                app.world_mut().entity_mut(e).insert(ChildOf(p));
            }
            e
        };
        let [a, b, masked, loose] = [put(&wall, Some(model)), put(&wall, Some(model)), put(&leaf, Some(model)), put(&wall, None)];
        app.update();
        let worn = |e: Entity| app.world().get::<MeshMaterial3d<WeatheredMaterial>>(e).map(|m| m.0.id());
        assert!(worn(a).is_some() && worn(a) == worn(b));
        assert!(worn(masked).is_none() && worn(loose).is_none());
        assert!(app.world().get::<MeshMaterial3d<StandardMaterial>>(a).is_none());
        // Al quitarlas no queda nada retenido.
        for e in [a, b] {
            app.world_mut().despawn(e);
        }
        (0..3).for_each(|_| app.update());
        assert_eq!(app.world().resource::<Assets<WeatheredMaterial>>().len(), 0);
    }
}
