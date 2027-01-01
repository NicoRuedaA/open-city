//! Fachadas de máximo detalle al estilo de Palma: miradores acristalados,
//! balcones de forja con persianas, bloques modernos de terraza corrida y
//! bajos comerciales con rótulo y toldo, en varios colores.
//!
//! Solo dibuja: todo va a la malla del paño que lo sostiene, así que cae con
//! él, y ni los nodos ni la colisión cambian.
//!
//! Medidas en metros. Cada punto se da como `(t, y, d)`: `t` a lo largo de la
//! arista, `y` en altura y `d` hacia la calle desde la línea de huella.

use super::{lin, Edge, Parts, WALL_T};
use crate::mesh::{Look, Mesh};
use city_proto::{FacadeStyle, FacadeTone};

type P3 = [f32; 3];

/// Color (sRGB) y, si lo tiene, material con textura.
#[derive(Clone, Copy)]
pub(super) struct Finish {
    pub(super) color: P3,
    pub(super) look: Option<Look>,
}

pub(super) const fn named(name: &'static str, color: P3, roughness: f32) -> Finish {
    Finish { color, look: Some(Look { name, roughness, masked: false }) }
}

// Las texturas son gris claro: el color de aquí las tiñe, y tiñe también los
// cascotes cuando la pieza cae.
const STONE: Finish = named("palma_piedra", [0.93, 0.85, 0.70], 0.85);
const TIMBER: Finish = named("palma_madera", [0.36, 0.22, 0.13], 0.6);
/// Puertas de tablas de las casas de pueblo: barnizadas, resecas o pintadas de verde.
const PLANKS: [Finish; 3] =
    [named("palma_tablas", [0.45, 0.30, 0.19], 0.75), named("palma_tablas_seca", [0.52, 0.44, 0.35], 0.85), named("palma_tablas_verde", [0.20, 0.36, 0.28], 0.7)];
const IRON: Finish = Finish {
    color: [0.12, 0.12, 0.13],
    look: Some(Look { name: "palma_hierro", roughness: 0.55, masked: true }),
};
const GLASS: Finish = named("palma_cristal", [0.16, 0.20, 0.22], 0.08);
/// Persiana enrollable de los bloques modernos.
const ROLLER: Finish = named("palma_enrollable", [0.80, 0.77, 0.70], 0.7);
/// Carpintería oscura del bajo: color liso, sin textura.
const SHOP_FRAME: Finish = Finish { color: [0.13, 0.12, 0.11], look: None };
/// Hierro macizo (tiradores), sin el dibujo calado de las barandas.
const IRON_SMOOTH: Finish = Finish { color: [0.12, 0.12, 0.13], look: None };
const ALUMINIUM: Finish = Finish { color: [0.36, 0.35, 0.34], look: None };
/// Rótulos de los locales; la textura trae el fondo y las letras.
const SIGNS: [Finish; 8] = [
    named("palma_rotulo_0", [1.0; 3], 0.6),
    named("palma_rotulo_1", [1.0; 3], 0.6),
    named("palma_rotulo_2", [1.0; 3], 0.6),
    named("palma_rotulo_3", [1.0; 3], 0.6),
    named("palma_rotulo_4", [1.0; 3], 0.6),
    named("palma_rotulo_5", [1.0; 3], 0.6),
    named("palma_rotulo_6", [1.0; 3], 0.6),
    named("palma_rotulo_7", [1.0; 3], 0.6),
];

/// Acabados que cambian de un edificio a otro.
#[derive(Clone, Copy)]
struct Skin {
    wall: Finish,
    shutter: Finish,
    awning: Finish,
    /// Los bloques modernos llevan antepecho de obra en vez de baranda.
    solid_rail: bool,
}

/// Marès de las casas de pueblo: el de Palma es liso, y este está comido por el tiempo.
const MARES: Finish = named("palma_mares", [0.84, 0.75, 0.60], 0.95);

const fn skin(style: FacadeStyle, tone: FacadeTone) -> Skin {
    const GREEN: Finish = named("palma_persiana", [0.20, 0.42, 0.33], 0.65);
    const BROWN: Finish = named("palma_persiana_marron", [0.36, 0.24, 0.16], 0.65);
    const GREY: Finish = named("palma_persiana_gris", [0.47, 0.53, 0.55], 0.65);
    match tone {
        FacadeTone::Sillar => Skin {
            wall: if matches!(style, FacadeStyle::Pueblo) { MARES } else { named("palma_sillar", [0.90, 0.81, 0.66], 0.9) },
            shutter: GREEN,
            awning: named("palma_toldo", [0.10, 0.10, 0.11], 0.95),
            solid_rail: false,
        },
        FacadeTone::Crema => Skin {
            wall: named("palma_revoco_crema", [0.94, 0.86, 0.70], 0.9),
            shutter: GREEN,
            awning: named("palma_toldo_verde", [0.13, 0.27, 0.21], 0.95),
            solid_rail: true,
        },
        FacadeTone::Ocre => Skin {
            wall: named("palma_revoco_ocre", [0.88, 0.69, 0.45], 0.9),
            shutter: GREEN,
            awning: named("palma_toldo_granate", [0.40, 0.11, 0.11], 0.95),
            solid_rail: false,
        },
        FacadeTone::Rosa => Skin {
            wall: named("palma_revoco_rosa", [0.87, 0.65, 0.54], 0.9),
            shutter: BROWN,
            awning: named("palma_toldo_crudo", [0.85, 0.78, 0.64], 0.95),
            solid_rail: true,
        },
        FacadeTone::Blanco => Skin {
            wall: named("palma_revoco_blanco", [0.93, 0.91, 0.86], 0.9),
            shutter: GREY,
            awning: named("palma_toldo_azul", [0.13, 0.19, 0.30], 0.95),
            solid_rail: false,
        },
        FacadeTone::Mamposteria => Skin {
            wall: named("palma_mamposteria", [0.78, 0.69, 0.55], 0.95),
            shutter: GREEN,
            awning: named("palma_toldo_crudo", [0.85, 0.78, 0.64], 0.95),
            solid_rail: false,
        },
        FacadeTone::MamposteriaGris => Skin {
            wall: named("palma_mamposteria_gris", [0.71, 0.65, 0.55], 0.95),
            shutter: BROWN,
            awning: named("palma_toldo_crudo", [0.85, 0.78, 0.64], 0.95),
            solid_rail: false,
        },
    }
}

/// Material y color lineal del zócalo de una casa: en un pueblo, la misma piedra del muro si la tiene a la vista.
pub(super) fn stone(look: Option<(FacadeStyle, FacadeTone)>) -> (&'static str, [f32; 4]) {
    let base = match look {
        Some((s @ FacadeStyle::Pueblo, t @ (FacadeTone::Sillar | FacadeTone::Mamposteria))) => skin(s, t).wall,
        Some((s @ FacadeStyle::Pueblo, _)) => skin(s, FacadeTone::MamposteriaGris).wall,
        _ => named("palma_sillar", [0.76, 0.72, 0.65], 0.9),
    };
    (base.look.map_or("palma_sillar", |l| l.name), lin(base.color))
}

/// Colores (sRGB) de muro y persiana, para lo que no lleva detalle.
pub(super) fn plain_colors(style: FacadeStyle, tone: FacadeTone) -> (P3, P3) {
    let s = skin(style, tone);
    (s.wall.color, s.shutter.color)
}

/// Cara exterior del muro.
const FACE: f32 = WALL_T / 2.0;
/// Profundidad del cristal: el hueco se mete 20 cm en el muro.
const PANE: f32 = FACE - 0.2;

const BAY_W: f32 = 2.4;
const BAY_OUT: f32 = 0.6;
const SLAB_OUT: f32 = 0.9;
const RAIL_H: f32 = 0.95;
/// Vuelo de la terraza corrida de los bloques modernos.
const LOGGIA_OUT: f32 = 1.0;
pub(super) const AWNING_OUT: f32 = 1.4;

/// Caras de una caja que se dibujan.
const F: u8 = 1; // frente
const K: u8 = 2; // fondo
const L: u8 = 4; // lado de t menor
const R: u8 = 8; // lado de t mayor
const T: u8 = 16; // arriba
const B: u8 = 32; // abajo
/// Caja apoyada en un plano: todo menos la cara oculta.
const RAISED: u8 = F | L | R | T | B;

/// De dónde salen las coordenadas de textura de una cara.
#[derive(Clone, Copy)]
pub(super) enum Uv {
    /// Metros sobre la parcela: sigue sin saltos de una pieza a la vecina.
    Metres,
    /// Un punto liso de la textura (largueros, pasamanos).
    Fixed([f32; 2]),
    /// De 0 a 1 en un rectángulo: `left` es su borde izquierdo visto de frente.
    Unit { left: f32, width: f32, top: f32, height: f32 },
    /// Metros a lo largo y de 0 a 1 en altura desde `top`.
    Rail { top: f32, height: f32 },
    /// Cristal: metros desde la esquina de arriba a la izquierda, más lo que
    /// mide el hueco y qué hay detrás (ver [`pane_code`]).
    Pane { width: f32, height: f32, behind: u32 },
}

/// Cada tramo de 32 m de las coordenadas de un cristal es un dato: el dibujo
/// que hay detrás (`city_render`, glass.wesl) necesita saber dónde acaba el
/// hueco. En u, el ancho en decímetros; en v, el alto en decímetros por 16
/// más lo que hay detrás: 0 una casa, 1.. la tienda de cada rótulo.
pub fn pane_code(width: f32, height: f32, behind: u32) -> [f32; 2] {
    let dm = |m: f32| libm::roundf(m * 10.0);
    [32.0 * dm(width) + 1.0, 32.0 * (dm(height) * 16.0 + behind as f32) + 1.0]
}

/// Plano de trabajo: el mismo dibujo sirve para el frente de un mirador y
/// para sus costados.
#[derive(Clone, Copy)]
enum Plane {
    /// Paralelo al muro, a esta distancia.
    Front(f32),
    /// Perpendicular al muro en esta `t`; el signo dice hacia dónde mira.
    Side(f32, f32),
}

impl Plane {
    fn at(self, a: f32, y: f32, out: f32) -> P3 {
        match self {
            Plane::Front(d) => [a, y, d + out],
            Plane::Side(t, s) => [t + s * out, y, a],
        }
    }
    fn along(self, v: f32) -> P3 {
        match self {
            Plane::Front(_) => [v, 0.0, 0.0],
            Plane::Side(..) => [0.0, 0.0, v],
        }
    }
    fn normal(self, v: f32) -> P3 {
        match self {
            Plane::Front(_) => [0.0, 0.0, v],
            Plane::Side(_, s) => [s * v, 0.0, 0.0],
        }
    }
}

/// Rectángulo en un plano: a lo largo y en altura.
#[derive(Clone, Copy)]
struct Rect {
    a: (f32, f32),
    y: (f32, f32),
}

fn rect(a0: f32, a1: f32, y0: f32, y1: f32) -> Rect {
    Rect { a: (a0, a1), y: (y0, y1) }
}

fn around(c: f32, w: f32, y0: f32, y1: f32) -> Rect {
    rect(c - w / 2.0, c + w / 2.0, y0, y1)
}

pub(super) struct Pen<'a> {
    pub(super) e: &'a Edge,
    parts: &'a mut Parts,
    skin: Skin,
    /// Qué se ve tras los cristales: 0 una casa, 1.. la tienda del rótulo.
    behind: u32,
}

fn dot(a: P3, b: P3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: P3, b: P3) -> P3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn unit(a: P3) -> Option<P3> {
    let l = libm::sqrtf(dot(a, a));
    (l > 1e-7).then(|| [a[0] / l, a[1] / l, a[2] / l])
}

impl<'a> Pen<'a> {
    /// Para lo que se dibuja pegado al muro desde fuera de este módulo.
    pub(super) fn new(e: &'a Edge, parts: &'a mut Parts, look: Option<(FacadeStyle, FacadeTone)>) -> Self {
        let (style, tone) = look.unwrap_or((FacadeStyle::Palma, FacadeTone::Sillar));
        Self { e, parts, skin: skin(style, tone), behind: 0 }
    }
    pub(super) fn wall(&self) -> Finish {
        self.skin.wall
    }
}

