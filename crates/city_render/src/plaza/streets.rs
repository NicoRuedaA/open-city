//! Calles de la plaza: calzada, bordillos, aceras, mediana y marcas viales.
//!
//! Los carriles salen del mismo grafo que usan los coches
//! (`LaneGraph::plaza`): líneas de detención, flechas y paradas se pintan
//! donde el tráfico para y gira de verdad. La ortofoto del PNOA solo guía qué
//! hay (mediana con setos, pasos anchos, líneas blancas); ver
//! docs/PLAZA_FASE1.md.

use super::*;
use city_sim::traffic::{LaneGraph, LaneKind, PLAZA_AVENUE_LANES_M, PLAZA_CROSSINGS_X, PLAZA_CROSSING_HALF_M};

type P = (f32, f32);

/// Media calzada de les Avingudes (m).
pub(super) const AVENUE_HALF: f32 = 8.5;
/// Media mediana, con bordillo.
const MEDIAN_HALF: f32 = 1.15;
/// Pasos de peatones de la avenida (x del centro).
pub(super) const CROSSINGS: [f32; 3] = PLAZA_CROSSINGS_X;
const CROSSING_HALF: f32 = PLAZA_CROSSING_HALF_M;
/// Calle junto al parque: eje x y media calzada.
pub(super) const PARK_X: f32 = 429.5;
pub(super) const STREET_HALF: f32 = 4.0;
/// Calle E-W hacia el este: eje z y final.
pub(super) const EAST_Z: f32 = 121.0;
pub(super) const EAST_END: f32 = 480.0;
/// Bordes de las calles norte (z) y oeste (x).
pub(super) const NORTH_EDGE: f32 = 12.0;
pub(super) const WEST_EDGE: f32 = 270.0;
/// Pasos de las otras calles: x0, z0, x1, z1.
const STREET_CROSSINGS: [[f32; 4]; 4] = [
    [PARK_X - STREET_HALF, 170.4, PARK_X + STREET_HALF, 174.0],
    [PARK_X - STREET_HALF, 128.4, PARK_X + STREET_HALF, 131.6],
    [256.0, 151.3, WEST_EDGE, 154.9],
    [256.0, 179.2, WEST_EDGE, 182.8],
];
/// Mediana: tramos (x) entre pasos y cruces.
const ISLANDS: [(f32, f32); 5] = [(286.0, 348.4), (355.6, 402.4), (409.6, 417.4), (441.5, 458.4), (465.6, 489.0)];

// Cotas. El suelo físico es y = 0: la acera queda justo ahí y la calzada, un
// bordillo más abajo.
pub(super) const SIDEWALK_Y: f32 = -0.004;
const ROAD_Y: f32 = -0.06;
const PATCH_Y: f32 = -0.057;
const PAINT_Y: f32 = -0.052;
const KERB_Y: f32 = 0.035;
const RAMP_Y: f32 = -0.03;
const ISLAND_KERB_Y: f32 = 0.12;

/// z del eje de les Avingudes en `x`.
pub(super) fn axis(x: f32) -> f32 {
    if x < 430.0 { 166.0 + (x - 256.0) * (20.0 / 174.0) } else { 186.0 + (x - 430.0) * (10.0 / 82.0) }
}

/// Dirección de la avenida hacia el este.
fn heading(x: f32) -> Vec2 {
    if x < 430.0 { Vec2::new(174.0, 20.0).normalize() } else { Vec2::new(82.0, 10.0).normalize() }
}

/// Punto a `off` metros del eje (positivo = sur).
pub(super) fn avenue(x: f32, off: f32) -> P {
    let d = heading(x);
    (x - d.y * off, axis(x) + d.x * off)
}

/// z de la línea paralela al eje a `off` metros.
fn avenue_edge(x: f32, off: f32) -> f32 {
    axis(x) + off / heading(x).x
}

/// Parte un polígono simple en triángulos (índices), con la cara hacia arriba.
fn triangulate(pts: &[P]) -> Vec<[usize; 3]> {
    let n = pts.len();
    let cross = |a: P, b: P, c: P| (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0);
    let area: f32 = (0..n).map(|i| pts[i].0 * pts[(i + 1) % n].1 - pts[(i + 1) % n].0 * pts[i].1).sum();
    let mut left: Vec<usize> = (0..n).collect();
    if area < 0.0 {
        left.reverse();
    }
    let mut out = Vec::new();
    while left.len() > 2 {
        let m = left.len();
        let ear = (0..m).find(|&i| {
            let (a, b, c) = (pts[left[(i + m - 1) % m]], pts[left[i]], pts[left[(i + 1) % m]]);
            cross(a, b, c) > 1e-5
                && left.iter().all(|&k| {
                    let p = pts[k];
                    p == a || p == b || p == c || cross(a, b, p) < 0.0 || cross(b, c, p) < 0.0 || cross(c, a, p) < 0.0
                })
        });
        // Sin oreja solo quedan puntos en línea: se quita uno.
        let i = ear.unwrap_or(0);
        if ear.is_some() {
            out.push([left[(i + m - 1) % m], left[(i + 1) % m], left[i]]);
        }
        left.remove(i);
    }
    out
}

