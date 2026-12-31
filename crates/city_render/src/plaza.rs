//! Lo que hay colocado en una ciudad, sacado de sus ficheros (`ciudades/<id>/scenery/`): suelos,
//! edificios sin interior, monumento, mobiliario, árboles y modelos propios; y, en los distritos
//! con calles a mano, la calzada y las aceras ([`streets`]). Nació como la Plaça d'Espanya de
//! Palma: de ahí el nombre del módulo y muchas de las piezas. Qué piezas hay y cómo se usan:
//! docs/CIUDADES.md.
//!
//! Los modelos con textura propia (marquesinas de setas, bancos, farolas, reloj-barómetro y
//! estatuas) son de Meshy (`assets/meshy/`, CREDITS.md); el resto del mobiliario es procedural
//! CC0. La vegetación es CC0: ficus escaneados de Poly Haven, palmera de Mint y setos
//! procedurales (`assets/vegetation/`). Setos, bolas, flores, alcorques y plátanos: módulo
//! `garden`. Las UV de cajas y prismas van en metros (1 repetición = 4 m) para que la textura no
//! se estire según el tamaño de la pieza.

use bevy::asset::RenderAssetUsages;
use bevy::image::{ImageAddressMode, ImageFilterMode, ImageLoaderSettings, ImageSampler, ImageSamplerDescriptor};
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;

use crate::breakable::{Breakable, PropBox, PropKind};

use crate::facade_materials::{own_texture, polyhaven_texture};

mod awnings;
mod bridge;
mod districts;
mod facades;
mod furniture;
mod garden;
mod halls;
mod monument;
mod park;
mod skyline;
mod streets;
mod underpass;

use city_proto::city::{self, City, Finish, Grime, Piece, Point, Rect, SplitFront, StreetMap};
use city_proto::{FacadeStyle, FacadeTone};
use city_sim::layout::Layout;
use city_sim::traffic::LaneGraph;
pub use city_sim::layout::POND_HALF;
pub use districts::{Kit, Work};
pub(crate) use districts::show_stand_ins;
use facades::{box_front, hollow, ROOM_M, FacadeKit, Front, Look, Side};
use furniture::{bollard, kiosk, kit_mast_lamp, litter_bin, shelter_signs, terrace, FurnitureMaterials};
use garden::{hedge_line, monument_garden, plane_tree, planter, topiary, tree_pit, GardenMaterials, Species};

#[derive(Component)]
pub struct PlazaPiece;

/// Objeto en construcción: las piezas y cajas que se creen mientras está
/// abierto cuelgan de su raíz.
struct Group {
    root: Entity,
    base: Vec3,
    boxes: Vec<PropBox>,
}

/// Color de los muros de piedra de los pabellones y la estación al romperse.
pub const MASONRY: [f32; 3] = [0.62, 0.56, 0.47];

struct Palette {
    stone: Handle<StandardMaterial>,
    iron: Handle<StandardMaterial>,
    wood: Handle<StandardMaterial>,
    soil: Handle<StandardMaterial>,
    white: Handle<StandardMaterial>,
    ceramic: Handle<StandardMaterial>,
    glass_dark: Handle<StandardMaterial>,
    // Materiales héroe texturizados (assets/materials/hero/, CC0 propio).
    mares: Handle<StandardMaterial>,
    piedra: Handle<StandardMaterial>,
    crema_tex: Handle<StandardMaterial>,
    celosia_i: Handle<StandardMaterial>,
    muro_cortina: Handle<StandardMaterial>,
    marco_torre: Handle<StandardMaterial>,
    teja_tex: Handle<StandardMaterial>,
    /// Tablas bajo los tejados.
    tablas: Handle<StandardMaterial>,
    asfalto: Handle<StandardMaterial>,
    /// Parches: asfalto más nuevo (oscuro) y más gastado (claro).
    asfalto_parche: [Handle<StandardMaterial>; 2],
    baldosa: Handle<StandardMaterial>,
    /// Hiladas oscuras que dividen las explanadas.
    baldosa_oscura: Handle<StandardMaterial>,
    bordillo: Handle<StandardMaterial>,
    tactil: Handle<StandardMaterial>,
    /// Marcas viales: blanca y amarilla.
    pintura: [Handle<StandardMaterial>; 2],
    pintura_bus: Handle<StandardMaterial>,
    tapa: Handle<StandardMaterial>,
    acera: Handle<StandardMaterial>,
    seto_tex: Handle<StandardMaterial>,
    furniture: FurnitureMaterials,
    garden: GardenMaterials,
    /// Caliza del monumento en tres tonos (Poly Haven, CC0).
    caliza: [Handle<StandardMaterial>; 3],
    /// Losas grandes de pizarra alrededor del monumento.
    losas: Handle<StandardMaterial>,
    agua_tex: Handle<StandardMaterial>,
    glass_shop: Handle<StandardMaterial>,
    /// Luna con una tienda dibujada detrás (`crate::glass`).
    glass_deep: Handle<StandardMaterial>,
    /// Luna de verdad transparente: detrás hay un interior.
    glass_clear: Handle<StandardMaterial>,
    // 4ª iteración contra referencias: cubiertas variadas, toldos,
    // terrazas, parque infantil y arbolado de calle.
    teja_oscura: Handle<StandardMaterial>,
    teja_clara: Handle<StandardMaterial>,
    cubierta_gris: Handle<StandardMaterial>,
    cubierta_marron: Handle<StandardMaterial>,
    crema_oscura: Handle<StandardMaterial>,
    lona: Handle<StandardMaterial>,
    playground_rubber: Handle<StandardMaterial>,
    playground_teal: Handle<StandardMaterial>,
    playground_rust: Handle<StandardMaterial>,
    // Kit modular (5ª iteración): buganvilla magenta y flor roja sobre la
    // misma hoja fina del seto, macetero negro, banda morada de parada,
    // y franja roja de la explanada.
    macetero: Handle<StandardMaterial>,
    franja_roja: Handle<StandardMaterial>,
}

fn mat(
    materials: &mut Assets<StandardMaterial>,
    r: f32,
    g: f32,
    b: f32,
    rough: f32,
) -> Handle<StandardMaterial> {
    materials.add(StandardMaterial {
        base_color: Color::srgb(r, g, b),
        perceptual_roughness: rough,
        cull_mode: None,
        ..default()
    })
}

/// Material PBR con mapas propios: albedo sRGB, normal y roughness lineales,
/// repetición (wrap) y filtrado lineal con mipmaps. `uv_scale` ajusta el
/// ritmo (p. ej. lamas de persiana más finas que el tile de 4 m). El canal B
/// del mapa de roughness no crea metal porque `metallic` queda a 0.
fn tex_mat(
    materials: &mut Assets<StandardMaterial>,
    assets: &AssetServer,
    name: &str,
    uv_scale: Vec2,
    tint: Color,
) -> Handle<StandardMaterial> {
    let load = |suffix: &str, srgb: bool| {
        assets
            .load_builder()
            .with_settings(move |s: &mut ImageLoaderSettings| {
                s.is_srgb = srgb;
                s.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
                    address_mode_u: ImageAddressMode::Repeat,
                    address_mode_v: ImageAddressMode::Repeat,
                    mag_filter: ImageFilterMode::Linear,
                    min_filter: ImageFilterMode::Linear,
                    mipmap_filter: ImageFilterMode::Linear,
                    anisotropy_clamp: 8,
                    ..default()
                });
            })
            .load(format!("materials/hero/{name}_{suffix}.png"))
    };
    materials.add(StandardMaterial {
        base_color: tint,
        base_color_texture: Some(load("albedo", true)),
        normal_map_texture: Some(load("normal", false)),
        metallic_roughness_texture: Some(load("rough", false)),
        perceptual_roughness: 1.0,
        metallic: 0.0,
        uv_transform: bevy::math::Affine2::from_scale(uv_scale),
        cull_mode: None,
        ..default()
    })
}

/// Material con color, relieve y rugosidad de Poly Haven. El relieve solo se
/// ve en mallas con tangentes.
pub(crate) fn ktx_mat(materials: &mut Assets<StandardMaterial>, assets: &AssetServer, name: &str, uv_scale: f32, tint: Color) -> Handle<StandardMaterial> {
    let arm = polyhaven_texture(assets, &format!("{name}_arm"), false);
    materials.add(StandardMaterial {
        base_color: tint,
        base_color_texture: Some(polyhaven_texture(assets, &format!("{name}_albedo"), true)),
        normal_map_texture: Some(polyhaven_texture(assets, &format!("{name}_nor"), false)),
        metallic_roughness_texture: Some(arm.clone()),
        occlusion_texture: Some(arm),
        perceptual_roughness: 1.0,
        metallic: 0.0,
        uv_transform: bevy::math::Affine2::from_scale(Vec2::splat(uv_scale)),
        ..default()
    })
}

/// Material propio de `tools/materials/generate_realista.py`, que cubre
/// `tile` metros. Las UV de las cajas dan una vuelta cada 4 m.
fn own_mat(materials: &mut Assets<StandardMaterial>, assets: &AssetServer, name: &str, tile: f32, tint: Color) -> Handle<StandardMaterial> {
    let arm = own_texture(assets, &format!("{name}_arm"), false);
    materials.add(StandardMaterial {
        base_color: tint,
        base_color_texture: Some(own_texture(assets, &format!("{name}_albedo"), true)),
        normal_map_texture: Some(own_texture(assets, &format!("{name}_nor"), false)),
        metallic_roughness_texture: Some(arm.clone()),
        occlusion_texture: Some(arm),
        perceptual_roughness: 1.0,
        metallic: 0.0,
        uv_transform: bevy::math::Affine2::from_scale(Vec2::splat(4.0 / tile)),
        cull_mode: None,
        ..default()
    })
}

/// Pintura de calle: la transparencia de la textura es el desgaste.
/// Dibujo de un rótulo: uno del juego, por su nombre, o uno de la ciudad (`signs/mi_rotulo.png`).
/// Si la ciudad trae uno con el nombre de uno del juego, vale el suyo.
pub(crate) fn sign_texture(assets: &AssetServer, name: &str) -> Handle<Image> {
    let signs = city::current().root.join("signs");
    let own = ["", ".ktx2", ".png"].map(|end| format!("{name}{end}")).into_iter().find(|f| f.contains('.') && signs.join(f).is_file());
    match own {
        Some(file) => crate::facade_materials::repeated_texture(assets, format!("{CITY_SOURCE}://signs/{file}"), true),
        None => polyhaven_texture(assets, name, true),
    }
}

/// Rótulo: la textura trae fondo y letras.
fn sign_mat(materials: &mut Assets<StandardMaterial>, assets: &AssetServer, name: &str) -> Handle<StandardMaterial> {
    materials.add(StandardMaterial { base_color_texture: Some(sign_texture(assets, name)), perceptual_roughness: 0.6, ..default() })
}

fn paint_mat(materials: &mut Assets<StandardMaterial>, assets: &AssetServer, name: &str, tint: Color) -> Handle<StandardMaterial> {
    materials.add(StandardMaterial {
        base_color: tint,
        base_color_texture: Some(polyhaven_texture(assets, &format!("{name}_albedo"), true)),
        alpha_mode: AlphaMode::Mask(0.5),
        perceptual_roughness: 0.75,
        ..default()
    })
}

/// De dónde se cargan los ficheros de la ciudad en marcha: `ciudad://models/kiosko.glb`.
pub const CITY_SOURCE: &str = "ciudad";

