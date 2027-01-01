//! What players wear. Every garment is cut out of the surface of the body,
//! widened like a pattern and left to fall.

use face_core::{
    Casual, CasualBottom, CasualShoes, CasualTop, Mesh, Profile, Randomizer, Rgb, Strip,
    cloth_color, hash_seed, smooth_normals,
};

use crate::anatomy::Anatomy;
use crate::cloth::{Cloth, Fabric, Pattern, Support, part};
use crate::data::{Data, joint};
use crate::garment::{Fitted, Garment, GarmentKind, Worn, cover, slim};
use crate::math::{
    Transform, Vec3, add, cross, dot, length, lerp, normalize, scale, smoothstep, sub,
};
use crate::piece::{Piece, open_edges};
use crate::shoes::{Last, Shoe, nearest, piece as part_of_shoe};
use crate::street::{Collar, Skirt};

/// What a player has on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Clothes {
    /// Jersey, shorts, socks and boots in the colors of the kit.
    #[default]
    Kit,
    /// Any of the clothes of [`Casual`]; for players from before those, a
    /// T-shirt or sweatshirt, trousers or shorts, and sneakers.
    Street,
}

impl Clothes {
    pub const ALL: [Self; 2] = [Self::Kit, Self::Street];

    /// Those of a match for players, and those for the street for everybody else.
    pub fn usual(profile: &Profile) -> Self {
        match profile.is_citizen() {
            true => Self::Street,
            false => Self::Kit,
        }
    }

    /// Stable textual key.
    pub const fn key(self) -> &'static str {
        match self {
            Self::Kit => "kit",
            Self::Street => "street",
        }
    }
}

/// First value of the surface of a body's mesh: what it is made of. Must match
/// the `BODY` part of `face-render/shaders/mesh.frag`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Material {
    Skin,
    Jersey,
    Shorts,
    Sock,
    Boot,
    Cotton,
    Denim,
    Twill,
    Sneaker,
    /// Sports shoe of knitted cloth.
    Runner,
    /// Gloves of a goalkeeper.
    Glove,
    /// Tight sleeves under a jersey, and shorts under a skirt.
    Tights,
    // Those of street clothes with a pattern.
    TShirt,
    Sweatshirt,
    Hoodie,
    Shirt,
    Polo,
    TrackJacket,
    Joggers,
    Skirt,
    /// The skirt of a dress; its top is a T-shirt.
    Dress,
    HighTop,
    AnkleBoot,
    /// Garments that were made elsewhere, with pictures of their own.
    Made,
}

impl Material {
    fn is_shoe(self) -> bool {
        matches!(
            self,
            Self::Boot | Self::Sneaker | Self::Runner | Self::HighTop | Self::AnkleBoot
        )
    }

    /// Tops whose color comes from the pattern on them.
    fn is_printed(self) -> bool {
        matches!(
            self,
            Self::Jersey
                | Self::TShirt
                | Self::Sweatshirt
                | Self::Hoodie
                | Self::Shirt
                | Self::Polo
                | Self::TrackJacket
        )
    }
}

struct Top {
    /// The whole one, and as much as a picture of head and shoulders shows.
    pieces: [Piece; 2],
    /// Length (m) from the shoulder.
    sleeve: f64,
    /// Ends in tight cuffs.
    cuffs: bool,
    /// Height (m) where a waistband gathers it.
    waistband: Option<f64>,
    /// Sewn to a skirt there.
    sewn: bool,
    /// How much (m) higher the hem is at the sides, as on shirts with buttons.
    tails: f64,
    /// Width of the pattern compared with chest and arm.
    width: [f64; 2],
    fabric: Fabric,
}

/// Lowest height (m) and longest sleeve (m) of the tops for pictures of head and
/// shoulders.
const BUST: [f64; 2] = [1.06, 0.30];

struct Bottom {
    piece: Piece,
    /// The legs end in tight cuffs.
    cuffs: bool,
    /// It follows the legs all the way down.
    slim: bool,
    /// Height (m) of the end of the legs.
    hem: f64,
    /// Width of the legs compared with the thigh, at the top and at the ankle.
    width: [f64; 2],
    fabric: Fabric,
}

/// All garments, cut once.
pub struct Wardrobe {
    jersey: Top,
    long_jersey: Top,
    shirt: Top,
    sweater: Top,
    shorts: Bottom,
    long_shorts: Bottom,
    trousers: Bottom,
    slim_trousers: Bottom,
    joggers: Bottom,
    button_shirt: Top,
    dress: Top,
    socks: Piece,
    short_socks: Piece,
    /// Under long trousers, which a bent knee pulls up.
    long_socks: Piece,
    /// Points of the feet, right and left, and the same with the ankles.
    feet: [Vec<u32>; 2],
    ankles: [Vec<u32>; 2],
    /// Skin that shows with short and long sleeves, and between shorts and socks.
    forearms: Piece,
    hands: Piece,
    /// Arms and trunk, for tops that leave the shoulders bare.
    trunk: Piece,
    /// What an open collar shows below the neck.
    throat: Piece,
    gloves: Piece,
    /// Arms from inside of a short sleeve to the wrist.
    arms: Piece,
    knees: Piece,
    shins: Piece,
    /// Feet and shins without shoes, up to the knees.
    soles: Piece,
}

/// Marks ribbed collars, cuffs and tops of socks. Must match `mesh.frag`.
const BAND: f64 = -1.0;

/// Height (m) of the waist of shorts and trousers.
const WAISTBAND: f64 = 1.0;

impl Wardrobe {
    /// `triangles` are those of the skin of head and body.
    pub fn new(data: &Data, triangles: &[[u32; 3]]) -> Self {
        let count = data.places.len();
        let place = |v: usize| data.places[v].map(f64::from);
        let cut = |inside: &dyn Fn(f64, f64) -> f64| {
            Piece::cut(count, triangles, |v| {
                let [along, height] = place(v);
                inside(along, height)
            })
        };
        let top = |hem: f64, longer: usize, sleeve: f64| {
            let piece = |hem: f64, sleeve: f64| {
                cut(&|along, height| {
                    (sleeve - along).min(if along > 0.0 { 1.0 } else { height - hem })
                })
            };
            let whole = piece(hem, sleeve).lengthened(longer, 0.013, |(a, _, _)| {
                let [along, height] = place(a as usize);
                along < 0.0 && height < 1.0
            });
            [whole, piece(BUST[0], sleeve.min(BUST[1]))]
        };
        let bottom = |hem: f64| {
            cut(&|along, height| {
                if along > 0.0 {
                    -1.0
                } else {
                    (height - hem).min(WAISTBAND - height)
                }
            })
        };
        let leg = |low: f64, high: f64| {
            cut(&|along, height| {
                if along > 0.0 {
                    -1.0
                } else {
                    (height - low).min(high - height)
                }
            })
        };
        let feet = |high: f64| {
            [false, true].map(|left| {
                (data.share.len()..count)
                    .filter(|&v| {
                        let [along, height] = place(v);
                        let point = data.points[v - data.share.len() + data.active.len()];
                        along < 0.0 && height < high && (point[0] > 0.0) == left
                    })
                    .map(|v| v as u32)
                    .collect()
            })
        };
        let throat = {
            // Points of the head first, then the rest of the body.
            let mut points = vec![[0.0; 3]; count];
            for (&v, &point) in data.active.iter().zip(&data.points) {
                points[v as usize] = point.map(f64::from);
            }
            let below = &data.points[data.active.len()..];
            for (place, &point) in points[data.share.len()..].iter_mut().zip(below) {
                *place = point.map(f64::from);
            }
            let neck = data.joints[joint::NECK].map(f64::from);
            Piece::cut(count, triangles, |v| {
                let [x, y, z] = sub(points[v], neck);
                if place(v)[0] > 0.0 {
                    return -1.0;
                }
                (0.06 - x.abs()).min(z).min(y + 0.17)
            })
        };
        let light = Fabric {
            thickness: 0.004,
            stiffness: 0.3,
            steps: 300,
        };
        let heavy = Fabric {
            thickness: 0.006,
            stiffness: 0.65,
            ..light
        };
        Self {
            jersey: Top {
                pieces: top(0.87, 4, 0.20),
                sleeve: 0.20,
                cuffs: false,
                waistband: None,
                sewn: false,
                tails: 0.0,
                width: [1.10, 1.30],
                fabric: light,
            },
            long_jersey: Top {
                pieces: top(0.87, 4, 0.49),
                sleeve: 0.49,
                cuffs: true,
                waistband: None,
                sewn: false,
                tails: 0.0,
                width: [1.10, 1.22],
                fabric: light,
            },
            shirt: Top {
                pieces: top(0.87, 3, 0.19),
                sleeve: 0.19,
                cuffs: false,
                waistband: None,
                sewn: false,
                tails: 0.0,
                width: [1.08, 1.26],
                fabric: Fabric {
                    stiffness: 0.42,
                    ..light
                },
            },
            sweater: Top {
                pieces: top(0.87, 1, 0.49),
                sleeve: 0.49,
                cuffs: true,
                waistband: Some(0.87),
                sewn: false,
                tails: 0.0,
                width: [1.12, 1.22],
                fabric: heavy,
            },
            shorts: Bottom {
                piece: bottom(0.56),
                cuffs: false,
                slim: false,
                hem: 0.56,
                width: [1.10, 1.16],
                fabric: light,
            },
            long_shorts: Bottom {
                piece: bottom(0.50),
                cuffs: false,
                slim: false,
                hem: 0.50,
                width: [1.06, 1.06],
                fabric: heavy,
            },
            trousers: Bottom {
                piece: bottom(0.098),
                cuffs: false,
                slim: false,
                hem: 0.098,
                width: [1.03, 1.02],
                fabric: heavy,
            },
            slim_trousers: Bottom {
                piece: bottom(0.112),
                cuffs: false,
                slim: true,
                hem: 0.112,
                width: [0.98, 0.72],
                fabric: Fabric {
                    thickness: 0.005,
                    ..heavy
                },
            },
            joggers: Bottom {
                piece: bottom(0.130),
                cuffs: true,
                slim: false,
                hem: 0.130,
                width: [1.07, 0.98],
                fabric: heavy,
            },
            button_shirt: Top {
                pieces: top(0.87, 3, 0.49),
                sleeve: 0.49,
                cuffs: true,
                waistband: None,
                sewn: false,
                tails: 0.058,
                width: [1.06, 1.16],
                fabric: Fabric {
                    stiffness: 0.5,
                    ..light
                },
            },
            dress: Top {
                pieces: top(1.02, 0, 0.17),
                sleeve: 0.17,
                cuffs: false,
                waistband: Some(1.03),
                sewn: true,
                tails: 0.0,
                width: [1.03, 1.18],
                fabric: light,
            },
            socks: leg(0.06, 0.43),
            short_socks: leg(0.06, 0.16),
            long_socks: leg(0.06, 0.29),
            feet: feet(0.14),
            ankles: feet(0.18),
            forearms: cut(&|along, _| along - 0.03),
            hands: cut(&|along, _| along - 0.44),
            trunk: cut(&|along, height| if along > 0.0 { 1.0 } else { height - 0.90 }),
            throat,
            gloves: cut(&|along, _| along - 0.462),
            arms: cut(&|along, _| (along - 0.12).min(0.488 - along)),
            knees: leg(0.40, 0.66),
            shins: leg(0.12, 0.62),
            soles: leg(-1.0, 0.16),
        }
    }
}

/// The body that is dressed.
pub struct Wearer<'a> {
    /// Only what a picture of head and shoulders shows.
    pub bust: bool,
    /// Whether the right and the left hand rest on the shirt.
    pub touching: [bool; 2],
    pub data: &'a Data,
    pub anatomy: &'a Anatomy,
    /// Number in the anatomy of every point of the surface.
    pub numbers: &'a [u32],
    /// Transforms of the points of the anatomy into the pose.
    pub pose: &'a [Transform],
    /// The posed surface of head and body.
    pub points: &'a [Vec3],
    /// Joints in the pose.
    pub joints: &'a [Vec3],
    /// What was made elsewhere, one for each place, from the inside out.
    pub garments: &'a [&'a Garment],
    /// The cap that one of the garments takes the place of.
    pub cap: Option<&'a face_core::Mesh>,
    pub normals: &'a [[f32; 3]],
    /// Normals of the anatomy, standing.
    pub rest_normals: &'a [Vec3],
    /// Height (m) of a point above the collar.
    pub above_collar: &'a dyn Fn(Vec3) -> f64,
    /// Whether the cloth gets its finer folds.
    pub fine: bool,
    /// Whether jerseys have a pattern, a number and a crest.
    pub printed: bool,
    /// Whether the player is not a classic one, whose clothes stay as they are.
    pub varied: bool,
    /// One leg or both are raised so far that shirts start around them.
    pub raised: bool,
}

/// The vertices beside every one on some triangles.
struct Beside {
    /// Where the ones of every vertex start.
    first: Vec<u32>,
    all: Vec<u32>,
}

impl Beside {
    fn new(count: usize, triangles: &[[u32; 3]]) -> Self {
        let mut first = vec![0; count + 1];
        for &v in triangles.as_flattened() {
            first[v as usize + 1] += 1;
        }
        for v in 0..count {
            first[v + 1] += first[v];
        }
        let mut next = first.clone();
        let mut all = vec![0; triangles.len() * 3];
        for &[a, b, c] in triangles {
            for (from, to) in [(a, b), (b, c), (c, a)] {
                all[next[from as usize] as usize] = to;
                next[from as usize] += 1;
            }
        }
        Self { first, all }
    }

    fn of(&self, v: usize) -> impl ExactSizeIterator<Item = usize> + Clone {
        let own = self.first[v] as usize..self.first[v + 1] as usize;
        self.all[own].iter().map(|&n| n as usize)
    }

    /// Mean of the points beside one.
    fn mean(&self, points: &[Vec3], v: usize) -> Vec3 {
        let sum = self.of(v).fold([0.0; 3], |sum, n| add(sum, points[n]));
        scale(sum, 1.0 / self.of(v).len().max(1) as f64)
    }
}

