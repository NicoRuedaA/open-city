//! Los edificios que se reconocen de lejos (`[[landmark]]` en `municipio.toml`): la planta es la del
//! Catastro, y lo que los distingue —contrafuertes, almenas, rosetones, cristaleras, gradas— sale de aquí.
//! No se entra en ellos ni se rompen.

use super::{linear, Buffer, Layers, Skin};
use bevy::prelude::*;
use city_proto::territory::{Faces, House, Landmark, LandmarkStyle};
use city_stream::ShellDetail;

type Col = [f32; 4];

const STONE: Skin = Skin::Facade("palma_sillar");

fn stone() -> Col {
    linear(0.98, 0.86, 0.68)
}
fn dark() -> Col {
    linear(0.12, 0.14, 0.17)
}

/// Un lado de la planta, visto desde fuera: `t` a lo largo, `y` en altura y `d` hacia fuera.
#[derive(Clone, Copy)]
struct Side {
    a: Vec2,
    dir: Vec2,
    out: Vec2,
    len: f32,
    /// De dónde a dónde se ve su pared: hasta `low` la tapa otro cuerpo del mismo edificio.
    low: f32,
    top: f32,
}

impl Side {
    fn at(&self, t: f32, y: f32, d: f32) -> Vec3 {
        let p = self.a + self.dir * t + self.out * d;
        Vec3::new(p.x, y, p.y)
    }

    fn panel(&self, b: &mut Buffer, t: [f32; 2], y: [f32; 2], d: f32, col: Col) {
        b.face(&[self.at(t[0], y[1], d), self.at(t[1], y[1], d), self.at(t[1], y[0], d), self.at(t[0], y[0], d)], col);
    }

    /// Bloque pegado a la pared, sin la cara que la toca.
    fn block(&self, b: &mut Buffer, t: [f32; 2], y: [f32; 2], d: [f32; 2], col: Col) {
        let at = |i: usize, j: usize, k: usize| self.at(t[i], y[j], d[k]);
        b.face(&[at(0, 1, 1), at(1, 1, 1), at(1, 0, 1), at(0, 0, 1)], col);
        b.face(&[at(0, 1, 0), at(0, 1, 1), at(0, 0, 1), at(0, 0, 0)], col);
        b.face(&[at(1, 1, 1), at(1, 1, 0), at(1, 0, 0), at(1, 0, 1)], col);
        b.face(&[at(0, 1, 0), at(1, 1, 0), at(1, 1, 1), at(0, 1, 1)], col);
        if y[0] > self.low + 0.1 {
            b.face(&[at(0, 0, 1), at(1, 0, 1), at(1, 0, 0), at(0, 0, 0)], col);
        }
    }

    /// Remate en punta sobre un pilar.
    fn spire(&self, b: &mut Buffer, t: f32, y: f32, d: f32, half: f32, tall: f32, col: Col) {
        let tip = self.at(t, y + tall, d);
        let ring = [[-half, half], [half, half], [half, -half], [-half, -half]].map(|[u, v]| self.at(t + u, y, d + v));
        for k in 0..4 {
            b.face(&[tip, ring[(k + 1) % 4], ring[k]], col);
        }
    }

    /// Hueco acabado en punta (`sharp`) o en medio punto, con su marco.
    fn arch(&self, out: &mut Layers, t: f32, y: [f32; 2], wide: f32, sharp: bool) {
        let shape = |half: f32, low: f32, d: f32| {
            let spring = y[1] - half * if sharp { 1.7 } else { 1.0 };
            let mut p = vec![self.at(t + half, low, d), self.at(t - half, low, d)];
            const N: usize = 6;
            // Visto desde fuera, `t` crece hacia la derecha: se sube por la izquierda y se baja por la derecha.
            for k in 0..=2 * N {
                let s = k as f32 / N as f32 - 1.0;
                let rise = if sharp { 1.7 * (1.0 - s.abs().powf(1.6)) } else { (1.0 - s * s).max(0.0).sqrt() };
                p.push(self.at(t + half * s, spring + half * rise, d));
            }
            p
        };
        let half = wide / 2.0;
        out.of(STONE).face(&shape(half + 0.28, y[0] - 0.2, 0.05), linear(0.92, 0.79, 0.60));
        out.of(Skin::Plain).face(&shape(half, y[0], 0.09), dark());
    }
}

