//! Muebles Poly Haven (CC0) y habitación piloto amueblada.
//!
//! Modelos en `assets/polyhaven/` (procedencia, autores y presupuestos en su
//! README/manifiesto; importación con `tools/polyhaven/import.py`). Misma
//! convención que Meshy: GLB con nodos `<nombre>-hi`/`-lo`, textura
//! KTX2/BC7 externa, origen en el suelo, metros, frente hacia +Z; se
//! instancia con el LOD por distancia de `city_render::meshy`.
//!
//! La habitación piloto es la planta baja de la parcela `d1_0_m05_14`
//! (frente sur de la plaza, portal en x≈350,7 z=253): el cuadrante sureste
//! que dejan los tabiques que genera `city_procgen` para el volumen mayor
//! (tabique oeste x local −3,2, tabique norte z local −7,9, fachada con
//! escaparates z local −13, centro de parcela en (352, 240)). Es un
//! salón-comedor con rincón de cama para que Nico juzgue los muebles en
//! captura; no es todavía el sistema de interiores amueblados (sin cocina
//! ni baño: Poly Haven no tiene, pendiente de Meshy). La alfombra es
//! procedural (dos cajas) porque tampoco hay en Poly Haven.
//!
//! El salón del primer piso, donde acaba la escalera, usa los mismos modelos: no
//! gasta más memoria de texturas.

use bevy::prelude::*;

const FLOOR_Y: f32 = 0.06;
/// Cambio hi/lo: dentro de la habitación siempre hi; desde la plaza, lo.
const LOD_DISTANCE: f32 = 25.0;

/// Instancia `assets/polyhaven/<name>.glb` con el transform dado.
pub fn spawn_polyhaven(
    commands: &mut Commands,
    assets: &AssetServer,
    name: &str,
    transform: Transform,
) -> Entity {
    crate::meshy::spawn_model(commands, assets, "polyhaven", name, transform, LOD_DISTANCE)
}

/// Una pieza colocada: nombre, centro local a la parcela (x, z), cota base,
/// giro en grados (0 = frente a +Z, hacia el tabique norte; 180 = frente a
/// la fachada) y caja de colisión (ancho, alto, fondo) si la lleva.
struct Piece {
    name: &'static str,
    x: f32,
    z: f32,
    y: f32,
    yaw_deg: f32,
    collider: Option<Vec3>,
}

const fn piece(
    name: &'static str,
    x: f32,
    z: f32,
    yaw_deg: f32,
    collider: Option<Vec3>,
) -> Piece {
    Piece { name, x, z, y: FLOOR_Y, yaw_deg, collider }
}

/// Distribución de la habitación piloto (coordenadas locales a la parcela;
/// puerta de la calle en x≈1,3 sobre la fachada z=−13, paso libre delante,
/// hueco del tabique norte en x≈−1,6 sin tapar).
const PIECES: &[Piece] = &[
    // Comedor al oeste, junto a la entrada.
    piece("mesa_comedor", -0.7, -10.55, 0.0, Some(Vec3::new(2.26, 0.8, 1.39))),
    piece("silla_comedor", -1.3, -9.35, 180.0, Some(Vec3::new(0.43, 0.95, 0.58))),
    piece("silla_comedor", -0.1, -9.35, 180.0, Some(Vec3::new(0.43, 0.95, 0.58))),
    piece("silla_comedor", -1.3, -11.75, 0.0, Some(Vec3::new(0.43, 0.95, 0.58))),
    piece("silla_comedor", -0.1, -11.75, 0.0, Some(Vec3::new(0.43, 0.95, 0.58))),
    // Salón en el centro: sofá contra el tabique norte mirando a la fachada,
    // mueble de TV contra la fachada entre escaparates.
    piece("estanteria", 2.45, -8.25, 180.0, Some(Vec3::new(1.37, 2.06, 0.58))),
    piece("mesa_auxiliar", 3.55, -8.45, 0.0, Some(Vec3::new(0.55, 0.55, 0.45))),
    piece("sofa", 5.2, -8.45, 180.0, Some(Vec3::new(2.73, 0.9, 0.93))),
    piece("mesa_baja", 5.2, -10.15, 90.0, Some(Vec3::new(0.6, 0.39, 1.2))),
    piece("mueble_tv", 5.2, -12.55, 0.0, Some(Vec3::new(2.44, 0.68, 0.52))),
    // TV de tubo sobre el mueble (Poly Haven no tiene TV plana).
    Piece { name: "tv", x: 5.2, z: -12.55, y: FLOOR_Y + 0.68, yaw_deg: 0.0,
            collider: Some(Vec3::new(0.6, 0.46, 0.47)) },
    piece("sillon", 7.05, -10.0, -135.0, Some(Vec3::new(0.82, 0.9, 0.99))),
    // Rincón de cama al este: cabecero contra el tabique norte.
    piece("cama", 8.55, -8.98, 180.0, Some(Vec3::new(1.49, 0.8, 2.04))),
    piece("mesilla", 9.65, -8.25, 180.0, Some(Vec3::new(0.57, 0.7, 0.42))),
    Piece { name: "lampara_mesa", x: 9.6, z: -8.3, y: FLOOR_Y + 0.7, yaw_deg: 90.0,
            collider: None },
    // Lámparas de techo (origen en el anclaje, cuelgan): sobre la mesa baja
    // y sobre el comedor. El forjado de planta 1 empieza a 3,05 m.
    Piece { name: "lampara_techo", x: 5.2, z: -10.3, y: 3.05, yaw_deg: 0.0, collider: None },
    Piece { name: "lampara_techo", x: -0.7, z: -10.55, y: 3.05, yaw_deg: 0.0, collider: None },
];

