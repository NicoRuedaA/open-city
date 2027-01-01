//! The light model: what `tools/import_garment.py` writes, not any other GLB.

use face_core::{Mesh, Sheet};
use serde_json::Value;
use zune_jpeg::JpegDecoder;
use zune_jpeg::zune_core::bytestream::ZCursor;

struct Glb<'a> {
    json: Value,
    data: &'a [u8],
}

fn word(bytes: &[u8], at: usize) -> Option<usize> {
    let own = bytes.get(at..at + 4)?;
    Some(u32::from_le_bytes(own.try_into().ok()?) as usize)
}

impl<'a> Glb<'a> {
    fn open(bytes: &'a [u8]) -> Option<Self> {
        if bytes.get(..4)? != b"glTF" {
            return None;
        }
        let long = word(bytes, 12)?;
        let json = bytes.get(20..20 + long)?;
        let next = 20 + long;
        let data = bytes.get(next + 8..next + 8 + word(bytes, next)?)?;
        Some(Self {
            json: serde_json::from_slice(json).ok()?,
            data,
        })
    }

    fn view(&self, number: &Value) -> Option<&'a [u8]> {
        let view = &self.json["bufferViews"][number.as_u64()? as usize];
        let first = view["byteOffset"].as_u64().unwrap_or(0) as usize;
        self.data
            .get(first..first + view["byteLength"].as_u64()? as usize)
    }

    /// Groups of numbers of four bytes that lie next to each other.
    fn list<const N: usize>(&self, accessor: &Value, kind: u64) -> Option<Vec<[[u8; 4]; N]>> {
        let own = &self.json["accessors"][accessor.as_u64()? as usize];
        if own["componentType"].as_u64()? != kind {
            return None;
        }
        let first = own["byteOffset"].as_u64().unwrap_or(0) as usize;
        let count = own["count"].as_u64()? as usize;
        let bytes = self.view(&own["bufferView"])?;
        let bytes = bytes.get(first..first + count * N * 4)?;
        let groups = bytes.as_chunks::<4>().0.as_chunks::<N>().0;
        Some(groups.to_vec())
    }

    fn floats<const N: usize>(&self, accessor: &Value) -> Option<Vec<[f32; N]>> {
        let list = self.list::<N>(accessor, 5126)?;
        Some(
            list.into_iter()
                .map(|own| own.map(f32::from_le_bytes))
                .collect(),
        )
    }
}

/// Rows of three bytes for each pixel, and the length of a side.
fn picture(bytes: &[u8]) -> Result<(Vec<u8>, usize), String> {
    let mut decoder = JpegDecoder::new(ZCursor::new(bytes));
    let pixels = decoder.decode().map_err(|error| error.to_string())?;
    let (width, height) = decoder.dimensions().ok_or("a picture has no size")?;
    if width != height || !width.is_power_of_two() || pixels.len() != width * height * 3 {
        return Err(format!("a picture of {width}x{height} is no square of 2^n"));
    }
    Ok((pixels, width))
}

/// Its shape, its picture, and how much every point goes with an arm if it is
/// known.
pub fn parse(bytes: &[u8]) -> Result<(Mesh, Sheet, Option<Vec<f32>>), String> {
    let glb = Glb::open(bytes).ok_or("garment.glb is broken")?;
    let shape = shape(&glb).ok_or("garment.glb is not from the importer")?;
    let count = shape.positions.len() as u32;
    if shape.indices.iter().any(|&v| v >= count) {
        return Err("garment.glb has wrong triangles".into());
    }
    let arm = &glb.json["meshes"][0]["primitives"][0]["attributes"]["_ARM"];
    let arms = glb
        .floats::<1>(arm)
        .map(|own| own.into_iter().flatten().collect::<Vec<f32>>());
    let arms = arms.filter(|own| own.len() == shape.positions.len());
    let image = |k: usize| {
        let bytes = glb.view(&glb.json["images"][k]["bufferView"]);
        picture(bytes.ok_or("garment.glb lacks a picture")?)
    };
    let ((color, side), (normal, second), (work, small)) = (image(0)?, image(1)?, image(2)?);
    if second != side || small > side {
        return Err("the pictures of garment.glb differ in size".into());
    }
    // Roughness and metal are smaller.
    let step = side / small;
    let (mut dyed, mut relief) = (Vec::new(), Vec::new());
    for k in 0..side * side {
        let own = (k / side / step * small + k % side / step) * 3;
        dyed.extend([
            color[k * 3],
            color[k * 3 + 1],
            color[k * 3 + 2],
            work[own + 1],
        ]);
        relief.extend([normal[k * 3], normal[k * 3 + 1], work[own + 2], 255]);
    }
    let sheet = Sheet {
        side: side as u32,
        color: dyed,
        relief,
    };
    Ok((shape, sheet, arms))
}

fn shape(glb: &Glb) -> Option<Mesh> {
    let part = &glb.json["meshes"][0]["primitives"][0];
    let own = &part["attributes"];
    let mesh = Mesh {
        positions: glb.floats(&own["POSITION"])?,
        normals: glb.floats(&own["NORMAL"])?,
        uvs: glb.floats(&own["TEXCOORD_0"])?,
        indices: (glb.list::<1>(&part["indices"], 5125)?.into_iter())
            .map(|[v]| u32::from_le_bytes(v))
            .collect(),
        ..Mesh::default()
    };
    let count = mesh.positions.len();
    (mesh.uvs.len() == count && mesh.normals.len() == count).then_some(mesh)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn broken_files_have_a_message() {
        for bytes in [
            &b""[..],
            b"glTF",
            b"glTF\x02\0\0\0\xff\0\0\0\xff\xff\0\0JSON",
        ] {
            assert!(parse(bytes).unwrap_err().contains("broken"));
        }
    }
}
