//! Clothes and things that were made elsewhere: meshes with pictures on them.
//!
//! A garment is laid on the average body first, with the arms held as those of
//! the garment. There every point is tied to the skin next to it, and goes
//! along with that skin to the body and the pose of whoever wears it. What is
//! still inside of the body comes out, and what the garment hides goes.

mod hung;

use std::collections::HashMap;
use std::ops::Range;
use std::sync::Arc;

use face_core::{Extra, Mesh, Presentation, Profile, Sheet, smooth_normals};

use crate::cloth::{Support, part};
use crate::data::{GROUND, joint};
use crate::math::{
    Transform, Vec3, add, cross, dot, length, lerp, normalize, scale, smoothstep, sub,
};
use crate::wardrobe::{Layer, Material, Wearer};

/// Where a garment goes, which also says what it takes the place of.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum GarmentKind {
    /// In place of trousers or a skirt.
    Bottom,
    /// In place of a shirt.
    Top,
    /// In place of both.
    Dress,
    Shoes,
    /// Over a shirt: jackets, coats and vests.
    Jacket,
    /// Around the waist.
    Waist,
    /// On the back, with straps over the shoulders.
    Back,
    /// Hangs from a hand.
    Hand,
    /// Around the waist of the trousers, with all that hangs from it.
    Belt,
    /// In place of a cap.
    Head,
}

impl GarmentKind {
    pub const ALL: [Self; 10] = [
        Self::Bottom,
        Self::Top,
        Self::Dress,
        Self::Shoes,
        Self::Jacket,
        Self::Waist,
        Self::Back,
        Self::Hand,
        Self::Belt,
        Self::Head,
    ];

    /// Stable textual key.
    pub const fn key(self) -> &'static str {
        match self {
            Self::Bottom => "bottom",
            Self::Top => "top",
            Self::Dress => "dress",
            Self::Shoes => "shoes",
            Self::Jacket => "jacket",
            Self::Waist => "waist",
            Self::Back => "back",
            Self::Hand => "hand",
            Self::Belt => "belt",
            Self::Head => "head",
        }
    }

    /// Whether both cannot be worn at once.
    pub fn excludes(self, other: Self) -> bool {
        self == other
            || matches!(
                (self, other),
                (Self::Dress, Self::Top | Self::Bottom) | (Self::Top | Self::Bottom, Self::Dress)
            )
    }
}

/// How a garment is laid on the average body. Lengths are in meters.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fit {
    /// Higher (or lower) than where it would come to rest.
    pub lift: f64,
    /// Further ahead (or back).
    pub ahead: f64,
    /// Width and depth compared with those of the model.
    pub wide: f64,
    pub deep: f64,
    /// Middle of the end of the left sleeve on the model: way to the side and
    /// height. The outermost place of the model without it.
    pub cuff: Option<[f64; 2]>,
    /// Where the importer cut the left sleeve off the trunk: ways to the side
    /// and heights on the model, from the armpit down.
    pub seam: Option<[[f64; 2]; 2]>,
    /// Where sleeves end: way along the arm from the shoulder. The wrist is at
    /// 0.49.
    pub sleeve: f64,
    /// Between the skin and the garment.
    pub room: f64,
    /// Height under which a shirt goes into the trousers; 0 if it falls over them.
    pub tuck: f64,
    /// Heights of waist and hem of trousers; that of a belt goes with the first.
    pub waist: f64,
    pub hem: f64,
    /// How high the heel of a shoe stands over its front.
    pub heel: f64,
    /// A place on the model with the cloth of its straps, which are made to
    /// measure: across, up and ahead.
    pub strap: Option<Vec3>,
}

impl Fit {
    /// The usual one of each kind.
    pub fn of(kind: GarmentKind) -> Self {
        Self {
            lift: 0.0,
            ahead: 0.0,
            wide: 1.0,
            deep: 1.0,
            cuff: None,
            seam: None,
            sleeve: 0.475,
            room: match kind {
                GarmentKind::Jacket => 0.010,
                GarmentKind::Top => 0.004,
                _ => 0.006,
            },
            tuck: 0.0,
            waist: 1.02,
            hem: 0.09,
            heel: 0.0,
            strap: None,
        }
    }
}

/// A garment as it comes, before anybody wears it.
#[derive(Clone, Debug)]
pub struct Garment {
    /// Name of its folder.
    pub id: String,
    pub name: String,
    pub kind: GarmentKind,
    /// Of whom it is, if not of anybody.
    pub presentation: Option<Presentation>,
    /// Youngest and oldest who wear it. Never minors.
    pub ages: (u8, u8),
    /// Trade that it is the uniform of, as in [`face_core::Extra::Trade`]; 0 for
    /// what people wear on their own.
    pub trade: u8,
    /// Name of the uniform that it is a part of. All its parts have the same one,
    /// and a trade can have many.
    pub uniform: Option<String>,
    /// Tops and bottoms of [`face_core::Extra`] that go with it. The first one
    /// takes the place of any other.
    pub tops: Vec<u8>,
    pub bottoms: Vec<u8>,
    pub fit: Fit,
    /// In meters: looks ahead (+Z), with the left hand at +X.
    pub shape: Mesh,
    /// How much (0 to 1) every vertex goes with an arm, if somebody already wore
    /// it. It is found out from the shape otherwise.
    pub arms: Option<Vec<f32>>,
    pub sheet: Arc<Sheet>,
}

impl Garment {
    /// Half the way (m) from its front to its back.
    pub fn thickness(&self) -> f64 {
        let [back, front] = bounds(self.shape.positions.iter().map(|p| f64::from(p[2])));
        (front - back) / 2.0
    }

    /// Whether it is made for somebody like this.
    pub fn suits(&self, profile: &Profile) -> bool {
        let own = self.presentation.is_none_or(|own| {
            profile.presentation() == own || profile.presentation() == Presentation::Neutral
        });
        // Nor over the uniform of another trade.
        let trade = profile.extra(Extra::Trade) == self.trade;
        own && trade && !profile.is_minor() && (self.ages.0..=self.ages.1).contains(&profile.age())
    }
}

