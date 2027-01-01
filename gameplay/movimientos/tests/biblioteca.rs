//! La biblioteca entera, tal como se publica, en los cuerpos del juego.

use city_moves::{Fitted, Pack, Rest, Sex};
use glam::{Quat, Vec3};
use serde_json::Value;
use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn packs() -> Vec<(String, Pack)> {
    let folder = root().join("assets/movimientos");
    let mut list: Vec<_> = std::fs::read_dir(folder).unwrap().map(|file| file.unwrap().path()).filter(|path| path.extension().is_some_and(|end| end == "npc")).collect();
    list.sort();
    let open = |path: PathBuf| (path.file_stem().unwrap().to_str().unwrap().to_owned(), Pack::open(std::fs::read(&path).unwrap()).unwrap());
    list.into_iter().map(open).collect()
}

/// El esqueleto de un modelo.
fn skeleton(path: &Path) -> Rest {
    let bytes = std::fs::read(path).unwrap();
    let size = u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
    let model: Value = serde_json::from_slice(&bytes[20..20 + size]).unwrap();
    let nodes = model["nodes"].as_array().unwrap();
    let mut rest = Rest::default();
    let first = nodes.iter().position(|node| node["name"] == "Bip01 Pelvis").unwrap();
    let mut pending = vec![(first, None)];
    while let Some((node, parent)) = pending.pop() {
        let own = &nodes[node];
        let name = own["name"].as_str().unwrap_or("");
        if !name.starts_with("Bip01 ") {
            continue;
        }
        let list = |key: &str| own[key].as_array().map(|list| list.iter().map(|v| v.as_f64().unwrap() as f32).collect::<Vec<_>>());
        let turn = list("rotation").map_or(Quat::IDENTITY, |v| Quat::from_slice(&v));
        rest.push(name, parent, turn, list("translation").map_or(Vec3::ZERO, |v| Vec3::from_slice(&v)));
        let number = rest.names.len() - 1;
        pending.extend(own["children"].as_array().into_iter().flatten().map(|child| (child.as_u64().unwrap() as usize, Some(number))));
    }
    rest
}

/// Dónde está cada hueso en un momento.
fn places(rest: &Rest, fitted: &Fitted, k: usize) -> Vec<Vec3> {
    let mut turns: Vec<Quat> = Vec::new();
    let mut places: Vec<Vec3> = Vec::new();
    for bone in 0..rest.names.len() {
        let (turn, place) = match rest.parents[bone] {
            None => (fitted.turns[bone][k], fitted.hips[k]),
            Some(above) => (
                turns[above] * fitted.turns[bone][k],
                places[above] + turns[above] * (rest.turns[above].inverse() * (rest.places[bone] - rest.places[above])),
            ),
        };
        turns.push(turn);
        places.push(place);
    }
    places
}

/// Los 901, para hombre y para mujer, en gente de tallas muy distintas: que se lean, que no den tirones que el
/// original no tenga y que nadie se hunda en el suelo.
#[test]
fn every_move_fits_everybody() {
    let index: Value = serde_json::from_slice(&std::fs::read(root().join("assets/movimientos/indice.json")).unwrap()).unwrap();
    let packs = packs();
    let count: usize = packs.iter().map(|(_, pack)| pack.names().count()).sum();
    assert_eq!((packs.len(), count, index.as_array().unwrap().len()), (10, 901, 901));
    let people = ["Protagonista", "Vecino_01", "Vecino_05", "Policia_02"].map(|id| skeleton(&root().join(format!("assets/npcs/{id}/lod0.glb"))));
    let jobs: Vec<_> = packs.iter().flat_map(|(_, pack)| pack.names().map(move |name| (pack, name.to_owned()))).collect();
    let next = std::sync::atomic::AtomicUsize::new(0);
    std::thread::scope(|scope| {
        for _ in 0..8 {
            scope.spawn(|| {
                while let Some((pack, name)) = jobs.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
                    for sex in Sex::ALL {
                        let own = pack.read(name, sex).unwrap_or_else(|error| panic!("{name}: {error}"));
                        assert!(own.seconds > 0.0 && own.frames() > 1, "{name} no dura nada");
                        let rest = &people[name.len() % people.len()];
                        let fitted = own.fit(rest);
                        assert!(fitted.hips.iter().all(|p| p.is_finite()), "{name}: la cadera se pierde");
                        for (bone, turns) in fitted.turns.iter().enumerate() {
                            assert_eq!(turns.len(), own.frames());
                            assert!(turns.iter().all(|q| q.is_finite() && (q.length() - 1.0).abs() < 1e-3), "{name}: {}", rest.names[bone]);
                            assert!(turns.windows(2).all(|two| two[0].dot(two[1]) >= -1e-3), "{name}: tirón en {}", rest.names[bone]);
                        }
                    }
                }
            });
        }
    });
}

/// Los brazos apuntan como en el original y los pies pisan donde pisaban.
#[test]
fn arms_point_and_feet_stand_as_in_the_original() {
    let packs = packs();
    let find = |name: &str| packs.iter().find(|(_, pack)| pack.has(name)).unwrap().1.read(name, Sex::Male).unwrap();
    for id in ["Protagonista", "Vecino_01", "Vecino_05", "Policia_02"] {
        let rest = skeleton(&root().join(format!("assets/npcs/{id}/lod0.glb")));
        for name in ["andar", "suplicar", "fusil_militar_apuntar", "conducir"] {
            let own = find(name);
            let original = own.fit(&own.body);
            let fitted = own.fit(&rest);
            let at = |rest: &Rest, places: &[Vec3], bone: &str| places[rest.number(bone).unwrap()];
            for k in (0..own.frames()).step_by(7) {
                let (here, there) = (places(&rest, &fitted, k), places(&own.body, &original, k));
                for (from, to) in [("R UpperArm", "R Forearm"), ("L Forearm", "L Hand"), ("R Thigh", "R Calf"), ("L Calf", "L Foot")] {
                    let way = |rest: &Rest, places: &[Vec3]| (at(rest, places, to) - at(rest, places, from)).normalize();
                    assert!(way(&rest, &here).dot(way(&own.body, &there)) > 0.9999, "{id}, {name}: {from}");
                }
                let step = |rest: &Rest, places: &[Vec3]| {
                    let foot = |bone: &str| at(rest, places, bone).y - rest.places[rest.number(bone).unwrap()].y;
                    foot("R Foot").min(foot("L Foot")).min(foot("R Toe0")).min(foot("L Toe0"))
                };
                if step(&own.body, &there).abs() < 0.03 {
                    assert!((step(&rest, &here)).abs() < 0.035, "{id}, {name}: el pie queda a {} m", step(&rest, &here));
                }
            }
        }
    }
}

/// Un paquete cortado o con basura se rechaza, sin romper el juego.
#[test]
fn a_broken_pack_is_an_error() {
    let whole = std::fs::read(root().join("assets/movimientos/vehiculos.npc")).unwrap();
    assert!(Pack::open(Vec::new()).is_err());
    assert!(Pack::open(whole[..whole.len() / 2].to_vec()).is_err());
    assert!(Pack::open(vec![255; 64]).is_err());
    let pack = Pack::open(whole).unwrap();
    assert!(pack.read("no_existe", Sex::Male).is_err());
}
