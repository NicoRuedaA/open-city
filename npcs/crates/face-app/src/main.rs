//! Face generator: a window to edit faces, and a command to make many.

mod batch;
mod editor;
mod export;
mod files;

use std::error::Error;
use std::process::ExitCode;

use batch::Shot;
use bevy_face::face_core::{ADULT, CITIZEN_AGES, MAX_AGE, MIN_AGE};
use bevy_face::{Camera, Expression, Extra, Gaze, Kit, Lighting, Muscles, Presentation, Rgb};
use body_core::{Clothes, Motion, Pose};
use figure_export::{HairShape, Quality};

const HELP: &str = "\
Usage:
  face-app                 open the editor
  face-app batch [options] make portraits without a window
  face-app export [options] make animated 3D models (GLB) for games

Who to make, for both:
  --count <number>   random people to make (100 portraits or 1 model)
  --seed <number>    same number, same faces (1)
  --town <yes|no>    people of a Spanish town from 6 to 85 years, in clothes for
                     the street, instead of players (no)
  --trade <trade>    all of them in a uniform, with --town yes: police, nurse,
                     paramedic, builder, waiter, courier, street-cleaner,
                     mechanic, cook or guard
  --team <players>   one squad with the same kit instead, up to 40 players
  --presentation <p> masculine, feminine or neutral (any)
  --age <years>      one age or a range, such as 18-35, from 16 to 60 for
                     players (mostly young) and from 6 to 85 for a town
  --skin <tones>     from 1, the fairest, to 8, or a range such as 1-4 (any)
  --hair <cut>       beginning of the name of the haircut, such as short or
                     box-braids-01, or shaved (any)
  --colors <a,b>     colors of the shirt and its details, such as 1d4ed8,facc15
  --codes <file>     make the faces of a file with one code per line instead

Batch options:
  --size <pixels>    side of the pictures (512)
  --lighting <place> studio, passport, stadium, daylight, overcast or sunset (studio)
  --expression <e>   neutral, alert, soft, focused, smile, angry, sad, tired, joyful or
                     talking (varied, or that of the pose)
                     or single muscles, such as smile,eyes_closed_l=1 or
                     jaw_drop=0.3,lip_pucker=0.5, with the names of OpenXR
                     (XR_ANDROID_face_tracking)
  --gaze <direction> ahead, left, right, up or down (into the camera)
  --turn <degrees>   turn around the head; 0 is the front (12; 22 without a body)
  --trunk <degrees>  turn of the shoulders under the head, up to 40 to each side
                     (away from the camera)
  --zoom <factor>    0.6 to 1.4 (1)
  --lens <factor>    0.5 is a close wide lens, 2 a telephoto lens (1)
  --body <which>     yes for the whole player, bust for head and shoulders in
                     their clothes, no for a plain shirt, which is faster (bust;
                     no for pictures up to 320 pixels and for SF1 and SF2 codes)
  --clothes <which>  kit or street (kit; street for a town)
  --wear <names>     garments of the closet, as leather-handbag,tailored-blazer, or
                     a whole uniform, as guardia-civil, with --clothes street, on
                     those they are made for
  --pose <pose>      standing, ready, waving, celebrating, talking, walking,
                     running, sprinting, jumping or guarding, with --body yes (standing)
  --film <seconds>   30 pictures a second of everybody as they move, blink and
                     talk, in a folder each
  --takes <count>    how many moments make up each picture of a film: with 8 of
                     them what moves fast is blurred, and it takes 8 times as
                     long (1)
  --output <folder>  where to save them (portraits)

