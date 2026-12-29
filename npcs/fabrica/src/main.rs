//! Fabrica las personas de Open City: el generador inventa a cada una y aquí se
//! convierte en un modelo como los que el juego ya sabe mover y dibujar.
//!
//! La misma lista de semillas da siempre las mismas personas. Ver `README.md`.

mod esqueleto;
mod glb;
mod malla;
mod pelo;
mod pintura;

use body_core::{BodyGenerator, Clothes, Figure, GarmentKind, Look, Material, Pose, Rig, Worn};
use closet::Closet;
use esqueleto::{Donor, Skeleton};
use face_core::{
    Detail, Expression, Extra, FaceGenerator, Feature, Gaze, Measure, Presentation, Profile, Trait,
};
use face_render::{AtlasPart, Component, Renderer, headless};
use glam::{DMat4, DQuat, DVec3, Vec3};
use malla::{Part, Shape, Vertex, Weights, strongest};
use meshopt::SimplifyVertex;
use pelo::{Ground, Strand, Tones};
use pintura::Canvas;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

/// Triángulos de cada pieza en los tres niveles de detalle. Las sumas quedan
/// por debajo de lo que admite `city_tools validate` (15000, 5000 y 2500).
struct Budget {
    skin: usize,
    eyes: usize,
    body: usize,
    frame: usize,
    hat: usize,
    bun: usize,
    shell: usize,
    /// Tiras de pelo, tramos de cada una y cuánto se ensanchan.
    cards: (usize, usize, f32),
    beard: (usize, usize, f32),
}

const BUDGETS: [Budget; 3] = [
    Budget {
        skin: 3400,
        eyes: 280,
        body: 6400,
        frame: 500,
        hat: 600,
        bun: 260,
        shell: 1300,
        cards: (170, 5, 1.0),
        beard: (110, 2, 1.0),
    },
    Budget {
        skin: 1050,
        eyes: 100,
        body: 2350,
        frame: 140,
        hat: 220,
        bun: 90,
        shell: 420,
        cards: (60, 3, 1.7),
        beard: (30, 2, 1.8),
    },
    Budget {
        skin: 520,
        eyes: 40,
        body: 1200,
        frame: 60,
        hat: 120,
        bun: 40,
        shell: 200,
        cards: (32, 2, 2.4),
        beard: (0, 1, 1.0),
    },
];

/// Velocidad (m/s) a la que andan las animaciones de los modelos de origen.
const FEMALE_WALK: f64 = 1.214;
const MALE_WALK: f64 = 1.012;

/// Por debajo de este largo medio (m) el pelo va solo pintado.
const SHORT: f32 = 0.012;

/// Lado al que se pintan las texturas: el color se guarda a la mitad y el
/// relieve a la cuarta parte.
const BAKED: usize = 2048;
/// Y las del cuerpo en cada nivel de detalle, con su nombre.
const SHEETS: [usize; 3] = [2048, 1024, 1024];
const CLOTHES: [&str; 3] = ["body", "mid", "far"];

/// Alguien del censo.
struct Person {
    id: String,
    seed: u32,
    profile: Profile,
    /// Oficio que se le ha dado, si no va a su aire.
    trade: Option<&'static str>,
    /// Prendas y complementos hechos fuera que lleva (`ropa.json`).
    wears: Vec<String>,
}

/// Oficios que se ven por la calle, con su número en el generador.
const TRADES: [(u8, &str); 6] = [
    (4, "builder"),
    (6, "courier"),
    (7, "street-cleaner"),
    (5, "waiter"),
    (2, "nurse"),
    (8, "mechanic"),
];

/// Vecinos de un pueblo español, tantos de cada edad y sexo como en la calle,
/// pero solo adultos: en el juego se les puede atropellar y disparar.
fn census(civilians: usize, police: usize) -> Vec<Person> {
    let adults = |from: u32, ages: std::ops::RangeInclusive<u8>| {
        (from..).filter_map(move |seed| {
            let profile = Profile::someone(seed);
            (!profile.is_minor() && ages.contains(&profile.age())).then_some((seed, profile))
        })
    };
    let mut free = 0;
    let mut people: Vec<Person> = adults(1000, 18..=85)
        .take(civilians)
        .enumerate()
        .map(|(k, (seed, profile))| {
            // De los que están en edad, uno de cada cuatro va a trabajar.
            free += usize::from(profile.age() < 66);
            let trade = (profile.age() < 66 && free % 4 == 0)
                .then(|| TRADES[(free / 4 - 1) % TRADES.len()]);
            Person {
                id: format!("Vecino_{:02}", k + 1),
                seed,
                profile: trade.map_or(profile, |(number, _)| profile.working_as(number)),
                trade: trade.map(|(_, name)| name),
                wears: vec![],
            }
        })
        .collect();
    people.extend(
        adults(9000, 24..=55)
            .take(police)
            .enumerate()
            .map(|(k, (seed, profile))| Person {
                id: format!("Policia_{:02}", k + 1),
                seed,
                profile: profile.working_as(1),
                trade: Some("police"),
                wears: vec![],
            }),
    );
    people
}

/// Quien lleva el jugador: gordo, calvo y con barba, en camiseta y vaqueros.
fn hero() -> Person {
    let seed = 502;
    let usual = Profile::citizen(seed, 46, Presentation::Masculine);
    let body = [
        (Measure::Height, 176),
        (Measure::Weight, 100),
        (Measure::Waist, 100),
        (Measure::Muscle, 45),
    ]
    .into_iter()
    .fold(usual.physique(), |body, (measure, value)| {
        body.with(measure, value)
    });
    let clothes = [
        (Extra::StreetTop, "t-shirt"),
        (Extra::StreetColor, "burgundy"),
        (Extra::StreetPattern, "plain"),
        (Extra::StreetBottom, "jeans"),
        (Extra::BottomColor, "indigo"),
        (Extra::StreetShoes, "court"),
    ];
    let bare = [Feature::HairVisible, Feature::Headwear, Feature::Glasses]
        .into_iter()
        .fold(usual, |profile, feature| profile.with(feature, 0));
    let profile = clothes.into_iter().fold(bare, |profile, (item, name)| {
        let value = item.names().iter().position(|own| *own == name);
        profile.with_extra(item, value.expect("una prenda del generador") as u8)
    });
    Person {
        id: "Protagonista".into(),
        seed,
        profile: profile.with_trait(Trait::Fullness, 95).with_physique(body),
        trade: Some("player"),
        wears: vec![],
    }
}

/// El chaval que combate a farmear aura en la plaza (`city_app::aura`). Es el único
/// menor y no es un vecino: solo sale en ese combate. Recibe daño como cualquiera
/// (decisión 2.40). La cara es inventada, como todas.
fn kid() -> Person {
    let seed = 676;
    let usual = Profile::citizen(seed, 11, Presentation::Masculine);
    let clothes = [
        (Extra::StreetTop, "hoodie"),
        (Extra::StreetColor, "mustard"),
        (Extra::StreetPattern, "plain"),
        (Extra::StreetBottom, "joggers"),
        (Extra::BottomColor, "black"),
        (Extra::StreetShoes, "high-top"),
        (Extra::Cut, "hair/curly-fade-01"),
    ];
    let plain = [
        (Feature::HairVisible, 1),
        (Feature::Headwear, 0),
        (Feature::Glasses, 0),
    ]
    .into_iter()
    .fold(usual, |profile, (feature, value)| {
        profile.with(feature, value)
    });
    let profile = clothes.into_iter().fold(plain, |profile, (item, name)| {
        let value = item.names().iter().position(|own| *own == name);
        profile.with_extra(item, value.expect("una prenda del generador") as u8)
    });
    Person {
        id: "Chaval_67".into(),
        seed,
        profile,
        trade: Some("show"),
        wears: vec![],
    }
}

struct Workshop {
    faces: FaceGenerator,
    closet: Closet,
    bodies: BodyGenerator,
    renderer: Mutex<Renderer>,
    female: Donor,
    male: Donor,
    /// Como `male`, pero corre de verdad: el jugador va a 5 m/s.
    hero: Donor,
    /// Como `male`, con los bailes de `aura.json`.
    show: Donor,
    out: PathBuf,
    tmp: PathBuf,
    ktx: PathBuf,
}

/// Lo que sigue cada punto de la persona.
struct Binder<'a> {
    rig: &'a Rig,
    followers: Vec<usize>,
    head: usize,
    chest: usize,
    /// Hueso de la espalda, debajo del pecho.
    back: usize,
    /// Muslo y pantorrilla, de derecha a izquierda.
    legs: [[usize; 2]; 2],
    /// Dónde queda cada cadera.
    hips: [Vec3; 2],
    /// Huesos de la tela suelta, delante y detrás.
    drapes: [usize; 2],
    /// Puntos de la piel en metros del juego.
    skin: Vec<Vec3>,
    /// Lo que cuelga la barriga por delante de los muslos (m).
    overhang: f32,
}

/// Por debajo de esto (m, desde la columna) la camisa cae sobre los muslos.
const FLAT: f32 = 0.2;

fn overhang(skin: &[Vec3], hip: f32) -> f32 {
    let front = (skin.iter())
        .filter(|p| p.x.abs() < 0.12 && (0.0..0.4).contains(&(p.y - hip)))
        .map(|p| p.z);
    (front.fold(0.0, f32::max) - FLAT).max(0.0)
}

