//! Whole bodies for the faces of [`face_core`], always dressed.
//!
//! The body is that of Google's GNM Body, whose head has the same mesh as the
//! generated ones: both share the vertices of the seam around the neck.
//!
//! ```no_run
//! use body_core::{BodyGenerator, Clothes, Pose};
//! use face_core::{FaceGenerator, Presentation, Profile};
//!
//! let faces = FaceGenerator::new();
//! let bodies = BodyGenerator::new(&faces);
//! let profile = Profile::from_text("Player name", 24, Presentation::Neutral);
//! let figure = bodies.generate(&faces, &profile, Clothes::Kit, Pose::Standing);
//! println!("{} vertices", figure.body.positions.len());
//! ```

mod anatomy;
mod clips;
mod cloth;
mod data;
mod garment;
mod math;
mod motion;
mod piece;
mod props;
mod shoes;
mod stance;
mod street;
mod sway;
mod twist;
mod wardrobe;

use face_core::{
    Detail, Expression, Extra, Face, FaceGenerator, Gaze, Measure, Mesh, Neck, Profile,
    smooth_normals,
};

use anatomy::{Anatomy, Stride};
use cloth::{Support, part};
use data::Data;
use math::{Transform, Vec3};
use stance::Stance;
use sway::Sway;
use wardrobe::{Wardrobe, Wearer};

pub use clips::{Clip, ClipFrame, FRAMES_PER_SECOND, Held, Mimic, Motion, Obstacle, Partner};
pub use garment::{Fit, Garment, GarmentKind, Worn};
pub use props::{Piece, Prop, Solid};
pub use twist::Part;
pub use wardrobe::{Clothes, Material};

/// How a player stands. Read off animations by `tools/fit_body.py`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Pose {
    /// Relaxed, arms down.
    #[default]
    Standing,
    Ready,
    Waving,
    /// Both arms up.
    Celebrating,
    Talking,
    Walking,
    Running,
    Sprinting,
    /// In the air, arms up, as for a header.
    Jumping,
    /// Low and ready to dive, as a goalkeeper.
    Guarding,
}

impl Pose {
    /// In the order of `tools/body-poses.json`, which goes on with other moments
    /// of the steps.
    pub const ALL: [Self; 10] = [
        Self::Standing,
        Self::Ready,
        Self::Waving,
        Self::Celebrating,
        Self::Talking,
        Self::Walking,
        Self::Running,
        Self::Sprinting,
        Self::Jumping,
        Self::Guarding,
    ];

    /// Stable textual key.
    pub const fn key(self) -> &'static str {
        match self {
            Self::Standing => "standing",
            Self::Ready => "ready",
            Self::Waving => "waving",
            Self::Celebrating => "celebrating",
            Self::Talking => "talking",
            Self::Walking => "walking",
            Self::Running => "running",
            Self::Sprinting => "sprinting",
            Self::Jumping => "jumping",
            Self::Guarding => "guarding",
        }
    }

    /// The face that somebody makes in this pose: nobody celebrates without
    /// joy, or runs without effort. The others wear their usual one.
    pub fn expression(self, profile: &Profile) -> Expression {
        let usual = Expression::of(profile);
        if profile.variation().is_none() {
            return usual;
        }
        let grim = matches!(
            usual,
            Expression::Angry | Expression::Sad | Expression::Tired
        );
        match self {
            Self::Celebrating => Expression::Joyful,
            // As for a header.
            Self::Jumping => Expression::Alert,
            Self::Talking => Expression::Talking,
            Self::Waving => Expression::Smile,
            Self::Sprinting | Self::Guarding => Expression::Focused,
            Self::Running | Self::Walking if grim => Expression::Focused,
            _ => usual,
        }
    }

    /// How much longer than on the average body the movement takes: legs swing,
    /// and bodies fall, in the time that goes with their length, so children
    /// take more steps.
    fn pace(self, profile: &Profile) -> f64 {
        const AVERAGE: f64 = 172.0;
        match self {
            Self::Walking | Self::Running | Self::Sprinting | Self::Jumping => {
                (f64::from(profile.physique().get(Measure::Height)) / AVERAGE).sqrt()
            }
            _ => 1.0,
        }
    }

    /// How far (m) the feet are over the ground.
    const fn lift(self) -> f64 {
        match self {
            Self::Jumping => 0.24,
            _ => 0.0,
        }
    }
}

/// How to show a player.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Look {
    pub expression: Expression,
    pub gaze: Gaze,
    pub clothes: Clothes,
    pub pose: Pose,
    /// How long (ms) the player has been moving, or `None` for the pose alone:
    /// see [`BodyGenerator::seconds`].
    pub moment: Option<u16>,
    /// How far (degrees) the trunk is turned under the head, towards the left
    /// hand of the player: whoever looks at a camera rarely stands squarely in
    /// front of it.
    pub turn: i8,
    /// Only what a picture of head and shoulders shows, which takes less time:
    /// no trousers and no shoes.
    pub bust: bool,
    pub detail: Detail,
}

/// A player from head to toe.
#[derive(Clone, Debug)]
pub struct Figure {
    /// The head, on a neck that goes over into the body.
    pub face: Face,
    /// Clothes, and the skin that they leave bare, from the collar down. The
    /// texture coordinates are the distance along the arm from the shoulder
    /// (m, negative elsewhere) and the height over the ground (m) on the
    /// average body; on shoes, the height over their sole. The first value of
    /// the surface is the [`Material`].
    pub body: Mesh,
    /// What was made elsewhere, at the end of the mesh: its triangles have the
    /// material [`Material::Made`], and as second value of the surface their
    /// number in this list.
    pub worn: Vec<Worn>,
    /// Height of the ground: the head stays in its place.
    pub ground: f64,
    /// Meters for each unit of the positions. Heads always have the size of the
    /// model, as in portraits; tall players have a larger one, so multiply
    /// everything by this to put players next to each other.
    pub scale: f64,
}

/// What moves a figure: for programs that animate it. Distances are in the
/// units of the mesh, as in [`Figure`].
#[derive(Clone, Debug)]
pub struct Rig {
    /// Joint above each one.
    pub parents: Vec<Option<usize>>,
    /// Place of the joints before the pose, and in it.
    pub rest: Vec<[f64; 3]>,
    pub joints: Vec<[f64; 3]>,
    /// Turn of the joints from the rest to the pose (quaternion x, y, z, w).
    pub turns: Vec<[f32; 4]>,
    /// Upper arms, forearms, thighs and shins twist along their length: these
    /// are the parts of the skeleton that the skin really follows. The first
    /// ones are the joints. See [`Self::parts_at`].
    pub parts: Vec<Part>,
    /// Turn of every part in the pose.
    pub part_turns: Vec<[f32; 4]>,
    /// Points of the skin in the pose: those of the head, then the body.
    pub points: Vec<[f64; 3]>,
    /// Distance along the arm and height over the ground on the average body.
    pub places: Vec<[f32; 2]>,
    /// Joints that every point follows, and how much. Empty from the jaw up,
    /// where all goes with the head.
    pub follows: Vec<Vec<(usize, f32)>>,
    /// The same over the parts, for skeletons that have them.
    pub follows_parts: Vec<Vec<(usize, f32)>>,
    /// How much the points of the head go with it; the rest of the way they go
    /// with `follows`.
    pub share: Vec<f32>,
}