impl Pen<'_> {
    fn mesh(&mut self, f: Finish) -> &mut Mesh {
        self.parts.finish(f)
    }

    /// Cara plana que mira hacia `facing`; el orden de los vértices da igual,
    /// salvo que el primero es el vértice común de los triángulos.
    pub(super) fn face(&mut self, f: Finish, verts: &[P3], facing: P3, uv: Uv) {
        let e = *self.e;
        let mut w: Vec<P3> = verts
            .iter()
            .map(|v| {
                let q = e.point(v[0], v[2]);
                [q[0], v[1], q[1]]
            })
            .collect();
        let toward = [
            e.dir[0] * facing[0] + e.out[0] * facing[2],
            facing[1],
            e.dir[1] * facing[0] + e.out[1] * facing[2],
        ];
        let sub = |a: P3, b: P3| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
        let Some(mut n) = unit(cross(sub(w[1], w[0]), sub(w[2], w[0]))) else { return };
        if dot(n, toward) < 0.0 {
            w[1..].reverse();
            n = [-n[0], -n[1], -n[2]];
        }
        if f.look.is_none() {
            self.mesh(f).push_face(&w);
            return;
        }
        // Tangente = derecha de quien mira la cara; la v baja.
        let tan = if n[1].abs() < 0.9 { [n[2], 0.0, -n[0]] } else { [-e.dir[0], 0.0, -e.dir[1]] };
        let k = dot(tan, n);
        let Some(tan) = unit([tan[0] - n[0] * k, tan[1] - n[1] * k, tan[2] - n[2] * k]) else { return };
        let up = cross(n, tan);
        let min = |a: P3| w.iter().map(|p| dot(*p, a)).fold(f32::MAX, f32::min);
        let corner = [min(tan), min([-up[0], -up[1], -up[2]])];
        let uvs: Vec<[f32; 2]> = w
            .iter()
            .map(|p| match uv {
                Uv::Metres => [dot(*p, tan), -dot(*p, up)],
                Uv::Fixed(c) => c,
                Uv::Unit { left, width, top, height } => [
                    ((left - ((p[0] - e.a[0]) * e.dir[0] + (p[2] - e.a[1]) * e.dir[1])) / width).clamp(0.0, 1.0),
                    ((top - p[1]) / height).clamp(0.0, 1.0),
                ],
                Uv::Pane { width, height, behind } => {
                    let code = pane_code(width, height, behind);
                    [code[0] + dot(*p, tan) - corner[0], code[1] - dot(*p, up) - corner[1]]
                }
                Uv::Rail { top, height } => [dot(*p, tan), ((top - p[1]) / height).clamp(0.0, 1.0)],
            })
            .collect();
        self.mesh(f).push_textured_face(&w, n, &uvs, [tan[0], tan[1], tan[2], 1.0]);
    }

    /// Rectángulo en un plano, separado `out` de él.
    fn quad(&mut self, f: Finish, pl: Plane, r: Rect, out: f32) {
        let v = [pl.at(r.a.0, r.y.0, out), pl.at(r.a.1, r.y.0, out), pl.at(r.a.1, r.y.1, out), pl.at(r.a.0, r.y.1, out)];
        let uv = if f.look == GLASS.look {
            Uv::Pane { width: r.a.1 - r.a.0, height: r.y.1 - r.y.0, behind: self.behind }
        } else {
            Uv::Metres
        };
        self.face(f, &v, pl.normal(1.0), uv);
    }

    /// Caja sobre un plano, de `o.0` a `o.1`. `miter` alarga cada extremo en
    /// proporción a lo que sobresale, para que las molduras casen en la esquina.
    #[allow(clippy::too_many_arguments)]
    fn block_uv(&mut self, f: Finish, pl: Plane, r: Rect, o: (f32, f32), faces: u8, miter: (f32, f32), uv: Uv) {
        let p = |i: usize, j: usize, k: usize| {
            let out = if k == 0 { o.0 } else { o.1 };
            let y = if j == 0 { r.y.0 } else { r.y.1 };
            let depth = out + if let Plane::Front(d) = pl { d } else { 0.0 };
            // En un rincón, el inglete puede comerse entera una pieza estrecha.
            let (a0, a1) = (r.a.0 - miter.0 * depth, r.a.1 + miter.1 * depth);
            let mid = (a0 + a1) / 2.0;
            pl.at(if i == 0 { a0.min(mid) } else { a1.max(mid) }, y, out)
        };
        let up = [0.0, 1.0, 0.0];
        for (bit, facing, q) in [
            (F, pl.normal(1.0), [p(0, 0, 1), p(1, 0, 1), p(1, 1, 1), p(0, 1, 1)]),
            (K, pl.normal(-1.0), [p(0, 0, 0), p(1, 0, 0), p(1, 1, 0), p(0, 1, 0)]),
            (L, pl.along(-1.0), [p(0, 0, 0), p(0, 0, 1), p(0, 1, 1), p(0, 1, 0)]),
            (R, pl.along(1.0), [p(1, 0, 0), p(1, 0, 1), p(1, 1, 1), p(1, 1, 0)]),
            (T, up, [p(0, 1, 0), p(1, 1, 0), p(1, 1, 1), p(0, 1, 1)]),
            (B, [0.0, -1.0, 0.0], [p(0, 0, 0), p(1, 0, 0), p(1, 0, 1), p(0, 0, 1)]),
        ] {
            if faces & bit != 0 {
                self.face(f, &q, facing, uv);
            }
        }
    }

    fn block(&mut self, f: Finish, pl: Plane, r: Rect, o: (f32, f32), faces: u8) {
        self.block_uv(f, pl, r, o, faces, (0.0, 0.0), Uv::Metres);
    }

    /// Marco plano: el rectángulo `r` menos el hueco `h`.
    fn ring(&mut self, f: Finish, pl: Plane, r: Rect, h: Rect, out: f32) {
        for q in [
            rect(r.a.0, h.a.0, r.y.0, r.y.1),
            rect(h.a.1, r.a.1, r.y.0, r.y.1),
            rect(h.a.0, h.a.1, r.y.0, h.y.0),
            rect(h.a.0, h.a.1, h.y.1, r.y.1),
        ] {
            if q.a.1 - q.a.0 > 0.005 && q.y.1 - q.y.0 > 0.005 {
                self.quad(f, pl, q, out);
            }
        }
    }

    /// Los cuatro cantos de un hueco, desde el plano hasta `depth` hacia dentro.
    fn reveal(&mut self, f: Finish, pl: Plane, h: Rect, depth: f32) {
        let p = |a: f32, y: f32, i: bool| pl.at(a, y, if i { -depth } else { 0.0 });
        let ((a0, a1), (y0, y1)) = (h.a, h.y);
        for (facing, q) in [
            (pl.along(1.0), [p(a0, y0, false), p(a0, y1, false), p(a0, y1, true), p(a0, y0, true)]),
            (pl.along(-1.0), [p(a1, y0, false), p(a1, y1, false), p(a1, y1, true), p(a1, y0, true)]),
            ([0.0, 1.0, 0.0], [p(a0, y0, false), p(a1, y0, false), p(a1, y0, true), p(a0, y0, true)]),
            ([0.0, -1.0, 0.0], [p(a0, y1, false), p(a1, y1, false), p(a1, y1, true), p(a0, y1, true)]),
        ] {
            self.face(f, &q, facing, Uv::Metres);
        }
    }

    /// Cristal con su carpintería: cerco, montantes y travesaño.
    #[allow(clippy::too_many_arguments)]
    fn glazing(&mut self, f: Finish, pl: Plane, h: Rect, depth: f32, lights: u32, transom: Option<f32>, bar: f32) {
        self.quad(GLASS, pl, h, -depth);
        let front = -depth + 0.045;
        let ((a0, a1), (y0, y1)) = (h.a, h.y);
        self.ring(f, pl, h, rect(a0 + bar, a1 - bar, y0 + bar, y1 - bar), front);
        for i in 1..lights {
            let a = a0 + (a1 - a0) * i as f32 / lights as f32;
            self.block(f, pl, around(a, bar, y0 + bar, y1 - bar), (-depth, front), F | L | R);
        }
        if let Some(y) = transom {
            self.quad(f, pl, rect(a0 + bar, a1 - bar, y - bar / 2.0, y + bar / 2.0), front + 0.012);
        }
    }

    /// Ménsula tallada: perfil en voluta extruido a lo ancho.
    fn bracket(&mut self, c: f32, top: f32, out: f32, drop: f32) {
        const W: f32 = 0.16;
        let prof = [
            (0.0, 0.0), (1.0, 0.0), (1.0, 0.24), (0.88, 0.42), (0.66, 0.46), (0.44, 0.52), (0.30, 0.74), (0.20, 1.0), (0.0, 1.0),
        ]
        .map(|(d, y)| (FACE + d * out, top - y * drop));
        for s in [-1.0f32, 1.0] {
            let side = prof.map(|(d, y)| [c + s * W / 2.0, y, d]);
            self.face(STONE, &side, [s, 0.0, 0.0], Uv::Metres);
        }
        for i in 1..prof.len() - 2 {
            let ((d0, y0), (d1, y1)) = (prof[i], prof[i + 1]);
            let q = [[c - W / 2.0, y0, d0], [c + W / 2.0, y0, d0], [c + W / 2.0, y1, d1], [c - W / 2.0, y1, d1]];
            self.face(STONE, &q, [0.0, -(d0 - d1), y0 - y1], Uv::Metres);
        }
    }

    /// Hoja de persiana con la bisagra en `t`. `side` dice a qué lado del
    /// hueco está y `open` va de 0 (cerrada) a 1 (plegada contra el muro).
    fn shutter(&mut self, t: f32, side: f32, y: (f32, f32), w: f32, open: f32) {
        const THICK: f32 = 0.04;
        const STILE: f32 = 0.055;
        let hinge = FACE + 0.09;
        let ang = core::f32::consts::PI * (1.0 - open);
        let (c, s) = (libm::cosf(ang), libm::sinf(ang));
        // Eje de la hoja y normal de su cara buena, en (t, d).
        let (ax, nx) = ([side * c, s], [-side * s, c]);
        let at = |a: f32, y: f32, n: f32| [t + ax[0] * a + nx[0] * n, y, hinge + ax[1] * a + nx[1] * n];
        let (n_out, n_in) = ([nx[0], 0.0, nx[1]], [-nx[0], 0.0, -nx[1]]);
        let flat = Uv::Fixed([0.5, 0.5 / 16.0]);
        let quad = |a: (f32, f32), y: (f32, f32), n: f32| [at(a.0, y.0, n), at(a.1, y.0, n), at(a.1, y.1, n), at(a.0, y.1, n)];
        let (a0, a1) = (0.01, w);
        let (i0, i1) = (a0 + STILE, a1 - STILE);
        let h = THICK / 2.0;
        // Largueros y travesaños por delante, lamas 1,2 cm más adentro.
        for (a, yy) in [
            ((a0, i0), y),
            ((i1, a1), y),
            ((i0, i1), (y.0, y.0 + 0.09)),
            ((i0, i1), (y.1 - 0.07, y.1)),
        ] {
            self.face(self.skin.shutter, &quad(a, yy, h), n_out, flat);
        }
        self.face(self.skin.shutter, &quad((i0, i1), (y.0 + 0.09, y.1 - 0.07), h - 0.012), n_out, Uv::Metres);
        if open < 0.95 {
            self.face(self.skin.shutter, &quad((a0, a1), y, -h), n_in, Uv::Metres);
        }
        let edge = |a: f32| [at(a, y.0, -h), at(a, y.0, h), at(a, y.1, h), at(a, y.1, -h)];
        self.face(self.skin.shutter, &edge(a0), [-ax[0], 0.0, -ax[1]], flat);
        self.face(self.skin.shutter, &edge(a1), [ax[0], 0.0, ax[1]], flat);
        for (yy, v) in [(y.0, -1.0), (y.1, 1.0)] {
            self.face(self.skin.shutter, &[at(a0, yy, -h), at(a1, yy, -h), at(a1, yy, h), at(a0, yy, h)], [0.0, v, 0.0], flat);
        }
    }

    /// Guarnición de piedra de un hueco: jambas, dintel, clave y guardapolvo.
    fn surround(&mut self, h: Rect) {
        let wall = Plane::Front(FACE);
        let ((a0, a1), (y0, y1)) = (h.a, h.y);
        let c = (a0 + a1) / 2.0;
        self.block(STONE, wall, rect(a0 - 0.13, a0, y0, y1), (0.0, 0.05), F | L | R);
        self.block(STONE, wall, rect(a1, a1 + 0.13, y0, y1), (0.0, 0.05), F | L | R);
        self.block(STONE, wall, rect(a0 - 0.13, a1 + 0.13, y1, y1 + 0.22), (0.0, 0.05), F | L | R | B);
        self.block(STONE, wall, rect(a0 - 0.22, a1 + 0.22, y1 + 0.22, y1 + 0.30), (0.0, 0.17), RAISED);
        // Clave: más ancha arriba.
        let key = |s: f32, top: bool, d: f32| {
            let (half, y) = if top { (0.10, y1 + 0.22) } else { (0.07, y1 - 0.02) };
            [c + s * half, y, d]
        };
        let (d0, d1) = (FACE + 0.05, FACE + 0.10);
        self.face(STONE, &[key(-1.0, false, d1), key(1.0, false, d1), key(1.0, true, d1), key(-1.0, true, d1)], [0.0, 0.0, 1.0], Uv::Metres);
        for s in [-1.0f32, 1.0] {
            self.face(STONE, &[key(s, false, d0), key(s, false, d1), key(s, true, d1), key(s, true, d0)], [s, 0.0, 0.0], Uv::Metres);
        }
        self.face(STONE, &[key(-1.0, false, d0), key(1.0, false, d0), key(1.0, false, d1), key(-1.0, false, d1)], [0.0, -1.0, 0.0], Uv::Metres);
    }

    /// Balaustre de cuatro caras con panza.
    fn baluster(&mut self, t: f32, d: f32, y: (f32, f32)) {
        let mid = y.0 + (y.1 - y.0) * 0.38;
        let levels = [(y.0, 0.035), (mid, 0.065), (y.1, 0.03)];
        for w in levels.windows(2) {
            let ((ya, ra), (yb, rb)) = (w[0], w[1]);
            for (dt, dd) in [(1.0f32, 0.0f32), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
                let p = |y: f32, r: f32, s: f32| [t + dt * r + dd * r * s, y, d + dd * r + dt * r * s];
                self.face(STONE, &[p(ya, ra, -1.0), p(ya, ra, 1.0), p(yb, rb, 1.0), p(yb, rb, -1.0)], [dt, 0.0, dd], Uv::Metres);
            }
        }
    }
}

