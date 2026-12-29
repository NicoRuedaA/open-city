//! Puentes ([`city_proto::bridge`]): tablero, calzada, aceras, barandillas y pilas. Las piezas son las
//! mismas que usa la física. Las rayas las pintan las calles ([`super::streets`]).

use super::underpass::Sheet;
use super::*;
use city_proto::bridge::{Part, Solid};
use std::collections::BTreeMap;

/// Metros entre los postes de una barandilla de barrotes, y grueso de postes y largueros (m).
const POSTS_M: f32 = 2.0;
const POST_M: f32 = 0.06;
const RAIL_M: f32 = 0.05;
/// Alturas de los largueros, en partes de la barandilla.
const RAILS: [f32; 4] = [0.15, 0.42, 0.69, 1.0];

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Skin {
    Body,
    Road,
    Walkway,
    Kerb,
    Railing,
}

pub(super) fn bridges(b: &mut Builder) {
    let city = b.city;
    for span in &city.spans {
        let plan = &span.plan;
        if plan.hidden {
            continue;
        }
        let mut sheets: BTreeMap<Skin, Sheet> = BTreeMap::new();
        for s in span.solids(|x, z| city.bed(x, z)) {
            let c = s.corners.map(Vec3::from);
            let middle = c.iter().sum::<Vec3>() / 8.0;
            let (skin, tile) = match s.part {
                // Es lo que se pisa, sin rebajar la calzada.
                Part::Slab => continue,
                Part::Parapet if plan.railing.is_some() => {
                    bars(sheets.entry(Skin::Railing).or_default(), &s, plan.parapet);
                    continue;
                }
                Part::Body | Part::Pier | Part::Parapet => (Skin::Body, 4.0),
                Part::Road => (Skin::Road, 8.0),
                Part::Walkway => (Skin::Walkway, 3.2),
                Part::Kerb => (Skin::Kerb, 4.0),
            };
            let sheet = sheets.entry(skin).or_default();
            if s.part == Part::Road {
                sheet.face([c[4], c[5], c[6], c[7]], middle, tile);
                continue;
            }
            for f in FACES {
                sheet.face(f.map(|i| c[i]), middle, tile);
            }
        }
        let railing = plan.railing.unwrap_or(plan.finish);
        for (skin, sheet) in sheets {
            let (name, material) = match skin {
                Skin::Body => ("puente", finish(b, plan.finish)),
                Skin::Road => ("calzada del puente", b.pal.asfalto.clone()),
                Skin::Walkway => ("acera del puente", b.pal.baldosa.clone()),
                Skin::Kerb => ("bordillo del puente", b.pal.piedra.clone()),
                Skin::Railing => ("barandilla del puente", finish(b, railing)),
            };
            sheet.spawn(b, name, material);
        }
    }
}

const FACES: [[usize; 4]; 6] = [[4, 5, 6, 7], [0, 1, 2, 3], [0, 1, 5, 4], [1, 2, 6, 5], [2, 3, 7, 6], [3, 0, 4, 7]];

/// Una barandilla de postes y largueros dentro del macizo con el que se choca.
fn bars(sheet: &mut Sheet, s: &Solid, height: f32) {
    let c = s.corners.map(Vec3::from);
    // El macizo va de un punto del eje al siguiente: 0-1 y 4-5, su canto del principio; 3-2 y 7-6, el del final.
    let drop = Vec3::Y * height;
    let (a, e) = ((c[4] + c[5]) / 2.0 - drop, (c[7] + c[6]) / 2.0 - drop);
    let along = e - a;
    let long = along.length();
    let side = along.cross(Vec3::Y).normalize_or(Vec3::X);
    let mut stick = |from: Vec3, to: Vec3, across: Vec3, other: Vec3| {
        let base = [across + other, other - across, -across - other, across - other];
        let c: [Vec3; 8] = std::array::from_fn(|i| if i < 4 { from } else { to } + base[i % 4]);
        FACES.iter().for_each(|f| sheet.face(f.map(|i| c[i]), (from + to) / 2.0, 1.0));
    };
    for part in RAILS {
        let up = Vec3::Y * (height * part - RAIL_M / 2.0);
        stick(a + up, e + up, side * RAIL_M / 2.0, Vec3::Y * RAIL_M / 2.0);
    }
    let n = (long / POSTS_M).ceil().max(1.0);
    for k in 0..=n as u32 {
        let foot = a + along * (k as f32 / n);
        stick(foot - Vec3::Y * 0.1, foot + drop, side * POST_M / 2.0, along / long * POST_M / 2.0);
    }
}