/// What the skeleton of somebody does at a moment.
#[derive(Clone, Debug)]
pub struct Frame {
    /// Turn of the joints in space, as [`Rig::turns`].
    pub turns: Vec<[f32; 4]>,
    /// Height of the hips over the ground, in the units of the mesh: the rest
    /// of the places follow from the turns, see [`Rig::joints_at`].
    pub hips: f64,
    /// How far they have come ahead (positive z) since the start, in the same
    /// units: whoever walks or runs that far does not slide over the ground.
    pub ahead: f64,
}

impl Rig {
    /// Turn of every part when the joints turn like that in space.
    pub fn parts_at(&self, turns: &[[f32; 4]]) -> Vec<[f32; 4]> {
        let turns: Vec<[f64; 4]> = turns.iter().map(|turn| turn.map(f64::from)).collect();
        let parts = twist::spread(&self.parts, &self.parents, &self.rest, &turns);
        let narrow = parts.iter().map(|turn| turn.map(|value| value as f32));
        narrow.collect()
    }

    /// Where the joints are with these turns, and the hips where they are at
    /// rest.
    pub fn joints_at(&self, turns: &[[f32; 4]]) -> Vec<[f64; 3]> {
        let mut places: Vec<[f64; 3]> = Vec::with_capacity(self.rest.len());
        for (joint, &rest) in self.rest.iter().enumerate() {
            let place = match self.parents[joint] {
                Some(parent) => {
                    let bone = math::sub(rest, self.rest[parent]);
                    let turn = turns[parent].map(f64::from);
                    math::add(places[parent], math::turned(turn, bone))
                }
                None => rest,
            };
            places.push(place);
        }
        places
    }
}

/// Makes bodies. Building one takes a moment, so share it.
pub struct BodyGenerator {
    data: Data,
    /// Triangles of the skin of head and body, over the points of the head and
    /// then those of the body.
    triangles: Vec<[u32; 3]>,
    /// Number of every point in the data; the head above the neck has none.
    numbers: Vec<u32>,
    wardrobe: Wardrobe,
}

impl BodyGenerator {
    /// The head comes from the generator that will also make the faces.
    pub fn new(faces: &FaceGenerator) -> Self {
        let data = Data::load();
        let topology = faces.topology();
        let head = data.share.len();
        assert_eq!(topology.points.len(), head, "the body is for another head");
        let skin = topology.parts.skin.start as usize..topology.parts.skin.end as usize;
        let skin = topology.indices[skin].as_chunks::<3>().0;
        let triangles: Vec<[u32; 3]> = skin
            .iter()
            .map(|triangle| triangle.map(|vertex| topology.sources[vertex as usize]))
            .chain(data.triangles.iter().copied())
            .collect();
        let mut numbers = vec![u32::MAX; data.places.len()];
        for (number, &v) in data.active.iter().enumerate() {
            numbers[v as usize] = number as u32;
        }
        for (v, number) in numbers.iter_mut().enumerate().skip(head) {
            *number = (v - head + data.active.len()) as u32;
        }
        Self {
            wardrobe: {
                // Clothes are cut where the surface follows the body: it does
                // up to well above the collar.
                let follows = |triangle: &&[u32; 3]| {
                    let has_number = |&v: &u32| numbers[v as usize] != u32::MAX;
                    triangle.iter().all(has_number)
                };
                let below: Vec<_> = triangles.iter().filter(follows).copied().collect();
                Wardrobe::new(&data, &below)
            },
            data,
            triangles,
            numbers,
        }
    }

    /// A player with the expression of the pose and its default gaze, in full
    /// detail.
    pub fn generate(
        &self,
        faces: &FaceGenerator,
        profile: &Profile,
        clothes: Clothes,
        pose: Pose,
    ) -> Figure {
        let look = Look {
            expression: pose.expression(profile),
            gaze: Gaze::of(profile),
            clothes,
            pose,
            moment: None,
            turn: 0,
            bust: false,
            detail: Detail::Full,
        };
        self.generate_with(faces, profile, look)
    }

    pub fn generate_with(&self, faces: &FaceGenerator, profile: &Profile, look: Look) -> Figure {
        self.dressed(faces, profile, look, &[], false).0
    }

    /// With garments that were made elsewhere over or instead of its own street
    /// clothes. Minors wear none, and no player on the pitch does. The first of
    /// two that go to the same place stays.
    pub fn wearing(
        &self,
        faces: &FaceGenerator,
        profile: &Profile,
        look: Look,
        garments: &[&Garment],
    ) -> Figure {
        self.dressed(faces, profile, look, garments, false).0
    }

    /// A figure in a straight pose that is the same for everybody, and what it
    /// takes to move it. The pose of the look is not used.
    pub fn rigged(&self, faces: &FaceGenerator, profile: &Profile, look: Look) -> (Figure, Rig) {
        self.rigged_wearing(faces, profile, look, &[])
    }

    /// The same with garments, as [`Self::wearing`].
    pub fn rigged_wearing(
        &self,
        faces: &FaceGenerator,
        profile: &Profile,
        look: Look,
        garments: &[&Garment],
    ) -> (Figure, Rig) {
        let look = Look {
            pose: Pose::Standing,
            moment: None,
            turn: 0,
            bust: false,
            ..look
        };
        let (figure, points, _) = self.dressed(faces, profile, look, garments, true);
        let (profile, garments) = Self::outfit(profile, look, garments);
        let Bare { anatomy, shift, .. } = self.bare(faces, &profile, look, &garments, true);
        let (_, turns, places) = anatomy.neutral(&self.data);
        let own = twist::gathered(&self.data.twists, &anatomy.joints, &turns);
        let follows_parts: Vec<Vec<(usize, f32)>> = (self.numbers.iter())
            .map(|&number| {
                let Some((parts, shares)) = self.data.follows.get(number as usize) else {
                    return Vec::new();
                };
                (parts.iter().zip(shares))
                    .filter(|(_, share)| **share > 0)
                    .map(|(&part, &share)| (part.into(), f32::from(share) / 255.0))
                    .collect()
            })
            .collect();
        let follows = follows_parts.iter().map(|parts| {
            let joints = parts.iter();
            let joints = joints.map(|&(part, share)| (self.data.parts[part], share));
            joints.collect()
        });
        let rig = Rig {
            parents: self.data.parents.clone(),
            rest: anatomy.joints.clone(),
            joints: places
                .iter()
                .map(|&place| math::add(place, shift))
                .collect(),
            turns: (own.iter())
                .map(|turn| turn.map(|value| value as f32))
                .collect(),
            parts: self.data.twists.clone(),
            part_turns: turns,
            points,
            places: self.data.places.clone(),
            follows: follows.collect(),
            follows_parts,
            share: self.data.share.clone(),
        };
        (figure, rig)
    }

