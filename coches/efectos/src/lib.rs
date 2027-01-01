//! Lo que se oye y se ve de un coche en marcha. Lo usan el juego y car-editor: un coche suena y echa
//! humo igual en los dos.

pub mod nitro;
pub mod puff;
pub mod smoke;
pub mod sound;

use bevy::prelude::*;

/// El coche que se conduce (`None` = a pie). Las llamas y las estelas del nitro son las suyas.
#[derive(Resource, Debug, Default, Clone, Copy)]
pub struct Driving(pub Option<Entity>);
