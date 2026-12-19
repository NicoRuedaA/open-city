//! Entorno de la Plaça d'Espanya (distrito 1): suelo, aceras, calzadas, monumento y
//! mobiliario dibujados como dato propio (CC0, docs/PLAN_IMPORTAR_MAPA.md §2.3).
//! Sin datos OpenStreetMap ni modelos externos: todo es geometría procedural de este
//! módulo. Las manzanas importadas se alinean en dos filas (norte y sur) y el espacio
//! público es la cruz central con la isla del monumento a Jaume I.
//!
//! Coordenadas de mundo (m): distrito 1 = x 256..512, z 0..256, más los viales de
//! linde este (512..528) y sur (256..272). Centro de la plaza: (384, 136).

use bevy::prelude::*;

#[derive(Component)]
pub struct PlazaPiece;

struct Palette {
    pavement: Handle<StandardMaterial>,
    pavement_dark: Handle<StandardMaterial>,
    sidewalk: Handle<StandardMaterial>,
    asphalt: Handle<StandardMaterial>,
    line_white: Handle<StandardMaterial>,
    line_yellow: Handle<StandardMaterial>,
    stone: Handle<StandardMaterial>,
    stone_dark: Handle<StandardMaterial>,
    bronze: Handle<StandardMaterial>,
    bronze_dark: Handle<StandardMaterial>,
    iron: Handle<StandardMaterial>,
    wood: Handle<StandardMaterial>,
    trunk: Handle<StandardMaterial>,
    leaf_a: Handle<StandardMaterial>,
    leaf_b: Handle<StandardMaterial>,
    soil: Handle<StandardMaterial>,
    lawn: Handle<StandardMaterial>,
    hedge: Handle<StandardMaterial>,
    lamp_glass: Handle<StandardMaterial>,
}

fn mat(materials: &mut Assets<StandardMaterial>, r: f32, g: f32, b: f32, rough: f32) -> Handle<StandardMaterial> {
    materials.add(StandardMaterial { base_color: Color::srgb(r, g, b), perceptual_roughness: rough, ..default() })
}

struct Builder<'a, 'w, 's> {
    commands: &'a mut Commands<'w, 's>,
    meshes: &'a mut Assets<Mesh>,
    pal: Palette,
    raised: Vec<(Vec3, Vec3)>,
}

impl Builder<'_, '_, '_> {
    fn piece(&mut self, mesh: Mesh, material: &Handle<StandardMaterial>, tf: Transform) {
        self.commands.spawn((PlazaPiece, Mesh3d(self.meshes.add(mesh)), MeshMaterial3d(material.clone()), tf));
    }

    /// Caja con la cara superior a `top` (planta x0..x1, z0..z1).
    fn slab(&mut self, x0: f32, z0: f32, x1: f32, z1: f32, top: f32, thickness: f32, material: &Handle<StandardMaterial>) {
        let (sx, sz) = (x1 - x0, z1 - z0);
        self.piece(
            Cuboid::new(sx, thickness, sz).into(),
            material,
            Transform::from_xyz(x0 + sx / 2.0, top - thickness / 2.0, z0 + sz / 2.0),
        );
    }

    /// Losa elevada con colisionador (acera, isla, jardinera, banco…).
    fn raised_box(&mut self, center: Vec3, size: Vec3, material: &Handle<StandardMaterial>) {
        self.piece(Cuboid::from_size(size).into(), material, Transform::from_translation(center));
        self.raised.push((center, size));
    }

    fn box_at(&mut self, center: Vec3, size: Vec3, material: &Handle<StandardMaterial>) {
        self.piece(Cuboid::from_size(size).into(), material, Transform::from_translation(center));
    }

    fn box_rot(&mut self, center: Vec3, size: Vec3, rot: Quat, material: &Handle<StandardMaterial>) {
        self.piece(
            Cuboid::from_size(size).into(),
            material,
            Transform::from_translation(center).with_rotation(rot),
        );
    }

    fn sphere(&mut self, center: Vec3, radius: f32, scale: Vec3, material: &Handle<StandardMaterial>) {
        self.piece(
            Sphere::new(radius).into(),
            material,
            Transform::from_translation(center).with_scale(scale),
        );
    }

    fn cylinder(&mut self, center: Vec3, radius: f32, height: f32, material: &Handle<StandardMaterial>) {
        self.piece(Cylinder::new(radius, height).into(), material, Transform::from_translation(center));
    }

    /// Cápsula entre dos puntos (troncos, ramas, miembros de la estatua, riendas).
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

    fn cone(&mut self, center: Vec3, radius: f32, height: f32, rot: Quat, material: &Handle<StandardMaterial>) {
        self.piece(
            Cone::new(radius, height).into(),
            material,
            Transform::from_translation(center).with_rotation(rot),
        );
    }
}