struct Builder<'a, 'w, 's> {
    /// Plantas de las rampas de los pasos inferiores: ahí no se tiende nada.
    openings: Vec<[Point; 4]>,
    city: &'a City,
    /// Altura a la que se apoya la pieza que se está montando, si va toda de una vez sobre un
    /// suelo llano (un edificio, un quiosco). Si no, cada objeto se apoya en el suelo de su sitio
    /// y lo que va suelto se tiende sobre la cuesta.
    rigid: Option<f32>,
    /// Planta del distrito que se está montando.
    layout: &'a Layout,
    commands: &'a mut Commands<'w, 's>,
    meshes: &'a mut Assets<Mesh>,
    materials: &'a mut Assets<StandardMaterial>,
    assets: &'a AssetServer,
    pal: Palette,
    facades: FacadeKit,
    raised: Vec<(Vec3, Vec3, Quat)>,
    /// Pies de los árboles: debajo se acumulan hojas.
    trees: Vec<(f32, f32)>,
    group: Option<Group>,
    /// Mallas compartidas del kit modular: cada pieza repetible se crea
    /// una vez y se instancia (misma malla + material = instanciado
    /// automático de Bevy), como las piezas de un kit de maqueta.
    kit_meshes: std::collections::HashMap<&'static str, Handle<Mesh>>,
    shared_meshes: std::collections::HashMap<String, Handle<Mesh>>,
    signs: std::collections::HashMap<String, Handle<StandardMaterial>>,
    grime: Option<Handle<StandardMaterial>>,
    /// Lo que falta por tender sobre la cuesta: con un distrito montándose en plena partida se hace
    /// aparte, que es lo que más tarda ([`districts`]). Si no, en el momento.
    later: Option<Vec<Draped>>,
    /// Mallas pedidas con [`Builder::brew`] mientras se monta un distrito en plena partida.
    brewing: Vec<(Handle<Mesh>, Brew)>,
}

/// Lo que calcula una malla pesada, sin tocar el mundo.
type Brew = Box<dyn FnOnce(&City) -> Mesh + Send>;

fn with_tangents(mesh: Mesh) -> Mesh {
    mesh.with_generated_tangents().expect("malla con normales y UV")
}

/// Con su caja ya calculada: si no, la saca el juego al ponerla, en el hilo principal.
fn boxed(mut mesh: Mesh) -> Mesh {
    if let Some(bevy::mesh::VertexAttributeValues::Float32x3(all)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION)
        && let Some(first) = all.first()
    {
        let (lo, hi) = all.iter().fold((Vec3::from(*first), Vec3::from(*first)), |(lo, hi), p| (lo.min(Vec3::from(*p)), hi.max(Vec3::from(*p))));
        mesh.final_aabb = Some(bevy::shape::Aabb3d { min: lo.into(), max: hi.into() });
    }
    mesh
}

/// Malla por acabar en otro hilo, con su material y su sitio, y si hay que ponerle tangentes.
type Draped = (Mesh, Handle<StandardMaterial>, Transform, bool);