impl Binder<'_> {
    fn point(&self, point: usize) -> Vec<(usize, f32)> {
        let body = &self.rig.follows[point];
        // De la mandíbula para arriba no hay cuerpo que seguir.
        let own = match self.rig.share.get(point) {
            _ if body.is_empty() => 1.0,
            Some(&share) => share,
            None => 0.0,
        };
        let mut list: Vec<_> = body
            .iter()
            .map(|&(joint, share)| (self.followers[joint], share * (1.0 - own)))
            .collect();
        list.push((self.head, own));
        list
    }

    /// La ropa sigue a la piel que tiene debajo. `along` es la distancia por el
    /// brazo desde el hombro: evita que una manga se ate al costado.
    fn cloth(&self, position: Vec3, along: Option<f32>) -> Weights {
        let mut best = [(f32::MAX, 0usize); 5];
        for (point, skin) in self.skin.iter().enumerate() {
            if self.rig.follows[point].is_empty() {
                continue;
            }
            let mut gap = skin.distance_squared(position);
            if let Some(along) = along {
                let own = self.rig.places[point][0].max(0.0) - along.max(0.0);
                gap += own * own * 2.0;
            }
            if gap < best[4].0 {
                best[4] = (gap, point);
                best.sort_by(|a, b| a.0.total_cmp(&b.0));
            }
        }
        let list = best
            .iter()
            .filter(|(gap, _)| *gap < f32::MAX)
            .flat_map(|&(gap, point)| {
                let share = 1.0 / (gap + 1e-5);
                self.point(point)
                    .into_iter()
                    .map(move |(bone, own)| (bone, own * share))
            });
        strongest(list.collect())
    }

    /// Lo que cuelga suelto alrededor de las dos piernas (faldas, delantales,
    /// bajos de camisa): si cada punto siguiera solo a la suya, al andar se
    /// abriría por el medio. `loose` es cuánto va por libre.
    fn hang(&self, position: Vec3, weights: Weights, loose: f32) -> Weights {
        let smooth = |from: f32, to: f32, at: f32| {
            let t = ((at - from) / (to - from)).clamp(0.0, 1.0);
            t * t * (3.0 - 2.0 * t)
        };
        // Igual a todo lo ancho, o el bajo haría picos.
        let hip = self.hips[0].y;
        let legs = smooth(hip + 0.1, hip - 0.14, position.y);
        // La camisa que cuelga de una barriga no llega a apoyarse en los muslos.
        let clear = smooth(0.1, 0.2, position.z - self.hips[0].z);
        let legs = legs * (1.0 - clear * (self.overhang * 10.0).min(0.65));
        let mut list: Vec<_> = (weights.0.into_iter().zip(weights.1))
            .map(|(bone, share)| (bone as usize, share))
            .filter(|(bone, _)| !self.legs.iter().flatten().any(|leg| leg == bone))
            .collect();
        let rest: f32 = list.iter().map(|(_, share)| share).sum();
        if rest > 0.0 {
            for (_, share) in &mut list {
                *share *= (1.0 - legs) / rest;
            }
        } else {
            list.push((0, 1.0 - legs));
        }
        let [right, left] = self.hips.map(|hip| hip.x);
        let left = smooth(right, left, position.x);
        let front = smooth(-0.08, 0.08, position.z - self.hips[0].z);
        let [ahead, behind] = self.drapes;
        list.push((ahead, legs * loose * front));
        list.push((behind, legs * loose * (1.0 - front)));
        list.push((self.legs[0][0], legs * (1.0 - loose) * (1.0 - left)));
        list.push((self.legs[1][0], legs * (1.0 - loose) * left));
        strongest(list)
    }

    /// El pelo sigue a la cabeza, y el que cuelga por debajo de la nuca se queda
    /// sobre la espalda.
    fn hair(&self, position: Vec3, neck: f32) -> Weights {
        let low = ((neck + 0.02 - position.y) / 0.12).clamp(0.0, 1.0) * 0.8;
        strongest(vec![(self.head, 1.0 - low), (self.chest, low)])
    }
}

/// Prenda de fuera a la que pertenece un punto del cuerpo.
fn worn(figure: &Figure, v: u32) -> Option<&Worn> {
    figure.worn.iter().find(|own| own.vertices.contains(&v))
}

/// Distancia por el brazo y altura de un punto. En las prendas de fuera van en
/// el sitio del color.
fn spot(figure: &Figure, v: u32) -> [f32; 2] {
    let v = v as usize;
    if figure.body.surface[v][0] as i32 == Material::Made as i32 {
        let [along, height, _] = figure.body.colors[v];
        [along, height]
    } else {
        figure.body.uvs[v]
    }
}

/// Una persona a medio hacer: las piezas en su máximo detalle.
struct Pieces {
    skin: Shape,
    /// Lo que comparte textura con el cuerpo.
    others: Vec<Part>,
    /// Altura del bajo de la camisa y el de toda la ropa, sin calzado.
    top: f32,
    hem: f32,
    /// Hasta dónde llega la manga, desde el hombro.
    sleeve: f32,
    /// La camisa va por dentro del pantalón.
    tucked: bool,
    /// Altura desde la que la piel del tronco se queda: es la de un escote.
    bare: f32,
}

