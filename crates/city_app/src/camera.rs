//! Obstáculos de la cámara en tercera persona. Barre una esfera, no una línea:
//! con la línea se colaban toldos y cantos, y saltaba al rozar una esquina.
//! Lo fino (farolas, troncos, sombrillas) no la mueve: se vuelve transparente.

use crate::pedestrian::Pedestrian;
use crate::player::{CameraMode, MainCamera};
use crate::rocketbox::RocketboxPed;
use avian3d::prelude::*;
use bevy::prelude::*;
use city_physics::character::PlayerCharacter;
use city_render::breakable::{Breakable, Fallen, PropKind};
use city_stream::{Debris, StructCollider};
use std::collections::{HashMap, HashSet};

/// Radio de la esfera (m): más que lo que hay hasta la esquina de la imagen.
const RADIUS_M: f32 = 0.24;
/// Lo que ocupa el objetivo: más cerca de una pared se ve su interior.
const LENS_M: f32 = 0.15;
/// Por debajo de esta distancia la cámara se va al hombro, fuera de la nuca.
const NAPE_M: f32 = 1.5;
/// Rapidez al acercarse y al alejarse (1/s).
const CLOSE_IN: f32 = 22.0;
const PULL_OUT: f32 = 3.5;
/// Franja de los toldos de las tiendas y cuánto salen (m). No tienen choque
/// propio: son dibujo del edificio.
const AWNING_Y: std::ops::Range<f32> = 2.35..3.95;
const AWNING_M: f32 = 1.1;

#[allow(clippy::type_complexity)]
#[derive(bevy::ecs::system::SystemParam)]
pub struct Obstacles<'w, 's> {
    spatial: SpatialQuery<'w, 's>,
    people: Query<'w, 's, (), Or<(With<Pedestrian>, With<RocketboxPed>)>>,
    props: Query<'w, 's, &'static Breakable>,
    debris: Query<'w, 's, &'static LinearVelocity, With<Debris>>,
    walls: Query<'w, 's, (), With<StructCollider>>,
}

/// Lo que se ve a través en vez de empujar la cámara.
pub fn thin(kind: PropKind) -> bool {
    matches!(kind, PropKind::Lamp | PropKind::Post | PropKind::Tree | PropKind::Clock | PropKind::Parasol | PropKind::Bollard | PropKind::Chair)
}

impl Obstacles<'_, '_> {
    /// Ni la gente ni lo que pasa volando mueven la cámara.
    pub fn blocks(&self, e: Entity) -> bool {
        !self.people.contains(e) && !self.props.get(e).is_ok_and(|b| thin(b.kind)) && !self.debris.get(e).is_ok_and(|v| v.length() > 0.7)
    }

    fn sweep(&self, from: Vec3, dir: Vec3, max: f32, filter: &SpatialQueryFilter) -> f32 {
        let Ok(dir) = Dir3::new(dir) else { return max };
        let cfg = ShapeCastConfig { ignore_origin_penetration: true, ..ShapeCastConfig::from_max_distance(max) };
        self.spatial
            .cast_shape_predicate(&Collider::sphere(RADIUS_M), from, Quat::IDENTITY, dir, &cfg, filter, &|e| self.blocks(e))
            .map_or(max, |h| h.distance)
    }

    fn inside(&self, p: Vec3, filter: &SpatialQueryFilter) -> bool {
        self.spatial.shape_intersections(&Collider::sphere(LENS_M), p, Quat::IDENTITY, filter).into_iter().any(|e| self.blocks(e))
    }

    /// Hasta dónde llega sin meterse en un toldo de tienda.
    fn under_awnings(&self, from: Vec3, dir: Vec3, max: f32, filter: &SpatialQueryFilter) -> f32 {
        let near = Collider::sphere(AWNING_M);
        let mut d = 0.3;
        while d < max {
            let p = from + dir * d;
            if AWNING_Y.contains(&p.y)
                && self.spatial.shape_intersections(&near, p, Quat::IDENTITY, filter).iter().any(|e| self.walls.contains(*e))
            {
                return d - 0.3;
            }
            d += 0.3;
        }
        max
    }

