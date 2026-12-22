//! Estabilidad de un edificio por contactos reales (fase 4).
//!
//! Cada pieza (paño, suelo, tabique, cubierta) son una o varias cajas
//! orientadas. Al cargar se calcula una sola vez qué piezas se tocan. Cuando
//! el edificio pierde una pieza:
//!  1. se busca para cada una el camino al suelo con menos voladizo: lo
//!     apoyado encima no suma, lo lateral suma la distancia horizontal y lo
//!     que cuelga suma la vertical;
//!  2. cae lo que no tiene camino o acumula demasiado voladizo;
//!  3. con lo que queda, el peso baja por los apoyos y revienta la pieza que
//!     soporta mucho más que con el edificio intacto.
//!
//! El edificio intacto siempre es estable: cada pieza admite, como mínimo, el
//! voladizo y la carga que ya tenía al construirse.

use std::cmp::Reverse;
use std::collections::BinaryHeap;

/// Caja orientada: centro, tamaño y giro sobre la vertical (rad).
/// `[cx, cy, cz, sx, sy, sz, giro]`, como en el manifiesto.
pub type PieceBox = [f32; 7];

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StabilityConfig {
    /// Voladizo máximo del camino al suelo (m).
    pub max_overhang_m: f32,
    /// Veces la carga del edificio intacto que aguanta una pieza.
    pub max_load_ratio: f32,
}

impl Default for StabilityConfig {
    fn default() -> Self {
        Self { max_overhang_m: 3.5, max_load_ratio: 2.5 }
    }
}

/// Separación máxima (m) para que dos cajas se consideren en contacto.
const TOUCH_M: f32 = 0.08;
/// Solape vertical (m) con el que una pieza aún cuenta como apoyada encima:
/// un forjado empotra su canto en el paño.
const SEAT_M: f32 = 0.32;
/// Margen sobre el voladizo de fábrica (m).
const SLACK_M: f32 = 0.5;

#[derive(Debug, Clone, Copy)]
struct Link {
    /// Pieza que puede sostener a la dueña del enlace.
    to: usize,
    /// Voladizo que añade colgarse de ella.
    cost: f32,
    rests: bool,
}

#[derive(Debug, Clone)]
pub struct Stability {
    links: Vec<Vec<Link>>,
    weight: Vec<f32>,
    anchor: Vec<bool>,
    /// Sin geometría (paño enterrado en otro volumen): no participa.
    ghost: Vec<bool>,
    /// Voladizo de fábrica.
    base_cost: Vec<f32>,
    max_cost: Vec<f32>,
    max_load: Vec<f32>,
    /// Piezas que no tocaban nada y se han atado a la más cercana.
    loose: Vec<usize>,
    cfg: StabilityConfig,
}

/// Coste del camino y saltos hasta el suelo.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Path {
    cost: f32,
    hops: u32,
    prev: usize,
}

fn axes(yaw: f32) -> [[f32; 2]; 2] {
    let (s, c) = (libm::sinf(yaw), libm::cosf(yaw));
    // Mismo giro que `Quat::from_rotation_y`.
    [[c, -s], [s, c]]
}

/// Separación entre dos cajas: (horizontal, vertical); ≤ 0 si se solapan.
fn gap(a: &PieceBox, b: &PieceBox) -> (f32, f32) {
    let vertical = (a[1] - b[1]).abs() - (a[4] + b[4]) / 2.0;
    let d = [b[0] - a[0], b[2] - a[2]];
    let (ua, ub) = (axes(a[6]), axes(b[6]));
    let dot = |p: [f32; 2], q: [f32; 2]| p[0] * q[0] + p[1] * q[1];
    let reach = |u: &[[f32; 2]; 2], s: &PieceBox, n: [f32; 2]| {
        s[3] / 2.0 * dot(u[0], n).abs() + s[5] / 2.0 * dot(u[1], n).abs()
    };
    let horizontal = ua
        .iter()
        .chain(ub.iter())
        .map(|&n| dot(d, n).abs() - reach(&ua, a, n) - reach(&ub, b, n))
        .fold(f32::MIN, f32::max);
    (horizontal, vertical)
}

