//! Plaça d'Espanya de Palma (distrito 1), cuarta iteración contra referencias: planta norte-arriba
//! calcada de la aérea cenital de Nico (2026-12-19), sin inventos: Parc de ses
//! Estacions al norte, vías y estación de Sóller a su oeste, abanico del
//! Intermodal y pabellones al sur del parque, les Avingudes en diagonal
//! WNW-ESE, monumento a Jaume I con lámina ovalada al sur de la avenida.
//! Dato propio CC0; referencias visuales de Nico solo como guía, sin texturas
//! copiadas; huellas Catastro CC BY 4.0 en las parcelas (CREDITS.md). Los
//! props con modelo propio de Nico (marquesinas de setas, bancos, farolas,
//! reloj-barómetro, estatua ecuestre y estatua a pie bajo ella) son modelos
//! Meshy suyos, plan Pro con permiso comercial confirmado el 2026-12-19
//! (`assets/meshy/`, no CC0); el
//! resto del mobiliario sigue procedural CC0. La vegetación (ficus,
//! palmeras datileras y setos) es CC0 con detalle real: ficus escaneados
//! Poly Haven, palmera Mint y topiaria procedural con atlas CC0
//! (`assets/vegetation/`, GLB hi/lo instanciados con LOD por distancia).
//! Los setos recortados en fila (anillo del monumento y bordes del
//! parque) son un barrido continuo de perfil redondeado con normales
//! suaves y textura procedural propia de hoja fina salvia
//! (`seto_claro`, tile de 0,9 m), como los de la foto de Nico; las
//! bolas facetadas anteriores se leían como papel arrugado.
//! Materiales héroe (3ª iteración, 2026-12-20): texturas PBR procedurales
//! propias CC0 en `assets/materials/hero/` (albedo+normal+roughness,
//! generadas por `tools/materials/generate_hero.py`): marès y persianas
//! negras del Términus con rótulo, piedra/teja/rótulo de Sóller, celosía
//! y rótulo del Intermodal, crema/balcones/persianas verdes del curvo,
//! celosía vertical oscura y rótulo rojo de la torre, pavimento oscuro
//! con piezas claras, acera gris, césped y roca del monumento. Las UV de
//! cajas y prismas van en metros (1 repetición = 4 m) para que la textura
//! no se estire según el tamaño de la pieza.
//! 4ª iteración (2026-12-20, «todos»): monumento alto y estrecho con
//! lámina oscura alargada, cubiertas variadas con casetones/patios,
//! parque denso con caminos irregulares y zona infantil, pavimento de
//! losas grandes, frente sur continuo y torre dominante, planta baja
//! viva con toldos/rótulos/terrazas, plátanos alineados en Avingudes y
//! luz de tarde cálida (city_app). Límite: el distrito sigue cortando
//! el frente sur y la torre queda junto al borde este.
//! Coordenadas: distrito 1 = x 256..512 (este), z 0..256 (sur).
//! 5ª iteración (2026-12-20, cinco puntos de vista de Nico): kit modular
//! propio CC0 de piezas repetibles instanciadas (macetero negro con
//! ruedas, módulo de seto/buganvilla, parterre de flores rojas,
//! marquesina con banda morada, farola mástil, banco, caseta) aplicado
//! a la plaza sin generar la ciudad con IA ni tocar la fidelidad
//! Catastro (docs/KIT_MODULAR.md); torre oscura de cristal alta con
//! celosía dominando al este, arbolado denso, inscripción y escudo
//! legibles en el monumento y franja roja en la explanada.

use bevy::asset::RenderAssetUsages;
use bevy::image::{ImageAddressMode, ImageFilterMode, ImageLoaderSettings, ImageSampler, ImageSamplerDescriptor};
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;

use crate::breakable::{Breakable, PropBox, PropKind};

#[derive(Component)]
pub struct PlazaPiece;

/// Objeto en construcción: las piezas y cajas que se creen mientras está
/// abierto cuelgan de su raíz.
struct Group {
    root: Entity,
    base: Vec3,
    boxes: Vec<PropBox>,
}

struct Palette {
    cream_dark: Handle<StandardMaterial>,
    sand: Handle<StandardMaterial>,
    asphalt: Handle<StandardMaterial>,
    line_white: Handle<StandardMaterial>,
    line_yellow: Handle<StandardMaterial>,
    stone: Handle<StandardMaterial>,
    iron: Handle<StandardMaterial>,
    wood: Handle<StandardMaterial>,
    soil: Handle<StandardMaterial>,
    hedge: Handle<StandardMaterial>,
    white: Handle<StandardMaterial>,
    ceramic: Handle<StandardMaterial>,
    glass_dark: Handle<StandardMaterial>,
    clock_face: Handle<StandardMaterial>,
    // Materiales héroe texturizados (assets/materials/hero/, CC0 propio).
    mares: Handle<StandardMaterial>,
    piedra: Handle<StandardMaterial>,
    crema_tex: Handle<StandardMaterial>,
    celosia_i: Handle<StandardMaterial>,
    celosia_t: Handle<StandardMaterial>,
    persiana_v: Handle<StandardMaterial>,
    persiana_n: Handle<StandardMaterial>,
    teja_tex: Handle<StandardMaterial>,
    pavimento: Handle<StandardMaterial>,
    acera: Handle<StandardMaterial>,
    cesped: Handle<StandardMaterial>,
    seto_tex: Handle<StandardMaterial>,
    seto_claro: Handle<StandardMaterial>,
    roca_tex: Handle<StandardMaterial>,
    agua_tex: Handle<StandardMaterial>,
    glass_shop: Handle<StandardMaterial>,
    rotulo_terminus: Handle<StandardMaterial>,
    rotulo_soller: Handle<StandardMaterial>,
    rotulo_intermodal: Handle<StandardMaterial>,
    // 4ª iteración contra referencias: cubiertas variadas, toldos,
    // terrazas, parque infantil y arbolado de calle.
    teja_oscura: Handle<StandardMaterial>,
    teja_clara: Handle<StandardMaterial>,
    cubierta_gris: Handle<StandardMaterial>,
    cubierta_marron: Handle<StandardMaterial>,
    crema_oscura: Handle<StandardMaterial>,
    cesped_seco: Handle<StandardMaterial>,
    awning_red: Handle<StandardMaterial>,
    awning_cream: Handle<StandardMaterial>,
    awning_green: Handle<StandardMaterial>,
    terrace_metal: Handle<StandardMaterial>,
    playground_rubber: Handle<StandardMaterial>,
    playground_teal: Handle<StandardMaterial>,
    playground_rust: Handle<StandardMaterial>,
    plane_bark: Handle<StandardMaterial>,
    plane_leaf: Handle<StandardMaterial>,
    rotulo_cafe: Handle<StandardMaterial>,
    rotulo_xurreria: Handle<StandardMaterial>,
    rotulo_forn: Handle<StandardMaterial>,
    rotulo_llibreria: Handle<StandardMaterial>,
    cloud: Handle<StandardMaterial>,
    hoja_platano: Handle<StandardMaterial>,
    // Kit modular (5ª iteración): buganvilla magenta y flor roja sobre la
    // misma hoja fina del seto, macetero negro, banda morada de parada,
    // inscripción/escudo del monumento y franja roja de la explanada.
    buganvilla: Handle<StandardMaterial>,
    flor_roja: Handle<StandardMaterial>,
    macetero: Handle<StandardMaterial>,
    banda_morada: Handle<StandardMaterial>,
    inscripcion: Handle<StandardMaterial>,
    escudo: Handle<StandardMaterial>,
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

struct Builder<'a, 'w, 's> {
    commands: &'a mut Commands<'w, 's>,
    meshes: &'a mut Assets<Mesh>,
    assets: &'a AssetServer,
    pal: Palette,
    raised: Vec<(Vec3, Vec3, Quat)>,
    group: Option<Group>,
    /// Mallas compartidas del kit modular: cada pieza repetible se crea
    /// una vez y se instancia (misma malla + material = instanciado
    /// automático de Bevy), como las piezas de un kit de maqueta.
    kit_meshes: std::collections::HashMap<&'static str, Handle<Mesh>>,
}

