//! Moves for the bodies: how they stand, walk, run, talk and cheer.
//!
//! Those of [`Motion::USUAL`] are built here, and the others were recorded: see
//! `captures.rs`. Steps are built from the feet up: a foot on the
//! ground stays where it is, or goes back as fast as the player goes ahead, and
//! hips, knees and ankles follow from there. So steps fit everybody, whatever
//! the length of the legs, and feet neither slide nor sink.

use std::f64::consts::TAU;

use face_core::{Presentation, Profile, Randomizer, hash_seed};

use crate::data::joint;
use crate::math::{
    Transform, Vec3, add, cross, dot, length, normalize, scale, smoothstep, sub, times, turn_about,
    turn_around, turned,
};
use crate::{Figure, GarmentKind, Prop, Rig};

mod captures;
mod holding;

use holding::Marks;

type Turn = [f64; 4];

const STILL: Turn = [0.0, 0.0, 0.0, 1.0];
const EYES: [usize; 2] = [6, 7];
const CLAVICLES: [usize; 2] = [8, 32];
/// Gravity (m/s²).
const GRAVITY: f64 = 9.81;

macro_rules! motions {
    ($($(#[$text:meta])* $name:ident = $key:literal,)*) => {
        /// What a figure does.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum Motion {
            $($(#[$text])* $name,)*
        }

        impl Motion {
            pub const ALL: [Self; [$($key),*].len()] = [$(Self::$name),*];

            /// Stable textual key.
            pub const fn key(self) -> &'static str {
                match self {
                    $(Self::$name => $key,)*
                }
            }
        }
    };
}

motions! {
    /// Stands, breathes and looks around.
    Idle = "idle",
    Walk = "walk",
    Run = "run",
    Sprint = "sprint",
    /// Stands and talks with both hands.
    Talk = "talk",
    /// Greets with the right hand.
    Wave = "wave",
    /// Hops with both arms up.
    Celebrate = "celebrate",
    /// Jumps once and lands.
    Jump = "jump",
    /// Walks with time to spare.
    Stroll = "stroll",
    /// Walks slowly.
    Amble = "amble",
    /// Walks fast.
    Hurry = "hurry",
    /// Walks full of confidence.
    Strut = "strut",
    /// Walks with a leg that hurts.
    Limp = "limp",
    /// Walks after a few drinks.
    Stagger = "stagger",
    /// Runs slowly.
    Jog = "jog",
    /// Stands and has to wait.
    Wait = "wait",
    /// Looks to both sides.
    LookAround = "look-around",
    /// Stands and is nervous.
    Fidget = "fidget",
    /// Stretches the arms.
    Stretch = "stretch",
    Yawn = "yawn",
    Cough = "cough",
    ScratchHead = "scratch-head",
    TouchHair = "touch-hair",
    /// Brushes the clothes with the hands.
    DustOff = "dust-off",
    /// Stays squatting.
    Crouch = "crouch",
    /// Talks at ease.
    Chat = "chat",
    /// Talks excitedly.
    Argue = "argue",
    /// Stands and listens to somebody.
    Listen = "listen",
    /// Says yes with the head.
    Nod = "nod",
    /// Says no with the head.
    Refuse = "refuse",
    Shrug = "shrug",
    /// Laughs out loud.
    Laugh = "laugh",
    /// Thinks something over.
    Think = "think",
    /// Points out the way with the right hand.
    ShowWay = "show-way",
    /// Asks somebody to calm down.
    CalmDown = "calm-down",
    Clap = "clap",
    /// Knocks on a door.
    Knock = "knock",
    /// Sits on a chair, which the program has to put there: see
    /// [`Clip::seat`].
    Sit = "sit",
    /// Sits and looks around.
    SitLook = "sit-look",
    /// Writes on a phone.
    Text = "text",
    /// Talks on a phone.
    Call = "call",
    /// Takes a picture with a phone.
    Photo = "photo",
    /// Drinks from a cup.
    Drink = "drink",
    /// Writes something down.
    Note = "note",
    /// Begins to walk.
    WalkStart = "walk-start",
    /// Walks, and stops.
    WalkStop = "walk-stop",
    RunStart = "run-start",
    RunStop = "run-stop",
    WalkToRun = "walk-to-run",
    RunToWalk = "run-to-walk",
    /// Goes over a fence with one hand on it.
    VaultFence = "vault-fence",
    /// Jumps far while running.
    Leap = "leap",
    ClimbWall = "climb-wall",
    /// Lets go of a wall.
    ClimbDown = "climb-down",
    JumpDown = "jump-down",
    /// Rolls over the ground.
    Roll = "roll",
    /// Throws the whole body on the ground.
    DropProne = "drop-prone",
    /// Runs under something.
    DuckUnder = "duck-under",
    /// Goes on with bent knees.
    Sneak = "sneak",
    Crawl = "crawl",
    /// Hits with the right fist, ahead.
    Cross = "cross",
    /// Waits with both fists up.
    Guard = "guard",
    /// Hits with the left fist, ahead.
    Jab = "jab",
    Hook = "hook",
    Uppercut = "uppercut",
    /// Hits three times.
    Combo = "combo",
    Elbow = "elbow",
    Knee = "knee",
    FrontKick = "front-kick",
    SideKick = "side-kick",
    RoundKick = "round-kick",
    /// Pushes somebody with both hands.
    Shove = "shove",
    BlockHigh = "block-high",
    BlockLow = "block-low",
    CoverHead = "cover-head",
    DodgeBack = "dodge-back",
    DodgeAside = "dodge-aside",
    Duck = "duck",
    /// Gets out of the hands of somebody.
    BreakFree = "break-free",
    /// Takes hold of somebody and pulls.
    GrabPull = "grab-pull",
    Grapple = "grapple",
    /// Stands in front of somebody.
    ShieldOther = "shield-other",
    /// Is hit in the face.
    HitFace = "hit-face",
    /// Is hit in the belly.
    HitBody = "hit-body",
    /// Is pushed, and does not fall.
    Reel = "reel",
    FallBack = "fall-back",
    FallFront = "fall-front",
    /// Gets up from the back.
    RiseBack = "rise-back",
    /// Gets up from the belly.
    RiseFront = "rise-front",
    DrawGun = "draw-gun",
    Aim = "aim",
    Shoot = "shoot",
    Reload = "reload",
    HolsterGun = "holster-gun",
    /// Looks around a corner with a pistol.
    PeekCover = "peek-cover",
    DrawBat = "draw-bat",
    BatGuard = "bat-guard",
    BatSwing = "bat-swing",
    BatChop = "bat-chop",
    BatBlock = "bat-block",
    /// Comes too near to somebody.
    FaceOff = "face-off",
    PointFinger = "point-finger",
    HandsUp = "hands-up",
    /// Puts handcuffs on somebody.
    Handcuff = "handcuff",
    BeCuffed = "be-cuffed",
}

impl Motion {
    /// Those that everybody needs, each with an own way to do them.
    pub const USUAL: [Self; 8] = [
        Self::Idle,
        Self::Walk,
        Self::Run,
        Self::Sprint,
        Self::Talk,
        Self::Wave,
        Self::Celebrate,
        Self::Jump,
    ];

    /// Whether it goes on from its end to its beginning.
    pub const fn repeats(self) -> bool {
        !matches!(self, Self::Jump) && !self.is_change() && !self.is_action()
    }

    /// Whether it goes over from one of [`Self::USUAL`] to another one.
    pub const fn is_change(self) -> bool {
        self.ends().is_some()
    }

    /// The moves before and after a change.
    pub const fn ends(self) -> Option<[Self; 2]> {
        Some(match self {
            Self::WalkStart => [Self::Idle, Self::Walk],
            Self::WalkStop => [Self::Walk, Self::Idle],
            Self::RunStart => [Self::Idle, Self::Run],
            Self::RunStop => [Self::Run, Self::Idle],
            Self::WalkToRun => [Self::Walk, Self::Run],
            Self::RunToWalk => [Self::Run, Self::Walk],
            _ => return None,
        })
    }

    /// Whether it is something that is done once, as to jump, to hit or to fall.
    pub const fn is_action(self) -> bool {
        self as usize >= Self::VaultFence as usize
    }

    /// Whether the head and the arms go where something is that they use.
    const fn uses_hands(self) -> bool {
        matches!(
            self,
            Self::Text | Self::Call | Self::Photo | Self::Drink | Self::Note
        )
    }

    /// Whether only adults do it: fights, weapons and arrests.
    pub const fn for_adults(self) -> bool {
        self as usize >= Self::Cross as usize
    }

    /// Whether it was recorded. The others are built for every body.
    pub const fn is_captured(self) -> bool {
        self as usize >= Self::USUAL.len()
    }

    /// Whether somebody sits, and needs a chair.
    pub const fn sits(self) -> bool {
        matches!(self, Self::Sit | Self::SitLook)
    }

    /// The move of a figure from [`crate::BodyGenerator::rigged`]. Everybody
    /// has an own way to move, which the seed and the age decide.
    pub fn clip(self, figure: &Figure, rig: &Rig, profile: &Profile) -> Clip {
        let body = Body::new(figure, rig, profile, self);
        let seat = self.sits().then(|| body.under_thighs(rig));
        let mut clip = match self {
            Self::Walk | Self::Run | Self::Sprint => body.steps(self),
            Self::Idle => body.stands(8.0, |_, _| {}),
            Self::Talk => body.talks(),
            Self::Wave => body.waves(),
            Self::Celebrate => body.celebrates(),
            Self::Jump => body.jumps(),
            _ => body.plays(self),
        };
        clip.motion = self;
        // As high as the thighs are at their lowest.
        clip.seat = seat.map(|deep| {
            let hips = clip.frames.iter().map(|frame| {
                let places = frame.places(rig);
                joint::LEGS.map(|leg| places[leg[0]][1])
            });
            let low = hips.flatten().fold(f64::MAX, f64::min);
            (low - deep - figure.ground) * figure.scale
        });
        clip.speed *= figure.scale;
        if let Some(partner) = &mut clip.partner {
            partner.place = partner.place.map(|own| own * figure.scale);
        }
        if let Some(obstacle) = &mut clip.obstacle {
            obstacle.place = scale(obstacle.place, figure.scale);
            obstacle.size = scale(obstacle.size, figure.scale);
        }
        clip.joins = self.ends().map(|[before, after]| {
            let last = clip.frames.len() - 2;
            [(before, 0), (after, last)].map(|(motion, k)| {
                let own = &clip.frames[k..k + 2];
                motion.clip(figure, rig, profile).like(rig, own)
            })
        });
        clip
    }
}

/// A move, as moments at the same distance in time from the first to the last
/// one. Those that repeat end as they begin.
#[derive(Clone, Debug)]
pub struct Clip {
    pub motion: Motion,
    pub seconds: f64,
    /// How fast (m/s) the ground goes back under the feet: figures stay in
    /// their place, and the program moves them ahead this fast. What does not
    /// repeat has 0 here and goes as in [`ClipFrame::gone`].
    pub speed: f64,
    /// Height (m) of the chair that somebody sits on, under the hips.
    pub seat: Option<f64>,
    /// What the figure uses.
    pub props: Vec<Held>,
    /// When (s) it hits something.
    pub hits: Vec<f64>,
    /// Somebody else who does the other half of it.
    pub partner: Option<Partner>,
    /// What the program has to put there.
    pub obstacle: Option<Obstacle>,
    /// For [`Motion::ends`]: the moments (s) of the moves before and after it
    /// that look the most like its beginning and its end.
    pub joins: Option<[f64; 2]>,
    pub frames: Vec<ClipFrame>,
}

/// A thing in a hand or on the hips.
#[derive(Clone, Debug)]
pub struct Held {
    pub prop: Prop,
    /// Joint of the rig that it goes with.
    pub joint: usize,
    /// When (s) it is there.
    pub from: f64,
    pub to: f64,
    /// Place and turn for every moment, seen from the joint and turned with it.
    /// In the units of the rig; things have the size of their pieces in meters.
    pub poses: Vec<(Vec3, [f64; 4])>,
}

/// Where somebody else has to be for both to meet.
#[derive(Clone, Copy, Debug)]
pub struct Partner {
    pub motion: Motion,
    /// To the left and ahead of the figure at the beginning (m).
    pub place: [f64; 2],
    /// How far they are turned to the left (radians).
    pub turn: f64,
    /// How much later they begin (s).
    pub later: f64,
}

/// Something to jump over, to climb or to stand behind.
#[derive(Clone, Copy, Debug)]
pub struct Obstacle {
    /// "fence", "wall" or "platform".
    pub kind: &'static str,
    /// The middle of it on the ground, to the left, up and ahead of the figure
    /// at the beginning (m).
    pub place: Vec3,
    pub turn: [f64; 4],
    /// From side to side, height and depth (m).
    pub size: Vec3,
}

impl Clip {
    /// One that only moves the figure.
    fn plain(seconds: f64, speed: f64, frames: Vec<ClipFrame>) -> Self {
        Self {
            motion: Motion::Idle,
            seconds,
            speed,
            seat: None,
            props: Vec::new(),
            hits: Vec::new(),
            partner: None,
            obstacle: None,
            joins: None,
            frames,
        }
    }

    /// The moment (s) that looks the most like two others that follow each
    /// other, with bones that go the same way.
    fn like(&self, rig: &Rig, own: &[ClipFrame]) -> f64 {
        let seen = |frame: &ClipFrame| -> Vec<Vec3> {
            let places = frame.places(rig);
            let hips = places[0];
            // Fingers do not matter.
            let is_finger = |joint: usize| {
                (joint::ARMS.iter()).any(|arm| (arm[2] + 1..=arm[2] + 20).contains(&joint))
            };
            let own = (0..places.len()).filter(|&joint| !is_finger(joint));
            own.map(|joint| sub(places[joint], hips)).collect()
        };
        let [first, second] = [seen(&own[0]), seen(&own[1])];
        let all: Vec<_> = self.frames.iter().map(seen).collect();
        let apart = |pair: &[Vec<Vec3>]| -> f64 {
            let own = first.iter().zip(&second).zip(pair[0].iter().zip(&pair[1]));
            own.map(|((a, b), (c, d))| {
                let place = length(sub(*a, *c));
                let way = length(sub(sub(*b, *a), sub(*d, *c)));
                place * place + 4.0 * way * way
            })
            .sum()
        };
        let near = all.windows(2).map(apart).enumerate();
        let near = near.min_by(|a, b| a.1.total_cmp(&b.1));
        near.map_or(0, |(k, _)| k) as f64 / FRAMES_PER_SECOND
    }
}

/// One moment of a move.
#[derive(Clone, Debug)]
pub struct ClipFrame {
    /// Place of the hips, the first joint, as in [`Rig::joints`].
    pub hips: Vec3,
    /// Turn of the joints since the pose of the rig, seen from outside
    /// (quaternion x, y, z, w).
    pub turns: Vec<Turn>,
    pub mimic: Mimic,
    /// How far the whole figure has gone to the left and ahead since the
    /// beginning, in the same units. The hips and all the rest are seen from
    /// there.
    pub gone: [f64; 2],
}

/// What the face does, from 0 to 1.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Mimic {
    pub blink: f64,
    pub jaw: f64,
    pub pucker: f64,
    pub smile: f64,
    pub brows: f64,
    pub brows_down: f64,
    pub squint: f64,
    pub wide: f64,
    pub upper_lip: f64,
    pub lower_lip: f64,
}

impl ClipFrame {
    /// Where the joints are.
    pub fn places(&self, rig: &Rig) -> Vec<Vec3> {
        let mut places = vec![self.hips; rig.joints.len()];
        for (joint, parent) in rig.parents.iter().enumerate() {
            if let Some(parent) = *parent {
                let bone = sub(rig.joints[joint], rig.joints[parent]);
                places[joint] = add(places[parent], turned(self.turns[parent], bone));
            }
        }
        places
    }

    /// Turn of a joint against the one above it, as skeletons store them.
    pub fn against_parent(&self, rig: &Rig, joint: usize) -> Turn {
        match rig.parents[joint] {
            Some(parent) => times(
                crate::math::conjugate(self.turns[parent]),
                self.turns[joint],
            ),
            None => self.turns[joint],
        }
    }
}

/// Moments per second.
pub const FRAMES_PER_SECOND: f64 = 30.0;

/// Three axes at right angles, the first one as given.
fn axes(first: Vec3, near_second: Vec3) -> [Vec3; 3] {
    let first = normalize(first);
    let third = normalize(cross(first, near_second));
    [first, cross(third, first), third]
}

/// The turn that takes one frame to another one.
fn between(from: [Vec3; 3], to: [Vec3; 3]) -> Turn {
    let row = |r: usize| {
        let column = |c: usize| (0..3).map(|k| to[k][r] * from[k][c]).sum::<f64>();
        [column(0), column(1), column(2), 0.0]
    };
    unit(Transform([row(0), row(1), row(2)]).turn())
}

fn unit(turn: Turn) -> Turn {
    let size = turn.iter().map(|k| k * k).sum::<f64>().sqrt();
    turn.map(|k| k / size)
}

/// A part of the way from one turn to another.
fn mixed(a: Turn, b: Turn, share: f64) -> Turn {
    let same: f64 = (0..4).map(|k| a[k] * b[k]).sum();
    let side = if same < 0.0 { -1.0 } else { 1.0 };
    unit([0, 1, 2, 3].map(|k| a[k] * (1.0 - share) + b[k] * share * side))
}

/// Turn to the left, then ahead, then towards the right side (degrees), seen by
/// the figure.
fn leaning([left, ahead, right]: [f64; 3]) -> Turn {
    let [left, ahead, right] = [left, ahead, right].map(f64::to_radians);
    times(
        turn_around(1, left),
        times(turn_around(0, ahead), turn_around(2, right)),
    )
}

/// Slope at the middle one of three knots, never past them.
fn slope([a, b, c]: [[f64; 2]; 3]) -> f64 {
    let (before, after) = (b[0] - a[0], c[0] - b[0]);
    let (rise, next) = ((b[1] - a[1]) / before, (c[1] - b[1]) / after);
    if rise * next <= 0.0 {
        return 0.0;
    }
    let (p, q) = (2.0 * after + before, after + 2.0 * before);
    (p + q) / (p / rise + q / next)
}

/// Cubic between two values with their slopes.
fn cubic([a, b]: [f64; 2], [da, db]: [f64; 2], span: f64, t: f64) -> f64 {
    let (t2, t3) = (t * t, t * t * t);
    a * (2.0 * t3 - 3.0 * t2 + 1.0)
        + da * span * (t3 - 2.0 * t2 + t)
        + b * (3.0 * t2 - 2.0 * t3)
        + db * span * (t3 - t2)
}

/// Smooth curve through moments (0 to 1) and values, over and over. It never
/// goes past the values.
fn around(keys: &[[f64; 2]], at: f64) -> f64 {
    let at = at.rem_euclid(1.0);
    let count = keys.len() as isize;
    let key = |k: isize| {
        let [time, value] = keys[k.rem_euclid(count) as usize];
        [time + k.div_euclid(count) as f64, value]
    };
    let next = keys.partition_point(|[time, _]| *time <= at) as isize;
    let [a, b] = [key(next - 1), key(next)];
    let slopes = [slope([key(next - 2), a, b]), slope([a, b, key(next + 1)])];
    let span = b[0] - a[0];
    cubic([a[1], b[1]], slopes, span, (at - a[0]) / span)
}

/// The same once, still before the first and after the last one.
fn along(keys: &[[f64; 2]], at: f64) -> f64 {
    let last = keys.len() - 1;
    let next = keys.partition_point(|[time, _]| *time <= at);
    if next == 0 || next > last {
        return keys[next.min(last)][1];
    }
    let slope_at = |k: usize| match k {
        0 => 0.0,
        k if k == last => 0.0,
        k => slope([keys[k - 1], keys[k], keys[k + 1]]),
    };
    let [a, b] = [keys[next - 1], keys[next]];
    let span = b[0] - a[0];
    let slopes = [slope_at(next - 1), slope_at(next)];
    cubic([a[1], b[1]], slopes, span, (at - a[0]) / span)
}

/// A leg in the pose of the rig.
struct Leg {
    /// Hip, knee, ankle and toes.
    joints: [Vec3; 4],
    /// Long bones.
    long: [f64; 2],
    /// Points of the sole, seen from the ankle: heel, ball and tip.
    sole: [Vec3; 3],
}

/// Where a foot is.
#[derive(Clone, Copy)]
struct Step {
    ankle: Vec3,
    /// Turn of the foot and of its toes.
    foot: Turn,
    toes: Turn,
}

/// Own ways to move.
struct Manner {
    /// How often and how far (compared with others of the same size).
    pace: f64,
    reach: f64,
    arms: f64,
    hips: f64,
    bounce: f64,
    lean: f64,
    /// Where in a slow movement somebody is at the beginning.
    phase: f64,
}

struct Body<'a> {
    rig: &'a Rig,
    ground: f64,
    /// Meters for each unit.
    unit: f64,
    legs: [Leg; 2],
    /// Along the fingers and out of the palm.
    hands: [[Vec3; 2]; 2],
    /// From the ground to the hips.
    tall: f64,
    /// Something hangs from the left hand.
    carries: bool,
    presentation: Presentation,
    /// Points of the head, and those of trunk and legs with their clothes: only
    /// for the moves that need them.
    marks: Option<Marks>,
    dressed: Vec<Vec3>,
    manner: Manner,
    random: Randomizer,
}

