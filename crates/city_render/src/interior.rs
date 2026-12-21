//! Pisos tipo héroe de planta baja (cocina y baño Quaternius CC0).
//!
//! El generador importado (`city_procgen` v10) amuebla cada planta con
//! salón/dormitorio/comedor/cocina/baño procedurales, pero en planta
//! baja deja libre el cuadrante frontal-este de cada volumen: ahí están
//! la habitación piloto Poly Haven de `d1_0_m05_14` y estos pisos tipo
//! héroe, con la cocina y el baño de verdad (Quaternius Ultimate House
//! Interior Pack, CC0; `assets/quaternius/`, importación y recoloreo en
//! `tools/quaternius/import.py`). La encimera corrida, los muebles altos,
//! el azulejo, el mueble del lavabo y el espejo son cajas procedurales
//! propias a juego. Cada pieza lleva su caja de colisión y el LOD hi/lo
//! por distancia de `city_render::meshy` (cambio a 25 m, como la piloto).
//!
//! Los rectángulos son subrectángulos del cuadrante libre medidos sobre
//! la huella de cada parcela (coordenadas locales, fachada a −Z); el
//! resto de la planta baja lo amuebla el generador sin solaparse.

use crate::breakable::{Breakable, PropBox, PropKind};
use bevy::prelude::*;

/// Distancia de cambio hi/lo, como la habitación piloto.
const LOD_DISTANCE: f32 = 25.0;
/// Cota del forjado de planta baja (losa interior de city_procgen).
const FLOOR_Y: f32 = 0.06;

struct HeroFlat {
    parcel: &'static str,
    center: Vec2,
    /// Giro de la parcela según su `facing` (city_types::Facing).
    yaw_deg: f32,
    /// Rectángulo local libre (x0, x1, z0, z1) dentro del cuadrante
    /// frontal-este de planta baja.
    rect: (f32, f32, f32, f32),
    /// Tramo u de la bancada de cocina con ventana existente: ahí no va
    /// azulejo ni mueble alto (la ventana queda sobre la encimera).
    window_u: Option<(f32, f32)>,
}

const FLATS: &[HeroFlat] = &[
    // Manzana oeste (facing West): cuadrante ancho y poco fondo.
    HeroFlat { parcel: "d1_0_m01_06", center: Vec2::new(288.0, 112.0), yaw_deg: 90.0,
               rect: (-6.5, 5.5, -1.2, 3.6), window_u: Some((3.1, 4.3)) },
    // Manzana norte-oeste (facing South): cuadrante casi cuadrado.
    HeroFlat { parcel: "d1_0_m03_06", center: Vec2::new(320.0, 112.0), yaw_deg: 180.0,
               rect: (0.2, 6.3, -8.9, -1.0), window_u: None },
    // Frente sureste (facing South): cuadrante largo tras la fachada.
    HeroFlat { parcel: "d1_0_m09_14", center: Vec2::new(416.0, 240.0), yaw_deg: 180.0,
               rect: (0.0, 13.0, -12.4, -9.4), window_u: None },
    // Frente este (facing East): cuadrante poco fondo en diagonal.
    HeroFlat { parcel: "d1_0_m14_09", center: Vec2::new(496.0, 160.0), yaw_deg: -90.0,
               rect: (4.5, 9.8, -8.6, -5.9), window_u: None },
];

/// Pieza colocada en coordenadas locales a la parcela.
struct Placed {
    /// Modelo Quaternius o `None` si es caja procedural (color, tamaño).
    model: Option<&'static str>,
    color: Color,
    size: Vec3,
    pos: Vec3,
    yaw_deg: f32,
    collider: bool,
}

/// Marco de bancada: u a lo largo de la pared, v hacia dentro de la
/// estancia. Como el `RunFrame` procedural de city_procgen.
#[derive(Clone, Copy)]
struct Frame {
    rect: (f32, f32, f32, f32),
    along_x: bool,
}