impl Builder<'_, '_, '_> {
    /// Malla que tarda en hacerse: hojas, césped. Con un distrito montándose en plena partida se calcula
    /// en otro hilo y lo que la lleva se ve cuando llega; si no, en el momento.
    fn brew(&mut self, make: impl FnOnce(&City) -> Mesh + Send + 'static) -> Handle<Mesh> {
        if self.later.is_none() {
            let mesh = make(self.city);
            // Un cuadro de césped puede salir sin briznas.
            return if mesh.count_vertices() > 0 { self.meshes.add(mesh) } else { self.meshes.reserve_handle() };
        }
        let h = self.meshes.reserve_handle();
        self.brewing.push((h.clone(), Box::new(make)));
        h
    }

    /// Pone una malla de [`Builder::brew`] tal cual, sin tenderla sobre la cuesta: para lo que cuelga de un
    /// objeto o se apoya de una vez.
    fn brewed(&mut self, mesh: Handle<Mesh>, material: &Handle<StandardMaterial>, tf: Transform) {
        let e = self.commands.spawn((PlazaPiece, Mesh3d(mesh), MeshMaterial3d(material.clone()), tf)).id();
        self.adopt(e, tf);
    }

    fn sign(&mut self, name: &str) -> Handle<StandardMaterial> {
        self.signs.entry(name.to_string()).or_insert_with(|| sign_mat(self.materials, self.assets, name)).clone()
    }

    /// Construye un objeto rompible con origen en `base`: todo lo que cree
    /// `f` cuelga de una raíz con [`Breakable`].
    fn prop(&mut self, kind: PropKind, base: Vec3, height_m: f32, f: impl FnOnce(&mut Self)) -> Entity {
        let lift = self.lift(base);
        let root = self
            .commands
            .spawn((Name::new(format!("{kind:?}")), Transform::from_translation(base + Vec3::Y * lift), Visibility::default()))
            .id();
        let outer = self.group.replace(Group { root, base, boxes: Vec::new() });
        f(self);
        let g = std::mem::replace(&mut self.group, outer).expect("grupo abierto");
        self.commands.entity(root).insert(Breakable::new(kind, height_m, g.boxes));
        root
    }

    /// Lo que hay que subir algo que está en `at` para que se apoye en el suelo.
    fn lift(&self, at: Vec3) -> f32 {
        self.rigid.unwrap_or_else(|| {
            self.city.soil(at.x, at.z) + if self.city.in_territory(at.x, at.z) { city_proto::territory::KERB_M } else { 0.0 }
        })
    }

    /// Altura desde la que se cuenta la `y` de una luz o de una bandera.
    fn level(&self, x: f32, z: f32) -> f32 {
        self.rigid.unwrap_or_else(|| self.city.ground(x, z))
    }

    /// Monta `f` de una pieza, a la altura del suelo en `at`.
    fn rigidly(&mut self, at: Point, f: impl FnOnce(&mut Self)) {
        let kerb = if self.city.in_territory(at[0], at[1]) { city_proto::territory::KERB_M } else { 0.0 };
        self.at_height(self.city.ground(at[0], at[1]) + kerb, f);
    }

    /// Monta `f` con el suelo a la altura `y`, haya lo que haya debajo.
    fn at_height(&mut self, y: f32, f: impl FnOnce(&mut Self)) {
        let before = self.rigid.replace(y);
        f(self);
        self.rigid = before;
    }

    /// Cuelga `e` del objeto abierto o, si no lo hay, lo sube al suelo de su sitio.
    fn adopt(&mut self, e: Entity, mut tf: Transform) {
        if let Some(g) = &self.group {
            tf.translation -= g.base;
            self.commands.entity(e).insert((tf, ChildOf(g.root)));
        } else {
            let lift = self.lift(tf.translation);
            if lift != 0.0 {
                tf.translation.y += lift;
                self.commands.entity(e).insert(tf);
            }
        }
    }

    /// Malla y sitio de algo que va suelto: tendido sobre la cuesta, si la hay.
    fn on_slope(&self, mesh: Mesh, tf: Transform) -> (Mesh, Transform) {
        match &self.city.relief {
            Some(relief) if self.group.is_none() && self.rigid.is_none() => (crate::drape::drape(&mesh, tf, relief, &self.openings), Transform::default()),
            _ => (mesh, tf),
        }
    }

    fn push_box(&mut self, center: Vec3, size: Vec3, rot: Quat) {
        match &mut self.group {
            Some(g) => g.boxes.push(PropBox { center: center - g.base, size, rot }),
            None => {
                let lift = self.lift(center);
                self.raised.push((center + Vec3::Y * lift, size, rot));
            }
        }
    }

    /// Caja con UV por cara en metros/4: la textura repite cada 4 m sea cual
    /// sea el tamaño de la pieza (sin estirados en fachadas ni suelos).
    fn box_mesh(size: Vec3) -> Mesh {
        let h = size / 2.0;
        // (normal, esquina, eje u, eje v) por cara, u×v = normal saliente.
        let faces: [(Vec3, Vec3, Vec3, Vec3); 6] = [
            (Vec3::X, Vec3::new(h.x, -h.y, h.z), Vec3::new(0.0, 0.0, -size.z), Vec3::new(0.0, size.y, 0.0)),
            (Vec3::NEG_X, Vec3::new(-h.x, -h.y, -h.z), Vec3::new(0.0, 0.0, size.z), Vec3::new(0.0, size.y, 0.0)),
            (Vec3::Y, Vec3::new(-h.x, h.y, h.z), Vec3::new(size.x, 0.0, 0.0), Vec3::new(0.0, 0.0, -size.z)),
            (Vec3::NEG_Y, Vec3::new(-h.x, -h.y, -h.z), Vec3::new(size.x, 0.0, 0.0), Vec3::new(0.0, 0.0, size.z)),
            (Vec3::Z, Vec3::new(-h.x, -h.y, h.z), Vec3::new(size.x, 0.0, 0.0), Vec3::new(0.0, size.y, 0.0)),
            (Vec3::NEG_Z, Vec3::new(h.x, -h.y, -h.z), Vec3::new(-size.x, 0.0, 0.0), Vec3::new(0.0, size.y, 0.0)),
        ];
        let (mut pos, mut nor, mut uv, mut tan, mut idx) = (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
        for (n, o, u, v) in faces {
            let base = pos.len() as u32;
            for (a, b) in [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)] {
                pos.push((o + u * a + v * b).to_array());
                nor.push(n.to_array());
                uv.push([a * u.length() / 4.0, b * v.length() / 4.0]);
                // La V crece hacia arriba, al revés que en la imagen.
                tan.push(u.normalize_or_zero().extend(-1.0).to_array());
            }
            idx.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
        }
        let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, pos);
        mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, nor);
        mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uv);
        mesh.insert_attribute(Mesh::ATTRIBUTE_TANGENT, tan);
        mesh.insert_indices(Indices::U32(idx));
        mesh
    }

    /// Panel plano de rótulo (UV 0..1, texto sin deformar), frente a +Z local.
    fn panel(&mut self, center: Vec3, w: f32, h: f32, rot: Quat, material: &Handle<StandardMaterial>) {
        self.piece(
            Rectangle::new(w, h).into(),
            material,
            Transform::from_translation(center).with_rotation(rot),
        );
    }

    fn piece(&mut self, mesh: Mesh, material: &Handle<StandardMaterial>, tf: Transform) {
        let draped = self.group.is_none() && self.rigid.is_none() && self.city.relief.is_some();
        if draped && let Some(later) = &mut self.later {
            return later.push((mesh, material.clone(), tf, false));
        }
        let (mesh, tf) = self.on_slope(mesh, tf);
        let e = self.commands.spawn((
            PlazaPiece,
            Mesh3d(self.meshes.add(mesh)),
            MeshMaterial3d(material.clone()),
            tf,
        )).id();
        if !draped {
            self.adopt(e, tf);
        }
    }

    /// Pieza para un material con relieve: la malla necesita tangentes, y sacarlas de un suelo grande lleva su
    /// tiempo. En plena partida, en otro hilo.
    fn relief_piece(&mut self, mesh: Mesh, material: &Handle<StandardMaterial>, tf: Transform) {
        if self.group.is_none() && self.rigid.is_none() && let Some(later) = &mut self.later {
            return later.push((mesh, material.clone(), tf, true));
        }
        self.piece(with_tangents(mesh), material, tf);
    }

    /// Trozo de rótulo: enseña de `u.0` a `u.1` de la textura.
    fn sign_strip(&mut self, center: Vec3, size: Vec2, yaw: f32, u: (f32, f32), material: &Handle<StandardMaterial>) -> Entity {
        let mut mesh: Mesh = Rectangle::new(size.x, size.y).into();
        if let Some(bevy::mesh::VertexAttributeValues::Float32x2(uv)) = mesh.attribute_mut(Mesh::ATTRIBUTE_UV_0) {
            for c in uv {
                c[0] = u.0 + (u.1 - u.0) * c[0];
            }
        }
        let tf = Transform::from_translation(center).with_rotation(Quat::from_rotation_y(yaw));
        let tf = tf.with_translation(center + Vec3::Y * self.lift(center));
        self.commands.spawn((PlazaPiece, Mesh3d(self.meshes.add(mesh)), MeshMaterial3d(material.clone()), tf)).id()
    }

    /// Pieza del kit modular: malla compartida por clave, instanciada en
    /// cada colocación (docs/KIT_MODULAR.md).
    fn kit_piece(
        &mut self,
        key: &'static str,
        mesh: Mesh,
        material: &Handle<StandardMaterial>,
        tf: Transform,
    ) {
        let handle = match self.kit_meshes.get(key) {
            Some(h) => h.clone(),
            None => {
                let h = self.meshes.add(mesh);
                self.kit_meshes.insert(key, h.clone());
                h
            }
        };
        let e = self.commands.spawn((
            PlazaPiece,
            Mesh3d(handle),
            MeshMaterial3d(material.clone()),
            tf,
        )).id();
        self.adopt(e, tf);
    }

    /// Caja con la cara superior a `top` (planta x0..x1, z0..z1).
    fn slab(
        &mut self,
        x0: f32,
        z0: f32,
        x1: f32,
        z1: f32,
        top: f32,
        thickness: f32,
        material: &Handle<StandardMaterial>,
    ) {
        let (sx, sz) = (x1 - x0, z1 - z0);
        self.piece(
            Self::box_mesh(Vec3::new(sx, thickness, sz)),
            material,
            Transform::from_xyz(x0 + sx / 2.0, top - thickness / 2.0, z0 + sz / 2.0),
        );
    }

    /// Prisma de planta poligonal de cualquier forma: suelo con forma real, no rejilla.
    fn prism(
        &mut self,
        pts: &[(f32, f32)],
        top: f32,
        thickness: f32,
        material: &Handle<StandardMaterial>,
    ) {
        self.piece(Self::prism_mesh(pts, top, thickness), material, Transform::default());
    }

    /// Prisma para materiales con relieve: la malla lleva tangentes.
    fn prism_relief(&mut self, pts: &[(f32, f32)], top: f32, thickness: f32, material: &Handle<StandardMaterial>) {
        self.relief_piece(Self::prism_mesh(pts, top, thickness), material, Transform::default());
    }

    fn prism_mesh(pts: &[(f32, f32)], top: f32, thickness: f32) -> Mesh {
        let n = pts.len();
        // Mismo sentido de giro sea cual sea el orden de los puntos: si no,
        // la cara de arriba queda mirando al suelo.
        let area: f32 = (0..n).map(|i| pts[i].0 * pts[(i + 1) % n].1 - pts[(i + 1) % n].0 * pts[i].1).sum();
        let mut pts = pts.to_vec();
        if area < 0.0 {
            pts.reverse();
        }
        let mut pos: Vec<[f32; 3]> = Vec::new();
        let mut nor: Vec<[f32; 3]> = Vec::new();
        let mut idx: Vec<u32> = Vec::new();
        for &(x, z) in &pts {
            pos.push([x, top, z]);
            nor.push([0.0, 1.0, 0.0]);
        }
        for &(x, z) in &pts {
            pos.push([x, top - thickness, z]);
            nor.push([0.0, -1.0, 0.0]);
        }
        for [a, b, c] in city_sim::hollow::triangulate(&pts) {
            let [a, b, c] = [a as u32, b as u32, c as u32];
            idx.extend_from_slice(&[a, b, c, n as u32 + a, n as u32 + c, n as u32 + b]);
        }
        for i in 0..n {
            let j = (i + 1) % n;
            let (a, b) = (pts[i], pts[j]);
            let (dx, dz) = (b.0 - a.0, b.1 - a.1);
            let len = (dx * dx + dz * dz).sqrt().max(1e-6);
            let base = pos.len() as u32;
            for (x, y, z) in [
                (a.0, top, a.1),
                (b.0, top, b.1),
                (b.0, top - thickness, b.1),
                (a.0, top - thickness, a.1),
            ] {
                pos.push([x, y, z]);
                nor.push([dz / len, 0.0, -dx / len]);
            }
            idx.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
        }
        // UV en metros de mundo/4 (tile de 4 m, como las cajas).
        let uv: Vec<[f32; 2]> = pos.iter().map(|p| [p[0] / 4.0, p[2] / 4.0]).collect();
        let mut mesh = Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        );
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, pos);
        mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, nor);
        mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uv);
        mesh.insert_indices(Indices::U32(idx));
        mesh
    }

    fn raised_box(&mut self, center: Vec3, size: Vec3, material: &Handle<StandardMaterial>) {
        self.piece(
            Self::box_mesh(size),
            material,
            Transform::from_translation(center),
        );
        self.push_box(center, size, Quat::IDENTITY);
    }

    fn box_at(&mut self, center: Vec3, size: Vec3, material: &Handle<StandardMaterial>) {
        self.piece(
            Self::box_mesh(size),
            material,
            Transform::from_translation(center),
        );
    }

    fn box_rot(
        &mut self,
        center: Vec3,
        size: Vec3,
        rot: Quat,
        material: &Handle<StandardMaterial>,
    ) {
        self.piece(
            Self::box_mesh(size),
            material,
            Transform::from_translation(center).with_rotation(rot),
        );
    }

    /// Caja entre dos puntos en planta (bordillos diagonales, raíles, franjas).
    fn strip(
        &mut self,
        a: (f32, f32),
        b: (f32, f32),
        width: f32,
        y: f32,
        height: f32,
        material: &Handle<StandardMaterial>,
    ) {
        let (dx, dz) = (b.0 - a.0, b.1 - a.1);
        let len = (dx * dx + dz * dz).sqrt();
        let yaw = (-dz).atan2(dx);
        self.box_rot(
            Vec3::new((a.0 + b.0) / 2.0, y, (a.1 + b.1) / 2.0),
            Vec3::new(len, height, width),
            Quat::from_rotation_y(yaw),
            material,
        );
    }

    fn cylinder(
        &mut self,
        center: Vec3,
        radius: f32,
        height: f32,
        material: &Handle<StandardMaterial>,
    ) {
        self.piece(
            Cylinder::new(radius, height).into(),
            material,
            Transform::from_translation(center),
        );
    }

    fn cylinder_rot(
        &mut self,
        center: Vec3,
        radius: f32,
        height: f32,
        rot: Quat,
        material: &Handle<StandardMaterial>,
    ) {
        self.piece(
            Cylinder::new(radius, height).into(),
            material,
            Transform::from_translation(center).with_rotation(rot),
        );
    }

    /// Cápsula entre dos puntos (troncos, ramas, miembros, frondas, lanzas).
    fn limb(&mut self, a: Vec3, b: Vec3, radius: f32, material: &Handle<StandardMaterial>) {
        let dir = b - a;
        let len = dir.length();
        if len < 0.05 {
            return;
        }
        let rot = Quat::from_rotation_arc(Vec3::Y, dir / len);
        self.piece(
            Capsule3d::new(radius, (len - radius).max(0.02)).into(),
            material,
            Transform::from_translation((a + b) / 2.0).with_rotation(rot),
        );
    }

    /// Pirámide de base rectangular (cubiertas del quiosco y del reloj).
    fn pyramid(
        &mut self,
        center: Vec3,
        sx: f32,
        sz: f32,
        height: f32,
        material: &Handle<StandardMaterial>,
    ) {
        let (hx, hz) = (sx / 2.0, sz / 2.0);
        let base = [
            [center.x - hx, center.y, center.z - hz],
            [center.x + hx, center.y, center.z - hz],
            [center.x + hx, center.y, center.z + hz],
            [center.x - hx, center.y, center.z + hz],
        ];
        let apex = [center.x, center.y + height, center.z];
        let mut pos = Vec::new();
        let mut nor = Vec::new();
        let mut idx = Vec::new();
        for i in 0..4 {
            let a = base[i];
            let b = base[(i + 1) % 4];
            let start = pos.len() as u32;
            pos.extend_from_slice(&[a, b, apex]);
            let n = Vec3::new(apex[0] - a[0], height, apex[2] - a[2])
                .cross(Vec3::new(b[0] - a[0], 0.0, b[2] - a[2]))
                .normalize_or_zero();
            nor.extend_from_slice(&[n.to_array(), n.to_array(), n.to_array()]);
            idx.extend_from_slice(&[start, start + 1, start + 2]);
        }
        let uv: Vec<[f32; 2]> = pos.iter().map(|p| [p[0] / 4.0, p[2] / 4.0]).collect();
        let mut mesh = Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        );
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, pos);
        mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, nor);
        mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uv);
        mesh.insert_indices(Indices::U32(idx));
        self.piece(mesh, material, Transform::default());
    }

    fn collider(&mut self, center: Vec3, size: Vec3) {
        self.push_box(center, size, Quat::IDENTITY);
    }

    /// Colisionador simple girado, para props Meshy en diagonal (marquesinas
    /// de les Avingudes, bancos).
    fn collider_rot(&mut self, center: Vec3, size: Vec3, rot: Quat) {
        self.push_box(center, size, rot);
    }

    /// Instancia un modelo Meshy de Nico (`assets/meshy/<name>.glb`, origen
    /// en el suelo) con cambio hi/lo a `lod_distance` m de la cámara.
    fn meshy(&mut self, name: &str, transform: Transform, lod_distance: f32) {
        let e = crate::meshy::spawn_meshy(self.commands, self.assets, name, transform, lod_distance);
        self.adopt(e, transform);
    }

    /// Instancia vegetación CC0 (`assets/vegetation/<name>.glb`, origen en
    /// el suelo) con cambio hi/lo a `lod_distance` m de la cámara. Todas
    /// las instancias comparten escena/mallas/materiales (instanciado
    /// automático de Bevy por malla+material).
    fn vegetation(&mut self, name: &str, transform: Transform, lod_distance: f32) {
        let e = crate::meshy::spawn_model(
            self.commands,
            self.assets,
            "vegetation",
            name,
            transform,
            lod_distance,
        );
        self.adopt(e, transform);
    }
}

