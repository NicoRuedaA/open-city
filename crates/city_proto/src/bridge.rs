//! Puentes por los que se circula (`[[bridge]]` en `city.toml`): un tablero a su altura, por encima de un
//! río, de otra calle o de una vaguada, con cuestas de subida si hacen falta.
//!
//! Es un paso inferior del revés ([`crate::underpass`]): también hay dos alturas en el mismo punto, pero
//! la calzada propia es la de arriba, y la de siempre, la de abajo. Por eso comparten las cuentas de la
//! planta y de por dónde se rodea a pie. Lo usan igual la física, el dibujo y el tráfico.

use crate::city::{Finish, Point};
use crate::underpass::{far, sub, Tunnel, Underpass, CLEAR_M, PIER_M, PIER_SHARE, WALL_M};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bridge {
    pub name: String,
    /// Eje del tablero: x, z y altura de la calzada. Empieza y acaba a ras del suelo.
    pub axis: Vec<[f32; 3]>,
    /// Del eje a cada barandilla (m).
    pub half_width: f32,
    /// Acera a cada lado, al pie de la barandilla (m).
    #[serde(default)]
    pub walkway: f32,
    /// Puntos del eje, contando desde 0, entre los que se pasa por debajo; lo demás son rampas macizas.
    /// Sin esto, todo el puente.
    #[serde(default)]
    pub open: Option<[usize; 2]>,
    /// Grueso del tablero (m).
    #[serde(default = "thickness")]
    pub thickness: f32,
    /// Metros desde el principio a los que hay una pila.
    #[serde(default)]
    pub piers: Vec<f32>,
    /// Alto de la barandilla (m).
    #[serde(default = "parapet")]
    pub parapet: f32,
    /// Material del tablero, las rampas y las pilas.
    #[serde(default = "stone")]
    pub finish: Finish,
    /// Barandilla de barrotes de este material. Sin esto, un pretil macizo como el resto.
    #[serde(default)]
    pub railing: Option<Finish>,
    /// El juego pone solo el tablero que se pisa: ni lo dibuja ni lo cierra. El aspecto y las cajas (`solid`) de
    /// la barandilla los trae un modelo, que puede tener apartaderos o arcos que aquí no caben.
    #[serde(default)]
    pub hidden: bool,
}

fn thickness() -> f32 {
    0.8
}
fn parapet() -> f32 {
    1.0
}
fn stone() -> Finish {
    Finish::Stone
}

/// Lo menos que puede medir una barandilla (m): por encima de la cintura.
const PARAPET_MIN_M: f32 = 0.9;
/// Escalón que se admite entre el tablero y la calle de los extremos (m).
const STEP_M: f32 = 0.08;
/// Lo que puede asomar el suelo por encima de la calzada (m): menos que lo que la calzada se dibuja
/// por debajo de donde se pisa.
const POKE_M: f32 = 0.04;
/// Hueco para pasar por debajo a pie y en autobús (m).
pub const WALK_UNDER_M: f32 = 2.2;
pub const DRIVE_UNDER_M: f32 = 3.6;
/// Lo que se meten en el suelo las rampas y las pilas (m).
const ROOT_M: f32 = 1.0;
/// Bordillo de las aceras del tablero: ancho y alto (m), como los de la calle.
const KERB_M: [f32; 2] = [0.2, 0.035];
/// La calzada se dibuja un bordillo por debajo de donde se pisa, como en las calles.
pub const ROAD_DROP_M: f32 = 0.06;
const WALKWAY_DROP_M: f32 = 0.004;

/// El tablero en un punto del plano.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Deck {
    /// Altura de la calzada.
    pub floor: f32,
    /// Lo que sube por metro hacia el este y hacia el sur.
    pub slope: [f32; 2],
    /// Altura de su cara de abajo; `None` en las rampas, que son macizas.
    pub underside: Option<f32>,
    /// Metros libres de calzada hasta la acera o la barandilla más cercana; negativo, en la acera.
    pub room: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Part {
    /// Lo que se pisa, con las rampas hasta el suelo. No se ve: se ve lo demás.
    Slab,
    /// El cuerpo del tablero, hasta debajo de la calzada.
    Body,
    Road,
    Walkway,
    Kerb,
    Parapet,
    Pier,
}

