//! Fixed drawing setups.

use std::mem::{offset_of, size_of};

use wgpu::{
    BindingType, BlendComponent, BlendFactor, BlendState, CompareFunction, DepthBiasState,
    PrimitiveTopology, SamplerBindingType, TextureFormat, TextureSampleType, TextureViewDimension,
    VertexAttribute, VertexBufferLayout, VertexFormat, VertexStepMode,
};

use crate::PORTRAIT_FORMAT;
use crate::model::{MeshVertex, PackedStrand};
use crate::shaders::{LookPrograms, Program, Programs, add, depth_copy, shrink};

pub const SCENE_FORMAT: TextureFormat = TextureFormat::Rgba16Float;
pub const DEPTH_FORMAT: TextureFormat = TextureFormat::Depth32Float;
/// Depth as plain numbers, for the lens blur.
pub const DISTANCE_FORMAT: TextureFormat = TextureFormat::R32Float;
pub const OCCLUSION_FORMAT: TextureFormat = TextureFormat::R8Unorm;
pub const SAMPLES: u32 = 4;

const fn attribute(location: u32, format: VertexFormat, offset: usize) -> VertexAttribute {
    VertexAttribute {
        format,
        offset: offset as u64,
        shader_location: location,
    }
}

const MESH_VERTEX: VertexBufferLayout = VertexBufferLayout {
    array_stride: size_of::<MeshVertex>() as u64,
    step_mode: VertexStepMode::Vertex,
    attributes: &[
        attribute(0, VertexFormat::Float32x3, offset_of!(MeshVertex, position)),
        attribute(1, VertexFormat::Float32x3, offset_of!(MeshVertex, normal)),
        attribute(2, VertexFormat::Float32x2, offset_of!(MeshVertex, uv)),
        attribute(3, VertexFormat::Unorm8x4, offset_of!(MeshVertex, fields)),
        attribute(
            4,
            VertexFormat::Unorm8x4,
            offset_of!(MeshVertex, fields) + 4,
        ),
        attribute(
            5,
            VertexFormat::Unorm8x4,
            offset_of!(MeshVertex, fields) + 8,
        ),
        attribute(
            6,
            VertexFormat::Unorm8x4,
            offset_of!(MeshVertex, fields) + 12,
        ),
        attribute(
            7,
            VertexFormat::Unorm8x4,
            offset_of!(MeshVertex, fields) + 16,
        ),
        attribute(8, VertexFormat::Float32x4, offset_of!(MeshVertex, surface)),
        attribute(9, VertexFormat::Float32x3, offset_of!(MeshVertex, template)),
        attribute(10, VertexFormat::Float32, offset_of!(MeshVertex, root)),
        attribute(
            11,
            VertexFormat::Float32x2,
            offset_of!(MeshVertex, facial_density),
        ),
    ],
};

const HAIR_VERTEX: VertexBufferLayout = VertexBufferLayout {
    array_stride: size_of::<PackedStrand>() as u64,
    step_mode: VertexStepMode::Vertex,
    attributes: &[
        attribute(
            0,
            VertexFormat::Float32x3,
            offset_of!(PackedStrand, position),
        ),
        attribute(
            1,
            VertexFormat::Snorm16x4,
            offset_of!(PackedStrand, tangent),
        ),
        attribute(2, VertexFormat::Unorm16x2, offset_of!(PackedStrand, uv)),
        attribute(3, VertexFormat::Uint32, offset_of!(PackedStrand, root)),
        attribute(4, VertexFormat::Float16x2, offset_of!(PackedStrand, shape)),
    ],
};

/// The shadow shader reads both kinds of vertices.
const SHADOW_MESH: VertexBufferLayout = VertexBufferLayout {
    attributes: &[
        MESH_VERTEX.attributes[0],
        MESH_VERTEX.attributes[1],
        MESH_VERTEX.attributes[2],
        MESH_VERTEX.attributes[4],
        MESH_VERTEX.attributes[8],
    ],
    ..MESH_VERTEX
};

const SHADOW_HAIR: VertexBufferLayout = VertexBufferLayout {
    attributes: &[
        HAIR_VERTEX.attributes[0],
        HAIR_VERTEX.attributes[1],
        HAIR_VERTEX.attributes[2],
        // Not read for strands.
        HAIR_VERTEX.attributes[4],
        attribute(8, VertexFormat::Float16x2, offset_of!(PackedStrand, shape)),
    ],
    ..HAIR_VERTEX
};

const POINTS: VertexBufferLayout = VertexBufferLayout {
    attributes: MESH_VERTEX.attributes.split_at(2).0,
    ..MESH_VERTEX
};