/// How far (m) the points of a cloth have to go, each in its own way, to let
/// things pass with some room, and how the cloth around them goes along: `steep`
/// is how much less (m) from one point to the next. Points whose way is zero
/// stay.
fn give_way(
    points: &[Vec3],
    beside: &Beside,
    ways: &[Vec3],
    things: &[Vec3],
    room: f64,
    steep: f64,
) -> Vec<f64> {
    /// How far to its sides (m) a point of a thing counts, and how deep.
    const BESIDE: f64 = 0.012;
    const DEEP: f64 = 0.09;
    let mut cells: face_core::table::Table<[i32; 3], Vec<Vec3>> = Default::default();
    let cell = |point: Vec3| point.map(|value| (value / DEEP).floor() as i32);
    for &thing in things {
        cells.entry(cell(thing)).or_default().push(thing);
    }
    let needs: Vec<f64> = (points.iter().zip(ways))
        .map(|(&point, &way)| {
            if way == [0.0; 3] || cells.is_empty() {
                return 0.0;
            }
            let [x, y, z] = cell(point);
            let mut most = 0.0f64;
            for k in 0..27 {
                let near = [x + k % 3 - 1, y + k / 3 % 3 - 1, z + k / 9 - 1];
                for &thing in cells.get(&near).into_iter().flatten() {
                    let apart = sub(thing, point);
                    let deep = dot(apart, way) + room;
                    let aside = sub(apart, scale(way, dot(apart, way)));
                    if deep > most && deep < DEEP && dot(aside, aside) < BESIDE * BESIDE {
                        most = deep;
                    }
                }
            }
            most
        })
        .collect();
    if needs.iter().all(|&need| need == 0.0) {
        return needs;
    }
    let mut moved = needs.clone();
    for _ in 0..60 {
        let own = moved.clone();
        for (v, value) in moved.iter_mut().enumerate() {
            if ways[v] != [0.0; 3] {
                let around = beside.of(v).map(|n| own[n]);
                let highest = around.clone().fold(0.0, f64::max);
                let mean = around.sum::<f64>() / beside.of(v).len().max(1) as f64;
                *value = needs[v].max(0.985 * mean).max(highest - steep);
            }
        }
    }
    moved
}

/// The pattern of a shirt with even rows around the hips: on the body, points
/// crowd between the buttocks, and the cloth would pucker there.
fn evened(piece: &Piece, mut pattern: Vec<Vec3>, places: &[[f64; 2]]) -> Vec<Vec3> {
    let low = |v: usize| places[v][0] < 0.0 && places[v][1] < 1.0;
    let beside = Beside::new(pattern.len(), &piece.triangles);
    let mut hem = vec![Vec::new(); pattern.len()];
    for (a, b) in open_edges(&piece.triangles) {
        if low(a as usize) && low(b as usize) {
            hem[a as usize].push(b as usize);
            hem[b as usize].push(a as usize);
        }
    }
    let share = |v: usize| 0.5 * smoothstep(1.06, 0.98, places[v][1]);
    for _ in 0..60 {
        let own = pattern.clone();
        for v in (0..own.len()).filter(|&v| places[v][0] < 0.0 && places[v][1] < 1.06) {
            // Hems along themselves, or they would creep up.
            let middle = match hem[v].as_slice() {
                &[a, b] => lerp(own[a], own[b], 0.5),
                _ => beside.mean(&own, v),
            };
            let moved = lerp(own[v], middle, share(v));
            // Back out: the average lies inside of the curve.
            let [before, after] = [own[v], moved].map(|p| p[0].hypot(p[2]));
            let grow = before / after.max(1e-6);
            pattern[v] = [moved[0] * grow, moved[1], moved[2] * grow];
        }
    }
    pattern
}

/// Hems that turn back on themselves, caught under a leg for example, go
/// straight on instead. `ring` has the points of the hem in order, and `middle`
/// gives the middle of the trunk (z) at some height.
fn untwist(points: &mut [Vec3], ring: &[usize], middle: impl Fn(f64) -> f64) {
    use std::f64::consts::TAU;
    let count = ring.len();
    if count < 24 {
        return;
    }
    // Way around, how far out, and height.
    let place = |point: Vec3| {
        let (x, z) = (point[0], point[2] - middle(point[1]));
        (x.atan2(z), x.hypot(z), point[1])
    };
    let places: Vec<_> = ring.iter().map(|&v| place(points[v])).collect();
    let step = |a: usize, b: usize| {
        let way: f64 = places[b % count].0 - places[a % count].0;
        (way + TAU / 2.0).rem_euclid(TAU) - TAU / 2.0
    };
    let sense = (0..count).map(|k| step(k, k + 1)).sum::<f64>().signum();
    let even = TAU / count as f64;
    // The farthest place on the way so far; those behind it are caught.
    let caught = |k: usize| step(k, k + 1) * sense < 0.1 * even;
    let mut wrong = vec![false; count];
    for k in (0..count).filter(|&k| caught(k)) {
        for near in 0..14 {
            wrong[(k + count + near - 6) % count] = true;
        }
    }
    let Some(start) = (0..count).find(|&k| !wrong[k] && wrong[(k + 1) % count]) else {
        return;
    };
    let (mut from, mut k) = (start, start + 1);
    while k <= start + count {
        if !wrong[k % count] {
            for between in from + 1..k {
                let t = (between - from) as f64 / (k - from) as f64;
                let ((turn, out, high), (_, out_b, high_b)) =
                    (places[from % count], places[k % count]);
                let turn = turn + step(from, k) * t;
                let (out, high) = (out + (out_b - out) * t, high + (high_b - high) * t);
                let (sin, cos) = turn.sin_cos();
                points[ring[between % count]] = [out * sin, high, out * cos + middle(high)];
            }
            from = k;
        }
        k += 1;
    }
}

/// What cloth that lies on the body turns that way at least, for [`unfold`].
const KNOT: f64 = 0.9;

/// Smooth the places where cloth has turned over and shows its inside; `out`
/// is where every point should look, zero for those that may do as they like, and
/// `least` how much of three they should do so at least.
fn unfold(
    points: &mut [Vec3],
    (triangles, beside): (&[[u32; 3]], &Beside),
    out: &[Vec3],
    least: &[f64],
    (body, parts): (&Support, &[u8]),
    room: f64,
) {
    for _ in 0..10 {
        let mut wrong = vec![false; points.len()];
        for triangle in triangles {
            let [a, b, c] = triangle.map(|v| points[v as usize]);
            let normal = normalize(cross(sub(b, a), sub(c, a)));
            let way = triangle.iter().map(|&v| out[v as usize]);
            let way = way.fold([0.0; 3], add);
            if dot(normal, way) < least[triangle[0] as usize] {
                triangle.iter().for_each(|&v| wrong[v as usize] = true);
            }
        }
        if !wrong.contains(&true) {
            break;
        }
        for _ in 0..2 {
            let own = wrong.clone();
            for (v, wrong) in wrong.iter_mut().enumerate() {
                *wrong |= beside.of(v).any(|n| own[n]);
            }
        }
        for _ in 0..6 {
            let own = points.to_vec();
            for v in (0..points.len()).filter(|&v| wrong[v] && out[v] != [0.0; 3]) {
                let middle = beside.mean(&own, v);
                points[v] = lerp(own[v], middle, 0.6);
            }
        }
        for v in (0..points.len()).filter(|&v| wrong[v] && out[v] != [0.0; 3]) {
            points[v] = body.outside(points[v], parts[v], room);
        }
    }
}

/// How the cloth of one player's shirt is cut: a bit wider or closer, and
/// uneven, so that everybody gets folds of their own.
struct Folds {
    /// Added to the width, as a share of the chest.
    width: f64,
    /// Waves around the trunk: how many, how they lean, and where they start.
    waves: [[f64; 3]; 4],
    /// How far (m) the points of a collar go aside, and down.
    collar: [f64; 2],
}

impl Folds {
    fn of(profile: &Profile) -> Self {
        let mut random = Randomizer::new(hash_seed(&format!("{}:folds", profile.seed())));
        let mut between = |low: f64, high: f64| low + (high - low) * random.next_f64();
        Self {
            width: between(-0.03, 0.05),
            waves: [2.0, 3.0, 4.0, 5.0].map(|count| {
                [
                    count,
                    between(-9.0, 9.0),
                    between(0.0, std::f64::consts::TAU),
                ]
            }),
            collar: [between(0.018, 0.036), between(0.050, 0.059)],
        }
    }

    /// Room (m) that a place around the trunk (0–1) and over the ground gets.
    fn at(&self, turn: f64, height: f64) -> f64 {
        let waves = self.waves.iter().map(|&[count, lean, start]| {
            (std::f64::consts::TAU * count * turn + lean * height + start).sin()
        });
        0.0045 * waves.sum::<f64>()
    }
}

/// Part of the body at a place of its surface.
fn part_of([along, height]: [f64; 2], left: bool) -> u8 {
    match (along > 0.0, height < 0.80) {
        (true, _) if left => part::LEFT_ARM,
        (true, _) => part::RIGHT_ARM,
        (_, true) if left => part::LEFT_LEG,
        (_, true) => part::RIGHT_LEG,
        _ => part::TRUNK,
    }
}

/// A point of a line on a cloth.
#[derive(Clone, Copy)]
pub(crate) struct Rim {
    pub point: Vec3,
    pub out: Vec3,
    /// Length (m) of the whole line.
    pub long: f64,
    /// As those of the cloth.
    pub place: [f64; 2],
    /// Way to the left and to the front on the pattern, if the cloth has one.
    pub pattern: [f64; 2],
}

impl Rim {
    /// Way around the trunk (rad): 0 is the front, and the left positive.
    pub fn turn(&self) -> f64 {
        self.pattern[0].atan2(self.pattern[1])
    }
}

/// One part of the mesh under construction.
pub(crate) struct Layer {
    pub points: Vec<Vec3>,
    pub triangles: Vec<[u32; 3]>,
    pub places: Vec<[f64; 2]>,
    /// Shoes: way to the side from their middle (m).
    pub sides: Vec<f64>,
    /// In place of a color. Skin: how much of palm, joint and nail there is.
    /// Jerseys: way (m) to the left on the pattern, and the way around the arm
    /// as a cosine (the outside of a hanging arm is 1) and a sine (the front).
    pub masks: Vec<[f64; 3]>,
    /// Jerseys: way (m) to the front from the middle of the trunk. Shorts:
    /// height (m) over the hem.
    pub depths: Vec<f64>,
    /// Shoes: the piece they are a part of. Trousers: way (m) to the front
    /// from the seams at their sides. Ribbed bands: [`BAND`].
    pub pieces: Vec<f64>,
    /// Where the points are before the pose, if that is known.
    pub rests: Vec<Vec3>,
    pub color: [f64; 3],
    pub material: Material,
    /// Whether its hems are done.
    pub rolled: bool,
    /// Points and triangles of the cloth itself, that come before those of its
    /// hems: these turn away from the light right at the edge.
    pub flat: Option<[usize; 2]>,
}