/// Hueco por el que se ve la calle desde dentro.
#[derive(Clone, Copy)]
pub(super) struct Opening {
    pub a: (f32, f32),
    pub y: (f32, f32),
    /// Hasta dónde hay que forrar los cantos, desde el centro del muro.
    pub depth: f32,
    /// Alto que tapa la persiana bajada.
    pub blind: f32,
}

impl Opening {
    /// Con la persiana bajada del todo no hay nada que ver.
    pub(super) fn shut(&self) -> bool {
        self.blind > self.y.1 - self.y.0 - 0.05
    }
}

/// Paño de una planta y tramo.
pub(super) struct Panel {
    pub t0: f32,
    pub t1: f32,
    pub y0: f32,
    pub y1: f32,
    pub floor: u32,
    pub floors: u32,
    /// Alarga los extremos que dan a una esquina (0 entre tramos seguidos).
    pub miter: (f32, f32),
    /// Tiene otro edificio delante a menos de un metro.
    pub hidden: bool,
    /// Lugar del tramo en la arista y cuántos tiene.
    pub index: usize,
    pub count: usize,
    /// Número estable del paño, para variar persianas.
    pub pick: u32,
    pub style: FacadeStyle,
    pub tone: FacadeTone,
    /// Con todo el relieve; si no, de cerca lleva el mismo dibujo que de lejos.
    pub near: bool,
    /// Con una habitación que se pisa detrás: las ventanas se abren por dentro.
    pub lined: bool,
    /// Puerta del edificio (centro, ancho y alto) si cae en esta arista y planta.
    pub door: Option<(f32, f32, f32)>,
}

/// Qué lleva el paño.
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Blank,
    Shop,
    Bay,
    /// Balcón de forja.
    Balcony,
    /// Terraza de piedra sobre el último mirador.
    Terrace,
    Window,
    /// Terraza corrida de bloque moderno.
    Loggia,
    /// Ventana apaisada con persiana enrollable.
    Strip,
    /// Puerta principal: solo el hueco; cerco y hoja van aparte.
    Door,
    /// Portal de medio punto de una casa de pueblo, cerrado.
    Portal,
    /// Cochera de una casa de pueblo, con las dos hojas cerradas.
    Gate,
}

impl Kind {
    /// Hojas de madera cerradas: no hay cristal ni nada que ver detrás.
    fn wooden(self) -> bool {
        matches!(self, Kind::Portal | Kind::Gate)
    }
}

impl Panel {
    fn width(&self) -> f32 {
        self.t1 - self.t0
    }
    fn centre(&self) -> f32 {
        (self.t0 + self.t1) / 2.0
    }
    fn top_floor(&self) -> bool {
        self.floors > 1 && self.floor + 1 == self.floors
    }
    /// Con las persianas cerradas, como casi siempre en un pueblo.
    fn closed(&self) -> bool {
        self.style == FacadeStyle::Pueblo && (self.pick / 7 % 5 < 3 || (self.floor == 0 && self.pick % 4 == 2))
    }
    /// Con las esquinas de sillar, porque el muro es de piedra sin labrar.
    fn quoined(&self) -> bool {
        self.style == FacadeStyle::Pueblo && !self.hidden && matches!(self.tone, FacadeTone::Mamposteria | FacadeTone::MamposteriaGris)
    }
    /// De qué son sus puertas de tablas.
    fn planks(&self) -> Finish {
        PLANKS[match self.pick / 11 % 7 {
            0..4 => 0,
            4 | 5 => 1,
            _ => 2,
        }]
    }
    /// Con persianas: en el bajo, solo las casas de pueblo.
    fn shuttered(&self) -> bool {
        self.floor > 0 || self.style == FacadeStyle::Pueblo
    }
    /// Bajo de poca altura: no cabe el toldo.
    fn low(&self) -> bool {
        self.y1 - self.y0 < 3.7
    }
    fn loggia_at(index: usize) -> bool {
        index % 3 != 2
    }
    fn door_hole(&self) -> Option<Rect> {
        let (c, w, h) = self.door?;
        let (a, b) = ((c - w / 2.0).max(self.t0), (c + w / 2.0).min(self.t1));
        (b - a > 0.02).then(|| rect(a, b, self.y0, self.y0 + h))
    }
    fn kind(&self) -> Kind {
        let modern = self.style == FacadeStyle::Moderna;
        if self.door_hole().is_some() {
            Kind::Door
        } else if self.hidden || self.width() < 2.2 {
            Kind::Blank
        } else if self.style == FacadeStyle::Pueblo {
            // Portal y balcón, uno encima del otro; lo demás, ventanas.
            let middle = self.count > 1 && self.index == self.count / 2;
            match self.floor {
                0 if middle => Kind::Portal,
                0 if self.index == 0 && self.count > 2 && self.width() > 2.9 && self.pick.is_multiple_of(3) => Kind::Gate,
                1 if middle && self.width() > 2.6 && self.pick.is_multiple_of(2) => Kind::Balcony,
                _ => Kind::Window,
            }
        } else if self.floor == 0 {
            if self.count > 1 {
                Kind::Shop
            } else if modern {
                Kind::Strip
            } else {
                Kind::Window
            }
        } else {
            match self.style {
                FacadeStyle::Palma if self.width() < 2.9 => Kind::Window,
                // Visto desde la calle, `t` crece hacia la izquierda.
                FacadeStyle::Palma if self.index % 2 == 1 => Kind::Balcony,
                FacadeStyle::Palma if self.top_floor() => Kind::Terrace,
                FacadeStyle::Palma => Kind::Bay,
                FacadeStyle::Balcones if self.width() < 2.6 || self.top_floor() || self.index % 3 == 1 => Kind::Window,
                FacadeStyle::Balcones => Kind::Balcony,
                FacadeStyle::Moderna if Self::loggia_at(self.index) => Kind::Loggia,
                FacadeStyle::Moderna => Kind::Strip,
                FacadeStyle::Pueblo => Kind::Window,
            }
        }
    }
    /// Hueco del muro. En el mirador, el muro entero queda detrás.
    fn hole(&self) -> Option<Rect> {
        let (c, y0) = (self.centre(), self.y0);
        // Arriba del todo la cornisa baja: las ventanas son más cortas.
        let head = y0 + if self.top_floor() { 2.22 } else { 2.48 };
        match self.kind() {
            Kind::Blank => None,
            Kind::Door => self.door_hole(),
            Kind::Shop => Some(around(c, if self.style == FacadeStyle::Moderna { self.width() - 0.7 } else { 1.95 }, y0 + 0.02, y0 + if self.low() { 2.5 } else { 3.0 })),
            Kind::Loggia => Some(around(c, (self.width() - 0.9).min(2.4), y0 + 0.08, y0 + 2.35)),
            Kind::Strip => Some(around(c, (self.width() - 1.0).min(1.7), y0 + 0.95, y0 + 2.35)),
            Kind::Bay => Some(around(c, BAY_W, y0, self.y1)),
            Kind::Balcony => Some(around(c, 1.1, y0 + 0.08, head)),
            Kind::Terrace => Some(around(c, 1.1, y0 + 0.16, head)),
            Kind::Window => Some(around(c, 1.0, y0 + 0.95, head)),
            Kind::Portal => Some(around(c, 1.5, y0, y0 + 2.6)),
            Kind::Gate => Some(around(c, 2.3, y0, y0 + 2.55)),
        }
    }
    /// Parte del hueco que tapa la persiana enrollable, de 0 a 1.
    fn blind_drop(&self) -> f32 {
        match self.kind() {
            Kind::Strip | Kind::Loggia => [0.14, 0.38, 0.62, 1.0][self.pick as usize % 4],
            _ => 0.0,
        }
    }
    /// Hueco visto desde dentro.
    pub(super) fn inner_opening(&self) -> Option<Opening> {
        let c = self.centre();
        // El paño ligero lleva el cristal por fuera del muro; el otro, metido.
        let depth = if self.near { PANE } else { FACE };
        match self.kind() {
            Kind::Door | Kind::Portal | Kind::Gate => None,
            Kind::Bay => Some(Opening { a: (c - 1.0, c + 1.0), y: (self.y0 + 0.92, self.y0 + 2.8), depth: FACE, blind: 0.0 }),
            kind => self.hole().map(|h| {
                // Escaparate sobre zócalo: el cristal empieza más arriba.
                let sill = if kind == Kind::Shop && self.index.is_multiple_of(2) { h.y.0 + 0.48 } else { h.y.0 };
                Opening { a: h.a, y: (sill, h.y.1), depth, blind: self.blind_drop() * (h.y.1 - h.y.0) }
            }),
        }
    }
    /// Cara de dentro del muro. En las ventanas se queda abierta de suelo a
    /// techo: la cara de fuera no se ve por detrás, así que por ahí se mira a la
    /// calle. Lo que sobra arriba y abajo lo tapa el revestimiento.
    fn back(&self, p: &mut Pen) {
        let runs = match self.inner_opening().filter(|o| self.lined && !o.shut()) {
            Some(o) => vec![((self.t0, o.a.0), (self.miter.0, 0.0)), ((o.a.1, self.t1), (0.0, self.miter.1))],
            None => vec![((self.t0, self.t1), self.miter)],
        };
        for (a, m) in runs {
            p.block_uv(p.skin.wall, Plane::Front(0.0), Rect { a, y: (self.y0, self.y1) }, (-FACE, FACE), K, m, Uv::Metres);
        }
    }
    /// Extremos de una moldura corrida: a los lados del mirador si lo hay.
    fn bands(&self) -> Vec<(Rect, (f32, f32))> {
        let (t0, t1) = (self.t0, self.t1);
        if self.kind() == Kind::Bay {
            let h = around(self.centre(), BAY_W, self.y0, self.y1);
            vec![
                (rect(t0, h.a.0, 0.0, 0.0), (self.miter.0, 0.0)),
                (rect(h.a.1, t1, 0.0, 0.0), (0.0, self.miter.1)),
            ]
        } else {
            vec![(rect(t0, t1, 0.0, 0.0), self.miter)]
        }
    }
}

