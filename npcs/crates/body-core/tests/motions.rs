//! Moves have to look like those of a body: feet stay on the ground, bones keep
//! their length, and repeated ones have no jump.

use body_core::{BodyGenerator, Clip, Clothes, Figure, Look, Motion, Pose, Rig};
use face_core::{Detail, Expression, FaceGenerator, Gaze, Presentation, Profile};

const LEGS: [[usize; 4]; 2] = [[56, 57, 58, 59], [60, 61, 62, 63]];

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [0, 1, 2].map(|k| a[k] - b[k])
}

fn length(a: [f64; 3]) -> f64 {
    a.iter().map(|v| v * v).sum::<f64>().sqrt()
}

/// Angle (degrees) between two turns.
fn apart(a: [f64; 4], b: [f64; 4]) -> f64 {
    let same: f64 = (0..4).map(|k| a[k] * b[k]).sum();
    2.0 * same.abs().min(1.0).acos().to_degrees()
}

fn people() -> Vec<Profile> {
    let ages = [(3, 7), (8, 24), (21, 41), (34, 68), (55, 83)];
    let citizens = ages.into_iter().enumerate().map(|(k, (seed, age))| {
        let side = [Presentation::Feminine, Presentation::Masculine][k % 2];
        Profile::citizen(seed, age, side)
    });
    citizens.collect()
}

fn each(check: impl Fn(&Profile, &Figure, &Rig, &Clip) + Sync) {
    let faces = FaceGenerator::new();
    let bodies = BodyGenerator::new(&faces);
    let one = |profile: Profile| {
        let look = Look {
            expression: Expression::Neutral,
            gaze: Gaze::Ahead,
            clothes: Clothes::Street,
            pose: Pose::Standing,
            moment: None,
            turn: 0,
            bust: false,
            detail: Detail::Reduced,
        };
        let (figure, rig) = bodies.rigged(&faces, &profile, look);
        for motion in Motion::ALL {
            if motion.for_adults() && profile.age() < 18 {
                continue;
            }
            check(
                &profile,
                &figure,
                &rig,
                &motion.clip(&figure, &rig, &profile),
            );
        }
    };
    std::thread::scope(|scope| {
        let one = &one;
        for profile in people() {
            scope.spawn(move || one(profile));
        }
    });
}

#[test]
fn moves_are_those_of_a_body() {
    each(|profile, figure, rig, clip| {
        let name = format!("{} of {profile}", clip.motion.key());
        assert!(clip.frames.len() > 8, "{name}");
        let places: Vec<_> = clip.frames.iter().map(|frame| frame.places(rig)).collect();
        for (number, frame) in clip.frames.iter().enumerate() {
            for (joint, turn) in frame.turns.iter().enumerate() {
                let size: f64 = turn.iter().map(|v| v * v).sum();
                assert!(
                    (size - 1.0).abs() < 1e-6,
                    "{name}: joint {joint} at {number}"
                );
            }
            let mimic = frame.mimic;
            for value in [
                mimic.blink,
                mimic.jaw,
                mimic.pucker,
                mimic.smile,
                mimic.brows,
                mimic.brows_down,
                mimic.squint,
                mimic.wide,
                mimic.upper_lip,
                mimic.lower_lip,
            ] {
                assert!(
                    (0.0..=1.0).contains(&value),
                    "{name}: {mimic:?} at {number}"
                );
            }
            // Legs never bend the wrong way, and feet get where they should.
            for [hip, knee, ankle, _] in LEGS {
                // Around the axis of the knee, wherever the figure looks.
                let axis = turned(frame.turns[hip], [1.0, 0.0, 0.0]);
                let [hip, knee, ankle] = [hip, knee, ankle].map(|joint| places[number][joint]);
                let thigh = sub(knee, hip);
                let shin = sub(ankle, knee);
                let bend: f64 = (0..3).map(|k| cross(thigh, shin)[k] * axis[k]).sum();
                assert!(
                    bend / length(thigh) / length(shin) > -0.02,
                    "{name}: knee at {number}"
                );
            }
        }
        // No joint turns by more than a real one could in one moment.
        for (number, pair) in clip.frames.windows(2).enumerate() {
            for joint in 0..rig.joints.len() {
                let turn = apart(pair[0].turns[joint], pair[1].turns[joint]);
                // As fast as those that were recorded: a test of the captures
                // compares every one of them.
                let most = if clip.motion.is_action() { 140.0 } else { 55.0 };
                assert!(
                    turn < most,
                    "{name}: joint {joint} turns {turn} at {number}"
                );
            }
            let far = length(sub(pair[0].hips, pair[1].hips)) * figure.scale;
            // Those who fall or jump get faster.
            let most = if clip.motion.is_action() { 0.20 } else { 0.12 };
            assert!(far < most, "{name}: hips go {far} m at {number}");
        }
        let (first, last) = (&clip.frames[0], &clip.frames[clip.frames.len() - 1]);
        let gap = length(sub(first.hips, last.hips)) * figure.scale;
        let turn = (0..rig.joints.len()).map(|joint| apart(first.turns[joint], last.turns[joint]));
        let turn = turn.fold(0.0, f64::max);
        if clip.motion.repeats() {
            assert!(gap < 1e-4 && turn < 0.1, "{name}: {gap} m, {turn} degrees");
        }
    });
}