impl Frame {
    fn new(rect: (f32, f32, f32, f32)) -> Self {
        Self { rect, along_x: rect.1 - rect.0 >= rect.3 - rect.2 }
    }
    fn len(&self) -> f32 {
        if self.along_x { self.rect.1 - self.rect.0 } else { self.rect.3 - self.rect.2 }
    }
    fn depth(&self) -> f32 {
        if self.along_x { self.rect.3 - self.rect.2 } else { self.rect.1 - self.rect.0 }
    }
    /// Centro local y giro de una pieza de tamaño (su, sv) en (u, v),
    /// con el frente mirando hacia dentro de la estancia (+v).
    fn place(&self, u: f32, v: f32, su: f32, sv: f32) -> (Vec2, f32) {
        if self.along_x {
            (Vec2::new(self.rect.0 + u + su / 2.0, self.rect.3 - v - sv / 2.0), 180.0)
        } else {
            (Vec2::new(self.rect.0 + v + sv / 2.0, self.rect.2 + u + su / 2.0), 90.0)
        }
    }
    fn model(&self, out: &mut Vec<Placed>, name: &'static str, u: f32, v: f32, y: f32, size: Vec3) {
        let (c, yaw) = self.place(u, v, size.x, size.z);
        out.push(Placed {
            model: Some(name),
            color: Color::WHITE,
            size,
            pos: Vec3::new(c.x, y, c.y),
            yaw_deg: yaw,
            collider: true,
        });
    }
    /// Como `model` pero pegado a la pared de enfrente, mirando a la bancada.
    fn model_flip(&self, out: &mut Vec<Placed>, name: &'static str, u: f32, v: f32, y: f32, size: Vec3) {
        let (c, yaw) = if self.along_x {
            (Vec2::new(self.rect.0 + u + size.x / 2.0, self.rect.2 + v + size.z / 2.0), 0.0)
        } else {
            (Vec2::new(self.rect.1 - v - size.z / 2.0, self.rect.2 + u + size.x / 2.0), -90.0)
        };
        out.push(Placed {
            model: Some(name),
            color: Color::WHITE,
            size,
            pos: Vec3::new(c.x, y, c.y),
            yaw_deg: yaw,
            collider: true,
        });
    }
    fn bx(&self, out: &mut Vec<Placed>, color: Color, u: f32, v: f32, y: f32, size: Vec3, collider: bool) {
        let (c, yaw) = self.place(u, v, size.x, size.z);
        out.push(Placed {
            model: None,
            color,
            size,
            pos: Vec3::new(c.x, y + size.y / 2.0, c.y),
            yaw_deg: yaw,
            collider,
        });
    }
}

/// Tramos [0, len] sin el hueco de ventana, si lo hay.
fn segments(len: f32, window_u: Option<(f32, f32)>) -> Vec<(f32, f32)> {
    match window_u {
        None => vec![(0.0, len)],
        Some((a, b)) => [(0.0, a), (b, len)]
            .into_iter()
            .filter(|(x, y)| y - x > 0.05)
            .collect(),
    }
}

/// Juntas de la baldosa: líneas claras cada 0,6 m sobre la losa.
fn grout_floor(out: &mut Vec<Placed>, f: &Frame) {
    let mut u = 0.6;
    while u < f.len() - 0.1 {
        f.bx(out, srgb(0.86, 0.86, 0.82), u, 0.0, FLOOR_Y + 0.02,
             Vec3::new(0.015, 0.004, f.depth()), false);
        u += 0.6;
    }
    let mut v = 0.6;
    while v < f.depth() - 0.1 {
        f.bx(out, srgb(0.86, 0.86, 0.82), 0.0, v, FLOOR_Y + 0.02,
             Vec3::new(f.len(), 0.004, 0.015), false);
        v += 0.6;
    }
}

fn srgb(r: f32, g: f32, b: f32) -> Color {
    Color::srgb(r, g, b)
}

