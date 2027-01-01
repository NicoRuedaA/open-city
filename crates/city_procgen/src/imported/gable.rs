//! Cubierta de una casa de pueblo: teja árabe a dos aguas, con la cumbrera paralela a la calle.
//!
//! Es la misma en la cáscara y en la parcela, así que al cargarla no cambia. Una planta muy honda lleva
//! varias cumbreras seguidas. Cada trozo es plano y cuelga del tramo de fachada que tiene más cerca.

use super::palma::{named, Finish, Pen, Uv};
use super::*;
use crate::mesh::triangulate;

/// Lo que sube por metro, y lo más que sube (m).
const PITCH: f32 = 0.30;
const MOST_M: f32 = 2.3;
/// Fondo que cubre como mucho un tejado de dos aguas.
const DEEP_M: f32 = 16.0;
/// Vuelo del alero, desde la línea de la huella, y grueso de la cubierta.
const OVER_M: f32 = 0.5;
const THICK_M: f32 = 0.12;
/// Cara exterior del muro.
const WALL: f32 = WALL_T / 2.0;
/// Ancho de la teja de la cumbrera, a cada lado, y lo que sobresale.
const CAP: (f32, f32) = (0.17, 0.09);

/// Tejas viejas, claras, pardas y nuevas.
const TILES: [Finish; 4] = [
    named("palma_teja_0", [0.66, 0.55, 0.45], 0.95),
    named("palma_teja_1", [0.71, 0.57, 0.44], 0.95),
    named("palma_teja_2", [0.58, 0.50, 0.42], 0.95),
    named("palma_teja_3", [0.68, 0.50, 0.38], 0.95),
];
/// Canto de las tejas y bajo del alero.
const EDGE: Finish = Finish { color: [0.55, 0.42, 0.33], look: None };
const SOFFIT: Finish = Finish { color: [0.60, 0.49, 0.37], look: None };
const CHIMNEY: Finish = Finish { color: [0.76, 0.68, 0.56], look: None };

/// Cómo acaba el tejado en cada arista.
#[derive(Clone, Copy, PartialEq)]
enum Side {
    /// Alero a la calle: vuela y se ve por debajo.
    Eave,
    /// Testero a la calle: la teja asoma un poco.
    Rake,
    /// Da a un vecino o a un patio: acaba en el muro.
    Flush,
}

impl Side {
    fn over(self) -> f32 {
        match self {
            Side::Eave => OVER_M,
            Side::Rake => WALL + 0.07,
            Side::Flush => 0.0,
        }
    }
}

pub(super) struct Gable {
    along: [f32; 2],
    across: [f32; 2],
    /// Dónde empieza el fondo, lo que mide cada faldón y cuántos hay: siempre un número par.
    from: f32,
    slope: f32,
    count: usize,
    pitch: f32,
    /// Techo del último piso y altura de la teja sobre el alero más lejano.
    top: f32,
    low: f32,
    sides: Vec<Side>,
    /// La planta con el vuelo.
    pub(super) plan: Vec<[f32; 2]>,
    tiles: Finish,
    chimney: Option<[f32; 2]>,
}

