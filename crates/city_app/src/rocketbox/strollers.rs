//! Gente que se saca a propósito (`crate::mcp`): da vueltas alrededor de un punto hasta que se la quita.

use super::*;

/// Alguien sacado así.
#[derive(Component)]
pub struct Strolling;

/// Sitio que ocupa cada uno en la vuelta y radio de la más corta (m).
const EACH_M: f32 = 1.4;
const TIGHT_M: f32 = 2.5;

/// Radio (m) de la vuelta que dan `count` personas.
pub fn radius(count: usize) -> f32 {
    (count as f32 * EACH_M / std::f32::consts::TAU).max(TIGHT_M)
}

/// Saca a `count` personas que dan vueltas alrededor de `at`, a `lift` metros del suelo de la ciudad.
/// Nada si la gente de la ciudad aún no está.
pub fn stroll(world: &mut World, at: Vec3, count: usize, lift: f32) -> Option<Vec<Entity>> {
    if !world.get_resource::<Crowd>().is_some_and(|c| c.spawned) {
        return None;
    }
    let born = world.query::<&Strolling>().iter(world).count();
    let walking: Vec<usize> = world.query::<&RocketboxPed>().iter(world).map(|p| p.route).collect();
    let mut routes = world.get_resource_mut::<CrowdRoutes>()?;
    let mut used = vec![false; routes.routes.len()];
    for r in walking {
        if let Some(u) = used.get_mut(r) {
            *u = true;
        }
    }
    let r = radius(count);
    let pts = (0..RING_POINTS).map(|i| i as f32 * std::f32::consts::TAU / RING_POINTS as f32).map(|a| (at.x + r * a.cos(), at.z + r * a.sin())).collect();
    let slot = routes.put(&mut used, Route { pts, pauses: Vec::new(), lift, under: Vec::new() });
    let route = &routes.routes[slot];
    let places: Vec<_> = (0..count)
        .map(|i| {
            let (seg, dist) = route.at(i as f32 / count as f32);
            ((slot, seg, dist), route.pos(seg, dist))
        })
        .collect();
    let people = places.into_iter().enumerate().map(|(i, (way, place))| {
        let n = born + i;
        let identity = Some(civilian_identity(n)).filter(|i| cast().identities[*i].id != crate::aura::FURRY).unwrap_or_else(|| civilian_identity(n + 1));
        (Strolling, walker(format!("rocketbox {} pedido #{n}", cast().identities[identity].id), identity, 0xB000 + n as u64, way, place))
    });
    let people: Vec<_> = people.collect();
    Some(people.into_iter().map(|p| world.spawn(p).id()).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn people_asked_for_walk_around_the_point_and_reuse_old_routes() {
        let mut world = World::new();
        assert!(stroll(&mut world, Vec3::ZERO, 3, 0.0).is_none(), "sin la gente de la ciudad no se puede");
        world.insert_resource(Crowd { spawned: true, ..default() });
        world.insert_resource(CrowdRoutes { routes: city_routes(), by_hand: city_routes().len() });
        let hand = world.resource::<CrowdRoutes>().by_hand;
        let at = crate::city::spot([20.0, 30.0], 0.0);
        let people = stroll(&mut world, at, 20, 0.0).unwrap();
        assert_eq!(people.len(), 20);
        for (i, e) in people.iter().enumerate() {
            let here = world.get::<Transform>(*e).unwrap().translation;
            assert!((here.xz().distance(at.xz()) - radius(20)).abs() < 0.1);
            for other in &people[i + 1..] {
                assert!(world.get::<Transform>(*other).unwrap().translation.distance(here) > 1.0, "encimados");
            }
        }
        assert_eq!(world.resource::<CrowdRoutes>().routes.len(), hand + 1);
        for e in people {
            world.despawn(e);
        }
        stroll(&mut world, at, 1, 0.0).unwrap();
        assert_eq!(world.resource::<CrowdRoutes>().routes.len(), hand + 1, "se aprovecha el sitio del paseo que ya no hace nadie");
    }
}
