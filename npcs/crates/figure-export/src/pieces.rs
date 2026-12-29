//! Cutting a figure into pieces: what is under the clothes stays out, or it
//! would come through them on the move.

use body_core::{Figure, GarmentKind, Material, Worn};
use face_core::{HeadTopology, Mesh};
use face_render::Component;
use glam::{DVec3, Vec3};

use crate::shape::{Part, Shape, Vertex};

pub struct Pieces {
    pub face: Shape,
    /// Eyes, teeth and tongue: they move with the face.
    pub mouth: Vec<Part>,
    pub body: Vec<Part>,
    pub cover: Cover,
}

/// How far the clothes go.
pub struct Cover {
    /// Heights over the ground of the hem of the top and of all clothes, on the
    /// average body.
    top: f32,
    hem: f32,
    /// End of the sleeves, from the shoulder.
    sleeve: f32,
    /// The skin of the trunk from here up is that of a neckline.
    bare: f32,
    /// Whether a jacket from elsewhere goes over the shirt.
    jacket: bool,
    skirt: bool,
}

impl Cover {
    /// How far (m) a place goes inwards because something is over it.
    pub fn depth(&self, material: i32, [along, height]: [f32; 2]) -> f32 {
        let ease = |value: f32| value.clamp(0.0, 1.0);
        let skin = material == Material::Skin as i32;
        let shirt = matches!(material, 1 | 5 | 12..=17);
        if along > 0.0 {
            return match skin {
                true => 0.012 * ease((self.sleeve - along + 0.005) / 0.02),
                false if shirt && self.jacket => 0.005,
                false => 0.0,
            };
        }
        if shirt && self.jacket {
            // Not at the neck, where it shows.
            return 0.01 * ease((1.36 - height) / 0.08);
        }
        if self.skirt && material == Material::Tights as i32 {
            return 0.012;
        }
        let over = match material {
            _ if skin && height < self.bare => self.hem,
            2 | 6 | 7 | 18 => self.top,
            _ => return 0.0,
        };
        if over == f32::MAX {
            return 0.0;
        }
        0.018 * ease((height - over + 0.05) / 0.06)
    }
}

pub fn is_shoe(material: i32) -> bool {
    [4, 8, 9, 21, 22].contains(&material)
}

/// Garment from elsewhere that a vertex of the body belongs to.
pub fn worn(figure: &Figure, v: u32) -> Option<&Worn> {
    figure.worn.iter().find(|own| own.vertices.contains(&v))
}

/// Way along the arm and height of a vertex. Garments from elsewhere have them
/// in place of the color.
pub fn spot(figure: &Figure, v: u32) -> [f32; 2] {
    let v = v as usize;
    if figure.body.surface[v][0] as i32 == Material::Made as i32 {
        let [along, height, _] = figure.body.colors[v];
        [along, height]
    } else {
        figure.body.uvs[v]
    }
}

pub fn material(figure: &Figure, v: u32) -> i32 {
    figure.body.surface[v as usize][0] as i32
}

/// Skin of the neck and the throat with cloth over it. When somebody bends the
/// head it follows it further than the cloth does, and would come through.
struct Under {
    /// Corners of the triangles of the cloth around the neck (m).
    cloth: Vec<[Vec3; 3]>,
}

/// A shape with skin around the neck.
struct Near<'a> {
    shape: &'a mut Shape,
    /// Which vertices are there.
    own: &'a dyn Fn(&Vertex) -> bool,
    /// How far (m) they go inwards under the cloth.
    inwards: f32,
}

/// How far (m) under the edge of the cloth nobody sees the skin.
const UNDER: f32 = 0.022;

impl Under {
    fn covers(&self, vertex: &Vertex) -> bool {
        const REACH: f32 = 0.06;
        let (from, way) = (vertex.position - vertex.normal * 0.003, vertex.normal);
        self.cloth.iter().any(|&[a, b, c]| {
            let (e1, e2) = (b - a, c - a);
            let across = way.cross(e2);
            let size = e1.dot(across);
            if size.abs() < 1e-12 {
                return false;
            }
            let to = from - a;
            let u = to.dot(across) / size;
            let turned = to.cross(e1);
            let v = way.dot(turned) / size;
            let far = e2.dot(turned) / size;
            u >= 0.0 && v >= 0.0 && u + v <= 1.0 && (0.0..REACH).contains(&far)
        })
    }