/// Dibuja el paño en LOD0 (`p0`) y LOD1 (`p1`).
pub(super) fn wall(e: &Edge, s: &Panel, p0: &mut Parts, p1: &mut Parts) {
    let skin = skin(s.style, s.tone);
    let behind = if s.kind() == Kind::Shop { shop_name(s) as u32 + 1 } else { 0 };
    let mut near = Pen { e, parts: p0, skin, behind };
    if s.near {
        masonry(&mut near, s);
        match s.kind() {
            Kind::Blank | Kind::Door => {}
            Kind::Shop => shop(&mut near, s),
            Kind::Bay => bay(&mut near, s),
            Kind::Balcony => balcony(&mut near, s),
            Kind::Terrace => terrace(&mut near, s),
            Kind::Window => window(&mut near, s),
            Kind::Loggia => loggia(&mut near, s),
            Kind::Strip => strip_window(&mut near, s),
            Kind::Portal => portal(&mut near, s),
            Kind::Gate => gate(&mut near, s),
        }
        far(&mut Pen { e, parts: p1, skin, behind }, s, false);
    } else {
        far(&mut near, s, true);
        plain(&mut Pen { e, parts: p1, skin, behind }, s);
    }
}

/// Un paño sin nada detrás: como el LOD1 (`close`) o con lo mínimo.
pub(super) fn outside(e: &Edge, s: &Panel, parts: &mut Parts, close: bool) {
    let behind = if s.kind() == Kind::Shop { shop_name(s) as u32 + 1 } else { 0 };
    let p = &mut Pen { e, parts, skin: skin(s.style, s.tone), behind };
    if s.near && close { far(p, s, false) } else { plain(p, s) }
}

/// Un trozo de muro liso.
pub(super) fn sheet(e: &Edge, parts: &mut Parts, look: (FacadeStyle, FacadeTone), t: (f32, f32), y: (f32, f32)) {
    let p = &mut Pen::new(e, parts, Some(look));
    p.quad(p.skin.wall, Plane::Front(FACE), rect(t.0, t.1, y.0, y.1), 0.0);
}

/// Lo mínimo para paredes secundarias vistas de lejos: muro y huecos planos.
fn plain(p: &mut Pen, s: &Panel) {
    let wall = Plane::Front(FACE);
    let all = rect(s.t0 - s.miter.0 * FACE, s.t1 + s.miter.1 * FACE, s.y0, s.y1);
    let Some(h) = s.hole() else {
        p.quad(p.skin.wall, wall, all, 0.0);
        return;
    };
    if s.kind() == Kind::Door {
        p.ring(p.skin.wall, wall, all, h, 0.0);
        return;
    }
    p.quad(p.skin.wall, wall, all, 0.0);
    p.quad(if s.kind().wooden() { s.planks() } else { GLASS }, wall, h, 0.04);
    if s.closed() && !s.kind().wooden() {
        p.quad(p.skin.shutter, wall, h, 0.05);
    } else if s.shuttered() && matches!(s.kind(), Kind::Window | Kind::Balcony | Kind::Terrace) {
        let w = (h.a.1 - h.a.0) / 2.0;
        for a in [(h.a.0 - w, h.a.0), (h.a.1, h.a.1 + w)] {
            p.quad(p.skin.shutter, wall, Rect { a, y: h.y }, 0.06);
        }
    }
}

/// Muro con su hueco y molduras corridas.
fn masonry(p: &mut Pen, s: &Panel) {
    let base = Plane::Front(0.0);
    let full = rect(s.t0, s.t1, s.y0, s.y1);
    let (l, r) = (s.t0 - s.miter.0 * FACE, s.t1 + s.miter.1 * FACE);
    match s.hole() {
        Some(h) => p.ring(p.skin.wall, base, rect(l, r, s.y0, s.y1), h, FACE),
        None => p.quad(p.skin.wall, base, rect(l, r, s.y0, s.y1), FACE),
    }
    // Fondo, cantos y coronación: se ven cuando cae el paño vecino.
    s.back(p);
    p.block_uv(p.skin.wall, base, full, (-FACE, FACE), L | R | T, s.miter, Uv::Metres);
    let strip = |p: &mut Pen, y: (f32, f32), out: f32, faces: u8| {
        for (r, m) in s.bands() {
            p.block_uv(STONE, base, Rect { y, ..r }, (FACE, FACE + out), faces, m, Uv::Metres);
        }
    };
    if s.floor == 0 && !s.hidden && !matches!(s.kind(), Kind::Shop | Kind::Door | Kind::Portal | Kind::Gate) && s.style != FacadeStyle::Pueblo {
        strip(p, (s.y0, s.y0 + 0.6), 0.06, F | L | R | T);
    }
    if s.style == FacadeStyle::Moderna {
        // Junta de forjado y remate liso.
        if s.top_floor() {
            strip(p, (s.y1 - 0.20, s.y1), 0.22, RAISED);
        } else {
            strip(p, (s.y1 - 0.22, s.y1 - 0.10), 0.03, RAISED);
        }
        return;
    }
    if s.style == FacadeStyle::Pueblo {
        // Sin molduras: solo el canto de piedra bajo el alero.
        quoins(p, s);
        if s.floor + 1 == s.floors {
            strip(p, (s.y1 - 0.16, s.y1), 0.12, RAISED);
        }
        return;
    }
    if !s.top_floor() {
        // Imposta entre plantas.
        strip(p, (s.y1 - 0.20, s.y1 - 0.07), 0.07, F | L | R | B);
        strip(p, (s.y1 - 0.07, s.y1), 0.13, RAISED);
        return;
    }
    // Cornisa: listel, modillones y dos vuelos.
    let y = s.y1;
    strip(p, (y - 0.62, y - 0.54), 0.06, RAISED);
    let n = (s.width() / 0.5).ceil().max(1.0) as u32;
    for i in 0..n {
        let t = s.t0 + s.width() * (i as f32 + 0.5) / n as f32;
        p.block(STONE, base, around(t, 0.15, y - 0.44, y - 0.26), (FACE, FACE + 0.30), F | L | R | B);
    }
    strip(p, (y - 0.26, y - 0.14), 0.38, F | L | R | B);
    strip(p, (y - 0.14, y), 0.50, RAISED);
}

/// Esquinas de sillar: en cada hilada, uno largo o uno corto. Miden lo que las hiladas de la textura, que
/// empiezan a contar en el suelo de la casa, y al doblar la esquina el largo da con el corto.
fn quoins(p: &mut Pen, s: &Panel) {
    const COURSE: f32 = 0.40;
    if !s.quoined() {
        return;
    }
    let (l, r) = (s.t0 - s.miter.0 * FACE, s.t1 + s.miter.1 * FACE);
    let y1 = s.y1 - if s.floor + 1 == s.floors { 0.16 } else { 0.0 };
    // Lo que queda libre hasta el hueco, con sus jambas.
    let room = match s.hole() {
        Some(h) if s.kind() == Kind::Portal => h.a.0 - VOUSSOIR - l,
        Some(h) => h.a.0 - 0.22 - l,
        None => (r - l) / 2.0,
    };
    for (corner, at, dir, odd) in [(s.index == 0, l, 1.0f32, 0), (s.index + 1 == s.count, r, -1.0, 1)] {
        if !corner || room < 0.25 {
            continue;
        }
        let run = |from: f32, to: f32| if dir > 0.0 { (at + from, at + to) } else { (at - to, at - from) };
        let (short, long) = (room.min(0.40), room.min(0.80));
        p.quad(MARES, Plane::Front(FACE), Rect { a: run(0.0, short), y: (s.y0, y1) }, 0.012);
        if long - short < 0.1 {
            continue;
        }
        for k in (s.y0 / COURSE).floor() as i32..(y1 / COURSE).ceil() as i32 {
            let y = ((k as f32 * COURSE).max(s.y0), ((k + 1) as f32 * COURSE).min(y1));
            if k.rem_euclid(2) == odd && y.1 - y.0 > 0.05 {
                p.quad(MARES, Plane::Front(FACE), Rect { a: run(short, long), y }, 0.012);
            }
        }
    }
}

/// Balconera: cristal metido en el muro, carpintería y guarnición.
fn french_window(p: &mut Pen, h: Rect, transom: bool) {
    let wall = Plane::Front(FACE);
    p.reveal(STONE, wall, h, FACE - PANE);
    p.glazing(TIMBER, wall, h, FACE - PANE, 2, transom.then_some(h.y.1 - 0.5), 0.06);
    p.surround(h);
}

/// Jambas y dintel lisos, de piedra apenas saliente.
fn jambs(p: &mut Pen, h: Rect, w: f32) {
    let wall = Plane::Front(FACE);
    let ((a0, a1), (y0, y1)) = (h.a, h.y);
    p.block(STONE, wall, rect(a0 - w, a0, y0, y1), (0.0, 0.03), F | L | R);
    p.block(STONE, wall, rect(a1, a1 + w, y0, y1), (0.0, 0.03), F | L | R);
    p.block(STONE, wall, rect(a0 - w, a1 + w, y1, y1 + w * 1.2), (0.0, 0.03), F | L | R | T | B);
}

/// Dos hojas de tablas cerradas, con sus travesaños.
fn leaves_of_wood(p: &mut Pen, planks: Finish, h: Rect, depth: f32) {
    let wall = Plane::Front(FACE);
    let c = (h.a.0 + h.a.1) / 2.0;
    p.quad(planks, wall, h, -depth);
    for (a, b) in [(h.a.0 + 0.03, c - 0.012), (c + 0.012, h.a.1 - 0.03)] {
        for y in [h.y.0 + 0.10, h.y.0 + 1.05, h.y.0 + 2.0] {
            p.block(planks, wall, rect(a, b, y, y + 0.13), (-depth, -depth + 0.03), F | T | B);
        }
        for t in [a, b - 0.10] {
            p.block(planks, wall, rect(t, t + 0.10, h.y.0 + 0.02, h.y.1), (-depth, -depth + 0.03), F | L | R);
        }
    }
    p.block(IRON_SMOOTH, wall, around(c + 0.10, 0.05, h.y.0 + 1.16, h.y.0 + 1.30), (-depth + 0.03, -depth + 0.07), RAISED);
}

/// Punto `i` de `n` de un arco de medio punto, a `d` del muro.
fn arch(c: f32, spring: f32, r: f32, i: usize, n: usize, d: f32) -> P3 {
    let a = core::f32::consts::PI * i as f32 / n as f32;
    [c + r * libm::cosf(a), spring + r * libm::sinf(a), d]
}

/// Ancho de las dovelas y las jambas del portal.
const VOUSSOIR: f32 = 0.30;