impl Palette {
    fn new(materials: &mut Assets<StandardMaterial>, assets: &AssetServer) -> Self {
        Self {
            stone: mat(materials, 0.78, 0.73, 0.63, 0.92),
            iron: mat(materials, 0.16, 0.17, 0.18, 0.6),
            wood: mat(materials, 0.52, 0.36, 0.22, 0.85),
            soil: mat(materials, 0.34, 0.27, 0.19, 1.0),
            white: mat(materials, 0.94, 0.94, 0.92, 0.7),
            ceramic: mat(materials, 0.62, 0.44, 0.30, 0.88),
            glass_dark: mat(materials, 0.12, 0.17, 0.21, 0.32),
            mares: own_mat(materials, assets, "mares", 3.2, Color::WHITE),
            piedra: own_mat(materials, assets, "piedra", 3.0, Color::WHITE),
            // Junta de planta cada 3,15 m (tile 4 m × 1/0,63, dos juntas por tile).
            crema_tex: tex_mat(materials, assets, "crema_curvo", Vec2::splat(0.63), Color::srgb(0.99, 0.95, 0.87)),
            celosia_i: tex_mat(materials, assets, "celosia_intermodal", Vec2::ONE, Color::WHITE),
            marco_torre: mat(materials, 0.055, 0.058, 0.065, 0.45),
            // Cristal tintado de la torre: refleja el cielo.
            muro_cortina: materials.add(StandardMaterial {
                base_color: Color::srgb(0.10, 0.13, 0.16),
                perceptual_roughness: 0.06,
                metallic: 0.45,
                reflectance: 0.8,
                ..default()
            }),
            // Lamas de persiana de ~7 cm (16 por tile × 3,5).
            teja_tex: own_mat(materials, assets, "teja", 3.6, Color::WHITE),
            tablas: own_mat(materials, assets, "tablas", 1.2, Color::srgb(0.47, 0.32, 0.20)),
            // Suelos con UV en metros ya divididos por el tamaño de cada textura.
            asfalto: ktx_mat(materials, assets, "asfalto", 1.0, Color::srgb(0.88, 0.88, 0.89)),
            asfalto_parche: [Color::srgb(0.70, 0.70, 0.72), Color::srgb(0.97, 0.96, 0.95)].map(|tint| ktx_mat(materials, assets, "asfalto", 1.6, tint)),
            baldosa: ktx_mat(materials, assets, "acera", 1.0, Color::srgb(0.84, 0.83, 0.82)),
            baldosa_oscura: ktx_mat(materials, assets, "acera", 1.0, Color::srgb(0.56, 0.55, 0.56)),
            bordillo: ktx_mat(materials, assets, "acera", 1.0, Color::srgb(1.0, 0.99, 0.97)),
            tactil: ktx_mat(materials, assets, "tactil", 1.0, Color::srgb(0.66, 0.46, 0.40)),
            pintura: [Color::srgb(0.96, 0.96, 0.95), Color::srgb(0.95, 0.72, 0.16)].map(|tint| paint_mat(materials, assets, "pintura", tint)),
            pintura_bus: paint_mat(materials, assets, "bus", Color::srgb(0.96, 0.96, 0.95)),
            tapa: materials.add(StandardMaterial {
                base_color_texture: Some(polyhaven_texture(assets, "tapa_albedo", true)),
                normal_map_texture: Some(polyhaven_texture(assets, "tapa_nor", false)),
                alpha_mode: AlphaMode::Mask(0.5),
                metallic: 0.5,
                perceptual_roughness: 0.55,
                ..default()
            }),
            acera: tex_mat(materials, assets, "acera_gris", Vec2::ONE, Color::WHITE),
            // Seto de parque: misma hoja fina que el del monumento, un
            // punto más verde y oscuro. La UV del barrido va en metros/0,9,
            // así que el ritmo es 1 (antes césped a 2x: grano sin hoja).
            seto_tex: tex_mat(materials, assets, "seto_claro", Vec2::ONE, Color::srgb(0.46, 0.66, 0.42)),
            furniture: FurnitureMaterials::new(materials, assets),
            garden: GardenMaterials::new(materials, assets),
            caliza: [Color::srgb(1.0, 0.97, 0.94), Color::srgb(0.93, 0.88, 0.84), Color::srgb(0.86, 0.83, 0.80)]
                .map(|tint| ktx_mat(materials, assets, "caliza", 1.0, tint)),
            // Las UV del suelo van a 4 m por vuelta; la textura cubre 4,8 m.
            losas: ktx_mat(materials, assets, "losas", 4.0 / 4.8, Color::WHITE),
            agua_tex: materials.add(StandardMaterial {
                base_color: Color::srgb(0.10, 0.16, 0.15),
                perceptual_roughness: 0.07,
                normal_map_texture: Some(polyhaven_texture(assets, "agua_nor", false)),
                uv_transform: bevy::math::Affine2::from_scale(Vec2::splat(0.8)),
                ..default()
            }),
            glass_deep: materials.add(StandardMaterial { base_color: Color::srgb(0.10, 0.16, 0.20), perceptual_roughness: 0.08, ..default() }),
            glass_clear: materials.add(crate::rooms::window_glass()),
            glass_shop: materials.add(StandardMaterial {
                base_color: Color::srgb(0.10, 0.16, 0.20),
                perceptual_roughness: 0.18,
                metallic: 0.35,
                cull_mode: None,
                ..default()
            }),
            teja_oscura: own_mat(materials, assets, "teja", 3.6, Color::srgb(0.84, 0.80, 0.78)),
            teja_clara: own_mat(materials, assets, "teja", 3.6, Color::srgb(1.0, 0.99, 0.94)),
            cubierta_gris: tex_mat(materials, assets, "acera_gris", Vec2::splat(0.7), Color::srgb(0.62, 0.60, 0.56)),
            cubierta_marron: own_mat(materials, assets, "teja", 3.6, Color::srgb(0.76, 0.70, 0.66)),
            crema_oscura: tex_mat(materials, assets, "crema_curvo", Vec2::splat(0.63), Color::srgb(0.78, 0.70, 0.60)),
            lona: materials.add(awnings::canvas(assets, Color::WHITE)),
            playground_rubber: mat(materials, 0.30, 0.42, 0.42, 1.0),
            playground_teal: mat(materials, 0.20, 0.36, 0.36, 0.85),
            playground_rust: mat(materials, 0.48, 0.30, 0.22, 0.9),
            macetero: mat(materials, 0.07, 0.07, 0.08, 0.55),
            franja_roja: ktx_mat(materials, assets, "acera", 1.25, Color::srgb(0.74, 0.47, 0.40)),
        }
    }
}

/// Paredes y fondo de un hueco del suelo.
fn dig(b: &mut Builder, h: &city::Hollow) {
    let m = finish(b, h.wall);
    let floor: Vec<_> = h.corners.iter().map(|p| pair(*p)).collect();
    // El fondo es llano aunque las orillas suban y bajen.
    let before = b.rigid.replace(0.0);
    b.prism(&floor, h.floor, 0.05, &m);
    let turn: f32 = (0..floor.len()).map(|i| Vec2::from(floor[i]).perp_dot(floor[(i + 1) % floor.len()].into())).sum();
    let (mut pos, mut nor, mut uv, mut idx) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let mut run = 0.0;
    for i in 0..floor.len() {
        let (mut p, mut q) = (Vec2::from(floor[i]), Vec2::from(floor[(i + 1) % floor.len()]));
        // Todas miran hacia dentro.
        if turn < 0.0 {
            (p, q) = (q, p);
        }
        let len = p.distance(q);
        let inward = (q - p).normalize_or(Vec2::X).perp();
        // Un trozo por cuadro del relieve: el canto sigue la cuesta.
        let cuts = b.city.relief.as_ref().map_or(vec![0.0, 1.0], |r| r.crossings(p.into(), q.into()));
        for w in cuts.windows(2) {
            let base = pos.len() as u32;
            for (t, top) in [(w[0], true), (w[1], true), (w[1], false), (w[0], false)] {
                let c = p.lerp(q, t);
                let y = if top { b.city.soil(c.x, c.y) } else { h.floor };
                pos.push([c.x, y, c.y]);
                nor.push([inward.x, 0.0, inward.y]);
                uv.push([(run + len * t) / 4.0, -y / 4.0]);
            }
            idx.extend([0, 1, 2, 0, 2, 3].map(|k| base + k));
        }
        run += len;
    }
    let mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nor)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
        .with_inserted_indices(Indices::U32(idx))
        .with_generated_tangents()
        .expect("malla con normales y UV");
    b.piece(mesh, &m, Transform::default());
    b.rigid = before;
}

fn pair(p: Point) -> (f32, f32) {
    (p[0], p[1])
}

fn finish(b: &Builder, f: Finish) -> Handle<StandardMaterial> {
    match f {
        Finish::Pavement => &b.pal.acera,
        Finish::Tile => &b.pal.baldosa,
        Finish::DarkTile => &b.pal.baldosa_oscura,
        Finish::Slate => &b.pal.losas,
        Finish::RedTile => &b.pal.franja_roja,
        Finish::Asphalt => &b.pal.asfalto,
        Finish::Stone => &b.pal.piedra,
        Finish::Sandstone => &b.pal.mares,
        Finish::Wood => &b.pal.wood,
        Finish::Iron => &b.pal.iron,
        Finish::White => &b.pal.white,
        Finish::Soil => &b.pal.soil,
    }
    .clone()
}

/// Coloca una pieza de la ciudad.
fn place(b: &mut Builder, piece: &Piece) {
    match piece {
        Piece::Ficus { at: [x, z], variant, scale } => ficus(b, *x, *z, *variant, *scale),
        Piece::Palm { at: [x, z], height, crown } => palm(b, *x, *z, *height, *crown),
        Piece::PlaneTree { at: [x, z], height } => plane_tree(b, *x, *z, *height),
        // Casi uniforme: estirar el modelo estira las tarjetas de hojas y se lee como papel.
        Piece::Bush { at: [x, z], variant, yaw_deg } => b.vegetation(
            if variant % 2 == 0 { "seto0" } else { "seto1" },
            Transform::from_xyz(*x, -0.08, *z).with_rotation(Quat::from_rotation_y(yaw_deg.to_radians())).with_scale(Vec3::new(1.28, 0.74, 1.28)),
            40.0,
        ),
        Piece::Hedge { from, to, width, height, species } => {
            let species = match species {
                city::Species::Green => Species::Green,
                city::Species::Dark => Species::Dark,
                city::Species::Silver => Species::Silver,
                city::Species::Lime => Species::Lime,
            };
            hedge_line(b, pair(*from), pair(*to), *width, *height, species);
        }
        Piece::Planter { at: [x, z], yaw_deg, flower } => planter(b, *x, *z, yaw_deg.to_radians(), *flower),
        // Los caminos; el suelo de hierba va al final, cuando ya se sabe dónde están los árboles.
        Piece::Park { paths, path_width, .. } => {
            let m = b.pal.acera.clone();
            for w in paths.iter().flat_map(|p| p.windows(2)) {
                b.strip(pair(w[0]), pair(w[1]), *path_width, 0.015, 0.03, &m);
            }
        }
        Piece::Bench { at: [x, z], yaw_deg } => bench(b, *x, *z, *yaw_deg),
        Piece::Lamp { at: [x, z] } => lamp_cluster(b, *x, *z),
        Piece::MastLamp { at: [x, z] } => kit_mast_lamp(b, *x, *z),
        Piece::Bin { at: [x, z] } => litter_bin(b, *x, *z),
        Piece::Bollard { at: [x, z] } => bollard(b, *x, *z),
        Piece::Terrace { at: [x, z], yaw_deg, umbrella } => terrace(b, *x, *z, yaw_deg.to_radians(), *umbrella),
        Piece::BusShelter { at: [x, z], yaw_deg } => marquesina(b, *x, *z, yaw_deg.to_radians()),
        Piece::Clock { at: [x, z] } => clock(b, *x, *z),
        Piece::Kiosk { at: [x, z] } => kiosk(b, *x, *z),
        Piece::Cabin { at: [x, z], yaw_deg } => kit_caseta(b, *x, *z, yaw_deg.to_radians()),
        Piece::Playground { at: [x, z] } => playground(b, *x, *z),
        Piece::Monument { at, garden, lettering } => {
            monument::monument(b, (*at).into(), lettering.as_ref());
            if *garden {
                monument_garden(b, (*at).into());
            }
        }
        Piece::Floor { area: [x0, z0, x1, z1], top, thickness, finish: f } => {
            let m = finish(b, *f);
            b.slab(*x0, *z0, *x1, *z1, *top, *thickness, &m);
        }
        Piece::Paving { corners, top, thickness, finish: f } => {
            let (m, pts) = (finish(b, *f), corners.iter().map(|p| pair(*p)).collect::<Vec<_>>());
            b.prism_relief(&pts, *top, *thickness, &m);
        }
        Piece::Strip { from, to, width, y, height, finish: f } => {
            let m = finish(b, *f);
            b.strip(pair(*from), pair(*to), *width, *y, *height, &m);
            b.raised.extend(b.city.strip_boxes(piece).into_iter().map(|(c, size, yaw, pitch)| (c.into(), size.into(), Quat::from_rotation_y(yaw) * Quat::from_rotation_z(pitch))));
        }
        Piece::Block { center, size, finish: f } => {
            let m = finish(b, *f);
            b.raised_box((*center).into(), (*size).into(), &m);
        }
        Piece::Building { at, size, height, style, tone, tiled, variant, detailed, party_walls, split } => {
            let look = Look::of_height(*style, *tone, *height);
            plinth(b, *at, *size);
            building(b, &Building { at: *at, size: *size, height: *height, look, tiled: *tiled, idx: *variant, detailed, party_walls, split: split.as_ref() });
        }
        Piece::CurvedBuilding { at: [x, z] } => curved_building(b, *x, *z),
        Piece::GlassTower { at: [x, z] } => louver_tower(b, *x, *z),
        Piece::Pavilion { at: [x, z], shop } => halls::pavilion(b, *x, *z, *shop),
        Piece::FanCanopy { at: [x, z], sign } => intermodal_fan(b, *x, *z, sign.as_deref()),
        Piece::Station { at: [x, z], sign } => halls::station(b, *x, *z, sign.as_deref()),
        Piece::RailTrack { from, to } => rail_track(b, *from, *to),
        Piece::RoofSign { at: [x, z], y, width, sign } => roof_sign(b, Vec3::new(*x, *y, *z), *width, sign),
        Piece::Water { corners, y, look, color } => {
            let pts: Vec<_> = corners.iter().map(|p| pair(*p)).collect();
            let level = b.city.water_level(corners, *y, *look);
            let mesh = Builder::prism_mesh(&pts, level, 0.05);
            let m = b.pal.piedra.clone();
            let pool = crate::water::Pool { level, look: Some(*look), color: *color };
            b.commands.spawn((PlazaPiece, Name::new("agua"), pool, Mesh3d(b.meshes.add(mesh)), MeshMaterial3d(m), Transform::default()));
        }
        Piece::Jets { streams } => {
            let streams: Vec<_> = streams.iter().map(|s| { let (mut s, up) = (*s, b.city.ground(s[0], s[2])); s[1] += up; s[6] += up; s }).collect();
            crate::fountain::spawn_jets(b.commands, b.meshes, &streams);
        }
        Piece::Flag { at: [x, z], y, size, yaw_deg, stripes } => {
            let tf = Transform::from_xyz(*x, *y + b.level(*x, *z), *z).with_rotation(Quat::from_rotation_y(yaw_deg.to_radians()));
            crate::fountain::spawn_flag(b.commands, b.meshes, b.materials, tf, (*size).into(), stripes);
        }
        Piece::Light { at: [x, z], y, lumens, range, towards, angle_deg, color, always } => {
            let up = Vec3::Y * b.level(*x, *z);
            let at = Vec3::new(*x, *y, *z) + up;
            let color = Color::srgb(color[0], color[1], color[2]);
            let shines = if *always { *lumens } else { 0.0 };
            let hidden = if *always { Visibility::Inherited } else { Visibility::Hidden };
            let mut e = b.commands.spawn((Name::new("luz"), hidden));
            match towards {
                Some(to) => e.insert((
                    SpotLight { color, intensity: shines, range: *range, radius: 0.1, shadow_maps_enabled: false, outer_angle: (angle_deg / 2.0).to_radians(), inner_angle: (angle_deg / 3.5).to_radians(), ..default() },
                    Transform::from_translation(at).looking_at(Vec3::from(*to) + up, if (Vec3::from(*to) + up - at).normalize().y.abs() > 0.99 { Vec3::X } else { Vec3::Y }),
                )),
                None => e.insert((PointLight { color, intensity: shines, range: *range, radius: 0.1, shadow_maps_enabled: false, ..default() }, Transform::from_translation(at))),
            };
            if !always {
                e.insert(crate::weather::StreetLight { lumens: *lumens, turn: 0.3 });
            }
        }
        Piece::Model { scale, hide_beyond, backdrop, solid, bob, .. } => {
            let Some((file, tf)) = districts::model_place(b.city, piece) else { return };
            let scene = b.assets.load(bevy::gltf::GltfAssetLabel::Scene(0).from_asset(format!("{CITY_SOURCE}://models/{file}")));
            let mut e = b.commands.spawn((Name::new(format!("modelo {file}")), crate::weathered::CityModel, WorldAssetRoot(scene), tf, Visibility::default()));
            if *hide_beyond > 0.0 || *backdrop {
                e.insert(crate::scenic::Scenic { hide_beyond: *hide_beyond, backdrop: *backdrop });
            }
            if *bob != 0.0 {
                e.insert(crate::fountain::Afloat { y: tf.translation.y, swing: *bob });
            }
            for s in solid {
                b.raised.push((tf.transform_point(s.center.into()), Vec3::from(s.size) * *scale, tf.rotation * Quat::from_rotation_y(s.yaw_deg.to_radians()) * Quat::from_rotation_z(s.tilt_deg.to_radians())));
            }
        }
    }
}

