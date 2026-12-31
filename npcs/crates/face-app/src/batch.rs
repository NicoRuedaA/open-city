//! Many portraits at once, without a window.

use std::collections::HashMap;
use std::error::Error;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, mpsc};
use std::time::Instant;

use bevy_face::face_core::{Detail, FaceGenerator, Randomizer};
use bevy_face::face_render::{Camera, Framing, Readback, Renderer, View, headless};
use bevy_face::{Expression, Gaze, Lighting, Presentation, Profile};
use bevy_face::{Feature, Kit, Team};
use body_core::{BodyGenerator, Clothes, Garment, Look, Pose};

use closet::Closet;

use crate::files::{file_name, parse_codes, save_png};

/// Who to make.
#[derive(Clone, Debug)]
pub struct People {
    /// Random faces to make when there is no file with codes.
    pub count: usize,
    pub seed: u32,
    /// A squad of so many players instead of `count` faces.
    pub team: Option<usize>,
    pub wanted: Wanted,
    pub codes: Option<PathBuf>,
}

pub struct Options {
    pub output: PathBuf,
    /// Side of the pictures (pixels).
    pub size: u32,
    pub people: People,
    pub lighting: Lighting,
    pub camera: Camera,
    /// How far (degrees) the camera is turned around the head; the usual turn
    /// of the shot without this.
    pub turn: Option<f64>,
    /// The usual ones of each face without these.
    pub expression: Option<Expression>,
    pub gaze: Option<Gaze>,
    /// What goes under the head; the usual for the size without this.
    pub shot: Option<Shot>,
    /// The usual ones of each person without this.
    pub clothes: Option<Clothes>,
    pub pose: Pose,
    /// How far (degrees) the trunk is turned under the head; as it suits the
    /// camera without this.
    pub trunk: Option<i8>,
    /// Seconds of film instead of one picture: everybody blinks, and goes on
    /// with the pose.
    pub film: Option<f64>,
    /// How many moments, while the shutter is open, make up a picture of a film:
    /// what moves fast is blurred with some of them.
    pub takes: usize,
    /// Names of garments that everybody has on, whom they are made for.
    pub wear: Vec<String>,
}

/// How much of somebody is made and shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shot {
    /// Head and shoulders in a plain shirt, without a body: the fastest.
    Plain,
    /// Head and shoulders in their own clothes.
    Bust,
    /// Head to toe.
    Whole,
}

impl Shot {
    /// Classic faces stay as they were, and small pictures do not show clothes.
    fn usual(profile: &Profile, size: u32) -> Self {
        match profile.variation() {
            Some(_) if size > SMALL => Self::Bust,
            _ => Self::Plain,
        }
    }
}

/// Pictures for every second of a film.
const RATE: f64 = 30.0;

/// The shutter is open for half of the time, as in the cinema.
const OPEN: f64 = 0.5;

/// Adds up pictures of the same size, as light and not as the numbers of a file.
struct Exposure {
    light: Vec<f32>,
    takes: usize,
}

impl Exposure {
    fn new(bytes: usize) -> Self {
        Self {
            light: vec![0.0; bytes],
            takes: 0,
        }
    }

    fn add(&mut self, pixels: &[u8]) {
        let light: [f32; 256] = std::array::from_fn(|value| {
            let value = value as f32 / 255.0;
            match value <= 0.04045 {
                true => value / 12.92,
                false => ((value + 0.055) / 1.055).powf(2.4),
            }
        });
        for (sum, &value) in self.light.iter_mut().zip(pixels) {
            *sum += light[usize::from(value)];
        }
        self.takes += 1;
    }

    fn picture(&self) -> Vec<u8> {
        let share = 1.0 / self.takes.max(1) as f32;
        let value = |&sum: &f32| {
            let light = sum * share;
            let value = match light <= 0.003_130_8 {
                true => light * 12.92,
                false => 1.055 * light.powf(1.0 / 2.4) - 0.055,
            };
            (value * 255.0).round() as u8
        };
        self.light.iter().map(value).collect()
    }
}