/// Superficies horizontales que comparten material, en una sola malla.
#[derive(Default)]
struct Flat {
    pos: Vec<[f32; 3]>,
    nor: Vec<[f32; 3]>,
    uv: Vec<[f32; 2]>,
    idx: Vec<u32>,
}

impl Flat {
    /// Polígono con la textura en metros de mundo (`tile` m por vuelta).
    fn poly(&mut self, pts: &[P], y: f32, tile: f32) {
        let base = self.pos.len() as u32;
        for &(x, z) in pts {
            self.pos.push([x, y, z]);
            self.nor.push([0.0, 1.0, 0.0]);
            self.uv.push([x / tile, z / tile]);
        }
        for t in triangulate(pts) {
            self.idx.extend(t.map(|i| base + i as u32));
        }
    }

    /// Rectángulo centrado en `c`, `len` a lo largo de `dir`, girado con ella.
    fn bar(&mut self, c: P, dir: Vec2, len: f32, width: f32, y: f32, tile: f32) {
        let (f, r) = (dir * len / 2.0, dir.perp() * width / 2.0);
        let c = Vec2::new(c.0, c.1);
        self.poly(&[c - f - r, c + f - r, c + f + r, c - f + r].map(|p| (p.x, p.y)), y, tile);
    }

    /// Rótulo en el suelo: la parte alta queda hacia `dir`.
    fn decal(&mut self, c: P, dir: Vec2, len: f32, width: f32, y: f32) {
        self.decal_part(c, dir, len, width, y, (Vec2::ZERO, 1.0));
    }

    /// Igual, con solo una parte de la textura: esquina y lado.
    fn decal_part(&mut self, c: P, dir: Vec2, len: f32, width: f32, y: f32, (corner, side): (Vec2, f32)) {
        let base = self.pos.len() as u32;
        let (f, r) = (dir * len / 2.0, dir.perp() * width / 2.0);
        for (s, t, uv) in [(-1.0, -1.0, [0.0, 1.0]), (-1.0, 1.0, [1.0, 1.0]), (1.0, 1.0, [1.0, 0.0]), (1.0, -1.0, [0.0, 0.0])] {
            let p = Vec2::new(c.0, c.1) + f * s + r * t;
            self.pos.push([p.x, y, p.y]);
            self.nor.push([0.0, 1.0, 0.0]);
            self.uv.push((corner + Vec2::from_array(uv) * side).to_array());
        }
        self.idx.extend([0, 1, 2, 0, 2, 3].map(|i| base + i));
    }

    fn spawn(self, b: &mut Builder, material: &Handle<StandardMaterial>) {
        if !self.pos.is_empty() {
            b.piece(self.mesh(), material, Transform::default());
        }
    }

    fn mesh(self) -> Mesh {
        let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, self.pos);
        mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, self.nor);
        mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, self.uv);
        mesh.insert_indices(Indices::U32(self.idx));
        mesh.with_generated_tangents().expect("malla con normales y UV")
    }
}

/// Contorno con las esquinas redondeadas: punto y metros que se comen del lado
/// de llegada y del de salida.
fn rounded(corners: &[(P, f32, f32)]) -> Vec<P> {
    let n = corners.len();
    let v = |i: usize| Vec2::new(corners[i % n].0.0, corners[i % n].0.1);
    let mut out = Vec::new();
    for i in 0..n {
        let (p, (from, to)) = (v(i), (corners[i].1, corners[i].2));
        if from <= 0.0 {
            out.push((p.x, p.y));
            continue;
        }
        let (a, c) = (p + (v(i + n - 1) - p).normalize() * from, p + (v(i + 1) - p).normalize() * to);
        for k in 0..=6 {
            let t = k as f32 / 6.0;
            let q = a * (1.0 - t).powi(2) + p * (2.0 * t * (1.0 - t)) + c * t * t;
            out.push((q.x, q.y));
        }
    }
    out
}

/// Contornos de las manzanas.
fn blocks() -> Vec<Vec<P>> {
    let (w, e) = (PARK_X - STREET_HALF, PARK_X + STREET_HALF);
    let (n, s) = (EAST_Z - STREET_HALF, EAST_Z + STREET_HALF);
    let north = |x: f32| (x, avenue_edge(x, -AVENUE_HALF));
    let south = |x: f32| (x, avenue_edge(x, AVENUE_HALF));
    let (even, sharp) = (|p: P, r: f32| (p, r, r), |p: P| (p, 0.0, 0.0));
    // En la avenida las esquinas se abren hacia ella: por ahí giran los coches,
    // y al otro lado empieza enseguida el paso de peatones.
    vec![
        // Parque, estaciones y pabellones: una sola zona peatonal.
        rounded(&[even((WEST_EDGE, NORTH_EDGE), 3.0), even((w, NORTH_EDGE), 3.0), (north(w), 2.8, 8.0), (north(WEST_EDGE), 7.0, 4.0)]),
        // Este, con la calle E-W metida hasta su final.
        rounded(&[
            even((e, NORTH_EDGE), 3.0),
            sharp((512.0, NORTH_EDGE)),
            sharp(north(512.0)),
            (north(e), 8.0, 2.8),
            even((e, s), 3.0),
            even((EAST_END, s), 1.5),
            even((EAST_END, n), 1.5),
            even((e, n), 3.0),
        ]),
        // Sur: monumento y frentes.
        rounded(&[
            (south(WEST_EDGE), 2.8, 8.0),
            sharp(south(430.0)),
            sharp(south(512.0)),
            sharp((512.0, 256.0)),
            sharp((WEST_EDGE, 256.0)),
        ]),
    ]
}

