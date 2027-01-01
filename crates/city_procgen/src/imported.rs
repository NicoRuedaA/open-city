//! Edificio importado (docs/PLAN_IMPORTAR_MAPA.md, fase 1): la huella y las plantas vienen de
//! datos del Catastro INSPIRE BU guardados en el manifiesto; la geometría (fachada mallorquina
//! procedural, LODs, colisión, interior en cascarón con escalera) la genera este módulo, como en
//! una parcela procedural. Salida función pura de `(seed, generator_version, buildings)`.

use crate::building::Output;
use crate::glb::Node;
use crate::mesh::{ccw_xz, Mesh};
use city_proto::{FacadeStyle, FacadeTone, ImportedBuilding, ManifestNode, ManifestPortal};
use std::collections::BTreeMap;

mod gable;
mod palma;
mod shell;

pub use shell::{footing_look, height_of, shell, ShellDetail};

pub use palma::{module as facade_module, pane_code, Module as FacadeModule, PARAPET_H as FACADE_PARAPET_H};

/// v8: paleta apagada (fachadas desaturadas/oscurecidas, teja marrón
/// apagada con variación por edificio, azotea gris cálida), casetones y
/// patios en azotea, y planta baja viva (escaparate ancho y luminoso,
/// rótulo de color por local, toldo a franjas, umbral).
/// v9: piso tipo completo por planta (cocina y baño procedurales en el
/// cuadrante que dejaban salón/dormitorio/comedor), colisión por pieza
/// de mobiliario y de tabiques, y presupuesto interior bajo el límite
/// (libros como caras frontales, celdas de forjado de 3,0 m).
/// v10: azulejo/baldosa más claros con juntas, mampara y espejo claros,
/// tarros en vez de fruta-cubo (repase tras captura en el juego).
///
/// v12 (fase 4 de la destrucción): suelos, tabiques y cubierta son piezas
/// propias con su caja (antes colgaban del paño de fachada más cercano), los
/// tabiques se recortan al contorno real y cada mueble es un nodo `prop_`.
///
/// v13: estilos, colores y rótulos de las fachadas de detalle; sin el campo
/// `facade` la geometría es la de la v12.
///
/// v14: los tabiques a lo largo de x solo tenían la tapa y la base (eran
/// invisibles y al romperse dejaban listones en el aire), y las cajas de los
/// muebles miraban hacia dentro.
///
/// v15: al suelo de la planta baja le faltaba la cara de arriba y se veía el
/// pavimento de la calle.
///
/// v16: los cristales dicen lo que mide su hueco y qué hay detrás.
///
/// v17: se puede subir por la escalera. En la planta baja la cruzaban tabiques
/// y muebles, y arriba la barandilla cerraba la salida al piso.
///
/// v18: desde dentro, las ventanas de las fachadas de detalle dejan ver la
/// calle en las dos plantas que se pisan ([`OPEN_FLOORS`]); antes eran un panel
/// azulado sobre la pared. Las demás tienen los porticones cerrados.
///
/// v19: en plantas cóncavas ya no asoman a la calle el tabique de la cocina, el
/// canto de los forjados y cubiertas ni la escalera. La v18 se sigue pudiendo pedir.
///
/// v20: menos piezas, con la misma vista. Los trozos pequeños se unen al de al lado
/// ([`join_small`]) y las paredes enterradas en otro volumen dejan de contar; los forjados se
/// parten en celdas iguales, sin tiras en los bordes, y el choque de una pared es una sola cara.
pub const IMPORTED_GENERATOR_VERSION: u32 = 20;

/// Versiones que se saben repetir, byte a byte.
pub const IMPORTED_VERSIONS: std::ops::RangeInclusive<u32> = 18..=IMPORTED_GENERATOR_VERSION;

/// Rangos de id de las piezas que no son paños de fachada.
const SLAB_IDS: u32 = 1_000_000;
const PARTITION_IDS: u32 = 2_000_000;
const ROOF_IDS: u32 = 3_000_000;
const PROP_IDS: u32 = 4_000_000;

/// Caja orientada de una pieza: `[cx, cy, cz, sx, sy, sz, giro]`.
type PieceBox = [f32; 7];

fn box_of(lo: [f32; 3], hi: [f32; 3]) -> PieceBox {
    let c = |i: usize| (lo[i] + hi[i]) / 2.0;
    [c(0), c(1), c(2), hi[0] - lo[0], hi[1] - lo[1], hi[2] - lo[2], 0.0]
}

/// Celda de suelo: contorno, malla y caja.
struct SlabCell {
    poly: Vec<[f32; 2]>,
    parts: Parts,
    y: (f32, f32),
}

/// Mueble suelto: caja `[x0, y0, z0, x1, y1, z1]` y sus piezas, relativas al
/// centro de la base para que gire sobre sí mismo.
struct Prop {
    size: [f32; 6],
    parts: Parts,
}

/// Tramos de una línea que caen dentro del contorno, en trozos de ≤ 3,4 m.
/// Los tabiques seguían el rectángulo envolvente y en edificios girados o en
/// L atravesaban la fachada. `void` = `[x, z]`: hueco de escalera sin suelo
/// (todo lo que queda a menos de `x` y a más de `z`).
fn runs_inside(poly: &[[f32; 2]], void: Option<[f32; 2]>, a: f32, b: f32, fixed: f32, along_x: bool) -> Vec<(f32, f32)> {
    let inside = |t: f32| {
        [-0.3f32, 0.3].iter().all(|d| {
            [-0.2f32, 0.2].iter().all(|e| {
                let (u, v) = (t + e, fixed + d);
                let p = if along_x { [u, v] } else { [v, u] };
                point_in_poly(p, poly) && void.is_none_or(|h| p[0] > h[0] || p[1] < h[1])
            })
        })
    };
    let steps = (((b - a) / 0.1).floor() as usize).max(1);
    let mut runs: Vec<(f32, f32)> = Vec::new();
    let mut start: Option<f32> = None;
    for i in 0..=steps {
        let t = a + (b - a) * i as f32 / steps as f32;
        match (inside(t), start) {
            (true, None) => start = Some(t),
            (false, Some(t0)) => {
                runs.push((t0, t - (b - a) / steps as f32));
                start = None;
            }
            _ => {}
        }
    }
    if let Some(t0) = start {
        runs.push((t0, b));
    }
    runs.into_iter()
        .filter(|(p, q)| q - p > 0.3)
        .flat_map(|(p, q)| {
            let n = (((q - p) / 3.4).ceil() as usize).max(1);
            (0..n).map(move |k| (p + (q - p) * k as f32 / n as f32, p + (q - p) * (k + 1) as f32 / n as f32))
        })
        .collect()
}

const WALL_T: f32 = 0.3; // grosor de muro, centrado sobre la línea de huella
const DOOR_W: f32 = 1.6;
const DOOR_H: f32 = 2.7;

/// Color sRGB 0..1 -> lineal para `baseColorFactor` de glTF.
fn lin(c: [f32; 3]) -> [f32; 4] {
    [
        libm::powf(c[0], 2.2),
        libm::powf(c[1], 2.2),
        libm::powf(c[2], 2.2),
        1.0,
    ]
}

/// Paleta por identidad (v3): marès, ocre, salmón y gris de oficina, no cuatro ocres.
/// El índice lo elige `style_of` según uso/año/plantas; dentro de cada familia varía el hash.
/// v8: misma identidad, desaturada y oscurecida un paso — contra las
/// referencias la paleta anterior salía pastel y la teja, naranja uniforme.
const FACADES: [[f32; 3]; 8] = [
    [0.89, 0.83, 0.72], // marès claro (Términus, bajos pétreos)
    [0.87, 0.77, 0.62], // ocre mallorquín pálido (foto: crema, no salmón)
    [0.88, 0.76, 0.66], // rosa crema apagado
    [0.85, 0.75, 0.62], // marès miel claro
    [0.89, 0.82, 0.69], // arena
    [0.84, 0.74, 0.64], // rosa viejo pálido
    [0.62, 0.64, 0.65], // gris oficina
    [0.72, 0.68, 0.60], // piedra (Caputxins, servicios públicos)
];
const SHUTTER_BLACK: [f32; 3] = [0.08, 0.09, 0.09];
const GREY_DARK: [f32; 3] = [0.32, 0.34, 0.36];
const FLAT_ROOF: [f32; 3] = [0.38, 0.36, 0.33]; // v8: gris cálido apagado

/// Identidad visual de un volumen: fachada, persiana, cubierta y ritmo de huecos.
#[derive(Clone, Copy)]
struct Style {
    facade: [f32; 3],
    shutter: [f32; 3],
    shutter_dark: [f32; 3],
    tile_roof: bool,
    office: bool,
    bay_m: f32,
    /// v8: color de cubierta propio del edificio (hash): dos tejas o dos
    /// azoteas vecinas ya no son el mismo plano naranja/gris.
    roof: [f32; 3],
    flat_roof: [f32; 3],
    /// Azar de la casa entera, para la teja, y del volumen, para lo que lleva encima.
    tiles: u64,
    pick: u64,
}

/// Variación determinista de un color base: factor 0,84-1,06 y un leve
/// desplazamiento cálido/frío según bits del hash.
fn vary_color(base: [f32; 3], h: u64, shift: u32) -> [f32; 3] {
    let f = 0.84 + ((h >> shift) % 23) as f32 * 0.01;
    let warm = (((h >> (shift + 7)) % 5) as f32 - 2.0) * 0.012;
    [
        (base[0] * f + warm).clamp(0.0, 1.0),
        (base[1] * f).clamp(0.0, 1.0),
        (base[2] * f - warm).clamp(0.0, 1.0),
    ]
}

fn style_of(b: &ImportedBuilding, seed_mix: u64) -> Style {
    let key = b.reference.split('_').next().unwrap_or(&b.reference);
    let mut h: u64 = 0xcbf29ce484222325 ^ seed_mix;
    for byte in key.bytes() {
        h = (h ^ byte as u64).wrapping_mul(0x100000001b3);
    }
    let office = (b.use_.contains("office") && b.year.is_some_and(|y| y >= 1950))
        || (b.floors >= 8 && b.year.is_some_and(|y| y >= 1970));
    // Hostal Términus: industrial bajo de 1913, marès claro y persianas negras. Sin
    // nombre en el generador, se reconoce por uso industrial + <=2 plantas.
    let terminus_like = b.use_.contains("industrial") && b.floors <= 2;
    let public_stone = b.use_.contains("publicServices");
    let facade = if terminus_like {
        FACADES[0]
    } else if public_stone {
        FACADES[7]
    } else if office {
        if h % 3 == 0 {
            FACADES[7]
        } else {
            FACADES[6]
        }
    } else {
        FACADES[1 + (h % 5) as usize]
    };
    let (shutter, shutter_dark) = if terminus_like {
        (SHUTTER_BLACK, SHUTTER_BLACK)
    } else if office {
        (GREY_DARK, GREY_DARK)
    } else {
        (SHUTTER, SHUTTER_DARK)
    };
    // Teja solo en bajos/históricos; bloques de >=4 plantas o de posguerra: azotea con peto.
    let tile_roof = !office && !public_stone && b.floors <= 3;
    Style {
        facade,
        shutter,
        shutter_dark,
        tile_roof,
        office,
        bay_m: 2.7 + (h % 4) as f32 * 0.22,
        roof: vary_color(ROOF, h, 11),
        flat_roof: vary_color(FLAT_ROOF, h, 29),
        tiles: h >> 17,
        pick: b.reference.bytes().fold(h, |h, c| (h ^ c as u64).wrapping_mul(0x100000001b3)) >> 21,
    }
}
const TRIM: [f32; 3] = [0.97, 0.93, 0.84];
const STONE: [f32; 3] = [0.68, 0.61, 0.52];
const SHUTTER: [f32; 3] = [0.16, 0.34, 0.27];
const SHUTTER_DARK: [f32; 3] = [0.11, 0.26, 0.21];
const GLASS: [f32; 3] = [0.47, 0.54, 0.52]; // v8: más claro y cálido, menos espejo azul
/// Plantas a las que se llega a pie: la calle y el piso de la escalera. Abrir
/// las ventanas de las demás gastaría triángulos que no se ven.
const OPEN_FLOORS: u32 = 2;
/// Persiana enrollable, por dentro.
const BLIND: [f32; 3] = [0.80, 0.77, 0.70];
/// Cristal de una ventana visto desde dentro. `city_render::rooms` lo reconoce
/// por el color y lo cambia por uno transparente.
pub const WINDOW_GLASS: [f32; 3] = [0.55, 0.68, 0.66];
/// Escaparate v8: cristal cálido luminoso (interior encendido tras él).
const SHOP_GLASS: [f32; 3] = [0.74, 0.67, 0.49];
const ROOF: [f32; 3] = [0.42, 0.32, 0.27]; // v8: teja marrón apagada
const ROOF_TOP: [f32; 3] = [0.39, 0.29, 0.24];
const WOOD: [f32; 3] = [0.47, 0.31, 0.19];
const IRON: [f32; 3] = [0.16, 0.16, 0.17];
/// Rótulos de local v8 (sin texto: el texto lo pone plaza.rs con las
/// texturas de generate_hero.py): paleta sobria elegida por posición.
const SIGN_COLORS: [[f32; 3]; 4] = [
    [0.38, 0.15, 0.15], // granate
    [0.17, 0.31, 0.23], // verde oscuro
    [0.25, 0.33, 0.39], // azul grisáceo
    [0.54, 0.38, 0.17], // ocre
];
const AWNING_CREAM: [f32; 3] = [0.87, 0.82, 0.71];
const PAVEMENT: [f32; 3] = [0.66, 0.62, 0.55];
/// Color interior por planta (v7): blancos cálidos apenas teñidos. La
/// paleta v5 (salvia, azul grisáceo, terracota) con emisión 0,5 se leía
/// como tabiques pastel planos tras la brecha (Nico, 2026-12-20); el
/// detalle lo ponen ahora el zócalo alto, la moldura y el mobiliario.
const INNER_PALETTE: [[f32; 3]; 5] = [
    [0.94, 0.89, 0.78], // blanco cálido
    [0.92, 0.88, 0.77], // hueso
    [0.93, 0.86, 0.74], // marfil
    [0.90, 0.89, 0.82], // gris cálido
    [0.92, 0.87, 0.75], // arena pálida
];
/// Emisión del interior: solo relleno para que no sea una cueva; a 0,5
/// lavaba el color y aplanaba todo (v7).
const INNER_EMISSIVE: f32 = 0.30;
fn inner_color(bi: usize, floor: u32) -> [f32; 3] {
    INNER_PALETTE[(bi * 2 + floor as usize) % INNER_PALETTE.len()]
}
const FLOOR_WOOD: [f32; 3] = [0.56, 0.41, 0.27];

/// Acumulador de primitivas por color para un nodo.
#[derive(Default)]
struct Parts(Vec<(Mesh, [f32; 4], f32)>);

impl Parts {
    fn mesh(&mut self, color: [f32; 3]) -> &mut Mesh {
        self.mesh_emissive(color, 0.0)
    }
    fn mesh_emissive(&mut self, color: [f32; 3], emissive: f32) -> &mut Mesh {
        let c = lin(color);
        if let Some(i) = self
            .0
            .iter()
            .position(|(m, x, e)| m.look.is_none() && *x == c && *e == emissive)
        {
            return &mut self.0[i].0;
        }
        self.0.push((Mesh::default(), c, emissive));
        &mut self.0.last_mut().unwrap().0
    }
    fn into_node(self, name: String) -> Node {
        Node::colored(name, self.0)
    }
    /// La malla de un acabado, con textura o sin ella.
    fn finish(&mut self, f: palma::Finish) -> &mut Mesh {
        let c = lin(f.color);
        let i = self.0.iter().position(|(m, x, e)| m.look == f.look && *x == c && *e == 0.0).unwrap_or_else(|| {
            self.0.push((Mesh { look: f.look, ..Mesh::default() }, c, 0.0));
            self.0.len() - 1
        });
        &mut self.0[i].0
    }
    /// Añade lo de `other`.
    fn join(&mut self, other: &Parts) {
        for (mesh, color, emissive) in &other.0 {
            match self.0.iter_mut().find(|(m, c, e)| m.look == mesh.look && c == color && e == emissive) {
                Some((m, ..)) => m.append(mesh),
                None => self.0.push((mesh.clone(), *color, *emissive)),
            }
        }
    }
}

#[derive(Clone, Copy)]
struct Edge {
    a: [f32; 2],
    dir: [f32; 2],
    out: [f32; 2],
    len: f32,
    /// Recorte en t al tramo del nodo en curso (v6): todo lo que se dibuja
    /// pegado a la arista queda dentro del tramo; la crujía que cruza el
    /// límite se reparte entre los dos nodos y al caer uno el borde roto
    /// queda a ras, sin cuñas ni medias ventanas en voladizo.
    clip: Option<(f32, f32)>,
}

impl Edge {
    fn point(&self, t: f32, d: f32) -> [f32; 2] {
        [
            self.a[0] + self.dir[0] * t + self.out[0] * d,
            self.a[1] + self.dir[1] * t + self.out[1] * d,
        ]
    }
    /// Caja pegada a la arista: t a lo largo, y en altura, d hacia fuera (negativo = dentro).
    fn bx(
        &self,
        parts: &mut Parts,
        color: [f32; 3],
        t0: f32,
        t1: f32,
        y0: f32,
        y1: f32,
        d0: f32,
        d1: f32,
    ) {
        let (t0, t1) = self.clamped(t0, t1);
        if t1 - t0 < 0.01 || y1 - y0 < 0.01 || (d1 - d0).abs() < 0.005 {
            return;
        }
        let o = self.point(t0, d0);
        parts.mesh(color).push_oriented_box(
            [o[0], y0, o[1]],
            [
                [self.dir[0] * (t1 - t0), 0.0, self.dir[1] * (t1 - t0)],
                [self.out[0] * (d1 - d0), 0.0, self.out[1] * (d1 - d0)],
                [0.0, y1 - y0, 0.0],
            ],
        );
    }
    /// Panel plano pegado a la arista (2 triángulos): cristal, persianas y marcos no necesitan
    /// caja; con cajas una fachada real de 5 plantas se pasaba del presupuesto de LOD0.
    fn quad(&self, parts: &mut Parts, color: [f32; 3], t0: f32, t1: f32, y0: f32, y1: f32, d: f32) {
        let (t0, t1) = self.clamped(t0, t1);
        if t1 - t0 < 0.01 || y1 - y0 < 0.01 {
            return;
        }
        let p = |t: f32, y: f32| {
            let q = self.point(t, d);
            [q[0], y, q[1]]
        };
        parts
            .mesh(color)
            .push_face(&[p(t0, y0), p(t0, y1), p(t1, y1), p(t1, y0)]);
    }
    /// Panel a dos caras (barrotes): 4 triángulos en vez de los 12 de una caja.
    fn quad_double(
        &self,
        parts: &mut Parts,
        color: [f32; 3],
        t0: f32,
        t1: f32,
        y0: f32,
        y1: f32,
        d: f32,
    ) {
        self.quad(parts, color, t0, t1, y0, y1, d);
        self.quad_inner(parts, color, t0, t1, y0, y1, d, false);
    }
    /// Panel visto desde dentro (normal hacia el interior).
    fn quad_inner(
        &self,
        parts: &mut Parts,
        color: [f32; 3],
        t0: f32,
        t1: f32,
        y0: f32,
        y1: f32,
        d: f32,
        emissive: bool,
    ) {
        let (t0, t1) = self.clamped(t0, t1);
        if t1 - t0 < 0.01 || y1 - y0 < 0.01 {
            return;
        }
        let p = |t: f32, y: f32| {
            let q = self.point(t, d);
            [q[0], y, q[1]]
        };
        let verts = [p(t0, y0), p(t1, y0), p(t1, y1), p(t0, y1)];
        if emissive {
            parts.mesh_emissive(color, INNER_EMISSIVE).push_face(&verts);
        } else {
            parts.mesh(color).push_face(&verts);
        }
    }
    /// Panel visto desde dentro con el hueco de una ventana sin tapar.
    #[allow(clippy::too_many_arguments)]
    fn quad_around(&self, parts: &mut Parts, color: [f32; 3], t: (f32, f32), y: (f32, f32), d: f32, hole: Option<palma::Opening>) {
        let Some(h) = hole.filter(|h| h.y.0 < y.1 && h.y.1 > y.0) else {
            return self.quad_inner(parts, color, t.0, t.1, y.0, y.1, d, true);
        };
        self.quad_inner(parts, color, t.0, h.a.0, y.0, y.1, d, true);
        self.quad_inner(parts, color, h.a.1, t.1, y.0, y.1, d, true);
        self.quad_inner(parts, color, h.a.0, h.a.1, y.0, h.y.0, d, true);
        self.quad_inner(parts, color, h.a.0, h.a.1, h.y.1, y.1, d, true);
    }
    /// Los cuatro cantos de un hueco, entre dos profundidades.
    fn jambs(&self, parts: &mut Parts, color: [f32; 3], a: (f32, f32), y: (f32, f32), d: (f32, f32)) {
        let p = |t: f32, y: f32, d: f32| {
            let q = self.point(t, d);
            [q[0], y, q[1]]
        };
        let m = parts.mesh_emissive(color, INNER_EMISSIVE);
        m.push_face(&[p(a.0, y.0, d.0), p(a.0, y.0, d.1), p(a.0, y.1, d.1), p(a.0, y.1, d.0)]);
        m.push_face(&[p(a.1, y.0, d.0), p(a.1, y.1, d.0), p(a.1, y.1, d.1), p(a.1, y.0, d.1)]);
        m.push_face(&[p(a.0, y.0, d.0), p(a.1, y.0, d.0), p(a.1, y.0, d.1), p(a.0, y.0, d.1)]);
        m.push_face(&[p(a.0, y.1, d.0), p(a.0, y.1, d.1), p(a.1, y.1, d.1), p(a.1, y.1, d.0)]);
    }
    fn clamped(&self, t0: f32, t1: f32) -> (f32, f32) {
        match self.clip {
            Some((a, b)) => (t0.max(a), t1.min(b)),
            None => (t0, t1),
        }
    }
    fn is_front(&self) -> bool {
        self.out[1] < -0.55
    }
}

fn edges_of(poly: &[[f32; 2]]) -> Vec<Edge> {
    let poly = ccw_xz(poly);
    (0..poly.len())
        .map(|i| {
            let a = poly[i];
            let b = poly[(i + 1) % poly.len()];
            let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
            let len = libm::sqrtf(dx * dx + dz * dz).max(1e-6);
            let dir = [dx / len, dz / len];
            Edge {
                a,
                dir,
                out: [dir[1], -dir[0]],
                len,
                clip: None,
            }
        })
        .collect()
}