    /// The movement of a pose as this person does it, for the skeleton of
    /// [`Self::rigged`]: so many frames a second (`rate`) from the start to the
    /// end of it, see [`Self::seconds`].
    pub fn motion(
        &self,
        faces: &FaceGenerator,
        profile: &Profile,
        pose: Pose,
        rate: f64,
    ) -> Vec<Frame> {
        let anatomy = Anatomy::of(&self.data, profile, faces.head_ends(profile));
        let motion = &self.data.motions[pose as usize];
        let (seconds, _) = self.seconds(profile, pose);
        let count = (seconds * rate).round().max(1.0) as usize;
        // Of the movement of the average body.
        let moments: Vec<f64> = (0..=count)
            .map(|k| motion.seconds * k as f64 / count as f64)
            .collect();
        let soles = anatomy.soles(&self.data);
        let frames = anatomy.moving(&self.data, pose, profile, &moments);
        let speed = self.speed_of(&anatomy, pose, profile) * pose.pace(profile);
        (frames.iter().zip(&moments))
            .map(|(turns, &moment)| {
                let own = twist::gathered(&self.data.twists, &anatomy.joints, turns);
                let own: Vec<[f32; 4]> = (own.iter())
                    .map(|turn| turn.map(|value| value as f32))
                    .collect();
                let places = anatomy.places(&self.data, turns);
                let lowest = (soles.iter())
                    .map(|&(joint, sole)| {
                        let way = math::turned(own[joint].map(f64::from), sole);
                        places[joint][1] + way[1]
                    })
                    .fold(f64::INFINITY, f64::min);
                Frame {
                    turns: own,
                    hips: places[0][1] - lowest + motion.lift(moment) * anatomy.size,
                    ahead: speed * moment,
                }
            })
            .collect()
    }

    /// How fast somebody comes ahead in a pose, in the units of the mesh per
    /// second: 0 for all but walking and running.
    pub fn speed(&self, faces: &FaceGenerator, profile: &Profile, pose: Pose) -> f64 {
        let anatomy = Anatomy::of(&self.data, profile, faces.head_ends(profile));
        self.speed_of(&anatomy, pose, profile)
    }

    /// The foot that carries somebody stays where it is, so the body goes on as
    /// fast as that foot goes back under it.
    fn speed_of(&self, anatomy: &Anatomy, pose: Pose, profile: &Profile) -> f64 {
        const LOOKS: usize = 96;
        if !matches!(pose, Pose::Walking | Pose::Running | Pose::Sprinting) {
            return 0.0;
        }
        let motion = &self.data.motions[pose as usize];
        let step = motion.seconds / LOOKS as f64;
        let moments: Vec<f64> = (0..=LOOKS).map(|k| step * k as f64).collect();
        let soles = anatomy.soles(&self.data);
        let looks: Vec<Vec<[f64; 3]>> = (anatomy.moving(&self.data, pose, profile, &moments))
            .iter()
            .map(|turns| {
                let own = twist::gathered(&self.data.twists, &anatomy.joints, turns);
                let places = anatomy.places(&self.data, turns);
                let place = |&(joint, sole): &(usize, [f64; 3])| {
                    math::add(places[joint], math::turned(own[joint], sole))
                };
                soles.iter().map(place).collect()
            })
            .collect();
        let mut speeds: Vec<f64> = (looks.windows(2).zip(&moments))
            .filter(|(_, moment)| motion.lift(**moment) < 0.002)
            .filter_map(|(pair, _)| {
                let lowest = (0..soles.len()).min_by(|&a, &b| {
                    let height = |k: usize| pair[0][k][1] + pair[1][k][1];
                    height(a).total_cmp(&height(b))
                })?;
                Some((pair[0][lowest][2] - pair[1][lowest][2]) / step)
            })
            .collect();
        speeds.sort_by(f64::total_cmp);
        let middle = speeds.get(speeds.len() / 2).copied().unwrap_or(0.0);
        middle.max(0.0) / pose.pace(profile)
    }

    /// What the head of somebody who moves does to long hair at a moment (s) of
    /// the movement of the average body.
    fn sway(&self, anatomy: &Anatomy, pose: Pose, profile: &Profile, moment: f64) -> Sway {
        const LOOKS: usize = 40;
        let motion = &self.data.motions[pose as usize];
        let last = if motion.loops { LOOKS } else { LOOKS - 1 };
        let step = motion.seconds / last as f64;
        let moments: Vec<f64> = (0..LOOKS).map(|k| step * k as f64).collect();
        let soles = anatomy.soles(&self.data);
        // Over the lowest place of the feet, which are on the ground.
        let heights: Vec<f64> = (anatomy.moving(&self.data, pose, profile, &moments).iter())
            .zip(&moments)
            .map(|(turns, &moment)| {
                let own = twist::gathered(&self.data.twists, &anatomy.joints, turns);
                let places = anatomy.places(&self.data, turns);
                let ground = (soles.iter())
                    .map(|&(joint, sole)| places[joint][1] + math::turned(own[joint], sole)[1])
                    .fold(f64::INFINITY, f64::min);
                let lift = motion.lift(moment) * anatomy.size;
                (places[data::joint::HEAD][1] - ground + lift) * anatomy.unit
            })
            .collect();
        let pace = pose.pace(profile);
        let ways = sway::swing(&heights, step * pace, motion.loops);
        let speed = self.speed_of(anatomy, pose, profile) * anatomy.unit;
        Sway::at(&ways, step * pace, moment * pace, motion.loops, speed)
    }

    /// How long (s) the movement of a pose takes somebody, and whether it goes
    /// on from its start again.
    pub fn seconds(&self, profile: &Profile, pose: Pose) -> (f64, bool) {
        let motion = &self.data.motions[pose as usize];
        (motion.seconds * pose.pace(profile), motion.loops)
    }

    /// What somebody really wears of some garments, and the clothes that go with
    /// them.
    fn outfit<'a>(
        profile: &Profile,
        look: Look,
        garments: &[&'a Garment],
    ) -> (Profile, Vec<&'a Garment>) {
        let mut profile = *profile;
        let mut own: Vec<&Garment> = Vec::new();
        if look.clothes == Clothes::Street && !profile.is_minor() {
            for &garment in garments {
                if !own.iter().any(|other| other.kind.excludes(garment.kind)) {
                    own.push(garment);
                }
            }
        }
        own.sort_by_key(|garment| garment.kind);
        for garment in &own {
            if garment.kind == GarmentKind::Head {
                // It goes where a cap would.
                profile = profile.with(face_core::Feature::Headwear, 1);
            }
            for (item, with) in [
                (Extra::StreetTop, &garment.tops),
                (Extra::StreetBottom, &garment.bottoms),
            ] {
                // Also gives the options for street clothes to who has none.
                let now = profile.extra(item);
                let next = match with.first() {
                    Some(&first) if !with.contains(&now) => first,
                    _ => now,
                };
                profile = profile.with_extra(item, next);
            }
        }
        (profile, own)
    }

