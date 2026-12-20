//! Plaça d'Espanya de Palma (distrito 1), segunda iteración: planta norte-arriba
//! calcada de la aérea cenital de Nico (2026-12-19), sin inventos: Parc de ses
//! Estacions al norte, vías y estación de Sóller a su oeste, abanico del
//! Intermodal y pabellones al sur del parque, les Avingudes en diagonal
//! WNW-ESE, monumento a Jaume I con lámina ovalada al sur de la avenida.
//! Dato propio CC0; referencias visuales de Nico solo como guía, sin texturas
//! copiadas; huellas Catastro CC BY 4.0 en las parcelas (CREDITS.md). Los
//! props con modelo propio de Nico (marquesinas de setas, bancos, farolas,
//! reloj-barómetro y estatua ecuestre) son modelos Meshy suyos, plan Pro con
//! permiso comercial confirmado el 2026-12-19 (`assets/meshy/`, no CC0); el
//! resto del mobiliario sigue procedural CC0. La vegetación (ficus,
//! palmeras datileras y setos) es CC0 con detalle real: ficus escaneados
//! Poly Haven, palmera Mint y topiaria procedural con atlas CC0
//! (`assets/vegetation/`, GLB hi/lo instanciados con LOD por distancia).
//! Materiales héroe (3ª iteración, 2026-12-20): texturas PBR procedurales
//! propias CC0 en `assets/materials/hero/` (albedo+normal+roughness,
//! generadas por `tools/materials/generate_hero.py`): marès y persianas
//! negras del Términus con rótulo, piedra/teja/rótulo de Sóller, celosía
//! y rótulo del Intermodal, crema/balcones/persianas verdes del curvo,
//! celosía vertical oscura y rótulo rojo de la torre, pavimento oscuro
//! con piezas claras, acera gris, césped y roca del monumento. Las UV de
//! cajas y prismas van en metros (1 repetición = 4 m) para que la textura
//! no se estire según el tamaño de la pieza.
//! Coordenadas: distrito 1 = x 256..512 (este), z 0..256 (sur).

use bevy::asset::RenderAssetUsages;
use bevy::image::{ImageAddressMode, ImageFilterMode, ImageLoaderSettings, ImageSampler, ImageSamplerDescriptor};
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;

#[derive(Component)]
pub struct PlazaPiece;

struct Palette {
    cream_dark: Handle<StandardMaterial>,
    sand: Handle<StandardMaterial>,
    asphalt: Handle<StandardMaterial>,
    line_white: Handle<StandardMaterial>,
    line_yellow: Handle<StandardMaterial>,
    stone: Handle<StandardMaterial>,
    rock: Handle<StandardMaterial>,
    bronze: Handle<StandardMaterial>,
    bronze_dark: Handle<StandardMaterial>,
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
    roca_tex: Handle<StandardMaterial>,
    agua_tex: Handle<StandardMaterial>,
    glass_shop: Handle<StandardMaterial>,
    rotulo_terminus: Handle<StandardMaterial>,
    rotulo_soller: Handle<StandardMaterial>,
    rotulo_intermodal: Handle<StandardMaterial>,
    rotulo_torre: Handle<StandardMaterial>,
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
}