/// El tejado de un volumen de casa de pueblo; `None` si lleva terrado o no es de pueblo.
pub(super) fn over(poly: &[[f32; 2]], edges: &[Edge], detailed: &[Option<Detail>], look: Option<(FacadeStyle, FacadeTone)>, style: &Style, floors: u32, top: f32) -> Option<Gable> {
    let street = |i: usize| detailed[i].is_some_and(|d| d.near);
    // Los cuerpos bajos de detrás, unos con teja y otros con terrado.
    let annex = floors < 2 && !(0..edges.len()).any(street);
    if look?.0 != FacadeStyle::Pueblo || !style.tile_roof || (annex && style.pick % 5 > 2) {
        return None;
    }
    let longest = |all: bool| (0..edges.len()).filter(|i| all || street(*i)).max_by(|a, b| edges[*a].len.total_cmp(&edges[*b].len));
    let main = longest(false).or_else(|| longest(true))?;
    let (along, across) = (edges[main].dir, edges[main].out);
    let depth = |p: &[f32; 2]| p[0] * across[0] + p[1] * across[1];
    let (lo, hi) = poly.iter().map(depth).fold((f32::MAX, f32::MIN), |(lo, hi), d| (lo.min(d), hi.max(d)));
    let ridges = ((hi - lo) / DEEP_M).ceil().max(1.0);
    let slope = ((hi - lo) / ridges / 2.0).max(0.05);
    let sides: Vec<Side> = edges
        .iter()
        .enumerate()
        .map(|(i, e)| match (street(i), (e.dir[0] * along[0] + e.dir[1] * along[1]).abs() > 0.8) {
            (false, _) => Side::Flush,
            (true, true) => Side::Eave,
            (true, false) => Side::Rake,
        })
        .collect();
    let mut out = Gable {
        along,
        across,
        from: lo,
        slope,
        count: ridges as usize * 2,
        pitch: PITCH.min(MOST_M / slope),
        top,
        low: top + 0.16,
        plan: grown(poly, edges, &sides.iter().map(|s| s.over()).collect::<Vec<_>>()),
        sides,
        tiles: TILES[[0, 0, 0, 0, 2, 2, 1, 3][style.tiles as usize % 8]],
        chimney: None,
    };
    out.chimney = out.place_chimney(poly, style.pick);
    Some(out)
}

/// La planta con cada arista corrida hacia fuera lo suyo.
fn grown(poly: &[[f32; 2]], edges: &[Edge], over: &[f32]) -> Vec<[f32; 2]> {
    let n = poly.len();
    let out: Vec<[f32; 2]> = (0..n)
        .map(|i| {
            let (a, b) = ((i + n - 1) % n, i);
            let (e, f, p) = (&edges[a], &edges[b], poly[i]);
            let turn = e.dir[0] * f.dir[1] - e.dir[1] * f.dir[0];
            let x = if turn.abs() < 0.17 {
                let d = over[a].max(over[b]);
                [f.out[0] * d, f.out[1] * d]
            } else {
                [(over[a] * f.out[1] - over[b] * e.out[1]) / turn, (over[b] * e.out[0] - over[a] * f.out[0]) / turn]
            };
            let k = (1.2 / libm::sqrtf(x[0] * x[0] + x[1] * x[1]).max(1e-6)).min(1.0);
            [p[0] + x[0] * k, p[1] + x[1] * k]
        })
        .collect();
    // Una arista muy corta entre dos que vuelan se daría la vuelta.
    let turned = (0..n).any(|i| {
        let (a, b) = (out[i], out[(i + 1) % n]);
        (b[0] - a[0]) * edges[i].dir[0] + (b[1] - a[1]) * edges[i].dir[1] <= 0.0
    });
    if turned { poly.to_vec() } else { out }
}

impl Gable {
    /// De la parcela a lo largo y a lo hondo, y al revés.
    fn own(&self, p: [f32; 2]) -> [f32; 2] {
        [p[0] * self.along[0] + p[1] * self.along[1], p[0] * self.across[0] + p[1] * self.across[1] - self.from]
    }
    fn back(&self, q: [f32; 2]) -> [f32; 2] {
        let d = q[1] + self.from;
        [self.along[0] * q[0] + self.across[0] * d, self.along[1] * q[0] + self.across[1] * d]
    }

    /// Altura de la teja sobre un punto; fuera de la planta sigue bajando.
    fn height(&self, p: [f32; 2]) -> f32 {
        let u = self.own(p)[1];
        let k = (u / (2.0 * self.slope)).floor().clamp(0.0, (self.count / 2 - 1) as f32);
        self.low + self.pitch * (self.slope - (u - (2.0 * k + 1.0) * self.slope).abs())
    }

    /// Lo más alto, con la cumbrera.
    pub(super) fn crest(&self) -> f32 {
        self.low + self.pitch * self.slope + CAP.1
    }