/// What the legs do in a kind of step. Moments go from 0, when a foot meets the
/// ground, to 1, when it does so again.
struct Gait {
    /// Speed (m/s) and seconds for both steps, for legs of 0.9 m.
    speed: f64,
    seconds: f64,
    /// Part of the time that a foot is on the ground.
    stance: f64,
    /// How far the toes are up (degrees).
    pitch: &'static [[f64; 2]],
    /// The leg in the air: part of that time, and how far thigh and shin are
    /// ahead of hanging (degrees).
    air: &'static [[f64; 3]],
    /// How far apart the feet go, compared with the hips.
    width: f64,
    /// How straight legs get at most.
    straight: f64,
    /// Up and down (compared with the leg), and when the hips are highest.
    bob: [f64; 2],
    /// Turn, lean and drop of the hips, and turn of the chest (degrees).
    hips: [f64; 3],
    chest: f64,
    sway: f64,
    /// Swing of the arms and what they are ahead on average, bend of the elbows
    /// and how much it changes, and how far they are turned inwards (degrees).
    arms: [f64; 5],
    fist: f64,
}

const WALK: Gait = Gait {
    speed: 1.3,
    seconds: 1.06,
    stance: 0.62,
    pitch: &[
        [0.0, 17.0],
        [0.08, 0.0],
        [0.34, 0.0],
        [0.5, -22.0],
        [0.62, -55.0],
        [0.7, -52.0],
        [0.82, -8.0],
        [0.93, 16.0],
    ],
    air: &[[0.33, 9.0, -54.0], [0.7, 31.0, -20.0]],
    width: 0.62,
    straight: 0.996,
    bob: [0.02, 0.31],
    hips: [5.0, 2.0, 3.0],
    chest: 5.0,
    sway: 0.02,
    arms: [22.0, 2.0, 14.0, 9.0, 8.0],
    fist: 0.1,
};