fn pieces(
    shop: &Workshop,
    figure: &Figure,
    overhang: f32,
    to_game: &dyn Fn(DVec3) -> DVec3,
) -> Pieces {
    let topology = shop.faces.topology();
    let face = &figure.face;
    let range = |range: &std::ops::Range<u32>| {
        topology.indices[range.start as usize..range.end as usize]
            .as_chunks::<3>()
            .0
            .iter()
            .copied()
    };
    let head = |v: u32| {
        let v = v as usize;
        let place = to_game(DVec3::from(face.positions[v].map(f64::from)));
        (place, face.normals[v], topology.uvs[v])
    };
    let inside = |v: u32| {
        let (low, high) = topology.field_ranges[1];
        low + (high - low) * f64::from(topology.fields[v as usize][1]) / 255.0
    };
    // Fuera lo que tapa el cuello de la ropa y el interior de la boca, cerrada.
    let seen = |t: &[u32; 3]| {
        t.iter().any(|&v| {
            face.bust
                .above_collar(face.positions[v as usize].map(f64::from))
                > -0.012
        }) && t.iter().any(|&v| inside(v) < 0.75)
    };
    let skin = Shape::cut(range(&topology.parts.skin).filter(seen), head);

    let solid = |mesh: &face_core::Mesh| {
        let triangles = mesh.indices.as_chunks::<3>().0.iter().copied();
        Shape::cut(triangles, |v| {
            let v = v as usize;
            (
                to_game(DVec3::from(mesh.positions[v].map(f64::from))),
                mesh.normals[v],
                mesh.uvs[v],
            )
        })
    };
    let mut others = vec![];
    let mut add = |component, shape: Shape, detail| {
        others.push(Part {
            component,
            shape,
            detail,
        });
    };
    // De los ojos solo asoma la parte de delante.
    let front = |t: &[u32; 3]| t.iter().all(|&v| face.normals[v as usize][2] > 0.15);
    add(
        Component::Eye,
        Shape::cut(range(&topology.parts.eyes).filter(front), head),
        5.0,
    );
    let bare = |t: &[u32; 3]| figure.body.surface[t[0] as usize][0] as i32 == Material::Skin as i32;
    let triangles = figure.body.indices.as_chunks::<3>().0;
    let body = |list: Vec<[u32; 3]>| {
        Shape::cut(list.into_iter(), |v| {
            let v = v as usize;
            let mesh = &figure.body;
            (
                to_game(DVec3::from(mesh.positions[v].map(f64::from))),
                mesh.normals[v],
                mesh.uvs[v],
            )
        })
    };
    let own = &figure.body;
    // La ropa se corta por el cuello, menos sus bordes.
    let over_collar = |t: &[u32; 3]| {
        let place = t.map(|v| DVec3::from(own.positions[v as usize].map(f64::from)));
        t.iter()
            .all(|&v| own.uvs[v as usize][0] < 0.0 && own.surface[v as usize][2] > -0.5)
            && face
                .bust
                .above_collar(((place[0] + place[1] + place[2]) / 3.0).to_array())
                > 0.0
    };
    // Hasta dónde llegan las mangas y las perneras: la piel de más adentro
    // sobra, y al moverse asomaría por las axilas.
    let shoe = |material: i32| [3, 4, 8, 9, 21, 22].contains(&material);
    let foot = |t: &[u32; 3]| shoe(own.surface[t[0] as usize][0] as i32);
    let (mut sleeve, mut hem) = (0.0f32, f32::MAX);
    for v in 0..own.surface.len() as u32 {
        let material = own.surface[v as usize][0] as i32;
        let covers = worn(figure, v).is_none_or(|own| {
            use GarmentKind::*;
            matches!(own.kind, Bottom | Top | Dress | Jacket)
        });
        if material == Material::Skin as i32 || shoe(material) || !covers {
            continue;
        }
        let [along, height] = spot(figure, v);
        sleeve = sleeve.max(along);
        if along < 0.0 {
            hem = hem.min(height);
        }
    }
    // Un brazo gordo, al doblarse, la sacaría por el bajo de la manga.
    let spare = (0.015 - overhang * 0.25).max(0.0);
    // Con una prenda de fuera el generador ya ha quitado la piel que no se ve,
    // y la que queda en el tronco es la del escote. De un vestido largo asoman
    // las pantorrillas al correr.
    let kinds = |kind| figure.worn.iter().any(|own| own.kind == kind);
    let gown = kinds(GarmentKind::Dress);
    let bare_from = if gown || kinds(GarmentKind::Top) {
        0.95
    } else {
        f32::MAX
    };
    let legs = if gown { hem.max(0.45) } else { hem };
    let hidden = |t: &[u32; 3]| {
        t.iter().all(|&v| {
            let [along, height] = own.uvs[v as usize];
            if along > 0.0 {
                along < sleeve - spare
            } else {
                height > legs + 0.05 && height < bare_from
            }
        })
    };
    // La ropa de arriba va siempre por fuera: el pantalón que tapa sobra. Bajo
    // una barriga queda más a la vista.
    let tuck = 0.02 + overhang * 2.0;
    let kind = |v: u32| own.surface[v as usize][0] as i32;
    // Bajo una chaqueta, la camisa va por dentro.
    let inside = figure
        .worn
        .iter()
        .any(|own| own.kind == GarmentKind::Jacket)
        && (0..own.surface.len() as u32).any(|v| kind(v) == Material::Shirt as i32);
    let upper = |v: u32| {
        [1, 5, 12, 13, 14, 15, 16, 17].contains(&kind(v))
            || worn(figure, v).is_some_and(|own| own.kind == GarmentKind::Top)
    };
    let long = (0..own.surface.len() as u32)
        .filter(|&v| upper(v) && spot(figure, v)[0] < 0.0)
        .map(|v| spot(figure, v)[1])
        .fold(f32::MAX, f32::min);
    let skirt = own
        .surface
        .iter()
        .any(|surface| [19, 20].contains(&(surface[0] as i32)));
    let tucked = |t: &[u32; 3]| {
        // Las mallas de debajo de una falda, tampoco.
        t.iter()
            .all(|&v| skirt && kind(v) == 11 && own.uvs[v as usize][0] < 0.0)
            || !inside
                && t.iter().all(|&v| {
                    let bottom = [2, 6, 7, 18, 19].contains(&kind(v))
                        || worn(figure, v).is_some_and(|own| own.kind == GarmentKind::Bottom);
                    bottom && spot(figure, v)[1] > long + tuck
                })
    };
    // Bajo una chaqueta con mangas, las de la camisa no se ven: al doblar el
    // brazo asomarían por el hombro.
    let coat = (figure.worn.iter())
        .filter(|own| own.kind == GarmentKind::Jacket)
        .flat_map(|own| own.vertices.clone())
        .map(|v| spot(figure, v)[0])
        .fold(0.0, f32::max);
    let lost = |t: &[u32; 3]| {
        coat > 0.3
            && t.iter().all(|&v| {
                let along = spot(figure, v)[0];
                kind(v) != Material::Made as i32 && along > 0.0 && along < coat - 0.05
            })
    };
    let list = |skin: bool| -> Vec<[u32; 3]> {
        let extra = |t: &[u32; 3]| {
            if skin {
                hidden(t)
            } else {
                tucked(t) || lost(t)
            }
        };
        let own = triangles.iter();
        own.filter(|t| bare(t) == skin && !extra(t) && !over_collar(t))
            .copied()
            .collect()
    };
    add(Component::Body, body(list(true)), 1.5);
    // El calzado, aparte: al quitar detalle no se lo puede comer la ropa.
    let (made, own_cloth): (Vec<_>, Vec<_>) =
        (list(false).into_iter()).partition(|t| kind(t[0]) == Material::Made as i32);
    let (feet, cloth) = own_cloth.into_iter().partition(foot);
    add(Component::Body, body(feet), 1.0);
    add(Component::Body, body(cloth), 1.0);
    // Y cada prenda de fuera, por lo mismo. Lo que se lleva en la mano es pequeño
    // y se mira de cerca.
    for garment in &figure.worn {
        let own = made.iter().filter(|t| garment.vertices.contains(&t[0]));
        let detail = match garment.kind {
            GarmentKind::Hand | GarmentKind::Shoes | GarmentKind::Waist => 1.4,
            _ => 1.0,
        };
        add(Component::Body, body(own.copied().collect()), detail);
    }
    if let Some(glasses) = &face.glasses {
        add(Component::Frame, solid(&glasses.frames), 1.6);
    }
    if let Some(hat) = &face.hat {
        add(Component::Hat, solid(&hat.mesh), 1.4);
    }
    if let Some(bun) = &face.bun {
        // Viene del revés.
        let mut shape = solid(bun);
        for triangle in shape.indices.as_chunks_mut::<3>().0 {
            triangle.swap(1, 2);
        }
        add(Component::Bun, shape, 1.0);
    }
    Pieces {
        skin,
        others,
        top: long,
        hem,
        sleeve,
        tucked: inside,
        bare: bare_from,
    }
}

/// Reparte los triángulos del cuerpo entre sus piezas según lo que tiene cada
/// una, sin que las pequeñas se queden en nada ni la suma se pase.
fn portions(budget: usize, sizes: &[usize]) -> Vec<usize> {
    let floor = budget / (sizes.len() + 2).max(6);
    let least: Vec<usize> = sizes.iter().map(|&size| size.min(floor)).collect();
    let spare = budget - least.iter().sum::<usize>();
    let over: usize = sizes
        .iter()
        .zip(&least)
        .map(|(size, least)| size - least)
        .sum();
    (sizes.iter().zip(&least))
        .map(|(size, least)| least + spare * (size - least) / over.max(1))
        .collect()
}

fn atlas_part<'a>(
    component: Component,
    shape: &'a Shape,
    lists: &'a (Vec<u32>, Vec<[f32; 2]>, Vec<[f32; 4]>),
) -> AtlasPart<'a> {
    AtlasPart {
        component,
        vertices: &lists.0,
        places: &lists.1,
        tangents: &lists.2,
        indices: &shape.indices,
    }
}

fn lists(shape: &Shape) -> (Vec<u32>, Vec<[f32; 2]>, Vec<[f32; 4]>) {
    let of = |vertex: &Vertex| (vertex.source, (vertex.uv, vertex.tangent));
    let (sources, (places, tangents)) = shape.vertices.iter().map(of).unzip();
    (sources, places, tangents)
}

impl Workshop {
    /// Guarda una textura y apunta lo que ocupa.
    fn save(&self, id: &str, name: String, size: usize, pixels: &[u8], srgb: bool) -> Value {
        let png = self.tmp.join(format!("{name}.png"));
        pintura::write_png(&png, size, pixels);
        let file = format!("tex/{name}.ktx2");
        let bytes = pintura::to_ktx2(&self.ktx, &png, &self.out.join(id).join(&file), srgb);
        if std::env::var_os("OC_NPCS_PNG").is_none() {
            std::fs::remove_file(&png).unwrap();
        }
        json!({"name": name, "file": file, "width": size, "height": size, "srgb": srgb, "bytes": bytes})
    }

    /// Color, relieve y brillo de un pintado del generador, con lo que se le
    /// añada encima.
    fn textures(
        &self,
        id: &str,
        name: &str,
        baked: usize,
        atlas: face_render::Atlas,
        // Cuánto cuenta la sombra de los pliegues (0 a 1).
        depth: f32,
        paint: impl FnOnce(&mut Canvas),
    ) -> Vec<Value> {
        let cover: Vec<f32> = atlas.color.iter().map(|own| own[3].min(1.0)).collect();
        let color = atlas.color.iter().map(|&[r, g, b, _]| [r, g, b]).collect();
        let mut canvas = Canvas::over(baked, color, cover.clone());
        paint(&mut canvas);
        pintura::fill(baked, &mut canvas.color, &cover);
        let (fine, coarse) = (baked / 2, baked / 4);
        let color = pintura::reduce(baked, &canvas.color, fine);
        let mut relief: Vec<[f32; 5]> = (atlas.relief.iter().zip(&atlas.color))
            .map(|(&[x, y, rough, shade], own)| {
                let shade = 1.0 - (1.0 - shade) * depth;
                [x, y, shade, rough, (own[3] - 1.0).clamp(0.0, 1.0)]
            })
            .collect();
        pintura::fill(baked, &mut relief, &cover);
        let relief = pintura::reduce(baked, &relief, coarse);
        let normal: Vec<[f32; 2]> = relief.iter().map(|&[x, y, ..]| [x, y]).collect();
        let surface: Vec<[f32; 3]> = relief.iter().map(|&[_, _, s, r, m]| [s, r, m]).collect();
        vec![
            self.save(
                id,
                format!("{name}_color"),
                fine,
                &pintura::color_bytes(&color, None),
                true,
            ),
            self.save(
                id,
                format!("{name}_normal"),
                coarse,
                &pintura::relief_bytes(&normal),
                false,
            ),
            self.save(
                id,
                format!("{name}_surface"),
                coarse,
                &pintura::plain_bytes(&surface),
                false,
            ),
        ]
    }

