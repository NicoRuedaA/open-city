//! A squad: players that share a kit and do not look alike.

use crate::extras::{Extra, long_trousers, team_look};
use crate::feature::Feature;
use crate::profile::{Kit, Presentation, Profile};
use crate::random::{Randomizer, hash_seed};

/// Most players with the same haircut.
const SAME_CUT: usize = 2;

/// How to make a [`Team`].
#[derive(Clone, Copy, Debug)]
pub struct Team {
    pub seed: u32,
    /// Players, goalkeepers included.
    pub players: usize,
    pub presentation: Presentation,
    /// Youngest and oldest.
    pub ages: (u8, u8),
    /// `None` for colors of its own.
    pub kit: Option<Kit>,
}

impl Team {
    pub fn new(seed: u32, presentation: Presentation) -> Self {
        Self {
            seed,
            players: 25,
            presentation,
            ages: (17, 37),
            kit: None,
        }
    }

    /// Goalkeepers in a squad: 3 of 25.
    pub fn goalkeepers(&self) -> usize {
        (self.players * 3)
            .div_ceil(25)
            .clamp(1, 3)
            .min(self.players)
    }

    /// The players, goalkeepers first.
    pub fn profiles(&self) -> Vec<Profile> {
        self.profiles_where(|_| true)
    }

    /// The players, all of which pass a test. A test that nobody passes ends
    /// in players that do not.
    pub fn profiles_where(&self, wanted: impl Fn(&Profile) -> bool) -> Vec<Profile> {
        /// Faces to look at for each place, and how many of them to be strict.
        const TRIES: usize = 4000;
        let mut random = Randomizer::new(hash_seed(&format!("{}:squad", self.seed)));
        let ((primary, secondary), look) = team_look(self.seed);
        let kit = self.kit.unwrap_or(Kit { primary, secondary });
        let keepers = self.goalkeepers();

        // Shirt numbers: 1 for the first goalkeeper, 2 to 11 for the next
        // players, and then any up to 99, mostly low ones.
        let mut free: Vec<u8> = (2..=99).collect();
        let mut numbers = vec![0; self.players];
        for (place, number) in numbers.iter_mut().enumerate() {
            let index = match place {
                0 => {
                    *number = 1;
                    continue;
                }
                _ if place < keepers => 10 + random.below(19) as usize,
                _ if place < keepers + 10 => 0,
                _ => (random.next_f64().powi(3) * free.len() as f64) as usize,
            };
            *number = free.remove(index.min(free.len() - 1));
        }
        let captain = random.below(self.players as u32) as usize;

        let mut players: Vec<Profile> = Vec::with_capacity(self.players);
        let (youngest, oldest) = (self.ages.0.min(self.ages.1), self.ages.1.max(self.ages.0));
        for (place, &number) in numbers.iter().enumerate() {
            let mut chosen = None;
            for attempt in 0..TRIES {
                let years = f64::from(oldest - youngest) + 1.0;
                let age = youngest + (random.next_f64().powf(1.4) * years) as u8;
                let face = Profile::new(random.next_u32(), age.min(oldest), self.presentation);
                if !wanted(&face) {
                    continue;
                }
                chosen = Some(face);
                let cut = face.haircut();
                let same = players.iter().filter(|other| other.haircut() == cut);
                let twin = same.clone().any(|other| {
                    other.get(Feature::HairColor) == face.get(Feature::HairColor)
                        && other.beard_cut() == face.beard_cut()
                });
                // With few cuts to choose from, two alike are better than none.
                if (same.count() < SAME_CUT && !twin) || attempt > TRIES / 2 {
                    break;
                }
            }
            let mut face = chosen
                .unwrap_or_else(|| Profile::new(random.next_u32(), youngest, self.presentation));
            face = face.with_kit(kit);
            for (item, value) in look {
                face = face.with_extra(item, value);
            }
            let role = u8::from(place == captain) + 2 * u8::from(place < keepers);
            if place < keepers && long_trousers(face.seed()) {
                face = face.with_extra(Extra::Shorts, 3);
            }
            players.push(
                face.with_extra(Extra::Role, role)
                    .with_extra(Extra::Number, number),
            );
        }
        players
    }
}
