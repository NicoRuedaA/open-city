//! Daño a las personas (peatones, multitud de la plaza y policías).
//!
//! No tienen colisionador: aquí está su forma (un eje de pies a cabeza con un
//! radio, que gira con el cuerpo y vale también si está en el suelo) y lo que
//! les hace una bala, un coche o un cascote. La explosión está en `blast.rs`.

use crate::driving::KnockedDown;
use crate::pedestrian::{Pedestrian, HALF_HEIGHT};
use crate::player::Driving;
use crate::rocketbox::RocketboxPed;
use avian3d::prelude::*;
use bevy::prelude::*;
use city_physics::character::PlayerCharacter;
use city_physics::debris::FallingPiece;
use city_render::breakable::{Breakable, Vida};
use city_stream::Debris;
use std::collections::HashMap;

/// Alto de una persona y grosor con el que se le puede dar (m).
const HEIGHT_M: f32 = 1.75;
pub const BODY_RADIUS_M: f32 = 0.30;
/// Lo que multiplica una bala al dar en una persona y no en una pared:
/// 2 tiros de rifle o 3 de pistola en el cuerpo.
pub const BULLET_ON_PERSON: f32 = 3.4;
/// Velocidad (m/s) a partir de la cual un cascote hace daño.
const RUBBLE_MIN_MS: f32 = 4.0;
/// Energía (J) por punto de vida.
const JOULES_PER_HP: f32 = 12.0;
/// Al jugador le llega solo esta parte, y nunca más que el tope.
const PLAYER_SHARE: f32 = 0.35;
const PLAYER_MAX_HIT: f32 = 45.0;

/// Daño al jugador que no viene de una explosión, una caída ni un coche.
#[derive(Message, Debug, Clone, Copy)]
pub struct PlayerHurt {
    pub damage: f32,
    pub cause: &'static str,
    /// De dónde viene el golpe si se sabe (disparo, puñetazo, escombro): para orientar el arco de daño.
    pub source: Option<Vec3>,
}

/// Pies y coronilla. `feet_origin`: el origen del modelo está en los pies
/// (multitud de la plaza) y no en el centro.
pub fn body(t: &Transform, feet_origin: bool) -> (Vec3, Vec3) {
    let up = t.rotation * Vec3::Y * t.scale.y;
    let feet = if feet_origin { t.translation } else { t.translation - up * HALF_HEIGHT };
    (feet, feet + up * HEIGHT_M)
}

/// Puntos más cercanos de dos segmentos, como parte recorrida (0-1) de cada uno.
fn closest(p1: Vec3, q1: Vec3, p2: Vec3, q2: Vec3) -> (f32, f32) {
    let (d1, d2, r) = (q1 - p1, q2 - p2, p1 - p2);
    let (a, e, f) = (d1.length_squared().max(1e-9), d2.length_squared().max(1e-9), d2.dot(r));
    let (b, c) = (d1.dot(d2), d1.dot(r));
    let denom = a * e - b * b;
    let s = if denom > 1e-6 { ((b * f - c * e) / denom).clamp(0.0, 1.0) } else { 0.0 };
    let t = ((b * s + f) / e).clamp(0.0, 1.0);
    (((b * t - c) / a).clamp(0.0, 1.0), t)
}

/// ¿Pasa por el cuerpo el tramo `from`→`to`? Devuelve los metros recorridos
/// hasta él y la altura a la que da (0 pies, 1 coronilla).
pub fn hits_body(from: Vec3, to: Vec3, (feet, head): (Vec3, Vec3), radius_m: f32) -> Option<(f32, f32)> {
    let (s, h) = closest(from, to, feet, head);
    let at = from.lerp(to, s);
    (at.distance(feet.lerp(head, h)) < radius_m).then(|| (from.distance(to) * s, h))
}

/// La cabeza mata; las piernas, menos.
pub fn zone(height: f32) -> f32 {
    match height {
        h if h > 0.86 => 4.0,
        h if h < 0.45 => 0.6,
        _ => 1.0,
    }
}

/// Vida que quita un coche a esa velocidad (m/s): de un golpe leve a 10 km/h
/// a mortal a partir de unos 50 km/h.
pub fn car_damage(speed: f32) -> f32 {
    ((speed - crate::driving::RUNOVER_MIN_MS) * 9.0).max(0.0)
}

/// Vida que quita un cascote, por su energía.
fn rubble_damage(mass_kg: f32, speed: f32) -> f32 {
    (0.5 * mass_kg * speed * speed / JOULES_PER_HP).min(250.0)
}

pub struct PeoplePlugin;

impl Plugin for PeoplePlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<PlayerHurt>()
            .add_systems(Update, rubble_hits_people.run_if(crate::hud::not_paused));
    }
}