/// Portal de medio punto: dovelas de piedra y dos hojas de madera.
fn portal(p: &mut Pen, s: &Panel) {
    let Some(h) = s.hole() else { return };
    // Impares, que un arco lleva una dovela en la clave.
    const SLICES: usize = 11;
    let (c, r) = (s.centre(), (h.a.1 - h.a.0) / 2.0);
    let spring = h.y.1 - r;
    let depth = FACE - PANE;
    let at = |i: usize, r: f32, d: f32| arch(c, spring, r, i, SLICES, d);
    p.reveal(STONE, Plane::Front(FACE), h, depth);
    leaves_of_wood(p, s.planks(), h, depth);
    for i in 0..SLICES {
        let (a, b) = (at(i, r, FACE), at(i + 1, r, FACE));
        // El muro entre el arco y el hueco cuadrado.
        p.face(p.skin.wall, &[a, b, [b[0], h.y.1, FACE], [a[0], h.y.1, FACE]], [0.0, 0.0, 1.0], Uv::Metres);
        let out = FACE + 0.03;
        p.face(STONE, &[at(i, r, out), at(i + 1, r, out), at(i + 1, r + VOUSSOIR, out), at(i, r + VOUSSOIR, out)], [0.0, 0.0, 1.0], Uv::Metres);
        let mid = [c - (a[0] + b[0]) / 2.0, spring - (a[1] + b[1]) / 2.0, 0.0];
        p.face(STONE, &[at(i, r, PANE), at(i + 1, r, PANE), at(i + 1, r, out), at(i, r, out)], mid, Uv::Metres);
        p.face(STONE, &[at(i, r + VOUSSOIR, FACE), at(i + 1, r + VOUSSOIR, FACE), at(i + 1, r + VOUSSOIR, out), at(i, r + VOUSSOIR, out)], [-mid[0], -mid[1], 0.0], Uv::Metres);
    }
    for a in [(h.a.0 - VOUSSOIR, h.a.0), (h.a.1, h.a.1 + VOUSSOIR)] {
        p.block(STONE, Plane::Front(FACE), Rect { a, y: (h.y.0, spring) }, (0.0, 0.03), F | L | R);
    }
}

/// Cochera: hueco adintelado con dos hojas grandes.
fn gate(p: &mut Pen, s: &Panel) {
    let Some(h) = s.hole() else { return };
    p.reveal(STONE, Plane::Front(FACE), h, FACE - PANE);
    leaves_of_wood(p, s.planks(), h, FACE - PANE);
    jambs(p, h, 0.22);
}

/// Hojas según el paño: abiertas, una entornada o una cerrada.
fn shutters(p: &mut Pen, s: &Panel, h: Rect) {
    let w = (h.a.1 - h.a.0) / 2.0 - 0.005;
    let y = (h.y.0 + 0.03, h.y.1 - 0.02);
    let (a, b) = match s.pick % 4 {
        _ if s.closed() => (0.0, 0.0),
        // En el bajo, a la altura de la cara, nunca a medias.
        _ if s.floor == 0 => (1.0, 1.0),
        0 => (1.0, 1.0),
        1 => (1.0, 0.36),
        2 => (0.0, 1.0),
        _ => (0.42, 1.0),
    };
    p.shutter(h.a.0, -1.0, y, w, a);
    p.shutter(h.a.1, 1.0, y, w, b);
}

fn balcony(p: &mut Pen, s: &Panel) {
    let Some(h) = s.hole() else { return };
    let (c, y0) = (s.centre(), s.y0);
    french_window(p, h, true);
    shutters(p, s, h);
    let wall = Plane::Front(FACE);
    // Losa moldurada sobre dos ménsulas.
    p.block(STONE, wall, around(c, 2.3, y0 - 0.03, y0 + 0.08), (0.0, SLAB_OUT), RAISED);
    p.block(STONE, wall, around(c, 2.18, y0 - 0.12, y0 - 0.03), (0.0, SLAB_OUT - 0.06), F | L | R | B);
    for k in [-0.8f32, 0.8] {
        p.bracket(c + k, y0 - 0.12, 0.66, 0.40);
    }
    railing(p, c, 2.2, y0 + 0.08, SLAB_OUT - 0.06);
}

/// Baranda de forja: paneles recortados y pasamanos macizo.
fn railing(p: &mut Pen, c: f32, w: f32, y: f32, out: f32) {
    let uv = Uv::Rail { top: y + RAIL_H, height: RAIL_H };
    let (t0, t1, d) = (c - w / 2.0, c + w / 2.0, FACE + out);
    let front = [[t0, y, d], [t1, y, d], [t1, y + RAIL_H, d], [t0, y + RAIL_H, d]];
    p.face(IRON, &front, [0.0, 0.0, 1.0], uv);
    for (t, s) in [(t0, -1.0), (t1, 1.0)] {
        let side = [[t, y, FACE], [t, y, d], [t, y + RAIL_H, d], [t, y + RAIL_H, FACE]];
        p.face(IRON, &side, [s, 0.0, 0.0], uv);
    }
    // El borde alto de la textura es hierro macizo.
    let solid = Uv::Fixed([0.5, 0.02]);
    let top = (y + RAIL_H - 0.015, y + RAIL_H + 0.02);
    p.block_uv(IRON, Plane::Front(0.0), rect(t0 - 0.025, t1 + 0.025, top.0, top.1), (d - 0.025, d + 0.025), F | K | T | B | L | R, (0.0, 0.0), solid);
    for t in [t0, t1] {
        p.block_uv(IRON, Plane::Front(0.0), around(t, 0.05, top.0, top.1), (FACE, d - 0.025), L | R | T | B, (0.0, 0.0), solid);
    }
}

/// Mirador: caja de piedra con ventanas de madera en el frente y los lados.
fn bay(p: &mut Pen, s: &Panel) {
    let (c, y0, y1) = (s.centre(), s.y0, s.y1);
    let wall = Plane::Front(FACE);
    let (sill, head) = (y0 + 0.92, y0 + 2.80);
    bay_base(p, c, y0);
    if s.floor == 1 {
        for k in [-0.95f32, 0.95] {
            p.bracket(c + k, y0, 0.52, 0.55);
        }
    }
    // Frente y costados: el mismo dibujo en tres planos.
    let out = FACE + BAY_OUT;
    let front = (Plane::Front(out), around(c, BAY_W, y0, y1), around(c, BAY_W - 0.36, sill, head), 4);
    let side = |sg: f32| (Plane::Side(c + sg * BAY_W / 2.0, sg), rect(FACE, out, y0, y1), rect(FACE + 0.09, out - 0.16, sill, head), 1);
    for (pl, all, hole, lights) in [front, side(-1.0), side(1.0)] {
        p.ring(STONE, pl, all, hole, 0.0);
        p.reveal(STONE, pl, hole, 0.10);
        p.glazing(TIMBER, pl, hole, 0.10, lights, Some(head - 0.48), 0.05);
    }
    // Recuadros del antepecho.
    for k in [-0.5f32, 0.5] {
        p.block(STONE, Plane::Front(out), around(c + k * 1.04, 0.86, y0 + 0.32, y0 + 0.74), (0.0, 0.025), RAISED);
    }
    // Alféizar y moldura sobre las ventanas, en vuelta por los tres lados.
    for (y, o) in [((sill - 0.08, sill), 0.06), ((head + 0.16, head + 0.24), 0.07)] {
        p.block(STONE, wall, around(c, BAY_W + 2.0 * o, y.0, y.1), (0.0, BAY_OUT + o), RAISED);
    }
    p.face(
        STONE,
        &[[c - BAY_W / 2.0, y1, FACE], [c + BAY_W / 2.0, y1, FACE], [c + BAY_W / 2.0, y1, out], [c - BAY_W / 2.0, y1, out]],
        [0.0, 1.0, 0.0],
        Uv::Metres,
    );
}

/// Peana del mirador, en dos vuelos.
fn bay_base(p: &mut Pen, c: f32, y0: f32) {
    let wall = Plane::Front(FACE);
    p.block(STONE, wall, around(c, BAY_W + 0.18, y0, y0 + 0.16), (0.0, BAY_OUT + 0.09), RAISED);
    p.block(STONE, wall, around(c, BAY_W + 0.08, y0 + 0.16, y0 + 0.22), (0.0, BAY_OUT + 0.04), F | L | R | T);
}

/// Última planta: balconera a la terraza que cubre los miradores.
fn terrace(p: &mut Pen, s: &Panel) {
    let Some(h) = s.hole() else { return };
    let (c, y0) = (s.centre(), s.y0);
    french_window(p, h, true);
    shutters(p, s, h);
    let wall = Plane::Front(FACE);
    p.block(STONE, wall, around(c, BAY_W + 0.18, y0, y0 + 0.16), (0.0, BAY_OUT + 0.09), RAISED);
    let (base, cap) = (y0 + 0.16, y0 + 0.92);
    let d = FACE + BAY_OUT - 0.09;
    let edge = BAY_W / 2.0 - 0.09;
    for k in [-1.0f32, 1.0] {
        p.block(STONE, Plane::Front(0.0), around(c + k * edge, 0.18, base, cap), (d - 0.09, d + 0.09), F | K | L | R);
        p.baluster(c + k * edge, FACE + 0.12, (base, cap));
        p.baluster(c + k * edge, FACE + 0.30, (base, cap));
        p.block(STONE, Plane::Front(0.0), around(c + k * edge, 0.20, cap, cap + 0.10), (FACE, d - 0.11), L | R | T | B);
    }
    let n = 9;
    for i in 0..n {
        let t = c - edge + 0.09 + (2.0 * edge - 0.18) * (i as f32 + 0.5) / n as f32;
        p.baluster(t, d, (base, cap));
    }
    p.block(STONE, Plane::Front(0.0), around(c, BAY_W + 0.04, cap, cap + 0.10), (d - 0.11, d + 0.11), F | K | L | R | T | B);
}

fn window(p: &mut Pen, s: &Panel) {
    let Some(h) = s.hole() else { return };
    if s.style == FacadeStyle::Pueblo {
        p.reveal(STONE, Plane::Front(FACE), h, FACE - PANE);
        p.glazing(TIMBER, Plane::Front(FACE), h, FACE - PANE, 2, None, 0.06);
        jambs(p, h, 0.14);
    } else {
        french_window(p, h, false);
    }
    p.block(STONE, Plane::Front(FACE), rect(h.a.0 - 0.18, h.a.1 + 0.18, h.y.0 - 0.10, h.y.0), (0.0, 0.14), RAISED);
    if s.shuttered() {
        shutters(p, s, h);
    }
}

/// Alturas del toldo: arranque, borde y bajo del faldón.
fn awning_y(y0: f32) -> (f32, f32, f32) {
    (y0 + 3.28, y0 + 2.76, y0 + 2.50)
}

/// Bajo comercial: pilastras de piedra, escaparate oscuro y toldo negro.
fn shop(p: &mut Pen, s: &Panel) {
    let Some(h) = s.hole() else { return };
    let (c, y0) = (s.centre(), s.y0);
    let wall = Plane::Front(FACE);
    p.reveal(STONE, wall, h, FACE - PANE);
    let depth = FACE - PANE;
    let transom = h.y.1 - if s.low() { 0.45 } else { 0.65 };
    if s.index.is_multiple_of(2) {
        // Escaparate sobre zócalo.
        let riser = y0 + 0.5;
        p.quad(SHOP_FRAME, wall, rect(h.a.0, h.a.1, h.y.0, riser), -depth + 0.06);
        p.quad(SHOP_FRAME, wall, rect(h.a.0 + 0.12, h.a.1 - 0.12, h.y.0 + 0.1, riser - 0.1), -depth + 0.075);
        p.glazing(SHOP_FRAME, wall, Rect { y: (riser, h.y.1), ..h }, depth, 2, Some(transom), 0.07);
    } else {
        // Puerta acristalada entre dos cristales fijos.
        p.glazing(SHOP_FRAME, wall, h, depth, 1, Some(transom), 0.08);
        for k in [-1.0f32, 1.0] {
            p.block(SHOP_FRAME, wall, around(c + k * 0.48, 0.09, h.y.0, transom), (-depth, -depth + 0.07), F | L | R);
            let fixed = around(c + k * 0.75, 0.40, h.y.0 + 0.08, y0 + 0.5);
            p.quad(SHOP_FRAME, wall, fixed, -depth + 0.045);
        }
        p.quad(SHOP_FRAME, wall, around(c, 0.86, h.y.0 + 0.08, y0 + 0.32), -depth + 0.045);
        p.block(SHOP_FRAME, wall, around(c + 0.36, 0.035, y0 + 0.85, y0 + 1.35), (-depth + 0.06, -depth + 0.10), F | L | R);
    }
    // Basas e impostas de las pilastras.
    for (a, m) in [((s.t0, h.a.0), (s.miter.0, 0.0)), ((h.a.1, s.t1), (0.0, s.miter.1))] {
        for (y, o) in [((y0, y0 + 0.55), 0.06), ((h.y.1 - 0.12, h.y.1), 0.05)] {
            p.block_uv(STONE, Plane::Front(0.0), Rect { a, y }, (FACE, FACE + o), RAISED, m, Uv::Metres);
        }
    }
    let (t0, t1) = ends(s);
    p.block(SHOP_FRAME, wall, Rect { y: sign_y(s), ..rect(t0, t1, 0.0, 0.0) }, (0.0, 0.06), RAISED);
    sign(p, s);
    if !s.low() {
        awning(p, s, true);
    }
}