impl Wearer<'_> {
    fn number(&self, v: usize) -> usize {
        self.numbers[v] as usize
    }

    fn rest(&self, piece: &Piece) -> Vec<Vec3> {
        let points = &self.anatomy.points;
        let points =
            piece.sample(|a, b, t| lerp(points[self.number(a)], points[self.number(b)], t));
        let down = |(point, drop): (Vec3, &f64)| sub(point, [0.0, *drop, 0.0]);
        points.into_iter().zip(&piece.drop).map(down).collect()
    }

    fn turns(&self, piece: &Piece) -> Vec<Transform> {
        piece.sample(|a, b, t| {
            let ends = [(a, 1.0 - t), (b, t)];
            Transform::blend(ends.map(|(v, share)| (self.pose[self.number(v)], share)))
        })
    }

    fn skin(&self, piece: &Piece) -> Vec<Vec3> {
        piece.sample(|a, b, t| lerp(self.points[a], self.points[b], t))
    }

    fn normals(&self, piece: &Piece) -> Vec<Vec3> {
        piece.sample(|a, b, t| {
            let [a, b] = [a, b].map(|v| self.normals[v].map(f64::from));
            let normal = lerp(a, b, t);
            scale(normal, 1.0 / length(normal).max(1e-9))
        })
    }

    fn places(&self, piece: &Piece) -> Vec<[f64; 2]> {
        let places = piece.sample(|a, b, t| {
            let [a, b] = [a, b].map(|v| self.data.places[v].map(f64::from));
            [0, 1].map(|k| a[k] + (b[k] - a[k]) * t)
        });
        let down = |([along, height], drop): ([f64; 2], &f64)| [along, height - drop];
        places.into_iter().zip(&piece.drop).map(down).collect()
    }

    /// A pattern in the pose, on the skin under it.
    fn worn(&self, piece: &Piece, rest: &[Vec3], pattern: &[Vec3]) -> Vec<Vec3> {
        let turns = self.turns(piece);
        let mut skin = self.skin(piece).into_iter().zip(&turns).zip(&piece.drop);
        rest.iter()
            .zip(pattern)
            .map(|(&rest, &pattern)| {
                let ((skin, turn), &drop) = skin.next().expect("as many points");
                // The hanging rows are measured from the hem.
                let by = sub(sub(pattern, rest), [0.0, drop, 0.0]);
                add(skin, turn.direction(by))
            })
            .collect()
    }

    /// How the pose moves the waist, and how much the joined neck moves it on.
    pub(crate) fn hips(&self) -> (Transform, Vec3) {
        let waist =
            |&(_, place): &(usize, &[f32; 2])| place[0] < 0.0 && (1.0..1.06).contains(&place[1]);
        let places = self.data.places.iter().enumerate();
        let waist: Vec<usize> = places.filter(waist).map(|(v, _)| v).collect();
        let share = 1.0 / waist.len() as f64;
        let turns = waist.iter().map(|&v| (self.pose[self.number(v)], share));
        let (v, number) = (waist[0], self.number(waist[0]));
        let posed = self.pose[number].point(self.anatomy.points[number]);
        (Transform::blend(turns), sub(self.points[v], posed))
    }

    /// Bare skin.
    fn bare(&self, piece: &Piece, masks: &[[f64; 3]]) -> Layer {
        let mix = |a: [f64; 3], b: [f64; 3]| lerp(a, b, 0.5);
        let masks = piece.sample(|a, b, t| lerp(masks[self.number(a)], masks[self.number(b)], t));
        let mut layer = self.tight(piece, 0.0, [0.0; 3], Material::Skin);
        layer.masks = piece.spread(&masks, mix);
        if self.printed {
            self.go_around(&mut layer, piece);
        }
        layer
    }

    /// Give the skin of arms and legs the way around them, for tattoos: as a
    /// cosine (outside of a hanging arm, back of a leg) and a sine (front of an
    /// arm, outside of a leg), and which limb it is.
    fn go_around(&self, layer: &mut Layer, piece: &Piece) {
        let joints = &self.anatomy.joints;
        let rest = piece.refined(&self.rest(piece));
        for (point, &[along, _]) in rest.into_iter().zip(&layer.places) {
            let side = usize::from(point[0] > 0.0);
            let arm = along > 0.0;
            let [top, middle, end] =
                if arm { joint::ARMS } else { joint::LEGS }[side].map(|k| joints[k]);
            let lower = if arm {
                dot(sub(point, middle), sub(middle, top)) > 0.0
            } else {
                point[1] < middle[1]
            };
            let (from, to) = if lower { (middle, end) } else { (top, middle) };
            let way = normalize(sub(to, from));
            let out = sub(point, from);
            let out = normalize(sub(out, scale(way, dot(out, way))));
            let outwards = [if side == 1 { 1.0 } else { -1.0 }, 0.0, 0.0];
            let [cos, sin] = if arm {
                [[0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]
            } else {
                [[0.0, 0.0, -1.0], outwards]
            }
            .map(|axis| dot(out, normalize(sub(axis, scale(way, dot(axis, way))))));
            layer.sides.push(cos);
            layer.depths.push(sin);
            layer.pieces.push(if arm { 1.0 } else { 3.0 } + side as f64);
        }
    }

    /// Palms of gloves, and how far (0–1) they are from the wrist.
    fn glove_masks(&self, piece: &Piece, masks: &[[f64; 3]]) -> Vec<[f64; 3]> {
        let mut gloves = self.bare(piece, masks).masks;
        for (mask, [along, _]) in gloves.iter_mut().zip(self.finer_places(piece)) {
            *mask = [mask[0], mask[1], along];
        }
        gloves
    }

    /// Palms, joints and nails of all points of the anatomy.
    fn skin_masks(&self) -> Vec<[f64; 3]> {
        let (points, joints) = (&self.anatomy.points, &self.anatomy.joints);
        let mut masks = vec![[0.0; 3]; points.len()];
        for (side, [_, elbow, wrist]) in joint::ARMS.into_iter().enumerate() {
            let first = wrist + 1;
            // Five fingers of four joints: thumb, index, middle, ring, little.
            let finger = |number: usize, step: usize| joints[first + number * 4 + step];
            let hand = joints[wrist];
            let cross = |a: Vec3, b: Vec3| {
                [
                    a[1] * b[2] - a[2] * b[1],
                    a[2] * b[0] - a[0] * b[2],
                    a[0] * b[1] - a[1] * b[0],
                ]
            };
            let palm = cross(sub(finger(1, 0), hand), sub(finger(4, 0), hand));
            // The thumb lies on the side of the palm.
            let towards = dot(palm, sub(finger(0, 2), hand)).signum();
            let palm = scale(palm, towards / length(palm));
            for (v, place) in self.data.places.iter().enumerate() {
                let number = self.numbers[v] as usize;
                if place[0] < 0.2 || self.left(v) != (side == 1) {
                    continue;
                }
                let (point, normal) = (points[number], self.rest_normals[number]);
                let facing = dot(normal, palm);
                let past = dot(sub(point, hand), sub(finger(2, 0), hand))
                    / length(sub(finger(2, 0), hand));
                let inside = smoothstep(0.0, 0.5, facing) * smoothstep(-0.01, 0.02, past);
                let mut joint = smoothstep(0.045, 0.015, length(sub(point, joints[elbow])))
                    * smoothstep(0.0, -0.6, normal[2]);
                let mut nail = 0.0f64;
                for number in 0..5 {
                    for step in 0..3 {
                        let near = length(sub(point, finger(number, step)));
                        let knuckle =
                            smoothstep(0.016, 0.007, near) * smoothstep(0.0, -0.5, facing);
                        joint =
                            joint.max(knuckle * if step == 0 && number == 0 { 0.0 } else { 0.8 });
                    }
                    let (from, to) = (finger(number, 2), finger(number, 3));
                    let way = sub(to, from);
                    let t = dot(sub(point, from), way) / dot(way, way);
                    let off = sub(point, lerp(from, to, t));
                    // The back of a finger; that of the thumb looks sideways.
                    let back = if number == 0 {
                        let flat = cross(way, cross(palm, way));
                        scale(flat, -1.0 / length(flat).max(1e-9))
                    } else {
                        scale(palm, -1.0)
                    };
                    let wide = length(sub(off, scale(back, dot(off, back))));
                    nail = nail.max(
                        smoothstep(0.42, 0.55, t)
                            * smoothstep(1.25, 1.05, t)
                            * smoothstep(0.0075, 0.0055, wide)
                            * smoothstep(0.35, 0.65, dot(normal, back)),
                    );
                }
                masks[number] = [inside, joint.min(1.0) * (1.0 - nail), nail];
            }
        }
        // Knees.
        for [_, knee, _] in joint::LEGS {
            for (number, &point) in points.iter().enumerate() {
                let near = smoothstep(0.075, 0.03, length(sub(point, joints[knee])) - 0.02);
                let ahead = smoothstep(0.2, 0.8, self.rest_normals[number][2]);
                let mask = &mut masks[number][1];
                *mask = mask.max(near * ahead * 0.7);
            }
        }
        masks
    }

    /// Tight clothes and skin: a fixed distance from the body.
    fn tight(&self, piece: &Piece, thickness: f64, color: [f64; 3], material: Material) -> Layer {
        let normals = self.normals(piece);
        let out = |(point, &normal): (Vec3, &Vec3)| add(point, scale(normal, thickness));
        let points: Vec<Vec3> = self
            .skin(piece)
            .into_iter()
            .zip(&normals)
            .map(out)
            .collect();
        self.layer(piece, points, color, material)
    }

    /// Long socks: over a pad on the shin, and thicker than skin.
    fn socks(&self, piece: &Piece, color: [f64; 3]) -> Layer {
        let ahead = piece.sample(|a, b, t| {
            let [a, b] = [a, b].map(|v| self.rest_normals[self.number(v)]);
            lerp(a, b, t)
        });
        let normals = self.normals(piece);
        let points = self
            .skin(piece)
            .into_iter()
            .enumerate()
            .map(|(v, point)| {
                let height = self.places(piece)[v][1];
                let pad = smoothstep(0.35, 0.75, ahead[v][2])
                    * smoothstep(0.145, 0.175, height)
                    * smoothstep(0.355, 0.325, height);
                add(point, scale(normals[v], 0.0028 + 0.0045 * pad))
            })
            .collect();
        self.layer(piece, points, color, Material::Sock)
    }

    /// Socks for shoes, not for boots.
    fn low_socks<'w>(&self, wardrobe: &'w Wardrobe, trousers: bool) -> &'w Piece {
        match self.varied && trousers {
            true => &wardrobe.long_socks,
            false => &wardrobe.short_socks,
        }
    }

    /// The ribbed collar of a shirt.
    fn collar(&self, shirt: &Layer, half: f64, thick: f64) -> Layer {
        let sources = shirt.points.iter().zip(&shirt.places);
        let height = sources.map(|(&point, &[along, _])| {
            // Raised arms are not part of the collar.
            if along < 0.0 {
                (self.above_collar)(point) + half - 0.001
            } else {
                -1.0
            }
        });
        let trunk = self.support(|[along, height]| along < 0.02 && height > 1.0);
        self.bands(shirt, height.collect(), half, thick, |rims| {
            if self.varied {
                stand_collar(rims, &trunk, half, thick);
            }
        })
    }

    /// Ribbed bands along the closed lines on a cloth where the values are 0:
    /// half as wide and as thick as given.
    fn band(&self, cloth: &Layer, values: Vec<f64>, half: f64, thick: f64) -> Layer {
        self.bands(cloth, values, half, thick, |_| {})
    }

    /// The same, after a change to the middle of each and to the way out of it.
    fn bands(
        &self,
        cloth: &Layer,
        values: Vec<f64>,
        half: f64,
        thick: f64,
        change: impl Fn(&mut [Rim]),
    ) -> Layer {
        const SIDES: usize = 14;
        let mut band = Layer {
            color: cloth.color,
            ..Layer::empty(cloth.material)
        };
        for mut line in cloth.rims(values) {
            change(&mut line);
            let count = line.len();
            let long = line[0].long;
            let first = band.points.len() as u32;
            for k in 0..count {
                let Rim {
                    point, out, place, ..
                } = line[k];
                let along = sub(
                    line[(k + 1) % count].point,
                    line[(k + count - 1) % count].point,
                );
                let along = scale(along, 1.0 / length(along).max(1e-9));
                let out = sub(out, scale(along, dot(out, along)));
                let out = scale(out, 1.0 / length(out).max(1e-9));
                let up = [
                    out[1] * along[2] - out[2] * along[1],
                    out[2] * along[0] - out[0] * along[2],
                    out[0] * along[1] - out[1] * along[0],
                ];
                for side in 0..SIDES {
                    let turn = side as f64 / SIDES as f64 * std::f64::consts::TAU;
                    let (sin, cos) = turn.sin_cos();
                    // Flat with round edges.
                    let flat = |value: f64| value.signum() * value.abs().sqrt();
                    let across = scale(up, flat(cos) * half);
                    let above = scale(out, flat(sin) * thick + 0.0012);
                    band.points.push(add(point, add(across, above)));
                    band.places.push(place);
                    band.sides.push(k as f64 * long / count as f64);
                    band.pieces.push(BAND);
                }
            }
            let vertex =
                |k: usize, side: usize| first + ((k % count) * SIDES + side % SIDES) as u32;
            let start = band.triangles.len();
            for k in 0..count {
                for side in 0..SIDES {
                    let [a, b] = [vertex(k, side), vertex(k, side + 1)];
                    let [c, d] = [vertex(k + 1, side), vertex(k + 1, side + 1)];
                    band.triangles.extend([[a, b, c], [b, d, c]]);
                }
            }
            // Its outside is on the outside.
            let [a, b, c] = band.triangles[start].map(|v| band.points[v as usize]);
            let (u, v) = (sub(b, a), sub(c, a));
            let normal = [
                u[1] * v[2] - u[2] * v[1],
                u[2] * v[0] - u[0] * v[2],
                u[0] * v[1] - u[1] * v[0],
            ];
            if dot(normal, sub(a, line[0].point)) < 0.0 {
                for triangle in &mut band.triangles[start..] {
                    triangle.swap(1, 2);
                }
            }
        }
        band
    }

    fn layer(
        &self,
        piece: &Piece,
        points: Vec<Vec3>,
        color: [f64; 3],
        material: Material,
    ) -> Layer {
        Layer {
            points: piece.refined(&points),
            triangles: piece.fine.clone(),
            places: self.finer_places(piece),
            sides: Vec::new(),
            masks: Vec::new(),
            depths: Vec::new(),
            pieces: Vec::new(),
            rests: piece.refined(&self.rest(piece)),
            color,
            material,
            rolled: false,
            flat: None,
        }
    }

    fn finer_places(&self, piece: &Piece) -> Vec<[f64; 2]> {
        // Like the points, so that lines on the cloth stay straight.
        let places = self.places(piece);
        let places: Vec<Vec3> = places.iter().map(|&[a, b]| [a, b, 0.0]).collect();
        let finer = piece.refined(&places);
        finer.into_iter().map(|[a, b, _]| [a, b]).collect()
    }

    /// Whether a place on the standing body is on its left.
    fn left(&self, v: usize) -> bool {
        // Points of the head have no arms and legs to tell apart.
        let number = self.numbers[v] as usize;
        self.data
            .points
            .get(number)
            .is_some_and(|point| point[0] > 0.0)
    }

    /// The bare body.
    pub(crate) fn support(&self, on: impl Fn([f64; 2]) -> bool) -> Support {
        let mut support = Support::default();
        for (v, place) in self.data.places.iter().enumerate() {
            let place = place.map(f64::from);
            if on(place) {
                let normal = self.normals[v].map(f64::from);
                support.add(self.points[v], normal, part_of(place, self.left(v)));
            }
        }
        support
    }

    /// Parts that a garment can touch.
    fn touches(&self, piece: &Piece, places: &[[f64; 2]]) -> Vec<u8> {
        let sources = piece.source.iter().zip(places);
        sources
            .map(|(&(v, _, _), &[along, height])| {
                let left = self.left(v as usize);
                let arm = part_of([1.0, height], left);
                let leg = part_of([-1.0, 0.0], left);
                match (along, height) {
                    (0.07.., _) => arm,
                    (0.0.., _) => arm | part::TRUNK,
                    (_, ..0.74) => leg,
                    (_, ..0.80) => leg | part::TRUNK,
                    _ => part::TRUNK | part::LEFT_LEG | part::RIGHT_LEG,
                }
            })
            .collect()
    }

    /// Let a garment fall in its coarse mesh and then in the finer one.
    #[expect(
        clippy::too_many_arguments,
        reason = "all of them describe one garment"
    )]
    fn fall(
        &self,
        piece: &Piece,
        pattern: &[Vec3],
        fitted: Vec<f64>,
        start: Vec<Vec3>,
        free: Vec<f64>,
        support: &Support,
        fabric: Fabric,
    ) -> Vec<Vec3> {
        let touches = if (self.places(piece).iter()).any(|place| place[0] > 0.07) {
            // Shirts hang over both legs.
            let mut places = self.places(piece);
            for place in &mut places {
                place[1] = place[1].max(0.9);
            }
            self.touches(piece, &places)
        } else {
            self.touches(piece, &self.places(piece))
        };
        let normals = smooth_normals(&start, &piece.triangles);
        let mut cloth = Cloth::new(
            &piece.triangles,
            &Pattern {
                points: pattern,
                worn: &start,
                fitted: &fitted,
            },
            start.clone(),
            free.clone(),
            touches.clone(),
        );
        cloth.take_out(&normals, support, fabric.thickness);
        cloth.settle(support, fabric);
        let refined = piece.refined(&cloth.points);
        if !self.fine {
            return refined;
        }
        let half = |a: f64, b: f64| (a + b) / 2.0;
        let finer = Pattern {
            points: &piece.refined(pattern),
            worn: &piece.refined(&start),
            fitted: &piece.spread(&fitted, half),
        };
        let free = piece.spread(&free, |a, b| if a * b > 0.0 { half(a, b) } else { 0.0 });
        let touches = piece.spread(&touches, |a, b| a | b);
        let mut cloth = Cloth::new(&piece.fine, &finer, refined, free, touches);
        let fabric = Fabric {
            steps: 72,
            ..fabric
        };
        cloth.settle(support, fabric);
        cloth.clear(support, fabric.thickness * 0.75);
        // A sewn hem has no corners that stand out.
        let mut beside: std::collections::BTreeMap<u32, Vec<u32>> = Default::default();
        for (a, b) in open_edges(&piece.fine) {
            beside.entry(a).or_default().push(b);
            beside.entry(b).or_default().push(a);
        }
        for _ in 0..2 {
            let own = cloth.points.clone();
            for (&v, ends) in &beside {
                if let &[a, b] = ends.as_slice() {
                    let middle = lerp(own[a as usize], own[b as usize], 0.5);
                    cloth.points[v as usize] = lerp(own[v as usize], middle, 0.5);
                }
            }
        }
        cloth.clear(support, fabric.thickness * 0.75);
        cloth.points
    }

    /// Hands that rest on the shirt press it against the trunk, and the cloth
    /// around them goes along. As bodies in the simulation they would lift it.
    fn press(&self, points: &mut [Vec3], piece: &Piece, support: &Support, thickness: f64) {
        /// Room (m) that the flesh gives.
        const GIVES: f64 = 0.002;
        let middle = self.anatomy.joints[joint::SPINE[0]][2];
        let inwards = |point: Vec3| normalize([-point[0], 0.0, middle - point[2]]);
        let palms: Vec<Vec3> = (self.data.places.iter().enumerate())
            .filter(|&(v, &[along, _])| along > 0.30 && self.touching[usize::from(self.left(v))])
            .filter(|&(v, _)| {
                let normal = self.normals[v].map(f64::from);
                dot(normal, inwards(self.points[v])) > 0.1
            })
            .map(|(v, _)| self.points[v])
            .collect();
        if palms.is_empty() {
            return;
        }
        let ways: Vec<Vec3> = (points.iter().zip(self.finer_places(piece)))
            .map(|(&point, [along, _])| {
                if along > 0.0 {
                    [0.0; 3]
                } else {
                    inwards(point)
                }
            })
            .collect();
        let beside = Beside::new(points.len(), &piece.fine);
        let moved = give_way(points, &beside, &ways, &palms, GIVES, 1.0);
        for (point, moved) in points.iter_mut().zip(moved) {
            if moved > 1e-5 {
                let place = add(*point, scale(inwards(*point), moved));
                *point = support.outside(place, part::TRUNK, thickness * 0.75);
            }
        }
    }

    fn bottom(
        &self,
        bottom: &Bottom,
        support: &Support,
        color: [f64; 3],
        material: Material,
    ) -> Layer {
        let piece = &bottom.piece;
        let (rest, places) = (self.rest(piece), self.places(piece));
        let joints = &self.anatomy.joints;
        // How wide the thigh is, under the hips.
        let radius = |point: Vec3, side: usize| {
            let [hip, knee, ankle] = joint::LEGS[side].map(|k| joints[k]);
            let (from, to) = if point[1] > knee[1] {
                (hip, knee)
            } else {
                (knee, ankle)
            };
            let t = ((point[1] - from[1]) / (to[1] - from[1])).min(1.0);
            let axis = lerp(from, to, t);
            let out = [point[0] - axis[0], 0.0, point[2] - axis[2]];
            (axis, out, length(out))
        };
        let side = |point: Vec3| usize::from(point[0] > 0.0);
        let thigh: Vec<f64> = rest
            .iter()
            .zip(&places)
            .filter(|(_, place)| (0.68..0.74).contains(&place[1]))
            .map(|(&point, _)| radius(point, side(point)).2)
            .collect();
        let thigh = thigh.iter().sum::<f64>() / thigh.len().max(1) as f64;
        let normals = piece.sample(|a, b, t| {
            let [a, b] = [a, b].map(|v| self.rest_normals[self.number(v)]);
            lerp(a, b, t)
        });
        let pattern: Vec<Vec3> = rest
            .iter()
            .zip(&places)
            .enumerate()
            .map(|(v, (&point, &[_, height]))| {
                let normal = normals[v];
                let eased = add(point, scale(normal, 0.008 * smoothstep(1.0, 0.95, height)));
                let (axis, out, own) = radius(point, side(point));
                let down = smoothstep(0.80, 0.70, height);
                let width = bottom.width[0]
                    + (bottom.width[1] - bottom.width[0])
                        * ((0.75 - height) / 0.70).clamp(0.0, 1.0);
                // Trousers get narrower below the knee.
                let narrow = 1.0 - 0.27 * smoothstep(0.55, 0.12, height);
                let mut wide = (own + 0.008).max(thigh * width * narrow);
                if bottom.slim {
                    wide += (own + 0.0095 - wide) * smoothstep(0.80, 0.55, height);
                }
                if bottom.cuffs {
                    let cuff = smoothstep(bottom.hem + 0.075, bottom.hem + 0.022, height);
                    wide += (own + 0.0075 - wide) * cuff;
                }
                let straight = [
                    axis[0] + out[0] / own.max(1e-6) * wide,
                    // A little too long, so that it folds.
                    point[1],
                    axis[2] + out[2] / own.max(1e-6) * wide,
                ];
                lerp(eased, straight, down)
            })
            .collect();
        let start = self.worn(piece, &rest, &pattern);
        let free = places
            .iter()
            .map(|place| {
                if place[1] > WAISTBAND - 0.025 {
                    0.0
                } else if bottom.cuffs && place[1] < bottom.hem + 0.022 {
                    // Tight around the ankles, but they can give.
                    0.1
                } else {
                    1.0
                }
            })
            .collect();
        let fitted = places
            .iter()
            .map(|place| 0.8 * smoothstep(0.86, 0.97, place[1]))
            .collect();
        let mut points = self.fall(piece, &pattern, fitted, start, free, support, bottom.fabric);
        if self.fine {
            // Folds that lie on top of each other show through the shirt.
            let half = |a: Vec3, b: Vec3| lerp(a, b, 0.5);
            let out = piece.spread(&self.normals(piece), half);
            let places = self.finer_places(piece);
            let least: Vec<f64> = (places.iter())
                .map(|place| -0.35 + 1.0 * smoothstep(0.70, 0.80, place[1]))
                .collect();
            let parts = vec![part::TRUNK | part::LEFT_LEG | part::RIGHT_LEG; points.len()];
            let room = bottom.fabric.thickness * 0.75;
            let body = (support, parts.as_slice());
            let beside = Beside::new(points.len(), &piece.fine);
            unfold(
                &mut points,
                (&piece.fine, &beside),
                &out,
                &least,
                body,
                room,
            );
        }
        let seams: Vec<f64> = (rest.iter())
            .map(|&point| radius(point, side(point)).1[2])
            .collect();
        Layer {
            sides: vec![bottom.hem; points.len()],
            points,
            triangles: piece.fine.clone(),
            // Nothing of it is on an arm; the shader finds pockets and fly.
            places: (piece.refined(&rest).iter().zip(self.finer_places(piece)))
                .map(|(point, [_, height])| [-1.5 - point[0], height])
                .collect(),
            masks: Vec::new(),
            depths: {
                let heights = piece.refined(&rest).into_iter().map(|point| point[1]);
                let lowest = heights.clone().fold(f64::INFINITY, f64::min);
                heights.map(|height| height - lowest).collect()
            },
            pieces: piece.spread(&seams, |a, b| (a + b) / 2.0),
            rests: piece.refined(&pattern),
            color,
            material,
            rolled: false,
            flat: None,
        }
    }

    fn top(
        &self,
        top: &Top,
        support: &Support,
        (color, material): ([f64; 3], Material),
        folds: &Folds,
    ) -> Layer {
        const BINS: usize = 36;
        const HEM: usize = 120;
        let piece = &top.pieces[usize::from(self.bust)];
        let (rest, places) = (self.rest(piece), self.places(piece));
        let joints = &self.anatomy.joints;
        let spine = joint::SPINE.map(|k| joints[k]);
        // Middle of the trunk at some height.
        let middle = |height: f64| {
            let above = spine.iter().position(|p| p[1] > height).unwrap_or(3).max(1);
            let (low, high) = (spine[above - 1], spine[above]);
            lerp(
                low,
                high,
                ((height - low[1]) / (high[1] - low[1])).clamp(0.0, 1.0),
            )[2]
        };
        let around = |point: Vec3| {
            let out = [point[0], 0.0, point[2] - middle(point[1])];
            let turn = (out[0].atan2(out[2]) / std::f64::consts::TAU).rem_euclid(1.0);
            (out, length(out), turn * BINS as f64)
        };
        // Outline of the chest, seen from above.
        let mut chest = [0.0f64; BINS];
        for (&point, &[along, height]) in rest.iter().zip(&places) {
            if along < 0.0 && (1.16..1.27).contains(&height) {
                let (_, radius, bin) = around(point);
                let bin = bin as usize % BINS;
                chest[bin] = chest[bin].max(radius);
            }
        }
        for _ in 0..2 {
            let own = chest;
            for (k, value) in chest.iter_mut().enumerate() {
                let sides = own[(k + 1) % BINS] + own[(k + BINS - 1) % BINS];
                *value = (own[k] * 2.0 + sides) / 4.0;
            }
        }
        // Place along the arm, and way out from its middle.
        let arm = |point: Vec3| {
            let [shoulder, elbow, wrist] =
                joint::ARMS[usize::from(point[0] > 0.0)].map(|k| joints[k]);
            let onto = |from: Vec3, to: Vec3| {
                let way = sub(to, from);
                let t = dot(sub(point, from), way) / dot(way, way);
                lerp(from, to, t)
            };
            let (upper, lower) = (onto(shoulder, elbow), onto(elbow, wrist));
            // The nearer half of the arm.
            let past = dot(sub(point, elbow), sub(elbow, shoulder)) > 0.0;
            let axis = if past { lower } else { upper };
            let out = sub(point, axis);
            (axis, out, length(out))
        };
        let biceps: Vec<f64> = rest
            .iter()
            .zip(&places)
            .filter(|(_, place)| (0.11..0.16).contains(&place[0]))
            .map(|(&point, _)| arm(point).2)
            .collect();
        let biceps = biceps.iter().sum::<f64>() / biceps.len().max(1) as f64;
        let pattern: Vec<Vec3> = rest
            .iter()
            .zip(&places)
            .map(|(&point, &[along, height])| {
                let (out, own, bin) = around(point);
                let (first, t) = (bin as usize % BINS, bin.fract());
                let outline = chest[first] + (chest[(first + 1) % BINS] - chest[first]) * t;
                let below = smoothstep(1.30, 1.10, height);
                let loose = outline * (top.width[0] + folds.width);
                let mut wide = (own + 0.012).max(loose + folds.at(bin / BINS as f64, height));
                if let Some(gathered) = top.waistband {
                    let band = smoothstep(gathered + 0.05, gathered, height);
                    wide += (own + 0.012 - wide) * band;
                }
                let wide =
                    own + 0.006 * smoothstep(1.46, 1.32, height) + (wide - own - 0.006) * below;
                let trunk = [
                    out[0] / own.max(1e-6) * wide,
                    point[1],
                    out[2] / own.max(1e-6) * wide + point[2] - out[2],
                ];
                let (axis, out, own) = arm(point);
                let end = if top.cuffs {
                    smoothstep(0.44, 0.47, along)
                } else {
                    0.0
                };
                let taper = 1.0
                    - if top.cuffs {
                        0.25 * smoothstep(0.2, 0.45, along)
                    } else {
                        0.0
                    };
                let wide = (own + 0.008).max(biceps * top.width[1] * taper);
                let wide = wide + (own + 0.0065 - wide) * end;
                let sleeve = add(axis, scale(out, wide / own.max(1e-6)));
                lerp(trunk, sleeve, smoothstep(0.02, 0.10, along))
            })
            .collect();
        let mut pattern = evened(piece, pattern, &places);
        for (point, &[along, height]) in pattern.iter_mut().zip(&places) {
            if along < 0.0 && top.tails > 0.0 {
                let (out, own, _) = around(*point);
                let side = smoothstep(0.42, 1.0, (out[0] / own.max(1e-6)).abs());
                point[1] += top.tails * side * smoothstep(1.06, 0.87, height);
            }
        }
        let mut start = self.worn(piece, &rest, &pattern);
        // The hem hangs from the hips; it does not follow the thighs.
        let (hips, shift) = self.hips();
        for (v, start) in start.iter_mut().enumerate() {
            let [along, height] = places[v];
            if along < 0.0 {
                let hanging = sub(pattern[v], [0.0, piece.drop[v], 0.0]);
                let hanging = add(hips.point(hanging), shift);
                *start = lerp(*start, hanging, smoothstep(1.04, 0.96, height));
            }
        }
        if self.raised {
            self.over_the_legs(&mut start, &places);
        }
        let skin = self.skin(piece);
        let normals = self.normals(piece);
        let free: Vec<f64> = (0..start.len())
            .map(|v| {
                let [along, _] = places[v];
                let above = (self.above_collar)(skin[v]);
                // It hangs from the seam of the collar, and from the shoulders.
                let shoulder = above > -0.05 && normals[v][1] > 0.72;
                if (above > -0.009 || shoulder) && along < 0.0 {
                    start[v] = add(skin[v], scale(normals[v], 0.0035));
                    0.0
                } else if top.sewn && along < 0.0 && places[v][1] < 1.045 {
                    start[v] = add(skin[v], scale(normals[v], 0.0065));
                    0.0
                } else if top.cuffs && along > top.sleeve - 0.03 {
                    // Tight cuffs hold on to the wrist, but they can give.
                    0.15
                } else {
                    1.0
                }
            })
            .collect();
        let fitted = places
            .iter()
            .map(|&[along, height]| {
                if along > 0.0 {
                    0.55
                } else {
                    0.92 * smoothstep(1.18, 1.34, height)
                }
            })
            .collect();
        let mut points = self.fall(piece, &pattern, fitted, start, free, support, top.fabric);
        if self.fine {
            let half = |a: Vec3, b: Vec3| lerp(a, b, 0.5);
            let normals = piece.spread(&normals, half);
            let places = self.finer_places(piece);
            // Its middle goes from the waist to that of the hem, where legs in
            // front of the body have brought it.
            let bent = self.raised.then(|| {
                let own = (points.iter().zip(&places))
                    .filter(|(_, [along, height])| *along < 0.0 && *height < 0.90);
                let (sum, count) = own.fold(([0.0; 3], 0.0), |(sum, count), (&point, _)| {
                    (add(sum, point), count + 1.0)
                });
                let (hips, shift) = self.hips();
                let waist = add(hips.point(joints[joint::SPINE[1]]), shift);
                (waist, scale(sum, 1.0 / f64::max(count, 1.0)))
            });
            let middle = |height: f64| match bent {
                Some((waist, hem)) => {
                    let t = (waist[1] - height) / (waist[1] - hem[1]).max(0.02);
                    waist[2] + (hem[2] - waist[2]) * t.clamp(0.0, 1.3)
                }
                None => middle(height),
            };
            // Loose cloth may hang as it likes, but not inside out; around the
            // shoulders it lies on the body, and folds are knots.
            let least: Vec<f64> = (places.iter())
                .map(|&[along, height]| match () {
                    () if (-0.02..0.13).contains(&along) || height > 1.2 => KNOT,
                    () if height < 0.92 => 0.4,
                    () => -0.35,
                })
                .collect();
            let out: Vec<Vec3> = (0..points.len())
                .map(|v| {
                    let ([along, height], point) = (places[v], points[v]);
                    if least[v] == KNOT && along < top.sleeve - 0.03 {
                        normals[v]
                    } else if along < 0.0 && height < 1.15 {
                        normalize([point[0], 0.0, point[2] - middle(point[1])])
                    } else {
                        [0.0; 3]
                    }
                })
                .collect();
            let parts: Vec<u8> = (least.iter())
                .map(|&least| if least == KNOT { !0 } else { part::TRUNK })
                .collect();
            let room = top.fabric.thickness * 0.75;
            // The hem falls in a soft line, also where a fold draws it up.
            let turn = |point: Vec3| {
                let turn = point[0].atan2(point[2] - middle(point[1]));
                (turn / std::f64::consts::TAU).rem_euclid(1.0)
            };
            let low = |v: usize| places[v][0] < 0.0 && places[v][1] < 1.0;
            let hem: Vec<usize> = (open_edges(&piece.fine).iter())
                .map(|&(v, _)| v as usize)
                .filter(|&v| low(v))
                .collect();
            let beside = Beside::new(points.len(), &piece.fine);
            let next: std::collections::BTreeMap<usize, usize> = (open_edges(&piece.fine).iter())
                .map(|&(a, b)| (a as usize, b as usize))
                .filter(|&(v, _)| low(v))
                .collect();
            let first = hem.first().copied();
            let ring: Vec<usize> = std::iter::successors(first, |v| next.get(v).copied())
                .take(next.len())
                .collect();
            let mut at_hem = vec![false; points.len()];
            hem.iter().for_each(|&v| at_hem[v] = true);
            let skirt: Vec<usize> = (0..points.len())
                .filter(|&v| low(v) && places[v][1] < 0.88)
                .collect();
            for _ in 0..2 {
                let body = (support, parts.as_slice());
                unfold(
                    &mut points,
                    (&piece.fine, &beside),
                    &out,
                    &least,
                    body,
                    room,
                );
                untwist(&mut points, &ring, middle);
                let line = |points: &[Vec3], wide: f64| {
                    let own: Vec<(f64, f64)> = hem
                        .iter()
                        .map(|&v| (turn(points[v]), points[v][1]))
                        .collect();
                    let line: Vec<f64> = (0..HEM)
                        .map(|k| {
                            let (mut sum, mut all) = (0.0, 1e-12);
                            for &(turn, height) in &own {
                                let way =
                                    (turn - k as f64 / HEM as f64 + 0.5).rem_euclid(1.0) - 0.5;
                                let share = (-(way / wide).powi(2)).exp();
                                sum += share * height;
                                all += share;
                            }
                            sum / all
                        })
                        .collect();
                    move |turn: f64| {
                        let (k, t) = (
                            (turn * HEM as f64) as usize % HEM,
                            (turn * HEM as f64).fract(),
                        );
                        line[k] + (line[(k + 1) % HEM] - line[k]) * t
                    }
                };
                let (drawn, soft) = (line(&points, 0.006), line(&points, 0.065));
                for v in (0..points.len()).filter(|&v| places[v][0] < 0.0) {
                    let share = smoothstep(1.02, 0.86, places[v][1]);
                    if share > 0.0 {
                        let turn = turn(points[v]);
                        points[v][1] += (soft(turn) - drawn(turn)) * share;
                    }
                }
                for &v in &hem {
                    points[v][1] = soft(turn(points[v]));
                }
                for _ in 0..3 {
                    let own = points.clone();
                    for &v in &skirt {
                        let mut moved = lerp(own[v], beside.mean(&own, v), 0.5);
                        if at_hem[v] {
                            moved[1] = own[v][1];
                        }
                        points[v] = moved;
                    }
                }
                for v in (0..points.len()).filter(|&v| places[v][0] < 0.0 && places[v][1] < 1.04) {
                    points[v] = support.outside(points[v], part::TRUNK, room);
                }
            }
            // Over the folds of the shorts, which may be thin.
            let ways: Vec<Vec3> = (points.iter().zip(&places))
                .map(|(&point, &[along, height])| {
                    if along < 0.0 && height < 1.04 {
                        normalize([point[0], 0.0, point[2] - middle(point[1])])
                    } else {
                        [0.0; 3]
                    }
                })
                .collect();
            let below = support.points_of(part::TRUNK);
            let moved = give_way(&points, &beside, &ways, &below, room * 1.6, 0.004);
            for (v, moved) in moved.into_iter().enumerate() {
                points[v] = add(points[v], scale(ways[v], moved));
            }
            if self.raised && self.varied {
                // Over a raised thigh the hem lies flat, where its height says
                // nothing: it is one soft line in space.
                let all = part::TRUNK | part::LEFT_LEG | part::RIGHT_LEG;
                for _ in 0..10 {
                    let own = points.clone();
                    for (k, &v) in ring.iter().enumerate() {
                        let [before, after] =
                            [ring.len() - 1, 1].map(|step| own[ring[(k + step) % ring.len()]]);
                        points[v] = lerp(own[v], lerp(before, after, 0.5), 0.6);
                    }
                    for &v in skirt.iter().filter(|&&v| !at_hem[v]) {
                        points[v] = lerp(own[v], beside.mean(&own, v), 0.5);
                    }
                    for &v in &skirt {
                        points[v] = support.outside(points[v], all, room);
                    }
                }
            }
        }
        self.press(&mut points, piece, support, top.fabric.thickness);
        if self.printed && self.fine {
            // Under the arms, cloth between both can be left in one of them.
            let trunk = self.support(|[along, height]| along < 0.02 && height > 1.0);
            let arm = self.support(|[along, _]| along > 0.0);
            for (point, &[along, height]) in points.iter_mut().zip(&self.finer_places(piece)) {
                if along > 0.0 {
                    *point = arm.outside(*point, !0, 0.0005);
                } else if (1.1..1.45).contains(&height) {
                    *point = trunk.outside(*point, !0, 0.0005);
                }
            }
        }
        let (mut sides, mut masks, mut depths) =
            (vec![top.sleeve; points.len()], Vec::new(), Vec::new());
        if material.is_printed() && self.printed {
            // The middle of the neckline.
            let front = (rest.iter().enumerate()).filter(|&(v, point)| {
                let above = (self.above_collar)(skin[v]).abs() < 0.010;
                above && places[v][0] < 0.0 && point[0].abs() < 0.04 && normals[v][2] > 0.0
            });
            let (sum, count) = front.fold((0.0, 0.0), |(sum, count), (_, point)| {
                (sum + point[1], count + 1.0)
            });
            let neckline = sum / f64::max(count, 1.0);
            for point in piece.refined(&pattern) {
                let [shoulder, elbow, _] =
                    joint::ARMS[usize::from(point[0] > 0.0)].map(|k| joints[k]);
                let along = normalize(sub(elbow, shoulder));
                let beside = |way: Vec3| normalize(sub(way, scale(along, dot(way, along))));
                let (_, out, own) = arm(point);
                let [cos, sin] = [[0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]
                    .map(|way| dot(out, beside(way)) / own.max(1e-6));
                sides[masks.len()] = point[1] - neckline;
                masks.push([point[0], cos, sin]);
                depths.push(point[2] - middle(point[1]));
            }
        }
        if material.is_printed() && material != Material::Jersey && self.printed {
            // Heights over the hem as well.
            let places = self.finer_places(piece);
            let turns = masks.iter().zip(&depths);
            let turns: Vec<f64> = turns.map(|(at, depth)| at[0].atan2(*depth)).collect();
            let mut hem: Vec<(f64, f64)> = (open_edges(&piece.fine).iter())
                .map(|&(v, _)| v as usize)
                .filter(|&v| places[v][0] < 0.0 && places[v][1] < 1.1)
                .map(|v| (turns[v], sides[v]))
                .collect();
            hem.sort_by(|a, b| a.0.total_cmp(&b.0));
            if !hem.is_empty() {
                // Where the hem would be, if it was not cut off.
                let missing = match self.bust {
                    true => (BUST[0] - 0.84) * self.anatomy.size,
                    false => 0.0,
                };
                hem.iter_mut().for_each(|at| at.1 -= missing);
                let (first, last) = (hem[0], hem[hem.len() - 1]);
                hem.insert(0, (last.0 - std::f64::consts::TAU, last.1));
                hem.push((first.0 + std::f64::consts::TAU, first.1));
                for v in (0..masks.len()).filter(|&v| places[v][0] < 0.0) {
                    let after = hem.partition_point(|&(at, _)| at < turns[v]);
                    let (a, b) = (hem[after.max(1) - 1], hem[after.min(hem.len() - 1)]);
                    let t = ((turns[v] - a.0) / (b.0 - a.0).max(1e-9)).clamp(0.0, 1.0);
                    masks[v][1] = sides[v] - (a.1 + (b.1 - a.1) * t);
                }
            }
        }
        Layer {
            sides,
            points,
            triangles: piece.fine.clone(),
            places: self.finer_places(piece),
            masks,
            depths,
            pieces: Vec::new(),
            rests: piece.refined(&pattern),
            color,
            material,
            rolled: false,
            flat: None,
        }
    }

    /// Boots and sneakers, made on the standing foot and then turned with it.
    fn shoes(&self, wardrobe: &Wardrobe, last: Last, color: [f64; 3], material: Material) -> Layer {
        let size = self.anatomy.size;
        let last = Last {
            opening: last.opening * size,
            ..last
        };
        let points = &self.anatomy.points;
        let ground = points.iter().map(|p| p[1]).fold(f64::INFINITY, f64::min);
        let mut layer = Layer {
            color,
            ..Layer::empty(material)
        };
        // How high (m) the foot is looked at.
        let opening = last.opening / size;
        let (tall, feet) = if opening > 0.10 {
            (opening + 0.03, &wardrobe.ankles)
        } else {
            (0.11, &wardrobe.feet)
        };
        for (side, feet) in feet.iter().enumerate() {
            let numbers: Vec<usize> = feet.iter().map(|&v| self.number(v as usize)).collect();
            let foot: Vec<Vec3> = numbers.iter().map(|&k| points[k]).collect();
            let [_, _, ankle] = joint::LEGS[side].map(|k| self.anatomy.joints[k]);
            let toes = self.anatomy.joints[joint::TOES[side]];
            let ahead = sub(toes, ankle);
            let ahead = scale([ahead[0], 0.0, ahead[2]], 1.0 / ahead[0].hypot(ahead[2]));
            let shoe = Shoe::over(&foot, ankle, ahead, ground, last);
            // The joined neck moves the whole body.
            let posed = self.pose[numbers[0]].point(foot[0]);
            let shift = sub(self.points[feet[0] as usize], posed);
            let first = layer.points.len() as u32;
            // How the foot turns, at places along it and over the ground.
            const ALONG: usize = 28;
            const UP: usize = 5;
            let [low, high] = [-1.0, 1.0].map(|sign: f64| {
                let ways = foot.iter().map(|&p| dot(sub(p, ankle), ahead) * sign);
                ways.fold(f64::MIN, f64::max) * sign
            });
            let turns: Vec<Transform> = (0..ALONG * UP)
                .map(|k| {
                    let way = low + (high - low) * (k / UP) as f64 / (ALONG - 1) as f64;
                    let mut place = add(ankle, scale(ahead, way));
                    place[1] = ground + tall * size * (k % UP) as f64 / (UP - 1) as f64;
                    let around = nearest(&foot, place, 40).into_iter();
                    Transform::blend(around.map(|(k, share)| (self.pose[numbers[k]], share)))
                })
                .collect();
            for &point in &shoe.points {
                let way = (dot(sub(point, ankle), ahead) - low) / (high - low);
                let way = way.clamp(0.0, 0.9999) * (ALONG - 1) as f64;
                let up = ((point[1] - ground) / (tall * size)).clamp(0.0, 0.9999) * (UP - 1) as f64;
                let (a, b) = (way as usize, up as usize);
                let (s, t) = (way.fract(), up.fract());
                let corners = [
                    (a * UP + b, (1.0 - s) * (1.0 - t)),
                    (a * UP + b + 1, (1.0 - s) * t),
                    (a * UP + UP + b, s * (1.0 - t)),
                    (a * UP + UP + b + 1, s * t),
                ];
                let turn =
                    Transform::blend(corners.into_iter().map(|(k, share)| (turns[k], share)));
                layer.points.push(add(turn.point(point), shift));
            }
            let triangles = shoe.triangles.iter();
            layer
                .triangles
                .extend(triangles.map(|t| t.map(|v| v + first)));
            layer.places.extend(shoe.places);
            layer.rests.extend(shoe.points);
            layer.sides.extend(shoe.sides);
            layer.pieces.extend(shoe.pieces);
        }
        layer
    }

    /// Everything the player has on and the skin that shows.
    pub fn dress(
        &self,
        wardrobe: &Wardrobe,
        profile: &Profile,
        clothes: Clothes,
    ) -> (Mesh, Vec<Worn>) {
        let mut random = Randomizer::new(hash_seed(&format!("{}:clothes", profile.seed())));
        let strip = Strip::of(profile);
        let mut layers = Vec::new();
        let masks = self.skin_masks();
        let folds = Folds::of(profile);
        let mut made = Vec::new();
        match clothes {
            Clothes::Kit => {
                let boots = pick(
                    &mut random,
                    &[0x16181c, 0x16181c, 0xe8eaec, 0xd8f04a, 0x2f6fe0, 0xf0562f],
                );
                let long = strip.sleeves == 1;
                let arms = if long || strip.sleeves == 2 {
                    &wardrobe.hands
                } else {
                    &wardrobe.forearms
                };
                layers.push(self.bare(arms, &masks));
                if !strip.trousers && !self.bust {
                    layers.push(self.bare(&wardrobe.knees, &masks));
                }
                if strip.sleeves == 2 {
                    // Under the jersey, in the color of its sleeves.
                    let color = if strip.design == 10 {
                        strip.detail
                    } else {
                        strip.shirt
                    };
                    let color = linear(color);
                    layers.push(self.tight(&wardrobe.arms, 0.0022, color, Material::Tights));
                }
                if strip.goalkeeper && !self.bust {
                    let color = linear(strip.shirt);
                    let mut gloves = self.tight(&wardrobe.gloves, 0.0036, color, Material::Glove);
                    gloves.masks = self.glove_masks(&wardrobe.gloves, &masks);
                    layers.push(gloves);
                }
                if self.bust {
                    // Nothing below the jersey.
                } else if strip.trousers {
                    let color = linear(strip.socks);
                    layers.push(self.tight(
                        self.low_socks(wardrobe, true),
                        0.003,
                        color,
                        Material::Sock,
                    ));
                } else {
                    let socks = self.socks(&wardrobe.socks, linear(strip.socks));
                    let ends = socks.places.iter().map(|place| place[1] - 0.419);
                    let tops = self.band(&socks, ends.collect(), 0.011, 0.0021);
                    layers.push(socks);
                    layers.push(tops);
                }
                let support = if self.bust {
                    self.support(|_| true)
                } else if strip.trousers {
                    let boots = self.shoes(wardrobe, Last::BOOT, boots, Material::Boot);
                    let bottom = &wardrobe.joggers;
                    let color = linear(strip.shorts);
                    let support =
                        self.trousers(bottom, &boots, (color, Material::Joggers), &mut layers);
                    layers.push(boots);
                    support
                } else {
                    layers.push(self.shoes(wardrobe, Last::BOOT, boots, Material::Boot));
                    let support = self.support(|_| true);
                    let shorts = self.bottom(
                        &wardrobe.shorts,
                        &support,
                        linear(strip.shorts),
                        Material::Shorts,
                    );
                    let support = self.over(wardrobe.shorts.hem, &shorts);
                    layers.push(shorts);
                    support
                };
                let color = linear(strip.shirt);
                let cut = if long {
                    &wardrobe.long_jersey
                } else {
                    &wardrobe.jersey
                };
                let jersey = self.top(cut, &support, (color, Material::Jersey), &folds);
                let end = cut.sleeve - 0.0065;
                let ends = jersey.places.iter().map(|place| place[0] - end);
                layers.push(self.band(&jersey, ends.collect(), 0.0090, 0.0018));
                layers.push(self.collar(&jersey, 0.0095, 0.0019));
                layers.push(jersey);
            }
            Clothes::Street if let Some(casual) = Casual::of(profile) => {
                made = self.casual(wardrobe, &casual, (&masks, &folds), &mut layers);
            }
            Clothes::Street => {
                let warm = random.chance(0.5);
                let long = warm || random.chance(0.65);
                let shirt = pick(
                    &mut random,
                    &[
                        0xe9e7e1, 0x23262b, 0x5a6470, 0x7a2f2b, 0x33475f, 0x4d5b41, 0xb9a58a,
                        0x9aa3ab,
                    ],
                );
                let (cloth, legs) = if long && random.chance(0.6) {
                    (
                        Material::Denim,
                        pick(&mut random, &[0x2f4159, 0x4a617d, 0x20252d]),
                    )
                } else {
                    (
                        Material::Twill,
                        pick(&mut random, &[0x8c7a5e, 0x33363b, 0x4b5040, 0x2a3040]),
                    )
                };
                let shoes = pick(
                    &mut random,
                    &[0xe6e5e1, 0xe6e5e1, 0x24262a, 0x6b6f75, 0x7b4a35],
                );
                let mut makes = Randomizer::new(hash_seed(&format!("{}:shoes", profile.seed())));
                let (last, material) = if makes.chance(0.5) {
                    (Last::RUNNER, Material::Runner)
                } else {
                    (Last::COURT, Material::Sneaker)
                };
                let support = if self.bust {
                    self.support(|_| true)
                } else {
                    let shoes = self.shoes(wardrobe, last, shoes, material);
                    // Trousers fall over the shoes, not into them.
                    let mut support = self.support(|[along, height]| along > 0.0 || height > 0.12);
                    self.over_shoes(&mut support, &shoes);
                    let sock = linear(Rgb(0xdedcd6));
                    let socks = self.low_socks(wardrobe, long);
                    layers.push(self.tight(socks, 0.003, sock, Material::Sock));
                    let bottom = if long {
                        &wardrobe.trousers
                    } else {
                        &wardrobe.long_shorts
                    };
                    if !long {
                        layers.push(self.bare(&wardrobe.shins, &masks));
                    }
                    let mut trousers = self.bottom(bottom, &support, legs, cloth);
                    self.clear_shoes(&mut trousers, &bottom.piece, &shoes);
                    layers.push(shoes);
                    let support = self.over(bottom.hem, &trousers);
                    layers.push(trousers);
                    support
                };
                let (top, arms) = if warm {
                    (&wardrobe.sweater, &wardrobe.hands)
                } else {
                    (&wardrobe.shirt, &wardrobe.forearms)
                };
                layers.push(self.bare(arms, &masks));
                let shirt = self.top(top, &support, (shirt, Material::Cotton), &folds);
                let half = if warm { 0.0105 } else { 0.0090 };
                layers.push(self.collar(&shirt, half, if warm { 0.0026 } else { 0.0019 }));
                layers.push(shirt);
            }
        }
        let mut mesh = self.join(layers);
        let worn = made.iter().enumerate();
        let worn = worn
            .map(|(k, garment)| garment.put_on(&mut mesh, k))
            .collect();
        (mesh, worn)
    }

    /// Long trousers over shoes; returns what a shirt goes over.
    fn trousers(
        &self,
        bottom: &Bottom,
        shoes: &Layer,
        (color, material): ([f64; 3], Material),
        layers: &mut Vec<Layer>,
    ) -> Support {
        let mut support = self.support(|[along, height]| along > 0.0 || height > 0.12);
        self.over_shoes(&mut support, shoes);
        let mut trousers = self.bottom(bottom, &support, color, material);
        self.clear_shoes(&mut trousers, &bottom.piece, shoes);
        if bottom.cuffs {
            let ends = trousers.places.iter();
            let ends = ends.map(|place| place[1] - bottom.hem - 0.012).collect();
            layers.push(self.band(&trousers, ends, 0.0135, 0.0022));
        }
        let support = self.over(bottom.hem, &trousers);
        layers.push(trousers);
        support
    }

    /// Street clothes of players that have the options for them.
    fn casual(
        &self,
        wardrobe: &Wardrobe,
        casual: &Casual,
        (masks, folds): (&[[f64; 3]], &Folds),
        layers: &mut Vec<Layer>,
    ) -> Vec<Fitted<'_>> {
        if self.bust && self.garments.is_empty() {
            self.casual_top(
                wardrobe,
                casual,
                (masks, folds),
                &self.support(|_| true),
                layers,
            );
            return Vec::new();
        }
        let made = |kind| self.garments.iter().find(|garment| garment.kind == kind);
        let mut fitted: Vec<Fitted> = Vec::new();
        let (last, material) = match casual.shoes {
            CasualShoes::Court => (Last::COURT, Material::Sneaker),
            CasualShoes::Runner => (Last::RUNNER, Material::Runner),
            CasualShoes::AnkleBoot => (Last::ANKLE, Material::AnkleBoot),
            CasualShoes::HighTop => (Last::HIGH, Material::HighTop),
        };
        let shoes = self.shoes(wardrobe, last, linear(casual.shoe_color), material);
        // Under a dress of its own nothing else than shorts.
        let gown = made(GarmentKind::Dress);
        let own_shoes = made(GarmentKind::Shoes);
        if own_shoes.is_some_and(|garment| garment.fit.heel > 0.02) {
            layers.push(self.bare(&wardrobe.soles, masks));
        } else {
            let sock = linear(Rgb(0xdedcd6));
            let trousers = gown.is_none()
                && !matches!(casual.bottom, CasualBottom::Shorts | CasualBottom::Skirt);
            let socks = self.low_socks(wardrobe, trousers);
            layers.push(self.tight(socks, 0.003, sock, Material::Sock));
        }

        let (color, below) = (linear(casual.color), linear(casual.bottom_color));
        let (bottom, material) = match casual.bottom {
            CasualBottom::Jeans => (Some(&wardrobe.trousers), Material::Denim),
            CasualBottom::SlimJeans => (Some(&wardrobe.slim_trousers), Material::Denim),
            CasualBottom::Chinos => (Some(&wardrobe.trousers), Material::Twill),
            CasualBottom::Shorts => (Some(&wardrobe.long_shorts), Material::Twill),
            CasualBottom::Joggers => (Some(&wardrobe.joggers), Material::Joggers),
            CasualBottom::Skirt => (None, Material::Skirt),
        };
        let bottom = bottom.filter(|_| gown.is_none());
        if bottom.is_none_or(|bottom| bottom.hem > 0.3) {
            layers.push(self.bare(&wardrobe.shins, masks));
        }
        let dress = casual.top == CasualTop::Dress;
        let support = match bottom {
            _ if let Some(garment) = made(GarmentKind::Bottom) => {
                let mut trousers = self.fit(garment);
                trousers.tighten(&self.support(|[along, _]| along < 0.0));
                let support = self.over(garment.fit.hem, &trousers.layer());
                fitted.push(trousers);
                support
            }
            Some(bottom) => self.trousers(bottom, &shoes, (below, material), layers),
            None => {
                // Never without shorts under it.
                let dark = linear(Rgb(0x17181b));
                layers.push(self.tight(&wardrobe.shorts.piece, 0.003, dark, Material::Tights));
                if let Some(garment) = gown {
                    layers.push(self.bare(&wardrobe.trunk, masks));
                    fitted.push(self.fit(garment));
                    return self.over_all(fitted, shoes, layers);
                }
                let (cut, color, material) = if dress {
                    (Skirt::DRESS, color, Material::Dress)
                } else {
                    (Skirt::KNEE, below, Material::Skirt)
                };
                let skirt = self.skirt(cut, color, material);
                let support = if dress {
                    let waist = (skirt.places.iter())
                        .map(|place| place[1] - cut.waist + 0.012)
                        .collect();
                    let mut belt = self.band(&skirt, waist, 0.0125, 0.0016);
                    belt.pieces.fill(crate::street::PLAIN);
                    layers.push(belt);
                    self.support(|_| true)
                } else {
                    self.over(cut.hem, &skirt)
                };
                layers.push(skirt);
                support
            }
        };
        if let Some(garment) = made(GarmentKind::Top) {
            layers.push(self.bare(&wardrobe.trunk, masks));
            let mut shirt = self.fit(garment);
            shirt.tuck(&self.support(|[along, _]| along < 0.0));
            fitted.push(shirt);
            return self.over_all(fitted, shoes, layers);
        }
        self.casual_top(wardrobe, casual, (masks, folds), &support, layers);
        self.over_all(fitted, shoes, layers)
    }

    /// What they wear above, over the clothes that support it.
    fn casual_top(
        &self,
        wardrobe: &Wardrobe,
        casual: &Casual,
        (masks, folds): (&[[f64; 3]], &Folds),
        support: &Support,
        layers: &mut Vec<Layer>,
    ) {
        let color = linear(casual.color);
        let (top, material) = match casual.top {
            CasualTop::TShirt => (&wardrobe.shirt, Material::TShirt),
            CasualTop::Sweatshirt => (&wardrobe.sweater, Material::Sweatshirt),
            CasualTop::Hoodie => (&wardrobe.sweater, Material::Hoodie),
            CasualTop::Shirt => (&wardrobe.button_shirt, Material::Shirt),
            CasualTop::Polo => (&wardrobe.shirt, Material::Polo),
            CasualTop::TrackJacket => (&wardrobe.sweater, Material::TrackJacket),
            CasualTop::Dress => (&wardrobe.dress, Material::TShirt),
        };
        let arms = if top.sleeve > 0.3 {
            &wardrobe.hands
        } else {
            &wardrobe.forearms
        };
        layers.push(self.bare(arms, masks));
        let mut shirt = self.top(top, support, (color, material), folds);
        let open = f64::from(casual.open) / 1000.0;
        if open > 0.0 {
            // The neck goes on to just below the collar.
            let throat = self.bare(&wardrobe.throat, masks);
            let below = throat.points.iter();
            let below: Vec<f64> = below
                .map(|&point| -0.001 - (self.above_collar)(point))
                .collect();
            layers.push(throat.cut(&below));
        }
        layers.push(match casual.top {
            CasualTop::TShirt | CasualTop::Dress => self.collar(&shirt, 0.0090, 0.0019),
            CasualTop::Sweatshirt => self.collar(&shirt, 0.0105, 0.0026),
            CasualTop::Hoodie => self.hood(&shirt),
            CasualTop::Shirt | CasualTop::Polo => {
                self.sewn_collar(&shirt, Collar::Folded(folds.collar), open)
            }
            CasualTop::TrackJacket => self.sewn_collar(&shirt, Collar::Standing, open),
        });
        if open > 0.0 {
            shirt = self.unbuttoned(&shirt, open);
        }
        if let Some(color) = casual.apron {
            let trousers = layers
                .iter()
                .filter(|layer| layer.material == Material::Twill);
            let clothes: Vec<&Layer> = trousers.chain([&shirt]).collect();
            let mut apron = self.apron(linear(color), &clothes);
            let trousers = layers.iter_mut();
            let trousers = trousers.filter(|layer| layer.material == Material::Twill);
            let mut clothes: Vec<&mut Layer> = [&mut shirt].into_iter().chain(trousers).collect();
            Self::tie(&mut apron, &mut clothes);
            layers.push(apron);
        }
        layers.push(shirt);
    }

    /// Jackets, belts and bags; and what they hide goes.
    fn over_all<'a>(
        &'a self,
        mut fitted: Vec<Fitted<'a>>,
        shoes: Layer,
        layers: &mut Vec<Layer>,
    ) -> Vec<Fitted<'a>> {
        let mut shoes = Some(shoes);
        for garment in self.garments {
            match garment.kind {
                GarmentKind::Shoes => {
                    shoes = None;
                    fitted.push(self.shoe(garment));
                }
                GarmentKind::Head => {
                    fitted.extend(self.cap.map(|cap| self.capped(garment, cap)));
                }
                GarmentKind::Waist | GarmentKind::Back | GarmentKind::Belt => {
                    let cloth: Vec<Layer> = fitted.iter().map(Fitted::layer).collect();
                    let own = layers
                        .iter()
                        .filter(|layer| layer.material != Material::Skin);
                    let under: Vec<&Layer> = own.chain(&cloth).collect();
                    fitted.push(match garment.kind {
                        GarmentKind::Belt => self.belted(garment, &under),
                        _ => self.hang_on(garment, &under),
                    });
                }
                GarmentKind::Jacket => fitted.push(self.fit(garment)),
                GarmentKind::Hand => fitted.push(self.carry(garment)),
                _ => {}
            }
        }
        layers.extend(shoes);
        let skin = self.support(|_| true);
        for garment in &fitted {
            let shell = garment.shell();
            for layer in layers.iter_mut().filter(|layer| !layer.material.is_shoe()) {
                layer.finish(self.varied);
                let bare = layer.material == Material::Skin;
                if !garment.hides(bare) {
                    continue;
                }
                // Shirts over trousers, and both over the skin.
                let trousers = layer.places.iter().any(|place| place[1] < 0.7);
                if garment.garment.kind == GarmentKind::Jacket && !bare {
                    slim(layer, &skin, garment.sleeve(), trousers);
                }
                let feet = garment.garment.kind == GarmentKind::Shoes;
                if feet && trousers && !bare && layer.material != Material::Sock {
                    continue;
                }
                let under = match (bare, trousers) {
                    _ if feet => [0.003, -1.0],
                    (true, _) => [0.0, 0.0],
                    (_, true) => [0.007, 0.0015],
                    _ => [0.0035, 0.0035],
                };
                cover(
                    &mut layer.points,
                    &mut layer.triangles,
                    &shell,
                    &skin,
                    under,
                );
                layer.flat = None;
            }
        }
        fitted
    }

    /// Hems go around the laces and the tongue, which are too fine for the
    /// simulation.
    fn clear_shoes(&self, trousers: &mut Layer, piece: &Piece, shoes: &Layer) {
        /// Highest place (m) that a shoe can touch.
        const HIGH: f64 = 0.30;
        let rest = piece.refined(&self.rest(piece));
        let half = shoes.points.len() / 2;
        let beside = Beside::new(trousers.points.len(), &piece.fine);
        for side in 0..2 {
            let own: Vec<usize> = (0..rest.len())
                .filter(|&v| (rest[v][0] > 0.0) == (side == 1) && trousers.places[v][1] < HIGH)
                .collect();
            if own.is_empty() {
                continue;
            }
            // The way of the leg, from the hem up.
            let lowest = own.iter().map(|&v| trousers.places[v][1]);
            let lowest = lowest.fold(f64::INFINITY, f64::min);
            let middle = |low: f64, high: f64| {
                let ring = own
                    .iter()
                    .filter(|&&v| (low..high).contains(&(trousers.places[v][1] - lowest)));
                let (sum, count) = ring.fold(([0.0; 3], 0.0), |(sum, count), &v| {
                    (add(sum, trousers.points[v]), count + 1.0)
                });
                scale(sum, 1.0 / f64::max(count, 1.0))
            };
            let (hem, above) = (middle(0.0, 0.03), middle(0.10, 0.16));
            let axis = match self.follows() {
                // Not towards the tip of a foot that the shin leans over.
                true => self.upwards(side, [0.03, 0.08]),
                false => normalize(sub(above, hem)),
            };
            let mut ways = vec![[0.0; 3]; rest.len()];
            for &v in &own {
                let out = sub(trousers.points[v], hem);
                ways[v] = normalize(sub(out, scale(axis, dot(out, axis))));
            }
            let things: Vec<Vec3> = (side * half..(side + 1) * half)
                .filter(|&v| shoes.pieces[v] != part_of_shoe::SOLE)
                .map(|v| shoes.points[v])
                .collect();
            let moved = give_way(&trousers.points, &beside, &ways, &things, 0.004, 0.0016);
            for (v, moved) in moved.into_iter().enumerate() {
                trousers.points[v] = add(trousers.points[v], scale(ways[v], moved));
            }
        }
    }

    /// Whether trousers go by how feet and shins lean, which those of the first
    /// codes do not in the poses that they had.
    fn follows(&self) -> bool {
        self.printed || self.raised
    }

    /// Where up is for the part of a leg between two heights (m).
    fn upwards(&self, side: usize, [low, high]: [f32; 2]) -> Vec3 {
        let head = self.data.share.len();
        let own = (self.data.places.iter().enumerate().skip(head))
            .filter(|&(v, [along, height])| {
                *along < 0.0 && (low..high).contains(height) && self.left(v) == (side == 1)
            })
            .filter_map(|(v, _)| self.pose.get(self.number(v)))
            .map(|turn| turn.direction([0.0, 1.0, 0.0]));
        normalize(own.fold([0.0, 1e-9, 0.0], add))
    }

    /// Uppers and soles, and above them smooth cones around ankle, tongue and
    /// bow: cloth would catch on the edge of the opening.
    fn over_shoes(&self, support: &mut Support, shoes: &Layer) {
        let around = smooth_normals(&shoes.points, &shoes.triangles);
        let half = shoes.points.len() / 2;
        for (side, (first, leg)) in [(0, part::RIGHT_LEG), (half, part::LEFT_LEG)]
            .into_iter()
            .enumerate()
        {
            let along = match self.follows() {
                true => self.upwards(side, [0.18, 0.30]),
                false => [0.0, 1.0, 0.0],
            };
            let opening = &shoes.points[first..][..Shoe::OPENING];
            let middle = scale(
                opening.iter().fold([0.0; 3], |sum, &p| add(sum, p)),
                1.0 / Shoe::OPENING as f64,
            );
            for (v, normal) in around.iter().enumerate().skip(first).take(half) {
                let (point, normal) = (shoes.points[v], normal.map(f64::from));
                let upper = (Shoe::OPENING * 2..Shoe::UPPER).contains(&(v - first));
                // The edges beside the laces are folded: cloth would catch on
                // the side of them that looks at the leg, or down.
                let out = sub(point, middle);
                let out = sub(out, scale(along, dot(out, along)));
                let inside = dot(normal, out) < 0.0 || dot(normal, along) < -0.35;
                if upper && !(self.varied && inside) || shoes.pieces[v] == part_of_shoe::SOLE {
                    support.add(point, normal, leg);
                }
            }
            for &point in opening {
                let mut out = sub(point, middle);
                if self.varied {
                    // Straight aside, also where the opening goes down to the laces.
                    out = sub(out, scale(along, dot(out, along)));
                }
                let radius = length(out);
                let out = scale(out, 1.0 / radius.max(1e-9));
                for step in -2..8 {
                    let up = f64::from(step) * 0.008;
                    // Narrower towards the leg, wider where the laces are.
                    let wide = 0.007 - 0.25 * up.max(0.0);
                    let place = add(point, add(scale(out, wide), scale(along, up)));
                    let normal = add(out, scale(along, 0.2));
                    support.add(place, scale(normal, 1.0 / length(normal)), leg);
                }
            }
        }
    }

    /// The body with shorts or trousers on, to put a shirt over.
    fn over(&self, hem: f64, cloth: &Layer) -> Support {
        let mut support =
            self.support(|[along, height]| along > 0.0 || height > WAISTBAND || height < hem);
        let around = smooth_normals(&cloth.points, &cloth.triangles);
        let skin = support.clone();
        for (&point, normal) in cloth.points.iter().zip(around) {
            let normal = normal.map(f64::from);
            // Linings look the other way.
            let made = cloth.material == Material::Made;
            if made && (skin.below(point, !0)).is_some_and(|(_, out)| dot(out, normal) < 0.2) {
                continue;
            }
            support.add(point, normal, part::TRUNK);
        }
        support
    }

    fn join(&self, layers: Vec<Layer>) -> Mesh {
        let mut mesh = Mesh::default();
        for mut layer in layers {
            layer.finish(self.varied);
            let first = mesh.positions.len() as u32;
            let mut normals = smooth_normals(&layer.points, &layer.triangles);
            if let Some([points, triangles]) = layer.flat {
                let own = smooth_normals(&layer.points[..points], &layer.triangles[..triangles]);
                normals[..points].copy_from_slice(&own);
            }
            let trim = match layer.material {
                _ if !layer.pieces.is_empty() => layer.pieces.clone(),
                material if material.is_printed() || material == Material::Cotton => {
                    let sources = layer.points.iter().zip(&layer.places);
                    let height = sources.map(|(&point, &[along, _])| {
                        // Raised arms are not part of the collar.
                        if along < 0.0 {
                            (self.above_collar)(point)
                        } else {
                            -1.0
                        }
                    });
                    below_collar(&layer.points, &layer.triangles, height.collect())
                }
                _ => vec![TRIM; layer.points.len()],
            };
            let vertices = layer.points.iter().zip(normals).zip(&layer.places);
            for (v, (((&point, normal), place), trim)) in vertices.zip(trim).enumerate() {
                let side = layer.sides.get(v).map_or(0.0, |&side| side as f32);
                let depth = layer.depths.get(v).map_or(0.0, |&depth| depth as f32);
                mesh.positions.push(point.map(|value| value as f32));
                mesh.normals.push(normal);
                mesh.uvs.push(place.map(|value| value as f32));
                mesh.surface
                    .push([f32::from(layer.material as u8), side, trim as f32, depth]);
                let color = layer.masks.get(v).copied().unwrap_or(layer.color);
                mesh.colors.push(color.map(|value| value as f32));
                if self.varied {
                    let rest = layer.rests.get(v).copied().unwrap_or(point);
                    mesh.rests.push(rest.map(|value| value as f32));
                }
            }
            let triangles = layer.triangles.as_flattened();
            mesh.indices.extend(triangles.iter().map(|&v| first + v));
        }
        mesh
    }
}