    fn make(&self, person: &Person) -> Value {
        let id = &person.id;
        let profile = &person.profile;
        std::fs::create_dir_all(self.out.join(id).join("tex")).unwrap();
        let look = Look {
            expression: match person.trade {
                Some("show") => Expression::Soft,
                _ => Expression::Neutral,
            },
            gaze: Gaze::Ahead,
            clothes: Clothes::Street,
            pose: Pose::Standing,
            moment: None,
            turn: 0,
            bust: false,
            detail: Detail::Full,
        };
        let garments: Vec<_> = (person.wears.iter())
            .map(|name| {
                let garment = self
                    .closet
                    .find(name)
                    .unwrap_or_else(|error| panic!("{id}: {error}"));
                assert!(
                    garment.suits(profile),
                    "{id}: {name} no es para esta persona"
                );
                garment
            })
            .collect();
        let (figure, rig) = self
            .bodies
            .rigged_wearing(&self.faces, profile, look, &garments);
        let face = &figure.face;
        let unit = figure.scale;
        let base = DVec3::new(rig.joints[0][0], figure.ground, rig.joints[0][2]);
        let to_game = |point: DVec3| (point - base) * unit;
        // El niño es más pequeño: con la mitad de textura en la ropa le sobra.
        let sides = SHEETS.map(|side| match person.trade {
            Some("show") => side / 2,
            _ => side,
        });
        let female = match profile.presentation() {
            Presentation::Feminine => true,
            Presentation::Masculine => false,
            Presentation::Neutral => person.seed.is_multiple_of(2),
        };
        let donor = match person.trade {
            Some("player") => &self.hero,
            Some("show") => &self.show,
            _ if female => &self.female,
            _ => &self.male,
        };
        let mut skeleton = Skeleton::fit(donor, &rig, &to_game);
        let drapes = skeleton.add_drapes();
        // Un bolso cuelga de su asa, que es lo más alto que tiene.
        let bag = figure.worn.iter().find(|own| own.kind == GarmentKind::Hand);
        let bag = bag.map(|bag| {
            let points: Vec<DVec3> = (bag.vertices.clone())
                .map(|v| {
                    to_game(DVec3::from(
                        figure.body.positions[v as usize].map(f64::from),
                    ))
                })
                .collect();
            let top = points.iter().map(|p| p.y).fold(f64::MIN, f64::max);
            let handle: Vec<_> = points.iter().filter(|p| p.y > top - 0.015).collect();
            let grip = handle.iter().copied().sum::<DVec3>() / handle.len() as f64;
            skeleton.add_bag(grip)
        });
        let hips = ["R Thigh", "L Thigh"]
            .map(|name| skeleton.bones[skeleton.number(name)].place.as_vec3());
        let points: Vec<Vec3> = (rig.points.iter())
            .map(|&p| to_game(DVec3::from(p)).as_vec3())
            .collect();
        let binder = Binder {
            followers: Skeleton::followers(&rig),
            head: skeleton.number("Head"),
            chest: skeleton.number("Spine2"),
            back: skeleton.number("Spine1"),
            legs: ["R", "L"].map(|side| {
                ["Thigh", "Calf"].map(|part| skeleton.number(&format!("{side} {part}")))
            }),
            hips,
            drapes,
            overhang: overhang(&points, hips[0].y),
            skin: points,
            rig: &rig,
        };
        let neck = skeleton.bones[skeleton.number("Neck")].place.y as f32;

        // Mallas, de más a menos detalle; las dos últimas salen de la primera y
        // comparten sus texturas.
        let Pieces {
            skin: mut full,
            others,
            top,
            hem,
            sleeve,
            tucked,
            bare,
        } = pieces(self, &figure, binder.overhang, &to_game);
        full.find_tangents();
        let topology = self.faces.topology();
        // El borde de los labios no se toca, o de lejos se abriría la boca.
        let border = full.border();
        let lips: std::collections::HashSet<u32> = (border.into_iter())
            .filter(|&v| {
                let [x, y, z] = topology.template[v as usize];
                z > 0.03 && y > 0.15 && x.abs() < 0.05 && topology.fields[v as usize][1] > 0
            })
            .collect();
        let features = |vertex: &Vertex| {
            if lips.contains(&vertex.source) {
                return SimplifyVertex::Lock;
            }
            // Ojos, nariz, boca y orejas.
            let [x, y, z] = topology.template[vertex.source as usize];
            let shown = (z > 0.03 && (0.19..0.33).contains(&y) && x.abs() < 0.05)
                || topology.fields[vertex.source as usize][6] > 128;
            if shown {
                SimplifyVertex::Priority
            } else {
                SimplifyVertex::None
            }
        };
        let mut skin = full.simplified(BUDGETS[0].skin, features);
        for vertex in &mut skin.vertices {
            vertex.weights =
                strongest(binder.point(topology.sources[vertex.source as usize] as usize));
        }
        let target = |budget: &Budget, part: &Part, all: usize| match part.component {
            Component::Eye => budget.eyes,
            Component::Frame => budget.frame,
            Component::Hat => budget.hat,
            Component::Bun => budget.bun,
            // Las piezas pequeñas (el calzado) no bajan de unos pocos.
            _ => (budget.body * part.shape.triangles() / all.max(1)).max(budget.body / 6),
        };
        // Cada nivel de detalle lleva su propio reparto y su propia textura: si
        // los de lejos usaran la del primero, al quitar puntos se mezclarían
        // trozos que en ella no se tocan.
        let mut dressed: Vec<Vec<Part>> = Vec::new();
        for budget in &BUDGETS {
            let mut parts = dressed.last().cloned().unwrap_or_else(|| others.clone());
            // De lejos, sin cordones ni botones.
            if !dressed.is_empty() {
                for part in &mut parts {
                    if part.component == Component::Body {
                        part.shape = part.shape.without_bits(0.09);
                    }
                }
            }
            let own = parts
                .iter()
                .filter(|part| part.component == Component::Body);
            let sizes: Vec<usize> = own.map(|part| part.shape.triangles()).collect();
            let all: usize = sizes.iter().sum();
            let mut shares = portions(budget.body, &sizes).into_iter();
            for part in &mut parts {
                let target = match part.component {
                    Component::Body if !figure.worn.is_empty() => shares.next().unwrap(),
                    _ => target(budget, part, all),
                };
                part.shape = part.shape.simplified(target, |_| SimplifyVertex::None);
            }
            dressed.push(parts);
        }
        for (parts, size) in dressed.iter_mut().zip(sides) {
            malla::unfold(parts, size as u32);
        }
        let mut surfaces = figure.body.surface.iter();
        let skirt = surfaces.any(|surface| [19, 20].contains(&(surface[0] as i32)));
        for (lod, part) in (dressed.iter_mut().enumerate())
            .flat_map(|(lod, parts)| parts.iter_mut().map(move |part| (lod, part)))
        {
            part.shape.find_tangents();
            for vertex in &mut part.shape.vertices {
                vertex.weights = match part.component {
                    Component::Body => {
                        let v = vertex.source as usize;
                        let material = figure.body.surface[v][0] as i32;
                        let shoe = [4, 8, 9, 21, 22].contains(&material);
                        let made = worn(&figure, vertex.source).map(|own| own.kind);
                        let shoe = shoe || made == Some(GarmentKind::Shoes);
                        let [along, height] = spot(&figure, vertex.source);
                        let weights = binder.cloth(vertex.position, (!shoe).then_some(along));
                        let trunk = along < 0.0;
                        // Lo que empieza a taparse va un poco hacia dentro, o
                        // al moverse asomaría a través de la tela.
                        let cover = match material {
                            0 => hem,
                            2 | 6 | 7 | 18 if !tucked => top,
                            _ => f32::MAX,
                        };
                        if trunk && cover < f32::MAX && (material != 0 || height < bare) {
                            let under = ((height - cover + 0.03) / 0.05).clamp(0.0, 1.0);
                            vertex.position -= vertex.normal * 0.018 * under;
                        } else if material == 0 && along > 0.0 {
                            let under = ((sleeve - along + 0.005) / 0.02).clamp(0.0, 1.0);
                            // Un brazo gordo abulta más al doblarse.
                            let deep = 0.015 + binder.overhang * 0.2;
                            vertex.position -= vertex.normal * deep * under;
                        }
                        // Lo que no se dobla va de una pieza con su hueso.
                        let rigid = |bones: &[(usize, f32)]| {
                            let stiff = figure.body.colors[v][2];
                            let soft = (weights.0.into_iter().zip(weights.1))
                                .map(|(bone, share)| (bone.into(), share * (1.0 - stiff)));
                            let hard = bones.iter().map(|&(bone, share)| (bone, share * stiff));
                            strongest(soft.chain(hard).collect())
                        };
                        match material {
                            23 => match made.expect("una prenda") {
                                GarmentKind::Hand => {
                                    ([bag.unwrap() as u8, 0, 0, 0], [1.0, 0.0, 0.0, 0.0])
                                }
                                GarmentKind::Back => {
                                    rigid(&[(binder.chest, 0.6), (binder.back, 0.4)])
                                }
                                GarmentKind::Waist => rigid(&[(0, 1.0)]),
                                GarmentKind::Top | GarmentKind::Dress | GarmentKind::Jacket
                                    if trunk =>
                                {
                                    binder.hang(vertex.position, weights, 0.6)
                                }
                                _ => weights,
                            },
                            1 if tucked => weights,
                            19 | 20 => binder.hang(vertex.position, weights, 0.6),
                            // Encima de una falda, al compás de ella.
                            1 | 5 | 12..=17 if trunk => {
                                binder.hang(vertex.position, weights, if skirt { 0.6 } else { 0.5 })
                            }
                            _ => weights,
                        }
                    }
                    _ => ([binder.head as u8, 0, 0, 0], [1.0, 0.0, 0.0, 0.0]),
                };
            }
            // La piel no: se ablandarían los dedos. Y solo de la cintura para
            // arriba, donde se juntan mangas y costado.
            let first = part.shape.vertices.first().map_or(0, |v| v.source);
            let whole = worn(&figure, first)
                .is_some_and(|own| matches!(own.kind, GarmentKind::Hand | GarmentKind::Back));
            if part.component == Component::Body
                && figure.body.surface[first as usize][0] as i32 != 0
                && !whole
            {
                part.shape
                    .blend_weights(if lod == 0 { 3 } else { 1 }, binder.hips[0].y + 0.15);
            }
        }

        // Pelo.
        let appearance = &face.appearance;
        let tones = Tones::new(&appearance.hair, appearance.dye);
        let beard_tones = Tones::new(&appearance.beard, None);
        let hair = pelo::strands(&face.hair, &to_game);
        let beard = pelo::strands(&face.beard, &to_game);
        let brows = pelo::strands(&face.brows, &to_game);
        let raised = |v: u32| {
            let [a, b] = [&face.positions, &face.envelope_positions]
                .map(|list| Vec3::from(list[v as usize]));
            a.distance(b)
        };
        let envelope = &topology.parts.envelope;
        let envelope = topology.indices[envelope.start as usize..envelope.end as usize]
            .as_chunks::<3>()
            .0;
        // Dos filas más allá de lo que se levanta, para que el borde lo dé lo
        // pintado y no el corte de la malla.
        let mut inside: Vec<bool> = (0..face.positions.len() as u32)
            .map(|v| raised(v) > 0.0004)
            .collect();
        for _ in 0..2 {
            let before = inside.clone();
            for t in envelope
                .iter()
                .filter(|t| t.iter().any(|&v| before[v as usize]))
            {
                for &v in t {
                    inside[v as usize] = true;
                }
            }
        }
        let mean = |list: &[Strand]| {
            list.iter().map(Strand::length).sum::<f32>() / list.len().max(1) as f32
        };
        // Los dos lados de un corte del dibujo, a la misma altura: si no, se abre.
        let mut heights = vec![(DVec3::ZERO, 0.0); topology.sources.len()];
        for (v, hair) in face.envelope_positions.iter().enumerate() {
            let sum = &mut heights[topology.sources[v] as usize];
            sum.0 += DVec3::from(hair.map(f64::from));
            sum.1 += 1.0;
        }
        let mut shell = match mean(&hair) < SHORT {
            true => Shape::default(),
            false => Shape::cut(
                envelope
                    .iter()
                    .copied()
                    .filter(|t| t.iter().any(|&v| inside[v as usize])),
                |v| {
                    let v = v as usize;
                    let skin = DVec3::from(face.positions[v].map(f64::from));
                    let (sum, count) = heights[topology.sources[v] as usize];
                    let hair = sum / count;
                    // Un milímetro por lo menos, para que no se mezcle con la piel.
                    let out = DVec3::from(face.normals[v].map(f64::from));
                    let up = (hair - skin).length() * 0.85;
                    let place = if up < 0.001 {
                        skin + out * 0.001
                    } else {
                        skin.lerp(hair, 0.85)
                    };
                    (to_game(place), face.envelope_normals[v], topology.uvs[v])
                },
            ),
        };
        // Lo que queda dentro del sombrero no se ve, y de lejos asomaría.
        let hat = others.iter().find(|part| part.component == Component::Hat);
        let hat = hat.map_or(&[][..], |part| &part.shape.vertices);
        let brim = malla::Near::new(
            hat.iter().enumerate().map(|(k, v)| (k as u32, v.position)),
            0.01,
        );
        let uncover = |shape: &mut Shape, close: bool| {
            let near = |place: Vec3| {
                brim.best(place, 4, |v| hat[v as usize].position.distance(place))
                    .is_some()
            };
            // Tiene sombrero al lado y también un poco más arriba.
            let under: Vec<bool> = (shape.vertices.iter())
                .map(|v| v.position + v.normal * 0.012)
                .map(|place| near(place) && near(place + Vec3::Y * 0.015))
                .collect();
            let list = shape.indices.as_chunks::<3>().0.iter();
            shape.indices = list
                .filter(|t| {
                    let count = t.iter().filter(|&&v| under[v as usize]).count();
                    // De cerca se queda lo que asoma por el borde.
                    count < if close { 3 } else { 1 }
                })
                .flatten()
                .copied()
                .collect();
        };
        uncover(&mut shell, true);
        for vertex in &mut shell.vertices {
            vertex.weights = binder.hair(vertex.position, neck);
        }
        let ground = (shell.triangles() > 0).then(|| Ground::new(&shell));
        let center = to_game(DVec3::from(face_core::HEAD_CENTER)).as_vec3();
        let long_beard = beard.len() > 200 && mean(&beard) > 0.009;
        // El pelo muy corto va pintado: en tiras haría grumos.
        let long_hair = mean(&hair) > 0.035;
        let bind = |position: Vec3| binder.hair(position, neck);
        let on_head = |_: Vec3| ([binder.head as u8, 0, 0, 0], [1.0, 0.0, 0.0, 0.0]);
        let mut simple_shell = shell.simplified(BUDGETS[0].shell, |_| SimplifyVertex::None);
        for vertex in &mut simple_shell.vertices {
            vertex.uv = pelo::on_shell(vertex.uv);
        }

        // Texturas.
        let sheets = {
            let renderer = self.renderer.lock().unwrap();
            let own: Vec<_> = figure.worn.iter().map(|own| &*own.sheet).collect();
            let model = renderer.load_wearing(face, &figure.body, unit, &own);
            let own = lists(&full);
            let head = renderer.bake(
                topology,
                &model,
                face,
                &figure.body,
                BAKED as u32,
                &[atlas_part(Component::Skin, &full, &own)],
            );
            let clothes = dressed.iter().zip(sides).map(|(parts, size)| {
                let own: Vec<_> = parts.iter().map(|part| lists(&part.shape)).collect();
                let parts: Vec<_> = (parts.iter().zip(&own))
                    .map(|(part, own)| atlas_part(part.component, &part.shape, own))
                    .collect();
                renderer.bake(topology, &model, face, &figure.body, size as u32, &parts)
            });
            (head, clothes.collect::<Vec<_>>())
        };
        let scalp = Ground::new(&full);
        let same = |place| place;
        let mut textures =
            self.textures(id, &format!("{id}_head"), BAKED, sheets.0, 1.0, |canvas| {
                scalp.paint(canvas, &hair, &tones, (1.6, 0.8, 0.004), same);
                scalp.paint(canvas, &beard, &beard_tones, (1.5, 0.75, 0.012), same);
                scalp.paint(
                    canvas,
                    &brows,
                    &Tones::new(&appearance.brow, None),
                    (1.5, 0.6, 0.01),
                    same,
                );
            });
        let (wound, loose): (Vec<_>, Vec<_>) =
            hair.into_iter().partition(|strand| strand.kind > 3.5);
        let hair = loose;
        for (k, (sheet, name)) in sheets.1.into_iter().zip(CLOTHES).enumerate() {
            let name = format!("{id}_{name}");
            // Está calculada con los brazos caídos: entera, al levantarlos se
            // vería una mancha negra en el costado.
            textures.extend(self.textures(id, &name, sides[k], sheet, 0.4, |canvas| {
                let parts = dressed[k].iter();
                // El moño, con sus hebras.
                for part in parts.filter(|part| part.component == Component::Bun) {
                    let thick = (6.0, 1.0, f32::MAX);
                    Ground::new(&part.shape).paint(canvas, &wound, &tones, thick, same);
                }
            }));
        }
        let has_hair = simple_shell.triangles() > 0 || long_beard || long_hair;
        if has_hair {
            let mut canvas = Canvas::new(BAKED);
            if let Some(ground) = &ground {
                ground.paint(
                    &mut canvas,
                    &hair,
                    &tones,
                    (2.6, 1.0, f32::MAX),
                    pelo::on_shell,
                );
                let list = shell.indices.as_chunks::<3>().0.iter();
                let used = pintura::used(
                    BAKED,
                    list.map(|t| t.map(|v| pelo::on_shell(shell.vertices[v as usize].uv))),
                );
                canvas.close_gaps(0..(BAKED as f32 * pelo::SHELL) as usize, 48, &used);
            }
            pelo::paint_columns(&mut canvas, Some(&tones), Some(&beard_tones));
            let alpha: Vec<[f32; 1]> = canvas.alpha.iter().map(|&a| [a]).collect();
            // Solo cuenta el color de lo pintado de verdad.
            let cover: Vec<f32> = canvas
                .alpha
                .iter()
                .map(|&a| if a > 0.02 { a } else { 0.0 })
                .collect();
            let painted: Vec<f32> = (cover.iter().zip(&canvas.color))
                .map(|(&a, color)| {
                    if color.iter().sum::<f32>() > 0.0 {
                        a
                    } else {
                        0.0
                    }
                })
                .collect();
            pintura::fill(BAKED, &mut canvas.color, &painted);
            let fine = BAKED / 2;
            let color = pintura::reduce(BAKED, &canvas.color, fine);
            let alpha: Vec<f32> = pintura::reduce(BAKED, &alpha, fine)
                .into_iter()
                .map(|[a]| a)
                .collect();
            let pixels = pintura::color_bytes(&color, Some(&alpha));
            textures.push(self.save(id, format!("{id}_opacity_color"), fine, &pixels, true));
        }

        // Los tres niveles.
        let mut levels = Vec::new();
        for (budget, parts) in BUDGETS.iter().zip(&dressed) {
            let mut body = Shape::default();
            for part in parts {
                body.append(&part.shape);
            }
            let mut strips = simple_shell.simplified(budget.shell, |_| SimplifyVertex::None);
            let card = |(count, pieces, wide): (usize, usize, f32), beard| pelo::Cards {
                count,
                pieces,
                width: if beard { 0.007 } else { 0.017 } * wide,
                beard,
            };
            if long_hair {
                strips.append(&pelo::cards(
                    &hair,
                    ground.as_ref(),
                    center,
                    card(budget.cards, false),
                    &bind,
                ));
            }
            uncover(&mut strips, levels.is_empty());
            if !hat.is_empty() {
                // Puntas que quedarían flotando.
                strips = strips.without_bits(0.05);
            }
            if long_beard {
                strips.append(&pelo::cards(
                    &beard,
                    None,
                    center,
                    card(budget.beard, true),
                    &on_head,
                ));
            }
            levels.push([skin.simplified(budget.skin, features), body, strips]);
        }
        clear_arms(&mut skeleton, &levels[0][1], bag, id);
        if let Some(bag) = bag {
            skeleton.hang_bag(bag);
        }
        settle(&mut skeleton, &levels[2]);

        let mut lods = Vec::new();
        for (lod, shapes) in levels.iter().enumerate() {
            let file = format!("lod{lod}.glb");
            let path = self.out.join(id).join(&file);
            write(&path, id, CLOTHES[lod], &skeleton, shapes);
            let count = |f: fn(&Shape) -> usize| shapes.iter().map(f).sum::<usize>();
            lods.push(json!({
                "name": format!("lod{lod}"),
                "file": file,
                "bytes": std::fs::metadata(&path).unwrap().len(),
                "tris": count(Shape::triangles),
                "verts": count(|shape| shape.vertices.len()),
                "prims": shapes.iter().filter(|shape| shape.triangles() > 0).count(),
            }));
        }
        let belly = belly(&skeleton, &levels[0][1]);
        let gpu = |t: &Value| t["width"].as_u64().unwrap() * t["height"].as_u64().unwrap() * 4 / 3;
        let walk = if female { FEMALE_WALK } else { MALE_WALK };
        json!({
            "id": id,
            "seed": person.seed,
            "trade": person.trade,
            "wears": person.wears,
            "age": profile.age(),
            "sex": if female { "female" } else { "male" },
            "walk_speed": (walk * skeleton.stride * 1000.0).round() / 1000.0,
            "run_speed": (donor.run_speed * skeleton.stride * 1000.0).round() / 1000.0,
            "pelvis_m": (skeleton.bones[0].place.y * 1e4).round() / 1e4,
            "belly_m": (f64::from(belly) * 1e3).round() / 1e3,
            "clips": skeleton.clips.iter().map(|clip| clip.name.clone()).collect::<Vec<_>>(),
            "lods": lods,
            "texture_bytes": textures.iter().map(|t| t["bytes"].as_u64().unwrap()).sum::<u64>(),
            "texture_gpu_bytes": textures.iter().map(gpu).sum::<u64>(),
            "textures": textures,
        })
    }
}