/// El rosetón: marco, vidrio y radios.
fn rose(out: &mut Layers, s: &Side, t: f32, y: f32, r: f32) {
    let ring = |r: f32, d: f32| -> Vec<Vec3> { (0..24).map(|k| { let a = -(k as f32) / 24.0 * std::f32::consts::TAU; s.at(t + a.cos() * r, y + a.sin() * r, d) }).collect() };
    out.of(STONE).face(&ring(r + 0.7, 0.12), linear(0.92, 0.79, 0.60));
    out.of(Skin::Plain).face(&ring(r, 0.17), linear(0.16, 0.18, 0.26));
    for k in 0..12 {
        let (sin, cos) = (k as f32 / 12.0 * std::f32::consts::PI).sin_cos();
        let p = |along: f32, side: f32| s.at(t + cos * along - sin * side, y + sin * along + cos * side, 0.22);
        out.of(STONE).face(&[p(-r, 0.09), p(r, 0.09), p(r, -0.09), p(-r, -0.09)], stone());
    }
}

/// Un cuerpo del edificio con sus lados.
struct Body {
    top: f32,
    outline: Vec<Vec2>,
    sides: Vec<Side>,
}

fn inside(p: Vec2, poly: &[Vec2]) -> bool {
    let mut odd = false;
    for (i, a) in poly.iter().enumerate() {
        let b = poly[(i + 1) % poly.len()];
        if (a.y > p.y) != (b.y > p.y) && p.x < a.x + (b.x - a.x) * (p.y - a.y) / (b.y - a.y) {
            odd = !odd;
        }
    }
    odd
}

fn bodies(h: &House, l: &Landmark) -> Vec<Body> {
    let tops: Vec<(Vec<Vec2>, f32)> = h.volumes.iter().map(|v| (v.outline.iter().map(|p| Vec2::from(*p)).collect(), h.base + (v.floors as f32 * l.storey).max(l.least))).collect();
    let mut out: Vec<Body> = Vec::new();
    for (i, (outline, top)) in tops.iter().enumerate() {
        let sides = (0..outline.len()).filter_map(|e| {
            let (a, b) = (outline[e], outline[(e + 1) % outline.len()]);
            let len = a.distance(b);
            if len < 0.05 || h.volumes[i].faces.get(e) == Some(&Faces::Neighbour) {
                return None;
            }
            let dir = (b - a) / len;
            let side = Side { a, dir, out: Vec2::new(dir.y, -dir.x), len, low: h.base, top: *top };
            let beyond = (a + b) / 2.0 + side.out * 0.4;
            let low = tops.iter().enumerate().filter(|(j, t)| *j != i && inside(beyond, &t.0)).fold(h.base, |m, (_, t)| m.max(t.1));
            (low < top - 0.05).then_some(Side { low, ..side })
        });
        out.push(Body { top: *top, sides: sides.collect(), outline: outline.clone() });
    }
    out
}

/// Tapa de un cuerpo; `height` dice la altura en cada punto.
fn lid(b: &mut Buffer, outline: &[Vec2], height: impl Fn(Vec2) -> f32, col: impl Fn(Vec2) -> Col) {
    let flat: Vec<(f32, f32)> = outline.iter().map(|p| (p.x, p.y)).collect();
    for t in city_sim::hollow::triangulate(&flat) {
        let q = t.map(|i| outline[i]);
        let mut p = q.map(|v| Vec3::new(v.x, height(v), v.y));
        if (p[1] - p[0]).cross(p[2] - p[0]).y < 0.0 {
            p.swap(1, 2);
        }
        b.face(&p, col((q[0] + q[1] + q[2]) / 3.0));
    }
}

/// Cuántas piezas de `every` metros caben en `len`, y dónde va el centro de cada una.
fn spread(len: f32, every: f32) -> impl Iterator<Item = f32> {
    let n = (len / every).floor().max(1.0);
    (0..n as usize).map(move |k| len * (k as f32 + 0.5) / n)
}

fn walls(out: &mut Layers, body: &Body, skin: Skin, col: Col) {
    for s in &body.sides {
        s.panel(out.of(skin), [0.0, s.len], [s.low - 0.3, s.top], 0.0, col);
    }
}