/// Arista de un edificio con fachada de detalle.
#[derive(Clone, Copy)]
struct Detail {
    /// Cuánto se alarga cada extremo por metro de vuelo, para que las
    /// molduras casen en la esquina.
    miter: (f32, f32),
    /// Con todo el relieve; las demás aristas llevan la versión ligera.
    near: bool,
}

fn detailed_edges(b: &ImportedBuilding, edges: &[Edge]) -> Vec<Option<Detail>> {
    let n = edges.len();
    let miter = |a: &Edge, b: &Edge| {
        let sin = a.dir[0] * b.dir[1] - a.dir[1] * b.dir[0];
        let cos = a.dir[0] * b.dir[0] + a.dir[1] * b.dir[1];
        libm::tanf(libm::atan2f(sin, cos) / 2.0).clamp(-1.0, 1.0)
    };
    (0..n)
        .map(|i| {
            let f = b.facade.as_ref()?;
            Some(Detail {
                miter: (miter(&edges[(i + n - 1) % n], &edges[i]), miter(&edges[i], &edges[(i + 1) % n])),
                near: f.edges.contains(&(i as u32)),
            })
        })
        .collect()
}

/// Solo los tramos de los extremos llegan a la esquina.
fn end_miters(miter: (f32, f32), k: usize, count: usize) -> (f32, f32) {
    (if k == 0 { miter.0 } else { 0.0 }, if k + 1 == count { miter.1 } else { 0.0 })
}

fn point_in_poly(p: [f32; 2], poly: &[[f32; 2]]) -> bool {
    let mut inside = false;
    let mut j = poly.len() - 1;
    for i in 0..poly.len() {
        let (xi, zi) = (poly[i][0], poly[i][1]);
        let (xj, zj) = (poly[j][0], poly[j][1]);
        if (zi > p[1]) != (zj > p[1]) && p[0] < (xj - xi) * (p[1] - zi) / (zj - zi) + xi {
            inside = !inside;
        }
        j = i;
    }
    inside
}

fn bbox(poly: &[[f32; 2]]) -> ([f32; 2], [f32; 2]) {
    let mut lo = [f32::MAX; 2];
    let mut hi = [f32::MIN; 2];
    for p in poly {
        for i in 0..2 {
            lo[i] = lo[i].min(p[i]);
            hi[i] = hi[i].max(p[i]);
        }
    }
    (lo, hi)
}

/// Recorte de polígono por semiplano `coord[axis] <= limit` (o `>=` si `keep_below` es falso).
fn clip(poly: &[[f32; 2]], axis: usize, limit: f32, keep_below: bool) -> Vec<[f32; 2]> {
    let mut out = Vec::new();
    if poly.is_empty() {
        return out;
    }
    let inside = |p: [f32; 2]| {
        if keep_below {
            p[axis] <= limit
        } else {
            p[axis] >= limit
        }
    };
    let mut prev = poly[poly.len() - 1];
    for &cur in poly {
        if inside(cur) != inside(prev) {
            let t = (limit - prev[axis]) / (cur[axis] - prev[axis]);
            out.push([
                prev[0] + (cur[0] - prev[0]) * t,
                prev[1] + (cur[1] - prev[1]) * t,
            ]);
        }
        if inside(cur) {
            out.push(cur);
        }
        prev = cur;
    }
    out
}

/// Al recortar una planta cóncava, `clip` deja los trozos unidos por un borde de ida y vuelta sobre la
/// línea de corte, que se dibujaba como un canto fuera de la casa. Aquí se separan.
fn unbridged(c: Vec<[f32; 2]>) -> Vec<Vec<[f32; 2]>> {
    let n = c.len();
    if n < 3 {
        return Vec::new();
    }
    let edge = |i: usize| (c[i], c[(i + 1) % n]);
    for i in 0..n {
        for j in i + 1..n {
            let ((a, b), (p, q)) = (edge(i), edge(j));
            let back = (0..2).any(|k| {
                let (line, u) = ([b, p, q].iter().all(|v| (v[k] - a[k]).abs() < 1e-3), 1 - k);
                let (lo, hi) = (a[u].min(b[u]).max(p[u].min(q[u])), a[u].max(b[u]).min(p[u].max(q[u])));
                line && (b[u] - a[u]) * (q[u] - p[u]) < 0.0 && hi - lo > 1e-3
            });
            if back {
                let (one, other) = (c[i + 1..=j].to_vec(), c[j + 1..].iter().chain(&c[..=i]).copied().collect());
                return [one, other].into_iter().flat_map(unbridged).collect();
            }
        }
    }
    vec![c]
}

/// Hash estable de crujía (v6): la misma ventana se dibuja en los dos
/// tramos que la comparten; su variante (persiana abierta/cerrada, balcón)
/// no puede depender del RNG secuencial o las mitades no casarían.
fn bay_hash(bi: usize, floor: u32, c: f32) -> u32 {
    let mut h = (bi as u32).wrapping_mul(0x9e37_79b9)
        ^ floor.wrapping_mul(0x85eb_ca6b)
        ^ ((c * 100.0) as i32 as u32).wrapping_mul(0xc2b2_ae35);
    h ^= h >> 13;
    h.wrapping_mul(0x27d4_eb2f)
}

fn poly_area(poly: &[[f32; 2]]) -> f32 {
    let mut a = 0.0f32;
    for i in 0..poly.len() {
        let p = poly[i];
        let q = poly[(i + 1) % poly.len()];
        a += p[0] * q[1] - q[0] * p[1];
    }
    (a * 0.5).abs()
}

/// Celdas de rejilla (~`cell` m) recortadas al polígono: así se segmentan
/// forjado y cubierta (v6). Antes eran una losa única colgando de un solo
/// nodo (o de la mayoría de la planta alta) y quedaban suspendidas enteras
/// sobre el hueco (Nico, 2026-12-20). Cada celda va al nodo del tramo que
/// la apoya y cae con él.
fn grid_cells(tight: bool, poly: &[[f32; 2]], cell: f32) -> Vec<Vec<[f32; 2]>> {
    let (lo, hi) = bbox(poly);
    let mut out = Vec::new();
    let mut x = (lo[0] / cell).floor() * cell;
    while x < hi[0] {
        let strip = clip(&clip(poly, 0, x, false), 0, x + cell, true);
        let mut z = (lo[1] / cell).floor() * cell;
        while z < hi[1] {
            let c = clip(&clip(&strip, 1, z, false), 1, z + cell, true);
            if tight {
                out.extend(unbridged(c).into_iter().filter(|c| poly_area(c) > 0.03));
            } else if c.len() >= 3 && poly_area(&c) > 0.03 {
                out.push(c);
            }
            z += cell;
        }
        x += cell;
    }
    out
}

/// Celdas iguales de `most` m como mucho, desde la esquina de la planta: sin tiras estrechas en los bordes (v20).
fn even_cells(poly: &[[f32; 2]], most: f32) -> Vec<Vec<[f32; 2]>> {
    let (lo, hi) = bbox(poly);
    let size = [0, 1].map(|k| (hi[k] - lo[k]) / ((hi[k] - lo[k]) / most).ceil().max(1.0));
    let count = [0, 1].map(|k| ((hi[k] - lo[k]) / size[k]).round() as u32);
    let mut out = Vec::new();
    for i in 0..count[0] {
        let x = lo[0] + size[0] * i as f32;
        let strip = clip(&clip(poly, 0, x, false), 0, x + size[0], true);
        for j in 0..count[1] {
            let z = lo[1] + size[1] * j as f32;
            let c = clip(&clip(&strip, 1, z, false), 1, z + size[1], true);
            out.extend(unbridged(c).into_iter().filter(|c| poly_area(c) > 0.03));
        }
    }
    out
}

fn centroid(poly: &[[f32; 2]]) -> [f32; 2] {
    let n = poly.len().max(1) as f32;
    [
        poly.iter().map(|p| p[0]).sum::<f32>() / n,
        poly.iter().map(|p| p[1]).sum::<f32>() / n,
    ]
}

/// Tramo (índice global) más cercano a un punto de planta: el que apoya la
/// celda de forjado/cubierta o el trozo de tabique. Los tramos enterrados
/// en otro volumen no cuentan (su nodo no tiene geometría visible y la
/// celda quedaría flotando sobre la brecha apoyada en un muro invisible).
fn nearest_seg(
    edges: &[Edge],
    seg_ranges: &[Vec<(f32, f32)>],
    internal: &[bool],
    p: [f32; 2],
) -> usize {
    let any_external = internal.iter().any(|&i| !i);
    let mut best = (0usize, f32::MAX);
    let mut g = 0usize;
    for (ei, e) in edges.iter().enumerate() {
        for &(t0, t1) in &seg_ranges[ei] {
            if !any_external || !internal[g] {
                let a = e.point(t0, 0.0);
                let b = e.point(t1, 0.0);
                let ab = [b[0] - a[0], b[1] - a[1]];
                let len2 = (ab[0] * ab[0] + ab[1] * ab[1]).max(1e-6);
                let t = (((p[0] - a[0]) * ab[0] + (p[1] - a[1]) * ab[1]) / len2).clamp(0.0, 1.0);
                let dx = p[0] - (a[0] + ab[0] * t);
                let dz = p[1] - (a[1] + ab[1] * t);
                let d = dx * dx + dz * dz;
                if d < best.1 {
                    best = (g, d);
                }
            }
            g += 1;
        }
    }
    best.0
}

/// Prisma segmentado en celdas, cada una en el nodo de su tramo de apoyo.
#[allow(clippy::too_many_arguments)]
fn add_prism_cells(
    tight: bool,
    targets: &mut [&mut [Parts]],
    edges: &[Edge],
    seg_ranges: &[Vec<(f32, f32)>],
    internal: &[bool],
    poly: &[[f32; 2]],
    cell: f32,
    color: [f32; 3],
    emissive: f32,
    y0: f32,
    y1: f32,
) {
    for c in grid_cells(tight, poly, cell) {
        let seg = nearest_seg(edges, seg_ranges, internal, centroid(&c));
        for t in targets.iter_mut() {
            t[seg].mesh_emissive(color, emissive).push_polygon_prism(&c, y0, y1);
        }
    }
}

/// Colisionador de cubierta segmentado igual que su geometría (celdas
/// mayores: el presupuesto de colisión es el 10 % del de LOD0).
#[allow(clippy::too_many_arguments)]
fn add_collider_cells(
    tight: bool,
    col: &mut [Vec<Mesh>],
    edges: &[Edge],
    seg_ranges: &[Vec<(f32, f32)>],
    internal: &[bool],
    poly: &[[f32; 2]],
    y0: f32,
    y1: f32,
) {
    for c in grid_cells(tight, poly, 6.0) {
        let seg = nearest_seg(edges, seg_ranges, internal, centroid(&c));
        // Solo caras superior e inferior: la envolvente convexa de la
        // física recupera el prisma (como los colisionadores de muebles).
        let mut m = Mesh::default();
        m.push_polygon_top(&c, y1);
        m.push_polygon_bottom(&c, y0);
        col[seg].push(m);
    }
}

/// Celda de suelo que contiene el punto, o la más cercana.
fn cell_at(cells: &[SlabCell], p: [f32; 2]) -> Option<usize> {
    let d = |c: &SlabCell| {
        let q = centroid(&c.poly);
        (q[0] - p[0]).powi(2) + (q[1] - p[1]).powi(2)
    };
    (0..cells.len())
        .find(|&i| point_in_poly(p, &cells[i].poly))
        .or_else(|| (0..cells.len()).min_by(|&a, &b| d(&cells[a]).total_cmp(&d(&cells[b]))))
}

/// Trozo de tabique/casetón antes de asignarlo a su tramo.
struct BoxPiece {
    color: [f32; 3],
    emissive: f32,
    origin: [f32; 3],
    axes: [[f32; 3]; 3],
    /// Solo las dos caras grandes (tabiques/zócalos): 4 tris, no 12.
    faces_only: bool,
}

/// Listones de los tabiques (molduras, jambas): con dos lados cortos hacen
/// falta todas las caras.
fn is_strip(axes: &[[f32; 3]; 3]) -> bool {
    axes.iter().filter(|a| a.iter().map(|v| v * v).sum::<f32>().sqrt() < 0.2).count() >= 2
}

