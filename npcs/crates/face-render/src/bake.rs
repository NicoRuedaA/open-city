//! Writing the look of a figure down on an atlas, for programs that draw it
//! with their own lights.

use face_core::{Face, HeadTopology, Mesh};
use glam::DMat4;
use wgpu::util::DeviceExt;
use wgpu::{BindingResource, Color, LoadOp, StoreOp, TextureUsages};

use crate::lighting::{Lighting, Volume, light_matrix, place_harmonics};
use crate::model::{MeshVertex, head_vertices, index_buffer, solid_vertices};
use crate::pipelines::{DEPTH_FORMAT, SCENE_FORMAT};
use crate::places::Place;
use crate::portrait::{FaceModel, Renderer, Surroundings, texture};
use crate::retrace::{Bits, Garment};
use crate::uniforms::{Arena, Uniforms};

/// What a part is made of; the numbers are those of the shader.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
pub enum Component {
    Skin = 0,
    Eye = 1,
    Teeth = 2,
    Tongue = 3,
    Frame = 7,
    Bun = 9,
    Hat = 15,
    Body = 16,
}

/// Triangles of one material, and where they go.
pub struct AtlasPart<'a> {
    pub component: Component,
    /// Vertices of the generated mesh that these are.
    pub vertices: &'a [u32],
    /// Place on the atlas (0 to 1).
    pub places: &'a [[f32; 2]],
    /// Tangent, and the side of the third axis.
    pub tangents: &'a [[f32; 4]],
    pub indices: &'a [u32],
}

/// Pixels, top row first.
pub struct Atlas {
    /// Linear color; the last number is 0 where there is nothing, and 1 plus
    /// the share of metal elsewhere.
    pub color: Vec<[f32; 4]>,
    /// Two axes of the normal against the tangent, roughness and soft shade.
    pub relief: Vec<[f32; 4]>,
}

fn wide([low, high]: [u8; 2]) -> f32 {
    let bits = u16::from_le_bytes([low, high]);
    let (exponent, fraction) = (i32::from(bits >> 10 & 31), f32::from(bits & 1023));
    let value = match exponent {
        0 => fraction / 16_777_216.0,
        _ => (1.0 + fraction / 1024.0) * 2f32.powi(exponent - 15),
    };
    if bits >> 15 == 1 { -value } else { value }
}

