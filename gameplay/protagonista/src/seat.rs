//! El protagonista y los conductores de la calle (`crate::drivers`), sentados al volante.
//!
//! Solo en los coches que dicen en su ficha dónde va el asiento: los demás tienen
//! las lunas opacas y dentro no se vería a nadie. El cuerpo sigue sin contar
//! para la física; aquí solo se coloca su modelo en el asiento y se dobla,
//! después de la animación, hasta tener los pies en los pedales y las manos en
//! el volante.

use crate::player::{Driving, PlayerVisualRoot};
use crate::figures::RocketboxAvatar;
use bevy::app::AnimationSystems;
use bevy::prelude::*;
use city_physics::character::{PlayerCharacter, FLOAT_HEIGHT_M};
use city_proto::cars::{CarFile, Rider, Seat};
use city_render::car::{CarGlass, Leaning, LEAN_PIVOT_M};
use city_render::car_models::RealCar;
use std::collections::HashMap;

/// Medidas del puesto de conducción, en metros desde el origen del modelo (−Z es
/// el morro). Las trae la ficha de cada coche ([`city_proto::cars::Seat`]).
struct Cockpit {
    /// Centro de las caderas.
    hip: Vec3,
    /// Lo que se echa hacia atrás la espalda (rad).
    recline: f32,
    /// Forro del techo sobre la cabeza.
    roof: f32,
    /// Centro del aro del volante, su radio y hacia dónde sube.
    wheel: Vec3,
    rim: f32,
    rim_up: Vec3,
    /// Tobillos: alto y fondo.
    pedals: Vec2,
}

impl From<&Seat> for Cockpit {
    fn from(s: &Seat) -> Self {
        Self { hip: s.hip.into(), recline: s.recline, roof: s.roof, wheel: s.wheel.into(), rim: s.rim, rim_up: s.rim_up.into(), pedals: s.pedals.into() }
    }
}

/// Dónde va quien conduce: dentro, al volante, o encima.
enum Post {
    Inside(Cockpit),
    OnTop(Rider),
}

impl Post {
    fn of(file: &CarFile) -> Option<Self> {
        file.seat.as_ref().map(|s| Self::Inside(s.into())).or_else(|| file.rider.clone().map(Self::OnTop))
    }

    /// Dobla el cuerpo y devuelve dónde va la raíz del modelo respecto al vehículo.
    fn pose(
        &self,
        root: Entity,
        paunch: f32,
        children: &Query<&Children>,
        names: &Query<&Name>,
        parents: &Query<&ChildOf>,
        transforms: &mut Query<&mut Transform, Without<PlayerVisualRoot>>,
    ) -> Option<Transform> {
        match self {
            Self::Inside(seat) => pose(root, seat, paunch, children, names, parents, transforms),
            // El cuerpo se inclina con el patinete, desde el suelo.
            Self::OnTop(rider) => ride(root, rider, paunch, children, names, parents, transforms).map(|t| t.with_translation(t.translation + Vec3::Y * LEAN_PIVOT_M)),
        }
    }
}

/// Del hueso de la cabeza a la coronilla (m).
const CROWN_M: f32 = 0.195;
/// Manos por encima del centro del volante: las diez y diez, algo bajas (rad).
const HANDS_AT: f32 = 0.30;

/// Quien conduce se sienta. Lo que coloque el coche, antes.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct SeatSet;

pub struct SeatPlugin;

impl Plugin for SeatPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            PostUpdate,
            (sit, sit_drivers).after(AnimationSystems)
                .after(crate::driving::drive_demo)
                .in_set(SeatSet)
                .after(crate::player::smooth_player_facing)
                .before(TransformSystems::Propagate),
        );
    }
}

/// Huesos por nombre (sin el prefijo) y su sitio respecto a la raíz del modelo.
#[derive(Default)]
struct Bones {
    by_name: HashMap<String, Entity>,
    at: HashMap<Entity, GlobalTransform>,
}

