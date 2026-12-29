//! Gente que pasea por el territorio ([`crate::territory`]): da la vuelta a la manzana cerca de quien
//! juega. A quien se queda lejos se le quita, y sale otra persona más adelante, donde no se la ve llegar.

use super::*;
use crate::player::MainCamera;
use crate::territory::Outskirts;
use rand_chacha::rand_core::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;

/// Metros a los que sale alguien, y a los que se va.
const APPEAR_M: [f32; 2] = [32.0, 105.0];
const LEAVE_M: f32 = 140.0;
/// Una vuelta más corta que esto no es un paseo.
const SHORT_M: f32 = 30.0;

/// Alguien de paso.
#[derive(Component)]
pub(super) struct Passer;

pub(super) struct State {
    rng: ChaCha8Rng,
    born: u64,
    wait: f32,
    /// Al empezar salen todos, se vean o no.
    first: bool,
}

impl Default for State {
    fn default() -> Self {
        Self { rng: ChaCha8Rng::seed_from_u64(0x9A5E), born: 0, wait: 0.0, first: true }
    }
}

fn unit(rng: &mut ChaCha8Rng) -> f32 {
    rng.next_u32() as f32 / u32::MAX as f32
}

#[allow(clippy::too_many_arguments)]
pub(super) fn pass_by(
    time: Res<Time>,
    mut state: Local<State>,
    assets: Res<RocketboxAssets>,
    outskirts: Option<Res<Outskirts>>,
    mut routes: ResMut<CrowdRoutes>,
    player: Query<&Transform, With<city_physics::character::PlayerCharacter>>,
    cam: Query<&Transform, With<MainCamera>>,
    peds: Query<(Entity, &RocketboxPed, &Transform, Has<Passer>, Has<crate::pedestrian::Busy>)>,
    mut commands: Commands,
) {
    let (Some(outskirts), Some(extent)) = (outskirts, crate::city::current().extent.as_ref()) else { return };
    state.wait -= time.delta_secs();
    if !assets.crowd_spawned || state.wait > 0.0 {
        return;
    }
    let (Ok(player), Ok(cam)) = (player.single(), cam.single()) else { return };
    state.wait = 0.25;
    let here = player.translation;
    let mut left = 0;
    let mut used = vec![false; routes.routes.len()];
    for (e, ped, at, passer, busy) in &peds {
        if passer && !busy && at.translation.distance(here) > LEAVE_M && crate::traffic::unseen(cam, at.translation) {
            commands.entity(e).despawn();
            continue;
        }
        if let Some(u) = used.get_mut(ped.route) {
            *u = true;
        }
        left += passer as usize;
    }
    if left >= extent.people {
        state.first = false;
        return;
    }
    let walks: Vec<_> = outskirts.walks_near(here.xz(), APPEAR_M[1]).into_iter().filter(|w| w.len() > 2).collect();
    if walks.is_empty() {
        return;
    }
    let births = if state.first { 4 } else { 1 };
    for _ in 0..births.min(extent.people - left) {
        let w = &walks[(state.rng.next_u32() as usize) % walks.len()];
        let mut pts: Vec<(f32, f32)> = w.iter().map(|p| (p.x, p.y)).collect();
        // La mitad, al revés.
        if state.rng.next_u32().is_multiple_of(2) {
            pts.reverse();
        }
        let route = Route { pts, pauses: Vec::new(), lift: city_proto::territory::KERB_M };
        if route.total() < SHORT_M {
            continue;
        }
        let (seg, dist) = route.at(unit(&mut state.rng));
        let (pos, yaw) = route.pos(seg, dist);
        let d = pos.distance(here);
        if d > APPEAR_M[1] || d < if state.first { 6.0 } else { APPEAR_M[0] } || (!state.first && !crate::traffic::unseen(cam, pos) && d < 80.0) {
            continue;
        }
        state.born += 1;
        let seed = 0xA000 + state.born;
        let identity = Some(civilian_identity(state.rng.next_u32() as usize % 4096)).filter(|i| cast().identities[*i].id != crate::aura::FURRY).unwrap_or_else(|| civilian_identity(1));
        let (scale, _, pace) = variation(seed);
        // Se aprovecha el sitio de un paseo que ya no hace nadie; los de la ciudad a mano se quedan.
        let slot = match used.iter().enumerate().skip(routes.by_hand).find(|(_, u)| !**u) {
            Some((i, _)) => i,
            None => {
                routes.routes.push(Route { pts: Vec::new(), pauses: Vec::new(), lift: 0.0 });
                used.push(false);
                routes.routes.len() - 1
            }
        };
        used[slot] = true;
        routes.routes[slot] = route;
        commands.spawn((
            Name::new(format!("rocketbox {} de paso {}", cast().identities[identity].id, state.born)),
            Passer,
            Transform::from_translation(pos).with_rotation(Quat::from_rotation_y(yaw)),
            Visibility::default(),
            RocketboxPed { flee: Vec3::ZERO, trail: Vec::new(), route: slot, seg, dist, speed: cast().identities[identity].walk_speed * scale.y * pace, bench: false, pause_timer: 0.0, pause_yaw: yaw, pauses: false },
            RocketboxAvatar::new(identity, seed, 0.0, 0.0),
        ));
    }
}