const RUN: Gait = Gait {
    speed: 3.3,
    seconds: 0.7,
    stance: 0.35,
    pitch: &[
        [0.0, 7.0],
        [0.05, 0.0],
        [0.17, 0.0],
        [0.35, -50.0],
        [0.48, -88.0],
        [0.68, -48.0],
        [0.9, 4.0],
    ],
    air: &[[0.3, -4.0, -95.0], [0.62, 42.0, -64.0], [0.84, 47.0, -16.0]],
    width: 0.42,
    straight: 0.975,
    bob: [0.034, 0.425],
    hips: [7.0, 7.0, 3.5],
    chest: 9.0,
    sway: 0.008,
    arms: [36.0, -4.0, 88.0, 12.0, 24.0],
    fist: 0.75,
};

const SPRINT: Gait = Gait {
    speed: 6.4,
    seconds: 0.52,
    stance: 0.235,
    pitch: &[
        [0.0, -6.0],
        [0.1, -4.0],
        [0.235, -58.0],
        [0.4, -105.0],
        [0.6, -55.0],
        [0.85, 0.0],
    ],
    air: &[
        [0.28, -6.0, -108.0],
        [0.58, 58.0, -72.0],
        [0.82, 68.0, -14.0],
    ],
    width: 0.34,
    straight: 0.98,
    bob: [0.026, 0.367],
    hips: [9.0, 12.0, 4.0],
    chest: 11.0,
    sway: 0.004,
    arms: [56.0, 2.0, 92.0, 18.0, 16.0],
    fist: 0.6,
};

