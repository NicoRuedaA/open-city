//! What people hold, as meshes that go with the bones. They are only there
//! while a move uses them: the rest of the time their size is 0, which is how
//! glTF 2.0 hides a node in an animation (section 3.5.3 of the specification).

use body_core::{Clip, FRAMES_PER_SECOND, Piece, Prop, Solid};
use glam::{DQuat, Vec3};
use serde_json::{Value, json};

use crate::glb::Writer;

/// Where there can be a thing: which one, on which bone, and the number among
/// those that are the same.
type Spot = (Prop, usize, usize);

/// The things of some moves.
pub struct Things {
    /// Nodes of the file, from the first one.
    spots: Vec<Spot>,
    first: usize,
}

/// Triangles with a color for every vertex.
#[derive(Default)]
struct Surface {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    colors: Vec<[f32; 4]>,
    indices: Vec<u32>,
}

/// Every thing of a clip with its spot.
fn spots(clip: &Clip) -> Vec<Spot> {
    let own = clip.props.iter().enumerate();
    own.map(|(k, held)| {
        let same = clip.props[..k].iter();
        let same = same.filter(|other| other.prop == held.prop && other.joint == held.joint);
        (held.prop, held.joint, same.count())
    })
    .collect()
}

impl Things {
    /// Their nodes and meshes, as children of the bones, which are the first
    /// nodes. `material` is the first one of the two that they have.
    pub fn new<'a>(
        writer: &mut Writer,
        clips: impl Iterator<Item = &'a Clip>,
        bones: &[String],
        fine: bool,
        material: usize,
        nodes: &mut Vec<Value>,
        meshes: &mut Vec<Value>,
    ) -> Self {
        let mut own: Vec<Spot> = Vec::new();
        for spot in clips.flat_map(spots) {
            if !own.contains(&spot) {
                own.push(spot);
            }
        }
        // As they come in the list of all things.
        let order = |prop: Prop| Prop::ALL.iter().position(|&other| other == prop);
        own.sort_by_key(|&(prop, joint, number)| (order(prop), joint, number));
        let first = nodes.len();
        let mut drawn: Vec<(Prop, usize)> = Vec::new();
        for &(prop, joint, number) in &own {
            let known = drawn.iter().find(|(other, _)| *other == prop);
            let mesh = match known {
                Some(&(_, mesh)) => mesh,
                None => {
                    meshes.push(mesh(writer, prop, fine, material));
                    drawn.push((prop, meshes.len() - 1));
                    meshes.len() - 1
                }
            };
            let more = ["", "2", "3"].get(number).copied().unwrap_or("N");
            let name = format!("{}{}{more}", title(prop), bones[joint]);
            let node = json!(nodes.len());
            match nodes[joint]
                .get_mut("children")
                .and_then(Value::as_array_mut)
            {
                Some(children) => children.push(node),
                None => nodes[joint]["children"] = json!([node]),
            }
            nodes.push(json!({"name": name, "mesh": mesh, "scale": [0.0, 0.0, 0.0]}));
        }
        Self { spots: own, first }
    }

    /// The materials that they use: what is not metal, and what is. All have
    /// something of the first one but the cuffs.
    pub fn materials(&self) -> Vec<Value> {
        let metal = |(prop, ..): &Spot| prop.pieces().iter().any(|piece| piece.metal);
        let count = match self.spots.iter().any(metal) {
            true => 2,
            false => usize::from(!self.spots.is_empty()),
        };
        [("Things", 0.12), ("ThingsOfMetal", 0.72)][..count]
            .iter()
            .map(|(name, metal)| {
                json!({
                    "name": name,
                    "doubleSided": true,
                    "pbrMetallicRoughness": {"metallicFactor": metal, "roughnessFactor": 0.48},
                })
            })
            .collect()
    }

    /// Channels for all of them in a move. `add` takes the node, the path, the
    /// times and the values, and whether they change at once.
    pub fn animate(&self, clip: &Clip, scale: f64, add: &mut dyn FnMut(usize, Channel)) {
        let used = spots(clip);
        for (k, spot) in self.spots.iter().enumerate() {
            let node = self.first + k;
            let Some(held) = used.iter().position(|own| own == spot) else {
                add(node, Channel::Shown(vec![(0.0, false)]));
                continue;
            };
            let held = &clip.props[held];
            // At the moments of the bones, so that nothing is seen where it
            // has not got to yet.
            let step = |at: f64| (at * FRAMES_PER_SECOND).round() / FRAMES_PER_SECOND;
            let (from, to) = (step(held.from), step(held.to));
            let mut shown = vec![(0.0, from <= 0.0)];
            if from > 0.0 {
                shown.push((from as f32, true));
            }
            if to < step(clip.seconds) {
                shown.push((to as f32, false));
            }
            add(node, Channel::Shown(shown));
            let places = held.poses.iter().map(|(place, _)| {
                let [x, y, z] = place.map(|own| (own * scale) as f32);
                [x, y, z]
            });
            add(node, Channel::Places(places.collect()));
            let mut last = DQuat::IDENTITY;
            let turns = held.poses.iter().map(|&(_, turn)| {
                let turn = DQuat::from_array(turn).normalize();
                last = if last.dot(turn) < 0.0 { -turn } else { turn };
                last.as_quat().to_array()
            });
            add(node, Channel::Turns(turns.collect()));
        }
    }
}

