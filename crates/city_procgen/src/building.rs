//! Arquetipo `bloque_residencial`: bloque de viviendas de 2 a 6 plantas con pilares perimetrales,
//! fachadas con ventanas, acceso por la fachada (−Z), escalera recta entre plantas y un volumen de
//! habitación por planta. Generaliza el edificio piloto `d0_0_m01_01` (tools/blender/pilot_build.py).
//!
//! Ids de nodo: 1 = cimentación; planta `l` (0 = baja): pilares `1000·l + 100 + k`, muros
//! `1000·l + 200 + lado`, escalera `1000·l + 300`; forjado sobre la planta `l`: `1000·(l + 1)`.

use crate::glb::Node;
use crate::mesh::{Aabb, Mesh};
use city_proto::{ManifestNode, ManifestPortal, ManifestSize};
use rand_chacha::ChaCha8Rng;
use rand_chacha::rand_core::{Rng, SeedableRng};

/// Altura de planta (m), canto de forjado, pilar, muro: valores del piloto (docs/DECISIONES_FASE1.md §4).
pub const STOREY_H: f32 = 3.5;
const SLAB_T: f32 = 0.3;
const COL: f32 = 0.6;
const WALL_T: f32 = 0.2;
/// Puerta de acceso: hueco 1,00 × 2,10 m; jamba 0,05 m; hoja 0,04 m.
const DOOR_W: f32 = 1.0;
const DOOR_H: f32 = 2.1;
const JAMB: f32 = 0.05;
const LEAF_T: f32 = 0.04;
/// Escalera (CTE DB-SUA 1 §4.2.1 y §4.2.2): contrahuella 17,5 cm, huella 28 cm, ancho 1,00 m,
/// 20 contrahuellas por planta de 3,5 m; altura libre mínima 2,20 m sobre el tramo (§4.2.2).
const RISE: f32 = 0.175;
const GOING: f32 = 0.28;
const RISERS: u32 = 20;
const STAIR_W: f32 = 1.0;
const HEADROOM: f32 = 2.2;
/// Ventanas: antepecho 0,90 m, dintel 2,10 m; paño ciego mínimo entre ventanas 1,40 m.
const SILL: f32 = 0.9;
const WIN_HEAD: f32 = 2.1;
const WIN_GAP: f32 = 1.4;
const WIN_WIDTHS: [f32; 3] = [1.0, 1.2, 1.5];
/// Resistencias (`max_hp`) de los nodos del piloto (docs/DECISIONES_FASE1.md §4).
const HP_FOUNDATION: f32 = 5000.0;
const HP_COLUMN: f32 = 800.0;
const HP_SLAB: f32 = 1500.0;
const HP_WALL: f32 = 300.0;
const HP_STAIR: f32 = 600.0;

/// Parámetros por tamaño: lado de la huella (m), vanos por fachada (impar: la puerta queda en el
/// vano central) y número de plantas admitido.
fn size_params(size: ManifestSize) -> (f32, u32, u32, u32) {
    match size {
        ManifestSize::S16 => (12.0, 1, 2, 3),
        ManifestSize::S32 => (24.0, 3, 2, 5),
        ManifestSize::S64 => (48.0, 5, 3, 6),
    }
}

/// Elemento estructural con su geometría por capa.
struct Element {
    id: u32,
    max_hp: f32,
    load_bearing: bool,
    anchor: bool,
    supports: Vec<u32>,
    lod0: Vec<Aabb>,
    lod1: Vec<Aabb>,
    /// `None`: la malla va en `interior.glb` (escaleras, decisión 2.9).
    in_exterior: bool,
    collider: Collider,
}

enum Collider {
    Boxes(Vec<Aabb>),
    Mesh(Mesh),
}

/// Lados de la planta: fachada (−Z), trasera (+Z), izquierda (−X), derecha (+X).
#[derive(Clone, Copy, PartialEq)]
enum Side {
    Front,
    Back,
    Left,
    Right,
}

const SIDES: [Side; 4] = [Side::Front, Side::Back, Side::Left, Side::Right];