Export options:
  --quality <q>      high, with some 75 000 triangles, game, with some 25 000, or
                     far, with some 8 000 (high)
  --hair-shape <s>   strips, flat and with hairs painted on them, or locks, closed
                     and with a thickness (strips)
  --texture <pixels> side of the pictures: 256, 512, 1024, 2048 or 4096 (2048)
  --motions <names>  some of these, as idle,walk, or all or none (the first eight):
                     idle, walk, run, sprint, talk, wave, celebrate, jump,
                     stroll, amble, hurry, strut, limp, stagger, jog, wait,
                     look-around, fidget, stretch, yawn, cough, scratch-head,
                     touch-hair, dust-off, crouch, chat, argue, listen, nod,
                     refuse, shrug, laugh, think, show-way, calm-down, clap,
                     knock, sit, sit-look, text, call, photo, drink, note,
                     walk-start, walk-stop, run-start, run-stop, walk-to-run,
                     run-to-walk, vault-fence, leap, climb-wall, climb-down,
                     jump-down, roll, drop-prone, duck-under, sneak, crawl;
                     and only for adults, cross, guard, jab, hook, uppercut,
                     combo, elbow, knee, front-kick, side-kick, round-kick,
                     shove, block-high, block-low, cover-head, dodge-back,
                     dodge-aside, duck, break-free, grab-pull, grapple,
                     shield-other, hit-face, hit-body, reel, fall-back,
                     fall-front, rise-back, rise-front, draw-gun, aim, shoot,
                     reload, holster-gun, peek-cover, draw-bat, bat-guard,
                     bat-swing, bat-chop, bat-block, face-off, point-finger,
                     hands-up, handcuff, be-cuffed
  --clothes <which>  kit or street (kit; street for a town)
  --wear <names>     garments or uniforms of the closet, on those they are made for
  --output <folder>  where to save them (models)";

/// `18-35`, or `18` for a range of one, within what there is.
fn range<T>(name: &str, text: &str, (least, most): (T, T)) -> Result<(T, T), String>
where
    T: Copy + PartialOrd + std::fmt::Display + std::str::FromStr,
{
    let (first, last) = text.split_once('-').unwrap_or((text, text));
    match (first.parse(), last.parse()) {
        (Ok(first), Ok(last)) if least <= first && first <= last && last <= most => {
            Ok((first, last))
        }
        _ => Err(format!("{name}: not from {least} to {most}: {text}")),
    }
}

fn yes(name: &str, text: &str) -> Result<bool, String> {
    match text {
        "yes" => Ok(true),
        "no" => Ok(false),
        _ => Err(format!("{name}: neither yes nor no: {text}")),
    }
}

/// A named expression, single muscles as in `eyes_closed=1,jaw_drop=0.3`, or one
/// and then the others.
fn expression(value: &str) -> Result<Expression, String> {
    let named = |name: &str| Expression::ALL.into_iter().find(|e| e.key() == name);
    if let Some(found) = named(value) {
        return Ok(found);
    }
    let mut muscles = Muscles::default();
    for part in value.split(',') {
        let more = match part.split_once('=') {
            Some((name, amount)) => (amount.parse().ok())
                .filter(|amount: &f64| amount.is_finite())
                .and_then(|amount| muscles.with(name, amount)),
            None if muscles == Muscles::default() => named(part).map(Expression::muscles),
            None => None,
        };
        muscles = more.ok_or(format!("unknown expression {part}"))?;
    }
    Ok(Expression::Own(muscles))
}

fn color(text: &str) -> Option<Rgb> {
    let text = text.strip_prefix('#').unwrap_or(text);
    let plain = text.len() == 6 && text.bytes().all(|byte| byte.is_ascii_hexdigit());
    let value = u32::from_str_radix(text, 16).ok();
    value.filter(|_| plain).map(Rgb)
}

fn number(name: &str, text: &str) -> Result<u32, String> {
    text.parse()
        .map_err(|_| format!("{name}: not a number: {text}"))
}

fn people(count: usize) -> batch::People {
    batch::People {
        count,
        seed: 1,
        team: None,
        wanted: batch::Wanted::default(),
        codes: None,
    }
}