/// Zócalo de piedra de una casa en cuesta: baja hasta el suelo por donde la planta queda en alto.
fn plinth(b: &mut Builder, [x, z]: Point, [w, d]: Point) {
    let Some(relief) = &b.city.relief else { return };
    let base = b.lift(Vec3::new(x, 0.0, z));
    let steps = |len: f32| (0..=8).map(move |k| (k as f32 / 8.0 - 0.5) * len);
    let low = steps(w).flat_map(|dx| steps(d).map(move |dz| (dx, dz))).map(|(dx, dz)| relief.height(x + dx, z + dz)).fold(base, f32::min) - base;
    if low < -0.02 {
        let stone = b.pal.piedra.clone();
        b.raised_box(Vec3::new(x, (low - 0.3) / 2.0, z), Vec3::new(w, 0.3 - low, d), &stone);
    }
}

fn ellipse_pts(cx: f32, cz: f32, rx: f32, rz: f32, n: usize) -> Vec<(f32, f32)> {
    (0..n)
        .map(|i| {
            let a = i as f32 * std::f32::consts::TAU / n as f32;
            (cx + rx * a.cos(), cz + rz * a.sin())
        })
        .collect()
}

/// Zona infantil de 11,4 × 14,2 m desde su esquina noroeste: suelo de caucho apagado, torre con
/// tobogán, columpios y balancines, con valla baja.
fn playground(b: &mut Builder, x0: f32, z0: f32) {
    let (x1, z1) = (x0 + 11.4, z0 + 14.2);
    let rubber = b.pal.playground_rubber.clone();
    let teal = b.pal.playground_teal.clone();
    let rust = b.pal.playground_rust.clone();
    let iron = b.pal.iron.clone();
    let wood = b.pal.wood.clone();
    b.slab(x0, z0, x1, z1, 0.03, 0.05, &rubber);
    b.slab(x0, z0, x0 + 5.6, z1, 0.035, 0.05, &rust);
    // Torre con tejadillo y tobogán hacia el sur.
    b.raised_box(Vec3::new(x0 + 2.8, 0.75, z0 + 4.0), Vec3::new(2.2, 1.5, 2.2), &wood);
    b.pyramid(Vec3::new(x0 + 2.8, 1.5, z0 + 4.0), 3.0, 3.0, 1.0, &teal);
    b.box_rot(
        Vec3::new(x0 + 2.8, 0.75, z0 + 7.6),
        Vec3::new(0.8, 0.12, 3.6),
        Quat::from_rotation_x(0.62),
        &rust,
    );
    for dx in [-0.9f32, 0.9] {
        b.cylinder(Vec3::new(x0 + 2.8 + dx, 0.75, z0 + 2.9), 0.06, 1.5, &iron);
    }
    // Columpios: pórtico y dos asientos colgando.
    for dx in [-2.2f32, 2.2] {
        b.limb(Vec3::new(x0 + 8.6 + dx, 0.0, z0 + 2.6), Vec3::new(x0 + 8.6 + dx * 0.82, 2.5, z0 + 4.0), 0.06, &iron);
        b.limb(Vec3::new(x0 + 8.6 + dx, 0.0, z0 + 5.4), Vec3::new(x0 + 8.6 + dx * 0.82, 2.5, z0 + 4.0), 0.06, &iron);
    }
    b.limb(Vec3::new(x0 + 6.3, 2.5, z0 + 4.0), Vec3::new(x0 + 10.9, 2.5, z0 + 4.0), 0.055, &iron);
    for dx in [-1.2f32, 1.2] {
        for s in [-0.22f32, 0.22] {
            b.limb(
                Vec3::new(x0 + 8.6 + dx + s, 2.5, z0 + 4.0),
                Vec3::new(x0 + 8.6 + dx + s, 0.85, z0 + 4.0),
                0.02,
                &iron,
            );
        }
        b.box_at(Vec3::new(x0 + 8.6 + dx, 0.8, z0 + 4.0), Vec3::new(0.62, 0.07, 0.34), &rust);
    }
    b.collider(Vec3::new(x0 + 8.6, 1.0, z0 + 4.0), Vec3::new(4.8, 2.0, 2.6));
    // Balancines de muelle y valla baja perimetral con hueco al paseo.
    for (x, z) in [(x0 + 1.8, z0 + 11.5), (x0 + 4.8, z0 + 12.5), (x0 + 9.4, z0 + 10.5)] {
        b.cylinder(Vec3::new(x, 0.3, z), 0.16, 0.6, &iron);
        b.box_at(Vec3::new(x, 0.72, z), Vec3::new(0.9, 0.16, 0.4), &teal);
        b.collider(Vec3::new(x, 0.45, z), Vec3::new(0.9, 0.9, 0.6));
    }
    for (a, c) in [
        ((x0, z0), (x1, z0)),
        ((x1, z0), (x1, z1)),
        ((x1, z1), (x0 + 4.4, z1)),
    ] {
        b.strip(a, c, 0.08, 0.45, 0.08, &iron);
        b.strip(a, c, 0.06, 0.12, 0.06, &iron);
    }
}

/// Reloj-barómetro: base escalonada de ~3 × 3 m y 4,8 m de alto.
fn clock(b: &mut Builder, x: f32, z: f32) {
    b.prop(PropKind::Clock, Vec3::new(x, 0.0, z), 4.8, |b| {
        b.meshy("reloj", Transform::from_xyz(x, 0.0, z), 60.0);
        // El modelo está hueco: base cerrada por debajo y alma de la columna.
        let stone = b.pal.piedra.clone();
        b.box_at(Vec3::new(x, 0.13, z), Vec3::new(2.05, 0.24, 2.05), &stone);
        b.box_at(Vec3::new(x, 1.2, z), Vec3::new(0.6, 2.0, 0.6), &stone);
        b.collider(Vec3::new(x, 0.5, z), Vec3::new(2.8, 1.0, 2.8));
        b.collider(Vec3::new(x, 2.4, z), Vec3::new(0.9, 3.8, 0.9));
        b.collider(Vec3::new(x, 4.0, z), Vec3::new(2.2, 0.35, 2.2));
    });
}

/// Rótulo largo sobre una cornisa que mira al sur, con sus soportes. `at` es el centro del panel.
fn roof_sign(b: &mut Builder, at: Vec3, width: f32, sign: &str) {
    let (iron, sign) = (b.pal.iron.clone(), b.sign(sign));
    b.box_at(at, Vec3::new(width + 0.2, 1.62, 0.12), &iron);
    b.panel(at + Vec3::Z * 0.07, width, 1.55, Quat::IDENTITY, &sign);
    let half = width / 2.0 - 0.7;
    for i in 0..5 {
        b.box_at(at + Vec3::new(-half + i as f32 * half / 2.0, -1.15, -0.1), Vec3::new(0.08, 1.6, 0.08), &iron);
    }
}

