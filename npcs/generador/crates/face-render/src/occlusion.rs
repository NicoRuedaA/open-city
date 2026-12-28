//! Ambient occlusion: how much of the surroundings each vertex sees.
//!
//! The face is drawn from many fixed directions into depth maps; every vertex
//! then checks from how many of them it is visible. The camera plays no part,
//! so this runs once per face.

use crate::casters::{Casters, Stage, StrandCaster};
use crate::lighting::{Volume, directions};
use crate::model::{FaceData, OCCLUDER_WIDTH};
use crate::pipelines::{DEPTH_FORMAT, OCCLUSION_FORMAT};
use crate::portrait::Renderer;
use crate::uniforms::{Arena, Uniforms};

const DIRECTIONS: usize = 32;
/// Side of each depth map, around a head and around a whole player.
const SIZES: [u32; 2] = [192, 384];
/// Vertices per row of the result.
const WIDTH: u32 = 256;

impl Renderer {
    /// Depth maps of all directions, reused by every face.
    pub(crate) fn occlusion_depths(device: &wgpu::Device) -> [wgpu::Texture; 2] {
        SIZES.map(|side| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some("face occlusion depths"),
                size: wgpu::Extent3d {
                    width: side,
                    height: side,
                    depth_or_array_layers: DIRECTIONS as u32,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: DEPTH_FORMAT,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
        })
    }

    /// Visibility of every vertex, `WIDTH` per row.
    pub(crate) fn bake_occlusion(&self, face: &FaceData) -> wgpu::TextureView {
        let device = &self.device;
        let height = face.blocks.total.div_ceil(WIDTH);
        let target = || {
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some("face occlusion"),
                size: wgpu::Extent3d {
                    width: WIDTH,
                    height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: OCCLUSION_FORMAT,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING
                    | wgpu::TextureUsages::COPY_SRC
                    | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            })
        };
        let (raw, smooth) = (target(), target());
        let [raw_view, smooth_view] = [&raw, &smooth].map(|t| t.create_view(&Default::default()));

        // Everything that is drawn goes into one uniform buffer first.
        let mut arena = Arena::default();
        let texture_size = [WIDTH as i32, height as i32];
        let axes: Vec<f64> = directions(DIRECTIONS).flat_map(|d| d.to_array()).collect();
        let blocks = &face.blocks;
        let head_count = self.topology.vertex_count as u32;

        type Block<'a> = (&'a wgpu::Buffer, Option<&'a wgpu::Buffer>, u32, u32);
        let mut upper: Vec<Block> = vec![(&face.head, Some(&self.head_neighbors), head_count, 0)];
        if let Some(envelope) = &face.envelope {
            upper.push((
                envelope,
                Some(&self.head_neighbors),
                head_count,
                blocks.envelope,
            ));
        }
        let bust = &face.bust;
        let bust: Block = (
            &bust.vertices,
            face.bust_neighbors.as_ref(),
            bust.vertex_count,
            blocks.bust,
        );
        if face.standing.is_none() {
            upper.push(bust);
        }
        for (mesh, base) in [
            (&face.bun, blocks.bun),
            (&face.frames, blocks.frames),
            (&face.hat, blocks.hat),
        ] {
            if let Some(solid) = mesh {
                upper.push((&solid.vertices, None, solid.vertex_count, base));
            }
        }
        // A body takes maps of its own: over all of it they would be too
        // coarse for the face.
        let mut rounds = vec![(Volume::HEAD, upper)];
        if let Some(player) = &face.standing {
            rounds.push((player.volume, vec![bust]));
        }

        let pipelines = &self.pipelines.occlusion_shadows;
        let mut smoothed: Vec<(&wgpu::Buffer, u32, u32)> = Vec::new();
        let mut average = Uniforms::new(&self.programs.smooth.layout);
        average.set_int("uTarget", &texture_size);
        let mut gathered = Vec::new();
        for ((volume, blocks), side) in rounds.into_iter().zip(SIZES) {
            let texel = 1.0 / f64::from(side);
            let stage = Stage {
                layout: &self.programs.depth.layout,
                indices: &self.head_indices,
                parts: &self.topology.parts,
                volume,
            };
            let strands = [&face.hair, &face.beard]
                .into_iter()
                .flatten()
                .map(|strands| StrandCaster {
                    strands,
                    index_count: strands.occluders,
                    width_scale: OCCLUDER_WIDTH,
                    coverage: 1.0,
                });
            let casters = Casters {
                strands: strands.collect(),
                lashes: false,
                eyes: true,
                envelope: true,
                skip_socket: false,
            };
            let maps: Vec<_> = directions(DIRECTIONS)
                .map(|direction| {
                    stage.casters(&mut arena, pipelines, face, direction, side, &casters)
                })
                .collect();
            let Volume { center, radius } = volume;
            let mut gather = Uniforms::new(&self.programs.occlusion.layout);
            gather
                .set("uAoDirections", &axes)
                .set("uVolume", &center.extend(radius).to_array())
                .set("uBias", &[2.0 * radius * texel * 1.25, 1.5 * texel, texel])
                .set_int("uTarget", &texture_size);
            let mut points: Vec<(&wgpu::Buffer, u32, u32)> = Vec::new();
            for (vertices, neighbors, count, base) in blocks {
                let uniforms = arena.push(gather.set_int("uBase", &[base as i32]));
                points.push((vertices, count, uniforms));
                if let Some(neighbors) = neighbors {
                    let uniforms = arena.push(average.set_int("uBase", &[base as i32]));
                    smoothed.push((neighbors, count, uniforms));
                }
            }
            gathered.push((maps, points));
        }