impl Wearer<'_> {
    /// A shirt that is open in front, as far down (m) as given.
    fn unbuttoned(&self, shirt: &Layer, open: f64) -> Layer {
        let values = (0..shirt.points.len()).map(|v| {
            let [along, _] = shirt.places[v];
            let front = shirt.depths.get(v).is_some_and(|&depth| depth > 0.0);
            let down = -(self.above_collar)(shirt.points[v]);
            if along > 0.0 || !front || down > open + 0.02 {
                return 1.0;
            }
            // The edges hang a little inwards, as cloth does.
            let share = (1.0 - down.max(0.0) / open).max(-0.2);
            let wide = Collar::GAP * share.signum() * share.abs().powf(0.8);
            shirt.masks[v][0].abs() - wide
        });
        shirt.cut(&values.collect::<Vec<_>>())
    }
}

impl Layer {
    /// What has positive values, with straight edges along the zero line.
    fn cut(&self, values: &[f64]) -> Self {
        let mut result = Self {
            points: self.points.clone(),
            triangles: Vec::with_capacity(self.triangles.len()),
            places: self.places.clone(),
            sides: self.sides.clone(),
            masks: self.masks.clone(),
            depths: self.depths.clone(),
            pieces: self.pieces.clone(),
            rests: self.rests.clone(),
            flat: None,
            ..*self
        };
        let mut between: std::collections::HashMap<(u32, u32), u32> =
            std::collections::HashMap::new();
        for triangle in &self.triangles {
            let own = triangle.map(|v| values[v as usize]);
            if own.iter().all(|&value| value > 0.0) {
                result.triangles.push(*triangle);
                continue;
            }
            let mut corners: Vec<u32> = Vec::with_capacity(4);
            for k in 0..3 {
                let (a, b) = (triangle[k], triangle[(k + 1) % 3]);
                let (from, to) = (own[k], own[(k + 1) % 3]);
                if from > 0.0 {
                    corners.push(a);
                }
                if (from > 0.0) != (to > 0.0) {
                    let vertex = *between.entry((a.min(b), a.max(b))).or_insert_with(|| {
                        let (a, b, t) = (a as usize, b as usize, from / (from - to));
                        let half =
                            |list: &[f64]| Some(list.get(a)? + (list.get(b)? - list.get(a)?) * t);
                        result.points.push(lerp(self.points[a], self.points[b], t));
                        let [p, q] = [self.places[a], self.places[b]];
                        result.places.push([0, 1].map(|k| p[k] + (q[k] - p[k]) * t));
                        result.sides.extend(half(&self.sides));
                        result.depths.extend(half(&self.depths));
                        result.pieces.extend(half(&self.pieces));
                        let masks = self.masks.get(a).zip(self.masks.get(b));
                        result.masks.extend(masks.map(|(&a, &b)| lerp(a, b, t)));
                        let rests = self.rests.get(a).zip(self.rests.get(b));
                        result.rests.extend(rests.map(|(&a, &b)| lerp(a, b, t)));
                        result.points.len() as u32 - 1
                    });
                    corners.push(vertex);
                }
            }
            for k in 1..corners.len().max(1) - 1 {
                result
                    .triangles
                    .push([corners[0], corners[k], corners[k + 1]]);
            }
        }
        result
    }

