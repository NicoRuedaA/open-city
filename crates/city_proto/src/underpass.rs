//! Pasos inferiores: una calle que baja en rampa, sigue por debajo del suelo y vuelve a salir
//! (`[[underpass]]` en `city.toml`). Es la única parte de una ciudad con dos alturas en el mismo
//! punto: la del suelo y, debajo, la de la calzada.
//!
//! Lo usan igual la física, el dibujo y el tráfico, así que lo que se ve es lo que se pisa.

use crate::city::Point;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Underpass {
    pub name: String,
    /// Eje de la calzada: x, z y altura. Empieza y acaba a ras del suelo.
    pub axis: Vec<[f32; 3]>,
    /// Del eje a cada muro (m).
    pub half_width: f32,
    /// Acera de servicio al pie de cada muro (m).
    #[serde(default)]
    pub walkway: f32,
    /// Con barrera en el eje, entre los dos sentidos.
    #[serde(default)]
    pub barrier: bool,
    /// Puntos del eje, contando desde 0, entre los que hay techo.
    pub covered: [usize; 2],
    /// De la calzada al techo (m).
    pub clearance: f32,
}

/// Lo que hay bajo un punto del plano.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Dip {
    /// Altura de la calzada.
    pub floor: f32,
    /// Lo que sube por metro hacia el este y hacia el sur.
    pub slope: [f32; 2],
    /// Altura del techo; `None` en las rampas, que están al aire.
    pub ceiling: Option<f32>,
    /// Metros libres de calzada hasta lo más cercano: muro, acera de servicio o barrera.
    pub room: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Part {
    Floor,
    Walkway,
    Barrier,
    Wall,
    /// Muro de una rampa: asoma por encima del suelo y hace de pretil.
    RampWall,
    Roof,
    /// Frente de la boca, por encima del hueco.
    Front,
}

/// Pieza maciza de seis caras: las cuatro esquinas de abajo y, en el mismo orden, las de arriba.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Solid {
    pub part: Part,
    pub corners: [[f32; 3]; 8],
}

/// Grueso de los muros (m).
pub(crate) const WALL_M: f32 = 0.4;
/// Lo que asoman los pretiles por encima del suelo (m).
const PARAPET_M: f32 = 0.9;
/// Alto del bordillo de las aceras de servicio (m).
const WALKWAY_M: f32 = 0.15;
/// Barrera del eje: media anchura y alto (m).
const BARRIER_M: [f32; 2] = [0.25, 0.8];

/// Un paso inferior con sus cuentas hechas.
#[derive(Debug, Clone, PartialEq)]
pub struct Tunnel {
    pub plan: Underpass,
    /// Al revés: la calzada va por encima del suelo y el techo es lo que tiene debajo ([`crate::bridge`]).
    over: bool,
    /// Metros desde el principio a los que hay una pila, vista desde el suelo.
    piers: Vec<f32>,
    /// Hacia la derecha en cada punto del eje, alargado para que los muros sigan rectos en las curvas.
    right: Vec<Point>,
    rect: [f32; 4],
    paths: Paths,
}

/// Acera de puente por la que ya se cabe a pie (m).
const WALKWAY_USED_M: f32 = 0.9;
/// Media anchura de una pila, en partes de la del tablero, y lo que mide a lo largo (m).
pub(crate) const PIER_SHARE: f32 = 0.8;
pub(crate) const PIER_M: f32 = 1.2;

/// Por dónde se rodea a pie: los pretiles no se saltan, y de la calle a la calzada solo se pasa por las
/// bocas. En las parejas, primero lo de arriba y luego lo de abajo.
#[derive(Debug, Clone, Default, PartialEq)]
struct Paths {
    walls: [Vec<[Point; 2]>; 2],
    /// Lado de la boca visto desde arriba, y lo que se puede cruzar de él.
    mouths: Vec<[Point; 2]>,
    doors: Vec<[Point; 2]>,
    /// Sitios por los que se rodea, y si están abajo.
    nodes: Vec<(Point, bool)>,
    /// De cada nodo a cada nodo: metros y el siguiente al que se va.
    steps: Vec<(f32, usize)>,
}

/// Lo que se aparta de un muro quien anda, y por dónde lo rodea (m).
pub(crate) const CLEAR_M: f32 = 0.3;
const ROUND_M: f32 = 0.5;

pub(crate) fn far(a: Point, b: Point) -> f32 {
    dot(sub(a, b), sub(a, b)).sqrt()
}

/// Punto en el que se cortan dos segmentos.
pub(crate) fn crossing([a, b]: [Point; 2], [p, q]: [Point; 2]) -> Option<Point> {
    let cross = |u: Point, v: Point| u[0] * v[1] - u[1] * v[0];
    let (d, e, to) = (sub(b, a), sub(q, p), sub(p, a));
    let turn = cross(d, e);
    let (t, u) = (cross(to, e) / turn, cross(to, d) / turn);
    (turn != 0.0 && (0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u)).then_some([a[0] + d[0] * t, a[1] + d[1] * t])
}

pub(crate) fn sub(a: Point, b: Point) -> Point {
    [a[0] - b[0], a[1] - b[1]]
}
fn dot(a: Point, b: Point) -> f32 {
    a[0] * b[0] + a[1] * b[1]
}
pub(crate) fn unit(a: Point) -> Point {
    let n = dot(a, a).sqrt().max(1e-6);
    [a[0] / n, a[1] / n]
}

impl Tunnel {
    pub fn new(plan: Underpass) -> Self {
        Self::build(plan, false, Vec::new())
    }