/// Suelo del primer piso.
const UPSTAIRS_Y: f32 = 3.30;

const fn upstairs(name: &'static str, x: f32, z: f32, yaw_deg: f32, collider: Option<Vec3>) -> Piece {
    Piece { name, x, z, y: UPSTAIRS_Y, yaw_deg, collider }
}

/// Salón del primer piso: entre la escalera (z local −1,5), la fachada oeste
/// (x local 9,5) y los tabiques (z local −6,8 y x local 2,2). Quedan libres el
/// paso de la escalera a la puerta (x local 3,3 a 4,2) y las ventanas.
const UPSTAIRS: &[Piece] = &[
    upstairs("sofa", 7.3, -6.25, 0.0, Some(Vec3::new(2.73, 0.9, 0.93))),
    upstairs("estanteria", 5.05, -6.42, 0.0, Some(Vec3::new(1.37, 2.06, 0.58))),
    upstairs("mesa_baja", 7.3, -4.95, 90.0, Some(Vec3::new(0.6, 0.39, 1.2))),
    upstairs("sillon", 8.75, -4.75, -65.0, Some(Vec3::new(0.82, 0.9, 0.99))),
    // De espaldas a la barandilla, frente al sofá.
    upstairs("mueble_tv", 5.3, -1.98, 180.0, Some(Vec3::new(2.44, 0.68, 0.52))),
    Piece { name: "tv", x: 5.0, z: -1.98, y: UPSTAIRS_Y + 0.68, yaw_deg: 180.0, collider: Some(Vec3::new(0.6, 0.46, 0.47)) },
    // En el lado de la ventana: en el otro tapa a quien sube por la escalera.
    Piece { name: "lampara_mesa", x: 4.35, z: -1.98, y: UPSTAIRS_Y + 0.68, yaw_deg: 90.0, collider: None },
    // El forjado del segundo piso empieza a 6,15 m.
    Piece { name: "lampara_techo", x: 7.3, z: -4.6, y: 6.15, yaw_deg: 0.0, collider: None },
];