/// Cocina héroe: nevera, horno y fregadero Quaternius con encimera,
/// muebles altos y azulejo procedurales.
fn kitchen(out: &mut Vec<Placed>, rect: (f32, f32, f32, f32), window_u: Option<(f32, f32)>) {
    let f = Frame::new(rect);
    let len = f.len();
    // Baldosa y azulejo de la pared de la bancada.
    f.bx(out, srgb(0.66, 0.62, 0.56), 0.0, 0.0, FLOOR_Y, Vec3::new(len, 0.02, f.depth()), false);
    grout_floor(out, &f);
    let tile = srgb(0.72, 0.79, 0.75);
    for (a, b) in segments(len.min(4.75), window_u) {
        f.bx(out, tile, a, 0.14, FLOOR_Y + 0.88, Vec3::new(b - a, 0.72, 0.03), false);
        for y in [1.12, 1.36] {
            f.bx(out, srgb(0.88, 0.90, 0.87), a, 0.172, FLOOR_Y + y,
                 Vec3::new(b - a, 0.015, 0.005), false);
        }
    }
    // Nevera, horno y fregadero (dims del manifiesto Quaternius).
    f.model(out, "cocina_nevera", 0.08, 0.04, FLOOR_Y, Vec3::new(0.75, 1.91, 0.75));
    f.model(out, "cocina_horno", 0.90, 0.06, FLOOR_Y, Vec3::new(0.62, 0.84, 0.57));
    f.model(out, "cocina_fregadero", 1.58, 0.02, FLOOR_Y, Vec3::new(0.62, 0.92, 0.69));
    // Encimera corrida con frentes salvia tras el fregadero.
    let counter_u = 2.24;
    let counter_len = (len - counter_u - 0.08).clamp(0.0, 2.4);
    if counter_len > 0.45 {
        let sage = srgb(0.42, 0.50, 0.44);
        let sage_light = srgb(0.48, 0.57, 0.50);
        f.bx(out, sage, counter_u, 0.04, FLOOR_Y, Vec3::new(counter_len, 0.84, 0.58), true);
        f.bx(out, srgb(0.78, 0.74, 0.68), counter_u - 0.02, 0.02, FLOOR_Y + 0.84,
             Vec3::new(counter_len + 0.04, 0.05, 0.64), false);
        let doors = (counter_len / 0.6).floor().max(1.0);
        for i in 0..doors as usize {
            let u = counter_u + 0.05 + i as f32 * (counter_len / doors);
            f.bx(out, sage_light, u, 0.625, FLOOR_Y + 0.08,
                 Vec3::new(counter_len / doors - 0.10, 0.66, 0.02), false);
            f.bx(out, srgb(0.55, 0.57, 0.58), u + 0.12, 0.65, FLOOR_Y + 0.74,
                 Vec3::new(0.18, 0.03, 0.03), false);
        }
        // Muebles altos sobre la encimera y campana sobre el horno.
        let modules = (counter_len / 0.6).floor().max(1.0);
        for i in 0..modules as usize {
            let u = counter_u + i as f32 * (counter_len / modules);
            let w = counter_len / modules;
            if window_u.is_some_and(|(a, b)| u < b && u + w > a) {
                continue;
            }
            f.bx(out, sage, u + 0.02, 0.18, FLOOR_Y + 1.62, Vec3::new(w - 0.04, 0.78, 0.34), false);
            f.bx(out, sage_light, u + 0.07, 0.525, FLOOR_Y + 1.66,
                 Vec3::new(w - 0.14, 0.70, 0.02), false);
        }
        // Tabla y frutero sobre la encimera.
        let u = counter_u + counter_len - 0.45;
        f.bx(out, srgb(0.62, 0.48, 0.32), u, 0.18, FLOOR_Y + 0.89, Vec3::new(0.34, 0.03, 0.24), false);
        f.bx(out, srgb(0.82, 0.78, 0.70), u + 0.05, 0.22, FLOOR_Y + 0.92, Vec3::new(0.09, 0.16, 0.09), false);
        f.bx(out, srgb(0.62, 0.42, 0.30), u + 0.17, 0.24, FLOOR_Y + 0.92, Vec3::new(0.08, 0.12, 0.08), false);
    }
    f.bx(out, srgb(0.55, 0.57, 0.58), 0.90, 0.16, FLOOR_Y + 1.62, Vec3::new(0.62, 0.06, 0.50), false);
    f.bx(out, srgb(0.52, 0.54, 0.55), 1.04, 0.30, FLOOR_Y + 1.68, Vec3::new(0.34, 0.55, 0.34), false);
}

