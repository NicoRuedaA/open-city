//! Leer los paquetes `.npc`.
//!
//! Un paquete es una lista (JSON) y, detrás, cada movimiento comprimido por su cuenta. Dentro, los
//! giros van en enteros cortos: el de cada hueso, contado desde el que lo sujeta y sobre los ejes del
//! mundo.

use crate::{Move, Rest};
use glam::{Quat, Vec3};
use serde_json::Value;
use std::collections::BTreeMap;
use std::fmt;
use std::io::Read;
use std::sync::Arc;

/// Cada movimiento viene hecho para un hombre y para una mujer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Sex {
    Male,
    Female,
}

impl Sex {
    pub const ALL: [Sex; 2] = [Sex::Male, Sex::Female];

    const fn key(self) -> &'static str {
        match self {
            Sex::Male => "h",
            Sex::Female => "m",
        }
    }
}

#[derive(Debug)]
pub enum Error {
    /// El archivo no tiene la forma que se espera. Dice qué falla.
    Broken(&'static str),
    Unknown(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Error::Broken(what) => write!(f, "paquete de movimientos estropeado: {what}"),
            Error::Unknown(name) => write!(f, "no hay ningún movimiento que se llame {name}"),
        }
    }
}

impl std::error::Error for Error {}

struct Place {
    start: usize,
    size: usize,
    body: Arc<Rest>,
}

/// Un paquete abierto. Los movimientos siguen comprimidos hasta que se piden.
pub struct Pack {
    bytes: Vec<u8>,
    list: BTreeMap<String, [Place; 2]>,
}

/// Lo más que puede ocupar un movimiento abierto. El mayor de la biblioteca no llega a la décima parte.
const MOST: u64 = 64 << 20;

fn word(bytes: &[u8], at: usize) -> Result<usize, Error> {
    let four = bytes.get(at..at + 4).ok_or(Error::Broken("acaba antes de tiempo"))?;
    Ok(u32::from_le_bytes([four[0], four[1], four[2], four[3]]) as usize)
}

fn json(bytes: &[u8]) -> Result<Value, Error> {
    serde_json::from_slice(bytes).map_err(|_| Error::Broken("la ficha no se entiende"))
}

fn numbers<const N: usize>(value: &Value) -> Result<[f32; N], Error> {
    let list = value.as_array().filter(|list| list.len() == N).ok_or(Error::Broken("medidas de un hueso"))?;
    Ok(std::array::from_fn(|k| list[k].as_f64().unwrap_or(0.0) as f32))
}

fn body(value: &Value) -> Result<Rest, Error> {
    let own = value["huesos"].as_array().ok_or(Error::Broken("sin huesos"))?;
    let still = value["r"].as_array().filter(|list| list.len() == own.len()).ok_or(Error::Broken("sin postura de pie"))?;
    let mut rest = Rest::default();
    for (k, (bone, still)) in own.iter().zip(still).enumerate() {
        let parent = bone["padre"].as_i64().unwrap_or(-1);
        let parent = usize::try_from(parent).ok();
        if parent.is_some_and(|parent| parent >= k) {
            return Err(Error::Broken("un hueso cuelga de otro que viene después"));
        }
        rest.names.push(bone["nombre"].as_str().ok_or(Error::Broken("hueso sin nombre"))?.to_owned());
        rest.parents.push(parent);
        rest.turns.push(Quat::from_array(numbers(&still["q"])?).normalize());
        rest.places.push(Vec3::from_array(numbers(&still["p"])?));
    }
    Ok(rest)
}

