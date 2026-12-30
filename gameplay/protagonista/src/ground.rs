//! El suelo que se pisa, con sus cuestas y sus pasos inferiores.

use bevy::prelude::*;
pub use city_proto::city::{current, Point};

/// ¿Está `p` dentro de un paso inferior, con la calle encima, o bajo un puente?
pub fn is_below(p: Vec3) -> bool {
    current().is_below(p.x, p.y, p.z)
}

/// Dónde acaba alguien a quien empujan ([`City::pushed`]).
pub fn pushed(from: Vec3, to: Vec3) -> Vec3 {
    current().pushed(from.to_array(), to.to_array()).into()
}

/// Punto del plano a `y` metros del suelo.
pub fn spot(p: Point, y: f32) -> Vec3 {
    Vec3::new(p[0], current().ground(p[0], p[1]) + y, p[1])
}

/// Altura del suelo de la ciudad bajo `p` (0 en una llana). No cuenta lo construido encima. La altura
/// de `p` solo importa donde hay dos suelos: en un paso inferior y bajo un puente.
pub fn ground(p: Vec3) -> f32 {
    current().ground_near(p.x, p.y, p.z)
}

/// `p`, a `y` metros del suelo que tiene debajo.
pub fn on_ground(p: Vec3, y: f32) -> Vec3 {
    p.with_y(ground(p) + y)
}

/// Hacia dónde mira el suelo en `p`.
pub fn up(p: Vec3) -> Vec3 {
    let [east, south] = current().slope_near(p.x, p.y, p.z);
    if east == 0.0 && south == 0.0 { Vec3::Y } else { Vec3::new(-east, 1.0, -south).normalize() }
}

/// Giro para tumbar sobre la cuesta algo hecho para un suelo llano.
pub fn tilt(p: Vec3) -> Quat {
    Quat::from_rotation_arc(Vec3::Y, up(p))
}

/// Algo largo que mira hacia `dir` (en el plano) con su origen a `y` metros del suelo, apoyado en
/// la cuesta: el morro sube o baja con ella. `half` es lo que hay del centro a cada eje.
pub fn parked(at: Vec3, dir: Vec3, y: f32, half: f32) -> Transform {
    let dir = dir.with_y(0.0).normalize_or(Vec3::NEG_Z);
    let (front, back) = (ground(at + dir * half), ground(at - dir * half));
    let along = Vec3::new(dir.x, (front - back) / (2.0 * half), dir.z);
    Transform::from_translation(at.with_y((front + back) / 2.0 + y)).looking_to(along, up(at))
}

/// Del centro de un coche a cada eje (m), para [`parked`].
pub const AXLE_M: f32 = 1.35;

/// Distrito en el que cae `p`, o el más cercano.
pub fn zone(p: Vec3) -> usize {
    current().nearest_zone([p.x, p.z])
}

/// Red de tráfico de `p`: su número en `Traffic`. Los distritos unidos por calles comparten red.
pub fn net(p: Vec3) -> usize {
    current().network_of(zone(p))
}