/// Contorno de un tramo de mediana, con las puntas en semicírculo.
fn island((x0, x1): (f32, f32), half: f32) -> Vec<P> {
    let mut out = Vec::new();
    for (x, sign) in [(x1, 1.0f32), (x0, -1.0)] {
        let d = heading(x) * sign;
        let c = Vec2::from(avenue(x, 0.0)) - d * MEDIAN_HALF;
        for k in 0..=8 {
            let a = (k as f32 / 8.0 - 0.5) * std::f32::consts::PI;
            let p = c + d * half * a.cos() + d.perp() * half * a.sin();
            out.push((p.x, p.y));
        }
    }
    out
}

/// ¿El borde de la calzada va rebajado aquí? 0 = bordillo entero, 1 = vado.
fn ramp((x, z): P) -> f32 {
    let mut gap = f32::MAX;
    let off = (z - axis(x)) * heading(x).x;
    if (off.abs() - AVENUE_HALF).abs() < 1.0 {
        for cx in CROSSINGS {
            gap = gap.min((x + heading(x).y * off - cx).abs() - CROSSING_HALF);
        }
    }
    for [x0, z0, x1, z1] in STREET_CROSSINGS {
        if (x - x0).abs().min((x - x1).abs()) < 0.3 {
            gap = gap.min((z0 - z).max(z - z1));
        }
    }
    1.0 - (gap / 0.7).clamp(0.0, 1.0)
}

/// Bordillo de 20 cm por dentro del contorno, en piezas de 1 m.
fn kerb(flat: &mut Flat, outline: &[P], top: impl Fn(P) -> f32) {
    const WIDTH: f32 = 0.2;
    let n = outline.len();
    let area: f32 = (0..n).map(|i| outline[i].0 * outline[(i + 1) % n].1 - outline[(i + 1) % n].0 * outline[i].1).sum();
    let turn = area.signum();
    let v = |i: usize| Vec2::from(outline[i % n]);
    // Normal hacia dentro en cada vértice (media de los dos lados).
    let inward = |i: usize| {
        let side = |a: usize| (v(a + 1) - v(a)).normalize().perp() * turn;
        let (p, q) = (side(i + n - 1), side(i));
        (p + q) / (1.0 + p.dot(q))
    };
    let mut run = 0.0;
    for i in 0..n {
        let (a, c) = (v(i), v(i + 1));
        let edge = |p: Vec2| p.x > 511.9 || p.y > 255.9;
        let len = (c - a).length();
        if len < 1e-3 || (edge(a) && edge(c)) {
            continue;
        }
        let (na, nc) = (inward(i), inward((i + 1) % n));
        let out = -(c - a).normalize().perp() * turn;
        let steps = (len / 0.5).ceil() as usize;
        for k in 0..steps {
            let at = |t: f32| {
                let (p, m) = (a.lerp(c, t), na.lerp(nc, t));
                (p, p + m * WIDTH, top((p.x, p.y)), run + len * t)
            };
            let (p, q) = (at(k as f32 / steps as f32), at((k + 1) as f32 / steps as f32));
            // La textura trae una junta cada 1/8: aquí, una por metro.
            let u = |s: f32| s / 8.0;
            let mut face = |c: [(Vec2, f32, f32, f32); 4], normal: Vec3| {
                let base = flat.pos.len() as u32;
                for (p, y, u, v) in c {
                    flat.pos.push([p.x, y, p.y]);
                    flat.nor.push(normal.to_array());
                    flat.uv.push([u, v]);
                }
                let [a, b, c] = [0, 1, 2].map(|i| Vec3::from(flat.pos[base as usize + i]));
                let order = if (b - a).cross(c - a).dot(normal) > 0.0 { [0, 1, 2, 0, 2, 3] } else { [0, 2, 1, 0, 3, 2] };
                flat.idx.extend(order.map(|i| base + i));
            };
            let (up, side) = (Vec3::Y, Vec3::new(out.x, 0.0, out.y));
            face([(p.0, p.2, u(p.3), 0.02), (q.0, q.2, u(q.3), 0.02), (q.1, q.2, u(q.3), 0.07), (p.1, p.2, u(p.3), 0.07)], up);
            face([(p.0, ROAD_Y - 0.02, u(p.3), 0.105), (q.0, ROAD_Y - 0.02, u(q.3), 0.105), (q.0, q.2, u(q.3), 0.08), (p.0, p.2, u(p.3), 0.08)], side);
            face([(p.1, SIDEWALK_Y - 0.02, u(p.3), 0.105), (q.1, SIDEWALK_Y - 0.02, u(q.3), 0.105), (q.1, q.2, u(q.3), 0.08), (p.1, p.2, u(p.3), 0.08)], -side);
        }
        run += len;
    }
}

