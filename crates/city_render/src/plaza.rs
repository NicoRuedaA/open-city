//! Plaça d'Espanya de Palma (distrito 1): reconstrucción fiel de la planta real,
//! no una cruz ortogonal. Dato propio CC0 (docs/PLAN_IMPORTAR_MAPA.md §2.3), sin
//! OpenStreetMap ni modelos externos.
//!
//! Orientación: el conjunto real se gira ~45° para que el eje NW-SE de la plaza
//! quede E-O en el distrito. Así les Avingudes bordean por el norte (Gran i
//! General Consell al oeste, quiebro al este hacia Alexandre Rosselló), la banda
//! peatonal alargada queda pegada a su sur, el frente viejo continuo cierra el
//! sur, el triángulo de Porta Pintada y Sant Miquel quedan al oeste y Marquès de
//! la Fontsanta / Rosselló al este. El monumento a Jaume I está en el tercio
//! oeste, mirando al oeste-suroeste, con su fuente y el almogàver a pie.
//!
//! Coordenadas de mundo (m): distrito 1 = x 256..512, z 0..256. Frente norte
//! (bajo, pétreo: Términus, estaciones) en z≈114; calzada de les Avingudes
//! z≈114..129 con quiebro al este; banda peatonal z≈129..169; frente sur en
//! z≈169. La posición del quiosco (sector sureste) es aproximada, no verificada
//! al metro. Colisionadores AABB segmentados en `raised`.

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
        cream: mat(materials, 0.88, 0.82, 0.70, 0.95),
        cream_dark: mat(materials, 0.76, 0.70, 0.58, 0.95),
        joint: mat(materials, 0.62, 0.57, 0.47, 0.95),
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
            base_color: Color::srgb(0.25, 0.48, 0.58),
            perceptual_roughness: 0.15,
            metallic: 0.1,
            ..default()
        }),
        white: mat(materials, 0.94, 0.94, 0.92, 0.7),
        emt_blue: mat(materials, 0.08, 0.30, 0.62, 0.6),
        ceramic: mat(materials, 0.78, 0.55, 0.32, 0.85),
        slate: mat(materials, 0.28, 0.32, 0.38, 0.8),
        terracotta: mat(materials, 0.58, 0.33, 0.23, 0.95),
        glass_dark: mat(materials, 0.14, 0.20, 0.26, 0.35),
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