const NEIGHBORS: VertexBufferLayout = VertexBufferLayout {
    array_stride: 32,
    step_mode: VertexStepMode::Vertex,
    attributes: &[
        attribute(0, VertexFormat::Sint32x4, 0),
        attribute(1, VertexFormat::Sint32x4, 16),
    ],
};

/// Place on an atlas and number of the vertex, and the tangent.
const ATLAS: VertexBufferLayout = VertexBufferLayout {
    array_stride: 32,
    step_mode: VertexStepMode::Vertex,
    attributes: &[
        attribute(12, VertexFormat::Float32x4, 0),
        attribute(13, VertexFormat::Float32x4, 16),
    ],
};

/// Depth-only pipelines for one kind of shadow map.
pub struct ShadowPipelines {
    pub mesh: wgpu::RenderPipeline,
    pub hair: wgpu::RenderPipeline,
}

pub struct Layouts {
    pub scene: wgpu::BindGroupLayout,
    pub shadow: wgpu::BindGroupLayout,
    pub occlusion: wgpu::BindGroupLayout,
    pub smooth: wgpu::BindGroupLayout,
    pub depth_copy: wgpu::BindGroupLayout,
    pub add: wgpu::BindGroupLayout,
    pub shrink: wgpu::BindGroupLayout,
    pub post: wgpu::BindGroupLayout,
}

/// What draws one kind of face.
pub struct LookPipelines {
    pub background: wgpu::RenderPipeline,
    pub mesh: wgpu::RenderPipeline,
    pub figure: wgpu::RenderPipeline,
    pub lashes: wgpu::RenderPipeline,
    pub glass: wgpu::RenderPipeline,
    pub hair: wgpu::RenderPipeline,
    pub composite: wgpu::RenderPipeline,
}

pub struct Pipelines {
    pub layouts: Layouts,
    /// For the codes of the original program.
    pub classic: LookPipelines,
    pub real: LookPipelines,
    pub styled: LookPipelines,
    pub light_shadows: ShadowPipelines,
    pub occlusion_shadows: ShadowPipelines,
    pub occlusion: wgpu::RenderPipeline,
    pub smooth: wgpu::RenderPipeline,
    /// For classic faces, and for the others.
    pub depth_copy: [wgpu::RenderPipeline; 2],
    pub add: wgpu::RenderPipeline,
    pub shrink: wgpu::RenderPipeline,
    pub bake: wgpu::RenderPipeline,
    pub scatter: wgpu::RenderPipeline,
    pub scatter_finish: wgpu::RenderPipeline,
    pub blur: wgpu::RenderPipeline,
    pub glow: wgpu::RenderPipeline,
    pub glow_finish: wgpu::RenderPipeline,
}

/// What differs between pipelines; the rest is common to all.
struct Setup<'a> {
    name: &'a str,
    layout: &'a wgpu::BindGroupLayout,
    vertex: (&'a wgpu::ShaderModule, &'a str),
    fragment: (&'a wgpu::ShaderModule, &'a str),
    buffer: Option<VertexBufferLayout<'a>>,
    more: Option<VertexBufferLayout<'a>>,
    topology: PrimitiveTopology,
    color: Option<TextureFormat>,
    /// A second image of the same format.
    pair: bool,
    blend: Option<BlendState>,
    /// The second image has light and how bright the skin under it is: glass
    /// in front of them dims both, and adds nothing.
    dims: bool,
    /// Depth comparison and whether depth is written.
    depth: Option<(CompareFunction, bool)>,
    bias: DepthBiasState,
    samples: u32,
    alpha_to_coverage: bool,
}

impl<'a> Setup<'a> {
    fn new(name: &'a str, program: &'a Program, layout: &'a wgpu::BindGroupLayout) -> Self {
        Self {
            name,
            layout,
            vertex: (&program.vertex, "main"),
            fragment: (&program.fragment, "main"),
            buffer: None,
            more: None,
            topology: PrimitiveTopology::TriangleList,
            color: None,
            pair: false,
            blend: None,
            dims: false,
            depth: None,
            bias: DepthBiasState::default(),
            samples: 1,
            alpha_to_coverage: false,
        }
    }