/// Franja del rótulo: sobre el toldo o, en un bajo de poca altura, sobre el hueco.
fn sign_y(s: &Panel) -> (f32, f32) {
    if s.low() { (s.y0 + 2.60, s.y0 + 2.98) } else { (s.y0 + 3.34, s.y0 + 3.70) }
}

/// Qué local es: seguidos en la fila, para que dos vecinos no sean el mismo.
fn shop_name(s: &Panel) -> usize {
    (s.count * 5 + s.tone as usize * 3 + s.index / 2 * 3) % SIGNS.len()
}

/// Rótulo con el nombre del local, uno cada dos tramos.
fn sign(p: &mut Pen, s: &Panel) {
    if !s.index.is_multiple_of(2) {
        return;
    }
    let y = sign_y(s);
    let (top, height) = (y.1 - 0.02, y.1 - y.0 - 0.04);
    let width = (height * 8.0).min(s.width() - 0.3);
    let c = s.centre();
    let left = c + width / 2.0;
    let d = FACE + 0.066;
    let v = [[c - width / 2.0, top - height, d], [left, top - height, d], [left, top, d], [c - width / 2.0, top, d]];
    p.face(SIGNS[shop_name(s)], &v, [0.0, 0.0, 1.0], Uv::Unit { left, width, top, height });
}

/// Persiana enrollable bajada una parte del hueco.
fn blind(p: &mut Pen, s: &Panel, h: Rect) {
    let drop = s.blind_drop() * (h.y.1 - h.y.0);
    let wall = Plane::Front(FACE);
    let low = h.y.1 - drop;
    p.quad(ROLLER, wall, Rect { y: (low, h.y.1), ..h }, PANE - FACE + 0.09);
    p.quad(ALUMINIUM, wall, Rect { y: (low, low + 0.05), ..h }, PANE - FACE + 0.10);
}

/// Terraza corrida: losa, antepecho de obra o baranda y puerta corredera.
fn loggia(p: &mut Pen, s: &Panel) {
    let Some(h) = s.hole() else { return };
    let wall = Plane::Front(FACE);
    let y0 = s.y0;
    p.reveal(p.skin.wall, wall, h, FACE - PANE);
    p.glazing(ALUMINIUM, wall, h, FACE - PANE, 2, None, 0.07);
    blind(p, s, h);
    let (open, r) = loggia_ends(s);
    let sides = if open.0 { L } else { 0 } | if open.1 { R } else { 0 };
    p.block(p.skin.wall, wall, Rect { y: (y0 - 0.12, y0 + 0.08), ..r }, (0.0, LOGGIA_OUT), F | T | B | sides);
    let (y, d) = (y0 + 0.08, FACE + LOGGIA_OUT - 0.08);
    let base = Plane::Front(0.0);
    if p.skin.solid_rail {
        p.block(p.skin.wall, base, Rect { y: (y, y + 0.86), ..r }, (d - 0.06, d + 0.06), F | K | sides);
        p.block(STONE, base, Rect { y: (y + 0.86, y + 0.93), ..r }, (d - 0.09, d + 0.09), F | K | T | B | sides);
    } else {
        let uv = Uv::Rail { top: y + RAIL_H, height: RAIL_H };
        let front = [[r.a.0, y, d], [r.a.1, y, d], [r.a.1, y + RAIL_H, d], [r.a.0, y + RAIL_H, d]];
        p.face(IRON, &front, [0.0, 0.0, 1.0], uv);
        let solid = Uv::Fixed([0.5, 0.02]);
        p.block_uv(IRON, base, Rect { y: (y + RAIL_H - 0.02, y + RAIL_H + 0.03), ..r }, (d - 0.03, d + 0.03), F | K | T | B | sides, (0.0, 0.0), solid);
    }
    // Cierre lateral de la terraza: tabique bajo de obra.
    for (is_open, t, k) in [(open.0, r.a.0, 1.0f32), (open.1, r.a.1, -1.0)] {
        if is_open {
            let a = if k > 0.0 { (t, t + 0.10) } else { (t - 0.10, t) };
            p.block(p.skin.wall, base, Rect { a, y: (y, y + 0.93) }, (FACE, d - 0.06), L | R | T);
        }
    }
}

/// Qué lados de la terraza quedan al aire y cuánto ocupa a lo largo.
fn loggia_ends(s: &Panel) -> ((bool, bool), Rect) {
    let first = s.index == 0 || !Panel::loggia_at(s.index - 1);
    let last = s.index + 1 == s.count || !Panel::loggia_at(s.index + 1);
    ((first, last), rect(s.t0 + if first { 0.15 } else { 0.0 }, s.t1 - if last { 0.15 } else { 0.0 }, 0.0, 0.0))
}

fn strip_window(p: &mut Pen, s: &Panel) {
    let Some(h) = s.hole() else { return };
    let wall = Plane::Front(FACE);
    p.reveal(p.skin.wall, wall, h, FACE - PANE);
    p.glazing(ALUMINIUM, wall, h, FACE - PANE, 2, None, 0.06);
    blind(p, s, h);
    p.block(STONE, wall, rect(h.a.0 - 0.06, h.a.1 + 0.06, h.y.0 - 0.06, h.y.0), (0.0, 0.09), RAISED);
}

/// Extremos de lo que corre entre tramos: solo se retira en las esquinas.
fn ends(s: &Panel) -> (f32, f32) {
    (
        s.t0 + if s.index == 0 { 0.12 } else { 0.0 },
        s.t1 - if s.index + 1 == s.count { 0.12 } else { 0.0 },
    )
}

/// Toldo inclinado con faldón, corrido entre tramos.
fn awning(p: &mut Pen, s: &Panel, underside: bool) {
    let (high, low, hem) = awning_y(s.y0);
    let (d0, d1) = (FACE + 0.02, FACE + AWNING_OUT);
    let ends = ends(s);
    let slope = |dy: f32| [[ends.0, high + dy, d0], [ends.1, high + dy, d0], [ends.1, low + dy, d1], [ends.0, low + dy, d1]];
    let skirt = |d: f32| [[ends.0, hem, d], [ends.1, hem, d], [ends.1, low, d], [ends.0, low, d]];
    p.face(p.skin.awning, &slope(0.0), [0.0, 1.0, 0.0], Uv::Metres);
    p.face(p.skin.awning, &skirt(d1), [0.0, 0.0, 1.0], Uv::Metres);
    if underside {
        p.face(p.skin.awning, &slope(-0.02), [0.0, -1.0, 0.0], Uv::Metres);
        p.face(p.skin.awning, &skirt(d1 - 0.02), [0.0, 0.0, -1.0], Uv::Metres);
        // Brazos de hierro bajo la lona.
        for t in [ends.0 + 0.05, ends.1 - 0.05] {
            for f in [-1.0f32, 1.0] {
                let arm = [[t, high - 0.05, d0], [t, high - 0.10, d0], [t, low - 0.07, d1 - 0.03], [t, low - 0.02, d1 - 0.03]];
                p.face(SHOP_FRAME, &arm, [f, 0.0, 0.0], Uv::Metres);
            }
        }
    }
}

/// LOD1: los mismos bultos y materiales, sin relieve menudo. `open` abre las
/// ventanas por dentro; a la distancia del LOD1 no hay interior que las necesite.
fn far(p: &mut Pen, s: &Panel, open: bool) {
    let base = Plane::Front(0.0);
    let wall = Plane::Front(FACE);
    let (c, y0, y1) = (s.centre(), s.y0, s.y1);
    let m = s.miter;
    let all = rect(s.t0, s.t1, y0, y1);
    if let (Kind::Door, Some(h)) = (s.kind(), s.hole()) {
        p.ring(p.skin.wall, base, all, h, FACE);
    } else if open {
        p.block_uv(p.skin.wall, base, all, (-FACE, FACE), F, m, Uv::Metres);
        s.back(p);
    } else {
        p.block_uv(p.skin.wall, base, all, (-FACE, FACE), F | K, m, Uv::Metres);
    }
    if s.style == FacadeStyle::Moderna {
        if s.top_floor() {
            p.block_uv(STONE, base, Rect { y: (y1 - 0.20, y1), ..all }, (FACE, FACE + 0.22), RAISED, m, Uv::Metres);
        }
    } else if s.style == FacadeStyle::Pueblo {
        quoins(p, s);
        if s.floor + 1 == s.floors {
            p.block_uv(STONE, base, Rect { y: (y1 - 0.16, y1), ..all }, (FACE, FACE + 0.12), RAISED, m, Uv::Metres);
        }
    } else if s.top_floor() {
        p.block_uv(STONE, base, Rect { y: (y1 - 0.26, y1), ..all }, (FACE, FACE + 0.44), RAISED, m, Uv::Metres);
    } else {
        p.block_uv(STONE, base, Rect { y: (y1 - 0.18, y1), ..all }, (FACE, FACE + 0.10), F | T | B, m, Uv::Metres);
    }
    let Some(h) = s.hole() else { return };
    let leaves = |p: &mut Pen| {
        let w = (h.a.1 - h.a.0) / 2.0;
        for a in [(h.a.0 - w, h.a.0), (h.a.1, h.a.1 + w)] {
            p.quad(p.skin.shutter, wall, Rect { a, y: h.y }, 0.06);
        }
    };
    let panes = |p: &mut Pen| {
        if s.closed() {
            p.quad(p.skin.shutter, wall, h, 0.05);
            return;
        }
        p.quad(GLASS, wall, h, 0.03);
        if s.shuttered() {
            leaves(p);
        }
    };
    match s.kind() {
        Kind::Blank | Kind::Door => {}
        Kind::Shop => {
            // Marco y antepecho en un solo plano, con la luna encima.
            p.quad(SHOP_FRAME, wall, h, 0.03);
            let riser = if s.index.is_multiple_of(2) { h.y.0 + 0.5 } else { h.y.0 + 0.10 };
            p.quad(GLASS, wall, rect(h.a.0 + 0.07, h.a.1 - 0.07, riser, h.y.1 - 0.07), 0.035);
            sign(p, s);
            if !s.low() {
                awning(p, s, false);
            }
        }
        Kind::Strip | Kind::Loggia => {
            let mid = h.y.1 - s.blind_drop() * (h.y.1 - h.y.0);
            p.quad(ROLLER, wall, Rect { y: (mid, h.y.1), ..h }, 0.03);
            if mid - h.y.0 > 0.01 {
                p.quad(GLASS, wall, Rect { y: (h.y.0, mid), ..h }, 0.03);
            }
            if s.kind() == Kind::Loggia {
                let r = loggia_ends(s).1;
                let (y, d) = (y0 + 0.08, FACE + LOGGIA_OUT - 0.08);
                p.block(p.skin.wall, wall, Rect { y: (y0 - 0.12, y0 + 0.08), ..r }, (0.0, LOGGIA_OUT), RAISED);
                if p.skin.solid_rail {
                    p.block(p.skin.wall, base, Rect { y: (y, y + 0.93), ..r }, (d - 0.06, d + 0.06), F | K | L | R | T);
                } else {
                    let uv = Uv::Rail { top: y + RAIL_H, height: RAIL_H };
                    p.block_uv(IRON, base, Rect { y: (y, y + RAIL_H), ..r }, (FACE, d), F | L | R, (0.0, 0.0), uv);
                }
            }
        }
        Kind::Bay => {
            let box_ = around(c, BAY_W, y0, y1);
            p.block(STONE, wall, box_, (0.0, BAY_OUT), RAISED);
            let y = (y0 + 0.92, y0 + 2.8);
            p.quad(GLASS, Plane::Front(FACE + BAY_OUT), Rect { y, ..around(c, BAY_W - 0.36, 0.0, 0.0) }, 0.02);
            for k in [-1.0f32, 1.0] {
                p.quad(GLASS, Plane::Side(c + k * BAY_W / 2.0, k), rect(FACE + 0.09, FACE + BAY_OUT - 0.16, y.0, y.1), 0.02);
            }
            p.block(STONE, wall, around(c, BAY_W + 0.18, y0, y0 + 0.18), (0.0, BAY_OUT + 0.09), F | L | R | T);
        }
        Kind::Balcony => {
            panes(p);
            p.block(STONE, wall, around(c, 2.3, y0 - 0.1, y0 + 0.08), (0.0, SLAB_OUT), RAISED);
            let (y, d) = (y0 + 0.08, FACE + SLAB_OUT - 0.06);
            let uv = Uv::Rail { top: y + RAIL_H, height: RAIL_H };
            p.block_uv(IRON, base, around(c, 2.2, y, y + RAIL_H), (FACE, d), F | L | R, (0.0, 0.0), uv);
        }
        Kind::Terrace => {
            p.quad(GLASS, wall, h, 0.03);
            leaves(p);
            p.block(STONE, wall, around(c, BAY_W + 0.1, y0, y0 + 1.02), (BAY_OUT - 0.15, BAY_OUT + 0.02), F | K | L | R | T);
        }
        Kind::Window => {
            panes(p);
            if s.quoined() {
                p.quad(STONE, wall, rect(h.a.0 - 0.14, h.a.1 + 0.14, h.y.1, h.y.1 + 0.17), 0.03);
            }
            if s.style == FacadeStyle::Pueblo {
                p.block(STONE, wall, rect(h.a.0 - 0.18, h.a.1 + 0.18, h.y.0 - 0.10, h.y.0), (0.0, 0.14), F | T);
            }
        }
        Kind::Portal => {
            const SLICES: usize = 7;
            let r = (h.a.1 - h.a.0) / 2.0;
            let spring = h.y.1 - r;
            let at = |i: usize, r: f32, out: f32| arch(c, spring, r, i, SLICES, FACE + out);
            let mut leaf = vec![[h.a.0, y0, FACE + 0.02], [h.a.1, y0, FACE + 0.02]];
            leaf.extend((0..=SLICES).map(|i| at(i, r, 0.02)));
            p.face(s.planks(), &leaf, [0.0, 0.0, 1.0], Uv::Metres);
            for i in 0..SLICES {
                let q = [at(i, r, 0.03), at(i + 1, r, 0.03), at(i + 1, r + VOUSSOIR, 0.03), at(i, r + VOUSSOIR, 0.03)];
                p.face(STONE, &q, [0.0, 0.0, 1.0], Uv::Metres);
            }
            for a in [(h.a.0 - VOUSSOIR, h.a.0), (h.a.1, h.a.1 + VOUSSOIR)] {
                p.quad(STONE, wall, Rect { a, y: (y0, spring) }, 0.03);
            }
            p.quad(SHOP_FRAME, wall, around(c, 0.03, y0, h.y.1), 0.025);
        }
        Kind::Gate => {
            p.quad(s.planks(), wall, h, 0.02);
            p.ring(STONE, wall, rect(h.a.0 - 0.22, h.a.1 + 0.22, y0, h.y.1 + 0.26), h, 0.03);
            p.quad(SHOP_FRAME, wall, around(c, 0.03, y0, h.y.1), 0.025);
        }
    }
}