#[test]
fn feet_neither_slide_nor_sink() {
    each(|profile, figure, rig, clip| {
        let name = format!("{} of {profile}", clip.motion.key());
        let step = clip.seconds / (clip.frames.len() - 1) as f64;
        let mut touched = 0;
        let mut before: Option<[[f64; 3]; 2]> = None;
        for (number, frame) in clip.frames.iter().enumerate() {
            let places = frame.places(rig);
            // Heights of heel and ball over the ground, in meters.
            let feet = [0, 1].map(|side| {
                let [.., ankle, toe] = LEGS[side];
                let ball = sub(
                    [rig.joints[toe][0], figure.ground, rig.joints[toe][2]],
                    rig.joints[ankle],
                );
                let turn = frame.turns[ankle];
                let point = add(places[ankle], turned(turn, ball));
                let from = [-frame.gone[0], figure.ground, -frame.gone[1]];
                [0, 1, 2].map(|k| (point[k] - from[k]) * figure.scale)
            });
            for (side, foot) in feet.iter().enumerate() {
                assert!(
                    foot[1] > -0.004,
                    "{name}: foot {side} at {} m, {number}",
                    foot[1]
                );
                // Somebody on tiptoe has the ball a little higher.
                touched += usize::from(foot[1] < 0.004);
                if let Some(before) = before
                    && foot[1] < 0.001
                    && before[side][1] < 0.001
                {
                    let gone = [
                        foot[0] - before[side][0],
                        0.0,
                        foot[2] - before[side][2] + clip.speed * step,
                    ];
                    assert!(length(gone) < 0.012, "{name}: slides {gone:?} at {number}");
                }
            }
            before = Some(feet);
        }
        // Those who climb or crawl do not stand on their feet.
        let stands = !matches!(
            clip.motion,
            Motion::ClimbWall | Motion::ClimbDown | Motion::Crawl
        );
        assert!(
            touched > 3 || !stands,
            "{name}: touches the ground {touched} times"
        );
    });
}

#[test]
fn speeds_are_those_of_people() {
    each(|profile, _, _, clip| {
        let usual = match clip.motion {
            Motion::Walk => 0.7..1.7,
            Motion::Run => 1.9..4.2,
            Motion::Sprint => 3.6..8.0,
            Motion::Stroll | Motion::Amble | Motion::Limp | Motion::Stagger => 0.35..1.4,
            Motion::Hurry => 0.7..1.9,
            Motion::Strut => 0.4..1.3,
            Motion::Jog => 1.1..2.9,
            _ => -0.001..0.001,
        };
        assert!(
            usual.contains(&clip.speed),
            "{} at {} m/s: {profile}",
            clip.motion.key(),
            clip.speed
        );
    });
}

fn add(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [0, 1, 2].map(|k| a[k] + b[k])
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn turned([x, y, z, w]: [f64; 4], v: [f64; 3]) -> [f64; 3] {
    let around = cross([x, y, z], v).map(|k| 2.0 * k);
    let more = cross([x, y, z], around);
    [0, 1, 2].map(|k| v[k] + w * around[k] + more[k])
}