impl Builder<'_, '_, '_> {
    /// Construye un objeto rompible con origen en `base`: todo lo que cree
    /// `f` cuelga de una raíz con [`Breakable`].
    fn prop(&mut self, kind: PropKind, base: Vec3, height_m: f32, f: impl FnOnce(&mut Self)) {
        let root = self
            .commands
            .spawn((Name::new(format!("{kind:?}")), Transform::from_translation(base), Visibility::default()))
            .id();
        let outer = self.group.replace(Group { root, base, boxes: Vec::new() });
        f(self);
        let g = std::mem::replace(&mut self.group, outer).expect("grupo abierto");
        self.commands.entity(root).insert(Breakable::new(kind, height_m, g.boxes));
    }

    /// Cuelga `e` del objeto abierto, si lo hay.
    fn adopt(&mut self, e: Entity, mut tf: Transform) {
        if let Some(g) = &self.group {
            tf.translation -= g.base;
            self.commands.entity(e).insert((tf, ChildOf(g.root)));
        }
    }

    fn push_box(&mut self, center: Vec3, size: Vec3, rot: Quat) {
        match &mut self.group {
            Some(g) => g.boxes.push(PropBox { center: center - g.base, size, rot }),
            None => self.raised.push((center, size, rot)),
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
        let (mut pos, mut nor, mut uv, mut idx) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        for (n, o, u, v) in faces {
            let base = pos.len() as u32;
            for (a, b) in [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)] {
                pos.push((o + u * a + v * b).to_array());
                nor.push(n.to_array());
                uv.push([a * u.length() / 4.0, b * v.length() / 4.0]);
            }
            idx.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
        }
        let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, pos);
        mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, nor);
        mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uv);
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
        let e = self.commands.spawn((
            PlazaPiece,
            Mesh3d(self.meshes.add(mesh)),
            MeshMaterial3d(material.clone()),
            tf,
        )).id();
        self.adopt(e, tf);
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

    /// Prisma de planta poligonal (convexa o casi): suelo con forma real, no rejilla.
    fn prism(
        &mut self,
        pts: &[(f32, f32)],
        top: f32,
        thickness: f32,
        material: &Handle<StandardMaterial>,
    ) {
        let n = pts.len();
        let mut pos: Vec<[f32; 3]> = Vec::new();
        let mut nor: Vec<[f32; 3]> = Vec::new();
        let mut idx: Vec<u32> = Vec::new();
        for &(x, z) in pts {
            pos.push([x, top, z]);
            nor.push([0.0, 1.0, 0.0]);
        }
        for &(x, z) in pts {
            pos.push([x, top - thickness, z]);
            nor.push([0.0, -1.0, 0.0]);
        }
        for i in 1..n - 1 {
            idx.extend_from_slice(&[0, i as u32, i as u32 + 1]);
            idx.extend_from_slice(&[n as u32, n as u32 + i as u32 + 1, n as u32 + i as u32]);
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
        self.piece(mesh, material, Transform::default());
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

    fn sphere(
        &mut self,
        center: Vec3,
        radius: f32,
        scale: Vec3,
        material: &Handle<StandardMaterial>,
    ) {
        self.piece(
            Sphere::new(radius).into(),
            material,
            Transform::from_translation(center).with_scale(scale),
        );
    }

    /// Seto recortado como barrido continuo: perfil de cúpula (ancho
    /// `width`, alto `height`) siguiendo la línea central `pts` en
    /// planta, con ondulación suave de alto/ancho, normales suaves por
    /// diferencias finitas y AO de vértice (base en sombra, lomo
    /// claro). Sustituye a las bolas de radio ruidoso y normales
    /// planas, que dominaban el primer plano como papel arrugado
    /// facetado; el anillo entero del monumento son ~2k tris en una
    /// sola malla (antes ~104k en 264 piezas). UV en metros/0,9, el
    /// tile de hoja fina de `seto_claro`; extremos ahusados para que
    /// la fila termine en montículo y no en corte.
    fn hedge_sweep(
        &mut self,
        pts: &[(f32, f32)],
        width: f32,
        height: f32,
        seed: f32,
        material: &Handle<StandardMaterial>,
    ) {
        let n = pts.len();
        if n < 2 {
            return;
        }
        let mut arc = vec![0.0f32; n];
        for i in 1..n {
            arc[i] = arc[i - 1]
                + (pts[i].0 - pts[i - 1].0).hypot(pts[i].1 - pts[i - 1].1);
        }
        let total = arc[n - 1];
        let prof: [f32; 13] = [
            -102.0, -88.0, -72.0, -54.0, -36.0, -18.0, 0.0, 18.0, 36.0, 54.0, 72.0, 88.0,
            102.0,
        ]
        .map(|d: f32| d.to_radians());
        let m = prof.len();
        let mut grid: Vec<Vec3> = Vec::with_capacity(n * m);
        let (mut uv, mut col) = (Vec::with_capacity(n * m), Vec::with_capacity(n * m));
        for i in 0..n {
            let (x, z) = pts[i];
            let (j0, j1) = (i.saturating_sub(1), (i + 1).min(n - 1));
            let (tx, tz) = (pts[j1].0 - pts[j0].0, pts[j1].1 - pts[j0].1);
            let tl = (tx * tx + tz * tz).sqrt().max(1e-4);
            let (nx, nz) = (-tz / tl, tx / tl);
            let s = arc[i];
            let und_h = 1.0 + 0.06 * (s * 0.85 + seed).sin()
                + 0.035 * (s * 2.2 + seed * 1.7).sin();
            let und_w = 1.0 + 0.055 * (s * 0.7 + seed * 2.3).sin();
            let t = (s.min(total - s) / 1.3).clamp(0.0, 1.0);
            let taper = 0.12 + 0.88 * (t * t * (3.0 - 2.0 * t));
            let wob = 0.06 * (s * 1.1 + seed).sin();
            for &phi in &prof {
                // Relieve bajo y suave: rompe el tubo perfecto sin
                // crear facetas (la amplitud es de 3 cm).
                let bump = 0.030 * (s * 3.1 + phi * 2.0 + seed).sin()
                    * (s * 1.9 - phi * 3.0).cos();
                let off = phi.sin() * width * 0.5 * und_w * taper + bump * phi.sin();
                let y = if phi.abs() > std::f32::consts::FRAC_PI_2 {
                    -0.10
                } else {
                    height * und_h * taper * phi.cos().max(0.0).powf(0.75) - 0.06
                        + bump * phi.cos()
                };
                grid.push(Vec3::new(x + nx * (off + wob), y, z + nz * (off + wob)));
                uv.push([s / 0.9, (phi / std::f32::consts::PI + 0.5) * 2.3]);
                let ao = 0.45 + 0.55 * phi.cos().max(0.0).powf(0.6);
                let mot = 0.94 + 0.06 * (s * 2.7 + seed + phi * 3.0).sin();
                let c = ao * mot;
                col.push([c, c, c, 1.0]);
            }
        }
        let mut nor = Vec::with_capacity(n * m);
        for i in 0..n {
            for j in 0..m {
                let d_arc = grid[(i + 1).min(n - 1) * m + j]
                    - grid[i.saturating_sub(1) * m + j];
                let d_prof = grid[i * m + (j + 1).min(m - 1)]
                    - grid[i * m + j.saturating_sub(1)];
                let nn = d_prof.cross(d_arc).normalize_or_zero();
                nor.push(if nn == Vec3::ZERO { Vec3::Y } else { nn }.to_array());
            }
        }
        let mut idx = Vec::with_capacity((n - 1) * (m - 1) * 6);
        for i in 0..n - 1 {
            for j in 0..m - 1 {
                let (a, b) = ((i * m + j) as u32, ((i + 1) * m + j) as u32);
                idx.extend_from_slice(&[a, a + 1, b, b, a + 1, b + 1]);
            }
        }
        let pos: Vec<[f32; 3]> = grid.iter().map(|v| v.to_array()).collect();
        let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, pos);
        mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, nor);
        mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uv);
        mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, col);
        mesh.insert_indices(Indices::U32(idx));
        self.piece(mesh, material, Transform::default());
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

    fn cone(
        &mut self,
        center: Vec3,
        radius: f32,
        height: f32,
        rot: Quat,
        material: &Handle<StandardMaterial>,
    ) {
        self.piece(
            Cone::new(radius, height).into(),
            material,
            Transform::from_translation(center).with_rotation(rot),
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

/// Crea la plaza y devuelve las cajas elevadas (centro, tamaño) para la física.
pub fn spawn_plaza(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    assets: &AssetServer,
) -> Vec<(Vec3, Vec3, Quat)> {
    let pal = Palette {
        cream_dark: mat(materials, 0.40, 0.39, 0.36, 0.95),
        sand: mat(materials, 0.52, 0.46, 0.36, 1.0),
        asphalt: mat(materials, 0.16, 0.16, 0.18, 0.92),
        line_white: mat(materials, 0.92, 0.92, 0.90, 0.8),
        line_yellow: mat(materials, 0.85, 0.68, 0.20, 0.8),
        stone: mat(materials, 0.78, 0.73, 0.63, 0.92),
        iron: mat(materials, 0.16, 0.17, 0.18, 0.6),
        wood: mat(materials, 0.52, 0.36, 0.22, 0.85),
        soil: mat(materials, 0.34, 0.27, 0.19, 1.0),
        hedge: mat(materials, 0.42, 0.52, 0.38, 1.0),
        white: mat(materials, 0.94, 0.94, 0.92, 0.7),
        ceramic: mat(materials, 0.62, 0.44, 0.30, 0.88),
        glass_dark: mat(materials, 0.12, 0.17, 0.21, 0.32),
        clock_face: mat(materials, 0.95, 0.93, 0.86, 0.6),
        mares: tex_mat(materials, assets, "mares", Vec2::ONE, Color::WHITE),
        piedra: tex_mat(materials, assets, "piedra_soller", Vec2::splat(1.6), Color::srgb(0.94, 0.90, 0.84)),
        // Junta de planta cada 3,15 m (tile 4 m × 1/0,63, dos juntas por tile).
        crema_tex: tex_mat(materials, assets, "crema_curvo", Vec2::splat(0.63), Color::srgb(0.99, 0.95, 0.87)),
        celosia_i: tex_mat(materials, assets, "celosia_intermodal", Vec2::ONE, Color::WHITE),
        celosia_t: tex_mat(materials, assets, "celosia_torre", Vec2::splat(0.30), Color::WHITE),
        // Lamas de persiana de ~7 cm (16 por tile × 3,5).
        persiana_v: tex_mat(materials, assets, "persiana_verde", Vec2::splat(3.5), Color::srgb(0.72, 0.84, 0.76)),
        persiana_n: tex_mat(materials, assets, "persiana_negra", Vec2::splat(3.5), Color::WHITE),
        teja_tex: tex_mat(materials, assets, "teja", Vec2::new(1.0, 1.5), Color::srgb(0.80, 0.74, 0.70)),
        pavimento: tex_mat(materials, assets, "pavimento_oscuro", Vec2::splat(0.90), Color::srgb(0.72, 0.72, 0.76)),
        acera: tex_mat(materials, assets, "acera_gris", Vec2::ONE, Color::WHITE),
        cesped: tex_mat(materials, assets, "cesped", Vec2::ONE, Color::srgb(0.52, 0.60, 0.46)),
        // Seto de parque: misma hoja fina que el del monumento, un
        // punto más verde y oscuro. La UV del barrido va en metros/0,9,
        // así que el ritmo es 1 (antes césped a 2x: grano sin hoja).
        seto_tex: tex_mat(materials, assets, "seto_claro", Vec2::ONE, Color::srgb(0.46, 0.66, 0.42)),
        // Seto del monumento (fotos 2026-12-20): verde denso y oscuro,
        // no salvia pálida; la hoja fina sigue a tamaño real (0,9 m).
        seto_claro: tex_mat(materials, assets, "seto_claro", Vec2::ONE, Color::srgb(0.50, 0.72, 0.44)),
        roca_tex: tex_mat(materials, assets, "roca", Vec2::splat(1.4), Color::srgb(1.0, 0.96, 0.88)),
        agua_tex: materials.add(StandardMaterial {
            base_color: Color::srgb(0.03, 0.10, 0.12),
            perceptual_roughness: 0.18,
            reflectance: 0.22,
            cull_mode: None,
            ..default()
        }),
        glass_shop: materials.add(StandardMaterial {
            base_color: Color::srgb(0.10, 0.16, 0.20),
            perceptual_roughness: 0.18,
            metallic: 0.35,
            cull_mode: None,
            ..default()
        }),
        rotulo_terminus: tex_mat(materials, assets, "rotulo_terminus", Vec2::ONE, Color::WHITE),
        rotulo_soller: tex_mat(materials, assets, "rotulo_soller", Vec2::ONE, Color::WHITE),
        rotulo_intermodal: tex_mat(materials, assets, "rotulo_intermodal", Vec2::ONE, Color::WHITE),
        teja_oscura: tex_mat(materials, assets, "teja", Vec2::new(1.0, 1.5), Color::srgb(0.62, 0.56, 0.52)),
        teja_clara: tex_mat(materials, assets, "teja", Vec2::new(1.0, 1.5), Color::srgb(0.94, 0.84, 0.74)),
        cubierta_gris: tex_mat(materials, assets, "acera_gris", Vec2::splat(0.7), Color::srgb(0.62, 0.60, 0.56)),
        cubierta_marron: tex_mat(materials, assets, "teja", Vec2::new(0.8, 1.2), Color::srgb(0.58, 0.48, 0.42)),
        crema_oscura: tex_mat(materials, assets, "crema_curvo", Vec2::splat(0.63), Color::srgb(0.78, 0.70, 0.60)),
        cesped_seco: tex_mat(materials, assets, "cesped", Vec2::ONE, Color::srgb(0.82, 0.76, 0.52)),
        awning_red: mat(materials, 0.52, 0.16, 0.14, 0.9),
        awning_cream: mat(materials, 0.88, 0.82, 0.70, 0.9),
        awning_green: mat(materials, 0.16, 0.34, 0.26, 0.9),
        terrace_metal: mat(materials, 0.28, 0.30, 0.32, 0.55),
        playground_rubber: mat(materials, 0.30, 0.42, 0.42, 1.0),
        playground_teal: mat(materials, 0.20, 0.36, 0.36, 0.85),
        playground_rust: mat(materials, 0.48, 0.30, 0.22, 0.9),
        plane_bark: mat(materials, 0.42, 0.36, 0.30, 1.0),
        plane_leaf: mat(materials, 0.20, 0.29, 0.15, 1.0),
        rotulo_cafe: tex_mat(materials, assets, "rotulo_cafe", Vec2::ONE, Color::WHITE),
        rotulo_xurreria: tex_mat(materials, assets, "rotulo_xurreria", Vec2::ONE, Color::WHITE),
        rotulo_forn: tex_mat(materials, assets, "rotulo_forn", Vec2::ONE, Color::WHITE),
        rotulo_llibreria: tex_mat(materials, assets, "rotulo_llibreria", Vec2::ONE, Color::WHITE),
        cloud: materials.add(StandardMaterial {
            base_color: Color::srgba(1.0, 1.0, 1.0, 0.96),
            base_color_texture: Some(assets.load("materials/hero/nube_albedo.png")),
            alpha_mode: AlphaMode::Blend,
            unlit: true,
            fog_enabled: false,
            cull_mode: None,
            ..default()
        }),
        hoja_platano: tex_mat(materials, assets, "cesped", Vec2::splat(6.0), Color::srgb(0.56, 0.50, 0.34)),
        // Buganvilla magenta y flor roja: la hoja fina del seto teñida,
        // como las manchas de color sobre el verde de las fotos.
        buganvilla: tex_mat(materials, assets, "seto_claro", Vec2::ONE, Color::srgb(0.78, 0.20, 0.52)),
        flor_roja: tex_mat(materials, assets, "seto_claro", Vec2::ONE, Color::srgb(0.92, 0.14, 0.12)),
        macetero: mat(materials, 0.07, 0.07, 0.08, 0.55),
        banda_morada: tex_mat(materials, assets, "banda_morada", Vec2::ONE, Color::WHITE),
        inscripcion: tex_mat(materials, assets, "inscripcion", Vec2::ONE, Color::WHITE),
        escudo: tex_mat(materials, assets, "escudo", Vec2::ONE, Color::WHITE),
        franja_roja: mat(materials, 0.46, 0.20, 0.15, 0.95),
    };
    let mut b = Builder {
        commands,
        meshes,
        assets,
        pal,
        raised: Vec::new(),
        group: None,
        kit_meshes: std::collections::HashMap::new(),
    };
    ground(&mut b);
    clouds(&mut b);
    monument(&mut b);
    landmarks(&mut b);
    planting(&mut b);
    let raised = b.raised;
    // Habitación piloto amueblada (Poly Haven CC0) en la planta baja de
    // d1_0_m05_14, frente sur, y pisos tipo héroe (cocina/baño Quaternius
    // CC0) en el cuadrante que el generador deja libre en planta baja.
    crate::polyhaven::spawn_habitacion_piloto(commands, meshes, materials, assets);
    crate::interior::spawn_pisos_hero(commands, meshes, materials, assets);
    raised
}

/// Nubes blancas de cúmulos (foto de Nico): racimos de esferas aplastadas
/// muy por encima de las cubiertas, sin colisión ni sombra útil.
fn clouds(b: &mut Builder) {
    let cloud = b.pal.cloud.clone();
    // Sprites suaves al este/noreste, donde mira la foto (antes esferas
    // aplastadas que se leían como platillos blancos de cerca).
    for (cx, cy, cz, w, h) in [
        (720.0, 175.0, -120.0, 105.0, 36.0),
        (880.0, 210.0, 30.0, 130.0, 44.0),
        (650.0, 150.0, 120.0, 78.0, 28.0),
        (960.0, 235.0, -200.0, 150.0, 50.0),
        (600.0, 140.0, -240.0, 88.0, 30.0),
        (820.0, 160.0, 240.0, 95.0, 32.0),
        (520.0, 125.0, -340.0, 80.0, 27.0),
    ] {
        b.panel(
            Vec3::new(cx, cy, cz),
            w,
            h,
            Quat::from_rotation_y(-0.72),
            &cloud,
        );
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

/// Suelo según la aérea cenital de Nico (norte arriba): Parc de ses Estacions
/// al norte con dos franjas de césped, vías de Sóller a su oeste, abanico del
/// Intermodal y pabellones al sur del parque, les Avingudes en diagonal
/// WNW-ESE cruzando el centro y jardín del monumento al sur de la avenida.
/// Pavimento de losas grises grandes (fotos a pie), no crema.
fn ground(b: &mut Builder) {
    let cream_dark = b.pal.cream_dark.clone();
    let asphalt = b.pal.asphalt.clone();
    let white = b.pal.line_white.clone();
    let yellow = b.pal.line_yellow.clone();
    let sand = b.pal.sand.clone();
    // 3ª iteración contra la aérea/fotos: pavimento oscuro de losas grandes
    // con piezas claras en las explanadas (antes crema casi blanco), acera
    // gris en paseo y aceras, césped texturizado en las franjas del parque.
    let cream = b.pal.acera.clone();
    let lawn = b.pal.cesped.clone();
    let pavimento = b.pal.pavimento.clone();

    // Base de manzana y calles perimetrales.
    b.slab(256.0, 0.0, 512.0, 256.0, -0.09, 0.05, &cream_dark);
    b.slab(256.0, 0.0, 512.0, 12.0, -0.05, 0.04, &asphalt); // norte
    b.slab(256.0, 0.0, 270.0, 256.0, -0.05, 0.04, &asphalt); // oeste
    b.slab(500.0, 0.0, 512.0, 256.0, -0.05, 0.04, &asphalt); // este
    // Calle N-S al este del parque y de los pabellones.
    b.slab(426.0, 0.0, 438.0, 196.0, -0.05, 0.04, &asphalt);
    // Calle E-W al norte de los pabellones / sur del parque.
    b.slab(340.0, 118.0, 500.0, 128.0, -0.05, 0.04, &asphalt);

    // Parc de ses Estacions: dos franjas de césped N-S, paseo central y
    // caminos diagonales como en la aérea.
    b.slab(378.0, 6.0, 434.0, 100.0, -0.02, 0.04, &sand);
    b.slab(381.0, 10.0, 401.0, 96.0, 0.0, 0.04, &lawn);
    b.slab(411.0, 10.0, 431.0, 96.0, 0.0, 0.04, &lawn);
    b.slab(401.0, 6.0, 411.0, 104.0, 0.01, 0.04, &cream);
    // Caminos irregulares según la aérea: diagonales quebradas y un
    // transversal ondulado, no la X simétrica de la iteración anterior.
    let paths: &[&[(f32, f32)]] = &[
        &[(382.0, 92.0), (390.0, 78.0), (397.0, 68.0), (401.0, 58.0)],
        &[(383.0, 34.0), (392.0, 44.0), (398.0, 56.0), (401.0, 66.0)],
        &[(430.0, 84.0), (422.0, 72.0), (415.0, 64.0), (411.0, 56.0)],
        &[(429.0, 30.0), (421.0, 42.0), (414.0, 52.0), (411.0, 62.0)],
        &[(381.0, 50.0), (392.0, 52.5), (406.0, 51.0), (420.0, 53.5), (431.0, 51.0)],
        &[(384.0, 14.0), (394.0, 24.0), (401.0, 34.0)],
        &[(428.0, 14.0), (419.0, 25.0), (411.0, 36.0)],
    ];
    for path in paths {
        for w in path.windows(2) {
            b.strip(w[0], w[1], 2.4, 0.015, 0.03, &cream);
        }
    }
    // Manchas de césped seco y tierra que rompen el verde plano.
    let seco = b.pal.cesped_seco.clone();
    let soil = b.pal.soil.clone();
    for (pts, m) in [
        (vec![(383.0, 16.0), (397.0, 18.0), (399.0, 30.0), (386.0, 34.0), (382.0, 26.0)], &seco),
        (vec![(414.0, 66.0), (428.0, 68.0), (430.0, 80.0), (418.0, 84.0), (412.0, 76.0)], &seco),
        (vec![(384.0, 72.0), (396.0, 74.0), (398.0, 86.0), (388.0, 92.0), (382.0, 84.0)], &soil),
        (vec![(415.0, 16.0), (427.0, 20.0), (428.0, 32.0), (417.0, 36.0), (412.0, 26.0)], &soil),
    ] {
        b.prism(&pts, 0.008, 0.03, m);
    }
    playground(b);
    // Explanada pavimentada al sur del parque, bajo el abanico y pabellones.
    b.slab(338.0, 96.0, 438.0, 176.0, -0.01, 0.04, &pavimento);
    // Explanada oeste ante el Términus y la estación (antes base desnuda).
    b.slab(270.0, 62.0, 342.0, 120.0, -0.015, 0.04, &pavimento);
    // Plaza pavimentada oeste (frente a la estación) y sur (monumento).
    b.prism(
        &[
            (270.0, 118.0),
            (338.0, 118.0),
            (338.0, 176.0),
            (270.0, 158.0),
        ],
        -0.01,
        0.04,
        &pavimento,
    );
    b.prism(
        &[
            (296.0, 182.0),
            (448.0, 198.0),
            (448.0, 234.0),
            (336.0, 234.0),
            (300.0, 210.0),
        ],
        -0.01,
        0.04,
        &pavimento,
    );
    // Franja roja de ladrillo cruzando la explanada sur en diagonal y
    // bordeando el anillo del monumento (foto de la explanada: losas
    // grises con franja roja en primer plano).
    let franja = b.pal.franja_roja.clone();
    b.strip((338.0, 238.0), (438.0, 226.5), 0.75, 0.015, 0.035, &franja);
    b.strip((342.0, 242.0), (434.0, 231.0), 0.55, 0.015, 0.035, &franja);
    b.strip((352.0, 196.0), (424.0, 196.0), 0.9, 0.015, 0.035, &franja);
    // Bordes de seto recortado en las dos franjas de césped del parque
    // (en la aérea las franjas van delimitadas, no fundidas con el
    // paseo): barrido redondeado, no caja afilada de 84 m. Los tramos
    // se solapan en las esquinas para que el ahusado no deje hueco.
    let seto = b.pal.seto_tex.clone();
    for (k, x) in [380.2f32, 401.8, 410.2, 431.8].into_iter().enumerate() {
        let pts: Vec<(f32, f32)> = (0..=28)
            .map(|i| (x, 8.6 + i as f32 * 3.17))
            .collect();
        b.hedge_sweep(&pts, 0.95, 0.68, 3.1 + k as f32 * 1.37, &seto);
        b.collider(Vec3::new(x, 0.4, 53.0), Vec3::new(1.0, 0.8, 84.0));
    }
    for (k, z) in [9.2f32, 96.8].into_iter().enumerate() {
        for (x0, x1) in [(380.4f32, 401.6f32), (410.4, 431.6)] {
            let pts: Vec<(f32, f32)> = (0..=8)
                .map(|i| (x0 + (x1 - x0) * i as f32 / 8.0, z))
                .collect();
            b.hedge_sweep(&pts, 0.95, 0.68, 5.3 + k as f32 * 2.11, &seto);
        }
    }

    // Les Avingudes en diagonal WNW-ESE con quiebro al este, anchas.
    b.prism(
        &[
            (256.0, 155.0),
            (430.0, 175.0),
            (512.0, 185.0),
            (512.0, 207.0),
            (430.0, 197.0),
            (256.0, 177.0),
        ],
        -0.04,
        0.04,
        &asphalt,
    );
    // Aceras de la avenida.
    b.strip((256.0, 153.0), (430.0, 173.0), 3.4, 0.01, 0.05, &cream);
    b.strip((430.0, 173.0), (512.0, 183.0), 3.4, 0.01, 0.05, &cream);
    b.strip((256.0, 179.0), (430.0, 199.0), 3.4, 0.01, 0.05, &cream);
    b.strip((430.0, 199.0), (512.0, 209.0), 3.4, 0.01, 0.05, &cream);
    // Carriles discontinuos siguiendo la diagonal.
    for i in 0..30 {
        let x = 262.0 + i as f32 * 8.6;
        if x > 506.0 {
            break;
        }
        let zc = if x < 430.0 {
            166.0 + (x - 256.0) * (20.0 / 174.0)
        } else {
            186.0 + (x - 430.0) * (10.0 / 82.0)
        };
        let dz = if x < 430.0 { 1.0 } else { 1.05 };
        for off in [-5.5f32, 0.0, 5.5] {
            let m = if off == 0.0 { &yellow } else { &white };
            b.strip(
                (x, zc + off),
                (x + 3.4, zc + off + dz),
                0.18,
                -0.02,
                0.02,
                m,
            );
        }
    }
    // Pasos de peatones cruzando la avenida (pabellones y monumento).
    for cx in [352.0f32, 406.0, 462.0] {
        let zc = if cx < 430.0 {
            166.0 + (cx - 256.0) * (20.0 / 174.0)
        } else {
            186.0 + (cx - 430.0) * (10.0 / 82.0)
        };
        for i in 0..8 {
            let z = zc - 9.0 + i as f32 * 2.4;
            b.strip((cx - 3.0, z), (cx + 3.0, z + 0.7), 1.0, -0.02, 0.02, &white);
        }
    }
    // Paso sobre la calle E-W en el eje Intermodal–hueco de pabellones (x 412).
    for i in 0..5 {
        let z = 119.0 + i as f32 * 2.2;
        b.strip((409.0, z), (415.0, z), 1.0, -0.02, 0.02, &white);
    }
}

/// Zona infantil al sur de la franja este del parque (aérea: superficie
/// de colores junto al abanico): suelo de caucho apagado, torre con
/// tobogán, columpios y balancines, con valla baja.
fn playground(b: &mut Builder) {
    let rubber = b.pal.playground_rubber.clone();
    let teal = b.pal.playground_teal.clone();
    let rust = b.pal.playground_rust.clone();
    let iron = b.pal.iron.clone();
    let wood = b.pal.wood.clone();
    b.slab(414.0, 82.0, 431.0, 97.0, 0.03, 0.05, &rubber);
    b.slab(414.0, 82.0, 422.5, 97.0, 0.035, 0.05, &rust);
    // Torre con tejadillo y tobogán hacia el sur.
    b.raised_box(Vec3::new(418.0, 0.75, 86.0), Vec3::new(2.2, 1.5, 2.2), &wood);
    b.pyramid(Vec3::new(418.0, 1.5, 86.0), 3.0, 3.0, 1.0, &teal);
    b.box_rot(
        Vec3::new(418.0, 0.75, 89.6),
        Vec3::new(0.8, 0.12, 3.6),
        Quat::from_rotation_x(0.62),
        &rust,
    );
    for dx in [-0.9f32, 0.9] {
        b.cylinder(Vec3::new(418.0 + dx, 0.75, 84.9), 0.06, 1.5, &iron);
    }
    // Columpios: pórtico y dos asientos colgando.
    for dx in [-2.2f32, 2.2] {
        b.limb(Vec3::new(426.5 + dx, 0.0, 84.6), Vec3::new(426.5 + dx * 0.82, 2.5, 86.0), 0.06, &iron);
        b.limb(Vec3::new(426.5 + dx, 0.0, 87.4), Vec3::new(426.5 + dx * 0.82, 2.5, 86.0), 0.06, &iron);
    }
    b.limb(Vec3::new(424.2, 2.5, 86.0), Vec3::new(428.8, 2.5, 86.0), 0.055, &iron);
    for dx in [-1.2f32, 1.2] {
        for s in [-0.22f32, 0.22] {
            b.limb(
                Vec3::new(426.5 + dx + s, 2.5, 86.0),
                Vec3::new(426.5 + dx + s, 0.85, 86.0),
                0.02,
                &iron,
            );
        }
        b.box_at(Vec3::new(426.5 + dx, 0.8, 86.0), Vec3::new(0.62, 0.07, 0.34), &rust);
    }
    b.collider(Vec3::new(426.5, 1.0, 86.0), Vec3::new(4.8, 2.0, 2.6));
    // Balancines de muelle y valla baja perimetral con hueco al paseo.
    for (x, z) in [(416.5, 93.5), (420.5, 94.5), (428.5, 92.5)] {
        b.cylinder(Vec3::new(x, 0.3, z), 0.16, 0.6, &iron);
        b.box_at(Vec3::new(x, 0.72, z), Vec3::new(0.9, 0.16, 0.4), &teal);
        b.collider(Vec3::new(x, 0.45, z), Vec3::new(0.9, 0.9, 0.6));
    }
    for (a, c) in [
        ((414.0, 82.0), (431.0, 82.0)),
        ((431.0, 82.0), (431.0, 97.0)),
        ((431.0, 97.0), (420.0, 97.0)),
    ] {
        b.strip(a, c, 0.08, 0.45, 0.08, &iron);
        b.strip(a, c, 0.06, 0.12, 0.06, &iron);
    }
}

/// Monumento a Jaume I al sur de les Avingudes: pedestal rocoso alto sobre
/// isla, lámina de agua ovalada alrededor, barandilla metálica perimetral,
/// setos recortados y palmeras (foto a pie del monumento).
fn monument(b: &mut Builder) {
    let (cx, cz) = (388.0, 212.0);
    let stone = b.pal.piedra.clone();
    let stone_dark = b.pal.piedra.clone();
    let rock = b.pal.roca_tex.clone();
    let water = b.pal.agua_tex.clone();
    let iron = b.pal.iron.clone();

    // Murete y lámina ovalada alargada (foto: óvalo largo E-W, agua
    // oscura reflectante, sin borde blanco de piscina); isla menor.
    b.prism(
        &ellipse_pts(cx, cz, 16.4, 10.0, 32),
        0.34,
        0.36,
        &stone_dark,
    );
    b.prism(
        &ellipse_pts(cx, cz, 15.9, 9.6, 32),
        0.38,
        0.10,
        &stone,
    );
    b.prism(&ellipse_pts(cx, cz, 15.4, 9.2, 32), 0.40, 0.10, &water);
    b.prism(&ellipse_pts(cx, cz, 6.4, 4.2, 28), 0.58, 0.62, &stone);
    b.prism(&ellipse_pts(cx, cz, 5.9, 3.8, 28), 0.62, 0.10, &b.pal.soil.clone());
    b.collider(Vec3::new(cx, 0.5, cz - 11.0), Vec3::new(35.0, 1.0, 1.2));
    b.collider(Vec3::new(cx, 0.5, cz + 11.0), Vec3::new(35.0, 1.0, 1.2));
    b.collider(Vec3::new(cx - 17.6, 0.5, cz), Vec3::new(1.2, 1.0, 18.0));
    b.collider(Vec3::new(cx + 17.6, 0.5, cz), Vec3::new(1.2, 1.0, 18.0));

    // Pedestal rocoso alto y estrecho (foto: torre de roca de ~8 m con
    // la estatua encima, no montículo bajo con bolas lisas): capas
    // retranqueadas con desplazamiento y bloques angulares adosados.
    let layers = [
        (0.95, 5.6, 4.5, 0.05, 0.08, -0.05),
        (1.90, 4.4, 3.6, -0.08, -0.12, 0.08),
        (2.85, 4.0, 3.3, 0.10, 0.14, 0.03),
        (3.80, 3.6, 3.0, -0.06, -0.09, -0.10),
        (4.75, 3.25, 2.7, 0.08, 0.07, 0.08),
        (5.70, 2.95, 2.45, -0.05, -0.05, -0.03),
        (6.65, 2.7, 2.25, 0.06, 0.04, 0.05),
        (7.55, 2.5, 2.1, -0.04, -0.03, -0.02),
        (8.35, 2.05, 1.70, 0.03, 0.02, 0.03),
    ];
    for (y, sx, sz, yaw, dx, dz) in layers {
        b.box_rot(
            Vec3::new(cx + dx, y, cz + dz),
            Vec3::new(sx, 0.99, sz),
            Quat::from_rotation_y(yaw),
            &rock,
        );
        b.collider(Vec3::new(cx, y, cz), Vec3::new(sx, 0.99, sz));
    }
    // Bloques de roca angulares (cajas giradas en los tres ejes, sin
    // esferas): base ancha y frente sur escalonado como en la foto.
    for (dx, dz, y, sx, sy, sz, yaw, tilt) in [
        (-2.7, -1.7, 0.85, 1.7, 1.1, 1.3, 0.4, 0.18),
        (2.6, -1.8, 1.0, 1.5, 1.3, 1.2, -0.3, -0.12),
        (-2.5, 1.8, 1.15, 1.6, 1.4, 1.25, -0.5, 0.10),
        (2.7, 1.7, 0.8, 1.8, 1.0, 1.35, 0.25, -0.20),
        (-1.9, -1.9, 2.2, 1.25, 1.2, 1.0, 0.7, 0.14),
        (2.0, 1.6, 2.5, 1.15, 1.25, 0.95, -0.6, 0.08),
        (0.2, -2.25, 0.7, 1.5, 0.9, 1.1, 0.15, 0.22),
        (-3.0, 0.1, 1.7, 1.3, 1.5, 1.4, 0.9, -0.10),
        (3.0, -0.2, 2.0, 1.25, 1.6, 1.3, -0.8, 0.12),
        (-1.6, 1.85, 3.4, 1.05, 1.15, 0.9, 0.45, -0.16),
        (1.7, -1.55, 3.9, 0.95, 1.2, 0.85, -0.35, 0.10),
        (-0.9, 1.75, 4.9, 0.9, 1.05, 0.8, 0.6, 0.14),
        (1.25, 1.45, 5.6, 0.8, 1.0, 0.75, -0.5, -0.08),
        (-1.35, -1.3, 5.2, 0.85, 1.1, 0.8, 0.3, 0.18),
        (0.0, 2.15, 1.5, 1.6, 1.2, 1.0, 0.05, 0.24),
    ] {
        b.box_rot(
            Vec3::new(cx + dx, y, cz + dz),
            Vec3::new(sx, sy, sz),
            Quat::from_rotation_y(yaw) * Quat::from_rotation_z(tilt),
            &rock,
        );
    }
    // Bloques extra deterministas pegados a las caras: la torre se lee
    // como roca continua, no como escalera de cajas (foto).
    for k in 0..72 {
        let f = k as f32;
        let y = 0.8 + (f * 0.61803).fract() * 7.6;
        let t = (y - 0.8) / 7.6;
        let hx = 2.45 - t * 1.25;
        let hz = 2.0 - t * 1.0;
        let side = k % 4;
        let along = ((f * 2.39996).sin()) * 0.82;
        let (dx, dz) = match side {
            0 => (along * hx, hz + 0.20),
            1 => (along * hx, -hz - 0.20),
            2 => (hx + 0.20, along * hz),
            _ => (-hx - 0.20, along * hz),
        };
        let sc = 0.45 + ((k * 29) % 7) as f32 * 0.17;
        b.box_rot(
            Vec3::new(cx + dx, y, cz + dz),
            Vec3::new(sc * 1.25, sc, sc),
            Quat::from_rotation_y(f * 0.7) * Quat::from_rotation_z((f * 1.3).sin() * 0.35),
            &rock,
        );
    }
    b.raised_box(Vec3::new(cx, 8.92, cz), Vec3::new(2.8, 0.34, 2.4), &stone);
    // Inscripción en relieve oscuro sobre la roca clara (primer plano
    // de Nico): panel legible en la cara sur, bajo la ecuestre y sobre
    // la estatua a pie, y repetida al norte hacia les Avingudes.
    let inscripcion = b.pal.inscripcion.clone();
    for sgn in [1.0f32, -1.0] {
        b.box_at(
            Vec3::new(cx, 7.05, cz + sgn * 1.42),
            Vec3::new(2.65, 2.05, 0.55),
            &rock,
        );
    }
    b.panel(
        Vec3::new(cx, 7.05, cz + 1.72),
        2.45,
        1.85,
        Quat::IDENTITY,
        &inscripcion,
    );
    b.panel(
        Vec3::new(cx, 7.05, cz - 1.72),
        2.45,
        1.85,
        Quat::from_rotation_y(std::f32::consts::PI),
        &inscripcion,
    );
    // Escudo azulado de bronce en las caras este y oeste (foto de
    // frente y primer plano: escudo oscuro sobre la roca).
    let escudo = b.pal.escudo.clone();
    b.panel(
        Vec3::new(cx + 1.62, 5.9, cz),
        1.05,
        1.45,
        Quat::from_rotation_y(std::f32::consts::FRAC_PI_2),
        &escudo,
    );
    b.panel(
        Vec3::new(cx - 1.62, 5.9, cz),
        1.05,
        1.45,
        Quat::from_rotation_y(-std::f32::consts::FRAC_PI_2),
        &escudo,
    );
    b.box_at(
        Vec3::new(cx + 0.85, 5.35, cz + 1.50),
        Vec3::new(1.25, 1.60, 0.45),
        &rock,
    );
    b.panel(
        Vec3::new(cx + 0.85, 5.35, cz + 1.74),
        1.05,
        1.40,
        Quat::IDENTITY,
        &escudo,
    );
    // Estatua ecuestre Meshy de Nico sobre el plinto, mirando al
    // oeste-suroeste como la procedural que sustituye. El modelo trae el
    // caballo en diagonal (cabeza hacia +X/−Z); el giro lo deja en su sitio
    // a escala nativa (4,6 m de alto, huella 3,76 × 2,01 m sobre el plinto
    // de 3,9 × 3,2 m).
    // Colisión propia: antes los misiles la atravesaban.
    b.prop(PropKind::Statue, Vec3::new(cx, 9.09, cz), 4.6, |b| {
        let rot = Quat::from_rotation_y(2.25);
        b.meshy("estatua", Transform::from_xyz(cx, 9.09, cz).with_rotation(rot), 60.0);
        b.collider_rot(Vec3::new(cx, 9.09 + 1.5, cz), Vec3::new(3.2, 3.0, 1.1), rot);
        b.collider_rot(Vec3::new(cx, 9.09 + 3.7, cz), Vec3::new(1.0, 1.7, 0.9), rot);
    });
    // Estatua a pie (Laurel Bearer, Meshy de Nico) bajo la ecuestre, en
    // la cara sur como en la foto: base de roca sobre un saliente a
    // 3,05 m, punta del laurel a 6,55 m bajo la inscripción, frente a
    // +Z con el brazo alzado a -X (oeste, como en la foto) y el cuerpo
    // ligeramente al este del eje. Sustituye al almogàver procedural.
    b.box_rot(
        Vec3::new(cx + 0.15, 3.02, cz + 1.72),
        Vec3::new(2.3, 0.85, 1.7),
        Quat::from_rotation_y(0.06) * Quat::from_rotation_z(0.03),
        &rock,
    );
    b.box_rot(
        Vec3::new(cx - 0.75, 2.62, cz + 1.98),
        Vec3::new(1.1, 0.8, 1.1),
        Quat::from_rotation_y(-0.4) * Quat::from_rotation_z(-0.12),
        &rock,
    );
    b.prop(PropKind::Statue, Vec3::new(cx - 0.60, 3.30, cz + 2.25), 3.3, |b| {
        b.meshy(
            "laurel",
            Transform::from_xyz(cx - 0.60, 3.30, cz + 2.25)
                .with_rotation(Quat::from_rotation_y(-0.38))
                .with_scale(Vec3::splat(1.18)),
            40.0,
        );
        b.collider(
            Vec3::new(cx + 0.15, 5.1, cz + 1.78),
            Vec3::new(1.7, 3.5, 1.0),
        );
    });

    // Barandilla metálica alrededor de la lámina: postes y dos raíles
    // siguiendo el óvalo.
    let ring = ellipse_pts(cx, cz, 17.6, 11.2, 36);
    for i in 0..ring.len() {
        let (x, z) = ring[i];
        let (nx, nz) = ring[(i + 1) % ring.len()];
        b.cylinder(Vec3::new(x, 0.55, z), 0.045, 1.1, &iron);
        for y in [0.62f32, 1.08] {
            b.limb(Vec3::new(x, y, z), Vec3::new(nx, y, nz), 0.035, &iron);
        }
    }
    // Seto claro recortado en anillo exterior (foto: montículo
    // grisáceo continuo pegado a la lámina, hoja fina y densa, no
    // bolas verdes oscuras): un solo barrido de perfil redondeado
    // siguiendo el óvalo, con hueco de acceso al norte. Ancho 2,05 m
    // y alto 0,84 m como el macizo de la foto; los colisionadores
    // siguen siendo cajas por tramo.
    let seto_claro = b.pal.seto_claro.clone();
    let mut ring_pts: Vec<(f32, f32)> = Vec::new();
    let mut a = std::f32::consts::TAU - 0.848;
    while a < std::f32::consts::TAU + std::f32::consts::PI + 0.848 {
        ring_pts.push((cx + 21.3 * a.cos(), cz + 14.0 * a.sin()));
        a += 0.055;
    }
    b.hedge_sweep(&ring_pts, 2.45, 1.18, 1.7, &seto_claro);
    // Módulos de buganvilla magenta sobre el anillo (fotos de frente y
    // explanada: manchas magenta densas sobre el verde) y bolas de
    // topiaria oscura tras el anillo, pegadas a la lámina.
    for i in 0..46 {
        let a = i as f32 * std::f32::consts::TAU / 46.0;
        if a.sin() < -0.80 {
            continue; // hueco de acceso norte
        }
        let (x, z) = (cx + 21.3 * a.cos(), cz + 14.0 * a.sin());
        if i % 2 == 0 {
            kit_bougainvillea(b, x, 0.86, z, 0.80 + ((i * 37) % 3) as f32 * 0.20);
        }
        if i % 3 == 0 {
            let (tx, tz) = (cx + 18.6 * a.cos(), cz + 12.1 * a.sin());
            kit_topiary(b, tx, tz, 0.95 + ((i * 29) % 3) as f32 * 0.16);
        }
    }
    // Parterre circular de flores rojas y gramíneas en el arco sureste
    // exterior del anillo (foto de las marquesinas).
    kit_flower_parterre(b, cx, cz);
    for i in 0..44 {
        let a = i as f32 * std::f32::consts::TAU / 44.0;
        if a.sin() < -0.75 {
            continue; // hueco de acceso norte
        }
        let (x, z) = (cx + 21.3 * a.cos(), cz + 14.0 * a.sin());
        b.collider(Vec3::new(x, 0.45, z), Vec3::new(3.2, 0.9, 2.1));
    }
}

fn landmarks(b: &mut Builder) {
    block_fillers(b);
    terminus_facade(b);
    intermodal_fan(b, 406.0, 104.0);
    pavilions(b);
    soller_station(b);
    curved_building(b, 316.0, 198.0);
    louver_tower(b, 478.0, 214.0);
    // Reloj-barómetro Meshy de Nico en la explanada al oeste de la parcela
    // este: su sitio procedural (444, 152) cae dentro del edificio de la
    // parcela y el modelo quedaba empotrado en la fachada (verificado en
    // captura aérea). Base escalonada de ~3 × 3 m y 4,8 m de alto, con
    // colisión de base y columna.
    b.prop(PropKind::Clock, Vec3::new(430.0, 0.0, 161.0), 4.8, |b| {
        b.meshy("reloj", Transform::from_xyz(430.0, 0.0, 161.0), 60.0);
        b.collider(Vec3::new(430.0, 0.5, 161.0), Vec3::new(2.8, 1.0, 2.8));
        b.collider(Vec3::new(430.0, 2.4, 161.0), Vec3::new(0.9, 3.8, 0.9));
    });
    kiosk(b, 432.0, 206.0);
    // Marquesinas de setas Meshy de Nico en las paradas de les Avingudes
    // (9,6 m, con tótem en un extremo): las del norte a 13 m del eje (antes
    // caían dentro de la calzada, sobre los carriles sentido oeste) y las
    // del sur giradas π para abrir hacia la calzada, no de espaldas a ella.
    // El frente abierto del modelo mira a +Z local.
    for (x, z, yaw) in [
        (348.0, 163.5, 0.115f32),
        (420.0, 171.0, 0.115),
        (372.0, 192.0, 0.115 + std::f32::consts::PI),
        (452.0, 201.5, 0.12 + std::f32::consts::PI),
        (330.0, 161.8, 0.115),
    ] {
        marquesina(b, x, z, yaw);
    }
    south_frontage(b);
    // Kit modular aplicado (docs/KIT_MODULAR.md): fila de maceteros
    // negros con ruedas en la explanada sur y este del anillo, como
    // en las fotos de frente y explanada.
    for (i, x) in [352.0f32, 361.0, 370.0, 406.0, 415.0, 424.0]
        .into_iter()
        .enumerate()
    {
        kit_planter(b, x, 228.3, i as f32 * 0.7, i % 2 == 0);
    }
    for (i, (x, z)) in [(430.0f32, 222.0f32), (436.0, 213.0), (346.0, 220.0), (342.0, 209.0)]
        .into_iter()
        .enumerate()
    {
        kit_planter(b, x, z, 1.1 + i as f32 * 0.9, i % 2 == 1);
    }
    // Farolas mástil altas junto al monumento y en la explanada.
    for (x, z) in [(414.0f32, 200.0f32), (362.0, 202.0), (428.0, 230.0), (348.0, 232.0)] {
        kit_mast_lamp(b, x, z);
    }
    // Caseta blanca de teja al noroeste, entre el arbolado de la
    // avenida (foto desde les Avingudes).
    kit_caseta(b, 358.0, 156.5, 0.12);
    street_props(b);
}

/// Fachada héroe del Hostal Términus sobre su huella Catastro (parcela
/// d1_0_m01_01, centro 304,48; volumen industrial de 1913, frente sur en
/// z≈58,4, x 274..311, 4,0+3,4 m): revestimiento de marès con huecos de
/// persiana negra, bajos de cafetería acristalados y rótulo legible. Es
/// revestimiento de plaza, no geometría de parcela: si la parcela se
/// destruye, el revestimiento queda (como el resto de hitos de plaza).
fn terminus_facade(b: &mut Builder) {
    let mares = b.pal.mares.clone();
    let persiana = b.pal.persiana_n.clone();
    let glass = b.pal.glass_shop.clone();
    let white = b.pal.white.clone();
    let (x0, x1, z) = (274.5f32, 311.0f32, 58.66f32);
    let cx = (x0 + x1) / 2.0;
    b.box_at(Vec3::new(cx, 3.7, z), Vec3::new(x1 - x0, 7.4, 0.12), &mares);
    // Zócalo y cornisa.
    b.box_at(Vec3::new(cx, 0.35, z + 0.05), Vec3::new(x1 - x0, 0.7, 0.2), &b.pal.piedra.clone());
    b.box_at(Vec3::new(cx, 7.52, z + 0.08), Vec3::new(x1 - x0 + 0.4, 0.28, 0.34), &white);
    for i in 0..10 {
        let x = x0 + 2.2 + i as f32 * 3.55;
        // Bajo de cafetería: escaparate alto con marco.
        b.box_at(Vec3::new(x, 1.95, z + 0.09), Vec3::new(2.5, 3.3, 0.08), &white);
        b.box_at(Vec3::new(x, 1.95, z + 0.14), Vec3::new(2.25, 3.05, 0.08), &glass);
        // Planta alta: ventana con persianas negras a los lados.
        b.box_at(Vec3::new(x, 5.85, z + 0.09), Vec3::new(1.7, 2.3, 0.08), &white);
        b.box_at(Vec3::new(x, 5.85, z + 0.14), Vec3::new(1.1, 2.05, 0.08), &glass);
        for sgn in [-1.0f32, 1.0] {
            b.box_at(
                Vec3::new(x + sgn * 0.85, 5.85, z + 0.13),
                Vec3::new(0.55, 2.05, 0.07),
                &persiana,
            );
        }
        b.box_at(Vec3::new(x, 4.62, z + 0.16), Vec3::new(2.0, 0.14, 0.3), &white);
    }
    // Toldos rojos sobre la cafetería y terraza en la explanada.
    for i in 0..10 {
        let x = x0 + 2.2 + i as f32 * 3.55;
        b.box_rot(
            Vec3::new(x, 3.85, z + 0.95),
            Vec3::new(2.9, 0.10, 1.9),
            Quat::from_rotation_x(0.34),
            &b.pal.awning_red.clone(),
        );
    }
    for x in [284.0f32, 293.0, 302.0] {
        terrace(b, x, 63.5, 0.0, true);
    }
    // Rótulo entre plantas, sin deformar (16 × 1,9 m, proporción del mapa).
    let rotulo = b.pal.rotulo_terminus.clone();
    b.panel(Vec3::new(cx, 4.28, z + 0.22), 15.0, 1.55, Quat::IDENTITY, &rotulo);
}

/// Masa de manzana de relleno (declarada: sin parcela ni interior) para que
/// las manzanas del borde tengan la densidad que se ve en la aérea: bloques
/// perimetrales con patio, cubiertas de teja y grises. No sustituye a las
/// parcelas Catastro, que quedan delante.
fn block_fillers(b: &mut Builder) {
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
    let glass = b.pal.glass_dark.clone();
    let soil = b.pal.soil.clone();
    // (centro x, z, ancho, fondo, alto, teja). Sin relleno al sur del
    // Términus ni al oeste de la estación: en la aérea es explanada abierta
    // y los rellenos tapaban la fachada héroe (3ª iteración). La segunda
    // fila sur (z 250) cierra el frente continuo tras las parcelas.
    for (idx, (x, z, w, d, h, roof)) in [
        (306.0, 22.0, 62.0, 14.0, 15.0, true),   // NW norte
        (470.0, 26.0, 52.0, 18.0, 16.0, true),   // NE norte
        (470.0, 82.0, 52.0, 16.0, 14.0, false),  // NE sur
        (446.0, 56.0, 12.0, 44.0, 15.0, true),   // NE oeste
        (494.0, 56.0, 12.0, 44.0, 17.0, false),  // NE este
        (482.0, 140.0, 30.0, 26.0, 15.0, true),  // este, sobre pabellones
        (286.0, 140.0, 22.0, 18.0, 12.0, true),  // oeste
        (306.0, 246.0, 58.0, 14.0, 16.0, false), // sur oeste
        (462.0, 244.0, 64.0, 16.0, 17.0, true),  // sur este
        (383.0, 250.0, 92.0, 10.0, 19.0, false), // segunda fila sur
    ]
    .into_iter()
    .enumerate()
    {
        let facade = &facades[idx % facades.len()];
        let r = if roof {
            &roofs[idx % roofs.len()]
        } else {
            &roofs[(idx + 2) % roofs.len()]
        };
        b.raised_box(Vec3::new(x, h / 2.0, z), Vec3::new(w, h, d), facade);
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
        // Ritmo de huecos en la cara sur, plantas según altura.
        let n = (w / 4.0) as usize;
        let floors = ((h - 3.0) / 3.4) as usize;
        for i in 0..n {
            let wx = x - w / 2.0 + 2.5 + i as f32 * 4.0;
            for f in 0..floors {
                b.box_at(
                    Vec3::new(wx, 3.2 + f as f32 * 3.4, z + d / 2.0 + 0.06),
                    Vec3::new(1.5, 2.0, 0.1),
                    &glass,
                );
            }
        }
    }
}

/// Gran marquesina en abanico del Intermodal al sur del parque: cubierta
/// semicircular con nervios radiales sobre pilares, boca de acceso acristalada.
fn intermodal_fan(b: &mut Builder, cx: f32, cz: f32) {
    let white = b.pal.white.clone();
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
    for i in 0..7 {
        b.box_at(
            Vec3::new(cx - 12.0 + i as f32 * 4.0, 1.25, cz + 10.06),
            Vec3::new(0.22, 2.3, 0.12),
            &white,
        );
    }
    b.box_at(Vec3::new(cx, 3.05, cz + 9.6), Vec3::new(26.0, 1.7, 0.9), &celosia);
    let rotulo = b.pal.rotulo_intermodal.clone();
    b.panel(Vec3::new(cx + 5.0, 5.5, cz + 10.1), 15.0, 1.9, Quat::IDENTITY, &rotulo);
    // Cubierta: sector de elipse (mitad sur) a 6,5 m, con borde cerámico.
    let mut pts = vec![(cx - 30.0, cz - 4.0), (cx + 30.0, cz - 4.0)];
    for i in 0..=20 {
        let a = i as f32 * std::f32::consts::PI / 20.0;
        pts.push((cx + 30.0 * a.cos(), cz - 4.0 + 24.0 * a.sin()));
    }
    b.prism(&pts, 6.7, 0.35, &celosia);
    // Nervios radiales y pilares perimetrales.
    for i in 0..=12 {
        let a = i as f32 * std::f32::consts::PI / 12.0;
        let (ex, ez) = (cx + 30.0 * a.cos(), cz - 4.0 + 24.0 * a.sin());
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
                (cx + 30.0 * r * a.cos(), cz - 4.0 + 24.0 * r * a.sin())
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

/// Pabellones al sur del abanico: tres de teja orientados N-S y uno gris,
/// como se ven en la aérea entre la marquesina y les Avingudes.
fn pavilions(b: &mut Builder) {
    let stone = b.pal.piedra.clone();
    let terracotta = b.pal.teja_tex.clone();
    let glass = b.pal.glass_shop.clone();
    for x in [382.0f32, 402.0, 422.0].iter() {
        // Los tres con teja, como en la aérea (antes el tercero iba gris).
        let roof = &terracotta;
        b.raised_box(
            Vec3::new(*x, 2.1, 140.0),
            Vec3::new(11.0, 4.2, 19.0),
            &stone,
        );
        for s in [-1.0f32, 1.0] {
            b.box_rot(
                Vec3::new(x + s * 2.9, 5.15, 140.0),
                Vec3::new(6.8, 0.26, 20.4),
                Quat::from_rotation_z(-s * 0.42),
                roof,
            );
        }
        b.box_at(Vec3::new(*x, 6.35, 140.0), Vec3::new(0.7, 0.3, 20.4), roof);
        // Local al sur: rótulo propio, toldo y terraza.
        let signs = [
            b.pal.rotulo_cafe.clone(),
            b.pal.rotulo_forn.clone(),
            b.pal.rotulo_llibreria.clone(),
        ];
        let si = ((*x as usize) / 20) % signs.len();
        b.panel(
            Vec3::new(*x, 3.85, 149.62),
            6.4,
            1.05,
            Quat::IDENTITY,
            &signs[si],
        );
        let awning = if si == 1 {
            b.pal.awning_green.clone()
        } else {
            b.pal.awning_red.clone()
        };
        b.box_rot(
            Vec3::new(*x, 3.15, 150.55),
            Vec3::new(8.6, 0.10, 2.0),
            Quat::from_rotation_x(0.32),
            &awning,
        );
        terrace(b, *x - 2.2, 153.2, 0.0, true);
        terrace(b, *x + 2.2, 153.2, 0.0, false);
        for dz in [-6.0f32, 0.0, 6.0] {
            for sgn in [-1.0f32, 1.0] {
                b.box_at(
                    Vec3::new(x + sgn * 5.52, 1.9, 140.0 + dz),
                    Vec3::new(0.08, 2.85, 3.65),
                    &b.pal.white.clone(),
                );
                b.box_at(
                    Vec3::new(x + sgn * 5.57, 1.9, 140.0 + dz),
                    Vec3::new(0.07, 2.6, 3.4),
                    &glass,
                );
            }
        }
    }
}

/// Estación de Sóller al oeste del parque: edificio largo N-S de piedra con
/// cubierta de teja, andén y vías en superficie convergiendo hacia el sur.
fn soller_station(b: &mut Builder) {
    let stone = b.pal.piedra.clone();
    let stone_dark = b.pal.piedra.clone();
    let terracotta = b.pal.teja_tex.clone();
    let glass = b.pal.glass_shop.clone();
    let iron = b.pal.iron.clone();
    let wood = b.pal.wood.clone();
    let (x, z) = (352.0, 64.0);
    b.raised_box(Vec3::new(x, 3.4, z), Vec3::new(14.0, 6.8, 72.0), &stone);
    b.box_at(
        Vec3::new(x + 7.06, 1.0, z),
        Vec3::new(0.12, 2.0, 72.0),
        &stone_dark,
    );
    let trim = b.pal.white.clone();
    for i in 0..11 {
        let az = z - 30.0 + i as f32 * 6.0;
        // Marco claro retranqueado tras cada hueco de andén.
        b.box_at(Vec3::new(x + 7.04, 2.2, az), Vec3::new(0.1, 3.9, 3.1), &trim);
        b.box_at(
            Vec3::new(x + 7.10, 2.2, az),
            Vec3::new(0.14, 3.6, 2.8),
            &glass,
        );
        b.box_at(
            Vec3::new(x + 7.08, 5.6, az),
            Vec3::new(0.14, 1.9, 1.8),
            &glass,
        );
        b.box_at(
            Vec3::new(x - 7.08, 2.6, az),
            Vec3::new(0.14, 3.2, 2.6),
            &glass,
        );
    }
    for s in [-1.0f32, 1.0] {
        b.box_rot(
            Vec3::new(x + s * 3.4, 8.15, z),
            Vec3::new(8.2, 0.28, 74.0),
            Quat::from_rotation_z(-s * 0.42),
            &terracotta,
        );
    }
    b.box_at(
        Vec3::new(x, 9.55, z),
        Vec3::new(0.8, 0.35, 74.0),
        &terracotta,
    );
    // Andén cubierto al este, junto a las vías.
    b.raised_box(
        Vec3::new(364.0, 0.28, 64.0),
        Vec3::new(7.0, 0.56, 76.0),
        &stone_dark,
    );
    for i in 0..12 {
        let pz = 30.0 + i as f32 * 6.2;
        b.cylinder(Vec3::new(366.5, 2.6, pz), 0.11, 4.2, &iron);
        b.collider(Vec3::new(366.5, 1.2, pz), Vec3::new(0.35, 2.4, 0.35));
    }
    b.box_rot(
        Vec3::new(363.5, 4.95, 64.0),
        Vec3::new(8.6, 0.18, 78.0),
        Quat::from_rotation_z(0.14),
        &terracotta,
    );
    // Rótulo en el canto de la marquesina del andén, hacia vías y parque.
    let rotulo = b.pal.rotulo_soller.clone();
    b.panel(
        Vec3::new(367.95, 4.12, 64.0),
        19.0,
        1.55,
        Quat::from_rotation_y(std::f32::consts::FRAC_PI_2),
        &rotulo,
    );
    // Vías: tres vías N-S al oeste del parque que convergen al sur.
    for (x0, x1) in [(370.0f32, 368.0f32), (374.5, 371.5), (379.0, 375.0)] {
        let (a, c) = ((x0, -2.0f32), (x1, 122.0f32));
        b.strip(a, c, 3.2, 0.02, 0.06, &stone_dark);
        let mut t = 2.0f32;
        while t < 120.0 {
            let cx = x0 + (x1 - x0) * t / 124.0;
            b.strip((cx - 1.15, t), (cx + 1.15, t), 0.42, 0.07, 0.07, &wood);
            t += 1.7;
        }
        for s in [-0.72f32, 0.72] {
            b.strip((x0 + s, -2.0), (x1 + s, 122.0), 0.14, 0.14, 0.10, &iron);
        }
    }
}

/// Edificio curvo de esquina con balcones (foto a pie): frente en arco de
/// cinco plantas, crema, con balcones corridos y locales en planta baja.
fn curved_building(b: &mut Builder, cx: f32, cz: f32) {
    let cream = b.pal.crema_tex.clone();
    let stone_dark = b.pal.piedra.clone();
    let glass = b.pal.glass_shop.clone();
    let persiana = b.pal.persiana_v.clone();
    let barandilla = b.pal.celosia_t.clone();
    let iron = b.pal.iron.clone();
    let white = b.pal.white.clone();
    // Arco mirando al noreste (hacia la plaza y el monumento).
    for i in 0..9 {
        let a = -0.85 + i as f32 * 0.2125; // ángulo desde el eje +x/+z
        let (dx, dz) = (a.cos(), a.sin());
        let (px, pz) = (cx + 12.0 * dx, cz + 12.0 * dz);
        let rot = Quat::from_rotation_y(-a);
        b.box_rot(
            Vec3::new(px, 8.25, pz),
            Vec3::new(12.0, 16.5, 4.6),
            rot,
            &cream,
        );
        b.collider(Vec3::new(px, 4.0, pz), Vec3::new(5.0, 8.0, 7.0));
        b.box_rot(
            Vec3::new(px, 16.65, pz),
            Vec3::new(11.0, 0.3, 4.4),
            rot,
            &b.pal.cubierta_gris.clone(),
        );
        for f in 0..5 {
            let y = 2.2 + f as f32 * 3.15;
            let (fx, fz) = (cx + 18.15 * dx, cz + 18.15 * dz);
            b.box_rot(
                Vec3::new(fx, y, fz),
                Vec3::new(0.12, 2.15, 1.7),
                rot,
                &glass,
            );
            if f > 0 {
                // Persianas verdes abiertas a los lados (foto a pie).
                for sgn in [-1.0f32, 1.0] {
                    let (tx, tz) = (-dz * sgn, dx * sgn);
                    b.box_rot(
                        Vec3::new(fx + tx * 1.18, y, fz + tz * 1.18),
                        Vec3::new(0.1, 2.15, 0.62),
                        rot,
                        &persiana,
                    );
                }
            }
            if f > 0 {
                let (bx, bz) = (cx + 18.65 * dx, cz + 18.65 * dz);
                b.box_rot(
                    Vec3::new(bx, y - 1.18, bz),
                    Vec3::new(1.1, 0.14, 2.6),
                    rot,
                    &stone_dark,
                );
                b.box_rot(
                    Vec3::new(cx + 19.12 * dx, y - 0.62, cz + 19.12 * dz),
                    Vec3::new(0.06, 0.06, 2.6),
                    rot,
                    &iron,
                );
                // Frente de barandilla oscura bajo el pasamanos.
                b.box_rot(
                    Vec3::new(cx + 19.10 * dx, y - 0.92, cz + 19.10 * dz),
                    Vec3::new(0.05, 0.52, 2.6),
                    rot,
                    &barandilla,
                );
            } else {
                // Bajos comerciales vivos: toldo rojo/crema alterno,
                // rótulo propio legible y terraza en los segmentos
                // centrales del arco (foto del curvo).
                let (tx, tz) = (cx + 18.7 * dx, cz + 18.7 * dz);
                let awning = if i % 2 == 0 {
                    b.pal.awning_red.clone()
                } else {
                    b.pal.awning_cream.clone()
                };
                b.box_rot(
                    Vec3::new(tx, 3.2, tz),
                    Vec3::new(1.7, 0.12, 3.2),
                    rot * Quat::from_rotation_z(0.30),
                    &awning,
                );
                let signs = [
                    b.pal.rotulo_cafe.clone(),
                    b.pal.rotulo_forn.clone(),
                    b.pal.rotulo_llibreria.clone(),
                ];
                b.panel(
                    Vec3::new(cx + 18.28 * dx, 3.95, cz + 18.28 * dz),
                    3.1,
                    0.72,
                    Quat::from_rotation_y(std::f32::consts::FRAC_PI_2 - a),
                    &signs[i % signs.len()],
                );
                if [2usize, 4, 6].contains(&i) {
                    terrace(b, cx + 22.3 * dx, cz + 22.3 * dz, a, i == 4);
                }
            }
        }
        // Cornisa.
        b.box_rot(
            Vec3::new(cx + 18.3 * dx, 16.65, cz + 18.3 * dz),
            Vec3::new(0.7, 0.35, 4.6),
            rot,
            &white,
        );
        // Balaustrada blanca de azotea con pináculos (foto: el curvo se
        // reconoce por la baranda clara y los remates sobre la cornisa).
        let (tx, tz) = (-dz, dx);
        for k in -2..=2 {
            let off = k as f32 * 1.05;
            b.cylinder(
                Vec3::new(cx + 18.45 * dx + tx * off, 17.15, cz + 18.45 * dz + tz * off),
                0.055,
                0.72,
                &white,
            );
        }
        b.box_rot(
            Vec3::new(cx + 18.45 * dx, 17.55, cz + 18.45 * dz),
            Vec3::new(0.16, 0.12, 4.7),
            rot,
            &white,
        );
        b.box_rot(
            Vec3::new(cx + 18.45 * dx, 16.86, cz + 18.45 * dz),
            Vec3::new(0.30, 0.14, 4.7),
            rot,
            &white,
        );
        // Pináculo en el extremo de cada segmento.
        let (px2, pz2) = (
            cx + 18.45 * dx + tx * 2.35,
            cz + 18.45 * dz + tz * 2.35,
        );
        b.cylinder(Vec3::new(px2, 17.25, pz2), 0.13, 0.95, &white);
        b.cone(
            Vec3::new(px2, 18.05, pz2),
            0.20,
            0.75,
            Quat::IDENTITY,
            &white,
        );
    }
}

/// Torre alta de lamas verticales con bloque bajo de balcones al lado
/// (foto a pie, a la derecha del edificio curvo).
fn louver_tower(b: &mut Builder, cx: f32, cz: f32) {
    let stone_dark = b.pal.piedra.clone();
    let iron = b.pal.iron.clone();
    let glass = b.pal.glass_shop.clone();
    let cream = b.pal.crema_tex.clone();
    let persiana = b.pal.persiana_v.clone();
    // Torre oscura alta de cristal con celosía en retícula (fotos
    // desde les Avingudes y las marquesinas: domina a la derecha del
    // monumento, ~44 m, con la franja ciega negra al oeste y el bloque
    // claro de balcones adosado al este, más bajo). Sin rótulo: en las
    // fotos no lleva ninguno.
    let celosia = b.pal.celosia_t.clone();
    b.raised_box(Vec3::new(cx, 22.0, cz), Vec3::new(19.0, 44.0, 16.0), &celosia);
    // Franja ciega negra del borde oeste con dos rendijas claras.
    b.box_at(Vec3::new(cx - 8.2, 22.0, cz + 8.06), Vec3::new(2.6, 44.0, 0.14), &iron);
    b.box_at(Vec3::new(cx - 9.56, 22.0, cz), Vec3::new(0.14, 44.0, 16.1), &iron);
    for dy in [36.0f32, 38.2] {
        b.box_at(
            Vec3::new(cx - 8.2, dy, cz + 8.16),
            Vec3::new(0.35, 1.7, 0.06),
            &b.pal.white.clone(),
        );
    }
    for f in 1..14 {
        let y = f as f32 * 3.2;
        b.box_at(Vec3::new(cx, y, cz + 8.06), Vec3::new(19.1, 0.16, 0.12), &iron);
        b.box_at(Vec3::new(cx - 9.56, y, cz), Vec3::new(0.12, 0.16, 16.1), &iron);
        b.box_at(Vec3::new(cx, y, cz - 8.06), Vec3::new(19.1, 0.16, 0.12), &iron);
    }
    // Coronación retranqueada y casetón, como en la foto.
    b.box_at(Vec3::new(cx, 44.4, cz), Vec3::new(19.6, 0.8, 16.6), &iron);
    b.box_at(Vec3::new(cx + 3.0, 45.6, cz - 2.0), Vec3::new(8.0, 1.7, 7.0), &cream);
    // Bloque claro adosado al este con balcones y persianas verdes.
    b.raised_box(
        Vec3::new(cx + 14.5, 13.0, cz + 2.0),
        Vec3::new(11.0, 26.0, 14.0),
        &cream,
    );
    b.box_at(Vec3::new(cx + 14.5, 26.3, cz + 2.0), Vec3::new(11.4, 0.6, 14.4), &iron);
    for f in 0..7 {
        let y = 3.4 + f as f32 * 3.2;
        for i in 0..4 {
            let x = cx + 10.8 + i as f32 * 2.4;
            b.box_at(
                Vec3::new(x, y, cz + 9.08),
                Vec3::new(2.2, 2.2, 0.12),
                &glass,
            );
            b.box_at(
                Vec3::new(x, y - 1.25, cz + 9.45),
                Vec3::new(2.8, 0.14, 0.9),
                &stone_dark,
            );
            for sgn in [-1.0f32, 1.0] {
                b.box_at(
                    Vec3::new(x + sgn * 1.42, y, cz + 9.10),
                    Vec3::new(0.55, 2.2, 0.08),
                    &persiana,
                );
            }
        }
    }
    // Planta baja viva de la torre y su bloque: locales con toldo rojo
    // y rótulos propios hacia la plaza (foto del curvo, a la derecha).
    let signs = [
        b.pal.rotulo_cafe.clone(),
        b.pal.rotulo_llibreria.clone(),
        b.pal.rotulo_forn.clone(),
    ];
    for i in 0..5 {
        let x = cx - 7.2 + i as f32 * 5.6;
        let z = cz + 8.12;
        b.box_at(Vec3::new(x, 1.8, z), Vec3::new(4.4, 3.2, 0.10), &glass);
        b.box_rot(
            Vec3::new(x, 3.75, z + 0.85),
            Vec3::new(4.8, 0.10, 1.9),
            Quat::from_rotation_x(0.32),
            &b.pal.awning_red.clone(),
        );
        b.panel(
            Vec3::new(x, 4.55, z + 0.08),
            4.2,
            0.85,
            Quat::IDENTITY,
            &signs[i % signs.len()],
        );
        terrace(b, x, z + 3.4, 0.0, i % 2 == 0);
    }
}

/// Mesa de terraza con sillas y sombrilla opcional (planta baja viva).
fn terrace(b: &mut Builder, x: f32, z: f32, yaw: f32, umbrella: bool) {
    let metal = b.pal.terrace_metal.clone();
    let wood = b.pal.wood.clone();
    let (dx, dz) = (yaw.cos(), yaw.sin());
    b.prop(PropKind::Furniture, Vec3::new(x, 0.0, z), if umbrella { 2.7 } else { 1.0 }, |b| {
        b.cylinder(Vec3::new(x, 0.72, z), 0.55, 0.06, &metal);
        b.cylinder(Vec3::new(x, 0.36, z), 0.05, 0.72, &metal);
        for s in [-1.0f32, 1.0] {
            let (cx, cz) = (x + dx * s * 0.95, z + dz * s * 0.95);
            b.box_rot(
                Vec3::new(cx, 0.46, cz),
                Vec3::new(0.46, 0.07, 0.46),
                Quat::from_rotation_y(-yaw),
                &wood,
            );
            b.box_rot(
                Vec3::new(cx + dx * s * 0.24, 0.78, cz + dz * s * 0.24),
                Vec3::new(0.07, 0.62, 0.46),
                Quat::from_rotation_y(-yaw),
                &wood,
            );
        }
        if umbrella {
            b.cylinder(Vec3::new(x, 1.35, z), 0.035, 2.7, &metal);
            b.cone(
                Vec3::new(x, 2.45, z),
                1.45,
                0.55,
                Quat::IDENTITY,
                &b.pal.awning_cream.clone(),
            );
        }
        b.collider(Vec3::new(x, 0.5, z), Vec3::new(1.5, 1.0, 1.5));
    });
}

/// Planta baja viva del frente sur (parcelas m05_14 y m09_14): los
/// escaparates generados miran al sur, así que la cara a la plaza lleva
/// revestimiento de locales con toldos, rótulos propios y terrazas,
/// como el frente continuo de la referencia. Hueco en el portal piloto.
fn south_frontage(b: &mut Builder) {
    let glass = b.pal.glass_shop.clone();
    let signs = [
        b.pal.rotulo_cafe.clone(),
        b.pal.rotulo_llibreria.clone(),
        b.pal.rotulo_forn.clone(),
        b.pal.rotulo_xurreria.clone(),
    ];
    for (i, x) in [340.0f32, 356.0, 368.0, 404.0, 416.0, 428.0]
        .into_iter()
        .enumerate()
    {
        let z = 226.7;
        b.box_at(
            Vec3::new(x, 2.8, z + 0.35),
            Vec3::new(10.6, 5.6, 0.5),
            &b.pal.crema_tex.clone(),
        );
        b.box_at(Vec3::new(x, 1.85, z), Vec3::new(9.6, 3.5, 0.14), &glass);
        for m in -1..=1 {
            b.box_at(
                Vec3::new(x + m as f32 * 3.2, 1.85, z - 0.09),
                Vec3::new(0.18, 3.5, 0.10),
                &b.pal.white.clone(),
            );
        }
        let awning = if i % 2 == 0 {
            b.pal.awning_red.clone()
        } else {
            b.pal.awning_green.clone()
        };
        b.box_rot(
            Vec3::new(x, 3.95, z - 1.0),
            Vec3::new(10.2, 0.10, 2.1),
            Quat::from_rotation_x(-0.32),
            &awning,
        );
        b.panel(
            Vec3::new(x, 4.75, z - 0.10),
            7.2,
            1.05,
            Quat::from_rotation_y(std::f32::consts::PI),
            &signs[i % signs.len()],
        );
        if i >= 2 {
            terrace(b, x - 2.4, 222.9, 0.0, i % 2 == 0);
            terrace(b, x + 2.4, 222.9, 0.0, false);
        }
    }
}

/// Plátano de calle: tronco claro con ramas y copa rala pardo-oliva
/// (referencias de invierno), alineado en les Avingudes.
fn plane_tree(b: &mut Builder, x: f32, z: f32, h: f32) {
    assert_off_roadway(x, z, "plátano");
    let bark = b.pal.plane_bark.clone();
    let leaf = b.pal.plane_leaf.clone();
    let seto = b.pal.hoja_platano.clone();
    b.cylinder(Vec3::new(x, 0.04, z), 1.05, 0.08, &b.pal.soil.clone());
    b.prop(PropKind::Tree, Vec3::new(x, 0.0, z), h, |b| {
        b.collider(Vec3::new(x, 1.1, z), Vec3::new(0.7, 2.2, 0.7));
        let top = Vec3::new(x, h * 0.52, z);
        b.limb(Vec3::new(x, 0.0, z), top, 0.24, &bark);
        let yaw0 = veg_yaw(x, z);
        for i in 0..7 {
            let a = yaw0 + i as f32 * std::f32::consts::TAU / 7.0;
            let r = h * (0.20 + 0.05 * ((i * 37) % 3) as f32);
            let end = Vec3::new(
                x + r * a.cos(),
                h * (0.78 + 0.07 * ((i * 53) % 3) as f32),
                z + r * a.sin(),
            );
            let mid = top + (end - top) * 0.55 + Vec3::new(0.0, h * 0.06, 0.0);
            b.limb(top, mid, 0.11, &bark);
            b.limb(mid, end, 0.055, &bark);
            // Copa densa de verano (fotos de Nico): masas de hoja en los
            // extremos de rama; las ramas desnudas se leían como palillos.
            b.sphere(
                end + Vec3::new(0.0, h * 0.05, 0.0),
                h * 0.12,
                Vec3::new(1.1, 0.85, 1.1),
                &seto,
            );
        }
        let _ = leaf;
    });
}

/// Marquesina de setas Meshy de Nico en una parada: instancia el modelo y
/// deja colisión simple en el plano de postes/paneles (z local ≈ 0), sin
/// cerrar el frente abierto que mira a la calzada.
fn marquesina(b: &mut Builder, x: f32, z: f32, yaw: f32) {
    b.prop(PropKind::Shelter, Vec3::new(x, 0.0, z), 2.8, |b| {
        let rot = Quat::from_rotation_y(-yaw);
        b.meshy(
            "marquesina",
            Transform::from_xyz(x, 0.0, z).with_rotation(rot),
            40.0,
        );
        // Banda morada «pl. d'Espanya» bajo las setas planas beige, legible
        // desde la calzada y desde la acera (foto de las marquesinas): es
        // la pieza del kit que se repite en cada parada.
        let banda = b.pal.banda_morada.clone();
        let (fx, fz) = (-yaw.sin(), yaw.cos());
        for sgn in [1.0f32, -1.0] {
            b.panel(
                Vec3::new(x + fx * 0.68 * sgn, 2.02, z + fz * 0.68 * sgn),
                9.3,
                0.52,
                if sgn > 0.0 {
                    rot
                } else {
                    rot * Quat::from_rotation_y(std::f32::consts::PI)
                },
                &banda,
            );
        }
        b.collider_rot(Vec3::new(x, 1.1, z), Vec3::new(9.2, 2.2, 0.6), rot);
    });
}

/// Quiosco de doble cubierta piramidal blanca con reloj (posición aproximada,
/// sector sureste de la banda peatonal; no verificada al metro).
fn kiosk(b: &mut Builder, x: f32, z: f32) {
    b.prop(PropKind::Shelter, Vec3::new(x, 0.0, z), 6.2, |b| {
        let stone = b.pal.stone.clone();
        let white = b.pal.white.clone();
        let glass = b.pal.glass_dark.clone();
        let wood = b.pal.wood.clone();
        let face = b.pal.clock_face.clone();
        let iron = b.pal.iron.clone();
        b.raised_box(Vec3::new(x, 0.15, z), Vec3::new(6.4, 0.3, 5.4), &stone);
        b.raised_box(Vec3::new(x, 1.55, z), Vec3::new(4.6, 2.5, 3.8), &white);
        // Escaparates y puerta.
        for s in [-1.0f32, 1.0] {
            b.box_at(
                Vec3::new(x + s * 1.25, 1.65, z + 1.93),
                Vec3::new(1.9, 1.7, 0.08),
                &glass,
            );
            b.box_at(
                Vec3::new(x + s * 1.25, 1.65, z - 1.93),
                Vec3::new(1.9, 1.7, 0.08),
                &glass,
            );
            b.box_at(
                Vec3::new(x + s * 2.33, 1.65, z),
                Vec3::new(0.08, 1.7, 2.6),
                &glass,
            );
        }
        b.box_at(
            Vec3::new(x, 1.35, z + 1.95),
            Vec3::new(0.95, 2.1, 0.09),
            &wood,
        );
        // Doble cubierta piramidal blanca.
        b.pyramid(Vec3::new(x, 2.80, z), 6.1, 5.1, 1.55, &white);
        b.box_at(Vec3::new(x, 4.32, z), Vec3::new(2.5, 0.28, 2.1), &white);
        b.pyramid(Vec3::new(x, 4.46, z), 3.3, 2.8, 1.25, &white);
        // Reloj en la cubierta inferior, cara sur.
        b.cylinder_rot(
            Vec3::new(x, 3.62, z + 2.62),
            0.52,
            0.10,
            Quat::from_rotation_x(std::f32::consts::FRAC_PI_2),
            &face,
        );
        b.cylinder_rot(
            Vec3::new(x, 3.62, z + 2.58),
            0.58,
            0.06,
            Quat::from_rotation_x(std::f32::consts::FRAC_PI_2),
            &iron,
        );
        // Xurreria: rótulo amarillo propio, toldo a rayas y mostrador.
        let rotulo = b.pal.rotulo_xurreria.clone();
        b.panel(Vec3::new(x, 2.95, z + 2.02), 4.4, 0.85, Quat::IDENTITY, &rotulo);
        b.panel(
            Vec3::new(x - 2.62, 2.95, z),
            3.6,
            0.85,
            Quat::from_rotation_y(-std::f32::consts::FRAC_PI_2),
            &rotulo,
        );
        for i in 0..6 {
            let awning = if i % 2 == 0 {
                b.pal.awning_red.clone()
            } else {
                b.pal.awning_cream.clone()
            };
            b.box_rot(
                Vec3::new(x - 2.5 + i as f32, 2.55, z + 2.65),
                Vec3::new(1.0, 0.09, 1.7),
                Quat::from_rotation_x(0.34),
                &awning,
            );
        }
        b.raised_box(Vec3::new(x, 0.55, z + 2.55), Vec3::new(4.8, 1.1, 0.7), &wood);
        terrace(b, x - 3.8, z + 4.6, 0.0, true);
        terrace(b, x + 3.8, z + 4.6, 0.0, false);
        b.cylinder(Vec3::new(x, 5.85, z), 0.035, 0.55, &iron);
        b.sphere(Vec3::new(x, 6.16, z), 0.10, Vec3::ONE, &iron);
    });
}

fn planting(b: &mut Builder) {
    let mut v = 0;
    // Arbolado del Parc de ses Estacions: ficus en las dos franjas.
    for (x, z) in [
        (391.0, 20.0),
        (421.0, 24.0),
        (390.0, 44.0),
        (422.0, 46.0),
        (392.0, 70.0),
        (420.0, 72.0),
        (391.0, 90.0),
        (412.0, 78.0),
        (406.0, 34.0),
        (406.0, 82.0),
    ] {
        ficus(b, x, z, v);
        v += 1;
    }
    // Parque denso: segunda capa de ficus y plátanos entre caminos,
    // sin pisar la zona infantil (x 414..431, z 82..97).
    for (x, z) in [
        (386.0, 24.0),
        (397.0, 40.0),
        (388.0, 64.0),
        (396.0, 86.0),
        (416.0, 38.0),
        (422.0, 58.0), // cesped (antes, en el carril N-S)
        (424.0, 20.0),
    ] {
        ficus(b, x, z, v);
        v += 1;
    }
    for (i, (x, z)) in [
        (384.0, 46.0),
        (399.0, 24.0),
        (390.0, 92.0),
        (413.0, 46.0),
        (423.0, 40.0), // cesped (antes, en el carril N-S)
        (415.0, 64.0),
    ]
    .into_iter()
    .enumerate()
    {
        plane_tree(b, x, z, 8.5 + (i % 3) as f32 * 0.8);
    }
    // Macizos bajos repartidos por las franjas.
    for i in 0..22 {
        let x = 384.0 + ((i * 37) % 45) as f32;
        let z = 14.0 + ((i * 53) % 80) as f32;
        if (401.0..411.0).contains(&x) || (x > 412.0 && z > 80.0) {
            continue;
        }
        // Guarda de calzada: el macizo disperso que caiga en calle
        // (p. ej. el carril N-S al este del parque) no se planta.
        if roadway_at(x, z).is_some() {
            continue;
        }
        b.vegetation(
            if i % 2 == 0 { "seto0" } else { "seto1" },
            Transform::from_xyz(x, -0.08, z)
                .with_rotation(Quat::from_rotation_y(i as f32 * 0.83))
                // Casi uniforme: estirar el modelo estira las tarjetas
                // de hojas y se lee como papel.
                .with_scale(Vec3::new(1.28, 0.74, 1.28)),
            40.0,
        );
    }
    // Ficus de la plaza pavimentada y del jardín del monumento.
    for (x, z) in [
        (322.0, 140.0),
        (356.0, 108.0),
        (452.0, 112.0),
        (452.0, 168.0),
        (340.0, 224.0),
        (440.0, 226.0),
        (306.0, 158.5), // acera norte (antes, en plena calzada)
        (458.0, 132.0),
    ] {
        ficus(b, x, z, v);
        v += 1;
    }
    // Pantalla de arbolado al oeste/noroeste del monumento (foto: copa
    // densa centro-izquierda tapando avenida y bloques del fondo, con
    // el monumento libre a la derecha) y ficus al sureste de la
    // explanada cuya sombra cruza el primer plano.
    for (i, (x, z)) in [
        (342.0, 206.0),
        (356.0, 203.0),
        (370.0, 201.0),
        (386.0, 197.0),
        (338.0, 231.0),
    ]
    .into_iter()
    .enumerate()
    {
        // Variantes 0/1: la 2 trae raíces rastreras que en la explanada
        // se leen como tentáculos (captura contra la foto).
        ficus_s(b, x, z, [0usize, 1, 0, 1, 0][i], [0.74, 0.82, 0.88, 0.94, 0.90][i]);
        v += 1;
    }
    ficus_s(b, 376.0, 196.0, 1, 1.05);
    ficus_s(b, 398.0, 197.5, 0, 0.95); // explanada, fuera del bordillo
    for (i, (x, z)) in [(348.0, 194.0), (364.0, 192.0), (380.0, 193.0)]
        .into_iter()
        .enumerate()
    {
        ficus_s(b, x, z, [1usize, 0, 1][i], 0.92);
    }
    // Palmeras altas: alrededor del monumento, parque y avenida.
    for (x, z, h) in [
        (358.0, 196.0, 16.5),
        (418.0, 199.5, 17.5), // explanada (antes, pegada al bordillo)
        (356.0, 226.0, 15.5),
        (420.0, 226.0, 18.0),
        (340.0, 192.5, 17.0), // explanada (antes, en el acceso del paso)
        (336.0, 214.0, 15.0),
        (382.0, 165.5, 17.0), // acera norte (antes, en plena calzada)
        (384.0, 16.0, 15.0),
        (417.0, 15.0, 16.0), // cesped del parque (antes, en el carril N-S)
        (406.0, 58.0, 14.0),
        (316.0, 156.0, 14.0),
        (446.0, 203.5, 15.0), // al sur de la acera (antes, en plena calzada)
        (300.0, 196.0, 13.0),
    ] {
        palm(b, x, z, h);
    }
    // Plátanos alineados en les Avingudes (ambas aceras, fuera de pasos,
    // marquesinas y del anillo del monumento) y ficus de sombra al sur.
    let axis = |x: f32| {
        if x < 430.0 {
            166.0 + (x - 256.0) * (20.0 / 174.0)
        } else {
            186.0 + (x - 430.0) * (10.0 / 82.0)
        }
    };
    let mut px = 286.0f32;
    while px < 492.0 {
        let near_crossing = [352.0f32, 406.0, 462.0]
            .iter()
            .any(|c| (px - c).abs() < 7.0);
        if !near_crossing {
            if !(330.0..436.0).contains(&px) {
                plane_tree(b, px, axis(px) - 14.8, 9.5);
            }
            if !(348.0..428.0).contains(&px) {
                plane_tree(b, px + 7.0, axis(px + 7.0) + 14.8, 10.0);
            }
        }
        px += 16.0;
    }
    for (x, z) in [
        (336.0, 205.0),
        (440.0, 210.0),
        (300.0, 214.0),
        (472.0, 222.0),
        (344.0, 190.5), // acera sur (antes, en plena calzada)
        (328.0, 192.0),
    ] {
        ficus(b, x, z, v);
        v += 1;
    }
    // Setos recortados junto a la acera del monumento (foto del bus):
    // el mismo barrido claro del anillo. Antes era el modelo GLB
    // estirado 2,9x en un eje, con las tarjetas de hojas como papel.
    // (x, z, eje largo en z si true / en x si false)
    for (i, (x, z, along_z)) in [
        (346.0, 200.0, true),
        (346.0, 212.0, true),
        (430.0, 200.0, true),
        (430.0, 214.0, true),
        (368.0, 232.0, false),
        (408.0, 232.0, false),
    ]
    .into_iter()
    .enumerate()
    {
        let pts: Vec<(f32, f32)> = (0..=4)
            .map(|k| {
                let d = -2.3 + k as f32 * 1.15;
                if along_z { (x, z + d) } else { (x + d, z) }
            })
            .collect();
        b.hedge_sweep(&pts, 1.9, 0.82, 7.9 + i as f32 * 1.61, &b.pal.seto_claro.clone());
        b.collider(Vec3::new(x, 0.5, z), Vec3::new(4.2, 1.0, 3.0));
    }
    // Pantalla densa de ficus al norte y este del monumento (fotos:
    // arbolado cerrado tras el monumento y la torre asomando) y
    // palmeras altísimas del grupo oeste.
    for (i, (x, z)) in [
        (360.0f32, 193.0f32), // explanada (antes, sobre el bordillo)
        (412.0, 198.5), // explanada, fuera del paso (antes, en calzada)
        (424.0, 200.5), // explanada (antes, en el borde de calzada)
        (440.0, 224.0),
        (332.0, 200.0),
    ]
    .into_iter()
    .enumerate()
    {
        ficus_s(b, x, z, [0usize, 1, 0, 1, 1][i], 1.08);
        let _ = v;
    }
    for (x, z, h) in [
        (350.0f32, 202.0f32, 20.5f32),
        (364.0, 196.0, 21.5),
        (412.0, 169.5, 20.0), // acera norte (antes, en plena calzada)
        (432.0, 204.0, 19.0),
    ] {
        palm(b, x, z, h);
    }
    for (x, z) in [
        (352.0, 158.0),
        (406.0, 164.0),
        (448.0, 140.0),
        (330.0, 196.0),
        (444.0, 216.0),
        (406.0, 96.0),
        (368.0, 128.0),
    ] {
        lamp_cluster(b, x, z);
    }
    for (x, z, yaw) in [
        (368.0, 196.0, 0.0),
        (408.0, 196.0, 0.0),
        (368.0, 230.0, 180.0),
        (408.0, 230.0, 180.0),
        (406.0, 156.0, 180.0),
        (406.0, 44.0, 90.0),
    ] {
        bench(b, x, z, yaw);
    }
}

/// Guarda de calzada (Nico, 2026-12-20: «has puesto árboles en medio de
/// la carretera»): geometría de calles de `ground` y del grafo de
/// tráfico (`city_sim::traffic::TrafficGraph::plaza`), con 1,6 m de
/// margen sobre el asfalto para que tronco, alcorque y colisionador
/// queden fuera. Devuelve el nombre de la calle si el punto cae en
/// calzada, paso de peatones o vías de Sóller.
fn roadway_at(x: f32, z: f32) -> Option<&'static str> {
    // Les Avingudes: calzada de 22 m en diagonal (eje como en `ground`).
    let axis = if x < 430.0 {
        166.0 + (x - 256.0) * (20.0 / 174.0)
    } else {
        186.0 + (x - 430.0) * (10.0 / 82.0)
    };
    if (z - axis).abs() < 12.6 {
        return Some("les Avingudes");
    }
    // Pasos de peatones de la avenida: ni en el paso ni en su acceso.
    for cx in [352.0f32, 406.0, 462.0] {
        if (x - cx).abs() < 4.5 && (z - axis).abs() < 16.0 {
            return Some("paso de peatones de les Avingudes");
        }
    }
    // Calles rectas de `ground` con el mismo margen.
    if z < 13.6 || x < 271.6 || x > 498.4 {
        return Some("calle perimetral");
    }
    if (424.4..439.6).contains(&x) && z < 197.6 {
        return Some("calle N-S al este del parque");
    }
    if (338.4..501.6).contains(&x) && (116.4..129.6).contains(&z) {
        return Some("calle E-W al sur del parque");
    }
    if (404.5..419.5).contains(&x) && (116.4..129.6).contains(&z) {
        return Some("paso de peatones de la calle E-W");
    }
    // Vías de Sóller: tres vías N-S que convergen al sur.
    for (x0, x1) in [(370.0f32, 368.0f32), (374.5, 371.5), (379.0, 375.0)] {
        let (ax, az) = (x0, -2.0f32);
        let (dx, dz) = (x1 - ax, 122.0 - az);
        let t = (((x - ax) * dx + (z - az) * dz) / (dx * dx + dz * dz)).clamp(0.0, 1.0);
        if (x - (ax + dx * t)).hypot(z - (az + dz * t)) < 2.4 {
            return Some("vías de Sóller");
        }
    }
    None
}

/// Todo árbol y prop del kit colocado a mano pasa por aquí: si cae en
/// calzada, el arranque falla en vez de plantar en medio de la calle.
fn assert_off_roadway(x: f32, z: f32, what: &str) {
    if let Some(road) = roadway_at(x, z) {
        panic!("{what} en calzada ({road}) en ({x:.1}, {z:.1}): moverlo a acera, parterre o explanada");
    }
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
fn ficus(b: &mut Builder, x: f32, z: f32, variant: usize) {
    ficus_s(b, x, z, variant, 1.0);
}

fn ficus_s(b: &mut Builder, x: f32, z: f32, variant: usize, scale: f32) {
    assert_off_roadway(x, z, "ficus");
    let soil = b.pal.soil.clone();
    b.cylinder(Vec3::new(x, 0.04, z), 1.30, 0.08, &soil);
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
/// copa en proporción (Ø ~0,46·alto) y una inclinación leve determinista,
/// girando sobre la base para que siga asentada.
fn palm(b: &mut Builder, x: f32, z: f32, height: f32) {
    assert_off_roadway(x, z, "palmera");
    b.prop(PropKind::Tree, Vec3::new(x, 0.0, z), height, |b| {
        b.collider(Vec3::new(x, 1.1, z), Vec3::new(0.8, 2.2, 0.8));
        let yaw = veg_yaw(x, z);
        let lean = 0.03 + ((x + z) * 0.37).sin().abs() * 0.085;
        let rot = Quat::from_rotation_y(yaw) * Quat::from_axis_angle(Vec3::X, lean);
        b.vegetation(
            "palmera",
            Transform::from_xyz(x, -0.03, z)
                .with_rotation(rot)
                .with_scale(Vec3::new(height * 0.26, height, height * 0.26)),
            75.0,
        );
    });
}

/// Farola Meshy de Nico (7,6 m, brazos en lo alto) en el sitio de la de
/// racimo procedural, con colisión simple del poste.
fn lamp_cluster(b: &mut Builder, x: f32, z: f32) {
    b.prop(PropKind::Lamp, Vec3::new(x, 0.0, z), 7.6, |b| {
        b.meshy("farola", Transform::from_xyz(x, 0.0, z), 30.0);
        b.collider(Vec3::new(x, 1.2, z), Vec3::new(0.45, 2.4, 0.45));
    });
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

/// Macetero negro grande con ruedas (fotos de frente y explanada:
/// cuenco ancho oscuro sobre ruedecillas, con arbusto denso dentro).
/// `flower` añade buganvilla magenta sobre el verde.
fn kit_planter(b: &mut Builder, x: f32, z: f32, yaw: f32, flower: bool) {
    assert_off_roadway(x, z, "macetero del kit");
    b.prop(PropKind::Planter, Vec3::new(x, 0.0, z), 1.8, |b| {
        let black = b.pal.macetero.clone();
        let rot = Quat::from_rotation_y(yaw);
        // Cuenco: cilindro ancho y bajo con borde, sobre tres ruedas.
        b.kit_piece(
            "macetero_cuenco",
            Cylinder::new(1.12, 0.62).into(),
            &black,
            Transform::from_xyz(x, 0.52, z).with_rotation(rot),
        );
        b.kit_piece(
            "macetero_borde",
            Torus::new(1.10, 0.09).into(),
            &black,
            Transform::from_xyz(x, 0.84, z)
                .with_rotation(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2)),
        );
        b.kit_piece(
            "macetero_tierra",
            Cylinder::new(1.02, 0.08).into(),
            &b.pal.soil.clone(),
            Transform::from_xyz(x, 0.82, z),
        );
        for i in 0..3 {
            let a = yaw + i as f32 * std::f32::consts::TAU / 3.0;
            b.kit_piece(
                "macetero_rueda",
                Sphere::new(0.16).into(),
                &black,
                Transform::from_xyz(x + 0.78 * a.cos(), 0.16, z + 0.78 * a.sin()),
            );
        }
        // Arbusto denso que desborda el cuenco.
        b.kit_piece(
            "macetero_arbusto",
            Sphere::new(1.0).into(),
            &b.pal.seto_claro.clone(),
            Transform::from_xyz(x, 1.18, z)
                .with_rotation(rot)
                .with_scale(Vec3::new(1.12, 0.62, 1.12)),
        );
        if flower {
            kit_bougainvillea(b, x, 1.36, z, 0.85);
        }
        b.collider(Vec3::new(x, 0.6, z), Vec3::new(2.3, 1.2, 2.3));
    });
}

/// Mancha de buganvilla magenta: cúpula baja de hoja teñida sobre el
/// seto, repetida con escala/giro deterministas.
fn kit_bougainvillea(b: &mut Builder, x: f32, y: f32, z: f32, scale: f32) {
    assert_off_roadway(x, z, "buganvilla del kit");
    b.kit_piece(
        "buganvilla",
        Sphere::new(1.0).into(),
        &b.pal.buganvilla.clone(),
        Transform::from_xyz(x, y, z)
            .with_rotation(Quat::from_rotation_y(veg_yaw(x, z)))
            .with_scale(Vec3::new(0.92 * scale, 0.34 * scale, 0.78 * scale)),
    );
}

/// Bola de topiaria oscura recortada (anillo del monumento, fotos).
fn kit_topiary(b: &mut Builder, x: f32, z: f32, r: f32) {
    assert_off_roadway(x, z, "topiaria del kit");
    b.prop(PropKind::Planter, Vec3::new(x, 0.0, z), r * 1.7, |b| {
        b.kit_piece(
            "topiaria",
            Sphere::new(1.0).into(),
            &b.pal.seto_tex.clone(),
            Transform::from_xyz(x, r * 0.82, z)
                .with_rotation(Quat::from_rotation_y(veg_yaw(x, z)))
                .with_scale(Vec3::new(r, r * 0.88, r)),
        );
        b.collider(Vec3::new(x, 0.5, z), Vec3::new(r * 1.7, 1.0, r * 1.7));
    });
}

/// Parterre de flores rojas con gramíneas en el arco sureste del
/// anillo: cama de tierra baja, puntos de flor roja instanciados y
/// mechones claros de gramínea (foto de las marquesinas).
fn kit_flower_parterre(b: &mut Builder, cx: f32, cz: f32) {
    let soil = b.pal.seto_tex.clone();
    let red = b.pal.flor_roja.clone();
    let grass = b.pal.cesped_seco.clone();
    let mut a = -0.15f32;
    while a < 1.85 {
        let (x, z) = (cx + 25.6 * a.cos(), cz + 17.6 * a.sin());
        assert_off_roadway(x, z, "parterre del kit");
        b.kit_piece(
            "parterre_cama",
            Cylinder::new(1.45, 0.30).into(),
            &soil,
            Transform::from_xyz(x, 0.15, z).with_scale(Vec3::new(1.25, 1.0, 0.9)),
        );
        for k in 0..7 {
            let t = k as f32 * 2.39996 + a * 7.0;
            let r = 0.45 + (k % 3) as f32 * 0.42;
            b.kit_piece(
                "parterre_flor",
                Sphere::new(0.23).into(),
                &red,
                Transform::from_xyz(x + r * t.cos(), 0.34, z + r * 0.75 * t.sin())
                    .with_scale(Vec3::new(1.3, 0.55, 1.3)),
            );
        }
        for k in 0..3 {
            let t = k as f32 * 2.1 + a * 5.0;
            b.kit_piece(
                "parterre_graminea",
                Sphere::new(0.42).into(),
                &grass,
                Transform::from_xyz(x + 0.9 * t.cos(), 0.42, z + 0.65 * t.sin())
                    .with_scale(Vec3::new(1.15, 0.62, 1.15)),
            );
        }
        a += 0.145;
    }
}

/// Farola mástil alta gris con racimo de focos (fotos de frente y
/// explanada: mástil claro muy alto junto al monumento).
fn kit_mast_lamp(b: &mut Builder, x: f32, z: f32) {
    assert_off_roadway(x, z, "farola mástil del kit");
    b.prop(PropKind::Lamp, Vec3::new(x, 0.0, z), 9.5, |b| {
        let metal = b.pal.terrace_metal.clone();
        b.kit_piece(
            "mastil",
            Cylinder::new(0.09, 9.5).into(),
            &metal,
            Transform::from_xyz(x, 4.75, z),
        );
        for (dy, len) in [(8.1f32, 0.9f32), (8.9, 0.7), (9.45, 0.5)] {
            b.kit_piece(
                "mastil_brazo",
                Cylinder::new(0.045, 1.0).into(),
                &metal,
                Transform::from_xyz(x, dy, z)
                    .with_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_2))
                    .with_scale(Vec3::new(1.0, len, 1.0)),
            );
            for sgn in [-1.0f32, 1.0] {
                b.kit_piece(
                    "mastil_foco",
                    Sphere::new(0.13).into(),
                    &b.pal.clock_face.clone(),
                    Transform::from_xyz(x + sgn * len * 0.5, dy - 0.08, z),
                );
            }
        }
        b.collider(Vec3::new(x, 1.2, z), Vec3::new(0.4, 2.4, 0.4));
    });
}

/// Caseta blanca con cubierta de teja (foto desde les Avingudes, a la
/// izquierda entre el arbolado).
fn kit_caseta(b: &mut Builder, x: f32, z: f32, yaw: f32) {
    assert_off_roadway(x, z, "caseta del kit");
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
                rot * Quat::from_rotation_z(-sgn * 0.52),
                &b.pal.teja_tex.clone(),
            );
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

/// Mobiliario urbano: papeleras y bolardos procedurales del proyecto (CC0,
/// ver CREDITS.md) y bancos y farolas Meshy de Nico en aceras, paseo del
/// parque y frentes de pabellones/estación.
fn street_props(b: &mut Builder) {
    // Eje de les Avingudes para situar el mobiliario en las aceras (±13 m).
    let axis = |x: f32| {
        if x < 430.0 {
            166.0 + (x - 256.0) * (20.0 / 174.0)
        } else {
            186.0 + (x - 430.0) * (10.0 / 82.0)
        }
    };
    // Bolardos en las esquinas de los tres pasos de la avenida y del paso E-W.
    for cx in [352.0f32, 406.0, 462.0] {
        for dx in [-3.8f32, 3.8] {
            for side in [-12.1f32, 12.1] {
                bollard(b, cx + dx, axis(cx) + side);
            }
        }
    }
    for dx in [-3.8f32, 3.8] {
        bollard(b, 412.0 + dx, 116.8);
        bollard(b, 412.0 + dx, 129.2);
    }
    // Papeleras junto a marquesinas, bancos, reloj, quiosco y paseo.
    for (x, z) in [
        (343.0, 163.0),
        (425.0, 170.5),
        (377.0, 192.5),
        (447.0, 202.0),
        (334.0, 161.5),
        (432.5, 162.5),
        (428.0, 202.5),
        (402.5, 24.0),
        (409.5, 78.0),
        (370.0, 156.0),
        (438.0, 156.0),
        (362.0, 108.0),
    ] {
        litter_bin(b, x, z);
    }
    // Bancos Meshy: paseo central del parque (mirando al paseo), aceras de la
    // avenida (mirando a la calzada) y frente sur de los pabellones.
    for (x, z, yaw) in [
        (402.3, 30.0, 90.0f32),
        (409.7, 70.0, -90.0),
        (402.3, 84.0, 90.0),
        (380.0, axis(380.0) - 13.6, 0.0),
        (392.0, axis(392.0) + 13.6, 180.0),
        (438.0, axis(438.0) - 13.6, 0.0),
        (386.0, 156.5, 180.0),
        (420.0, 156.5, 180.0),
        (362.0, 132.0, 90.0),
    ] {
        bench(b, x, z, yaw);
    }
    // Farolas Meshy en paseo, aceras y frentes.
    for (x, z) in [
        (402.5, 18.0),
        (409.5, 48.0),
        (402.5, 92.0),
        (366.0, axis(366.0) - 14.0),
        (394.0, axis(394.0) + 14.0),
        (452.0, axis(452.0) - 14.0),
        (372.0, 150.0),
        (433.0, 154.0), // fuera del edificio de la parcela este
        (340.0, 120.0),
    ] {
        lamp_cluster(b, x, z);
    }
}

/// Papelera cilíndrica verde oscuro con aro y boca.
fn litter_bin(b: &mut Builder, x: f32, z: f32) {
    b.prop(PropKind::Bin, Vec3::new(x, 0.0, z), 0.85, |b| {
        let iron = b.pal.iron.clone();
        let green = b.pal.hedge.clone();
        b.cylinder(Vec3::new(x, 0.38, z), 0.27, 0.76, &green);
        b.cylinder(Vec3::new(x, 0.78, z), 0.30, 0.07, &iron);
        b.cylinder(Vec3::new(x, 0.83, z), 0.20, 0.04, &iron);
        b.collider(Vec3::new(x, 0.4, z), Vec3::new(0.55, 0.8, 0.55));
    });
}

/// Bolardo de fundición con banda clara.
fn bollard(b: &mut Builder, x: f32, z: f32) {
    b.prop(PropKind::Bollard, Vec3::new(x, 0.0, z), 0.8, |b| {
        let iron = b.pal.iron.clone();
        let white = b.pal.white.clone();
        b.cylinder(Vec3::new(x, 0.38, z), 0.09, 0.76, &iron);
        b.cylinder(Vec3::new(x, 0.62, z), 0.095, 0.12, &white);
        b.sphere(Vec3::new(x, 0.78, z), 0.09, Vec3::new(1.0, 0.6, 1.0), &iron);
        b.collider(Vec3::new(x, 0.4, z), Vec3::new(0.2, 0.8, 0.2));
    });
}

#[cfg(test)]
mod roadway_tests {
    use super::roadway_at;

    #[test]
    fn calzada_y_pasos_detectados() {
        // Eje y carriles de les Avingudes, paso del monumento, calle
        // N-S, calle E-W y vías de Sóller.
        assert!(roadway_at(404.0, 192.0).is_some());
        assert!(roadway_at(306.0, 176.0).is_some());
        assert!(roadway_at(406.0, 196.0).is_some());
        assert!(roadway_at(428.0, 40.0).is_some());
        assert!(roadway_at(460.0, 123.0).is_some());
        assert!(roadway_at(374.0, 60.0).is_some());
    }

    #[test]
    fn aceras_parque_y_explanada_libres() {
        // Acera sur y norte de la avenida, césped del parque,
        // explanada del monumento y anillo de setos.
        assert!(roadway_at(412.0, 198.5).is_none());
        assert!(roadway_at(412.0, 169.5).is_none());
        assert!(roadway_at(422.0, 58.0).is_none());
        assert!(roadway_at(388.0, 198.0).is_none());
        assert!(roadway_at(453.0, 203.6).is_none());
    }
}
