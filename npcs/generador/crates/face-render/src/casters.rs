//! Things that cast shadows.

use std::ops::Range;
use std::sync::Arc;

use face_core::HeadParts;
use glam::DVec3;

use crate::lighting::{Volume, light_matrix};
use crate::model::{FaceData, Solid, Strands};
use crate::pipelines::ShadowPipelines;
use crate::uniforms::{Arena, Layout, Uniforms};

/// One draw call with its place in the uniform buffer.
pub struct Draw<'a> {
    pub pipeline: &'a wgpu::RenderPipeline,
    pub vertices: &'a wgpu::Buffer,
    pub indices: &'a wgpu::Buffer,
    pub range: Range<u32>,
    pub uniforms: u32,
}

impl Draw<'_> {
    pub fn record(&self, pass: &mut wgpu::RenderPass, bindings: &wgpu::BindGroup) {
        pass.set_pipeline(self.pipeline);
        pass.set_bind_group(0, bindings, &[self.uniforms]);
        pass.set_vertex_buffer(0, self.vertices.slice(..));
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
        pass.draw_indexed(self.range.clone(), 0, 0..1);
    }
}

/// Strands seen by a light.
pub struct StrandCaster<'a> {
    pub strands: &'a Strands,
    pub index_count: u32,
    pub width_scale: f64,
    /// Share of the light they stop; the rest shines through.
    pub coverage: f64,
}

/// Which parts of the face a light sees.
pub struct Casters<'a> {
    pub strands: Vec<StrandCaster<'a>>,
    pub lashes: bool,
    pub eyes: bool,
    pub envelope: bool,
    /// Leave out the lining of the eye sockets behind the eyeballs.
    pub skip_socket: bool,
}

/// Fixed parts needed to draw casters.
pub struct Stage<'a> {
    pub layout: &'a Arc<Layout>,
    pub indices: &'a wgpu::Buffer,
    pub parts: &'a HeadParts,
    /// Space that the shadow maps cover.
    pub volume: Volume,
}

impl<'a> Stage<'a> {
    /// Draw calls for one shadow map of `size` pixels.
    pub fn casters(
        &self,
        arena: &mut Arena,
        pipelines: &'a ShadowPipelines,
        face: &'a FaceData,
        towards_light: DVec3,
        size: u32,
        casters: &Casters<'a>,
    ) -> Vec<Draw<'a>> {
        // Strands cover at least about one pixel of the map.
        let min_half_width = 0.6 * 2.0 * self.volume.radius / f64::from(size);
        let mut plain = Uniforms::new(self.layout);
        plain
            .set(
                "uLightMatrix",
                &light_matrix(towards_light, &self.volume).to_cols_array(),
            )
            .set("uLightDirection", &towards_light.to_array())
            .set("uClip", &[0.0; 3])
            .set("uMinHalfWidth", &[min_half_width])
            .set("uStrandWidthScale", &[1.0])
            .set("uCoverageScale", &[1.0])
            .set("uCollarTurn", &face.collar_turn)
            .set_int("uSkipSocket", &[casters.skip_socket.into()])
            .set_int("uStrand", &[0]);
        let mut draws = Vec::new();

        let mut strand = plain.clone();
        strand.set_int("uStrand", &[1]);
        if casters.lashes {
            draws.push(solid(&pipelines.mesh, &face.lashes, arena.push(&strand)));
        }
        for caster in &casters.strands {
            strand
                .set("uStrandWidthScale", &[caster.width_scale])
                .set("uCoverageScale", &[caster.coverage]);
            draws.push(Draw {
                pipeline: &pipelines.hair,
                vertices: &caster.strands.vertices,
                indices: &caster.strands.indices,
                range: 0..caster.index_count,
                uniforms: arena.push(&strand),
            });
        }

        // The jersey hides the skin below the collar.
        let mut skin = plain.clone();
        skin.set("uClip", &[face.collar[0], face.collar[1], 1.0]);
        let mut head = |vertices, range: &Range<u32>, uniforms| {
            draws.push(Draw {
                pipeline: &pipelines.mesh,
                vertices,
                indices: self.indices,
                range: range.clone(),
                uniforms,
            });
        };
        head(&face.head, &self.parts.skin, arena.push(&skin));
        let uniforms = arena.push(&plain);
        if casters.eyes {
            head(&face.head, &self.parts.eyes, uniforms);
        }
        if let Some(envelope) = face.envelope.as_ref().filter(|_| casters.envelope) {
            head(envelope, &self.parts.envelope, uniforms);
        }
        // Thin frames would draw hard lines over the cheeks; the soft
        // occlusion under them is enough.
        let frames = face.frames.as_ref().filter(|_| !face.varied);
        let mut dressed = plain.clone();
        if face.varied && face.standing.is_some() {
            dressed.set("uClip", &[face.collar[0], face.collar[1], 2.0]);
        }
        draws.push(solid(&pipelines.mesh, &face.bust, arena.push(&dressed)));
        for mesh in [face.bun.as_ref(), frames, face.hat.as_ref()]
            .into_iter()
            .flatten()
        {
            draws.push(solid(&pipelines.mesh, mesh, uniforms));
        }
        draws
    }
}

pub fn solid<'a>(pipeline: &'a wgpu::RenderPipeline, mesh: &'a Solid, uniforms: u32) -> Draw<'a> {
    Draw {
        pipeline,
        vertices: &mesh.vertices,
        indices: &mesh.indices,
        range: 0..mesh.index_count,
        uniforms,
    }
}