impl Part {
    /// ¿Se choca con ella?
    pub fn is_solid(self) -> bool {
        matches!(self, Self::Slab | Self::Parapet | Self::Pier)
    }
}

/// Pieza de seis caras: las cuatro esquinas de abajo y, en el mismo orden, las de arriba.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Solid {
    pub part: Part,
    pub corners: [[f32; 3]; 8],
}

/// Por dónde entra o sale un camino de la planta de un puente.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gate {
    /// Por un extremo: va por encima.
    End,
    /// Cruzando una barandilla: va por debajo.
    Side,
    /// Por un lado de una rampa, que es maciza: choca.
    Ramp,
    /// Empieza o acaba dentro.
    Inside,
}

/// Trozo de un camino que cae en la planta de un puente.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Run {
    /// Metros desde el principio del camino.
    pub span: [f32; 2],
    pub gates: [Gate; 2],
}

impl Run {
    /// ¿Va por debajo? `None` si empieza y acaba dentro y no se sabe.
    pub fn is_under(&self) -> Option<bool> {
        let has = |g| self.gates.contains(&g);
        if has(Gate::Side) || has(Gate::Ramp) { Some(true) } else { has(Gate::End).then_some(false) }
    }
}

/// Un puente con sus cuentas hechas.
#[derive(Debug, Clone, PartialEq)]
pub struct Span {
    pub plan: Bridge,
    way: Tunnel,
}

impl Span {
    pub fn new(plan: Bridge) -> Self {
        let open = plan.open.unwrap_or([0, plan.axis.len().saturating_sub(1)]);
        let way = Underpass { name: String::new(), axis: plan.axis.clone(), half_width: plan.half_width, walkway: plan.walkway, barrier: false, covered: open, clearance: -plan.thickness };
        let way = Tunnel::over(way, plan.piers.clone());
        Self { plan, way }
    }

    /// Por dónde se rodea a pie y qué queda a cada lado; aquí, «abajo» es el tablero.
    pub(crate) fn way(&self) -> &Tunnel {
        &self.way
    }

    pub fn sections(&self) -> std::ops::Range<usize> {
        self.way.sections()
    }

    /// ¿Se pasa por debajo del tramo que empieza en el punto `i`?
    pub fn is_open(&self, i: usize) -> bool {
        self.way.is_covered(i)
    }

    /// Planta del tramo `i`, `more` metros más ancha por cada lado.
    pub fn quad(&self, i: usize, more: f32) -> [Point; 4] {
        self.way.quad(i, more)
    }

    pub fn deck(&self, x: f32, z: f32) -> Option<Deck> {
        let d = self.way.dip(x, z)?;
        Some(Deck { floor: d.floor, slope: d.slope, underside: d.ceiling, room: d.room })
    }

    /// Altura de la calzada del tramo `i` en `p`, que puede estar en su mismo borde.
    pub fn level(&self, i: usize, p: Point) -> f32 {
        self.way.level(i, p)
    }

    /// ¿Está `p` en el tablero o por encima?
    pub fn holds(&self, p: [f32; 3]) -> bool {
        self.way.holds(p)
    }

    /// Los trozos de un camino que caen en la planta del puente.
    pub fn runs(&self, path: &[Point]) -> Vec<Run> {
        const STEP: f32 = 0.25;
        let inside = |p: Point| self.way.place(p, 0.0);
        let mut out = Vec::new();
        let (mut open, mut done) = (None, 0.0);
        let mut was = path.first().is_some_and(|p| inside(*p).is_some());
        if was {
            open = Some((0.0, Gate::Inside));
        }
        for w in path.windows(2) {
            let long = far(w[0], w[1]);
            let at = |s: f32| [w[0][0] + (w[1][0] - w[0][0]) * s / long, w[0][1] + (w[1][1] - w[0][1]) * s / long];
            // Lejos no hace falta ir paso a paso.
            if long > 1e-4 && (was || self.way.near(w[0], w[1])) {
                let steps = (long / STEP).ceil();
                for k in 1..=steps as usize {
                    let [mut a, mut b] = [(k - 1) as f32, k as f32].map(|k| long * k / steps);
                    if inside(at(b)).is_some() == was {
                        continue;
                    }
                    for _ in 0..12 {
                        let mid = (a + b) / 2.0;
                        if inside(at(mid)).is_some() == was { a = mid } else { b = mid }
                    }
                    let (s, gate) = if was { (a, self.gate(at(a))) } else { (b, self.gate(at(b))) };
                    match open.take() {
                        Some((from, first)) => out.push(Run { span: [from, done + s], gates: [first, gate] }),
                        None => open = Some((done + s, gate)),
                    }
                    was = !was;
                }
            }
            done += long;
        }
        if let Some((from, first)) = open {
            out.push(Run { span: [from, done], gates: [first, Gate::Inside] });
        }
        out
    }