impl Builder<'_, '_, '_> {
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
        self.commands.spawn((
            PlazaPiece,
            Mesh3d(self.meshes.add(mesh)),
            MeshMaterial3d(material.clone()),
            tf,
        ));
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
        self.raised.push((center, size, Quat::IDENTITY));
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
        self.raised.push((center, size, Quat::IDENTITY));
    }

    /// Colisionador simple girado, para props Meshy en diagonal (marquesinas
    /// de les Avingudes, bancos).
    fn collider_rot(&mut self, center: Vec3, size: Vec3, rot: Quat) {
        self.raised.push((center, size, rot));
    }

    /// Instancia un modelo Meshy de Nico (`assets/meshy/<name>.glb`, origen
    /// en el suelo) con cambio hi/lo a `lod_distance` m de la cámara.
    fn meshy(&mut self, name: &str, transform: Transform, lod_distance: f32) {
        crate::meshy::spawn_meshy(self.commands, self.assets, name, transform, lod_distance);
    }

    /// Instancia vegetación CC0 (`assets/vegetation/<name>.glb`, origen en
    /// el suelo) con cambio hi/lo a `lod_distance` m de la cámara. Todas
    /// las instancias comparten escena/mallas/materiales (instanciado
    /// automático de Bevy por malla+material).
    fn vegetation(&mut self, name: &str, transform: Transform, lod_distance: f32) {
        crate::meshy::spawn_model(
            self.commands,
            self.assets,
            "vegetation",
            name,
            transform,
            lod_distance,
        );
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
        cream_dark: mat(materials, 0.44, 0.43, 0.40, 0.95),
        sand: mat(materials, 0.60, 0.52, 0.40, 1.0),
        asphalt: mat(materials, 0.20, 0.20, 0.22, 0.9),
        line_white: mat(materials, 0.92, 0.92, 0.90, 0.8),
        line_yellow: mat(materials, 0.85, 0.68, 0.20, 0.8),
        stone: mat(materials, 0.78, 0.72, 0.61, 0.9),
        rock: mat(materials, 0.50, 0.46, 0.40, 1.0),
        bronze: materials.add(StandardMaterial {
            base_color: Color::srgb(0.30, 0.23, 0.15),
            perceptual_roughness: 0.45,
            metallic: 0.75,
            ..default()
        }),
        bronze_dark: materials.add(StandardMaterial {
            base_color: Color::srgb(0.20, 0.16, 0.11),
            perceptual_roughness: 0.55,
            metallic: 0.7,
            ..default()
        }),
        iron: mat(materials, 0.16, 0.17, 0.18, 0.6),
        wood: mat(materials, 0.52, 0.36, 0.22, 0.85),
        soil: mat(materials, 0.34, 0.27, 0.19, 1.0),
        hedge: mat(materials, 0.20, 0.38, 0.22, 1.0),
        white: mat(materials, 0.94, 0.94, 0.92, 0.7),
        ceramic: mat(materials, 0.78, 0.55, 0.32, 0.85),
        glass_dark: mat(materials, 0.14, 0.20, 0.26, 0.35),
        clock_face: mat(materials, 0.95, 0.93, 0.86, 0.6),
        mares: tex_mat(materials, assets, "mares", Vec2::ONE, Color::WHITE),
        piedra: tex_mat(materials, assets, "piedra_soller", Vec2::splat(1.6), Color::srgb(0.94, 0.90, 0.84)),
        // Junta de planta cada 3,15 m (tile 4 m × 1/0,63, dos juntas por tile).
        crema_tex: tex_mat(materials, assets, "crema_curvo", Vec2::splat(0.63), Color::srgb(1.0, 0.93, 0.82)),
        celosia_i: tex_mat(materials, assets, "celosia_intermodal", Vec2::ONE, Color::WHITE),
        celosia_t: tex_mat(materials, assets, "celosia_torre", Vec2::ONE, Color::WHITE),
        // Lamas de persiana de ~7 cm (16 por tile × 3,5).
        persiana_v: tex_mat(materials, assets, "persiana_verde", Vec2::splat(3.5), Color::WHITE),
        persiana_n: tex_mat(materials, assets, "persiana_negra", Vec2::splat(3.5), Color::WHITE),
        teja_tex: tex_mat(materials, assets, "teja", Vec2::new(1.0, 1.5), Color::srgb(0.90, 0.84, 0.80)),
        pavimento: tex_mat(materials, assets, "pavimento_oscuro", Vec2::splat(0.4), Color::WHITE),
        acera: tex_mat(materials, assets, "acera_gris", Vec2::ONE, Color::WHITE),
        cesped: tex_mat(materials, assets, "cesped", Vec2::ONE, Color::srgb(0.74, 0.84, 0.70)),
        seto_tex: tex_mat(materials, assets, "cesped", Vec2::splat(2.0), Color::srgb(0.45, 0.62, 0.45)),
        roca_tex: tex_mat(materials, assets, "roca", Vec2::splat(1.8), Color::srgb(0.84, 0.80, 0.74)),
        agua_tex: tex_mat(materials, assets, "agua", Vec2::ONE, Color::srgb(0.55, 0.72, 0.78)),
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
        rotulo_torre: tex_mat(materials, assets, "rotulo_torre", Vec2::ONE, Color::WHITE),
    };
    let mut b = Builder {
        commands,
        meshes,
        assets,
        pal,
        raised: Vec::new(),
    };
    ground(&mut b);
    monument(&mut b);
    landmarks(&mut b);
    planting(&mut b);
    // Habitación piloto amueblada (Poly Haven CC0) en la planta baja de
    // d1_0_m05_14, frente sur: colisionadores como el resto de props.
    let mut raised = b.raised;
    raised.extend(crate::polyhaven::spawn_habitacion_piloto(
        commands, meshes, materials, assets,
    ));
    raised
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
    for (a, c) in [
        ((383.0, 88.0), (401.0, 62.0)),
        ((383.0, 40.0), (401.0, 66.0)),
        ((429.0, 88.0), (411.0, 62.0)),
        ((429.0, 36.0), (411.0, 60.0)),
        ((381.0, 52.0), (431.0, 52.0)),
    ] {
        b.strip(a, c, 2.6, 0.015, 0.03, &cream);
    }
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
    // Bordes de seto recortado en las dos franjas de césped del parque
    // (en la aérea las franjas van delimitadas, no fundidas con el paseo).
    let seto = b.pal.seto_tex.clone();
    for x in [380.2f32, 401.8, 410.2, 431.8] {
        b.box_at(Vec3::new(x, 0.32, 53.0), Vec3::new(0.9, 0.65, 84.0), &seto);
        b.collider(Vec3::new(x, 0.4, 53.0), Vec3::new(1.0, 0.8, 84.0));
    }
    for z in [9.2f32, 96.8] {
        for (x0, x1) in [(381.0f32, 401.0f32), (411.0, 431.0)] {
            b.box_at(
                Vec3::new((x0 + x1) / 2.0, 0.32, z),
                Vec3::new(x1 - x0, 0.65, 0.9),
                &seto,
            );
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

    // Murete y lámina ovalada; isla central ovalada.
    b.prism(
        &ellipse_pts(cx, cz, 22.0, 14.0, 28),
        0.34,
        0.36,
        &stone_dark,
    );
    // Borde claro de espuma/piedra entre murete y lámina, y agua más oscura.
    b.prism(
        &ellipse_pts(cx, cz, 20.8, 12.9, 28),
        0.40,
        0.10,
        &b.pal.line_white.clone(),
    );
    b.prism(&ellipse_pts(cx, cz, 20.1, 12.3, 28), 0.42, 0.10, &water);
    b.prism(&ellipse_pts(cx, cz, 9.5, 6.4, 24), 0.62, 0.66, &stone);
    b.collider(Vec3::new(cx, 0.5, cz - 13.4), Vec3::new(40.0, 1.0, 1.2));
    b.collider(Vec3::new(cx, 0.5, cz + 13.4), Vec3::new(40.0, 1.0, 1.2));
    b.collider(Vec3::new(cx - 21.4, 0.5, cz), Vec3::new(1.2, 1.0, 20.0));
    b.collider(Vec3::new(cx + 21.4, 0.5, cz), Vec3::new(1.2, 1.0, 20.0));

    // Pedestal rocoso alto y estrecho, como en la foto.
    let layers = [
        (1.15, 8.6, 6.8, 0.05),
        (2.15, 7.4, 5.9, -0.08),
        (3.15, 6.3, 5.1, 0.10),
        (4.15, 5.4, 4.4, -0.05),
        (5.10, 4.6, 3.8, 0.07),
        (5.95, 4.0, 3.3, -0.03),
    ];
    for (y, sx, sz, yaw) in layers {
        b.box_rot(
            Vec3::new(cx, y, cz),
            Vec3::new(sx, 1.05, sz),
            Quat::from_rotation_y(yaw),
            &rock,
        );
        b.collider(Vec3::new(cx, y, cz), Vec3::new(sx, 1.05, sz));
    }
    for (dx, dz, y, r) in [
        (-3.9, -2.8, 1.0, 1.25),
        (3.8, -2.6, 1.3, 1.1),
        (-3.5, 2.9, 1.4, 1.05),
        (3.9, 2.8, 0.9, 1.35),
        (-2.7, -2.4, 2.8, 0.9),
        (2.8, 2.3, 3.0, 0.85),
        (0.0, -3.2, 0.8, 1.0),
        (-4.3, 0.2, 2.0, 0.95),
        (4.3, -0.3, 2.4, 0.9),
        (-2.2, 2.5, 4.2, 0.7),
        (2.3, -2.0, 4.6, 0.65),
    ] {
        b.sphere(
            Vec3::new(cx + dx, y, cz + dz),
            r,
            Vec3::new(1.15, 0.75, 1.0),
            &rock,
        );
    }
    b.raised_box(Vec3::new(cx, 6.62, cz), Vec3::new(3.9, 0.34, 3.2), &stone);
    // Panel de inscripción al sur.
    b.box_at(
        Vec3::new(cx, 4.6, cz + 2.24),
        Vec3::new(2.4, 1.5, 0.08),
        &stone_dark,
    );
    // Estatua ecuestre Meshy de Nico sobre el plinto, mirando al
    // oeste-suroeste como la procedural que sustituye. El modelo trae el
    // caballo en diagonal (cabeza hacia +X/−Z); el giro lo deja en su sitio
    // a escala nativa (4,6 m de alto, huella 3,76 × 2,01 m sobre el plinto
    // de 3,9 × 3,2 m).
    b.meshy(
        "estatua",
        Transform::from_xyz(cx, 6.79, cz).with_rotation(Quat::from_rotation_y(2.75)),
        60.0,
    );
    // Figura a pie sobre la roca, al sur del pedestal.
    almogaver(b, Vec3::new(cx - 0.6, 1.55, cz + 3.4));

    // Barandilla metálica alrededor de la lámina: postes y dos raíles
    // siguiendo el óvalo.
    let ring = ellipse_pts(cx, cz, 23.2, 15.2, 36);
    for i in 0..ring.len() {
        let (x, z) = ring[i];
        let (nx, nz) = ring[(i + 1) % ring.len()];
        b.cylinder(Vec3::new(x, 0.55, z), 0.045, 1.1, &iron);
        for y in [0.62f32, 1.08] {
            b.limb(Vec3::new(x, y, z), Vec3::new(nx, y, nz), 0.035, &iron);
        }
    }
    // Setos recortados en anillo exterior y macizos en las esquinas.
    for i in 0..20 {
        let a = i as f32 * std::f32::consts::TAU / 20.0;
        if a.sin() < -0.75 {
            continue; // hueco de acceso norte
        }
        let (x, z) = (cx + 27.5 * a.cos(), cz + 18.5 * a.sin());
        // Tangente al óvalo: el eje largo del seto sigue el anillo.
        let (tx, tz) = (-27.5 * a.sin(), 18.5 * a.cos());
        let yaw = (-tz).atan2(tx);
        b.vegetation(
            if i % 2 == 0 { "seto0" } else { "seto1" },
            Transform::from_xyz(x, -0.10, z) // hundido: sin hueco bajo las tarjetas
                .with_rotation(Quat::from_rotation_y(yaw))
                .with_scale(Vec3::new(3.1, 1.15, 2.2)),
            45.0,
        );
        b.collider(Vec3::new(x, 0.5, z), Vec3::new(3.4, 1.0, 2.6));
    }
}

fn landmarks(b: &mut Builder) {
    block_fillers(b);
    terminus_facade(b);
    intermodal_fan(b, 406.0, 104.0);
    pavilions(b);
    soller_station(b);
    curved_building(b, 316.0, 198.0);
    louver_tower(b, 466.0, 212.0);
    // Reloj-barómetro Meshy de Nico en la explanada al oeste de la parcela
    // este: su sitio procedural (444, 152) cae dentro del edificio de la
    // parcela y el modelo quedaba empotrado en la fachada (verificado en
    // captura aérea). Base escalonada de ~3 × 3 m y 4,8 m de alto, con
    // colisión de base y columna.
    b.meshy("reloj", Transform::from_xyz(430.0, 0.0, 161.0), 60.0);
    b.collider(Vec3::new(430.0, 0.5, 161.0), Vec3::new(2.8, 1.0, 2.8));
    b.collider(Vec3::new(430.0, 2.4, 161.0), Vec3::new(0.9, 3.8, 0.9));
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
    // Rótulo entre plantas, sin deformar (16 × 1,9 m, proporción del mapa).
    let rotulo = b.pal.rotulo_terminus.clone();
    b.panel(Vec3::new(cx, 4.28, z + 0.22), 15.0, 1.55, Quat::IDENTITY, &rotulo);
}

/// Masa de manzana de relleno (declarada: sin parcela ni interior) para que
/// las manzanas del borde tengan la densidad que se ve en la aérea: bloques
/// perimetrales con patio, cubiertas de teja y grises. No sustituye a las
/// parcelas Catastro, que quedan delante.
fn block_fillers(b: &mut Builder) {
    let cream = b.pal.crema_tex.clone();
    let terra = b.pal.teja_tex.clone();
    let slate = b.pal.acera.clone();
    let glass = b.pal.glass_dark.clone();
    // (centro x, z, ancho, fondo, alto, teja). Sin relleno al sur del
    // Términus ni al oeste de la estación: en la aérea es explanada abierta
    // y los rellenos tapaban la fachada héroe (3ª iteración).
    for (x, z, w, d, h, roof) in [
        (306.0, 22.0, 62.0, 14.0, 15.0, true),   // NW norte
        (470.0, 26.0, 52.0, 18.0, 16.0, true),   // NE norte
        (470.0, 82.0, 52.0, 16.0, 14.0, false),  // NE sur
        (446.0, 56.0, 12.0, 44.0, 15.0, true),   // NE oeste
        (494.0, 56.0, 12.0, 44.0, 17.0, false),  // NE este
        (482.0, 140.0, 30.0, 26.0, 15.0, true),  // este, sobre pabellones
        (286.0, 140.0, 22.0, 18.0, 12.0, true),  // oeste
        (306.0, 246.0, 58.0, 14.0, 14.0, false), // sur oeste
        (462.0, 244.0, 64.0, 16.0, 15.0, true),  // sur este
    ] {
        let r = if roof { &terra } else { &slate };
        b.raised_box(Vec3::new(x, h / 2.0, z), Vec3::new(w, h, d), &cream);
        b.box_at(
            Vec3::new(x, h + 0.25, z),
            Vec3::new(w - 2.5, 0.5, d - 2.5),
            r,
        );
        b.box_at(
            Vec3::new(x, h + 0.62, z),
            Vec3::new(w * 0.55, 0.35, d * 0.5),
            r,
        );
        // Ritmo de huecos en la cara sur.
        let n = (w / 4.0) as usize;
        for i in 0..n {
            let wx = x - w / 2.0 + 2.5 + i as f32 * 4.0;
            for f in 0..3 {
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
            &b.pal.teja_tex.clone(),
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
                // Bajos comerciales: toldo verde y banda de rótulo clara.
                let (tx, tz) = (cx + 18.5 * dx, cz + 18.5 * dz);
                b.box_rot(
                    Vec3::new(tx, 3.15, tz),
                    Vec3::new(1.3, 0.12, 3.0),
                    rot,
                    &persiana,
                );
                b.box_rot(
                    Vec3::new(cx + 18.22 * dx, 3.55, cz + 18.22 * dz),
                    Vec3::new(0.1, 0.55, 3.4),
                    rot,
                    &white,
                );
            }
        }
        // Cornisa.
        b.box_rot(
            Vec3::new(cx + 18.3 * dx, 16.65, cz + 18.3 * dz),
            Vec3::new(0.7, 0.35, 4.6),
            rot,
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
    // Torre de celosía vertical oscura en todo el fuste (foto a pie), con
    // junta de planta cada 3,2 m y rótulo rojo en cubierta, sur y oeste.
    let celosia = b.pal.celosia_t.clone();
    b.raised_box(Vec3::new(cx, 17.0, cz), Vec3::new(17.0, 34.0, 15.0), &celosia);
    for f in 1..11 {
        let y = f as f32 * 3.2;
        b.box_at(Vec3::new(cx, y, cz + 7.56), Vec3::new(17.1, 0.16, 0.12), &iron);
        b.box_at(Vec3::new(cx - 8.56, y, cz), Vec3::new(0.12, 0.16, 15.1), &iron);
    }
    b.box_at(Vec3::new(cx, 34.4, cz), Vec3::new(17.6, 0.8, 15.6), &iron);
    let rotulo = b.pal.rotulo_torre.clone();
    b.panel(Vec3::new(cx, 32.6, cz + 7.62), 12.0, 2.6, Quat::IDENTITY, &rotulo);
    b.panel(
        Vec3::new(cx - 8.62, 32.6, cz),
        12.0,
        2.6,
        Quat::from_rotation_y(-std::f32::consts::FRAC_PI_2),
        &rotulo,
    );
    // Bloque bajo adosado con balcones.
    b.raised_box(
        Vec3::new(cx + 16.0, 11.0, cz + 2.0),
        Vec3::new(15.0, 22.0, 14.0),
        &cream,
    );
    for f in 0..6 {
        let y = 3.4 + f as f32 * 3.2;
        for i in 0..4 {
            let x = cx + 10.5 + i as f32 * 3.7;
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
}

/// Marquesina de setas Meshy de Nico en una parada: instancia el modelo y
/// deja colisión simple en el plano de postes/paneles (z local ≈ 0), sin
/// cerrar el frente abierto que mira a la calzada.
fn marquesina(b: &mut Builder, x: f32, z: f32, yaw: f32) {
    let rot = Quat::from_rotation_y(-yaw);
    b.meshy(
        "marquesina",
        Transform::from_xyz(x, 0.0, z).with_rotation(rot),
        40.0,
    );
    b.collider_rot(Vec3::new(x, 1.1, z), Vec3::new(9.2, 2.2, 0.6), rot);
}

/// Almogàver a pie al sur del pedestal: lanza, escudo y casco, sobre roca baja.
fn almogaver(b: &mut Builder, base: Vec3) {
    let bronze = b.pal.bronze.clone();
    let dark = b.pal.bronze_dark.clone();
    let rock = b.pal.rock.clone();
    b.sphere(
        base + Vec3::new(0.0, 0.28, 0.0),
        1.05,
        Vec3::new(1.25, 0.5, 1.1),
        &rock,
    );
    b.collider(base + Vec3::new(0.0, 0.4, 0.0), Vec3::new(2.0, 0.8, 1.8));
    let p = |x: f32, y: f32, z: f32| base + Vec3::new(x, y + 0.55, z);
    // Piernas en paso, torso con cota, cabeza con casco.
    b.limb(p(-0.16, 0.85, 0.0), p(-0.34, 0.05, -0.18), 0.13, &bronze);
    b.limb(p(0.16, 0.85, 0.0), p(0.30, 0.42, 0.28), 0.13, &bronze);
    b.limb(p(0.30, 0.42, 0.28), p(0.26, 0.05, 0.42), 0.11, &bronze);
    b.limb(p(0.0, 0.85, 0.0), p(-0.05, 1.55, 0.0), 0.27, &bronze);
    b.sphere(p(-0.06, 1.82, 0.0), 0.21, Vec3::ONE, &bronze);
    b.cone(p(-0.06, 2.08, 0.0), 0.24, 0.42, Quat::IDENTITY, &dark);
    // Brazo derecho con lanza vertical; izquierdo con escudo.
    b.limb(p(-0.28, 1.45, 0.0), p(-0.62, 1.05, -0.1), 0.10, &bronze);
    b.limb(p(-0.62, 0.0, -0.1), p(-0.62, 2.75, -0.1), 0.035, &dark);
    b.cone(p(-0.62, 2.92, -0.1), 0.07, 0.34, Quat::IDENTITY, &bronze);
    b.limb(p(0.24, 1.45, 0.0), p(0.55, 1.12, 0.22), 0.10, &bronze);
    b.cylinder_rot(
        p(0.66, 1.12, 0.30),
        0.42,
        0.08,
        Quat::from_rotation_x(std::f32::consts::FRAC_PI_2) * Quat::from_rotation_y(0.5),
        &dark,
    );
}

/// Quiosco de doble cubierta piramidal blanca con reloj (posición aproximada,
/// sector sureste de la banda peatonal; no verificada al metro).
fn kiosk(b: &mut Builder, x: f32, z: f32) {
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
    b.cylinder(Vec3::new(x, 5.85, z), 0.035, 0.55, &iron);
    b.sphere(Vec3::new(x, 6.16, z), 0.10, Vec3::ONE, &iron);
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
        (421.0, 90.0),
        (406.0, 34.0),
        (406.0, 82.0),
    ] {
        ficus(b, x, z, v);
        v += 1;
    }
    // Ficus de la plaza pavimentada y del jardín del monumento.
    for (x, z) in [
        (322.0, 140.0),
        (356.0, 108.0),
        (452.0, 112.0),
        (452.0, 168.0),
        (340.0, 224.0),
        (440.0, 226.0),
        (306.0, 176.0),
        (458.0, 132.0),
    ] {
        ficus(b, x, z, v);
        v += 1;
    }
    // Palmeras altas: alrededor del monumento, parque y avenida.
    for (x, z, h) in [
        (358.0, 196.0, 17.0),
        (418.0, 196.0, 18.0),
        (356.0, 226.0, 16.0),
        (420.0, 226.0, 17.0),
        (352.0, 190.0, 15.0),
        (384.0, 16.0, 15.0),
        (428.0, 18.0, 16.0),
        (406.0, 58.0, 14.0),
        (316.0, 156.0, 14.0),
        (446.0, 203.5, 15.0), // al sur de la acera (antes, en plena calzada)
        (300.0, 196.0, 13.0),
    ] {
        palm(b, x, z, h);
    }
    // Setos recortados junto a la acera del monumento (foto del bus).
    for (i, (x, z)) in [
        (346.0, 200.0),
        (346.0, 212.0),
        (430.0, 200.0),
        (430.0, 214.0),
        (368.0, 232.0),
        (408.0, 232.0),
    ]
    .into_iter()
    .enumerate()
    {
        b.vegetation(
            if i % 2 == 0 { "seto1" } else { "seto0" },
            Transform::from_xyz(x, -0.10, z) // hundido: sin hueco bajo las tarjetas
                .with_rotation(Quat::from_rotation_y(i as f32 * 0.7))
                .with_scale(Vec3::new(2.9, 1.1, 2.1)),
            45.0,
        );
        b.collider(Vec3::new(x, 0.5, z), Vec3::new(4.2, 1.0, 3.0));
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
    let soil = b.pal.soil.clone();
    b.cylinder(Vec3::new(x, 0.04, z), 1.30, 0.08, &soil);
    b.collider(Vec3::new(x, 1.1, z), Vec3::new(1.0, 2.2, 1.0));
    let v = variant % 3;
    let s = 0.84 + (variant % 4) as f32 * 0.035;
    let sxz = if v == 2 { s * 0.92 } else { s };
    b.vegetation(
        ["ficus0", "ficus1", "ficus2"][v],
        // Hundido 5 cm: las raíces del escaneo quedan asentadas.
        Transform::from_xyz(x, -0.05, z)
            .with_rotation(Quat::from_rotation_y(veg_yaw(x, z)))
            .with_scale(Vec3::new(sxz, s * 1.04, sxz)),
        65.0,
    );
}

/// Palmera datilera CC0 (Mint): hi 19.602 tris, lo 8.060 a partir de 75 m.
/// El modelo va normalizado a 1 m de alto; se escala a `height` con la
/// copa en proporción (Ø ~0,46·alto) y una inclinación leve determinista,
/// girando sobre la base para que siga asentada.
fn palm(b: &mut Builder, x: f32, z: f32, height: f32) {
    b.collider(Vec3::new(x, 1.1, z), Vec3::new(0.8, 2.2, 0.8));
    let yaw = veg_yaw(x, z);
    let lean = 0.015 + ((x + z) * 0.37).sin().abs() * 0.035;
    let rot = Quat::from_rotation_y(yaw) * Quat::from_axis_angle(Vec3::X, lean);
    b.vegetation(
        "palmera",
        Transform::from_xyz(x, -0.03, z)
            .with_rotation(rot)
            .with_scale(Vec3::new(height * 0.37, height, height * 0.37)),
        75.0,
    );
}

/// Farola Meshy de Nico (7,6 m, brazos en lo alto) en el sitio de la de
/// racimo procedural, con colisión simple del poste.
fn lamp_cluster(b: &mut Builder, x: f32, z: f32) {
    b.meshy("farola", Transform::from_xyz(x, 0.0, z), 30.0);
    b.collider(Vec3::new(x, 1.2, z), Vec3::new(0.45, 2.4, 0.45));
}

/// Banco Meshy de Nico (1,9 m, frente a +Z local como el procedural) con
/// colisión simple girada.
fn bench(b: &mut Builder, x: f32, z: f32, yaw_deg: f32) {
    let rot = Quat::from_rotation_y(yaw_deg.to_radians());
    b.meshy(
        "banco",
        Transform::from_xyz(x, 0.0, z).with_rotation(rot),
        20.0,
    );
    b.collider_rot(Vec3::new(x, 0.42, z), Vec3::new(1.9, 0.85, 0.8), rot);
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
    let iron = b.pal.iron.clone();
    let green = b.pal.hedge.clone();
    b.cylinder(Vec3::new(x, 0.38, z), 0.27, 0.76, &green);
    b.cylinder(Vec3::new(x, 0.78, z), 0.30, 0.07, &iron);
    b.cylinder(Vec3::new(x, 0.83, z), 0.20, 0.04, &iron);
    b.collider(Vec3::new(x, 0.4, z), Vec3::new(0.55, 0.8, 0.55));
}

/// Bolardo de fundición con banda clara.
fn bollard(b: &mut Builder, x: f32, z: f32) {
    let iron = b.pal.iron.clone();
    let white = b.pal.white.clone();
    b.cylinder(Vec3::new(x, 0.38, z), 0.09, 0.76, &iron);
    b.cylinder(Vec3::new(x, 0.62, z), 0.095, 0.12, &white);
    b.sphere(Vec3::new(x, 0.78, z), 0.09, Vec3::new(1.0, 0.6, 1.0), &iron);
    b.collider(Vec3::new(x, 0.4, z), Vec3::new(0.2, 0.8, 0.2));
}