    pub(crate) fn empty(material: Material) -> Self {
        Self {
            points: Vec::new(),
            triangles: Vec::new(),
            places: Vec::new(),
            sides: Vec::new(),
            masks: Vec::new(),
            depths: Vec::new(),
            pieces: Vec::new(),
            rests: Vec::new(),
            color: [0.0; 3],
            material,
            rolled: false,
            flat: None,
        }
    }

    /// Do the hems of cloth, once.
    fn finish(&mut self, varied: bool) {
        let band = self.pieces.first().is_some_and(|&piece| piece <= BAND);
        let cloth = self.material != Material::Skin && !self.material.is_shoe() && !band;
        if cloth && !self.rolled {
            self.roll_hems(varied);
        }
        self.rolled = true;
    }

    /// The closed lines on a cloth where the values are 0, in even steps and
    /// without the corners of the triangles.
    pub(crate) fn rims(&self, values: Vec<f64>) -> Vec<Vec<Rim>> {
        const STEP: f64 = 0.004;
        let normals = smooth_normals(&self.points, &self.triangles);
        let mix = |a: &Rim, b: &Rim, t: f64| Rim {
            point: lerp(a.point, b.point, t),
            out: lerp(a.out, b.out, t),
            place: [0, 1].map(|k| a.place[k] + (b.place[k] - a.place[k]) * t),
            pattern: [0, 1].map(|k| a.pattern[k] + (b.pattern[k] - a.pattern[k]) * t),
            long: a.long,
        };
        let mut result = Vec::new();
        for line in loops(&self.triangles, &values) {
            let line: Vec<Rim> = line
                .into_iter()
                .map(|(a, b, t)| {
                    let [a, b] = [a, b].map(|v| Rim {
                        point: self.points[v],
                        out: normals[v].map(f64::from),
                        place: self.places[v],
                        pattern: match (self.masks.get(v), self.depths.get(v)) {
                            (Some(mask), Some(&depth)) => [mask[0], depth],
                            _ => [0.0; 2],
                        },
                        long: 0.0,
                    });
                    mix(&a, &b, t)
                })
                .collect();
            let next = line.iter().cycle().skip(1);
            let steps = line.iter().zip(next);
            let long: f64 = steps.map(|(a, b)| length(sub(b.point, a.point))).sum();
            if long < 0.12 {
                continue;
            }
            let count = (long / STEP).round() as usize;
            let mut even: Vec<Rim> = Vec::with_capacity(count);
            let (mut k, mut before) = (0, 0.0);
            for n in 0..count {
                let way = long * n as f64 / count as f64;
                loop {
                    let (a, b) = (&line[k % line.len()], &line[(k + 1) % line.len()]);
                    let step = length(sub(b.point, a.point));
                    if way <= before + step || k >= line.len() {
                        let t = ((way - before) / step.max(1e-9)).clamp(0.0, 1.0);
                        even.push(Rim {
                            long,
                            ..mix(a, b, t)
                        });
                        break;
                    }
                    before += step;
                    k += 1;
                }
            }
            for _ in 0..6 {
                let own = even.clone();
                for k in 0..count {
                    let (a, b) = (own[(k + count - 1) % count], own[(k + 1) % count]);
                    even[k].point = lerp(own[k].point, lerp(a.point, b.point, 0.5), 0.5);
                    even[k].out = lerp(own[k].out, lerp(a.out, b.out, 0.5), 0.5);
                }
            }
            result.push(even);
        }
        result
    }

