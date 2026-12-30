//! En qué estado está la partida, para lo que lleva el protagonista: parada, de turista, ante un mostrador…
//! Lo decide el juego; aquí solo se mira.

use bevy::prelude::*;

/// Juego parado porque hay un menú abierto. Lo decide `crate::menu`.
#[derive(Resource, Debug, Default, Clone, Copy)]
pub struct Paused {
    pub active: bool,
}

/// Condición para los sistemas de juego: no corren en pausa. Sin recurso
/// (bench) no hay pausa y corren siempre.
pub fn not_paused(paused: Option<Res<Paused>>) -> bool {
    paused.is_none_or(|p| !p.active)
}

pub fn is_paused(paused: &Option<Res<Paused>>) -> bool {
    paused.as_ref().is_some_and(|p| p.active)
}

/// Presente mientras se pasea.
#[derive(Resource, Debug, Default)]
pub struct Tourist;

/// Condición para lo que un turista no tiene.
pub fn playing(tourist: Option<Res<Tourist>>) -> bool {
    tourist.is_none()
}

#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shop {
    Garage,
    Guns,
}

/// Quién se queda con la tecla E: la tienda en la que estás, el encargo que te ofrecen, un minijuego
/// o un quiosco.
#[derive(Resource, Debug, Default)]
pub struct Counter {
    pub shop: Option<Shop>,
    pub offer: bool,
    /// Un minijuego al que se puede entrar desde aquí (`crate::minigames`).
    pub game: bool,
    /// Una puerta de la ciudad (`crate::doors`).
    pub door: bool,
    /// Un quiosco con periódicos (`crate::press`).
    pub press: bool,
    pub row: usize,
}

impl Counter {
    pub fn takes_e(&self) -> bool {
        self.shop.is_some() || self.offer || self.game || self.door || self.press
    }
}

#[derive(Message, Debug, Clone, Copy)]
pub struct LoadGameRequest;

/// Aviso de que toca disparar. Solo está si el plano dice cuándo (`dispara`); si no, manda `OC_WEAPON_DEMO`.
#[derive(Resource)]
pub struct FireCue(pub bool);

/// Presente solo durante la escena de prueba.
#[derive(Resource)]
pub struct EscenaPrueba;

/// Hay un menú a la vista, aunque el juego siga montándose detrás.
#[derive(Resource, Debug, Default, Clone, Copy)]
pub struct MenuOpen(pub bool);

/// Manda un guion y no una persona: el ratón vale aunque no esté dentro de la ventana.
#[derive(Resource, Debug, Default, Clone, Copy)]
pub struct Scripted;

/// Fuente del juego: la Fira Mono completa en lugar del recorte que trae
/// Bevy, que no tiene tildes ni eñes. Vale para todos los textos.
pub fn spanish_font(app: &mut App) {
    let font = Font::from_bytes(include_bytes!("../../../assets/fonts/FiraMono-Regular.ttf").to_vec());
    let _ = app.world_mut().resource_mut::<Assets<Font>>().insert(AssetId::default(), font);
}