    fn build(self, device: &wgpu::Device) -> wgpu::RenderPipeline {
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some(self.name),
            bind_group_layouts: &[Some(self.layout)],
            immediate_size: 0,
        });
        let target = self.color.map(|format| wgpu::ColorTargetState {
            format,
            blend: self.blend,
            write_mask: wgpu::ColorWrites::ALL,
        });
        let second = target.clone().filter(|_| self.pair).map(|mut second| {
            if let (Some(blend), true) = (&mut second.blend, self.dims) {
                blend.alpha.src_factor = BlendFactor::Zero;
            }
            second
        });
        let targets: Vec<_> = target.into_iter().chain(second).map(Some).collect();
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(self.name),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: self.vertex.0,
                entry_point: Some(self.vertex.1),
                compilation_options: Default::default(),
                buffers: &(self.buffer.into_iter().chain(self.more))
                    .map(Some)
                    .collect::<Vec<_>>(),
            },
            primitive: wgpu::PrimitiveState {
                topology: self.topology,
                ..Default::default()
            },
            depth_stencil: self.depth.map(|(compare, write)| wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(write),
                depth_compare: Some(compare),
                stencil: Default::default(),
                bias: self.bias,
            }),
            multisample: wgpu::MultisampleState {
                count: self.samples,
                mask: !0,
                alpha_to_coverage_enabled: self.alpha_to_coverage,
            },
            fragment: Some(wgpu::FragmentState {
                module: self.fragment.0,
                entry_point: Some(self.fragment.1),
                compilation_options: Default::default(),
                targets: &targets,
            }),
            multiview_mask: None,
            cache: None,
        })
    }
}

/// Bind group layout: binding 0 is the uniform block, if the shaders have one.
fn bindings(
    device: &wgpu::Device,
    name: &str,
    uniforms: bool,
    others: &[BindingType],
) -> wgpu::BindGroupLayout {
    let uniforms = uniforms.then_some(BindingType::Buffer {
        ty: wgpu::BufferBindingType::Uniform,
        has_dynamic_offset: true,
        min_binding_size: None,
    });
    let entries: Vec<_> = uniforms
        .into_iter()
        .chain(others.iter().copied())
        .enumerate()
        .map(|(binding, ty)| wgpu::BindGroupLayoutEntry {
            binding: binding as u32,
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
            ty,
            count: None,
        })
        .collect();
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some(name),
        entries: &entries,
    })
}