    /// Trozos de `poly` que caen en un solo faldón, de `cell` m de lado como mucho si se pide.
    pub(super) fn pieces(&self, poly: &[[f32; 2]], cell: Option<f32>) -> Vec<Vec<[f32; 2]>> {
        let own: Vec<[f32; 2]> = poly.iter().map(|p| self.own(*p)).collect();
        let mut out = Vec::new();
        for k in 0..self.count {
            let mut c = own.clone();
            if k > 0 {
                c = clip(&c, 1, k as f32 * self.slope, false);
            }
            if k + 1 < self.count {
                c = clip(&c, 1, (k + 1) as f32 * self.slope, true);
            }
            for part in unbridged(c) {
                match cell {
                    Some(size) => out.extend(grid_cells(true, &part, size)),
                    None => out.push(part),
                }
            }
        }
        out.retain(|c| poly_area(c) > 0.02);
        out.into_iter().map(|c| c.into_iter().map(|q| self.back(q)).collect()).collect()
    }

    /// Un trozo de faldón, con la teja cuesta arriba.
    pub(super) fn tile(&self, parts: &mut Parts, piece: &[[f32; 2]], plain: bool) {
        let k = (self.own(centroid(piece))[1] / self.slope).floor().clamp(0.0, (self.count - 1) as f32) as usize;
        let s = if k.is_multiple_of(2) { 1.0 } else { -1.0 };
        let len = libm::sqrtf(1.0 + self.pitch * self.pitch);
        let up = [self.across[0] * s / len, self.pitch / len, self.across[1] * s / len];
        let n = [-self.across[0] * s * self.pitch / len, 1.0 / len, -self.across[1] * s * self.pitch / len];
        let finish = if plain { Finish { look: None, ..self.tiles } } else { self.tiles };
        for face in faces(piece) {
            let v: Vec<[f32; 3]> = face.iter().map(|p| [p[0], self.height(*p), p[1]]).collect();
            lay(parts, finish, &v, n, up);
        }
    }

    /// Dónde corta la línea a `d` de la arista las cumbreras y las limahoyas, con los dos extremos.
    fn breaks(&self, e: &Edge, d: f32, from: f32, to: f32) -> Vec<f32> {
        let (a, b) = (self.own(e.point(from, d))[1], self.own(e.point(to, d))[1]);
        let mut out = vec![from];
        let mut inside: Vec<f32> = (1..self.count)
            .map(|k| k as f32 * self.slope)
            .filter(|u| (a - u) * (b - u) < 0.0)
            .map(|u| from + (to - from) * (u - a) / (b - a))
            .collect();
        inside.sort_by(f32::total_cmp);
        out.extend(inside);
        out.push(to);
        out
    }

    /// Lo que cierra el tejado sobre un tramo de la arista `i`: el muro que falta hasta la teja y, si `trim`,
    /// el canto y el bajo del alero. `ends` dice si el tramo llega a cada esquina.
    pub(super) fn close(&self, pen: &mut Pen, i: usize, wall: Finish, span: (f32, f32), ends: (bool, bool), miter: (f32, f32), trim: bool) {
        let e = *pen.e;
        if span.1 - span.0 < 0.02 {
            return;
        }
        let y = |t: f32, d: f32| self.height(e.point(t, d));
        let (side, out, up) = (self.sides[i], [0.0, 0.0, 1.0], [0.0, 1.0, 0.0]);
        let gap = if side == Side::Flush { 0.05 } else { 0.015 };
        let (w0, w1) = (span.0 - miter.0 * WALL, span.1 + miter.1 * WALL);
        for s in self.breaks(&e, WALL, w0, w1).windows(2) {
            let (a, b) = (s[0], s[1]);
            let (ya, yb) = (y(a, WALL) - gap, y(b, WALL) - gap);
            if ya.max(yb) > self.top + 0.005 && b - a > 0.005 {
                pen.face(wall, &[[a, self.top, WALL], [b, self.top, WALL], [b, yb.max(self.top), WALL], [a, ya.max(self.top), WALL]], out, Uv::Metres);
            }
            if side == Side::Flush && trim {
                pen.face(EDGE, &[[a, y(a, 0.0), 0.0], [b, y(b, 0.0), 0.0], [b, yb, WALL], [a, ya, WALL]], up, Uv::Metres);
            }
        }
        if side == Side::Flush || !trim {
            return;
        }
        let d = side.over();
        let at = |p: [f32; 2]| (p[0] - e.a[0]) * e.dir[0] + (p[1] - e.a[1]) * e.dir[1];
        let o0 = if ends.0 { at(self.plan[i]) } else { span.0 };
        let o1 = if ends.1 { at(self.plan[(i + 1) % self.plan.len()]) } else { span.1 };
        if o1 - o0 < 0.02 {
            return;
        }
        for s in self.breaks(&e, d, o0, o1).windows(2) {
            let (a, b) = (s[0], s[1]);
            pen.face(EDGE, &[[a, y(a, d) - THICK_M, d], [b, y(b, d) - THICK_M, d], [b, y(b, d), d], [a, y(a, d), d]], out, Uv::Metres);
        }
        if side == Side::Eave {
            let under = |t: f32, d: f32| [t, y(t, d) - THICK_M, d];
            pen.face(SOFFIT, &[under(w0, WALL), under(w1, WALL), under(o1, d), under(o0, d)], [0.0, -1.0, 0.0], Uv::Metres);
        }
    }