    /// A player, and the points of the skin under the clothes with their
    /// normals.
    fn dressed(
        &self,
        faces: &FaceGenerator,
        profile: &Profile,
        look: Look,
        garments: &[&Garment],
        neutral: bool,
    ) -> (Figure, Vec<Vec3>, Vec<[f32; 3]>) {
        let (profile, garments) = Self::outfit(profile, look, garments);
        let profile = &profile;
        let on_the_pitch;
        let profile = if look.clothes == Clothes::Kit {
            on_the_pitch = profile.on_the_pitch();
            &on_the_pitch
        } else {
            profile
        };
        let Bare {
            anatomy,
            pose,
            mut face,
            points,
            joints,
            ..
        } = self.bare(faces, profile, look, &garments, neutral);
        let normals = smooth_normals(&points, &self.triangles);

        // The normals of the standing body, for all of its points.
        let mut standing = vec![[0.0; 3]; self.numbers.len()];
        for (rest, &number) in standing.iter_mut().zip(&self.numbers) {
            if let Some(&point) = anatomy.points.get(number as usize) {
                *rest = point;
            }
        }
        let around = smooth_normals(&standing, &self.triangles);
        let mut rest_normals = vec![[0.0; 3]; anatomy.points.len()];
        for (normal, &number) in around.iter().zip(&self.numbers) {
            if let Some(rest) = rest_normals.get_mut(number as usize) {
                *rest = normal.map(f64::from);
            }
        }

        let cap = (garments.iter())
            .any(|garment| garment.kind == GarmentKind::Head)
            .then(|| face.hat.take())
            .flatten();
        let stance = (look.pose == Pose::Standing && !neutral).then(|| Stance::of(profile));
        let wearer = Wearer {
            bust: look.bust,
            touching: [0, 1].map(|side| stance.is_some_and(|stance| stance.touches(side))),
            data: &self.data,
            anatomy: &anatomy,
            numbers: &self.numbers,
            pose: &pose,
            points: &points,
            joints: &joints,
            garments: &garments,
            cap: cap.as_ref().map(|hat| &hat.mesh),
            normals: &normals,
            rest_normals: &rest_normals,
            above_collar: &|point| face.bust.above_collar(point),
            fine: look.detail == Detail::Full,
            printed: profile.has_extras(),
            varied: profile.variation().is_some(),
            raised: matches!(look.pose, Pose::Sprinting | Pose::Jumping | Pose::Guarding),
        };
        let (mut body, worn) = wearer.dress(&self.wardrobe, profile, look.clothes);
        if look.turn != 0 {
            self.turn_trunk(
                faces,
                look.turn,
                joints[data::joint::NECK],
                &mut body,
                &mut face,
            );
        }
        if profile.variation().is_some() {
            Self::open_collar(&mut body, &face);
        }
        let lift = match self.moment(profile, look) {
            _ if neutral => 0.0,
            None => look.pose.lift() / anatomy.unit,
            Some(seconds) => self.data.motions[look.pose as usize].lift(seconds) * anatomy.size,
        };
        if let (Some(_), Some(seconds), false) =
            (profile.variation(), self.moment(profile, look), neutral)
        {
            self.sway(&anatomy, look.pose, profile, seconds)
                .apply(&mut face, anatomy.unit);
        }
        let ground = body.positions.iter().map(|point| f64::from(point[1]));
        let figure = Figure {
            ground: ground.fold(f64::INFINITY, f64::min) - lift,
            scale: anatomy.unit,
            face,
            body,
            worn,
        };
        (figure, points, normals)
    }

    /// The moment (s) of the movement of the average body that a look shows, if
    /// it is one of them.
    fn moment(&self, profile: &Profile, look: Look) -> Option<f64> {
        let pace = look.pose.pace(profile);
        let wanted = look.moment.map(|ms| f64::from(ms) / 1000.0 / pace);
        wanted.or_else(|| Stride::moment(&self.data, look.pose, profile))
    }

    /// Turns the dressed body around the neck, which twists up to the jaw.
    fn turn_trunk(
        &self,
        faces: &FaceGenerator,
        degrees: i8,
        neck: Vec3,
        body: &mut Mesh,
        face: &mut Face,
    ) {
        let whole = f64::from(degrees).to_radians();
        let turn = |point: &mut [f32; 3], angle: f64, [x, z]: [f64; 2]| {
            let (sin, cos) = angle.sin_cos();
            let (dx, dz) = (f64::from(point[0]) - x, f64::from(point[2]) - z);
            point[0] = (x + dx * cos + dz * sin) as f32;
            point[2] = (z + dz * cos - dx * sin) as f32;
        };
        let axis = [neck[0], neck[2]];
        // The skin that the collar touches turns with it, and twists above it,
        // but the jaw stays, however low it hangs.
        let height = |point: &[f32; 3]| face.bust.above_collar(point.map(f64::from));
        let away =
            |point: &[f32; 3]| f64::from(point[0]).hypot(f64::from(point[2]) - face.bust.collar_z);
        let around = face.positions.iter().filter(|p| height(p).abs() < 0.008);
        let mut around: Vec<f64> = around.map(away).collect();
        around.sort_by(f64::total_cmp);
        let thick = around.get(around.len() / 2).copied().unwrap_or(0.06);
        // A chin that hangs low leaves less neck to twist, and less of a turn.
        let hangs = |p: &&[f32; 3]| {
            away(p) > thick + 0.022 && height(p) > 0.0 && f64::from(p[2]) > face.bust.collar_z
        };
        let room = (face.positions.iter().filter(hangs))
            .map(height)
            .fold(0.05, f64::min);
        let whole = whole * (0.4 + 0.6 * math::smoothstep(0.006, 0.032, room));
        let top = (room + 0.008).clamp(0.018, 0.050);
        let along: Vec<f64> = (face.positions.iter())
            .map(|p| {
                (1.0 - math::smoothstep(0.006, top, height(p)))
                    * (1.0 - math::smoothstep(thick + 0.010, thick + 0.026, away(p)))
            })
            .collect();
        (face.bust.turn, face.bust.axis) = (whole, axis);
        body.positions.iter_mut().for_each(|p| turn(p, whole, axis));
        body.normals
            .iter_mut()
            .for_each(|n| turn(n, whole, [0.0; 2]));
        for (v, &source) in faces.topology().sources.iter().enumerate() {
            let own = along[v].max(1.0 - f64::from(self.data.share[source as usize]));
            if own > 0.0 {
                turn(&mut face.positions[v], whole * own, axis);
                turn(&mut face.normals[v], whole * own, [0.0; 2]);
            }
        }
    }