/// Crea la plaza y devuelve las cajas elevadas (centro, tamaño) para la física.
pub fn spawn_plaza(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
) -> Vec<(Vec3, Vec3)> {
    let pal = Palette {
        pavement: mat(materials, 0.72, 0.68, 0.60, 0.95),
        pavement_dark: mat(materials, 0.58, 0.54, 0.47, 0.95),
        sidewalk: mat(materials, 0.66, 0.63, 0.57, 0.95),
        asphalt: mat(materials, 0.20, 0.20, 0.22, 0.9),
        line_white: mat(materials, 0.92, 0.92, 0.90, 0.8),
        line_yellow: mat(materials, 0.85, 0.68, 0.20, 0.8),
        stone: mat(materials, 0.74, 0.69, 0.60, 0.9),
        stone_dark: mat(materials, 0.55, 0.50, 0.43, 0.9),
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
        wood: mat(materials, 0.48, 0.33, 0.20, 0.85),
        trunk: mat(materials, 0.38, 0.29, 0.21, 1.0),
        leaf_a: mat(materials, 0.30, 0.50, 0.27, 1.0),
        leaf_b: mat(materials, 0.38, 0.58, 0.32, 1.0),
        soil: mat(materials, 0.30, 0.23, 0.16, 1.0),
        lawn: mat(materials, 0.36, 0.52, 0.30, 1.0),
        hedge: mat(materials, 0.22, 0.40, 0.24, 1.0),
        lamp_glass: materials.add(StandardMaterial {
            base_color: Color::srgb(1.0, 0.92, 0.75),
            emissive: LinearRgba::rgb(1.6, 1.35, 0.95),
            ..default()
        }),
    };
    let mut b = Builder { commands, meshes, pal, raised: Vec::new() };
    ground(&mut b);
    gardens(&mut b);
    monument(&mut b);
    furniture(&mut b);
    b.raised
}

