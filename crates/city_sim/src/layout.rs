//! Planta de un distrito con calles a mano: bordes de acera, avenida, pasos y vías, sacados de los
//! ficheros de la ciudad ([`city_proto::city`]). La usan el dibujo de las calles y el revisor de
//! ciudades (`city_tools validate`), así que los dos ven lo mismo.

use crate::traffic::{Lane, LaneGraph, LaneKind};
use city_proto::city::{Avenue, Block, City, Piece, Rect, WalkRoute, Zone};
use city_types::ParcelPlacement;
use glam::Vec2;

/// Medios ejes del estanque del monumento, sin contar el pretil.
pub const POND_HALF: Vec2 = Vec2::new(15.6, 9.3);
/// Separación con las vías del tren.
const RAIL_M: f32 = 2.4;

/// Paso de peatones de una calle.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Crossing {
    pub rect: Rect,
    /// Los coches lo cruzan de este a oeste (si no, de norte a sur).
    pub along_x: bool,
}

#[derive(Debug, Clone, Default)]
pub struct Layout {
    pub rect: Rect,
    /// Contornos de las aceras, con las esquinas ya redondeadas.
    pub blocks: Vec<Vec<Vec2>>,
    pub crossings: Vec<Crossing>,
    pub rails: Vec<(Vec2, Vec2)>,
    /// Centros de los estanques.
    pub ponds: Vec<Vec2>,
    /// Contornos de los huecos del suelo.
    pub hollows: Vec<Vec<Vec2>>,
    pub avenue: Option<Avenue>,
}

impl Layout {
    /// Los de una ciudad entera, en el orden de sus distritos. Un hueco vale en todos: el río que
    /// pasa de un distrito a otro se cava una sola vez.
    pub fn all(city: &City) -> Vec<Self> {
        let mut out: Vec<Self> = city.zones.iter().map(Self::new).collect();
        let hollows: Vec<Vec<Vec2>> = out.iter().flat_map(|l| l.hollows.iter().cloned()).collect();
        out.iter_mut().for_each(|l| l.hollows.clone_from(&hollows));
        out
    }

    pub fn new(zone: &Zone) -> Self {
        let mut out = Self { rect: zone.rect(), hollows: zone.scenery.hollows.iter().map(|h| crate::hollow::outline(&h.corners)).collect(), ..Default::default() };
        for p in zone.pieces() {
            match p {
                Piece::RailTrack { from, to } => out.rails.push(((*from).into(), (*to).into())),
                Piece::Monument { at, .. } => out.ponds.push((*at).into()),
                _ => {}
            }
        }
        let Some(map) = &zone.streets else { return out };
        out.blocks = map.blocks.iter().map(rounded).collect();
        out.avenue = map.avenue.clone();
        // Cada paso, a lo ancho de la calle que tiene más cerca.
        let legs: Vec<(Vec2, Vec2)> = map
            .streets
            .iter()
            .flat_map(|s| s.through.windows(2))
            .filter_map(|w| Some((map.nodes[map.node(&w[0])?].at.into(), map.nodes[map.node(&w[1])?].at.into())))
            .collect();
        out.crossings = map
            .crossings
            .iter()
            .map(|&rect| {
                let c = Vec2::new((rect[0] + rect[2]) / 2.0, (rect[1] + rect[3]) / 2.0);
                let near = legs.iter().min_by(|a, b| to_segment(c, a.0, a.1).total_cmp(&to_segment(c, b.0, b.1)));
                Crossing { rect, along_x: near.is_some_and(|(a, b)| (b.x - a.x).abs() > (b.y - a.y).abs()) }
            })
            .collect();
        out
    }

    /// Tramo del eje de la avenida que toca en `x`.
    fn leg(&self, x: f32) -> (Vec2, Vec2) {
        let Some(a) = &self.avenue else { return (Vec2::ZERO, Vec2::X) };
        let i = (1..a.axis.len() - 1).rev().find(|&i| x >= a.axis[i][0]).unwrap_or(0);
        (a.axis[i].into(), a.axis[i + 1].into())
    }

    /// z del eje de la avenida en `x`.
    pub fn axis(&self, x: f32) -> f32 {
        let (a, b) = self.leg(x);
        a.y + (x - a.x) * ((b.y - a.y) / (b.x - a.x))
    }

    /// Dirección de la avenida hacia el este.
    pub fn heading(&self, x: f32) -> Vec2 {
        let (a, b) = self.leg(x);
        (b - a).normalize()
    }

    /// Punto de la avenida a `off` metros del eje (positivo = sur).
    pub fn along(&self, x: f32, off: f32) -> (f32, f32) {
        let d = self.heading(x);
        (x - d.y * off, self.axis(x) + d.x * off)
    }

