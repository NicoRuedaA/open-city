//! Reaparecer en sitio seguro. Quien reaparece (muerte o detención) pone en marcha
//! [`RespawnGrace`]; aquí se busca un hueco libre cerca del punto, se apartan los cascotes sueltos
//! y durante unos segundos los escombros no hacen daño.

use avian3d::prelude::*;
use bevy::prelude::*;
use city_physics::character::{PlayerCharacter, CAPSULE_RADIUS_M, CAPSULE_SEGMENT_M, FLOAT_HEIGHT_M};
use city_stream::Debris;

const GRACE_S: f32 = 4.0;
/// Radio alrededor del jugador que se limpia de cascotes sueltos (m).
const CLEAR_RADIUS_M: f32 = 2.2;

/// Segundos que quedan de protección. `fresh`: aún falta comprobar el sitio.
#[derive(Resource, Debug, Default)]
pub struct RespawnGrace {
    pub left_s: f32,
    fresh: bool,
}

impl RespawnGrace {
    pub fn start(&mut self) {
        *self = Self { left_s: GRACE_S, fresh: true };
    }
}

/// Si `from` (centro del cuerpo) está ocupado, el hueco libre más cercano alrededor, de pie en su suelo.
/// Nada si ya está libre o no hay ninguno. Lo `loose` no estorba ni sirve de suelo.
pub fn free_spot(spatial: &SpatialQuery, player: Entity, from: Vec3, loose: impl Fn(Entity) -> bool) -> Option<Vec3> {
    let filter = SpatialQueryFilter::from_excluded_entities([player]);
    let body = Collider::capsule(CAPSULE_RADIUS_M, CAPSULE_SEGMENT_M);
    let free = |at: Vec3| spatial.shape_intersections(&body, at, Quat::IDENTITY, &filter).iter().all(|e| loose(*e));
    let ring = (0..24).map(|i| {
        let (r, a) = (3.0 * (1 + i / 8) as f32, i as f32 * std::f32::consts::FRAC_PI_4);
        from + Vec3::new(a.cos() * r, 0.0, a.sin() * r)
    });
    let ground = |at: Vec3| {
        let hit = spatial.cast_ray_predicate(at + Vec3::Y * 1.5, Dir3::NEG_Y, 5.0, true, &filter, &|e| !loose(e))?;
        Some(at.with_y(at.y + 1.5 - hit.distance + FLOAT_HEIGHT_M + 0.05))
    };
    if free(from) { None } else { ring.filter_map(ground).find(|p| free(*p)) }
}

pub fn settle(
    time: Res<Time>,
    spatial: SpatialQuery,
    mut commands: Commands,
    mut grace: ResMut<RespawnGrace>,
    mut player: Query<(Entity, &mut Transform), With<PlayerCharacter>>,
    debris: Query<(Entity, &Transform), (With<Debris>, Without<PlayerCharacter>)>,
) {
    if grace.left_s <= 0.0 {
        return;
    }
    grace.left_s -= time.delta_secs();
    let Ok((pe, mut pt)) = player.single_mut() else { return };
    if std::mem::take(&mut grace.fresh)
        && let Some(at) = free_spot(&spatial, pe, pt.translation, |e| debris.contains(e))
    {
        pt.translation = at;
    }
    for (e, t) in &debris {
        if t.translation.distance_squared(pt.translation) < CLEAR_RADIUS_M * CLEAR_RADIUS_M {
            commands.entity(e).despawn();
        }
    }
}

/// Pies del jugador al reaparecer tras una detención.
#[derive(Resource, Debug, Clone, Copy)]
pub struct RespawnPoint(pub Vec3);