/// Amuebla el salón del primer piso.
fn spawn_upstairs(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, assets: &AssetServer, center: Vec2) {
    use crate::breakable::{Breakable, Upstairs};
    let place = |x: f32, y: f32, z: f32| Transform::from_xyz(center.x - x, y, center.y - z);
    for p in UPSTAIRS {
        let tf = place(p.x, p.y, p.z).with_rotation(Quat::from_rotation_y((p.yaw_deg + 180.0).to_radians()));
        let e = spawn_polyhaven(commands, assets, p.name, tf);
        let size = p.collider.unwrap_or(Vec3::new(0.3, 0.45, 0.3));
        let mut body = Breakable::furniture(size, p.collider.is_some());
        if p.name == "lampara_techo" {
            // Cuelga: su caja va por debajo del anclaje.
            body.boxes[0].center.y = -size.y / 2.0;
        }
        commands.entity(e).insert((body, Upstairs));
        if p.name == "lampara_techo" {
            commands.spawn((
                Name::new("luz del primer piso"),
                PointLight { color: Color::srgb(1.0, 0.85, 0.65), intensity: 600.0, range: 9.0, shadow_maps_enabled: false, ..default() },
                Transform::from_xyz(0.0, -0.75, 0.0),
                ChildOf(e),
            ));
        }
    }
    for (size, y, color) in [(Vec3::new(3.4, 0.02, 2.4), 0.01, Color::srgb(0.16, 0.24, 0.30)), (Vec3::new(3.0, 0.024, 2.0), 0.012, Color::srgb(0.55, 0.47, 0.36))] {
        commands.spawn((
            Name::new("alfombra del primer piso"),
            Mesh3d(meshes.add(Cuboid::from_size(size))),
            MeshMaterial3d(materials.add(StandardMaterial { base_color: color, perceptual_roughness: 1.0, ..default() })),
            place(7.2, UPSTAIRS_Y + y, -4.6),
            Breakable::furniture(size, false),
            Upstairs,
        ));
    }
}