/// Read an option about whom to make. False if it is about something else.
fn who(people: &mut batch::People, name: &str, value: &String) -> Result<bool, String> {
    match name {
        "--count" => people.count = number(name, value)? as usize,
        "--seed" => people.seed = number(name, value)?,
        "--team" => {
            let players = number(name, value)? as usize;
            if !(1..=40).contains(&players) {
                return Err("--team must be between 1 and 40".into());
            }
            people.team = Some(players);
        }
        "--presentation" => {
            people.wanted.presentation = Some(match value.as_str() {
                "masculine" => Presentation::Masculine,
                "feminine" => Presentation::Feminine,
                "neutral" => Presentation::Neutral,
                _ => return Err(format!("unknown presentation {value}")),
            });
        }
        "--age" => {
            let most = (*CITIZEN_AGES.start(), *CITIZEN_AGES.end());
            people.wanted.ages = Some(range(name, value, most)?);
        }
        "--town" => people.wanted.town = yes(name, value)?,
        "--trade" => {
            let trades = 1..Extra::Trade.count();
            let found = trades
                .into_iter()
                .find(|&k| Extra::Trade.label(k) == *value);
            people.wanted.trade = Some(found.ok_or(format!("unknown trade {value}"))?);
        }
        "--skin" => people.wanted.skin = Some(range(name, value, (1, 8))?),
        "--hair" => people.wanted.hair = Some(value.clone()),
        "--colors" => {
            let pair = value.split_once(',');
            let pair = pair.and_then(|(a, b)| color(a).zip(color(b)));
            let Some((primary, secondary)) = pair else {
                return Err(format!("--colors: not two colors: {value}"));
            };
            people.wanted.kit = Some(Kit { primary, secondary });
        }
        "--codes" => people.codes = Some(value.into()),
        _ => return Ok(false),
    }
    Ok(true)
}

/// Whether the options about whom to make agree.
fn check(people: &batch::People) -> Result<(), String> {
    let wanted = &people.wanted;
    if !wanted.town {
        let players = MIN_AGE..=MAX_AGE;
        if (wanted.ages).is_some_and(|(a, b)| !players.contains(&a) || !players.contains(&b)) {
            return Err(format!(
                "--age: players are from {MIN_AGE} to {MAX_AGE}; others need --town yes"
            ));
        }
        if wanted.trade.is_some() {
            return Err("--trade needs --town yes".into());
        }
    } else if people.team.is_some() {
        return Err("--team is of players, not of a town".into());
    } else if wanted.trade.is_some() && wanted.ages.is_some_and(|(_, oldest)| oldest < ADULT) {
        return Err("--trade: nobody under 18 has one".into());
    }
    Ok(())
}

fn batch_options(arguments: &[String]) -> Result<batch::Options, String> {
    let mut options = batch::Options {
        output: "portraits".into(),
        size: 512,
        people: people(100),
        lighting: Lighting::default(),
        camera: Camera::default(),
        expression: None,
        gaze: None,
        turn: None,
        shot: None,
        clothes: None,
        pose: Pose::default(),
        trunk: None,
        film: None,
        takes: 1,
        wear: Vec::new(),
    };
    for pair in arguments.chunks(2) {
        let [name, value] = pair else {
            return Err(format!("{} needs a value", pair[0]));
        };
        if who(&mut options.people, name, value)? {
            continue;
        }
        let decimal = || {
            value
                .parse::<f64>()
                .map_err(|_| format!("{name}: not a number: {value}"))
        };
        match name.as_str() {
            "--size" => options.size = number(name, value)?,
            "--lighting" => options.lighting = value.parse()?,
            "--expression" => options.expression = Some(expression(value)?),
            "--gaze" => {
                let found = Gaze::ALL.into_iter().find(|gaze| gaze.key() == value);
                options.gaze = Some(found.ok_or(format!("unknown gaze {value}"))?);
            }
            "--film" => options.film = Some(decimal()?),
            "--takes" => options.takes = decimal()? as usize,
            "--turn" => options.turn = Some(decimal()?),
            "--zoom" => options.camera.distance = 1.0 / decimal()?,
            "--lens" => options.camera.lens = decimal()?,
            "--body" => {
                options.shot = Some(match value.as_str() {
                    "bust" => Shot::Bust,
                    "yes" => Shot::Whole,
                    "no" => Shot::Plain,
                    _ => return Err(format!("{name}: neither yes, bust nor no: {value}")),
                });
            }
            "--clothes" => {
                let found = Clothes::ALL.into_iter().find(|c| c.key() == value);
                options.clothes = Some(found.ok_or(format!("unknown clothes {value}"))?);
            }
            "--trunk" => options.trunk = Some(decimal()?.clamp(-40.0, 40.0) as i8),
            "--wear" => options.wear = value.split(',').map(str::to_owned).collect(),
            "--pose" => {
                let found = Pose::ALL.into_iter().find(|pose| pose.key() == value);
                options.pose = found.ok_or(format!("unknown pose {value}"))?;
            }
            "--output" => options.output = value.into(),
            _ => return Err(format!("unknown option {name}")),
        }
    }
    check(&options.people)?;
    if !(16..=4096).contains(&options.size) {
        return Err("--size must be between 16 and 4096".into());
    }
    Ok(options)
}

