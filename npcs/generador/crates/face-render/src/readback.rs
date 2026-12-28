//! Bringing finished portraits back from the graphics card.

use std::sync::{Arc, OnceLock};

#[derive(Debug)]
pub enum ReadbackError {
    /// The graphics card failed or was removed.
    DeviceLost,
}

impl std::fmt::Display for ReadbackError {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str("the graphics card stopped responding")
    }
}

impl std::error::Error for ReadbackError {}

/// A portrait on its way to main memory.
pub struct Readback {
    buffer: wgpu::Buffer,
    copied: wgpu::SubmissionIndex,
    /// Set once the copy has ended, to whether it worked.
    arrived: Arc<OnceLock<bool>>,
    row: usize,
    stride: usize,
}

impl Readback {
    pub(crate) fn start(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        texture: &wgpu::Texture,
    ) -> Self {
        let row = texture.width() * 4;
        let stride = row.next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("face portrait readback"),
            size: u64::from(stride) * u64::from(texture.height()),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = device.create_command_encoder(&Default::default());
        encoder.copy_texture_to_buffer(
            texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(stride),
                    rows_per_image: None,
                },
            },
            texture.size(),
        );
        let copied = queue.submit([encoder.finish()]);
        let arrived = Arc::new(OnceLock::new());
        let signal = arrived.clone();
        buffer.map_async(wgpu::MapMode::Read, .., move |result| {
            // Called only once, so the value is never set already.
            let _ = signal.set(result.is_ok());
        });
        Self {
            buffer,
            copied,
            arrived,
            row: row as usize,
            stride: stride as usize,
        }
    }

    /// RGBA pixels, top row first, once they have arrived. The device must be
    /// polled in the meantime; game engines do so every frame.
    pub fn try_take(&self) -> Option<Result<Vec<u8>, ReadbackError>> {
        self.arrived.get().map(|&worked| match worked {
            true => self.pixels(),
            false => Err(ReadbackError::DeviceLost),
        })
    }

    /// Wait for the RGBA pixels, top row first, but not for anything drawn
    /// after them.
    pub fn wait(self, device: &wgpu::Device) -> Result<Vec<u8>, ReadbackError> {
        device
            .poll(wgpu::PollType::Wait {
                submission_index: Some(self.copied.clone()),
                timeout: None,
            })
            .map_err(|_| ReadbackError::DeviceLost)?;
        self.try_take().unwrap_or(Err(ReadbackError::DeviceLost))
    }

    fn pixels(&self) -> Result<Vec<u8>, ReadbackError> {
        let mapped = self
            .buffer
            .get_mapped_range(..)
            .map_err(|_| ReadbackError::DeviceLost)?;
        Ok(mapped
            .chunks(self.stride)
            .flat_map(|row| &row[..self.row])
            .copied()
            .collect())
    }
}