/// Baño héroe: bañera, WC, lavabo, lavadora y toallero Quaternius con
/// mueble, espejo, mampara y azulejo procedurales.
fn bathroom(out: &mut Vec<Placed>, rect: (f32, f32, f32, f32)) {
    let f = Frame::new(rect);
    let len = f.len();
    f.bx(out, srgb(0.58, 0.65, 0.67), 0.0, 0.0, FLOOR_Y, Vec3::new(len, 0.02, f.depth()), false);
    grout_floor(out, &f);
    f.bx(out, srgb(0.76, 0.83, 0.84), 0.0, 0.14, FLOOR_Y, Vec3::new(len, 1.55, 0.03), false);
    for y in [0.52, 1.04] {
        f.bx(out, srgb(0.90, 0.92, 0.91), 0.0, 0.172, FLOOR_Y + y,
             Vec3::new(len, 0.015, 0.005), false);
    }
    // Bañera con mampara de cristal y alfombrilla.
    f.model(out, "bano_banera", 0.08, 0.05, FLOOR_Y, Vec3::new(1.70, 0.55, 0.70));
    f.bx(out, Color::srgba(0.78, 0.87, 0.89, 0.38), 0.60, 0.76, FLOOR_Y + 0.58, Vec3::new(1.15, 1.25, 0.02), false);
    f.bx(out, srgb(0.62, 0.42, 0.34), 0.40, 0.88, FLOOR_Y + 0.02, Vec3::new(1.0, 0.02, 0.5), false);
    // WC, lavabo sobre mueble con espejo y lavadora: tras la bañera si
    // la pared da de sí; si no, en la pared de enfrente.
    let mut u = 1.95;
    if len >= 3.4 {
        if u + 0.45 <= len {
            f.model(out, "bano_wc", u, 0.05, FLOOR_Y, Vec3::new(0.42, 0.67, 0.59));
            u += 0.62;
        }
        if u + 0.65 <= len {
            f.bx(out, srgb(0.50, 0.40, 0.30), u, 0.05, FLOOR_Y, Vec3::new(0.60, 0.52, 0.46), true);
            f.model(out, "bano_lavabo", u, 0.08, FLOOR_Y + 0.22, Vec3::new(0.60, 0.62, 0.35));
            f.bx(out, srgb(0.50, 0.40, 0.30), u + 0.03, 0.15, FLOOR_Y + 1.02, Vec3::new(0.54, 0.74, 0.02), false);
            f.bx(out, srgb(0.76, 0.83, 0.85), u + 0.06, 0.175, FLOOR_Y + 1.05, Vec3::new(0.48, 0.68, 0.01), false);
            u += 0.78;
        }
        if u + 0.65 <= len {
            f.model(out, "bano_lavadora", u, 0.05, FLOOR_Y, Vec3::new(0.60, 0.68, 0.62));
            u += 0.78;
        }
    } else {
        f.model_flip(out, "bano_wc", 0.10, 0.05, FLOOR_Y, Vec3::new(0.42, 0.67, 0.59));
        // Mueble y espejo de la pared de enfrente, a mano (bx mira a +v).
        let (c, yaw) = if f.along_x {
            (Vec2::new(f.rect.0 + 1.05, f.rect.2 + 0.28), 0.0)
        } else {
            (Vec2::new(f.rect.1 - 0.28, f.rect.2 + 1.05), -90.0)
        };
        out.push(Placed {
            model: None, color: srgb(0.50, 0.40, 0.30), size: Vec3::new(0.60, 0.52, 0.46),
            pos: Vec3::new(c.x, FLOOR_Y + 0.26, c.y), yaw_deg: yaw, collider: true,
        });
        let (mc, myaw) = if f.along_x {
            (Vec2::new(f.rect.0 + 1.05, f.rect.2 + 0.04), 0.0)
        } else {
            (Vec2::new(f.rect.1 - 0.04, f.rect.2 + 1.05), -90.0)
        };
        out.push(Placed {
            model: None, color: srgb(0.76, 0.83, 0.85), size: Vec3::new(0.48, 0.68, 0.02),
            pos: Vec3::new(mc.x, FLOOR_Y + 1.39, mc.y), yaw_deg: myaw, collider: false,
        });
        f.model_flip(out, "bano_lavabo", 0.75, 0.08, FLOOR_Y + 0.22, Vec3::new(0.60, 0.62, 0.35));
        if len >= 2.0 {
            f.model_flip(out, "bano_lavadora", 1.50, 0.05, FLOOR_Y, Vec3::new(0.60, 0.68, 0.62));
        }
        u = len;
    }
    if u + 0.60 <= len {
        // Toallero colgado: sin colisión (va a 1,15 m).
        let (c, yaw) = f.place(u, 0.16, 0.55, 0.08);
        out.push(Placed {
            model: Some("bano_toallero"),
            color: Color::WHITE,
            size: Vec3::new(0.55, 0.30, 0.08),
            pos: Vec3::new(c.x, FLOOR_Y + 1.15, c.y),
            yaw_deg: yaw,
            collider: false,
        });
    }
}