impl<'a> Body<'a> {
    fn new(figure: &Figure, rig: &'a Rig, profile: &Profile, motion: Motion) -> Self {
        let ground = figure.ground;
        let legs = [0, 1].map(|side| {
            let [hip, knee, ankle] = joint::LEGS[side];
            let toe = joint::TOES[side];
            let joints = [hip, knee, ankle, toe].map(|joint| rig.joints[joint]);
            let [hip, knee, ankle_at, toe_at] = joints;
            let mut way = sub(toe_at, ankle_at);
            way[1] = 0.0;
            let way = normalize(way);
            // Ends of the foot under the shoe.
            let ends = (rig.points.iter().zip(&rig.follows))
                .filter(|(_, follows)| {
                    let on_foot = |&&(joint, _): &&(usize, f32)| joint == ankle || joint == toe;
                    let share: f32 = follows.iter().filter(on_foot).map(|(_, share)| share).sum();
                    share > 0.9
                })
                .map(|(&point, _)| dot(sub(point, ankle_at), way))
                .fold([0.0, 0.0], |[low, high], at| {
                    [f64::min(low, at), f64::max(high, at)]
                });
            let shoe = 0.007 / figure.scale;
            let ball = dot(sub(toe_at, ankle_at), way);
            let sole = [ends[0] - shoe, ball, ends[1] + shoe].map(|ahead| {
                let mut point = scale(way, ahead);
                point[1] = ground - ankle_at[1];
                point
            });
            Leg {
                joints,
                long: [length(sub(knee, hip)), length(sub(ankle_at, knee))],
                sole,
            }
        });
        let hands = [0, 1].map(|side| {
            let wrist = joint::ARMS[side][2];
            let at = |k: usize| rig.joints[wrist + k];
            let along = normalize(sub(at(9), at(0)));
            let palm = normalize(cross(along, sub(at(5), at(17))));
            let towards = dot(palm, sub(at(4), at(5)));
            [along, scale(palm, towards.signum())]
        });
        let mut own = Randomizer::new(hash_seed(&format!("{}:moves", profile.seed())));
        let mut some = |low: f64, high: f64| low + (high - low) * own.next_f64();
        let old = smoothstep(50.0, 85.0, profile.age().into());
        let manner = Manner {
            pace: some(0.95, 1.06) * (1.0 - 0.1 * old),
            reach: some(0.95, 1.05) * (1.0 - 0.2 * old),
            arms: some(0.75, 1.3) * (1.0 - 0.25 * old),
            hips: some(0.7, 1.35),
            bounce: some(0.8, 1.2),
            lean: some(-1.5, 2.0) + 5.0 * old,
            phase: some(0.0, 1.0),
        };
        let text = format!("{}:moves:{}", profile.seed(), motion.key());
        Self {
            rig,
            ground,
            unit: figure.scale,
            legs,
            hands,
            tall: rig.joints[0][1] - ground,
            carries: (figure.worn.iter()).any(|worn| worn.kind == GarmentKind::Hand),
            presentation: profile.presentation(),
            marks: motion.uses_hands().then(|| {
                let skin: Vec<Vec3> = (rig.points.iter().zip(&rig.share))
                    .filter(|(_, share)| **share > 0.99)
                    .map(|(point, _)| *point)
                    .collect();
                let eyes = [0, 1].map(|k| figure.face.eyes.rigs[k].ball.center);
                Marks::new(&figure.face.landmarks, eyes, &skin, figure.scale)
            }),
            dressed: if motion.is_action() {
                (figure.body.positions.iter().zip(&figure.body.uvs))
                    .filter(|(_, place)| place[0] < 0.0)
                    .map(|(point, _)| point.map(f64::from))
                    .collect()
            } else {
                Vec::new()
            },
            manner,
            random: Randomizer::new(hash_seed(&text)),
        }
    }

    /// A figure as in the pose of the rig.
    fn still(&self) -> ClipFrame {
        ClipFrame {
            hips: self.rig.joints[0],
            turns: vec![STILL; self.rig.joints.len()],
            mimic: Mimic::default(),
            gone: [0.0; 2],
        }
    }

    fn standing(&self, side: usize) -> Step {
        Step {
            ankle: self.legs[side].joints[2],
            foot: STILL,
            toes: STILL,
        }
    }

    /// The back from the hips up. Turns to the left, ahead and to the right
    /// (degrees).
    fn set_back(&self, frame: &mut ClipFrame, hips: [f64; 3], chest: [f64; 3], head: [f64; 3]) {
        let mix = |a: [f64; 3], b: [f64; 3], t: f64| [0, 1, 2].map(|k| a[k] + (b[k] - a[k]) * t);
        for (joint, turn) in [
            (0, hips),
            (1, mix(hips, chest, 0.35)),
            (2, mix(hips, chest, 0.7)),
            (3, chest),
            (joint::NECK, mix(chest, head, 0.45)),
            (joint::HEAD, head),
        ] {
            frame.turns[joint] = leaning(turn);
        }
        for joint in EYES {
            frame.turns[joint] = frame.turns[joint::HEAD];
        }
        for (side, clavicle) in CLAVICLES.into_iter().enumerate() {
            let arm = joint::ARMS[side];
            for joint in clavicle..=arm[2] + 20 {
                frame.turns[joint] = frame.turns[3];
            }
        }
    }

    /// The eyes to the left and up (degrees), seen from the head.
    fn look(&self, frame: &mut ClipFrame, [left, up]: [f64; 2]) {
        let turn = times(frame.turns[joint::HEAD], leaning([left, -up, 0.0]));
        for joint in EYES {
            frame.turns[joint] = turn;
        }
    }

    /// Lift a shoulder and take it ahead (degrees).
    fn shrug(&self, frame: &mut ClipFrame, side: usize, up: f64, ahead: f64) {
        let own = [-1.0, 1.0][side];
        let turn = leaning([-own * ahead, 0.0, own * up]);
        frame.turns[CLAVICLES[side]] = times(frame.turns[3], turn);
    }

    /// An arm that swings from the shoulder: ahead, aside and turned inwards,
    /// and how far the elbow bends (degrees).
    fn swing_arm(
        &self,
        frame: &mut ClipFrame,
        side: usize,
        [ahead, aside, inwards, bend]: [f64; 4],
    ) {
        let own = [-1.0, 1.0][side];
        let [shoulder, elbow, wrist] = joint::ARMS[side];
        let turn = |axis: usize, angle: f64| turn_around(axis, angle.to_radians());
        let upper = times(
            times(turn(0, -ahead), turn(2, own * aside)),
            turn(1, -own * inwards),
        );
        let upper = times(frame.turns[3], upper);
        let lower = times(upper, turn(0, -bend));
        frame.turns[shoulder] = upper;
        frame.turns[elbow] = lower;
        for joint in wrist..=wrist + 20 {
            frame.turns[joint] = lower;
        }
    }