/// Remate de azotea sobre un tramo: balaustrada si es alto, pretil si es bajo.
/// Ocupa lo mismo que el peto normal, que es lo que marca su colisión.
#[allow(clippy::too_many_arguments)]
pub(super) fn parapet(e: &Edge, parts: &mut Parts, look: (FacadeStyle, FacadeTone), t: (f32, f32), y: f32, h: f32, cap: bool, miter: (f32, f32), near: bool, thin: bool) {
    let p = &mut Pen::new(e, parts, Some(look));
    if thin {
        let all = rect(t.0, t.1, y, y + h + if cap { 0.13 } else { 0.0 });
        p.block_uv(p.skin.wall, Plane::Front(0.0), all, (-0.14, 0.14), F | K | T, miter, Uv::Metres);
        return;
    }
    let near = near && look.0 != FacadeStyle::Moderna;
    let base = Plane::Front(0.0);
    let full = rect(t.0, t.1, y, y + h);
    let sides = F | K | L | R;
    let topped = if cap { h } else { h - 0.10 };
    if cap && near {
        p.block_uv(STONE, base, Rect { y: (y, y + 0.16), ..full }, (-0.14, 0.14), sides | T, miter, Uv::Metres);
        for (c, w) in [(t.0 + 0.13, 0.26), (t.1 - 0.13, 0.26)] {
            p.block(STONE, base, around(c, w, y + 0.16, y + h), (-0.13, 0.13), sides);
        }
        let (a, b) = (t.0 + 0.26, t.1 - 0.26);
        let n = ((b - a) / 0.21).round().max(1.0) as u32;
        for i in 0..n {
            p.baluster(a + (b - a) * (i as f32 + 0.5) / n as f32, 0.0, (y + 0.16, y + h));
        }
    } else {
        p.block_uv(p.skin.wall, base, Rect { y: (y, y + topped), ..full }, (-0.14, 0.14), sides, miter, Uv::Metres);
    }
    p.block_uv(STONE, base, Rect { y: (y + topped, y + h + if cap { 0.13 } else { 0.0 }), ..full }, (-0.18, 0.18), sides | T | B, miter, Uv::Metres);
}

/// Paño suelto, para edificios de la plaza que no salen del Catastro.
#[derive(Debug, Clone, Copy)]
pub struct Module {
    pub style: FacadeStyle,
    pub tone: FacadeTone,
    pub width: f32,
    pub height: f32,
    pub floor: u32,
    pub floors: u32,
    pub index: usize,
    pub count: usize,
    pub pick: u32,
    pub miter: (f32, f32),
}

/// Alto del peto que [`module`] añade sobre la última planta.
pub const PARAPET_H: f32 = 0.85;