/// Cómo sostiene `s` a `p`.
fn support(s: &PieceBox, p: &PieceBox) -> (f32, bool) {
    let bottom = |b: &PieceBox| b[1] - b[4] / 2.0;
    let top = |b: &PieceBox| b[1] + b[4] / 2.0;
    if p[1] > s[1] && bottom(p) >= top(s) - SEAT_M {
        return (0.0, true);
    }
    if s[1] > p[1] && bottom(s) >= top(p) - SEAT_M {
        return (s[1] - p[1], false);
    }
    (libm::hypotf(s[0] - p[0], s[2] - p[2]), false)
}

impl Stability {
    /// Límites con los que se calculó.
    pub fn config(&self) -> StabilityConfig {
        self.cfg
    }

    /// `pieces`: (cajas, anclada al terreno), en el orden de los nodos.
    pub fn new(pieces: &[(Vec<PieceBox>, bool)], cfg: StabilityConfig) -> Self {
        let n = pieces.len();
        let mut s = Self {
            links: vec![Vec::new(); n],
            weight: vec![0.0; n],
            anchor: pieces.iter().map(|p| p.1).collect(),
            ghost: pieces.iter().map(|p| p.0.is_empty()).collect(),
            base_cost: vec![0.0; n],
            max_cost: vec![0.0; n],
            max_load: vec![0.0; n],
            loose: Vec::new(),
            cfg,
        };
        for (i, (boxes, _)) in pieces.iter().enumerate() {
            s.weight[i] = boxes.iter().map(|b| b[3] * b[4] * b[5]).sum::<f32>().max(0.01);
        }
        for i in 0..n {
            for j in i + 1..n {
                s.link_if_near(pieces, i, j, TOUCH_M);
            }
        }
        // Lo que no llega al suelo ni intacto se ata a la pieza más cercana:
        // mejor avisar en el registro que verla caer sola al cargar.
        let none = vec![false; n];
        for _ in 0..n {
            let paths = s.paths(&none);
            let Some(i) = (0..n).find(|&i| !s.ghost[i] && paths[i].is_none()) else { break };
            s.loose.push(i);
            let nearest = (0..n)
                .filter(|&j| j != i && paths[j].is_some())
                .map(|j| (s.distance(pieces, i, j), j))
                .min_by(|a, b| a.0.total_cmp(&b.0));
            match nearest {
                Some((_, j)) => {
                    let cost = |p: usize, q: usize| {
                        let (a, b) = (&pieces[p].0[0], &pieces[q].0[0]);
                        support(b, a).0
                    };
                    let (up, down) = (cost(i, j), cost(j, i));
                    s.links[i].push(Link { to: j, cost: up, rests: false });
                    s.links[j].push(Link { to: i, cost: down, rests: false });
                }
                None => s.anchor[i] = true,
            }
        }
        let paths = s.paths(&none);
        for i in 0..n {
            let cost = paths[i].map_or(0.0, |p| p.cost);
            s.base_cost[i] = cost;
            s.max_cost[i] = cfg.max_overhang_m.max(cost + SLACK_M);
        }
        for (i, load) in s.loads(&none, &paths).into_iter().enumerate() {
            s.max_load[i] = load * cfg.max_load_ratio;
        }
        s
    }

    fn distance(&self, pieces: &[(Vec<PieceBox>, bool)], i: usize, j: usize) -> f32 {
        let mut best = f32::MAX;
        for a in &pieces[i].0 {
            for b in &pieces[j].0 {
                let (h, v) = gap(a, b);
                best = best.min(h.max(v));
            }
        }
        best
    }

    fn link_if_near(&mut self, pieces: &[(Vec<PieceBox>, bool)], i: usize, j: usize, reach: f32) {
        let mut best: [Option<(f32, bool)>; 2] = [None, None];
        for a in &pieces[i].0 {
            for b in &pieces[j].0 {
                let (h, v) = gap(a, b);
                if h > reach || v > reach {
                    continue;
                }
                // Dos cajas que solo se rozan por una arista no se sostienen.
                if h > -0.02 && v > -0.02 {
                    continue;
                }
                for (k, (s, p)) in [(b, a), (a, b)].into_iter().enumerate() {
                    let c = support(s, p);
                    if best[k].is_none_or(|x| c.0 < x.0) {
                        best[k] = Some(c);
                    }
                }
            }
        }
        for (k, (owner, to)) in [(i, j), (j, i)].into_iter().enumerate() {
            if let Some((cost, rests)) = best[k] {
                self.links[owner].push(Link { to, cost, rests });
            }
        }
    }