    /// Give the edges of the cloth a thickness, and something to see inside.
    fn roll_hems(&mut self, varied: bool) {
        let edges = open_edges(&self.triangles);
        let normals = smooth_normals(&self.points, &self.triangles);
        let mut inwards: std::collections::BTreeMap<u32, Vec3> = std::collections::BTreeMap::new();
        for &(a, b) in &edges {
            let along = sub(self.points[b as usize], self.points[a as usize]);
            for v in [a, b] {
                let [x, y, z] = normals[v as usize].map(f64::from);
                let side = [
                    y * along[2] - z * along[1],
                    z * along[0] - x * along[2],
                    x * along[1] - y * along[0],
                ];
                let sum = inwards.entry(v).or_insert([0.0; 3]);
                *sum = add(*sum, side);
            }
        }
        let mut normals: std::collections::BTreeMap<u32, Vec3> = (inwards.keys())
            .map(|&v| (v, normals[v as usize].map(f64::from)))
            .collect();
        let top = self.places.iter().any(|&[along, _]| along > 0.0);
        if varied && top {
            // Points of a cut can be close to each other, and each one alone
            // does not know which way the edge goes.
            for _ in 0..6 {
                for ways in [&mut inwards, &mut normals] {
                    let own = ways.clone();
                    for &(a, b) in &edges {
                        for (v, beside) in [(a, b), (b, a)] {
                            let sum = ways.entry(v).or_default();
                            *sum = add(*sum, own[&beside]);
                        }
                    }
                }
            }
            normals.values_mut().for_each(|way| *way = normalize(*way));
        }
        let first = self.points.len() as u32;
        let number: std::collections::HashMap<u32, u32> = inwards
            .keys()
            .enumerate()
            .map(|(k, &v)| (v, k as u32))
            .collect();
        let count = inwards.len() as u32;
        self.flat = (varied && top).then_some([self.points.len(), self.triangles.len()]);
        // Around the edge, and back up on the inside: not far on tops, or it
        // comes out where they bend over the hips.
        let inside = if varied && top {
            (0.0034, 0.0035)
        } else {
            (0.0026, 0.007)
        };
        for (deep, back) in [(0.0015, -0.0012), (0.0030, 0.0008), inside] {
            for (&v, &inwards) in &inwards {
                let inwards = scale(inwards, 1.0 / length(inwards).max(1e-9));
                let point = sub(self.points[v as usize], scale(normals[&v], deep));
                self.points.push(add(point, scale(inwards, back)));
                self.places.push(self.places[v as usize]);
                self.sides.extend(self.sides.get(v as usize).copied());
                self.masks.extend(self.masks.get(v as usize).copied());
                self.depths.extend(self.depths.get(v as usize).copied());
                self.pieces.extend(self.pieces.get(v as usize).copied());
                self.rests.extend(self.rests.get(v as usize).copied());
            }
        }
        for (a, b) in edges {
            let mut row = [a, b];
            for k in 0..3 {
                let next = [a, b].map(|v| first + k * count + number[&v]);
                self.triangles.push([row[1], row[0], next[0]]);
                self.triangles.push([row[1], next[0], next[1]]);
                row = next;
            }
        }
    }
}