    /// Qué borde tiene más cerca un punto de dentro.
    fn gate(&self, p: Point) -> Gate {
        let Some((i, [from, to], off)) = self.way.place(p, 0.0) else { return Gate::Inside };
        let first = if i == 0 { from } else { f32::MAX };
        let last = if i + 1 == self.sections().end { to } else { f32::MAX };
        if first.min(last) <= self.plan.half_width - off.abs() {
            Gate::End
        } else if self.is_open(i) {
            Gate::Side
        } else {
            Gate::Ramp
        }
    }

    /// Por dónde se cruza a pie de una punta a otra, por la acera de la derecha: x, altura y z.
    pub(crate) fn crossing(&self, back: bool) -> Vec<[f32; 3]> {
        let (n, half) = (self.plan.axis.len(), self.plan.half_width);
        let aside = if self.plan.walkway >= 2.0 * CLEAR_M { half - self.plan.walkway / 2.0 } else { half / 2.0 };
        let mut out: Vec<[f32; 3]> = (0..n)
            .map(|i| {
                let [x, z] = self.way.edge(i, if back { -aside } else { aside });
                // Medio metro dentro de las bocas, para estar ya en el tablero.
                let (d, on) = if i + 1 == n { (self.way.heading(i - 1), -0.5) } else { (self.way.heading(i), if i == 0 { 0.5 } else { 0.0 }) };
                let p = [x + d[0] * on, z + d[1] * on];
                [p[0], self.deck(p[0], p[1]).map_or(self.plan.axis[i][2], |d| d.floor), p[1]]
            })
            .collect();
        if back {
            out.reverse();
        }
        out
    }

    /// ¿Se pisan las plantas de los dos? Tocarse por un extremo vale.
    pub(crate) fn overlaps(&self, other: &Span) -> bool {
        [-1.0, 0.0, 1.0].iter().any(|side| {
            let line: Vec<Point> = (0..self.plan.axis.len()).map(|i| self.way.edge(i, side * self.plan.half_width)).collect();
            other.runs(&line).iter().any(|r| r.span[1] - r.span[0] > 0.5)
        })
    }