/// Reparte piezas caja entre los tramos de la planta: las largas se parten
/// en trozos de <=3,4 m para que ninguna quede puenteando sobre el hueco.
fn add_box_pieces(
    target: &mut [Parts],
    edges: &[Edge],
    seg_ranges: &[Vec<(f32, f32)>],
    internal: &[bool],
    pieces: Vec<BoxPiece>,
) {
    for piece in pieces {
        // Eje horizontal más largo (0 o 1 según la orientación de la pieza).
        let horiz = |a: [f32; 3]| (a[0] * a[0] + a[2] * a[2]).sqrt();
        let axis = if horiz(piece.axes[0]) >= horiz(piece.axes[1]) { 0 } else { 1 };
        let len = horiz(piece.axes[axis]);
        let n = ((len / 3.4).ceil() as usize).max(1);
        for k in 0..n {
            let f0 = k as f32 / n as f32;
            let mut origin = piece.origin;
            let mut axes = piece.axes;
            for i in 0..3 {
                origin[i] += piece.axes[axis][i] * f0;
                axes[axis][i] /= n as f32;
            }
            let center = [
                origin[0] + (axes[0][0] + axes[1][0] + axes[2][0]) * 0.5,
                origin[2] + (axes[0][2] + axes[1][2] + axes[2][2]) * 0.5,
            ];
            let seg = nearest_seg(edges, seg_ranges, internal, center);
            let mesh = target[seg].mesh_emissive(piece.color, piece.emissive);
            // Pieza fina (frente, panel, respaldo, puerta): las dos
            // caras grandes bastan, el canto de <9 cm no se lee.
            let thin = axes
                .iter()
                .map(|a| (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt())
                .fold(f32::MAX, f32::min)
                < 0.09;
            let two_faces = if piece.faces_only { !is_strip(&axes) } else { thin };
            if two_faces {
                mesh.push_oriented_box_faces(origin, axes);
            } else {
                mesh.push_oriented_box(origin, axes);
            }
        }
    }
}


/// Cara plana suelta (libros, azulejos, espejos): 2 triángulos en vez de
/// los 12 de una caja cuando solo se ve una cara.
struct QuadPiece {
    color: [f32; 3],
    emissive: f32,
    pts: [[f32; 3]; 4],
}

fn add_quad_pieces(
    target: &mut [Parts],
    edges: &[Edge],
    seg_ranges: &[Vec<(f32, f32)>],
    internal: &[bool],
    pieces: Vec<QuadPiece>,
) {
    for piece in pieces {
        let center = [
            piece.pts.iter().map(|p| p[0]).sum::<f32>() / 4.0,
            piece.pts.iter().map(|p| p[2]).sum::<f32>() / 4.0,
        ];
        let seg = nearest_seg(edges, seg_ranges, internal, center);
        target[seg]
            .mesh_emissive(piece.color, piece.emissive)
            .push_face(&piece.pts);
    }
}

/// Colisionadores de mobiliario/tabiques: caja [min, max] como malla de
/// solo caras superior e inferior (4 triángulos); la envolvente convexa
/// que construye la física (`ConvexHullFromMesh`) recupera la caja
/// entera, como el panel de 4 triángulos de los muros. Van al nodo del
/// tramo que apoya la planta: caen con él.
fn add_collider_boxes(
    col: &mut [Vec<Mesh>],
    edges: &[Edge],
    seg_ranges: &[Vec<(f32, f32)>],
    internal: &[bool],
    boxes: Vec<[f32; 6]>,
) {
    for b in boxes {
        let (x0, y0, z0, x1, y1, z1) = (b[0], b[1], b[2], b[3], b[4], b[5]);
        if x1 - x0 < 0.03 || y1 - y0 < 0.03 || z1 - z0 < 0.03 {
            continue;
        }
        let mut m = Mesh::default();
        m.push_face(&[[x0, y1, z0], [x0, y1, z1], [x1, y1, z1], [x1, y1, z0]]);
        m.push_face(&[[x0, y0, z1], [x0, y0, z0], [x1, y0, z0], [x1, y0, z1]]);
        let seg = nearest_seg(edges, seg_ranges, internal, [(x0 + x1) / 2.0, (z0 + z1) / 2.0]);
        col[seg].push(m);
    }
}

/// Marco de una estancia rectangular: la bancada/bañera corre pegada a una
/// pared (u a lo largo, v hacia dentro de la estancia). Si el rectángulo
/// es más ancho que fondo, la pared es la trasera (z1); si no, la oeste.
#[derive(Clone, Copy)]
struct RunFrame {
    rect: (f32, f32, f32, f32),
    along_x: bool,
}

impl RunFrame {
    fn new(rect: (f32, f32, f32, f32)) -> Self {
        Self { rect, along_x: rect.1 - rect.0 >= rect.3 - rect.2 }
    }
    fn len(&self) -> f32 {
        if self.along_x { self.rect.1 - self.rect.0 } else { self.rect.3 - self.rect.2 }
    }
    /// Caja en (u, v) -> (x, z, sx, sz) en planta local.
    fn xz(&self, u: f32, v: f32, su: f32, sv: f32) -> (f32, f32, f32, f32) {
        if self.along_x {
            (self.rect.0 + u, self.rect.3 - v - sv, su, sv)
        } else {
            (self.rect.0 + v, self.rect.2 + u, sv, su)
        }
    }
    fn bx(
        &self,
        pieces: &mut Vec<BoxPiece>,
        poly: &[[f32; 2]],
        color: [f32; 3],
        u: f32,
        y: f32,
        v: f32,
        su: f32,
        sy: f32,
        sv: f32,
    ) {
        let (x, z, sx, sz) = self.xz(u, v, su, sv);
        let corners = [[x, z], [x + sx, z], [x, z + sz], [x + sx, z + sz]];
        if corners.iter().all(|&c| point_in_poly(c, poly)) {
            pieces.push(BoxPiece {
                color,
                emissive: 0.12,
                origin: [x, y, z],
                axes: [[sx, 0.0, 0.0], [0.0, 0.0, sz], [0.0, sy, 0.0]],
                faces_only: false,
            });
        }
    }
    fn collider(&self, colliders: &mut Vec<[f32; 6]>, u: f32, y: f32, v: f32, su: f32, sy: f32, sv: f32) {
        let (x, z, sx, sz) = self.xz(u, v, su, sv);
        colliders.push([x, y, z, x + sx, y + sy, z + sz]);
    }
    /// Cara sobre la pared de la bancada (azulejo, espejo), mirando a la
    /// estancia. Se segmenta cada 0,6 m y se recorta por la huella: en
    /// volúmenes en L/diagonal el cuadrante puede salir de la huella y
    /// la cara no debe asomar fuera.
    #[allow(clippy::too_many_arguments)]
    fn wall_face(
        &self,
        faces: &mut Vec<QuadPiece>,
        poly: &[[f32; 2]],
        color: [f32; 3],
        emissive: f32,
        u: f32,
        y: f32,
        v: f32,
        su: f32,
        sy: f32,
    ) {
        // Sin segmentar si la cara cabe entera (presupuesto): solo se
        // parte cuando la huella la corta.
        let (x, z, sx, sz) = self.xz(u, v, su, 0.0);
        let whole = [[x, z], [x + sx, z], [x, z + sz], [x + sx, z + sz]]
            .iter()
            .all(|&c| point_in_poly(c, poly));
        let segs = if whole { 1 } else { (su / 0.6).ceil().max(1.0) as usize };
        for i in 0..segs {
            let (u0, w) = (u + su * i as f32 / segs as f32, su / segs as f32);
            let (x, z, sx, sz) = self.xz(u0, v, w, 0.0);
            let corners = [[x, z], [x + sx, z], [x, z + sz], [x + sx, z + sz]];
            if !corners.iter().all(|&c| point_in_poly(c, poly)) {
                continue;
            }
            let pts = if self.along_x {
                let (x0, x1, z) = (self.rect.0 + u0, self.rect.0 + u0 + w, self.rect.3 - v);
                [[x1, y, z], [x0, y, z], [x0, y + sy, z], [x1, y + sy, z]]
            } else {
                let (z0, z1, x) = (self.rect.2 + u0, self.rect.2 + u0 + w, self.rect.0 + v);
                [[x, y, z1], [x, y, z0], [x, y + sy, z0], [x, y + sy, z1]]
            };
            faces.push(QuadPiece { color, emissive, pts });
        }
    }
    /// Cara de suelo en (u, v) (baldosa, alfombrilla), segmentada y
    /// recortada por la huella como `wall_face`.
    #[allow(clippy::too_many_arguments)]
    fn floor_face(
        &self,
        faces: &mut Vec<QuadPiece>,
        poly: &[[f32; 2]],
        color: [f32; 3],
        u: f32,
        y: f32,
        v: f32,
        su: f32,
        sv: f32,
    ) {
        let (x, z, sx, sz) = self.xz(u, v, su, sv);
        let whole = [[x, z], [x + sx, z], [x, z + sz], [x + sx, z + sz]]
            .iter()
            .all(|&c| point_in_poly(c, poly));
        let segs_u = if whole { 1 } else { (su / 0.6).ceil().max(1.0) as usize };
        let segs_v = if whole { 1 } else { (sv / 0.6).ceil().max(1.0) as usize };
        for i in 0..segs_u {
            for j in 0..segs_v {
                let (u0, w) = (u + su * i as f32 / segs_u as f32, su / segs_u as f32);
                let (v0, d) = (v + sv * j as f32 / segs_v as f32, sv / segs_v as f32);
                let (x, z, sx, sz) = self.xz(u0, v0, w, d);
                let corners = [[x, z], [x + sx, z], [x, z + sz], [x + sx, z + sz]];
                if corners.iter().all(|&c| point_in_poly(c, poly)) {
                    faces.push(QuadPiece {
                        color,
                        emissive: 0.12,
                        pts: [[x, y, z], [x, y, z + sz], [x + sx, y, z + sz], [x + sx, y, z]],
                    });
                }
            }
        }
    }
}

/// Juntas de la baldosa: líneas claras cada 0,9 m (caras de 2 tris).
fn grout(faces: &mut Vec<QuadPiece>, poly: &[[f32; 2]], f: &RunFrame, y0: f32, len: f32, depth: f32) {
    let mut u = 0.9;
    while u < len - 0.1 {
        f.floor_face(faces, poly, [0.86, 0.86, 0.82], u, y0 + 0.02, 0.0, 0.015, depth);
        u += 0.9;
    }
    let mut v = 0.9;
    while v < depth - 0.1 {
        f.floor_face(faces, poly, [0.86, 0.86, 0.82], 0.0, y0 + 0.02, v, len, 0.015);
        v += 0.9;
    }
}

/// Tabique que parte el cuadrante en cocina y baño, con hueco de paso.
fn split_wall(
    pieces: &mut Vec<BoxPiece>,
    colliders: &mut Vec<[f32; 6]>,
    q: (f32, f32, f32, f32),
    mid: f32,
    vertical: bool,
    y0: f32,
    outline: Option<&[[f32; 2]]>,
) {
    // Con `outline`, solo lo que cae dentro: en una planta en L el cuadrante puede asomar a la calle.
    let within = |a: f32, b: f32| {
        if b - a <= 0.2 {
            return Vec::new();
        }
        let Some(poly) = outline else { return vec![(a, b)] };
        let runs = runs_inside(poly, None, a, b, mid, !vertical);
        if runs.iter().map(|r| r.1 - r.0).sum::<f32>() > b - a - 0.01 { vec![(a, b)] } else { runs }
    };
    let lintel = |a: [f32; 2], b: [f32; 2]| outline.is_none_or(|poly| point_in_poly(a, poly) && point_in_poly(b, poly));
    let tone = [0.90, 0.86, 0.76];
    let (gap, h) = (0.9, 2.55);
    if vertical {
        let gz = (q.2 + q.3) / 2.0;
        for (a, b) in [(q.2, gz - gap / 2.0), (gz + gap / 2.0, q.3)] {
            for (za, zb) in within(a, b) {
                pieces.push(BoxPiece {
                    color: tone,
                    emissive: INNER_EMISSIVE,
                    origin: [mid - 0.06, y0, za],
                    axes: [[0.12, 0.0, 0.0], [0.0, 0.0, zb - za], [0.0, h, 0.0]],
                faces_only: false,
                });
                colliders.push([mid - 0.06, y0, za, mid + 0.06, y0 + h, zb]);
            }
        }
        if lintel([mid, gz - gap / 2.0], [mid, gz + gap / 2.0]) {
            pieces.push(BoxPiece {
                color: tone,
                emissive: INNER_EMISSIVE,
                origin: [mid - 0.06, y0 + 2.1, gz - gap / 2.0],
                axes: [[0.12, 0.0, 0.0], [0.0, 0.0, gap], [0.0, h - 2.1, 0.0]],
                faces_only: false,
            });
        }
    } else {
        let gx = (q.0 + q.1) / 2.0;
        for (a, b) in [(q.0, gx - gap / 2.0), (gx + gap / 2.0, q.1)] {
            for (xa, xb) in within(a, b) {
                pieces.push(BoxPiece {
                    color: tone,
                    emissive: INNER_EMISSIVE,
                    origin: [xa, y0, mid - 0.06],
                    axes: [[xb - xa, 0.0, 0.0], [0.0, 0.0, 0.12], [0.0, h, 0.0]],
                faces_only: false,
                });
                colliders.push([xa, y0, mid - 0.06, xb, y0 + h, mid + 0.06]);
            }
        }
        if lintel([gx - gap / 2.0, mid], [gx + gap / 2.0, mid]) {
            pieces.push(BoxPiece {
                color: tone,
                emissive: INNER_EMISSIVE,
                origin: [gx - gap / 2.0, y0 + 2.1, mid - 0.06],
                axes: [[gap, 0.0, 0.0], [0.0, 0.0, 0.12], [0.0, h - 2.1, 0.0]],
                faces_only: false,
            });
        }
    }
}

/// Cocina procedural (v9): bancada con frentes, encimera, fregadero con
/// grifo, horno con placa, nevera, muebles altos, campana y azulejo.
/// En los pisos héroe del frente la sustituye la Quaternius de verdad.
#[allow(clippy::too_many_arguments)]
fn kitchen_pieces(
    pieces: &mut Vec<BoxPiece>,
    faces: &mut Vec<QuadPiece>,
    colliders: &mut Vec<[f32; 6]>,
    rect: (f32, f32, f32, f32),
    y0: f32,
    seed: usize,
    poly: &[[f32; 2]],
) {
    let f = RunFrame::new(rect);
    let len = f.len();
    if len < 2.4 {
        return;
    }
    const CABINETS: [[f32; 3]; 3] = [
        [0.42, 0.50, 0.44], // salvia
        [0.55, 0.47, 0.38], // roble tostado
        [0.48, 0.52, 0.56], // gris azulado
    ];
    let cab = CABINETS[seed % 3];
    let cab_light = [cab[0] * 1.14, cab[1] * 1.14, cab[2] * 1.12];
    let stone = [0.78, 0.74, 0.68];
    let porcelain = [0.93, 0.92, 0.89];
    let dark = [0.14, 0.14, 0.15];
    let steel = [0.55, 0.57, 0.58];
    // Baldosa de suelo y azulejo de la pared de la bancada.
    let depth = (rect.3 - rect.2).min(rect.1 - rect.0);
    f.floor_face(faces, poly, [0.66, 0.62, 0.56], 0.0, y0 + 0.015, 0.0, len, depth);
    grout(faces, poly, &f, y0, len, depth);
    f.wall_face(faces, poly, [0.72, 0.79, 0.75], 0.18, 0.0, y0 + 0.88, 0.02, len, 0.72);
    for y in [1.12, 1.36] {
        f.wall_face(faces, poly, [0.88, 0.90, 0.87], 0.18, 0.0, y0 + y, 0.025, len, 0.015);
    }
    // Nevera al principio de la bancada.
    f.bx(pieces, poly, porcelain, 0.05, y0, 0.03, 0.72, 1.88, 0.66);
    f.bx(pieces, poly, steel, 0.68, y0 + 0.95, 0.70, 0.04, 0.55, 0.04); // tirador
    f.bx(pieces, poly, [0.80, 0.79, 0.76], 0.05, y0 + 1.28, 0.695, 0.72, 0.02, 0.01); // corte congelador
    // Bancada: módulos de 0,6 m con frente y tirador; horno en el primero.
    let run0 = 0.85;
    let run_len = (len - run0 - 0.05).min(3.0);
    let modules = ((run_len / 0.6).floor() as usize).max(2);
    for i in 0..modules {
        let u = run0 + i as f32 * 0.6;
        if i == 0 {
            // Horno: cuerpo, cristal, tirador y placa con dos fuegos.
            f.bx(pieces, poly, steel, u, y0, 0.03, 0.58, 0.86, 0.60);
            f.bx(pieces, poly, dark, u + 0.06, y0 + 0.18, 0.635, 0.46, 0.44, 0.02);
            f.bx(pieces, poly, steel, u + 0.06, y0 + 0.70, 0.66, 0.46, 0.04, 0.04);
            f.bx(pieces, poly, dark, u, y0 + 0.86, 0.03, 0.58, 0.03, 0.60);
            for (du, dv) in [(0.10, 0.12), (0.34, 0.12), (0.10, 0.36), (0.34, 0.36)] {
                f.bx(pieces, poly, [0.25, 0.25, 0.26], u + du, y0 + 0.89, dv, 0.15, 0.012, 0.15);
            }
            // Campana extractora.
            f.bx(pieces, poly, steel, u, y0 + 1.62, 0.03, 0.58, 0.06, 0.50);
            f.bx(pieces, poly, steel, u + 0.14, y0 + 1.68, 0.03, 0.30, 0.55, 0.30);
        } else {
            f.bx(pieces, poly, cab, u, y0, 0.03, 0.58, 0.84, 0.58);
            f.bx(pieces, poly, cab_light, u + 0.04, y0 + 0.06, 0.615, 0.50, 0.68, 0.02);
            f.bx(pieces, poly, steel, u + 0.20, y0 + 0.76, 0.64, 0.18, 0.03, 0.03);
        }
    }
    // Encimera corrida (salvo la placa) y fregadero en el módulo 1.
    let top_u = run0 + 0.6;
    let top_len = modules as f32 * 0.6 - 0.6;
    if top_len > 0.2 {
        f.bx(pieces, poly, stone, top_u, y0 + 0.84, 0.02, top_len, 0.05, 0.62);
    }
    if modules >= 2 {
        let u = run0 + 0.6;
        f.bx(pieces, poly, steel, u + 0.07, y0 + 0.80, 0.12, 0.44, 0.10, 0.40); // pila
        f.bx(pieces, poly, [0.35, 0.38, 0.40], u + 0.11, y0 + 0.885, 0.16, 0.36, 0.012, 0.32);
        f.bx(pieces, poly, steel, u + 0.26, y0 + 0.89, 0.06, 0.05, 0.26, 0.05); // grifo
        f.bx(pieces, poly, steel, u + 0.26, y0 + 1.12, 0.06, 0.05, 0.04, 0.24);
    }
    // Un colisionador para nevera+bancada (presupuesto de colisión).
    f.collider(colliders, 0.05, y0, 0.03, run0 + modules as f32 * 0.6 - 0.05, 1.88, 0.66);
    // Muebles altos sobre la encimera (no sobre la placa).
    if modules >= 3 {
        let u = run0 + 1.2;
        let w = (modules as f32 * 0.6 - 1.2).min(1.8);
        f.bx(pieces, poly, cab, u, y0 + 1.62, 0.03, w, 0.78, 0.34);
        f.bx(pieces, poly, cab_light, u + 0.04, y0 + 1.66, 0.375, w / 2.0 - 0.06, 0.70, 0.02);
        f.bx(pieces, poly, cab_light, u + w / 2.0 + 0.02, y0 + 1.66, 0.375, w / 2.0 - 0.06, 0.70, 0.02);
    }
    // Detalle sobre la encimera: tabla y frutero si hay sitio.
    if modules >= 3 {
        let u = run0 + modules as f32 * 0.6 - 0.45;
        f.bx(pieces, poly, [0.62, 0.48, 0.32], u, y0 + 0.89, 0.18, 0.34, 0.03, 0.24);
        f.bx(pieces, poly, [0.82, 0.78, 0.70], u + 0.05, y0 + 0.92, 0.22, 0.09, 0.16, 0.09);
        f.bx(pieces, poly, [0.62, 0.42, 0.30], u + 0.17, y0 + 0.92, 0.24, 0.08, 0.12, 0.08);
    }
}

/// Baño procedural (v9): bañera con mampara y ducha, WC, mueble lavabo
/// con espejo, lavadora si cabe, toallero y azulejo.
#[allow(clippy::too_many_arguments)]
fn bathroom_pieces(
    pieces: &mut Vec<BoxPiece>,
    faces: &mut Vec<QuadPiece>,
    colliders: &mut Vec<[f32; 6]>,
    rect: (f32, f32, f32, f32),
    y0: f32,
    seed: usize,
    poly: &[[f32; 2]],
) {
    let f = RunFrame::new(rect);
    let len = f.len();
    if len < 2.2 {
        return;
    }
    let porcelain = [0.93, 0.92, 0.89];
    let steel = [0.55, 0.57, 0.58];
    let depth = (rect.3 - rect.2).min(rect.1 - rect.0);
    f.floor_face(faces, poly, [0.58, 0.65, 0.67], 0.0, y0 + 0.015, 0.0, len, depth);
    grout(faces, poly, &f, y0, len, depth);
    f.wall_face(faces, poly, [0.76, 0.83, 0.84], 0.18, 0.0, y0, 0.02, len, 1.55);
    for y in [0.52, 1.04] {
        f.wall_face(faces, poly, [0.90, 0.92, 0.91], 0.18, 0.0, y0 + y, 0.025, len, 0.015);
    }
    // Bañera pegada a la pared: faldón, interior, grifo y mampara.
    let tub_len = 1.7f32.min(len - 0.1);
    f.bx(pieces, poly, porcelain, 0.05, y0, 0.04, tub_len, 0.55, 0.72);
    f.bx(pieces, poly, [0.78, 0.84, 0.86], 0.14, y0 + 0.42, 0.13, tub_len - 0.18, 0.10, 0.54); // agua/interior
    f.bx(pieces, poly, steel, 0.12, y0 + 0.55, 0.10, 0.06, 0.22, 0.06); // grifo
    f.bx(pieces, poly, steel, 0.12, y0 + 0.55, 0.62, 0.05, 1.35, 0.05); // barra ducha
    f.bx(pieces, poly, steel, 0.05, y0 + 1.86, 0.50, 0.18, 0.05, 0.18); // alcachofa
    f.wall_face(faces, poly, [0.82, 0.89, 0.90], 0.30, 0.55, y0 + 0.58, 0.78, tub_len - 0.6, 1.25); // mampara
    f.collider(colliders, 0.05, y0, 0.04, tub_len, 0.58, 0.72);
    // Alfombrilla ante la bañera.
    f.floor_face(faces, poly, [0.62, 0.42, 0.34], 0.35, y0 + 0.03, 0.85, 1.0, 0.5);
    // WC y lavabo a continuación si la pared da de sí; si no, en la
    // pared de enfrente (v grande) mirando a la bañera.
    let mut u = tub_len + 0.25;
    let facing = u + 1.15 <= len;
    let (wc_u, wc_v) = if facing { (u, 0.04) } else { (0.25, depth - 0.62) };
    f.bx(pieces, poly, porcelain, wc_u, y0 + 0.42, wc_v, 0.42, 0.38, 0.16); // cisterna
    f.bx(pieces, poly, porcelain, wc_u + 0.03, y0 + 0.34, wc_v + 0.14, 0.36, 0.10, 0.42); // tapa
    f.bx(pieces, poly, porcelain, wc_u + 0.09, y0, wc_v + 0.22, 0.24, 0.34, 0.30); // pie
    f.collider(colliders, wc_u, y0, wc_v, 0.42, 0.80, 0.58);
    if facing {
        u += 0.62;
    }
    let (sink_u, sink_v) = if facing { (u, 0.04) } else { (1.05, depth - 0.55) };
    if sink_u + 0.62 <= len || !facing {
        f.bx(pieces, poly, [0.50, 0.40, 0.30], sink_u, y0, sink_v, 0.60, 0.52, 0.46); // mueble
        f.bx(pieces, poly, porcelain, sink_u - 0.02, y0 + 0.52, sink_v, 0.64, 0.10, 0.50); // lavabo
        f.bx(pieces, poly, steel, sink_u + 0.27, y0 + 0.62, sink_v + 0.05, 0.05, 0.18, 0.05); // grifo
        if facing {
            f.wall_face(faces, poly, [0.76, 0.83, 0.85], 0.35, sink_u + 0.05, y0 + 1.05, 0.04, 0.50, 0.75); // espejo
        }
        f.collider(colliders, sink_u, y0, sink_v, 0.60, 0.62, 0.48);
        if facing {
            u += 0.78;
        }
    }
    // Lavadora al final de la bancada si cabe.
    if u + 0.62 <= len {
        f.bx(pieces, poly, porcelain, u, y0, 0.04, 0.60, 0.85, 0.58);
        f.bx(pieces, poly, [0.16, 0.18, 0.20], u + 0.10, y0 + 0.22, 0.625, 0.40, 0.42, 0.02); // ojo de buey
        f.bx(pieces, poly, steel, u + 0.05, y0 + 0.74, 0.625, 0.50, 0.06, 0.02); // panel
        f.collider(colliders, u, y0, 0.04, 0.60, 0.85, 0.60);
    }
    // Toallero con toalla en la pared, tras la bañera.
    let towel_u = (tub_len + 0.15).min(len - 0.6).max(0.1);
    if towel_u + 0.55 <= len {
        f.bx(pieces, poly, steel, towel_u, y0 + 1.35, 0.06, 0.55, 0.04, 0.04);
        f.bx(pieces, poly, [0.62, 0.36, 0.28], towel_u + 0.08, y0 + 0.82, 0.05, 0.39, 0.55, 0.05);
    }
    let _ = seed;
}

fn floor_heights(b: &ImportedBuilding) -> Vec<f32> {
    // Planta baja alta si hay comercio/hostelería o es anterior a 1940 (cafetería del Términus).
    let commercial = b.use_.contains("retail")
        || b.use_.contains("industrial")
        || b.use_.contains("publicServices");
    let ground = if commercial || b.year.is_some_and(|y| y < 1940) {
        4.0
    } else {
        3.3
    };
    // Caputxins (servicios públicos, 3 plantas) es alto: plantas de ~4,5 m.
    let upper = if b.use_.contains("publicServices") {
        4.5
    } else if b.year.is_some_and(|y| y < 1940) {
        3.4
    } else {
        3.1
    };
    (0..b.floors.max(1))
        .map(|l| if l == 0 { ground } else { upper })
        .collect()
}

struct Ctx<'a> {
    buildings: &'a [ImportedBuilding],
    polys: Vec<Vec<[f32; 2]>>,
    seed_mix: u64,
    /// (edificio, arista, t centro) de la puerta principal.
    door: (usize, usize, f32),
    /// Estilo del volumen en curso (lo fija `build` antes de cada volumen).
    style: Style,
    /// Volumen principal (mayor huella): lleva cocina/baño en cada
    /// planta; los secundarios solo en planta baja (presupuesto
    /// interior s32: cocina+baño por volumen y planta lo rompía).
    main_bi: usize,
    /// Nada asoma de una planta cóncava (v19).
    tight: bool,
    /// Sin trozos pequeños (v20).
    lean: bool,
}

pub fn generate(seed: u64, version: u32, buildings: &[ImportedBuilding]) -> Output {
    let tight = version >= 19;
    let polys: Vec<Vec<[f32; 2]>> = buildings.iter().map(|b| ccw_xz(&b.polygon)).collect();
    // Puerta: arista frontal más larga del edificio mayor.
    let main = (0..buildings.len())
        .max_by_key(|&i| (polys[i].len(), buildings[i].floors))
        .unwrap_or(0);
    let main_by_area = (0..buildings.len())
        .max_by(|&a, &b| {
            let area = |i: usize| {
                let (lo, hi) = bbox(&polys[i]);
                (hi[0] - lo[0]) * (hi[1] - lo[1])
            };
            area(a)
                .partial_cmp(&area(b))
                .unwrap_or(std::cmp::Ordering::Equal)
        })
        .unwrap_or(main);
    // Puerta: arista exterior orientada al frente (−Z) y cercana a la línea de fachada.
    // Las partes catastrales se solapan en planta: una arista «frontal» puede ser un
    // retranqueo interior, así que se exige que el exterior de la arista no caiga dentro
    // de otro volumen y se penaliza alejarse del frente global.
    let global_front = polys
        .iter()
        .flat_map(|p| p.iter().map(|q| q[1]))
        .fold(f32::MAX, f32::min);
    let mut door = (main_by_area, 0usize, 1.0f32);
    let mut best_score = f32::MIN;
    for (bi, poly) in polys.iter().enumerate() {
        if buildings[bi].floors < 1 {
            continue;
        }
        for (ei, e) in edges_of(poly).iter().enumerate() {
            if e.len < 2.6 || e.out[1] > -0.35 {
                continue;
            }
            let mid_out = e.point(e.len / 2.0, 0.6);
            let buried = polys
                .iter()
                .enumerate()
                .any(|(j, p)| j != bi && buildings[j].floors >= 1 && point_in_poly(mid_out, p));
            if buried {
                continue;
            }
            let mid = e.point(e.len / 2.0, 0.0);
            let score = e.len * (-e.out[1]) - 0.6 * (mid[1] - global_front);
            if score > best_score {
                best_score = score;
                door = (bi, ei, e.len / 2.0);
            }
        }
    }
    let mut ctx = Ctx {
        buildings,
        polys,
        seed_mix: seed,
        door,
        main_bi: main_by_area,
        tight,
        lean: version >= 20,
        style: style_of(
            &buildings[main_by_area.min(buildings.len().saturating_sub(1))],
            seed,
        ),
    };
    ctx.build(main_by_area)
}