/// ¿Pasa por aquí un paso o el cruce con la calle del parque?
fn interrupted(x: f32, margin: f32) -> bool {
    CROSSINGS.iter().any(|c| (x - c).abs() < CROSSING_HALF + margin) || (420.0..439.0).contains(&x)
}

pub(super) fn streets(b: &mut Builder) {
    let graph = LaneGraph::plaza();
    let mut road = Flat::default();
    road.poly(&[(256.0, 0.0), (512.0, 0.0), (512.0, 256.0), (256.0, 256.0)], ROAD_Y, 8.0);
    road.spawn(b, &b.pal.asfalto.clone());

    let (mut walk, mut stone) = (Flat::default(), Flat::default());
    for outline in blocks() {
        walk.poly(&outline, SIDEWALK_Y, 3.2);
        kerb(&mut stone, &outline, |p| KERB_Y + (RAMP_Y - KERB_Y) * ramp(p));
    }
    walk.spawn(b, &b.pal.baldosa.clone());
    for span in ISLANDS {
        kerb(&mut stone, &island(span, MEDIAN_HALF), |_| ISLAND_KERB_Y);
        let (half, y) = (MEDIAN_HALF - 0.18, ISLAND_KERB_Y - 0.03);
        let mut grass = Flat::default();
        grass.poly(&island(span, half), y, 4.0);
        park::strip(b, grass.mesh(), avenue, (span.0 + 0.4, span.1 - 0.4), half - 0.02, y);
        median_planting(b, span);
    }
    stone.spawn(b, &b.pal.bordillo.clone());

    patches(b);
    markings(b, &graph);
    tactile(b);
}

/// Setos bajos y bolas en la mediana, con huecos para cruzarla a pie.
fn median_planting(b: &mut Builder, (x0, x1): (f32, f32)) {
    let d = heading(x0);
    let mid = (x0 + x1) / 2.0;
    let len = (x1 - x0) / d.x;
    let c = avenue(mid, 0.0);
    let rot = Quat::from_rotation_y((-d.y).atan2(d.x));
    b.collider_rot(Vec3::new(c.0, ISLAND_KERB_Y / 2.0, c.1), Vec3::new(len, ISLAND_KERB_Y, MEDIAN_HALF * 2.0), rot);
    // Módulo de 9 m: seto de 5 m, bola y paso libre.
    let n = ((x1 - x0 - 3.0) / 9.0).floor() as usize;
    let start = mid - n as f32 * 4.5;
    for i in 0..n {
        let x = start + i as f32 * 9.0 + 3.0;
        let (from, to) = (avenue(x - 2.5, 0.0), avenue(x + 2.5, 0.0));
        hedge_line(b, from, to, 1.25, 0.85, if i % 3 == 1 { Species::Silver } else { Species::Green });
        let (bx, bz) = avenue(x + 4.0, 0.0);
        topiary(b, bx, bz, 0.55 + (i % 3) as f32 * 0.07, Species::Dark);
    }
}

/// Parches de asfalto y tapas de registro: rompen la calzada uniforme.
fn patches(b: &mut Builder) {
    let (mut dark, mut light, mut covers) = (Flat::default(), Flat::default(), Flat::default());
    let hash = |i: usize, k: f32| ((i as f32 * 12.9898 + k * 78.233).sin() * 43758.547).fract().abs();
    for i in 0..26 {
        let x = 264.0 + i as f32 * 9.3 + hash(i, 1.0) * 5.0;
        let side = if i % 2 == 0 { 1.0 } else { -1.0 };
        let off = side * (2.4 + hash(i, 2.0) * 4.2);
        let (len, width) = (2.0 + hash(i, 3.0) * 7.0, 0.9 + hash(i, 4.0) * 1.3);
        let flat = if i % 3 == 0 { &mut light } else { &mut dark };
        flat.bar(avenue(x, off), heading(x), len, width, PATCH_Y + (i % 4) as f32 * 0.0005, 8.0);
        if i % 2 == 1 {
            covers.decal(avenue(x + 6.0, side * (4.0 + hash(i, 5.0))), heading(x), 0.66, 0.66, PATCH_Y + 0.003);
        }
    }
    for i in 0..9 {
        let z = 20.0 + i as f32 * 17.0 + hash(i, 6.0) * 6.0;
        let x = PARK_X + (hash(i, 7.0) - 0.5) * 4.0;
        dark.bar((x, z), Vec2::Y, 2.0 + hash(i, 8.0) * 6.0, 1.1, PATCH_Y, 8.0);
        covers.decal((PARK_X + if i % 2 == 0 { 1.9 } else { -1.9 }, z + 8.0), Vec2::Y, 0.66, 0.66, PATCH_Y + 0.003);
        light.bar((263.0 + hash(i, 9.0) * 4.0, z * 1.4), Vec2::Y, 3.0, 1.4, PATCH_Y, 8.0);
        dark.bar((285.0 + i as f32 * 23.0, 4.0 + hash(i, 3.0) * 5.0), Vec2::X, 5.0, 1.2, PATCH_Y, 8.0);
    }
    dark.spawn(b, &b.pal.asfalto_parche[0].clone());
    light.spawn(b, &b.pal.asfalto_parche[1].clone());
    covers.spawn(b, &b.pal.tapa.clone());
}

