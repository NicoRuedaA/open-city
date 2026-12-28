//! Shader programs, assembled from the GLSL sources.

use std::sync::Arc;

use wgpu::naga::ShaderStage;

use crate::uniforms::Layout;

macro_rules! source {
    ($name:literal) => {
        include_str!(concat!("../shaders/", $name))
    };
}

const CLIP: &str = source!("clip.glsl");
const HASH: &str = source!("hash.glsl");
const LENS: &str = source!("lens.glsl");

/// A vertex and a fragment shader that share one uniform block.
pub struct Program {
    pub vertex: wgpu::ShaderModule,
    pub fragment: wgpu::ShaderModule,
    pub layout: Arc<Layout>,
}

impl Program {
    fn new(
        device: &wgpu::Device,
        name: &str,
        [bindings, uniforms]: [&str; 2],
        vertex: &str,
        fragment: &[&str],
    ) -> Self {
        let module = |stage, parts: &[&str]| {
            let source = ["#version 450\n", bindings, uniforms, &parts.concat()].concat();
            device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some(name),
                source: wgpu::ShaderSource::Glsl {
                    shader: source.into(),
                    stage,
                    defines: &[],
                },
            })
        };
        Self {
            vertex: module(ShaderStage::Vertex, &[CLIP, vertex]),
            fragment: module(ShaderStage::Fragment, fragment),
            layout: Arc::new(Layout::parse(uniforms)),
        }
    }
}

/// The programs that give a face its look.
pub struct LookPrograms {
    pub mesh: Program,
    /// The same for players with a body. Apart, so that portraits keep a
    /// shader that never changes with it, nor do their pixels.
    pub figure: Program,
    pub hair: Program,
    pub background: Program,
    pub composite: Program,
}

pub struct Programs {
    /// For the codes of the original program. Their sources are frozen: any
    /// change of the text can move their pixels.
    pub classic: LookPrograms,
    /// Faces with traits. Their shaders are as before the options of `Extra`,
    /// for the same reason: what those need is under `STYLED`.
    pub real: LookPrograms,
    pub styled: LookPrograms,
    pub depth: Program,
    /// Writes colors down on an atlas instead of taking a picture.
    pub bake: Program,
    pub occlusion: Program,
    pub smooth: Program,
    pub blur: Program,
    pub scatter: Program,
    pub glow: Program,
}

impl Programs {
    pub fn new(device: &wgpu::Device) -> Self {
        let post = source!("post.bindings.glsl");
        let screen = source!("fullscreen.vert");
        let program = |name, inputs, vertex, fragment: &[&str]| {
            Program::new(device, name, inputs, vertex, fragment)
        };
        macro_rules! look {
            ($folder:literal, $define:literal) => {{
                macro_rules! own {
                    ($name:literal) => {
                        include_str!(concat!("../shaders/", $folder, $name))
                    };
                }
                let studio = own!("studio.glsl");
                let scene = own!("scene.bindings.glsl");
                let mesh = [scene, source!("mesh.uniforms.glsl")];
                LookPrograms {
                    mesh: program(
                        "face mesh",
                        mesh,
                        own!("mesh.vert"),
                        &[$define, studio, own!("mesh.frag")],
                    ),
                    figure: program(
                        "face figure",
                        mesh,
                        own!("mesh.vert"),
                        &["#define WHOLE_BODY\n", $define, studio, own!("mesh.frag")],
                    ),
                    hair: program(
                        "face hair",
                        [scene, source!("hair.uniforms.glsl")],
                        own!("hair.vert"),
                        &[$define, studio, own!("hair.frag")],
                    ),
                    background: program(
                        "face background",
                        [scene, source!("background.uniforms.glsl")],
                        screen,
                        &[own!("background.frag")],
                    ),
                    composite: program(
                        "face composite",
                        [post, source!("composite.uniforms.glsl")],
                        screen,
                        &[HASH, LENS, own!("composite.frag")],
                    ),
                }
            }};
        }
        Self {
            classic: look!("classic/", ""),
            real: look!("", ""),
            styled: look!("", "#define STYLED\n"),
            bake: program(
                "face atlas",
                [
                    source!("scene.bindings.glsl"),
                    source!("mesh.uniforms.glsl"),
                ],
                concat!("#define BAKE\n", include_str!("../shaders/mesh.vert")),
                &[
                    "#define BAKE\n#define WHOLE_BODY\n#define STYLED\n",
                    source!("studio.glsl"),
                    source!("mesh.frag"),
                ],
            ),
            depth: program(
                "face shadows",
                ["", source!("depth.uniforms.glsl")],
                source!("depth.vert"),
                &[HASH, source!("depth.frag")],
            ),
            occlusion: program(
                "face occlusion",
                [
                    source!("occlusion.bindings.glsl"),
                    source!("occlusion.uniforms.glsl"),
                ],
                source!("occlusion.vert"),
                &[source!("occlusion.frag")],
            ),
            smooth: program(
                "face occlusion smoothing",
                [
                    source!("smooth.bindings.glsl"),
                    source!("smooth.uniforms.glsl"),
                ],
                source!("smooth.vert"),
                &[source!("smooth.frag")],
            ),
            blur: program(
                "face blur",
                [post, source!("blur.uniforms.glsl")],
                screen,
                &[LENS, source!("blur.frag")],
            ),
            scatter: program(
                "face scattering",
                [post, source!("scatter.uniforms.glsl")],
                screen,
                &[source!("scatter.frag")],
            ),
            glow: program(
                "face glow",
                [post, source!("glow.uniforms.glsl")],
                screen,
                &[source!("glow.frag")],
            ),
        }
    }
}

/// Adds a take of the picture, and of the light on its skin, to the others.
pub fn add(device: &wgpu::Device) -> wgpu::ShaderModule {
    device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("face takes"),
        source: wgpu::ShaderSource::Wgsl(source!("add.wgsl").into()),
    })
}

/// Halves both sides of a finished picture.
pub fn shrink(device: &wgpu::Device) -> wgpu::ShaderModule {
    device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("face shrink"),
        source: wgpu::ShaderSource::Wgsl(source!("shrink.wgsl").into()),
    })
}

/// Copies one sample of the multisampled depth: averaged depths would belong
/// to no surface.
pub fn depth_copy(device: &wgpu::Device) -> wgpu::ShaderModule {
    device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("face depth copy"),
        source: wgpu::ShaderSource::Wgsl(source!("depth_copy.wgsl").into()),
    })
}