/// Escaparate de aluminio oscuro: zócalo, montante alto, lunas y una puerta de
/// dos hojas en el centro si `door` (su ancho) no es cero. `at` es el centro de la base, `yaw` hacia dónde mira.
/// `shop` es la tienda que se dibuja detrás; sin ella, la luna es transparente.
fn shopfront(b: &mut Builder, at: Vec3, width: f32, height: f32, yaw: f32, door: f32, shop: Option<u32>) {
    let rot = Quat::from_rotation_y(yaw);
    let frame = b.pal.marco_torre.clone();
    let metal = b.pal.white.clone();
    // Todo en una malla por material: suelto eran más de diez piezas por luna.
    let mut parts: Vec<halls::Part> = Vec::new();
    let mut bar = |x: f32, y: f32, z: f32, size: Vec3, m: &Handle<StandardMaterial>| {
        parts.push((m.clone(), at + rot * Vec3::new(x, y, z), size, rot));
    };
    let side = (width - door) / 2.0;
    for s in [-1.0f32, 1.0] {
        let x = s * (door + side) / 2.0;
        if side > 0.05 {
            bar(x, 0.2, 0.03, Vec3::new(side, 0.4, 0.10), &frame);
        }
        bar(s * (width / 2.0 - 0.04), height / 2.0, 0.04, Vec3::new(0.08, height, 0.12), &frame);
        let panes = (side / 1.7).round().max(1.0) as usize;
        for i in 0..panes {
            let x = s * (door / 2.0 + side * i as f32 / panes as f32);
            bar(x, height / 2.0, 0.04, Vec3::new(0.06, height, 0.10), &frame);
        }
        if door > 0.0 {
            bar(s * 0.12, 1.05, 0.09, Vec3::new(0.03, 0.7, 0.03), &metal);
            bar(s * door / 4.0, 0.08, 0.03, Vec3::new(door / 2.0, 0.16, 0.08), &frame);
        }
    }
    if door > 0.0 {
        bar(0.0, height / 2.0, 0.04, Vec3::new(0.05, height, 0.08), &frame);
    }
    bar(0.0, height - 0.05, 0.04, Vec3::new(width, 0.10, 0.12), &frame);
    if height > 2.6 {
        bar(0.0, 2.2, 0.04, Vec3::new(width, 0.07, 0.10), &frame);
    }
    b.assembly(at, &parts, None);
    let (mesh, glass, out) = match shop {
        Some(k) => (crate::glass::pane_mesh(Vec2::new(width, height), k), b.pal.glass_deep.clone(), 0.02),
        None => (Builder::box_mesh(Vec3::new(width, height, 0.02)).translated_by(Vec3::Y * height / 2.0), b.pal.glass_clear.clone(), 0.0),
    };
    let tf = Transform::from_translation(at + rot * Vec3::Z * out).with_rotation(rot);
    // El sol entra por el cristal.
    let e = b.commands.spawn((PlazaPiece, Mesh3d(b.meshes.add(mesh)), MeshMaterial3d(glass), tf, bevy::light::NotShadowCaster)).id();
    b.adopt(e, tf);
}

struct Building<'a> {
    at: Point,
    size: Point,
    height: f32,
    look: Look,
    tiled: bool,
    idx: usize,
    detailed: &'a [city::Side],
    party_walls: &'a [city::Side],
    split: Option<&'a SplitFront>,
}

fn side(s: city::Side) -> Side {
    match s {
        city::Side::North => Side::North,
        city::Side::South => Side::South,
        city::Side::East => Side::East,
        city::Side::West => Side::West,
    }
}

/// Edificio sin interior (declarado: sin parcela), para que las manzanas tengan la densidad que se
/// ve desde el aire: patio, cubiertas de teja y grises, y fachadas por los cuatro lados.
fn building(b: &mut Builder, it: &Building) {
    let facades = [
        b.pal.crema_tex.clone(),
        b.pal.crema_oscura.clone(),
        b.pal.mares.clone(),
    ];
    let roofs = [
        b.pal.teja_tex.clone(),
        b.pal.teja_oscura.clone(),
        b.pal.cubierta_gris.clone(),
        b.pal.teja_clara.clone(),
        b.pal.cubierta_marron.clone(),
    ];
    let soil = b.pal.soil.clone();
    let ([x, z], [w, d], h, idx) = (it.at, it.size, it.height, it.idx);
    let facade = &facades[idx % facades.len()];
    let r = &roofs[(if it.tiled { idx } else { idx + 2 }) % roofs.len()];
    let (center, size) = (Vec2::new(x, z), Vec2::new(w, d));
    // Los lados con detalle dejan hueco para las habitaciones que asoman al romperse.
    let (mut c, mut solid) = (Vec3::new(x, h / 2.0, z), Vec3::new(w, h, d));
    for s in it.detailed.iter().copied().chain(it.split.map(|s| s.side)) {
        (c, solid) = hollow(c, solid, box_front(center, size, side(s)).out);
    }
    b.raised_box(c, solid, facade);
    // Cubierta retranqueada con peto, casetones y patio interior:
    // desde el aire ya no es una losa naranja uniforme.
    b.box_at(Vec3::new(x, h + 0.22, z), Vec3::new(w - 1.6, 0.45, d - 1.6), r);
    for sgn in [-1.0f32, 1.0] {
        b.box_at(
            Vec3::new(x, h + 0.55, z + sgn * (d / 2.0 - 0.35)),
            Vec3::new(w, 0.7, 0.35),
            facade,
        );
        b.box_at(
            Vec3::new(x + sgn * (w / 2.0 - 0.35), h + 0.55, z),
            Vec3::new(0.35, 0.7, d),
            facade,
        );
    }
    let seed = idx as f32 * 1.37;
    for k in 0..3 {
        let cw = (w * (0.16 + 0.05 * ((idx + k) % 3) as f32)).clamp(3.0, 10.0);
        let cd = (d * 0.34).clamp(2.6, 6.0);
        let cx = x + ((seed + k as f32 * 2.1).sin() * 0.30) * w;
        let cz = z + ((seed * 1.7 + k as f32 * 1.3).cos() * 0.22) * d;
        let ch = 1.1 + ((idx + k) % 3) as f32 * 0.55;
        b.box_at(Vec3::new(cx, h + 0.45 + ch / 2.0, cz), Vec3::new(cw, ch, cd), facade);
        b.box_at(
            Vec3::new(cx, h + 0.52 + ch, cz),
            Vec3::new(cw + 0.3, 0.16, cd + 0.3),
            &roofs[(idx + k + 1) % roofs.len()],
        );
    }
    // Patio interior oscuro con algo de verde, como en la aérea.
    if w > 34.0 && d > 12.0 {
        b.box_at(
            Vec3::new(x - w * 0.18, h + 0.48, z),
            Vec3::new(w * 0.30, 0.10, d * 0.42),
            &soil,
        );
        b.box_at(
            Vec3::new(x - w * 0.18, h + 0.56, z),
            Vec3::new(w * 0.20, 0.10, d * 0.28),
            &b.pal.seto_tex.clone(),
        );
    }
    for k in 0..4 {
        let vx = x - w / 2.0 + 4.0 + k as f32 * (w - 8.0) / 3.0;
        b.cylinder(Vec3::new(vx, h + 0.85, z + d * 0.28), 0.32, 0.85, &b.pal.iron.clone());
    }
    // Fachadas: rompibles en los frentes que se pisan; en los demás, la versión ligera.
    let look = it.look;
    let seed = idx as u32 * 977 + 5;
    for s in [city::Side::North, city::Side::South, city::Side::East, city::Side::West] {
        let front = box_front(center, size, side(s));
        if let Some(split) = it.split.filter(|p| p.side == s) {
            // Varias casas, un solo muro: el que se sostiene es el conjunto. Los paños se cuentan
            // de izquierda a derecha.
            let id = b.new_front();
            let mut next = 0;
            for (i, p) in split.parts.iter().enumerate() {
                let mid = (p.from + p.to) / 2.0;
                let mid = if front.out.x == 0.0 { Vec2::new(mid, front.mid.y) } else { Vec2::new(front.mid.x, mid) };
                let part = Front { mid, width: p.to - p.from, miter: (0.0, 0.0), ..front };
                next = b.facade_from(&Look { style: p.style, tone: p.tone, ..look }, &part, seed + i as u32, (id, next));
            }
        } else if it.party_walls.contains(&s) {
            // Lo que se verá si cae la casa de al lado.
            let mut floors = vec![3.1; ((h / 3.1).floor() as usize).max(1)];
            floors[0] = 3.3;
            b.party_wall(&front, &floors, seed + 2 + u32::from(s == city::Side::East));
        } else if it.detailed.contains(&s) {
            b.facade(&look, &front, seed);
        } else {
            b.facade_far(&look, &front, seed);
        }
    }
}

/// Gran marquesina en abanico del Intermodal al sur del parque: cubierta
/// semicircular con nervios radiales sobre pilares, boca de acceso acristalada.
fn intermodal_fan(b: &mut Builder, cx: f32, cz: f32, sign: Option<&str>) {
    // Entre las vías y la calle del parque, sin pilares en ninguna de las dos.
    const R: f32 = 21.8;
    let stone_dark = b.pal.iron.clone();
    let glass = b.pal.glass_shop.clone();
    let ceramic = b.pal.ceramic.clone();
    let celosia = b.pal.celosia_i.clone();
    // Boca de acceso bajo la cubierta: frente acristalado con montantes y
    // banda de celosía clara encima, rótulo legible hacia la explanada.
    b.raised_box(
        Vec3::new(cx, 1.1, cz + 4.0),
        Vec3::new(26.0, 2.2, 12.0),
        &glass,
    );
    for i in 0..4 {
        shopfront(b, Vec3::new(cx - 9.75 + i as f32 * 6.5, 0.0, cz + 10.03), 6.4, 2.2, 0.0, 1.8, Some([1, 4, 8, 1][i]));
    }
    b.box_at(Vec3::new(cx, 3.05, cz + 9.6), Vec3::new(26.0, 1.7, 0.9), &celosia);
    if let Some(sign) = sign {
        let sign = b.sign(sign);
        b.panel(Vec3::new(cx + 5.0, 5.5, cz + 10.1), 15.0, 1.9, Quat::IDENTITY, &sign);
    }
    // Cubierta: sector de elipse (mitad sur) a 6,5 m, con borde cerámico.
    let mut pts = vec![(cx - R, cz - 4.0), (cx + R, cz - 4.0)];
    for i in 0..=20 {
        let a = i as f32 * std::f32::consts::PI / 20.0;
        pts.push((cx + R * a.cos(), cz - 4.0 + 24.0 * a.sin()));
    }
    b.prism(&pts, 6.7, 0.35, &celosia);
    // Nervios radiales y pilares perimetrales.
    for i in 0..=10 {
        let a = i as f32 * std::f32::consts::PI / 10.0;
        let (ex, ez) = (cx + R * a.cos(), cz - 4.0 + 24.0 * a.sin());
        b.limb(
            Vec3::new(cx, 7.05, cz - 4.0),
            Vec3::new(ex, 6.85, ez),
            0.16,
            &ceramic,
        );
        b.cylinder(Vec3::new(ex * 0.98 + cx * 0.02, 3.2, ez), 0.22, 6.4, &stone_dark);
        b.collider(Vec3::new(ex, 1.2, ez), Vec3::new(0.55, 2.4, 0.55));
    }
    for r in [0.45f32, 0.75] {
        let ring: Vec<(f32, f32)> = (0..=20)
            .map(|i| {
                let a = i as f32 * std::f32::consts::PI / 20.0;
                (cx + R * r * a.cos(), cz - 4.0 + 24.0 * r * a.sin())
            })
            .collect();
        for w in ring.windows(2) {
            b.limb(
                Vec3::new(w[0].0, 6.95, w[0].1),
                Vec3::new(w[1].0, 6.95, w[1].1),
                0.11,
                &stone_dark,
            );
        }
    }
}

/// Vía de norte a sur, con traviesas y dos raíles.
fn rail_track(b: &mut Builder, from: Point, to: Point) {
    let (stone, iron, wood) = (b.pal.piedra.clone(), b.pal.iron.clone(), b.pal.wood.clone());
    let ([x0, z0], [x1, z1]) = (from, to);
    b.strip((x0, z0), (x1, z1), 3.2, 0.02, 0.06, &stone);
    let mut z = z0 + 4.0;
    while z < z1 - 2.0 {
        let cx = x0 + (x1 - x0) * (z - z0 - 2.0) / (z1 - z0);
        b.strip((cx - 1.15, z), (cx + 1.15, z), 0.42, 0.07, 0.07, &wood);
        z += 1.7;
    }
    for s in [-0.72f32, 0.72] {
        b.strip((x0 + s, z0), (x1 + s, z1), 0.14, 0.14, 0.10, &iron);
    }
}