/// A garment on somebody: a part of the mesh of the body.
#[derive(Clone, Debug)]
pub struct Worn {
    pub id: String,
    pub kind: GarmentKind,
    /// Its vertices in the mesh. Their texture coordinates are those of the
    /// sheet; way along the arm, height over the ground and stiffness (0 to 1)
    /// are in place of the color.
    pub vertices: Range<u32>,
    pub sheet: Arc<Sheet>,
}

/// A garment on its way to somebody. The points on both sides of a cut of the
/// texture are one here.
pub(crate) struct Fitted<'a> {
    pub garment: &'a Garment,
    pub points: Vec<Vec3>,
    pub triangles: Vec<[u32; 3]>,
    /// Point of every vertex of the shape.
    pub welded: Vec<u32>,
    pub places: Vec<[f64; 2]>,
    /// 1 for what does not bend.
    pub stiff: Vec<f64>,
    /// Places on the picture of the last points, which are not in the shape.
    pub more: Vec<[f32; 2]>,
}

/// Points beside every one.
struct Around(Vec<Vec<u32>>);

impl Around {
    fn new(count: usize, triangles: &[[u32; 3]]) -> Self {
        let mut all = vec![Vec::new(); count];
        for &[a, b, c] in triangles {
            for (from, to) in [(a, b), (b, c), (c, a)] {
                all[from as usize].push(to);
                all[to as usize].push(from);
            }
        }
        for list in &mut all {
            list.sort_unstable();
            list.dedup();
        }
        Self(all)
    }

    fn smoothed(&self, mut values: Vec<f64>, times: usize) -> Vec<f64> {
        for _ in 0..times {
            let own = values.clone();
            for (value, beside) in values.iter_mut().zip(&self.0) {
                if !beside.is_empty() {
                    let sum: f64 = beside.iter().map(|&n| own[n as usize]).sum();
                    *value = (*value + sum / beside.len() as f64) / 2.0;
                }
            }
        }
        values
    }

    /// At least these values, falling off gently to the points around them.
    fn draped(&self, needs: &[f64], points: &[Vec3], steep: f64, times: usize) -> Vec<f64> {
        let mut values = needs.to_vec();
        if needs.iter().all(|&need| need == 0.0) {
            return values;
        }
        for _ in 0..times {
            let own = values.clone();
            for (v, beside) in self.0.iter().enumerate() {
                if beside.is_empty() {
                    continue;
                }
                let (mut sum, mut most) = (0.0, 0.0f64);
                for n in beside.iter().map(|&n| n as usize) {
                    sum += own[n];
                    most = most.max(own[n] - steep * length(sub(points[v], points[n])));
                }
                let mean = sum / beside.len() as f64;
                values[v] = needs[v].max(0.98 * mean).max(most);
            }
        }
        values
    }

    /// Way (m) over the edges to the next of some points.
    fn ways(&self, points: &[Vec3], from: impl Fn(usize) -> bool) -> Vec<f64> {
        let mut ways: Vec<f64> = (0..points.len())
            .map(|v| if from(v) { 0.0 } else { f64::INFINITY })
            .collect();
        let mut next: std::collections::VecDeque<usize> =
            (0..points.len()).filter(|&v| ways[v] == 0.0).collect();
        while let Some(v) = next.pop_front() {
            for n in self.0[v].iter().map(|&n| n as usize) {
                let way = ways[v] + length(sub(points[v], points[n]));
                if way < ways[n] - 1e-9 {
                    ways[n] = way;
                    next.push_back(n);
                }
            }
        }
        ways
    }
}

/// Triangles to look for along a line.
pub(crate) struct Shell<'a> {
    points: &'a [Vec3],
    triangles: &'a [[u32; 3]],
    cells: HashMap<[i32; 3], Vec<u32>>,
}

impl<'a> Shell<'a> {
    const CELL: f64 = 0.025;

    pub fn new(points: &'a [Vec3], triangles: &'a [[u32; 3]]) -> Self {
        let mut cells: HashMap<[i32; 3], Vec<u32>> = HashMap::new();
        let cell = |value: f64| (value / Self::CELL).floor() as i32;
        for (k, triangle) in triangles.iter().enumerate() {
            let corners = triangle.map(|v| points[v as usize]);
            let [x, y, z] = [0, 1, 2].map(|axis| {
                let own = corners.map(|corner| corner[axis]);
                cell(own.into_iter().fold(f64::INFINITY, f64::min))
                    ..=cell(own.into_iter().fold(f64::NEG_INFINITY, f64::max))
            });
            for (i, j) in x.flat_map(|i| y.clone().map(move |j| (i, j))) {
                for k_ in z.clone() {
                    cells.entry([i, j, k_]).or_default().push(k as u32);
                }
            }
        }
        Self {
            points,
            triangles,
            cells,
        }
    }

    /// The first triangle along a way (of length 1) between two distances.
    pub fn hit(&self, from: Vec3, way: Vec3, [near, far]: [f64; 2]) -> Option<f64> {
        let mut best: Option<f64> = None;
        let steps = ((far - near) / (Self::CELL * 0.4)).ceil() as usize;
        let mut last = [i32::MAX; 3];
        for step in 0..=steps {
            let at = near + (far - near) * step as f64 / steps as f64;
            let cell = add(from, scale(way, at)).map(|v| (v / Self::CELL).floor() as i32);
            if cell == last {
                continue;
            }
            last = cell;
            for &k in self.cells.get(&cell).into_iter().flatten() {
                let [a, b, c] = self.triangles[k as usize].map(|v| self.points[v as usize]);
                let (u, v) = (sub(b, a), sub(c, a));
                let p = cross(way, v);
                let size = dot(u, p);
                if size.abs() < 1e-14 {
                    continue;
                }
                let s = sub(from, a);
                let x = dot(s, p) / size;
                let q = cross(s, u);
                let y = dot(way, q) / size;
                let t = dot(v, q) / size;
                let inside = x >= -1e-6 && y >= -1e-6 && x + y <= 1.0 + 1e-6;
                if inside && t >= near && t <= far && best.is_none_or(|best| t < best) {
                    best = Some(t);
                }
            }
            if best.is_some_and(|best| best <= at) {
                break;
            }
        }
        best
    }
}