impl Pipelines {
    pub fn new<'a>(device: &wgpu::Device, programs: &'a Programs) -> Self {
        let texture = |sample_type, view_dimension, multisampled| BindingType::Texture {
            sample_type,
            view_dimension,
            multisampled,
        };
        let flat = TextureViewDimension::D2;
        let smooth = texture(TextureSampleType::Float { filterable: true }, flat, false);
        let layered = texture(
            TextureSampleType::Float { filterable: true },
            TextureViewDimension::D2Array,
            false,
        );
        let plain = texture(TextureSampleType::Float { filterable: false }, flat, false);
        let shadow = texture(TextureSampleType::Depth, flat, false);
        let nearest = BindingType::Sampler(SamplerBindingType::NonFiltering);
        let linear = BindingType::Sampler(SamplerBindingType::Filtering);
        let compare = BindingType::Sampler(SamplerBindingType::Comparison);
        let depths = texture(
            TextureSampleType::Depth,
            TextureViewDimension::D2Array,
            false,
        );
        let samples = texture(TextureSampleType::Depth, flat, true);
        let layouts = Layouts {
            scene: bindings(
                device,
                "face scene",
                true,
                &[
                    nearest, linear, compare, plain, shadow, plain, shadow, smooth, smooth, smooth,
                    smooth, linear, smooth, smooth, layered, linear, layered, layered, layered,
                    layered, smooth, layered,
                ],
            ),
            shadow: bindings(device, "face shadows", true, &[]),
            occlusion: bindings(device, "face occlusion", true, &[compare, depths]),
            smooth: bindings(device, "face occlusion smoothing", true, &[nearest, plain]),
            depth_copy: bindings(device, "face depth copy", false, &[samples]),
            add: bindings(device, "face takes", false, &[plain, plain]),
            shrink: bindings(device, "face shrink", false, &[plain]),
            post: bindings(
                device,
                "face finish",
                true,
                &[nearest, linear, smooth, plain, smooth],
            ),
        };

        let scene = |name, program, depth| Setup {
            color: Some(SCENE_FORMAT),
            pair: true,
            depth: Some(depth),
            samples: SAMPLES,
            ..Setup::new(name, program, &layouts.scene)
        };
        let solid = (CompareFunction::LessEqual, true);
        let over = BlendComponent {
            src_factor: BlendFactor::One,
            dst_factor: BlendFactor::OneMinusSrcAlpha,
            operation: wgpu::BlendOperation::Add,
        };
        let shadows = |constant, slope_scale| {
            let pipeline = |buffer| {
                Setup {
                    buffer: Some(buffer),
                    depth: Some((CompareFunction::Less, true)),
                    bias: DepthBiasState {
                        constant,
                        slope_scale,
                        clamp: 0.0,
                    },
                    ..Setup::new("face shadows", &programs.depth, &layouts.shadow)
                }
                .build(device)
            };
            ShadowPipelines {
                mesh: pipeline(SHADOW_MESH),
                hair: pipeline(SHADOW_HAIR),
            }
        };
        let points = |name, program, layout, buffer| {
            Setup {
                buffer: Some(buffer),
                topology: PrimitiveTopology::PointList,
                color: Some(OCCLUSION_FORMAT),
                ..Setup::new(name, program, layout)
            }
            .build(device)
        };
        let screen = |name, program, format| {
            Setup {
                color: Some(format),
                ..Setup::new(name, program, &layouts.post)
            }
            .build(device)
        };
        let look = |programs: &'a LookPrograms| {
            let mesh = |name, program, depth| Setup {
                buffer: Some(MESH_VERTEX),
                ..scene(name, program, depth)
            };
            LookPipelines {
                background: scene(
                    "face background",
                    &programs.background,
                    (CompareFunction::Always, false),
                )
                .build(device),
                mesh: mesh("face mesh", &programs.mesh, solid).build(device),
                figure: mesh("face figure", &programs.figure, solid).build(device),
                lashes: Setup {
                    alpha_to_coverage: true,
                    ..mesh("face lashes", &programs.mesh, solid)
                }
                .build(device),
                glass: Setup {
                    blend: Some(BlendState {
                        color: over,
                        alpha: over,
                    }),
                    dims: true,
                    ..mesh(
                        "face glass",
                        &programs.mesh,
                        (CompareFunction::LessEqual, false),
                    )
                }
                .build(device),
                hair: Setup {
                    buffer: Some(HAIR_VERTEX),
                    alpha_to_coverage: true,
                    ..scene("face hair", &programs.hair, solid)
                }
                .build(device),
                composite: screen("face composite", &programs.composite, PORTRAIT_FORMAT),
            }
        };
        let copy = depth_copy(device);
        let takes = add(device);
        let half = shrink(device);
        let sum = |src_factor| {
            let component = BlendComponent {
                src_factor,
                dst_factor: BlendFactor::One,
                operation: wgpu::BlendOperation::Add,
            };
            Some(BlendState {
                color: component,
                alpha: component,
            })
        };
        Self {
            classic: look(&programs.classic),
            real: look(&programs.real),
            styled: look(&programs.styled),
            light_shadows: shadows(2, 1.1),
            occlusion_shadows: shadows(3, 1.5),
            occlusion: points(
                "face occlusion",
                &programs.occlusion,
                &layouts.occlusion,
                POINTS,
            ),
            smooth: points(
                "face occlusion smoothing",
                &programs.smooth,
                &layouts.smooth,
                NEIGHBORS,
            ),
            depth_copy: ["fragment", "nearest"].map(|taken| {
                Setup {
                    vertex: (&copy, "vertex"),
                    fragment: (&copy, taken),
                    color: Some(DISTANCE_FORMAT),
                    ..Setup::new("face depth copy", &programs.blur, &layouts.depth_copy)
                }
                .build(device)
            }),
            add: Setup {
                vertex: (&takes, "vertex"),
                fragment: (&takes, "fragment"),
                color: Some(SCENE_FORMAT),
                pair: true,
                blend: sum(BlendFactor::Constant),
                ..Setup::new("face takes", &programs.blur, &layouts.add)
            }
            .build(device),
            shrink: Setup {
                vertex: (&half, "vertex"),
                fragment: (&half, "fragment"),
                color: Some(crate::PORTRAIT_FORMAT),
                ..Setup::new("face shrink", &programs.blur, &layouts.shrink)
            }
            .build(device),
            bake: Setup {
                buffer: Some(MESH_VERTEX),
                more: Some(ATLAS),
                color: Some(SCENE_FORMAT),
                pair: true,
                ..Setup::new("face atlas", &programs.bake, &layouts.scene)
            }
            .build(device),
            scatter: screen("face scattering", &programs.scatter, SCENE_FORMAT),
            scatter_finish: Setup {
                color: Some(SCENE_FORMAT),
                blend: sum(BlendFactor::One),
                ..Setup::new("face scattering", &programs.scatter, &layouts.post)
            }
            .build(device),
            blur: screen("face blur", &programs.blur, SCENE_FORMAT),
            glow: screen("face glow", &programs.glow, SCENE_FORMAT),
            glow_finish: Setup {
                color: Some(SCENE_FORMAT),
                blend: sum(BlendFactor::One),
                ..Setup::new("face glow", &programs.glow, &layouts.post)
            }
            .build(device),
            layouts,
        }
    }
}
