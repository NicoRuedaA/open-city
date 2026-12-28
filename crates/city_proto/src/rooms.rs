//! Casas con interior que no salen de `parcels/`, sino del decorado (`ciudades/<id>/rooms.toml`).
//!
//! La casa y sus muebles son modelos. Aquí está lo que el juego necesita saber para que se pueda
//! entrar: qué trozo de suelo es suyo (ahí no hay acera ni cuesta: se pisa su suelo), a qué altura
//! está cada piso, dónde cae la puerta y por dónde se sube.

use crate::city::Point;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rooms {
    #[serde(default, rename = "room")]
    pub rooms: Vec<Room>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Room {
    pub name: String,
    /// Las cuatro esquinas de la planta, en orden.
    pub corners: [Point; 4],
    /// Altura de cada piso, de abajo arriba.
    pub floors: Vec<f32>,
    /// Un punto de la calle delante de la puerta y otro justo dentro.
    pub door: [Point; 2],
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stairs: Option<Stairs>,
}

/// Escalera del primer piso de `floors` al segundo.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Stairs {
    /// Por dónde se va de la puerta al pie sin tropezar con los muebles.
    pub aisle: Point,
    pub foot: Point,
    pub top: Point,
    /// Ya arriba, fuera de la escalera.
    pub landing: Point,
    pub half_width: f32,
}

fn gap(a: Point, b: Point) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

impl Stairs {
    /// Parte de la escalera que se lleva subida en el punto (0 a 1), si cae en ella.
    fn climbed(&self, p: Point) -> Option<f32> {
        let (d, len) = ([self.top[0] - self.foot[0], self.top[1] - self.foot[1]], gap(self.foot, self.top));
        let q = [p[0] - self.foot[0], p[1] - self.foot[1]];
        let along = (q[0] * d[0] + q[1] * d[1]) / (len * len);
        let aside = (q[0] * d[1] - q[1] * d[0]).abs() / len;
        ((0.0..=1.0).contains(&along) && aside <= self.half_width).then_some(along)
    }
}

/// Lo que se sube de un paso, y algo más: el suelo que manda es el más alto hasta aquí (m).
const REACH_M: f32 = 0.5;

impl Room {
    pub fn contains(&self, x: f32, z: f32) -> bool {
        // Casi siempre se pregunta por sitios que están lejos.
        let c = &self.corners;
        if (x - c[0][0]).abs() > 40.0 || (z - c[0][1]).abs() > 40.0 {
            return false;
        }
        let side = |k: usize| {
            let (a, b) = (c[k], c[(k + 1) % 4]);
            (b[0] - a[0]) * (z - a[1]) - (b[1] - a[1]) * (x - a[0])
        };
        let s = [side(0), side(1), side(2), side(3)];
        s.iter().all(|v| *v >= 0.0) || s.iter().all(|v| *v <= 0.0)
    }

    fn on_stairs(&self, p: Point) -> Option<f32> {
        let (low, high) = (*self.floors.first()?, *self.floors.get(1)?);
        Some(low + (high - low) * self.stairs.as_ref()?.climbed(p)?)
    }

    /// Altura del suelo que tiene debajo algo que está a la altura `y`.
    pub fn ground_near(&self, x: f32, y: f32, z: f32) -> f32 {
        // Encima de la escalera, el piso de arriba tiene el hueco.
        if let Some(h) = self.on_stairs([x, z]) {
            return if h <= y + REACH_M { h } else { self.floors[0] };
        }
        self.floors[self.storey(y)]
    }

    /// Piso en el que está lo que hay a la altura `y`.
    fn storey(&self, y: f32) -> usize {
        self.floors.iter().rposition(|h| *h <= y + REACH_M).unwrap_or(0)
    }

    /// De la puerta al piso `n`, por la escalera.
    fn up(&self, n: usize) -> Vec<[f32; 3]> {
        let at = |p: Point, y: f32| [p[0], y, p[1]];
        match (&self.stairs, n) {
            (Some(s), 1..) => vec![at(s.aisle, self.floors[0]), at(s.foot, self.floors[0]), at(s.top, self.floors[1]), at(s.landing, self.floors[1])],
            _ => Vec::new(),
        }
    }