/// The closed lines on triangles where the values of the vertices are 0: every
/// point lies between two vertices.
fn loops(triangles: &[[u32; 3]], values: &[f64]) -> Vec<Vec<(usize, usize, f64)>> {
    use std::collections::BTreeMap;
    let mut next: BTreeMap<(u32, u32), (u32, u32)> = BTreeMap::new();
    for triangle in triangles {
        let above = triangle.map(|v| values[v as usize] > 0.0);
        let (mut from, mut to) = (None, None);
        for k in 0..3 {
            let (a, b) = (triangle[k], triangle[(k + 1) % 3]);
            let key = (a.min(b), a.max(b));
            match (above[k], above[(k + 1) % 3]) {
                (true, false) => from = Some(key),
                (false, true) => to = Some(key),
                _ => {}
            }
        }
        if let (Some(from), Some(to)) = (from, to) {
            next.insert(from, to);
        }
    }
    let mut lines = Vec::new();
    while let Some((&start, _)) = next.first_key_value() {
        let (mut line, mut edge) = (Vec::new(), start);
        while let Some(after) = next.remove(&edge) {
            let (a, b) = (edge.0 as usize, edge.1 as usize);
            line.push((a, b, values[a] / (values[a] - values[b])));
            edge = after;
        }
        // Lines that end at the edge of the cloth are no bands.
        if edge == start && line.len() > 2 {
            lines.push(line);
        }
    }
    lines
}

