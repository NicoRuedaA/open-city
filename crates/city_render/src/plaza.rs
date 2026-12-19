//! Plaça d'Espanya de Palma (distrito 1), segunda iteración: planta norte-arriba
//! calcada de la aérea cenital de Nico (2026-12-19), sin inventos: Parc de ses
//! Estacions al norte, vías y estación de Sóller a su oeste, abanico del
//! Intermodal y pabellones al sur del parque, les Avingudes en diagonal
//! WNW-ESE, monumento a Jaume I con lámina ovalada al sur de la avenida.
//! Dato propio CC0; referencias visuales de Nico solo como guía, sin texturas
//! copiadas; huellas Catastro CC BY 4.0 en las parcelas (CREDITS.md).
//! Coordenadas: distrito 1 = x 256..512 (este), z 0..256 (sur).

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;

#[derive(Component)]
pub struct PlazaPiece;

struct Palette {
    cream: Handle<StandardMaterial>,
    cream_dark: Handle<StandardMaterial>,
    joint: Handle<StandardMaterial>,
    sand: Handle<StandardMaterial>,
    asphalt: Handle<StandardMaterial>,
    line_white: Handle<StandardMaterial>,
    line_yellow: Handle<StandardMaterial>,
    stone: Handle<StandardMaterial>,
    stone_dark: Handle<StandardMaterial>,
    rock: Handle<StandardMaterial>,
    bronze: Handle<StandardMaterial>,
    bronze_dark: Handle<StandardMaterial>,
    iron: Handle<StandardMaterial>,
    wood: Handle<StandardMaterial>,
    trunk: Handle<StandardMaterial>,
    ficus_a: Handle<StandardMaterial>,
    ficus_b: Handle<StandardMaterial>,
    palm_leaf: Handle<StandardMaterial>,
    soil: Handle<StandardMaterial>,
    lawn: Handle<StandardMaterial>,
    hedge: Handle<StandardMaterial>,
    lamp_glass: Handle<StandardMaterial>,
    water: Handle<StandardMaterial>,
    white: Handle<StandardMaterial>,
    emt_blue: Handle<StandardMaterial>,
    ceramic: Handle<StandardMaterial>,
    slate: Handle<StandardMaterial>,
    terracotta: Handle<StandardMaterial>,
    glass_dark: Handle<StandardMaterial>,
    glass_shelter: Handle<StandardMaterial>,
    clock_face: Handle<StandardMaterial>,
    dates: Handle<StandardMaterial>,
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

struct Builder<'a, 'w, 's> {
    commands: &'a mut Commands<'w, 's>,
    meshes: &'a mut Assets<Mesh>,
    pal: Palette,
    raised: Vec<(Vec3, Vec3)>,
}

impl Builder<'_, '_, '_> {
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
            Cuboid::new(sx, thickness, sz).into(),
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
        let uv = vec![[0.0, 0.0]; pos.len()];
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
            Cuboid::from_size(size).into(),
            material,
            Transform::from_translation(center),
        );
        self.raised.push((center, size));
    }

    fn box_at(&mut self, center: Vec3, size: Vec3, material: &Handle<StandardMaterial>) {
        self.piece(
            Cuboid::from_size(size).into(),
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
            Cuboid::from_size(size).into(),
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
        let uv = vec![[0.0, 0.0]; pos.len()];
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
        self.raised.push((center, size));
    }
}