/// Hasta dónde sale la barriga por delante (m): el juego aparta de ella las armas.
fn belly(skeleton: &Skeleton, body: &Shape) -> f32 {
    let bones = ["Pelvis", "Spine", "Spine1", "Spine2"].map(|name| skeleton.number(name));
    let hip = skeleton.bones[skeleton.number("R Thigh")].place.y as f32;
    (body.vertices.iter())
        .filter(|v| bones.contains(&usize::from(v.weights.0[0])))
        .filter(|v| (0.1..0.4).contains(&(v.position.y - hip)) && v.position.x.abs() < 0.15)
        .map(|v| v.position.z)
        .fold(0.0, f32::max)
}

/// Sitio de un punto en un momento de una animación.
fn place(moved: &[DMat4], vertex: &Vertex) -> DVec3 {
    let own = vertex.position.as_dvec3();
    (vertex.weights.0.iter().zip(vertex.weights.1))
        .map(|(&bone, share)| moved[bone as usize].transform_point3(own) * f64::from(share))
        .sum()
}

/// Separa los brazos lo justo para que no se metan en el cuerpo: las
/// animaciones son de alguien más delgado.
fn clear_arms(skeleton: &mut Skeleton, body: &Shape, bag: Option<usize>, id: &str) {
    const CELL: f64 = 0.02;
    const MOST: usize = 24;
    /// El brazo puede apoyarse en la ropa y hundirla un poco.
    const PRESS: f64 = 0.03;
    let hip = skeleton.bones[skeleton.number("R Thigh")].place.y as f32;
    for side in ["R", "L"] {
        let named = |part: &str| skeleton.number(&format!("{side} {part}"));
        let (arm, below) = (named("UpperArm"), named("Forearm"));
        // Los dedos y la mano van detrás del antebrazo en la lista.
        let last = named("Finger42");
        let out = skeleton.bones[arm].place.x.signum();
        let share = |vertex: &Vertex, bones: std::ops::RangeInclusive<usize>| -> f32 {
            (vertex.weights.0.iter().zip(vertex.weights.1))
                .filter(|&(&bone, _)| bones.contains(&(bone as usize)))
                .map(|(_, share)| share)
                .sum()
        };
        // El bolso va en la izquierda, y tampoco se mete en la pierna.
        let bag = bag.filter(|_| side == "L");
        let hung = |v: &Vertex| bag.is_some_and(|bag| usize::from(v.weights.0[0]) == bag);
        let sleeve: Vec<_> = (body.vertices.iter())
            .filter(|v| share(v, below..=last) > 0.5 || hung(v))
            .collect();
        let low = hip - if bag.is_some() { 0.75 } else { 0.3 };
        let trunk: Vec<_> = (body.vertices.iter())
            .filter(|v| share(v, arm..=last) < 0.05 && v.position.y > low && !hung(v))
            .filter(|v| f64::from(v.position.x) * out > 0.0)
            .collect();
        for clip in 0..skeleton.clips.len() {
            let own = &skeleton.clips[clip];
            let frames = own.pelvis.len();
            let need: Vec<f64> = (0..frames)
                .map(|frame| {
                    let mut moved = skeleton.moved(own, frame);
                    let posed = skeleton.posed(own, frame);
                    let grip = bag.map_or(DVec3::ZERO, |bag| {
                        let grip = posed[bag].w_axis.truncate();
                        let turn = skeleton.hanging(&posed, bag);
                        moved[bag] = DMat4::from_rotation_translation(turn, grip)
                            * skeleton.bones[bag].matrix().inverse();
                        grip
                    });
                    let [shoulder, elbow] = [arm, below].map(|bone| posed[bone].w_axis.truncate());
                    // Hasta dónde sale el cuerpo a cada altura y fondo.
                    let cell = |p: DVec3| [p.y, p.z].map(|v| (v / CELL).floor() as i32);
                    let mut wide = std::collections::HashMap::<[i32; 2], f64>::new();
                    for vertex in &trunk {
                        let p = place(&moved, vertex);
                        let [y, z] = cell(p);
                        for (dy, dz) in (-1..=1).flat_map(|dy| (-1..=1).map(move |dz| (dy, dz))) {
                            let most = wide.entry([y + dy, z + dz]).or_insert(f64::MIN);
                            *most = most.max(p.x * out);
                        }
                    }
                    let arms: Vec<_> = (sleeve.iter())
                        .map(|v| (place(&moved, v), hung(v)))
                        .collect();
                    let clear = |degrees: usize| {
                        let angle = (degrees as f64).to_radians() * out;
                        let bent = DQuat::from_rotation_z(angle * esqueleto::ELBOW);
                        let elbow = DQuat::from_rotation_z(angle) * (elbow - shoulder) + shoulder
                            - bent * elbow;
                        arms.iter().all(|&(p, hung)| {
                            // El bolso no gira con el brazo: solo va donde la mano.
                            let p = match hung {
                                true => p + elbow + bent * grip - grip,
                                false => elbow + bent * p,
                            };
                            wide.get(&cell(p))
                                .is_none_or(|&most| p.x * out > most - PRESS)
                        })
                    };
                    (0..MOST).find(|&degrees| clear(degrees)).unwrap_or(MOST) as f64
                })
                .collect();
            // Sin tirones: se abre un poco antes y se cierra un poco después. El
            // último momento es otra vez el primero.
            let turn = frames - 1;
            let near = |frame: usize| (0..9).map(move |k| (frame + turn + k - 4) % turn);
            let held: Vec<f64> = (0..turn)
                .map(|frame| near(frame).map(|k| need[k]).fold(0.0, f64::max))
                .collect();
            let angles: Vec<f64> = (0..frames)
                .map(|frame| near(frame % turn).map(|k| held[k]).sum::<f64>() / 9.0)
                .map(|degrees| degrees.to_radians() * out)
                .collect();
            if std::env::var_os("OC_NPCS_PNG").is_some() {
                let most = need.iter().copied().fold(0.0, f64::max);
                println!("{id}: brazo {side}, {}: {most}°", skeleton.clips[clip].name);
            }
            skeleton.open_arm(clip, arm, below, &angles);
        }
    }
}