impl Renderer {
    /// Write the look of parts of a figure down. Faces need traits and extras,
    /// as those of citizens.
    pub fn bake(
        &self,
        topology: &HeadTopology,
        model: &FaceModel,
        face: &Face,
        body: &Mesh,
        size: u32,
        parts: &[AtlasPart],
    ) -> Atlas {
        let FaceModel {
            face: data,
            occlusion,
            garments,
        } = model;
        let garments = garments.as_ref().unwrap_or(&self.skin_scan.no_garments);
        let device = &self.device;
        let program = &self.programs.bake;
        let lighting = Lighting::default();
        let around = self.surroundings[lighting as usize].get_or_init(|| {
            let place = Place::load(device, &self.queue, lighting);
            let drawn = &self.diffuse[lighting as usize];
            let (diffuse, brightness) = place_harmonics(lighting, &place, drawn);
            Surroundings {
                place,
                diffuse,
                brightness,
            }
        });
        let setup = lighting.setup();
        let [key, rim] = [setup.key_direction(), setup.rim_direction()];
        let mut look: Uniforms = data.look.clone();
        let plain = DMat4::IDENTITY.to_cols_array();
        look.set("uProjection", &plain)
            .set("uView", &plain)
            .set("uCameraPosition", &[0.0, 0.0, 1.0])
            .set("uViewport", &[f64::from(size); 2])
            .set(
                "uKeyLightMatrix",
                &light_matrix(key, &Volume::HEAD).to_cols_array(),
            )
            .set(
                "uRimLightMatrix",
                &light_matrix(rim, &Volume::HEAD).to_cols_array(),
            )
            .set("uShadowParams", &[0.0; 4])
            .set("uRimShadowParams", &[0.0; 4])
            .set("uPlaceMap", &[0.0; 4])
            .set("uTake", &[-1.0, 0.0])
            .set("uStrandRootFactor", &[0.55])
            .set("uStrandMinPixels", &[0.75])
            .set("uSkinLutCurvature", &[1.0]);
        setup.set_lights(&mut look, &around.diffuse, 1.0);
        setup.set_environment(&mut look);

        let mut arena = Arena::default();
        let head = head_vertices(topology, face);
        let blocks = &data.blocks;
        let draws: Vec<_> = (parts.iter())
            .filter(|part| !part.indices.is_empty())
            .map(|part| {
                let of = |mesh: Option<&Mesh>| mesh.map(solid_vertices).unwrap_or_default();
                let (own, first) = match part.component {
                    Component::Skin | Component::Eye | Component::Teeth | Component::Tongue => {
                        (None, 0)
                    }
                    Component::Frame => {
                        let frames = face.glasses.as_ref().map(|glasses| &glasses.frames);
                        (Some(of(frames)), blocks.frames)
                    }
                    Component::Bun => (Some(of(face.bun.as_ref())), blocks.bun),
                    Component::Hat => {
                        (Some(of(face.hat.as_ref().map(|hat| &hat.mesh))), blocks.hat)
                    }
                    Component::Body => (Some(of(Some(body))), blocks.bust),
                };
                let all: &[MeshVertex] = own.as_deref().unwrap_or(&head);
                let mut vertices: Vec<MeshVertex> =
                    part.vertices.iter().map(|&v| all[v as usize]).collect();
                let mut more: Vec<[f32; 8]> = (part.vertices.iter())
                    .zip(part.places)
                    .zip(part.tangents)
                    .map(|((&v, &[x, y]), &[a, b, c, d])| [x, y, v as f32, 0.0, a, b, c, d])
                    .collect();
                // Garments with pictures of their own, in small bits.
                let first_vertex = part.vertices[part.indices[0] as usize];
                let garment = (part.component == Component::Body)
                    .then(|| Garment::number(all, first_vertex))
                    .flatten();
                let mut indices = std::borrow::Cow::Borrowed(part.indices);
                if let Some(number) = garment {
                    let garment = Garment::new(all, body, number);
                    let triangles = part.indices.as_chunks::<3>().0;
                    let trace = &|triangles: &[[u32; 3]]| {
                        let mut bits = Bits::default();
                        for triangle in triangles {
                            let corners = triangle.map(|v| {
                                let v = v as usize;
                                (part.vertices[v], part.places[v], part.tangents[v])
                            });
                            garment.trace(corners, &mut bits);
                        }
                        bits
                    };
                    let mut bits = Bits::default();
                    std::thread::scope(|scope| {
                        let work: Vec<_> = (triangles.chunks(triangles.len().div_ceil(4)))
                            .map(|own| scope.spawn(move || trace(own)))
                            .collect();
                        for own in work {
                            let own = own.join().expect("bits of a garment");
                            bits.vertices.extend(own.vertices);
                            bits.more.extend(own.more);
                        }
                    });
                    indices = (0..bits.vertices.len() as u32).collect();
                    (vertices, more) = (bits.vertices, bits.more);
                }
                let buffer = |contents| {
                    device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                        label: Some("face atlas"),
                        contents,
                        usage: wgpu::BufferUsages::VERTEX,
                    })
                };
                look.set_int("uComponent", &[part.component as i32])
                    .set_int("uAo", &[first as i32, 1])
                    .set_int("uStrand", &[0]);
                (
                    buffer(bytemuck::cast_slice(&vertices)),
                    buffer(bytemuck::cast_slice(&more)),
                    index_buffer(device, &indices),
                    indices.len() as u32,
                    arena.push(&look),
                )
            })
            .collect();

        let uniforms = arena.upload(device);
        // No light, so no shadows either.
        let depth = texture(
            device,
            [16; 2],
            DEPTH_FORMAT,
            1,
            TextureUsages::TEXTURE_BINDING,
        )
        .create_view(&Default::default());
        let view_of = BindingResource::TextureView;
        let inputs = [
            BindingResource::Sampler(&self.samplers.nearest),
            BindingResource::Sampler(&self.samplers.linear),
            BindingResource::Sampler(&self.samplers.compare),
            view_of(occlusion),
            view_of(&depth),
            view_of(&depth),
            view_of(&depth),
            view_of(&self.skin_table),
            view_of(&self.skin_scan.relief),
            view_of(&self.skin_scan.tone),
            view_of(&around.place.texture),
            BindingResource::Sampler(&self.samplers.around),
            view_of(&self.skin_scan.ages),
            view_of(&self.skin_scan.irises),
            view_of(&self.skin_scan.micro),
            BindingResource::Sampler(&self.samplers.tiles),
            view_of(&self.skin_scan.hats),
            view_of(&self.skin_scan.wrinkles),
            view_of(&self.skin_scan.fabrics),
            view_of(&self.skin_scan.marks),
            view_of(&self.skin_scan.more_irises),
            view_of(garments),
        ];
        let bindings = self.bind(&self.pipelines.layouts.scene, program, &uniforms, &inputs);
        let images =
            [0, 1].map(|_| texture(device, [size; 2], SCENE_FORMAT, 1, TextureUsages::COPY_SRC));
        let views = images
            .each_ref()
            .map(|image| image.create_view(&Default::default()));
        let mut encoder = device.create_command_encoder(&Default::default());
        {
            let targets = views.each_ref().map(|view| {
                Some(wgpu::RenderPassColorAttachment {
                    view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: LoadOp::Clear(Color::TRANSPARENT),
                        store: StoreOp::Store,
                    },
                })
            });
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("face atlas"),
                color_attachments: &targets,
                ..Default::default()
            });
            pass.set_pipeline(&self.pipelines.bake);
            for (vertices, more, indices, count, uniforms) in &draws {
                pass.set_bind_group(0, &bindings, &[*uniforms]);
                pass.set_vertex_buffer(0, vertices.slice(..));
                pass.set_vertex_buffer(1, more.slice(..));
                pass.set_index_buffer(indices.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..*count, 0, 0..1);
            }
        }
        let stride = (size * 8).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let buffers = images.each_ref().map(|image| {
            let buffer = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("face atlas readback"),
                size: u64::from(stride) * u64::from(size),
                usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                mapped_at_creation: false,
            });
            encoder.copy_texture_to_buffer(
                image.as_image_copy(),
                wgpu::TexelCopyBufferInfo {
                    buffer: &buffer,
                    layout: wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(stride),
                        rows_per_image: None,
                    },
                },
                image.size(),
            );
            buffer
        });
        self.queue.submit([encoder.finish()]);
        for buffer in &buffers {
            buffer.map_async(wgpu::MapMode::Read, .., |result| {
                result.expect("the graphics card stopped responding");
            });
        }
        device
            .poll(wgpu::PollType::wait_indefinitely())
            .expect("the graphics card stopped responding");
        let [color, relief] = buffers.map(|buffer| {
            let mapped = buffer.get_mapped_range(..).expect("mapped atlas");
            mapped
                .chunks(stride as usize)
                .flat_map(|row| row[..size as usize * 8].chunks(8))
                .map(|pixel| [0, 1, 2, 3].map(|k| wide([pixel[k * 2], pixel[k * 2 + 1]])))
                .collect()
        });
        Atlas { color, relief }
    }
}