/// The average body, holding its arms as a garment does.
struct Model {
    /// Points of the surface that garments can be tied to.
    skin: Vec<Skin>,
    /// Shoulder of each arm, and the way to its wrist.
    arms: [(Vec3, Vec3); 2],
}

struct Skin {
    /// Number on the surface.
    v: usize,
    point: Vec3,
    place: [f64; 2],
    left: bool,
    /// Back from the turn of the point in this pose.
    back: Transform,
}

/// The skin that a point goes with, and how much.
type Ties = Vec<(u32, f64)>;

fn weld(shape: &Mesh) -> (Vec<Vec3>, Vec<u32>, Vec<[u32; 3]>) {
    let mut numbers = HashMap::new();
    let mut points = Vec::new();
    let welded: Vec<u32> = (shape.positions.iter())
        .map(|&position| {
            *(numbers.entry(position.map(|v| (v * 1e5).round() as i32))).or_insert_with(|| {
                points.push(position.map(f64::from));
                points.len() as u32 - 1
            })
        })
        .collect();
    let triangles = shape.indices.as_chunks::<3>().0.iter();
    let triangles = triangles
        .map(|triangle| triangle.map(|v| welded[v as usize]))
        .filter(|&[a, b, c]| a != b && b != c && c != a)
        .collect();
    (points, welded, triangles)
}

fn bounds(values: impl Iterator<Item = f64>) -> [f64; 2] {
    values.fold([f64::INFINITY, f64::NEG_INFINITY], |[low, high], value| {
        [low.min(value), high.max(value)]
    })
}

/// The shortest turn from one way to another.
fn arc(from: Vec3, to: Vec3) -> [f32; 4] {
    let (from, to) = (normalize(from), normalize(to));
    let [x, y, z] = cross(from, to);
    let w = 1.0 + dot(from, to);
    let size = (x * x + y * y + z * z + w * w).sqrt();
    [x, y, z, w].map(|value| (value / size) as f32)
}

/// Only turns back, which is all that garments need.
fn turned_back(transform: &Transform) -> Transform {
    let m = &transform.0;
    Transform([0, 1, 2].map(|k| [m[0][k], m[1][k], m[2][k], 0.0]))
}