/// Hueco en un muro: [t0, t1] a lo largo del muro, [sill, head] en altura relativa a la planta.
#[derive(Clone, Copy)]
struct Opening {
    t0: f32,
    t1: f32,
    sill: f32,
    head: f32,
}

pub struct Output {
    pub nodes: Vec<ManifestNode>,
    pub portals: Vec<ManifestPortal>,
    pub height_m: f32,
    pub floors: u32,
    /// Escenas por archivo, en el orden de `crate::FILES`.
    pub scenes: [Vec<Node>; 5],
}

pub fn generate(seed: u64, size: ManifestSize) -> Output {
    let (f, bays, min_floors, max_floors) = size_params(size);
    let half = f / 2.0;
    let parcel_half = match size {
        ManifestSize::S16 => 8.0,
        ManifestSize::S32 => 16.0,
        ManifestSize::S64 => 32.0,
    };
    // Determinismo (documento 03 §4, regla 3): ChaCha8 inicializado con `seed`, consumo en orden fijo.
    let mut rng = ChaCha8Rng::seed_from_u64(seed);
    let floors = min_floors + rng.next_u32() % (max_floors - min_floors + 1);
    let win_w = WIN_WIDTHS[(rng.next_u32() % WIN_WIDTHS.len() as u32) as usize];
    let s: f32 = if rng.next_u32() & 1 == 0 { 1.0 } else { -1.0 }; // sentido de la escalera en X
    let wall_h = STOREY_H - SLAB_T;

    // Pilares perimetrales: intervalos [a, b] ocupados a lo largo de cada fachada.
    let mut col_spans: Vec<(f32, f32)> = vec![(-half, -half + COL)];
    for k in 1..bays {
        let c = -half + f * k as f32 / bays as f32;
        col_spans.push((c - COL / 2.0, c + COL / 2.0));
    }
    col_spans.push((half - COL, half));
    let bay_spans: Vec<(f32, f32)> = col_spans.windows(2).map(|w| (w[0].1, w[1].0)).collect();

    // Escalera: tramo recto de `x_low` a `x_high`, ancho en Z [z0, z1].
    let run = (RISERS - 1) as f32 * GOING;
    let x_low = s * (-half + 4.0);
    let x_high = x_low + s * run;
    let (z0, z1) = (half - 7.0, half - 7.0 + STAIR_W);
    // Hueco en el forjado superior desde el primer punto con altura libre ≥ HEADROOM (como el piloto).
    let x_well = x_low + s * (STOREY_H - SLAB_T - HEADROOM - RISE) / (RISE / GOING);
    let (hx0, hx1) = (x_well.min(x_high), x_well.max(x_high));
    let (hz0, hz1) = (z0 - 0.1, z1 + 0.1);

    let mut els: Vec<Element> = Vec::new();
    let level_ids = |l: u32, n_cols: usize, has_stair: bool| -> Vec<u32> {
        let mut v: Vec<u32> = (0..n_cols as u32).map(|k| 1000 * l + 100 + k).collect();
        v.extend((0..4).map(|i| 1000 * l + 200 + i));
        if has_stair {
            v.push(1000 * l + 300);
        }
        v
    };
    let n_cols = 4 * bays as usize;
    let fnd = Aabb::new([-half, -0.5, -half], [half, 0.0, half]);
    els.push(Element {
        id: 1,
        max_hp: HP_FOUNDATION,
        load_bearing: true,
        anchor: true,
        supports: level_ids(0, n_cols, floors > 1),
        lod0: vec![fnd],
        lod1: vec![fnd],
        in_exterior: true,
        collider: Collider::Boxes(vec![fnd]),
    });

    for l in 0..floors {
        let y0 = l as f32 * STOREY_H;
        let has_stair = l + 1 < floors;
        // Pilares: esquinas y vanos intermedios de las cuatro fachadas, sin repetir esquinas.
        let mut cols: Vec<Aabb> = Vec::new();
        let (yb, yt) = (y0, y0 + wall_h);
        for &(a, b) in &col_spans {
            cols.push(Aabb::new([a, yb, -half], [b, yt, -half + COL])); // fachada (incluye esquinas)
            cols.push(Aabb::new([a, yb, half - COL], [b, yt, half])); // trasera
        }
        for &(a, b) in &col_spans[1..col_spans.len() - 1] {
            cols.push(Aabb::new([-half, yb, a], [-half + COL, yt, b])); // izquierda
            cols.push(Aabb::new([half - COL, yb, a], [half, yt, b])); // derecha
        }
        debug_assert_eq!(cols.len(), n_cols);
        for (k, c) in cols.into_iter().enumerate() {
            els.push(Element {
                id: 1000 * l + 100 + k as u32,
                max_hp: HP_COLUMN,
                load_bearing: true,
                anchor: false,
                supports: vec![1000 * (l + 1)],
                lod0: vec![c],
                lod1: vec![c],
                in_exterior: true,
                collider: Collider::Boxes(vec![c]),
            });
        }
        // Muros, uno por fachada: ventanas en LOD0; LOD1 y colisión, un bloque por vano (salvo puerta).
        for (i, side) in SIDES.into_iter().enumerate() {
            let (mut lod0, mut lod1) = (Vec::new(), Vec::new());
            for &(a, b) in &bay_spans {
                let door_bay = l == 0 && side == Side::Front && a < 0.0 && b > 0.0;
                let openings: Vec<Opening> = if door_bay {
                    vec![Opening { t0: -DOOR_W / 2.0, t1: DOOR_W / 2.0, sill: 0.0, head: DOOR_H }]
                } else {
                    windows(a, b, win_w)
                };
                for (t0, t1, ya, yb) in strips(a, b, &openings, wall_h) {
                    lod0.push(wall_box(side, half, t0, t1, y0 + ya, y0 + yb));
                }
                let coarse: Vec<Opening> = if door_bay { openings } else { Vec::new() };
                for (t0, t1, ya, yb) in coarse_strips(a, b, &coarse, wall_h) {
                    lod1.push(wall_box(side, half, t0, t1, y0 + ya, y0 + yb));
                }
            }
            els.push(Element {
                id: 1000 * l + 200 + i as u32,
                max_hp: HP_WALL,
                load_bearing: false,
                anchor: false,
                supports: Vec::new(),
                collider: Collider::Boxes(lod1.clone()),
                lod0,
                lod1,
                in_exterior: true,
            });
        }
        // Escalera de esta planta (interior.glb).
        if has_stair {
            let mut steps = Vec::new();
            for i in 0..RISERS - 1 {
                let xa = x_low + s * i as f32 * GOING;
                let xb = x_low + s * (i + 1) as f32 * GOING;
                steps.push(Aabb::new([xa, y0, z0], [xb, y0 + (i + 1) as f32 * RISE, z1]));
            }
            els.push(Element {
                id: 1000 * l + 300,
                max_hp: HP_STAIR,
                load_bearing: false,
                anchor: false,
                supports: Vec::new(),
                lod0: steps.clone(),
                lod1: steps,
                in_exterior: false,
                collider: Collider::Mesh(Mesh::wedge(x_low, x_high, y0, STOREY_H, z0, z1)),
            });
        }
        // Forjado sobre la planta (cubierta en la última), con hueco de escalera si la hay.
        let (ya, yb) = (y0 + STOREY_H - SLAB_T, y0 + STOREY_H);
        let slab: Vec<Aabb> = if has_stair {
            vec![
                Aabb::new([-half, ya, -half], [hx0, yb, half]),
                Aabb::new([hx1, ya, -half], [half, yb, half]),
                Aabb::new([hx0, ya, -half], [hx1, yb, hz0]),
                Aabb::new([hx0, ya, hz1], [hx1, yb, half]),
            ]
        } else {
            vec![Aabb::new([-half, ya, -half], [half, yb, half])]
        };
        els.push(Element {
            id: 1000 * (l + 1),
            max_hp: HP_SLAB,
            load_bearing: true,
            anchor: false,
            supports: if l + 1 < floors { level_ids(l + 1, n_cols, l + 2 < floors) } else { Vec::new() },
            lod0: slab.clone(),
            lod1: slab.clone(),
            in_exterior: true,
            collider: Collider::Boxes(slab),
        });
    }
    els.sort_by_key(|e| e.id);

    // Escenas.
    let name = |id: u32, suffix: &str| format!("struct_{id}_{suffix}");
    let mut lod0: Vec<Node> = Vec::new();
    let mut lod1: Vec<Node> = Vec::new();
    let mut interior: Vec<Node> = Vec::new();
    let mut collision: Vec<Node> = Vec::new();
    for e in &els {
        let target = if e.in_exterior { &mut lod0 } else { &mut interior };
        target.push(Node::mesh(name(e.id, "mesh"), Mesh::from_boxes(&e.lod0)));
        if e.in_exterior {
            lod1.push(Node::mesh(name(e.id, "mesh"), Mesh::from_boxes(&e.lod1)));
        }
        collision.push(match &e.collider {
            Collider::Boxes(b) if b.len() == 1 => Node::mesh(name(e.id, "col"), Mesh::from_boxes(b)),
            Collider::Boxes(b) => {
                let mut parent = Node::mesh(name(e.id, "col"), Mesh::default());
                parent.mesh = None;
                parent.children = b.iter().enumerate().map(|(i, x)| Node::mesh(format!("struct_{}_col_part{i}", e.id), Mesh::from_boxes(&[*x]))).collect();
                parent
            }
            Collider::Mesh(m) => Node::mesh(name(e.id, "col"), m.clone()),
        });
    }
    // Puerta de acceso (portal 1): marco y hoja en LOD0, colisionador de la hoja (documento 04 §5).
    let zf = -half;
    let frame = [
        Aabb::new([-DOOR_W / 2.0, 0.0, zf], [-DOOR_W / 2.0 + JAMB, DOOR_H - JAMB, zf + WALL_T]),
        Aabb::new([DOOR_W / 2.0 - JAMB, 0.0, zf], [DOOR_W / 2.0, DOOR_H - JAMB, zf + WALL_T]),
        Aabb::new([-DOOR_W / 2.0, DOOR_H - JAMB, zf], [DOOR_W / 2.0, DOOR_H, zf + WALL_T]),
    ];
    let leaf_w = DOOR_W - 2.0 * JAMB;
    lod0.push(Node::mesh("portal_1_frame", Mesh::from_boxes(&frame)));
    let mut leaf = Node::mesh("portal_1_leaf", Mesh::from_boxes(&[Aabb::new([0.0, 0.0, -LEAF_T / 2.0], [leaf_w, DOOR_H - JAMB, LEAF_T / 2.0])]));
    leaf.translation = Some([-leaf_w / 2.0, 0.0, zf + WALL_T / 2.0]); // bisagra (decisión 2.10)
    lod0.push(leaf);
    collision.push(Node::mesh(
        "portal_1_col",
        Mesh::from_boxes(&[Aabb::new([-leaf_w / 2.0, 0.0, zf + WALL_T / 2.0 - LEAF_T / 2.0], [leaf_w / 2.0, DOOR_H - JAMB, zf + WALL_T / 2.0 + LEAF_T / 2.0])]),
    ));
    // Habitaciones y enlaces de navegación (interior.glb).
    for l in 0..floors {
        let y0 = l as f32 * STOREY_H;
        interior.push(Node::mesh(
            format!("room_vol_{l:02}_{:02}", l + 1),
            Mesh::from_boxes(&[Aabb::new([-half + COL, y0, -half + COL], [half - COL, y0 + wall_h, half - COL])]),
        ));
        if l + 1 < floors {
            let zc = (z0 + z1) / 2.0;
            interior.push(Node::empty(format!("nav_link_{}_a", l + 1), [x_low - s * 0.5, y0, zc]));
            interior.push(Node::empty(format!("nav_link_{}_b", l + 1), [x_high + s * 0.5, y0 + STOREY_H, zc]));
        }
    }
    let height = floors as f32 * STOREY_H;
    let lod2 = vec![Node::mesh("lod2_proxy", Mesh::from_boxes(&[Aabb::new([-half, -0.5, -half], [half, height, half])]))];
    for v in [&mut lod0, &mut lod1, &mut interior, &mut collision] {
        v.sort_by(|a, b| a.name.cmp(&b.name));
    }

    let nodes = els
        .iter()
        .map(|e| ManifestNode {
            id: e.id,
            max_hp: e.max_hp,
            is_load_bearing: e.load_bearing,
            is_ground_anchor: e.anchor,
            supports: e.supports.clone(),
            mesh: None,
            collider: None,
            fracture_prefab: None,
            boxes: e
                .lod1
                .iter()
                .map(|b| {
                    let c = |i: usize| (b.min[i] + b.max[i]) / 2.0;
                    let s = |i: usize| b.max[i] - b.min[i];
                    [c(0), c(1), c(2), s(0), s(1), s(2), 0.0]
                })
                .collect(),
        })
        .collect();
    let portals = vec![ManifestPortal {
        uid: 1,
        local_pos: [0.0, 0.0, zf],
        rooms: vec![1],
        is_open: false,
        // Decisión 2.11: del borde de la parcela al interior.
        nav_offmesh_link: Some([[0.0, 0.0, -parcel_half], [0.0, 0.0, zf + 1.0]]),
    }];
    Output { nodes, portals, height_m: height, floors, scenes: [lod0, lod1, lod2, interior, collision] }
}