    /// Camino al suelo con menos voladizo de cada pieza en pie.
    fn paths(&self, gone: &[bool]) -> Vec<Option<Path>> {
        let n = self.links.len();
        // Enlaces al revés: de quien sostiene a quien se apoya.
        let mut up: Vec<Vec<(usize, f32)>> = vec![Vec::new(); n];
        for (i, links) in self.links.iter().enumerate() {
            for l in links {
                up[l.to].push((i, l.cost));
            }
        }
        let mut best: Vec<Option<Path>> = vec![None; n];
        // Milímetros enteros: orden total y resultado igual en todo equipo.
        let mut heap = BinaryHeap::new();
        for i in 0..n {
            if self.anchor[i] && !gone[i] {
                best[i] = Some(Path { cost: 0.0, hops: 0, prev: i });
                heap.push(Reverse((0u64, 0u32, i)));
            }
        }
        let mut done = vec![false; n];
        while let Some(Reverse((_, hops, i))) = heap.pop() {
            if std::mem::replace(&mut done[i], true) {
                continue;
            }
            let from = best[i].expect("en la cola solo hay piezas con camino");
            for &(j, cost) in &up[i] {
                if gone[j] || done[j] {
                    continue;
                }
                let next = Path { cost: from.cost + cost, hops: hops + 1, prev: i };
                let key = |p: &Path| ((p.cost * 1000.0) as u64, p.hops);
                if best[j].is_none_or(|b| key(&next) < key(&b)) {
                    best[j] = Some(next);
                    let (c, h) = key(&next);
                    heap.push(Reverse((c, h, j)));
                }
            }
        }
        best
    }

    /// Peso que soporta cada pieza, contando el suyo.
    fn loads(&self, gone: &[bool], paths: &[Option<Path>]) -> Vec<f32> {
        let key = |i: usize| paths[i].map_or((u64::MAX, u32::MAX), |p| ((p.cost * 1000.0) as u64, p.hops));
        let mut order: Vec<usize> = (0..self.links.len()).filter(|&i| paths[i].is_some()).collect();
        order.sort_by_key(|&i| Reverse((key(i), i)));
        let mut load = self.weight.clone();
        for i in order {
            if self.anchor[i] {
                continue;
            }
            // Primero a lo que tiene debajo; si no hay nada, a los vecinos que
            // lo sujetan de lado o desde arriba, a partes iguales.
            let holders = |rests: bool| -> Vec<usize> {
                self.links[i]
                    .iter()
                    .filter(|l| l.rests == rests && !gone[l.to] && !self.ghost[l.to] && key(l.to) < key(i))
                    .map(|l| l.to)
                    .collect()
            };
            let mut to = holders(true);
            if to.is_empty() {
                to = holders(false);
            }
            if to.is_empty() {
                to.push(paths[i].expect("con camino").prev);
            }
            let share = load[i] / to.len() as f32;
            for b in to {
                load[b] += share;
            }
        }
        load
    }

    /// Piezas que caen ahora, de abajo arriba por capas: solo las que tocan
    /// un hueco. Las demás caerán en la oleada siguiente. Vacío = estable.
    pub fn next_wave(&self, gone: &[bool]) -> Vec<usize> {
        let paths = self.paths(gone);
        let standing = |i: &usize| !gone[*i] && !self.ghost[*i] && !self.anchor[*i];
        let unsupported: Vec<usize> = (0..self.links.len())
            .filter(standing)
            .filter(|&i| paths[i].is_none_or(|p| p.cost > self.max_cost[i]))
            .collect();
        if !unsupported.is_empty() {
            let edge: Vec<usize> =
                unsupported.iter().copied().filter(|&i| self.links[i].iter().any(|l| gone[l.to])).collect();
            return if edge.is_empty() { unsupported } else { edge };
        }
        // La carga solo se mira cuando ya no queda nada sin apoyo: así el
        // resultado no depende de cómo se repartan las oleadas.
        let load = self.loads(gone, &paths);
        let over: Vec<bool> =
            (0..self.links.len()).map(|i| standing(&i) && load[i] > self.max_load[i] * 1.001).collect();
        if !over.contains(&true) {
            return Vec::new();
        }
        // Antes que el apoyo se parte lo que ha quedado volando sobre él. Sin
        // esto, un voladizo arrastraba también la mitad bien apoyada.
        let hanging: Vec<usize> = (0..self.links.len())
            .filter(standing)
            .filter(|&i| paths[i].is_some_and(|p| p.cost > self.base_cost[i] + SLACK_M))
            .filter(|&i| {
                let mut at = i;
                while let Some(p) = paths[at] {
                    if over[at] {
                        return true;
                    }
                    if p.prev == at {
                        break;
                    }
                    at = p.prev;
                }
                false
            })
            .collect();
        if hanging.is_empty() { (0..over.len()).filter(|&i| over[i]).collect() } else { hanging }
    }