    /// ¿Hay un paso o un cruce de la avenida a menos de `margin`?
    pub fn interrupted(&self, x: f32, margin: f32) -> bool {
        self.avenue.as_ref().is_some_and(|a| a.crossings.iter().any(|c| (x - c).abs() < a.crossing_half + margin) || a.junctions.iter().any(|j| (j[0]..j[1]).contains(&x)))
    }

    /// ¿Va este carril por la avenida?
    pub fn on_avenue(&self, lane: &Lane) -> bool {
        let Some(a) = &self.avenue else { return false };
        let (p, _) = lane.pose_at(lane.length / 2.0);
        lane.kind == LaneKind::Road && (a.axis[0][0]..=a.axis[a.axis.len() - 1][0]).contains(&p[0]) && ((p[1] - self.axis(p[0])) * self.heading(p[0]).x).abs() < a.half_width
    }

    /// Contorno de un tramo de mediana, con las puntas en semicírculo. Se dobla donde lo hace el eje.
    pub fn island(&self, [x0, x1]: [f32; 2], half: f32) -> Vec<Vec2> {
        let median = self.avenue.as_ref().map_or(0.0, |a| a.half_median);
        // Esquinas del eje dentro del tramo, con lo que hay que apartarse de ellas hacia el sur.
        let bends: Vec<(Vec2, Vec2)> = self
            .avenue
            .iter()
            .flat_map(|a| a.axis.windows(3))
            .map(|w| [Vec2::from(w[0]), w[1].into(), w[2].into()])
            .filter(|[_, p, _]| (x0 + median..x1 - median).contains(&p.x))
            .map(|[a, p, b]| {
                let (n, m) = ((p - a).normalize().perp(), (b - p).normalize().perp());
                let mid = (n + m).normalize();
                (p, mid * (half / mid.dot(n)))
            })
            .collect();
        let mut out = Vec::new();
        for (x, sign) in [(x1, 1.0f32), (x0, -1.0)] {
            let d = self.heading(x) * sign;
            let c = Vec2::from(self.along(x, 0.0)) - d * median;
            for k in 0..=8 {
                let a = (k as f32 / 8.0 - 0.5) * std::f32::consts::PI;
                out.push(c + d * half * a.cos() + d.perp() * half * a.sin());
            }
            if sign > 0.0 {
                out.extend(bends.iter().rev().map(|(p, off)| p + off));
            } else {
                out.extend(bends.iter().map(|(p, off)| p - off));
            }
        }
        out
    }