impl Pack {
    pub fn open(bytes: Vec<u8>) -> Result<Self, Error> {
        let start = word(&bytes, 0)? + 4;
        let head = json(bytes.get(4..start).ok_or(Error::Broken("acaba antes de tiempo"))?)?;
        let bodies = head["referencias"].as_object().ok_or(Error::Broken("sin cuerpos"))?;
        let bodies: BTreeMap<&String, Arc<Rest>> = bodies.iter().map(|(id, own)| Ok((id, Arc::new(body(own)?)))).collect::<Result<_, Error>>()?;
        let mut list = BTreeMap::new();
        for (name, own) in head["lista"].as_object().ok_or(Error::Broken("sin lista"))? {
            let place = |sex: Sex| -> Result<Place, Error> {
                let own = &own[sex.key()];
                let number = |k: usize| own[k].as_u64().ok_or(Error::Broken("sitio de un movimiento"));
                let body = own[2].as_str().and_then(|id| bodies.get(&id.to_owned())).ok_or(Error::Broken("un movimiento sin cuerpo"))?;
                let (from, size) = (number(0)? as usize, number(1)? as usize);
                let end = start.checked_add(from).and_then(|at| at.checked_add(size));
                if end.is_none_or(|end| end > bytes.len()) {
                    return Err(Error::Broken("un movimiento se sale del archivo"));
                }
                Ok(Place { start: start + from, size, body: body.clone() })
            };
            list.insert(name.clone(), [place(Sex::Male)?, place(Sex::Female)?]);
        }
        Ok(Self { bytes, list })
    }

    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.list.keys().map(String::as_str)
    }

    pub fn has(&self, name: &str) -> bool {
        self.list.contains_key(name)
    }

    /// Descomprime un movimiento.
    pub fn read(&self, name: &str, sex: Sex) -> Result<Move, Error> {
        let place = &self.list.get(name).ok_or_else(|| Error::Unknown(name.to_owned()))?[sex as usize];
        let mut bytes = Vec::new();
        flate2::read::GzDecoder::new(&self.bytes[place.start..place.start + place.size])
            .take(MOST)
            .read_to_end(&mut bytes)
            .map_err(|_| Error::Broken("un movimiento no se descomprime"))?;
        if bytes.get(..4) != Some(b"NPC\x01") {
            return Err(Error::Broken("versión desconocida"));
        }
        let size = word(&bytes, 4)?;
        let head = json(bytes.get(8..8 + size).ok_or(Error::Broken("acaba antes de tiempo"))?)?;
        let base = (size + 11) & !3;
        // Un bloque de números: dice de qué tipo son, dónde empiezan y cuántos hay.
        let block = |value: &Value, kind: &str, wide: usize| -> Result<&[u8], Error> {
            let number = |key: &str| value[key].as_u64().map(|v| v as usize);
            let (Some(from), Some(count), true) = (number("inicio"), number("largo"), value["tipo"] == kind) else {
                return Err(Error::Broken("un bloque de números"));
            };
            bytes.get(base + from..base + from + count * wide).ok_or(Error::Broken("un bloque se sale del movimiento"))
        };
        let frames = head["n"].as_u64().unwrap_or(0) as usize;
        let hips: Vec<Vec3> = block(&head["raiz"], "Float32Array", 4)?
            .as_chunks::<12>()
            .0
            .iter()
            .map(|b| Vec3::from_array(std::array::from_fn(|k| f32::from_le_bytes([b[k * 4], b[k * 4 + 1], b[k * 4 + 2], b[k * 4 + 3]]))))
            .collect();
        let own = head["giros"].as_array().ok_or(Error::Broken("sin giros"))?;
        if own.len() != place.body.names.len() || frames == 0 || hips.len() != frames {
            return Err(Error::Broken("no cuadran huesos o momentos"));
        }
        let mut turns: Vec<Vec<Quat>> = Vec::with_capacity(own.len());
        for (bone, own) in own.iter().enumerate() {
            let steps: Vec<Quat> = block(own, "Int16Array", 2)?
                .as_chunks::<8>()
                .0
                .iter()
                .map(|b| {
                    let v: [f32; 4] = std::array::from_fn(|k| f32::from(i16::from_le_bytes([b[k * 2], b[k * 2 + 1]])));
                    Quat::from_array(v).normalize()
                })
                .collect();
            // Un hueso que no se mueve trae un solo giro.
            if steps.len() != frames && steps.len() != 1 {
                return Err(Error::Broken("a un hueso le faltan momentos"));
            }
            let above = place.body.parents[bone];
            let turned = (0..frames).map(|k| {
                let step = steps[k.min(steps.len() - 1)];
                above.map_or(step, |above| (turns[above][k] * step).normalize())
            });
            let turned = turned.collect();
            turns.push(turned);
        }
        Ok(Move {
            name: name.to_owned(),
            seconds: head["segundos"].as_f64().unwrap_or(0.0) as f32,
            looped: head["bucle"] == true,
            speed: head["velocidad"].as_f64().unwrap_or(0.0) as f32,
            body: place.body.clone(),
            turns,
            hips,
        })
    }
}
