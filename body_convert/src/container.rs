//! The GLB container. Lays tables and images in one buffer and builds the JSON that points to them.

use serde_json::{json, Map, Value};

/// Type of one number in a table
#[derive(Clone, Copy)]
pub(crate) enum Kind {
    U8 = 5121,
    U16 = 5123,
    U32 = 5125,
    F32 = 5126,
}

/// A table of points or of indices (the glTF `target`)
#[derive(Clone, Copy)]
pub(crate) enum Use {
    Points = 34962,
    Indices = 34963,
}

#[derive(Default)]
pub(crate) struct Glb {
    bytes: Vec<u8>,
    views: Vec<Value>,
    accessors: Vec<Value>,
    images: Vec<Value>,
    materials: Vec<Value>,
    extensions_used: Vec<&'static str>,
    extensions: Map<String, Value>,
    pub nodes: Vec<Value>,
    pub roots: Vec<usize>,
    pub meshes: Vec<Value>,
    pub skins: Vec<Value>,
}

const TYPES: [&str; 17] = ["", "SCALAR", "VEC2", "VEC3", "VEC4", "", "", "", "", "", "", "", "", "", "", "", "MAT4"];

fn floats<const N: usize>(rows: &[[f32; N]]) -> Vec<u8> {
    rows.iter().flatten().flat_map(|v| v.to_le_bytes()).collect()
}

impl Glb {
    fn view(&mut self, bytes: &[u8], used: Option<Use>) -> usize {
        self.bytes.resize(self.bytes.len().next_multiple_of(4), 0);
        let mut view = json!({ "buffer": 0, "byteOffset": self.bytes.len(), "byteLength": bytes.len() });
        if let Some(used) = used {
            view["target"] = json!(used as u32);
        }
        self.bytes.extend_from_slice(bytes);
        self.views.push(view);
        self.views.len() - 1
    }

    fn accessor(&mut self, value: Value) -> usize {
        self.accessors.push(value);
        self.accessors.len() - 1
    }

    /// A per-point table of floats
    pub fn floats<const N: usize>(&mut self, rows: &[[f32; N]], used: Option<Use>) -> usize {
        let view = self.view(&floats(rows), used);
        self.accessor(json!({ "bufferView": view, "componentType": Kind::F32 as u32, "count": rows.len(), "type": TYPES[N] }))
    }

    /// Table of point positions. Also writes the minimum and maximum (required by glTF)
    pub fn places(&mut self, rows: &[[f32; 3]]) -> usize {
        let at = self.floats(rows, Some(Use::Points));
        let (min, max) = bounds(rows.iter().copied());
        self.accessors[at]["min"] = json!(min);
        self.accessors[at]["max"] = json!(max);
        at
    }

    /// Per-point bone indices
    pub fn bones(&mut self, rows: &[[u8; 4]]) -> usize {
        let view = self.view(rows.as_flattened(), Some(Use::Points));
        self.accessor(json!({ "bufferView": view, "componentType": Kind::U8 as u32, "count": rows.len(), "type": "VEC4" }))
    }

    /// A list of indices. Written in 2 bytes for up to 65,535 points
    fn numbers(&mut self, list: &[u32], points: usize, used: Option<Use>) -> (usize, Kind) {
        if points <= usize::from(u16::MAX) {
            let small: Vec<u8> = list.iter().flat_map(|&v| (v as u16).to_le_bytes()).collect();
            (self.view(&small, used), Kind::U16)
        } else {
            let wide: Vec<u8> = list.iter().flat_map(|v| v.to_le_bytes()).collect();
            (self.view(&wide, used), Kind::U32)
        }
    }

    pub fn triangles(&mut self, rows: &[[u32; 3]], points: usize) -> usize {
        let (view, kind) = self.numbers(rows.as_flattened(), points, Some(Use::Indices));
        self.accessor(json!({ "bufferView": view, "componentType": kind as u32, "count": 3 * rows.len(), "type": "SCALAR" }))
    }

    /// A table that is mostly 0. Only non-zero rows are written. `at` is in ascending order
    pub fn sparse(&mut self, at: &[u32], rows: &[[f32; 3]], count: usize) -> usize {
        let mut value = json!({ "componentType": Kind::F32 as u32, "count": count, "type": "VEC3" });
        let rest = (at.len() < count).then_some([0.0; 3]);
        let (min, max) = bounds(rows.iter().copied().chain(rest));
        value["min"] = json!(min);
        value["max"] = json!(max);
        if !at.is_empty() {
            let (indices, kind) = self.numbers(at, count, None);
            let values = self.view(&floats(rows), None);
            value["sparse"] = json!({
                "count": at.len(),
                "indices": { "bufferView": indices, "componentType": kind as u32 },
                "values": { "bufferView": values }
            });
        }
        self.accessor(value)
    }