    /// Centro, dirección y altura del tablero de cada pila.
    fn pier_spots(&self) -> impl Iterator<Item = (Point, Point, f32)> + '_ {
        self.plan.piers.iter().filter_map(|s| {
            let (i, t) = self.way.station(*s)?;
            let (a, b) = (self.plan.axis[i], self.plan.axis[i + 1]);
            let mix = |k: usize| a[k] + (b[k] - a[k]) * t;
            Some(([mix(0), mix(1)], self.way.heading(i), mix(2)))
        })
    }

    /// Metros de `p` a la pila más cercana.
    pub fn to_pier(&self, p: Point) -> f32 {
        let gap = |(c, d, _): (Point, Point, f32)| {
            let q = sub(p, c);
            let (on, off) = (q[0] * d[0] + q[1] * d[1], q[1] * d[0] - q[0] * d[1]);
            (on.abs() - PIER_M / 2.0).max(0.0).hypot((off.abs() - self.plan.half_width * PIER_SHARE).max(0.0))
        };
        self.pier_spots().map(gap).fold(f32::MAX, f32::min)
    }

    /// Las piezas de las que está hecho. `bed`: altura de lo que hay debajo en cada punto, sea la calle o
    /// el fondo del río.
    pub fn solids(&self, bed: impl Fn(f32, f32) -> f32) -> Vec<Solid> {
        let (plan, mut out) = (&self.plan, Vec::new());
        let half = plan.half_width;
        for i in self.sections() {
            // De un punto del eje al siguiente, entre dos distancias al eje, y a unas alturas de la calzada.
            let mut along = |part, [from, to]: [f32; 2], low: &dyn Fn(f32) -> f32, high: f32| {
                let ends = [(i, from), (i, to), (i + 1, to), (i + 1, from)].map(|(k, off)| (self.way.edge(k, off), plan.axis[k][2]));
                let level = |h: &dyn Fn(f32) -> f32| ends.map(|(p, y)| [p[0], h(y), p[1]]);
                let ([a, b, c, d], [e, f, g, h]) = (level(low), level(&|y| y + high));
                out.push(Solid { part, corners: [a, b, c, d, e, f, g, h] });
            };
            let root = self.samples(i, half + WALL_M).map(|(p, _)| bed(p[0], p[1])).fold(f32::MAX, f32::min) - ROOT_M;
            let open = self.is_open(i);
            let base = |y: f32| if open { y - plan.thickness } else { root.min(y - plan.thickness) };
            let outer = half + WALL_M;
            along(Part::Slab, [-outer, outer], &base, 0.0);
            along(Part::Body, [-outer, outer], &base, -ROAD_DROP_M - 0.005);
            let road = if plan.walkway > KERB_M[0] { half - plan.walkway } else { half };
            along(Part::Road, [-road, road], &|y| y - ROAD_DROP_M - 0.005, -ROAD_DROP_M);
            for side in [-1.0, 1.0] {
                // Siempre de izquierda a derecha.
                let band = |a: f32, b: f32| if side < 0.0 { [-b, -a] } else { [a, b] };
                if road < half {
                    along(Part::Kerb, band(road, road + KERB_M[0]), &|y| y - 0.2, KERB_M[1]);
                    along(Part::Walkway, band(road + KERB_M[0], half), &|y| y - 0.2, -WALKWAY_DROP_M);
                }
                if !plan.hidden {
                    along(Part::Parapet, band(half, outer), &|y| y - 0.2, plan.parapet);
                }
            }
        }
        for (c, d, y) in self.pier_spots() {
            let (wide, deep) = (half * PIER_SHARE, PIER_M / 2.0);
            let plan_of = [(-wide, -deep), (wide, -deep), (wide, deep), (-wide, deep)].map(|(off, on)| [c[0] - d[1] * off + d[0] * on, c[1] + d[0] * off + d[1] * on]);
            let foot = plan_of.iter().map(|p| bed(p[0], p[1])).fold(f32::MAX, f32::min) - ROOT_M;
            // Un pelo dentro del tablero, también en cuesta.
            let top = y - plan.thickness + 0.15;
            out.push(Solid { part: Part::Pier, corners: std::array::from_fn(|k| [plan_of[k % 4][0], if k < 4 { foot.min(top - 0.1) } else { top }, plan_of[k % 4][1]]) });
        }
        out
    }

    /// Puntos repartidos por el tramo `i`, hasta `half` metros a cada lado, y la altura de la calzada.
    pub(crate) fn samples(&self, i: usize, half: f32) -> impl Iterator<Item = (Point, f32)> + '_ {
        let long = far(self.way.edge(i, 0.0), self.way.edge(i + 1, 0.0));
        let n = (long / 2.0).ceil().clamp(1.0, 500.0) as usize;
        (0..=n).flat_map(move |k| {
            let t = k as f32 / n as f32;
            (-2..=2).map(move |s| {
                let off = half * s as f32 / 2.0;
                let (a, b) = (self.way.edge(i, off), self.way.edge(i + 1, off));
                let mix = |p: f32, q: f32| p + (q - p) * t;
                ([mix(a[0], b[0]), mix(a[1], b[1])], mix(self.plan.axis[i][2], self.plan.axis[i + 1][2]))
            })
        })
    }

    /// Fallos del propio puente y de cómo encaja en el suelo. `soil`: altura del suelo en cada punto;
    /// `bed`: igual, y en los huecos, la de su fondo.
    pub fn problems(&self, soil: impl Fn(f32, f32) -> f32, bed: impl Fn(f32, f32) -> f32) -> Vec<String> {
        let (p, n) = (&self.plan, self.plan.axis.len());
        let mut out = Vec::new();
        if p.axis.iter().flatten().chain([&p.half_width, &p.walkway, &p.thickness, &p.parapet]).chain(&p.piers).any(|v| !v.is_finite()) {
            return vec!["hay una medida que no es un número".into()];
        }
        if n < 2 || self.sections().any(|i| far(self.way.edge(i, 0.0), self.way.edge(i + 1, 0.0)) < 0.5) {
            return vec!["`axis` necesita dos puntos o más, separados al menos 0,5 m".into()];
        }
        let [from, to] = self.way.plan.covered;
        if from >= to || to >= n {
            return vec![format!("`open` dice entre qué puntos del eje se pasa por debajo, de menor a mayor ({n} puntos, y pone de {from} a {to})")];
        }
        if p.walkway < 0.0 || p.half_width - p.walkway < 1.0 {
            out.push("`half_width` se queda corto: hace falta 1 m por lado, además de la acera (y para que pasen coches, lo que pidan sus carriles)".into());
        }
        if !(0.2..=4.0).contains(&p.thickness) {
            out.push(format!("un tablero de {:.2} m de grueso (`thickness`): entre 0,2 y 4", p.thickness));
        }
        if !p.hidden && p.parapet < PARAPET_MIN_M {
            out.push(format!("con una barandilla de {:.2} m (`parapet`) se cae la gente: como poco, {PARAPET_MIN_M}", p.parapet).replace("0.9", "0,9"));
        }
        for i in 1..n - 1 {
            let (a, b) = (self.way.heading(i - 1), self.way.heading(i));
            if a[0] * b[0] + a[1] * b[1] < 0.5 {
                out.push(format!("gira demasiado de golpe en ({:.1}, {:.1}): reparte la curva en más puntos", p.axis[i][0], p.axis[i][1]));
            }
        }
        for i in [0, n - 1] {
            let y = p.axis[i][2];
            let off = [-1.0, 0.0, 1.0].map(|s| self.way.edge(i, s * p.half_width)).map(|q| (q, soil(q[0], q[1]))).into_iter().max_by(|a, b| (a.1 - y).abs().total_cmp(&(b.1 - y).abs()));
            if let Some((q, ground)) = off.filter(|o| (o.1 - y).abs() > STEP_M) {
                out.push(format!("acaba a {y:.2} y el suelo está a {ground:.2} en ({:.1}, {:.1}): queda un escalón", q[0], q[1]));
            }
        }
        for i in self.sections() {
            let ([x0, z0, y0], [x1, z1, y1]) = (p.axis[i], p.axis[i + 1]);
            let slope = (y1 - y0).abs() / (x1 - x0).hypot(z1 - z0).max(1e-3);
            if slope > crate::relief::MAX_STREET_SLOPE + 1e-4 {
                out.push(format!("el tramo de ({x0:.1}, {z0:.1}) tiene una cuesta del {:.0} %; como mucho, {:.0} %", slope * 100.0, crate::relief::MAX_STREET_SLOPE * 100.0));
            }
            // Lo que asoma en los extremos ya se ha dicho.
            let ends = [p.axis[0], p.axis[n - 1]].map(|[x, z, _]| [x, z]);
            let poke = self.samples(i, p.half_width).filter(|(q, _)| ends.iter().all(|e| far(*e, *q) > p.half_width + 1.0)).map(|(q, y)| (q, bed(q[0], q[1]) - y)).max_by(|a, b| a.1.total_cmp(&b.1));
            if let Some((q, more)) = poke.filter(|o| o.1 > POKE_M) {
                out.push(format!("el suelo asoma {more:.2} m por encima de la calzada en ({:.1}, {:.1})", q[0], q[1]));
            }
        }
        for (i, inner) in [(from, from), (to, to - 1)] {
            // Al lado de una rampa el hueco empieza de golpe: tiene que caber una persona.
            if i > 0 && i < n - 1 {
                let low = self.samples(inner, p.half_width).filter(|(q, _)| far(*q, self.way.edge(i, 0.0)) < p.half_width + 1.0).map(|(q, y)| y - p.thickness - bed(q[0], q[1])).fold(f32::MAX, f32::min);
                if low < WALK_UNDER_M {
                    out.push(format!("junto a la rampa de ({:.1}, {:.1}) quedan {low:.2} m por debajo; como poco, 2,2: alarga la rampa (`open`)", p.axis[i][0], p.axis[i][1]));
                }
            }
        }
        for s in &p.piers {
            if !self.way.station(*s).is_some_and(|(i, _)| self.is_open(i)) {
                out.push(format!("la pila a {s:.1} m del principio (`piers`) no cae donde se pasa por debajo"));
            }
        }
        out
    }
}