/// Ventanas centradas en el vano [a, b].
fn windows(a: f32, b: f32, w: f32) -> Vec<Opening> {
    let len = b - a;
    let n = libm::floorf((len - 0.8) / (w + WIN_GAP)).max(0.0) as u32;
    (0..n)
        .map(|j| {
            let c = a + len * (j as f32 + 0.5) / n as f32;
            Opening { t0: c - w / 2.0, t1: c + w / 2.0, sill: SILL, head: WIN_HEAD }
        })
        .collect()
}

/// Descomposición del paño [a, b] × [0, h] con huecos en cajas: franjas verticales; en cada hueco,
/// el antepecho y el dintel. Devuelve (t0, t1, y0, y1).
fn strips(a: f32, b: f32, openings: &[Opening], h: f32) -> Vec<(f32, f32, f32, f32)> {
    let mut out = Vec::new();
    let mut cur = a;
    for o in openings {
        if o.t0 > cur {
            out.push((cur, o.t0, 0.0, h));
        }
        if o.sill > 0.0 {
            out.push((o.t0, o.t1, 0.0, o.sill));
        }
        out.push((o.t0, o.t1, o.head, h));
        cur = o.t1;
    }
    if b > cur {
        out.push((cur, b, 0.0, h));
    }
    out
}

/// Versión convexa simplificada (como el piloto): jambas a la altura del hueco y una franja superior
/// continua. Sin huecos, un solo bloque.
fn coarse_strips(a: f32, b: f32, openings: &[Opening], h: f32) -> Vec<(f32, f32, f32, f32)> {
    match openings {
        [] => vec![(a, b, 0.0, h)],
        [o] => vec![(a, o.t0, 0.0, o.head), (o.t1, b, 0.0, o.head), (a, b, o.head, h)],
        _ => strips(a, b, openings, h),
    }
}

fn wall_box(side: Side, half: f32, t0: f32, t1: f32, y0: f32, y1: f32) -> Aabb {
    match side {
        Side::Front => Aabb::new([t0, y0, -half], [t1, y1, -half + WALL_T]),
        Side::Back => Aabb::new([t0, y0, half - WALL_T], [t1, y1, half]),
        Side::Left => Aabb::new([-half, y0, t0], [-half + WALL_T, y1, t1]),
        Side::Right => Aabb::new([half - WALL_T, y0, t0], [half, y1, t1]),
    }
}