    /// El camino que va por encima de un puente: `covered` es lo que tiene paso por debajo, que puede
    /// llegar hasta los extremos, y `clearance`, lo que baja el tablero (negativo).
    pub(crate) fn over(plan: Underpass, piers: Vec<f32>) -> Self {
        Self::build(plan, true, piers)
    }

    fn build(plan: Underpass, over: bool, piers: Vec<f32>) -> Self {
        let n = plan.axis.len();
        let at = |i: usize| [plan.axis[i][0], plan.axis[i][1]];
        let dir = |i: usize| unit(sub(at(i + 1), at(i)));
        let right = (0..n)
            .map(|i| {
                if n < 2 {
                    return [0.0; 2];
                }
                let (a, b) = (dir(i.saturating_sub(1).min(n - 2)), dir(i.min(n - 2)));
                let mid = unit([a[0] + b[0], a[1] + b[1]]);
                let long = 1.0 / dot(mid, b).max(0.5);
                [-mid[1] * long, mid[0] * long]
            })
            .collect();
        let mut out = Self { plan, over, piers, right, rect: [f32::MAX, f32::MAX, f32::MIN, f32::MIN], paths: Paths::default() };
        for i in 0..n {
            for side in [-1.0, 1.0] {
                let p = out.edge(i, side * out.plan.half_width);
                out.rect = [out.rect[0].min(p[0]), out.rect[1].min(p[1]), out.rect[2].max(p[0]), out.rect[3].max(p[1])];
            }
        }
        // Mal puesto no hay por dónde pasar: lo cuenta `problems`.
        let [from, to] = out.plan.covered;
        if from < to && if over { to < n } else { from > 0 && to + 1 < n } {
            out.paths = out.lay_paths();
        }
        out
    }

    fn lay_paths(&self) -> Paths {
        let (plan, last) = (&self.plan, self.plan.axis.len() - 1);
        let half = plan.half_width;
        let (outer, inner) = (half + WALL_M + CLEAR_M, half - CLEAR_M);
        let middle = if plan.barrier { BARRIER_M[0] + CLEAR_M } else { 0.0 };
        // Punto `i` del eje, `off` metros a la derecha y `on` metros más adelante.
        let at = |i: usize, off: f32, on: f32| {
            let (p, r) = (self.edge(i, off), unit(self.right[i]));
            [p[0] + r[1] * on, p[1] - r[0] * on]
        };
        let mut out = Paths::default();
        // La mitad de un carril: por ahí se anda abajo.
        let lane = if self.over && plan.walkway >= WALKWAY_USED_M { half - plan.walkway / 2.0 } else { (middle + half - plan.walkway) / 2.0 };
        for side in [-1.0, 1.0] {
            for i in self.sections() {
                if !self.is_covered(i) {
                    // El frente de la boca es tan grueso como los muros.
                    let on = |k: usize| if k == plan.covered[0] { WALL_M + CLEAR_M } else if k == plan.covered[1] { -WALL_M - CLEAR_M } else { 0.0 };
                    out.walls[0].push([at(i, side * outer, on(i)), at(i + 1, side * outer, on(i + 1))]);
                }
                out.walls[1].push([at(i, side * inner, 0.0), at(i + 1, side * inner, 0.0)]);
                if plan.barrier {
                    out.walls[1].push([at(i, side * middle, 0.0), at(i + 1, side * middle, 0.0)]);
                }
            }
            for (i, back) in [(0, -1.0), (last, 1.0)] {
                out.doors.push([at(i, side * middle, 0.0), at(i, side * inner, 0.0)]);
                out.nodes.push((at(i, side * lane, back * ROUND_M), false));
            }
            for i in 0..=last {
                let back = if i == 0 { 1.0 } else if i == last { -1.0 } else { 0.0 };
                out.nodes.push((at(i, side * lane, back * ROUND_M), true));
                if i <= plan.covered[0] || i >= plan.covered[1] {
                    let front = if i == plan.covered[0] { Some(1.0) } else if i == plan.covered[1] { Some(-1.0) } else { None };
                    // Un puente sin rampas tiene ahí, a la vez, el estribo y la boca.
                    let mouth = (front.is_none() || back != 0.0).then_some(-back);
                    for on in front.into_iter().chain(mouth) {
                        out.nodes.push((at(i, side * (half + WALL_M + ROUND_M), on * (WALL_M + ROUND_M)), false));
                    }
                }
            }
            for s in &self.piers {
                let Some((i, t)) = self.station(*s) else { continue };
                let (a, b, d) = (self.edge(i, 0.0), self.edge(i + 1, 0.0), self.heading(i));
                let spot = |off: f32, on: f32| [a[0] + (b[0] - a[0]) * t - d[1] * off + d[0] * on, a[1] + (b[1] - a[1]) * t + d[0] * off + d[1] * on];
                let (wide, deep) = (half * PIER_SHARE, PIER_M / 2.0);
                for on in [-1.0, 1.0] {
                    let (w, l) = (wide + CLEAR_M, on * (deep + CLEAR_M));
                    // La mitad de cada lado de la pila: con el otro `side` se cierra la vuelta.
                    out.walls[0].push([spot(0.0, l), spot(side * w, l)]);
                    out.walls[0].push([spot(side * w, 0.0), spot(side * w, l)]);
                    out.nodes.push((spot(side * (wide + ROUND_M), on * (deep + ROUND_M)), false));
                }
            }
        }
        for (i, on) in [(plan.covered[0], WALL_M + CLEAR_M), (plan.covered[1], -WALL_M - CLEAR_M)] {
            out.walls[0].push([at(i, -outer, on), at(i, outer, on)]);
        }
        out.mouths = [0, last].map(|i| [at(i, -outer, 0.0), at(i, outer, 0.0)]).to_vec();
        let n = out.nodes.len();
        let mut steps = vec![(f32::INFINITY, 0); n * n];
        for a in 0..n {
            for b in 0..n {
                if out.clear(out.nodes[a], out.nodes[b]) {
                    steps[a * n + b] = (far(out.nodes[a].0, out.nodes[b].0), b);
                }
            }
        }
        for k in 0..n {
            for a in 0..n {
                for b in 0..n {
                    let around = steps[a * n + k].0 + steps[k * n + b].0;
                    if around < steps[a * n + b].0 {
                        steps[a * n + b] = (around, steps[a * n + k].1);
                    }
                }
            }
        }
        out.steps = steps;
        out
    }