/// Edificio curvo de esquina con balcones (foto a pie): frente en arco de
/// cinco plantas, crema, con balcones corridos y locales en planta baja.
fn curved_building(b: &mut Builder, cx: f32, cz: f32) {
    const SEGMENTS: usize = 9;
    const STEP: f32 = 0.2125;
    // Radio del centro del muro y ancho de cada paño del arco.
    const R: f32 = 18.16;
    let half = (STEP / 2.0).tan();
    let cream = b.pal.crema_tex.clone();
    let look = Look::of_height(FacadeStyle::Palma, FacadeTone::Crema, 16.6);
    let id = b.new_front();
    // Arco mirando al noreste (hacia la plaza y el monumento).
    for i in 0..SEGMENTS {
        let a = -0.85 + i as f32 * STEP; // ángulo desde el eje +x/+z
        let (dx, dz) = (a.cos(), a.sin());
        let (px, pz) = (cx + 12.0 * dx, cz + 12.0 * dz);
        let rot = Quat::from_rotation_y(-a);
        let (bx, bz) = (px - dx * ROOM_M / 2.0, pz - dz * ROOM_M / 2.0);
        b.box_rot(Vec3::new(bx, 8.25, bz), Vec3::new(12.0 - ROOM_M, 16.5, 4.6), rot, &cream);
        b.collider(Vec3::new(px, 4.0, pz), Vec3::new(5.0, 8.0, 7.0));
        b.box_rot(Vec3::new(px, 16.65, pz), Vec3::new(11.0, 0.3, 4.4), rot, &b.pal.cubierta_gris.clone());
        // Un paño por tramo. En la foto, la esquina es una galería seguida de
        // ventanales: arriba, todos los tramos son mirador. La esquina entre
        // tramos se cierra alargando las molduras.
        let front = Front { mid: Vec2::new(cx + R * dx, cz + R * dz), width: 2.0 * R * half, out: Vec2::new(dx, dz), miter: (half, half) };
        b.rooms(&look, &front, i == 0, 41 + i as u32 * 7);
        b.facade_segment(&look, &front, 41, (id, i), |floor| if floor == 0 { (i, SEGMENTS) } else { (2, 5) });
        if [2usize, 4, 6].contains(&i) {
            terrace(b, cx + 22.3 * dx, cz + 22.3 * dz, a, i == 4);
        }
    }
}

/// Torre alta de lamas verticales con bloque bajo de balcones al lado
/// (foto a pie, a la derecha del edificio curvo).
fn louver_tower(b: &mut Builder, cx: f32, cz: f32) {
    let iron = b.pal.marco_torre.clone();
    let cream = b.pal.crema_tex.clone();
    // Torre oscura alta de cristal (fotos desde les Avingudes y las
    // marquesinas: domina a la derecha del monumento, ~44 m, con una franja
    // ciega negra en la esquina oeste y el bloque claro de balcones adosado al
    // este, más bajo). Sin rótulo: en las fotos no lleva ninguno.
    let center = Vec2::new(cx, cz);
    let size = Vec2::new(19.0, 16.0);
    b.raised_box(Vec3::new(cx, 22.0, cz), Vec3::new(size.x, 44.0, size.y), &iron);
    for side in [Side::North, Side::South, Side::East, Side::West] {
        b.curtain_wall(&box_front(center, size, side), 44.0);
    }
    // Franja ciega negra de la esquina suroeste con dos rendijas claras.
    b.box_at(Vec3::new(cx - 8.4, 22.0, cz + 7.0), Vec3::new(3.0, 44.0, 2.9), &iron);
    for dy in [36.0f32, 38.2] {
        b.box_at(Vec3::new(cx - 8.2, dy, cz + 8.48), Vec3::new(0.35, 1.7, 0.06), &b.pal.white.clone());
    }
    // Rejilla clara junto a la franja ciega, en la cara que da a la plaza.
    b.grille(&Front { mid: Vec2::new(cx - 9.86, cz + 3.4), width: 4.2, out: Vec2::NEG_X, miter: (0.0, 0.0) }, 43.6);
    // Coronación retranqueada y casetón, como en la foto.
    b.box_at(Vec3::new(cx, 44.4, cz), Vec3::new(19.8, 0.8, 16.8), &iron);
    b.box_at(Vec3::new(cx + 3.0, 45.6, cz - 2.0), Vec3::new(8.0, 1.7, 7.0), &cream);
    // Bloque claro adosado al este, con terrazas.
    let (side_c, side_s) = (Vec2::new(cx + 15.2, cz + 1.0), Vec2::new(11.0, 14.0));
    let (c, size) = hollow(Vec3::new(side_c.x, 13.0, side_c.y), Vec3::new(side_s.x, 26.0, side_s.y), Vec2::NEG_Y);
    b.raised_box(c, size, &cream);
    b.box_at(Vec3::new(side_c.x, 26.2, side_c.y), Vec3::new(10.4, 0.4, 13.4), &iron);
    let look = Look::of_height(FacadeStyle::Moderna, FacadeTone::Blanco, 26.0);
    b.facade(&look, &box_front(side_c, side_s, Side::North), 71);
    for side in [Side::South, Side::East] {
        b.facade_far(&look, &box_front(side_c, side_s, side), 72);
    }
    // Locales de la torre, con toldo y rótulo, y sus terrazas.
    let signs = ["rotulo_cafe", "rotulo_llibreria", "rotulo_forn"].map(|n| b.sign(n));
    for i in 0..3 {
        let x = cx - 4.6 + i as f32 * 5.0;
        let z = cz + 8.32;
        shopfront(b, Vec3::new(x, 0.0, z + 0.08), 4.4, 3.4, 0.0, 1.8, Some([1, 4, 3][i]));
        b.awning(Vec3::new(x, 3.75, z + 0.97), Vec2::new(4.8, 1.9), 0.32, awnings::RED);
        b.panel(Vec3::new(x, 4.55, z + 0.08), 4.2, 0.7, Quat::IDENTITY, &signs[i % signs.len()]);
        terrace(b, x, z + 3.4, 0.0, i % 2 == 0);
    }
}

/// Marquesina de setas Meshy de Nico en una parada: instancia el modelo y
/// deja colisión simple en el plano de postes/paneles (z local ≈ 0), sin
/// cerrar el frente abierto que mira a la calzada.
fn marquesina(b: &mut Builder, x: f32, z: f32, yaw: f32) {
    b.prop(PropKind::Shelter, Vec3::new(x, 0.0, z), 2.8, |b| {
        let rot = Quat::from_rotation_y(yaw);
        b.meshy(
            "marquesina",
            Transform::from_xyz(x, 0.0, z).with_rotation(rot),
            40.0,
        );
        shelter_signs(b, Transform::from_xyz(x, 0.0, z).with_rotation(rot));
        b.collider_rot(Vec3::new(x, 1.1, z), Vec3::new(9.2, 2.2, 0.6), rot);
    });
}

/// Giro determinista por posición, para que las instancias repetidas no
/// se lean como clones alineados.
fn veg_yaw(x: f32, z: f32) -> f32 {
    ((x * 12.9898 + z * 78.233).sin() * 43758.5453).fract() * std::f32::consts::TAU
}

/// Ficus CC0 escaneado (Poly Haven island_tree_01/02/03, tres variantes):
/// tronco y ramas reales con copa de tarjetas de hojas escaneadas, hi
/// ~19,5k tris y lo ~6,9k a partir de 65 m. Escala ~0,88 (copa Ø ~8,5 m,
/// alto ~8 m, como la copa procedural que sustituye); la variante 2 lleva
/// la copa desplazada y se encoge un poco más en planta.
fn ficus(b: &mut Builder, x: f32, z: f32, variant: usize, scale: f32) {
    tree_pit(b, x, z, 1.30);
    b.prop(PropKind::Tree, Vec3::new(x, 0.0, z), 8.0 * scale, |b| {
        b.collider(Vec3::new(x, 1.1, z), Vec3::new(1.0, 2.2, 1.0));
        let v = variant % 3;
        let s = (0.98 + (variant % 4) as f32 * 0.04) * scale;
        let sxz = if v == 2 { s * 0.86 } else { s };
        b.vegetation(
            ["ficus0", "ficus1", "ficus2"][v],
            // Hundido: las raíces del escaneo quedan asentadas (la variante
            // 2 trae raíces rastreras que sin hundir parecen tentáculos).
            Transform::from_xyz(x, if v == 2 { -0.22 } else { -0.05 }, z)
                .with_rotation(Quat::from_rotation_y(veg_yaw(x, z)))
                .with_scale(Vec3::new(sxz, s * 1.04, sxz)),
            65.0,
        );
    });
}

/// Palmera datilera CC0 (Mint): hi 19.602 tris, lo 8.060 a partir de 75 m.
/// El modelo va normalizado a 1 m de alto; se escala a `height` con la
/// copa en proporción (Ø ~0,46·alto·`crown`) y una inclinación leve determinista,
/// girando sobre la base para que siga asentada.
fn palm(b: &mut Builder, x: f32, z: f32, height: f32, crown: f32) {
    tree_pit(b, x, z, 1.05);
    b.prop(PropKind::Tree, Vec3::new(x, 0.0, z), height, |b| {
        b.collider(Vec3::new(x, 1.1, z), Vec3::new(0.8, 2.2, 0.8));
        let yaw = veg_yaw(x, z);
        let lean = 0.03 + ((x + z) * 0.37).sin().abs() * 0.085;
        let rot = Quat::from_rotation_y(yaw) * Quat::from_axis_angle(Vec3::X, lean);
        // Las de copa ancha, como la canaria, llevan el doble de hojas.
        for layer in 0..if crown > 1.2 { 2 } else { 1 } {
            let (turn, tall) = (Quat::from_rotation_y(0.5 * layer as f32), height * (1.0 - 0.03 * layer as f32));
            let wide = height * 0.26 * crown;
            b.vegetation("palmera", Transform::from_xyz(x, -0.03, z).with_rotation(rot * turn).with_scale(Vec3::new(wide, tall, wide)), 75.0);
        }
    });
}

/// Farola Meshy de Nico (7,6 m, brazos en lo alto) en el sitio de la de
/// racimo procedural, con colisión simple del poste.
fn lamp_cluster(b: &mut Builder, x: f32, z: f32) {
    let root = b.prop(PropKind::Lamp, Vec3::new(x, 0.0, z), 7.6, |b| {
        b.meshy("farola", Transform::from_xyz(x, 0.0, z), 30.0);
        b.collider(Vec3::new(x, 1.2, z), Vec3::new(0.45, 2.4, 0.45));
    });
    crate::weather::hang_light(b.commands, root, Vec3::Y * 7.1, 1_500_000.0, 32.0);
}

/// Banco Meshy de Nico (1,9 m, frente a +Z local como el procedural) con
/// colisión simple girada.
fn bench(b: &mut Builder, x: f32, z: f32, yaw_deg: f32) {
    b.prop(PropKind::Bench, Vec3::new(x, 0.0, z), 0.85, |b| {
        let rot = Quat::from_rotation_y(yaw_deg.to_radians());
        b.meshy(
            "banco",
            Transform::from_xyz(x, 0.0, z).with_rotation(rot),
            20.0,
        );
        b.collider_rot(Vec3::new(x, 0.42, z), Vec3::new(1.9, 0.85, 0.8), rot);
    });
}

/// --- Kit modular de la plaza (docs/KIT_MODULAR.md) ---
/// Piezas repetibles propias CC0, instanciadas con malla compartida
/// (`kit_piece`) y colocadas muchas veces con giro/escala leve: la
/// idea Karasukami aplicada sin generar la ciudad con IA — el kit
/// viste la plaza; la planta y las huellas siguen siendo Catastro y
/// la aérea de Nico, no un kit genérico.