impl Ctx<'_> {
    fn build(&mut self, main: usize) -> Output {
        let home = self.stair_building();
        let mut lod0: Vec<Node> = Vec::new();
        let mut lod1: Vec<Node> = Vec::new();
        let mut interior: Vec<Node> = Vec::new();
        let mut collision: Vec<Node> = Vec::new();
        let mut lod2 = Parts::default();
        let mut nodes: Vec<ManifestNode> = Vec::new();
        let mut ground_walls: Vec<u32> = Vec::new();
        let mut max_top = 0.0f32;
        let mut max_floors = 0u32;

        // Cimentación (nodo 1): losa de cada volumen.
        let mut fnd = Parts::default();
        let mut fnd_col = Mesh::default();
        for poly in &self.polys {
            fnd.mesh(STONE).push_polygon_prism(poly, -0.5, 0.0);
            fnd_col.push_polygon_prism(poly, -0.5, 0.0);
        }
        lod0.push(fnd.into_node("struct_1_mesh".into()));
        let mut fnd1 = Parts::default();
        for poly in &self.polys {
            fnd1.mesh(STONE).push_polygon_prism(poly, -0.5, 0.0);
        }
        lod1.push(fnd1.into_node("struct_1_mesh".into()));
        collision.push(Node::mesh("struct_1_col", fnd_col));

        // Color por edificio (referencia sin sufijo de parte): las partes de un mismo
        // edificio comparten fachada; si no, el solape en planta se ve a parches.
        let styles: Vec<Style> = self
            .buildings
            .iter()
            .map(|b| {
                let mut style = style_of(b, self.seed_mix);
                // Lo que no lleva detalle sigue el color de la fachada que sí.
                if let Some(f) = &b.facade {
                    (style.facade, style.shutter) = palma::plain_colors(f.style, f.tone);
                    style.shutter_dark = style.shutter.map(|c| c * 0.75);
                }
                style
            })
            .collect();
        let facades: Vec<[f32; 3]> = styles.iter().map(|s| s.facade).collect();

        for (bi, b) in self.buildings.iter().enumerate() {
            self.style = styles[bi];
            let poly = self.polys[bi].clone();
            let edges = edges_of(&poly);
            let detailed = detailed_edges(b, &edges);
            let heights = floor_heights(b);
            let floors = heights.len() as u32;
            max_floors = max_floors.max(floors);
            let mut levels = vec![0.0f32];
            for h in &heights {
                levels.push(levels.last().unwrap() + h);
            }
            let top = *levels.last().unwrap();
            // Paños segmentados (v5): cada arista se parte en tramos de
            // ~3,5 m con nodo propio. Antes un paño era la fachada entera
            // (14 m) y las plantas sobre el hueco quedaban suspendidas como
            // un puente apoyado en las aristas vecinas (Nico, 2026-12-20).
            // Con segmentos, romper la planta baja deja sin mayoría de
            // apoyos al tramo de arriba y la columna cae por partes.
            let seg_ranges: Vec<Vec<(f32, f32)>> = edges
                .iter()
                .map(|e| {
                    let n = ((e.len / 3.5).ceil() as usize).max(1);
                    (0..n)
                        .map(|k| (e.len * k as f32 / n as f32, e.len * (k + 1) as f32 / n as f32))
                        .collect()
                })
                .collect();
            let seg_offset: Vec<usize> = seg_ranges
                .iter()
                .scan(0usize, |acc, r| {
                    let o = *acc;
                    *acc += r.len();
                    Some(o)
                })
                .collect();
            let base_id = 10_000 + bi as u32 * 10_000;
            let wall_id = |l: u32, ei: usize, k: usize| {
                base_id + l * 200 + (seg_offset[ei] + k) as u32
            };
            // Acumuladores por planta y tramo (v6): forjado, tabiques y
            // cubierta se segmentan y se reparten entre los nodos de los
            // tramos que los apoyan, en la capa interior (en LOD0 se
            // pasaba el presupuesto de triángulos; el interior tiene
            // holgura y sus superficies horizontales generan escombros).
            // Sin nodos nuevos:
            // el presupuesto s32/s64 no se toca. Antes el forjado entero
            // colgaba del nodo interior del primer tramo y la cubierta de
            // un nodo único apoyado en la mayoría de la planta alta: losas
            // blancas suspendidas sin apoyos (Nico, 2026-12-20).
            let nseg: usize = seg_ranges.iter().map(|r| r.len()).sum();
            let mk_parts = |floors: u32, nseg: usize| -> Vec<Vec<Parts>> {
                (0..floors)
                    .map(|_| (0..nseg).map(|_| Parts::default()).collect())
                    .collect()
            };
            let mut seg_lod0 = mk_parts(floors, nseg);
            let mut seg_lod1 = mk_parts(floors, nseg);
            let mut seg_inner = mk_parts(floors, nseg);
            let mut seg_col: Vec<Vec<Vec<Mesh>>> = (0..floors)
                .map(|_| (0..nseg).map(|_| Vec::new()).collect())
                .collect();
            let mut internal_flags: Vec<Vec<bool>> =
                (0..floors).map(|_| vec![false; nseg]).collect();

            for l in 0..floors {
                let (y0, y1) = (levels[l as usize], levels[l as usize + 1]);
                for (ei, e) in edges.iter().enumerate() {
                    for (k, &(t0, t1)) in seg_ranges[ei].iter().enumerate() {
                        let g = seg_offset[ei] + k;
                        let id = wall_id(l, ei, k);
                        if l == 0 {
                            ground_walls.push(id);
                        }
                        // Apoyos (v7): solo el tramo directamente encima.
                        // Antes cada tramo apoyaba también a los vecinos
                        // de arriba y el de encima hacía de dintel con
                        // 1 de 3 apoyos perdido: la pared entera quedaba
                        // levitando a media altura sobre la brecha
                        // (Nico, 2026-12-20). Por columnas: si el tramo
                        // de abajo cae, cae toda la columna con retardo
                        // progresivo por altura; las columnas vecinas,
                        // apoyadas en su propio tramo, se quedan.
                        let supports = if l + 1 < floors {
                            vec![wall_id(l + 1, ei, k)]
                        } else {
                            Vec::new()
                        };
                        // ¿Tramo interior (pegado a otro volumen más alto)? Solo paño ciego.
                        let mid_out = e.point((t0 + t1) / 2.0, 0.45);
                        let internal = self.polys.iter().enumerate().any(|(j, p)| {
                            j != bi && self.buildings[j].floors > l && point_in_poly(mid_out, p)
                        });
                        let boxes = if internal {
                            Vec::new()
                        } else {
                            let m = e.point((t0 + t1) / 2.0, 0.0);
                            let yaw = libm::atan2f(-e.dir[1], e.dir[0]);
                            vec![[m[0], (y0 + y1) / 2.0, m[1], t1 - t0, y1 - y0, WALL_T, yaw]]
                        };
                        nodes.push(ManifestNode {
                            id,
                            max_hp: 400.0,
                            is_load_bearing: true,
                            is_ground_anchor: false,
                            supports,
                            mesh: None,
                            collider: None,
                            fracture_prefab: None,
                            boxes,
                        });
                        internal_flags[l as usize][g] = internal;
                        let is_door_edge = bi == self.door.0 && ei == self.door.1 && l == 0;
                        // Recorte al tramo: la crujía que cruza el límite se
                        // reparte entre nodos sin sobresalir (sin cuñas).
                        let mut ec = *e;
                        ec.clip = Some((t0, t1));
                        let palma = detailed[ei].zip(b.facade.as_ref()).map(|(detail, facade)| {
                            let front = e.point((t0 + t1) / 2.0, 1.0);
                            palma::Panel {
                                t0,
                                t1,
                                y0,
                                y1,
                                floor: l,
                                floors,
                                miter: end_miters(detail.miter, k, seg_ranges[ei].len()),
                                near: detail.near,
                                lined: l < OPEN_FLOORS,
                                hidden: self.polys.iter().enumerate().any(|(j, p)| {
                                    j != bi && self.buildings[j].floors > l && point_in_poly(front, p)
                                }),
                                index: k,
                                count: seg_ranges[ei].len(),
                                pick: bay_hash(bi, l, t0 + 1.0),
                                style: facade.style,
                                tone: facade.tone,
                                door: is_door_edge.then_some((self.door.2, DOOR_W, DOOR_H)),
                            }
                        });
                        let window = palma.as_ref().filter(|_| !internal).and_then(palma::Panel::inner_opening);
                        let (p0, p1, col, inner_windows) = self.wall(
                            bi,
                            &ec,
                            l,
                            y0,
                            y1,
                            facades[bi],
                            internal,
                            is_door_edge,
                            (t0, t1),
                            palma,
                        );
                        seg_lod0[l as usize][g] = p0;
                        seg_lod1[l as usize][g] = p1;
                        seg_col[l as usize][g] = col;
                        // Interior: revestimiento del tramo.
                        let mut inner = inner_windows;
                        if !internal {
                            let d = -WALL_T / 2.0 - 0.02;
                            let wall_c = inner_color(bi, l);
                            let open = window.filter(|o| l < OPEN_FLOORS && !o.shut());
                            ec.quad_around(&mut inner, wall_c, (t0, t1), (y0, y1), d, open);
                            match (open, window) {
                                (Some(o), _) => self.open_window(&ec, &mut inner, &o, wall_c),
                                (None, Some(o)) => self.shut_window(&ec, &mut inner, &o),
                                _ => {}
                            }
                            // Zócalo alto (banda inferior algo más oscura),
                            // moldura de madera a 0,92 m, rodapié y cornisa:
                            // el revestimiento deja de ser un plano único
                            // (v7, Nico 2026-12-20).
                            let wains = [wall_c[0] * 0.72, wall_c[1] * 0.71, wall_c[2] * 0.68];
                            ec.quad_around(&mut inner, wains, (t0, t1), (y0, y0 + 0.92), d - 0.008, open);
                            ec.quad_around(&mut inner, WOOD, (t0, t1), (y0 + 0.92, y0 + 0.98), d - 0.016, open);
                            ec.quad_around(&mut inner, WOOD, (t0, t1), (y0, y0 + 0.14), d - 0.016, open);
                            ec.quad_inner(&mut inner, TRIM, t0, t1, y1 - 0.18, y1, d - 0.01, true);
                        }
                        seg_inner[l as usize][g] = inner;
                    }
                }
                // Volumen de habitación de la planta.
                let (lo, hi) = bbox(&poly);
                interior.push(Node::mesh(
                    format!("room_vol_{l:02}_{:02}", bi * 10 + l as usize + 1),
                    Mesh::from_boxes(&[crate::mesh::Aabb::new(
                        [lo[0] + 0.3, y0, lo[1] + 0.3],
                        [hi[0] - 0.3, y1 - 0.1, hi[1] - 0.3],
                    )]),
                ));
            }

            // Suelo de cada planta en celdas con nodo propio, tabiques por
            // tramos y muebles sueltos. `supports` solo da un orden de
            // apoyo de reserva: lo que manda son las cajas.
            let mut extra: Vec<(u32, u32)> = Vec::new(); // (sostiene, sostenida)
            let mut piece = |nodes: &mut Vec<ManifestNode>, id: u32, below: u32, max_hp: f32, boxes: Vec<PieceBox>| {
                extra.push((below, id));
                nodes.push(ManifestNode {
                    id,
                    max_hp,
                    is_load_bearing: true,
                    is_ground_anchor: false,
                    supports: Vec::new(),
                    mesh: None,
                    collider: None,
                    fracture_prefab: None,
                    boxes,
                });
            };
            let wall_of = |l: u32, p: [f32; 2]| {
                base_id + l * 200 + nearest_seg(&edges, &seg_ranges, &internal_flags[l as usize], p) as u32
            };
            for l in 0..floors {
                let li = l as usize;
                let mut cells = self.floor_slab_cells(bi, &poly, l, levels[li], home);
                let mut part_inner: Vec<Parts> = (0..nseg).map(|_| Parts::default()).collect();
                let mut part_col: Vec<Vec<Mesh>> = vec![Vec::new(); nseg];
                let mut part_box: Vec<Vec<PieceBox>> = vec![Vec::new(); nseg];
                // Por donde pasa la escalera no hay tabiques ni muebles.
                let void = (Some(bi) == home)
                    .then(|| stair_layout(self.tight, &poly))
                    .flatten()
                    .map(|r| [r.x1, r.z0 - STAIR_PASS_M]);
                self.partitions_pieces(
                    &mut part_inner,
                    &mut part_col,
                    &mut part_box,
                    &edges,
                    &seg_ranges,
                    &internal_flags[li],
                    bi,
                    &poly,
                    l,
                    levels[li],
                    levels[li + 1],
                    void,
                );
                let props = self.furniture_pieces(
                    &mut cells,
                    &mut seg_inner[li],
                    &edges,
                    &seg_ranges,
                    &internal_flags[li],
                    bi,
                    &poly,
                    l,
                    if l == 0 { 0.06 } else { levels[li] },
                    void,
                );
                for (k, cell) in cells.into_iter().enumerate() {
                    let id = SLAB_IDS + base_id + l * 200 + k as u32;
                    let (lo, hi) = bbox(&cell.poly);
                    let b = box_of([lo[0], cell.y.0, lo[1]], [hi[0], cell.y.1, hi[1]]);
                    let below = if l == 0 { 1 } else { wall_of(l - 1, centroid(&cell.poly)) };
                    piece(&mut nodes, id, below, 300.0, vec![b]);
                    let mut m = Mesh::default();
                    m.push_polygon_top(&cell.poly, cell.y.1);
                    m.push_polygon_bottom(&cell.poly, cell.y.0);
                    collision.push(col_node(id, vec![m]));
                    interior.push(cell.parts.into_node(format!("struct_{id}_mesh")));
                }
                for (g, parts) in part_inner.into_iter().enumerate() {
                    if part_box[g].is_empty() {
                        continue;
                    }
                    let id = PARTITION_IDS + base_id + l * 200 + g as u32;
                    let b = part_box[g][0];
                    let below = if l == 0 { 1 } else { wall_of(l - 1, [b[0], b[2]]) };
                    piece(&mut nodes, id, below, 200.0, std::mem::take(&mut part_box[g]));
                    collision.push(col_node(id, std::mem::take(&mut part_col[g])));
                    interior.push(parts.into_node(format!("struct_{id}_mesh")));
                }
                for (k, prop) in props.into_iter().enumerate() {
                    let uid = PROP_IDS + base_id + l * 200 + k as u32;
                    let [x0, y0, z0, x1, y1, z1] = prop.size;
                    let at = [(x0 + x1) / 2.0, y0, (z0 + z1) / 2.0];
                    let (hx, hz, h) = ((x1 - x0) / 2.0, (z1 - z0) / 2.0, y1 - y0);
                    let mut node = prop.parts.into_node(format!("prop_{uid}_mesh"));
                    node.translation = Some(at);
                    interior.push(node);
                    // La colisión se queda en el archivo para la navegación;
                    // en el juego la sustituye la del propio mueble.
                    let mut m = Mesh::default();
                    m.push_face(&[[-hx, h, -hz], [-hx, h, hz], [hx, h, hz], [hx, h, -hz]]);
                    m.push_face(&[[-hx, 0.0, hz], [-hx, 0.0, -hz], [hx, 0.0, -hz], [hx, 0.0, hz]]);
                    let mut col = Node::mesh(format!("prop_{uid}_col"), m);
                    col.translation = Some(at);
                    collision.push(col);
                }
            }

            // Cubierta: una pieza por tramo, apoyada en la planta alta.
            let top_l = (floors - 1) as usize;
            let mut roof0: Vec<Parts> = (0..nseg).map(|_| Parts::default()).collect();
            let mut roof1: Vec<Parts> = (0..nseg).map(|_| Parts::default()).collect();
            let mut roof_col: Vec<Vec<Mesh>> = vec![Vec::new(); nseg];
            let roof_top = roof_pieces(
                self.tight,
                &mut roof0,
                &mut roof1,
                &mut roof_col,
                &edges,
                &seg_ranges,
                &internal_flags[top_l],
                &poly,
                top,
                floors,
                styles[bi],
                &detailed,
                b.facade.as_ref().map(|f| (f.style, f.tone)),
            );
            let mut roof_box: Vec<Vec<PieceBox>> = vec![Vec::new(); nseg];
            for c in grid_cells(self.tight, &poly, 3.0) {
                let g = nearest_seg(&edges, &seg_ranges, &internal_flags[top_l], centroid(&c));
                let (lo, hi) = bbox(&c);
                roof_box[g].push(box_of([lo[0], top, lo[1]], [hi[0], top + 0.16, hi[1]]));
            }
            {
                // El peto o el faldón sobre su tramo de fachada.
                let mut g = 0usize;
                for (ei, e) in edges.iter().enumerate() {
                    for &(t0, t1) in &seg_ranges[ei] {
                        let m = e.point((t0 + t1) / 2.0, 0.0);
                        let yaw = libm::atan2f(-e.dir[1], e.dir[0]);
                        roof_box[g].push([m[0], top + 0.25, m[1], t1 - t0, 0.5, WALL_T, yaw]);
                        g += 1;
                    }
                }
            }
            for g in 0..nseg {
                let id = ROOF_IDS + base_id + g as u32;
                piece(&mut nodes, id, base_id + top_l as u32 * 200 + g as u32, 300.0, std::mem::take(&mut roof_box[g]));
                lod0.push(std::mem::take(&mut roof0[g]).into_node(format!("struct_{id}_mesh")));
                lod1.push(std::mem::take(&mut roof1[g]).into_node(format!("struct_{id}_mesh")));
                collision.push(col_node(id, std::mem::take(&mut roof_col[g])));
            }
            for (below, id) in extra {
                if below == 1 {
                    ground_walls.push(id);
                } else if let Some(n) = nodes.iter_mut().find(|n| n.id == below) {
                    n.supports.push(id);
                }
            }
            max_top = max_top.max(roof_top);
            lod2.mesh(facades[bi]).push_polygon_prism(&poly, 0.0, top);
            let look = b.facade.as_ref().map(|f| (f.style, f.tone));
            if let Some(gable) = gable::over(&poly, &edges, &detailed, look, &styles[bi], floors, top) {
                for c in gable.pieces(&gable.plan, None) {
                    gable.tile(&mut lod2, &c, true);
                }
                let wall = palma::Finish { color: facades[bi], look: None };
                for (ei, e) in edges.iter().enumerate() {
                    gable.close(&mut palma::Pen::new(e, &mut lod2, look), ei, wall, (0.0, e.len), (true, true), (0.0, 0.0), false);
                }
            } else {
                lod2.mesh(if styles[bi].tile_roof { styles[bi].roof } else { styles[bi].flat_roof })
                    .push_polygon_prism(&poly, top, top + 0.7);
            }
            // Huecos en el proxy LOD2: sin ellos, de lejos el edificio es una losa ciega.
            for e in &edges {
                if e.len < 3.0 {
                    continue;
                }
                let mid_out = e.point(e.len / 2.0, 0.45);
                let buried = self.polys.iter().enumerate().any(|(j, p)| {
                    j != bi && self.buildings[j].floors >= floors && point_in_poly(mid_out, p)
                });
                if buried {
                    continue;
                }
                let bays = (((e.len - 1.0) / 3.0) as u32).max(1);
                for l in 0..floors {
                    let y0 = levels[l as usize];
                    for k in 0..bays {
                        let c = e.len * (k as f32 + 0.5) / bays as f32;
                        if c < 0.9 || c > e.len - 0.9 {
                            continue;
                        }
                        e.quad(
                            &mut lod2,
                            GLASS,
                            c - 0.45,
                            c + 0.45,
                            y0 + 0.9,
                            y0 + 2.3,
                            WALL_T / 2.0 + 0.06,
                        );
                    }
                }
            }
            // Volcado de los acumuladores a las escenas.
            for l in 0..floors {
                for (ei, _) in edges.iter().enumerate() {
                    for k in 0..seg_ranges[ei].len() {
                        let g = seg_offset[ei] + k;
                        let id = wall_id(l, ei, k);
                        lod0.push(
                            std::mem::take(&mut seg_lod0[l as usize][g])
                                .into_node(format!("struct_{id}_mesh")),
                        );
                        lod1.push(
                            std::mem::take(&mut seg_lod1[l as usize][g])
                                .into_node(format!("struct_{id}_mesh")),
                        );
                        collision.push(col_node(
                            id,
                            std::mem::take(&mut seg_col[l as usize][g]),
                        ));
                        interior.push(
                            std::mem::take(&mut seg_inner[l as usize][g])
                                .into_node(format!("struct_{id}_mesh")),
                        );
                    }
                }
            }
        }

        // Escalera interior (fase 2 mínima: subir a la planta 1).
        let mut portals: Vec<ManifestPortal> = Vec::new();
        let stair = home.and_then(|b| self.stair(b, &mut interior, &mut collision));
        let main = home.unwrap_or(main);
        let stair_box = stair.as_ref().and_then(|_| {
            let h = floor_heights(&self.buildings[main])[0];
            let run = stair_layout(self.tight, &self.polys[main])?;
            Some(box_of([run.x0, 0.0, run.z0], [run.x1, h, run.z1]))
        });
        if let Some((stair_id, nav_a, nav_b, top_pos)) = stair {
            ground_walls.push(stair_id);
            nodes.push(ManifestNode {
                id: stair_id,
                max_hp: 600.0,
                is_load_bearing: false,
                is_ground_anchor: false,
                supports: Vec::new(),
                mesh: None,
                collider: None,
                fracture_prefab: None,
                boxes: stair_box.into_iter().collect(),
            });
            // La escalera se apoya en los tres tramos de planta baja más
            // cercanos (v6): si caen dos, cae con ellos en vez de quedar
            // la barandilla flotando en pinchos sobre la brecha.
            {
                let edges = edges_of(&self.polys[main]);
                let base_id = 10_000 + main as u32 * 10_000;
                let mut segs: Vec<(f32, u32)> = Vec::new();
                let mut g = 0u32;
                for e in &edges {
                    let n = ((e.len / 3.5).ceil() as usize).max(1);
                    for k in 0..n {
                        let mid = e.point(e.len * (k as f32 + 0.5) / n as f32, 0.0);
                        let d = (mid[0] - top_pos[0]).powi(2) + (mid[1] - top_pos[2]).powi(2);
                        segs.push((d, base_id + g));
                        g += 1;
                    }
                }
                segs.sort_by(|a, b| a.0.total_cmp(&b.0));
                for &(_, seg_id) in segs.iter().take(3) {
                    if let Some(node) = nodes.iter_mut().find(|n| n.id == seg_id) {
                        node.supports.push(stair_id);
                    }
                }
            }
            interior.push(Node::empty("nav_link_1_a", nav_a));
            interior.push(Node::empty("nav_link_1_b", nav_b));
            // Marco del portal entre plantas en el desembarco.
            let mut frame = Parts::default();
            frame.mesh(TRIM).push_oriented_box(
                [top_pos[0] - 0.55, top_pos[1], top_pos[2]],
                [[1.1, 0.0, 0.0], [0.0, 0.12, 0.0], [0.0, 0.0, 0.1]],
            );
            interior.push(frame.into_node("portal_2_frame".into()));
            portals.push(ManifestPortal {
                uid: 2,
                local_pos: top_pos,
                rooms: vec![(main * 10 + 1) as u32, (main * 10 + 2) as u32],
                is_open: true,
                nav_offmesh_link: Some([nav_a, nav_b]),
            });
        }

        if self.lean {
            join_small(&mut nodes, &mut ground_walls, [&mut lod0, &mut lod1, &mut interior, &mut collision]);
        }
        nodes.push(ManifestNode {
            id: 1,
            max_hp: 5000.0,
            is_load_bearing: true,
            is_ground_anchor: true,
            supports: ground_walls,
            mesh: None,
            collider: None,
            fracture_prefab: None,
            boxes: self
                .polys
                .iter()
                .map(|p| {
                    let (lo, hi) = bbox(p);
                    box_of([lo[0], -0.5, lo[1]], [hi[0], 0.0, hi[1]])
                })
                .collect(),
        });
        nodes.sort_by_key(|n| n.id);

        // Portal principal: marco, hoja y colisionador.
        let (door_pos, door_out) = self.door_geometry(&mut lod0, &mut collision);
        // v19: más cerca, para que caiga dentro de las calles estrechas y de la zona por la que se anda.
        let ahead = if self.tight { 4.0 } else { 6.0 };
        portals.insert(
            0,
            ManifestPortal {
                uid: 1,
                local_pos: door_pos,
                rooms: vec![(self.door.0 * 10 + 1) as u32],
                is_open: false,
                nav_offmesh_link: Some([
                    [
                        door_pos[0] + door_out[0] * ahead,
                        0.0,
                        door_pos[2] + door_out[1] * ahead,
                    ],
                    [
                        door_pos[0] - door_out[0] * 1.5,
                        0.0,
                        door_pos[2] - door_out[1] * 1.5,
                    ],
                ]),
            },
        );

        for v in [&mut lod0, &mut lod1, &mut interior, &mut collision] {
            v.sort_by(|a, b| a.name.cmp(&b.name));
        }
        Output {
            nodes,
            portals,
            height_m: max_top,
            floors: max_floors,
            scenes: [
                lod0,
                lod1,
                vec![lod2.into_node("lod2_proxy".into())],
                interior,
                collision,
            ],
        }
    }

    /// Paño de fachada de una arista y planta: (LOD0, LOD1, colisionadores).
    #[allow(clippy::too_many_arguments)]
    fn wall(
        &mut self,
        bi: usize,
        e: &Edge,
        floor: u32,
        y0: f32,
        y1: f32,
        facade: [f32; 3],
        internal: bool,
        is_door_edge: bool,
        seg: (f32, f32),
        palma: Option<palma::Panel>,
    ) -> (Parts, Parts, Vec<Mesh>, Parts) {
        let mut p0 = Parts::default();
        let mut p1 = Parts::default();
        let mut inner = Parts::default();
        let mut col: Vec<Mesh> = Vec::new();
        let half = WALL_T / 2.0;
        if internal {
            // Arista enterrada en otro volumen (solape en planta de las partes
            // catastrales): sin geometría ni colisión, o quedan muros invisibles
            // dentro del interior y superficies coincidentes que parpadean.
            return (p0, p1, col, inner);
        }
        let door_t = self.door.2;
        // Paño principal del tramo (con hueco de puerta si toca) y su colisión.
        let spans: Vec<(f32, f32, f32, f32)> = if is_door_edge {
            vec![
                (0.0, door_t - DOOR_W / 2.0, y0, y1),
                (door_t + DOOR_W / 2.0, e.len, y0, y1),
                (
                    door_t - DOOR_W / 2.0,
                    door_t + DOOR_W / 2.0,
                    y0 + DOOR_H,
                    y1,
                ),
            ]
        } else {
            vec![(0.0, e.len, y0, y1)]
        };
        let spans: Vec<(f32, f32, f32, f32)> = spans
            .into_iter()
            .map(|(a, b, ya, yb)| (a.max(seg.0), b.min(seg.1), ya, yb))
            .filter(|(a, b, _, _)| b - a > 0.01)
            .collect();
        for &(t0, t1, ya, yb) in &spans {
            if palma.is_none() {
                e.bx(&mut p0, facade, t0, t1, ya, yb, -half, half);
                // LOD1: panel a dos caras, no caja (con paños segmentados las
                // cajas se pasaban del presupuesto de LOD1).
                e.quad_double(&mut p1, facade, t0, t1, ya, yb, half);
            }
            // Colisión como panel a dos caras sobre la línea de huella: una caja por
            // paño (12 triángulos) se pasaba del presupuesto de colisión en edificios
            // con muchos paños; el panel (4) basta como barrera para la cápsula.
            let mut m = Mesh::default();
            let q = |t: f32, y: f32| {
                let pt = e.point(t, 0.0);
                [pt[0], y, pt[1]]
            };
            m.push_face(&[q(t0, ya), q(t0, yb), q(t1, yb), q(t1, ya)]);
            // El juego choca con la envolvente de los puntos: la otra cara no añade nada (v20).
            if !self.lean {
                m.push_face(&[q(t0, ya), q(t1, ya), q(t1, yb), q(t0, yb)]);
            }
            col.push(m);
        }
        if let Some(panel) = palma {
            palma::wall(e, &panel, &mut p0, &mut p1);
            return (p0, p1, col, inner);
        }
        if e.len < 2.2 {
            return (p0, p1, col, inner);
        }
        // Zócalo y cornisas.
        if floor == 0 {
            e.bx(&mut p0, STONE, seg.0, seg.1, y0, y0 + 0.55, half, half + 0.07);
            e.quad(&mut p1, STONE, seg.0, seg.1, y0, y0 + 0.55, half + 0.07);
        }
        e.bx(&mut p0, TRIM, seg.0, seg.1, y1 - 0.16, y1, half, half + 0.13);
        e.quad(&mut p1, TRIM, seg.0, seg.1, y1 - 0.16, y1, half + 0.13);

        // Huecos por crujías de ritmo propio del edificio (2,7-3,4 m).
        let bays = (((e.len - 1.0) / self.style.bay_m) as u32).max(1);
        for k in 0..bays {
            let c = e.len * (k as f32 + 0.5) / bays as f32;
            if c + 1.2 < seg.0 || c - 1.2 > seg.1 {
                continue; // la crujía no toca este tramo (si lo cruza, se
                          // dibuja recortada en ambos: sin sobresalir)
            }
            if is_door_edge && (c - door_t).abs() < 1.6 {
                continue;
            }
            if floor == 0 && e.is_front() && e.len >= 4.0 && c > 1.1 && c < e.len - 1.1 {
                self.shopfront(e, c, y0, y1, &mut p0, &mut p1, &mut inner);
            } else if floor == 0 {
                self.window(
                    e,
                    c,
                    y0 + 0.75,
                    y1 - 0.85,
                    1.1,
                    false,
                    &mut p0,
                    &mut p1,
                    &mut inner,
                );
            } else if e.is_front()
                && !self.style.office
                && e.len >= 5.0
                && c > 1.1
                && c < e.len - 1.1
                && (bay_hash(bi, floor, c) % 5) != 0
            {
                // Balcón de hierro en la mayoría de crujías del frente viejo, no en todas.
                self.balcony(e, c, y0, y1, &mut p0, &mut p1, &mut inner);
            } else {
                self.window(
                    e,
                    c,
                    y0 + 0.85,
                    y0 + 2.5,
                    1.05,
                    true,
                    &mut p0,
                    &mut p1,
                    &mut inner,
                );
            }
        }
        (p0, p1, col, inner)
    }

    /// Marco de hueco: cuatro tiras alrededor del cristal (nunca una losa sólida).
    /// Marco de hueco en paneles planos (nunca una losa sólida).
    fn frame(
        &self,
        e: &Edge,
        p: &mut Parts,
        color: [f32; 3],
        c: f32,
        sill: f32,
        head: f32,
        w: f32,
    ) {
        let d = WALL_T / 2.0 + 0.08;
        for s in [-1.0f32, 1.0] {
            let t = c + s * (w / 2.0 + 0.045);
            e.quad(p, color, t - 0.045, t + 0.045, sill - 0.09, head + 0.09, d);
        }
        e.quad(
            p,
            color,
            c - w / 2.0 - 0.09,
            c + w / 2.0 + 0.09,
            head,
            head + 0.09,
            d,
        );
        e.quad(
            p,
            color,
            c - w / 2.0 - 0.09,
            c + w / 2.0 + 0.09,
            sill - 0.09,
            sill,
            d,
        );
    }

    /// Ventana por la que se ve la calle: cantos del hueco, marco, parteluz,
    /// lo que baje la persiana y cristal.
    fn open_window(&self, e: &Edge, inner: &mut Parts, o: &palma::Opening, wall_c: [f32; 3]) {
        let d = -WALL_T / 2.0 - 0.05;
        let c = (o.a.0 + o.a.1) / 2.0;
        self.inner_frame(e, inner, c, o.y.0, o.y.1, o.a.1 - o.a.0);
        e.jambs(inner, wall_c, o.a, o.y, (d - 0.01, o.depth));
        let low = o.y.1 - o.blind;
        e.quad_inner(inner, BLIND, o.a.0, o.a.1, low, o.y.1, o.depth - 0.03, false);
        e.quad_inner(inner, TRIM, c - 0.035, c + 0.035, o.y.0, low, o.depth - 0.02, false);
        e.quad_inner(inner, WINDOW_GLASS, o.a.0, o.a.1, o.y.0, low, o.depth - 0.01, false);
    }

    /// La misma sin abrir el revestimiento: persiana bajada o porticones.
    fn shut_window(&self, e: &Edge, inner: &mut Parts, o: &palma::Opening) {
        let (c, w) = ((o.a.0 + o.a.1) / 2.0, o.a.1 - o.a.0);
        if o.shut() {
            e.quad_inner(inner, BLIND, o.a.0, o.a.1, o.y.0, o.y.1, -WALL_T / 2.0 - 0.05, true);
            self.inner_frame(e, inner, c, o.y.0, o.y.1, w);
        } else {
            self.inner_window(e, inner, c, o.y.0, o.y.1, w);
        }
    }

    /// Ventana sin hueco en el muro: porticones de madera cerrados.
    fn inner_window(&self, e: &Edge, inner: &mut Parts, c: f32, sill: f32, head: f32, w: f32) {
        e.quad_inner(inner, WOOD, c - w / 2.0, c + w / 2.0, sill, head, -WALL_T / 2.0 - 0.05, true);
        self.inner_frame(e, inner, c, sill, head, w);
    }

    /// Marco sobre el revestimiento.
    fn inner_frame(&self, e: &Edge, inner: &mut Parts, c: f32, sill: f32, head: f32, w: f32) {
        let d = -WALL_T / 2.0 - 0.05;
        for s in [-1.0f32, 1.0] {
            let t = c + s * (w / 2.0 + 0.04);
            e.quad_inner(
                inner,
                TRIM,
                t - 0.04,
                t + 0.04,
                sill - 0.08,
                head + 0.08,
                d - 0.01,
                false,
            );
        }
        e.quad_inner(
            inner,
            TRIM,
            c - w / 2.0 - 0.08,
            c + w / 2.0 + 0.08,
            head,
            head + 0.08,
            d - 0.01,
            false,
        );
        e.quad_inner(
            inner,
            TRIM,
            c - w / 2.0 - 0.08,
            c + w / 2.0 + 0.08,
            sill - 0.08,
            sill,
            d - 0.01,
            false,
        );
    }

    /// Persianas mallorquinas: cerradas (con lamas en LOD0) o abiertas a los lados.
    fn shutters(
        &mut self,
        e: &Edge,
        c: f32,
        sill: f32,
        head: f32,
        w: f32,
        p0: &mut Parts,
        p1: &mut Parts,
    ) {
        let half = WALL_T / 2.0;
        if bay_hash(0, (sill * 10.0) as u32, c) % 3 == 0 {
            for s in [-1.0f32, 1.0] {
                let (t0, t1) = if s < 0.0 {
                    (c - w / 2.0, c - 0.02)
                } else {
                    (c + 0.02, c + w / 2.0)
                };
                e.quad(p0, self.style.shutter, t0, t1, sill, head, half + 0.11);
                e.quad(p1, self.style.shutter, t0, t1, sill, head, half + 0.11);
                let mut y = sill + 0.18;
                while y < head - 0.1 {
                    e.quad(
                        p0,
                        self.style.shutter_dark,
                        t0 + 0.04,
                        t1 - 0.04,
                        y,
                        y + 0.04,
                        half + 0.13,
                    );
                    y += 0.32;
                }
            }
        } else {
            for s in [-1.0f32, 1.0] {
                let (t0, t1) = if s < 0.0 {
                    (c - w / 2.0 - 0.52, c - w / 2.0 - 0.06)
                } else {
                    (c + w / 2.0 + 0.06, c + w / 2.0 + 0.52)
                };
                e.quad(p0, self.style.shutter, t0, t1, sill, head, half + 0.07);
                e.quad(p1, self.style.shutter, t0, t1, sill, head, half + 0.07);
                // Lamas de la hoja abierta (solo LOD0).
                let mut y = sill + 0.18;
                while y < head - 0.1 {
                    e.quad(
                        p0,
                        self.style.shutter_dark,
                        t0 + 0.04,
                        t1 - 0.04,
                        y,
                        y + 0.04,
                        half + 0.09,
                    );
                    y += 0.32;
                }
            }
            e.quad(p0, TRIM, c - 0.03, c + 0.03, sill, head, half + 0.08);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn window(
        &mut self,
        e: &Edge,
        c: f32,
        sill: f32,
        head: f32,
        w: f32,
        shutters: bool,
        p0: &mut Parts,
        p1: &mut Parts,
        inner: &mut Parts,
    ) {
        self.inner_window(e, inner, c, sill, head, w);
        let half = WALL_T / 2.0;
        // LOD0: marco, cristal y vierteaguas con volumen. LOD1: cristal y persianas.
        self.frame(e, p0, TRIM, c, sill, head, w);
        e.quad(p0, GLASS, c - w / 2.0, c + w / 2.0, sill, head, half + 0.05);
        e.bx(
            p0,
            TRIM,
            c - w / 2.0 - 0.14,
            c + w / 2.0 + 0.14,
            sill - 0.16,
            sill - 0.07,
            half,
            half + 0.14,
        );
        e.quad(p1, GLASS, c - w / 2.0, c + w / 2.0, sill, head, half + 0.05);
        if self.style.office && shutters {
            // Oficina: hueco corrido oscuro sin persiana mallorquina.
            e.quad(
                p0,
                GREY_DARK,
                c - w / 2.0 - 0.18,
                c + w / 2.0 + 0.18,
                sill - 0.06,
                head + 0.06,
                half + 0.04,
            );
            e.quad(
                p1,
                GREY_DARK,
                c - w / 2.0 - 0.18,
                c + w / 2.0 + 0.18,
                sill - 0.06,
                head + 0.06,
                half + 0.04,
            );
            return;
        }
        if !shutters {
            // Reja de planta baja (solo LOD0).
            for i in 0..5 {
                let t = c - w / 2.0 + w * (i as f32 + 0.5) / 5.0;
                e.quad_double(p0, IRON, t - 0.02, t + 0.02, sill, head, half + 0.11);
            }
            e.bx(
                p0,
                IRON,
                c - w / 2.0,
                c + w / 2.0,
                head - 0.04,
                head,
                half + 0.09,
                half + 0.12,
            );
            return;
        }
        self.shutters(e, c, sill, head, w, p0, p1);
    }

    fn balcony(
        &mut self,
        e: &Edge,
        c: f32,
        y0: f32,
        y1: f32,
        p0: &mut Parts,
        p1: &mut Parts,
        inner: &mut Parts,
    ) {
        let half = WALL_T / 2.0;
        let (sill, head, w) = (y0 + 0.12, (y0 + 2.55).min(y1 - 0.35), 1.15);
        self.inner_window(e, inner, c, sill, head, w);
        self.frame(e, p0, TRIM, c, sill, head, w);
        e.quad(p0, GLASS, c - w / 2.0, c + w / 2.0, sill, head, half + 0.05);
        e.quad(p1, GLASS, c - w / 2.0, c + w / 2.0, sill, head, half + 0.05);
        self.shutters(e, c, sill + 0.1, head, w, p0, p1);
        // Losa y barandilla (solo LOD0).
        e.bx(
            p0,
            STONE,
            c - 0.85,
            c + 0.85,
            y0 - 0.02,
            y0 + 0.1,
            half,
            half + 0.55,
        );
        let rail_y = y0 + 1.0;
        e.bx(
            p0,
            IRON,
            c - 0.85,
            c + 0.85,
            rail_y,
            rail_y + 0.05,
            half + 0.5,
            half + 0.55,
        );
        for s in [-1.0f32, 1.0] {
            let t = c + s * 0.85;
            e.bx(
                p0,
                IRON,
                t - 0.025,
                t + 0.025,
                rail_y,
                rail_y + 0.05,
                half,
                half + 0.55,
            );
            e.bx(
                p0,
                IRON,
                t - 0.025,
                t + 0.025,
                y0 + 0.1,
                rail_y,
                half + 0.5,
                half + 0.55,
            );
        }
        for i in 0..7 {
            let t = c - 0.8 + 1.6 * i as f32 / 6.0;
            e.quad_double(p0, IRON, t - 0.02, t + 0.02, y0 + 0.1, rail_y, half + 0.525);
        }
    }

    /// Planta baja viva (v8): escaparate ancho/alto y luminoso, rótulo de
    /// color sobrio por local (sin texto inventado: los rótulos con texto
    /// los coloca plaza.rs), toldo a franjas color/crema y umbral.
    fn shopfront(
        &mut self,
        e: &Edge,
        c: f32,
        y0: f32,
        y1: f32,
        p0: &mut Parts,
        p1: &mut Parts,
        inner: &mut Parts,
    ) {
        let half = WALL_T / 2.0;
        let (sill, head, w) = (y0 + 0.30, y1 - 0.85, 2.15);
        let sign = SIGN_COLORS[(bay_hash(7, 0, c) % 4) as usize];
        self.inner_window(e, inner, c, sill, head, w);
        self.frame(e, p0, WOOD, c, sill, head, w);
        // Cristal cálido con emisión suave: local encendido, no espejo oscuro.
        let (gt0, gt1) = e.clamped(c - w / 2.0, c + w / 2.0);
        if gt1 - gt0 > 0.01 {
            let p = |t: f32, y: f32| {
                let q = e.point(t, half + 0.06);
                [q[0], y, q[1]]
            };
            p0.mesh_emissive(SHOP_GLASS, 0.28).push_face(&[
                p(gt0, sill),
                p(gt0, head),
                p(gt1, head),
                p(gt1, sill),
            ]);
        }
        e.quad(p1, SHOP_GLASS, c - w / 2.0, c + w / 2.0, sill, head, half + 0.06);
        // Umbral/escalón de piedra ante el escaparate.
        e.bx(p0, STONE, c - w / 2.0 - 0.08, c + w / 2.0 + 0.08,
             y0, y0 + 0.13, half, half + 0.48);
        e.quad(p1, STONE, c - w / 2.0 - 0.08, c + w / 2.0 + 0.08,
               y0, y0 + 0.13, half + 0.48);
        // Rótulo de color sobre el escaparate (banda lisa, sin texto).
        e.bx(p0, sign, c - w / 2.0 - 0.12, c + w / 2.0 + 0.12,
             head + 0.08, head + 0.46, half, half + 0.14);
        e.quad(p1, sign, c - w / 2.0 - 0.12, c + w / 2.0 + 0.12,
               head + 0.08, head + 0.46, half + 0.14);
        for i in 0..4 {
            let t = c - w / 2.0 + w * (i as f32 + 1.0) / 5.0;
            e.quad(p0, WOOD, t - 0.035, t + 0.035, sill, head, half + 0.1);
        }
        // Toldo inclinado a franjas (color del rótulo / crema), proyección
        // 0,8 m: el portal sigue a <1 m de la cara frontal. Franjas como
        // cajas orientadas recortadas al tramo, como el resto de la crujía.
        let (ta, tb) = e.clamped(c - w / 2.0 - 0.18, c + w / 2.0 + 0.18);
        if tb - ta < 0.05 {
            return;
        }
        let stripes = (((tb - ta) / 0.80).ceil() as usize).max(1);
        for i in 0..stripes {
            let (sa, sb) = (
                ta + (tb - ta) * i as f32 / stripes as f32,
                ta + (tb - ta) * (i + 1) as f32 / stripes as f32,
            );
            let color = if i % 2 == 0 { sign } else { AWNING_CREAM };
            let o = e.point(sa, half + 0.05);
            p0.mesh(color).push_oriented_box(
                [o[0], head + 0.52, o[1]],
                [
                    [e.dir[0] * (sb - sa), 0.0, e.dir[1] * (sb - sa)],
                    [e.out[0] * 0.80, -0.34, e.out[1] * 0.80],
                    [0.0, 0.05, 0.0],
                ],
            );
        }
    }

    /// Tabiques interiores de la planta (v5), segmentados entre los
    /// tramos de su planta (v6): antes colgaban enteros del primer tramo
    /// y quedaban como cuñas/pináculos imposibles tras la brecha.
    #[allow(clippy::too_many_arguments)]
    fn partitions_pieces(
        &self,
        target: &mut [Parts],
        col: &mut [Vec<Mesh>],
        part_box: &mut [Vec<PieceBox>],
        edges: &[Edge],
        seg_ranges: &[Vec<(f32, f32)>],
        internal: &[bool],
        bi: usize,
        poly: &[[f32; 2]],
        floor: u32,
        y0: f32,
        y1: f32,
        void: Option<[f32; 2]>,
    ) {
        let (lo, hi) = bbox(poly);
        let (w, d) = (hi[0] - lo[0], hi[1] - lo[1]);
        if w < 6.0 || d < 6.0 || y1 - y0 < 2.2 {
            return;
        }
        let base = inner_color(bi, floor);
        let tone = [base[0] * 0.94, base[1] * 0.94, base[2] * 0.93];
        // Zócalo alto del tabique: banda inferior más oscura con moldura
        // de madera (v7); sin esto era un plano pastel.
        let wains = [base[0] * 0.66, base[1] * 0.65, base[2] * 0.62];
        let h = y1 - 0.04 - y0;
        let fz = 0.38 + 0.09 * ((floor + bi as u32) % 3) as f32;
        let fx = 0.34 + 0.11 * ((floor * 2 + bi as u32) % 3) as f32;
        let z = lo[1] + d * fz;
        let x = lo[0] + w * fx;
        let gap = 0.95;
        let door_h = 2.1f32.min(h - 0.2);
        let gx = (x + 1.6).min(hi[0] - 1.4);
        let gz = (z + d * 0.28).min(hi[1] - 1.4);
        let mut pieces: Vec<BoxPiece> = Vec::new();
        let mut push = |color: [f32; 3], origin: [f32; 3], axes: [[f32; 3]; 3]| {
            pieces.push(BoxPiece { color, emissive: INNER_EMISSIVE, origin, axes, faces_only: true });
        };
        for (xa, xb) in [(lo[0] + 0.35, gx - gap / 2.0), (gx + gap / 2.0, hi[0] - 0.35)] {
            for (xa, xb) in runs_inside(poly, void, xa, xb, z, true) {
                push(tone, [xa, y0, z - 0.06], [[xb - xa, 0.0, 0.0], [0.0, 0.0, 0.12], [0.0, h, 0.0]]);
                push(wains, [xa, y0, z - 0.075], [[xb - xa, 0.0, 0.0], [0.0, 0.0, 0.15], [0.0, 0.92, 0.0]]);
                push(WOOD, [xa, y0 + 0.92, z - 0.085], [[xb - xa, 0.0, 0.0], [0.0, 0.0, 0.17], [0.0, 0.06, 0.0]]);
            }
        }
        // v20: con el marco entero dentro de la planta; antes bastaba con que cayera dentro un trozo.
        let fits = |c: f32, runs: Vec<(f32, f32)>| if self.lean { runs.iter().any(|r| r.0 <= c - gap / 2.0 - 0.04 && r.1 >= c + gap / 2.0 + 0.04) } else { !runs.is_empty() };
        let door_x = fits(gx, runs_inside(poly, void, gx - gap, gx + gap, z, true));
        let door_z = fits(gz, runs_inside(poly, void, gz - gap, gz + gap, x, false));
        if door_x {
            push(
            tone,
            [gx - gap / 2.0, y0 + door_h, z - 0.06],
            [[gap, 0.0, 0.0], [0.0, 0.0, 0.12], [0.0, h - door_h, 0.0]],
            );
        }
        for (za, zb) in [(lo[1] + 0.35, gz - gap / 2.0), (gz + gap / 2.0, hi[1] - 0.35)] {
            for (za, zb) in runs_inside(poly, void, za, zb, x, false) {
                push(tone, [x - 0.06, y0, za], [[0.12, 0.0, 0.0], [0.0, 0.0, zb - za], [0.0, h, 0.0]]);
                push(wains, [x - 0.075, y0, za], [[0.15, 0.0, 0.0], [0.0, 0.0, zb - za], [0.0, 0.92, 0.0]]);
                push(WOOD, [x - 0.085, y0 + 0.92, za], [[0.17, 0.0, 0.0], [0.0, 0.0, zb - za], [0.0, 0.06, 0.0]]);
            }
        }
        if door_z {
            push(
            tone,
            [x - 0.06, y0 + door_h, gz - gap / 2.0],
            [[0.12, 0.0, 0.0], [0.0, 0.0, gap], [0.0, h - door_h, 0.0]],
            );
        }
        for sx in [-1.0f32, 1.0] {
            if door_x {
                push(
                WOOD,
                [gx + sx * gap / 2.0 - 0.04, y0, z - 0.09],
                [[0.08, 0.0, 0.0], [0.0, 0.0, 0.18], [0.0, door_h, 0.0]],
                );
            }
            if door_z {
                push(
                WOOD,
                [x - 0.09, y0, gz + sx * gap / 2.0 - 0.04],
                [[0.18, 0.0, 0.0], [0.0, 0.0, 0.08], [0.0, door_h, 0.0]],
                );
            }
        }
        add_box_pieces(target, edges, seg_ranges, internal, pieces);
        // Colisión del tabique (v9): paneles por tramo con el hueco de
        // puerta libre; antes se atravesaban andando.
        let mut boxes: Vec<[f32; 6]> = Vec::new();
        for (xa, xb) in [(lo[0] + 0.35, gx - gap / 2.0), (gx + gap / 2.0, hi[0] - 0.35)] {
            for (xa, xb) in runs_inside(poly, void, xa, xb, z, true) {
                boxes.push([xa, y0, z - 0.06, xb, y0 + h, z + 0.06]);
            }
        }
        for (za, zb) in [(lo[1] + 0.35, gz - gap / 2.0), (gz + gap / 2.0, hi[1] - 0.35)] {
            for (za, zb) in runs_inside(poly, void, za, zb, x, false) {
                boxes.push([x - 0.06, y0, za, x + 0.06, y0 + h, zb]);
            }
        }
        let all_segs = vec![false; internal.len()];
        for b in &boxes {
            let g = nearest_seg(edges, seg_ranges, &all_segs, [(b[0] + b[3]) / 2.0, (b[2] + b[5]) / 2.0]);
            part_box[g].push(box_of([b[0], b[1], b[2]], [b[3], b[4], b[5]]));
        }
        add_collider_boxes(col, edges, seg_ranges, &all_segs, boxes);
    }

/// Mobiliario básico procedural por planta (v7, Nico 2026-12-20:
    /// interior pastel vacío fuera de la habitación piloto). Salón
    /// (sofá con cojines, alfombra, mesa baja, mueble TV, estantería con
    /// libros, lámpara), dormitorio (cama hecha, armario) y comedor
    /// (mesa y sillas) en los cuadrantes que dejan los tabiques, rotando
    /// por planta/edificio. En planta baja se evita el cuadrante
    /// sureste local: ahí está la habitación piloto Poly Haven de
    /// d1_0_m05_14 y no debe solaparse. Cada pieza se descarta si alguna
    /// esquina cae fuera de la huella (volúmenes en L). Los muebles
    /// Poly Haven de verdad siguen solo en la piloto: instanciarlos en
    /// cada planta dispararía el presupuesto residente de texturas.
    #[allow(clippy::too_many_arguments)]
    fn furniture_pieces(
        &self,
        cells: &mut [SlabCell],
        lining: &mut [Parts],
        edges: &[Edge],
        seg_ranges: &[Vec<(f32, f32)>],
        internal: &[bool],
        bi: usize,
        poly: &[[f32; 2]],
        floor: u32,
        y0: f32,
        void: Option<[f32; 2]>,
    ) -> Vec<Prop> {
        let (lo, hi) = bbox(poly);
        let (w, d) = (hi[0] - lo[0], hi[1] - lo[1]);
        if w < 7.0 || d < 7.0 {
            return Vec::new();
        }
        let fz = 0.38 + 0.09 * ((floor + bi as u32) % 3) as f32;
        let fx = 0.34 + 0.11 * ((floor * 2 + bi as u32) % 3) as f32;
        let (px, pz) = (lo[0] + w * fx, lo[1] + d * fz);
        // Cuadrantes (x0, x1, z0, z1): 1 = sureste local (piloto).
        let quads = [
            (lo[0] + 0.45, px - 0.35, lo[1] + 0.45, pz - 0.35),
            (px + 0.35, hi[0] - 0.45, lo[1] + 0.45, pz - 0.35),
            (lo[0] + 0.45, px - 0.35, pz + 0.35, hi[1] - 0.45),
            (px + 0.35, hi[0] - 0.45, pz + 0.35, hi[1] - 0.45),
        ]
        // Delante de la escalera queda un pasillo libre.
        .map(|q| match void {
            Some([x1, z]) if q.0 < x1 => (q.0, q.1, q.2, q.3.min(z)),
            _ => q,
        });
        // Un cuadrante recortado acaba en el pasillo, no en una pared: ahí no se cuelga cocina ni baño.
        let open = |i: usize| void.is_some_and(|v| quads[i].0 < v[0] && quads[i].3 >= v[1]);
        let seed = (bi as u32 * 31 + floor * 7) as usize;
        let mut living = seed % 4;
        if floor == 0 && living == 1 {
            living = 3;
        }
        let mut bed_q = (living + 2) % 4;
        if floor == 0 && bed_q == 1 {
            bed_q = (living + 1) % 4;
        }
        let mut dining_q = (living + 1) % 4;
        if floor == 0 && dining_q == 1 {
            dining_q = (living + 3) % 4;
        }
        const FABRICS: [[f32; 3]; 4] = [
            [0.36, 0.42, 0.35], // oliva
            [0.54, 0.37, 0.29], // óxido
            [0.33, 0.39, 0.47], // pizarra azulada
            [0.60, 0.53, 0.43], // beige tostado
        ];
        const RUGS: [[f32; 3]; 3] = [[0.42, 0.20, 0.16], [0.20, 0.26, 0.38], [0.45, 0.34, 0.20]];
        let fabric = FABRICS[seed % 4];
        let fabric_light = [fabric[0] * 1.18, fabric[1] * 1.18, fabric[2] * 1.15];
        let rug = RUGS[seed % 3];
        let dark_wood = [0.36, 0.24, 0.15];
        let mut pieces: Vec<BoxPiece> = Vec::new();
        let mut faces: Vec<QuadPiece> = Vec::new();
        let mut colliders: Vec<[f32; 6]> = Vec::new();
        // Caja por esquina mínima y tamaño; se descarta fuera de huella.
        let bx = |pieces: &mut Vec<BoxPiece>,
                      color: [f32; 3],
                      x: f32,
                      y: f32,
                      z: f32,
                      sx: f32,
                      sy: f32,
                      sz: f32| {
            let corners = [[x, z], [x + sx, z], [x, z + sz], [x + sx, z + sz]];
            if corners.iter().all(|&c| point_in_poly(c, poly)) {
                pieces.push(BoxPiece {
                    color,
                    emissive: 0.12,
                    origin: [x, y, z],
                    axes: [[sx, 0.0, 0.0], [0.0, 0.0, sz], [0.0, sy, 0.0]],
                faces_only: false,
                });
            }
        };
        let quad_ok = |q: (f32, f32, f32, f32), min_w: f32, min_d: f32| -> bool {
            q.1 - q.0 >= min_w
                && q.3 - q.2 >= min_d
                && [
                    [q.0, q.2],
                    [q.1, q.2],
                    [q.0, q.3],
                    [q.1, q.3],
                    [(q.0 + q.1) / 2.0, (q.2 + q.3) / 2.0],
                ]
                .iter()
                .all(|&c| point_in_poly(c, poly))
        };

        // Si el cuadrante elegido no cabe en la huella (volúmenes en L),
        // se prueba el siguiente: amueblado en alguna parte visible.
        let pick = |preferred: usize, min_w: f32, min_d: f32, used: &[usize]| -> usize {
            (0..4)
                .map(|k| (preferred + k) % 4)
                .find(|&i| {
                    !used.contains(&i)
                        && !(floor == 0 && i == 1)
                        && quad_ok(quads[i], min_w, min_d)
                })
                .unwrap_or(preferred)
        };
        let living = pick(living, 3.4, 3.2, &[]);
        let bed_q = pick(bed_q, 2.8, 2.6, &[living]);
        let dining_q = pick(dining_q, 2.6, 2.4, &[living, bed_q]);

        // --- Salón ---
        let q = quads[living];
        if quad_ok(q, 3.4, 3.2) {
            let (cx, cz) = ((q.0 + q.1) / 2.0, (q.2 + q.3) / 2.0);
            // Alfombra con cenefa (caras superiores, v9 presupuesto).
            for (color, hw, hd, y) in [
                (rug, 1.35, 1.0, y0 + 0.02),
                ([rug[0] * 1.35, rug[1] * 1.3, rug[2] * 1.25], 1.15, 0.85, y0 + 0.03),
            ] {
                faces.push(QuadPiece {
                    color,
                    emissive: 0.12,
                    pts: [
                        [cx - hw, y, cz - hd],
                        [cx - hw, y, cz + hd],
                        [cx + hw, y, cz + hd],
                        [cx + hw, y, cz - hd],
                    ],
                });
            }
            // Sofá mirando a +Z: base, respaldo, brazos y cojines.
            let sz = cz - 1.45;
            bx(
                &mut pieces,
                fabric,
                cx - 1.05,
                y0 + 0.10,
                sz,
                2.1,
                0.34,
                0.88,
            );
            bx(
                &mut pieces,
                fabric,
                cx - 1.05,
                y0 + 0.10,
                sz,
                2.1,
                0.78,
                0.22,
            );
            bx(
                &mut pieces,
                fabric,
                cx - 1.05,
                y0 + 0.10,
                sz,
                0.24,
                0.62,
                0.88,
            );
            bx(
                &mut pieces,
                fabric,
                cx + 0.81,
                y0 + 0.10,
                sz,
                0.24,
                0.62,
                0.88,
            );
            for i in 0..2 {
                let x = cx - 0.78 + i as f32 * 0.82;
                bx(
                    &mut pieces,
                    fabric_light,
                    x,
                    y0 + 0.44,
                    sz + 0.24,
                    0.76,
                    0.14,
                    0.58,
                );
                bx(
                    &mut pieces,
                    fabric_light,
                    x,
                    y0 + 0.56,
                    sz + 0.20,
                    0.76,
                    0.34,
                    0.14,
                );
            }
            bx(
                &mut pieces,
                rug,
                cx - 0.55,
                y0 + 0.58,
                sz + 0.30,
                0.38,
                0.34,
                0.12,
            );
            // Mesa baja con patas y un libro encima.
            bx(
                &mut pieces,
                dark_wood,
                cx - 0.55,
                y0 + 0.36,
                cz - 0.28,
                1.1,
                0.05,
                0.56,
            );
            for (lx, lz) in [(-0.5, -0.23), (0.44, -0.23), (-0.5, 0.17), (0.44, 0.17)] {
                bx(
                    &mut pieces,
                    dark_wood,
                    cx + lx,
                    y0,
                    cz + lz,
                    0.06,
                    0.36,
                    0.06,
                );
            }
            bx(
                &mut pieces,
                [0.55, 0.45, 0.28],
                cx - 0.2,
                y0 + 0.41,
                cz - 0.12,
                0.30,
                0.04,
                0.22,
            );
            // Mueble TV y televisor enfrente.
            bx(
                &mut pieces,
                dark_wood,
                cx - 0.9,
                y0 + 0.06,
                cz + 1.05,
                1.8,
                0.44,
                0.45,
            );
            bx(
                &mut pieces,
                [0.10, 0.10, 0.11],
                cx - 0.58,
                y0 + 0.52,
                cz + 1.22,
                1.16,
                0.66,
                0.05,
            );
            bx(
                &mut pieces,
                [0.16, 0.22, 0.28],
                cx - 0.54,
                y0 + 0.56,
                cz + 1.20,
                1.08,
                0.58,
                0.02,
            );
            // Estantería con libros contra el lado oeste del cuadrante.
            let (ex, ez) = (q.0 + 0.05, cz - 0.85);
            bx(&mut pieces, dark_wood, ex, y0, ez, 0.32, 1.9, 0.05);
            bx(&mut pieces, dark_wood, ex, y0, ez + 1.65, 0.32, 1.9, 0.05);
            bx(&mut pieces, dark_wood, ex, y0 + 1.85, ez, 0.32, 0.05, 1.7);
            const SPINES: [[f32; 3]; 6] = [
                [0.45, 0.20, 0.16],
                [0.20, 0.30, 0.38],
                [0.55, 0.45, 0.28],
                [0.25, 0.38, 0.26],
                [0.60, 0.55, 0.45],
                [0.35, 0.22, 0.30],
            ];
            for shelf in 0..3 {
                let sy = y0 + 0.08 + shelf as f32 * 0.45;
                bx(&mut pieces, dark_wood, ex, sy, ez, 0.32, 0.04, 1.7);
                let mut z = ez + 0.08;
                let mut k = seed + shelf * 13;
                while z < ez + 1.45 {
                    k = k.wrapping_mul(1103515245).wrapping_add(12345);
                    let bw = 0.05 + ((k >> 16) % 45) as f32 / 1000.0;
                    let bh = 0.24 + ((k >> 20) % 90) as f32 / 1000.0;
                    if (k >> 24) % 9 != 0 {
                        // Lomo como cara frontal (v10: 2 tris; con tapa
                        // eran 4 y los libros ~300 tris/planta).
                        let (fx, fy) = (ex + 0.27, sy + 0.04);
                        faces.push(QuadPiece {
                            color: SPINES[k % 6],
                            emissive: 0.12,
                            pts: [
                                [fx, fy, z],
                                [fx, fy + bh, z],
                                [fx, fy + bh, z + bw],
                                [fx, fy, z + bw],
                            ],
                        });
                    }
                    z += bw + 0.004;
                }
            }
            colliders.push([cx - 1.05, y0, sz, cx + 1.05, y0 + 0.88, cz + 0.28]); // sofá+mesa baja
            colliders.push([cx - 0.9, y0, cz + 1.05, cx + 0.9, y0 + 1.18, cz + 1.5]); // mueble TV + TV
            colliders.push([ex, y0, ez, ex + 0.32, y0 + 1.9, ez + 1.7]); // estantería
            // Lámpara de pie junto al sofá.
            bx(
                &mut pieces,
                IRON,
                cx + 1.30,
                y0,
                sz + 0.15,
                0.05,
                1.45,
                0.05,
            );
            bx(
                &mut pieces,
                [0.92, 0.85, 0.70],
                cx + 1.16,
                y0 + 1.42,
                sz + 0.01,
                0.33,
                0.30,
                0.33,
            );
        }

        // --- Dormitorio ---
        let q = quads[bed_q];
        if quad_ok(q, 2.8, 2.6) {
            let (cx, cz) = ((q.0 + q.1) / 2.0, (q.2 + q.3) / 2.0);
            bx(
                &mut pieces,
                dark_wood,
                cx - 0.78,
                y0 + 0.08,
                cz - 1.05,
                1.56,
                0.26,
                2.1,
            );
            bx(
                &mut pieces,
                dark_wood,
                cx - 0.78,
                y0 + 0.08,
                cz - 1.12,
                1.56,
                0.95,
                0.09,
            );
            bx(
                &mut pieces,
                [0.93, 0.91, 0.86],
                cx - 0.72,
                y0 + 0.34,
                cz - 1.0,
                1.44,
                0.18,
                2.0,
            );
            bx(
                &mut pieces,
                fabric,
                cx - 0.74,
                y0 + 0.50,
                cz - 0.35,
                1.48,
                0.09,
                1.38,
            );
            bx(
                &mut pieces,
                [0.95, 0.93, 0.89],
                cx - 0.62,
                y0 + 0.52,
                cz - 0.95,
                0.55,
                0.13,
                0.38,
            );
            bx(
                &mut pieces,
                [0.95, 0.93, 0.89],
                cx + 0.08,
                y0 + 0.52,
                cz - 0.95,
                0.55,
                0.13,
                0.38,
            );
            // Armario con dos puertas y tiradores.
            let (ax, az) = (q.0 + 0.05, cz - 0.85);
            bx(&mut pieces, dark_wood, ax, y0, az, 0.55, 2.1, 1.7);
            bx(
                &mut pieces,
                [dark_wood[0] * 1.2, dark_wood[1] * 1.2, dark_wood[2] * 1.2],
                ax + 0.55,
                y0 + 0.08,
                az + 0.04,
                0.03,
                1.94,
                0.78,
            );
            bx(
                &mut pieces,
                [dark_wood[0] * 1.2, dark_wood[1] * 1.2, dark_wood[2] * 1.2],
                ax + 0.55,
                y0 + 0.08,
                az + 0.88,
                0.03,
                1.94,
                0.78,
            );
            bx(
                &mut pieces,
                IRON,
                ax + 0.58,
                y0 + 1.0,
                az + 0.78,
                0.03,
                0.22,
                0.03,
            );
            bx(
                &mut pieces,
                IRON,
                ax + 0.58,
                y0 + 1.0,
                az + 0.89,
                0.03,
                0.22,
                0.03,
            );
            colliders.push([cx - 0.78, y0, cz - 1.12, cx + 1.4, y0 + 0.6, cz + 1.05]); // cama+mesilla
            colliders.push([ax, y0, az, ax + 0.58, y0 + 2.1, az + 1.7]); // armario
            // Mesilla con lámpara.
            bx(
                &mut pieces,
                dark_wood,
                cx + 0.95,
                y0,
                cz - 1.0,
                0.45,
                0.5,
                0.4,
            );
            bx(
                &mut pieces,
                [0.92, 0.85, 0.70],
                cx + 1.05,
                y0 + 0.62,
                cz - 0.92,
                0.24,
                0.22,
                0.24,
            );
        }

        // --- Comedor (plantas alternas: presupuesto interior s32) ---
        let dining = (floor + bi as u32) % 2 == 0 && quad_ok(quads[dining_q], 2.6, 2.4);
        let q = quads[dining_q];
        if dining {
            let (cx, cz) = ((q.0 + q.1) / 2.0, (q.2 + q.3) / 2.0);
            bx(
                &mut pieces,
                dark_wood,
                cx - 0.75,
                y0 + 0.72,
                cz - 0.45,
                1.5,
                0.06,
                0.9,
            );
            for (lx, lz) in [(-0.68, -0.38), (0.62, -0.38), (-0.68, 0.32), (0.62, 0.32)] {
                bx(
                    &mut pieces,
                    dark_wood,
                    cx + lx,
                    y0,
                    cz + lz,
                    0.07,
                    0.72,
                    0.07,
                );
            }
            for (chx, chz, back_dz) in [
                (cx - 0.45, cz - 0.95, -0.20),
                (cx + 0.25, cz - 0.95, -0.20),
                (cx - 0.45, cz + 0.62, 0.20),
                (cx + 0.25, cz + 0.62, 0.20),
            ] {
                bx(&mut pieces, fabric, chx, y0 + 0.45, chz, 0.44, 0.07, 0.42);
                bx(
                    &mut pieces,
                    dark_wood,
                    chx,
                    y0 + 0.52,
                    chz + back_dz + if back_dz < 0.0 { 0.0 } else { 0.16 },
                    0.44,
                    0.48,
                    0.06,
                );
                // Patas como dos paneles laterales (presupuesto interior).
                bx(
                    &mut pieces,
                    dark_wood,
                    chx + 0.02,
                    y0,
                    chz + 0.02,
                    0.05,
                    0.45,
                    0.38,
                );
                bx(
                    &mut pieces,
                    dark_wood,
                    chx + 0.37,
                    y0,
                    chz + 0.02,
                    0.05,
                    0.45,
                    0.38,
                );
            }
            colliders.push([cx - 0.75, y0, cz - 1.0, cx + 0.75, y0 + 0.95, cz + 1.0]); // mesa+sillas
        }

        // --- Cocina + baño (v9) en el cuadrante restante ---
        // Sin comedor hay dos cuadrantes libres: cocina en uno y baño en
        // otro. Con comedor, el cuadrante libre se parte en dos mitades
        // con tabique y hueco. En planta baja el cuadrante frontal-este
        // (1) queda para la piloto/hero Quaternius: no se toca.
        let wet = bi == self.main_bi || floor == 0;
        let used = [living, bed_q, if dining { dining_q } else { usize::MAX }];
        let free: Vec<usize> = (0..4)
            .filter(|i| !used.contains(i) && !(floor == 0 && *i == 1) && !open(*i))
            .filter(|&i| {
                let q = quads[i];
                q.1 - q.0 >= 2.2
                    && q.3 - q.2 >= 2.0
                    && point_in_poly([(q.0 + q.1) / 2.0, (q.2 + q.3) / 2.0], poly)
            })
            .collect();
        if wet && free.len() >= 2 {
            kitchen_pieces(&mut pieces, &mut faces, &mut colliders, quads[free[0]], y0, seed, poly);
            bathroom_pieces(&mut pieces, &mut faces, &mut colliders, quads[free[1]], y0, seed, poly);
        } else if wet && free.len() == 1 {
            let q = quads[free[0]];
            let (qw, qd) = (q.1 - q.0, q.3 - q.2);
            if qw >= qd && qw >= 4.4 {
                let mid = (q.0 + q.1) / 2.0;
                split_wall(&mut pieces, &mut colliders, q, mid, true, y0, self.tight.then_some(poly));
                kitchen_pieces(&mut pieces, &mut faces, &mut colliders, (q.0, mid - 0.1, q.2, q.3), y0, seed, poly);
                bathroom_pieces(&mut pieces, &mut faces, &mut colliders, (mid + 0.1, q.1, q.2, q.3), y0, seed, poly);
            } else if qd >= 4.4 {
                let mid = (q.2 + q.3) / 2.0;
                split_wall(&mut pieces, &mut colliders, q, mid, false, y0, self.tight.then_some(poly));
                kitchen_pieces(&mut pieces, &mut faces, &mut colliders, (q.0, q.1, q.2, mid - 0.1), y0, seed, poly);
                bathroom_pieces(&mut pieces, &mut faces, &mut colliders, (q.0, q.1, mid + 0.1, q.3), y0, seed, poly);
            } else if qw >= 2.6 && qd >= 2.2 {
                // Cuadrante justo: cocina completa y baño mínimo en L
                // comparten la estancia (piso pequeño de verdad).
                kitchen_pieces(&mut pieces, &mut faces, &mut colliders, q, y0, seed, poly);
            }
        }
        // Cada caja de colisión es un mueble; sus piezas son las que caen
        // dentro. Lo bajo que sobra (alfombras) va con el suelo y lo alto
        // (azulejos, armarios colgados) con el revestimiento de la pared.
        let mut props: Vec<Prop> = colliders
            .into_iter()
            .filter(|b| b[3] - b[0] > 0.03 && b[4] - b[1] > 0.03 && b[5] - b[2] > 0.03)
            .map(|size| Prop { size, parts: Parts::default() })
            .collect();
        let owner = |props: &[Prop], c: [f32; 3]| {
            props.iter().position(|p| {
                let b = p.size;
                c[0] > b[0] - 0.12 && c[0] < b[3] + 0.12 && c[2] > b[2] - 0.12 && c[2] < b[5] + 0.12 && c[1] < b[4] + 0.45
            })
        };
        let all_segs = vec![false; internal.len()];
        for piece in pieces {
            let mut c = piece.origin;
            for ax in &piece.axes {
                for i in 0..3 {
                    c[i] += ax[i] / 2.0;
                }
            }
            if let Some(k) = owner(&props, c) {
                let b = props[k].size;
                let at = [(b[0] + b[3]) / 2.0, b[1], (b[2] + b[5]) / 2.0];
                let o = piece.origin;
                let mesh = props[k].parts.mesh_emissive(piece.color, piece.emissive);
                let origin = [o[0] - at[0], o[1] - at[1], o[2] - at[2]];
                let thin = piece
                    .axes
                    .iter()
                    .map(|a| (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt())
                    .fold(f32::MAX, f32::min)
                    < 0.09;
                if piece.faces_only || thin {
                    mesh.push_oriented_box_faces(origin, piece.axes);
                } else {
                    mesh.push_oriented_box(origin, piece.axes);
                }
            } else if c[1] < y0 + 0.4 && let Some(cell) = cell_at(cells, [c[0], c[2]]) {
                cells[cell].parts.mesh_emissive(piece.color, piece.emissive).push_oriented_box(piece.origin, piece.axes);
            } else {
                add_box_pieces(lining, edges, seg_ranges, &all_segs, vec![piece]);
            }
        }
        for face in faces {
            let mut c = [0.0f32; 3];
            for p in &face.pts {
                for i in 0..3 {
                    c[i] += p[i] / 4.0;
                }
            }
            if c[1] > y0 + 0.05 && let Some(k) = owner(&props, c) {
                let b = props[k].size;
                let at = [(b[0] + b[3]) / 2.0, b[1], (b[2] + b[5]) / 2.0];
                let pts = face.pts.map(|p| [p[0] - at[0], p[1] - at[1], p[2] - at[2]]);
                props[k].parts.mesh_emissive(face.color, face.emissive).push_face(&pts);
            } else if c[1] < y0 + 0.4 && let Some(cell) = cell_at(cells, [c[0], c[2]]) {
                cells[cell].parts.mesh_emissive(face.color, face.emissive).push_face(&face.pts);
            } else {
                add_quad_pieces(lining, edges, seg_ranges, &all_segs, vec![face]);
            }
        }
        props.retain(|p| !p.parts.0.is_empty());
        props
    }

    /// Suelo de la planta en celdas de hasta 5 m, con hueco de escalera en el
    /// edificio principal. Cada celda es una pieza propia (v12).
    fn floor_slab_cells(&self, bi: usize, poly: &[[f32; 2]], floor: u32, y0: f32, home: Option<usize>) -> Vec<SlabCell> {
        let mut out = Vec::new();
        // (polígono, capas: color, emisión, y inferior, y superior)
        type Layer = ([f32; 3], f32, f32, f32);
        let mut slabs: Vec<(Vec<[f32; 2]>, Vec<Layer>)> = Vec::new();
        if floor == 0 {
            slabs.push((poly.to_vec(), vec![(FLOOR_WOOD, 0.45, 0.0, 0.06)]));
        } else if Some(bi) == home
            && let Some(run) = stair_layout(self.tight, poly)
        {
            // Sin forjado sobre el tramo (z trasera) salvo el desembarco (x final).
            let below = clip(poly, 1, run.z0, true);
            let back = clip(poly, 1, run.z0, false);
            let landing = clip(&back, 0, run.x1, false);
            for p in [below, landing] {
                slabs.push((
                    p,
                    vec![
                        ([0.64, 0.60, 0.54], INNER_EMISSIVE, y0 - 0.25, y0 - 0.06),
                        (FLOOR_WOOD, 0.45, y0 - 0.06, y0),
                    ],
                ));
            }
        } else {
            slabs.push((
                poly.to_vec(),
                vec![
                    ([0.64, 0.60, 0.54], INNER_EMISSIVE, y0 - 0.25, y0 - 0.06),
                    (FLOOR_WOOD, 0.45, y0 - 0.06, y0),
                ],
            ));
        }
        for (p, layers) in &slabs {
            // Celdas de 3,4 m (v9: a 2,2 m el forjado solo se comía
            // ~7.800 tris del interior de la torre este; v10 a 3,4 m
            // para que quepa cocina/baño por planta en el volumen
            // principal; el borde roto sigue escalonado por celdas).
            for cell in if self.lean { even_cells(p, 6.0) } else { grid_cells(self.tight, p, 5.0) } {
                let mut parts = Parts::default();
                // Capa inferior: fondo y canto. Capa superior: solo la
                // cara de arriba (suelo de madera), sin prisma duplicado.
                let (color, emissive, ya, _) = layers[0];
                let y_top = layers.last().unwrap().3;
                parts
                    .mesh_emissive(color, emissive)
                    .push_polygon_prism_open(&cell, ya, y_top);
                // En planta baja solo hay una capa, y también lleva tapa.
                let (color, emissive, _, yb) = *layers.last().unwrap();
                // Tarima con variación por celda (v7): el suelo de un
                // solo tono se leía como plano de color tras la brecha.
                let c = centroid(&cell);
                let hash = ((c[0] * 7.13).sin() * 43758.5 + (c[1] * 3.71).cos() * 12543.2)
                    .fract()
                    .abs();
                let shade = 0.88 + hash * 0.24;
                let varied = [
                    (color[0] * shade).min(1.0),
                    (color[1] * shade).min(1.0),
                    (color[2] * shade * 0.98).min(1.0),
                ];
                parts.mesh_emissive(varied, emissive).push_polygon_top(&cell, yb);
                out.push(SlabCell { poly: cell, parts, y: (ya, y_top) });
            }
        }
        out
    }

    /// Volumen que lleva la escalera: el mayor de dos plantas o más en el que cabe.
    /// En un frente agrupado, el mayor de todos puede ser un bajo comercial.
    fn stair_building(&self) -> Option<usize> {
        let area = |i: usize| {
            let (lo, hi) = bbox(&self.polys[i]);
            (hi[0] - lo[0]) * (hi[1] - lo[1])
        };
        // A igual tamaño, el primero.
        (0..self.buildings.len()).rev().filter(|&i| self.buildings[i].floors >= 2 && stair_layout(self.tight, &self.polys[i]).is_some()).max_by(|&a, &b| area(a).total_cmp(&area(b)))
    }

    fn stair(
        &self,
        main: usize,
        interior: &mut Vec<Node>,
        collision: &mut Vec<Node>,
    ) -> Option<(u32, [f32; 3], [f32; 3], [f32; 3])> {
        let b = &self.buildings[main];
        if b.floors < 2 {
            return None;
        }
        let poly = &self.polys[main];
        let ground_h = floor_heights(b)[0];
        let run = stair_layout(self.tight, poly)?;
        let id = 900_000;
        let mut parts = Parts::default();
        let steps = 23u32;
        let rise = ground_h / steps as f32;
        let going = (run.x1 - run.x0) / (steps - 1) as f32;
        for i in 0..steps - 1 {
            let x = run.x0 + i as f32 * going;
            parts.mesh_emissive(STONE, 0.9).push_oriented_box(
                [x, 0.0, run.z0],
                [
                    [going, 0.0, 0.0],
                    [0.0, (i + 1) as f32 * rise, 0.0],
                    [0.0, 0.0, run.z1 - run.z0],
                ],
            );
        }
        // Barandilla del lado abierto, hasta donde se sale al piso.
        let railed = run.x1 - STAIR_EXIT_M - run.x0;
        let climb = ground_h * railed / (run.x1 - run.x0);
        for i in 0..8 {
            let x = run.x0 + railed * i as f32 / 7.0;
            let y = climb * i as f32 / 7.0;
            parts.mesh(IRON).push_oriented_box(
                [x, y, run.z0],
                [[0.04, 0.0, 0.0], [0.0, 0.95, 0.0], [0.0, 0.0, 0.04]],
            );
        }
        parts.mesh(WOOD).push_oriented_box(
            [run.x0, 0.95, run.z0],
            [
                [railed, climb, 0.0],
                [0.0, 0.05, 0.0],
                [0.0, 0.0, 0.07],
            ],
        );
        for i in 0..11 {
            let x = run.x0 + railed * i as f32 / 10.0;
            parts.mesh(IRON).push_oriented_box(
                [x, ground_h, run.z0],
                [[0.04, 0.0, 0.0], [0.0, 0.95, 0.0], [0.0, 0.0, 0.04]],
            );
        }
        parts.mesh(WOOD).push_oriented_box(
            [run.x0, ground_h + 0.95, run.z0 - 0.02],
            [
                [railed, 0.0, 0.0],
                [0.0, 0.05, 0.0],
                [0.0, 0.0, 0.08],
            ],
        );
        interior.push(parts.into_node(format!("struct_{id}_mesh")));
        let mut col = Mesh::wedge(run.x0, run.x1, 0.0, ground_h, run.z0, run.z1);
        col.push_box(crate::mesh::Aabb::new(
            [run.x1, ground_h - 0.25, run.z0],
            [run.x1 + 1.2, ground_h, run.z1],
        ));
        collision.push(Node::mesh(format!("struct_{id}_col"), col));
        Some((
            id,
            [run.x0 - 0.8, 0.0, (run.z0 + run.z1) / 2.0],
            [run.x1 + 0.8, ground_h, (run.z0 + run.z1) / 2.0],
            [run.x1 + 0.6, ground_h, (run.z0 + run.z1) / 2.0],
        ))
    }

    /// Marco, hoja y colisionador de la puerta; devuelve (posición, normal exterior).
    fn door_geometry(
        &self,
        lod0: &mut Vec<Node>,
        collision: &mut Vec<Node>,
    ) -> ([f32; 3], [f32; 2]) {
        let (bi, ei, t) = self.door;
        let edges = edges_of(&self.polys[bi]);
        let e = edges[ei];
        let half = WALL_T / 2.0;
        let mut frame = Parts::default();
        for s in [-1.0f32, 1.0] {
            let c = t + s * (DOOR_W / 2.0 + 0.07);
            e.bx(
                &mut frame,
                TRIM,
                c - 0.11,
                c + 0.11,
                0.0,
                DOOR_H + 0.14,
                half - 0.06,
                half + 0.12,
            );
        }
        e.bx(
            &mut frame,
            TRIM,
            t - DOOR_W / 2.0 - 0.18,
            t + DOOR_W / 2.0 + 0.18,
            DOOR_H,
            DOOR_H + 0.2,
            half - 0.06,
            half + 0.12,
        );
        // Escalón de piedra.
        e.bx(
            &mut frame,
            STONE,
            t - DOOR_W / 2.0 - 0.25,
            t + DOOR_W / 2.0 + 0.25,
            -0.02,
            0.09,
            half,
            half + 0.55,
        );
        lod0.push(frame.into_node("portal_1_frame".into()));
        // Hoja doble en un solo nodo con bisagra en el lado izquierdo.
        let hinge = e.point(t - DOOR_W / 2.0, 0.0);
        let mut leaf = Parts::default();
        let local = Edge {
            a: [0.0, 0.0],
            dir: e.dir,
            out: e.out,
            len: DOOR_W,
            clip: None,
        };
        local.bx(
            &mut leaf,
            SHUTTER_DARK,
            0.02,
            DOOR_W - 0.02,
            0.02,
            DOOR_H - 0.02,
            -0.03,
            0.03,
        );
        for s in [0.25f32, 0.75] {
            let c = DOOR_W * s;
            local.bx(
                &mut leaf,
                GLASS,
                c - 0.24,
                c + 0.24,
                1.15,
                DOOR_H - 0.35,
                0.03,
                0.055,
            );
            local.bx(
                &mut leaf,
                SHUTTER,
                c - 0.24,
                c + 0.24,
                0.25,
                0.95,
                0.03,
                0.05,
            );
        }
        let mut leaf_node = leaf.into_node("portal_1_leaf".into());
        leaf_node.translation = Some([hinge[0], 0.0, hinge[1]]);
        lod0.push(leaf_node);
        let mut col = Mesh::default();
        let o = e.point(t - DOOR_W / 2.0, -0.04);
        col.push_oriented_box(
            [o[0], 0.0, o[1]],
            [
                [e.dir[0] * DOOR_W, 0.0, e.dir[1] * DOOR_W],
                [e.out[0] * 0.08, 0.0, e.out[1] * 0.08],
                [0.0, DOOR_H, 0.0],
            ],
        );
        collision.push(Node::mesh("portal_1_col", col));
        let c = e.point(t, half);
        ([c[0], 0.0, c[1]], e.out)
    }
}

/// Paso libre delante de la escalera y a su salida (m).
const STAIR_PASS_M: f32 = 0.9;
/// Tramo final sin barandilla, por donde se sale al piso (m).
const STAIR_EXIT_M: f32 = 1.2;

struct StairRun {
    x0: f32,
    x1: f32,
    z0: f32,
    z1: f32,
}

/// Tramo recto pegado a la trasera (+Z) del edificio principal. `None` si no cabe.
fn stair_layout(tight: bool, poly: &[[f32; 2]]) -> Option<StairRun> {
    let (lo, hi) = bbox(poly);
    if hi[0] - lo[0] < 11.0 || hi[1] - lo[1] < 5.0 {
        return None;
    }
    // Tramo recto pegado a la trasera (+Z) si cabe; si la huella es irregular o el
    // volumen viene desplazado en un frente agrupado, se buscan otras bandas/fondos.
    // Primero, donde quepa entera con su pie y su desembarco; si no hay sitio, donde quepan sus esquinas.
    tight.then(|| stair_band(poly, lo, hi, true)).flatten().or_else(|| stair_band(poly, lo, hi, false))
}

/// Primera banda libre: caen dentro su centro y sus esquinas o, con `whole`, los dos lados enteros.
fn stair_band(poly: &[[f32; 2]], lo: [f32; 2], hi: [f32; 2], whole: bool) -> Option<StairRun> {
    let mut z0 = hi[1] - 1.75;
    while z0 > lo[1] + 0.4 {
        let mut x0 = lo[0] + 2.2;
        while x0 + 6.2 < hi[0] - 0.4 {
            let run = StairRun {
                x0,
                x1: x0 + 6.2,
                z0,
                z1: z0 + 1.2,
            };
            let (a, b, steps) = if whole { (run.x0 - STAIR_PASS_M, run.x1 + STAIR_EXIT_M, 16) } else { (run.x0, run.x1, 1) };
            let along = |k: usize| if k == steps { b } else { a + (b - a) * k as f32 / steps as f32 };
            let inside = point_in_poly([(run.x0 + run.x1) / 2.0, (run.z0 + run.z1) / 2.0], poly)
                && (0..=steps).all(|k| [run.z0, run.z1].iter().all(|z| point_in_poly([along(k), *z], poly)));
            if inside {
                return Some(run);
            }
            x0 += 1.1;
        }
        z0 -= 1.1;
    }
    None
}

/// Cubierta segmentada entre los tramos de la planta alta (v6): teja a
/// cuatro aguas solo en bajos/históricos; azotea plana con peto en bloques
/// altos y oficinas. Antes era un nodo único apoyado en la mayoría de la
/// planta: al caer media fachada quedaba la losa entera suspendida.
/// Devuelve la cota superior.
#[allow(clippy::too_many_arguments)]
fn roof_pieces(
    tight: bool,
    lod0: &mut [Parts],
    lod1: &mut [Parts],
    col: &mut [Vec<Mesh>],
    edges: &[Edge],
    seg_ranges: &[Vec<(f32, f32)>],
    internal: &[bool],
    poly: &[[f32; 2]],
    top: f32,
    floors: u32,
    style: Style,
    detailed: &[Option<Detail>],
    look: Option<(FacadeStyle, FacadeTone)>,
) -> f32 {
    let (blo, bhi) = bbox(poly);
    let huge = (bhi[0] - blo[0]) * (bhi[1] - blo[1]) > 400.0;
    // Peto/remate por tramo (nunca la arista entera en un solo nodo).
    let parapet = |lod0: &mut [Parts], lod1: &mut [Parts], h: f32, cap: bool| {
        let mut g = 0usize;
        for (ei, e) in edges.iter().enumerate() {
            for (k, &(t0, t1)) in seg_ranges[ei].iter().enumerate() {
                if let (Some(detail), Some(look)) = (detailed[ei], look) {
                    let miter = end_miters(detail.miter, k, seg_ranges[ei].len());
                    palma::parapet(e, &mut lod0[g], look, (t0, t1), top, h, cap, miter, detail.near, false);
                    palma::parapet(e, &mut lod1[g], look, (t0, t1), top, h, cap, miter, false, !detail.near);
                    g += 1;
                    continue;
                }
                for target in [&mut *lod0, &mut *lod1] {
                    e.bx(&mut target[g], style.facade, t0, t1, top, top + h, -0.14, 0.14);
                    if cap {
                        e.bx(
                            &mut target[g],
                            TRIM,
                            t0,
                            t1,
                            top + h,
                            top + h + 0.13,
                            -0.18,
                            0.18,
                        );
                    }
                }
                g += 1;
            }
        }
    };
    if let Some(gable) = gable::over(poly, edges, detailed, look, &style, floors, top) {
        // Cielo raso del último piso; encima, la teja de cada tramo.
        add_prism_cells(tight, &mut [&mut *lod0], edges, seg_ranges, internal, poly, 3.0, TRIM, 0.0, top - 0.05, top + 0.06);
        for c in gable.pieces(&gable.plan, Some(3.0)) {
            let g = nearest_seg(edges, seg_ranges, internal, centroid(&c));
            gable.tile(&mut lod0[g], &c, false);
            gable.tile(&mut lod1[g], &c, false);
        }
        for (at, parts) in gable.extras() {
            let g = nearest_seg(edges, seg_ranges, internal, at);
            lod1[g].join(&parts);
            lod0[g].join(&parts);
        }
        for c in gable.pieces(&gable.plan, Some(6.0)) {
            col[nearest_seg(edges, seg_ranges, internal, centroid(&c))].push(gable.solid(&c));
        }
        let mut g = 0usize;
        for (ei, e) in edges.iter().enumerate() {
            let count = seg_ranges[ei].len();
            for (k, &span) in seg_ranges[ei].iter().enumerate() {
                let miter = detailed[ei].map_or((0.0, 0.0), |d| end_miters(d.miter, k, count));
                for parts in [&mut lod0[g], &mut lod1[g]] {
                    let mut pen = palma::Pen::new(e, parts, look);
                    let wall = pen.wall();
                    gable.close(&mut pen, ei, wall, span, (k == 0, k + 1 == count), miter, true);
                }
                g += 1;
            }
        }
        return gable.crest();
    }
    if !style.tile_roof || huge {
        // Azotea plana con peto (también en volúmenes enormes tipo Caputxins, donde
        // una pirámide de teja sobre toda la huella sería una losa inventada).
        add_prism_cells(
            tight,
            &mut [lod0, lod1],
            edges,
            seg_ranges,
            internal,
            poly,
            3.0,
            style.flat_roof,
            0.0,
            top,
            top + 0.16,
        );
        parapet(lod0, lod1, 0.85, true);
        // Casetón de escalera/ático retranqueado, en celdas como el resto.
        let (lo, hi) = bbox(poly);
        let (cx, cz) = ((lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0);
        let (w, d) = ((hi[0] - lo[0]) * 0.34, (hi[1] - lo[1]) * 0.4);
        if w > 2.0 && d > 2.0 {
            let rect = vec![
                [cx - w / 2.0, cz - d / 2.0],
                [cx + w / 2.0, cz - d / 2.0],
                [cx + w / 2.0, cz + d / 2.0],
                [cx - w / 2.0, cz + d / 2.0],
            ];
            add_prism_cells(
                tight,
                &mut [lod0, lod1],
                edges,
                seg_ranges,
                internal,
                &rect,
                3.0,
                style.facade,
                0.0,
                top + 0.16,
                top + 2.36,
            );
            let cap: Vec<[f32; 2]> = rect
                .iter()
                .map(|p| {
                    [
                        cx + (p[0] - cx) * (w + 0.3) / w,
                        cz + (p[1] - cz) * (d + 0.3) / d,
                    ]
                })
                .collect();
            add_prism_cells(
                tight,
                &mut [lod0, lod1],
                edges,
                seg_ranges,
                internal,
                &cap,
                3.0,
                style.flat_roof,
                0.0,
                top + 2.36,
                top + 2.5,
            );
        }
        // v8: segundo casetón menor desplazado (caja de escalera/maquinaria)
        // y patio retranqueado oscuro, solo si caben dentro de la huella:
        // la azotea real de Palma es un collage, no una losa con un bulto.
        let (bw, bd) = (hi[0] - lo[0], hi[1] - lo[1]);
        let rect_in = |cx: f32, cz: f32, w: f32, d: f32| -> Option<Vec<[f32; 2]>> {
            let r = vec![
                [cx - w / 2.0, cz - d / 2.0],
                [cx + w / 2.0, cz - d / 2.0],
                [cx + w / 2.0, cz + d / 2.0],
                [cx - w / 2.0, cz + d / 2.0],
            ];
            // Esquinas, medios de lado y centro dentro: en huellas en L
            // las esquinas solas dejarían el casetón puenteando el vacío.
            let probes = [r[0], r[1], r[2], r[3], [cx, cz],
                [cx, cz - d / 2.0], [cx, cz + d / 2.0],
                [cx - w / 2.0, cz], [cx + w / 2.0, cz]];
            probes.iter().all(|&p| point_in_poly(p, poly)).then_some(r)
        };
        if bw > 13.0 && bd > 11.0 {
            if let Some(r) = rect_in(cx + bw * 0.30, cz - bd * 0.28, bw * 0.20, bd * 0.24) {
                add_prism_cells(tight, &mut [lod0, lod1], edges, seg_ranges, internal,
                                &r, 3.0, style.facade, 0.0, top + 0.16, top + 1.76);
                add_prism_cells(tight, &mut [lod0, lod1], edges, seg_ranges, internal,
                                &r, 3.0, style.flat_roof, 0.0, top + 1.76, top + 1.90);
            }
            // Patio: hueco oscuro retranqueado con borde de peto bajo; se
            // lee como vacío en sombra desde arriba, no como mancha plana.
            if let Some(r) = rect_in(cx - bw * 0.31, cz + bd * 0.27, bw * 0.22, bd * 0.26) {
                add_prism_cells(tight, &mut [lod0, lod1], edges, seg_ranges, internal,
                                &r, 3.0, [0.19, 0.18, 0.16], 0.0, top + 0.16, top + 0.24);
                let inner_r: Vec<[f32; 2]> = r.iter().map(|p| {
                    let (px, pz) = (cx - bw * 0.31, cz + bd * 0.27);
                    [px + (p[0] - px) * 0.82, pz + (p[1] - pz) * 0.82]
                }).collect();
                add_prism_cells(tight, &mut [lod0, lod1], edges, seg_ranges, internal,
                                &inner_r, 3.0, [0.13, 0.12, 0.11], 0.0, top + 0.24, top + 0.30);
            }
        }
        add_collider_cells(tight, col, edges, seg_ranges, internal, poly, top, top + 0.98);
        return top + 2.5;
    }
    if floors < 2 {
        add_prism_cells(
            tight,
            &mut [lod0, lod1],
            edges,
            seg_ranges,
            internal,
            poly,
            3.0,
            PAVEMENT,
            0.0,
            top,
            top + 0.14,
        );
        parapet(lod0, lod1, 0.5, false);
        add_collider_cells(tight, col, edges, seg_ranges, internal, poly, top, top + 0.5);
        return top + 0.5;
    }
    let (lo, hi) = bbox(poly);
    let c = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0];
    let (w, d) = (hi[0] - lo[0], hi[1] - lo[1]);
    let eave: Vec<[f32; 2]> = poly
        .iter()
        .map(|p| {
            [
                c[0] + (p[0] - c[0]) * (w + 0.7) / w,
                c[1] + (p[1] - c[1]) * (d + 0.7) / d,
            ]
        })
        .collect();
    let ridge_h = 1.55;
    let ridge: Vec<[f32; 2]> = poly
        .iter()
        .map(|p| {
            [
                c[0] + (p[0] - c[0]) * ((w - 11.0).max(w * 0.3)) / w,
                c[1] + (p[1] - c[1]) * ((d - 8.5).max(d * 0.18)) / d,
            ]
        })
        .collect();
    // Alero en celdas y faldones por tramo de su arista: el faldón cae
    // con el tramo de fachada que lo apoya, sin cuñas triangulares sueltas.
    add_prism_cells(
        tight,
        &mut [lod0, lod1],
        edges,
        seg_ranges,
        internal,
        &eave,
        3.0,
        TRIM,
        0.0,
        top - 0.05,
        top + 0.16,
    );
    let n = poly.len();
    let mut g = 0usize;
    for i in 0..n {
        let j = (i + 1) % n;
        let lerp = |a: [f32; 2], b: [f32; 2], t: f32| {
            [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
        };
        for (k, &(t0, t1)) in seg_ranges[i].iter().enumerate() {
            let (f0, f1) = (t0 / edges[i].len, t1 / edges[i].len);
            let (e0, e1) = (lerp(eave[i], eave[j], f0), lerp(eave[i], eave[j], f1));
            let (r0, r1) = (lerp(ridge[i], ridge[j], f0), lerp(ridge[i], ridge[j], f1));
            // v8: faldón con el color propio del edificio y variación por
            // tramo (tejas repuestas/ensuciadas), no naranja uniforme.
            let f = 0.90 + 0.07 * ((k * 7 + i * 3) % 3) as f32;
            let base = if k % 2 == 0 { style.roof } else { ROOF_TOP };
            let color = [base[0] * f, base[1] * f, base[2] * f];
            for target in [&mut *lod0, &mut *lod1] {
                target[g].mesh(color).push_face(&[
                    [e0[0], top + 0.16, e0[1]],
                    [r0[0], top + ridge_h, r0[1]],
                    [r1[0], top + ridge_h, r1[1]],
                    [e1[0], top + 0.16, e1[1]],
                ]);
            }
            g += 1;
        }
    }
    add_prism_cells(
        tight,
        &mut [lod0, lod1],
        edges,
        seg_ranges,
        internal,
        &ridge,
        3.0,
        [style.roof[0] * 0.88, style.roof[1] * 0.85, style.roof[2] * 0.85],
        0.0,
        top + ridge_h - 0.12,
        top + ridge_h,
    );
    add_collider_cells(tight, col, edges, seg_ranges, internal, &eave, top, top + ridge_h);
    top + ridge_h
}

/// Lo que mide una pieza y, según su clase, desde qué medida es pequeña y hasta cuánto puede crecer al unirse.
/// Paredes y tabiques, por su largo (m); forjados y cubiertas, por su superficie (m²).
fn piece_size(id: u32, boxes: &[PieceBox]) -> (f32, f32, f32) {
    let long: f32 = boxes.iter().map(|b| b[3].max(b[5])).sum();
    let area: f32 = boxes.iter().map(|b| b[3] * b[5]).sum();
    match id / SLAB_IDS {
        0 => (long, 2.6, 5.2),
        1 => (area, 13.0, 40.0),
        2 => (long, 2.0, 6.0),
        _ => (area, 12.0, 40.0),
    }
}

/// Une cada pieza pequeña con la más cercana de su clase, su volumen y su planta (v20). Lo que se ve no cambia: la
/// pieza que queda se lleva las cajas, las mallas y lo que sostenía la otra.
///
/// Un tramo de pared enterrado en otro volumen no tiene cajas ni mallas: siempre cede el sitio.
fn join_small(nodes: &mut Vec<ManifestNode>, ground: &mut Vec<u32>, scenes: [&mut Vec<Node>; 4]) {
    let mut groups: BTreeMap<(u32, u32), Vec<(u32, Vec<PieceBox>)>> = BTreeMap::new();
    for n in nodes.iter() {
        groups.entry((n.id / SLAB_IDS, n.id % SLAB_IDS / 200)).or_default().push((n.id, n.boxes.clone()));
    }
    let gap = |a: &(u32, Vec<PieceBox>), b: &(u32, Vec<PieceBox>)| {
        let near = a.1.iter().flat_map(|p| b.1.iter().map(move |q| (p[0] - q[0]).powi(2) + (p[2] - q[2]).powi(2))).fold(f32::MAX, f32::min);
        // Sin cajas no se sabe dónde está: la de número más parecido, que es la de al lado en el contorno.
        if near < f32::MAX { near } else { a.0.abs_diff(b.0) as f32 }
    };
    let mut into: BTreeMap<u32, u32> = BTreeMap::new();
    for list in groups.values_mut() {
        // Las que no caben con ninguna vecina se quedan como están.
        let mut done: Vec<u32> = Vec::new();
        loop {
            let small = (0..list.len())
                .filter(|&i| !done.contains(&list[i].0))
                .map(|i| (piece_size(list[i].0, &list[i].1), i))
                .filter(|((size, least, _), _)| size < least)
                .min_by(|a, b| a.0.0.total_cmp(&b.0.0).then(list[a.1].0.cmp(&list[b.1].0)));
            let Some(((size, _, most), i)) = small else { break };
            let host = (0..list.len())
                .filter(|&j| j != i && (size == 0.0 || size + piece_size(list[j].0, &list[j].1).0 <= most))
                // Una pared enterrada se va antes con una que se vea.
                .min_by(|&a, &b| {
                    let key = |j: usize| (list[j].1.is_empty(), gap(&list[i], &list[j]));
                    let (x, y) = (key(a), key(b));
                    x.0.cmp(&y.0).then(x.1.total_cmp(&y.1)).then(list[a].0.cmp(&list[b].0))
                });
            let Some(j) = host else {
                done.push(list[i].0);
                continue;
            };
            into.insert(list[i].0, list[j].0);
            let boxes = std::mem::take(&mut list[i].1);
            list[j].1.extend(boxes);
            list.remove(i);
        }
    }
    let last = |mut id: u32| {
        while let Some(&next) = into.get(&id) {
            id = next;
        }
        id
    };
    let mut kept: BTreeMap<u32, ManifestNode> = BTreeMap::new();
    let (gone, stay): (Vec<_>, Vec<_>) = std::mem::take(nodes).into_iter().partition(|n| into.contains_key(&n.id));
    kept.extend(stay.into_iter().map(|n| (n.id, n)));
    for n in gone {
        let host = kept.get_mut(&last(n.id)).expect("la pieza a la que se une");
        host.supports.extend(n.supports);
        host.boxes.extend(n.boxes);
    }
    for n in kept.values_mut() {
        n.supports.iter_mut().for_each(|s| *s = last(*s));
        n.supports.sort_unstable();
        n.supports.dedup();
        n.supports.retain(|s| *s != n.id);
    }
    nodes.extend(kept.into_values());
    ground.iter_mut().for_each(|s| *s = last(*s));
    ground.sort_unstable();
    ground.dedup();

    let id_of = |n: &Node| n.name.strip_prefix("struct_")?.split('_').next()?.parse::<u32>().ok();
    for scene in scenes {
        let (gone, stay): (Vec<_>, Vec<_>) = std::mem::take(scene).into_iter().partition(|n| id_of(n).is_some_and(|id| into.contains_key(&id)));
        *scene = stay;
        let place: BTreeMap<u32, usize> = scene.iter().enumerate().filter_map(|(i, n)| Some((id_of(n)?, i))).collect();
        for n in gone {
            let id = last(id_of(&n).expect("solo las de una pieza"));
            let host = &mut scene[place[&id]];
            if n.name.ends_with("_col") {
                let empty = Node::mesh("", Mesh::default());
                let meshes = [std::mem::replace(host, empty), n].into_iter().flat_map(|n| n.mesh.into_iter().chain(n.children.into_iter().filter_map(|c| c.mesh)));
                *host = col_node(id, meshes.collect());
                continue;
            }
            for (mesh, color, glow) in n.colored {
                match host.colored.iter_mut().find(|(m, c, g)| m.look == mesh.look && *c == color && *g == glow) {
                    Some((m, ..)) => m.append(&mesh),
                    None => host.colored.push((mesh, color, glow)),
                }
            }
        }
    }
}

fn col_node(id: u32, meshes: Vec<Mesh>) -> Node {
    if meshes.len() == 1 {
        return Node::mesh(
            format!("struct_{id}_col"),
            meshes.into_iter().next().unwrap(),
        );
    }
    let mut parent = Node::mesh(format!("struct_{id}_col"), Mesh::default());
    parent.mesh = None;
    parent.children = meshes
        .into_iter()
        .enumerate()
        .map(|(i, m)| Node::mesh(format!("struct_{id}_col_part{i}"), m))
        .collect();
    parent
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Las casas grandes de la plaza, con menos piezas (v20): caben en los límites de `budgets.toml`, se ven igual que
    /// antes y no queda nada suelto.
    #[test]
    fn joined_pieces_fit_the_budget_and_look_the_same() {
        let mut seen = 0;
        for d in std::fs::read_dir(city_proto::city::cities_dir().join("palma/parcels")).unwrap().flatten() {
            let m = city_proto::ParcelManifest::from_toml(&std::fs::read_to_string(d.path().join("manifest.toml")).unwrap()).unwrap();
            let city_proto::ManifestSource::Imported { seed, generator_version: 20, buildings, .. } = &m.source else { continue };
            let (old, new) = (generate(*seed, 19, buildings), generate(*seed, 20, buildings));
            let name = d.file_name();
            assert!(new.nodes.len() * 10 < old.nodes.len() * 7, "{name:?}: de {} piezas a {}", old.nodes.len(), new.nodes.len());
            fn all(n: &Node) -> usize {
                n.mesh.iter().chain(n.colored.iter().map(|c| &c.0)).map(Mesh::triangles).sum::<usize>() + n.children.iter().map(all).sum::<usize>()
            }
            let count = |o: &Output, k: usize| o.scenes[k].iter().map(all).sum::<usize>();
            // Por fuera, las mismas caras; las paredes chocan con la mitad.
            assert_eq!([0, 1].map(|k| count(&old, k)), [0, 1].map(|k| count(&new, k)), "{name:?}");
            assert!(count(&new, 4) < count(&old, 4), "{name:?}");
            let ids: std::collections::BTreeSet<u32> = new.nodes.iter().map(|n| n.id).collect();
            assert!(new.nodes.iter().flat_map(|n| &n.supports).all(|s| ids.contains(s)), "{name:?}: sostiene algo que no está");
            for n in new.scenes.iter().flatten() {
                if let Some(id) = n.name.strip_prefix("struct_").and_then(|x| x.split('_').next()?.parse::<u32>().ok()) {
                    assert!(ids.contains(&id), "{name:?}: malla sin pieza, {}", n.name);
                }
            }
            seen += 1;
        }
        assert_eq!(seen, 8);
    }

    #[test]
    fn imported_building_is_deterministic_and_valid() {
        let buildings = vec![ImportedBuilding {
            reference: "0511002DD7801B_part2".into(),
            floors: 2,
            use_: "3_industrial".into(),
            year: Some(1913),
            polygon: vec![[-17.0, -9.0], [21.0, -9.0], [21.0, 3.0], [-17.0, 3.0]],
            facade: None,
        }];
        let a = generate(1913, IMPORTED_GENERATOR_VERSION, &buildings);
        let b = generate(1913, IMPORTED_GENERATOR_VERSION, &buildings);
        assert_eq!(a.nodes, b.nodes);
        assert_eq!(a.portals.len(), 2);
        let nodes: Vec<city_types::StructuralNode> = a
            .nodes
            .iter()
            .map(|n| city_types::StructuralNode {
                id: city_types::StructuralNodeId(n.id),
                gltf_mesh_node: format!("struct_{}_mesh", n.id),
                gltf_collider_node: format!("struct_{}_col", n.id),
                hp: n.max_hp,
                max_hp: n.max_hp,
                is_load_bearing: n.is_load_bearing,
                is_ground_anchor: n.is_ground_anchor,
                supports: n
                    .supports
                    .iter()
                    .map(|&s| city_types::StructuralNodeId(s))
                    .collect(),
                state: city_types::NodeState::Intact,
                fracture_prefab: None,
            })
            .collect();
        city_types::validate_structure(&nodes).unwrap();
    }

    /// v12: suelo y cubierta van en piezas propias de ≤ 5 m, con su caja, y
    /// ningún tabique ni mueble se sale del contorno del edificio.
    /// Desde la calle no se ve asomar nada del interior, tampoco en las plantas cóncavas (v19).
    #[test]
    fn nothing_inside_shows_through_the_facade() {
        use city_proto::city::{cities_dir, installed};
        let (mut seen, mut out_of_place) = (0, Vec::new());
        for d in installed().into_iter().flat_map(|c| std::fs::read_dir(cities_dir().join(c).join("parcels")).into_iter().flatten().flatten()) {
            let m = city_proto::ParcelManifest::from_toml(&std::fs::read_to_string(d.path().join("manifest.toml")).unwrap()).unwrap();
            let city_proto::ManifestSource::Imported { seed, generator_version: v @ 19.., buildings, .. } = &m.source else { continue };
            seen += 1;
            let polys: Vec<_> = buildings.iter().map(|b| ccw_xz(&b.polygon)).collect();
            let gap = |p: [f32; 2]| polys.iter().map(|q| if point_in_poly(p, q) { 0.0 } else { edges_of(q).iter().map(|e| {
                let (u, w) = ((p[0] - e.a[0]) * e.dir[0] + (p[1] - e.a[1]) * e.dir[1], [p[0] - e.a[0], p[1] - e.a[1]]);
                let u = u.clamp(0.0, e.len);
                (w[0] - e.dir[0] * u).hypot(w[1] - e.dir[1] * u)
            }).fold(f32::MAX, f32::min) }).fold(f32::MAX, f32::min);
            for node in generate(*seed, *v, buildings).scenes[3].iter().filter(|n| !n.name.starts_with("room")) {
                let t = node.translation.unwrap_or([0.0; 3]);
                let far = node.mesh.iter().chain(node.colored.iter().map(|c| &c.0)).flat_map(|mesh| &mesh.positions).map(|p| gap([p[0] + t[0], p[2] + t[2]])).fold(0.0, f32::max);
                if far > 0.45 {
                    out_of_place.push(format!("{}: {} sale {far:.2} m", d.file_name().to_string_lossy(), node.name));
                }
            }
        }
        println!("{seen} casas");
        assert!(out_of_place.is_empty(), "{out_of_place:#?}");
    }

    #[test]
    fn slabs_roof_and_partitions_are_own_pieces_inside_the_outline() {
        let (sin, cos) = (0.35f32.sin(), 0.35f32.cos());
        let turned: Vec<[f32; 2]> = [[-17.0f32, -9.0f32], [15.0, -9.0], [15.0, 7.0], [-17.0, 7.0]]
            .iter()
            .map(|p| [p[0] * cos - p[1] * sin, p[0] * sin + p[1] * cos])
            .collect();
        let buildings = vec![ImportedBuilding {
            reference: "test_v12".into(),
            floors: 3,
            use_: "1_residential".into(),
            year: Some(1913),
            polygon: turned.clone(),
            facade: None,
        }];
        let out = generate(1913, IMPORTED_GENERATOR_VERSION, &buildings);
        let poly = ccw_xz(&turned);
        let of = |from: u32| out.nodes.iter().filter(move |n| n.id / 1_000_000 == from / 1_000_000).collect::<Vec<_>>();
        assert!(of(SLAB_IDS).len() >= 3 * 12, "celdas de suelo: {}", of(SLAB_IDS).len());
        assert!(!of(ROOF_IDS).is_empty());
        for n in of(SLAB_IDS) {
            assert!(n.boxes.iter().all(|b| b[3] <= 6.01 && b[5] <= 6.01), "celda demasiado ancha: {:?}", n.boxes);
        }
        // Todo suelo se puede pisar con la vista: tiene cara de arriba.
        let mut floors = 0;
        for n in out.scenes[3].iter().filter(|n| n.name.starts_with("struct_10") && n.name.len() == "struct_1010000_mesh".len()) {
            floors += 1;
            let top = n.colored.iter().any(|(m, _, _)| m.normals.iter().any(|v| v[1] > 0.99));
            assert!(top, "{} no tiene cara de arriba", n.name);
        }
        assert_eq!(floors, of(SLAB_IDS).len());
        assert!(!of(PARTITION_IDS).is_empty());
        for n in of(PARTITION_IDS) {
            for b in &n.boxes {
                for (sx, sz) in [(-0.5, -0.5), (0.5, -0.5), (-0.5, 0.5), (0.5, 0.5)] {
                    let p = [b[0] + b[3] * sx, b[2] + b[5] * sz];
                    assert!(point_in_poly(p, &poly), "el tabique {} atraviesa la fachada en {p:?}", n.id);
                }
            }
        }
        let props = out.scenes[3].iter().filter(|n| n.name.starts_with("prop_")).count();
        assert!(props >= 3, "muebles sueltos: {props}");
    }
    /// v17: del pie de la escalera al piso de arriba no hay nada en medio, sea
    /// cual sea el reparto de tabiques y muebles.
    #[test]
    fn the_stairs_are_clear_from_foot_to_first_floor() {
        let shapes: [&[[f32; 2]]; 3] = [
            &[[-12.0, -8.0], [12.0, -8.0], [12.0, 8.0], [-12.0, 8.0]],
            &[[-9.0, -14.0], [9.0, -14.0], [9.0, 14.0], [-9.0, 14.0]],
            // La de d1_0_m05_14, con entrantes: la escalera acaba contra la pared.
            &[[-11.51, -2.91], [-10.27, -13.0], [12.91, -12.99], [12.38, -8.5], [10.01, -8.49], [9.16, 0.28], [1.81, 0.32], [1.57, -6.19], [-0.87, -6.3], [-1.1, -5.1], [-4.22, -5.28], [-4.33, -2.2]],
        ];
        let small = ImportedBuilding { reference: "vecino".into(), floors: 1, use_: "1_residential".into(), year: Some(1962), polygon: vec![[-60.0, -20.0], [-20.0, -20.0], [-20.0, 20.0], [-60.0, 20.0]], facade: None };
        let mut checked = 0;
        for shape in shapes {
            // El reparto depende del puesto del edificio en la lista.
            for before in 0..4 {
                let mut list = vec![small.clone(); before];
                list.push(ImportedBuilding { reference: "alto".into(), floors: 4, polygon: shape.to_vec(), ..small.clone() });
                let out = generate(7, IMPORTED_GENERATOR_VERSION, &list);
                let poly = ccw_xz(shape);
                let run = stair_layout(true, &poly).expect("cabe la escalera");
                let h = floor_heights(&list[before])[0];
                let clear = ([run.x0 - 0.5, 0.1, run.z0 - 0.7], [run.x1, h + 1.9, run.z1]);
                for n in &out.scenes[4] {
                    let id: u32 = n.name.split('_').nth(1).and_then(|x| x.parse().ok()).unwrap_or(0);
                    let slab = id / 1_000_000 == SLAB_IDS / 1_000_000;
                    if !n.name.starts_with("prop_") && id / 1_000_000 != PARTITION_IDS / 1_000_000 && !slab {
                        continue;
                    }
                    // El suelo de arriba llega hasta el borde del hueco.
                    let clear = if slab { ([run.x0 + 0.1, 0.1, run.z0 + 0.1], [run.x1 - 0.1, h + 1.9, run.z1 - 0.1]) } else { clear };
                    let at = n.translation.unwrap_or_default();
                    for m in n.mesh.iter().chain(n.children.iter().filter_map(|c| c.mesh.as_ref())) {
                        let side = |k: usize, up: bool| m.positions.iter().map(|p| p[k] + at[k]).fold(if up { f32::MIN } else { f32::MAX }, if up { f32::max } else { f32::min });
                        let hit = (0..3).all(|k| side(k, false) < clear.1[k] && side(k, true) > clear.0[k]);
                        assert!(!hit, "{} corta la escalera (edificio {before})", n.name);
                        checked += 1;
                    }
                }
            }
        }
        assert!(checked > 200, "solo {checked} piezas miradas");
    }

    /// v7: apoyos por columna (sin dintel lateral que deje la pared
    /// levitando) y mobiliario básico en el interior generado.
    #[test]
    fn column_supports_and_furnished_interior() {
        let buildings = vec![ImportedBuilding {
            reference: "test_v7".into(),
            floors: 4,
            use_: "1_residential".into(),
            year: Some(1962),
            polygon: vec![[-12.0, -8.0], [12.0, -8.0], [12.0, 8.0], [-12.0, 8.0]],
            facade: None,
        }];
        let out = generate(7, IMPORTED_GENERATOR_VERSION, &buildings);
        for n in &out.nodes {
            if n.id >= 10_000 && n.id < 900_000 {
                // Columna + (en planta baja) la escalera, que se apoya
                // en los tres tramos cercanos con regla de mayoría.
                let column: Vec<u32> =
                    n.supports.iter().copied().filter(|&x| x < 900_000).collect();
                assert!(column.len() <= 1, "nodo {} apoya en {column:?}", n.id);
                if let Some(&sup) = column.first() {
                    assert_eq!(sup, n.id + 200, "apoya solo al tramo de encima");
                }
            }
        }
        // Colores de mobiliario (tejido/alfombra/libros) en la capa interior.
        let mut furniture_prims = 0;
        for node in &out.scenes[3] {
            for (_, color, _) in &node.colored {
                let (r, g, b) = (color[0], color[1], color[2]);
                if (r - g).abs() > 0.08 || (g - b).abs() > 0.10 {
                    furniture_prims += 1;
                }
            }
        }
        assert!(furniture_prims >= 20, "interior amueblado: {furniture_prims} primitivas");
    }
}