    /// Un sitio de la planta en el piso de `y`: `across` y `deep`, de 0 a 1, dicen cuál.
    pub fn spot(&self, across: f32, deep: f32, y: f32) -> [f32; 3] {
        // Sin arrimarse a las paredes.
        let [u, v] = [across, deep].map(|k| 0.12 + 0.76 * k.clamp(0.0, 1.0));
        let c = &self.corners;
        let [x, z] = [0, 1].map(|k| (c[0][k] * (1.0 - u) + c[1][k] * u) * (1.0 - v) + (c[3][k] * (1.0 - u) + c[2][k] * u) * v);
        [x, self.floors[self.storey(y)], z]
    }

    /// Punto del contorno de la planta por el que se pasa de `a` a `b`, y qué parte del camino se lleva.
    fn crossing(&self, a: Point, b: Point) -> Option<(Point, f32)> {
        let cross = |p: Point, q: Point| p[0] * q[1] - p[1] * q[0];
        let d = [b[0] - a[0], b[1] - a[1]];
        (0..4).find_map(|k| {
            let (p, q) = (self.corners[k], self.corners[(k + 1) % 4]);
            let (e, to) = ([q[0] - p[0], q[1] - p[1]], [p[0] - a[0], p[1] - a[1]]);
            let turn = cross(d, e);
            let (t, u) = (cross(to, e) / turn, cross(to, d) / turn);
            (turn != 0.0 && (0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u)).then_some(([a[0] + d[0] * t, a[1] + d[1] * t], t))
        })
    }

    /// Entre alguien de dentro y alguien de fuera, ¿pasa la mirada por la puerta?
    fn through_door(&self, a: [f32; 3], b: [f32; 3]) -> bool {
        const HALF_M: f32 = 0.5;
        const HIGH_M: f32 = 2.7;
        let (Some((p, t)), Some((door, _))) = (self.crossing([a[0], a[2]], [b[0], b[2]]), self.crossing(self.door[0], self.door[1])) else { return false };
        let above = a[1] + (b[1] - a[1]) * t - self.floors[0];
        gap(p, door) < HALF_M && (-0.2..HIGH_M).contains(&above)
    }

    /// De la calle al último piso, pasando por la puerta y la escalera.
    pub fn tour(&self) -> Vec<[f32; 3]> {
        let mut out = self.door.map(|p| [p[0], self.floors[0], p[1]]).to_vec();
        out.extend(self.up(self.floors.len() - 1));
        out
    }

    pub fn problems(&self) -> Vec<String> {
        let mut out = Vec::new();
        let who = format!("rooms.toml: la casa «{}»", self.name);
        if self.floors.is_empty() || self.floors.windows(2).any(|w| w[1] - w[0] < 2.2) {
            out.push(format!("{who} necesita al menos un piso, y 2,2 m entre uno y otro"));
            return out;
        }
        let turn = |k: usize| {
            let (a, b, c) = (self.corners[k], self.corners[(k + 1) % 4], self.corners[(k + 2) % 4]);
            (b[0] - a[0]) * (c[1] - b[1]) - (b[1] - a[1]) * (c[0] - b[0])
        };
        if (0..4).any(|k| turn(k).abs() < 0.1 || turn(k).signum() != turn(0).signum()) {
            out.push(format!("{who}: las cuatro esquinas (`corners`) van en orden, alrededor de la planta"));
        }
        let holds = |p: Point| self.contains(p[0], p[1]);
        if holds(self.door[0]) || !holds(self.door[1]) {
            out.push(format!("{who}: `door` va de un punto de la calle a otro de dentro"));
        }
        if let Some(s) = &self.stairs {
            if self.floors.len() < 2 {
                out.push(format!("{who} tiene escalera, pero un solo piso"));
            } else if gap(s.foot, s.top) < (self.floors[1] - self.floors[0]) * 1.2 {
                out.push(format!("{who}: la escalera es demasiado empinada"));
            }
            if [s.aisle, s.foot, s.top, s.landing].into_iter().any(|p| !holds(p)) {
                out.push(format!("{who}: la escalera se sale de la planta"));
            }
        }
        out
    }
}

/// ¿Se ven los puntos `a` y `b`, por lo que toca a estas casas? De la calle a dentro solo se ve por la
/// puerta.
pub fn in_sight(rooms: &[Room], a: [f32; 3], b: [f32; 3]) -> bool {
    rooms.iter().filter(|r| r.contains(a[0], a[2]) != r.contains(b[0], b[2])).all(|r| r.through_door(a, b))
}

