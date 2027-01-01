//! Leer y escribir modelos GLB, solo lo que hace falta aquí.

use serde_json::{Value, json};
use std::path::Path;

pub struct Glb {
    pub json: Value,
    bin: Vec<u8>,
}

impl Glb {
    pub fn read(path: &Path) -> Self {
        let bytes = std::fs::read(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        let word = |at: usize| u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap()) as usize;
        let end = 20 + word(12);
        Self {
            json: serde_json::from_slice(&bytes[20..end]).expect("GLB con JSON válido"),
            bin: bytes[end + 8..end + 8 + word(end)].to_vec(),
        }
    }

    /// Números de una lista de datos: decimales, o enteros cortos con signo que
    /// van de −1 a 1.
    pub fn floats(&self, accessor: &Value) -> Vec<f32> {
        let accessor = &self.json["accessors"][accessor.as_u64().unwrap() as usize];
        let short = match accessor["componentType"].as_u64() {
            Some(5126) => false,
            Some(5122) if accessor["normalized"] == true => true,
            other => panic!("datos de tipo {other:?}"),
        };
        let width = match accessor["type"].as_str().unwrap() {
            "SCALAR" => 1,
            "VEC2" => 2,
            "VEC3" => 3,
            "VEC4" => 4,
            "MAT4" => 16,
            other => panic!("tipo {other}"),
        };
        let view = &self.json["bufferViews"][accessor["bufferView"].as_u64().unwrap() as usize];
        assert!(view["byteStride"].is_null(), "datos entrelazados");
        let at = |value: &Value| value["byteOffset"].as_u64().unwrap_or(0) as usize;
        let start = at(accessor) + at(view);
        let count = accessor["count"].as_u64().unwrap() as usize * width;
        if short {
            return self.bin[start..start + count * 2]
                .chunks(2)
                .map(|b| (f32::from(i16::from_le_bytes([b[0], b[1]])) / 32767.0).max(-1.0))
                .collect();
        }
        self.bin[start..start + count * 4]
            .chunks(4)
            .map(|b| f32::from_le_bytes(b.try_into().unwrap()))
            .collect()
    }
}

impl Glb {
    fn view(&self, accessor: &Value) -> (&Value, usize, usize) {
        let accessor = &self.json["accessors"][accessor.as_u64().unwrap() as usize];
        let view = &self.json["bufferViews"][accessor["bufferView"].as_u64().unwrap() as usize];
        assert!(view["byteStride"].is_null(), "datos entrelazados");
        let at = |value: &Value| value["byteOffset"].as_u64().unwrap_or(0) as usize;
        let width = match accessor["type"].as_str().unwrap() {
            "SCALAR" => 1,
            "VEC2" => 2,
            "VEC3" => 3,
            "VEC4" => 4,
            _ => 16,
        };
        let count = accessor["count"].as_u64().unwrap() as usize * width;
        (accessor, at(accessor) + at(view), count)
    }

    /// Números enteros: puntos de cada triángulo o huesos que sigue cada uno.
    pub fn whole(&self, accessor: &Value) -> Vec<u32> {
        let (accessor, start, count) = self.view(accessor);
        let size = match accessor["componentType"].as_u64() {
            Some(5121) => 1,
            Some(5123) => 2,
            Some(5125) => 4,
            other => panic!("enteros de tipo {other:?}"),
        };
        (self.bin[start..start + count * size].chunks(size))
            .map(|b| b.iter().rev().fold(0, |all, &b| all << 8 | u32::from(b)))
            .collect()
    }

    /// El archivo de una imagen que va dentro del modelo.
    pub fn image(&self, image: usize) -> &[u8] {
        let view = &self.json["images"][image]["bufferView"];
        let view = &self.json["bufferViews"][view.as_u64().unwrap() as usize];
        let start = view["byteOffset"].as_u64().unwrap_or(0) as usize;
        &self.bin[start..start + view["byteLength"].as_u64().unwrap() as usize]
    }
}

/// Va juntando los datos de un modelo nuevo.
#[derive(Default)]
pub struct Writer {
    bin: Vec<u8>,
    views: Vec<Value>,
    accessors: Vec<Value>,
}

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

    /// `N` números por elemento. Con `limits` apunta el mínimo y el máximo.
    pub fn floats<const N: usize>(
        &mut self,
        data: &[[f32; N]],
        vertices: bool,
        limits: bool,
    ) -> usize {
        let bytes: Vec<u8> = data
            .iter()
            .flatten()
            .flat_map(|v| v.to_le_bytes())
            .collect();
        let view = self.view(&bytes, vertices.then_some(34962));
        let kind = match N {
            1 => "SCALAR",
            2 => "VEC2",
            3 => "VEC3",
            4 => "VEC4",
            _ => "MAT4",
        };
        let mut accessor =
            json!({"bufferView": view, "componentType": 5126, "count": data.len(), "type": kind});
        if limits {
            let pick = |f: fn(f32, f32) -> f32| -> Vec<f32> {
                (0..N)
                    .map(|k| data.iter().map(|v| v[k]).reduce(f).unwrap())
                    .collect()
            };
            accessor["min"] = json!(pick(f32::min));
            accessor["max"] = json!(pick(f32::max));
        }
        self.accessors.push(accessor);
        self.accessors.len() - 1
    }

    pub fn joints(&mut self, data: &[[u8; 4]]) -> usize {
        let view = self.view(data.as_flattened(), Some(34962));
        self.accessors.push(
            json!({"bufferView": view, "componentType": 5121, "count": data.len(), "type": "VEC4"}),
        );
        self.accessors.len() - 1
    }

    pub fn indices(&mut self, data: &[u32]) -> usize {
        let bytes: Vec<u8> = data.iter().flat_map(|v| v.to_le_bytes()).collect();
        let view = self.view(&bytes, Some(34963));
        self.accessors
            .push(json!({"bufferView": view, "componentType": 5125, "count": data.len(), "type": "SCALAR"}));
        self.accessors.len() - 1
    }

    /// Copia unos datos de otro modelo tal como están.
    pub fn copy(&mut self, from: &Glb, number: &Value) -> usize {
        let (accessor, start, count) = from.view(number);
        let size = match accessor["componentType"].as_u64() {
            Some(5120 | 5121) => 1,
            Some(5122 | 5123) => 2,
            _ => 4,
        };
        let mut accessor = accessor.clone();
        accessor.as_object_mut().unwrap().remove("byteOffset");
        accessor["bufferView"] = json!(self.view(&from.bin[start..start + count * size], None));
        self.accessors.push(accessor);
        self.accessors.len() - 1
    }

    /// `json` trae el resto del documento.
    pub fn write(mut self, mut json: Value, path: &Path) {
        self.bin.resize(self.bin.len().next_multiple_of(4), 0);
        json["bufferViews"] = json!(self.views);
        json["accessors"] = json!(self.accessors);
        json["buffers"] = json!([{"byteLength": self.bin.len()}]);
        let mut text = serde_json::to_vec(&json).unwrap();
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
        std::fs::write(path, out).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    }
}