fn ground(b: &mut Builder) {
    // Base del distrito y viales perimetrales.
    b.slab(256.0, 0.0, 528.0, 272.0, -0.07, 0.05, &b.pal.pavement_dark.clone());
    let asphalt = b.pal.asphalt.clone();
    b.slab(256.0, 0.0, 272.0, 272.0, -0.05, 0.04, &asphalt); // oeste
    b.slab(512.0, 0.0, 528.0, 272.0, -0.05, 0.04, &asphalt); // este
    b.slab(256.0, 0.0, 528.0, 16.0, -0.05, 0.04, &asphalt); // norte
    b.slab(256.0, 256.0, 528.0, 272.0, -0.05, 0.04, &asphalt); // sur
    // Calzadas de la cruz central.
    b.slab(272.0, 128.0, 512.0, 144.0, -0.05, 0.04, &asphalt); // este-oeste
    b.slab(368.0, 16.0, 400.0, 256.0, -0.05, 0.04, &asphalt); // norte-sur
    // Manzanas: pavimento de acera con junta cada 8 m.
    let pavement = b.pal.pavement.clone();
    let joint = b.pal.pavement_dark.clone();
    for (x0, z0, x1, z1) in [
        (272.0, 16.0, 368.0, 128.0),
        (400.0, 16.0, 512.0, 128.0),
        (272.0, 144.0, 368.0, 256.0),
        (400.0, 144.0, 512.0, 256.0),
    ] {
        b.slab(x0, z0, x1, z1, -0.04, 0.04, &pavement);
        let mut x = x0 + 8.0;
        while x < x1 - 1.0 {
            b.slab(x - 0.06, z0, x + 0.06, z1, -0.025, 0.02, &joint);
            x += 8.0;
        }
        let mut z = z0 + 8.0;
        while z < z1 - 1.0 {
            b.slab(x0, z - 0.06, x1, z + 0.06, -0.025, 0.02, &joint);
            z += 8.0;
        }
    }
    // Aceras elevadas frente a las filas de fachada y a los lados de la cruz.
    let walk = b.pal.sidewalk.clone();
    let curb = |b: &mut Builder, x0: f32, z0: f32, x1: f32, z1: f32| {
        b.raised_box(
            Vec3::new((x0 + x1) / 2.0, 0.06, (z0 + z1) / 2.0),
            Vec3::new(x1 - x0, 0.12, z1 - z0),
            &walk,
        );
    };
    curb(b, 272.0, 123.5, 368.0, 128.0); // fachada norte, ala oeste
    curb(b, 400.0, 123.5, 512.0, 128.0); // fachada norte, ala este
    curb(b, 272.0, 144.0, 368.0, 148.5); // fachada sur, ala oeste
    curb(b, 400.0, 144.0, 512.0, 148.5); // fachada sur, ala este
    curb(b, 364.0, 16.0, 368.0, 123.5);
    curb(b, 364.0, 148.5, 368.0, 256.0);
    curb(b, 400.0, 16.0, 404.0, 123.5);
    curb(b, 400.0, 148.5, 404.0, 256.0);
    // Isla peatonal central y brazos de pavimento sobre las calzadas.
    let island = b.pal.pavement.clone();
    b.raised_box(Vec3::new(384.0, 0.07, 136.0), Vec3::new(24.0, 0.14, 24.0), &island);
    // Junta de losas de la isla (cada 4 m).
    for i in -2..=2 {
        let o = i as f32 * 4.0;
        b.slab(384.0 + o - 0.05, 124.0, 384.0 + o + 0.05, 148.0, 0.155, 0.02, &joint);
        b.slab(372.0, 136.0 + o - 0.05, 396.0, 136.0 + o + 0.05, 0.155, 0.02, &joint);
    }
    // Mediana peatonal en los brazos (sin elevar: paso a nivel con la calzada).
    b.slab(288.0, 132.5, 372.0, 139.5, -0.03, 0.03, &island);
    b.slab(396.0, 132.5, 480.0, 139.5, -0.03, 0.03, &island);
    b.slab(380.5, 32.0, 387.5, 124.0, -0.03, 0.03, &island);
    b.slab(380.5, 148.0, 387.5, 240.0, -0.03, 0.03, &island);
    // Juntas y bordes de las medianas peatonales.
    let mut x = 292.0;
    while x < 478.0 {
        if !(368.0..400.0).contains(&x) {
            b.slab(x - 0.05, 132.5, x + 0.05, 139.5, -0.015, 0.02, &joint);
        }
        x += 4.0;
    }
    let mut z = 36.0;
    while z < 238.0 {
        if !(124.0..148.0).contains(&z) {
            b.slab(380.5, z - 0.05, 387.5, z + 0.05, -0.015, 0.02, &joint);
        }
        z += 4.0;
    }
    // Pasos de peatones (cebras) en los cuatro accesos a la isla.
    let white = b.pal.line_white.clone();
    for i in 0..11 {
        let z = 129.2 + i as f32 * 1.35;
        b.slab(360.5, z, 366.5, z + 0.65, -0.035, 0.02, &white);
        b.slab(401.5, z, 407.5, z + 0.65, -0.035, 0.02, &white);
    }
    for i in 0..22 {
        let x = 369.5 + i as f32 * 1.35;
        b.slab(x, 116.5, x + 0.65, 122.5, -0.035, 0.02, &white);
        b.slab(x, 149.5, x + 0.65, 155.5, -0.035, 0.02, &white);
    }
    // Líneas de carril discontinuas en calzadas perimetrales y de la cruz.
    let yellow = b.pal.line_yellow.clone();
    let dash = |b: &mut Builder, x: f32, z: f32, horizontal: bool| {
        if horizontal {
            b.slab(x, z - 0.09, x + 3.0, z + 0.09, -0.035, 0.02, &yellow);
        } else {
            b.slab(x - 0.09, z, x + 0.09, z + 3.0, -0.035, 0.02, &yellow);
        }
    };
    let mut x = 276.0;
    while x < 508.0 {
        if !(356.0..412.0).contains(&x) {
            dash(b, x, 130.2, true);
            dash(b, x, 141.8, true);
        }
        x += 8.0;
    }
    let mut z = 20.0;
    while z < 252.0 {
        if !(112.0..160.0).contains(&z) {
            dash(b, 371.5, z, false);
            dash(b, 396.5, z, false);
        }
        z += 8.0;
    }
    let mut x = 260.0;
    while x < 524.0 {
        dash(b, x, 8.0, true);
        dash(b, x, 264.0, true);
        x += 8.0;
    }
    let mut z = 4.0;
    while z < 268.0 {
        dash(b, 264.0, z, false);
        dash(b, 520.0, z, false);
        z += 8.0;
    }
}