/// Cascotes, piezas que caen, árboles y muebles que golpean a alguien.
#[allow(clippy::type_complexity)]
fn rubble_hits_people(
    time: Res<Time>,
    mut commands: Commands,
    driving: Option<Res<Driving>>,
    grace: Option<Res<crate::respawn::RespawnGrace>>,
    bodies: Query<
        (&Transform, &LinearVelocity, &Collider, Option<&Debris>, Option<&Mass>),
        (Or<(With<Debris>, With<FallingPiece>, With<Breakable>)>, Without<Sleeping>, Without<RigidBodyDisabled>),
    >,
    mut people: Query<(Entity, &Transform, &mut Vida, Option<&mut Pedestrian>, Has<KnockedDown>), (Or<(With<Pedestrian>, With<RocketboxPed>)>, Without<crate::pedestrian::Stunt>)>,
    player: Query<&Transform, With<PlayerCharacter>>,
    mut hurt: MessageWriter<PlayerHurt>,
    mut wait: Local<HashMap<Entity, f32>>,
    mut player_wait: Local<f32>,
) {
    let dt = time.delta_secs();
    wait.retain(|_, w| {
        *w -= dt;
        *w > 0.0
    });
    *player_wait -= dt;
    for (t, v, col, debris, mass) in &bodies {
        let speed = v.length();
        if speed < RUBBLE_MIN_MS {
            continue;
        }
        let p = t.translation;
        let next = p + v.0 * dt * 1.5;
        let (reach, mass_kg) = match debris {
            Some(d) => {
                let s = Vec3::from_array(d.size);
                (s.max_element() * 0.5, s.element_product() * 1500.0)
            }
            None => (9.0, mass.map_or(100.0, |m| m.0)),
        };
        let touches = |b: (Vec3, Vec3)| match debris {
            Some(d) => hits_body(p, next, b, BODY_RADIUS_M + d.size.iter().sum::<f32>() / 6.0).is_some(),
            // Piezas grandes: con su forma real, en tres alturas del cuerpo.
            None => [0.15, 0.55, 0.95].iter().any(|h| {
                let q = b.0.lerp(b.1, *h) - (next - p);
                col.project_point(p, t.rotation, q, true).0.distance(q) < BODY_RADIUS_M
            }),
        };
        let near = |q: Vec3| q.distance(p) < reach + 2.5 + speed * dt * 1.5;
        for (e, pt, mut vida, ped, down) in &mut people {
            if !near(pt.translation) || wait.contains_key(&e) || ped.as_ref().is_some_and(|p| !p.placed) || !touches(body(pt, ped.is_none())) {
                continue;
            }
            let damage = rubble_damage(mass_kg, speed);
            if damage < 2.0 {
                continue;
            }
            wait.insert(e, 0.3);
            vida.hp -= damage;
            let crowd = ped.is_none();
            if let Some(mut ped) = ped {
                ped.witness = None;
            }
            if !down && (damage > 8.0 || vida.hp <= 0.0) {
                commands.entity(e).insert(KnockedDown::thrown(pt, v.0.with_y(0.0).clamp_length_max(3.0) + Vec3::Y * 0.4, crowd));
            }
        }
        // Dentro del coche, la carrocería protege.
        if *player_wait <= 0.0
            && driving.as_ref().is_none_or(|d| d.0.is_none())
            && let Ok(pt) = player.single()
            && grace.as_ref().is_none_or(|g| g.left_s <= 0.0)
            && near(pt.translation)
            && let axis = (pt.translation - Vec3::Y * 0.9, pt.translation + Vec3::Y * 0.8)
            && touches(axis)
        {
            // Solo cuenta lo que se acerca: un bloque quieto, o el que uno mismo aparta al correr,
            // no hace daño aunque salga rodando.
            let on_body = axis.0.lerp(axis.1, closest(p, p, axis.0, axis.1).1);
            let from = if debris.is_some() { p } else { col.project_point(p, t.rotation, on_body, false).0 };
            let approach = v.0.dot((on_body - from).normalize_or(v.0 / speed));
            if approach < RUBBLE_MIN_MS {
                continue;
            }
            let damage = (rubble_damage(mass_kg, approach) * PLAYER_SHARE).min(PLAYER_MAX_HIT);
            if damage >= 1.0 {
                *player_wait = 0.6;
                hurt.write(PlayerHurt { damage, cause: "escombros", source: Some(from) });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bullets_hit_standing_and_lying_bodies() {
        let up = body(&Transform::from_xyz(0.0, HALF_HEIGHT, -10.0), false);
        let shot = |y: f32, x: f32| hits_body(Vec3::new(x, y, 0.0), Vec3::new(x, y, -20.0), up, BODY_RADIUS_M);
        let (s, h) = shot(1.2, 0.0).expect("al pecho");
        assert!((s - 10.0).abs() < 0.1 && zone(h) == 1.0);
        assert_eq!(zone(shot(1.65, 0.0).unwrap().1), 4.0);
        assert!(shot(1.2, 0.6).is_none() && shot(2.4, 0.0).is_none());
        // Tumbado: por arriba ya no da, a ras de suelo sí.
        let t = Transform::from_xyz(0.0, 0.3, -10.0).with_rotation(Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2));
        let lying = body(&t, false);
        assert!(hits_body(Vec3::new(0.0, 1.2, 0.0), Vec3::new(0.0, 1.2, -20.0), lying, BODY_RADIUS_M).is_none());
        assert!(hits_body(Vec3::new(0.0, 1.5, -2.0), Vec3::new(0.0, 0.2, -10.0), lying, BODY_RADIUS_M).is_some());
    }

    #[test]
    fn faster_cars_hurt_more() {
        assert!(car_damage(4.0) < 20.0);
        assert!((40.0..80.0).contains(&car_damage(9.0)));
        assert!(car_damage(14.0) >= 100.0);
    }
}