/// Mancha de `suciedad_albedo` (hoja de 4×4): fila y cuántas variantes.
#[derive(Clone, Copy)]
enum Stain {
    Oil,
    Crack,
    Gum,
    Damp,
    Leaves,
    Skid,
}

impl Stain {
    fn part(self, k: usize) -> (Vec2, f32) {
        let (row, first, n) = match self {
            Self::Oil => (0, 0, 4),
            Self::Crack => (1, 0, 4),
            Self::Gum => (2, 0, 2),
            Self::Damp => (2, 2, 2),
            Self::Leaves => (3, 0, 3),
            Self::Skid => (3, 3, 1),
        };
        (Vec2::new((first + k % n) as f32, row as f32) / 4.0, 0.25)
    }
}

/// Por encima de la pintura vial y de las losas.
const ROAD_GRIME_Y: f32 = PAINT_Y + 0.003;
const WALK_GRIME_Y: f32 = 0.006;

/// ¿Está el punto dentro del polígono?
fn inside(poly: &[P], (x, z): P) -> bool {
    let crosses = |(a, b): (&P, &P)| (a.1 > z) != (b.1 > z) && x < a.0 + (z - a.1) / (b.1 - a.1) * (b.0 - a.0);
    poly.iter().zip(poly.iter().cycle().skip(1)).filter(|e| crosses(*e)).count() % 2 == 1
}

/// Sitios al azar de la acera y la explanada donde cabe una mancha de radio
/// `r`: ni en la calzada ni en el estanque.
fn grime_spots(n: usize, seed: f32, r: f32) -> Vec<P> {
    let hash = |i: usize, k: f32| ((i as f32 * 12.9898 + (k + seed) * 78.233).sin() * 43758.547).fract().abs();
    let blocks = blocks();
    let free = |p: Vec2| {
        let pool = (p - POOL_CENTER).abs();
        roadway_at(p.x, p.y).is_none() && blocks.iter().any(|b| inside(b, (p.x, p.y))) && (pool.x > POOL_HALF.x + 1.0 || pool.y > POOL_HALF.y + 1.0)
    };
    (0..n * 8)
        .map(|i| Vec2::new(272.0 + hash(i, 1.0) * 220.0, 14.0 + hash(i, 2.0) * 234.0))
        .filter(|c| [Vec2::ZERO, Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y].iter().all(|d| free(*c + *d * r * 1.42)))
        .take(n)
        .map(|c| (c.x, c.y))
        .collect()
}