/// Jardines de los cuadrantes tras las filas de fachada (césped, setos, paseos y
/// arbolado): llenan las manzanas sin inventar edificios donde aún no se ha importado.
fn gardens(b: &mut Builder) {
    let lawn = b.pal.lawn.clone();
    let hedge = b.pal.hedge.clone();
    let path = b.pal.pavement.clone();
    // (x0, z0, x1, z1) sin solapar las parcelas importadas.
    let plots = [
        (280.0, 56.0, 360.0, 88.0),   // noroeste, entre filas
        (472.0, 56.0, 504.0, 120.0),  // noreste, ala este
        (280.0, 184.0, 360.0, 216.0), // suroeste, entre filas
        (472.0, 152.0, 504.0, 216.0), // sureste, ala este
    ];
    for (x0, z0, x1, z1) in plots {
        b.slab(x0, z0, x1, z1, -0.02, 0.04, &lawn);
        // Seto perimetral con huecos en los paseos.
        let h = 0.55;
        b.raised_box(Vec3::new((x0 + x1) / 2.0, h / 2.0, z0 + 0.4), Vec3::new(x1 - x0, h, 0.8), &hedge);
        b.raised_box(Vec3::new((x0 + x1) / 2.0, h / 2.0, z1 - 0.4), Vec3::new(x1 - x0, h, 0.8), &hedge);
        b.raised_box(Vec3::new(x0 + 0.4, h / 2.0, (z0 + z1) / 2.0), Vec3::new(0.8, h, z1 - z0), &hedge);
        b.raised_box(Vec3::new(x1 - 0.4, h / 2.0, (z0 + z1) / 2.0), Vec3::new(0.8, h, z1 - z0), &hedge);
        // Paseo en cruz.
        let (cx, cz) = ((x0 + x1) / 2.0, (z0 + z1) / 2.0);
        b.slab(x0, cz - 1.6, x1, cz + 1.6, -0.005, 0.03, &path);
        b.slab(cx - 1.6, z0, cx + 1.6, z1, -0.005, 0.03, &path);
    }
    // Arbolado de los jardines (en los cuarteles, fuera de los paseos).
    let mut v = 0;
    for (x0, z0, x1, z1) in plots {
        let (cx, cz) = ((x0 + x1) / 2.0, (z0 + z1) / 2.0);
        for (x, z) in [
            ((x0 + cx) / 2.0, (z0 + cz) / 2.0),
            ((cx + x1) / 2.0, (z0 + cz) / 2.0),
            ((x0 + cx) / 2.0, (cz + z1) / 2.0),
            ((cx + x1) / 2.0, (cz + z1) / 2.0),
        ] {
            tree(b, x, z, v);
            v += 1;
        }
    }
}

/// Monumento ecuestre a Jaume I: pedestal de piedra y estatua de bronce procedural
/// (volumen reconocible; el modelo de Nico queda fuera hasta confirmar su licencia).
fn monument(b: &mut Builder) {
    let (cx, cz) = (384.0, 136.0);
    let stone = b.pal.stone.clone();
    let stone_dark = b.pal.stone_dark.clone();
    // Gradas.
    b.raised_box(Vec3::new(cx, 0.23, cz), Vec3::new(15.0, 0.18, 15.0), &stone_dark);
    b.raised_box(Vec3::new(cx, 0.41, cz), Vec3::new(12.0, 0.18, 12.0), &stone);
    b.raised_box(Vec3::new(cx, 0.59, cz), Vec3::new(9.0, 0.18, 9.0), &stone_dark);
    // Pedestal: base, fuste con paneles y cornisa.
    b.raised_box(Vec3::new(cx, 0.95, cz), Vec3::new(5.6, 0.55, 5.6), &stone);
    b.raised_box(Vec3::new(cx, 2.05, cz), Vec3::new(4.4, 1.7, 4.4), &stone);
    for (dx, dz, sx, sz) in [
        (0.0, -2.24, 3.2, 0.1),
        (0.0, 2.24, 3.2, 0.1),
        (-2.24, 0.0, 0.1, 3.2),
        (2.24, 0.0, 0.1, 3.2),
    ] {
        b.box_at(Vec3::new(cx + dx, 2.05, cz + dz), Vec3::new(sx, 1.15, sz), &stone_dark);
    }
    b.raised_box(Vec3::new(cx, 3.02, cz), Vec3::new(5.2, 0.28, 5.2), &stone);
    b.raised_box(Vec3::new(cx, 3.28, cz), Vec3::new(4.6, 0.24, 4.6), &stone_dark);
    statue(b, Vec3::new(cx, 3.40, cz));
}