impl Wearer<'_> {
    /// The average body with straight arms that go some way from the shoulders.
    fn model(&self, arms: Option<[Vec3; 2]>, with: impl Fn([f64; 2]) -> bool) -> Model {
        let data = self.data;
        let joints: Vec<Vec3> = data.joints.iter().map(|p| p.map(f64::from)).collect();
        let mut turns = vec![[0.0, 0.0, 0.0, 1.0]; data.parts.len()];
        let ways = [0, 1].map(|side| {
            let [shoulder, _, wrist] = joint::ARMS[side];
            let own = sub(joints[wrist], joints[shoulder]);
            let Some(arms) = arms else { return own };
            let turn = arc(own, arms[side]);
            for (part, &joint) in data.parts.iter().enumerate() {
                if (shoulder..=wrist + 20).contains(&joint) {
                    turns[part] = turn;
                }
            }
            scale(normalize(arms[side]), length(own))
        });
        let skin = self.model_in(&turns, with);
        Model {
            arms: [0, 1].map(|side| (skin.arms[side].0, ways[side])),
            ..skin
        }
    }

    /// The average body in some pose.
    fn model_in(&self, turns: &[[f32; 4]], with: impl Fn([f64; 2]) -> bool) -> Model {
        let data = self.data;
        let average = crate::anatomy::Anatomy {
            points: data.points.iter().map(|p| p.map(f64::from)).collect(),
            joints: data.joints.iter().map(|p| p.map(f64::from)).collect(),
            size: 1.0,
            unit: 1.0,
            load: None,
            heel: 0.0,
        };
        let (pose, places) = average.posed(data, turns);
        let skin = (self.data.places.iter().enumerate())
            .filter_map(|(v, place)| {
                let number = self.numbers[v] as usize;
                let place = place.map(f64::from);
                let point = *average.points.get(number)?;
                with(place).then(|| Skin {
                    v,
                    point: pose[number].point(point),
                    place,
                    left: point[0] > 0.0,
                    back: turned_back(&pose[number]),
                })
            })
            .collect();
        Model {
            skin,
            arms: joint::ARMS.map(|[shoulder, _, wrist]| {
                (places[shoulder], sub(places[wrist], places[shoulder]))
            }),
        }
    }

    /// The skin around a place that a point there goes with.
    fn ties(model: &Model, place: Vec3, from: impl Fn(&Skin) -> bool) -> (Ties, f64) {
        let gaps: Vec<f64> = (model.skin.iter())
            .map(|skin| {
                let way = sub(skin.point, place);
                if from(skin) {
                    dot(way, way)
                } else {
                    f64::INFINITY
                }
            })
            .collect();
        let least = gaps.iter().copied().fold(f64::INFINITY, f64::min);
        if !least.is_finite() {
            return (Vec::new(), least);
        }
        // Loose cloth goes with more of the body.
        let reach = 0.022 + 0.7 * least.sqrt();
        let mut ties: Ties = (gaps.iter().enumerate())
            .filter_map(|(k, gap)| {
                let share = (-(gap - least) / (reach * reach)).exp();
                (share > 0.03).then_some((k as u32, share))
            })
            .collect();
        let sum: f64 = ties.iter().map(|(_, share)| share).sum();
        ties.iter_mut().for_each(|(_, share)| *share /= sum);
        (ties, least.sqrt())
    }

    /// Hang a bag from the left hand, upright and beside the leg.
    pub(crate) fn carry<'a>(&self, garment: &'a Garment) -> Fitted<'a> {
        let (points, welded, triangles) = weld(&garment.shape);
        let first = joint::ARMS[1][2] + 5;
        let knuckle = |finger: usize| self.joints[first + 4 * finger];
        let sum = self.joints[first..first + 16].iter();
        let grip = scale(sum.fold([0.0; 3], |sum, &at| add(sum, at)), 1.0 / 16.0);
        // The handle goes along the knuckles, and the front looks outwards.
        let ahead = sub(knuckle(0), knuckle(3));
        let ahead = normalize([ahead[0], 0.0, ahead[2]]);
        let out = [ahead[2], 0.0, -ahead[0]];
        let size = 1.0 / self.anatomy.unit;
        let [_, top] = bounds(points.iter().map(|p| p[1]));
        let deep = bounds(points.iter().filter(|p| p[1] > top - 0.02).map(|p| p[2]));
        let (top, deep) = (top - 0.012, (deep[0] + deep[1]) / 2.0);
        let points: Vec<Vec3> = (points.iter())
            .map(|&[x, y, z]| {
                let aside = add(scale(ahead, -x), scale(out, z - deep));
                add(grip, scale(add(aside, [0.0, y - top, 0.0]), size))
            })
            .collect();
        Fitted {
            garment,
            places: vec![[0.55, 0.7]; points.len()],
            stiff: vec![1.0; points.len()],
            points,
            triangles,
            welded,
            more: Vec::new(),
        }
    }

    /// Where a point goes with its skin, and the way out of the body there.
    fn carried(&self, model: &Model, ties: &Ties, place: Vec3) -> (Vec3, Vec3, [f64; 2]) {
        let (mut point, mut out, mut own) = ([0.0; 3], [0.0; 3], [0.0; 2]);
        for &(k, share) in ties {
            let skin = &model.skin[k as usize];
            let off = skin.back.direction(sub(place, skin.point));
            let off = self.pose[self.numbers[skin.v] as usize].direction(off);
            point = add(point, scale(add(self.points[skin.v], off), share));
            let normal = self.normals[skin.v].map(f64::from);
            out = add(out, scale(normal, share));
            own = [0, 1].map(|axis| own[axis] + skin.place[axis] * share);
        }
        (point, normalize(out), own)
    }

    /// Lay a garment on the average body and take it to this one.
    pub(crate) fn fit<'a>(&self, garment: &'a Garment) -> Fitted<'a> {
        let (points, welded, triangles) = weld(&garment.shape);
        let around = Around::new(points.len(), &triangles);
        let trousers = garment.kind == GarmentKind::Bottom;
        let (points, model, arms, armpit) = if trousers {
            self.lay_trousers(garment, points)
        } else {
            self.lay_top(garment, points, &around)
        };
        let armpit = armpit.unwrap_or(model.arms[0].0[1] - 0.17);
        let mut triangles = triangles;
        let arms = if let Some(own) = garment.arms.as_ref().filter(|_| !trousers) {
            let mut arms = arms;
            for (&point, &share) in welded.iter().zip(own) {
                arms[point as usize] = f64::from(share);
            }
            arms
        } else {
            // Sleeves that are one with the trunk come off it.
            triangles.retain(|triangle| {
                let [least, most] = bounds(triangle.iter().map(|&v| arms[v as usize]));
                let high = triangle.iter().any(|&v| points[v as usize][1] > armpit);
                least >= 0.0 && (high || most - least < 0.6)
            });
            arms
        };
        let arms = arms.into_iter().map(|share| share.max(0.0)).collect();
        let around = Around::new(points.len(), &triangles);
        let arms = around.smoothed(arms, 8);
        let count = points.len();
        let mut fitted = Fitted {
            garment,
            points: Vec::with_capacity(count),
            triangles,
            welded,
            places: Vec::with_capacity(count),
            stiff: vec![0.0; count],
            more: Vec::new(),
        };
        let mut ways = Vec::with_capacity(count);
        let hips = self.hips();
        for (&place, &arm) in points.iter().zip(&arms) {
            let left = place[0] > 0.0;
            let mut sum = ([0.0; 3], [0.0; 3], [0.0; 2]);
            for (share, limb) in [(1.0 - arm, false), (arm, true)] {
                if share < 1e-3 {
                    continue;
                }
                let (ties, _) = Self::ties(&model, place, |skin| {
                    let on_arm = skin.place[0] > 0.0;
                    let leg = trousers && place[1] - GROUND < 0.74;
                    on_arm == limb && (skin.left == left || !(limb || leg))
                });
                let (mut point, out, own) = self.carried(&model, &ties, place);
                if !limb && !trousers {
                    // Skirts and hems hang from the hips.
                    let hangs = smoothstep(0.98, 0.84, place[1] - GROUND);
                    if hangs > 0.0 {
                        let hung = self.hung(&model, &ties, place, hips);
                        point = lerp(point, hung, hangs);
                    }
                }
                sum.0 = add(sum.0, scale(point, share));
                sum.1 = add(sum.1, scale(out, share));
                sum.2 = [0, 1].map(|axis| sum.2[axis] + own[axis] * share);
            }
            let [along, _] = sum.2;
            fitted.points.push(sum.0);
            ways.push(normalize(sum.1));
            fitted.places.push([
                if arm > 0.5 {
                    along.max(0.001)
                } else {
                    along.min(-0.001)
                },
                place[1] - GROUND,
            ]);
        }
        let parts: Vec<u8> = (points.iter().zip(&arms))
            .map(|(place, &arm)| {
                let left = place[0] > 0.0;
                let own = if left {
                    part::LEFT_ARM
                } else {
                    part::RIGHT_ARM
                };
                let legs = match (trousers && place[1] - GROUND < 0.74, left) {
                    (true, true) => part::LEFT_LEG,
                    (true, false) => part::RIGHT_LEG,
                    _ => part::TRUNK | part::LEFT_LEG | part::RIGHT_LEG,
                };
                if arm > 0.5 { own } else { legs }
            })
            .collect();
        let body = self.support(|[along, height]| along < 0.46 && height > 0.05);
        clear(
            &mut fitted.points,
            (&fitted.triangles, &around),
            &ways,
            (&body, &parts),
            garment.fit.room,
        );
        fitted
    }

    /// As [`Self::carried`], but as if the legs did not move.
    fn hung(&self, model: &Model, ties: &Ties, place: Vec3, hips: (Transform, Vec3)) -> Vec3 {
        let (turn, shift) = hips;
        ties.iter().fold([0.0; 3], |sum, &(k, share)| {
            let skin = &model.skin[k as usize];
            let off = skin.back.direction(sub(place, skin.point));
            let own = self.anatomy.points[self.numbers[skin.v] as usize];
            add(sum, scale(add(turn.point(add(own, off)), shift), share))
        })
    }

    /// Shirts, jackets and dresses rest on the shoulders. Also how much every
    /// point goes with an arm, and the height of the armpit if it is known.
    fn lay_top(
        &self,
        garment: &Garment,
        mut points: Vec<Vec3>,
        around: &Around,
    ) -> (Vec<Vec3>, Model, Vec<f64>, Option<f64>) {
        let fit = &garment.fit;
        let [_, top] = bounds(points.iter().map(|p| p[1]));
        let [low, _] = bounds(points.iter().map(|p| p[1]));
        // Its middle is that of the shoulders: hems can blow to one side.
        let high = points
            .iter()
            .filter(|p| p[1] > top - 0.2 * (top - low).min(0.8));
        let [right, left] = bounds(high.map(|p| p[0]));
        let middle = (right + left) / 2.0;
        for point in &mut points {
            point[0] = (point[0] - middle) * fit.wide;
            point[2] *= fit.deep;
        }
        let plain = self.model(None, |[along, height]| along < 0.0 && height > 0.7);
        // Highest places beside the neck, and the back under the shoulders.
        let shoulder = |points: &mut dyn Iterator<Item = Vec3>| {
            let beside = points.filter(|p| (0.095..0.135).contains(&p[0].abs()));
            bounds(beside.map(|p| p[1]))[1]
        };
        let own = shoulder(&mut points.iter().copied());
        let body = shoulder(&mut plain.skin.iter().map(|skin| skin.point));
        let lift = body + 0.6 * fit.room + 0.006 - own + fit.lift;
        points.iter_mut().for_each(|p| p[1] += lift);
        let back = |points: &mut dyn Iterator<Item = Vec3>| {
            let behind =
                points.filter(|p| p[0].abs() < 0.12 && (1.22..1.34).contains(&(p[1] - GROUND)));
            bounds(behind.map(|p| p[2]))[0]
        };
        // Flat models get the depth of a chest.
        let chest = |points: &mut dyn Iterator<Item = Vec3>| {
            let near =
                points.filter(|p| p[0].abs() < 0.10 && (1.14..1.34).contains(&(p[1] - GROUND)));
            let [behind, before] = bounds(near.map(|p| p[2]));
            before - behind
        };
        let wanted = chest(&mut plain.skin.iter().map(|skin| skin.point)) + 2.0 * fit.room;
        let deeper = (wanted / chest(&mut points.iter().copied())).clamp(1.0, 2.5);
        points.iter_mut().for_each(|p| p[2] *= deeper);
        let own = back(&mut points.iter().copied());
        let body = back(&mut plain.skin.iter().map(|skin| skin.point));
        let shift = body - fit.room - own + fit.ahead;
        points.iter_mut().for_each(|p| p[2] += shift);

        // Sleeves, if there are any.
        let [_, widest] = bounds(points.iter().map(|p| p[0].abs()));
        let has_sleeves = fit.cuff.is_some() || widest > 0.27 && garment.kind != GarmentKind::Waist;
        if !has_sleeves {
            let arms = vec![0.0; points.len()];
            let model = self.model(None, |[along, height]| along < 0.0 && height > 0.05);
            return (points, model, arms, None);
        }
        let shoulders = joint::ARMS.map(|[shoulder, ..]| self.data.joints[shoulder].map(f64::from));
        let ends = [-1.0, 1.0].map(|side| {
            let near = |p: &&Vec3| match fit.cuff {
                Some([across, up]) => {
                    let gap = [p[0] * side - across * fit.wide, p[1] - lift - up];
                    gap[0].hypot(gap[1]) < 0.07
                }
                None => p[0] * side > widest * 0.94,
            };
            let own: Vec<&Vec3> = points.iter().filter(near).collect();
            let sum = own.iter().fold([0.0; 3], |sum, &&p| add(sum, p));
            scale(sum, 1.0 / own.len().max(1) as f64)
        });
        let ways = [0, 1].map(|side| sub(ends[side], shoulders[side]));
        let model = self.model(Some(ways), |[along, height]| {
            along < fit.sleeve + 0.02 && height > 0.05
        });
        // On which side of the seam every point is, where there is one.
        let beyond = fit.seam.map(|[from, to]| {
            let [across, down] = [(to[0] - from[0]) * fit.wide, to[1] - from[1]];
            let side = |point: &Vec3| {
                let off = [
                    point[0].abs() - from[0] * fit.wide,
                    point[1] - lift - from[1],
                ];
                off[0] * -down + off[1] * across > 0.0
            };
            points.iter().map(side).collect::<Vec<bool>>()
        });
        // Sleeves as long as they should be.
        let wrist = 0.49;
        for point in &mut points {
            let side = usize::from(point[0] > 0.0);
            let (from, way) = model.arms[side];
            let long = length(way);
            let way = scale(way, 1.0 / long);
            let off = sub(*point, from);
            let along = dot(off, way);
            let aside = length(sub(off, scale(way, along)));
            let own = smoothstep(0.03, 0.12, along) * smoothstep(0.16, 0.11, aside);
            let wanted = long * fit.sleeve / wrist / length(ways[side]);
            *point = add(*point, scale(way, along * (wanted - 1.0) * own));
        }
        // Frills reach further than cuffs.
        let flared = if garment.kind == GarmentKind::Dress {
            0.2
        } else {
            0.05
        };
        let arms = [0, 1].map(|side| {
            let (from, way) = model.arms[side];
            let way = scale(way, 1.0 / length(way));
            sleeve(
                &points,
                around,
                (from, way, fit.sleeve, flared),
                beyond.as_deref(),
            )
        });
        let arms = (0..points.len())
            .map(|v| arms[usize::from(points[v][0] > 0.0)][v])
            .collect();
        (
            points,
            model,
            arms,
            fit.seam.map(|[from, _]| from[1] + lift),
        )
    }

    /// Trousers reach from the waist to the ankles, with a leg around each leg.
    fn lay_trousers(
        &self,
        garment: &Garment,
        mut points: Vec<Vec3>,
    ) -> (Vec<Vec3>, Model, Vec<f64>, Option<f64>) {
        let fit = &garment.fit;
        let model = self.model(None, |[along, height]| {
            along < 0.0 && height > 0.04 && height < 1.12
        });
        let [low, high] = bounds(points.iter().map(|p| p[1]));
        for point in &mut points {
            let t = (point[1] - low) / (high - low);
            point[1] = GROUND + fit.hem + (fit.waist - fit.hem) * t + fit.lift;
            point[0] *= fit.wide;
            point[2] *= fit.deep;
        }
        // The middle of every leg on that of the body, at each height.
        let center = |points: &mut dyn Iterator<Item = Vec3>, height: f64| {
            let near: Vec<Vec3> = points
                .filter(|p| (p[1] - GROUND - height).abs() < 0.03)
                .collect();
            let wide = bounds(near.iter().map(|p| p[0].abs()));
            let deep = bounds(near.iter().map(|p| p[2]));
            [(wide[0] + wide[1]) / 2.0, (deep[0] + deep[1]) / 2.0]
        };
        const ROWS: usize = 24;
        let rows: Vec<[f64; 2]> = (0..ROWS)
            .map(|k| {
                let height = fit.hem + (fit.waist - fit.hem) * k as f64 / (ROWS - 1) as f64;
                let own = center(&mut points.iter().copied(), height);
                let body = center(&mut model.skin.iter().map(|skin| skin.point), height);
                let legs = smoothstep(0.80, 0.70, height);
                [(body[0] - own[0]) * legs, body[1] - own[1] + fit.ahead]
            })
            .collect();
        for point in &mut points {
            let t = (point[1] - GROUND - fit.lift - fit.hem) / (fit.waist - fit.hem);
            let at = t.clamp(0.0, 1.0) * (ROWS - 1) as f64;
            let k = (at as usize).min(ROWS - 2);
            let [across, ahead] = [0, 1]
                .map(|axis| rows[k][axis] + (rows[k + 1][axis] - rows[k][axis]) * (at - k as f64));
            // Nothing moves in the middle, where both legs meet.
            point[0] += point[0].signum() * across * smoothstep(0.0, 0.05, point[0].abs());
            point[2] += ahead;
        }
        let arms = vec![0.0; points.len()];
        (points, model, arms, None)
    }
}