/// Camino a pie de `from` a `to` en línea recta, salvo en las casas: ahí se entra y se sale por la
/// puerta, y se cambia de piso por la escalera.
pub fn way(rooms: &[Room], from: [f32; 3], to: [f32; 3]) -> Vec<[f32; 3]> {
    let inside = |p: [f32; 3]| rooms.iter().position(|r| r.contains(p[0], p[2]));
    let (a, b) = (inside(from), inside(to));
    let mut chain = Vec::new();
    let level = |i: Option<usize>, p: [f32; 3]| i.map_or(0, |i| rooms[i].storey(p[1]));
    let (down, up) = (level(a, from), level(b, to));
    // En la escalera no se está en ningún piso: se sigue por ella hasta el que toque.
    let climbing = a.and_then(|i| rooms[i].on_stairs([from[0], from[2]])).is_some_and(|h| (h - from[1]).abs() < 0.7);
    if a != b || down != up || climbing {
        if let Some(i) = a {
            let mut out = rooms[i].up(down.max(usize::from(climbing)));
            out.reverse();
            chain.extend(out);
        }
        if a != b {
            for (i, out) in [(a, true), (b, false)] {
                if let Some(r) = i.map(|i| &rooms[i]) {
                    let ends = [[r.door[0][0], r.floors[0], r.door[0][1]], [r.door[1][0], r.floors[0], r.door[1][1]]];
                    chain.extend(if out { [ends[1], ends[0]] } else { ends });
                }
            }
        }
        if let Some(i) = b.filter(|_| up > 0) {
            // Dentro de la misma casa no hace falta bajar para volver a subir.
            if a == b {
                chain.clear();
            }
            chain.extend(rooms[i].up(up));
        }
    }
    chain.push(to);
    // Lo que ya se ha pasado no se repite: este camino se rehace a cada momento.
    let on_way = |a: [f32; 3], b: [f32; 3]| {
        let (d, q) = ([b[0] - a[0], b[2] - a[2]], [from[0] - a[0], from[2] - a[2]]);
        let k = ((q[0] * d[0] + q[1] * d[1]) / (d[0] * d[0] + d[1] * d[1]).max(1e-6)).clamp(0.0, 1.0);
        (q[0] - d[0] * k).hypot(q[1] - d[1] * k) < 0.15 && (a[1] + (b[1] - a[1]) * k - from[1]).abs() < 0.7
    };
    if let Some(k) = (1..chain.len()).rev().find(|k| on_way(chain[k - 1], chain[*k])) {
        chain.drain(..k);
    }
    chain.insert(0, from);
    chain
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Casa de 10 × 8 m con la puerta al norte y la escalera al fondo, de oeste a este.
    pub(crate) fn house() -> Room {
        Room {
            name: "Prueba".into(),
            corners: [[0.0, 0.0], [10.0, 0.0], [10.0, 8.0], [0.0, 8.0]],
            floors: vec![1.0, 5.0],
            door: [[7.0, -1.0], [7.0, 1.0]],
            stairs: Some(Stairs { aisle: [1.0, 5.0], foot: [2.0, 7.4], top: [8.0, 7.4], landing: [9.0, 6.0], half_width: 0.5 }),
        }
    }

    #[test]
    fn each_storey_has_its_own_ground() {
        let r = house();
        assert_eq!(r.problems(), Vec::<String>::new());
        assert!(r.contains(5.0, 4.0) && !r.contains(5.0, -0.1) && !r.contains(10.1, 4.0));
        assert_eq!((r.ground_near(5.0, 1.0, 4.0), r.ground_near(5.0, 1.9, 4.0), r.ground_near(5.0, 5.9, 4.0)), (1.0, 1.0, 5.0));
        // En la escalera, a media altura; debajo de ella, el bajo.
        assert!((r.ground_near(5.0, 3.0, 7.4) - 3.0).abs() < 1e-5);
        assert_eq!(r.ground_near(7.5, 1.0, 7.4), 1.0);
        for (u, v) in [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.3, 0.8)] {
            let [x, y, z] = r.spot(u, v, 5.9);
            assert!(r.contains(x, z) && y == 5.0);
        }
        // Lo que se ha hundido vuelve al bajo.
        assert_eq!(r.ground_near(5.0, -9.0, 4.0), 1.0);
    }

    #[test]
    fn the_way_goes_through_the_door_and_up_the_stairs() {
        let rooms = [house()];
        let r = &rooms[0];
        let (street, shop, flat) = ([-6.0, 0.5, -4.0], [2.0, 1.0, 2.0], [3.0, 5.0, 2.0]);
        assert_eq!(way(&rooms, street, [30.0, 0.0, -9.0]), vec![street, [30.0, 0.0, -9.0]], "por la calle, recto");
        assert_eq!(way(&rooms, shop, [8.0, 1.0, 6.0]).len(), 2, "en el mismo piso, recto");
        assert_eq!(way(&rooms, street, shop), vec![street, [7.0, 1.0, -1.0], [7.0, 1.0, 1.0], shop]);
        assert_eq!(way(&rooms, shop, street), vec![shop, [7.0, 1.0, 1.0], [7.0, 1.0, -1.0], street]);
        let up = way(&rooms, street, flat);
        assert_eq!(up.len(), 8);
        let down = way(&rooms, flat, street);
        assert_eq!(down.iter().rev().copied().collect::<Vec<_>>(), up);
        // Paso a paso y rehaciendo el camino cada vez, como los agentes, se llega; y nunca se atraviesa
        // una pared.
        for (start, end) in [(street, flat), (flat, street), (shop, flat), (flat, shop)] {
            let mut p = start;
            let mut steps = 0;
            while (p[0] - end[0]).hypot(p[2] - end[2]) > 0.05 || (p[1] - end[1]).abs() > 0.6 {
                let next = way(&rooms, p, end)[1];
                let d = [next[0] - p[0], next[2] - p[2]];
                let len = d[0].hypot(d[1]).max(1e-6);
                let k = (0.05 / len).min(1.0);
                let was = r.contains(p[0], p[2]);
                p = [p[0] + d[0] * k, p[1], p[2] + d[1] * k];
                p[1] = if r.contains(p[0], p[2]) { r.ground_near(p[0], p[1], p[2]) } else { 0.5 };
                if was != r.contains(p[0], p[2]) {
                    assert!((p[0] - 7.0).abs() < 0.1 && p[2].abs() < 0.2, "atraviesa la pared en {p:?}");
                }
                steps += 1;
                assert!(steps < 3000, "de {start:?} a {end:?} se queda en {p:?}");
            }
        }
    }

    #[test]
    fn walls_hide_and_the_open_door_does_not() {
        let rooms = [house()];
        let (shop, back, flat) = ([7.0, 2.6, 3.0], [1.0, 2.6, 4.0], [7.0, 6.6, 3.0]);
        let sees = |a, b| {
            assert_eq!(in_sight(&rooms, a, b), in_sight(&rooms, b, a));
            in_sight(&rooms, a, b)
        };
        assert!(sees([7.0, 1.6, -9.0], shop), "de frente a la puerta");
        assert!(!sees([-3.0, 1.6, -2.0], shop) && !sees([7.0, 1.6, -9.0], back), "hay pared");
        assert!(!sees([7.0, 1.6, -9.0], flat), "está en el piso de arriba");
        assert!(sees(shop, back) && sees([-3.0, 1.6, -2.0], [30.0, 1.6, -5.0]));
    }

    #[test]
    fn mistakes_are_explained() {
        let spoil = |f: &dyn Fn(&mut Room)| {
            let mut r = house();
            f(&mut r);
            r.problems().join("\n")
        };
        assert!(spoil(&|r| r.floors.clear()).contains("al menos un piso"));
        assert!(spoil(&|r| r.corners.swap(1, 2)).contains("van en orden"));
        assert!(spoil(&|r| r.door.swap(0, 1)).contains("de un punto de la calle"));
        assert!(spoil(&|r| r.floors.truncate(1)).contains("un solo piso"));
        assert!(spoil(&|r| r.stairs.as_mut().unwrap().top = [4.0, 7.4]).contains("empinada"));
        assert!(spoil(&|r| r.stairs.as_mut().unwrap().landing = [12.0, 6.0]).contains("se sale"));
    }
}