/// Caseta blanca con cubierta de teja (foto desde les Avingudes, a la
/// izquierda entre el arbolado).
fn kit_caseta(b: &mut Builder, x: f32, z: f32, yaw: f32) {
    b.prop(PropKind::Shelter, Vec3::new(x, 0.0, z), 4.3, |b| {
        let white = b.pal.white.clone();
        let rot = Quat::from_rotation_y(yaw);
        b.box_rot(Vec3::new(x, 1.45, z), Vec3::new(4.6, 2.9, 3.6), rot, &white);
        b.box_rot(
            Vec3::new(x, 0.25, z),
            Vec3::new(4.9, 0.5, 3.9),
            rot,
            &b.pal.piedra.clone(),
        );
        // Cubierta a dos aguas de teja con alero.
        for sgn in [-1.0f32, 1.0] {
            let (ox, oz) = (sgn * 1.15 * yaw.cos(), -sgn * 1.15 * yaw.sin());
            b.box_rot(
                Vec3::new(x + ox, 3.55, z + oz),
                Vec3::new(3.1, 0.16, 4.3),
                rot * halls::uphill(-sgn * 0.52),
                &b.pal.teja_tex.clone(),
            );
            let slope = rot * halls::uphill(-sgn * 0.52);
            b.box_rot(Vec3::new(x + ox, 3.55, z + oz) - slope * Vec3::Y * 0.092, Vec3::new(3.06, 0.03, 4.26), slope, &b.pal.tablas.clone());
        }
        // Puerta y ventanuco redondo en el frente (+Z local girado).
        let (fx, fz) = (yaw.sin(), yaw.cos());
        b.box_rot(
            Vec3::new(x + fx * 1.84, 1.15, z + fz * 1.84),
            Vec3::new(0.95, 2.1, 0.08),
            rot,
            &b.pal.wood.clone(),
        );
        b.cylinder_rot(
            Vec3::new(x + fx * 1.86, 2.45, z + fz * 1.86),
            0.30,
            0.08,
            rot * Quat::from_rotation_x(std::f32::consts::FRAC_PI_2),
            &b.pal.glass_dark.clone(),
        );
        b.collider_rot(Vec3::new(x, 1.5, z), Vec3::new(4.8, 3.0, 3.8), rot);
    });
}

#[cfg(test)]
mod prism_tests {
    use super::*;

    #[test]
    fn prism_faces_look_the_way_their_normals_say() {
        let square = [(0.0, 0.0), (4.0, 0.0), (4.0, 2.0), (0.0, 2.0)];
        let reversed: Vec<_> = square.iter().rev().copied().collect();
        for pts in [&square[..], &reversed] {
            let mesh = Builder::prism_mesh(pts, 1.0, 0.5);
            let at = |id: bevy::mesh::MeshVertexAttribute| mesh.attribute(id).and_then(|a| a.as_float3()).unwrap().to_vec();
            let (pos, nor) = (at(Mesh::ATTRIBUTE_POSITION), at(Mesh::ATTRIBUTE_NORMAL));
            let idx: Vec<usize> = mesh.indices().unwrap().iter().collect();
            for t in idx.chunks_exact(3) {
                let [a, b, c] = [t[0], t[1], t[2]].map(|i| Vec3::from(pos[i]));
                assert!((b - a).cross(c - a).dot(Vec3::from(nor[t[0]])) > 0.0);
            }
        }
    }
}

#[cfg(test)]
mod obstacle_tests {
    use super::*;
    use city_proto::city::{cities_dir, installed};
    use city_sim::traffic::LaneKind;

    /// La ciudad entera de una vez.
    fn spawn_scenery(
        commands: &mut Commands,
        meshes: &mut Assets<Mesh>,
        materials: &mut Assets<StandardMaterial>,
        assets: &AssetServer,
        city: &City,
    ) -> Vec<(Vec3, Vec3, Quat)> {
        let (mut kit, mut raised) = Kit::new(commands, meshes, materials, assets, city);
        for zone in 0..city.zones.len() {
            let mut work = Work::new(city, zone);
            while !work.step(&mut kit, commands, meshes, materials, assets, city, &mut raised) {}
        }
        raised
    }

    #[derive(Resource)]
    struct Which(City);

    fn build(city: Res<Which>, mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>, assets: Res<AssetServer>, mut out: ResMut<Solids>) {
        out.0 = spawn_scenery(&mut commands, &mut meshes, &mut materials, &assets, &city.0);
    }

    #[derive(Resource, Default)]
    struct Solids(Vec<(Vec3, Vec3, Quat)>);

    fn built(id: &str) -> App {
        built_from(City::load(&cities_dir().join(id)).unwrap())
    }

    fn built_from(city: City) -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default(), bevy::mesh::MeshPlugin, bevy::image::ImagePlugin::default()))
            .init_asset::<StandardMaterial>()
            .init_asset::<bevy::world_serialization::WorldAsset>()
            .init_resource::<Solids>()
            .insert_resource(Which(city))
            .add_systems(Startup, build);
        app.update();
        app
    }

    /// Con `hidden` no se dibujan las calles, y lo demás del distrito sigue en su sitio.
    #[test]
    fn hidden_streets_are_not_drawn() {
        let count = |hidden: bool| {
            let mut city = City::load(&cities_dir().join("ejemplo")).unwrap();
            city.zones.iter_mut().filter_map(|z| z.streets.as_mut()).for_each(|m| m.hidden = hidden);
            let mut app = built_from(city);
            let world = app.world_mut();
            (world.query::<&Mesh3d>().iter(world).count(), world.query::<&Breakable>().iter(world).count())
        };
        let ((seen, props), (left, same)) = (count(false), count(true));
        assert!(left < seen, "con `hidden` hay {left} mallas; sin él, {seen}");
        assert_eq!(props, same);
    }

    /// Nada con choque en el recorrido de los coches: ni edificios, ni
    /// pilares, ni mobiliario. La mediana solo tiene que quedar fuera.
    #[test]
    fn nothing_solid_on_the_lanes() {
        for id in installed() {
            nothing_solid(&id, built(&id));
        }
    }

    /// La ciudad de los puentes se monta entera: tablero, rayas y farolas a su altura, y nada en medio de
    /// los carriles, ni arriba ni abajo.
    #[test]
    fn bridges_are_drawn_where_they_are_stepped_on() {
        let id = "../tools/ciudades/prueba_puentes";
        let mut app = built(id);
        let mut tops = std::collections::BTreeMap::<String, f32>::new();
        let world = app.world_mut();
        let pieces: Vec<(String, Handle<Mesh>)> = world.query::<(&Name, &Mesh3d)>().iter(world).map(|(n, m)| (n.to_string(), m.0.clone())).collect();
        for (name, mesh) in pieces.into_iter().filter(|(n, _)| n.contains("puente")) {
            let mesh = world.resource::<Assets<Mesh>>().get(&mesh).unwrap();
            let top = mesh.attribute(Mesh::ATTRIBUTE_POSITION).unwrap().as_float3().unwrap().iter().map(|p| p[1]).fold(f32::MIN, f32::max);
            tops.entry(name).and_modify(|t| *t = t.max(top)).or_insert(top);
        }
        let near = |name: &str, y: f32| assert!(tops.get(name).is_some_and(|t| (t - y).abs() < 0.02), "{name} a {y}: {tops:?}");
        near("calzada del puente", 4.7 - 0.06);
        near("acera del puente", 4.7);
        near("barandilla del puente", 5.7);
        // Las farolas del puente, de pie en su acera.
        let world = app.world_mut();
        let lamps: Vec<Vec3> = world.query::<(&Breakable, &Transform)>().iter(world).map(|(_, t)| t.translation).collect();
        for (x, z, y) in [(128.0, 58.7, 0.7), (94.0, 187.0, 4.7), (70.0, 150.0, 0.0)] {
            assert!(lamps.iter().any(|p| p.xz().distance(Vec2::new(x, z)) < 0.3 && (p.y - y).abs() < 0.1), "farola en ({x}, {z}) a {y}: {lamps:?}");
        }
        nothing_solid("prueba_puentes", app);
    }

    fn nothing_solid(id: &str, mut app: App) {
        let mut solids: Vec<(String, Vec3, Vec3, Quat)> =
            app.world().resource::<Solids>().0.iter().map(|s| ("fijo".to_string(), s.0, s.1, s.2)).collect();
        let world = app.world_mut();
        for (prop, tf) in world.query::<(&Breakable, &Transform)>().iter(world) {
            solids.extend(prop.boxes.iter().map(|x| (format!("{:?}", prop.kind), tf.translation + x.center, x.size, x.rot)));
        }
        // Cubiertas y toldos van inclinados: cuenta la caja que los encierra.
        for (_, _, size, rot) in solids.iter_mut().filter(|s| (s.3 * Vec3::Y).y < 0.999) {
            let m = Mat3::from_quat(*rot);
            *size = m.x_axis.abs() * size.x + m.y_axis.abs() * size.y + m.z_axis.abs() * size.z;
            *rot = Quat::IDENTITY;
        }
        assert!(solids.len() > 20, "{id} sin montar: {}", solids.len());
        let city = &app.world().resource::<Which>().0;
        let graphs: Vec<LaneGraph> = city.zones.iter().filter(|z| z.is_free()).map(LaneGraph::of).collect();
        let mut bad = std::collections::BTreeSet::new();
        // Los que pasan bajo un puente.
        let under = |g: &LaneGraph, k: usize| city.spans.iter().any(|s| g.runs(s)[k].iter().any(|r| r.1));
        for (lane, under) in graphs.iter().flat_map(|g| g.lanes.iter().enumerate().map(|(k, l)| (l, under(g, k)))) {
            let clear = if lane.kind == LaneKind::Road { 1.0 } else { 0.9 };
            for k in 0..=(lane.length / 0.5) as usize {
                let (p, _) = lane.pose_at(k as f32 * 0.5);
                // Lo que hay encima de un túnel no estorba dentro.
                let floor = if lane.below || under { city.ground_below(p[0], p[1]) } else { city.ground(p[0], p[1]) };
                for (name, c, size, rot) in &solids {
                    let q = rot.inverse() * (Vec3::new(p[0], c.y, p[1]) - *c);
                    let gap = Vec2::new((q.x.abs() - size.x / 2.0).max(0.0), (q.z.abs() - size.z / 2.0).max(0.0));
                    // Ni lo que queda debajo del puente por el que se va.
                    if gap.length() < clear && c.y - size.y / 2.0 < floor + 3.0 && c.y + size.y / 2.0 > floor - 0.2 {
                        bad.insert(format!("{name} en ({:.1}, {:.1}), {:.1} x {:.1}", c.x, c.z, size.x, size.z));
                    }
                }
            }
        }
        assert!(bad.is_empty(), "{id}, en la calzada: {bad:#?}");
    }

    /// Las dos casas del frente sur están huecas: ningún edificio de relleno les ocupa el bajo ni
    /// les tapa el portal.
    #[test]
    fn the_southern_houses_are_free_inside() {
        if !installed().iter().any(|c| c == "palma") {
            return;
        }
        let app = built("palma");
        // Salón, hall y acera del portal de d1_0_m05_14, y bajo de d1_0_m09_14.
        for at in [Vec3::new(349.0, 1.0, 250.5), Vec3::new(346.5, 1.0, 245.0), Vec3::new(350.7, 1.0, 254.2), Vec3::new(415.0, 1.0, 250.0)] {
            for (center, size, rot) in &app.world().resource::<Solids>().0 {
                let q = (rot.inverse() * (at - *center)).abs() - *size / 2.0;
                assert!(q.max_element() > 0.0, "{at} está dentro de un macizo de {size} en {center}");
            }
        }
    }
}