    /// Las cumbreras, en trozos de 3 m como mucho: extremos a lo largo y a lo hondo.
    fn caps(&self) -> Vec<([f32; 2], [f32; 2])> {
        let own: Vec<[f32; 2]> = self.plan.iter().map(|p| self.own(*p)).collect();
        let mut out = Vec::new();
        for k in (1..self.count).step_by(2) {
            let u = k as f32 * self.slope;
            let mut cuts: Vec<f32> = (0..own.len())
                .filter_map(|i| {
                    let (p, q) = (own[i], own[(i + 1) % own.len()]);
                    ((p[1] > u) != (q[1] > u)).then(|| p[0] + (q[0] - p[0]) * (u - p[1]) / (q[1] - p[1]))
                })
                .collect();
            cuts.sort_by(f32::total_cmp);
            for w in cuts.chunks_exact(2) {
                let n = ((w[1] - w[0]) / 3.0).ceil().max(1.0) as usize;
                let at = |j: usize| [w[0] + (w[1] - w[0]) * j as f32 / n as f32, u];
                out.extend((0..n).map(|j| (at(j), at(j + 1))));
            }
        }
        out
    }

    /// Un trozo de cumbrera.
    fn cap(&self, parts: &mut Parts, (a, b): ([f32; 2], [f32; 2])) {
        let y = self.low + self.pitch * self.slope;
        let at = |q: [f32; 2], d: f32, y: f32| {
            let p = self.back([q[0], q[1] + d]);
            [p[0], y, p[1]]
        };
        let foot = y - CAP.0 * self.pitch - 0.01;
        let rise = y + CAP.1 - foot;
        let len = libm::sqrtf(rise * rise + CAP.0 * CAP.0);
        for s in [-1.0f32, 1.0] {
            let n = [self.across[0] * s * rise / len, CAP.0 / len, self.across[1] * s * rise / len];
            let v = [at(a, 0.0, y + CAP.1), at(b, 0.0, y + CAP.1), at(b, s * CAP.0, foot), at(a, s * CAP.0, foot)];
            lay(parts, self.tiles, &v, n, [self.along[0], 0.0, self.along[1]]);
        }
    }

    /// Una de cada dos casas la lleva: cerca de la cumbrera y con sitio alrededor.
    fn place_chimney(&self, poly: &[[f32; 2]], pick: u64) -> Option<[f32; 2]> {
        if pick % 2 == 1 || poly_area(poly) < 40.0 {
            return None;
        }
        let along = poly.iter().map(|p| self.own(*p)[0]);
        let (lo, hi) = along.fold((f32::MAX, f32::MIN), |(lo, hi), a| (lo.min(a), hi.max(a)));
        let side = if pick % 4 == 0 { 0.62 } else { 1.38 };
        let c = [lo + (hi - lo) * (0.2 + 0.6 * ((pick >> 9) % 97) as f32 / 97.0), self.slope * side];
        let free = [-0.7f32, 0.7].iter().all(|a| [-0.7f32, 0.7].iter().all(|b| point_in_poly(self.back([c[0] + a, c[1] + b]), poly)));
        free.then(|| self.back(c))
    }

