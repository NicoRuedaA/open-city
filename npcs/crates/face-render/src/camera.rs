//! Orbit camera around the portrait.

use std::f64::consts::PI;

use glam::dcamera::rh::{proj::opengl::perspective, view::look_at_mat4};
use glam::{DMat4, DVec3};

use face_core::{Gaze, Profile};

use crate::lighting::Lighting;

/// Point the camera looks at: the middle of the face.
const TARGET: DVec3 = DVec3::new(0.0, 0.246, 0.018);
/// Vertical field of view (radians) of the usual lens.
const FIELD_OF_VIEW: f64 = 0.40;

/// How much of a player is in the picture.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Framing {
    /// Head and shoulders.
    #[default]
    Portrait,
    /// Head to toe, for players with a body.
    Figure,
    /// The same from a camera that does not go up and down with the head: for
    /// films.
    Film {
        /// Centimeters that the picture shows from the ground up.
        height: u16,
        /// Millimeters that the player has come ahead when the shutter opens
        /// and when it closes, with the camera beside them: the ground goes
        /// back under their feet.
        ahead: [u32; 2],
    },
}

/// Heights (m) that the picture of a figure always shows: players keep their
/// size compared with each other, up to 2.1 m tall.
const FIGURE: [f64; 2] = [-1.69, 0.47];

/// The height that a whole player takes up.
#[derive(Clone, Copy)]
pub(crate) struct Extent {
    pub ground: f64,
    pub top: f64,
    /// Meters for each unit of the others.
    pub scale: f64,
}

impl Framing {
    /// Point the camera looks at, and its distance (m) for each one of
    /// [`Camera::distance`]. Raised arms make it step back.
    fn place(self, player: Option<Extent>) -> (DVec3, f64) {
        match self {
            Self::Portrait => (TARGET, 1.0),
            Self::Figure => {
                let usual = Extent {
                    ground: 0.0,
                    top: 0.0,
                    scale: 1.0,
                };
                let Extent { ground, top, scale } = player.unwrap_or(usual);
                let low = ground.min(FIGURE[0] / scale);
                let high = top.max(FIGURE[1] / scale);
                // With a margin above and below.
                (
                    DVec3::new(0.0, (low + high) / 2.0, 0.0),
                    (high - low) * 2.65,
                )
            }
            Self::Film { height, .. } => {
                let (ground, scale) = player.map_or((0.0, 1.0), |own| (own.ground, own.scale));
                let height = f64::from(height) / 100.0 / scale;
                // A bit of floor in front of the feet.
                let middle = ground + height * 0.49;
                (DVec3::new(0.0, middle, 0.0), height * 2.65)
            }
        }
    }

    /// Nearest and farthest distance (m) that is drawn.
    fn range(self) -> [f64; 2] {
        match self {
            Self::Portrait => [0.05, 5.0],
            Self::Figure | Self::Film { .. } => [1.0, 30.0],
        }
    }
}

/// Where the portrait is taken from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    /// Turn around the head (radians); 0 looks at the face from the front.
    pub yaw: f64,
    /// Tilt (radians); negative looks down from above.
    pub pitch: f64,
    /// Distance in meters, for the usual lens.
    pub distance: f64,
    /// Focal length compared with the usual lens. The camera moves along, so
    /// the head keeps its size: below 1 is a close, wide lens that enlarges
    /// the nose; above 1 is a far telephoto lens that flattens the face.
    pub lens: f64,
}

impl Default for Camera {
    /// Three-quarter view.
    fn default() -> Self {
        Self {
            yaw: 0.38,
            pitch: -0.06,
            distance: 1.0,
            lens: 1.0,
        }
    }
}

impl Camera {
    pub const FRONT: Self = Self {
        yaw: 0.0,
        pitch: 0.0,
        distance: 1.0,
        lens: 1.0,
    };

    /// For portraits with the clothes of the player.
    pub const BUST: Self = Self {
        yaw: 0.209_44,
        pitch: -0.06,
        distance: 1.0,
        lens: 1.0,
    };

