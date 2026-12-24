//! Del pelo del generador, con miles de hebras, a algo que quepa en el juego:
//! un casco con las hebras pintadas y unas tiras sueltas encima.

use crate::malla::{Near, Shape, Vertex, Weights};
use crate::pintura::Canvas;
use face_core::{Pigment, StrandMesh, srgb_to_linear};
use glam::{DVec3, Vec3};

/// Parte de la textura del pelo para el casco; debajo van las tiras.
pub const SHELL: f32 = 0.6;
const COLUMNS: usize = 12;
/// Columnas de la barba, las últimas.
const BEARD_COLUMNS: usize = 4;
/// Alturas del dibujo de la cabeza entre las que hay pelo.
const SCALP: [f32; 2] = [0.375, 0.98];

pub struct Strand {
    pub points: Vec<Vec3>,
    /// Camino hecho (0 a 1) y luz que llega a cada punto.
    pub along: Vec<f32>,
    pub seen: Vec<f32>,
    pub random: f32,
    pub kind: f32,
}

impl Strand {
    pub fn length(&self) -> f32 {
        self.points
            .windows(2)
            .map(|pair| pair[0].distance(pair[1]))
            .sum()
    }

    fn at(&self, along: f32) -> Vec3 {
        let next = self
            .along
            .partition_point(|&own| own < along)
            .clamp(1, self.points.len() - 1);
        let [a, b] = [self.along[next - 1], self.along[next]];
        self.points[next - 1].lerp(
            self.points[next],
            ((along - a) / (b - a).max(1e-6)).clamp(0.0, 1.0),
        )
    }
}

pub fn strands(mesh: &StrandMesh, to_game: &dyn Fn(DVec3) -> DVec3) -> Vec<Strand> {
    let mut list: Vec<Strand> = Vec::new();
    let mut last = f32::MAX;
    // Cada punto está dos veces, una por lado de la cinta.
    for vertex in mesh.vertices.iter().filter(|vertex| vertex.uv[0] < 0.5) {
        let along = vertex.uv[1];
        if along <= last {
            list.push(Strand {
                points: Vec::new(),
                along: Vec::new(),
                seen: Vec::new(),
                random: vertex.surface[1],
                kind: vertex.surface[3],
            });
        }
        last = along;
        let strand = list.last_mut().unwrap();
        strand
            .points
            .push(to_game(DVec3::from(vertex.position.map(f64::from))).as_vec3());
        strand.along.push(along);
        strand.seen.push(vertex.surface[2]);
    }
    list.retain(|strand| strand.points.len() > 1);
    list
}

/// Color del pelo, hebra a hebra. Sigue a `hair.frag` del generador.
pub struct Tones {
    base: [f64; 3],
    grey: [f64; 3],
    share: f64,
    dye: Option<(u8, [f64; 3])>,
}

const MELANIN: f64 = 5.888;

fn absorption(color: [f64; 3]) -> [f64; 3] {
    color.map(|value| (value.clamp(0.002, 0.98).ln() / MELANIN).powi(2))
}