/// Uso y abandono: aceite, frenazos, grietas, chicles, cercos de agua y hojas
/// secas. Todo en una malla, a ras de suelo.
pub(super) fn grime(b: &mut Builder) {
    let mut dirt = Flat::default();
    let hash = |i: usize, k: f32| ((i as f32 * 12.9898 + k * 78.233).sin() * 43758.547).fract().abs();
    let turn = |i: usize, k: f32| Vec2::from_angle(hash(i, k) * std::f32::consts::TAU);
    // Calzada: el aceite cae donde los coches esperan y a lo largo del carril.
    for i in 0..46 {
        let x = 262.0 + i as f32 * 5.2 + hash(i, 21.0) * 4.0;
        let lane = PLAZA_AVENUE_LANES_M[i % PLAZA_AVENUE_LANES_M.len()].abs() * if hash(i, 22.0) < 0.5 { 1.0 } else { -1.0 };
        let size = 0.8 + hash(i, 23.0) * 1.5;
        dirt.decal_part(avenue(x, lane + hash(i, 24.0) - 0.5), turn(i, 25.0), size, size, ROAD_GRIME_Y, Stain::Oil.part(i));
        if i % 2 == 0 {
            let size = 2.2 + hash(i, 26.0) * 2.4;
            dirt.decal_part(avenue(x + 2.0, (hash(i, 27.0) - 0.5) * 11.0), turn(i, 28.0), size, size, ROAD_GRIME_Y - 0.001, Stain::Crack.part(i / 2));
        }
    }
    for i in 0..16 {
        let (z, size) = (18.0 + i as f32 * 9.0, 0.9 + hash(i, 31.0) * 1.2);
        dirt.decal_part((PARK_X + if i % 2 == 0 { 2.0 } else { -2.0 }, z), turn(i, 32.0), size, size, ROAD_GRIME_Y, Stain::Oil.part(i));
        dirt.decal_part((PARK_X + (hash(i, 33.0) - 0.5) * 3.0, z + 4.0), turn(i, 34.0), 3.0, 3.0, ROAD_GRIME_Y - 0.001, Stain::Crack.part(i));
    }
    // Frenazos antes de los pasos de peatones: dos ruedas.
    for (i, cx) in CROSSINGS.into_iter().enumerate() {
        for side in [-1.0f32, 1.0] {
            let x = cx - side * (CROSSING_HALF + 6.0 + hash(i, 35.0) * 4.0);
            let off = side * (3.0 + hash(i, 36.0) * 2.5);
            for wheel in [-0.76f32, 0.76] {
                dirt.decal_part(avenue(x, off + wheel), heading(x) * side, 5.5, 0.72, ROAD_GRIME_Y + 0.001, Stain::Skid.part(0));
            }
        }
    }
    // Aceras y explanada.
    for (stain, n, lo, hi, seed) in [(Stain::Damp, 420, 1.6, 4.5, 40.0), (Stain::Gum, 700, 1.8, 3.0, 50.0), (Stain::Crack, 170, 1.4, 2.8, 60.0), (Stain::Leaves, 130, 1.4, 2.4, 70.0)] {
        for (i, at) in grime_spots(n, seed, hi / 2.0).into_iter().enumerate() {
            let size = lo + (hi - lo) * hash(i, seed);
            dirt.decal_part(at, turn(i, seed + 1.0), size, size, WALK_GRIME_Y + stain as u8 as f32 * 0.0006, stain.part(i));
        }
    }
    // Hojas al pie de los árboles.
    for (i, (x, z)) in b.trees.clone().into_iter().enumerate() {
        for k in 0..3 {
            let d = turn(i * 3 + k, 81.0) * (1.4 + hash(i * 3 + k, 82.0) * 1.8);
            let size = 1.6 + hash(i * 3 + k, 83.0) * 0.9;
            if roadway_at(x + d.x, z + d.y).is_none() {
                dirt.decal_part((x + d.x, z + d.y), turn(i + k, 84.0), size, size, WALK_GRIME_Y + 0.004, Stain::Leaves.part(i + k));
            }
        }
    }
    let material = b.materials.add(StandardMaterial {
        base_color_texture: Some(own_texture(b.assets, "suciedad_albedo", true)),
        metallic_roughness_texture: Some(own_texture(b.assets, "suciedad_arm", false)),
        perceptual_roughness: 1.0,
        alpha_mode: AlphaMode::Blend,
        ..default()
    });
    dirt.spawn(b, &material);
}

/// Pavimento de botones en los vados.
fn tactile(b: &mut Builder) {
    let mut flat = Flat::default();
    let y = SIDEWALK_Y + 0.006;
    for cx in CROSSINGS {
        for side in [-1.0f32, 1.0] {
            flat.bar(avenue(cx, side * (AVENUE_HALF + 0.65)), heading(cx), CROSSING_HALF * 2.0, 0.8, y, 0.4);
        }
    }
    for [x0, z0, x1, z1] in STREET_CROSSINGS {
        for (x, side) in [(x0, -1.0f32), (x1, 1.0)] {
            if x > 257.0 {
                flat.bar((x + side * 0.65, (z0 + z1) / 2.0), Vec2::Y, z1 - z0, 0.8, y, 0.4);
            }
        }
    }
    flat.spawn(b, &b.pal.tactil.clone());
}

/// Trazos discontinuos entre `a` y `c`: 2 m pintados cada 5,5 m.
fn dashes(flat: &mut Flat, a: Vec2, c: Vec2) {
    let (d, len) = ((c - a).normalize(), (c - a).length());
    for i in 0..(len / 5.5) as usize {
        let p = a + d * (1.0 + i as f32 * 5.5);
        flat.bar((p.x, p.y), d, 2.0, 0.12, PAINT_Y, 3.0);
    }
}