/// Distribución de un piso héroe en coordenadas locales: cocina y baño
/// partidos por un tabique con hueco de paso.
fn layout(flat: &HeroFlat) -> Vec<Placed> {
    let (x0, x1, z0, z1) = flat.rect;
    let mut out = Vec::new();
    let tone = srgb(0.90, 0.86, 0.76);
    if x1 - x0 >= z1 - z0 {
        let mid = x0 + (x1 - x0) * 0.55;
        kitchen(&mut out, (x0, mid - 0.08, z0, z1), flat.window_u);
        bathroom(&mut out, (mid + 0.08, x1, z0, z1));
        let gz = (z0 + z1) / 2.0;
        for (za, zb) in [(z0, gz - 0.45), (gz + 0.45, z1)] {
            if zb - za > 0.2 {
                out.push(Placed {
                    model: None, color: tone, size: Vec3::new(0.12, 2.85, zb - za),
                    pos: Vec3::new(mid, FLOOR_Y + 1.425, (za + zb) / 2.0),
                    yaw_deg: 0.0, collider: true,
                });
            }
        }
        out.push(Placed {
            model: None, color: tone, size: Vec3::new(0.12, 0.80, 0.9),
            pos: Vec3::new(mid, FLOOR_Y + 2.45, gz), yaw_deg: 0.0, collider: false,
        });
    } else {
        let mid = z0 + (z1 - z0) * 0.55;
        kitchen(&mut out, (x0, x1, z0, mid - 0.08), flat.window_u);
        bathroom(&mut out, (x0, x1, mid + 0.08, z1));
        let gx = (x0 + x1) / 2.0;
        for (xa, xb) in [(x0, gx - 0.45), (gx + 0.45, x1)] {
            if xb - xa > 0.2 {
                out.push(Placed {
                    model: None, color: tone, size: Vec3::new(xb - xa, 2.85, 0.12),
                    pos: Vec3::new((xa + xb) / 2.0, FLOOR_Y + 1.425, mid),
                    yaw_deg: 0.0, collider: true,
                });
            }
        }
        out.push(Placed {
            model: None, color: tone, size: Vec3::new(0.9, 0.80, 0.12),
            pos: Vec3::new(gx, FLOOR_Y + 2.45, mid), yaw_deg: 0.0, collider: false,
        });
    }
    out
}