/// In place of a share: what is left of the trunk where a sleeve came off it.
const SCRAP: f64 = -1.0;

/// Without scraps of what is 1 where most is 0, nor the other way around.
fn whole(mut on: Vec<f64>, around: &Around) -> Vec<f64> {
    for _ in 0..6 {
        on = around.smoothed(on, 2).into_iter().map(f64::round).collect();
    }
    on
}

/// How much every point belongs to the sleeve around an arm, which hangs from a
/// place in a direction and is so long. A sleeve can touch the trunk, or even be
/// one with it where the model was made in one piece: what tells it apart is
/// that it is a tube, whose outer side is free. What is neither clearly in the
/// tube nor clearly beside it goes with the nearer one over the cloth.
fn sleeve(
    points: &[Vec3],
    around: &Around,
    (from, way, long, flared): (Vec3, Vec3, f64, f64),
    beyond: Option<&[bool]>,
) -> Vec<f64> {
    const STEP: f64 = 0.02;
    /// Widest sleeve.
    const WIDE: f64 = 0.11;
    let side = from[0].signum();
    let out = normalize(sub([side, 0.0, 0.0], scale(way, way[0] * side)));
    // Along the arm, outwards and ahead.
    let own: Vec<Vec3> = (points.iter())
        .map(|&point| {
            let off = sub(point, from);
            [
                dot(off, way),
                dot(off, out),
                off[2] - way[2] * dot(off, way),
            ]
        })
        .collect();
    if let Some(beyond) = beyond {
        let on =
            (own.iter().zip(beyond)).map(|(p, &beyond)| f64::from(beyond && p[0] < long + flared));
        let mut on = whole(on.collect(), around);
        // The end of a sleeve is not one with the hem beside it.
        let mut reached = vec![false; points.len()];
        let mut next: Vec<usize> = (0..points.len())
            .filter(|&v| on[v] == 0.0 && points[v][0].abs() < 0.08)
            .collect();
        while let Some(v) = next.pop() {
            if !std::mem::replace(&mut reached[v], true) {
                let beside = around.0[v].iter().map(|&n| n as usize);
                next.extend(beside.filter(|&n| on[n] == 0.0));
            }
        }
        for (on, reached) in on.iter_mut().zip(reached) {
            if !reached {
                *on = 1.0;
            }
        }
        return (own.iter().zip(on))
            .map(|(&[along, ..], on)| on * smoothstep(0.02, 0.13, along))
            .collect();
    }
    let count = (long / STEP) as usize;
    let rings: Vec<Option<[f64; 3]>> = (0..count)
        .map(|k| {
            let at = (k as f64 + 0.5) * STEP;
            let ring = own
                .iter()
                .filter(|p| (p[0] - at).abs() < STEP && p[1].hypot(p[2]) < 1.6 * WIDE);
            let ring: Vec<&Vec3> = ring.collect();
            let [_, edge] = bounds(ring.iter().map(|p| p[1]));
            // The outer half shows how deep the whole is.
            let half = ring.iter().filter(|p| p[1] > edge - 0.045).map(|p| p[2]);
            let [back, front] = bounds(half);
            let radius = ((front - back) / 2.0).clamp(0.03, WIDE);
            (edge.is_finite() && front > back)
                .then(|| [edge - radius, (front + back) / 2.0, radius])
        })
        .collect();
    let rings: Vec<Option<[f64; 3]>> = (0..count)
        .map(|k| {
            let near = &rings[k.saturating_sub(2)..(k + 3).min(count)];
            let near: Vec<[f64; 3]> = near.iter().flatten().copied().collect();
            let share = 1.0 / near.len() as f64;
            (!near.is_empty()).then(|| {
                near.iter()
                    .fold([0.0; 3], |sum, &r| add(sum, scale(r, share)))
            })
        })
        .collect();
    let tube: Vec<Option<bool>> = (own.iter())
        .map(|&[along, aside, ahead]| {
            let ring = ((along / STEP).max(0.0) as usize).min(count - 1);
            let Some([middle, depth, radius]) = rings[ring] else {
                return Some(false);
            };
            let off = (aside - middle).hypot(ahead - depth) / radius;
            if along < 0.0 || along > long + flared || aside < middle - 1.7 * radius {
                Some(false)
            } else {
                (off < if along > 0.2 { 1.12 } else { 0.9 } || aside > middle).then_some(true)
            }
        })
        .collect();
    let [on, beside] = [true, false].map(|side| around.ways(points, |v| tube[v] == Some(side)));
    let on = on.iter().zip(&beside);
    let on = whole(
        on.map(|(on, beside)| f64::from(on < beside)).collect(),
        around,
    );
    (own.iter().zip(on))
        .map(|(&[along, aside, ahead], on)| {
            let ring = ((along / STEP).max(0.0) as usize).min(count - 1);
            let inside = rings[ring].is_some_and(|[middle, depth, radius]| {
                aside > middle || (aside - middle).hypot(ahead - depth) < 1.1 * radius
            });
            match on == 0.0 && (0.2..long).contains(&along) && inside {
                true => SCRAP,
                false => on * smoothstep(0.02, 0.13, along),
            }
        })
        .collect()
}