    /// Hacia dónde va el tramo `i`.
    pub(crate) fn heading(&self, i: usize) -> Point {
        let ([x0, z0, _], [x1, z1, _]) = (self.plan.axis[i], self.plan.axis[i + 1]);
        unit([x1 - x0, z1 - z0])
    }

    /// Tramo que hay a `s` metros del principio, y qué parte de él se lleva andada.
    pub(crate) fn station(&self, mut s: f32) -> Option<(usize, f32)> {
        self.sections().find_map(|i| {
            let long = far(self.edge(i, 0.0), self.edge(i + 1, 0.0));
            let here = (0.0..=long).contains(&s).then(|| (i, s / long.max(1e-6)));
            s -= long;
            here
        })
    }

    /// Altura de la calzada del tramo `i` en `p`.
    pub(crate) fn level(&self, i: usize, p: Point) -> f32 {
        let (a, b) = (self.plan.axis[i], self.plan.axis[i + 1]);
        let ahead = |r: Point| unit([r[1], -r[0]]);
        let (from, to) = (dot(sub(p, [a[0], a[1]]), ahead(self.right[i])), dot(sub([b[0], b[1]], p), ahead(self.right[i + 1])));
        a[2] + (b[2] - a[2]) * (from / (from + to).max(1e-6)).clamp(0.0, 1.0)
    }

    /// ¿Puede tocar la planta el segmento de `a` a `b`?
    pub(crate) fn near(&self, a: Point, b: Point) -> bool {
        let [x0, z0, x1, z1] = self.rect;
        a[0].max(b[0]) >= x0 && a[0].min(b[0]) <= x1 && a[1].max(b[1]) >= z0 && a[1].min(b[1]) <= z1
    }

    /// Tramo en el que cae el punto, `more` metros más ancho por cada lado: metros pasados desde el
    /// corte del principio y hasta el del final, y a la derecha del eje.
    pub(crate) fn place(&self, p: Point, more: f32) -> Option<(usize, [f32; 2], f32)> {
        let [x0, z0, x1, z1] = self.rect;
        if p[0] < x0 - more || p[0] > x1 + more || p[1] < z0 - more || p[1] > z1 + more {
            return None;
        }
        let axis = &self.plan.axis;
        self.sections().find_map(|i| {
            let (a, b) = ([axis[i][0], axis[i][1]], [axis[i + 1][0], axis[i + 1][1]]);
            let (d, q) = (unit(sub(b, a)), sub(p, a));
            let off = q[1] * d[0] - q[0] * d[1];
            if off.abs() > self.plan.half_width + more {
                return None;
            }
            let ahead = |r: Point| unit([r[1], -r[0]]);
            let (from, to) = (dot(q, ahead(self.right[i])), dot(sub(b, p), ahead(self.right[i + 1])));
            (from >= 0.0 && to >= 0.0).then_some((i, [from, to], off))
        })
    }

    /// ¿Está `p` en la calzada del paso, en una rampa o bajo techo? En un puente, ¿está arriba?
    pub fn holds(&self, p: [f32; 3]) -> bool {
        self.dip(p[0], p[2]).is_some_and(|d| d.ceiling.is_none_or(|c| (p[1] < c) != self.over))
    }

    /// El sitio libre más a mano de quien está pegado a un muro, o dentro de él.
    pub fn free(&self, p: Point, below: bool) -> Point {
        let (half, thick) = (self.plan.half_width, WALL_M + CLEAR_M);
        let Some((i, [from, to], off)) = self.place(p, if below { 0.0 } else { thick }) else { return p };
        let (a, b) = (self.plan.axis[i], self.plan.axis[i + 1]);
        let d = unit([b[0] - a[0], b[1] - a[1]]);
        let shift = |aside: f32, on: f32| [p[0] - d[1] * aside + d[0] * on, p[1] + d[0] * aside + d[1] * on];
        if below {
            let low = if self.plan.barrier { BARRIER_M[0] + ROUND_M } else { 0.0 };
            return shift(off.abs().clamp(low, half - ROUND_M).copysign(off) - off, 0.0);
        }
        if !self.is_covered(i) {
            // Un pelo dentro de la rampa, pero arriba, no se puede estar: es el muro.
            return shift((half + WALL_M + ROUND_M).copysign(off) - off, 0.0);
        }
        if i == self.plan.covered[0] && from < thick {
            return shift(0.0, WALL_M + ROUND_M - from);
        }
        if i + 1 == self.plan.covered[1] && to < thick {
            return shift(0.0, to - WALL_M - ROUND_M);
        }
        p
    }