    /// An arm with both bones and the hand in given directions; the last two
    /// are those of the fingers and out of the palm.
    fn aim_arm(&self, side: usize, ways: [Vec3; 4]) -> [Turn; 3] {
        let [shoulder, elbow, wrist] = joint::ARMS[side].map(|joint| self.rig.joints[joint]);
        let [upper, lower, fingers, palm] = ways;
        // Elbows bend ahead around the axis from side to side.
        let hinge = [-1.0, 0.0, 0.0];
        let bend = cross(normalize(upper), normalize(lower));
        let to = if length(bend) > 0.05 { bend } else { hinge };
        [
            between(axes(sub(elbow, shoulder), hinge), axes(upper, to)),
            between(axes(sub(wrist, elbow), hinge), axes(lower, to)),
            between(
                axes(self.hands[side][0], self.hands[side][1]),
                axes(fingers, palm),
            ),
        ]
    }

    fn set_arm(&self, frame: &mut ClipFrame, side: usize, turns: [Turn; 3], share: f64) {
        let [shoulder, elbow, wrist] = joint::ARMS[side];
        let mut set = |joint: usize, turn: Turn| {
            frame.turns[joint] = mixed(frame.turns[joint], turn, share);
        };
        set(shoulder, turns[0]);
        set(elbow, turns[1]);
        for joint in wrist..=wrist + 20 {
            set(joint, turns[2]);
        }
    }

    /// Close a hand, from as it hangs (0) to a fist (1).
    fn close_hand(&self, frame: &mut ClipFrame, side: usize, share: f64) {
        let wrist = joint::ARMS[side][2];
        let [fingers, palm] = self.hands[side];
        let axis = normalize(cross(fingers, palm));
        for finger in 0..5 {
            let bends = if finger == 0 {
                [0.12, 0.35, 0.5, 0.0]
            } else {
                [1.05, 1.35, 0.8, 0.0]
            };
            let mut angle = 0.0;
            for (k, bend) in bends.into_iter().enumerate() {
                angle += bend * share;
                let joint = wrist + 1 + 4 * finger + k;
                let turn = turn_about(axis, angle);
                frame.turns[joint] = times(frame.turns[wrist], turn);
            }
        }
    }

    /// How thick the thighs are behind the hips, which is what lies on a chair.
    fn under_thighs(&self, rig: &Rig) -> f64 {
        let deep = joint::LEGS.map(|[hip, knee, _]| {
            let (from, to) = (rig.joints[hip], rig.joints[knee]);
            let near = (rig.points.iter().zip(&rig.follows)).filter(|(point, follows)| {
                let along = (from[1] - point[1]) / (from[1] - to[1]);
                (0.1..0.5).contains(&along) && follows.iter().any(|&(joint, _)| joint == hip)
            });
            let back = near.map(|(point, _)| from[2] - point[2]);
            back.fold(0.0, f64::max)
        });
        deep[0].max(deep[1])
    }

    /// Place of a hip once the pelvis is in its place.
    fn hip(&self, frame: &ClipFrame, side: usize) -> Vec3 {
        let bone = sub(self.legs[side].joints[0], self.rig.joints[0]);
        add(frame.hips, turned(frame.turns[0], bone))
    }

    /// Bend hip and knee so that the foot gets to its place.
    fn set_leg(&self, frame: &mut ClipFrame, side: usize, step: Step) {
        // The knee looks where the hips and the foot do, half and half.
        let ahead = mixed(frame.turns[0], step.foot, 0.4);
        let mut hinge = turned(ahead, [1.0, 0.0, 0.0]);
        hinge[1] = 0.0;
        self.set_leg_around(frame, side, step, hinge);
    }

    /// The same with a knee that bends around an axis, from right to left.
    fn set_leg_around(&self, frame: &mut ClipFrame, side: usize, step: Step, hinge: Vec3) {
        let leg = &self.legs[side];
        let hip = self.hip(frame, side);
        let [upper, lower] = leg.long;
        let way = sub(step.ankle, hip);
        let far = length(way).clamp((upper - lower).abs() + 1e-4, (upper + lower) * 0.9999);
        let way = normalize(way);
        let hinge = normalize(sub(hinge, scale(way, dot(hinge, way))));
        let front = cross(way, hinge);
        let cosine = (upper * upper + far * far - lower * lower) / (2.0 * upper * far);
        let sine = (1.0 - cosine * cosine).max(0.0).sqrt();
        let thigh = add(scale(way, cosine), scale(front, sine));
        let shin = sub(scale(way, far), scale(thigh, upper));
        let [from_hip, from_knee, from_ankle, _] = leg.joints;
        let axis = [1.0, 0.0, 0.0];
        let [hip, knee, ankle] = joint::LEGS[side];
        frame.turns[hip] = between(axes(sub(from_knee, from_hip), axis), axes(thigh, hinge));
        frame.turns[knee] = between(axes(sub(from_ankle, from_knee), axis), axes(shin, hinge));
        frame.turns[ankle] = step.foot;
        frame.turns[joint::TOES[side]] = step.toes;
    }

    /// A foot whose toes are up by some degrees, on its heel or on its ball.
    /// `flat` is where the ankle would be with the foot flat on the ground.
    fn on_sole(&self, side: usize, flat: Vec3, pitch: f64) -> Step {
        let foot = leaning([0.0, -pitch, 0.0]);
        let [heel, ball, _] = self.legs[side].sole;
        let pivot = if pitch > 0.0 { heel } else { ball };
        Step {
            ankle: sub(add(flat, pivot), turned(foot, pivot)),
            foot,
            toes: if pitch > 0.0 { foot } else { STILL },
        }
    }

    /// Lift a foot that would go through the ground.
    fn clear(&self, side: usize, step: &mut Step, room: f64) {
        step.ankle[1] += (room - self.over_ground(side, step)).max(0.0);
    }

    /// How high the lowest point of a foot is: of its sole, or of its other side
    /// when somebody lies on their front.
    fn over_ground(&self, side: usize, step: &Step) -> f64 {
        let leg = &self.legs[side];
        let ball = sub(leg.joints[3], leg.joints[2]);
        let [heel, under, tip] = leg.sole;
        // How thick a shoe is there, by its length.
        let long = length(ball);
        let over = |point: Vec3, share: f64| add(point, [0.0, share * long, 0.0]);
        let front = |tip: Vec3| add(turned(step.foot, ball), turned(step.toes, sub(tip, ball)));
        let low = [
            turned(step.foot, heel),
            turned(step.foot, under),
            front(tip),
            turned(step.foot, [0.0, 0.0, 0.4 * long]),
            turned(step.foot, over(under, 0.55)),
            front(over(tip, 0.35)),
        ];
        let low = low
            .map(|point| point[1])
            .into_iter()
            .fold(f64::MAX, f64::min);
        step.ankle[1] + low - self.ground
    }

    fn moments(&self, seconds: f64) -> usize {
        (seconds * FRAMES_PER_SECOND).round() as usize
    }

    fn steps(mut self, motion: Motion) -> Clip {
        let gait = match motion {
            Motion::Walk => WALK,
            Motion::Run => RUN,
            _ => SPRINT,
        };
        // Long legs swing slower, as pendulums do, and all go equally far for
        // their size.
        let size = self.tall * self.unit / 0.9;
        let seconds = gait.seconds * size.sqrt() / self.manner.pace;
        let count = self.moments(seconds).max(8);
        let seconds = count as f64 / FRAMES_PER_SECOND;
        let far = gait.speed * gait.seconds * size * self.manner.reach / self.unit;
        let speed = far / seconds;

        // The feet meet the ground where the hips can stay the highest.
        let mut best = (f64::MIN, 0.0);
        for k in 0..=16 {
            let start = far * gait.stance * (0.26 + 0.02 * f64::from(k));
            let mut room = f64::MAX;
            for moment in 0..count {
                let at = moment as f64 / count as f64;
                let frame = self.stride_hips(&gait, at, 0.0);
                for side in 0..2 {
                    let own = (at + 0.5 * side as f64).rem_euclid(1.0);
                    if own > gait.stance {
                        continue;
                    }
                    let step = self.grounded(&gait, side, own, [start, far]);
                    let hip = self.hip(&frame, side);
                    let gap = sub(step.ankle, hip);
                    let most = gait.straight * self.legs[side].long.iter().sum::<f64>();
                    let flat = gap[0].hypot(gap[2]);
                    let tall = (most * most - flat * flat).max(0.0).sqrt();
                    room = room.min(tall + gap[1]);
                }
            }
            if room > best.0 {
                best = (room, start);
            }
        }
        let (height, start) = best;
        let blinks = self.blinks(seconds);
        let frames = (0..=count).map(|moment| {
            let at = moment as f64 / count as f64;
            let mut frame = self.stride_hips(&gait, at, height);
            for side in 0..2 {
                let step = self.stride(&gait, side, at, [start, far], height);
                self.set_leg(&mut frame, side, step);
                self.stride_arm(&gait, &mut frame, side, at);
            }
            // The eyes stay on what is ahead.
            self.look(&mut frame, [0.0, 0.0]);
            frame.mimic = Mimic {
                blink: blinks(at),
                jaw: match motion {
                    Motion::Walk => 0.0,
                    Motion::Run => 0.1,
                    _ => 0.22,
                },
                ..Mimic::default()
            };
            frame
        });
        let frames = frames.collect();
        Clip::plain(seconds, speed, frames)
    }