fn markings(b: &mut Builder, graph: &LaneGraph) {
    let mut white = Flat::default();
    let mut yellow = Flat::default();
    let mut bus = Flat::default();
    let [inner, outer] = PLAZA_AVENUE_LANES_M;
    let split = (inner + outer) / 2.0;
    let kerb_line = AVENUE_HALF - 0.3;

    // Avenida: separación de carriles, bordes de mediana y de calzada.
    let mut x = 272.5;
    while x < 511.0 {
        for side in [-1.0f32, 1.0] {
            let d = heading(x);
            // Antes de un paso o del semáforo no se cambia de carril: continua.
            let ahead = x + side * 9.0;
            if !interrupted(x, 1.8) {
                if interrupted(ahead, 4.0) {
                    white.bar(avenue(x, side * split), d, 1.02, 0.12, PAINT_Y, 3.0);
                } else if (x as i32) % 6 < 2 {
                    white.bar(avenue(x, side * split), d, 1.02, 0.12, PAINT_Y, 3.0);
                }
                white.bar(avenue(x, side * (MEDIAN_HALF + 0.3)), d, 1.02, 0.1, PAINT_Y, 3.0);
            }
            if !interrupted(x, 0.8) && x < 500.0 {
                white.bar(avenue(x, side * kerb_line), d, 1.02, 0.1, PAINT_Y, 3.0);
            }
        }
        x += 1.0;
    }
    // Morros de la mediana: rayado blanco donde no hay isleta.
    for (x0, x1, base) in [(276.0f32, 285.2f32, 1.0f32), (489.8, 497.0, -1.0)] {
        let n = ((x1 - x0) / 1.4) as usize;
        for i in 0..n {
            let x = x0 + 0.7 + i as f32 * 1.4;
            let wide = if base > 0.0 { (x - x0) / (x1 - x0) } else { (x1 - x) / (x1 - x0) };
            white.bar(avenue(x, 0.0), (heading(x) + heading(x).perp() * 1.4).normalize(), 0.4 + 2.4 * wide, 0.35, PAINT_Y, 3.0);
        }
    }

    // Pasos de peatones: bandas de medio metro en el sentido de la marcha.
    let stripes = |half: f32| (0..(half * 2.0) as i32).map(move |i| -half + 0.5 + i as f32).filter(move |o| o.abs() < half);
    for cx in CROSSINGS {
        for off in stripes(AVENUE_HALF - 0.3) {
            white.bar(avenue(cx, off), heading(cx), CROSSING_HALF * 2.0, 0.5, PAINT_Y, 3.0);
        }
        // Línea de detención de cada sentido.
        for side in [-1.0f32, 1.0] {
            let x = cx - side * (CROSSING_HALF + 1.2);
            white.bar(avenue(x, side * (MEDIAN_HALF + 0.3 + kerb_line) / 2.0), heading(x).perp(), kerb_line - MEDIAN_HALF - 0.3, 0.4, PAINT_Y, 3.0);
        }
    }
    for [x0, z0, x1, z1] in STREET_CROSSINGS {
        for off in stripes((x1 - x0) / 2.0 - 0.2) {
            white.bar(((x0 + x1) / 2.0 + off, (z0 + z1) / 2.0), Vec2::Y, z1 - z0, 0.5, PAINT_Y, 3.0);
        }
    }

    // Ejes de las calles de un carril por sentido.
    let (top, end) = (NORTH_EDGE + 1.5, EAST_Z - 12.0);
    for (a, c) in [
        ((PARK_X, top), (PARK_X, end)),
        ((PARK_X, 133.5), (PARK_X, 168.5)),
        ((PARK_X + 7.5, EAST_Z), (EAST_END - 6.0, EAST_Z)),
        ((272.0, 6.0), (422.0, 6.0)),
        ((437.0, 6.0), (494.0, 6.0)),
        ((266.0, 14.0), (266.0, 149.0)),
        ((266.0, 185.0), (266.0, 238.0)),
    ] {
        dashes(&mut white, Vec2::from(a), Vec2::from(c));
    }

    // Lo que depende del tráfico: detención, flechas y paradas.
    for lane in graph.lanes.iter().filter(|l| l.kind == LaneKind::Road) {
        let avenue_lane = lane.speed_limit > 10.0;
        let (p, d) = lane.pose_at(lane.length);
        let (p, d) = (Vec2::from(p), Vec2::from(d));
        if lane.signal.is_some() {
            let width = if avenue_lane { outer - inner } else { 3.4 };
            let c = p + d * 0.5;
            white.bar((c.x, c.y), d.perp(), width, 0.4, PAINT_Y, 3.0);
        }
        if avenue_lane && lane.signal.is_some() {
            let turns: Vec<f32> = lane
                .next_lanes
                .iter()
                .map(|id| graph.lane(*id))
                .filter(|l| matches!(l.kind, LaneKind::Connector { .. }))
                .map(|l| d.perp_dot(Vec2::from(l.pose_at(l.length).1)))
                .collect();
            arrow(&mut white, p - d * 5.5, d, &turns);
        }
    }
    for stop in &graph.bus_stops {
        let lane = graph.lane(stop.lane);
        let (_, d) = lane.pose_at(stop.s);
        let d = Vec2::from(d);
        // Rótulo delante de la parada y zigzag amarillo junto al bordillo.
        let at = |back: f32| lane.pose_at((stop.s - back).max(0.5)).0;
        if let Some(c) = [17.0, 21.0, 25.0, 4.0].into_iter().map(at).find(|c| !interrupted(c[0], 4.5)) {
            bus.decal((c[0], c[1]), d, 4.2, 2.1, PAINT_Y);
        }
        for i in 0..7 {
            let c = Vec2::from(at(14.0 - i as f32 * 2.0));
            if interrupted(c.x, 1.6) {
                continue;
            }
            let c = c + d.perp() * 1.05;
            let slant = if i % 2 == 0 { 0.42 } else { -0.42 };
            yellow.bar((c.x, c.y), (d + d.perp() * slant).normalize(), 2.2, 0.12, PAINT_Y, 3.0);
        }
    }
    white.spawn(b, &b.pal.pintura[0].clone());
    yellow.spawn(b, &b.pal.pintura[1].clone());
    bus.spawn(b, &b.pal.pintura_bus.clone());
}