    /// Camino a pie de `from` a `to` sin saltarse un pretil: por dónde se pasa entre los dos, y si es por
    /// abajo. Vacío si se puede ir recto.
    pub fn detour(&self, from: [f32; 3], to: [f32; 3]) -> Vec<(Point, bool)> {
        const NEAR_M: f32 = 2.0;
        let flat = |p: [f32; 3]| [p[0], p[2]];
        let [x0, z0, x1, z1] = self.rect;
        let beside = |k: usize, low: f32, high: f32| (from[k] < low - NEAR_M && to[k] < low - NEAR_M) || (from[k] > high + NEAR_M && to[k] > high + NEAR_M);
        if self.paths.nodes.is_empty() || beside(0, x0, x1) || beside(2, z0, z1) {
            return Vec::new();
        }
        let [a, b] = [from, to].map(|p| {
            let below = self.holds(p);
            (self.free(flat(p), below), below)
        });
        let mut out = Vec::new();
        // Delante de quien está pegado al muro: ya solo queda arrimarse.
        if a.1 == b.1 && b.0 != flat(to) && far(flat(from), flat(to)) < far(b.0, flat(to)) + 0.02 {
            return out;
        }
        if a.0 != flat(from) {
            out.push(a);
        }
        out.extend(self.paths.between(a, b));
        if b.0 != flat(to) {
            out.push(b);
        }
        out
    }

    /// ¿Se va recto de `a` a `b`, los dos arriba o los dos abajo, y en `b` se cabe?
    pub fn together(&self, a: [f32; 3], b: [f32; 3]) -> bool {
        let (below, at) = (self.holds(b), [b[0], b[2]]);
        self.holds(a) == below && self.free(at, below) == at && self.detour(a, b).len() < 2
    }

    /// ¿Mete un empujón de `from` a `to` a alguien en un muro, o se lo hace saltar?
    pub fn stops(&self, from: [f32; 3], to: [f32; 3]) -> bool {
        const SKIN_M: f32 = 0.05;
        let below = self.holds(to);
        let off = |p: [f32; 3]| self.place([p[0], p[2]], 0.0).map_or(0.0, |(.., off)| off);
        if below != self.holds(from) {
            // De un puente se sale por los extremos, y se entra; por la barandilla, no.
            let edges = |p: [f32; 3]| {
                let (i, [on, left], off) = self.place([p[0], p[2]], 0.0)?;
                let end = if i == 0 { on } else { f32::MAX }.min(if i + 1 == self.sections().end { left } else { f32::MAX });
                Some(end > self.plan.half_width - off.abs())
            };
            return !self.over || edges(if below { to } else { from }).unwrap_or(true);
        }
        if below {
            let (was, is) = (off(from), off(to));
            return is.abs() > self.plan.half_width - SKIN_M || (self.plan.barrier && (is.abs() < BARRIER_M[0] + SKIN_M || was * is < 0.0));
        }
        let thick = WALL_M + SKIN_M;
        self.place([to[0], to[2]], thick).is_some_and(|(i, [on, left], _)| {
            !self.is_covered(i) || (i == self.plan.covered[0] && on < thick) || (i + 1 == self.plan.covered[1] && left < thick)
        })
    }

    /// Punto a `off` metros a la derecha del punto `i` del eje.
    pub fn edge(&self, i: usize, off: f32) -> Point {
        let ([x, z, _], r) = (self.plan.axis[i], self.right[i]);
        [x + r[0] * off, z + r[1] * off]
    }

    /// Tramos entre dos puntos seguidos del eje.
    pub fn sections(&self) -> std::ops::Range<usize> {
        0..self.plan.axis.len().saturating_sub(1)
    }

    /// ¿Tiene techo el tramo que empieza en el punto `i`?
    pub fn is_covered(&self, i: usize) -> bool {
        (self.plan.covered[0]..self.plan.covered[1]).contains(&i)
    }

    /// Planta del tramo `i`, `more` metros más ancha por cada lado.
    pub fn quad(&self, i: usize, more: f32) -> [Point; 4] {
        let w = self.plan.half_width + more;
        [self.edge(i, -w), self.edge(i, w), self.edge(i + 1, w), self.edge(i + 1, -w)]
    }

    /// Plantas de las rampas: ahí no hay suelo encima.
    pub fn openings(&self) -> Vec<[Point; 4]> {
        self.sections().filter(|i| !self.is_covered(*i)).map(|i| self.quad(i, 0.0)).collect()
    }

    /// Altura más baja de la calzada.
    pub fn lowest(&self) -> f32 {
        self.plan.axis.iter().map(|p| p[2]).fold(f32::MAX, f32::min)
    }