fn export_options(arguments: &[String]) -> Result<export::Options, String> {
    let mut options = export::Options {
        output: "models".into(),
        people: people(1),
        model: figure_export::Options::default(),
        wear: Vec::new(),
    };
    for pair in arguments.chunks(2) {
        let [name, value] = pair else {
            return Err(format!("{} needs a value", pair[0]));
        };
        if who(&mut options.people, name, value)? {
            continue;
        }
        let model = &mut options.model;
        match name.as_str() {
            "--quality" => {
                let found = Quality::ALL.into_iter().find(|q| q.key() == value);
                model.quality = found.ok_or(format!("unknown quality {value}"))?;
            }
            "--hair-shape" => {
                let found = HairShape::ALL.into_iter().find(|own| own.key() == value);
                model.hair = found.ok_or(format!("unknown hair shape {value}"))?;
            }
            "--texture" => {
                model.texture = number(name, value)?;
                if !model.texture.is_power_of_two() || !(256..=4096).contains(&model.texture) {
                    return Err("--texture must be 256, 512, 1024, 2048 or 4096".into());
                }
            }
            "--motions" if value == "none" => model.motions.clear(),
            "--motions" if value == "all" => model.motions = Motion::ALL.to_vec(),
            "--motions" => {
                let find = |name: &str| {
                    let found = Motion::ALL.into_iter().find(|motion| motion.key() == name);
                    found.ok_or(format!("unknown motion {name}"))
                };
                model.motions = value.split(',').map(find).collect::<Result<_, _>>()?;
            }
            "--clothes" => {
                let found = Clothes::ALL.into_iter().find(|c| c.key() == value);
                model.clothes = Some(found.ok_or(format!("unknown clothes {value}"))?);
            }
            "--wear" => options.wear = value.split(',').map(str::to_owned).collect(),
            "--output" => options.output = value.into(),
            _ => return Err(format!("unknown option {name}")),
        }
    }
    check(&options.people)?;
    Ok(options)
}

