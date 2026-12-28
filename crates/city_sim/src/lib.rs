//! Simulación sin render (documento 02 §3, regla 4).

pub mod hollow;
pub mod layout;
pub mod nav;
pub mod pednav;
pub mod parcel;
pub mod replay;
pub mod stability;
pub mod structure;
pub mod traffic;
pub mod witness;

pub use parcel::*;
pub use replay::*;
pub use stability::{PieceBox, Stability, StabilityConfig};
pub use structure::*;