    /// Las piezas de las que está hecho. `surface`: altura del suelo de alrededor en cada punto.
    pub fn solids(&self, surface: impl Fn(f32, f32) -> f32) -> Vec<Solid> {
        let (plan, mut out) = (&self.plan, Vec::new());
        let half = plan.half_width;
        // De un punto del eje al siguiente, entre dos distancias al eje; `low` y `high`, alturas en
        // cada esquina a partir de la de la calzada.
        let mut along = |part, i: usize, [from, to]: [f32; 2], low: &dyn Fn(f32, Point) -> f32, high: &dyn Fn(f32, Point) -> f32| {
            let ends = [(i, from), (i, to), (i + 1, to), (i + 1, from)].map(|(k, off)| (self.edge(k, off), plan.axis[k][2]));
            let level = |h: &dyn Fn(f32, Point) -> f32| ends.map(|(p, y)| [p[0], h(y, p), p[1]]);
            let ([a, b, c, d], [e, f, g, h]) = (level(low), level(high));
            out.push(Solid { part, corners: [a, b, c, d, e, f, g, h] });
        };
        for i in self.sections() {
            let covered = self.is_covered(i);
            along(Part::Floor, i, [-half - WALL_M, half + WALL_M], &|y, _| y - 1.0, &|y, _| y);
            for side in [-1.0, 1.0] {
                // Siempre de izquierda a derecha.
                let band = |a: f32, b: f32| if side < 0.0 { [-b, -a] } else { [a, b] };
                let (part, top): (_, &dyn Fn(f32, Point) -> f32) = if covered { (Part::Wall, &|y, _| y + plan.clearance + ROOF_M) } else { (Part::RampWall, &|y, p| surface(p[0], p[1]).max(y) + PARAPET_M) };
                along(part, i, band(half, half + WALL_M), &|y, _| y - 1.0, top);
                if plan.walkway > 0.0 {
                    along(Part::Walkway, i, band(half - plan.walkway, half), &|y, _| y - 0.5, &|y, _| y + WALKWAY_M);
                }
            }
            if plan.barrier {
                along(Part::Barrier, i, [-BARRIER_M[0], BARRIER_M[0]], &|y, _| y - 0.5, &|y, _| y + BARRIER_M[1]);
            }
            if covered {
                along(Part::Roof, i, [-half - WALL_M, half + WALL_M], &|y, _| y + plan.clearance, &|y, _| y + plan.clearance + ROOF_M);
            }
        }
        for (i, inward) in [(plan.covered[0], 1.0), (plan.covered[1], -1.0)] {
            let (l, r) = (self.edge(i, -half - WALL_M), self.edge(i, half + WALL_M));
            let across = unit(sub(r, l));
            let back = |p: Point| [p[0] + across[1] * WALL_M * inward, p[1] - across[0] * WALL_M * inward];
            let base = if inward > 0.0 { [l, r, back(r), back(l)] } else { [back(l), back(r), r, l] };
            let bottom = base.map(|p| [p[0], plan.axis[i][2] + plan.clearance, p[1]]);
            let top = base.map(|p| [p[0], surface(p[0], p[1]) + PARAPET_M, p[1]]);
            out.push(Solid { part: Part::Front, corners: std::array::from_fn(|k| if k < 4 { bottom[k] } else { top[k - 4] }) });
        }
        out
    }

    pub fn dip(&self, x: f32, z: f32) -> Option<Dip> {
        let (i, [from, to], off) = self.place([x, z], 0.0)?;
        let ([x0, z0, y0], [x1, z1, y1]) = (self.plan.axis[i], self.plan.axis[i + 1]);
        let (d, len) = (unit([x1 - x0, z1 - z0]), (x1 - x0).hypot(z1 - z0));
        let road = y0 + (y1 - y0) * from / (from + to).max(1e-6);
        // La acera de servicio va más alta que la calzada; la de un puente, no ([`crate::bridge`]).
        let aside = !self.over && off.abs() > self.plan.half_width - self.plan.walkway;
        let floor = if aside { road + WALKWAY_M } else { road };
        let rise = (y1 - y0) / len.max(1e-6);
        let room = (self.plan.half_width - self.plan.walkway - off.abs()).min(if self.plan.barrier { off.abs() - BARRIER_M[0] } else { f32::MAX });
        Some(Dip { floor, slope: [d[0] * rise, d[1] * rise], ceiling: self.is_covered(i).then_some(road + self.plan.clearance), room })
    }

    /// Fallos del propio paso y de cómo encaja en el suelo (`surface`: altura en cada punto).
    pub fn problems(&self, surface: impl Fn(f32, f32) -> f32) -> Vec<String> {
        let (p, n) = (&self.plan, self.plan.axis.len());
        let mut out = Vec::new();
        if p.axis.iter().flatten().chain([&p.half_width, &p.clearance, &p.walkway]).any(|v| !v.is_finite()) {
            return vec!["hay una medida que no es un número".into()];
        }
        if n < 4 || p.covered[0] == 0 || p.covered[0] >= p.covered[1] || p.covered[1] >= n - 1 {
            return vec![format!("`covered` dice entre qué puntos del eje hay techo, y tiene que quedar rampa a los dos lados ({n} puntos, techo de {} a {})", p.covered[0], p.covered[1])];
        }
        if p.half_width < 2.0 + p.walkway || p.walkway < 0.0 {
            out.push("`half_width` se queda corto: hacen falta 2 m de calzada por lado, además de la acera".into());
        }
        if p.clearance < 3.6 {
            out.push(format!("con {:.1} m de altura no cabe un autobús (`clearance`): como poco, 3,6", p.clearance));
        }
        for i in [0, n - 1] {
            let [x, z, y] = p.axis[i];
            let ground = surface(x, z);
            if (y - ground).abs() > 0.15 {
                out.push(format!("la rampa acaba a {y:.2} en ({x:.1}, {z:.1}), y el suelo está a {ground:.2}"));
            }
        }
        for i in self.sections() {
            let ([x0, z0, y0], [x1, z1, y1]) = (p.axis[i], p.axis[i + 1]);
            let slope = (y1 - y0).abs() / (x1 - x0).hypot(z1 - z0).max(1e-3);
            if slope > crate::relief::MAX_STREET_SLOPE {
                out.push(format!("la rampa de ({x0:.1}, {z0:.1}) tiene una cuesta del {:.0} %", slope * 100.0));
            }
            if self.is_covered(i) {
                let thin = [-1.0, 0.0, 1.0].into_iter().map(|s| self.edge(i, s * p.half_width)).find(|q| surface(q[0], q[1]) < y0 + p.clearance + ROOF_M);
                if let Some(q) = thin {
                    out.push(format!("el techo asoma del suelo en ({:.1}, {:.1})", q[0], q[1]));
                }
            }
        }
        out
    }
}

