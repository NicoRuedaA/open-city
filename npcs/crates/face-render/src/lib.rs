//! Studio portraits of [`face_core`] faces, drawn with wgpu.
//!
//! The renderer works on any wgpu device: one opened by [`headless`], or the
//! one a game engine already uses.
//!
//! ```no_run
//! use face_core::{Detail, FaceGenerator, Profile};
//! use face_render::{Renderer, View, headless};
//!
//! let (device, queue) = headless().unwrap();
//! let generator = FaceGenerator::new();
//! let mut renderer = Renderer::new(&device, &queue, generator.topology());
//! # let code = "";
//! let profile: Profile = code.parse().unwrap();
//! let model = renderer.load(&generator.generate(&profile, Detail::Full));
//! let texture = renderer.draw(&model, View::square(512));
//! let rgba = renderer.read(&texture).wait(&device).unwrap();
//! ```

mod bake;
mod camera;
mod casters;
mod lighting;
mod model;
mod occlusion;
mod pipelines;
mod places;
mod portrait;
mod readback;
mod retrace;
mod scan;
mod shaders;
mod uniforms;

pub use bake::{Atlas, AtlasPart, Component};
pub use camera::{Camera, Framing, View};
pub use lighting::Lighting;
pub use portrait::{FaceModel, Renderer};
pub use readback::{Readback, ReadbackError};
pub use wgpu;

/// The image format of finished portraits: display-ready sRGB values.
pub const PORTRAIT_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

/// Why no graphics device could be opened.
#[derive(Debug)]
pub enum HeadlessError {
    Adapter(wgpu::RequestAdapterError),
    Device(wgpu::RequestDeviceError),
}

impl std::fmt::Display for HeadlessError {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            Self::Adapter(error) => write!(f, "no graphics card found: {error}"),
            Self::Device(error) => write!(f, "the graphics card cannot be used: {error}"),
        }
    }
}

impl std::error::Error for HeadlessError {}

/// Open a graphics device without a window.
///
/// The `WGPU_*` environment variables apply. Drivers that are not certified,
/// like those still in development, are only used with
/// `WGPU_ALLOW_UNDERLYING_NONCOMPLIANT_ADAPTER=1`.
pub fn headless() -> Result<(wgpu::Device, wgpu::Queue), HeadlessError> {
    pollster::block_on(async {
        let instance =
            wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
        let options = wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            ..Default::default()
        };
        let adapter = instance
            .request_adapter(&options)
            .await
            .map_err(HeadlessError::Adapter)?;
        adapter
            .request_device(&wgpu::DeviceDescriptor {
                required_limits: wgpu::Limits {
                    // One more than what every card has.
                    max_sampled_textures_per_shader_stage: 17,
                    ..Default::default()
                },
                ..Default::default()
            })
            .await
            .map_err(HeadlessError::Device)
    })
}