/// What changes of a node.
pub enum Channel {
    /// When it is seen and when not.
    Shown(Vec<(f32, bool)>),
    /// For every moment.
    Places(Vec<[f32; 3]>),
    Turns(Vec<[f32; 4]>),
}

fn title(prop: Prop) -> String {
    let key = prop.key();
    key[..1].to_uppercase() + &key[1..]
}

fn mesh(writer: &mut Writer, prop: Prop, fine: bool, material: usize) -> Value {
    let mut primitives = Vec::new();
    for metal in [false, true] {
        let mut surface = Surface::default();
        for piece in prop.pieces().iter().filter(|piece| piece.metal == metal) {
            surface.add(piece, fine);
        }
        if surface.indices.is_empty() {
            continue;
        }
        primitives.push(json!({
            "attributes": {
                "POSITION": writer.vertices(&surface.positions),
                "NORMAL": writer.vertices(&surface.normals),
                "COLOR_0": writer.vertices(&surface.colors),
            },
            "indices": writer.indices(&surface.indices),
            "material": material + usize::from(metal),
        }));
    }
    json!({"name": title(prop), "primitives": primitives})
}

/// The amount of light of a color of a picture.
fn light(value: u32) -> f32 {
    let value = (value & 0xff) as f32 / 255.0;
    if value <= 0.040_45 {
        value / 12.92
    } else {
        ((value + 0.055) / 1.055).powf(2.4)
    }
}

impl Surface {
    fn add(&mut self, piece: &Piece, fine: bool) {
        let first = self.positions.len();
        match piece.solid {
            Solid::Block { half, round } => {
                let half = Vec3::from(half.map(|own| own as f32));
                self.block(half, if fine { round as f32 } else { 0.0 });
            }
            Solid::Tube { below, above, half } => {
                self.around(
                    &[[0.0, -half], [below, -half], [above, half], [0.0, half]],
                    fine,
                );
            }
            Solid::Turned(outline) => self.around(outline, fine),
            Solid::Ring { radius, bar } => self.ring(radius as f32, bar as f32, fine),
        }
        let turn = DQuat::from_array(piece.turn()).as_quat();
        let place = Vec3::from(piece.place.map(|own| own as f32));
        for (position, normal) in self.positions[first..]
            .iter_mut()
            .zip(&mut self.normals[first..])
        {
            *position = (turn * Vec3::from(*position) + place).to_array();
            *normal = (turn * Vec3::from(*normal)).normalize().to_array();
        }
        let [r, g, b] = [16, 8, 0].map(|shift| light(piece.color >> shift));
        self.colors.resize(self.positions.len(), [r, g, b, 1.0]);
    }

    fn point(&mut self, position: Vec3, normal: Vec3) {
        self.positions.push(position.to_array());
        self.normals.push(normal.to_array());
    }

    /// Two triangles for every cell of a net of points that was just added.
    fn net(&mut self, first: usize, rows: usize, columns: usize) {
        for row in 0..rows - 1 {
            for column in 0..columns - 1 {
                let at = first + row * columns + column;
                let [a, b, c, d] = [at, at + 1, at + columns, at + columns + 1];
                for triangle in [[a, b, c], [b, d, c]] {
                    let [a, b, c] = triangle.map(|k| Vec3::from(self.positions[k]));
                    let side = (b - a).cross(c - a);
                    // Poles have triangles without a surface.
                    if side.length_squared() < 1e-18 {
                        continue;
                    }
                    let own = triangle.map(|k| Vec3::from(self.normals[k]));
                    let [a, b, c] = triangle.map(|k| k as u32);
                    let out = side.dot(own.into_iter().sum()) > 0.0;
                    self.indices.extend(if out { [a, b, c] } else { [a, c, b] });
                }
            }
        }
    }