/// Crea la plaza y devuelve las cajas elevadas (centro, tamaño) para la física.
pub fn spawn_plaza(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
) -> Vec<(Vec3, Vec3)> {
    let pal = Palette {
        cream: mat(materials, 0.63, 0.64, 0.65, 0.95),
        cream_dark: mat(materials, 0.55, 0.54, 0.50, 0.95),
        joint: mat(materials, 0.34, 0.35, 0.36, 0.95),
        sand: mat(materials, 0.80, 0.70, 0.52, 1.0),
        asphalt: mat(materials, 0.20, 0.20, 0.22, 0.9),
        line_white: mat(materials, 0.92, 0.92, 0.90, 0.8),
        line_yellow: mat(materials, 0.85, 0.68, 0.20, 0.8),
        stone: mat(materials, 0.78, 0.72, 0.61, 0.9),
        stone_dark: mat(materials, 0.58, 0.52, 0.44, 0.9),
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
        trunk: mat(materials, 0.42, 0.34, 0.26, 1.0),
        ficus_a: mat(materials, 0.20, 0.40, 0.21, 1.0),
        ficus_b: mat(materials, 0.27, 0.48, 0.26, 1.0),
        palm_leaf: mat(materials, 0.28, 0.48, 0.26, 1.0),
        soil: mat(materials, 0.34, 0.27, 0.19, 1.0),
        lawn: mat(materials, 0.36, 0.52, 0.30, 1.0),
        hedge: mat(materials, 0.20, 0.38, 0.22, 1.0),
        lamp_glass: materials.add(StandardMaterial {
            base_color: Color::srgb(1.0, 0.92, 0.75),
            emissive: LinearRgba::rgb(1.6, 1.35, 0.95),
            ..default()
        }),
        water: materials.add(StandardMaterial {
            base_color: Color::srgb(0.13, 0.30, 0.32),
            perceptual_roughness: 0.35,
            metallic: 0.0,
            cull_mode: None,
            ..default()
        }),
        white: mat(materials, 0.94, 0.94, 0.92, 0.7),
        emt_blue: mat(materials, 0.08, 0.30, 0.62, 0.6),
        ceramic: mat(materials, 0.78, 0.55, 0.32, 0.85),
        slate: mat(materials, 0.34, 0.35, 0.37, 0.8),
        terracotta: mat(materials, 0.46, 0.27, 0.19, 0.95),
        glass_dark: mat(materials, 0.14, 0.20, 0.26, 0.35),
        glass_shelter: materials.add(StandardMaterial {
            base_color: Color::srgba(0.55, 0.68, 0.75, 0.32),
            perceptual_roughness: 0.15,
            alpha_mode: AlphaMode::Blend,
            cull_mode: None,
            ..default()
        }),
        clock_face: mat(materials, 0.95, 0.93, 0.86, 0.6),
        dates: mat(materials, 0.85, 0.50, 0.16, 0.9),
    };
    let mut b = Builder {
        commands,
        meshes,
        pal,
        raised: Vec::new(),
    };
    ground(&mut b);
    monument(&mut b);
    landmarks(&mut b);
    planting(&mut b);
    b.raised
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
    let cream = b.pal.cream.clone();
    let cream_dark = b.pal.cream_dark.clone();
    let joint = b.pal.joint.clone();
    let asphalt = b.pal.asphalt.clone();
    let white = b.pal.line_white.clone();
    let yellow = b.pal.line_yellow.clone();
    let lawn = b.pal.lawn.clone();
    let sand = b.pal.sand.clone();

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
    b.slab(338.0, 96.0, 438.0, 176.0, -0.01, 0.04, &cream);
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
        &cream,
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
        &cream,
    );
    // Despiece de losas grises grandes con juntas oscuras y losas claras
    // salteadas (foto a pie del edificio curvo).
    for z in (104..176).step_by(8) {
        b.strip(
            (342.0, z as f32),
            (434.0, z as f32),
            0.14,
            0.012,
            0.02,
            &joint,
        );
    }
    for x in (346..434).step_by(8) {
        b.strip(
            (x as f32, 100.0),
            (x as f32, 174.0),
            0.14,
            0.012,
            0.02,
            &joint,
        );
    }
    for z in (188..234).step_by(8) {
        b.strip(
            (308.0, z as f32),
            (444.0, z as f32),
            0.14,
            0.012,
            0.02,
            &joint,
        );
    }
    for x in (312..444).step_by(8) {
        b.strip(
            (x as f32, 186.0),
            (x as f32, 232.0),
            0.14,
            0.012,
            0.02,
            &joint,
        );
    }
    let light = b.pal.line_white.clone();
    for (x, z) in [
        (356.0, 150.0),
        (388.0, 162.0),
        (420.0, 148.0),
        (368.0, 132.0),
        (330.0, 196.0),
        (356.0, 226.0),
        (428.0, 222.0),
        (404.0, 230.0),
        (316.0, 214.0),
        (438.0, 204.0),
    ] {
        b.slab(x, z, x + 3.2, z + 2.2, 0.008, 0.02, &light);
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
    let stone = b.pal.stone.clone();
    let stone_dark = b.pal.stone_dark.clone();
    let rock = b.pal.rock.clone();
    let water = b.pal.water.clone();
    let iron = b.pal.iron.clone();
    let hedge = b.pal.hedge.clone();

    // Murete y lámina ovalada; isla central ovalada.
    b.prism(
        &ellipse_pts(cx, cz, 22.0, 14.0, 28),
        0.34,
        0.36,
        &stone_dark,
    );
    b.prism(&ellipse_pts(cx, cz, 20.8, 12.9, 28), 0.38, 0.10, &water);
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
    statue(b, Vec3::new(cx, 6.79, cz));
    // Figura a pie sobre la roca, al sur del pedestal.
    almogaver(b, Vec3::new(cx - 0.6, 1.55, cz + 3.4));

    // Barandilla metálica alrededor de la lámina: postes y dos raíles
    // siguiendo el óvalo.
    let ring = ellipse_pts(cx, cz, 23.2, 15.2, 36);
    for i in 0..ring.len() {
        let (x, z) = ring[i];
        let (nx, nz) = ring[(i + 1) % ring.len()];
        b.cylinder(Vec3::new(x, 0.55, z), 0.035, 1.1, &iron);
        for y in [0.62f32, 1.08] {
            b.limb(Vec3::new(x, y, z), Vec3::new(nx, y, nz), 0.028, &iron);
        }
    }
    // Setos recortados en anillo exterior y macizos en las esquinas.
    for i in 0..20 {
        let a = i as f32 * std::f32::consts::TAU / 20.0;
        if a.sin() < -0.75 {
            continue; // hueco de acceso norte
        }
        let (x, z) = (cx + 27.5 * a.cos(), cz + 18.5 * a.sin());
        b.sphere(
            Vec3::new(x, 0.55, z),
            2.0,
            Vec3::new(1.35, 0.45, 1.05),
            &hedge,
        );
        b.collider(Vec3::new(x, 0.5, z), Vec3::new(3.4, 1.0, 2.6));
    }
}

