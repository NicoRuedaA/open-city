//! Writing GLB files: one JSON document and one block of numbers.

use serde_json::{Value, json};

/// Collects the numbers of a model.
#[derive(Default)]
pub struct Writer {
    bin: Vec<u8>,
    views: Vec<Value>,
    accessors: Vec<Value>,
}

const VERTICES: u32 = 34962;
const INDICES: u32 = 34963;

impl Writer {
    fn view(&mut self, bytes: &[u8], target: Option<u32>) -> usize {
        self.bin.resize(self.bin.len().next_multiple_of(4), 0);
        let mut view =
            json!({"buffer": 0, "byteOffset": self.bin.len(), "byteLength": bytes.len()});
        if let Some(target) = target {
            view["target"] = json!(target);
        }
        self.bin.extend_from_slice(bytes);
        self.views.push(view);
        self.views.len() - 1
    }

    fn accessor(&mut self, accessor: Value) -> usize {
        self.accessors.push(accessor);
        self.accessors.len() - 1
    }

    fn numbers<const N: usize>(&mut self, data: &[[f32; N]], target: Option<u32>) -> usize {
        let bytes: Vec<u8> = (data.iter().flatten())
            .flat_map(|value| value.to_le_bytes())
            .collect();
        let view = self.view(&bytes, target);
        let kind = match N {
            1 => "SCALAR",
            2 => "VEC2",
            3 => "VEC3",
            4 => "VEC4",
            _ => "MAT4",
        };
        // The format asks for the limits of places and times; elsewhere they
        // do no harm.
        let limit = |pick: fn(f32, f32) -> f32| -> Vec<f32> {
            let column = |k: usize| data.iter().map(|own| own[k]).reduce(pick);
            (0..N).map(|k| column(k).unwrap_or(0.0)).collect()
        };
        let mut accessor =
            json!({"bufferView": view, "componentType": 5126, "count": data.len(), "type": kind});
        if N == 1 || N == 3 {
            accessor["min"] = json!(limit(f32::min));
            accessor["max"] = json!(limit(f32::max));
        }
        self.accessor(accessor)
    }

    /// A value of `N` numbers for every vertex.
    pub fn vertices<const N: usize>(&mut self, data: &[[f32; N]]) -> usize {
        self.numbers(data, Some(VERTICES))
    }

    /// Values that are not of vertices: times, turns, matrices.
    pub fn values<const N: usize>(&mut self, data: &[[f32; N]]) -> usize {
        self.numbers(data, None)
    }

    pub fn joints(&mut self, data: &[[u8; 4]]) -> usize {
        let view = self.view(data.as_flattened(), Some(VERTICES));
        self.accessor(
            json!({"bufferView": view, "componentType": 5121, "count": data.len(), "type": "VEC4"}),
        )
    }

    pub fn indices(&mut self, data: &[u32]) -> usize {
        let bytes: Vec<u8> = data.iter().flat_map(|value| value.to_le_bytes()).collect();
        let view = self.view(&bytes, Some(INDICES));
        self.accessor(
            json!({"bufferView": view, "componentType": 5125, "count": data.len(), "type": "SCALAR"}),
        )
    }

    /// A picture; returns its view.
    pub fn picture(&mut self, bytes: &[u8]) -> usize {
        self.view(bytes, None)
    }

    /// The whole file; `document` has the rest of the JSON.
    pub fn finish(mut self, mut document: Value) -> Vec<u8> {
        self.bin.resize(self.bin.len().next_multiple_of(4), 0);
        document["bufferViews"] = json!(self.views);
        document["accessors"] = json!(self.accessors);
        document["buffers"] = json!([{"byteLength": self.bin.len()}]);
        let mut text = document.to_string().into_bytes();
        text.resize(text.len().next_multiple_of(4), b' ');
        let total = 12 + 8 + text.len() + 8 + self.bin.len();
        let mut out = Vec::with_capacity(total);
        out.extend_from_slice(b"glTF");
        for word in [2, total as u32, text.len() as u32] {
            out.extend_from_slice(&word.to_le_bytes());
        }
        out.extend_from_slice(b"JSON");
        out.extend_from_slice(&text);
        out.extend_from_slice(&(self.bin.len() as u32).to_le_bytes());
        out.extend_from_slice(b"BIN\0");
        out.extend_from_slice(&self.bin);
        out
    }
}