/// Mallas de un paño, de cerca y de lejos, con su color lineal. El centro de
/// la base está en el origen, la calle queda hacia +Z y la cara del muro a
/// `WALL_T / 2`.
pub fn module(m: &Module) -> [Vec<(Mesh, [f32; 4])>; 2] {
    let e = Edge { a: [m.width / 2.0, 0.0], dir: [-1.0, 0.0], out: [0.0, 1.0], len: m.width, clip: None };
    let panel = Panel {
        t0: 0.0,
        t1: m.width,
        y0: 0.0,
        y1: m.height,
        floor: m.floor,
        floors: m.floors,
        miter: m.miter,
        hidden: false,
        index: m.index,
        count: m.count,
        pick: m.pick,
        style: m.style,
        tone: m.tone,
        near: true,
        lined: false,
        door: None,
    };
    let (mut near, mut far) = (Parts::default(), Parts::default());
    wall(&e, &panel, &mut near, &mut far);
    if panel.top_floor() {
        for (parts, close) in [(&mut near, true), (&mut far, false)] {
            parapet(&e, parts, (m.style, m.tone), (0.0, m.width), m.height, PARAPET_H, true, m.miter, close, false);
        }
    }
    [near, far].map(|p| p.0.into_iter().map(|(mesh, color, _)| (mesh, color)).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::building::Output;
    use crate::imported::{edges_of, generate};
    use city_proto::{ImportedBuilding, ManifestSize, ManifestSource, ParcelManifest};

    const DIGESTS: [u64; 5] = [0x8ea6a0c5de492a96, 0x0531868a101a9ffa, 0xcba6ef63a5d52912, 0x15f1d6cd85469b10, 0x340d0bfea936cc16];

    /// Una casa de pueblo tiene portal, ninguna tienda y nada que estorbe al pasar.
    #[test]
    fn village_houses_have_a_doorway_and_no_shops() {
        let (mut doors, mut gates) = (0, 0);
        for pick in 0..12 {
            for (floor, index) in (0..2).flat_map(|f| (0..4).map(move |i| (f, i))) {
                let m = Module { style: FacadeStyle::Pueblo, tone: FacadeTone::Sillar, width: 3.4, height: 3.3, floor, floors: 2, index, count: 4, pick, miter: (0.0, 0.0) };
                let [near, far] = module(&m);
                for (mesh, _) in near.iter().chain(&far) {
                    assert!(!mesh.look.is_some_and(|l| l.name.starts_with("palma_rotulo_") || l.name.starts_with("palma_toldo")), "una tienda");
                    let out = mesh.positions.iter().map(|p| p[2]).fold(0.0, f32::max);
                    assert!(floor > 0 || out < FACE + 0.20, "algo sobresale {out:.2} m");
                }
                let glass = near.iter().any(|(m, _)| m.look == GLASS.look);
                if floor == 0 && !glass {
                    if index == 2 { doors += 1 } else { gates += 1 }
                }
                // De lejos se ve lo mismo: el cristal o, con las persianas cerradas, las persianas.
                let far_glass = far.iter().any(|(m, _)| m.look == GLASS.look);
                let shut = |parts: &[(Mesh, [f32; 4])]| {
                    let leaves = parts.iter().filter(|(m, _)| m.look.is_some_and(|l| l.name.starts_with("palma_persiana")));
                    leaves.flat_map(|(m, _)| &m.positions).all(|p| p[0].abs() < 0.56)
                };
                assert!(!glass || (far_glass != shut(&far) && shut(&near) == shut(&far)), "de lejos no se ve lo mismo");
                // El dintel de un arco mira hacia abajo y hacia el centro: lo de dentro del hueco no da la espalda.
                for (mesh, _) in &near {
                    for (p, n) in mesh.positions.iter().zip(&mesh.normals) {
                        let inside = floor == 0 && index == 2 && p[1] > 1.9 && p[1] < 2.55 && p[2] < FACE - 0.1 && p[0].abs() < 0.74;
                        assert!(!inside || n[2] > 0.5 || n[0] * p[0] <= 1e-3, "cara del revés en {p:?}: {n:?}");
                    }
                }
            }
        }
        assert_eq!(doors, 12);
        assert_eq!(gates, 4);
    }

    /// Las esquinas de sillar no tapan ningún hueco y casan con las hiladas.
    #[test]
    fn rubble_houses_have_ashlar_corners() {
        for (tone, count) in [(FacadeTone::Mamposteria, 1), (FacadeTone::MamposteriaGris, 3), (FacadeTone::Ocre, 3)] {
            for (floor, index, pick) in (0..2).flat_map(|f| (0..count).flat_map(move |i| (0..12).map(move |p| (f, i, p)))) {
                let m = Module { style: FacadeStyle::Pueblo, tone, width: 3.4, height: 3.3, floor, floors: 2, index, count, pick, miter: (0.0, 0.0) };
                for parts in module(&m) {
                    let blocks: Vec<P3> = parts.iter().filter(|(m, _)| m.look == MARES.look).flat_map(|(m, _)| m.positions.clone()).collect();
                    let corner = tone != FacadeTone::Ocre && (index == 0 || index + 1 == count);
                    assert_eq!(!blocks.is_empty(), corner, "{tone:?} {floor} {index}");
                    assert!(blocks.iter().all(|p| p[0].abs() > 0.5 && p[1] <= 3.3 + 1e-3 && p[1] >= 0.0), "tapa el hueco");
                }
            }
        }
    }

    /// Una manzana inventada con un poco de todo.
    fn parcel() -> (u64, Vec<ImportedBuilding>) {
        let text = include_str!("../../tests/data/fachadas.toml");
        match ParcelManifest::from_toml(text).unwrap().source {
            ManifestSource::Imported { seed, buildings, .. } => (seed, buildings),
            other => panic!("{other:?}"),
        }
    }

    fn both() -> (Output, Output) {
        let (seed, buildings) = parcel();
        assert!(buildings.iter().any(|b| b.facade.is_some()), "la parcela ya no lleva fachada de detalle");
        let plain: Vec<_> = buildings.iter().cloned().map(|b| ImportedBuilding { facade: None, ..b }).collect();
        (generate(seed, 18, &buildings), generate(seed, 18, &plain))
    }

    fn meshes(out: &Output, scene: usize) -> impl Iterator<Item = (&str, &Mesh)> {
        out.scenes[scene].iter().flat_map(|n| n.mesh.iter().chain(n.colored.iter().map(|c| &c.0)).map(|m| (n.name.as_str(), m)))
    }

    #[test]
    fn detail_changes_neither_structure_nor_collision() {
        let (detail, plain) = both();
        assert_eq!(detail.nodes, plain.nodes);
        assert_eq!(detail.portals, plain.portals);
        assert_eq!(detail.scenes[4], plain.scenes[4]);
        let names = |o: &Output, s: usize| o.scenes[s].iter().map(|n| n.name.clone()).collect::<Vec<_>>();
        for s in 0..2 {
            assert_eq!(names(&detail, s), names(&plain, s));
        }
    }

    /// Sin el campo `facade` la salida es la de siempre, byte a byte. Los
    /// valores se sacaron con el generador v18; si cambia a propósito, hay que subir `IMPORTED_GENERATOR_VERSION` y rehacerlos. La
    /// etiqueta se queda en v12 para seguir comparando con aquella geometría;
    /// el interior es el de la v18 y su colisión, la de la v17.
    #[test]
    fn plain_output_is_untouched() {
        let (_, plain) = both();
        let digests = plain.scenes.each_ref().map(|s| xxhash_rust::xxh64::xxh64(&crate::glb::write(s, "city_procgen importado v12 seed=28608"), 0));
        assert_eq!(digests, DIGESTS);
    }

    #[test]
    fn triangles_stay_in_budget() {
        // Los límites del validador, en todas las parcelas de todas las ciudades instaladas.
        let mut over = Vec::new();
        let mut seen = 0;
        // Una ciudad puede no tener parcelas: solo modelos.
        let parcels = |city: String| std::fs::read_dir(city_proto::city::cities_dir().join(city).join("parcels")).into_iter().flatten().flatten();
        for entry in city_proto::city::installed().into_iter().flat_map(parcels) {
            let name = entry.path().display().to_string();
            let text = std::fs::read_to_string(entry.path().join("manifest.toml")).unwrap();
            let manifest = ParcelManifest::from_toml(&text).unwrap();
            // Documento 04 §2.1 y §2.2: exterior y, con el mismo límite, interior.
            let area = match manifest.size {
                ManifestSize::S16 => 1,
                ManifestSize::S32 => 4,
                ManifestSize::S64 => 16,
            };
            let ManifestSource::Imported { seed, generator_version, buildings, .. } = manifest.source else { continue };
            let out = generate(seed, generator_version, &buildings);
            let count = |s: usize| meshes(&out, s).map(|(_, m)| m.triangles()).sum::<usize>();
            println!("{name}: {} {} {}", count(0), count(1), count(3));
            for (s, limit) in [(0, 6_250 * area), (1, 1_875 * area), (3, 6_250 * area)] {
                if count(s) > limit {
                    over.push(format!("{name}, escena {s}: {}", count(s)));
                }
            }
            seen += 1;
        }
        assert!(seen >= 3, "{seen} parcelas");
        assert!(over.is_empty(), "{over:?}");
    }

    #[test]
    fn textured_parts_carry_exact_uvs_and_tangents() {
        let (detail, _) = both();
        for scene in 0..2 {
            let mut names = std::collections::BTreeSet::new();
            let mut prims = 0;
            for (node, m) in meshes(&detail, scene).filter(|(_, m)| !m.indices.is_empty()) {
                let Some(look) = m.look else {
                    assert!(m.uvs.is_empty() && m.tangents.is_empty(), "{node}: textura en una malla lisa");
                    continue;
                };
                names.insert(look.name);
                prims += 1;
                assert_eq!(m.uvs.len(), m.positions.len(), "{node} {}", look.name);
                assert_eq!(m.tangents.len(), m.positions.len(), "{node} {}", look.name);
                for t in m.indices.chunks(3) {
                    let [a, b, c] = [t[0], t[1], t[2]].map(|i| m.positions[i as usize]);
                    let sub = |p: P3, q: P3| [p[0] - q[0], p[1] - q[1], p[2] - q[2]];
                    let (i, n) = (t[0] as usize, m.normals[t[0] as usize]);
                    if let Some(face) = unit(cross(sub(b, a), sub(c, a))) {
                        assert!(dot(face, n) > 0.99, "{node} {}: cara del revés", look.name);
                    }
                    let tan = [m.tangents[i][0], m.tangents[i][1], m.tangents[i][2]];
                    assert!((dot(tan, tan) - 1.0).abs() < 1e-3 && dot(tan, n).abs() < 1e-3);
                    // La u avanza un metro por metro en el sentido de la tangente.
                    let uv = |k: u32| m.uvs[k as usize];
                    if uv(t[0]) != uv(t[1]) && !look.name.starts_with("palma_rotulo_") {
                        assert!((uv(t[1])[0] - uv(t[0])[0] - dot(sub(b, a), tan)).abs() < 1e-3, "{node} {}", look.name);
                    }
                }
            }
            let glb = crate::glb::write(&detail.scenes[scene], "t");
            let json = String::from_utf8_lossy(&glb).into_owned();
            assert_eq!(json.matches("\"TEXCOORD_0\"").count(), prims);
            assert_eq!(json.matches("\"TANGENT\"").count(), prims);
            for name in &names {
                assert_eq!(json.matches(&format!("\"name\":\"{name}\"")).count(), 1, "{name}");
            }
            if scene == 0 {
                for name in ["palma_cristal", "palma_hierro", "palma_madera", "palma_persiana", "palma_piedra", "palma_sillar", "palma_toldo"] {
                    assert!(names.contains(name), "falta {name}");
                }
                assert!(names.iter().any(|n| n.starts_with("palma_rotulo_")), "ningún rótulo");
            }
        }
    }

    /// Lo que lee el dibujo del cristal: medida del hueco, tienda y la
    /// esquina de arriba a la izquierda en (1, 1).
    #[test]
    fn panes_tell_their_size_and_what_is_behind() {
        let (detail, _) = both();
        let (mut homes, mut shops) = (0, 0);
        for (node, m) in (0..2).flat_map(|s| meshes(&detail, s)).filter(|(_, m)| m.look == GLASS.look) {
            for q in m.uvs.chunks(4) {
                let at = |i: usize| (q.iter().map(|t| t[i]).fold(f32::MAX, f32::min), q.iter().map(|t| t[i]).fold(f32::MIN, f32::max));
                let ((u0, u1), (v0, v1)) = (at(0), at(1));
                let (width, code) = ((u0 / 32.0).floor(), (v0 / 32.0).floor());
                let (tall, behind) = ((code / 16.0).floor(), code % 16.0);
                assert!((u1 - u0 - width * 0.1).abs() < 0.06 && (v1 - v0 - tall * 0.1).abs() < 0.06, "{node}: {q:?}");
                assert!((u0 % 32.0 - 1.0).abs() < 0.01 && (v0 % 32.0 - 1.0).abs() < 0.01, "{node}: {q:?}");
                assert!(behind as usize <= SIGNS.len());
                if behind == 0.0 { homes += 1 } else { shops += 1 }
            }
        }
        assert!(homes > 20 && shops > 4, "{homes} casas, {shops} tiendas");
    }

    /// Desde la habitación, ni el muro ni el revestimiento tapan la ventana.
    #[test]
    fn windows_can_be_seen_through_from_inside() {
        // Del centro del muro a la habitación, pasado el revestimiento.
        const ROOM: f32 = 0.23;
        let (detail, _) = both();
        let edges: Vec<_> = parcel().1.iter().flat_map(|b| edges_of(&b.polygon)).collect();
        let sub = |p: P3, q: P3| [p[0] - q[0], p[1] - q[1], p[2] - q[2]];
        // De dentro solo cuenta el revestimiento, que es lo único con luz propia:
        // delante de una ventana puede haber un mueble.
        let lining = detail.scenes[3].iter().flat_map(|n| &n.colored).filter(|c| c.2 > 0.0).map(|c| &c.0);
        let all: Vec<[P3; 3]> = meshes(&detail, 0)
            .map(|(_, m)| m)
            .chain(lining)
            .flat_map(|m| m.indices.chunks(3).map(|t| [t[0], t[1], t[2]].map(|i| m.positions[i as usize])).collect::<Vec<_>>())
            .collect();
        let glass = lin(crate::imported::WINDOW_GLASS);
        let mut windows = 0;
        for m in detail.scenes[3].iter().flat_map(|n| &n.colored).filter(|c| c.1 == glass).map(|c| &c.0) {
            for q in m.positions.chunks(4) {
                let at = |k: f32| [0, 1, 2].map(|i| q[0][i] * (1.0 - k) + q[2][i] * k);
                let n = unit(cross(sub(q[1], q[0]), sub(q[2], q[0]))).unwrap();
                // Fuera del parteluz: del cuarto de la luna hacia la calle.
                let (eye, way) = (at(0.25), [-n[0], -n[1], -n[2]]);
                // El revestimiento está siempre a la misma distancia del muro.
                let wall = edges.iter().filter(|e| e.out[0] * way[0] + e.out[1] * way[2] > 0.999).map(|e| (eye[0] - e.a[0]) * e.out[0] + (eye[2] - e.a[1]) * e.out[1]).min_by(|a, b| a.abs().total_cmp(&b.abs())).unwrap();
                let room = wall + ROOM;
                let from = [0, 1, 2].map(|i| eye[i] + n[i] * room);
                for t in &all {
                    let face = cross(sub(t[1], t[0]), sub(t[2], t[0]));
                    let k = dot(face, way);
                    // Por detrás no se dibuja.
                    if k >= -1e-9 {
                        continue;
                    }
                    let d = dot(face, sub(t[0], from)) / k;
                    let hit = [0, 1, 2].map(|i| from[i] + way[i] * d);
                    let inside = (0..3).all(|i| dot(cross(sub(t[(i + 1) % 3], t[i]), sub(hit, t[i])), face) >= 0.0);
                    assert!(!inside || (d - room).abs() < 1e-3 || !(0.0..room + FACE - PANE + 0.02).contains(&d), "una ventana en {eye:?} está tapada a {d:.2} m por {t:?}");
                }
                windows += 1;
            }
        }
        assert!(windows > 30, "{windows} ventanas");
    }

    /// Se pasa andando bajo el toldo y los balcones: nada sobresale del muro
    /// más de 20 cm (un alféizar) por debajo de 2,3 m.
    #[test]
    fn people_walk_under_awning_and_balconies() {
        let (detail, _) = both();
        let (_, buildings) = parcel();
        let (mut awning, mut slabs) = (0, 0);
        for (bi, b) in buildings.iter().enumerate() {
            let edges = edges_of(&b.polygon);
            for &ei in b.facade.iter().flat_map(|f| &f.edges) {
                let e = &edges[ei as usize];
                let first = edges[..ei as usize].iter().map(|e| (e.len / 3.5).ceil() as u32).sum::<u32>();
                let segments = (e.len / 3.5).ceil() as u32;
                for floor in 0..b.floors {
                    for k in 0..segments {
                        let name = format!("struct_{}_mesh", 10_000 + bi as u32 * 10_000 + floor * 200 + first + k);
                        for (_, m) in meshes(&detail, 0).filter(|(n, _)| *n == name) {
                            for p in &m.positions {
                                let d = (p[0] - e.a[0]) * e.out[0] + (p[2] - e.a[1]) * e.out[1];
                                if d > FACE + 0.20 {
                                    assert!(p[1] >= 2.3, "{name}: algo a {d:.2} m del muro y {:.2} m del suelo", p[1]);
                                    awning += (floor == 0 && d > 1.3) as u32;
                                    slabs += (floor > 0 && d > 0.9) as u32;
                                }
                            }
                        }
                    }
                }
            }
        }
        assert!(awning > 0 && slabs > 0, "no se ha encontrado el toldo o los balcones");
    }
}
