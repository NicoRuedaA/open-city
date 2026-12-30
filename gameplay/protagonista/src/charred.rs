//! A quien le revienta algo al lado queda chamuscado y humeando: ropa y piel negras de hollín.
//! Vale para cualquiera, también para los del combate de aura. Se le quita al levantarse o al
//! volver como otra persona.

use crate::driving::KnockedDown;
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use city_render::destruction::Puff;

/// Cuánto rato humea (s).
const SMOKES_S: f32 = 5.0;
/// Cada cuánto se repasa el modelo: al cambiar de detalle, las mallas son otras (s).
const CHECK_S: f32 = 0.25;
/// Lo que deja pasar el hollín.
const SOOT: [f32; 3] = [0.11, 0.095, 0.085];

#[derive(Component, Default)]
pub struct Charred {
    age: f32,
    check_in: f32,
    puff_in: f32,
    /// Mallas tiznadas y el material que tenían.
    clean: Vec<(Entity, Handle<StandardMaterial>)>,
}

pub struct CharredPlugin;

impl Plugin for CharredPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (blacken, smoke, wash).chain().run_if(crate::game::not_paused));
    }
}

fn blacken(
    time: Res<Time>,
    mut bodies: Query<(Entity, &mut Charred)>,
    children: Query<&Children>,
    mut skins: Query<&mut MeshMaterial3d<StandardMaterial>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    // De cada material, su versión tiznada: la comparten todos los cuerpos.
    mut soot: Local<HashMap<AssetId<StandardMaterial>, Handle<StandardMaterial>>>,
) {
    for (body, mut charred) in &mut bodies {
        charred.age += time.delta_secs();
        charred.check_in -= time.delta_secs();
        if charred.check_in > 0.0 {
            continue;
        }
        charred.check_in = CHECK_S;
        charred.clean.retain(|(e, _)| skins.contains(*e));
        for e in children.iter_descendants(body) {
            let Ok(mut skin) = skins.get_mut(e) else { continue };
            if charred.clean.iter().any(|(known, _)| *known == e) {
                continue;
            }
            let Some(own) = materials.get(&skin.0).cloned() else { continue };
            let dark = soot.entry(skin.0.id()).or_insert_with(|| materials.add(sooty(own))).clone();
            let clean = std::mem::replace(&mut skin.0, dark);
            charred.clean.push((e, clean));
        }
    }
}

/// Se siguen adivinando la cara y la ropa debajo del hollín.
fn sooty(mut own: StandardMaterial) -> StandardMaterial {
    let c = own.base_color.to_linear();
    own.base_color = Color::linear_rgba(c.red * SOOT[0], c.green * SOOT[1], c.blue * SOOT[2], c.alpha);
    own.perceptual_roughness = 1.0;
    own.reflectance = 0.1;
    own
}

fn smoke(time: Res<Time>, mut commands: Commands, mut bodies: Query<(&KnockedDown, &mut Charred)>) {
    for (down, mut charred) in &mut bodies {
        charred.puff_in -= time.delta_secs();
        let Some(chest) = down.chest().filter(|_| charred.puff_in <= 0.0 && charred.age < SMOKES_S) else { continue };
        let left = 1.0 - charred.age / SMOKES_S;
        // En el aire deja estela; tendido, un hilo.
        charred.puff_in = if down.landed() { 0.14 } else { 0.03 };
        let seed = (charred.age * 7919.0) as u32 ^ (chest.x * 131.0) as i32 as u32;
        let sway = Vec3::new((seed % 7) as f32 - 3.0, 0.0, (seed % 5) as f32 - 2.0) * 0.06;
        let mut puff = Puff::new(Vec3::Y * 0.5 + sway, 0.26, 0.9, 1.1, [0.10, 0.095, 0.09], 0.15 + 0.45 * left);
        (puff.rise, puff.seed) = (0.8, seed);
        commands.spawn((puff, Transform::from_translation(chest), Visibility::default()));
        if charred.age < 0.7 {
            let mut flame = Puff::new(Vec3::Y * 0.8 + sway, 0.20, 0.3, 0.22, [1.0, 0.45, 0.10], 0.9);
            (flame.additive, flame.seed) = (true, seed ^ 5);
            commands.spawn((flame, Transform::from_translation(chest), Visibility::default()));
        }
    }
}

/// Ya en pie, limpio.
fn wash(mut commands: Commands, bodies: Query<(Entity, &Charred), Without<KnockedDown>>, mut skins: Query<&mut MeshMaterial3d<StandardMaterial>>) {
    for (body, charred) in &bodies {
        // Recién alcanzado, aún no ha caído.
        if charred.age < CHECK_S {
            continue;
        }
        for (e, clean) in &charred.clean {
            if let Ok(mut skin) = skins.get_mut(*e) {
                skin.0 = clean.clone();
            }
        }
        commands.entity(body).remove::<Charred>();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn a_blast_victim_is_black_until_they_get_up() {
        let mut app = App::new();
        app.init_resource::<Time>().init_resource::<Assets<StandardMaterial>>().add_systems(Update, (blacken, smoke, wash).chain());
        let clean = app.world_mut().resource_mut::<Assets<StandardMaterial>>().add(StandardMaterial::from(Color::WHITE));
        let t = Transform::default();
        let body = app.world_mut().spawn((t, Charred::default(), KnockedDown::thrown(&t, Vec3::Y, true))).id();
        let skin = app.world_mut().spawn((MeshMaterial3d(clean.clone()), ChildOf(body))).id();
        app.world_mut().resource_mut::<Time>().advance_by(Duration::from_millis(300));
        app.update();
        let worn = app.world().get::<MeshMaterial3d<StandardMaterial>>(skin).unwrap().0.clone();
        let colour = app.world().resource::<Assets<StandardMaterial>>().get(&worn).unwrap().base_color.to_linear();
        assert!(colour.red < 0.2 && worn != clean, "sigue limpio");
        app.world_mut().entity_mut(body).remove::<KnockedDown>();
        app.update();
        assert_eq!(app.world().get::<MeshMaterial3d<StandardMaterial>>(skin).unwrap().0, clean, "ya en pie, sigue negro");
        assert!(!app.world().entity(body).contains::<Charred>());
    }
}
