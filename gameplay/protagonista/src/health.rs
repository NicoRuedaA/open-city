//! La vida del protagonista: qué se la quita, cómo se recupera y qué pasa cuando se acaba.

use crate::cars::AiCar;
use crate::driving::VehicleDamage;
use crate::player::{Driving, Notice};
use crate::respawn::RespawnPoint;
use crate::weapon::Explosion;
use avian3d::prelude::*;
use bevy::prelude::*;
use city_physics::character::PlayerCharacter;
use city_physics::vehicle::Vehicle;
use std::collections::HashMap;

/// El protagonista se ha quedado sin vida y ya ha vuelto a empezar. El juego dice qué más pasa.
#[derive(Message, Debug, Clone, Copy)]
pub struct PlayerDied;

/// Lo que quita y devuelve la vida.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct HealthSet;

pub struct HealthPlugin;

impl Plugin for HealthPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<PlayerHealth>()
            .add_message::<PlayerDied>()
            .add_message::<Notice>()
            .add_message::<crate::people::PlayerHurt>()
            .add_systems(Update, health_system.in_set(HealthSet).after(crate::weapon::ExplosionSet).run_if(crate::game::playing));
    }
}

pub const MAX_HEALTH: f32 = 100.0;

pub const MAX_ARMOR: f32 = 100.0;

#[derive(Resource, Debug, Clone, Copy)]
pub struct PlayerHealth {
    pub hp: f32,
    /// Chaleco: se gasta antes que la vida.
    pub armor: f32,
    /// Segundos desde el último daño (para regenerar y el velo rojo).
    pub since_damage_s: f32,
}

impl Default for PlayerHealth {
    fn default() -> Self {
        Self {
            hp: MAX_HEALTH,
            armor: MAX_ARMOR,
            since_damage_s: 99.0,
        }
    }
}

/// Vida que quita caer desde `height_m`: nada hasta 5 m (10 m/s al llegar). Cuenta la altura y no
/// la velocidad porque el controlador pega al personaje al suelo de un tirón al bajar un escalón.
pub fn fall_damage(height_m: f32) -> f32 {
    ((2.0 * 9.81 * height_m.max(0.0)).sqrt() - 10.0).max(0.0) * 7.0
}

/// ¿Se ha movido en un fotograma más de lo que se puede moviéndose? Entonces lo han cambiado de sitio.
fn carried(moved_m: f32, falling_ms: f32, dt: f32) -> bool {
    moved_m > 3.0 + 2.0 * falling_ms.abs() * dt
}

/// Reparte el daño entre el chaleco y la vida: (chaleco, vida). De una caída
/// no protege.
pub fn split_damage(damage: f32, armor: f32, cause: &str) -> (f32, f32) {
    let vest = if cause == "caída" { 0.0 } else { damage.min(armor) };
    (vest, damage - vest)
}