/// Reach (m) of the distance to the collar.
const TRIM: f64 = 0.06;

/// Make the collar of a shirt stand around the neck: on the slope of the
/// shoulders alone it would lie flat and run into the skin.
fn stand_collar(line: &mut [Rim], neck: &Support, half: f64, thick: f64) {
    let count = line.len();
    let around = |k: usize| ((k + count - 1) % count, (k + 1) % count);
    let smooth = |values: &mut Vec<Vec3>, passes: usize| {
        for _ in 0..passes {
            let own = values.clone();
            for k in 0..count {
                let (before, after) = around(k);
                values[k] = lerp(own[k], lerp(own[before], own[after], 0.5), 0.5);
            }
        }
    };
    let unit = |v: Vec3| scale(v, 1.0 / length(v).max(1e-9));
    let mut middles: Vec<Vec3> = line.iter().map(|rim| rim.point).collect();
    smooth(&mut middles, 12);
    // From the middle of the band to its upper edge.
    let mut ups: Vec<Vec3> = (0..count)
        .map(|k| {
            let (before, after) = around(k);
            let along = unit(sub(middles[after], middles[before]));
            let out = line[k].out;
            let up = [
                out[1] * along[2] - out[2] * along[1],
                out[2] * along[0] - out[0] * along[2],
                out[0] * along[1] - out[1] * along[0],
            ];
            let up = unit(scale(up, if up[1] < 0.0 { -1.0 } else { 1.0 }));
            unit(lerp(up, [0.0, 1.0, 0.0], 0.45))
        })
        .collect();
    smooth(&mut ups, 24);
    let room = thick + 0.0022;
    for _ in 0..4 {
        for (share, whole) in [(1.0, false), (0.0, true)] {
            let mut moves: Vec<Vec3> = (middles.iter().zip(&ups))
                .map(|(&middle, &up)| {
                    let place = add(middle, scale(unit(up), half * share));
                    let mut way = sub(neck.outside(place, part::TRUNK, room), place);
                    way[1] = way[1].max(0.0);
                    way
                })
                .collect();
            smooth(&mut moves, 6);
            for (k, way) in moves.into_iter().enumerate() {
                if whole {
                    middles[k] = add(middles[k], way);
                } else {
                    ups[k] = unit(add(scale(unit(ups[k]), half), way));
                    // What turning does not reach, moving does.
                    middles[k] = add(middles[k], scale(way, 0.5));
                }
            }
        }
    }
    smooth(&mut ups, 6);
    smooth(&mut middles, 3);
    for k in 0..count {
        let (before, after) = around(k);
        let along = unit(sub(middles[after], middles[before]));
        let up = ups[k];
        let out = [
            up[1] * along[2] - up[2] * along[1],
            up[2] * along[0] - up[0] * along[2],
            up[0] * along[1] - up[1] * along[0],
        ];
        let out = unit(out);
        let same = dot(out, line[k].out) >= 0.0;
        line[k].point = middles[k];
        line[k].out = scale(out, if same { 1.0 } else { -1.0 });
    }
}

/// Distance (m) over the surface from the line where the collar ends, from the
/// height (m) of every point above it. Farther
/// than [`TRIM`] below it, and above it, the value only says so.
fn below_collar(points: &[Vec3], triangles: &[[u32; 3]], height: Vec<f64>) -> Vec<f64> {
    let mut around: Vec<Vec<u32>> = vec![Vec::new(); points.len()];
    for &[a, b, c] in triangles {
        for (from, to) in [(a, b), (b, c), (c, a)] {
            around[from as usize].push(to);
        }
    }
    let mut result: Vec<f64> = height
        .iter()
        .map(|&height| if height > 0.0 { 0.0 } else { TRIM })
        .collect();
    let length = |a: usize, b: usize| length(sub(points[a], points[b]));
    let mut changed: Vec<usize> = Vec::new();
    for v in (0..points.len()).filter(|&v| height[v] <= 0.0) {
        for n in around[v].iter().map(|&n| n as usize) {
            if height[n] > 0.0 {
                let share = height[v] / (height[v] - height[n]);
                result[v] = result[v].min(length(v, n) * share);
            }
        }
        if result[v] < TRIM {
            changed.push(v);
        }
    }
    while let Some(v) = changed.pop() {
        for n in around[v].iter().map(|&n| n as usize) {
            let way = result[v] + length(v, n);
            if height[n] <= 0.0 && way < result[n] {
                result[n] = way;
                changed.push(n);
            }
        }
    }
    result
}

fn linear(color: Rgb) -> [f64; 3] {
    cloth_color(color.channels().map(|channel| f64::from(channel) / 255.0))
}

fn pick(random: &mut Randomizer, colors: &[u32]) -> [f64; 3] {
    linear(Rgb(colors[random.below(colors.len() as u32) as usize]))
}