fn ground(b: &mut Builder) {
    let cream = b.pal.cream.clone();
    let cream_dark = b.pal.cream_dark.clone();
    let joint = b.pal.joint.clone();
    let asphalt = b.pal.asphalt.clone();
    let white = b.pal.line_white.clone();
    let yellow = b.pal.line_yellow.clone();

    // Base de manzana (bajo los edificios importados y los rellenos).
    b.slab(256.0, 0.0, 528.0, 272.0, -0.09, 0.05, &cream_dark);
    // Calles perimetrales y desembocaduras: norte, sur, este (Fontsanta) y oeste.
    b.slab(256.0, 0.0, 528.0, 16.0, -0.05, 0.04, &asphalt);
    b.slab(256.0, 256.0, 528.0, 272.0, -0.05, 0.04, &asphalt);
    b.slab(496.0, 0.0, 528.0, 272.0, -0.05, 0.04, &asphalt);
    b.slab(256.0, 0.0, 272.0, 272.0, -0.05, 0.04, &asphalt);
    // Calle sur entre frentes (Caputxins / Bisbe Perelló) y calle norte (Eusebi Estada).
    b.slab(378.0, 169.0, 392.0, 256.0, -0.05, 0.04, &asphalt);
    b.slab(379.0, 16.0, 391.0, 114.0, -0.05, 0.04, &asphalt);
    // Sant Miquel peatonal al oeste, sobre la calzada oeste en el tramo de la plaza.
    b.prism(
        &[
            (256.0, 118.0),
            (272.0, 122.0),
            (272.0, 205.0),
            (256.0, 215.0),
        ],
        0.0,
        0.04,
        &cream,
    );

    // Les Avingudes: bordean por el norte, sin mediana, con quiebro al este
    // (Gran i General Consell -> Alexandre Rosselló en diagonal descendente).
    b.prism(
        &[
            (256.0, 96.0),
            (318.0, 114.0),
            (432.0, 114.0),
            (528.0, 138.0),
            (528.0, 162.0),
            (458.0, 135.0),
            (432.0, 129.0),
            (330.0, 129.0),
            (256.0, 117.0),
        ],
        -0.04,
        0.04,
        &asphalt,
    );
    // Aceras de les Avingudes (norte frente a Términus/estaciones, sur frente a la plaza).
    b.prism(
        &[
            (256.0, 92.0),
            (318.0, 110.0),
            (432.0, 110.0),
            (528.0, 134.0),
            (528.0, 138.0),
            (432.0, 114.0),
            (318.0, 114.0),
            (256.0, 96.0),
        ],
        0.02,
        0.05,
        &cream_dark,
    );
    b.prism(
        &[
            (256.0, 117.0),
            (330.0, 129.0),
            (432.0, 129.0),
            (458.0, 135.0),
            (528.0, 162.0),
            (528.0, 166.0),
            (456.0, 139.0),
            (430.0, 133.0),
            (328.0, 133.0),
            (256.0, 121.0),
        ],
        0.02,
        0.05,
        &cream_dark,
    );
    // Carriles: discontinuas siguiendo el eje y el quiebro.
    for i in 0..26 {
        let x = 264.0 + i as f32 * 9.0;
        if x > 520.0 {
            break;
        }
        let zc = if x < 432.0 {
            121.5
        } else {
            121.5 + (x - 432.0) * 0.25
        };
        if !(368.0..404.0).contains(&x) {
            b.strip(
                (x, zc - 3.6),
                (x + 3.2, zc - 3.6 + if x > 432.0 { 0.8 } else { 0.0 }),
                0.18,
                -0.02,
                0.02,
                &yellow,
            );
            b.strip(
                (x, zc + 3.6),
                (x + 3.2, zc + 3.6 + if x > 432.0 { 0.8 } else { 0.0 }),
                0.18,
                -0.02,
                0.02,
                &white,
            );
        }
    }
    // Pasos de peatones: Eusebi Estada, Intermodal y Porta Pintada.
    for cx in [286.0, 384.0, 464.0] {
        for i in 0..7 {
            let z = 115.5 + i as f32 * 1.9 + if cx > 440.0 { 6.0 } else { 0.0 };
            b.slab(cx - 3.0, z, cx + 3.0, z + 0.85, -0.02, 0.02, &white);
        }
    }

    // Banda peatonal alargada + triángulo de Porta Pintada al oeste.
    b.prism(
        &[
            (256.0, 117.0),
            (330.0, 129.0),
            (432.0, 129.0),
            (458.0, 135.0),
            (528.0, 162.0),
            (496.0, 169.0),
            (304.0, 169.0),
            (256.0, 196.0),
        ],
        0.0,
        0.05,
        &cream,
    );
    // Despiece del pavimento claro (reforma 2024): juntas longitudinales y transversales.
    for z in [138.0, 146.0, 154.0, 162.0] {
        b.strip((282.0, z), (492.0, z), 0.12, 0.012, 0.02, &joint);
    }
    let mut x = 288.0;
    while x < 494.0 {
        if !(328.0..372.0).contains(&x) {
            b.strip((x, 131.0), (x, 168.0), 0.12, 0.012, 0.02, &joint);
        }
        x += 8.0;
    }
    // Trazado de la muralla en el pavimento: banda de piedra oscura en diagonal.
    let rock = b.pal.rock.clone();
    b.strip((296.0, 168.0), (438.0, 131.0), 0.9, 0.015, 0.025, &rock);
    b.strip((296.0, 166.6), (438.0, 129.6), 0.18, 0.02, 0.025, &joint);

    // Parterres arenosos con borde de piedra (filas de ficus al sur y al norte).
    let sand = b.pal.sand.clone();
    let stone_dark = b.pal.stone_dark.clone();
    for (x0, z0, x1, z1) in [
        (306.0, 160.0, 366.0, 167.5),
        (398.0, 160.0, 438.0, 167.5),
        (462.0, 158.0, 492.0, 166.0),
        (292.0, 133.5, 322.0, 139.5),
        (380.0, 133.5, 446.0, 139.5),
    ] {
        b.slab(x0, z0, x1, z1, 0.06, 0.08, &sand);
        b.raised_box(
            Vec3::new((x0 + x1) / 2.0, 0.09, z0 + 0.18),
            Vec3::new(x1 - x0, 0.18, 0.36),
            &stone_dark,
        );
        b.raised_box(
            Vec3::new((x0 + x1) / 2.0, 0.09, z1 - 0.18),
            Vec3::new(x1 - x0, 0.18, 0.36),
            &stone_dark,
        );
    }

    // Rellenos de manzana tras los frentes: pavimento, parterres y setos, sin
    // inventar edificios donde no hay parcela importada.
    let lawn = b.pal.lawn.clone();
    let hedge = b.pal.hedge.clone();
    let sand_fill = b.pal.sand.clone();
    for (x0, z0, x1, z1) in [
        (276.0, 44.0, 368.0, 82.0),   // tras el frente norte oeste
        (404.0, 206.0, 492.0, 246.0), // tras el frente sureste
        (304.0, 206.0, 368.0, 246.0), // tras el frente suroeste
        (276.0, 206.0, 300.0, 246.0),
    ] {
        b.slab(x0, z0, x1, z1, -0.03, 0.04, &cream_dark);
        b.slab(
            x0 + 4.0,
            z0 + 4.0,
            x1 - 4.0,
            z1 - 4.0,
            -0.01,
            0.04,
            &sand_fill,
        );
        b.slab(x0 + 20.0, z0 + 12.0, x1 - 20.0, z1 - 12.0, 0.0, 0.04, &lawn);
        b.raised_box(
            Vec3::new(x0 + 8.0, 0.28, (z0 + z1) / 2.0),
            Vec3::new(0.8, 0.55, z1 - z0 - 12.0),
            &hedge,
        );
        b.raised_box(
            Vec3::new(x1 - 8.0, 0.28, (z0 + z1) / 2.0),
            Vec3::new(0.8, 0.55, z1 - z0 - 12.0),
            &hedge,
        );
    }
    // Parc de les Estacions (noreste, tras la celosía del Intermodal).
    b.prism(
        &[(452.0, 40.0), (496.0, 40.0), (496.0, 108.0), (452.0, 108.0)],
        -0.01,
        0.04,
        &lawn,
    );
    b.strip((452.0, 74.0), (496.0, 74.0), 3.2, 0.01, 0.03, &cream);
    b.strip((474.0, 40.0), (474.0, 108.0), 3.2, 0.01, 0.03, &cream);
}

