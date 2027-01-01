//! Calles de un distrito dibujado a mano: calzada, bordillos, aceras, mediana y marcas viales.
//!
//! Todo sale de `ciudades/<id>/streets/`, y los carriles del mismo grafo que usan los coches
//! (`LaneGraph::of`): líneas de detención, flechas y paradas se pintan donde el tráfico para y
//! gira de verdad.

use super::*;
use city_proto::bridge::{Run, Span};
use city_proto::city::{Avenue, Stain as Spot, StainKind, Street, Wear};
use city_sim::hollow::{cut, triangulate};
use city_sim::layout::{inside, Crossing, Layout, POND_HALF};
use city_sim::traffic::{Lane, LaneGraph, LaneKind};

type P = (f32, f32);

// Cotas. El suelo físico es y = 0: la acera queda justo ahí y la calzada, un
// bordillo más abajo.
const SIDEWALK_Y: f32 = -0.004;
const ROAD_Y: f32 = -0.06;
const PATCH_Y: f32 = -0.057;
const PAINT_Y: f32 = -0.052;
const KERB_Y: f32 = 0.035;
const RAMP_Y: f32 = -0.03;
const ISLAND_KERB_Y: f32 = 0.12;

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

    /// Lo mismo, sin lo que caiga en los huecos del suelo.
    fn ground(&mut self, l: &Layout, pts: &[P], y: f32, tile: f32) {
        if l.hollows.is_empty() {
            return self.poly(pts, y, tile);
        }
        let pts: Vec<Vec2> = pts.iter().map(|p| Vec2::from(*p)).collect();
        cut(&pts, &l.hollows).iter().for_each(|p| self.poly(&pairs(p), y, tile));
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
            b.relief_piece(self.plain_mesh(), material, Transform::default());
        }
    }

    /// Lo mismo, para lo que se pinta en una calle que pasa por un puente: ahí va en el tablero.
    fn spawn_over(self, b: &mut Builder, material: &Handle<StandardMaterial>) {
        if self.pos.is_empty() || b.city.spans.is_empty() {
            return self.spawn(b, material);
        }
        let (mesh, spans) = (self.mesh(), &b.city.spans);
        let decks: Vec<_> = spans.iter().flat_map(|s| s.sections().map(|i| s.quad(i, 0.0))).collect();
        let (rest, up) = (crate::drape::cut(&mesh, &decks), crate::drape::onto(&mesh, spans));
        if rest.count_vertices() > 0 {
            b.piece(rest, material, Transform::default());
        }
        if let Some(up) = up {
            // Ya va a su altura.
            let before = b.rigid.replace(0.0);
            b.piece(up, material, Transform::default());
            b.rigid = before;
        }
    }

    fn mesh(self) -> Mesh {
        with_tangents(self.plain_mesh())
    }

    /// Sin tangentes.
    fn plain_mesh(self) -> Mesh {
        let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, self.pos);
        mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, self.nor);
        mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, self.uv);
        mesh.insert_indices(Indices::U32(self.idx));
        mesh
    }
}

fn pairs(outline: &[Vec2]) -> Vec<P> {
    outline.iter().map(|p| (p.x, p.y)).collect()
}

/// ¿El borde de la calzada va rebajado aquí? 0 = bordillo entero, 1 = vado.
fn ramp(l: &Layout, (x, z): P) -> f32 {
    let mut gap = f32::MAX;
    if let Some(a) = &l.avenue {
        let d = l.heading(x);
        let off = (z - l.axis(x)) * d.x;
        if (off.abs() - a.half_width).abs() < 1.0 {
            for cx in &a.crossings {
                gap = gap.min((x + d.y * off - cx).abs() - a.crossing_half);
            }
        }
    }
    for Crossing { rect: [x0, z0, x1, z1], along_x } in l.crossings.iter().copied() {
        let (across, along) = if along_x { ([z0, z1, z], [x0, x1, x]) } else { ([x0, x1, x], [z0, z1, z]) };
        if (across[2] - across[0]).abs().min((across[2] - across[1]).abs()) < 0.3 {
            gap = gap.min((along[0] - along[2]).max(along[2] - along[1]));
        }
    }
    1.0 - (gap / 0.7).clamp(0.0, 1.0)
}

