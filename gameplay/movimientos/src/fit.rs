//! Llevar un movimiento al cuerpo de otra persona.

use crate::Move;
use glam::{Mat3, Quat, Vec3};

/// Un esqueleto de pie y quieto. Los huesos se llaman como en los modelos (`Bip01 R Hand`) y cada uno
/// va detrás del que lo sujeta. Giros y sitios, vistos desde el mundo.
#[derive(Clone, Debug, Default)]
pub struct Rest {
    pub names: Vec<String>,
    pub parents: Vec<Option<usize>>,
    pub turns: Vec<Quat>,
    pub places: Vec<Vec3>,
}

/// Un movimiento listo para un esqueleto, como lo guarda un modelo.
#[derive(Clone, Debug)]
pub struct Fitted {
    pub times: Vec<f32>,
    /// Sitio de la cadera en cada momento.
    pub hips: Vec<Vec3>,
    /// Por cada hueso, su giro en cada momento visto desde el que lo sujeta.
    pub turns: Vec<Vec<Quat>>,
}

/// Hacia dónde apunta cada hueso: a la articulación siguiente.
const AHEAD: [(&str, &str); 5] = [("Clavicle", "UpperArm"), ("UpperArm", "Forearm"), ("Forearm", "Hand"), ("Thigh", "Calf"), ("Calf", "Foot")];

/// Altura (m) sobre su sitio hasta la que un pie se da por apoyado, y a partir de la que va por el aire.
const STANDS: f32 = 0.03;
const FLIES: f32 = 0.12;

impl Rest {
    /// Añade un hueso, con su giro y su sitio vistos desde el que lo sujeta, como en un modelo.
    pub fn push(&mut self, name: &str, parent: Option<usize>, turn: Quat, place: Vec3) {
        let (above, from) = parent.map_or((Quat::IDENTITY, Vec3::ZERO), |parent| (self.turns[parent], self.places[parent]));
        self.names.push(name.to_owned());
        self.parents.push(parent);
        self.turns.push((above * turn).normalize());
        self.places.push(from + above * place);
    }

    pub fn number(&self, bone: &str) -> Option<usize> {
        self.names.iter().position(|name| name.strip_prefix("Bip01 ").unwrap_or(name) == bone)
    }

    fn place(&self, bone: &str) -> Option<Vec3> {
        self.number(bone).map(|k| self.places[k])
    }

    /// Lo largas que son las piernas, con el tobillo.
    pub fn leg(&self) -> f32 {
        let [Some(hip), Some(knee), Some(ankle)] = ["R Thigh", "R Calf", "R Foot"].map(|name| self.place(name)) else {
            return 1.0;
        };
        hip.distance(knee) + knee.distance(ankle) + ankle.y
    }

    /// Cómo está puesta una mano: hacia dónde van los dedos y hacia dónde mira la palma.
    fn hand(&self, side: &str) -> Option<Quat> {
        let place = |part: &str| self.place(&format!("{side} {part}"));
        let along = (place("Finger2")? - place("Hand")?).try_normalize()?;
        let across = place("Finger1")? - place("Finger4")?;
        let across = (across - along * along.dot(across)).try_normalize()?;
        Some(Quat::from_mat3(&Mat3::from_cols(along, across, along.cross(across))))
    }

    /// Por cada hueso, el giro que lo pone como está en `body` de pie y quieto.
    fn towards(&self, body: &Rest) -> Vec<Quat> {
        let mut swings = vec![Quat::IDENTITY; self.names.len()];
        for bone in 0..self.names.len() {
            let name = self.names[bone].strip_prefix("Bip01 ").unwrap_or(&self.names[bone]);
            let Some((side, part)) = name.split_once(' ') else { continue };
            let way = |own: &Rest, from: &str, to: &str| (own.place(&format!("{side} {to}"))? - own.place(&format!("{side} {from}"))?).try_normalize();
            if let Some((from, to)) = AHEAD.iter().find(|(from, _)| *from == part) {
                if let (Some(own), Some(there)) = (way(self, from, to), way(body, from, to)) {
                    swings[bone] = Quat::from_rotation_arc(own, there);
                }
            } else if part == "Hand" {
                if let (Some(own), Some(there)) = (self.hand(side), body.hand(side)) {
                    swings[bone] = there * own.inverse();
                }
            } else if part.starts_with("Finger") {
                // Los dedos van con la mano.
                swings[bone] = self.number(&format!("{side} Hand")).map_or(Quat::IDENTITY, |hand| swings[hand]);
            }
        }
        swings
    }
}