/// Height (cm) that a film has to show for a pose.
fn film_height(pose: Pose) -> u16 {
    match pose {
        Pose::Jumping => 270,
        Pose::Celebrating => 245,
        Pose::Waving => 230,
        _ => 216,
    }
}

/// Side (pixels) up to which pictures get less detail.
const SMALL: u32 = 320;

/// What random players have to be like.
#[derive(Clone, Debug, Default)]
pub struct Wanted {
    /// People of a Spanish town instead of players.
    pub town: bool,
    /// All of them in the uniform of this trade, a value of `Extra::Trade`.
    pub trade: Option<u8>,
    pub presentation: Option<Presentation>,
    /// Youngest and oldest.
    pub ages: Option<(u8, u8)>,
    /// First and last skin tone, from 1 to 8.
    pub skin: Option<(u32, u32)>,
    /// Beginning of the name of the haircut, or `shaved`.
    pub hair: Option<String>,
    pub kit: Option<Kit>,
}

impl Wanted {
    fn suits(&self, profile: &Profile) -> bool {
        let tone = profile.get(Feature::Skin) + 1;
        let skin = self.skin.is_none_or(|(a, b)| (a..=b).contains(&tone));
        let hair = self.hair.as_ref().is_none_or(|wanted| {
            let name = profile.haircut_name().unwrap_or("hair/shaved");
            name["hair/".len()..].starts_with(wanted.as_str())
        });
        skin && hair
    }

    /// A random player like that.
    fn player(&self, random: &mut Randomizer) -> Option<Profile> {
        /// The rarest haircut on one skin tone is one in some thousands.
        const TRIES: usize = 200_000;
        if self.town {
            return (0..TRIES).find_map(|_| self.citizen(random.next_u32()));
        }
        (0..TRIES).find_map(|_| {
            let mut profile = random_profile(random);
            if let Some(presentation) = self.presentation {
                profile = Profile::new(profile.seed(), profile.age(), presentation);
            }
            if let Some((youngest, oldest)) = self.ages {
                // Spread as the usual ages, from 17 to 58.
                let share = f64::from(profile.age() - 17) / 42.0;
                let age = youngest + (share * f64::from(oldest - youngest + 1)) as u8;
                profile = Profile::new(profile.seed(), age.min(oldest), profile.presentation());
            }
            if let Some(kit) = self.kit {
                profile = profile.with_kit(kit);
            }
            self.suits(&profile).then_some(profile)
        })
    }

    /// The person of a seed, if it is like that.
    fn citizen(&self, seed: u32) -> Option<Profile> {
        let mut person = Profile::someone(seed);
        let (youngest, oldest) = self.ages.unwrap_or((0, u8::MAX));
        let presentation = self.presentation.unwrap_or(person.presentation());
        if !(youngest..=oldest).contains(&person.age())
            || presentation != person.presentation()
            || self.trade.is_some() && person.is_minor()
        {
            return None;
        }
        if let Some(trade) = self.trade {
            person = person.working_as(trade);
        }
        if let Some(kit) = self.kit {
            person = person.with_kit(kit);
        }
        self.suits(&person).then_some(person)
    }

    fn team(&self, seed: u32, players: usize) -> Team {
        // Half of the squads are of men.
        let presentation = self.presentation.unwrap_or(match seed % 2 {
            0 => Presentation::Feminine,
            _ => Presentation::Masculine,
        });
        let team = Team::new(seed, presentation);
        Team {
            players,
            ages: self.ages.unwrap_or(team.ages),
            kit: self.kit,
            ..team
        }
    }
}

/// A random face with a random age and presentation.
pub fn random_profile(random: &mut Randomizer) -> Profile {
    let presentations = [
        Presentation::Masculine,
        Presentation::Feminine,
        Presentation::Neutral,
    ];
    let seed = random.next_u32();
    // Mostly young players, some veterans and coaches.
    let age = 17 + (random.next_f64().powf(1.7) * 42.0) as u8;
    Profile::new(seed, age, presentations[random.below(3) as usize])
}