impl Bones {
    fn read(root: Entity, children: &Query<&Children>, names: &Query<&Name>, transforms: &Query<&mut Transform, Without<PlayerVisualRoot>>) -> Self {
        let mut bones = Self::default();
        let mut stack = vec![(root, GlobalTransform::IDENTITY)];
        while let Some((e, here)) = stack.pop() {
            if let Some(name) = names.get(e).ok().and_then(|n| n.strip_prefix("Bip01 ")) {
                bones.by_name.insert(name.to_string(), e);
            }
            bones.at.insert(e, here);
            for &kid in children.get(e).into_iter().flatten() {
                if let Ok(own) = transforms.get(kid) {
                    stack.push((kid, here * *own));
                }
            }
        }
        bones
    }

    fn get(&self, name: &str) -> Option<(Entity, GlobalTransform)> {
        let e = *self.by_name.get(name)?;
        Some((e, self.at[&e]))
    }
}

/// Rodilla de una pierna que va de `hip` a `foot` con huesos de `l1` y `l2`,
/// doblada hacia `pole`. Devuelve también el pie, que no llega más allá de la
/// pierna.
fn knee(hip: Vec3, foot: Vec3, l1: f32, l2: f32, pole: Vec3) -> (Vec3, Vec3) {
    let way = (foot - hip).normalize_or(Vec3::NEG_Z);
    let d = hip.distance(foot).clamp((l1 - l2).abs() + 0.02, (l1 + l2) * 0.995);
    let along = (l1 * l1 - l2 * l2 + d * d) / (2.0 * d);
    let out = (l1 * l1 - along * along).max(0.0).sqrt();
    (hip + way * along + (pole - way * pole.dot(way)).normalize_or(Vec3::Y) * out, hip + way * d)
}

fn arc(from: Vec3, to: Vec3) -> Quat {
    Quat::from_rotation_arc(from.normalize_or(Vec3::Y), to.normalize_or(Vec3::Y))
}

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub fn sit(
    driving: Res<Driving>,
    cars: Query<&RealCar>,
    cabin: Query<(), Or<(With<CarGlass>, With<Leaning>)>>,
    mut player: Query<(Entity, &mut Visibility), With<PlayerCharacter>>,
    mut visual: Query<(Entity, &mut Transform, &mut RocketboxAvatar), With<PlayerVisualRoot>>,
    children: Query<&Children>,
    names: Query<&Name>,
    parents: Query<&ChildOf>,
    mut transforms: Query<&mut Transform, Without<PlayerVisualRoot>>,
) {
    let (Ok((owner, mut seen)), Ok((root, mut at, mut avatar))) = (player.single_mut(), visual.single_mut()) else { return };
    let car = driving.0.and_then(|e| Some((e, Post::of(&cars.get(e).ok()?.0.file)?)));
    if avatar.seated != car.is_some() {
        avatar.seated = car.is_some();
        // De pie otra vez: el modelo vuelve a colgar de los pies.
        at.translation = Vec3::NEG_Y * FLOAT_HEIGHT_M;
        at.rotation = Quat::IDENTITY;
    }
    let Some((car, seat)) = car else { return };
    let Some(place) = seat.pose(root, avatar.paunch(), &children, &names, &parents, &mut transforms) else {
        // Aún no ha cargado: mejor nadie que alguien de pie atravesando el techo.
        seen.set_if_neq(Visibility::Hidden);
        return;
    };
    let (Ok(car_at), Ok(owner_at)) = (transforms.get(car), transforms.get(owner)) else { return };
    // La carrocería no se dibuja en el centro del coche: baja con la suspensión.
    let shell = children.get(car).into_iter().flatten().find(|c| cabin.contains(**c)).and_then(|c| transforms.get(*c).ok()).copied().unwrap_or_default();
    let world = car_at.compute_affine() * shell.compute_affine() * place.compute_affine();
    *at = Transform::from_matrix((owner_at.compute_affine().inverse() * world).into());
    seen.set_if_neq(Visibility::Inherited);
}