/// Take the points of a garment out of the body, and the cloth around them with
/// them. What lies further out goes along: linings stay inside.
fn clear(
    points: &mut [Vec3],
    (triangles, around): (&[[u32; 3]], &Around),
    ways: &[Vec3],
    (body, parts): (&Support, &[u8]),
    room: f64,
) {
    let _ = triangles;
    let ways: Vec<Vec3> = {
        let axes = [0, 1, 2].map(|k| around.smoothed(ways.iter().map(|way| way[k]).collect(), 4));
        (0..points.len())
            .map(|v| normalize([axes[0][v], axes[1][v], axes[2][v]]))
            .collect()
    };
    for (round, times) in [40, 20, 8, 3].into_iter().enumerate() {
        let mut needs: Vec<f64> = (points.iter().zip(parts))
            .zip(&ways)
            .map(|((&point, &parts), &way)| match body.below(point, parts) {
                // In the armpit the next skin can be that of the other side.
                Some((_, out)) if dot(out, way) < 0.3 => 0.0,
                _ => body.lacks(point, parts, room),
            })
            .collect();
        if needs.iter().all(|&need| need < 1e-5) {
            return;
        }
        if round < 2 {
            // The outer side of a thick garment moves with the inner one.
            const NEAR: f64 = 0.022;
            let cell = |point: Vec3| point.map(|v| (v / NEAR).floor() as i32);
            let mut cells: HashMap<[i32; 3], Vec<usize>> = HashMap::new();
            for (v, &point) in points.iter().enumerate().filter(|&(v, _)| needs[v] > 1e-4) {
                cells.entry(cell(point)).or_default().push(v);
            }
            let own = needs.clone();
            for (v, need) in needs.iter_mut().enumerate() {
                let [x, y, z] = cell(points[v]);
                for k in 0..27 {
                    let near = [x + k % 3 - 1, y + k / 3 % 3 - 1, z + k / 9 - 1];
                    for &n in cells.get(&near).into_iter().flatten() {
                        let off = sub(points[v], points[n]);
                        let out = dot(off, ways[v]);
                        let aside = length(sub(off, scale(ways[v], out)));
                        if out > 0.0 && aside < 0.010 && parts[n] & parts[v] != 0 {
                            *need = need.max(own[n]);
                        }
                    }
                }
            }
        }
        let moved = around.draped(&needs, points, 0.35, times);
        for ((point, way), moved) in points.iter_mut().zip(&ways).zip(moved) {
            *point = add(*point, scale(*way, moved));
        }
    }
}