/// Baja o sube cada animación hasta que las suelas tocan el suelo.
fn settle(skeleton: &mut Skeleton, shapes: &[Shape; 3]) {
    let low: Vec<&Vertex> = shapes[1]
        .vertices
        .iter()
        .filter(|v| v.position.y < 0.12)
        .collect();
    for k in 0..skeleton.clips.len() {
        let clip = &skeleton.clips[k];
        let mut least = f64::MAX;
        for frame in 0..clip.pelvis.len() {
            let moved = skeleton.moved(clip, frame);
            for vertex in &low {
                least = least.min(place(&moved, vertex).y);
            }
        }
        assert!(least.abs() < 0.5, "los pies no están en su sitio: {least}");
        for pelvis in &mut skeleton.clips[k].pelvis {
            pelvis.y -= least;
        }
    }
}

fn write(path: &Path, id: &str, clothes: &str, skeleton: &Skeleton, shapes: &[Shape; 3]) {
    let mut data = glb::Writer::default();
    let mut primitives = Vec::new();
    for (material, shape) in shapes
        .iter()
        .enumerate()
        .filter(|(_, shape)| shape.triangles() > 0)
    {
        let all = &shape.vertices;
        let list = |f: &dyn Fn(&Vertex) -> [f32; 3]| all.iter().map(f).collect::<Vec<_>>();
        let position = data.floats(&list(&|v| v.position.to_array()), true, true);
        let normal = data.floats(&list(&|v| v.normal.to_array()), true, false);
        let uv = data.floats(&all.iter().map(|v| v.uv).collect::<Vec<_>>(), true, false);
        let joints = data.joints(&all.iter().map(|v| v.weights.0).collect::<Vec<_>>());
        let weights = data.floats(
            &all.iter().map(|v| v.weights.1).collect::<Vec<_>>(),
            true,
            false,
        );
        let mut attributes = json!({
            "POSITION": position, "NORMAL": normal, "TEXCOORD_0": uv, "JOINTS_0": joints, "WEIGHTS_0": weights,
        });
        if material < 2 {
            let tangents: Vec<_> = all.iter().map(|v| v.tangent).collect();
            attributes["TANGENT"] = json!(data.floats(&tangents, true, false));
        }
        primitives.push(json!({
            "attributes": attributes, "indices": data.indices(&shape.indices), "material": primitives.len(),
        }));
    }
    let single = |v: DVec3| v.as_vec3().to_array();
    let turned = |q: glam::DQuat| q.as_quat().to_array();
    // Nodo 0, la raíz; 1, la malla; luego los huesos.
    let mut nodes = vec![
        json!({"name": "Bip01", "children": [1, 2]}),
        json!({"name": id, "mesh": 0, "skin": 0}),
    ];
    for (bone, own) in skeleton.bones.iter().enumerate() {
        let (turn, place) = skeleton.local(bone);
        let children: Vec<usize> = (skeleton.bones.iter().enumerate())
            .filter(|(_, other)| other.parent == Some(bone))
            .map(|(child, _)| child + 2)
            .collect();
        let mut node =
            json!({"name": own.name, "translation": single(place), "rotation": turned(turn)});
        if !children.is_empty() {
            node["children"] = json!(children);
        }
        nodes.push(node);
    }
    let inverse: Vec<[f32; 16]> = (skeleton.bones.iter())
        .map(|bone| bone.matrix().inverse().as_mat4().to_cols_array())
        .collect();
    let inverse = data.floats(&inverse, false, false);
    let mut animations = Vec::new();
    for clip in &skeleton.clips {
        let (mut channels, mut samplers) = (Vec::new(), Vec::new());
        let mut add = |node: usize, path: &str, input: usize, output: usize| {
            channels
                .push(json!({"sampler": samplers.len(), "target": {"node": node, "path": path}}));
            samplers.push(json!({"input": input, "output": output, "interpolation": "LINEAR"}));
        };
        let mut known: Vec<(Vec<f32>, usize)> = Vec::new();
        let mut input = |data: &mut glb::Writer, times: &Vec<f32>| {
            if let Some((_, number)) = known.iter().find(|(own, _)| own == times) {
                return *number;
            }
            let number = data.floats(&times.iter().map(|&t| [t]).collect::<Vec<_>>(), false, true);
            known.push((times.clone(), number));
            number
        };
        let times = input(&mut data, &clip.pelvis_times);
        let places: Vec<_> = clip.pelvis.iter().map(|&v| single(v)).collect();
        let output = data.floats(&places, false, false);
        add(2, "translation", times, output);
        for track in &clip.tracks {
            let times = input(&mut data, &track.times);
            let turns: Vec<_> = track.turns.iter().map(|&q| turned(q)).collect();
            let output = data.floats(&turns, false, false);
            add(track.bone + 2, "rotation", times, output);
        }
        animations.push(json!({"name": clip.name, "channels": channels, "samplers": samplers}));
    }
    // Materiales y texturas, solo los que esta persona usa.
    let (mut materials, mut textures, mut images) = (Vec::new(), Vec::new(), Vec::new());
    let mut texture = |name: String| {
        images.push(
            json!({"name": name, "uri": format!("tex/{name}.ktx2"), "mimeType": "image/ktx2"}),
        );
        textures.push(json!({"source": images.len() - 1, "sampler": 0}));
        json!({"index": textures.len() - 1})
    };
    for (kind, _) in ["head", clothes, "opacity"]
        .into_iter()
        .zip(shapes)
        .filter(|(_, s)| s.triangles() > 0)
    {
        let name = format!("{id}_{kind}");
        materials.push(match kind as &str {
            "opacity" => json!({
                "name": name,
                "alphaMode": "MASK",
                "alphaCutoff": 0.45,
                "doubleSided": true,
                "pbrMetallicRoughness": {
                    "metallicFactor": 0, "roughnessFactor": 0.7, "baseColorTexture": texture(format!("{name}_color")),
                },
            }),
            _ => {
                let surface = texture(format!("{name}_surface"));
                json!({
                    "name": name,
                    // Por la boca de una manga se ve la tela por dentro.
                    "doubleSided": kind != "head",
                    "pbrMetallicRoughness": {
                        "baseColorTexture": texture(format!("{name}_color")),
                        "metallicRoughnessTexture": surface.clone(),
                    },
                    "normalTexture": texture(format!("{name}_normal")),
                    "occlusionTexture": surface,
                })
            }
        });
    }
    let bones: Vec<usize> = (0..skeleton.bones.len()).map(|bone| bone + 2).collect();
    let json = json!({
        "asset": {"version": "2.0", "generator": "open-city npcs/fabrica"},
        "scene": 0,
        "scenes": [{"name": "Scene", "nodes": [0]}],
        "nodes": nodes,
        "meshes": [{"name": id, "primitives": primitives}],
        "skins": [{"inverseBindMatrices": inverse, "joints": bones, "skeleton": 2}],
        "animations": animations,
        "materials": materials,
        "textures": textures,
        "images": images,
        "samplers": [{"magFilter": 9729, "minFilter": 9987, "wrapS": 10497, "wrapT": 10497}],
    });
    data.write(json, path);
}

