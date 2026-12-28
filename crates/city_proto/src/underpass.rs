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
const WALL_M: f32 = 0.4;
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
    /// Hacia la derecha en cada punto del eje, alargado para que los muros sigan rectos en las curvas.
    right: Vec<Point>,
    rect: [f32; 4],
}

fn sub(a: Point, b: Point) -> Point {
    [a[0] - b[0], a[1] - b[1]]
}
fn dot(a: Point, b: Point) -> f32 {
    a[0] * b[0] + a[1] * b[1]
}
fn unit(a: Point) -> Point {
    let n = dot(a, a).sqrt().max(1e-6);
    [a[0] / n, a[1] / n]
}

impl Tunnel {
    pub fn new(plan: Underpass) -> Self {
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
        let mut out = Self { plan, right, rect: [f32::MAX, f32::MAX, f32::MIN, f32::MIN] };
        for i in 0..n {
            for side in [-1.0, 1.0] {
                let p = out.edge(i, side * out.plan.half_width);
                out.rect = [out.rect[0].min(p[0]), out.rect[1].min(p[1]), out.rect[2].max(p[0]), out.rect[3].max(p[1])];
            }
        }
        out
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
        let [x0, z0, x1, z1] = self.rect;
        if x < x0 || x > x1 || z < z0 || z > z1 {
            return None;
        }
        let axis = &self.plan.axis;
        self.sections().find_map(|i| {
            let (a, b) = ([axis[i][0], axis[i][1]], [axis[i + 1][0], axis[i + 1][1]]);
            let ab = sub(b, a);
            let (len, d) = (dot(ab, ab).sqrt(), unit(ab));
            let p = sub([x, z], a);
            if (p[1] * d[0] - p[0] * d[1]).abs() > self.plan.half_width {
                return None;
            }
            // Metros pasado el corte del principio y hasta el del final.
            let ahead = |r: Point| unit([r[1], -r[0]]);
            let (from, to) = (dot(p, ahead(self.right[i])), dot(sub(b, [x, z]), ahead(self.right[i + 1])));
            if from < 0.0 || to < 0.0 {
                return None;
            }
            let (y0, y1) = (axis[i][2], axis[i + 1][2]);
            let floor = y0 + (y1 - y0) * from / (from + to).max(1e-6);
            let rise = (y1 - y0) / len.max(1e-6);
            let off = (p[1] * d[0] - p[0] * d[1]).abs();
            let room = (self.plan.half_width - self.plan.walkway - off).min(if self.plan.barrier { off - BARRIER_M[0] } else { f32::MAX });
            Some(Dip { floor, slope: [d[0] * rise, d[1] * rise], ceiling: self.is_covered(i).then_some(floor + self.plan.clearance), room })
        })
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
    for hole in holes {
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
        let ramp = dip(15.0, 5.5).unwrap();
        assert!((ramp.floor + 1.5).abs() < 1e-4 && ramp.ceiling.is_none() && (ramp.slope[0] + 0.1).abs() < 1e-5, "{ramp:?}");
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
                    assert!(before.is_none_or(|b| (b - dip.floor).abs() < 0.08), "salto en {p:?}");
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