/// Estatua: caballo al paso mirando al oeste (−X) y jinete con espada alzada.
/// `base` es la cara superior del pedestal; todo en metros relativos a ella.
fn statue(b: &mut Builder, base: Vec3) {
    let bronze = b.pal.bronze.clone();
    let dark = b.pal.bronze_dark.clone();
    let p = |x: f32, y: f32, z: f32| base + Vec3::new(-x, y, z); // frente local +x -> oeste
    // Cuerpo del caballo.
    b.limb(p(-1.05, 1.95, 0.0), p(1.0, 2.0, 0.0), 0.56, &bronze);
    b.sphere(p(0.92, 2.02, 0.0), 0.58, Vec3::ONE, &bronze);
    b.sphere(p(-0.98, 2.08, 0.0), 0.60, Vec3::ONE, &bronze);
    // Cuello, cabeza, hocico, orejas y crin.
    b.limb(p(1.02, 2.15, 0.0), p(1.68, 3.02, 0.0), 0.38, &bronze);
    b.limb(p(1.68, 3.18, 0.0), p(2.28, 3.02, 0.0), 0.235, &bronze);
    b.box_rot(p(2.44, 2.98, 0.0), Vec3::new(0.34, 0.24, 0.26), Quat::from_rotation_z(0.25), &dark);
    for s in [-1.0f32, 1.0] {
        b.cone(p(1.66, 3.62, s * 0.13), 0.09, 0.34, Quat::from_rotation_z(-0.25), &dark);
    }
    b.box_rot(p(1.28, 2.95, 0.0), Vec3::new(0.16, 1.15, 0.14), Quat::from_rotation_z(-0.72), &dark);
    // Patas: tres apoyadas y la delantera izquierda levantada al paso.
    let leg = |b: &mut Builder, hip: Vec3, knee: Vec3, hoof: Vec3| {
        b.limb(hip, knee, 0.19, &bronze);
        b.limb(knee, hoof + Vec3::new(0.0, 0.10, 0.0), 0.13, &bronze);
        b.box_at(hoof + Vec3::new(0.0, 0.05, 0.0), Vec3::new(0.30, 0.11, 0.22), &dark);
    };
    leg(b, p(0.82, 1.75, 0.34), p(0.92, 0.95, 0.36), p(0.98, 0.0, 0.36));
    leg(b, p(0.82, 1.75, -0.34), p(1.28, 1.05, -0.36), p(0.95, 0.55, -0.36)); // levantada
    leg(b, p(-0.92, 1.78, 0.34), p(-1.02, 0.95, 0.36), p(-0.92, 0.0, 0.36));
    leg(b, p(-0.92, 1.78, -0.34), p(-0.80, 0.95, -0.36), p(-0.68, 0.0, -0.36));
    // Cola.
    b.limb(p(-1.48, 2.25, 0.0), p(-1.78, 1.25, 0.0), 0.16, &dark);
    b.limb(p(-1.78, 1.25, 0.0), p(-1.66, 0.55, 0.0), 0.12, &dark);
    // Gualdrapa y silla.
    for s in [-1.0f32, 1.0] {
        b.box_at(p(-0.05, 2.18, s * 0.56), Vec3::new(1.05, 0.72, 0.09), &dark);
    }
    b.box_at(p(-0.05, 2.58, 0.0), Vec3::new(0.78, 0.20, 0.88), &dark);
    // Jinete: piernas, torso, capa, cabeza con yelmo.
    for s in [-1.0f32, 1.0] {
        b.limb(p(0.05, 2.85, s * 0.30), p(0.42, 2.45, s * 0.62), 0.17, &bronze);
        b.limb(p(0.42, 2.45, s * 0.62), p(0.30, 1.78, s * 0.66), 0.13, &bronze);
        b.box_at(p(0.42, 1.72, s * 0.66), Vec3::new(0.36, 0.11, 0.16), &dark);
    }
    b.sphere(p(-0.05, 2.92, 0.0), 0.34, Vec3::new(1.0, 0.85, 1.0), &bronze);
    b.limb(p(-0.08, 2.95, 0.0), p(0.02, 3.78, 0.0), 0.31, &bronze);
    b.box_rot(p(-0.42, 3.15, 0.0), Vec3::new(0.12, 1.25, 0.78), Quat::from_rotation_z(0.30), &dark);
    b.sphere(p(0.06, 4.18, 0.0), 0.245, Vec3::ONE, &bronze);
    b.cylinder(p(0.06, 4.38, 0.0), 0.31, 0.10, &dark);
    b.cone(p(0.06, 4.68, 0.0), 0.29, 0.52, Quat::IDENTITY, &bronze);
    // Brazo derecho alzado con espada; izquierdo a las riendas, con escudo.
    b.limb(p(0.02, 3.68, -0.34), p(0.34, 4.22, -0.58), 0.125, &bronze);
    b.limb(p(0.34, 4.22, -0.58), p(0.52, 4.78, -0.66), 0.105, &bronze);
    b.box_at(p(0.56, 5.42, -0.68), Vec3::new(0.035, 1.15, 0.11), &dark);
    b.box_at(p(0.53, 4.86, -0.67), Vec3::new(0.10, 0.07, 0.42), &dark);
    b.limb(p(0.02, 3.68, 0.34), p(0.48, 3.30, 0.52), 0.125, &bronze);
    b.limb(p(0.48, 3.30, 0.52), p(0.86, 3.18, 0.34), 0.105, &bronze);
    b.limb(p(0.86, 3.18, 0.20), p(2.05, 3.12, 0.10), 0.028, &dark);
    b.limb(p(0.86, 3.18, 0.20), p(2.05, 3.12, -0.10), 0.028, &dark);
    // Escudo en el costado izquierdo.
    b.piece(
        Cylinder::new(0.46, 0.09).into(),
        &dark,
        Transform::from_translation(p(0.18, 3.28, 0.62)).with_rotation(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2)),
    );
    b.sphere(p(0.18, 3.28, 0.70), 0.16, Vec3::new(1.0, 1.0, 0.55), &bronze);
}