    pub fn islands(&self) -> impl Iterator<Item = Vec<Vec2>> + '_ {
        self.avenue.iter().flat_map(|a| a.islands.iter().map(|i| self.island(*i, a.half_median)))
    }

    /// ¿Cae en el borde del distrito? Ahí la acera sigue: no hay bordillo.
    pub fn at_edge(&self, p: Vec2) -> bool {
        let [x0, z0, x1, z1] = self.rect;
        p.x < x0 + 0.1 || p.x > x1 - 0.1 || p.y < z0 + 0.1 || p.y > z1 - 0.1
    }

    /// ¿Está sobre una acera, a más de `margin` metros del bordillo?
    /// Con `margin` negativo se perdona salirse esos metros.
    pub fn on_pavement(&self, p: Vec2, margin: f32) -> bool {
        if self.in_hollow(p, margin) {
            return false;
        }
        self.blocks.iter().any(|b| {
            if margin < 0.0 {
                return inside(b, p) || sides(b).any(|(a, c)| to_segment(p, a, c) <= -margin);
            }
            inside(b, p) && sides(b).all(|(a, c)| (self.at_edge(a) && self.at_edge(c)) || to_segment(p, a, c) >= margin)
        })
    }

    /// ¿Cae en un hueco del suelo, o a menos de `margin` metros de su borde?
    pub fn in_hollow(&self, p: Vec2, margin: f32) -> bool {
        self.hollows.iter().any(|h| inside(h, p) || (margin > 0.0 && sides(h).any(|(a, c)| to_segment(p, a, c) < margin)))
    }

    /// Por qué no se puede plantar nada en `p`, con `margin` metros de separación del bordillo.
    pub fn blocked(&self, p: Vec2, margin: f32) -> Option<&'static str> {
        if self.rails.iter().any(|(a, b)| to_segment(p, *a, *b) < RAIL_M) {
            return Some("las vías");
        }
        if self.in_hollow(p, margin) {
            return Some("un hueco del suelo");
        }
        // En la cuadrícula las calles las pone el juego.
        if self.blocks.is_empty() {
            return None;
        }
        if let Some(a) = &self.avenue
            && (p.y - self.axis(p.x)).abs() < a.half_width + 3.4 + margin
            && a.crossings.iter().any(|c| (p.x - c).abs() < a.crossing_half + 0.3 + margin)
            && margin > 0.0
        {
            return Some("un paso de peatones");
        }
        (!self.on_pavement(p, margin)).then_some("la calzada")
    }

    /// ¿Se puede ir a pie por `p`? Se da algo de holgura al cruzar por un paso.
    fn walkable(&self, p: Vec2) -> bool {
        const SLACK_M: f32 = 2.0;
        let crossing = |c: &Crossing| {
            let [x0, z0, x1, z1] = c.rect;
            (x0 - SLACK_M..x1 + SLACK_M).contains(&p.x) && (z0 - SLACK_M..z1 + SLACK_M).contains(&p.y)
        };
        self.on_pavement(p, 0.0)
            || self.crossings.iter().any(crossing)
            || self.avenue.as_ref().is_some_and(|a| (p.y - self.axis(p.x)).abs() < a.half_width + SLACK_M && a.crossings.iter().any(|x| (p.x - x).abs() < a.crossing_half + SLACK_M))
    }

    /// Primer sitio por el que un paseo no debería pasar.
    fn astray(&self, route: &WalkRoute) -> Option<(Vec2, &'static str)> {
        let points: Vec<Vec2> = match &route.ring {
            Some(r) => (0..24).map(|i| Vec2::from(r.center) + Vec2::from_angle(i as f32 * std::f32::consts::TAU / 24.0) * Vec2::from(r.radii)).collect(),
            None => route.points.iter().map(|p| Vec2::from(*p)).collect(),
        };
        sides(&points).find_map(|(a, b)| {
            let steps = (a.distance(b) / 0.5).ceil().max(1.0);
            (0..steps as usize).map(|k| a.lerp(b, k as f32 / steps)).find_map(|p| {
                if self.ponds.iter().any(|c| ((p - *c) / POND_HALF).length_squared() < 1.0) {
                    Some((p, "el estanque"))
                } else if self.in_hollow(p, 0.0) {
                    Some((p, "un hueco del suelo"))
                } else {
                    (!self.walkable(p)).then_some((p, "la calzada, fuera de un paso de peatones,"))
                }
            })
        })
    }

    /// Fallos de las calles y de lo colocado: carriles que pisan la acera, coches que paran encima
    /// de un paso, paseos que cruzan por donde no se debe y cosas en medio de la calzada.
    pub fn problems(&self, zone: &Zone) -> Vec<String> {
        let mut out = Vec::new();
        for p in zone.pieces() {
            if let Some((name, at, margin)) = p.rooted()
                && let Some(where_) = self.blocked(at.into(), margin)
            {
                out.push(format!("«{name}» en ({:.1}, {:.1}) cae en {where_}", at[0], at[1]));
            }
        }
        if self.blocks.is_empty() {
            return out;
        }
        for route in &zone.crowd.routes {
            if let Some((p, what)) = self.astray(route) {
                out.push(format!("el paseo «{}» pasa por {what} en ({:.1}, {:.1})", route.name, p.x, p.y));
            }
        }
        let graph = LaneGraph::of(zone);
        let kerbs: Vec<Vec<Vec2>> = self.blocks.iter().cloned().chain(self.islands()).collect();
        // Los que van por debajo del suelo no tienen bordillos: los mira el revisor de ciudades.
        for lane in graph.lanes.iter().filter(|l| !l.below) {
            // En los giros se deja que la rueda roce el bordillo.
            let need = if lane.kind == LaneKind::Road { 0.95 } else { 0.7 };
            let worst = (0..=(lane.length / 0.5) as usize)
                .map(|k| Vec2::from(lane.pose_at(k as f32 * 0.5).0))
                .flat_map(|p| kerbs.iter().map(move |o| (depth(p, o), p)))
                .min_by(|a, b| a.0.total_cmp(&b.0));
            if let Some((d, p)) = worst.filter(|w| w.0 < need) {
                let what = if lane.kind == LaneKind::Road { "un carril" } else { "un giro" };
                let how = if d < 0.0 { "se sube a la acera".to_string() } else { format!("pasa a {d:.2} m del bordillo (mínimo {need})") };
                out.push(format!("{what} {how} en ({:.1}, {:.1})", p.x, p.y));
            }
            if lane.signal.is_some() {
                let (p, _) = lane.pose_at(lane.length);
                for Crossing { rect: [x0, z0, x1, z1], along_x } in self.crossings.iter().copied() {
                    let (mx, mz) = if along_x { (0.5, 0.0) } else { (0.0, 0.5) };
                    if (x0 - mx..x1 + mx).contains(&p[0]) && (z0 - mz..z1 + mz).contains(&p[1]) {
                        out.push(format!("los coches paran encima del paso de peatones en ({:.1}, {:.1})", p[0], p[1]));
                    }
                }
            }
        }
        out
    }
}