/// Las prendas de cada persona, por su nombre (`ropa.json`).
fn wardrobe(list: &str) -> std::collections::BTreeMap<String, Vec<String>> {
    serde_json::from_str(list).expect("ropa.json")
}

/// Con qué generador se ha hecho: el último commit de `npcs`, sin contar esta fábrica.
fn version(root: &Path) -> String {
    let git = |args: &[&str]| {
        let out = std::process::Command::new("git")
            .arg("-C")
            .arg(root)
            .args(args)
            .output()
            .ok()?;
        out.status
            .success()
            .then(|| String::from_utf8_lossy(&out.stdout).trim().to_owned())
    };
    let own = ["--", "npcs", ":!npcs/fabrica"];
    let last = git(&[&["log", "-1", "--format=%H"][..], &own].concat());
    let Some(commit) = last.filter(|commit| !commit.is_empty()) else {
        return "sin git".into();
    };
    let changed = git(&[&["status", "--porcelain"][..], &own].concat())
        .is_none_or(|list| !list.is_empty());
    if changed {
        format!("{commit} con cambios sin guardar")
    } else {
        commit
    }
}

fn main() {
    let mut options = std::collections::HashMap::new();
    let mut args = std::env::args().skip(1);
    while let Some(name) = args.next() {
        let value = args
            .next()
            .unwrap_or_else(|| panic!("falta el valor de {name}"));
        options.insert(name.trim_start_matches("--").to_owned(), value);
    }
    let get = |name: &str, usual: &str| options.get(name).cloned().unwrap_or(usual.into());
    let root = PathBuf::from(get("root", "."));
    let out = root.join(get("out", "assets/npcs"));
    let tmp = root.join(".cache/npcs/tmp");
    std::fs::create_dir_all(&tmp).unwrap();
    let count = |name: &str, usual: &str| get(name, usual).parse::<usize>().expect("un número");
    let mut people = census(count("civilians", "27"), count("police", "4"));
    people.push(kid());
    people.push(hero());
    // Quién lleva ropa hecha fuera.
    let list = get("ropa", "npcs/fabrica/ropa.json");
    let list = std::fs::read_to_string(root.join(&list)).unwrap_or_else(|e| panic!("{list}: {e}"));
    for (id, wears) in wardrobe(&list) {
        match people.iter_mut().find(|person| person.id == id) {
            Some(person) => person.wears = wears,
            None => println!("ropa.json: no hay nadie que se llame {id}"),
        }
    }
    // La que lleva marcas de verdad se queda en este ordenador: solo se puede
    // usar si lo que se fabrica no va a la carpeta del juego.
    let closet = root.join("npcs");
    std::fs::create_dir_all(&out).unwrap();
    let game = root.join("assets").canonicalize().expect("assets");
    let mut folders = vec![closet.join("garments")];
    if !out.canonicalize().unwrap().starts_with(game) {
        folders.push(closet.join("garments-local"));
    }
    if let Some(only) = options.get("only") {
        people.retain(|person| only.split(',').any(|id| id == person.id));
    }
    let faces = FaceGenerator::new();
    let (device, queue) = headless().expect("tarjeta gráfica");
    let mut moves: Value =
        serde_json::from_str(include_str!("../animaciones.json")).expect("animaciones.json");
    let fast = moves["male"].as_object_mut().unwrap().remove("run_fast");
    moves["hero"] = moves["male"].clone();
    moves["hero"]["run"] = fast.expect("la carrera rápida");
    moves["show"] = moves["male"].clone();
    let dances: Value = serde_json::from_str(include_str!("../aura.json")).expect("aura.json");
    let show = moves["show"].as_object_mut().unwrap();
    show.extend(dances.as_object().unwrap().clone());
    let donor = |id: &str, sex: &str| {
        let model = root.join("assets/rocketbox").join(id).join("lod2.glb");
        Donor::load(&model, &moves[sex])
    };
    let ktx = root.join(".cache/rocketbox/KTX-Software-4.4.2-Linux-x86_64/bin");
    let shop = Workshop {
        bodies: BodyGenerator::new(&faces),
        renderer: Mutex::new(Renderer::new(&device, &queue, faces.topology())),
        faces,
        closet: Closet::in_folders(&folders).expect("las prendas"),
        female: donor("Female_Adult_03", "female"),
        male: donor("Male_Adult_04", "male"),
        hero: donor("Male_Adult_04", "hero"),
        show: donor("Male_Adult_04", "show"),
        out: out.clone(),
        tmp,
        ktx: std::env::var_os("OC_KTX_BIN").map_or(ktx, PathBuf::from),
    };
    let next = AtomicUsize::new(0);
    let made: Mutex<Vec<(usize, Value)>> = Mutex::default();
    std::thread::scope(|scope| {
        for _ in 0..count("jobs", "4") {
            scope.spawn(|| {
                while let Some((k, person)) = Some(next.fetch_add(1, Ordering::Relaxed))
                    .and_then(|k| Some((k, people.get(k)?)))
                {
                    let start = std::time::Instant::now();
                    let value = shop.make(person);
                    println!(
                        "{}: {} años, {}, LOD {}/{}/{}, {:.1} MB en la tarjeta ({:.1} s)",
                        person.id,
                        value["age"],
                        person.trade.unwrap_or("de calle"),
                        value["lods"][0]["tris"],
                        value["lods"][1]["tris"],
                        value["lods"][2]["tris"],
                        value["texture_gpu_bytes"].as_f64().unwrap() / 1e6,
                        start.elapsed().as_secs_f32(),
                    );
                    made.lock().unwrap().push((k, value));
                }
            });
        }
    });
    let mut made = made.into_inner().unwrap();
    made.sort_by_key(|(k, _)| *k);
    let list = out.join("manifiesto.json");
    if options.contains_key("only") {
        let old = std::fs::read_to_string(&list).expect("manifiesto.json");
        let mut old: Value = serde_json::from_str(&old).expect("manifiesto.json");
        let list_of = old["identities"].as_array_mut().unwrap();
        for (_, new) in &made {
            match list_of.iter_mut().find(|own| own["id"] == new["id"]) {
                Some(own) => *own = new.clone(),
                // El niño, la primera vez: detrás de la policía.
                None if new["trade"] == "show" => {
                    let last = list_of.iter().position(|own| own["trade"] == "player");
                    list_of.insert(last.unwrap_or(list_of.len()), new.clone());
                }
                None => println!("{} no estaba en la lista: lanza todos", new["id"]),
            }
        }
        std::fs::write(&list, serde_json::to_string_pretty(&old).unwrap() + "\n").unwrap();
        return;
    }
    let mut identities: Vec<Value> = made.into_iter().map(|(_, value)| value).collect();
    // Los personajes que no salen de aquí (`mixamo.py`) siguen detrás de los vecinos.
    if let Ok(old) = std::fs::read_to_string(&list) {
        let old: Value = serde_json::from_str(&old).expect("manifiesto.json");
        let street = |own: &&Value| own["trade"] != "police" && own["trade"] != "player";
        let civilians = identities.iter().take_while(street).count();
        let guests = old["identities"].as_array().unwrap().iter();
        let guests: Vec<Value> = guests
            .filter(|own| own["source"].is_string())
            .cloned()
            .collect();
        identities.splice(civilians..civilians, guests);
    }
    let manifest = json!({
        "source": {
            "generator": "npc-generator",
            "version": version(&root),
            "license": "ver CREDITS.md",
        },
        "identities": identities,
    });
    let text = serde_json::to_string_pretty(&manifest).unwrap() + "\n";
    std::fs::write(list, text).unwrap();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everyone_is_an_adult() {
        let people = census(60, 10);
        assert_eq!(people.len(), 70);
        assert!(
            people
                .iter()
                .all(|person| !person.profile.is_minor() && person.profile.age() >= 18)
        );
        assert_eq!(
            people
                .iter()
                .filter(|person| person.trade == Some("police"))
                .count(),
            10
        );
        // La policía va detrás: el juego cuenta con ello.
        assert!(
            people[60..]
                .iter()
                .all(|person| person.trade == Some("police"))
        );
    }

    #[test]
    fn the_only_kid_is_not_a_neighbour() {
        let kid = kid();
        assert!(kid.profile.is_minor());
        assert_eq!(kid.trade, Some("show"));
        assert!(kid.profile.haircut().is_some());
    }

    /// Solo vecinos sin oficio, con prendas sin marca que les van, y no todos.
    #[test]
    fn clothes_made_elsewhere_suit_their_neighbours() {
        let here = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let garments = here.join("../garments");
        let closet = Closet::in_folders(&[garments]).unwrap();
        let people = census(27, 4);
        let list = wardrobe(include_str!("../ropa.json"));
        assert!((3..=14).contains(&list.len()));
        for (id, wears) in list {
            let person = people.iter().find(|person| person.id == id);
            let person = person.unwrap_or_else(|| panic!("no hay nadie que se llame {id}"));
            assert_eq!(person.trade, None, "{id} va de uniforme");
            for name in &wears {
                let garment = closet.find(name);
                let garment = garment.unwrap_or_else(|error| panic!("{name}: {error}"));
                assert!(garment.suits(&person.profile), "{name} no le va a {id}");
            }
        }
    }

    #[test]
    fn hero_is_a_fat_bald_grown_man() {
        let hero = hero();
        assert_eq!(
            (hero.id.as_str(), hero.trade),
            ("Protagonista", Some("player"))
        );
        assert!(!hero.profile.is_minor());
        assert_eq!(hero.profile.haircut(), None);
        assert_eq!(hero.profile.get(Feature::Headwear), 0);
        assert_eq!(hero.profile.physique().get(Measure::Weight), 100);
    }

    #[test]
    fn small_bits_go_and_the_rest_stays() {
        let square = |x: f64, size: f64| {
            let corner = move |v: u32| {
                let place = DVec3::new(x + size * f64::from(v % 2), size * f64::from(v / 2), 0.0);
                (place, [0.0, 0.0, 1.0], [0.0, 0.0])
            };
            Shape::cut([[0, 1, 2], [2, 1, 3]].into_iter(), corner)
        };
        let mut shape = square(0.0, 0.5);
        shape.append(&square(2.0, 0.01));
        let kept = shape.without_bits(0.09);
        assert_eq!((shape.triangles(), kept.triangles()), (4, 2));
        assert!(kept.vertices.iter().all(|vertex| vertex.position.x < 1.0));
        assert_eq!(kept.border().len(), 4);
    }

    #[test]
    fn weights_add_up_and_join_repeated_bones() {
        let (bones, shares) = strongest(vec![
            (3, 0.2),
            (1, 0.5),
            (3, 0.4),
            (7, 0.0),
            (8, 0.1),
            (9, 0.05),
        ]);
        assert_eq!((bones[0], bones[1]), (3, 1));
        assert!((shares.iter().sum::<f32>() - 1.0).abs() < 1e-6);
    }

    #[test]
    fn blending_evens_out_a_stray_point_and_keeps_seams_together() {
        let point = |x: f32, y: f32, bone: u8| Vertex {
            position: Vec3::new(x, y, 0.0),
            weights: ([bone, 0, 0, 0], [1.0, 0.0, 0.0, 0.0]),
            ..Default::default()
        };
        // Dos triángulos con un lado común repetido, como en un corte.
        let mut shape = Shape {
            vertices: vec![
                point(0.0, 1.0, 5),
                point(1.0, 1.0, 2),
                point(0.0, 2.0, 2),
                point(1.0, 1.0, 2),
                point(0.0, 2.0, 2),
                point(1.0, 0.0, 7),
            ],
            indices: vec![0, 1, 2, 4, 3, 5],
        };
        shape.blend_weights(1, 0.5);
        let own = |v: usize| shape.vertices[v].weights;
        assert_eq!((own(1), own(2)), (own(3), own(4)));
        assert!(
            own(0).0.contains(&2),
            "el punto suelto toma parte de sus vecinos"
        );
        assert_eq!(own(5).1[0], 1.0, "por debajo del límite no se toca");
    }
}
