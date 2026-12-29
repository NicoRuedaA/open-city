//! Deterministic player face generation, independent of any engine or renderer.
//!
//! Ported from the JavaScript `face-generator` project (GPL-2.0-only).

mod accessories;
mod aging;
mod appearance;
mod casual;
mod citizen;
mod code;
mod expression;
mod extras;
mod eyes;
mod face;
mod facial_hair;
mod feature;
mod gestures;
mod growth;
mod hair;
mod life;
mod math;
mod mesh;
mod model;
mod moves;
mod outfit;
mod physique;
mod population;
mod profile;
mod random;
mod sheet;
mod strip;
#[doc(hidden)]
pub mod table;
mod team;
mod variation;

pub use accessories::Hat;
pub use appearance::{Appearance, HairPattern, HairStyle, Pigment, SkinDetail, SkinRegions};
pub use casual::{Casual, CasualBottom, CasualShoes, CasualTop, Print};
pub use code::{CodeError, STYLE};
pub use expression::{Expression, Gaze};
pub use extras::Extra;
pub use eyes::{CONTACT_SAMPLES, EyeRig, Eyes, IrisDetail, Sphere};
pub use face::{
    FIELD_COUNT, Face, FaceGenerator, FaceShape, HeadParts, HeadTopology, NEIGHBORS, Neck,
    Underlay, bust_neighbors,
};
pub use feature::Feature;
pub use gestures::{FaceMove, Movement};
pub use growth::{ADULT, CITIZEN_AGES};
pub use hair::{HEAD_CENTER, Part, Parting};
pub use math::{cloth_color, srgb_to_linear};
pub use mesh::{Detail, Mesh, REDUCED_FRACTION, StrandMesh, StrandVertex};
pub use model::{Identity, smooth_normals};
pub use moves::Muscles;
pub use outfit::{BUST_SEGMENTS, Bust, Glasses};
pub use physique::{Measure, Physique};
pub use profile::{Kit, MAX_AGE, MIN_AGE, Presentation, Profile, Rgb};
pub use random::{Randomizer, hash_seed};
pub use sheet::Sheet;
pub use strip::{Crest, Number, Strip};
pub use team::Team;
pub use variation::{Trait, Variation};