/// Planta de un volumen de una parcela importada, en metros de la ciudad.
pub fn footprint(place: &ParcelPlacement, polygon: &[[f32; 2]]) -> Vec<Vec2> {
    let center = place.center_m();
    let turn = Vec2::from_angle(-place.facing.yaw_degrees().to_radians());
    polygon.iter().map(|p| Vec2::new(center[0] as f32, center[1] as f32) + turn.rotate(Vec2::from(*p))).collect()
}

/// Contorno de una manzana con las esquinas redondeadas.
fn rounded(block: &Block) -> Vec<Vec2> {
    let c = &block.corners;
    let n = c.len();
    let v = |i: usize| Vec2::new(c[i % n][0], c[i % n][1]);
    let mut out = Vec::new();
    for i in 0..n {
        let (p, from, to) = (v(i), c[i][2], c[i][3]);
        if from <= 0.0 {
            out.push(p);
            continue;
        }
        let (a, c) = (p + (v(i + n - 1) - p).normalize() * from, p + (v(i + 1) - p).normalize() * to);
        for k in 0..=6 {
            let t = k as f32 / 6.0;
            out.push(a * (1.0 - t).powi(2) + p * (2.0 * t * (1.0 - t)) + c * t * t);
        }
    }
    out
}

fn sides(poly: &[Vec2]) -> impl Iterator<Item = (Vec2, Vec2)> + '_ {
    poly.iter().zip(poly.iter().cycle().skip(1)).map(|(a, b)| (*a, *b))
}

/// ¿Está el punto dentro del polígono?
pub fn inside(poly: &[Vec2], p: Vec2) -> bool {
    sides(poly).filter(|(a, b)| (a.y > p.y) != (b.y > p.y) && p.x < a.x + (p.y - a.y) / (b.y - a.y) * (b.x - a.x)).count() % 2 == 1
}

pub fn to_segment(p: Vec2, a: Vec2, b: Vec2) -> f32 {
    let t = ((p - a).dot(b - a) / (b - a).length_squared().max(1e-9)).clamp(0.0, 1.0);
    (p - a.lerp(b, t)).length()
}

/// Metros hasta el contorno; negativo dentro.
pub fn depth(p: Vec2, outline: &[Vec2]) -> f32 {
    let best = sides(outline).map(|(a, b)| to_segment(p, a, b)).fold(f32::MAX, f32::min);
    if inside(outline, p) { -best } else { best }
}

#[cfg(test)]
mod tests {
    use super::*;
    use city_proto::city::{cities_dir, installed, City};
    use city_types::*;

    /// En ninguna ciudad instalada los coches pisan la acera ni hay nada en la calzada.
    #[test]
    fn installed_cities_have_clean_streets() {
        for id in installed() {
            let city = City::load(&cities_dir().join(&id)).unwrap();
            for z in &city.zones {
                assert_eq!(Layout::new(z).problems(z), Vec::<String>::new(), "{id} {:?}", z.coord);
            }
        }
    }

    /// La fachada de una parcela mira a -z y `facing` la gira.
    #[test]
    fn footprints_turn_with_the_front() {
        let place = |facing| ParcelPlacement { district: DistrictCoord::new(1, 0), module: ModuleCoord::new(2, 6).unwrap(), size: ParcelSize::S32, facing };
        let front = |facing| footprint(&place(facing), &[[3.0, -15.0]])[0].round();
        assert_eq!(front(Facing::North), Vec2::new(307.0, 97.0));
        assert_eq!(front(Facing::South), Vec2::new(301.0, 127.0));
        assert_eq!(front(Facing::East), Vec2::new(319.0, 115.0));
        assert_eq!(front(Facing::West), Vec2::new(289.0, 109.0));
    }

    #[test]
    fn a_square_pavement_keeps_its_margin() {
        let l = Layout { rect: [0.0, 0.0, 256.0, 256.0], blocks: vec![[[0.0, 0.0], [50.0, 0.0], [50.0, 50.0], [0.0, 50.0]].map(Vec2::from).to_vec()], ..Default::default() };
        assert!(l.on_pavement(Vec2::new(0.5, 25.0), 1.6), "en el borde del distrito la acera sigue");
        assert!(!l.on_pavement(Vec2::new(49.0, 25.0), 1.6) && l.on_pavement(Vec2::new(49.0, 25.0), 0.5));
        assert_eq!(l.blocked(Vec2::new(60.0, 25.0), 0.0), Some("la calzada"));
        assert!(l.on_pavement(Vec2::new(50.2, 25.0), -0.3) && !l.on_pavement(Vec2::new(50.4, 25.0), -0.3));
    }
}