    /// Piezas sueltas de fábrica (para avisar en el registro).
    pub fn loose(&self) -> &[usize] {
        &self.loose
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Edificio de prueba de `floors` plantas y 5 × 3 vanos de 3,5 m:
    /// paños en las cuatro fachadas, un pilar por cruce interior y suelos.
    struct Block {
        pieces: Vec<(Vec<PieceBox>, bool)>,
        /// (planta, es paño o pilar, x) de cada pieza.
        info: Vec<(i32, bool, f32)>,
    }

    fn block(floors: i32, yaw: f32) -> Block {
        let (nx, nz, m, h) = (5, 3, 3.5f32, 3.0f32);
        let mut b = Block { pieces: Vec::new(), info: Vec::new() };
        let u = axes(yaw);
        let mut add = |c: [f32; 3], s: [f32; 3], floor: i32, vertical: bool, anchor: bool| {
            let x = u[0][0] * c[0] + u[1][0] * c[2];
            let z = u[0][1] * c[0] + u[1][1] * c[2];
            b.pieces.push((vec![[x, c[1], z, s[0], s[1], s[2], yaw]], anchor));
            b.info.push((floor, vertical, c[0]));
        };
        let (w, d) = (nx as f32 * m, nz as f32 * m);
        add([w / 2.0, -0.25, d / 2.0], [w + 1.0, 0.5, d + 1.0], -1, false, true);
        for l in 0..floors {
            let y = l as f32 * h;
            for i in 0..nx {
                for z in [0.0, d] {
                    add([(i as f32 + 0.5) * m, y + h / 2.0, z], [m, h, 0.3], l, true, false);
                }
            }
            for k in 0..nz {
                for x in [0.0, w] {
                    add([x, y + h / 2.0, (k as f32 + 0.5) * m], [0.3, h, m], l, true, false);
                }
            }
            for i in 1..nx {
                for k in 1..nz {
                    add([i as f32 * m, y + h / 2.0 - 0.12, k as f32 * m], [0.3, h - 0.25, 0.3], l, true, false);
                }
            }
            for i in 0..nx {
                for k in 0..nz {
                    add([(i as f32 + 0.5) * m, y + h - 0.12, (k as f32 + 0.5) * m], [m, 0.24, m], l, false, false);
                }
            }
        }
        b
    }

    fn settle(s: &Stability, gone: &mut [bool]) -> usize {
        let mut fallen = 0;
        loop {
            let wave = s.next_wave(gone);
            if wave.is_empty() {
                return fallen;
            }
            fallen += wave.len();
            for i in wave {
                gone[i] = true;
            }
        }
    }

    #[test]
    fn intact_building_never_falls() {
        for yaw in [0.0, 0.115, 0.8, 2.25] {
            let b = block(5, yaw);
            let s = Stability::new(&b.pieces, StabilityConfig::default());
            assert!(s.loose().is_empty(), "todo se toca con giro {yaw}");
            assert_eq!(settle(&s, &mut vec![false; b.pieces.len()]), 0, "giro {yaw}");
        }
    }

    #[test]
    fn small_hole_upstairs_does_not_bring_the_building_down() {
        let b = block(5, 0.3);
        let s = Stability::new(&b.pieces, StabilityConfig::default());
        let mut gone = vec![false; b.pieces.len()];
        let hole = b.info.iter().position(|i| i.0 == 3 && i.1).unwrap();
        gone[hole] = true;
        let fallen = settle(&s, &mut gone);
        assert!(fallen <= 3, "cayeron {fallen} piezas por un agujero");
    }

    #[test]
    fn without_ground_floor_everything_falls() {
        let b = block(5, 0.3);
        let s = Stability::new(&b.pieces, StabilityConfig::default());
        let mut gone: Vec<bool> = b.info.iter().map(|i| i.0 == 0 && i.1).collect();
        settle(&s, &mut gone);
        assert_eq!(gone.iter().filter(|g| !**g).count(), 1, "solo queda la cimentación");
    }

    #[test]
    fn without_half_the_ground_floor_nothing_floats() {
        let b = block(5, 0.0);
        let s = Stability::new(&b.pieces, StabilityConfig::default());
        let mut gone: Vec<bool> = b.info.iter().map(|i| i.0 == 0 && i.1 && i.2 > 8.0).collect();
        settle(&s, &mut gone);
        let paths = s.paths(&gone);
        for i in 0..gone.len() {
            if !gone[i] {
                let p = paths[i].expect("lo que queda en pie llega al suelo");
                assert!(p.cost <= s.max_cost[i], "pieza {i} con voladizo {}", p.cost);
            }
        }
        assert!(!b.info.iter().zip(&gone).any(|(i, g)| i.0 == 4 && i.2 > 15.0 && !g), "la punta sin apoyo cae");
        assert!(b.info.iter().zip(&gone).any(|(i, g)| i.0 == 4 && i.2 < 4.0 && !g), "el lado apoyado aguanta");
    }

    #[test]
    fn two_pieces_that_only_hold_each_other_fall() {
        // 1 y 2 están arriba, tocándose; 3 las unía al suelo.
        let pieces = vec![
            (vec![[0.0, -0.25, 0.0, 20.0, 0.5, 20.0, 0.0]], true),
            (vec![[0.0, 4.5, 0.0, 3.0, 3.0, 0.3, 0.0]], false),
            (vec![[3.0, 4.5, 0.0, 3.0, 3.0, 0.3, 0.0]], false),
            (vec![[0.0, 1.5, 0.0, 3.0, 3.0, 0.3, 0.0]], false),
        ];
        let s = Stability::new(&pieces, StabilityConfig::default());
        let mut gone = vec![false; 4];
        assert_eq!(settle(&s, &mut gone), 0);
        gone[3] = true;
        settle(&s, &mut gone);
        assert_eq!(gone, [false, true, true, true]);
    }

    #[test]
    fn overloaded_piece_bursts() {
        // Una losa pesada sobre cuatro pilares: al quitar tres, el cuarto
        // soporta cuatro veces lo suyo y revienta.
        let mut pieces = vec![(vec![[0.0, -0.25, 0.0, 20.0, 0.5, 20.0, 0.0]], true)];
        for x in [-1.0, 1.0] {
            for z in [-1.0, 1.0] {
                pieces.push((vec![[x, 1.5, z, 0.3, 3.0, 0.3, 0.0]], false));
            }
        }
        pieces.push((vec![[0.0, 3.5, 0.0, 3.0, 1.0, 3.0, 0.0]], false));
        let s = Stability::new(&pieces, StabilityConfig::default());
        let mut gone = vec![false; 6];
        gone[1] = true;
        assert_eq!(settle(&s, &mut gone), 0, "con tres de cuatro aguanta");
        gone[2] = true;
        gone[3] = true;
        settle(&s, &mut gone);
        assert!(gone[4] && gone[5]);
    }

    #[test]
    fn loose_piece_is_reported_and_does_not_fall_by_itself() {
        let pieces = vec![
            (vec![[0.0, -0.25, 0.0, 20.0, 0.5, 20.0, 0.0]], true),
            (vec![[0.0, 1.5, 0.0, 3.0, 3.0, 0.3, 0.0]], false),
            (vec![[0.0, 4.0, 0.0, 1.0, 0.1, 0.1, 0.0]], false),
        ];
        let s = Stability::new(&pieces, StabilityConfig::default());
        assert_eq!(s.loose(), &[2]);
        let mut gone = vec![false; 3];
        assert_eq!(settle(&s, &mut gone), 0);
        gone[1] = true;
        settle(&s, &mut gone);
        assert!(gone[2], "sin la pieza a la que estaba atada, cae");
    }
}