fn landmarks(b: &mut Builder) {
    block_fillers(b);
    intermodal_fan(b, 406.0, 104.0);
    pavilions(b);
    soller_station(b);
    curved_building(b, 316.0, 198.0);
    louver_tower(b, 466.0, 212.0);
    clock_tower(b, 444.0, 152.0);
    kiosk(b, 432.0, 206.0);
    // Marquesinas de cristal en las aceras de la avenida (foto del bus): las
    // del norte a 13 m del eje (antes caían dentro de la calzada, sobre los
    // carriles sentido oeste) y las del sur giradas π para abrir hacia la
    // calzada, no de espaldas a ella.
    for (x, z, yaw) in [
        (348.0, 163.5, 0.115f32),
        (420.0, 171.0, 0.115),
        (372.0, 192.0, 0.115 + std::f32::consts::PI),
        (452.0, 201.5, 0.12 + std::f32::consts::PI),
    ] {
        glass_shelter(b, x, z, yaw);
    }
    emt_shelter(b, 330.0, 161.8);
    street_props(b);
}

/// Masa de manzana de relleno (declarada: sin parcela ni interior) para que
/// las manzanas del borde tengan la densidad que se ve en la aérea: bloques
/// perimetrales con patio, cubiertas de teja y grises. No sustituye a las
/// parcelas Catastro, que quedan delante.
fn block_fillers(b: &mut Builder) {
    let cream = b.pal.cream_dark.clone();
    let terra = b.pal.terracotta.clone();
    let slate = b.pal.slate.clone();
    let glass = b.pal.glass_dark.clone();
    // (centro x, z, ancho, fondo, alto, teja)
    for (x, z, w, d, h, roof) in [
        (306.0, 22.0, 62.0, 14.0, 15.0, true),   // NW norte
        (300.0, 78.0, 44.0, 20.0, 13.0, false),  // NW sur
        (470.0, 26.0, 52.0, 18.0, 16.0, true),   // NE norte
        (470.0, 82.0, 52.0, 16.0, 14.0, false),  // NE sur
        (446.0, 56.0, 12.0, 44.0, 15.0, true),   // NE oeste
        (494.0, 56.0, 12.0, 44.0, 17.0, false),  // NE este
        (482.0, 140.0, 30.0, 26.0, 15.0, true),  // este, sobre pabellones
        (286.0, 140.0, 22.0, 18.0, 12.0, true),  // oeste
        (306.0, 246.0, 58.0, 14.0, 14.0, false), // sur oeste
        (462.0, 244.0, 64.0, 16.0, 15.0, true),  // sur este
        (322.0, 104.0, 20.0, 30.0, 13.0, true),  // oeste estación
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
    let stone_dark = b.pal.stone_dark.clone();
    let glass = b.pal.glass_dark.clone();
    let ceramic = b.pal.ceramic.clone();
    // Boca de acceso bajo la cubierta.
    b.raised_box(
        Vec3::new(cx, 1.1, cz + 4.0),
        Vec3::new(26.0, 2.2, 12.0),
        &glass,
    );
    for i in 0..6 {
        b.box_at(
            Vec3::new(cx - 10.0 + i as f32 * 4.0, 1.25, cz + 10.06),
            Vec3::new(3.2, 2.1, 0.1),
            &white,
        );
    }
    // Cubierta: sector de elipse (mitad sur) a 6,5 m, con borde cerámico.
    let mut pts = vec![(cx - 30.0, cz - 4.0), (cx + 30.0, cz - 4.0)];
    for i in 0..=20 {
        let a = i as f32 * std::f32::consts::PI / 20.0;
        pts.push((cx + 30.0 * a.cos(), cz - 4.0 + 24.0 * a.sin()));
    }
    b.prism(&pts, 6.7, 0.35, &white);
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
        b.cylinder(Vec3::new(ex * 0.98 + cx * 0.02, 3.2, ez), 0.22, 6.4, &white);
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
    let stone = b.pal.stone.clone();
    let terracotta = b.pal.terracotta.clone();
    let glass = b.pal.glass_dark.clone();
    let slate = b.pal.slate.clone();
    for (i, x) in [382.0f32, 402.0, 422.0].iter().enumerate() {
        let roof = if i == 2 { &slate } else { &terracotta };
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
            b.box_at(
                Vec3::new(x - 5.56, 1.9, 140.0 + dz),
                Vec3::new(0.12, 2.6, 3.4),
                &glass,
            );
            b.box_at(
                Vec3::new(x + 5.56, 1.9, 140.0 + dz),
                Vec3::new(0.12, 2.6, 3.4),
                &glass,
            );
        }
    }
}