/// Bordillo de 20 cm por dentro del contorno, en piezas de 1 m.
fn kerb(l: &Layout, flat: &mut Flat, outline: &[P], top: impl Fn(P) -> f32) {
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
        let len = (c - a).length();
        if len < 1e-3 || (l.at_edge(a) && l.at_edge(c)) {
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

/// Calzada, aceras y marcas de un distrito.
pub(super) fn streets(b: &mut Builder, map: &StreetMap, graph: &LaneGraph) {
    let l = b.layout;
    let mut road = Flat::default();
    if map.ground.is_empty() {
        let [x0, z0, x1, z1] = l.rect;
        road.ground(l, &[(x0, z0), (x1, z0), (x1, z1), (x0, z1)], ROAD_Y, 8.0);
    }
    for outline in &map.ground {
        road.ground(l, &outline.iter().map(|p| pair(*p)).collect::<Vec<_>>(), ROAD_Y, 8.0);
    }
    road.spawn(b, &b.pal.asfalto.clone());

    let (mut walk, mut stone) = (Flat::default(), Flat::default());
    for outline in &l.blocks {
        let outline = pairs(outline);
        walk.ground(l, &outline, SIDEWALK_Y, 3.2);
        kerb(l, &mut stone, &outline, |p| KERB_Y + (RAMP_Y - KERB_Y) * ramp(l, p));
    }
    walk.spawn(b, &b.pal.baldosa.clone());
    let plan = std::sync::Arc::new(l.clone());
    for span in l.avenue.iter().flat_map(|a| a.islands.iter().copied()) {
        let median = l.avenue.as_ref().map_or(0.0, |a| a.half_median);
        kerb(l, &mut stone, &pairs(&l.island(span, median)), |_| ISLAND_KERB_Y);
        let (half, y) = (median - 0.18, ISLAND_KERB_Y - 0.03);
        let mut grass = Flat::default();
        grass.poly(&pairs(&l.island(span, half)), y, 4.0);
        let plan = plan.clone();
        park::strip(b, grass.mesh(), move |x, off| plan.along(x, off), (span[0] + 0.4, span[1] - 0.4), half - 0.02, y);
        median_planting(b, span, median);
    }
    stone.spawn(b, &b.pal.bordillo.clone());

    patches(b, &map.wear.clone().unwrap_or_else(|| worn(graph, &b.city.spans)));
    markings(b, map, graph);
    tactile(b);
}

/// Setos bajos y bolas en la mediana, con huecos para cruzarla a pie.
fn median_planting(b: &mut Builder, [x0, x1]: [f32; 2], median: f32) {
    let l = b.layout;
    let mid = (x0 + x1) / 2.0;
    // Un bloque por cada tramo recto del eje.
    let bends = l.avenue.iter().flat_map(|a| &a.axis).map(|p| p[0]).filter(|x| (x0..x1).contains(x) && *x > x0);
    let cuts: Vec<f32> = std::iter::once(x0).chain(bends).chain([x1]).collect();
    for w in cuts.windows(2) {
        let x = (w[0] + w[1]) / 2.0;
        let (d, c) = (l.heading(x), l.along(x, 0.0));
        let rot = Quat::from_rotation_y((-d.y).atan2(d.x));
        b.collider_rot(Vec3::new(c.0, ISLAND_KERB_Y / 2.0, c.1), Vec3::new((w[1] - w[0]) / d.x, ISLAND_KERB_Y, median * 2.0), rot);
    }
    // Módulo de 9 m: seto de 5 m, bola y paso libre.
    let n = ((x1 - x0 - 3.0) / 9.0).floor() as usize;
    let start = mid - n as f32 * 4.5;
    for i in 0..n {
        let x = start + i as f32 * 9.0 + 3.0;
        let (from, to) = (l.along(x - 2.5, 0.0), l.along(x + 2.5, 0.0));
        hedge_line(b, from, to, 1.25, 0.85, if i % 3 == 1 { Species::Silver } else { Species::Green });
        let (bx, bz) = l.along(x + 4.0, 0.0);
        topiary(b, bx, bz, 0.55 + (i % 3) as f32 * 0.07, Species::Dark);
    }
}

/// Desgaste de las calles que no traen el suyo: remiendos, tapas y manchas a lo largo de cada
/// carril, más aceite donde los coches esperan.
fn worn(graph: &LaneGraph, spans: &[Span]) -> Wear {
    let mut w = Wear::default();
    let over = over(graph, spans);
    let mut n = 0;
    for lane in graph.lanes.iter().filter(|l| l.kind == LaneKind::Road && !l.below) {
        let mut s = 5.0;
        while s < lane.length - 5.0 {
            n += 1;
            let r = |k: f32| hash(n, k);
            let (p, d) = lane.pose_at(s);
            let (p, d) = (Vec2::from(p), Vec2::from(d));
            let side = d.perp() * (r(2.0) - 0.5) * 1.6;
            let at = p + side;
            let next = s + 7.0 + r(1.0) * 6.0;
            // Un tablero no tiene tapas ni remiendos, y debajo no se verían.
            if over[lane.id.0 as usize] && on_deck(spans, at) {
                s = next;
                continue;
            }
            if n % 2 == 0 {
                let list = if n % 3 == 0 { &mut w.light } else { &mut w.dark };
                list.push([at.x, at.y, d.x, d.y, 2.0 + r(3.0) * 6.0, 0.9 + r(4.0) * 1.1, (n % 4) as f32]);
            }
            if n % 5 == 0 {
                w.covers.push([p.x, p.y, d.x, d.y]);
            }
            let mut spot = |kind, back: f32, size: f32| {
                let p = Vec2::from(lane.pose_at((s - back).max(0.0)).0) + side;
                w.stains.push(Spot { kind, at: p.to_array(), dir: turn(n, 25.0).to_array(), size: [size; 2], variant: n });
            };
            spot(StainKind::Oil, 2.0, 0.8 + r(23.0) * 1.5);
            if n % 2 == 1 {
                spot(StainKind::Crack, 4.0, 2.0 + r(26.0) * 1.2);
            }
            s = next;
        }
        if lane.signal.is_some() {
            let (p, d) = lane.pose_at(lane.length - 3.0);
            w.stains.push(Spot { kind: StainKind::Oil, at: p, dir: d, size: [1.8; 2], variant: n });
        }
    }
    w
}

/// Carriles que pasan por encima de algún puente.
fn over(graph: &LaneGraph, spans: &[Span]) -> Vec<bool> {
    let mut out = vec![false; graph.lanes.len()];
    for span in spans {
        for (lane, runs) in out.iter_mut().zip(graph.runs(span)) {
            *lane |= runs.iter().any(|(_, under)| !under);
        }
    }
    out
}

fn on_deck(spans: &[Span], p: Vec2) -> bool {
    spans.iter().any(|s| s.deck(p.x, p.y).is_some())
}

/// Azar estable para la pieza `i`.
fn hash(i: usize, k: f32) -> f32 {
    ((i as f32 * 12.9898 + k * 78.233).sin() * 43758.547).fract().abs()
}

fn turn(i: usize, k: f32) -> Vec2 {
    Vec2::from_angle(hash(i, k) * std::f32::consts::TAU)
}

/// Remiendos de asfalto y tapas de registro: rompen la calzada uniforme.
fn patches(b: &mut Builder, wear: &Wear) {
    let (mut dark, mut light, mut covers) = (Flat::default(), Flat::default(), Flat::default());
    for (flat, bars) in [(&mut dark, &wear.dark), (&mut light, &wear.light)] {
        for [x, z, dx, dz, len, width, layer] in bars.iter().copied() {
            flat.bar((x, z), Vec2::new(dx, dz), len, width, PATCH_Y + layer * 0.0005, 8.0);
        }
    }
    for [x, z, dx, dz] in wear.covers.iter().copied() {
        covers.decal((x, z), Vec2::new(dx, dz), 0.66, 0.66, PATCH_Y + 0.003);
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

/// Sitios al azar de las aceras de `area` donde cabe una mancha de radio `r`: ni en la calzada ni
/// en el estanque.
fn grime_spots(l: &Layout, area: Rect, n: usize, seed: f32, r: f32) -> Vec<P> {
    let hash = |i: usize, k: f32| ((i as f32 * 12.9898 + (k + seed) * 78.233).sin() * 43758.547).fract().abs();
    let ponds = |p: Vec2| l.ponds.iter().map(|c| (p - c).abs()).all(|d| d.x > POND_HALF.x + 1.0 || d.y > POND_HALF.y + 1.0);
    let free = |p: Vec2| ponds(p) && l.blocked(p, 1.6).is_none() && l.blocks.iter().any(|b| inside(b, p));
    let [x0, z0, x1, z1] = area;
    (0..n * 8)
        .map(|i| Vec2::new(x0 + hash(i, 1.0) * (x1 - x0), z0 + hash(i, 2.0) * (z1 - z0)))
        .filter(|c| [Vec2::ZERO, Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y].iter().all(|d| free(*c + *d * r * 1.42)))
        .take(n)
        .map(|c| (c.x, c.y))
        .collect()
}

/// Uso y abandono: aceite, frenazos, grietas, chicles, cercos de agua y hojas
/// secas. Todo en una malla, a ras de suelo.
pub(super) fn grime(b: &mut Builder, map: &StreetMap, graph: &LaneGraph, amount: Option<&Grime>) {
    let l = b.layout;
    let mut dirt = Flat::default();
    for s in &map.wear.clone().unwrap_or_else(|| worn(graph, &b.city.spans)).stains {
        let (stain, lift) = match s.kind {
            StainKind::Oil => (Stain::Oil, 0.0),
            StainKind::Crack => (Stain::Crack, -0.001),
            StainKind::Skid => (Stain::Skid, 0.001),
        };
        dirt.decal_part((s.at[0], s.at[1]), s.dir.into(), s.size[0], s.size[1], ROAD_GRIME_Y + lift, stain.part(s.variant));
    }
    // Aceras y explanadas.
    if let Some(g) = amount {
        for (stain, n, lo, hi, seed) in [(Stain::Damp, g.damp, 1.6, 4.5, 40.0), (Stain::Gum, g.gum, 1.8, 3.0, 50.0), (Stain::Crack, g.cracks, 1.4, 2.8, 60.0), (Stain::Leaves, g.leaves, 1.4, 2.4, 70.0)] {
            for (i, at) in grime_spots(l, g.area, n, seed, hi / 2.0).into_iter().enumerate() {
                let size = lo + (hi - lo) * hash(i, seed);
                dirt.decal_part(at, turn(i, seed + 1.0), size, size, WALK_GRIME_Y + stain as u8 as f32 * 0.0006, stain.part(i));
            }
        }
    }
    // Hojas al pie de los árboles.
    for (i, (x, z)) in b.trees.clone().into_iter().enumerate() {
        for k in 0..3 {
            let d = turn(i * 3 + k, 81.0) * (1.4 + hash(i * 3 + k, 82.0) * 1.8);
            let size = 1.6 + hash(i * 3 + k, 83.0) * 0.9;
            if l.blocked(Vec2::new(x + d.x, z + d.y), 1.6).is_none() {
                dirt.decal_part((x + d.x, z + d.y), turn(i + k, 84.0), size, size, WALK_GRIME_Y + 0.004, Stain::Leaves.part(i + k));
            }
        }
    }
    let make = || StandardMaterial {
        base_color_texture: Some(own_texture(b.assets, "suciedad_albedo", true)),
        metallic_roughness_texture: Some(own_texture(b.assets, "suciedad_arm", false)),
        perceptual_roughness: 1.0,
        alpha_mode: AlphaMode::Blend,
        ..default()
    };
    let material = b.grime.get_or_insert_with(|| b.materials.add(make())).clone();
    dirt.spawn(b, &material);
}

/// Pavimento de botones en los vados.
fn tactile(b: &mut Builder) {
    let l = b.layout;
    let mut flat = Flat::default();
    let y = SIDEWALK_Y + 0.006;
    if let Some(a) = &l.avenue {
        for cx in a.crossings.iter().copied() {
            for side in [-1.0f32, 1.0] {
                flat.bar(l.along(cx, side * (a.half_width + 0.65)), l.heading(cx), a.crossing_half * 2.0, 0.8, y, 0.4);
            }
        }
    }
    for Crossing { rect: [x0, z0, x1, z1], along_x } in l.crossings.iter().copied() {
        for side in [-1.0f32, 1.0] {
            let (c, dir, len) = if along_x {
                (Vec2::new((x0 + x1) / 2.0, if side < 0.0 { z0 } else { z1 } + side * 0.65), Vec2::X, x1 - x0)
            } else {
                (Vec2::new(if side < 0.0 { x0 } else { x1 } + side * 0.65, (z0 + z1) / 2.0), Vec2::Y, z1 - z0)
            };
            if l.on_pavement(c, 0.0) {
                flat.bar((c.x, c.y), dir, len, 0.8, y, 0.4);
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

/// Bandas de medio metro de un paso de peatones, a cada metro.
fn stripes(half: f32) -> impl Iterator<Item = f32> {
    (0..(half * 2.0) as i32).map(move |i| -half + 0.5 + i as f32).filter(move |o| o.abs() < half)
}

fn avenue_markings(l: &Layout, a: &Avenue, lanes: &[f32], white: &mut Flat) {
    let kerb_line = a.half_width - 0.3;
    // Separación de carriles, bordes de mediana y de calzada.
    let mut x = a.lines[0];
    while x < a.lines[1] {
        for side in [-1.0f32, 1.0] {
            let d = l.heading(x);
            // Antes de un paso o del semáforo no se cambia de carril: continua.
            let ahead = x + side * 9.0;
            if !l.interrupted(x, 1.8) {
                if l.interrupted(ahead, 4.0) || (x as i32) % 6 < 2 {
                    for w in lanes.windows(2) {
                        white.bar(l.along(x, side * (w[0] + w[1]) / 2.0), d, 1.02, 0.12, PAINT_Y, 3.0);
                    }
                }
                white.bar(l.along(x, side * (a.half_median + 0.3)), d, 1.02, 0.1, PAINT_Y, 3.0);
            }
            if !l.interrupted(x, 0.8) && x < a.edge_until {
                white.bar(l.along(x, side * kerb_line), d, 1.02, 0.1, PAINT_Y, 3.0);
            }
        }
        x += 1.0;
    }
    // Morros de la mediana: rayado blanco donde no hay isleta.
    for [x0, x1, base] in a.noses.iter().copied() {
        let n = ((x1 - x0) / 1.4) as usize;
        for i in 0..n {
            let x = x0 + 0.7 + i as f32 * 1.4;
            let wide = if base > 0.0 { (x - x0) / (x1 - x0) } else { (x1 - x) / (x1 - x0) };
            white.bar(l.along(x, 0.0), (l.heading(x) + l.heading(x).perp() * 1.4).normalize(), 0.4 + 2.4 * wide, 0.35, PAINT_Y, 3.0);
        }
    }
    // Pasos de peatones, en el sentido de la marcha, y la línea de detención de cada sentido.
    for cx in a.crossings.iter().copied() {
        for off in stripes(a.half_width - 0.3) {
            white.bar(l.along(cx, off), l.heading(cx), a.crossing_half * 2.0, 0.5, PAINT_Y, 3.0);
        }
        for side in [-1.0f32, 1.0] {
            let x = cx - side * (a.crossing_half + 1.2);
            white.bar(l.along(x, side * (a.half_median + 0.3 + kerb_line) / 2.0), l.heading(x).perp(), kerb_line - a.half_median - 0.3, 0.4, PAINT_Y, 3.0);
        }
    }
}

fn markings(b: &mut Builder, map: &StreetMap, graph: &LaneGraph) {
    let l = b.layout;
    // Lo de las calles que pasan por un puente va aparte (`*_up`): se pinta en el tablero.
    let (mut white, mut white_up) = (Flat::default(), Flat::default());
    let (mut yellow, mut yellow_up) = (Flat::default(), Flat::default());
    let (mut bus, mut bus_up) = (Flat::default(), Flat::default());
    let spans = &b.city.spans;
    let over = over(graph, spans);
    let climbs = |a: Vec2, c: Vec2| spans.iter().any(|s| s.runs(&[a.into(), c.into()]).iter().map(Run::is_under).any(|u| u != Some(true)));
    let wide = l.avenue.as_ref().and_then(|a| map.street(&a.street)).map_or(&[][..], |i| &map.streets[i].lanes);
    if let Some(a) = &l.avenue {
        avenue_markings(l, a, wide, &mut white);
    }
    for Crossing { rect: [x0, z0, x1, z1], along_x } in l.crossings.iter().copied() {
        let c = Vec2::new((x0 + x1) / 2.0, (z0 + z1) / 2.0);
        let (across, long, dir) = if along_x { (z1 - z0, x1 - x0, Vec2::X) } else { (x1 - x0, z1 - z0, Vec2::Y) };
        for off in stripes(across / 2.0 - 0.2) {
            let p = c + if along_x { Vec2::Y } else { Vec2::X } * off;
            white.bar((p.x, p.y), dir, long, 0.5, PAINT_Y, 3.0);
        }
    }

    // Ejes de las calles de un carril por sentido.
    for [x0, z0, x1, z1] in map.center_lines.iter().copied() {
        let (a, c) = (Vec2::new(x0, z0), Vec2::new(x1, z1));
        dashes(if climbs(a, c) { &mut white_up } else { &mut white }, a, c);
    }
    if map.center_lines.is_empty() {
        for s in map.streets.iter().filter(|s| s.is_even() && s.lanes.len() == 1) {
            for (w, t) in s.through.windows(2).zip(s.stop_before.windows(2)) {
                if let (Some(a), Some(c)) = (map.node(&w[0]), map.node(&w[1])) {
                    let (a, c) = (Vec2::from(map.nodes[a].at), Vec2::from(map.nodes[c].at));
                    let d = (c - a).normalize();
                    dashes(if climbs(a, c) { &mut white_up } else { &mut white }, a + d * t[0], c - d * t[1]);
                }
            }
        }
    }

    // Rayas entre carriles de las calles con varios por sentido que no son la avenida.
    let main = l.avenue.as_ref().map(|a| a.street.as_str());
    for s in map.streets.iter().filter(|s| s.is_even() && s.lanes.len() > 1 && !s.below && Some(s.name.as_str()) != main) {
        for (w, t) in s.through.windows(2).zip(s.stop_before.windows(2)) {
            let (Some(a), Some(c)) = (map.node(&w[0]), map.node(&w[1])) else { continue };
            let (a, c) = (Vec2::from(map.nodes[a].at), Vec2::from(map.nodes[c].at));
            let d = (c - a).normalize();
            for k in s.lanes.windows(2) {
                for side in [-1.0f32, 1.0] {
                    let off = d.perp() * side * (k[0] + k[1]) / 2.0;
                    dashes(if climbs(a, c) { &mut white_up } else { &mut white }, a + d * t[0] + off, c - d * t[1] + off);
                }
            }
        }
    }

    // Las de un sentido o con carriles distintos en cada uno.
    for s in map.streets.iter().filter(|s| !s.is_even() && !s.below) {
        for (w, t) in s.through.windows(2).zip(s.stop_before.windows(2)) {
            let (Some(a), Some(c)) = (map.node(&w[0]), map.node(&w[1])) else { continue };
            let (a, c) = (Vec2::from(map.nodes[a].at), Vec2::from(map.nodes[c].at));
            let d = (c - a).normalize();
            for (off, solid) in lane_lines(s).into_iter().filter(|(_, solid)| *solid || s.one_way || s.lanes.len() > 1 || map.center_lines.is_empty()) {
                let (a, c) = (a + d * t[0] + d.perp() * off, c - d * t[1] + d.perp() * off);
                let flat = if climbs(a, c) { &mut white_up } else { &mut white };
                if solid {
                    let mid = (a + c) / 2.0;
                    flat.bar((mid.x, mid.y), d, a.distance(c), 0.12, PAINT_Y, 3.0);
                } else {
                    dashes(flat, a, c);
                }
            }
        }
    }

    // Lo que depende del tráfico: detención, flechas y paradas.
    for lane in graph.lanes.iter().filter(|l| l.kind == LaneKind::Road) {
        let white = if over[lane.id.0 as usize] { &mut white_up } else { &mut white };
        if lane.gives_way.is_some() {
            give_way(white, lane);
        }
        let avenue_lane = l.on_avenue(lane) && wide.len() > 1;
        let (p, d) = lane.pose_at(lane.length);
        let (p, d) = (Vec2::from(p), Vec2::from(d));
        if lane.signal.is_some() {
            let width = if avenue_lane { wide[1] - wide[0] } else { 3.4 };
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
            arrow(white, p - d * 5.5, d, &turns);
        }
        if lane.arrows && !lane.below {
            for (at, d, turns) in lane_arrows(l, graph, lane) {
                arrow(white, at, d, &turns);
            }
        }
    }
    for node in &map.nodes {
        if let Some(radius) = node.roundabout {
            ring_edge(&mut white, node.at.into(), radius);
        }
    }
    for stop in &graph.bus_stops {
        let lane = graph.lane(stop.lane);
        let (bus, yellow) = if over[lane.id.0 as usize] { (&mut bus_up, &mut yellow_up) } else { (&mut bus, &mut yellow) };
        let (_, d) = lane.pose_at(stop.s);
        let d = Vec2::from(d);
        let near = |x: f32, margin: f32| l.on_avenue(lane) && l.interrupted(x, margin);
        // Rótulo delante de la parada y zigzag amarillo junto al bordillo.
        let at = |back: f32| lane.pose_at((stop.s - back).max(0.5)).0;
        if let Some(c) = [17.0, 21.0, 25.0, 4.0].into_iter().map(at).find(|c| !near(c[0], 4.5)) {
            bus.decal((c[0], c[1]), d, 4.2, 2.1, PAINT_Y);
        }
        for i in 0..7 {
            let c = Vec2::from(at(14.0 - i as f32 * 2.0));
            if near(c.x, 1.6) {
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
    white_up.spawn_over(b, &b.pal.pintura[0].clone());
    yellow_up.spawn_over(b, &b.pal.pintura[1].clone());
    bus_up.spawn_over(b, &b.pal.pintura_bus.clone());
}

/// Rayas a lo largo de una calle de un sentido o con carriles distintos en cada uno: metros a la derecha
/// del centro, mirando hacia donde va `through`, y si es continua. La que separa los dos sentidos lo es
/// si en alguno hay más de un carril.
pub(super) fn lane_lines(s: &Street) -> Vec<(f32, bool)> {
    let (go, back) = (s.lanes_of(false), s.lanes_of(true));
    let between = |lanes: &[f32], sign: f32| lanes.windows(2).map(|w| (sign * (w[0] + w[1]) / 2.0, false)).collect::<Vec<_>>();
    let mut out = between(go, 1.0);
    out.extend(between(back, -1.0));
    if let ([a, ..], [b, ..]) = (go, back) {
        out.push(((a - b) / 2.0, go.len() + back.len() > 2));
    }
    out
}

/// Flechas de un carril: los giros que tiene al final, si no es solo seguir de frente, y en las calles
/// de un sentido, hacia dónde van, al principio. Nunca encima de un paso de peatones.
fn lane_arrows(l: &Layout, graph: &LaneGraph, lane: &Lane) -> Vec<(Vec2, Vec2, Vec<f32>)> {
    /// Lo que ocupa la flecha, y el tramo más corto en el que caben las dos (m).
    const LONG_M: f32 = 5.0;
    const BOTH_M: f32 = 30.0;
    let mut out = Vec::new();
    let mut add = |s: f32, turns: Vec<f32>| {
        let (at, d) = lane.pose_at(s);
        let at = Vec2::from(at);
        let over = l.crossings.iter().any(|c| {
            let [x0, z0, x1, z1] = c.rect;
            (x0 - LONG_M / 2.0..x1 + LONG_M / 2.0).contains(&at.x) && (z0 - LONG_M / 2.0..z1 + LONG_M / 2.0).contains(&at.y)
        });
        if !over {
            out.push((at, Vec2::from(d), turns));
        }
    };
    let d = Vec2::from(lane.pose_at(lane.length).1);
    let turns: Vec<f32> = lane
        .next_lanes
        .iter()
        .map(|id| graph.lane(*id))
        .filter(|n| matches!(n.kind, LaneKind::Connector { .. }))
        .map(|n| d.perp_dot(Vec2::from(n.pose_at(n.length).1)))
        .collect();
    if lane.length > 14.0 && lane.gives_way.is_none() && turns.iter().any(|t| t.abs() > 0.3) {
        add(lane.length - 5.5, turns);
    }
    if lane.one_way && lane.length > BOTH_M {
        add(8.0, vec![0.0]);
    }
    out
}

/// Línea de ceda el paso (RD 1428/2003, anexo I, marca M-4.2: trazos de 0,8 m con huecos de 0,4) a lo
/// ancho del carril.
fn give_way(flat: &mut Flat, lane: &Lane) {
    let (p, d) = lane.pose_at(lane.length);
    let (p, d) = (Vec2::from(p) + Vec2::from(d) * 0.5, Vec2::from(d));
    for off in [-1.2f32, 0.0, 1.2] {
        let c = p + d.perp() * off;
        flat.bar((c.x, c.y), d.perp(), 0.8, 0.4, PAINT_Y, 3.0);
    }
}

/// Borde interior del anillo de una glorieta, en trazos cortos seguidos.
fn ring_edge(flat: &mut Flat, center: Vec2, radius: f32) {
    let inner = radius - 3.4;
    for k in 0..96 {
        let u = Vec2::from_angle(k as f32 / 96.0 * std::f32::consts::TAU);
        let c = center + u * inner;
        flat.bar((c.x, c.y), u.perp(), inner * std::f32::consts::TAU / 96.0, 0.15, PAINT_Y, 3.0);
    }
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
    use city_proto::city::{cities_dir, installed, City};
    use city_sim::layout::depth;

    /// Los distritos con aceras dibujadas a mano: en un municipio las ponen las teselas.
    fn layouts() -> Vec<Layout> {
        installed().iter().flat_map(|id| City::load(&cities_dir().join(id)).unwrap().zones).filter(|z| z.streets.as_ref().is_some_and(|s| !s.blocks.is_empty())).map(|z| Layout::new(&z)).collect()
    }

    /// Un suelo con entrantes se rellena entero y sin salirse.
    #[test]
    fn a_floor_with_corners_inwards_keeps_its_shape() {
        let l = [(0.0, 0.0), (10.0, 0.0), (10.0, 4.0), (4.0, 4.0), (4.0, 10.0), (0.0, 10.0)];
        let mesh = Builder::prism_mesh(&l, 0.1, 0.1);
        let pos = mesh.attribute(Mesh::ATTRIBUTE_POSITION).unwrap().as_float3().unwrap();
        let idx: Vec<usize> = mesh.indices().unwrap().iter().collect();
        let up: f32 = idx
            .chunks(3)
            .map(|t| {
                let [a, b, c] = [t[0], t[1], t[2]].map(|i| Vec3::from(pos[i]));
                (b - a).cross(c - a).y / 2.0
            })
            .filter(|a| *a > 0.0)
            .sum();
        assert!((up - 64.0).abs() < 1e-3, "mide {up} m² y son 64");
    }

    /// Cada calle lleva las rayas de los carriles que tiene, y las flechas, las de los giros que se pueden hacer.
    #[test]
    fn uneven_streets_get_their_own_paint() {
        let street = |name: &str, through: [&str; 2], lanes: &[f32], back: &[f32], one_way: bool| Street {
            name: name.into(),
            through: through.map(String::from).to_vec(),
            stop_before: through.map(|n| if n == "b" { 8.0 } else { 0.0 }).to_vec(),
            lanes: lanes.to_vec(),
            one_way,
            lanes_back: back.to_vec(),
            speed: 9.0,
            room: Vec::new(),
            room_back: Vec::new(),
            below: false,
        };
        let near = |lanes: &[f32], back: &[f32], one_way: bool, want: &[(f32, bool)]| {
            let got = lane_lines(&street("x", ["a", "b"], lanes, back, one_way));
            assert!(got.len() == want.len() && got.iter().zip(want).all(|(a, b)| (a.0 - b.0).abs() < 1e-3 && a.1 == b.1), "{lanes:?} {back:?}: {got:?}");
        };
        near(&[0.0], &[], true, &[]);
        near(&[-3.2, 0.0, 3.2], &[], true, &[(-1.6, false), (1.6, false)]);
        near(&[0.0, 3.2], &[3.2], false, &[(1.6, false), (-1.6, true)]);
        near(&[1.0], &[3.0], false, &[(-1.0, false)]);
        let node = |id: &str, at| city_proto::city::Node { id: id.into(), at, lights: false, roundabout: None, arm_of: None, turn_back: false };
        let map = StreetMap {
            nodes: vec![node("a", [0.0, 0.0]), node("b", [80.0, 0.0]), node("s", [80.0, 60.0])],
            streets: vec![street("Un sentido", ["a", "b"], &[-1.7, 1.7], &[], true), street("Sur", ["b", "s"], &[2.0], &[], false)],
            ..Default::default()
        };
        let graph = LaneGraph::from_streets(&map);
        let arrows: Vec<_> = graph.lanes.iter().filter(|l| l.arrows).flat_map(|l| lane_arrows(&Layout::default(), &graph, l)).collect();
        assert_eq!(arrows.len(), 4, "dos por carril");
        for (at, d, turns) in &arrows {
            assert_eq!(*d, Vec2::X);
            assert!(if at.x > 40.0 { turns.iter().all(|t| *t > 0.9) } else { turns == &[0.0] }, "{at}: {turns:?}");
        }
        let crossing = Layout { crossings: vec![Crossing { rect: [5.0, -4.0, 9.0, 4.0], along_x: true }], ..Default::default() };
        assert_eq!(graph.lanes.iter().filter(|l| l.arrows).flat_map(|l| lane_arrows(&crossing, &graph, l)).count(), 2, "encima del paso, no");
    }

    /// Las manchas de acera no asoman a la calzada ni flotan en el estanque.
    #[test]
    fn grime_stays_on_the_pavement() {
        for l in layouts() {
            let spots = grime_spots(&l, l.rect, 60, 40.0, 1.5);
            assert!(spots.len() > 20, "solo {} sitios", spots.len());
            for (x, z) in spots {
                let p = Vec2::new(x, z);
                assert!([Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y].iter().all(|d| l.blocks.iter().any(|b| depth(p + *d * 1.5, b) < 0.0)), "{p}");
                assert!(l.ponds.iter().all(|c| (p - c).abs().x > POND_HALF.x || (p - c).abs().y > POND_HALF.y));
            }
        }
    }

    #[test]
    fn triangles_cover_the_outline_and_look_up() {
        for outline in layouts().iter().flat_map(|l| l.blocks.iter().cloned().chain(l.islands()).collect::<Vec<_>>()) {
            let outline = pairs(&outline);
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
}