    /// Sitio de la cámara: `head` es el personaje y `target` el punto al que
    /// mira. `state` guarda la distancia suavizada.
    pub fn place(&self, head: Vec3, target: Vec3, rot: Quat, want: f32, dt: f32, state: &mut Option<f32>, filter: &SpatialQueryFilter) -> Vec3 {
        // El hombro no puede quedar al otro lado de una pared.
        let side = target - head;
        let target = head + side.normalize_or_zero() * self.sweep(head, side, side.length(), filter);
        let back = rot * Vec3::Z;
        let free = self.sweep(target, back, want, filter);
        let free = self.under_awnings(target, back, free, filter);
        let d = state.get_or_insert(free);
        *d += (free - *d) * (1.0 - (-dt * if free < *d { CLOSE_IN } else { PULL_OUT }).exp());
        // En una casa del decorado las paredes son finas: llegar poco a poco sería asomarse a la calle.
        if crate::city::current().room_at(head.x, head.z).is_some() {
            *d = d.min(free);
        }
        // Suave, pero nunca dentro de nada: se le vería el interior en negro.
        while *d > free && self.inside(target + back * *d, filter) {
            *d = (*d - 0.08).max(free);
        }
        // Sin sitio detrás: al lado de la cabeza y algo por encima.
        let tight = (1.0 - *d / NAPE_M).clamp(0.0, 1.0);
        let base = target + back * *d;
        if tight <= 0.0 {
            return base;
        }
        let (right, up) = (rot * Vec3::X, Vec3::Y * 0.22);
        let reach = 0.5 * tight;
        let (r, l) = (self.sweep(base, right + up, reach, filter), self.sweep(base, up - right, reach, filter));
        if r + 0.05 >= l { base + (right + up).normalize() * r } else { base + (up - right).normalize() * l }
    }
}

/// Material original de una malla que ahora se ve transparente.
#[derive(Component)]
pub struct SeeThrough(Handle<StandardMaterial>);

/// ¿Pasa el segmento de la cámara al personaje junto al eje vertical de algo fino?
fn covers(cam: Vec3, player: Vec3, axis: Vec3, height: f32, radius: f32) -> bool {
    let (a, d) = (cam.xz(), player.xz() - cam.xz());
    // Lo que el personaje tiene detrás no lo tapa.
    let t = (axis.xz() - a).dot(d) / d.length_squared().max(1e-4);
    let y = cam.y + (player.y - cam.y) * t.clamp(0.0, 1.0);
    (-0.15..0.93).contains(&t) && (a + d * t).distance(axis.xz()) < radius && (axis.y..axis.y + height).contains(&y)
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn see_through(
    mut commands: Commands,
    mode: Res<CameraMode>,
    cam: Query<&Transform, With<MainCamera>>,
    player: Query<&Transform, With<PlayerCharacter>>,
    props: Query<(Entity, &Transform, &Breakable), Without<Fallen>>,
    kids: Query<&Children>,
    meshes: Query<(&MeshMaterial3d<StandardMaterial>, Has<SeeThrough>)>,
    faded: Query<(Entity, &SeeThrough)>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut clear: Local<HashMap<AssetId<StandardMaterial>, Handle<StandardMaterial>>>,
) {
    let (Ok(c), Ok(p)) = (cam.single(), player.single()) else { return };
    let mut now = HashSet::new();
    if *mode == CameraMode::ThirdPerson {
        for (e, t, b) in &props {
            if !thin(b.kind) || !covers(c.translation, p.translation, t.translation, b.height_m, if b.kind == PropKind::Clock { 0.85 } else { 0.42 }) {
                continue;
            }
            for m in kids.iter_descendants(e) {
                let Ok((mat, done)) = meshes.get(m) else { continue };
                now.insert(m);
                if done {
                    continue;
                }
                let Some(original) = materials.get(&mat.0).cloned() else { continue };
                let see = clear.entry(mat.0.id()).or_insert_with(|| {
                    materials.add(StandardMaterial { alpha_mode: AlphaMode::Blend, base_color: original.base_color.with_alpha(0.22), ..original })
                });
                commands.entity(m).insert((SeeThrough(mat.0.clone()), MeshMaterial3d(see.clone())));
            }
        }
    }
    for (e, s) in &faded {
        if !now.contains(&e) {
            commands.entity(e).insert(MeshMaterial3d(s.0.clone())).remove::<SeeThrough>();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_stands_between_camera_and_player_covers() {
        let (cam, player) = (Vec3::new(0.0, 2.0, 4.0), Vec3::new(0.0, 1.0, 0.0));
        assert!(covers(cam, player, Vec3::new(0.2, 0.0, 2.0), 7.0, 0.42));
        assert!(!covers(cam, player, Vec3::new(1.0, 0.0, 2.0), 7.0, 0.42), "a un lado");
        assert!(!covers(cam, player, Vec3::new(0.0, 0.0, -1.0), 7.0, 0.42), "detrás del personaje");
        assert!(!covers(cam, player, Vec3::new(0.0, 0.0, 2.0), 0.9, 0.42), "más bajo que la línea");
    }
}