/// Monumento a Jaume I en el tercio oeste: pedestal rocoso, fuente con lámina de
/// agua y barandilla, almogàver a pie y estatua ecuestre mirando al oeste-suroeste.
fn monument(b: &mut Builder) {
    let (cx, cz) = (340.0, 146.0);
    let stone = b.pal.stone.clone();
    let stone_dark = b.pal.stone_dark.clone();
    let rock = b.pal.rock.clone();
    // Plataforma y gradas.
    b.raised_box(
        Vec3::new(cx, 0.09, cz),
        Vec3::new(17.0, 0.18, 15.0),
        &stone_dark,
    );
    b.raised_box(Vec3::new(cx, 0.27, cz), Vec3::new(13.0, 0.18, 11.5), &stone);
    // Pedestal rocoso: bloques irregulares girados que se estrechan.
    let layers = [
        (0.75, 7.6, 6.4, 0.06),
        (1.45, 6.4, 5.4, -0.09),
        (2.10, 5.3, 4.5, 0.12),
        (2.68, 4.4, 3.8, -0.05),
    ];
    for (y, sx, sz, yaw) in layers {
        b.box_rot(
            Vec3::new(cx, y, cz),
            Vec3::new(sx, 0.72, sz),
            Quat::from_rotation_y(yaw),
            &rock,
        );
        b.collider(Vec3::new(cx, y, cz), Vec3::new(sx, 0.72, sz));
    }
    // Rocas salientes en las esquinas.
    for (dx, dz, y, r) in [
        (-3.4, -2.6, 0.8, 1.15),
        (3.3, -2.4, 1.0, 1.0),
        (-3.1, 2.7, 1.2, 0.95),
        (3.4, 2.6, 0.7, 1.25),
        (-2.4, -2.2, 2.0, 0.8),
        (2.5, 2.1, 2.2, 0.75),
        (0.0, -2.9, 0.6, 0.9),
        (-3.8, 0.2, 1.6, 0.85),
    ] {
        b.sphere(
            Vec3::new(cx + dx, y, cz + dz),
            r,
            Vec3::new(1.15, 0.72, 1.0),
            &rock,
        );
    }
    // Plinto liso con inscripción (panel oscuro al oeste).
    b.raised_box(Vec3::new(cx, 3.18, cz), Vec3::new(4.0, 0.34, 3.4), &stone);
    b.box_at(
        Vec3::new(cx - 2.03, 2.35, cz),
        Vec3::new(0.08, 1.15, 2.2),
        &stone_dark,
    );
    statue(b, Vec3::new(cx, 3.35, cz));

    // Fuente: lámina de agua de ~15x10 m al este del pedestal, con barandilla.
    let (fx, fz) = (360.0, 146.0);
    let water = b.pal.water.clone();
    let iron = b.pal.iron.clone();
    b.raised_box(Vec3::new(fx, 0.22, fz), Vec3::new(15.4, 0.44, 10.4), &stone);
    b.box_at(Vec3::new(fx, 0.46, fz), Vec3::new(14.2, 0.08, 9.2), &water);
    // Chorros bajos.
    let white = b.pal.white.clone();
    for dx in [-4.5, 0.0, 4.5] {
        b.cylinder(Vec3::new(fx + dx, 0.75, fz), 0.09, 0.55, &white);
        b.sphere(
            Vec3::new(fx + dx, 1.08, fz),
            0.28,
            Vec3::new(1.0, 0.55, 1.0),
            &water,
        );
    }
    // Barandilla perimetral: postes y dos raíles.
    let (hx, hz) = (7.9, 5.4);
    for i in 0..=12 {
        let x = fx - hx + i as f32 * (2.0 * hx / 12.0);
        for s in [-1.0f32, 1.0] {
            b.cylinder(Vec3::new(x, 0.75, fz + s * hz), 0.035, 1.05, &iron);
        }
    }
    for i in 0..=8 {
        let z = fz - hz + i as f32 * (2.0 * hz / 8.0);
        for s in [-1.0f32, 1.0] {
            b.cylinder(Vec3::new(fx + s * hx, 0.75, z), 0.035, 1.05, &iron);
        }
    }
    for y in [0.78, 1.24] {
        for s in [-1.0f32, 1.0] {
            b.box_at(
                Vec3::new(fx, y, fz + s * hz),
                Vec3::new(2.0 * hx, 0.055, 0.055),
                &iron,
            );
            b.box_at(
                Vec3::new(fx + s * hx, y, fz),
                Vec3::new(0.055, 0.055, 2.0 * hz),
                &iron,
            );
        }
    }
    b.collider(Vec3::new(fx, 0.65, fz - hz), Vec3::new(2.0 * hx, 1.3, 0.3));
    b.collider(Vec3::new(fx, 0.65, fz + hz), Vec3::new(2.0 * hx, 1.3, 0.3));
    b.collider(Vec3::new(fx - hx, 0.65, fz), Vec3::new(0.3, 1.3, 2.0 * hz));
    b.collider(Vec3::new(fx + hx, 0.65, fz), Vec3::new(0.3, 1.3, 2.0 * hz));

    almogaver(b, Vec3::new(cx - 1.0, 0.0, cz + 10.5));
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

fn landmarks(b: &mut Builder) {
    clock_tower(b, 299.0, 143.0);
    kiosk(b, 448.0, 152.0);
    // Marquesinas EMT (setas blancas con franja y tótem azules) en el borde de
    // les Avingudes, lado plaza y lado estaciones.
    for (x, z) in [
        (392.0, 131.5),
        (424.0, 131.5),
        (330.0, 111.5),
        (452.0, 136.5),
    ] {
        emt_shelter(b, x, z);
    }
    intermodal(b, 472.0, 118.0);
    soller_station(b);
    // Bolardos en el borde peatonal de les Avingudes.
    let iron = b.pal.iron.clone();
    let mut x = 284.0;
    while x < 492.0 {
        let z = if x < 432.0 {
            130.6
        } else {
            130.6 + (x - 432.0) * 0.22
        };
        if !(368.0..400.0).contains(&x) && !(330.0..372.0).contains(&x) {
            b.cylinder(Vec3::new(x, 0.38, z), 0.09, 0.76, &iron);
            b.sphere(Vec3::new(x, 0.79, z), 0.10, Vec3::ONE, &iron);
        }
        x += 8.0;
    }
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

/// Acceso a la estación Intermodal: celosía cerámica ocre sobre pilares blancos.
fn intermodal(b: &mut Builder, x: f32, z: f32) {
    let ceramic = b.pal.ceramic.clone();
    let white = b.pal.white.clone();
    let glass = b.pal.glass_dark.clone();
    let blue = b.pal.emt_blue.clone();
    // Boca de acceso oscura con escalera descendente insinuada.
    b.raised_box(
        Vec3::new(x, 0.55, z + 2.0),
        Vec3::new(13.0, 1.1, 5.5),
        &glass,
    );
    for i in 0..5 {
        b.box_at(
            Vec3::new(x, 0.95 - i as f32 * 0.18, z + 4.6 - i as f32 * 0.55),
            Vec3::new(9.0, 0.10, 0.55),
            &white,
        );
    }
    // Pilares blancos.
    for dx in [-7.5, -2.5, 2.5, 7.5] {
        for dz in [-2.6, 3.4] {
            b.cylinder(Vec3::new(x + dx, 2.6, z + dz), 0.24, 5.2, &white);
            b.collider(Vec3::new(x + dx, 1.2, z + dz), Vec3::new(0.55, 2.4, 0.55));
        }
    }
    // Celosía: marco y lamas diagonales cruzadas en dos planos inclinados.
    for (dz, tilt) in [(-1.6, 0.32f32), (1.8, -0.32)] {
        let rot = Quat::from_rotation_x(tilt);
        // Sin losa sólida: celosía de vigas cerámicas cruzadas.
        for i in 0..16 {
            let lx = x - 8.4 + i as f32 * 1.12;
            b.box_rot(
                Vec3::new(lx, 5.62, z + dz),
                Vec3::new(0.34, 0.30, 4.7),
                rot,
                &ceramic,
            );
        }
        for i in 0..5 {
            let lz = z + dz - 1.9 + i as f32 * 0.95;
            b.box_rot(
                Vec3::new(x, 5.80, lz),
                Vec3::new(17.5, 0.24, 0.30),
                rot,
                &ceramic,
            );
        }
    }
    // Rótulo azul del acceso.
    b.box_at(
        Vec3::new(x, 4.55, z + 4.15),
        Vec3::new(6.5, 0.75, 0.18),
        &blue,
    );
    b.box_at(
        Vec3::new(x, 4.55, z + 4.26),
        Vec3::new(5.6, 0.42, 0.05),
        &white,
    );
}

/// Estación de Sóller: edificio de piedra, andén cubierto y vías en superficie
/// que salen hacia el noreste tras el frente norte.
fn soller_station(b: &mut Builder) {
    let stone = b.pal.stone.clone();
    let stone_dark = b.pal.stone_dark.clone();
    let terracotta = b.pal.terracotta.clone();
    let glass = b.pal.glass_dark.clone();
    let iron = b.pal.iron.clone();
    let wood = b.pal.wood.clone();
    let (x, z) = (438.0, 62.0);
    // Edificio de piedra de dos plantas con cubierta de teja.
    b.raised_box(Vec3::new(x, 3.4, z), Vec3::new(52.0, 6.8, 13.0), &stone);
    b.box_at(
        Vec3::new(x, 1.0, z + 6.56),
        Vec3::new(52.0, 2.0, 0.12),
        &stone_dark,
    );
    for i in 0..9 {
        let ax = x - 22.0 + i as f32 * 5.5;
        b.box_at(
            Vec3::new(ax, 2.2, z + 6.58),
            Vec3::new(2.6, 3.6, 0.14),
            &glass,
        );
        b.sphere(
            Vec3::new(ax, 4.0, z + 6.58),
            1.3,
            Vec3::new(1.0, 0.55, 0.12),
            &glass,
        );
        b.box_at(
            Vec3::new(ax, 5.6, z + 6.58),
            Vec3::new(1.7, 1.9, 0.14),
            &glass,
        );
    }
    // Tejado a dos aguas (dos faldones).
    for s in [-1.0f32, 1.0] {
        b.box_rot(
            Vec3::new(x, 8.15, z + s * 3.4),
            Vec3::new(54.0, 0.28, 8.2),
            Quat::from_rotation_x(s * 0.42),
            &terracotta,
        );
    }
    b.box_at(
        Vec3::new(x, 9.55, z),
        Vec3::new(54.0, 0.35, 0.8),
        &terracotta,
    );
    // Andén cubierto al sur del edificio.
    b.raised_box(
        Vec3::new(x, 0.28, z + 11.5),
        Vec3::new(58.0, 0.56, 7.0),
        &stone_dark,
    );
    for i in 0..10 {
        let px = x - 27.0 + i as f32 * 6.0;
        b.cylinder(Vec3::new(px, 2.6, z + 14.2), 0.11, 4.2, &iron);
        b.collider(Vec3::new(px, 1.2, z + 14.2), Vec3::new(0.35, 2.4, 0.35));
    }
    b.box_rot(
        Vec3::new(x, 4.95, z + 11.2),
        Vec3::new(59.0, 0.18, 8.4),
        Quat::from_rotation_x(0.16),
        &terracotta,
    );
    b.box_at(
        Vec3::new(x, 4.55, z + 15.25),
        Vec3::new(59.0, 0.5, 0.12),
        &wood,
    );
    // Vías en superficie: dos vías que salen al noreste y entran por el oeste.
    for (a, bb) in [
        ((438.0f32, 82.0f32), (528.0f32, 42.0f32)),
        ((438.0f32, 87.5f32), (528.0f32, 47.5f32)),
    ] {
        let (dx, dz) = (bb.0 - a.0, bb.1 - a.1);
        let len = (dx * dx + dz * dz).sqrt();
        let (ux, uz) = (dx / len, dz / len);
        let (px, pz) = (-uz, ux);
        // Balasto, traviesas y raíles.
        b.strip(a, bb, 3.4, 0.02, 0.06, &stone_dark);
        let mut t = 1.0;
        while t < len - 1.0 {
            let cx = a.0 + ux * t;
            let cz = a.1 + uz * t;
            b.strip(
                (cx - px * 1.15, cz - pz * 1.15),
                (cx + px * 1.15, cz + pz * 1.15),
                0.42,
                0.07,
                0.07,
                &wood,
            );
            t += 1.6;
        }
        for s in [-0.72f32, 0.72] {
            b.strip(
                (a.0 + px * s, a.1 + pz * s),
                (bb.0 + px * s, bb.1 + pz * s),
                0.14,
                0.14,
                0.10,
                &iron,
            );
        }
    }
}

fn planting(b: &mut Builder) {
    // Ficus de copa ancha en los parterres de la banda peatonal.
    let mut v = 0;
    for (x, z) in [
        (314.0, 163.5),
        (352.0, 163.5),
        (408.0, 163.5),
        (430.0, 163.5),
        (476.0, 162.0),
        (306.0, 136.5),
        (392.0, 136.5),
        (416.0, 136.5),
        (440.0, 136.5),
        (462.0, 64.0),
        (488.0, 88.0),
        (320.0, 70.0),
        (352.0, 76.0),
        (430.0, 218.0),
        (336.0, 218.0),
    ] {
        ficus(b, x, z, v);
        v += 1;
    }
    // Palmeras datileras altas en esquinas, triángulo oeste y parque.
    for (x, z, h) in [
        (278.0, 148.0, 15.0),
        (292.0, 128.0, 13.0),
        (376.0, 156.0, 14.0),
        (462.0, 158.0, 16.0),
        (492.0, 146.0, 14.0),
        (474.0, 52.0, 15.0),
        (468.0, 86.0, 13.0),
        (386.0, 96.0, 14.0),
        (300.0, 178.0, 13.0),
    ] {
        palm(b, x, z, h);
    }
    // Farolas de racimo a lo largo de la banda y del triángulo.
    for (x, z) in [
        (286.0, 140.0),
        (318.0, 150.0),
        (374.0, 140.0),
        (404.0, 150.0),
        (434.0, 142.0),
        (472.0, 152.0),
        (340.0, 132.0),
        (464.0, 74.0),
        (484.0, 74.0),
    ] {
        lamp_cluster(b, x, z);
    }
    // Bancos de madera mirando a les Avingudes y al monumento.
    for (x, z, yaw) in [
        (322.0, 157.0, 180.0),
        (384.0, 157.0, 180.0),
        (418.0, 157.0, 180.0),
        (330.0, 140.5, 0.0),
        (400.0, 141.0, 0.0),
        (466.0, 150.0, 180.0),
        (292.0, 158.0, 90.0),
        (352.0, 157.5, 180.0),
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