/// Put cloth so far (m) under a garment, but not nearer to the skin than it may
/// be, and leave out what nobody sees there. Skin itself stays where it is.
pub(crate) fn cover(
    points: &mut [Vec3],
    triangles: &mut Vec<[u32; 3]>,
    shell: &Shell,
    skin: &Support,
    [under, least]: [f64; 2],
) {
    // Less than nothing: also into the skin.
    /// How deep under a garment something can still be seen: at its edges, and
    /// when it moves.
    const DEEP: f64 = 0.035;
    // Out of the body, wherever a collar or a hem looks.
    let normals: Vec<Vec3> = (smooth_normals(points, triangles).into_iter().zip(&*points))
        .map(|(normal, &point)| match skin.below(point, !0) {
            Some((_, out)) => out,
            None => normal.map(f64::from),
        })
        .collect();
    let around = Around::new(points.len(), triangles);
    let hits: Vec<Option<f64>> = (points.iter().zip(&normals))
        .map(|(&point, &normal)| shell.hit(point, normal, [-0.03, 0.09]))
        .collect();
    if hits.iter().all(Option::is_none) {
        return;
    }
    let needs: Vec<f64> = (hits.iter())
        .map(|hit| hit.map_or(0.0, |hit| (under - hit).max(0.0)))
        .collect();
    let moved = around.draped(&needs, points, 0.5, 12);
    for (v, moved) in moved.into_iter().enumerate() {
        if moved > 1e-6 && least != 0.0 {
            let place = sub(points[v], scale(normals[v], moved));
            points[v] = if least > 0.0 {
                skin.outside(place, !0, least)
            } else {
                place
            };
        }
    }
    let ways = around.ways(points, |v| hits[v].is_none());
    triangles.retain(|triangle| triangle.iter().any(|&v| ways[v as usize] < DEEP));
}