/// Peto de almenas.
fn battlements(out: &mut Layers, s: &Side) {
    s.block(out.of(STONE), [0.0, s.len], [s.top - 0.6, s.top + 0.5], [-0.35, 0.15], stone());
    if s.len > 1.6 {
        for t in spread(s.len, 1.7) {
            s.block(out.of(STONE), [t - 0.45, t + 0.45], [s.top + 0.5, s.top + 1.35], [-0.35, 0.15], stone());
        }
    }
}

fn gothic(out: &mut Layers, bodies: &[Body], full: bool, h: &House) {
    let highest = bodies.iter().map(|b| b.top).fold(0.0, f32::max);
    // La nave: el cuerpo más alto y, de ellos, el mayor.
    let area = |b: &Body| b.outline.iter().zip(b.outline.iter().cycle().skip(1)).map(|(p, q)| p.perp_dot(*q)).sum::<f32>().abs();
    let nave = bodies.iter().enumerate().filter(|(_, b)| b.top > highest - 0.1).max_by(|a, b| area(a.1).total_cmp(&area(b.1))).map(|b| b.0);
    let axis = nave.and_then(|n| bodies[n].sides.iter().max_by(|a, b| a.len.total_cmp(&b.len))).map_or(Vec2::X, |s| s.dir);
    let aisles = bodies.iter().any(|b| b.top < highest - 5.0);
    for (i, b) in bodies.iter().enumerate() {
        walls(out, b, STONE, stone());
        lid(out.of(STONE), &b.outline, |_| b.top, |_| linear(0.86, 0.76, 0.62));
        for s in &b.sides {
            let tall = s.top - s.low;
            // Los testeros de la nave: rosetón y, si llega al suelo, portada.
            if Some(i) == nave && aisles && s.len > 9.0 && s.out.dot(axis).abs() > 0.8 {
                rose(out, s, s.len / 2.0, s.top - 9.0, (s.len * 0.27).min(5.5));
                if s.low < h.base + 1.0 {
                    s.block(out.of(STONE), [s.len / 2.0 - 5.0, s.len / 2.0 + 5.0], [s.low - 0.3, s.low + 15.0], [0.0, 1.2], stone());
                    let porch = Side { a: s.a + s.out * 1.2, ..*s };
                    porch.arch(out, s.len / 2.0, [s.low, s.low + 12.5], 6.0, true);
                }
                for t in [0.8, s.len - 0.8] {
                    s.block(out.of(STONE), [t - 1.6, t + 1.6], [s.low, s.top + 6.0], [-1.6, 1.6], stone());
                    s.spire(out.of(STONE), t, s.top + 6.0, 0.0, 1.6, 9.0, stone());
                }
                continue;
            }
            if s.len < 3.2 {
                continue;
            }
            if full {
                battlements(out, s);
            }
            if tall < 5.0 {
                continue;
            }
            let bay = 8.0f32.min(s.len);
            let n = (s.len / bay).round().max(1.0);
            let bay = s.len / n;
            for t in spread(s.len, bay * 0.999) {
                let wide = (bay * 0.30).clamp(1.0, 2.6);
                s.arch(out, t, [s.low + tall * 0.30, s.top - 1.6], wide, true);
            }
            for k in 0..=n as usize {
                let t = (k as f32 * bay).clamp(0.6, s.len - 0.6);
                s.block(out.of(STONE), [t - 0.6, t + 0.6], [s.low - 0.3, s.top + 0.6], [0.0, 1.3], stone());
                s.spire(out.of(STONE), t, s.top + 0.6, 0.65, 0.6, 3.6, stone());
                // Arbotante de la nave, por encima de las naves laterales.
                if Some(i) == nave && aisles && tall > 8.0 && s.len > 20.0 {
                    let b = out.of(STONE);
                    s.block(b, [t - 0.7, t + 0.7], [s.low, s.top - 5.0], [8.6, 10.4], stone());
                    s.spire(b, t, s.top - 5.0, 9.5, 0.7, 4.0, stone());
                    for lift in [0.0, -5.5] {
                        let (y0, y1) = (s.top - 3.0 + lift, s.top - 7.5 + lift);
                        let p = |side: f32, end: bool, up: f32| s.at(t + side, if end { y1 } else { y0 } + up, if end { 8.6 } else { 0.0 });
                        b.face(&[p(-0.45, false, 0.0), p(0.45, false, 0.0), p(0.45, true, 0.0), p(-0.45, true, 0.0)], stone());
                        b.face(&[p(-0.45, true, -1.3), p(0.45, true, -1.3), p(0.45, false, -2.2), p(-0.45, false, -2.2)], stone());
                        b.face(&[p(-0.45, false, 0.0), p(-0.45, true, 0.0), p(-0.45, true, -1.3), p(-0.45, false, -2.2)], stone());
                        b.face(&[p(0.45, true, 0.0), p(0.45, false, 0.0), p(0.45, false, -2.2), p(0.45, true, -1.3)], stone());
                    }
                }
            }
        }
    }
}