fn step(from: f64, to: f64, value: f64) -> f64 {
    let t = ((value - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

impl Tones {
    pub fn new(pigment: &Pigment, dye: Option<(u8, [f64; 3])>) -> Self {
        let linear = |color: [f64; 3]| color.map(srgb_to_linear);
        Self {
            base: absorption(linear(pigment.base)),
            grey: absorption(linear(pigment.grey)),
            share: pigment.grey_fraction,
            dye: dye.map(|(kind, color)| (kind, absorption(linear(color)))),
        }
    }

    pub fn of(&self, random: f32, along: f32, seen: f32) -> [f32; 3] {
        let (random, t) = (f64::from(random), f64::from(along));
        let own = |by: f64, more: f64| (random * by + more).fract();
        let grey = self.share + (own(7.31, 0.137) - 0.5) * 1.8 * self.share.min(1.0 - self.share);
        let mix = |a: [f64; 3], b: [f64; 3], t: f64| [0, 1, 2].map(|k| a[k] + (b[k] - a[k]) * t);
        let mut sigma = mix(self.base, self.grey, step(0.0, 1.0, grey));
        if let Some((kind, dye)) = self.dye {
            let much = match kind {
                1 => step(0.42, 0.72, t + 0.16 * (own(9.7, 0.0) - 0.5)),
                2 if random > 0.715 => step(0.03, 0.16, t) * 0.9,
                3 => step(0.12, 0.85, t + 0.22 * (own(9.7, 0.0) - 0.5)),
                _ => 0.0,
            };
            sigma = mix(sigma, dye, much);
        }
        let much = (0.72 + 0.56 * own(3.71, 0.5)) * (1.3 - 0.3 * step(0.0, 0.3, t));
        // Lo de dentro queda más oscuro.
        let depth = 1.22 - 0.5 * step(0.1, 0.75, 1.0 - f64::from(seen));
        sigma.map(|value| {
            ((-MELANIN * (value * much).sqrt()).exp() * depth).clamp(0.002, 0.95) as f32
        })
    }
}

/// Una superficie sobre la que pintar hebras que pasan cerca.
pub struct Ground {
    near: Near,
    vertices: Vec<Vertex>,
    around: Vec<Vec<[u32; 3]>>,
}

impl Ground {
    pub fn new(shape: &Shape) -> Self {
        let mut around = vec![Vec::new(); shape.vertices.len()];
        for triangle in shape.indices.as_chunks::<3>().0 {
            for &v in triangle {
                around[v as usize].push(*triangle);
            }
        }
        let points = shape
            .vertices
            .iter()
            .enumerate()
            .map(|(v, vertex)| (v as u32, vertex.position));
        Self {
            near: Near::new(points, 0.012),
            vertices: shape.vertices.clone(),
            around,
        }
    }

    /// Sitio en la textura y altura sobre la superficie.
    fn place(&self, point: Vec3) -> Option<([f32; 2], f32)> {
        let gap = |v: u32| self.vertices[v as usize].position.distance(point);
        let (v, _) = self.near.best(point, 5, gap)?;
        let vertex = &self.vertices[v as usize];
        let height = (point - vertex.position).dot(vertex.normal);
        let mut best = (f32::MAX, vertex.uv);
        for triangle in &self.around[v as usize] {
            let [a, b, c] = triangle.map(|v| &self.vertices[v as usize]);
            let (e1, e2, way) = (
                b.position - a.position,
                c.position - a.position,
                point - a.position,
            );
            let normal = e1.cross(e2);
            let size = normal.length_squared();
            if size < 1e-16 {
                continue;
            }
            let v1 = way.cross(e2).dot(normal) / size;
            let v2 = e1.cross(way).dot(normal) / size;
            let out = (-v1).max(-v2).max(v1 + v2 - 1.0).max(0.0);
            if out < best.0 {
                let (v1, v2) = (v1.clamp(0.0, 1.0), v2.clamp(0.0, 1.0));
                let uv =
                    [0, 1].map(|k| a.uv[k] + (b.uv[k] - a.uv[k]) * v1 + (c.uv[k] - a.uv[k]) * v2);
                best = (out, uv);
            }
        }
        Some((best.1, height))
    }

    /// Pinta las hebras. Solo la parte que no se levanta más de `reach` (m).
    pub fn paint(
        &self,
        canvas: &mut Canvas,
        strands: &[Strand],
        tones: &Tones,
        (width, opacity, reach): (f32, f32, f32),
        place: impl Fn([f32; 2]) -> [f32; 2],
    ) {
        for strand in strands {
            let mut last: Option<([f32; 2], f32)> = None;
            for (k, &point) in strand.points.iter().enumerate() {
                let now = self.place(point).filter(|(_, height)| *height < reach);
                if let (Some((a, _)), Some((b, height))) = (last, now)
                    // Al otro lado de un corte del dibujo no se cruza.
                    && (a[0] - b[0]).abs().max((a[1] - b[1]).abs()) < 0.06
                {
                    let tone = tones.of(strand.random, strand.along[k], strand.seen[k]);
                    let thin = 1.0 - 0.6 * ((strand.along[k] - 0.7) / 0.3).clamp(0.0, 1.0);
                    canvas.line(place(a), place(b), width, tone, opacity * thin, height);
                }
                last = now;
            }
        }
    }
}

/// Dónde cae el casco dentro de la textura del pelo.
pub fn on_shell([x, y]: [f32; 2]) -> [f32; 2] {
    [x, (y - SCALP[0]) / (SCALP[1] - SCALP[0]) * SHELL]
}

/// Pinta los mechones de las tiras.
pub fn paint_columns(canvas: &mut Canvas, hair: Option<&Tones>, beard: Option<&Tones>) {
    for column in 0..COLUMNS {
        let beard_here = column >= COLUMNS - BEARD_COLUMNS;
        let Some(tones) = (if beard_here { beard } else { hair }) else {
            continue;
        };
        let count = if beard_here { 22 } else { 34 };
        for k in 0..count {
            let own = |salt: f32| {
                ((k as f32 * 12.9898 + column as f32 * 78.233 + salt).sin() * 43758.547)
                    .fract()
                    .abs()
            };
            // Más juntas en el medio, para que el borde quede deshilachado.
            let across = 0.5 + (own(1.0) + own(2.0) - 1.0) * 0.46;
            let end = 0.72 + 0.28 * own(3.0);
            let start = 0.10 * own(4.0) * f32::from(u8::from(!beard_here));
            let bend = (own(5.0) - 0.5) * 0.16;
            let steps = 24;
            let place = |t: f32| {
                let x = (across + bend * t * t + 0.012 * (t * 17.0 + own(6.0) * 6.0).sin())
                    .clamp(0.04, 0.96);
                [
                    (column as f32 + x) / COLUMNS as f32,
                    SHELL + 0.015 + (1.0 - SHELL - 0.03) * t,
                ]
            };
            for step in 0..steps {
                let [a, b] =
                    [step, step + 1].map(|s| start + (end - start) * s as f32 / steps as f32);
                let tone = tones.of(own(7.0), b, 0.55 + 0.4 * own(8.0));
                let width = 7.0 * (1.0 - 0.75 * ((b - 0.55) / 0.45).clamp(0.0, 1.0));
                canvas.line(place(a), place(b), width, tone, 1.0, own(9.0));
            }
        }
    }
}

pub struct Cards {
    pub count: usize,
    /// Tramos de cada tira.
    pub pieces: usize,
    pub width: f32,
    pub beard: bool,
}

/// Tiras que siguen a unas cuantas hebras, escogidas por igual entre todas.
/// Lo que `weights` ata al cuerpo es el pelo que cuelga por debajo del cuello.
///
/// Las trenzas y coletas (`kind` 3) son pocas hebras y largas: llevan su parte
/// fija. Las de un moño (4) van pintadas en él.
pub fn cards(
    strands: &[Strand],
    shell: Option<&Ground>,
    center: Vec3,
    cards: Cards,
    weights: &dyn Fn(Vec3) -> Weights,
) -> Shape {
    let mut shape = Shape::default();
    let whole = (strands.iter()).filter(|strand| cards.beard || strand.kind < 0.5);
    let mut list: Vec<(&Strand, f32)> = whole.map(|strand| (strand, strand.length())).collect();
    // Las más cortas no asoman.
    let mean = list.iter().map(|(_, length)| length).sum::<f32>() / list.len().max(1) as f32;
    list.retain(|(_, length)| *length > mean * 0.6);
    if cards.count == 0 {
        return shape;
    }
    let choose = |list: &[(&Strand, f32)], count: usize| -> Vec<usize> {
        let every = (list.len() as f32 / count as f32).max(1.0);
        let some = (0..count).map(|k| ((k as f32 + 0.5) * every) as usize);
        let some = some.take_while(|&at| at < list.len());
        some.collect()
    };
    let mut chosen: Vec<_> = (choose(&list, cards.count).into_iter())
        .map(|at| (list[at], 1.0))
        .collect();
    let braids: Vec<_> = (strands.iter())
        .filter(|strand| !cards.beard && (2.5..3.5).contains(&strand.kind))
        .map(|strand| (strand, strand.length()))
        .collect();
    let some = choose(&braids, cards.count / 5);
    chosen.extend(some.into_iter().map(|at| (braids[at], 0.7)));
    for (number, ((strand, length), wide)) in chosen.into_iter().enumerate() {
        let first = if cards.beard { 0.0 } else { 0.12 };
        let points: Vec<Vec3> = (0..=cards.pieces)
            .map(|k| strand.at(first + (1.0 - first) * k as f32 / cards.pieces as f32))
            .collect();
        let column = match cards.beard {
            true => COLUMNS - BEARD_COLUMNS + number % BEARD_COLUMNS,
            false => number % (COLUMNS - BEARD_COLUMNS),
        };
        let width =
            cards.width * wide * (0.8 + 0.4 * strand.random) * (length / 0.05).clamp(0.5, 1.0);
        let base = shape.vertices.len() as u32;
        for (k, &point) in points.iter().enumerate() {
            let way = (points[(k + 1).min(cards.pieces)] - points[k.saturating_sub(1)])
                .normalize_or(Vec3::NEG_Y);
            let out = (point - center).normalize_or(Vec3::Z);
            let side = way.cross(out).normalize_or(Vec3::X);
            let normal = (out + (out - way * out.dot(way)).normalize_or(out)).normalize_or(out);
            // Un poco por encima del casco, para que no se crucen.
            let lift = match shell.and_then(|shell| shell.place(point)) {
                Some((_, height)) if height.abs() < 0.012 => (0.0015 - height).max(0.0),
                _ => 0.0,
            };
            let place = point + out * lift;
            let taper = if k == cards.pieces { 0.6 } else { 1.0 };
            for edge in [0.0, 1.0] {
                let position = place + side * (edge - 0.5) * width * taper;
                shape.vertices.push(Vertex {
                    position,
                    normal,
                    uv: [
                        (column as f32 + 0.03 + 0.94 * edge) / COLUMNS as f32,
                        SHELL + 0.015 + (1.0 - SHELL - 0.03) * k as f32 / cards.pieces as f32,
                    ],
                    tangent: [side.x, side.y, side.z, 1.0],
                    source: u32::MAX,
                    weights: weights(position),
                });
            }
        }
        for k in 0..cards.pieces as u32 {
            let a = base + k * 2;
            shape.indices.extend([a, a + 1, a + 2, a + 2, a + 1, a + 3]);
        }
    }
    shape
}