/// Read the options of a command and run it.
fn command<T>(
    options: Result<T, String>,
    run: impl Fn(&T) -> Result<(), Box<dyn Error>>,
) -> ExitCode {
    let options = match options {
        Ok(options) => options,
        Err(error) => {
            eprintln!("{error}\n\n{HELP}");
            return ExitCode::from(2);
        }
    };
    match run(&options) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let help = |a: &String| a == "--help" || a == "-h";
    match arguments.first().map(String::as_str) {
        None => {
            editor::run();
            ExitCode::SUCCESS
        }
        Some("help") => {
            println!("{HELP}");
            ExitCode::SUCCESS
        }
        Some(_) if arguments.iter().any(help) => {
            println!("{HELP}");
            ExitCode::SUCCESS
        }
        Some("batch") => command(batch_options(&arguments[1..]), batch::run),
        Some("export") => command(export_options(&arguments[1..]), export::run),
        Some(other) => {
            eprintln!("unknown command {other}\n\n{HELP}");
            ExitCode::from(2)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn options(line: &str) -> Result<batch::Options, String> {
        let arguments: Vec<String> = line.split(' ').map(str::to_owned).collect();
        batch_options(&arguments)
    }

    #[test]
    fn filters_are_read() {
        let line = "--presentation feminine --age 18-35 --skin 1-4 --hair locs --colors 1d4ed8,#facc15 --team 25";
        let options = options(line).unwrap();
        assert_eq!(options.people.team, Some(25));
        assert_eq!(options.people.wanted.ages, Some((18, 35)));
        assert_eq!(options.people.wanted.skin, Some((1, 4)));
        let kit = options.people.wanted.kit.unwrap();
        assert_eq!((kit.primary, kit.secondary), (Rgb(0x1d4ed8), Rgb(0xfacc15)));
    }

    #[test]
    fn people_of_a_town_can_be_children() {
        let options = options("--town yes --age 6-15").unwrap();
        assert!(options.people.wanted.town);
        assert_eq!(options.people.wanted.ages, Some((6, 15)));
        assert_eq!(options.clothes, None);
    }

    #[test]
    fn a_shot_shows_as_much_as_wanted() {
        assert_eq!(options("--size 512").unwrap().shot, None);
        for (value, shot) in [
            ("no", Shot::Plain),
            ("bust", Shot::Bust),
            ("yes", Shot::Whole),
        ] {
            let options = options(&format!("--body {value} --trunk -12 --turn 0")).unwrap();
            assert_eq!(options.shot, Some(shot));
            assert_eq!((options.trunk, options.turn), (Some(-12), Some(0.0)));
        }
        assert!(options("--body half").is_err());
    }

    #[test]
    fn models_have_their_own_options() {
        let read = |line: &str| {
            let arguments: Vec<String> = line.split(' ').map(str::to_owned).collect();
            export_options(&arguments)
        };
        let own = read("--town yes --quality game --texture 1024 --motions idle,walk").unwrap();
        assert!(own.people.wanted.town);
        assert_eq!(own.people.count, 1);
        assert_eq!(
            (own.model.quality, own.model.texture),
            (Quality::Game, 1024)
        );
        assert_eq!(own.model.motions, [Motion::Idle, Motion::Walk]);
        assert!(read("--motions none").unwrap().model.motions.is_empty());
        assert_eq!(read("--motions all").unwrap().model.motions, Motion::ALL);
        assert_eq!(read("--quality far").unwrap().model.motions, Motion::USUAL);
        assert_eq!(
            read("--hair-shape locks").unwrap().model.hair,
            HairShape::Locks
        );
        assert!(read("--hair-shape wig").is_err());
        for motion in Motion::ALL {
            assert!(super::HELP.contains(motion.key()), "{}", motion.key());
        }
        for line in [
            "--quality best",
            "--texture 1000",
            "--motions fly",
            "--size 512",
            "--age 5",
        ] {
            assert!(read(line).is_err(), "{line}");
        }
    }

    #[test]
    fn wrong_filters_are_explained() {
        for line in [
            "--age 35-18",
            "--age 5",
            "--skin 0-3",
            "--skin 9",
            "--colors 1d4ed8",
            "--colors +d4ed8,facc15",
            "--team 0",
            "--presentation other",
            "--age 6-15",
            "--town yes --age 5",
            "--town yes --team 11",
            "--town maybe",
            "--trade police",
            "--town yes --trade pirate",
            "--town yes --trade police --age 8-15",
        ] {
            assert!(options(line).is_err(), "{line}");
        }
    }
}