    /// Cañón y tapa de la chimenea.
    fn flue(&self, parts: &mut Parts, at: [f32; 2]) {
        let top = self.crest() + 0.45;
        for (half, y0, y1, f) in [(0.27, self.height(at) - 0.3, top, CHIMNEY), (0.36, top, top + 0.08, EDGE)] {
            let o = [at[0] - (self.along[0] + self.across[0]) * half, y0, at[1] - (self.along[1] + self.across[1]) * half];
            let axis = |d: [f32; 2]| [d[0] * 2.0 * half, 0.0, d[1] * 2.0 * half];
            parts.finish(f).push_oriented_box(o, [axis(self.along), axis(self.across), [0.0, y1 - y0, 0.0]]);
        }
    }

    /// Cumbreras y chimenea, cada una con el punto de la planta en que se apoya.
    pub(super) fn extras(&self) -> Vec<([f32; 2], Parts)> {
        let mut out: Vec<([f32; 2], Parts)> = Vec::new();
        for c in self.caps() {
            let mut parts = Parts::default();
            self.cap(&mut parts, c);
            out.push((self.back([(c.0[0] + c.1[0]) / 2.0, c.0[1]]), parts));
        }
        if let Some(at) = self.chimney {
            let mut parts = Parts::default();
            self.flue(&mut parts, at);
            out.push((at, parts));
        }
        out
    }

    /// Un trozo macizo, del techo a la teja, para chocar.
    pub(super) fn solid(&self, piece: &[[f32; 2]]) -> Mesh {
        let mut m = Mesh::default();
        for face in faces(piece) {
            m.push_face(&face.iter().map(|p| [p[0], self.height(*p), p[1]]).collect::<Vec<_>>());
        }
        m.push_polygon_bottom(piece, self.top);
        m
    }
}

/// Las caras de un trozo visto desde arriba: una si es convexo; si no, sus triángulos.
fn faces(piece: &[[f32; 2]]) -> Vec<Vec<[f32; 2]>> {
    let p = ccw_xz(piece);
    let n = p.len();
    let turn = |i: usize| {
        let (a, b, c) = (p[i], p[(i + 1) % n], p[(i + 2) % n]);
        (b[0] - a[0]) * (c[1] - b[1]) - (b[1] - a[1]) * (c[0] - b[0])
    };
    if (0..n).all(|i| turn(i) > -1e-4) {
        // El abanico sale del primer vértice: que sea una esquina de verdad.
        let first = (0..n).max_by(|a, b| turn((a + n - 1) % n).total_cmp(&turn((b + n - 1) % n))).unwrap_or(0);
        return vec![(0..n).rev().map(|i| p[(first + i + 1) % n]).collect()];
    }
    triangulate(&p).into_iter().map(|t| t.into_iter().rev().map(|i| p[i]).collect()).collect()
}