/// Lay clothes closer to the body, to put a jacket over them: sleeves that end
/// so far along the arm, and what is around the waist.
pub(crate) fn slim(layer: &mut Layer, skin: &Support, sleeve: Option<f64>, trousers: bool) {
    let room = if trousers { 0.009 } else { 0.015 };
    for (point, &[along, height]) in layer.points.iter_mut().zip(&layer.places) {
        let arm = match (along > 0.02, point[0] > 0.0) {
            (true, _) if sleeve.is_none() => continue,
            (true, true) => part::LEFT_ARM,
            (true, false) => part::RIGHT_ARM,
            _ => !(part::LEFT_ARM | part::RIGHT_ARM),
        };
        let (tight, room) = match along > 0.02 {
            true => (smoothstep(0.02, 0.12, along), 0.004),
            false => (smoothstep(0.85, 0.95, height), room),
        };
        if tight == 0.0 {
            continue;
        }
        if let Some((place, out)) = skin.below(*point, arm) {
            let loose = dot(sub(*point, place), out) - room;
            *point = sub(*point, scale(out, loose.max(0.0) * tight));
        }
    }
    if let Some(end) = sleeve {
        let inside = |&v: &u32| layer.places[v as usize][0] < end - 0.045;
        layer
            .triangles
            .retain(|triangle| triangle.iter().all(inside));
    }
    if layer.material == Material::Shirt {
        // In the trousers.
        for (point, &[along, height]) in layer.points.iter_mut().zip(&layer.places) {
            let tight = smoothstep(1.06, 1.0, height);
            if along < 0.0
                && tight > 0.0
                && let Some((place, out)) = skin.below(*point, part::TRUNK)
            {
                let loose = dot(sub(*point, place), out) - 0.004;
                *point = sub(*point, scale(out, loose.max(0.0) * tight));
            }
        }
        let above = |&v: &u32| layer.places[v as usize][1] > 0.97;
        layer
            .triangles
            .retain(|triangle| triangle.iter().any(above));
    }
}

impl Fitted<'_> {
    /// Trousers close to the waist, so that shirts fall over them.
    pub fn tighten(&mut self, skin: &Support) {
        for (point, &[_, height]) in self.points.iter_mut().zip(&self.places) {
            let tight = smoothstep(0.84, 0.92, height);
            if tight > 0.0
                && let Some((place, out)) = skin.below(*point, !0)
            {
                let loose = dot(sub(*point, place), out) - 0.006;
                *point = sub(*point, scale(out, loose.max(0.0) * tight));
            }
        }
    }

    /// Into the trousers with all that is under a height.
    pub fn tuck(&mut self, skin: &Support) {
        /// How far (m) down it still goes.
        const DEEP: f64 = 0.05;
        let waist = self.garment.fit.tuck;
        if waist == 0.0 {
            return;
        }
        for (point, &[along, height]) in self.points.iter_mut().zip(&self.places) {
            let tight = smoothstep(waist + 0.012, waist - 0.006, height);
            if along < 0.0
                && tight > 0.0
                && let Some((place, out)) = skin.below(*point, part::TRUNK)
            {
                let loose = dot(sub(*point, place), out) - 0.003;
                *point = sub(*point, scale(out, loose.max(0.0) * tight));
            }
        }
        let shown = |&v: &u32| {
            let [along, height] = self.places[v as usize];
            along > 0.0 || height > waist - DEEP
        };
        self.triangles.retain(|triangle| triangle.iter().any(shown));
    }

    /// Whether it lies on some cloth or skin.
    pub fn hides(&self, bare: bool) -> bool {
        match self.garment.kind {
            GarmentKind::Hand | GarmentKind::Back | GarmentKind::Waist => false,
            GarmentKind::Belt | GarmentKind::Head => false,
            // Shirts fall over trousers.
            GarmentKind::Bottom => bare,
            _ => true,
        }
    }

    /// Where its sleeves end, if it has any.
    pub fn sleeve(&self) -> Option<f64> {
        let long = self.places.iter().any(|&[along, _]| along > 0.3);
        long.then_some(self.garment.fit.sleeve)
    }

    pub fn shell(&self) -> Shell<'_> {
        Shell::new(&self.points, &self.triangles)
    }

    /// As cloth that other clothes go over.
    pub fn layer(&self) -> Layer {
        Layer {
            points: self.points.clone(),
            triangles: self.triangles.clone(),
            places: self.places.clone(),
            ..Layer::empty(Material::Made)
        }
    }

    /// Add it to the mesh of a body. `number` is that of its sheet.
    pub fn put_on(&self, mesh: &mut Mesh, number: usize) -> Worn {
        let first = mesh.positions.len() as u32;
        let normals = smooth_normals(&self.points, &self.triangles);
        let base = self.points.len() - self.more.len();
        let own = self.welded.iter().map(|&point| point as usize);
        let own = own.zip(self.garment.shape.uvs.iter().copied());
        for (point, uv) in own.chain((base..).zip(self.more.iter().copied())) {
            let [along, height] = self.places[point];
            let stiff = self.stiff[point] as f32;
            mesh.positions.push(self.points[point].map(|v| v as f32));
            mesh.normals.push(normals[point]);
            mesh.uvs.push(uv);
            let material = f32::from(Material::Made as u8);
            mesh.surface.push([material, number as f32, -3.0, stiff]);
            mesh.colors.push([along as f32, height as f32, stiff]);
        }
        // Only triangles that still have their three corners.
        let indices = self.garment.shape.indices.as_chunks::<3>().0.iter();
        let kept: std::collections::HashSet<[u32; 3]> = self.triangles.iter().copied().collect();
        mesh.indices.extend(
            indices
                .filter(|triangle| kept.contains(&triangle.map(|v| self.welded[v as usize])))
                .flat_map(|triangle| triangle.map(|v| v + first)),
        );
        let after = first + self.welded.len() as u32;
        let more = self
            .triangles
            .iter()
            .filter(|triangle| triangle[0] as usize >= base);
        mesh.indices
            .extend(more.flat_map(|triangle| triangle.map(|v| v - base as u32 + after)));
        Worn {
            id: self.garment.id.clone(),
            kind: self.garment.kind,
            vertices: first..mesh.positions.len() as u32,
            sheet: self.garment.sheet.clone(),
        }
    }
}