    /// Hips, back and head at a moment of a step.
    fn stride_hips(&self, gait: &Gait, at: f64, height: f64) -> ClipFrame {
        let mut frame = self.still();
        let manner = &self.manner;
        let (sine, cosine) = (at * TAU).sin_cos();
        let twice = ((at - gait.bob[1]) * 2.0 * TAU).cos();
        frame.hips[0] -= gait.sway * manner.hips * sine / self.unit;
        frame.hips[1] += height + gait.bob[0] * manner.bounce * self.tall * twice;
        let [turn, lean, drop] = gait.hips;
        let lean = lean + manner.lean * 0.6;
        let hips = [
            turn * manner.hips * cosine,
            lean * 0.7,
            -drop * manner.hips * sine,
        ];
        let chest = [-gait.chest * cosine, lean + 0.8 * twice, 0.35 * drop * sine];
        let head = [-0.12 * gait.chest * cosine, lean * 0.25 - 0.8 * twice, 0.0];
        self.set_back(&mut frame, hips, chest, head);
        frame
    }

    fn stride_arm(&self, gait: &Gait, frame: &mut ClipFrame, side: usize, at: f64) {
        // Every arm goes with the other leg.
        let ahead = -((at + 0.5 * side as f64) * TAU).cos();
        let [swing, mean, bend, more, inwards] = gait.arms;
        let calm = if self.carries && side == 1 { 0.25 } else { 1.0 };
        let swing = swing * self.manner.arms.min(1.15) * calm;
        self.shrug(frame, side, 0.0, 0.12 * swing * ahead);
        let bend = (bend + more * ahead) * calm;
        // Behind the back the elbow turns out, in front the hand comes inwards.
        let inwards = inwards * (0.6 + 0.4 * ahead) * calm;
        self.swing_arm(frame, side, [mean + swing * ahead, 1.5, inwards, bend]);
        self.close_hand(frame, side, if calm < 1.0 { 0.0 } else { gait.fist });
    }

    /// A foot on the ground at a moment of its step: it meets the ground at
    /// `start`, and the ground goes back by `far` in all.
    fn grounded(&self, gait: &Gait, side: usize, own: f64, [start, far]: [f64; 2]) -> Step {
        let middle = self.rig.joints[0];
        let hip = self.legs[side].joints[0][0] - middle[0];
        let flat = [
            middle[0] + hip * gait.width,
            self.legs[side].joints[2][1],
            middle[2] + start - far * own,
        ];
        self.on_sole(side, flat, around(gait.pitch, own))
    }

    /// How far thigh and shin are ahead of hanging (radians) with the ankle in
    /// a place, seen from the side.
    fn bent(&self, side: usize, hip: Vec3, ankle: Vec3) -> [f64; 2] {
        let [upper, lower] = self.legs[side].long;
        let [down, ahead] = [hip[1] - ankle[1], ankle[2] - hip[2]];
        let far = down.hypot(ahead).min((upper + lower) * 0.9999);
        let way = ahead.atan2(down);
        let angle = |a: f64, b: f64| {
            let cosine = (a * a + far * far - b * b) / (2.0 * a * far);
            cosine.clamp(-1.0, 1.0).acos()
        };
        [way + angle(upper, lower), way - angle(lower, upper)]
    }

    /// A foot at a moment of a step, with the hips at a height.
    fn stride(&self, gait: &Gait, side: usize, at: f64, path: [f64; 2], height: f64) -> Step {
        let own = (at + 0.5 * side as f64).rem_euclid(1.0);
        if own <= gait.stance {
            return self.grounded(gait, side, own, path);
        }
        let air = 1.0 - gait.stance;
        let t = (own - gait.stance) / air;
        let hip_at = |own: f64| {
            let frame = self.stride_hips(gait, own - 0.5 * side as f64, height);
            self.hip(&frame, side)
        };
        let ground = |own: f64| {
            self.bent(
                side,
                hip_at(own),
                self.grounded(gait, side, own, path).ankle,
            )
        };
        // The leg leaves and meets the ground as fast as it turns there.
        const LITTLE: f64 = 0.004;
        let [off, down] = [ground(gait.stance), ground(0.0)];
        let [before, after] = [ground(gait.stance - LITTLE), ground(LITTLE)];
        let hip = hip_at(own);
        let angles = [0, 1].map(|bone| {
            let mut knots = vec![[0.0, off[bone]]];
            let middle = gait.air.iter();
            knots.extend(middle.map(|knot| [knot[0], knot[1 + bone].to_radians()]));
            knots.push([1.0, down[bone]]);
            let last = knots.len() - 1;
            let next = knots.partition_point(|knot| knot[0] <= t).clamp(1, last);
            let speed = |k: usize| match k {
                0 => ((off[bone] - before[bone]) * air / LITTLE).clamp(-6.0, 6.0),
                k if k == last => ((after[bone] - down[bone]) * air / LITTLE).clamp(-6.0, 6.0),
                k => slope([knots[k - 1], knots[k], knots[k + 1]]),
            };
            let [a, b] = [knots[next - 1], knots[next]];
            let span = b[0] - a[0];
            cubic(
                [a[1], b[1]],
                [speed(next - 1), speed(next)],
                span,
                (t - a[0]) / span,
            )
        });
        let [upper, lower] = self.legs[side].long;
        let leaves = self.grounded(gait, side, gait.stance, path);
        let foot = leaning([0.0, -around(gait.pitch, own), 0.0]);
        let mut step = Step {
            ankle: [
                leaves.ankle[0],
                hip[1] - upper * angles[0].cos() - lower * angles[1].cos(),
                hip[2] + upper * angles[0].sin() + lower * angles[1].sin(),
            ],
            foot,
            toes: mixed(leaves.toes, foot, smoothstep(0.0, 0.35, t)),
        };
        let room = 0.012 * (4.0 * t * (1.0 - t)).powi(2) / self.unit;
        self.clear(side, &mut step, room);
        step
    }

    /// When the eyes close: every few seconds, for a fifth of one.
    fn blinks(&mut self, seconds: f64) -> impl Fn(f64) -> f64 + use<> {
        let mut times = Vec::new();
        // Short moves would blink over and over at the same moment.
        let mut next = if seconds < 2.0 {
            f64::MAX
        } else {
            0.4 + self.random.next_f64()
        };
        while next < seconds - 0.4 {
            times.push(next);
            next += 1.8 + 3.0 * self.random.next_f64();
        }
        move |at: f64| {
            let at = at * seconds;
            let closed = |&start: &f64| {
                let t = at - start;
                smoothstep(0.0, 0.08, t) * (1.0 - smoothstep(0.11, 0.24, t))
            };
            times.iter().map(closed).fold(0.0, f64::max)
        }
    }