/// Estación de Sóller al oeste del parque: edificio largo N-S de piedra con
/// cubierta de teja, andén y vías en superficie convergiendo hacia el sur.
fn soller_station(b: &mut Builder) {
    let stone = b.pal.stone.clone();
    let stone_dark = b.pal.stone_dark.clone();
    let terracotta = b.pal.terracotta.clone();
    let glass = b.pal.glass_dark.clone();
    let iron = b.pal.iron.clone();
    let wood = b.pal.wood.clone();
    let (x, z) = (352.0, 64.0);
    b.raised_box(Vec3::new(x, 3.4, z), Vec3::new(14.0, 6.8, 72.0), &stone);
    b.box_at(
        Vec3::new(x + 7.06, 1.0, z),
        Vec3::new(0.12, 2.0, 72.0),
        &stone_dark,
    );
    for i in 0..11 {
        let az = z - 30.0 + i as f32 * 6.0;
        b.box_at(
            Vec3::new(x + 7.08, 2.2, az),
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
    let cream = b.pal.stone.clone();
    let stone_dark = b.pal.stone_dark.clone();
    let glass = b.pal.glass_dark.clone();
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
            &b.pal.terracotta.clone(),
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
            } else {
                let (tx, tz) = (cx + 18.5 * dx, cz + 18.5 * dz);
                b.box_rot(
                    Vec3::new(tx, 3.15, tz),
                    Vec3::new(1.3, 0.12, 3.0),
                    rot,
                    &b.pal.terracotta.clone(),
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
    let stone_dark = b.pal.stone_dark.clone();
    let iron = b.pal.iron.clone();
    let glass = b.pal.glass_dark.clone();
    let cream = b.pal.stone.clone();
    b.raised_box(Vec3::new(cx, 17.0, cz), Vec3::new(17.0, 34.0, 15.0), &cream);
    // Lamas verticales en las caras oeste y sur.
    for i in 0..16 {
        let x = cx - 7.5 + i as f32;
        b.box_at(
            Vec3::new(x, 17.0, cz + 7.62),
            Vec3::new(0.32, 33.0, 0.24),
            &iron,
        );
    }
    for i in 0..14 {
        let z = cz - 6.5 + i as f32;
        b.box_at(
            Vec3::new(cx - 8.62, 17.0, z),
            Vec3::new(0.24, 33.0, 0.32),
            &iron,
        );
    }
    for f in 0..10 {
        let y = 3.0 + f as f32 * 3.2;
        b.box_at(
            Vec3::new(cx, y, cz + 7.55),
            Vec3::new(16.4, 0.18, 0.1),
            &glass,
        );
    }
    b.box_at(Vec3::new(cx, 34.4, cz), Vec3::new(17.6, 0.8, 15.6), &iron);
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
        }
    }
}

/// Marquesina de cristal de parada de bus: cubierta plana, fondo y lateral
/// acristalados, banco interior (foto de la acera con bus).
fn glass_shelter(b: &mut Builder, x: f32, z: f32, yaw: f32) {
    let iron = b.pal.iron.clone();
    let glass = b.pal.glass_shelter.clone();
    let white = b.pal.white.clone();
    let wood = b.pal.wood.clone();
    let rot = Quat::from_rotation_y(-yaw);
    let at = |dx: f32, dy: f32, dz: f32| Vec3::new(x, 0.0, z) + rot * Vec3::new(dx, dy, dz);
    for dx in [-3.4f32, 3.4] {
        let p = at(dx, 1.35, -0.85);
        b.cylinder(p, 0.07, 2.7, &iron);
        b.collider(p, Vec3::new(0.35, 2.4, 0.35));
    }
    b.box_rot(at(0.0, 2.78, 0.0), Vec3::new(7.6, 0.14, 2.3), rot, &white);
    b.box_rot(at(0.0, 1.45, -0.92), Vec3::new(7.2, 2.3, 0.06), rot, &glass);
    b.box_rot(at(-3.62, 1.45, 0.0), Vec3::new(0.06, 2.3, 1.9), rot, &glass);
    b.box_rot(at(0.0, 0.55, -0.55), Vec3::new(6.4, 0.09, 0.45), rot, &wood);
    // Tótem de parada.
    let t = at(4.4, 1.35, 0.6);
    b.raised_box(t, Vec3::new(0.4, 2.7, 0.28), &b.pal.emt_blue.clone());
    b.box_rot(at(4.4, 2.0, 0.76), Vec3::new(0.3, 0.8, 0.04), rot, &white);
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

/// Estatua ecuestre mirando al oeste-suroeste. `base` = cara superior del plinto.
fn statue(b: &mut Builder, base: Vec3) {
    let bronze = b.pal.bronze.clone();
    let dark = b.pal.bronze_dark.clone();
    // Frente local +x -> oeste-suroeste (giro de ~20° hacia el sur).
    let yaw = -0.35f32;
    let (sy, cy) = (yaw.sin(), yaw.cos());
    let p = |x: f32, y: f32, z: f32| {
        let (lx, lz) = (-x, z);
        base + Vec3::new(lx * cy - lz * sy, y, lx * sy + lz * cy)
    };
    let rot_z = |a: f32| Quat::from_rotation_y(-yaw) * Quat::from_rotation_z(a);
    b.limb(p(-1.05, 1.95, 0.0), p(1.0, 2.0, 0.0), 0.56, &bronze);
    b.sphere(p(0.92, 2.02, 0.0), 0.58, Vec3::ONE, &bronze);
    b.sphere(p(-0.98, 2.08, 0.0), 0.60, Vec3::ONE, &bronze);
    b.limb(p(1.02, 2.15, 0.0), p(1.68, 3.02, 0.0), 0.38, &bronze);
    b.limb(p(1.68, 3.18, 0.0), p(2.28, 3.02, 0.0), 0.235, &bronze);
    b.box_rot(
        p(2.44, 2.98, 0.0),
        Vec3::new(0.34, 0.24, 0.26),
        rot_z(0.25),
        &dark,
    );
    for s in [-1.0f32, 1.0] {
        b.cone(p(1.66, 3.62, s * 0.13), 0.09, 0.34, rot_z(-0.25), &dark);
    }
    b.box_rot(
        p(1.28, 2.95, 0.0),
        Vec3::new(0.16, 1.15, 0.14),
        rot_z(-0.72),
        &dark,
    );
    let leg = |b: &mut Builder, hip: Vec3, knee: Vec3, hoof: Vec3| {
        b.limb(hip, knee, 0.19, &bronze);
        b.limb(knee, hoof + Vec3::new(0.0, 0.10, 0.0), 0.13, &bronze);
        b.box_at(
            hoof + Vec3::new(0.0, 0.05, 0.0),
            Vec3::new(0.30, 0.11, 0.22),
            &dark,
        );
    };
    leg(
        b,
        p(0.82, 1.75, 0.34),
        p(0.92, 0.95, 0.36),
        p(0.98, 0.0, 0.36),
    );
    leg(
        b,
        p(0.82, 1.75, -0.34),
        p(1.28, 1.05, -0.36),
        p(0.95, 0.55, -0.36),
    );
    leg(
        b,
        p(-0.92, 1.78, 0.34),
        p(-1.02, 0.95, 0.36),
        p(-0.92, 0.0, 0.36),
    );
    leg(
        b,
        p(-0.92, 1.78, -0.34),
        p(-0.80, 0.95, -0.36),
        p(-0.68, 0.0, -0.36),
    );
    b.limb(p(-1.48, 2.25, 0.0), p(-1.78, 1.25, 0.0), 0.16, &dark);
    b.limb(p(-1.78, 1.25, 0.0), p(-1.66, 0.55, 0.0), 0.12, &dark);
    for s in [-1.0f32, 1.0] {
        b.box_at(p(-0.05, 2.18, s * 0.56), Vec3::new(1.05, 0.72, 0.09), &dark);
    }
    b.box_at(p(-0.05, 2.58, 0.0), Vec3::new(0.78, 0.20, 0.88), &dark);
    for s in [-1.0f32, 1.0] {
        b.limb(
            p(0.05, 2.85, s * 0.30),
            p(0.42, 2.45, s * 0.62),
            0.17,
            &bronze,
        );
        b.limb(
            p(0.42, 2.45, s * 0.62),
            p(0.30, 1.78, s * 0.66),
            0.13,
            &bronze,
        );
        b.box_at(p(0.42, 1.72, s * 0.66), Vec3::new(0.36, 0.11, 0.16), &dark);
    }
    b.sphere(
        p(-0.05, 2.92, 0.0),
        0.34,
        Vec3::new(1.0, 0.85, 1.0),
        &bronze,
    );
    b.limb(p(-0.08, 2.95, 0.0), p(0.02, 3.78, 0.0), 0.31, &bronze);
    b.box_rot(
        p(-0.42, 3.15, 0.0),
        Vec3::new(0.12, 1.25, 0.78),
        rot_z(0.30),
        &dark,
    );
    b.sphere(p(0.06, 4.18, 0.0), 0.245, Vec3::ONE, &bronze);
    b.cylinder(p(0.06, 4.38, 0.0), 0.31, 0.10, &dark);
    b.cone(p(0.06, 4.68, 0.0), 0.29, 0.52, Quat::IDENTITY, &bronze);
    b.limb(p(0.02, 3.68, -0.34), p(0.34, 4.22, -0.58), 0.125, &bronze);
    b.limb(p(0.34, 4.22, -0.58), p(0.52, 4.78, -0.66), 0.105, &bronze);
    b.box_at(p(0.56, 5.42, -0.68), Vec3::new(0.035, 1.15, 0.11), &dark);
    b.box_at(p(0.53, 4.86, -0.67), Vec3::new(0.10, 0.07, 0.42), &dark);
    b.limb(p(0.02, 3.68, 0.34), p(0.48, 3.30, 0.52), 0.125, &bronze);
    b.limb(p(0.48, 3.30, 0.52), p(0.86, 3.18, 0.34), 0.105, &bronze);
    b.limb(p(0.86, 3.18, 0.20), p(2.05, 3.12, 0.10), 0.028, &dark);
    b.limb(p(0.86, 3.18, 0.20), p(2.05, 3.12, -0.10), 0.028, &dark);
    b.cylinder_rot(
        p(0.18, 3.28, 0.62),
        0.46,
        0.09,
        Quat::from_rotation_x(std::f32::consts::FRAC_PI_2),
        &dark,
    );
    b.sphere(
        p(0.18, 3.28, 0.70),
        0.16,
        Vec3::new(1.0, 1.0, 0.55),
        &bronze,
    );
}

/// Reloj-barómetro de Bennàssar: columna de piedra, esferas y tejadillo de pizarra.
fn clock_tower(b: &mut Builder, x: f32, z: f32) {
    let stone = b.pal.stone.clone();
    let stone_dark = b.pal.stone_dark.clone();
    let slate = b.pal.slate.clone();
    let face = b.pal.clock_face.clone();
    let iron = b.pal.iron.clone();
    b.raised_box(Vec3::new(x, 0.25, z), Vec3::new(1.7, 0.5, 1.7), &stone_dark);
    b.raised_box(Vec3::new(x, 1.85, z), Vec3::new(1.05, 2.7, 1.05), &stone);
    b.box_at(
        Vec3::new(x, 3.35, z),
        Vec3::new(1.45, 0.32, 1.45),
        &stone_dark,
    );
    // Esferas de reloj en las cuatro caras y barómetro al sur.
    for (dx, dz, rot) in [
        (
            0.0,
            -0.56,
            Quat::from_rotation_x(std::f32::consts::FRAC_PI_2),
        ),
        (
            0.0,
            0.56,
            Quat::from_rotation_x(std::f32::consts::FRAC_PI_2),
        ),
        (
            -0.56,
            0.0,
            Quat::from_rotation_z(std::f32::consts::FRAC_PI_2),
        ),
        (
            0.56,
            0.0,
            Quat::from_rotation_z(std::f32::consts::FRAC_PI_2),
        ),
    ] {
        b.cylinder_rot(
            Vec3::new(x + dx * 0.92, 2.78, z + dz * 0.92),
            0.46,
            0.05,
            rot,
            &iron,
        );
        b.cylinder_rot(Vec3::new(x + dx, 2.78, z + dz), 0.42, 0.09, rot, &face);
    }
    b.box_at(
        Vec3::new(x, 1.85, z + 0.56),
        Vec3::new(0.55, 0.95, 0.07),
        &face,
    );
    b.box_at(
        Vec3::new(x, 1.85, z + 0.60),
        Vec3::new(0.08, 0.75, 0.04),
        &iron,
    );
    // Tejadillo piramidal de pizarra y veleta.
    b.pyramid(Vec3::new(x, 3.51, z), 1.85, 1.85, 1.1, &slate);
    b.cylinder(Vec3::new(x, 4.85, z), 0.03, 0.7, &iron);
    b.sphere(Vec3::new(x, 5.22, z), 0.09, Vec3::ONE, &iron);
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

/// Marquesina EMT: seta blanca con franja azul, poste y tótem azul.
fn emt_shelter(b: &mut Builder, x: f32, z: f32) {
    let white = b.pal.white.clone();
    let blue = b.pal.emt_blue.clone();
    let iron = b.pal.iron.clone();
    b.cylinder(Vec3::new(x, 1.45, z), 0.09, 2.9, &iron);
    b.collider(Vec3::new(x, 1.0, z), Vec3::new(0.35, 2.0, 0.35));
    // Seta: casquete esférico aplastado + franja azul en el borde.
    b.sphere(
        Vec3::new(x, 2.92, z),
        2.05,
        Vec3::new(1.35, 0.30, 1.0),
        &white,
    );
    b.cylinder(Vec3::new(x, 2.86, z), 2.02, 0.16, &blue);
    b.sphere(
        Vec3::new(x, 2.98, z),
        1.95,
        Vec3::new(1.35, 0.28, 1.0),
        &white,
    );
    // Banco bajo la seta.
    let wood = b.pal.wood.clone();
    b.box_at(
        Vec3::new(x, 0.55, z + 0.9),
        Vec3::new(3.4, 0.09, 0.5),
        &wood,
    );
    b.box_at(
        Vec3::new(x - 1.4, 0.27, z + 0.9),
        Vec3::new(0.12, 0.54, 0.45),
        &iron,
    );
    b.box_at(
        Vec3::new(x + 1.4, 0.27, z + 0.9),
        Vec3::new(0.12, 0.54, 0.45),
        &iron,
    );
    // Tótem azul con panel blanco.
    b.raised_box(
        Vec3::new(x + 3.6, 1.35, z),
        Vec3::new(0.42, 2.7, 0.30),
        &blue,
    );
    b.box_at(
        Vec3::new(x + 3.6, 1.95, z + 0.17),
        Vec3::new(0.32, 0.85, 0.04),
        &white,
    );
    b.box_at(
        Vec3::new(x + 3.6, 1.15, z + 0.17),
        Vec3::new(0.32, 0.55, 0.04),
        &white,
    );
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
    let hedge = b.pal.hedge.clone();
    for (x, z) in [
        (346.0, 200.0),
        (346.0, 212.0),
        (430.0, 200.0),
        (430.0, 214.0),
        (368.0, 232.0),
        (408.0, 232.0),
    ] {
        b.sphere(Vec3::new(x, 0.6, z), 2.2, Vec3::new(1.3, 0.45, 1.0), &hedge);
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
/// Ficus: tronco grueso y copa ancha cerrada de esferas aplastadas solapadas.
fn ficus(b: &mut Builder, x: f32, z: f32, variant: usize) {
    let trunk = b.pal.trunk.clone();
    let soil = b.pal.soil.clone();
    b.cylinder(Vec3::new(x, 0.10, z), 1.15, 0.20, &soil);
    // Tronco grueso con contrafuertes.
    b.cylinder(Vec3::new(x, 1.35, z), 0.46, 2.7, &trunk);
    for a in [0.4f32, 2.2, 3.9, 5.5] {
        b.limb(
            Vec3::new(x, 1.15, z),
            Vec3::new(x + a.cos() * 0.85, 0.12, z + a.sin() * 0.85),
            0.20,
            &trunk,
        );
    }
    b.collider(Vec3::new(x, 1.1, z), Vec3::new(1.0, 2.2, 1.0));
    let top = Vec3::new(x, 2.9, z);
    for (dx, dz) in [
        (1.8, 0.5),
        (-1.7, -0.7),
        (0.5, 1.9),
        (-0.6, -1.9),
        (1.3, -1.4),
        (-1.4, 1.3),
    ] {
        b.limb(top, Vec3::new(x + dx, 4.15, z + dz), 0.17, &trunk);
    }
    let leaf_a = b.pal.ficus_a.clone();
    let leaf_b = b.pal.ficus_b.clone();
    let (l1, l2) = if variant % 2 == 0 {
        (&leaf_a, &leaf_b)
    } else {
        (&leaf_b, &leaf_a)
    };
    // Copa ancha (Ø ~8-9 m) y cerrada, a 4-7 m de altura.
    b.sphere(Vec3::new(x, 5.55, z), 2.65, Vec3::new(1.2, 0.85, 1.2), l1);
    b.sphere(
        Vec3::new(x + 2.35, 4.95, z + 0.7),
        1.95,
        Vec3::new(1.2, 0.82, 1.15),
        l2,
    );
    b.sphere(
        Vec3::new(x - 2.35, 5.05, z - 0.8),
        1.9,
        Vec3::new(1.2, 0.82, 1.15),
        l2,
    );
    b.sphere(
        Vec3::new(x + 0.7, 4.85, z - 2.35),
        1.85,
        Vec3::new(1.15, 0.82, 1.2),
        l1,
    );
    b.sphere(
        Vec3::new(x - 0.8, 4.9, z + 2.35),
        1.85,
        Vec3::new(1.15, 0.82, 1.2),
        l2,
    );
    b.sphere(
        Vec3::new(x + 1.55, 5.9, z - 1.45),
        1.55,
        Vec3::new(1.15, 0.8, 1.1),
        l2,
    );
    b.sphere(
        Vec3::new(x - 1.6, 5.95, z + 1.4),
        1.5,
        Vec3::new(1.15, 0.8, 1.1),
        l1,
    );
    b.sphere(Vec3::new(x, 6.55, z), 1.7, Vec3::new(1.2, 0.78, 1.2), l2);
}

/// Palmera datilera: tronco curvo segmentado y corona de frondas caídas.
fn palm(b: &mut Builder, x: f32, z: f32, height: f32) {
    let trunk = b.pal.trunk.clone();
    let leaf = b.pal.palm_leaf.clone();
    let dates = b.pal.dates.clone();
    let lean = (height * 0.045).min(0.8);
    let mut prev = Vec3::new(x, 0.0, z);
    let segs = 7;
    for i in 1..=segs {
        let t = i as f32 / segs as f32;
        let p = Vec3::new(x + lean * t * t * 2.2, height * t, z + lean * t * t);
        b.limb(prev, p, 0.30 - 0.10 * t, &trunk);
        // Anillos del tronco.
        if i < segs {
            b.cylinder(p, 0.31 - 0.10 * t, 0.10, &trunk);
        }
        prev = p;
    }
    b.collider(Vec3::new(x, 1.1, z), Vec3::new(0.8, 2.2, 0.8));
    let crown = prev;
    // Frondas: cápsulas alargadas que suben y caen, en dos pisos.
    for i in 0..11 {
        let a = i as f32 * std::f32::consts::TAU / 11.0 + 0.25;
        let (dx, dz) = (a.cos(), a.sin());
        let mid = crown + Vec3::new(dx * 1.9, 0.85, dz * 1.9);
        let tip = crown + Vec3::new(dx * 3.6, -0.75, dz * 3.6);
        b.limb(crown, mid, 0.13, &leaf);
        b.limb(mid, tip, 0.085, &leaf);
        // Hoja: cono aplastado siguiendo la caída de la fronda.
        let dir = (tip - mid).normalize_or_zero();
        b.cone(
            mid + dir * 0.85,
            0.52,
            2.5,
            Quat::from_rotation_arc(Vec3::Y, dir),
            &leaf,
        );
    }
    for i in 0..7 {
        let a = i as f32 * std::f32::consts::TAU / 7.0 + 0.7;
        let tip = crown + Vec3::new(a.cos() * 2.5, 1.55, a.sin() * 2.5);
        b.limb(crown, tip, 0.10, &leaf);
    }
    // Racimos de dátiles.
    for a in [0.6f32, 2.8, 4.9] {
        b.sphere(
            crown + Vec3::new(a.cos() * 0.55, -0.55, a.sin() * 0.55),
            0.34,
            Vec3::new(0.8, 1.25, 0.8),
            &dates,
        );
    }
    b.sphere(
        crown + Vec3::new(0.0, 0.18, 0.0),
        0.48,
        Vec3::new(1.0, 0.8, 1.0),
        &leaf,
    );
}

/// Farola de racimo: poste alto con varias esferas.
fn lamp_cluster(b: &mut Builder, x: f32, z: f32) {
    let iron = b.pal.iron.clone();
    let glass = b.pal.lamp_glass.clone();
    b.cylinder(Vec3::new(x, 0.30, z), 0.26, 0.6, &iron);
    b.cylinder(Vec3::new(x, 3.1, z), 0.075, 5.6, &iron);
    b.collider(Vec3::new(x, 1.1, z), Vec3::new(0.4, 2.2, 0.4));
    b.sphere(Vec3::new(x, 6.15, z), 0.27, Vec3::ONE, &glass);
    for a in [0.0f32, 1.57, 3.14, 4.71] {
        let (dx, dz) = (a.cos() * 0.62, a.sin() * 0.62);
        b.limb(
            Vec3::new(x, 5.55, z),
            Vec3::new(x + dx, 5.82, z + dz),
            0.04,
            &iron,
        );
        b.sphere(Vec3::new(x + dx, 5.92, z + dz), 0.21, Vec3::ONE, &glass);
    }
}

fn bench(b: &mut Builder, x: f32, z: f32, yaw_deg: f32) {
    let wood = b.pal.wood.clone();
    let iron = b.pal.iron.clone();
    let rot = Quat::from_rotation_y(yaw_deg.to_radians());
    let at = |dx: f32, dy: f32, dz: f32| Vec3::new(x, 0.0, z) + rot * Vec3::new(dx, dy, dz);
    for i in 0..3 {
        b.box_rot(
            at(0.0, 0.46, -0.18 + i as f32 * 0.18),
            Vec3::new(2.1, 0.06, 0.15),
            rot,
            &wood,
        );
    }
    for i in 0..2 {
        let tilt = rot * Quat::from_rotation_x(-0.18);
        b.box_rot(
            at(0.0, 0.72 + i as f32 * 0.24, -0.34 - i as f32 * 0.045),
            Vec3::new(2.1, 0.16, 0.05),
            tilt,
            &wood,
        );
    }
    for s in [-1.0f32, 1.0] {
        b.box_rot(
            at(s * 0.92, 0.23, 0.0),
            Vec3::new(0.08, 0.46, 0.55),
            rot,
            &iron,
        );
        b.box_rot(
            at(s * 0.92, 0.68, -0.36),
            Vec3::new(0.08, 0.85, 0.08),
            rot,
            &iron,
        );
    }
    let size = if yaw_deg % 180.0 == 0.0 {
        Vec3::new(2.1, 0.9, 0.7)
    } else {
        Vec3::new(0.7, 0.9, 2.1)
    };
    b.collider(Vec3::new(x, 0.45, z), size);
}

/// Mobiliario urbano procedural del proyecto (CC0, ver CREDITS.md): papeleras,
/// bolardos en los pasos, bancos y farolas en aceras, paseo del parque y
/// frentes de pabellones/estación. Sin modelos externos.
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
        (445.5, 154.5),
        (428.0, 202.5),
        (402.5, 24.0),
        (409.5, 78.0),
        (370.0, 156.0),
        (438.0, 156.0),
        (362.0, 108.0),
    ] {
        litter_bin(b, x, z);
    }
    // Bancos: paseo central del parque (mirando al paseo), aceras de la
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
    // Farolas de racimo en paseo, aceras y frentes.
    for (x, z) in [
        (402.5, 18.0),
        (409.5, 48.0),
        (402.5, 92.0),
        (366.0, axis(366.0) - 14.0),
        (394.0, axis(394.0) + 14.0),
        (452.0, axis(452.0) - 14.0),
        (372.0, 150.0),
        (440.0, 150.0),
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