fn castle(out: &mut Layers, bodies: &[Body], full: bool, h: &House, crowned: bool) {
    let n: usize = bodies.iter().map(|b| b.outline.len()).sum();
    let middle = bodies.iter().flat_map(|b| &b.outline).sum::<Vec2>() / n.max(1) as f32;
    for b in bodies {
        walls(out, b, STONE, stone());
        lid(out.of(STONE), &b.outline, |_| b.top, |_| linear(0.84, 0.76, 0.64));
        // En un muro curvo cada lado es corto: los huecos se reparten contando todo lo recorrido.
        let mut walked = 0.0;
        for s in &b.sides {
            let (from, to) = (walked, walked + s.len);
            walked = to;
            let tall = s.top - s.low;
            if full && crowned {
                battlements(out, s);
            } else if full {
                // Cornisa sobre ménsulas.
                s.block(out.of(STONE), [0.0, s.len], [s.top - 0.7, s.top + 0.9], [-0.3, 0.35], stone());
            }
            let court = (middle - s.a).dot(s.out) > 0.0 && !crowned;
            // El patio, con galerías de arcos; por fuera, pocos huecos y pequeños.
            let every = if court { 3.4 } else { 7.0 };
            for k in (from / every).ceil() as usize..=(to / every).floor() as usize {
                let t = k as f32 * every - from;
                if t < 0.3 || t > s.len - 0.3 || tall < 3.0 {
                    continue;
                }
                if court {
                    for storey in 0..(tall / 4.2).floor().max(1.0) as usize {
                        let y = s.low + storey as f32 * 4.6;
                        s.arch(out, t, [y + 0.3, (y + 3.9).min(s.top - 0.8)], 2.4, storey > 0);
                    }
                } else if s.top - h.base > 7.0 {
                    let y = s.top - 3.8;
                    s.arch(out, t, [y, y + 2.2], 0.9, true);
                    s.panel(out.of(Skin::Plain), [t - 0.10, t + 0.10], [(s.low + 2.4).min(y - 1.4), (s.low + 3.7).min(y - 0.6)], 0.04, dark());
                }
            }
        }
    }
}

fn terminal(out: &mut Layers, bodies: &[Body], full: bool, l: &Landmark) {
    let (white, glass, frame) = (linear(0.86, 0.87, 0.87), linear(0.20, 0.29, 0.34), linear(0.62, 0.65, 0.67));
    for b in bodies {
        walls(out, b, Skin::Plain, white);
        lid(out.of(Skin::Plain), &b.outline, |_| b.top, |_| linear(0.70, 0.70, 0.68));
        for s in b.sides.iter().filter(|s| s.len > 2.0) {
            let storey = (l.storey * 1.6).max(3.6);
            let rows = ((s.top - s.low - 0.8) / storey).floor().max(1.0);
            let high = (s.top - s.low) / rows;
            for r in 0..rows as usize {
                let y = s.low + r as f32 * high;
                s.panel(out.of(Skin::Plain), [0.4, s.len - 0.4], [y + high * 0.12, y + high * 0.78], 0.05, glass);
                if full {
                    // Marquesina y montantes.
                    s.block(out.of(Skin::Plain), [0.0, s.len], [y + high * 0.80, y + high * 0.90], [0.0, 0.9], white);
                    for t in spread(s.len, 2.6) {
                        s.block(out.of(Skin::Plain), [t - 0.06, t + 0.06], [y + high * 0.12, y + high * 0.80], [0.0, 0.18], frame);
                    }
                }
            }
        }
    }
}