/// Los demás conductores. Su modelo no cuelga del coche: se lleva a su sitio en cada fotograma.
#[allow(clippy::type_complexity)]
fn sit_drivers(
    mut commands: Commands,
    drivers: Query<(Entity, &crate::cars::AtWheel, &RocketboxAvatar)>,
    cars: Query<&RealCar>,
    cabin: Query<(), Or<(With<CarGlass>, With<Leaning>)>>,
    children: Query<&Children>,
    names: Query<&Name>,
    parents: Query<&ChildOf>,
    mut transforms: Query<&mut Transform, Without<PlayerVisualRoot>>,
) {
    for (e, at, avatar) in &drivers {
        let Some(seat) = cars.get(at.car).ok().and_then(|c| Post::of(&c.0.file)) else { continue };
        let place = seat.pose(e, avatar.paunch(), &children, &names, &parents, &mut transforms);
        // Hasta que carga, mejor nadie que alguien de pie atravesando el techo.
        commands.entity(e).insert(if place.is_some() { Visibility::Inherited } else { Visibility::Hidden });
        let (Some(place), Ok(car_at)) = (place, transforms.get(at.car).copied()) else { continue };
        let shell = children.get(at.car).into_iter().flatten().find(|c| cabin.contains(**c)).and_then(|c| transforms.get(*c).ok()).copied().unwrap_or_default();
        if let Ok(mut t) = transforms.get_mut(e) {
            *t = Transform::from_matrix((car_at.compute_affine() * shell.compute_affine() * place.compute_affine()).into());
        }
    }
}

/// Dobla el cuerpo y devuelve dónde va la raíz del modelo dentro del coche.
fn pose(
    root: Entity,
    seat: &Cockpit,
    paunch: f32,
    children: &Query<&Children>,
    names: &Query<&Name>,
    parents: &Query<&ChildOf>,
    transforms: &mut Query<&mut Transform, Without<PlayerVisualRoot>>,
) -> Option<Transform> {
    let bones = Bones::read(root, children, names, transforms);
    let (_, pelvis) = bones.get("Pelvis")?;
    let (head_e, head) = bones.get("Head")?;
    let lean = Quat::from_rotation_x(seat.recline);
    // Un alto se hunde en el asiento antes que sacar la cabeza por el techo.
    let crown = seat.hip + lean * (head.translation() - pelvis.translation()) + Vec3::Y * CROWN_M;
    let hip = seat.hip - Vec3::Y * (crown.y - seat.roof).max(0.0);
    let place = Transform::from_translation(hip - lean * pelvis.translation()).with_rotation(lean);
    // Todo lo demás se resuelve como si el coche fuera el mundo.
    let turn = |g: &GlobalTransform| lean * g.rotation();
    let spot = |g: &GlobalTransform| place.transform_point(g.translation());
    let mut wanted: Vec<(Entity, Quat)> = Vec::new();
    let parent_turn = |e: Entity| parents.get(e).ok().and_then(|p| bones.at.get(&p.parent())).map(turn);
    for (side, x) in [("L", -1.0f32), ("R", 1.0)] {
        let (thigh_e, thigh) = bones.get(&format!("{side} Thigh"))?;
        let (calf_e, calf) = bones.get(&format!("{side} Calf"))?;
        let (foot_e, foot) = bones.get(&format!("{side} Foot"))?;
        let (a, b, c) = (spot(&thigh), spot(&calf), spot(&foot));
        let pedal = Vec3::new(seat.hip.x + x * 0.11, seat.pedals.x, seat.pedals.y);
        let (bend, sole) = knee(a, pedal, a.distance(b), b.distance(c), Vec3::new(x * 0.18, 1.0, 0.0));
        let up = arc(b - a, bend - a) * turn(&thigh);
        let shin = arc(up * turn(&thigh).inverse() * (c - b), sole - bend) * up * turn(&thigh).inverse() * turn(&calf);
        wanted.push((thigh_e, parent_turn(thigh_e)?.inverse() * up));
        wanted.push((calf_e, up.inverse() * shin));
        // El pie, sobre el pedal: la planta mira al frente y hacia abajo.
        let (_, toe) = bones.get(&format!("{side} Toe0"))?;
        let tread = Vec3::new(x * 0.08, 0.10, -1.0);
        let sole_turn = arc(spot(&toe) - c, tread) * turn(&foot);
        wanted.push((foot_e, shin.inverse() * sole_turn));
    }
    // La espalda va echada atrás, pero mira a la carretera.
    wanted.push((head_e, parent_turn(head_e)?.inverse() * Quat::from_rotation_x(-seat.recline) * turn(&head)));
    for (e, rot) in wanted {
        if let Ok(mut t) = transforms.get_mut(e) {
            t.rotation = rot;
        }
    }
    let back = lean.inverse();
    let up = seat.rim_up.normalize();
    let hands = [1.0f32, -1.0].map(|x| {
        let rim = seat.wheel + (Vec3::X * x * HANDS_AT.cos() + up * HANDS_AT.sin()) * (seat.rim + 0.01);
        // Los nudillos, por delante del aro y algo hacia dentro; el índice, arriba.
        let way = Vec3::new(-x * 0.35, 0.25, -1.0).normalize();
        [place.compute_affine().inverse().transform_point3(rim), back * way, back * up]
    });
    crate::weapon::hold_fixed(root, hands, paunch, children, names, parents, transforms);
    Some(place)
}