impl Move {
    /// El mismo movimiento en otro cuerpo.
    pub fn fit(&self, rest: &Rest) -> Fitted {
        let frames = self.frames();
        let swings = rest.towards(&self.body);
        let source: Vec<Option<usize>> = rest.names.iter().map(|name| self.body.names.iter().position(|own| own == name)).collect();
        // Cómo queda cada hueso, visto desde el mundo.
        let mut world: Vec<Vec<Quat>> = Vec::with_capacity(rest.names.len());
        let mut turns: Vec<Vec<Quat>> = Vec::with_capacity(rest.names.len());
        for bone in 0..rest.names.len() {
            let above = rest.parents[bone];
            let still = above.map_or(rest.turns[bone], |above| rest.turns[above].inverse() * rest.turns[bone]);
            let own: Vec<Quat> = (0..frames)
                .map(|k| match source[bone] {
                    Some(there) => (self.turns[there][k] * swings[bone] * rest.turns[bone]).normalize(),
                    // Lo que el original no tiene (un bolso, la cola) va fijo a donde cuelga.
                    None => above.map_or(rest.turns[bone], |above| (world[above][k] * still).normalize()),
                })
                .collect();
            let mut last = Quat::IDENTITY;
            let local = own.iter().enumerate().map(|(k, &turn)| {
                let turn = above.map_or(turn, |above| (world[above][k].inverse() * turn).normalize());
                // El mismo giro se puede escribir de dos formas: la más cercana a la anterior no da tirones.
                last = if turn.dot(last) < 0.0 { -turn } else { turn };
                last
            });
            turns.push(local.collect());
            world.push(own);
        }
        let long = rest.leg() / self.body.leg();
        let mut hips: Vec<Vec3> = self.hips.iter().map(|step| rest.places[0] + *step * long).collect();
        self.settle(rest, &world, &mut hips, long);
        let mut fitted = Fitted { times: self.times(), hips, turns };
        fitted.hang(rest);
        fitted
    }

    /// Los pies que en el original pisan, que pisen también aquí.
    fn settle(&self, rest: &Rest, world: &[Vec<Quat>], hips: &mut [Vec3], long: f32) {
        // Lo que ha subido cada tobillo y cada punta desde que estaba quieto. Se queda con lo más bajo.
        let lowest = |body: &Rest, turned: &dyn Fn(usize) -> Quat, hip: Vec3| -> f32 {
            let mut places = Vec::with_capacity(body.names.len());
            let mut low = f32::MAX;
            for bone in 0..body.names.len() {
                let place = match body.parents[bone] {
                    None => hip,
                    Some(above) => places[above] + turned(above) * (body.places[bone] - body.places[above]),
                };
                places.push(place);
                if body.names[bone].ends_with(" Foot") || body.names[bone].ends_with(" Toe0") {
                    low = low.min(place.y - body.places[bone].y);
                }
            }
            low
        };
        for (k, hip) in hips.iter_mut().enumerate() {
            let there = lowest(&self.body, &|bone| self.turns[bone][k], self.body.places[0] + self.hips[k]);
            let here = lowest(rest, &|bone| world[bone][k] * rest.turns[bone].inverse(), *hip);
            let flies = ((there.abs() - STANDS) / (FLIES - STANDS)).clamp(0.0, 1.0);
            hip.y += (there * long - here) * (1.0 - flies);
        }
    }
}

impl Fitted {
    /// La tela que cuelga por delante y por detrás de las piernas: a la de delante la empuja la pierna
    /// más adelantada, y a la de detrás, la más retrasada.
    fn hang(&mut self, rest: &Rest) {
        let [Some(front), Some(back)] = ["Drape Front", "Drape Back"].map(|name| rest.number(name)) else { return };
        let legs = ["R", "L"].map(|side| ["Thigh", "Calf"].map(|part| rest.number(&format!("{side} {part}"))));
        let swing = |way: Vec3| way.z.atan2(-way.y);
        for k in 0..self.times.len() {
            let mut most = [0.0f32; 2];
            for leg in legs {
                let [Some(thigh), Some(calf)] = leg else { return };
                let still = rest.places[calf] - rest.places[thigh];
                // La pierna cuelga de la espalda y la tela, de la cadera: se mira desde la cadera.
                let mut turn = self.turns[thigh][k];
                let mut above = rest.parents[thigh];
                while let Some(bone) = above.filter(|&bone| rest.parents[bone].is_some()) {
                    turn = self.turns[bone][k] * turn;
                    above = rest.parents[bone];
                }
                let now = rest.turns[0] * turn * rest.turns[thigh].inverse() * still;
                let step = swing(now) - swing(still);
                most = [most[0].max(step), most[1].min(step)];
            }
            for (bone, step) in [(front, most[0]), (back, most[1])] {
                // Sentado o tumbado las piernas pasan de la horizontal: la tela no da la vuelta.
                let turn = Quat::from_rotation_x(-step.clamp(-1.9, 1.9));
                self.turns[bone][k] = (rest.turns[0].inverse() * turn * rest.turns[bone]).normalize();
            }
        }
    }
}