    /// Take out what is far under the cloth, and move the rest of what it
    /// covers inwards.
    fn tuck(&self, shapes: &mut [Near]) {
        let mut shown = Vec::new();
        let mut covered = Vec::new();
        for Near { shape, own, .. } in shapes.iter() {
            let own = shape.vertices.iter().map(|vertex| {
                let covered = own(vertex) && self.covers(vertex);
                if !covered {
                    shown.push(vertex.position);
                }
                covered
            });
            covered.push(own.collect::<Vec<_>>());
        }
        for (Near { shape, inwards, .. }, covered) in shapes.iter_mut().zip(covered) {
            let deep: Vec<f32> = (shape.vertices.iter().zip(covered))
                .map(|(vertex, covered)| match covered {
                    true => (shown.iter())
                        .map(|point| point.distance_squared(vertex.position))
                        .fold(UNDER * UNDER, f32::min)
                        .sqrt(),
                    false => 0.0,
                })
                .collect();
            for (vertex, deep) in shape.vertices.iter_mut().zip(&deep) {
                vertex.position -= vertex.normal * *inwards * (deep / UNDER);
            }
            let kept = shape.indices.as_chunks::<3>().0.iter();
            let kept = kept.filter(|t| t.iter().any(|&v| deep[v as usize] < UNDER));
            shape.indices = kept.flatten().copied().collect();
        }
    }
}