pub fn health_system(
    time: Res<Time>,
    mut health: ResMut<PlayerHealth>,
    (mut explosions, mut hurts): (MessageReader<Explosion>, MessageReader<crate::people::PlayerHurt>),
    mut driving: ResMut<Driving>,
    (respawn, mut grace): (Option<Res<RespawnPoint>>, ResMut<crate::respawn::RespawnGrace>),
    mut died: MessageWriter<PlayerDied>,
    mut commands: Commands,
    mut player: Query<
        (
            Entity,
            &mut Transform,
            &mut Visibility,
            Option<&mut LinearVelocity>,
        ),
        With<PlayerCharacter>,
    >,
    cars: Query<&Transform, (With<Vehicle>, Without<PlayerCharacter>)>,
    ai_cars: Query<(Entity, &Transform), (With<AiCar>, Without<PlayerCharacter>)>,
    driven_damage: Query<&VehicleDamage>,
    mut notice: MessageWriter<Notice>,
    (mut prev_vy, mut fall_top, mut prev_at): (Local<f32>, Local<f32>, Local<Option<Vec3>>),
    mut prev_ai: Local<HashMap<Entity, Vec3>>,
    mut hit_cooldown: Local<f32>,
    mut prev_car_health: Local<f32>,
) {
    let dt = time.delta_secs();
    health.since_damage_s += dt;
    *hit_cooldown = (*hit_cooldown - dt).max(0.0);
    let Ok((pe, mut pt, mut vis, mut vel)) = player.single_mut() else {
        return;
    };
    let center = driving
        .0
        .and_then(|e| cars.get(e).ok())
        .map_or(pt.translation, |t| t.translation);
    let mut damage = 0.0f32;
    let mut cause = "";
    for ex in explosions.read() {
        let eff = ex.radius_m * 1.7;
        let d = center.distance(ex.pos);
        if d < eff {
            let mut dmg = 65.0 * (1.0 - d / eff).powf(1.5);
            if driving.0.is_some() {
                dmg *= 0.35;
            }
            if dmg > damage {
                damage = dmg;
                cause = "explosión";
            }
        }
    }
    for h in hurts.read() {
        if h.damage > damage {
            damage = h.damage;
            cause = h.cause;
        }
    }
    // Caída: velocidad vertical fuerte que se corta de golpe (aterrizaje).
    let vy = vel.as_deref().map_or(0.0, |v| v.y);
    // Si lo han llevado a otro sitio en el aire, no ha caído hasta allí.
    if prev_at.replace(pt.translation).is_some_and(|p| carried(p.distance(pt.translation), *prev_vy, dt)) {
        (*prev_vy, *fall_top) = (0.0, pt.translation.y);
    }
    if vy > -0.5 && *prev_vy > -0.5 || driving.0.is_some() {
        *fall_top = pt.translation.y;
    }
    if driving.0.is_none() && *prev_vy < -3.0 && vy > -3.0 {
        let dmg = fall_damage(*fall_top - pt.translation.y).min(60.0);
        if dmg > damage {
            damage = dmg;
            cause = "caída";
        }
    }
    *prev_vy = vy;
    // Atropello: coche del tráfico que te toca en marcha, a pie.
    if driving.0.is_none() && *hit_cooldown <= 0.0 && dt > 0.0 {
        for (e, t) in &ai_cars {
            if let Some(prev) = prev_ai.get(&e) {
                let speed = t.translation.with_y(0.0).distance(prev.with_y(0.0)) / dt;
                let dist = t
                    .translation
                    .with_y(0.0)
                    .distance(pt.translation.with_y(0.0));
                if speed > 3.5 && dist < 1.8 && (t.translation.y - pt.translation.y).abs() < 1.6 {
                    let dmg = ((speed - 2.0) * 4.0).min(45.0);
                    if dmg > damage {
                        damage = dmg;
                        cause = "atropello";
                    }
                }
            }
        }
    }
    prev_ai.clear();
    prev_ai.extend(ai_cars.iter().map(|(e, t)| (e, t.translation)));
    // Choque conduciendo: caída brusca de la salud de la carrocería.
    if let Some(dmg) = driving.0.and_then(|e| driven_damage.get(e).ok()) {
        let drop = *prev_car_health - dmg.health;
        if *prev_car_health > 0.0 && drop > 0.08 {
            let d = (drop * 60.0).min(25.0);
            if d > damage {
                damage = d;
                cause = "choque";
            }
        }
        *prev_car_health = dmg.health;
    } else {
        *prev_car_health = 0.0;
    }
    if damage >= 1.0 {
        let (vest, body) = split_damage(damage, health.armor, cause);
        health.armor -= vest;
        health.hp = (health.hp - body).max(0.0);
        health.since_damage_s = 0.0;
        *hit_cooldown = 1.2;
        let left = if body > 0.0 { format!("Vida {:.0}", health.hp) } else { format!("Chaleco {:.0}", health.armor) };
        notice.write(Notice(format!("{left} (daño por {cause})")));
        info!("daño por {cause}: -{damage:.0}, chaleco {:.0}, vida {:.0}", health.armor, health.hp);
    } else if health.since_damage_s > 7.0 && health.hp > 0.0 && health.hp < MAX_HEALTH {
        health.hp = (health.hp + 5.0 * dt).min(MAX_HEALTH);
    }
    if health.hp <= 0.0 {
        // Muerte: reapareces a pie en el arranque, alerta a 0.
        let at = respawn.map_or_else(|| crate::ground::spot(crate::ground::current().file.start.at, 0.15), |r| r.0);
        pt.translation = at + Vec3::Y * city_physics::character::FLOAT_HEIGHT_M;
        grace.start();
        if let Some(vel) = vel.as_deref_mut() {
            vel.0 = Vec3::ZERO;
        }
        driving.0 = None;
        *vis = Visibility::Inherited;
        commands
            .entity(pe)
            .remove::<(RigidBodyDisabled, ColliderDisabled)>();
        *health = PlayerHealth::default();
        died.write(PlayerDied);
        info!("jugador muerto: reaparece en ({:.0}, {:.0})", at.x, at.z);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_vest_takes_the_hit_first_except_when_falling() {
        assert_eq!(split_damage(30.0, 100.0, "disparo"), (30.0, 0.0));
        assert_eq!(split_damage(30.0, 10.0, "explosión"), (10.0, 20.0));
        assert_eq!(split_damage(30.0, 100.0, "caída"), (0.0, 30.0));
    }

    #[test]
    fn only_real_falls_hurt() {
        assert_eq!(fall_damage(0.8), 0.0, "bajar de un seto");
        assert_eq!(fall_damage(4.0), 0.0);
        assert!((10.0..25.0).contains(&fall_damage(8.0)));
        assert!(fall_damage(20.0) > 60.0);
    }

    #[test]
    fn being_taken_somewhere_else_is_not_a_fall() {
        // Cayendo a 40 m/s, también con un fotograma muy largo, y corriendo.
        assert!(!carried(40.0 / 60.0, -40.0, 1.0 / 60.0) && !carried(10.0, -40.0, 0.25) && !carried(0.2, 0.0, 1.0 / 60.0));
        assert!(carried(60.0, -10.0, 1.0 / 60.0) && carried(200.0, 0.0, 1.0 / 60.0));
    }
}