        let buffer = arena.upload(device);
        let layouts = &self.pipelines.layouts;
        let shadow_bindings = self.bind(&layouts.shadow, &self.programs.depth, &buffer, &[]);
        let gather_bindings = self.occlusion_depths.each_ref().map(|depths| {
            self.bind(
                &layouts.occlusion,
                &self.programs.occlusion,
                &buffer,
                &[
                    wgpu::BindingResource::Sampler(&self.samplers.compare),
                    wgpu::BindingResource::TextureView(&depths.create_view(&Default::default())),
                ],
            )
        });
        let smooth_bindings = self.bind(
            &layouts.smooth,
            &self.programs.smooth,
            &buffer,
            &[
                wgpu::BindingResource::Sampler(&self.samplers.nearest),
                wgpu::BindingResource::TextureView(&raw_view),
            ],
        );
        let mut encoder = device.create_command_encoder(&Default::default());
        let fill = |encoder: &mut wgpu::CommandEncoder,
                    view: &wgpu::TextureView,
                    load,
                    blocks: &[(&wgpu::Buffer, u32, u32)],
                    pipeline: &wgpu::RenderPipeline,
                    bindings: &wgpu::BindGroup| {
            let mut pass = color_pass(encoder, view, load);
            pass.set_pipeline(pipeline);
            for (vertices, count, uniforms) in blocks {
                pass.set_bind_group(0, bindings, &[*uniforms]);
                pass.set_vertex_buffer(0, vertices.slice(..));
                pass.draw(0..*count, 0..1);
            }
        };
        for (round, (maps, points)) in gathered.iter().enumerate() {
            for (layer, draws) in maps.iter().enumerate() {
                let view = self.occlusion_depths[round].create_view(&wgpu::TextureViewDescriptor {
                    dimension: Some(wgpu::TextureViewDimension::D2),
                    base_array_layer: layer as u32,
                    array_layer_count: Some(1),
                    ..Default::default()
                });
                let mut pass = shadow_pass(&mut encoder, &view);
                for draw in draws {
                    draw.record(&mut pass, &shadow_bindings);
                }
            }
            let load = match round {
                0 => wgpu::LoadOp::Clear(wgpu::Color::WHITE),
                _ => wgpu::LoadOp::Load,
            };
            let pipeline = &self.pipelines.occlusion;
            fill(
                &mut encoder,
                &raw_view,
                load,
                points,
                pipeline,
                &gather_bindings[round],
            );
        }
        // Meshes without neighbors keep their raw values.
        encoder.copy_texture_to_texture(raw.as_image_copy(), smooth.as_image_copy(), raw.size());
        let pipeline = &self.pipelines.smooth;
        let load = wgpu::LoadOp::Load;
        fill(
            &mut encoder,
            &smooth_view,
            load,
            &smoothed,
            pipeline,
            &smooth_bindings,
        );
        self.queue.submit([encoder.finish()]);
        smooth_view
    }
}

/// Pass that draws only into an empty depth map.
pub fn shadow_pass<'a>(
    encoder: &'a mut wgpu::CommandEncoder,
    view: &wgpu::TextureView,
) -> wgpu::RenderPass<'a> {
    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("face shadows"),
        depth_stencil_attachment: Some(depth_attachment(view, wgpu::StoreOp::Store)),
        ..Default::default()
    })
}

pub fn depth_attachment(
    view: &wgpu::TextureView,
    store: wgpu::StoreOp,
) -> wgpu::RenderPassDepthStencilAttachment<'_> {
    wgpu::RenderPassDepthStencilAttachment {
        view,
        depth_ops: Some(wgpu::Operations {
            load: wgpu::LoadOp::Clear(1.0),
            store,
        }),
        stencil_ops: None,
    }
}

/// Pass that draws only colors.
pub fn color_pass<'a>(
    encoder: &'a mut wgpu::CommandEncoder,
    view: &wgpu::TextureView,
    load: wgpu::LoadOp<wgpu::Color>,
) -> wgpu::RenderPass<'a> {
    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("face image"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations {
                load,
                store: wgpu::StoreOp::Store,
            },
        })],
        ..Default::default()
    })
}