pub fn cut(topology: &HeadTopology, figure: &Figure, place: &dyn Fn(DVec3) -> DVec3) -> Pieces {
    let face = &figure.face;
    let range = |range: &std::ops::Range<u32>| {
        let own = &topology.indices[range.start as usize..range.end as usize];
        own.as_chunks::<3>().0.iter().copied()
    };
    let head = |v: u32| {
        let v = v as usize;
        let at = place(DVec3::from(face.positions[v].map(f64::from)));
        (at, face.normals[v], topology.uvs[v])
    };
    // Without what the collar covers.
    let shown = |t: &[u32; 3]| {
        t.iter().any(|&v| {
            let point = face.positions[v as usize].map(f64::from);
            face.bust.above_collar(point) > -0.012
        })
    };
    let solid = |mesh: &Mesh, triangles: Vec<[u32; 3]>| {
        Shape::cut(triangles.into_iter(), |v| {
            let v = v as usize;
            let at = place(DVec3::from(mesh.positions[v].map(f64::from)));
            (at, mesh.normals[v], mesh.uvs[v])
        })
    };
    let all = |mesh: &Mesh| mesh.indices.as_chunks::<3>().0.to_vec();
    let part = |component, shape, detail| Part {
        component,
        shape,
        detail,
    };
    // Eyes never turn as far as to show their back.
    let front = |t: &[u32; 3]| t.iter().any(|&v| face.normals[v as usize][2] > -0.1);
    let mouth = vec![
        part(
            Component::Eye,
            Shape::cut(range(&topology.parts.eyes).filter(front), head),
            5.0,
        ),
        part(
            Component::Teeth,
            Shape::cut(range(&topology.parts.teeth), head),
            1.8,
        ),
        part(
            Component::Tongue,
            Shape::cut(range(&topology.parts.tongue), head),
            1.2,
        ),
    ];

    let own = &figure.body;
    let vertices = 0..own.positions.len() as u32;
    let kind = |v: u32| material(figure, v);
    let made = |v: u32, wanted: GarmentKind| worn(figure, v).is_some_and(|own| own.kind == wanted);
    let is_top = |v: u32| {
        let own = kind(v);
        own == 1 || own == 5 || (12..=17).contains(&own) || own == 20 || made(v, GarmentKind::Top)
    };
    let (mut top, mut hem, mut sleeve) = (f32::MAX, f32::MAX, 0.0f32);
    for v in vertices {
        let covers = worn(figure, v).is_none_or(|own| {
            use GarmentKind::*;
            matches!(own.kind, Bottom | Top | Dress | Jacket)
        });
        // Socks and gloves are on their own.
        if [0, 3, 10].contains(&kind(v)) || is_shoe(kind(v)) || !covers {
            continue;
        }
        let [along, height] = spot(figure, v);
        sleeve = sleeve.max(along);
        if along < 0.0 {
            hem = hem.min(height);
            if is_top(v) {
                top = top.min(height);
            }
        }
    }
    let gown = figure.worn.iter().any(|own| own.kind == GarmentKind::Dress);
    let other_top = figure.worn.iter().any(|own| own.kind == GarmentKind::Top);
    let cover = Cover {
        top,
        hem,
        sleeve,
        // Without them, the only skin up there is the throat in an open collar.
        bare: if gown || other_top { 0.95 } else { 1.2 },
        jacket: figure
            .worn
            .iter()
            .any(|own| own.kind == GarmentKind::Jacket),
        skirt: (own.surface.iter())
            .any(|own| [Material::Skirt as i32, Material::Dress as i32].contains(&(own[0] as i32))),
    };
    // Clothes end at the collar, but for its edges.
    let over_collar = |t: &[u32; 3]| {
        let at = t.map(|v| DVec3::from(own.positions[v as usize].map(f64::from)));
        let middle = (at[0] + at[1] + at[2]) / 3.0;
        t.iter()
            .all(|&v| own.uvs[v as usize][0] < 0.0 && own.surface[v as usize][2] > -0.5)
            && kind(t[0]) != Material::Made as i32
            && face.bust.above_collar(middle.to_array()) > 0.0
    };
    let hidden = |t: &[u32; 3]| {
        t.iter().all(|&v| {
            let [along, height] = own.uvs[v as usize];
            if along > 0.0 {
                along < cover.sleeve - 0.02
            } else {
                height > cover.hem + 0.05 && height < cover.bare
            }
        })
    };
    let tucked = |t: &[u32; 3]| {
        t.iter().all(|&v| {
            [2, 6, 7, 18].contains(&kind(v))
                && cover.top < f32::MAX
                && spot(figure, v)[1] > top + 0.1
        })
    };
    // What is under a skirt only shows from below.
    let under_skirt = |t: &[u32; 3]| {
        t.iter().all(|&v| {
            let [along, height] = own.uvs[v as usize];
            cover.skirt && kind(v) == Material::Tights as i32 && along < 0.0 && height > 0.78
        })
    };
    let (mut skin, mut shoes, mut cloth, mut others) = (vec![], vec![], vec![], vec![]);
    for &triangle in own.indices.as_chunks::<3>().0 {
        if over_collar(&triangle) || tucked(&triangle) || under_skirt(&triangle) {
            continue;
        }
        match kind(triangle[0]) {
            0 if hidden(&triangle) => {}
            0 => skin.push(triangle),
            23 => others.push(triangle),
            own if is_shoe(own) => shoes.push(triangle),
            _ => cloth.push(triangle),
        }
    }
    let mut skin = solid(own, skin);
    let mut neck = Shape::cut(range(&topology.parts.skin).filter(shown), head);
    let corner = |v: u32| place(DVec3::from(own.positions[v as usize].map(f64::from))).as_vec3();
    let low = place(DVec3::new(0.0, face.bust.collar_height, 0.0)).y as f32 - 0.25;
    let under = Under {
        cloth: (cloth.iter().chain(&others))
            .filter(|t| {
                t.iter()
                    .all(|&v| own.uvs[v as usize][0] < 0.0 || kind(v) == 23)
            })
            .map(|t| t.map(corner))
            .filter(|t| t.iter().any(|point| point.y > low))
            .collect(),
    };
    under.tuck(&mut [
        Near {
            shape: &mut neck,
            own: &|vertex| {
                let point = face.positions[vertex.source as usize].map(f64::from);
                face.bust.above_collar(point) < 0.02
            },
            inwards: 0.009,
        },
        Near {
            shape: &mut skin,
            own: &|vertex| {
                let [along, height] = own.uvs[vertex.source as usize];
                along < 0.0 && height >= cover.bare
            },
            inwards: 0.018,
        },
    ]);
    let mut body = vec![
        part(Component::Body, skin, 1.5),
        part(Component::Body, solid(own, shoes), 1.1),
        part(Component::Body, solid(own, cloth), 1.0),
    ];
    for garment in &figure.worn {
        let own_triangles = others.iter().filter(|t| garment.vertices.contains(&t[0]));
        let shape = solid(own, own_triangles.copied().collect());
        body.push(part(Component::Body, shape, 1.2));
    }
    if let Some(glasses) = &face.glasses {
        let shape = solid(&glasses.frames, all(&glasses.frames));
        body.push(part(Component::Frame, shape, 1.6));
    }
    if let Some(hat) = &face.hat {
        body.push(part(Component::Hat, solid(&hat.mesh, all(&hat.mesh)), 1.4));
    }
    if let Some(bun) = &face.bun {
        // It comes inside out.
        let turned = all(bun).into_iter().map(|[a, b, c]| [a, c, b]);
        body.push(part(Component::Bun, solid(bun, turned.collect()), 1.0));
    }
    body.retain(|part| !part.shape.indices.is_empty());
    Pieces {
        face: neck,
        mouth,
        body,
        cover,
    }
}