    /// Collars give way where the neck, which does not turn as much as they do,
    /// would come through them.
    fn open_collar(body: &mut Mesh, face: &Face) {
        const BINS: usize = 72;
        /// How far (m) out of the skin the outer side of the cloth has to be;
        /// nobody sees the other one. And how far out of the innermost cloth the
        /// rest moves less, and not at all.
        const ROOM: f64 = 0.0016;
        const FREE: [f64; 2] = [0.012, 0.036];
        let bust = &face.bust;
        let around = |point: Vec3| {
            let (x, z) = (point[0], point[2] - bust.collar_z);
            let turn = (x.atan2(z) / std::f64::consts::TAU).rem_euclid(1.0);
            (turn * BINS as f64, x.hypot(z))
        };
        let near = |k: usize, by: usize| [(k + by) % BINS, (k + BINS - by) % BINS];
        // How thick the neck is where the collar starts; the jaw is farther out.
        let points = || face.positions.iter().map(|p| p.map(f64::from));
        let base = points().filter(|&p| bust.above_collar(p).abs() < 0.008);
        let mut base: Vec<f64> = base.map(|p| around(p).1).collect();
        if base.is_empty() {
            return;
        }
        base.sort_by(f64::total_cmp);
        let jaw = base[base.len() / 2] + 0.020;
        let mut neck = Support::default();
        for (point, normal) in points().zip(&face.normals) {
            let up = bust.above_collar(point);
            if (-0.02..0.065).contains(&up) && around(point).1 < jaw && normal[1] > -0.4 {
                neck.add(point, normal.map(f64::from), part::TRUNK);
            }
        }
        // How far (m) out of the skin the collar is, where around it, and how
        // much it can move: it is sewn on below.
        let mut deep = [0.0f64; BINS];
        let mut inner = [f64::INFINITY; BINS];
        let places: Vec<Option<(f64, f64)>> = (body.positions.iter().zip(&body.normals))
            .map(|(point, out)| {
                let point = point.map(f64::from);
                let up = bust.above_collar(point);
                if !(0.001..0.090).contains(&up) {
                    return None;
                }
                let (bin, wide) = around(point);
                // In proportion to the height: the points of both sides of the
                // cloth are at different ones, and it must not cross itself.
                let share = ((up - 0.001) / 0.027).min(1.0);
                let k = bin as usize % BINS;
                inner[k] = inner[k].min(wide);
                if let Some((skin, normal)) = neck.below(point, part::TRUNK) {
                    let way = math::sub(point, skin);
                    let away = math::dot(way, normal);
                    // Not what is above the last points of the neck.
                    let beside = (math::dot(way, way) - away * away).max(0.0).sqrt();
                    let outer = math::dot(out.map(f64::from), normal) > 0.3;
                    if outer && away > -0.022 && beside < 0.012 && share > 0.15 {
                        deep[k] = deep[k].max((ROOM - away) / share.max(0.5)).min(0.018);
                    }
                }
                Some((bin, share))
            })
            .collect();
        if deep == [0.0; BINS] {
            return;
        }
        // Cloth does not bulge at a single point.
        let own = deep;
        for (k, deep) in deep.iter_mut().enumerate() {
            for by in 1..5 {
                *deep = near(k, by).iter().fold(*deep, |all, &k| all.max(own[k]));
            }
        }
        let own = inner;
        for (k, inner) in inner.iter_mut().enumerate() {
            for by in 1..5 {
                *inner = near(k, by).iter().fold(*inner, |all, &k| all.min(own[k]));
            }
            if !inner.is_finite() {
                *inner = 0.0;
            }
        }
        for _ in 0..12 {
            for values in [&mut deep, &mut inner] {
                let own = *values;
                for (k, value) in values.iter_mut().enumerate() {
                    let [a, b] = near(k, 1);
                    *value = 0.5 * own[k] + 0.25 * (own[a] + own[b]);
                }
            }
        }
        for (point, place) in body.positions.iter_mut().zip(places) {
            let Some((bin, share)) = place else {
                continue;
            };
            let (first, t) = (bin as usize % BINS, bin.fract());
            let [deep, inner] = [deep, inner]
                .map(|values| values[first] + (values[(first + 1) % BINS] - values[first]) * t);
            let (x, z) = (f64::from(point[0]), f64::from(point[2]) - bust.collar_z);
            let wide = x.hypot(z);
            // Both sides of the cloth move together.
            let left = ((inner + FREE[1] - wide) / (FREE[1] - FREE[0])).clamp(0.0, 1.0);
            let by = deep * left * share / wide.max(1e-6);
            point[0] += (x * by) as f32;
            point[2] += (z * by) as f32;
        }
    }

    /// The shape of a player in a pose, before the clothes.
    fn bare(
        &self,
        faces: &FaceGenerator,
        profile: &Profile,
        look: Look,
        garments: &[&Garment],
        neutral: bool,
    ) -> Bare {
        let mut anatomy = Anatomy::of(&self.data, profile, faces.head_ends(profile));
        let load = garments.iter().find(|g| g.kind == GarmentKind::Hand);
        anatomy.load = load.map(|garment| garment.thickness() / anatomy.unit);
        // From the heel to the ball of the foot there are 16 cm.
        let heel = garments.iter().find(|g| g.kind == GarmentKind::Shoes);
        let heel = heel.map_or(0.0, |garment| garment.fit.heel / 0.16);
        anatomy.heel = heel.clamp(0.0, 0.8).asin();
        let (pose, joints) = match neutral {
            true => {
                let (pose, _, joints) = anatomy.neutral(&self.data);
                (pose, joints)
            }
            false => match self.moment(profile, look) {
                None => anatomy.pose(&self.data, look.pose, profile),
                Some(seconds) => anatomy.at(&self.data, look.pose, profile, seconds),
            },
        };
        let posed: Vec<Vec3> = anatomy
            .points
            .iter()
            .zip(&pose)
            .map(|(&point, turn)| turn.point(point))
            .collect();

        let mut neck = Neck {
            positions: vec![[0.0; 3]; self.data.share.len()],
            share: self.data.share.clone(),
        };
        for (&v, point) in self.data.active.iter().zip(&posed) {
            neck.positions[v as usize] = point.map(|value| value as f32);
        }
        let (face, shift) =
            faces.generate_on(&neck, profile, look.expression, look.gaze, look.detail);
        let topology = faces.topology();
        let head = topology.points.iter();
        let head = head.map(|&v| face.positions[v as usize].map(f64::from));
        let body = posed[self.data.active.len()..].iter();
        let body = body.map(|&point| math::add(point, shift));
        Bare {
            points: head.chain(body).collect(),
            joints: joints.iter().map(|&at| math::add(at, shift)).collect(),
            anatomy,
            pose,
            face,
            shift,
        }
    }
}

/// What the clothes go over.
struct Bare {
    anatomy: Anatomy,
    pose: Vec<Transform>,
    face: Face,
    /// All points of the skin, in the pose.
    points: Vec<Vec3>,
    joints: Vec<Vec3>,
    /// How far the body moved to meet the neck.
    shift: Vec3,
}

#[cfg(test)]
mod tests {
    use super::*;
    use face_core::{Extra, Measure, Presentation};

    type Sunk = (usize, usize, f64);

    fn total(parts: impl IntoIterator<Item = Sunk>) -> Sunk {
        (parts.into_iter()).fold((0, 0, 0.0), |sum, part| {
            (sum.0 + part.0, sum.1 + part.1, sum.2.max(part.2))
        })
    }