/// Flecha de carril. `turns`: giros posibles (seno: 0 recto, > 0 derecha).
fn arrow(flat: &mut Flat, c: Vec2, d: Vec2, turns: &[f32]) {
    let r = d.perp();
    let mut poly = |pts: &[(f32, f32)]| {
        let pts: Vec<P> = pts.iter().map(|&(f, s)| c + d * f + r * s).map(|p| (p.x, p.y)).collect();
        flat.poly(&pts, PAINT_Y, 3.0);
    };
    let straight = turns.iter().any(|t| t.abs() < 0.3);
    poly(&[(-2.2, -0.08), (-2.2, 0.08), (if straight { 1.2 } else { 0.4 }, 0.08), (if straight { 1.2 } else { 0.4 }, -0.08)]);
    if straight {
        poly(&[(1.2, -0.35), (1.2, 0.35), (2.4, 0.0)]);
    }
    for s in [-1.0f32, 1.0] {
        if turns.iter().any(|t| t * s > 0.3) {
            poly(&[(-0.5, 0.08 * s), (-0.2, 0.08 * s), (0.45, 0.6 * s), (0.25, 0.75 * s)]);
            poly(&[(0.75, 0.35 * s), (0.0, 0.95 * s), (0.9, 1.15 * s)]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Las manchas de acera no asoman a la calzada ni flotan en el estanque.
    #[test]
    fn grime_stays_on_the_pavement() {
        let spots = grime_spots(200, 40.0, 2.0);
        assert_eq!(spots.len(), 200);
        for (x, z) in spots {
            for d in [Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y] {
                assert!(roadway_at(x + d.x * 2.0, z + d.y * 2.0).is_none(), "{x}, {z}");
            }
            assert!((x - POOL_CENTER.x).abs() > POOL_HALF.x || (z - POOL_CENTER.y).abs() > POOL_HALF.y);
        }
    }

    /// Distancia de un punto al segmento más cercano del contorno; negativa dentro.
    fn depth(p: Vec2, outline: &[P]) -> f32 {
        let n = outline.len();
        let (mut inside, mut best) = (false, f32::MAX);
        for i in 0..n {
            let (a, c) = (Vec2::from(outline[i]), Vec2::from(outline[(i + 1) % n]));
            let t = ((p - a).dot(c - a) / (c - a).length_squared().max(1e-9)).clamp(0.0, 1.0);
            best = best.min((p - a.lerp(c, t)).length());
            if (a.y > p.y) != (c.y > p.y) && p.x < (c.x - a.x) * (p.y - a.y) / (c.y - a.y) + a.x {
                inside = !inside;
            }
        }
        if inside { -best } else { best }
    }

    #[test]
    fn triangles_cover_the_outline_and_look_up() {
        for outline in blocks().into_iter().chain(ISLANDS.map(|s| island(s, MEDIAN_HALF))) {
            let n = outline.len();
            let whole: f32 = (0..n).map(|i| outline[i].0 * outline[(i + 1) % n].1 - outline[(i + 1) % n].0 * outline[i].1).sum::<f32>().abs() / 2.0;
            let mut sum = 0.0;
            for t in triangulate(&outline) {
                let [a, b, c] = t.map(|i| Vec3::new(outline[i].0, 0.0, outline[i].1));
                let up = (b - a).cross(c - a).y;
                assert!(up > -1e-3, "triángulo boca abajo");
                sum += up / 2.0;
            }
            assert!((sum - whole).abs() < whole * 0.005, "cubre {sum} de {whole}");
        }
    }

    /// Ningún coche en su carril pisa acera ni mediana. En los giros se deja
    /// que la rueda roce el bordillo.
    #[test]
    fn lanes_fit_between_kerbs() {
        let graph = LaneGraph::plaza();
        let outlines: Vec<Vec<P>> = blocks().into_iter().chain(ISLANDS.map(|s| island(s, MEDIAN_HALF))).collect();
        for lane in &graph.lanes {
            let need = if lane.kind == LaneKind::Road { 0.95 } else { 0.7 };
            for k in 0..=(lane.length / 0.5) as usize {
                let (p, _) = lane.pose_at(k as f32 * 0.5);
                for o in &outlines {
                    let d = depth(Vec2::from(p), o);
                    assert!(d > need, "carril {:?} {:?} a {d:.2} m del bordillo en {p:?}", lane.id, lane.kind);
                }
            }
        }
    }

    /// Cada coche se detiene antes de los pasos de peatones de su cruce.
    #[test]
    fn signals_stop_before_crossings() {
        for lane in LaneGraph::plaza().lanes.iter().filter(|l| l.signal.is_some()) {
            let (p, _) = lane.pose_at(lane.length);
            for [x0, z0, x1, z1] in STREET_CROSSINGS {
                assert!(!((x0..x1).contains(&p[0]) && (z0 - 0.5..z1 + 0.5).contains(&p[1])), "detención sobre el paso en {p:?}");
            }
        }
    }
}