fn shed(out: &mut Layers, bodies: &[Body], full: bool, h: &House) {
    let (sheet, rib, door) = (linear(0.78, 0.82, 0.84), linear(0.62, 0.68, 0.72), linear(0.22, 0.38, 0.52));
    for b in bodies {
        walls(out, b, Skin::Plain, sheet);
        lid(out.of(Skin::Plain), &b.outline, |_| b.top, |_| linear(0.74, 0.76, 0.76));
        for s in b.sides.iter().filter(|s| s.len > 5.0) {
            s.panel(out.of(Skin::Plain), [0.0, s.len], [s.top - 1.0, s.top], 0.06, door);
            for t in spread(s.len, 9.0).filter(|_| s.low < h.base + 0.5 && s.top - s.low > 4.0) {
                s.panel(out.of(Skin::Plain), [t - 2.2, t + 2.2], [s.low, (s.low + 4.6).min(s.top - 1.3)], 0.06, door);
            }
            if full {
                for t in spread(s.len, 1.5) {
                    s.block(out.of(Skin::Plain), [t - 0.05, t + 0.05], [s.low, s.top - 1.0], [0.0, 0.05], rib);
                }
            }
        }
    }
}

/// Gradas: cada cuerpo sube desde el campo hacia fuera.
fn stadium(out: &mut Layers, bodies: &[Body], full: bool, h: &House) {
    const TURNS: usize = 48;
    let all: Vec<Vec2> = bodies.iter().flat_map(|b| b.outline.iter().copied()).collect();
    let (lo, hi) = all.iter().fold((Vec2::MAX, Vec2::MIN), |(lo, hi), p| (lo.min(*p), hi.max(*p)));
    let middle = (lo + hi) / 2.0;
    // Eje largo del óvalo.
    let (mut xx, mut xy, mut yy) = (0.0, 0.0, 0.0);
    for p in &all {
        let d = *p - middle;
        (xx, xy, yy) = (xx + d.x * d.x, xy + d.x * d.y, yy + d.y * d.y);
    }
    let axis = Vec2::from_angle(0.5 * (2.0 * xy).atan2(xx - yy));
    // Hasta dónde llega la planta en cada dirección, sin las torres sueltas que asoman.
    let way = |k: usize| axis.rotate(Vec2::from_angle(k as f32 / TURNS as f32 * std::f32::consts::TAU));
    let reach = |from: Vec2, k: usize| {
        let u = way(k);
        let sides = bodies.iter().flat_map(|b| b.outline.iter().zip(b.outline.iter().cycle().skip(1)));
        sides.filter_map(|(a, b)| {
            let (d, w) = (*b - *a, *a - from);
            let cross = u.perp_dot(d);
            let (t, s) = (w.perp_dot(d) / cross, w.perp_dot(u) / cross);
            (cross.abs() > 1e-6 && t > 0.0 && (0.0..=1.0).contains(&s)).then_some(t)
        })
        .fold(0.0, f32::max)
    };
    let shift = |k: usize| way(k) * (reach(middle, k) - reach(middle, k + TURNS / 2)) / 2.0;
    let center = middle + shift(0) + shift(TURNS / 4);
    let raw: Vec<f32> = (0..TURNS).map(|k| reach(center, k)).collect();
    let rim: Vec<f32> = (0..TURNS)
        .map(|k| {
            let mut near: Vec<f32> = (0..7).map(|i| raw[(k + TURNS + i - 3) % TURNS]).collect();
            near.sort_by(f32::total_cmp);
            near[3]
        })
        .collect();
    let size = (rim[0] / 105.0).min(rim[TURNS / 4] / 70.0).min(1.0);
    let pitch = Vec2::new(52.5, 34.0) * size;
    let highest = bodies.iter().map(|b| b.top).fold(0.0, f32::max) - h.base;
    let (top, floor) = (h.base + highest * 0.72, h.base + 0.4);
    let (concrete, roof) = (linear(0.72, 0.71, 0.68), linear(0.90, 0.91, 0.92));
    let (seats, grass, white) = (linear(0.60, 0.42, 0.38), linear(0.16, 0.34, 0.12), linear(0.90, 0.92, 0.90));
    let up = |p: Vec2, y: f32| Vec3::new(p.x, y, p.y);
    // Cara vista desde `toward`, en el orden que sea.
    let quad = |b: &mut Buffer, mut q: [Vec3; 4], toward: Vec3, col: Col| {
        if (q[1] - q[0]).cross(q[2] - q[0]).dot(toward) < 0.0 {
            q.reverse();
        }
        b.face(&q, col);
    };
    // La grada va del borde del césped, un rectángulo de esquinas romas, al muro de fuera.
    let hem = |k: usize| {
        let a = k as f32 / TURNS as f32 * std::f32::consts::TAU;
        let r = pitch + 5.0 * size;
        ((a.cos().abs() / r.x).powi(5) + (a.sin().abs() / r.y).powi(5)).powf(-0.2)
    };
    let ring = |k: usize, s: f32| {
        let k = k % TURNS;
        center + way(k) * hem(k).lerp(rim[k].max(hem(k) + 3.0), s)
    };
    let rows = if full { 9 } else { 1 };
    let row = |i: usize| floor + 1.2 + (top - floor - 1.2) * i as f32 / rows as f32;
    let b = out.of(Skin::Plain);
    for k in 0..TURNS {
        let inward = up(-way(k), 0.0);
        b.face(&[up(center, floor), up(ring(k + 1, 0.0), floor), up(ring(k, 0.0), floor)], grass);
        quad(b, [up(ring(k, 0.0), floor), up(ring(k + 1, 0.0), floor), up(ring(k + 1, 0.0), row(0)), up(ring(k, 0.0), row(0))], inward, concrete);
        for i in 0..rows {
            let (s0, s1) = (i as f32 / rows as f32, (i + 1) as f32 / rows as f32);
            // De cerca, escalones; de lejos, una cuesta.
            let (y0, y1) = if full { (row(i), row(i)) } else { (row(i), row(i + 1)) };
            quad(b, [up(ring(k, s0), y0), up(ring(k + 1, s0), y0), up(ring(k + 1, s1), y1), up(ring(k, s1), y1)], Vec3::Y, seats);
            if full {
                quad(b, [up(ring(k, s1), row(i)), up(ring(k + 1, s1), row(i)), up(ring(k + 1, s1), row(i + 1)), up(ring(k, s1), row(i + 1))], inward, concrete);
            }
        }
        let wall = [up(ring(k, 1.0), h.base - 0.5), up(ring(k + 1, 1.0), h.base - 0.5), up(ring(k + 1, 1.0), top + 1.0), up(ring(k, 1.0), top + 1.0)];
        quad(b, wall, -inward, concrete);
        quad(b, wall, inward, concrete);
        if full {
            // Pilares y dos galerías abiertas.
            let (p, q) = (ring(k, 1.0), ring(k + 1, 1.0));
            let dir = (q - p).normalize_or(Vec2::X);
            let face = if dir.perp().dot(way(k)) > 0.0 { dir.perp() } else { -dir.perp() };
            for part in [0.0, 0.5] {
                let post = p.lerp(q, part) + face * 0.5;
                b.block(up(post, (h.base + top + 1.0) / 2.0 - 0.2), Vec3::new(1.0, top + 1.4 - h.base, 1.2), -dir.to_angle(), concrete);
            }
            for y in [0.22, 0.60] {
                let y = h.base + (top - h.base) * y;
                let (p, q) = (p + face * 0.06, q + face * 0.06);
                quad(b, [up(p, y), up(q, y), up(q, y + 2.8), up(p, y + 2.8)], -inward, dark());
            }
        }
        // Cubierta en los dos lados largos, volada sobre la grada.
        let side = |k: usize| (k as f32 / TURNS as f32 * std::f32::consts::TAU).sin().abs() > 0.5;
        if side(k) && side((k + 1) % TURNS) {
            let sheet = [up(ring(k, 1.0), top + 4.5), up(ring(k + 1, 1.0), top + 4.5), up(ring(k + 1, 0.35), top + 7.0), up(ring(k, 0.35), top + 7.0)];
            quad(b, sheet, Vec3::Y, roof);
            quad(b, sheet.map(|p| p - Vec3::Y * 0.4), Vec3::NEG_Y, roof);
            if full {
                let post = ring(k, 0.98);
                b.block(up(post, top + 2.5), Vec3::new(0.5, 5.0, 0.5), 0.0, concrete);
            }
        }
    }
    if full {
        // Las rayas del campo.
        let at = |x: f32, y: f32| up(center + axis * (x * pitch.x) + axis.perp() * (y * pitch.y), floor + 0.03);
        let mut line = |a: [f32; 2], b: [f32; 2]| {
            let (p, q) = (at(a[0], a[1]), at(b[0], b[1]));
            let wide = (q - p).cross(Vec3::Y).normalize_or(Vec3::X) * 0.09;
            quad(out.of(Skin::Plain), [p - wide, q - wide, q + wide, p + wide], Vec3::Y, white);
        };
        for (x0, y0, x1, y1) in [(-1.0, -1.0, 1.0, 1.0), (-1.0, -0.59, -0.69, 0.59), (0.69, -0.59, 1.0, 0.59)] {
            line([x0, y0], [x1, y0]);
            line([x1, y0], [x1, y1]);
            line([x1, y1], [x0, y1]);
            line([x0, y1], [x0, y0]);
        }
        line([0.0, -1.0], [0.0, 1.0]);
        let round = |k: usize| { let a = k as f32 / 24.0 * std::f32::consts::TAU; [a.cos() * 9.15 / 52.5, a.sin() * 9.15 / 34.0] };
        (0..24).for_each(|k| line(round(k), round(k + 1)));
    }
}