fn tree(b: &mut Builder, x: f32, z: f32, variant: usize) {
    let stone_dark = b.pal.stone_dark.clone();
    let soil = b.pal.soil.clone();
    b.raised_box(Vec3::new(x, 0.25, z), Vec3::new(1.5, 0.5, 1.5), &stone_dark);
    b.box_at(Vec3::new(x, 0.51, z), Vec3::new(1.3, 0.04, 1.3), &soil);
    let trunk = b.pal.trunk.clone();
    let top = Vec3::new(x, 2.9, z);
    b.limb(Vec3::new(x, 0.45, z), top, 0.19, &trunk);
    let leaf = if variant % 2 == 0 { b.pal.leaf_a.clone() } else { b.pal.leaf_b.clone() };
    let leaf2 = if variant % 2 == 0 { b.pal.leaf_b.clone() } else { b.pal.leaf_a.clone() };
    for (dx, dz, dy) in [(0.7, 0.2, 0.55), (-0.65, -0.3, 0.7), (0.1, 0.75, 0.45), (-0.2, -0.7, 0.5)] {
        b.limb(top, Vec3::new(x + dx, 2.9 + dy, z + dz), 0.07, &trunk);
    }
    b.sphere(Vec3::new(x, 4.25, z), 1.45, Vec3::new(1.0, 0.8, 1.0), &leaf);
    b.sphere(Vec3::new(x + 1.0, 3.7, z + 0.4), 1.0, Vec3::new(1.0, 0.82, 1.0), &leaf2);
    b.sphere(Vec3::new(x - 1.0, 3.8, z - 0.45), 0.95, Vec3::new(1.0, 0.82, 1.0), &leaf2);
    b.sphere(Vec3::new(x + 0.2, 3.6, z - 1.05), 0.9, Vec3::new(1.0, 0.82, 1.0), &leaf);
    b.sphere(Vec3::new(x - 0.25, 3.65, z + 1.05), 0.9, Vec3::new(1.0, 0.82, 1.0), &leaf2);
    b.sphere(Vec3::new(x + 0.55, 4.7, z - 0.5), 0.85, Vec3::new(1.0, 0.8, 1.0), &leaf2);
}

