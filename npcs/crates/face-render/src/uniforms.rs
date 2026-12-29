//! Uniform values set by name, laid out as the shader source declares them.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

/// Distance between uniform blocks in one buffer; every device supports it.
pub const ALIGNMENT: usize = 256;

#[derive(Clone, Copy, Debug)]
struct Field {
    offset: usize,
    /// Numbers per element, elements and bytes between elements.
    width: usize,
    count: usize,
    stride: usize,
    float: bool,
}

/// Byte layout (std140) of a shader's `Uniforms` block.
#[derive(Debug)]
pub struct Layout {
    fields: HashMap<String, Field>,
    pub size: usize,
}

impl Layout {
    /// Parse the block declaration: one `type name;` or `type name[count];` per line.
    pub fn parse(source: &str) -> Self {
        let mut fields = HashMap::new();
        let mut end = 0usize;
        let body = source
            .split_once('{')
            .and_then(|(_, rest)| rest.split_once("};"));
        for line in body.expect("uniform block").0.lines() {
            let Some((declaration, _)) = line.split_once(';') else {
                continue;
            };
            let (kind, name) = declaration
                .trim()
                .split_once(' ')
                .expect("uniform declaration");
            let (name, count) = match name.strip_suffix(']').and_then(|name| name.split_once('[')) {
                Some((name, count)) => (name, Some(count.parse().expect("array size"))),
                None => (name, None),
            };
            let (width, align, float) = match kind {
                "float" => (1, 4, true),
                "int" | "uint" => (1, 4, false),
                "vec2" => (2, 8, true),
                "ivec2" => (2, 8, false),
                "vec3" => (3, 16, true),
                "vec4" => (4, 16, true),
                "mat4" => (16, 16, true),
                other => panic!("unsupported uniform type {other}"),
            };
            let (align, stride) = match count {
                Some(_) => (16, (width * 4usize).next_multiple_of(16)),
                None => (align, width * 4),
            };
            let offset = end.next_multiple_of(align);
            let count = count.unwrap_or(1);
            end = offset + stride * count;
            fields.insert(
                name.to_owned(),
                Field {
                    offset,
                    width,
                    count,
                    stride,
                    float,
                },
            );
        }
        Self {
            fields,
            size: end.next_multiple_of(16),
        }
    }
}

/// Values of one uniform block.
#[derive(Clone)]
pub struct Uniforms {
    layout: Arc<Layout>,
    bytes: Vec<u8>,
    missing: HashSet<String>,
}

impl Uniforms {
    pub fn new(layout: &Arc<Layout>) -> Self {
        let missing = layout.fields.keys().cloned().collect();
        Self {
            layout: layout.clone(),
            bytes: vec![0; layout.size],
            missing,
        }
    }

    fn write(&mut self, name: &str, float: bool, values: impl ExactSizeIterator<Item = [u8; 4]>) {
        let field = self.layout.fields.get(name);
        let field = field.unwrap_or_else(|| panic!("the shader has no uniform {name}"));
        assert_eq!(field.float, float, "number type of {name}");
        assert_eq!(field.width * field.count, values.len(), "size of {name}");
        for (index, value) in values.enumerate() {
            let element = index / field.width * field.stride;
            let at = field.offset + element + index % field.width * 4;
            self.bytes[at..at + 4].copy_from_slice(&value);
        }
        self.missing.remove(name);
    }

    pub fn set(&mut self, name: &str, values: &[f64]) -> &mut Self {
        self.write(
            name,
            true,
            values.iter().map(|&value| (value as f32).to_le_bytes()),
        );
        self
    }

    pub fn set_int(&mut self, name: &str, values: &[i32]) -> &mut Self {
        self.write(name, false, values.iter().map(|value| value.to_le_bytes()));
        self
    }

    /// Copy every value that has the same name in `other`.
    pub fn adopt(&mut self, other: &Uniforms) -> &mut Self {
        let layout = self.layout.clone();
        for (name, field) in &layout.fields {
            if let Some(from) = other.layout.fields.get(name)
                && !other.missing.contains(name.as_str())
            {
                let size = field.stride * field.count;
                assert_eq!(size, from.stride * from.count, "size of {name}");
                self.bytes[field.offset..][..size]
                    .copy_from_slice(&other.bytes[from.offset..][..size]);
                self.missing.remove(name.as_str());
            }
        }
        self
    }
}

/// Uniform blocks collected for one buffer.
#[derive(Default)]
pub struct Arena(Vec<u8>);

impl Arena {
    /// Add a complete block and return its offset in the buffer.
    pub fn push(&mut self, uniforms: &Uniforms) -> u32 {
        assert!(
            uniforms.missing.is_empty(),
            "uniforms without a value: {:?}",
            uniforms.missing
        );
        let offset = self.0.len();
        self.0.extend_from_slice(&uniforms.bytes);
        self.0.resize(self.0.len().next_multiple_of(ALIGNMENT), 0);
        offset as u32
    }

    pub fn upload(&self, device: &wgpu::Device) -> wgpu::Buffer {
        use wgpu::util::DeviceExt;
        device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("face uniforms"),
            contents: &self.0,
            usage: wgpu::BufferUsages::UNIFORM,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn follows_std140() {
        let layout = Arc::new(Layout::parse(
            "uniform U {\n  vec3 a; // x\n  float b;\n  vec2 c[2];\n  vec2 d;\n  mat4 e;\n};",
        ));
        let offset = |name: &str| layout.fields[name].offset;
        assert_eq!(["a", "b", "c", "d", "e"].map(offset), [0, 12, 16, 48, 64]);
        assert_eq!(layout.size, 128);
        let mut uniforms = Uniforms::new(&layout);
        uniforms.set("c", &[1.0, 2.0, 3.0, 4.0]);
        assert_eq!(uniforms.bytes[32..36], 3f32.to_le_bytes());
    }
}