    fn block(&mut self, half: Vec3, round: f32) {
        let steps: &[(f32, f32)] = if round > 0.0 {
            // Side of the block, and how far to it from the flat part.
            &[(-1.0, 1.0), (-1.0, 0.0), (1.0, 0.0), (1.0, 1.0)]
        } else {
            &[(-1.0, 0.0), (1.0, 0.0)]
        };
        let flat = half - Vec3::splat(round);
        for axis in 0..3 {
            for side in [-1.0, 1.0] {
                let first = self.positions.len();
                for &(row, row_out) in steps {
                    for &(column, column_out) in steps {
                        let mut corner = Vec3::ZERO;
                        corner[axis] = side;
                        corner[(axis + 1) % 3] = row;
                        corner[(axis + 2) % 3] = column;
                        let mut normal = Vec3::ZERO;
                        normal[axis] = side;
                        normal[(axis + 1) % 3] = row * row_out;
                        normal[(axis + 2) % 3] = column * column_out;
                        let normal = normal.normalize();
                        self.point(corner * flat + normal * round, normal);
                    }
                }
                self.net(first, steps.len(), steps.len());
            }
        }
    }

    /// An outline of radius and height that goes around y.
    fn around(&mut self, outline: &[[f64; 2]], fine: bool) {
        let count = if fine { 24 } else { 10 };
        let outline: Vec<[f32; 2]> = outline.iter().map(|own| own.map(|v| v as f32)).collect();
        // To the right of the way from each point to the next one.
        let sides: Vec<[f32; 2]> = (outline.windows(2))
            .map(|pair| {
                let way = [pair[1][0] - pair[0][0], pair[1][1] - pair[0][1]];
                let long = way[0].hypot(way[1]).max(1e-9);
                [way[1] / long, -way[0] / long]
            })
            .collect();
        for (k, pair) in outline.windows(2).enumerate() {
            // Edges of less than 40 degrees look round.
            let near = |other: Option<&[f32; 2]>| {
                let own = sides[k];
                let same = other.filter(|o| o[0] * own[0] + o[1] * own[1] > 0.77);
                same.map_or(own, |o| [own[0] + o[0], own[1] + o[1]])
            };
            let ends = [
                near(k.checked_sub(1).and_then(|k| sides.get(k))),
                near(sides.get(k + 1)),
            ];
            let first = self.positions.len();
            for ([radius, height], [out, up]) in pair.iter().copied().zip(ends) {
                for step in 0..=count {
                    let (sin, cos) = (step as f32 / count as f32 * std::f32::consts::TAU).sin_cos();
                    let position = Vec3::new(radius * cos, height, radius * sin);
                    self.point(position, Vec3::new(out * cos, up, out * sin).normalize());
                }
            }
            self.net(first, 2, count + 1);
        }
    }

    /// A bar that goes around z.
    fn ring(&mut self, radius: f32, bar: f32, fine: bool) {
        let (long, across) = if fine { (28, 8) } else { (12, 5) };
        let first = self.positions.len();
        for step in 0..=long {
            let (sin, cos) = (step as f32 / long as f32 * std::f32::consts::TAU).sin_cos();
            for step in 0..=across {
                let (up, out) = (step as f32 / across as f32 * std::f32::consts::TAU).sin_cos();
                let normal = Vec3::new(out * cos, out * sin, up);
                let position = Vec3::new(cos, sin, 0.0) * radius + normal * bar;
                self.point(position, normal);
            }
        }
        self.net(first, long + 1, across + 1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn meshes_have_the_surface_that_hands_touch() {
        for prop in Prop::ALL {
            for fine in [true, false] {
                let mut surface = Surface::default();
                for piece in prop.pieces() {
                    surface.add(piece, fine);
                }
                assert!(
                    (12..4_000).contains(&(surface.indices.len() / 3)),
                    "{prop:?}"
                );
                assert_eq!(surface.colors.len(), surface.positions.len());
                for normal in &surface.normals {
                    assert!(
                        (Vec3::from(*normal).length() - 1.0).abs() < 1e-3,
                        "{prop:?}"
                    );
                }
                // The first piece is one that hands touch: nothing of it is
                // outside of the surface that they know.
                let mut first = Surface::default();
                first.add(&prop.pieces()[0], true);
                for own in &first.positions {
                    let far = prop.distance(own.map(f64::from));
                    assert!(far < 0.0015, "{prop:?}: {far} m at {own:?}");
                }
            }
        }
    }
}
