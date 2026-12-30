//! Modo turista: pasear por la ciudad sin nada más.
//!
//! Se elige en la pantalla de inicio. Se anda, se abren puertas, se mira con la cámara libre y se
//! puede entrar en los minijuegos. No hay armas, golpes, coches que llevarse, dinero, tiendas,
//! encargos ni policía, y nada hace daño. Tampoco se guarda: la partida de siempre queda como estaba.
//!
//! Dura hasta que se cierra el juego. Lo que sobra se quita al empezar ([`arrive`]) y solo llegan al
//! juego las teclas de [`KEYS`]: una mecánica nueva con su tecla se queda fuera sin hacer nada.
//!
//! `OC_TURISTA=1` entra directo, sin pantalla de inicio.

use crate::hud::{GameplayHud, PlayerHealth};
use crate::marker::Blip;
use crate::menu::{Menu, MenuInputSet, GLOBAL_KEYS};
use crate::minigames::Minigame;
use crate::weapon::GripState;
use crate::witness::Alert;
use bevy::prelude::*;

/// Presente mientras se pasea.
#[derive(Resource, Debug, Default)]
pub struct Tourist;

/// Condición para lo que un turista no tiene.
pub fn playing(tourist: Option<Res<Tourist>>) -> bool {
    tourist.is_none()
}

/// Andar, abrir, cámara libre (con Q y E para bajar y subir) y pausa.
const KEYS: [KeyCode; 16] = [
    KeyCode::KeyW,
    KeyCode::KeyA,
    KeyCode::KeyS,
    KeyCode::KeyD,
    KeyCode::ArrowUp,
    KeyCode::ArrowDown,
    KeyCode::ArrowLeft,
    KeyCode::ArrowRight,
    KeyCode::ShiftLeft,
    KeyCode::ShiftRight,
    KeyCode::Space,
    KeyCode::KeyE,
    KeyCode::KeyQ,
    KeyCode::KeyV,
    KeyCode::KeyP,
    KeyCode::Escape,
];

pub struct TouristPlugin;

impl Plugin for TouristPlugin {
    fn build(&self, app: &mut App) {
        if asked() {
            app.init_resource::<Tourist>();
        }
        // Las teclas, cuando el menú y los minijuegos ya han leído las suyas.
        app.add_systems(PreUpdate, only_walking.after(MenuInputSet).run_if(resource_exists::<Tourist>))
            .add_systems(Update, arrive.run_if(resource_added::<Tourist>));
    }
}

pub fn asked() -> bool {
    std::env::var("OC_TURISTA").is_ok_and(|v| v == "1")
}

fn only_walking(mut keys: ResMut<ButtonInput<KeyCode>>) {
    let other: Vec<KeyCode> = keys.get_pressed().chain(keys.get_just_pressed()).filter(|k| !KEYS.contains(k) && !GLOBAL_KEYS.contains(k)).copied().collect();
    for k in other {
        keys.reset(k);
    }
}

/// Fuera aros de tiendas y encargos (y sus letras en el mapa), marcador de vida y dinero, y armas.
fn arrive(
    mut commands: Commands,
    extras: Query<Entity, Or<(With<Blip>, With<GameplayHud>)>>,
    mut menu: ResMut<Menu>,
    (mut grip, mut health, mut alert): (ResMut<GripState>, ResMut<PlayerHealth>, ResMut<Alert>),
    game: Option<ResMut<Minigame>>,
) {
    for e in &extras {
        commands.entity(e).despawn();
    }
    menu.tourist = true;
    grip.unarmed = true;
    *health = PlayerHealth::default();
    alert.0.clear();
    // Se juega por jugar: aquí no hay dinero.
    if let Some(mut game) = game {
        for level in game.songs.iter_mut().flat_map(|s| &mut s.levels) {
            level.prize = 0;
        }
    }
    info!("modo turista: solo pasear");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_keys_for_walking_get_through() {
        let mut app = App::new();
        app.init_resource::<ButtonInput<KeyCode>>().add_systems(Update, only_walking);
        let blocked = [KeyCode::KeyF, KeyCode::KeyR, KeyCode::KeyT, KeyCode::KeyB, KeyCode::Digit1, KeyCode::Digit4, KeyCode::Digit5, KeyCode::F5, KeyCode::F9];
        let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        for k in KEYS.into_iter().chain(GLOBAL_KEYS).chain(blocked) {
            keys.press(k);
        }
        app.update();
        let keys = app.world().resource::<ButtonInput<KeyCode>>();
        assert!(blocked.iter().all(|k| !keys.pressed(*k) && !keys.just_pressed(*k)));
        assert!(KEYS.iter().chain(&GLOBAL_KEYS).all(|k| keys.just_pressed(*k)));
    }

    #[test]
    fn arriving_takes_away_shops_and_weapons() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<Menu>()
            .init_resource::<GripState>()
            .insert_resource(PlayerHealth { hp: 40.0, armor: 0.0, since_damage_s: 0.0 })
            .init_resource::<Alert>()
            .add_plugins(TouristPlugin);
        app.world_mut().resource_mut::<Alert>().0.level = 3;
        let shop = app.world_mut().spawn(Blip { letter: 'T', tint: Color::WHITE, guide: false }).id();
        let money = app.world_mut().spawn(GameplayHud).id();
        app.update();
        assert!(app.world().get_entity(shop).is_ok(), "sin elegirlo no cambia nada");
        app.init_resource::<Tourist>();
        app.update();
        assert!(app.world().get_entity(shop).is_err() && app.world().get_entity(money).is_err());
        assert!(app.world().resource::<GripState>().unarmed && app.world().resource::<Menu>().tourist);
        assert_eq!((app.world().resource::<PlayerHealth>().hp, app.world().resource::<Alert>().0.level), (100.0, 0));
    }
}