fn lamp(b: &mut Builder, x: f32, z: f32) {
    let iron = b.pal.iron.clone();
    b.cylinder(Vec3::new(x, 0.25, z), 0.22, 0.5, &iron);
    b.cylinder(Vec3::new(x, 2.75, z), 0.07, 5.0, &iron);
    b.raised.push((Vec3::new(x, 1.0, z), Vec3::new(0.35, 2.0, 0.35)));
    let glass = b.pal.lamp_glass.clone();
    b.sphere(Vec3::new(x, 5.45, z), 0.24, Vec3::ONE, &glass);
    b.cone(Vec3::new(x, 5.82, z), 0.36, 0.34, Quat::IDENTITY, &iron);
}

fn bench(b: &mut Builder, x: f32, z: f32, yaw_deg: f32) {
    let wood = b.pal.wood.clone();
    let iron = b.pal.iron.clone();
    let rot = Quat::from_rotation_y(yaw_deg.to_radians());
    let at = |dx: f32, dy: f32, dz: f32| Vec3::new(x, 0.0, z) + rot * Vec3::new(dx, dy, dz);
    for i in 0..3 {
        b.box_rot(at(0.0, 0.46, -0.18 + i as f32 * 0.18), Vec3::new(2.0, 0.06, 0.15), rot, &wood);
    }
    for i in 0..2 {
        let tilt = rot * Quat::from_rotation_x(-0.18);
        b.box_rot(at(0.0, 0.72 + i as f32 * 0.24, -0.34 - i as f32 * 0.045), Vec3::new(2.0, 0.16, 0.05), tilt, &wood);
    }
    for s in [-1.0f32, 1.0] {
        b.box_rot(at(s * 0.88, 0.23, 0.0), Vec3::new(0.08, 0.46, 0.55), rot, &iron);
        b.box_rot(at(s * 0.88, 0.68, -0.36), Vec3::new(0.08, 0.85, 0.08), rot, &iron);
    }
    let size = if yaw_deg % 180.0 == 0.0 { Vec3::new(2.0, 0.9, 0.7) } else { Vec3::new(0.7, 0.9, 2.0) };
    b.raised.push((Vec3::new(x, 0.45, z), size));
}

fn furniture(b: &mut Builder) {
    // Árboles en las aceras de fachada y en los brazos de la cruz.
    let mut variant = 0;
    for x in [292.0, 324.0, 444.0, 476.0] {
        tree(b, x, 125.6, variant);
        variant += 1;
        tree(b, x, 146.4, variant);
        variant += 1;
    }
    for z in [56.0, 88.0, 184.0, 216.0] {
        tree(b, 366.0, z, variant);
        variant += 1;
        tree(b, 402.0, z, variant);
        variant += 1;
    }
    // Farolas: esquinas de la isla y brazos.
    for (x, z) in [
        (374.0, 126.0),
        (394.0, 126.0),
        (374.0, 146.0),
        (394.0, 146.0),
        (324.0, 136.0),
        (444.0, 136.0),
        (370.0, 72.0),
        (398.0, 72.0),
        (370.0, 200.0),
        (398.0, 200.0),
    ] {
        lamp(b, x, z);
    }
    // Árboles y bancos en las medianas peatonales.
    for x in [308.0, 340.0, 428.0, 460.0] {
        tree(b, x, 136.0, variant);
        variant += 1;
    }
    for z in [64.0, 96.0, 176.0, 208.0] {
        tree(b, 384.0, z, variant);
        variant += 1;
    }
    // Bancos mirando al monumento desde la isla y las medianas.
    bench(b, 376.5, 136.0, 90.0);
    bench(b, 391.5, 136.0, -90.0);
    bench(b, 384.0, 128.5, 180.0);
    bench(b, 384.0, 143.5, 0.0);
    bench(b, 332.0, 136.0, 180.0);
    bench(b, 436.0, 136.0, 0.0);
    // Bolardos en las esquinas de la isla.
    let iron = b.pal.iron.clone();
    for (x, z) in [(372.6, 124.6), (395.4, 124.6), (372.6, 147.4), (395.4, 147.4)] {
        b.cylinder(Vec3::new(x, 0.45, z), 0.11, 0.75, &iron);
        b.sphere(Vec3::new(x, 0.86, z), 0.12, Vec3::ONE, &iron);
    }
}