    /// Standing for some seconds, with something more on top.
    fn stands(mut self, seconds: f64, more: impl Fn(&mut ClipFrame, f64)) -> Clip {
        let blinks = self.blinks(seconds);
        // Places that the eyes jump to, and the head follows a little later.
        let glances: Vec<[f64; 3]> = (0..(seconds / 1.6) as usize)
            .map(|k| {
                let [a, b, c] = [0; 3].map(|_| self.random.next_f64());
                let time = (k as f64 + 0.2 + 0.6 * a) * 1.6 / seconds;
                [time, (b - 0.5) * 22.0, (c - 0.55) * 9.0]
            })
            .collect();
        let count = self.moments(seconds);
        let frames = (0..=count).map(|moment| {
            let at = moment as f64 / count as f64;
            let mut frame = self.rests(at, seconds);
            let last = glances.len() - 1;
            let own = (glances.iter().rposition(|glance| glance[0] <= at)).unwrap_or(last);
            let (now, before) = (glances[own], glances[(own + last) % glances.len()]);
            let since = (at - now[0]).rem_euclid(1.0) * seconds;
            let share = smoothstep(0.04, 0.6, since);
            let head = [1, 2].map(|k| 0.6 * (before[k] + (now[k] - before[k]) * share));
            let chest = frame.turns[3];
            let turn = leaning([head[0], -head[1], 0.15 * head[0]]);
            frame.turns[joint::HEAD] = mixed(chest, turn, 0.85);
            frame.turns[joint::NECK] = mixed(chest, turn, 0.4);
            self.look(&mut frame, [now[1] - head[0], now[2] - head[1]]);
            frame.mimic.blink = blinks(at);
            more(&mut frame, at);
            frame
        });
        let frames = frames.collect();
        Clip::plain(seconds, 0.0, frames)
    }

    /// Breathing, with the weight going from one leg to the other.
    fn rests(&self, at: f64, seconds: f64) -> ClipFrame {
        let mut frame = self.still();
        let breaths = (seconds / 4.0).round().max(1.0);
        let breath = 0.5 - 0.5 * (at * breaths * TAU).cos();
        let shift = ((at + self.manner.phase) * TAU).sin();
        let slow = ((at * 2.0 + self.manner.phase) * TAU).cos();
        let unit = self.unit;
        frame.hips[0] += 0.014 * self.manner.hips * shift / unit;
        frame.hips[1] -= (0.006 + 0.003 * shift * shift) / unit;
        frame.hips[2] += 0.004 * slow / unit;
        let hips = [0.8 * slow, 0.0, 1.0 * self.manner.hips * shift];
        let chest = [1.2 * shift, 0.5 - 1.3 * breath, -0.8 * shift];
        self.set_back(&mut frame, hips, chest, [0.0; 3]);
        for side in 0..2 {
            self.shrug(&mut frame, side, 1.8 * breath, 0.0);
            let swing = 1.2 * slow - 1.0 * breath;
            self.swing_arm(
                &mut frame,
                side,
                [swing, 0.6 * breath, 0.0, 2.0 + 1.5 * breath],
            );
            self.set_leg(&mut frame, side, self.standing(side));
        }
        frame
    }

    /// A mouth that speaks for some seconds: how far it is open and how round,
    /// at a second.
    fn speech(&mut self, seconds: f64) -> impl Fn(f64) -> [f64; 2] + use<> {
        // Syllables, four or five every second, with pauses between sentences.
        let mut syllables: Vec<[f64; 4]> = Vec::new();
        let mut time = 0.35;
        let mut left = 9;
        while time < seconds - 0.7 {
            let [a, b, c] = [0; 3].map(|_| self.random.next_f64());
            let long = 0.17 + 0.09 * a;
            syllables.push([time, long, 0.25 + 0.5 * b, (c - 0.55).max(0.0) * 1.9]);
            time += long;
            left -= 1;
            if left == 0 {
                time += 0.35 + 0.3 * b;
                left = 7 + (c * 7.0) as i32;
            }
        }
        move |time: f64| {
            let mut mouth = [0.0f64; 2];
            for &[start, long, open, round] in &syllables {
                let t = (time - start) / long;
                if (-0.25..1.25).contains(&t) {
                    let shape = (std::f64::consts::PI * ((t + 0.25) / 1.5)).sin().powi(2);
                    mouth[0] = mouth[0].max(open * shape);
                    mouth[1] = mouth[1].max(round * shape);
                }
            }
            [mouth[0], mouth[1].min(0.9)]
        }
    }

    fn talks(mut self) -> Clip {
        const SECONDS: f64 = 9.0;
        let mouth = self.speech(SECONDS);
        let beats: Vec<[f64; 4]> = (0..7)
            .map(|k| {
                let [a, b, c] = [0; 3].map(|_| self.random.next_f64());
                [(1.0 + 1.05 * f64::from(k) + 0.3 * a) / SECONDS, a, b, c]
            })
            .collect();
        let carries = self.carries;
        let talk = self.copy();
        self.stands(SECONDS, move |frame, at| {
            let time = at * SECONDS;
            [frame.mimic.jaw, frame.mimic.pucker] = mouth(time);
            // Hands go up for the whole of it, and strike with some words.
            let up =
                smoothstep(0.4, 1.3, time) * (1.0 - smoothstep(SECONDS - 1.5, SECONDS - 0.5, time));
            let mut strike = 0.0;
            let mut open = [0.5, 0.5];
            for &[start, strong, wide, turn] in &beats {
                let t = (at - start) * SECONDS;
                let shape = smoothstep(-0.32, 0.0, t) * (1.0 - smoothstep(0.05, 0.7, t));
                strike += shape * (0.55 + 0.45 * strong);
                open[0] += shape * (wide - 0.5);
                open[1] += shape * (turn - 0.5);
            }
            frame.mimic.brows = 0.5 * strike;
            let nod = leaning([0.0, 4.0 * strike, 0.0]);
            for joint in [joint::HEAD, EYES[0], EYES[1]] {
                frame.turns[joint] = times(frame.turns[joint], nod);
            }
            for side in 0..2 {
                if carries && side == 1 {
                    continue;
                }
                let own = [-1.0, 1.0][side];
                let much = if side == 0 { 1.0 } else { 0.8 };
                let wide = own * (0.02 + 0.34 * open[side]);
                let chest = frame.turns[3];
                let ways = [
                    [own * 0.24, -1.0, 0.16 + 0.1 * strike],
                    [wide, 0.30 - 0.38 * strike * much, 1.0],
                    [wide - own * 0.18, 0.22 - 0.3 * strike * much, 1.0],
                    [
                        -own * (0.95 - 0.6 * open[side]),
                        0.55 + 0.4 * open[side],
                        0.0,
                    ],
                ];
                let turns = talk.aim_arm(side, ways).map(|turn| times(chest, turn));
                talk.set_arm(frame, side, turns, up);
                talk.close_hand(frame, side, up * (0.18 - 0.1 * strike).max(0.0));
            }
        })
    }

    /// The same body for a part of a move.
    fn copy(&self) -> Self {
        Self {
            rig: self.rig,
            ground: self.ground,
            unit: self.unit,
            legs: [0, 1].map(|side| Leg { ..self.legs[side] }),
            hands: self.hands,
            tall: self.tall,
            carries: self.carries,
            presentation: self.presentation,
            marks: None,
            dressed: Vec::new(),
            manner: Manner { ..self.manner },
            random: self.random.clone(),
        }
    }

    fn waves(self) -> Clip {
        const SECONDS: f64 = 4.0;
        let own = self.copy();
        self.stands(SECONDS, move |frame, at| {
            let time = at * SECONDS;
            let up = smoothstep(0.15, 0.85, time) * (1.0 - smoothstep(3.0, 3.8, time));
            let swing = ((time - 0.6) * 1.9 * TAU).sin() * up;
            own.shrug(frame, 0, 1.0 + 9.0 * up, 0.0);
            let ways = [
                [-0.86, 0.02, 0.34],
                [-0.12 - 0.34 * swing, 1.0, 0.26],
                [-0.05 - 0.55 * swing, 1.0, 0.12],
                [0.05, -0.1, 1.0],
            ];
            // On its way up the hand goes past the front, not through the side.
            let turns = own.aim_arm(0, ways);
            let way = own.aim_arm(
                0,
                [
                    [-0.4, -0.85, 0.35],
                    [-0.2, 0.45, 0.85],
                    [-0.1, 0.6, 0.8],
                    [0.5, -0.4, 0.6],
                ],
            );
            own.set_arm(frame, 0, way, smoothstep(0.0, 0.55, up));
            own.set_arm(frame, 0, turns, smoothstep(0.35, 1.0, up));
            frame.mimic.smile = up;
            frame.mimic.brows = 0.35 * up;
        })
    }