/// El edificio por fuera, con el origen en la esquina de su tesela.
pub fn draw(out: &mut Layers, h: &House, l: &Landmark, detail: ShellDetail) {
    let (bodies, full) = (bodies(h, l), detail == ShellDetail::Near);
    match l.style {
        LandmarkStyle::Gothic => gothic(out, &bodies, full, h),
        LandmarkStyle::Castle => castle(out, &bodies, full, h, false),
        LandmarkStyle::Palace => castle(out, &bodies, full, h, true),
        LandmarkStyle::Terminal => terminal(out, &bodies, full, l),
        LandmarkStyle::Shed => shed(out, &bodies, full, h),
        LandmarkStyle::Stadium => stadium(out, &bodies, full, h),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use city_proto::territory::Volume;
    use city_proto::FacadeTone;

    fn church() -> House {
        let volume = |floors, [x0, z0, x1, z1]: [f32; 4]| Volume { floors, outline: vec![[x0, z0], [x1, z0], [x1, z1], [x0, z1]], faces: vec![Faces::Open; 4] };
        House {
            reference: "X".into(),
            use_: 6,
            year: 1600,
            style: None,
            tone: FacadeTone::Ocre,
            open: false,
            ruin: false,
            module: [0, 0],
            twin: 0,
            base: 10.0,
            look: None,
            volumes: vec![volume(10, [20.0, 20.0, 80.0, 40.0]), volume(5, [20.0, 40.0, 80.0, 55.0])],
        }
    }

    /// Todos los estilos salen de una pieza, dentro de su sitio, y sus paredes miran hacia fuera.
    #[test]
    fn every_style_stands_on_its_footprint_and_faces_out() {
        use LandmarkStyle::*;
        for style in [Gothic, Castle, Palace, Terminal, Shed, Stadium] {
            for detail in [ShellDetail::Near, ShellDetail::Far] {
                let mut out = Layers::default();
                draw(&mut out, &church(), &Landmark { style, storey: 4.0, least: 0.0 }, detail);
                let mut count = 0;
                for b in out.0.values() {
                    for p in &b.pos {
                        assert!((6.0..94.0).contains(&p[0]) && (6.0..69.0).contains(&p[2]) && (9.0..70.0).contains(&p[1]), "{style:?}: {p:?}");
                    }
                    assert!(b.nor.iter().all(|n| Vec3::from(*n).is_normalized()), "{style:?}");
                    count += b.idx.len() / 3;
                }
                assert!((10..40_000).contains(&count), "{style:?}: {count}");
            }
        }
        let bodies = bodies(&church(), &Landmark { style: Gothic, storey: 4.0, least: 0.0 });
        // La pared que da a la nave baja solo se ve por encima de ella.
        let shared = bodies[0].sides.iter().find(|s| s.out.y > 0.9).unwrap();
        assert_eq!((shared.low, shared.top), (30.0, 50.0));
        let mut b = Buffer::default();
        bodies[0].sides.iter().for_each(|s| s.panel(&mut b, [0.0, s.len], [s.low, s.top], 0.0, [1.0; 4]));
        assert!(b.pos.iter().zip(&b.nor).all(|(p, n)| (p[0] - 50.0) * n[0] + (p[2] - 30.0) * n[2] > 0.0));
    }
}