/// Hacia la derecha de quien va por `d`.
#[cfg(test)]
fn right(d: Point) -> Point {
    let d = crate::underpass::unit(d);
    [-d[1], d[0]]
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Sube 6 m en 40, cruza recto, gira un poco y vuelve a bajar.
    pub(crate) fn hump() -> Bridge {
        Bridge {
            name: "Prueba".into(),
            axis: vec![[0.0, 0.0, 0.0], [40.0, 0.0, 6.0], [80.0, 0.0, 6.0], [100.0, 5.0, 6.0], [140.0, 15.0, 0.0]],
            half_width: 6.0,
            walkway: 1.6,
            open: Some([1, 3]),
            thickness: 0.8,
            piers: vec![60.0],
            parapet: 1.0,
            finish: Finish::Stone,
            railing: None,
            hidden: false,
        }
    }

    /// De orilla a orilla, sin rampas.
    pub(crate) fn plain() -> Bridge {
        Bridge { axis: vec![[0.0, 0.0, 0.0], [40.0, 0.0, 0.0]], open: None, piers: vec![], ..hump() }
    }

    #[test]
    fn the_deck_follows_the_axis_and_only_the_open_part_has_room_below() {
        let s = Span::new(hump());
        assert_eq!(s.problems(|_, _| 0.0, |_, _| 0.0), Vec::<String>::new());
        let ramp = s.deck(20.0, 5.9).unwrap();
        assert!((ramp.floor - 3.0).abs() < 1e-4 && ramp.underside.is_none() && (ramp.slope[0] - 0.15).abs() < 1e-5, "{ramp:?}");
        let top = s.deck(60.0, 1.0).unwrap();
        assert!((top.floor - 6.0).abs() < 1e-5 && (top.underside.unwrap() - 5.2).abs() < 1e-5 && (top.room - 3.4).abs() < 1e-5, "{top:?}");
        assert!(s.deck(60.0, 6.1).is_none() && s.deck(-0.1, 0.0).is_none());
        assert!(s.holds([60.0, 6.0, 0.0]) && s.holds([20.0, 3.0, 0.0]) && !s.holds([60.0, 1.0, 0.0]) && !s.holds([60.0, 6.0, 7.0]));
    }

    /// Por encima se entra por los extremos y por debajo, de lado: también al sesgo.
    #[test]
    fn paths_know_whether_they_go_over_or_under() {
        let s = Span::new(hump());
        let under = |path: &[Point]| s.runs(path).iter().map(Run::is_under).collect::<Vec<_>>();
        assert_eq!(under(&[[-20.0, 2.0], [82.0, 2.0], [170.0, 25.0]]), [Some(false)]);
        assert_eq!(under(&[[60.0, -50.0], [60.0, 50.0]]), [Some(true)]);
        assert_eq!(under(&[[45.0, -10.0], [78.0, 10.0]]), [Some(true)], "muy al sesgo");
        assert_eq!(under(&[[60.0, 30.0], [60.0, 0.0]]), [Some(true)], "un cruce debajo");
        assert_eq!(under(&[[62.0, 1.0], [66.0, 2.0]]), [None], "todo dentro: no se sabe");
        assert_eq!(under(&[[-20.0, 20.0], [150.0, 60.0]]), []);
        // Por encima, da la vuelta y vuelve por debajo.
        assert_eq!(under(&[[-20.0, 2.0], [82.0, 2.0], [170.0, 25.0], [170.0, 60.0], [60.0, 60.0], [60.0, -30.0]]), [Some(false), Some(true)]);
        let run = s.runs(&[[60.0, -50.0], [60.0, 50.0]])[0];
        assert!((run.span[0] - 44.0).abs() < 0.01 && (run.span[1] - 56.0).abs() < 0.01, "{run:?}");
        assert_eq!(s.runs(&[[20.0, -20.0], [20.0, 20.0]])[0].gates, [Gate::Ramp; 2], "la rampa es maciza");
        assert_eq!(s.runs(&[[-20.0, 2.0], [50.0, 2.0], [50.0, 30.0]])[0].gates, [Gate::End, Gate::Side], "entra por la boca y se tira");
    }

    #[test]
    fn the_parts_are_upright_and_leave_both_ways_free() {
        let s = Span::new(hump());
        let solids = s.solids(|_, _| -1.0);
        for p in &solids {
            let (low, high) = p.corners.split_at(4);
            assert!(low.iter().zip(high).all(|(a, b)| a[1] < b[1]), "{:?} del revés", p.part);
            let turn: f32 = (0..4).map(|k| low[k][0] * low[(k + 1) % 4][2] - low[(k + 1) % 4][0] * low[k][2]).sum();
            assert!(turn < 0.0, "{:?} gira al revés", p.part);
        }
        let lowest = |i: usize| solids.iter().filter(|p| p.part == Part::Slab).nth(i).unwrap().corners.iter().map(|c| c[1]).fold(f32::MAX, f32::min);
        assert!((lowest(0) + 2.0).abs() < 1e-5 && (lowest(1) - 5.2).abs() < 1e-5, "la rampa llega al suelo y lo demás queda en el aire");
        let pier = solids.iter().find(|p| p.part == Part::Pier).unwrap();
        assert!((pier.corners[0][1] + 2.0).abs() < 1e-5 && pier.corners[4][1] < 6.0);
        assert!(s.to_pier([60.0, 0.0]) == 0.0 && (s.to_pier([63.6, 0.0]) - 3.0).abs() < 1e-3);
    }

    /// Con `hidden` queda lo que se pisa; la barandilla, con su alto, es cosa del modelo.
    #[test]
    fn a_hidden_bridge_keeps_the_deck_and_drops_the_parapet() {
        let count = |hidden, part| Span::new(Bridge { hidden, ..hump() }).solids(|_, _| -1.0).iter().filter(|s| s.part == part).count();
        assert_eq!((count(false, Part::Parapet), count(true, Part::Parapet)), (8, 0));
        assert_eq!((count(false, Part::Slab), count(true, Part::Slab)), (4, 4));
        assert!(Span::new(Bridge { hidden: true, parapet: 0.0, ..hump() }).problems(|_, _| 0.0, |_, _| 0.0).is_empty());
    }

    #[test]
    fn mistakes_are_explained() {
        let spoil = |f: &dyn Fn(&mut Bridge), ground: f32| {
            let mut b = hump();
            f(&mut b);
            Span::new(b).problems(|_, _| ground, |_, _| ground).join("\n")
        };
        assert!(spoil(&|_| (), 0.3).contains("queda un escalón"));
        assert!(spoil(&|b| b.axis[1][0] = 25.0, 0.0).contains("cuesta del 24 %"));
        assert!(spoil(&|b| b.axis[2][2] = -0.5, 0.0).contains("el suelo asoma"));
        assert!(spoil(&|b| b.open = Some([1, 9]), 0.0).contains("`open` dice"));
        assert!(spoil(&|b| b.open = Some([0, 3]), 0.0).is_empty(), "sin rampa macizada también vale");
        assert!(spoil(&|b| b.piers = vec![20.0], 0.0).contains("la pila a 20.0 m"));
        assert!(spoil(&|b| b.parapet = 0.4, 0.0).contains("se cae la gente"));
        assert!(spoil(&|b| b.walkway = 5.5, 0.0).contains("`half_width` se queda corto"));
        assert!(spoil(&|b| (b.axis[1][2], b.axis[2][2], b.axis[3][2]) = (2.0, 2.0, 2.0), 0.0).contains("alarga la rampa"));
        assert!(spoil(&|b| b.axis = vec![[0.0; 3]], 0.0).contains("dos puntos o más"));
        assert!(spoil(&|b| b.axis = vec![[0.0, 0.0, 0.0], [40.0, 0.0, 6.0], [40.0, 40.0, 6.0], [80.0, 40.0, 0.0]], 0.0).contains("de golpe"));
    }

    /// Paso a paso, como los agentes: nadie atraviesa una barandilla, una rampa ni una pila, y solo se
    /// cambia de altura por los extremos.
    #[test]
    fn walkers_change_level_only_at_the_ends() {
        for plan in [hump(), plain()] {
            let s = Span::new(plan);
            let end = |i: usize| [s.plan.axis[i][0], s.plan.axis[i][1]];
            let (first, last) = (end(0), end(s.plan.axis.len() - 1));
            let flat = s.plan.axis.len() == 2;
            let ground = |p: [f32; 3]| if s.holds(p) { s.deck(p[0], p[2]).unwrap().floor } else if flat { -6.0 } else { 0.0 };
            let spots: Vec<[f32; 3]> = if flat {
                vec![[20.0, 0.0, 3.0], [20.0, -6.0, 3.0], [20.0, -6.0, 20.0], [5.0, 0.0, -4.0], [-10.0, -6.0, 0.0]]
            } else {
                vec![[60.0, 6.0, 3.0], [54.0, 0.0, 3.5], [63.0, 0.0, -20.0], [20.0, 3.0, -4.0], [20.0, 0.0, 12.0], [-15.0, 0.0, 1.0], [57.0, 0.0, 0.0], [160.0, 0.0, 20.0], [90.0, 6.0, -1.0], [20.0, 0.0, 6.5]]
            };
            for from in &spots {
                for to in spots.iter().filter(|t| *t != from) {
                    let (mut p, mut walked, mut settled) = (*from, 0.0, false);
                    while far([p[0], p[2]], [to[0], to[2]]) > 0.06 || s.holds(p) != s.holds(*to) {
                        let next = s.way().detour(p, *to).first().map_or([to[0], to[2]], |n| n.0);
                        let d = sub(next, [p[0], p[2]]);
                        let k = (0.05 / d[0].hypot(d[1]).max(1e-6)).min(1.0);
                        let (was, q) = (s.holds(p), [p[0] + d[0] * k, p[2] + d[1] * k]);
                        // Al poner el pie en un extremo se está en el tablero.
                        let mouth = [first, last].iter().any(|m| far(*m, q) < 6.5) && !was;
                        let y = if mouth && s.way().place(q, 0.0).is_some_and(|(i, [a, b], _)| (i == 0 && a < 0.2) || (i + 1 == s.sections().end && b < 0.2)) { s.deck(q[0], q[1]).unwrap().floor } else { p[1] };
                        p = [q[0], y, q[1]];
                        p[1] = ground(p);
                        if was != s.holds(p) {
                            assert!([first, last].iter().any(|m| far(*m, q) < 6.5), "de {from:?} a {to:?} salta en {p:?}");
                        }
                        let touches = if s.holds(p) {
                            s.way().place(q, 0.0).is_some_and(|(.., off)| off.abs() > 5.8)
                        } else {
                            s.to_pier(q) < 0.1 || s.way().place(q, WALL_M + 0.1).is_some_and(|(i, ..)| !s.is_open(i))
                        };
                        settled |= !touches;
                        assert!(!touches || !settled || far(q, [to[0], to[2]]) < 1.0, "de {from:?} a {to:?} atraviesa algo en {p:?}");
                        walked += 0.05;
                        assert!(walked < 600.0, "de {from:?} a {to:?} se queda en {p:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn the_crossing_stays_on_the_deck() {
        let s = Span::new(hump());
        for back in [false, true] {
            let way = s.crossing(back);
            assert!(way.iter().all(|p| s.holds(*p) && s.deck(p[0], p[2]).unwrap().room < 0.0), "por la acera: {way:?}");
            // Por la derecha de quien cruza.
            let side = right(sub([way[2][0], way[2][2]], [way[1][0], way[1][2]]));
            assert!((way[1][2] * side[1]) > 0.0);
        }
    }
}