/// Amuebla la habitación piloto. Cada mueble es un [`crate::breakable::Breakable`]:
/// `city_app::blast` le pone la colisión y el daño.
pub fn spawn_habitacion_piloto(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    assets: &AssetServer,
    // Centro de la parcela, que mira al sur.
    center: Vec2,
) {
    spawn_upstairs(commands, meshes, materials, assets, center);
    let mut shelf = None;
    for p in PIECES {
        let pos = Vec3::new(center.x - p.x, p.y, center.y - p.z);
        let rot = Quat::from_rotation_y((p.yaw_deg + 180.0).to_radians());
        let tf = Transform::from_translation(pos).with_rotation(rot);
        let e = spawn_polyhaven(commands, assets, p.name, tf);
        if p.name == "estanteria" {
            shelf = Some((e, tf));
        }
        // La lámpara de techo cuelga de su origen: no se apoya, se queda.
        if p.name != "lampara_techo" {
            let size = p.collider.unwrap_or(Vec3::new(0.3, 0.45, 0.3));
            commands.entity(e).insert(crate::breakable::Breakable::furniture(size, p.collider.is_some()));
        }
    }
    // Alfombra procedural bajo la mesa baja: base y cenefa, sin colisión.
    let mut rug = |commands: &mut Commands, meshes: &mut Assets<Mesh>, size: Vec3, y: f32, color: Color| {
        commands.spawn((
            Name::new("alfombra piloto"),
            Mesh3d(meshes.add(Cuboid::from_size(size))),
            MeshMaterial3d(materials.add(StandardMaterial {
                base_color: color,
                perceptual_roughness: 1.0,
                ..default()
            })),
            Transform::from_xyz(center.x - 5.2, y, center.y + 10.35),
        ));
    };
    rug(commands, meshes, Vec3::new(3.4, 0.02, 2.4), FLOOR_Y + 0.01, Color::srgb(0.38, 0.18, 0.13));
    rug(commands, meshes, Vec3::new(3.0, 0.024, 2.0), FLOOR_Y + 0.012, Color::srgb(0.52, 0.33, 0.22));

    // Libros procedurales en la estantería (vacía de origen): lomos de
    // colores apagados sobre las baldas medidas del modelo (y locales
    // 0,39/0,67/0,96/1,28 sobre el suelo de la pieza). La estantería queda
    // en mundo en (349,55, 248,25) mirando a +Z por el giro South.
    let spine_colors = [
        Color::srgb(0.45, 0.20, 0.16), Color::srgb(0.20, 0.30, 0.38),
        Color::srgb(0.55, 0.45, 0.28), Color::srgb(0.25, 0.38, 0.26),
        Color::srgb(0.60, 0.55, 0.45), Color::srgb(0.35, 0.22, 0.30),
    ];
    let spine_mats: Vec<Handle<StandardMaterial>> = spine_colors
        .iter()
        .map(|c| materials.add(StandardMaterial { base_color: *c, perceptual_roughness: 0.9, ..default() }))
        .collect();
    let mut seed = 0x2545_u32;
    let mut rnd = move || {
        seed = seed.wrapping_mul(1103515245).wrapping_add(12345);
        (seed >> 16) as f32 / 65536.0
    };
    for board_y in [0.39_f32, 0.67, 0.96, 1.28] {
        let mut x = center.x - 3.02;
        while x < center.x - 1.95 {
            let w = 0.025 + rnd() * 0.035;
            let h = 0.20 + rnd() * 0.06;
            if rnd() < 0.12 {
                x += 0.06; // hueco entre grupos
                continue;
            }
            // Cuelga de la estantería: si se mueve o se rompe, van con ella.
            let mut tf = Transform::from_xyz(x + w / 2.0, FLOOR_Y + board_y + h / 2.0, center.y + 8.20);
            let (parent, shelf_tf) = shelf.expect("la estantería está en PIECES");
            let to_shelf = shelf_tf.rotation.inverse();
            tf.translation = to_shelf * (tf.translation - shelf_tf.translation);
            tf.rotation = to_shelf;
            commands.spawn((
                ChildOf(parent),
                Name::new("libro piloto"),
                Mesh3d(meshes.add(Cuboid::new(w, h, 0.20))),
                MeshMaterial3d(spine_mats[(rnd() * 6.0) as usize % 6].clone()),
                tf,
            ));
            x += w + 0.002;
        }
    }
    // Luz cálida de las dos lámparas de techo: el interior solo recibe el
    // ambiente global (los escaparates son cristal opaco) y los muebles
    // salían planos. Sin sombras: es luz de relleno de la habitación piloto.
    for (x, z) in [(5.2, -10.3), (-0.7, -10.55)] {
        commands.spawn((
            Name::new("luz habitacion piloto"),
            PointLight {
                color: Color::srgb(1.0, 0.85, 0.65),
                intensity: 600.0,
                range: 14.0,
                shadow_maps_enabled: false,
                ..default()
            },
            Transform::from_xyz(center.x - x, 2.3, center.y - z),
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pieces_stay_inside_the_pilot_room() {
        // Cuadrante sureste de d1_0_m05_14: tabiques x=-3,2 / z=-7,9,
        // fachada z=-13, retranqueo este x≈10. Centros dentro, con margen.
        for p in PIECES {
            assert!(p.x > -3.2 && p.x < 10.0, "{} x={}", p.name, p.x);
            assert!(p.z > -13.0 && p.z < -7.9, "{} z={}", p.name, p.z);
        }
    }

    /// Los muebles de arriba no cierran el paso que va de la escalera a la
    /// puerta del tabique, ni se montan unos en otros.
    #[test]
    fn upstairs_leaves_the_way_from_the_stairs_free() {
        let solid: Vec<(&str, Vec2, Vec2)> = UPSTAIRS
            .iter()
            .filter(|p| p.y == UPSTAIRS_Y)
            .filter_map(|p| {
                let s = p.collider?;
                let (sin, cos) = p.yaw_deg.to_radians().sin_cos();
                Some((p.name, Vec2::new(p.x, p.z), Vec2::new(s.x * cos.abs() + s.z * sin.abs(), s.x * sin.abs() + s.z * cos.abs()) / 2.0))
            })
            .collect();
        for (k, (name, at, half)) in solid.iter().enumerate() {
            assert!(at.x + half.x < 9.45 && at.x - half.x > 2.3 && at.y - half.y > -6.78 && at.y + half.y < -1.6, "{name} se sale del salón");
            // De la escalera a la puerta, con sitio para los hombros.
            for i in 0..=40 {
                let p = Vec2::new(8.55, -2.9).lerp(Vec2::new(3.8, -5.2), i as f32 / 40.0);
                let gap = ((p - *at).abs() - *half).max(Vec2::ZERO).length();
                assert!(gap > 0.45, "{name} estorba en {p}: quedan {gap:.2} m");
            }
            for (other, b, h) in &solid[k + 1..] {
                let d = (*at - *b).abs() - (*half + *h);
                assert!(d.x > 0.0 || d.y > 0.0, "{name} se mete en {other}");
            }
        }
    }
}