impl People {
    pub fn profiles(&self) -> Result<Vec<Profile>, Box<dyn Error>> {
        let Some(path) = &self.codes else {
            let wanted = &self.wanted;
            let profiles = match self.team {
                Some(players) => wanted
                    .team(self.seed, players)
                    .profiles_where(|profile| wanted.suits(profile))
                    .into_iter()
                    .map(|profile| wanted.suits(&profile).then_some(profile))
                    .collect(),
                None => {
                    let mut random = Randomizer::new(self.seed);
                    (0..self.count)
                        .map(|_| wanted.player(&mut random))
                        .collect()
                }
            };
            let profiles: Option<_> = profiles;
            return Ok(profiles.ok_or("nobody is like that: change the filters")?);
        };
        let text = std::fs::read_to_string(path)
            .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
        let (profiles, errors) = parse_codes(&text);
        match errors.is_empty() {
            true => Ok(profiles),
            false => Err(errors.join("\n").into()),
        }
    }
}

/// People prepared at once: each takes about a hundred megabytes with long
/// hair. Of faces alone more than the first number only wait for the graphics
/// card; clothes take longer to fall than to draw.
const MOST_WORKERS: [usize; 2] = [4, 7];

/// Generate on a few cores, draw on this thread, save on two more.
pub fn run(options: &Options) -> Result<(), Box<dyn Error>> {
    let profiles = options.people.profiles()?;
    let closet = match options.wear.is_empty() {
        true => Closet::default(),
        false => Closet::open()?,
    };
    let named = (options.wear.iter()).map(|name| closet.named(name));
    let garments: Vec<&Garment> = named.collect::<Result<Vec<_>, _>>()?.concat();
    std::fs::create_dir_all(&options.output)?;
    let (device, queue) = headless()?;
    let generator = FaceGenerator::new();
    let shot = |profile: &Profile| match options.shot {
        Some(shot) => shot,
        None => Shot::usual(profile, options.size),
    };
    let bodies = (profiles.iter())
        .any(|profile| shot(profile) != Shot::Plain)
        .then(|| BodyGenerator::new(&generator));
    let mut renderer = Renderer::new(&device, &queue, generator.topology());
    let camera = |shot: Shot| Camera {
        yaw: match (options.turn, shot) {
            (Some(turn), _) => turn.to_radians(),
            // The shoulders turn farther away, see `Look::turn`.
            (None, Shot::Bust) => Camera::BUST.yaw,
            (None, _) => options.camera.yaw,
        },
        ..options.camera
    };
    let view = |shot: Shot, ahead: [f64; 2]| View {
        camera: camera(shot),
        lighting: options.lighting,
        framing: match shot {
            Shot::Whole if options.film.is_some() => Framing::Film {
                height: film_height(options.pose),
                ahead: ahead.map(|way| (way * 1000.0).round() as u32),
            },
            Shot::Whole => Framing::Figure,
            _ => Framing::Portrait,
        },
        width: options.size,
        height: options.size,
        draft: false,
    };
    let detail = if options.size <= SMALL {
        Detail::Reduced
    } else {
        Detail::Full
    };
    let workers = std::thread::available_parallelism()?
        .get()
        .saturating_sub(2)
        // Large pictures need the memory themselves, and drawing them takes longer.
        .clamp(
            1,
            match options.size > 1000 {
                true => 2,
                false => MOST_WORKERS[usize::from(bodies.is_some())],
            },
        );
    let start = Instant::now();

    // Every picture of a film is one of somebody at another moment.
    let frames = options.film.map_or(1, |seconds| {
        ((seconds * RATE).round() as usize).clamp(1, 60 * RATE as usize)
    });
    let takes = match options.film {
        Some(_) => options.takes.clamp(1, 32),
        None => 1,
    };
    // Which picture of whom a number stands for, and the share of the time that
    // the shutter is open when it is taken.
    let taken = |index: usize| {
        let (picture, take) = (index / takes, index % takes);
        let share = |take: usize| OPEN * take as f64 / takes as f64;
        let open = [take, take + 1].map(share);
        (picture / frames, picture % frames, open)
    };
    // How fast (units of the mesh per second) everybody comes ahead.
    let speeds: Vec<f64> = match (&bodies, options.film) {
        (Some(bodies), Some(_)) => (profiles.iter())
            .map(|profile| bodies.speed(&generator, profile, options.pose))
            .collect(),
        _ => vec![0.0; profiles.len()],
    };
    let next = AtomicUsize::new(0);
    // Every worker already holds a finished face, of tens of megabytes when it
    // has long hair: none wait in between.
    let (face_sender, faces) = mpsc::sync_channel(0);
    let (picture_sender, pictures) = mpsc::sync_channel::<(usize, Vec<u8>)>(workers);
    let pictures = Mutex::new(pictures);
    let failures = Mutex::new(Vec::new());
    // Pictures of films that lack some of their takes.
    let exposures = Mutex::new(HashMap::new());
    std::thread::scope(|scope| -> Result<(), Box<dyn Error>> {
        for _ in 0..workers {
            let sender = face_sender.clone();
            scope.spawn(|| {
                let sender = sender;
                while let index = next.fetch_add(1, Ordering::Relaxed)
                    && let (person, frame, open) = taken(index)
                    && let Some(profile) = profiles.get(person)
                {
                    // Drawing stopped after an error.
                    let shot = shot(profile);
                    let expression = options.expression.unwrap_or(match shot {
                        Shot::Whole => options.pose.expression(profile),
                        _ => Expression::of(profile),
                    });
                    let seconds = (frame as f64 + open[0]) / RATE;
                    let expression = match options.film {
                        Some(_) => expression.alive(profile, seconds),
                        None => expression,
                    };
                    let gaze = options.gaze.unwrap_or(match shot {
                        // Into the camera, as in any portrait.
                        _ if profile.variation().is_some() => camera(shot).met(),
                        _ => Gaze::of(profile),
                    });
                    let player = match &bodies {
                        Some(bodies) if shot != Shot::Plain => {
                            let look = Look {
                                expression,
                                gaze,
                                clothes: options.clothes.unwrap_or(Clothes::usual(profile)),
                                pose: options.pose,
                                moment: options.film.map(|_| (seconds * 1000.0).round() as u16),
                                turn: options.trunk.unwrap_or(match shot {
                                    Shot::Bust => camera(shot).trunk(),
                                    _ => 0,
                                }),
                                bust: shot == Shot::Bust,
                                detail,
                            };
                            let own: Vec<&Garment> = (garments.iter().copied())
                                .filter(|garment| garment.suits(profile))
                                .collect();
                            let figure = bodies.wearing(&generator, profile, look, &own);
                            let sheets: Vec<_> =
                                figure.worn.into_iter().map(|worn| worn.sheet).collect();
                            (figure.face, Some((figure.body, figure.scale, sheets)))
                        }
                        _ => {
                            let face = generator.generate_with(profile, expression, gaze, detail);
                            (face, None)
                        }
                    };
                    if sender.send((index, player)).is_err() {
                        break;
                    }
                }
            });
        }
        drop(face_sender);
        for _ in 0..2 {
            scope.spawn(|| {
                loop {
                    let picture = pictures.lock().unwrap().recv();
                    let Ok((index, mut pixels)) = picture else {
                        break;
                    };
                    let (person, frame, _) = taken(index);
                    if takes > 1 {
                        let mut exposures = exposures.lock().unwrap();
                        let exposure = (exposures.entry(index / takes))
                            .or_insert_with(|| Exposure::new(pixels.len()));
                        exposure.add(&pixels);
                        if exposure.takes < takes {
                            continue;
                        }
                        let whole = exposures.remove(&(index / takes)).unwrap();
                        drop(exposures);
                        pixels = whole.picture();
                    }
                    let mut path = options.output.join(file_name(&profiles[person]));
                    if options.film.is_some() {
                        path = path.with_extension("").join(format!("{frame:04}.png"));
                    }
                    if let Err(error) = save_png(&path, options.size, options.size, &pixels) {
                        failures
                            .lock()
                            .unwrap()
                            .push(format!("{}: {error}", path.display()));
                    }
                }
            });
        }
        let pictures = picture_sender;
        let faces = faces;
        // While one picture is drawn, the next person is loaded.
        let mut drawing: Option<(usize, Readback)> = None;
        let mut done = 0;
        let mut finish = |(index, picture): (usize, Readback)| -> Result<(), Box<dyn Error>> {
            pictures.send((index, picture.wait(&device)?))?;
            done += 1;
            if done % (100 * takes) == 0 {
                println!("{} of {}", done / takes, profiles.len() * frames);
            }
            Ok(())
        };
        for (index, (face, body)) in faces.iter() {
            let model = match &body {
                Some((body, scale, sheets)) => {
                    let sheets: Vec<_> = sheets.iter().map(|sheet| &**sheet).collect();
                    renderer.load_wearing(&face, body, *scale, &sheets)
                }
                None => renderer.load(&face),
            };
            let scale = body.as_ref().map_or(1.0, |(_, scale, _)| *scale);
            drop((face, body));
            let (person, frame, open) = taken(index);
            let ahead = open.map(|open| speeds[person] * scale * (frame as f64 + open) / RATE);
            let portrait = renderer.draw(&model, view(shot(&profiles[person]), ahead));
            let next = (index, renderer.read(&portrait));
            if let Some(last) = drawing.replace(next) {
                finish(last)?;
            }
        }
        if let Some(last) = drawing {
            finish(last)?;
        }
        Ok(())
    })?;
    let failures = failures.into_inner().unwrap();
    if !failures.is_empty() {
        return Err(failures.join("\n").into());
    }
    let codes: String = profiles
        .iter()
        .map(|profile| format!("{profile}\n"))
        .collect();
    std::fs::write(options.output.join("codes.txt"), codes)?;
    let seconds = start.elapsed().as_secs_f64();
    println!(
        "{} portraits in {seconds:.1} s: {}",
        profiles.len() * frames,
        options.output.display()
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy_face::Extra;

    #[test]
    fn players_are_as_wanted() {
        let wanted = Wanted {
            presentation: Some(Presentation::Feminine),
            ages: Some((18, 35)),
            skin: Some((6, 8)),
            hair: Some("box-braids".into()),
            ..Wanted::default()
        };
        let mut random = Randomizer::new(5);
        for _ in 0..20 {
            let player = wanted.player(&mut random).unwrap();
            assert_eq!(player.presentation(), Presentation::Feminine);
            assert!((18..=35).contains(&player.age()));
            assert!((5..=7).contains(&player.get(Feature::Skin)));
            assert_eq!(player.haircut_name(), Some("hair/box-braids-01"));
        }
        let nobody = Wanted {
            hair: Some("no such cut".into()),
            ..Wanted::default()
        };
        assert!(nobody.player(&mut random).is_none());
    }

    #[test]
    fn people_of_a_town_are_as_wanted() {
        let children = Wanted {
            town: true,
            ages: Some((6, 12)),
            ..Wanted::default()
        };
        let guards = Wanted {
            town: true,
            presentation: Some(Presentation::Feminine),
            trade: Some(10),
            ..Wanted::default()
        };
        let mut random = Randomizer::new(5);
        for _ in 0..20 {
            let child = children.player(&mut random).unwrap();
            assert!((6..=12).contains(&child.age()) && child.is_citizen());
            let guard = guards.player(&mut random).unwrap();
            assert_eq!(guard.extra(Extra::Trade), 10);
            assert!(!guard.is_minor());
        }
    }

    #[test]
    fn takes_add_up_as_light() {
        let mut exposure = Exposure::new(4);
        exposure.add(&[0, 128, 255, 255]);
        assert_eq!(exposure.picture(), [0, 128, 255, 255]);
        exposure.add(&[255, 128, 0, 255]);
        // Half of the light is 188 in a file, not 128.
        assert_eq!(exposure.picture(), [188, 128, 188, 255]);
    }

    #[test]
    fn without_filters_the_faces_stay() {
        let (mut a, mut b) = (Randomizer::new(3), Randomizer::new(3));
        for _ in 0..20 {
            assert_eq!(
                Wanted::default().player(&mut a),
                Some(random_profile(&mut b))
            );
        }
    }
}