/// Del tobillo a la suela (m).
const SOLE_M: f32 = 0.10;

/// Encima de un patinete: de pie (o sentado), con los pies donde pisan y las manos en el manillar. En una
/// tabla, sin manillar y con un pie detrás del otro, va de lado y mira hacia delante.
fn ride(
    root: Entity,
    rider: &Rider,
    paunch: f32,
    children: &Query<&Children>,
    names: &Query<&Name>,
    parents: &Query<&ChildOf>,
    transforms: &mut Query<&mut Transform, Without<PlayerVisualRoot>>,
) -> Option<Transform> {
    let bones = Bones::read(root, children, names, transforms);
    let (_, pelvis) = bones.get("Pelvis")?;
    let (head_e, head) = bones.get("Head")?;
    let feet = rider.feet.map(Vec3::from);
    let along = feet[1] - feet[0];
    let sideways = rider.hands.is_none() && along.z.abs() > along.x.abs();
    let face = Quat::from_rotation_y(if sideways { -std::f32::consts::FRAC_PI_2 * along.z.signum() } else { 0.0 });
    let turn = |g: &GlobalTransform| face * g.rotation();
    let mut legs = Vec::new();
    for side in ["L", "R"] {
        legs.push([bones.get(&format!("{side} Thigh"))?, bones.get(&format!("{side} Calf"))?, bones.get(&format!("{side} Foot"))?, bones.get(&format!("{side} Toe0"))?]);
    }
    let mut hip = Vec3::from(rider.hip);
    if let (false, Some(bar)) = (rider.sits, rider.hands) {
        // Con el manillar pegado al cuerpo, se echa atrás lo que pida la barriga.
        hip.z = hip.z.max((bar[0][2] + bar[1][2]) / 2.0 + 0.2 + paunch * 0.5);
    }
    if !rider.sits {
        // Quien tiene las piernas cortas no se queda flotando: baja hasta pisar.
        for (leg, foot) in legs.iter().zip(feet) {
            let [thigh, calf, ankle, _] = leg.each_ref().map(|b| b.1.translation());
            let reach = (thigh.distance(calf) + calf.distance(ankle)) * 0.985;
            let from = face * (thigh - pelvis.translation());
            let flat = (hip + from - foot).with_y(0.0).length();
            hip.y = hip.y.min(foot.y + SOLE_M + (reach * reach - flat * flat).max(0.0).sqrt() - from.y);
        }
    }
    let place = Transform::from_translation(hip - face * pelvis.translation()).with_rotation(face);
    let spot = |g: &GlobalTransform| place.transform_point(g.translation());
    let parent_turn = |e: Entity| parents.get(e).ok().and_then(|p| bones.at.get(&p.parent())).map(turn);
    let mut wanted: Vec<(Entity, Quat)> = Vec::new();
    for ((leg, foot), x) in legs.iter().zip(feet).zip([-1.0f32, 1.0]) {
        let [(thigh_e, thigh), (calf_e, calf), (foot_e, ankle), (_, toe)] = leg;
        let (a, b, c) = (spot(thigh), spot(calf), spot(ankle));
        let pole = face * Vec3::new(x * 0.2, if rider.sits { 0.8 } else { 0.0 }, -1.0);
        let (bend, sole) = knee(a, foot + Vec3::Y * SOLE_M, a.distance(b), b.distance(c), pole);
        let up = arc(b - a, bend - a) * turn(thigh);
        let shin = arc(up * turn(thigh).inverse() * (c - b), sole - bend) * up * turn(thigh).inverse() * turn(calf);
        wanted.push((*thigh_e, parent_turn(*thigh_e)?.inverse() * up));
        wanted.push((*calf_e, up.inverse() * shin));
        // La planta, plana: del tobillo a la punta se baja lo mismo que de pie.
        let step = toe.translation() - ankle.translation();
        let tread = face * Vec3::new(x * 0.02, step.y, -step.with_y(0.0).length());
        wanted.push((*foot_e, shin.inverse() * arc(spot(toe) - c, tread) * turn(ankle)));
    }
    if sideways {
        wanted.push((head_e, parent_turn(head_e)?.inverse() * face.inverse().slerp(Quat::IDENTITY, 0.25) * turn(&head)));
    }
    for (e, rot) in wanted {
        if let Ok(mut t) = transforms.get_mut(e) {
            t.rotation = rot;
        }
    }
    if let Some([left, right]) = rider.hands {
        // Puños de través: los nudillos al frente y el índice hacia dentro.
        let grips = [(1.0f32, right), (-1.0, left)].map(|(x, at)| [place.compute_affine().inverse().transform_point3(at.into()), Vec3::new(0.0, -0.25, -1.0).normalize(), Vec3::X * -x]);
        crate::weapon::hold_fixed(root, grips, paunch, children, names, parents, transforms);
    }
    Some(place)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_leg_bends_upwards_and_never_stretches() {
        let hip = Vec3::new(0.0, 0.0, 0.0);
        let (bend, foot) = knee(hip, Vec3::new(0.0, -0.1, -0.7), 0.41, 0.38, Vec3::Y);
        assert!(bend.y > 0.05, "la rodilla sube: {bend}");
        assert!((hip.distance(bend) - 0.41).abs() < 1e-4 && (bend.distance(foot) - 0.38).abs() < 1e-4);
        let (_, foot) = knee(hip, Vec3::new(0.0, 0.0, -3.0), 0.41, 0.38, Vec3::Y);
        assert!(foot.length() < 0.79, "un pedal lejano no estira la pierna: {foot}");
    }

    /// Esqueleto con las medidas del protagonista, de pie y mirando a −Z.
    fn skeleton(app: &mut App) -> Entity {
        let root = app.world_mut().spawn((PlayerVisualRoot::default(), Transform::from_xyz(0.0, -1.0, 0.0), RocketboxAvatar::new(0, 0, 0.0, 0.0))).id();
        let mut made: HashMap<String, (Entity, Vec3)> = HashMap::from([(String::new(), (root, Vec3::ZERO))]);
        let mut add = |name: String, parent: &str, at: Vec3| {
            let (p, from) = made[parent];
            let e = app.world_mut().spawn((Name::new(format!("Bip01 {name}")), Transform::from_translation(at - from), ChildOf(p))).id();
            made.insert(name, (e, at));
        };
        add("Pelvis".into(), "", Vec3::new(0.0, 0.935, 0.0));
        add("Spine".into(), "Pelvis", Vec3::new(0.0, 1.035, 0.0));
        add("Neck".into(), "Spine", Vec3::new(0.0, 1.447, 0.02));
        add("Head".into(), "Neck", Vec3::new(0.0, 1.584, -0.01));
        for (s, x) in [("L", -1.0f32), ("R", 1.0)] {
            add(format!("{s} Thigh"), "Spine", Vec3::new(x * 0.1, 0.91, 0.0));
            add(format!("{s} Calf"), &format!("{s} Thigh"), Vec3::new(x * 0.136, 0.507, 0.01));
            add(format!("{s} Foot"), &format!("{s} Calf"), Vec3::new(x * 0.166, 0.125, 0.04));
            add(format!("{s} Toe0"), &format!("{s} Foot"), Vec3::new(x * 0.18, 0.057, -0.094));
            add(format!("{s} Clavicle"), "Neck", Vec3::new(x * 0.015, 1.423, 0.02));
            add(format!("{s} UpperArm"), &format!("{s} Clavicle"), Vec3::new(x * 0.174, 1.38, 0.03));
            add(format!("{s} Forearm"), &format!("{s} UpperArm"), Vec3::new(x * 0.284, 1.147, 0.045));
            add(format!("{s} Hand"), &format!("{s} Forearm"), Vec3::new(x * 0.332, 0.901, 0.0));
            for f in 0..5 {
                let z = -0.07 + 0.025 * f as f32;
                add(format!("{s} Finger{f}"), &format!("{s} Hand"), Vec3::new(x * 0.3, 0.841, z));
                add(format!("{s} Finger{f}1"), &format!("{s} Finger{f}"), Vec3::new(x * 0.3, 0.80, z));
                add(format!("{s} Finger{f}2"), &format!("{s} Finger{f}1"), Vec3::new(x * 0.3, 0.77, z));
            }
        }
        root
    }

    #[test]
    fn a_rider_stands_on_the_deck_and_holds_the_bar() {
        // Un patinete con manillar y una tabla de una rueda, donde se va de lado.
        let scooter = serde_json::json!({ "cadera": [0.0, 0.31, 0.1], "pies": [[-0.03, -0.61, -0.05], [0.03, -0.61, 0.12]], "manos": [[-0.16, 0.35, -0.23], [0.16, 0.35, -0.23]] });
        let board = serde_json::json!({ "cadera": [0.0, 0.31, 0.0], "pies": [[0.0, -0.58, -0.29], [0.0, -0.58, 0.29]] });
        for (which, rider) in [("patinete", scooter), ("tabla", board)] {
            let file: CarFile = serde_json::from_value(serde_json::json!({ "nombre": "P", "conduce_como": "patinete", "autor": "yo", "licencia": "CC0-1.0", "montado": rider })).unwrap();
            let r = file.rider.clone().unwrap();
            let mut app = App::new();
            app.add_plugins((MinimalPlugins, TransformPlugin)).init_resource::<Driving>().add_systems(PostUpdate, sit.before(TransformSystems::Propagate));
            let root = skeleton(&mut app);
            let player = app.world_mut().spawn((PlayerCharacter, Transform::from_xyz(3.0, 1.0, 5.0), Visibility::Hidden)).id();
            app.world_mut().entity_mut(root).insert(ChildOf(player));
            let at = Transform::from_xyz(40.0, 0.75, -20.0).with_rotation(Quat::from_rotation_y(1.1));
            let car = app.world_mut().spawn((RealCar(std::sync::Arc::new(city_proto::cars::Car { id: which.into(), file, tuning: default() })), at)).id();
            app.world_mut().spawn((Leaning::default(), Transform::from_xyz(0.0, -LEAN_PIVOT_M, 0.0), ChildOf(car)));
            app.world_mut().resource_mut::<Driving>().0 = Some(car);
            app.update();
            app.update();
            let mut q = app.world_mut().query::<(&Name, &GlobalTransform)>();
            let seen: HashMap<String, Vec3> = q.iter(app.world()).map(|(n, g)| (n.trim_start_matches("Bip01 ").to_string(), at.compute_affine().inverse().transform_point3(g.translation()))).collect();
            for (s, foot) in ["L", "R"].into_iter().zip(r.feet) {
                let ankle = seen[&format!("{s} Foot")];
                assert!(ankle.distance(Vec3::from(foot) + Vec3::Y * SOLE_M) < 0.03, "{which}: pie {s} en {ankle}");
            }
            assert!(seen["Head"].y > 0.8, "{which}: va de pie, {}", seen["Head"]);
            let toe = seen["L Toe0"] - seen["L Foot"];
            match r.hands {
                Some(hands) => {
                    assert!(toe.z < -0.1, "{which}: mira al frente, {toe}");
                    for (s, bar) in ["L", "R"].into_iter().zip(hands) {
                        assert!(seen[&format!("{s} Hand")].distance(bar.into()) < 0.13, "{which}: mano {s} en {}", seen[&format!("{s} Hand")]);
                    }
                }
                None => assert!(toe.x > 0.1, "{which}: va de lado, {toe}"),
            }
        }
    }

    #[test]
    fn the_driver_sits_with_hands_on_the_wheel_and_stands_up_again() {
        // Las fichas de los coches que sabe convertir `coches/tools`, y los que han sustituido a otros de ahí.
        let coches = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../coches");
        let mut fichas = city_proto::cars::car_dirs(&coches.join("tools/fichas"));
        fichas.extend(["bmw_m3_gtr", "nissan_skyline_r34", "ford_aspire"].map(|c| coches.join("listos").join(c)));
        assert!(fichas.len() >= 10);
        for dir in fichas {
            let kind = RealCar(std::sync::Arc::new(city_proto::cars::Car::read(&dir).unwrap()));
            let (c, id) = (Cockpit::from(kind.0.file.seat.as_ref().unwrap()), kind.name().to_owned());
            let mut app = App::new();
            app.add_plugins((MinimalPlugins, TransformPlugin)).init_resource::<Driving>().add_systems(PostUpdate, sit.before(TransformSystems::Propagate));
            let root = skeleton(&mut app);
            let player = app.world_mut().spawn((PlayerCharacter, Transform::from_xyz(3.0, 1.0, 5.0), Visibility::Hidden)).id();
            app.world_mut().entity_mut(root).insert(ChildOf(player));
            let car_at = Transform::from_xyz(40.0, 0.75, -20.0).with_rotation(Quat::from_rotation_y(1.1) * Quat::from_rotation_z(0.1));
            let car = app.world_mut().spawn((kind, car_at)).id();
            let sag = Vec3::NEG_Y * 0.1;
            app.world_mut().spawn((CarGlass, Transform::from_translation(sag), ChildOf(car)));
            app.world_mut().resource_mut::<Driving>().0 = Some(car);
            app.update();
            app.update();
            // Dónde queda cada hueso visto desde el coche.
            let mut q = app.world_mut().query::<(&Name, &GlobalTransform)>();
            let seen: HashMap<String, Vec3> = q.iter(app.world()).map(|(n, g)| (n.trim_start_matches("Bip01 ").to_string(), car_at.compute_affine().inverse().transform_point3(g.translation()) - sag)).collect();
            assert!((seen["Pelvis"].with_y(0.0) - c.hip.with_y(0.0)).length() < 0.01, "{id}: caderas en {}", seen["Pelvis"]);
            assert!(seen["Head"].y + CROWN_M < c.roof + 0.02, "{id}: la cabeza sale por el techo: {}", seen["Head"]);
            for s in ["L", "R"] {
                let hand = seen[&format!("{s} Hand")];
                assert!((hand.distance(c.wheel) - c.rim).abs() < 0.13, "{id}: mano {s} a {:.2} m del centro del volante", hand.distance(c.wheel));
                let (bend, foot) = (seen[&format!("{s} Calf")], seen[&format!("{s} Foot")]);
                // En los asientos altos la rodilla queda algo por debajo de la cadera.
                assert!(bend.y > seen["Pelvis"].y - 0.03 && bend.z < seen["Pelvis"].z - 0.2, "{id}: rodilla {s} en {bend}");
                assert!((foot.y - c.pedals.x).abs() < 0.06, "{id}: pie {s} en {foot}");
            }
            assert_eq!(*app.world().get::<Visibility>(player).unwrap(), Visibility::Inherited);
            app.world_mut().resource_mut::<Driving>().0 = None;
            app.update();
            let at = app.world().get::<Transform>(root).unwrap();
            assert_eq!((at.translation, at.rotation), (Vec3::NEG_Y * FLOAT_HEIGHT_M, Quat::IDENTITY), "de pie, el modelo cuelga de los pies");
        }
    }
}