    /// Both feet at once: how high they are, and how far the toes are up.
    fn hop(&self, frame: &mut ClipFrame, height: f64, pitch: f64) {
        for side in 0..2 {
            let mut step = self.on_sole(side, self.legs[side].joints[2], pitch);
            step.ankle[1] += height;
            if height > 0.0 {
                step.toes = mixed(STILL, step.foot, smoothstep(0.0, 0.05, height * self.unit));
            }
            self.set_leg(frame, side, step);
        }
    }

    fn celebrates(mut self) -> Clip {
        // Two hops, each with a flight of so many seconds.
        const FLIGHT: f64 = 0.3;
        const HOP: f64 = 0.62;
        let blinks = self.blinks(2.0 * HOP);
        let count = self.moments(2.0 * HOP);
        let seconds = count as f64 / FRAMES_PER_SECOND;
        let lift = GRAVITY * FLIGHT * FLIGHT / 8.0 / self.unit;
        let frames = (0..=count).map(|moment| {
            let at = moment as f64 / count as f64;
            let t = (at * 2.0).rem_euclid(1.0) * HOP;
            let (sine, _) = (at * TAU).sin_cos();
            let mut frame = self.still();
            // On the ground first, then in the air.
            let ground = HOP - FLIGHT;
            let leave = GRAVITY * FLIGHT / 2.0;
            let (height, deep) = if t < ground {
                // Sinks with the speed that it lands with.
                let k = t / ground;
                let sink = leave * ground / std::f64::consts::PI;
                (0.0, sink * (std::f64::consts::PI * k).sin() / self.unit)
            } else {
                let k = (t - ground) / FLIGHT;
                (4.0 * lift * k * (1.0 - k), 0.0)
            };
            let tiptoe = 0.028 / self.unit;
            frame.hips[1] += height - deep.min(0.12 / self.unit) + tiptoe - 0.02 / self.unit;
            let sink = deep * self.unit;
            let hips = [4.0 * sine, 40.0 * sink, 2.0 * sine];
            let chest = [-3.0 * sine, 3.0 + 30.0 * sink, -2.0 * sine];
            self.set_back(
                &mut frame,
                hips,
                chest,
                [2.0 * sine, -9.0 + 40.0 * sink, 0.0],
            );
            let pitch = -32.0 + 22.0 * (sink / 0.1).min(1.0);
            self.hop(&mut frame, height, pitch);
            let pump = 1.0 - (sink / 0.1).min(1.0);
            for side in 0..2 {
                let own = [-1.0, 1.0][side];
                if self.carries && side == 1 {
                    continue;
                }
                self.shrug(&mut frame, side, 14.0 + 4.0 * pump, 0.0);
                let chest = frame.turns[3];
                let ways = [
                    [own * (0.72 - 0.16 * pump), 0.62 + 0.3 * pump, 0.34],
                    [own * (0.02 + 0.12 * pump), 1.0, 0.22 - 0.1 * pump],
                    [own * 0.05, 1.0, 0.1],
                    [-own * 0.55, 0.0, 0.8],
                ];
                let turns = self.aim_arm(side, ways).map(|turn| times(chest, turn));
                self.set_arm(&mut frame, side, turns, 1.0);
                self.close_hand(&mut frame, side, 0.95);
            }
            frame.mimic = Mimic {
                blink: blinks(at),
                jaw: 0.45 + 0.15 * pump,
                smile: 0.9,
                brows: 0.5,
                ..Mimic::default()
            };
            frame
        });
        let frames = frames.collect();
        Clip::plain(seconds, 0.0, frames)
    }

    fn jumps(self) -> Clip {
        const SECONDS: f64 = 1.7;
        const LEAVE: f64 = 0.6;
        const FLIGHT: f64 = 0.5;
        const LAND: f64 = LEAVE + FLIGHT;
        let count = self.moments(SECONDS);
        let seconds = count as f64 / FRAMES_PER_SECOND;
        // How far the hips are over their usual place (m) on the ground.
        let tiptoe = 0.055;
        let deep = 0.24 * self.tall * self.unit / 0.9;
        let speed = GRAVITY * FLIGHT / 2.0;
        let frames = (0..=count).map(|moment| {
            let time = moment as f64 / FRAMES_PER_SECOND;
            let mut frame = self.still();
            let flying = (LEAVE..LAND).contains(&time);
            let hips = if time < 0.36 {
                -deep * smoothstep(0.0, 0.36, time)
            } else if time < LEAVE {
                let t = (time - 0.36) / (LEAVE - 0.36);
                cubic([-deep, tiptoe], [0.0, speed], LEAVE - 0.36, t)
            } else if flying {
                let t = time - LEAVE;
                tiptoe + speed * t - GRAVITY * t * t / 2.0
            } else if time < LAND + 0.17 {
                let t = (time - LAND) / 0.17;
                cubic([tiptoe, -0.75 * deep], [-speed, 0.0], 0.17, t)
            } else {
                -0.75 * deep * (1.0 - smoothstep(LAND + 0.17, SECONDS, time))
            };
            frame.hips[1] += (hips - 0.004) / self.unit;
            let crouch = (-hips / deep).clamp(0.0, 1.0);
            frame.hips[2] -= 0.05 * crouch / self.unit;
            let lean = 34.0 * crouch;
            self.set_back(
                &mut frame,
                [0.0, lean * 0.8, 0.0],
                [0.0, lean, 0.0],
                [0.0, lean * 0.3, 0.0],
            );
            let height = if flying {
                let t = time - LEAVE;
                let rise = speed * t - GRAVITY * t * t / 2.0;
                // The legs hang a little behind, and reach for the ground.
                rise * (1.0 + 0.25 * (t / FLIGHT))
            } else {
                0.0
            };
            let pitch = [
                [0.0, 0.0],
                [0.42, 0.0],
                [LEAVE, -42.0],
                [LAND - 0.12, -34.0],
                [LAND, -20.0],
                [LAND + 0.09, 0.0],
            ];
            self.hop(&mut frame, height / self.unit, along(&pitch, time));
            let ahead = along(
                &[
                    [0.0, 0.0],
                    [0.34, -48.0],
                    [LEAVE, 105.0],
                    [LEAVE + 0.25, 140.0],
                    [LAND + 0.1, 45.0],
                    [SECONDS, 0.0],
                ],
                time,
            );
            let bend = along(
                &[
                    [0.0, 0.0],
                    [0.3, 22.0],
                    [LEAVE, 55.0],
                    [LAND, 40.0],
                    [SECONDS, 0.0],
                ],
                time,
            );
            for side in 0..2 {
                let calm = if self.carries && side == 1 { 0.15 } else { 1.0 };
                let raised = smoothstep(40.0, 130.0, ahead) * calm;
                self.shrug(&mut frame, side, 12.0 * raised, 0.0);
                let swing = [ahead * calm, 3.0 + 10.0 * raised, 0.0, bend * calm];
                self.swing_arm(&mut frame, side, swing);
                self.close_hand(&mut frame, side, if calm < 1.0 { 0.0 } else { 0.35 });
            }
            frame.mimic = Mimic {
                jaw: 0.25 * raised_part(time, LEAVE, LAND),
                brows: 0.5 * raised_part(time, LEAVE, LAND),
                ..Mimic::default()
            };
            frame
        });
        let frames = frames.collect();
        Clip::plain(seconds, 0.0, frames)
    }
}

fn raised_part(time: f64, from: f64, to: f64) -> f64 {
    smoothstep(from - 0.2, from, time) * (1.0 - smoothstep(to, to + 0.3, time))
}