/// Cara con la textura derecha según `tan`; sin textura, lisa.
fn lay(parts: &mut Parts, f: Finish, verts: &[[f32; 3]], n: [f32; 3], tan: [f32; 3]) {
    let cross = |a: [f32; 3], b: [f32; 3]| [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
    let dot = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let sub = |a: [f32; 3], b: [f32; 3]| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    let mut v = verts.to_vec();
    if dot(cross(sub(v[1], v[0]), sub(v[2], v[0])), n) < 0.0 {
        v.reverse();
    }
    let mesh = parts.finish(f);
    if f.look.is_none() {
        mesh.push_face(&v);
        return;
    }
    let up = cross(n, tan);
    let uvs: Vec<[f32; 2]> = v.iter().map(|p| [dot(*p, tan), -dot(*p, up)]).collect();
    mesh.push_textured_face(&v, n, &uvs, [tan[0], tan[1], tan[2], 1.0]);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn turned(poly: &[[f32; 2]], deg: f32) -> Vec<[f32; 2]> {
        let (s, c) = deg.to_radians().sin_cos();
        poly.iter().map(|p| [p[0] * c - p[1] * s, p[0] * s + p[1] * c]).collect()
    }

    fn house(polygon: Vec<[f32; 2]>, floors: u32, street: Vec<u32>) -> ImportedBuilding {
        ImportedBuilding {
            reference: "1234567DD7813S_part1".into(),
            floors,
            use_: "1_residential".into(),
            year: Some(1900),
            polygon,
            facade: Some(city_proto::DetailedFacade { style: FacadeStyle::Pueblo, tone: FacadeTone::Sillar, edges: street }),
        }
    }

    fn roof(b: &ImportedBuilding) -> Gable {
        let poly = ccw_xz(&b.polygon);
        let edges = edges_of(&poly);
        let look = b.facade.as_ref().map(|f| (f.style, f.tone));
        over(&poly, &edges, &detailed_edges(b, &edges), look, &style_of(b, 1), b.floors, 7.4).expect("sin tejado")
    }

    fn plans() -> Vec<Vec<[f32; 2]>> {
        let rect = vec![[0.0, 0.0], [8.0, 0.0], [8.0, 11.0], [0.0, 11.0]];
        let el = vec![[0.0, 0.0], [12.0, 0.0], [12.0, 6.0], [5.0, 6.0], [5.0, 14.0], [0.0, 14.0]];
        let wedge = vec![[0.0, 0.0], [9.0, 0.0], [7.0, 12.0], [1.0, 9.0]];
        let deep = vec![[0.0, 0.0], [7.0, 0.0], [7.0, 40.0], [0.0, 40.0]];
        [rect, el, wedge, deep].iter().flat_map(|p| [0.0, 33.0, 90.0, 201.0].map(|a| turned(p, a))).collect()
    }

    /// Toda la planta con su vuelo queda cubierta, sin huecos ni teja del revés, y nada baja del techo.
    #[test]
    fn every_plan_is_covered_once() {
        for plan in plans() {
            let g = roof(&house(plan.clone(), 2, vec![0]));
            for cell in [None, Some(3.0)] {
                let area: f32 = g.pieces(&g.plan, cell).iter().map(|c| poly_area(c)).sum();
                assert!((area - poly_area(&g.plan)).abs() < 0.03 * area, "{plan:?}: {area} de {}", poly_area(&g.plan));
            }
            let mut parts = Parts::default();
            for c in g.pieces(&g.plan, None) {
                g.tile(&mut parts, &c, false);
            }
            for (m, ..) in &parts.0 {
                assert_eq!(m.uvs.len(), m.positions.len());
                for t in m.indices.chunks_exact(3) {
                    let p: Vec<[f32; 3]> = t.iter().map(|i| m.positions[*i as usize]).collect();
                    let up = (p[1][2] - p[0][2]) * (p[2][0] - p[0][0]) - (p[1][0] - p[0][0]) * (p[2][2] - p[0][2]);
                    assert!(up > -1e-4 && m.normals[t[0] as usize][1] > 0.9, "teja del revés");
                }
                assert!(m.positions.iter().all(|p| p[1] > 7.4 - 0.02 && p[1] < g.crest()), "{plan:?}");
            }
        }
    }

    /// La parcela lleva la misma teja que la cáscara.
    #[test]
    fn the_loaded_house_keeps_its_roof() {
        let area = |meshes: &mut dyn Iterator<Item = &Mesh>| -> f32 {
            let mut sum = 0.0;
            for m in meshes.filter(|m| m.look.is_some_and(|l| l.name.starts_with("palma_teja"))) {
                for t in m.indices.chunks_exact(3) {
                    let p: Vec<[f32; 3]> = t.iter().map(|i| m.positions[*i as usize]).collect();
                    sum += ((p[1][0] - p[0][0]) * (p[2][2] - p[0][2]) - (p[1][2] - p[0][2]) * (p[2][0] - p[0][0])).abs() / 2.0;
                }
            }
            sum
        };
        for plan in plans() {
            let b = [house(plan, 2, vec![0])];
            let near = area(&mut shell(1, &b, ShellDetail::Near, |_, _| false).iter().map(|(m, _)| m));
            let out = generate(1, city_proto::territory::HOUSE_GENERATOR, &b);
            for scene in 0..2 {
                let loaded = area(&mut out.scenes[scene].iter().flat_map(|n| n.colored.iter().map(|c| &c.0)));
                assert!((near - loaded).abs() < 0.03 * near && near > 40.0, "escena {scene}: {near} y {loaded}");
            }
        }
    }
}