    /// Trunk and legs as a closed surface. The skin next to a place says little
    /// about its side where a fold of skin is what is next to it.
    struct Trunk<'a> {
        points: &'a [Vec3],
        /// Triangles over every square centimeter, seen from the front.
        columns: std::collections::HashMap<[i32; 2], Vec<[u32; 3]>>,
    }

    impl<'a> Trunk<'a> {
        fn new(generator: &BodyGenerator, points: &'a [Vec3]) -> Self {
            let mut columns: std::collections::HashMap<_, Vec<_>> = Default::default();
            let places = &generator.data.places;
            for &triangle in &generator.triangles {
                if triangle.iter().any(|&v| places[v as usize][0] > 0.05) {
                    continue;
                }
                let ends = |axis: usize| {
                    let own = triangle.map(|v| (points[v as usize][axis] * 100.0).floor() as i32);
                    own.into_iter().min().unwrap_or(0)..=own.into_iter().max().unwrap_or(0)
                };
                for x in ends(0) {
                    for y in ends(1) {
                        columns.entry([x, y]).or_default().push(triangle);
                    }
                }
            }
            Self { points, columns }
        }

        /// Whether more surfaces that face ahead than back are before a place.
        fn holds(&self, place: Vec3) -> bool {
            let cell = [place[0], place[1]].map(|value| (value * 100.0).floor() as i32);
            let mut around = 0;
            for triangle in self.columns.get(&cell).into_iter().flatten() {
                let [a, b, c] = triangle.map(|v| math::sub(self.points[v as usize], place));
                let area = |p: Vec3, q: Vec3| p[0] * q[1] - p[1] * q[0];
                let shares = [area(b, c), area(c, a), area(a, b)];
                let all: f64 = shares.iter().sum();
                if shares.iter().all(|share| share * all > 0.0) {
                    let ahead = (shares[0] * a[2] + shares[1] * b[2] + shares[2] * c[2]) / all;
                    if ahead > 0.0 {
                        around += if all > 0.0 { 1 } else { -1 };
                    }
                }
            }
            around > 0
        }
    }

    /// Number of points of the cloth, how many are more than 2 mm under the
    /// skin of the arm or of the trunk and legs that they cover, and the
    /// deepest one (m), for every material. Sleeves may lie against the trunk.
    /// Then the same for the shoes, as in [`through`].
    fn sunk(
        generator: &BodyGenerator,
        faces: &FaceGenerator,
        profile: &Profile,
        look: Look,
    ) -> ([Sunk; 24], Sunk) {
        let (figure, points, normals) = generator.dressed(faces, profile, look, &[], false);
        let shoes = through(&figure.body);
        let trunk = Trunk::new(generator, &points);
        let cell = |p: Vec3| p.map(|value| (value / 0.03).floor() as i32);
        let mut cells: std::collections::HashMap<[i32; 3], Vec<usize>> = Default::default();
        for (v, &point) in points.iter().enumerate() {
            cells.entry(cell(point)).or_default().push(v);
        }
        let mut around: Vec<(i32, [i32; 3])> = (0..343)
            .map(|k| [k % 7 - 3, k / 7 % 7 - 3, k / 49 - 3])
            .map(|step| (step.map(i32::abs).into_iter().max().unwrap_or(0), step))
            .collect();
        around.sort_by_key(|(ring, _)| *ring);
        let mut parts = [(0, 0, 0.0f64); 24];
        for (v, surface) in figure.body.surface.iter().enumerate() {
            let cloth = [1.0, 2.0, 5.0, 6.0, 7.0].contains(&surface[0])
                || (12.0..=20.0).contains(&surface[0]);
            let point = figure.body.positions[v].map(f64::from);
            // The waistband is tight, and rolled inwards under the shirt.
            let waist =
                figure.body.uvs[v][1] > 0.97 && [2.0, 6.0, 7.0, 18.0, 19.0].contains(&surface[0]);
            if !cloth
                || waist
                || surface[2] <= -1.0
                || (figure.body.uvs[v][0] < 0.0 && figure.face.bust.above_collar(point) > -0.002)
            {
                continue;
            }
            let (count, under, deepest) = &mut parts[surface[0] as usize];
            *count += 1;
            let [x, y, z] = cell(point);
            let mut best = (f64::MAX, 0.0, 0);
            // Up to 9 cm away, until the next cells cannot have a nearer one.
            for &(ring, [i, j, k]) in &around {
                if best.0 < (f64::from(ring - 1) * 0.03).powi(2) {
                    break;
                }
                let near = [x + i, y + j, z + k];
                for &n in cells.get(&near).into_iter().flatten() {
                    let [skin, cloth] = [generator.data.places[n][0], figure.body.uvs[v][0]];
                    if (cloth > 0.07 && skin < 0.0) || (cloth < 0.0 && skin > 0.05) {
                        continue;
                    }
                    let way = math::sub(point, points[n]);
                    let distance = math::dot(way, way);
                    if distance < best.0 {
                        best = (distance, math::dot(way, normals[n].map(f64::from)), n);
                    }
                }
            }
            // Farther than a thumb, only what is before the place tells.
            if best.0 < f64::MAX && best.0.sqrt() > 0.01 && figure.body.uvs[v][0] < 0.0 {
                // Behind a bent knee the skin itself goes into the leg, and
                // there is no place for cloth.
                let normal = normals[best.2].map(f64::from);
                let over = math::add(points[best.2], math::scale(normal, 0.002));
                let buried = trunk.holds(over);
                let inside = trunk.holds(point) && !buried;
                best.1 = best.0.sqrt() * if inside { -1.0 } else { 1.0 };
            }
            if best.1 < -0.002 {
                *under += 1;
                *deepest = deepest.max(-best.1);
            }
        }
        (parts, shoes)
    }

    /// Number of points of the shoes, how many of them come out of the trousers
    /// by more than 1 mm, and the farthest one (m).
    fn through(body: &Mesh) -> (usize, usize, f64) {
        let cell = |p: Vec3| p.map(|value| (value / 0.02).floor() as i32);
        // The cuffs of joggers go into the shoes.
        let cloth = |v: &usize| [6.0, 7.0].contains(&body.surface[*v][0]);
        let mut cells: std::collections::HashMap<[i32; 3], Vec<usize>> = Default::default();
        for v in (0..body.positions.len()).filter(cloth) {
            // Not the thighs, which a raised foot comes near to.
            if body.uvs[v][1] < 0.35 {
                let point = body.positions[v].map(f64::from);
                cells.entry(cell(point)).or_default().push(v);
            }
        }
        let (mut count, mut out, mut farthest) = (0, 0, 0.0f64);
        for (v, surface) in body.surface.iter().enumerate() {
            if ![8.0, 9.0, 21.0, 22.0].contains(&surface[0]) {
                continue;
            }
            count += 1;
            let point = body.positions[v].map(f64::from);
            let [x, y, z] = cell(point);
            let mut best = (f64::MAX, 0.0, 0.0);
            for i in 0..27 {
                let near = [x + i % 3 - 1, y + i / 3 % 3 - 1, z + i / 9 - 1];
                for &n in cells.get(&near).into_iter().flatten() {
                    let way = math::sub(point, body.positions[n].map(f64::from));
                    let distance = math::dot(way, way);
                    if distance < best.0 {
                        let out = math::dot(way, body.normals[n].map(f64::from));
                        best = (distance, out, body.uvs[n][1] - body.surface[n][1]);
                    }
                }
            }
            // Straight out, not past the hem, which is turned in.
            if best.1 > 0.001 && best.1 > 0.7 * best.0.sqrt() && best.2 > 0.015 {
                out += 1;
                farthest = farthest.max(best.1);
            }
        }
        (count, out, farthest)
    }

    struct Build {
        /// Height (m) from the soles to the top of the head.
        height: f64,
        /// How many heads that is.
        heads: f64,
        /// Body mass index (kg/m²).
        mass: f64,
        /// Breadth of the shoulders over the deltoids (m).
        shoulders: f64,
    }

    fn build(bodies: &BodyGenerator, faces: &FaceGenerator, profile: &Profile) -> Build {
        let look = Look {
            expression: Expression::Neutral,
            gaze: Gaze::Ahead,
            clothes: Clothes::Kit,
            pose: Pose::Standing,
            moment: None,
            turn: 0,
            bust: false,
            detail: Detail::Reduced,
        };
        let skin = &faces.topology().parts.skin;
        let skin = &faces.topology().indices[skin.start as usize..skin.end as usize];
        let Bare {
            anatomy,
            face,
            points,
            ..
        } = bodies.bare(faces, profile, look, &[], false);
        let base = points[bodies.triangles[0][0] as usize];
        let volume = bodies.triangles.iter().map(|triangle| {
            let [a, b, c] = triangle.map(|v| math::sub(points[v as usize], base));
            math::dot(a, math::cross(b, c)) / 6.0
        });
        // A person weighs about as much as the water in the same space.
        let mass = volume.sum::<f64>() * anatomy.unit.powi(3) * 1000.0;
        let top = skin.iter().map(|&v| face.positions[v as usize][1]);
        let top = f64::from(top.fold(f32::MIN, f32::max));
        let sole = points.iter().map(|p| p[1]).fold(f64::MAX, f64::min);
        let stated = f64::from(profile.physique().get(Measure::Height)) / 100.0;
        let across = (points.iter().zip(&bodies.data.places))
            .filter(|(_, [_, height])| (1.32..1.42).contains(height))
            .map(|(point, _)| point[0]);
        let ends = across.fold((f64::MAX, f64::MIN), |(low, high), x| {
            (low.min(x), high.max(x))
        });
        Build {
            height: (top - sole) * anatomy.unit,
            heads: stated / ((top - face.landmarks[8][1]) * anatomy.unit),
            mass: mass / (stated * stated),
            shoulders: (ends.1 - ends.0) * anatomy.unit,
        }
    }

    #[test]
    #[ignore = "prints the figures that the levels of weight come from"]
    fn weigh() {
        let faces = FaceGenerator::new();
        let bodies = BodyGenerator::new(&faces);
        std::thread::scope(|scope| {
            for part in 0..5 {
                let (faces, bodies) = (&faces, &bodies);
                scope.spawn(move || {
                    let ages = [6, 8, 10, 12, 14, 16, 18, 35, 60, 80];
                    for age in ages.into_iter().skip(part).step_by(5) {
                        for kind in [Presentation::Masculine, Presentation::Feminine] {
                            let profile = Profile::citizen(7, age, kind);
                            let usual = profile.usual_height().round() as u8;
                            let muscle = 50.0 - 14.0 * ((f64::from(age) - 45.0) / 35.0).clamp(0.0, 1.0);
                            let body = (profile.physique())
                                .with(Measure::Height, usual)
                                .with(Measure::Muscle, muscle as u8)
                                .with(Measure::Shoulders, 50)
                                .with(Measure::Waist, 50)
                                .with(Measure::Legs, 50);
                            let own = [0, 25, 50, 75, 100].map(|weight| {
                                let body = body.with(Measure::Weight, weight);
                                build(bodies, faces, &profile.with_physique(body))
                            });
                            println!(
                                "{age} {kind:?} {usual} cm: {:.3} m, {:.2} heads, shoulders {:.3?}, mass {:.1?}",
                                own[2].height,
                                own[2].heads,
                                own.each_ref().map(|own| own.shoulders),
                                own.each_ref().map(|own| own.mass),
                            );
                        }
                    }
                });
            }
        });
    }

    /// Proportions and body mass index of new players, against ANSUR II and
    /// professional football players (Petri et al. 2024).
    #[test]
    fn players_have_the_proportions_of_athletes() {
        let faces = FaceGenerator::new();
        let bodies = BodyGenerator::new(&faces);
        let measure = |seed: u32| {
            let kind = [Presentation::Masculine, Presentation::Feminine][seed as usize % 2];
            let profile = Profile::new(seed * 13 + 5, 18 + (seed % 18) as u8, kind);
            let own = build(&bodies, &faces, &profile);
            [own.heads, own.mass]
        };
        let players: Vec<[f64; 2]> = std::thread::scope(|scope| {
            let threads: Vec<_> = (0..4)
                .map(|part| {
                    let seeds = (0..120).filter(move |seed| seed / 2 % 4 == part);
                    let measure = &measure;
                    scope.spawn(move || seeds.map(|seed| (seed, measure(seed))).collect::<Vec<_>>())
                })
                .collect();
            let mut all: Vec<_> = (threads.into_iter())
                .flat_map(|thread| thread.join().unwrap())
                .collect();
            all.sort_by_key(|(seed, _)| *seed);
            all.into_iter().map(|(_, player)| player).collect()
        });
        let mut faults = Vec::new();
        for (sex, (heads, index)) in [([7.4, 7.8], [22.6, 24.0]), ([7.1, 7.7], [21.1, 22.5])]
            .into_iter()
            .enumerate()
        {
            let mean = |k: usize| {
                let own = players.iter().skip(sex).step_by(2).map(|player| player[k]);
                let values: Vec<f64> = own.collect();
                let mean = values.iter().sum::<f64>() / values.len() as f64;
                let spread = values
                    .iter()
                    .map(|value| (value - mean).powi(2))
                    .sum::<f64>();
                let most = values.iter().copied().fold(0.0, f64::max);
                let least = values.iter().copied().fold(f64::MAX, f64::min);
                let deviation = (spread / values.len() as f64).sqrt();
                println!("{sex} {k}: {mean:.2} +- {deviation:.2}, {least:.2} to {most:.2}");
                (mean, most)
            };
            let ((many, most), (mass, _)) = (mean(0), mean(1));
            for (value, [low, high]) in [(many, heads), (most, [0.0, 8.3]), (mass, index)] {
                if !(low..high).contains(&value) {
                    faults.push(value);
                }
            }
        }
        assert!(faults.is_empty(), "{faults:?}");
    }

    /// Height against what the code says, and body mass index of adults against
    /// the survey that they come from (INE 2023).
    #[test]
    fn citizens_measure_and_weigh_as_people_do() {
        let faces = FaceGenerator::new();
        let bodies = BodyGenerator::new(&faces);
        let kinds = [Presentation::Masculine, Presentation::Feminine];
        let mut people = Vec::new();
        for seed in 0..32u32 {
            for age in [30, 40, 50, 60, 70] {
                let seed = seed * 97 + u32::from(age) * 1009;
                people.extend(kinds.map(|kind| Profile::citizen(seed, age, kind)));
            }
        }
        for age in 6..18 {
            people.extend(kinds.map(|kind| Profile::citizen(u32::from(age) * 5, age, kind)));
        }
        let built: Vec<(Profile, Build)> = std::thread::scope(|scope| {
            let threads: Vec<_> = (people.chunks(people.len().div_ceil(6)))
                .map(|people| {
                    let one = |&profile: &Profile| (profile, build(&bodies, &faces, &profile));
                    scope.spawn(move || people.iter().map(one).collect::<Vec<_>>())
                })
                .collect();
            let parts = threads.into_iter().map(|thread| thread.join().unwrap());
            parts.flatten().collect()
        });
        let mean = |values: Vec<f64>| values.iter().sum::<f64>() / values.len() as f64;
        for (kind, wanted) in kinds.into_iter().zip([26.5, 25.3]) {
            let own = |minor: bool| {
                let own = built.iter();
                own.filter(move |(p, _)| p.presentation() == kind && p.is_minor() == minor)
            };
            let short = |minor: bool| {
                let stated = |p: &Profile| f64::from(p.physique().get(Measure::Height)) / 100.0;
                mean(own(minor).map(|(p, own)| stated(p) - own.height).collect())
            };
            let mass = mean(own(false).map(|(_, own)| own.mass).collect());
            let [adults, minors] = [false, true].map(short);
            println!("{kind:?}: {mass:.2} kg/m2, {adults:.4} and {minors:.4} m shorter");
            assert!((mass - wanted).abs() < 0.7, "{kind:?}: {mass:.2} kg/m2");
            assert!(
                adults.abs() < 0.015 && minors.abs() < 0.015,
                "{adults} {minors}"
            );
        }
    }

    /// Children and old people in all clothes, and every uniform.
    #[test]
    fn clothes_stay_outside_of_all_citizens() {
        let faces = FaceGenerator::new();
        let bodies = BodyGenerator::new(&faces);
        let mut cases = Vec::new();
        let kinds = [Presentation::Masculine, Presentation::Feminine];
        for (row, age) in [6, 7, 9, 11, 13, 15, 78].into_iter().enumerate() {
            for bottom in 1..8u8 {
                let turn = row + usize::from(bottom);
                let person = Profile::citizen(turn as u32 * 13 + 1, age, kinds[turn % 2])
                    .with_extra(Extra::StreetTop, (turn % 6 + 1) as u8)
                    .with_extra(Extra::StreetBottom, bottom);
                let pose = match turn % 4 {
                    0 => Pose::ALL[turn % Pose::ALL.len()],
                    _ => Pose::Standing,
                };
                cases.push((person, Clothes::Street, pose));
            }
        }
        for trade in 1..Extra::Trade.count() {
            let seed = u32::from(trade);
            let person = Profile::citizen(seed * 7, 35, kinds[usize::from(trade % 2)]);
            cases.push((person.working_as(trade), Clothes::Street, Pose::Standing));
        }
        let results = measured(&bodies, &faces, &cases);
        for ((profile, _, pose), result) in cases.iter().zip(&results) {
            let (count, under, deepest) = total(result.0);
            if under * 2000 > count {
                println!("{} {profile}: {under} of {count}, {deepest:.4}", pose.key());
            }
        }
        let parts = [
            total(results.iter().map(|r| total(r.0))),
            total(results.iter().map(|r| r.1)),
        ];
        for ((count, wrong, _), name) in parts.into_iter().zip(["cloth", "shoes"]) {
            let share = wrong as f64 / count as f64;
            println!("{name}: {wrong} of {count}, {:.4} %", share * 100.0);
            assert!(share < 0.0005, "{name}: {wrong} of {count} points");
        }
    }

    fn measured(
        bodies: &BodyGenerator,
        faces: &FaceGenerator,
        cases: &[(Profile, Clothes, Pose)],
    ) -> Vec<([Sunk; 24], Sunk)> {
        std::thread::scope(|scope| {
            let parts = cases.chunks(cases.len().div_ceil(6)).map(|cases| {
                scope.spawn(move || {
                    let one = |&(ref profile, clothes, pose): &(Profile, Clothes, Pose)| {
                        let look = Look {
                            expression: Expression::of(profile),
                            gaze: Gaze::of(profile),
                            clothes,
                            pose,
                            moment: None,
                            turn: 0,
                            bust: false,
                            detail: Detail::Full,
                        };
                        sunk(bodies, faces, profile, look)
                    };
                    cases.iter().map(one).collect::<Vec<_>>()
                })
            });
            let parts: Vec<_> = parts.collect();
            (parts.into_iter())
                .flat_map(|part| part.join().expect("no panic"))
                .collect()
        })
    }

    /// Every top and bottom in every pose, on a light and on a heavy player, and
    /// the match kit.
    #[test]
    fn all_garments_stay_outside_in_every_pose() {
        let faces = FaceGenerator::new();
        let bodies = BodyGenerator::new(&faces);
        let mut cases = Vec::new();
        for (row, pose) in Pose::ALL.into_iter().enumerate() {
            for (seed, kind) in [(0, Presentation::Masculine), (1, Presentation::Feminine)] {
                let profile = Profile::new(row as u32 * 17 + seed, 24, kind);
                cases.push((profile, Clothes::Kit, pose));
            }
            for bottom in 1..8u8 {
                for (turn, weight) in [(0, 0.0), (3, 1.0)] {
                    let top = (usize::from(bottom) + row + turn) % 6 + 1;
                    let kind = [Presentation::Feminine, Presentation::Masculine]
                        [usize::from(bottom < 6) * (turn + row) % 2];
                    let seed = (row * 31 + usize::from(bottom) * 7 + turn) as u32;
                    let profile = Profile::new(seed, 26, kind)
                        .with_extra(Extra::StreetTop, top as u8)
                        .with_extra(Extra::StreetBottom, bottom);
                    let range = Measure::Weight.range();
                    let [low, high] = [*range.start(), *range.end()].map(f64::from);
                    let body = profile.physique();
                    let own = f64::from(body.get(Measure::Weight));
                    // Halfway from the own weight to the ends.
                    let weight = (own + low + (high - low) * weight) / 2.0;
                    let body = body.with(Measure::Weight, weight as _);
                    cases.push((profile.with_physique(body), Clothes::Street, pose));
                }
            }
        }
        let results = measured(&bodies, &faces, &cases);
        let mut faults = Vec::new();
        for pose in Pose::ALL {
            let own = || {
                cases
                    .iter()
                    .zip(&results)
                    .filter(|(case, _)| case.2 == pose)
            };
            for material in 0..24 {
                let (count, under, deepest) = total(own().map(|(_, r)| r.0[material]));
                if count == 0 {
                    continue;
                }
                let share = under as f64 / count as f64 * 100.0;
                println!(
                    "{:>12} {material:>2}: {share:.4} %, {:.1} mm",
                    pose.key(),
                    deepest * 1000.0
                );
                if share >= 0.05 {
                    faults.push((pose.key(), material, share));
                }
            }
            let (count, out, farthest) = total(own().map(|(_, r)| r.1));
            let share = out as f64 / count as f64 * 100.0;
            println!(
                "{:>12} shoes: {share:.4} %, {:.1} mm",
                pose.key(),
                farthest * 1000.0
            );
            if share >= 0.05 {
                faults.push((pose.key(), 99, share));
            }
        }
        assert!(faults.is_empty(), "{faults:?}");
    }

    #[test]
    fn clothes_stay_outside_of_all_builds_and_poses() {
        let faces = FaceGenerator::new();
        let bodies = BodyGenerator::new(&faces);
        let mut cases = Vec::new();
        for (number, measure) in Measure::ALL.into_iter().enumerate() {
            let [low, high] = [measure.range().start(), measure.range().end()].map(|v| *v);
            for (end, value) in [low, high].into_iter().enumerate() {
                let kind = [Presentation::Masculine, Presentation::Feminine][(number + end) % 2];
                let profile = Profile::new(number as u32 * 7 + end as u32, 28, kind);
                let body = profile.physique().with(measure, value);
                for clothes in Clothes::ALL {
                    let pose = Pose::ALL[cases.len() % Pose::ALL.len()];
                    cases.push((profile.with_physique(body), clothes, pose));
                }
            }
        }
        let results = measured(&bodies, &faces, &cases);
        let results: Vec<[Sunk; 2]> = (results.into_iter())
            .map(|(cloth, shoes)| [total(cloth), shoes])
            .collect();
        for ((profile, clothes, pose), result) in cases.iter().zip(&results) {
            println!("{} {} {profile}: {result:?}", clothes.key(), pose.key());
        }
        for (part, name) in ["cloth inside of the body", "shoes through the trousers"]
            .into_iter()
            .enumerate()
        {
            let count: usize = results.iter().map(|r| r[part].0).sum();
            let wrong: usize = results.iter().map(|r| r[part].1).sum();
            let share = wrong as f64 / count as f64;
            println!("{name}: {wrong} of {count}, {:.4} %", share * 100.0);
            assert!(share < 0.0005, "{name}: {wrong} of {count} points");
        }
    }
}
