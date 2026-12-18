//! Tipos base de Open City (documento 03). Sin dependencia de Bevy (documento 02 §3, regla 1).

pub mod coords;
pub mod delta;
pub mod ids;
pub mod layout;
pub mod structural;

pub use coords::*;
pub use delta::*;
pub use ids::*;
pub use layout::*;
pub use structural::*;
