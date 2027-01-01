//! El suelo que se pisa, con sus cuestas y sus pasos inferiores.

use bevy::prelude::*;
pub use city_proto::city::{current, Point};
use city_proto::city::City;

/// ¿Está `p` dentro de un paso inferior, con la calle encima, o bajo un puente?
pub fn is_below(p: Vec3) -> bool {
    current().is_below(p.x, p.y, p.z)
}

/// Dónde acaba alguien a quien empujan ([`City::pushed`]), con el suelo igual de lejos que antes.
pub fn pushed(from: Vec3, to: Vec3) -> Vec3 {
    pushed_in(current(), from, to)
}

fn pushed_in(city: &City, from: Vec3, to: Vec3) -> Vec3 {
    let at = Vec3::from(city.pushed(from.to_array(), to.to_array()));
    let ground = |p: Vec3| city.ground_near(p.x, p.y, p.z);
    if at == from { from } else { at + Vec3::Y * (ground(at) - ground(from)) }
}

/// Por dónde huye quien tiene los pies en `from`, hacia `away`: recto, o por el rumbo libre más parecido si
/// hay por medio el muro o la barrera de un paso inferior, o la barandilla de un puente. Arrinconado, se
/// queda donde está.
pub fn flight(from: Vec3, away: Vec3, reach: f32) -> Vec<[f32; 3]> {
    flight_in(current(), from, away, reach)
}

fn flight_in(city: &City, from: Vec3, away: Vec3, reach: f32) -> Vec<[f32; 3]> {
    let here = from.to_array();
    let away = away.with_y(0.0) * reach;
    let to = [1.0, 0.5, 0.25].into_iter().find_map(|k| {
        let spots = [0.0f32, 30.0, -30.0, 60.0, -60.0, 90.0, -90.0, 120.0, -120.0].map(|deg| (from + Quat::from_rotation_y(deg.to_radians()) * away * k).to_array());
        spots.into_iter().find(|p| city.beside(here, *p) == *p)
    });
    vec![here, to.unwrap_or(here)]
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

#[cfg(test)]
mod tests {
    use super::*;
    use city_proto::underpass::{Tunnel, Underpass};

    /// Una ciudad llana con un paso inferior recto, con acera de servicio y barrera.
    fn with_tunnel() -> City {
        let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tools/ciudades/prueba_puentes");
        let mut city = City::load(std::path::Path::new(root)).unwrap();
        city.spans.clear();
        city.tunnels = vec![Tunnel::new(Underpass {
            name: "Prueba".into(),
            axis: vec![[0.0, 0.0, 0.0], [60.0, 0.0, -6.0], [160.0, 0.0, -6.0], [220.0, 0.0, 0.0]],
            half_width: 8.75,
            walkway: 1.2,
            barrier: true,
            covered: [1, 2],
            clearance: 5.0,
        })];
        city
    }

    /// Un coche aparta a quien está parado: sube con él a la acera o baja por la rampa, no se hunde ni flota.
    #[test]
    fn whoever_is_pushed_keeps_their_feet_on_the_ground() {
        let city = with_tunnel();
        let push = |from: [f32; 3], x: f32, z: f32| pushed_in(&city, from.into(), Vec3::new(x, from[1], z)).y;
        assert!((push([100.0, -5.15, 7.3], 100.0, 7.9) + 5.0).abs() < 1e-4, "a la acera");
        assert!((push([100.0, -5.0, 7.9], 100.0, 7.3) + 5.15).abs() < 1e-4, "a la calzada");
        assert!((push([30.0, -2.15, 4.0], 32.0, 4.0) + 2.35).abs() < 1e-4, "rampa abajo");
        let (road, barrier) = (Vec3::new(100.0, -5.15, 1.0), Vec3::new(100.0, -5.15, 0.1));
        assert_eq!(pushed_in(&city, road, barrier), road, "la barrera le para");
    }

    /// Dentro de un paso inferior con barrera en medio, quien huye no la cruza ni se mete en los muros, y
    /// tampoco se queda parado teniendo sitio. Fuera, recto.
    #[test]
    fn nobody_flees_through_the_barrier() {
        let city = with_tunnel();
        let t = &city.tunnels[0];
        let mut straight = 0;
        for k in 0..600 {
            let part = |f: f32| (k as f32 * f).fract();
            let side = if k % 2 == 0 { 1.0 } else { -1.0 };
            let (x, z) = (25.0 + 170.0 * part(0.618_034), side * (0.8 + 7.4 * part(0.414_214)));
            let from = Vec3::new(x, t.dip(x, z).unwrap().floor, z);
            let away = Quat::from_rotation_y(part(0.732_051) * std::f32::consts::TAU) * Vec3::X;
            for reach in [5.0, 14.0, 20.0] {
                let way = flight_in(&city, from, away, reach);
                let (a, b) = (Vec3::from(way[0]), Vec3::from(way[1]));
                assert!(a == from && a.distance(b) > 1.2, "no huye de {from} hacia {away}");
                straight += usize::from((b - a).normalize().dot(away) > 0.999);
                for i in 0..40 {
                    let at = |i: i32| a.lerp(b, i as f32 / 40.0).to_array();
                    assert!(!t.stops(at(i), at(i + 1)), "de {from} hacia {away} cruza en {:?}", at(i + 1));
                }
            }
        }
        assert!((300..1500).contains(&straight), "{straight} van rectos");
        let far = flight_in(&city, Vec3::new(50.0, 0.0, 60.0), Vec3::Z, 20.0);
        assert_eq!(far, vec![[50.0, 0.0, 60.0], [50.0, 0.0, 80.0]]);
    }
}