    /// The usual one for the portrait of somebody. New faces have shoulders of
    /// their own that turn farther away, see [`Self::trunk`].
    pub fn usual(profile: &Profile) -> Self {
        match profile.variation() {
            Some(_) => Self::BUST,
            None => Self::default(),
        }
    }

    /// Nearest camera that keeps the head in the picture.
    pub fn clamped(self) -> Self {
        let or = |value: f64, fallback: f64| if value.is_finite() { value } else { fallback };
        let default = Self::default();
        Self {
            yaw: or(self.yaw, default.yaw).clamp(-PI, PI),
            pitch: or(self.pitch, default.pitch).clamp(-0.9, 0.9),
            distance: or(self.distance, default.distance).clamp(0.72, 1.65),
            lens: or(self.lens, default.lens).clamp(0.5, 2.0),
        }
    }

    /// How far (degrees) the trunk of a player turns under the head for a
    /// portrait with this camera: the shoulders point past it, unless it looks
    /// from the front or far from the side.
    pub fn trunk(self) -> i8 {
        let yaw = self.clamped().yaw.to_degrees();
        let near = 1.0 - ((yaw.abs() - 25.0) / 20.0).clamp(0.0, 1.0);
        ((-1.2 * yaw).clamp(-14.0, 14.0) * near).round() as i8
    }

    /// Where a player looks who looks into this camera, for portraits. From
    /// too far aside they look ahead.
    pub fn met(self) -> Gaze {
        /// Middle between the eyes of an average head.
        const EYES: DVec3 = DVec3::new(0.0, 0.303, 0.098);
        let Self {
            yaw,
            pitch,
            distance,
            lens,
        } = self.clamped();
        let place = TARGET + toward(yaw, pitch) * distance * lens - EYES;
        let side = place.x.atan2(place.z).to_degrees();
        let up = place.y.atan2(place.x.hypot(place.z)).to_degrees();
        if side.abs() > 32.0 || up.abs() > 20.0 {
            return Gaze::Ahead;
        }
        Gaze::Toward([side, up].map(|angle| angle.round() as i8))
    }
}

/// From the head to the camera.
fn toward(yaw: f64, pitch: f64) -> DVec3 {
    DVec3::new(
        yaw.sin() * pitch.cos(),
        -pitch.sin(),
        yaw.cos() * pitch.cos(),
    )
}

/// Camera, place and image size of a portrait.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    pub camera: Camera,
    pub lighting: Lighting,
    pub framing: Framing,
    pub width: u32,
    pub height: u32,
    /// Drawn faster, with rougher hair, while something still moves.
    pub draft: bool,
}

impl View {
    /// Square portrait from the default camera.
    pub fn square(size: u32) -> Self {
        Self {
            camera: Camera::default(),
            lighting: Lighting::default(),
            framing: Framing::default(),
            width: size,
            height: size,
            draft: false,
        }
    }
}

/// Camera matrices of a view.
pub(crate) struct Lens {
    pub eye: DVec3,
    pub view: DMat4,
    pub projection: DMat4,
    pub field_of_view: f64,
    /// Nearest and farthest distance (m) that is drawn.
    pub range: [f64; 2],
}

impl Lens {
    pub fn new(view: &View, player: Option<Extent>) -> Self {
        let Camera {
            yaw,
            pitch,
            distance,
            lens,
        } = view.camera.clamped();
        let direction = toward(yaw, pitch);
        let (target, unit) = view.framing.place(player);
        let range = view.framing.range();
        let eye = target + direction * distance * unit * lens;
        let field_of_view = if lens == 1.0 {
            FIELD_OF_VIEW
        } else {
            2.0 * ((FIELD_OF_VIEW / 2.0).tan() / lens).atan()
        };
        let aspect = f64::from(view.width) / f64::from(view.height);
        Self {
            eye,
            view: look_at_mat4(eye, target, DVec3::Y),
            projection: perspective(field_of_view, aspect, range[0], range[1]),
            field_of_view,
            range,
        }
    }

    /// Distance along the view axis (m).
    pub fn depth(&self, point: DVec3) -> f64 {
        -self.view.transform_point3(point).z
    }

    pub fn to_world(&self, direction: DVec3) -> DVec3 {
        self.view.inverse().transform_vector3(direction).normalize()
    }
}