impl Paths {
    /// ¿Se va recto de `a` a `b`?
    fn clear(&self, a: (Point, bool), b: (Point, bool)) -> bool {
        let open = |walls: &[[Point; 2]], way: [Point; 2]| walls.iter().all(|w| crossing(*w, way).is_none());
        if a.1 == b.1 {
            return open(&self.walls[usize::from(a.1)], [a.0, b.0]) && (a.1 || open(&self.mouths, [a.0, b.0]));
        }
        let (up, down) = if a.1 { (b.0, a.0) } else { (a.0, b.0) };
        self.doors.iter().filter_map(|d| crossing(*d, [up, down])).any(|p| open(&self.walls[0], [up, p]) && open(&self.walls[1], [p, down]))
    }

    /// Los nodos por los que se va de `a` a `b`, si no se puede ir recto.
    fn between(&self, a: (Point, bool), b: (Point, bool)) -> Vec<(Point, bool)> {
        if self.clear(a, b) {
            return Vec::new();
        }
        let n = self.nodes.len();
        let near = |p: (Point, bool)| -> Vec<(usize, f32)> { (0..n).filter(|k| self.clear(p, self.nodes[*k])).map(|k| (k, far(p.0, self.nodes[k].0))).collect() };
        let (starts, ends) = (near(a), near(b));
        let all = starts.iter().flat_map(|s| ends.iter().map(move |e| (s.1 + self.steps[s.0 * n + e.0].0 + e.1, s.0, e.0)));
        let Some((long, mut k, end)) = all.min_by(|p, q| p.0.total_cmp(&q.0)) else { return Vec::new() };
        if long.is_infinite() {
            return Vec::new();
        }
        let mut out = vec![self.nodes[k]];
        while k != end {
            k = self.steps[k * n + end].1;
            out.push(self.nodes[k]);
        }
        out
    }
}

/// Lo menos que mide el forjado entre el techo y el suelo de encima (m).
pub const ROOF_M: f32 = 0.3;

/// Se queda con la parte de `poly` donde `side` no es negativo.
fn clip<T: Copy>(poly: &[T], side: impl Fn(&T) -> f32, mix: impl Fn(&T, &T, f32) -> T) -> Vec<T> {
    let mut out = Vec::new();
    for (i, a) in poly.iter().enumerate() {
        let b = &poly[(i + 1) % poly.len()];
        let (da, db) = (side(a), side(b));
        if da >= 0.0 {
            out.push(*a);
        }
        if (da > 0.0 && db < 0.0) || (da < 0.0 && db > 0.0) {
            out.push(mix(a, b, da / (da - db)));
        }
    }
    out
}