    /// A PNG image. Its index is also used as the texture index
    pub fn image(&mut self, name: &str, png: Vec<u8>) -> usize {
        let view = self.view(&png, None);
        self.images.push(json!({ "name": name, "bufferView": view, "mimeType": "image/png" }));
        self.images.len() - 1
    }

    pub fn material(&mut self, value: Value) {
        self.materials.push(value);
    }

    /// Name of a used extension, and its file-wide content if any
    pub fn extension(&mut self, name: &'static str, value: Option<Value>) {
        self.extensions_used.push(name);
        if let Some(value) = value {
            self.extensions.insert(name.to_owned(), value);
        }
    }

    /// `copyright` is the copyright notice written to the file, if any
    pub fn finish(mut self, copyright: Option<&str>) -> Vec<u8> {
        self.bytes.resize(self.bytes.len().next_multiple_of(4), 0);
        let mut root = json!({
            "asset": { "version": "2.0", "generator": concat!("body_convert ", env!("CARGO_PKG_VERSION")) },
            "scene": 0, "scenes": [{ "nodes": self.roots }], "nodes": self.nodes, "meshes": self.meshes, "skins": self.skins,
            "materials": self.materials, "images": self.images,
            "textures": (0..self.images.len()).map(|i| json!({ "source": i, "sampler": 0 })).collect::<Vec<_>>(),
            // Use mipmaps when drawn smaller. Outside the edge takes the edge color
            "samplers": [{ "magFilter": 9729, "minFilter": 9987, "wrapS": 33071, "wrapT": 33071 }],
            "accessors": self.accessors, "bufferViews": self.views, "buffers": [{ "byteLength": self.bytes.len() }],
            "extensionsUsed": self.extensions_used,
        });
        if let Some(copyright) = copyright {
            root["asset"]["copyright"] = json!(copyright);
        }
        if !self.extensions.is_empty() {
            root["extensions"] = Value::Object(self.extensions);
        }
        let mut text = root.to_string().into_bytes();
        text.resize(text.len().next_multiple_of(4), b' ');
        let total = 12 + 8 + text.len() + 8 + self.bytes.len();
        let mut out = Vec::with_capacity(total);
        for part in [&b"glTF"[..], &2u32.to_le_bytes(), &(total as u32).to_le_bytes()] {
            out.extend_from_slice(part);
        }
        for (name, body) in [(b"JSON", &text), (b"BIN\0", &self.bytes)] {
            out.extend_from_slice(&(body.len() as u32).to_le_bytes());
            out.extend_from_slice(name);
            out.extend_from_slice(body);
        }
        out
    }
}

fn bounds(rows: impl Iterator<Item = [f32; 3]>) -> ([f32; 3], [f32; 3]) {
    let mut rows = rows.peekable();
    let first = rows.peek().copied().unwrap_or_default();
    rows.fold((first, first), |(min, max), v| (std::array::from_fn(|c| min[c].min(v[c])), std::array::from_fn(|c| max[c].max(v[c]))))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_file_is_laid_out_as_glb() {
        let mut g = Glb::default();
        g.places(&[[0.0, 1.0, 2.0], [-1.0, 3.0, 0.5]]);
        g.image("x", vec![1, 2, 3]);
        g.sparse(&[1], &[[0.5, -0.5, 0.0]], 3);
        let bytes = g.finish(None);
        assert_eq!((&bytes[..4], bytes.len() % 4), (&b"glTF"[..], 0));
        let number = |at: usize| u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap()) as usize;
        assert_eq!((number(4), number(8)), (2, bytes.len()));
        let text = number(12);
        let json: Value = serde_json::from_slice(&bytes[20..20 + text]).unwrap();
        assert_eq!(number(20 + text), json["buffers"][0]["byteLength"].as_u64().unwrap() as usize);
        assert_eq!(json["accessors"][0]["min"], json!([-1.0, 1.0, 0.5]));
        assert_eq!((&json["accessors"][1]["min"], &json["accessors"][1]["max"]), (&json!([0.0, -0.5, 0.0]), &json!([0.5, 0.0, 0.0])));
        let views = json["bufferViews"].as_array().unwrap();
        assert!(views.iter().all(|v| v["byteOffset"].as_u64().unwrap() % 4 == 0));
    }
}