/// Amuebla los pisos tipo héroe. Cada pieza es un [`Breakable`]:
/// `city_app::blast` le pone la colisión y el daño.
pub fn spawn_pisos_hero(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    assets: &AssetServer,
) {
    for flat in FLATS {
        let parcel_rot = Quat::from_rotation_y(flat.yaw_deg.to_radians());
        for p in layout(flat) {
            let local = Vec3::new(p.pos.x, 0.0, p.pos.z);
            let world = parcel_rot * local;
            let pos = Vec3::new(flat.center.x + world.x, p.pos.y, flat.center.y + world.z);
            let rot = Quat::from_rotation_y((flat.yaw_deg + p.yaw_deg).to_radians());
            let e = match p.model {
                Some(name) => {
                    crate::meshy::spawn_model(
                        commands, assets, "quaternius", name,
                        Transform::from_translation(pos).with_rotation(rot),
                        LOD_DISTANCE,
                    )
                }
                None => {
                    commands.spawn((
                        Name::new(format!("piso hero {}", flat.parcel)),
                        Mesh3d(meshes.add(Cuboid::from_size(p.size))),
                        MeshMaterial3d(materials.add(StandardMaterial {
                            base_color: p.color,
                            alpha_mode: if p.color.alpha() < 0.99 {
                                AlphaMode::Blend
                            } else {
                                AlphaMode::Opaque
                            },
                            perceptual_roughness: 0.35,
                            ..default()
                        })),
                        Transform::from_translation(pos).with_rotation(rot),
                    )).id()
                }
            };
            // Los modelos nacen en el suelo; las cajas, en su centro.
            let lift = if p.model.is_some() { p.size.y / 2.0 } else { 0.0 };
            // Un tabique llega casi al techo y no se desplaza.
            let kind = if p.model.is_none() && p.size.y > 1.9 { PropKind::Panel } else { PropKind::Furniture };
            commands.entity(e).insert(Breakable {
                solid: p.collider,
                ..Breakable::new(kind, p.size.y, vec![PropBox { center: Vec3::Y * lift, size: p.size, rot: Quat::IDENTITY }])
            });
        }
        // Luz cálida del piso, como la de la habitación piloto: el
        // interior solo recibe el ambiente global tras los escaparates.
        let (x0, x1, z0, z1) = flat.rect;
        let local = Vec3::new((x0 + x1) / 2.0, 0.0, (z0 + z1) / 2.0);
        let world = parcel_rot * local;
        commands.spawn((
            Name::new(format!("luz piso hero {}", flat.parcel)),
            PointLight {
                color: Color::srgb(1.0, 0.85, 0.65),
                intensity: 600.0,
                range: 14.0,
                shadow_maps_enabled: false,
                ..default()
            },
            Transform::from_xyz(flat.center.x + world.x, 2.3, flat.center.y + world.z),
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hero_pieces_stay_inside_their_rect() {
        for flat in FLATS {
            let (x0, x1, z0, z1) = flat.rect;
            let pieces = layout(flat);
            assert!(pieces.len() >= 18, "{}: {} piezas", flat.parcel, pieces.len());
            // Cocina y baño Quaternius presentes en cada piso.
            for name in ["cocina_nevera", "cocina_horno", "cocina_fregadero",
                         "bano_banera", "bano_wc", "bano_lavabo"] {
                assert!(
                    pieces.iter().any(|p| p.model == Some(name)),
                    "{} sin {name}",
                    flat.parcel
                );
            }
            for p in &pieces {
                assert!(
                    p.pos.x >= x0 - 0.01 && p.pos.x <= x1 + 0.01,
                    "{} x={} fuera de [{x0}, {x1}]",
                    flat.parcel, p.pos.x
                );
                assert!(
                    p.pos.z >= z0 - 0.01 && p.pos.z <= z1 + 0.01,
                    "{} z={} fuera de [{z0}, {z1}]",
                    flat.parcel, p.pos.z
                );
            }
        }
    }
}