/// Trozos que quedan de un polígono convexo al recortarle unos huecos, también convexos. Los trozos
/// salen convexos y con el mismo sentido de giro. `None`: ningún hueco lo toca.
pub fn carve<T: Copy>(poly: &[T], holes: &[[Point; 4]], at: impl Fn(&T) -> Point, mix: impl Fn(&T, &T, f32) -> T) -> Option<Vec<Vec<T>>> {
    let mut whole = true;
    let mut left = vec![poly.to_vec()];
    let span = |v: &mut dyn Iterator<Item = Point>| v.fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |r, p| [r[0].min(p[0]), r[1].min(p[1]), r[2].max(p[0]), r[3].max(p[1])]);
    let all = span(&mut poly.iter().map(&at));
    // Los que quedan lejos ni se miran.
    let beside = |r: [f32; 4]| r[0] > all[2] || r[1] > all[3] || r[2] < all[0] || r[3] < all[1];
    for hole in holes.iter().filter(|h| !beside(span(&mut h.iter().copied()))) {
        let turn = |k: usize| sub(hole[(k + 1) % 4], hole[k]);
        let area: f32 = (0..4).map(|k| hole[k][0] * hole[(k + 1) % 4][1] - hole[(k + 1) % 4][0] * hole[k][1]).sum();
        // Metros hacia dentro del lado `k`.
        let within = |p: &T, k: usize| {
            let (e, q) = (unit(turn(k)), sub(at(p), hole[k]));
            (e[0] * q[1] - e[1] * q[0]) * area.signum()
        };
        const EDGE_M: f32 = 1e-3;
        left = left
            .into_iter()
            .flat_map(|mut rest| {
                if (0..4).any(|k| rest.iter().all(|p| within(p, k) < EDGE_M)) {
                    return vec![rest];
                }
                whole = false;
                let mut out = Vec::new();
                for k in 0..4 {
                    let away = clip(&rest, |p| -within(p, k), &mix);
                    if away.len() > 2 && away.iter().any(|p| within(p, k) < -EDGE_M) {
                        out.push(away);
                    }
                    rest = clip(&rest, |p| within(p, k), &mix);
                    if rest.len() < 3 {
                        break;
                    }
                }
                out
            })
            .collect();
    }
    (!whole).then_some(left)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Baja 6 m en 60, gira bajo tierra y vuelve a subir.
    pub(crate) fn bent() -> Underpass {
        Underpass {
            name: "Prueba".into(),
            axis: vec![[0.0, 0.0, 0.0], [30.0, 0.0, -3.0], [60.0, 0.0, -6.0], [80.0, 10.0, -6.0], [80.0, 40.0, -6.0], [80.0, 100.0, 0.0]],
            half_width: 6.0,
            walkway: 1.0,
            barrier: false,
            covered: [2, 4],
            clearance: 5.0,
        }
    }

    #[test]
    fn the_floor_follows_the_axis_and_only_the_middle_has_a_roof() {
        let t = Tunnel::new(bent());
        assert!(t.problems(|_, _| 0.0).is_empty(), "{:?}", t.problems(|_, _| 0.0));
        let dip = |x, z| t.dip(x, z);
        let ramp = dip(15.0, 4.5).unwrap();
        assert!((ramp.floor + 1.5).abs() < 1e-4 && ramp.ceiling.is_none() && (ramp.slope[0] + 0.1).abs() < 1e-5, "{ramp:?}");
        // Por la acera se va más alto, y el techo está donde estaba.
        assert!((dip(15.0, 5.5).unwrap().floor + 1.5 - WALKWAY_M).abs() < 1e-4);
        let aside = dip(74.5, 25.0).unwrap();
        assert!((aside.floor + 6.0 - WALKWAY_M).abs() < 1e-4 && aside.ceiling == Some(-1.0), "{aside:?}");
        assert!(dip(15.0, 6.5).is_none() && dip(-0.5, 0.0).is_none(), "fuera de los muros no hay nada");
        let deep = dip(80.0, 25.0).unwrap();
        assert_eq!((deep.floor, deep.ceiling), (-6.0, Some(-1.0)));
        assert!((dip(80.0, 70.0).unwrap().floor + 3.0).abs() < 1e-4);
    }

    /// Las piezas dejan libre el hueco por donde se circula y los pretiles asoman del suelo.
    #[test]
    fn the_parts_leave_the_road_free() {
        let t = Tunnel::new(bent());
        let solids = t.solids(|_, _| 0.0);
        let count = |p| solids.iter().filter(|s| s.part == p).count();
        assert_eq!([Part::Floor, Part::Walkway, Part::Wall, Part::RampWall, Part::Roof, Part::Front, Part::Barrier].map(count), [5, 10, 4, 6, 2, 2, 0]);
        for s in &solids {
            let (low, high) = s.corners.split_at(4);
            assert!(low.iter().zip(high).all(|(a, b)| a[1] < b[1]), "{:?} del revés", s.part);
            // Todas giran igual, así que las caras miran hacia fuera.
            let turn: f32 = (0..4).map(|k| low[k][0] * low[(k + 1) % 4][2] - low[(k + 1) % 4][0] * low[k][2]).sum();
            assert!(turn < 0.0, "{:?} gira al revés", s.part);
        }
        let top = |p| solids.iter().filter(|s| s.part == p).flat_map(|s| &s.corners[4..]).map(|c| c[1]).fold(f32::MIN, f32::max);
        assert!(top(Part::Roof) < 0.0 && top(Part::RampWall) == PARAPET_M && top(Part::Front) == PARAPET_M);
    }

    /// En las curvas no queda ni un punto de la calzada sin suelo, y la altura no da saltos.
    #[test]
    fn bends_have_no_gaps() {
        let t = Tunnel::new(bent());
        for i in t.sections() {
            let ([x0, z0, _], [x1, z1, _]) = (t.plan.axis[i], t.plan.axis[i + 1]);
            let d = unit([x1 - x0, z1 - z0]);
            let len = (x1 - x0).hypot(z1 - z0);
            for off in [-5.5f32, -2.0, 2.0, 5.5] {
                let mut before: Option<f32> = None;
                for k in 1..(len * 4.0) as i32 {
                    let s = k as f32 / 4.0;
                    let p = [x0 + d[0] * s - d[1] * off, z0 + d[1] * s + d[0] * off];
                    // Por dentro de la curva, el tramo se acaba antes.
                    let Some(dip) = t.dip(p[0], p[1]) else {
                        assert!(s < 6.0 || s > len - 6.0, "hueco en {p:?}");
                        continue;
                    };
                    // Solo el bordillo de la acera.
                    assert!(before.is_none_or(|b| (b - dip.floor).abs() < 0.08 || ((b - dip.floor).abs() - WALKWAY_M).abs() < 0.08), "salto en {p:?}");
                    before = Some(dip.floor);
                }
            }
        }
    }

    #[test]
    fn mistakes_are_explained() {
        let spoil = |f: &dyn Fn(&mut Underpass), ground: f32| {
            let mut u = bent();
            f(&mut u);
            Tunnel::new(u).problems(|_, _| ground).join("\n")
        };
        assert!(spoil(&|u| u.covered = [0, 4], 0.0).contains("rampa a los dos lados"));
        assert!(spoil(&|u| u.clearance = 3.0, 0.0).contains("no cabe un autobús"));
        assert!(spoil(&|u| u.clearance = 5.9, 0.0).contains("el techo asoma"));
        assert!(spoil(&|_| (), 1.0).contains("y el suelo está a 1.00"));
        assert!(spoil(&|u| u.axis[1][2] = -8.0, 0.0).contains("cuesta del 27 %"));
    }

    /// Paso a paso y rehaciendo el camino cada vez, como los agentes, se llega a todas partes sin tocar un
    /// muro ni la barrera, y solo se cambia de altura por las bocas.
    #[test]
    fn walkers_go_round_the_parapets_and_in_by_the_mouths() {
        for barrier in [false, true] {
            let t = Tunnel::new(Underpass { barrier, ..bent() });
            let ground = |p: [f32; 3]| match t.dip(p[0], p[2]) {
                Some(d) if d.ceiling.is_none_or(|c| p[1] < c) => d.floor,
                _ => 0.0,
            };
            let spots = [
                [30.0, 0.0, 20.0],   // a un lado de la primera rampa
                [30.0, 0.0, -20.0],  // al otro
                [30.0, 0.0, 6.5],    // con la espalda en el pretil
                [-15.0, 0.0, 1.0],   // delante de la boca
                [78.0, 0.0, 25.0],   // encima del túnel
                [95.0, 0.0, 70.0],   // al lado de la segunda rampa
                [40.0, -4.0, 3.0],   // en la primera rampa, por la derecha
                [40.0, -4.0, -3.0],  // y por la izquierda
                [77.0, -6.0, 25.0],  // bajo techo
                [83.0, -3.0, 70.0],  // en la segunda rampa
                [40.0, -4.0, 5.9],   // pegado al muro, abajo
            ];
            assert!(t.detour([30.0, 0.0, 20.0], [50.0, 0.0, 25.0]).is_empty(), "sin nada en medio, recto");
            for (n, from) in spots.into_iter().enumerate() {
                for to in spots.into_iter().enumerate().filter(|(k, _)| *k != n).map(|(_, p)| p) {
                    let (mut p, mut walked) = (from, 0.0);
                    p[1] = ground(p);
                    let mut settled = false;
                    while far([p[0], p[2]], [to[0], to[2]]) > 0.06 {
                        let next = t.detour(p, to).first().map_or([to[0], to[2]], |s| s.0);
                        let d = sub(next, [p[0], p[2]]);
                        let k = (0.05 / dot(d, d).sqrt().max(1e-6)).min(1.0);
                        let was = t.holds(p);
                        p = [p[0] + d[0] * k, p[1], p[2] + d[1] * k];
                        p[1] = ground(p);
                        if was != t.holds(p) {
                            let mouth = far([p[0], p[2]], [0.0, 0.0]).min(far([p[0], p[2]], [80.0, 100.0]));
                            assert!(mouth < 6.0 && p[1].abs() < WALKWAY_M + 0.05, "de {from:?} a {to:?} salta en {p:?}");
                        }
                        // Se sale del muro en el que se estuviera, y no se vuelve a entrar en ninguno.
                        let touches = if t.holds(p) {
                            t.dip(p[0], p[2]).is_some_and(|_| t.place([p[0], p[2]], 0.0).is_some_and(|(.., off)| off.abs() > 5.8 || (barrier && off.abs() < 0.35)))
                        } else {
                            t.place([p[0], p[2]], WALL_M + 0.1).is_some_and(|(i, ..)| !t.is_covered(i))
                        };
                        settled |= !touches;
                        let arriving = far([p[0], p[2]], [to[0], to[2]]) < 1.0;
                        assert!(!touches || !settled || arriving, "de {from:?} a {to:?} atraviesa un muro en {p:?}");
                        walked += 0.05;
                        assert!(walked < 500.0, "de {from:?} a {to:?} se queda en {p:?}");
                    }
                    assert!((p[1] - ground([to[0], to[1], to[2]])).abs() < 0.1, "de {from:?} a {to:?} acaba a otra altura: {p:?}");
                }
            }
        }
    }

    #[test]
    fn nobody_is_pushed_into_a_wall() {
        let t = Tunnel::new(Underpass { barrier: true, ..bent() });
        let stops = |from: [f32; 3], x: f32, z: f32| t.stops(from, [x, from[1], z]);
        let (road, street, top) = ([40.0, -3.1, 1.0], [40.0, 0.9, 7.0], [62.0, 0.9, 0.0]);
        assert!(!stops(road, 40.0, 2.0) && !stops(street, 40.0, 8.0) && !stops(top, 64.0, 0.0));
        assert!(stops(road, 40.0, 0.2) && stops(road, 40.0, -1.0), "la barrera");
        assert!(stops([40.0, -3.1, 5.0], 40.0, 6.1), "el muro, desde abajo");
        assert!(stops(street, 40.0, 6.3) && stops(street, 40.0, 5.0), "el pretil, desde la calle");
        assert!(stops(top, 60.2, 0.0), "el frente de la boca, desde encima");
    }

    fn area(p: &[Point]) -> f32 {
        (0..p.len()).map(|i| p[i][0] * p[(i + 1) % p.len()][1] - p[(i + 1) % p.len()][0] * p[i][1]).sum::<f32>() / 2.0
    }

    #[test]
    fn carving_leaves_everything_but_the_hole() {
        let mix = |a: &Point, b: &Point, t: f32| [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
        let square = [[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]];
        let cut = |hole: [Point; 4]| carve(&square, &[hole], |p| *p, mix);
        for flip in [false, true] {
            let turned = |mut h: [Point; 4]| {
                if flip {
                    h.reverse();
                }
                h
            };
            let inner = cut(turned([[4.0, 4.0], [6.0, 4.0], [6.0, 7.0], [4.0, 7.0]])).unwrap();
            assert!((inner.iter().map(|p| area(p)).sum::<f32>() - 94.0).abs() < 1e-3 && inner.iter().all(|p| area(p) > 0.0));
            let corner = cut(turned([[8.0, 8.0], [12.0, 8.0], [12.0, 12.0], [8.0, 12.0]])).unwrap();
            assert!((corner.iter().map(|p| area(p)).sum::<f32>() - 96.0).abs() < 1e-3);
            assert!(cut(turned([[-1.0, -1.0], [11.0, -1.0], [11.0, 11.0], [-1.0, 11.0]])).unwrap().is_empty(), "tapado del todo");
            assert!(cut(turned([[10.0, 0.0], [20.0, 0.0], [20.0, 9.0], [10.0, 9.0]])).is_none(), "tocarse no es pisarse");
        }
    }
}
