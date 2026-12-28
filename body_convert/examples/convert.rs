//! Builds one person and writes GLB and VRM files.
//! Usage: `cargo run --release --example convert -- <body_gen.bin> <output name> [height_cm=165 ...] [triangles=light|standard|original] [inner=no] [tables=yes]`
//!
//! <output name>.glb, <output name>.vrm and <output name>-skin, a folder of skin settings that do not fit in the GLB.
//! `tables=yes` also writes <output name>.tables, the numbers before conversion that `check/check.mjs` compares against

use body_convert::{glb, matcap_files, vrm1, Commercial, Credit, Meta, Modification, Options, Permission, Who};
use body_gen::{Library, Model, Params, Picture, Triangles};
use std::time::Instant;

/// Credit required for models made from the bundled data, and where the full terms of use are
const CREDIT: &str = "3D model: anime-body (Model Data Terms 1.1) https://github.com/aigamedev916/anime-body";
const TERMS: &str = "https://github.com/aigamedev916/anime-body/blob/v0.2.0/LICENSE-MODEL.md";

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut words = std::env::args().skip(1);
    let (file, out) = words.next().zip(words.next()).ok_or("Give the data file and the output name")?;
    let (mut params, mut triangles, mut options, mut tables) = (Params::standard(), Triangles::Light, Options::default(), false);
    for word in words {
        let (name, value) = word.split_once('=').ok_or("Write items like height_cm=165")?;
        match (name, value) {
            ("triangles", "light") => triangles = Triangles::Light,
            ("triangles", "standard") => triangles = Triangles::Standard,
            ("triangles", "original") => triangles = Triangles::Original,
            ("inner", _) => options.inner = value != "no",
            ("tables", _) => tables = value == "yes",
            _ => params.set(name, value.parse()?)?,
        }
    }
    let model = Library::load(&std::fs::read(file)?)?.build(&params, triangles)?;
    // Values matching the Model Data Terms. Use in works, commercial or modified, is allowed; redistributing the model alone is not; credit is required
    let permission = Permission {
        avatar: Who::OnlyAuthor,
        violent: false,
        sexual: false,
        commercial: Commercial::Corporation,
        political_or_religious: false,
        antisocial_or_hate: false,
        credit: Credit::Required,
        redistribution: false,
        modification: Modification::Allow,
    };
    let copyright = format!("{CREDIT} Terms: {TERMS}");
    let start = Instant::now();
    let bytes = glb(&model, Some(&copyright), &options)?;
    println!("GLB {:.1} MB, {:.0} ms", bytes.len() as f64 / 1e6, 1e3 * start.elapsed().as_secs_f64());
    std::fs::write(format!("{out}.glb"), bytes)?;
    let start = Instant::now();
    let meta = Meta { copyright: Some(copyright), other_license_url: Some(TERMS.into()), ..Meta::new("Sample", ["Sample author", "anime-body"], permission) };
    let bytes = vrm1(&model, &meta, &options)?;
    println!("VRM {:.1} MB, {:.0} ms", bytes.len() as f64 / 1e6, 1e3 * start.elapsed().as_secs_f64());
    std::fs::write(format!("{out}.vrm"), bytes)?;
    std::fs::create_dir_all(format!("{out}-skin"))?;
    for f in matcap_files(&model) {
        std::fs::write(format!("{out}-skin/{}", f.name), f.bytes)?;
    }
    if tables {
        std::fs::write(format!("{out}.tables"), raw(&model))?;
    }
    Ok(())
}

/// A length-prefixed JSON header followed by the numbers. Triangles are ordered body, head, parts
fn raw(m: &Model) -> Vec<u8> {
    let triangles: Vec<u32> = [Picture::Body, Picture::Head, Picture::Features]
        .iter()
        .flat_map(|&k| m.parts.iter().filter(move |p| p.picture == k))
        .flat_map(|p| m.triangles[p.triangles.clone()].as_flattened())
        .copied()
        .collect();
    let mut body = Vec::new();
    let mut head = Vec::new();
    let mut add = |name: &str, kind: &str, bytes: Vec<u8>| {
        head.push(serde_json::json!({ "name": name, "kind": kind, "at": body.len(), "size": bytes.len() / 4 }));
        body.extend(bytes);
    };
    let floats = |v: &[f32]| v.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<u8>>();
    let whole = |v: &[u32]| v.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<u8>>();
    add("points", "f", floats(m.points.as_flattened()));
    add("normals", "f", floats(m.normals.as_flattened()));
    add("shade", "f", floats(m.shade.as_flattened()));
    add("uv", "f", floats(m.uv.as_flattened()));
    add("triangles", "u", whole(&triangles));
    add("bone_index", "u", whole(&m.bone_index.as_flattened().iter().map(|&b| b.into()).collect::<Vec<u32>>()));
    add("bone_weight", "f", floats(m.bone_weight.as_flattened()));
    add("bone_place", "f", floats(&m.bones.iter().flat_map(|b| b.place).collect::<Vec<_>>()));
    add("bone_parent", "u", whole(&m.bones.iter().map(|b| b.parent.map_or(u32::MAX, |p| p as u32)).collect::<Vec<_>>()));
    add("bone_twist_of", "u", whole(&m.bones.iter().map(|b| b.twist.map_or(u32::MAX, |t| t.of as u32)).collect::<Vec<_>>()));
    add("bone_twist_share", "f", floats(&m.bones.iter().map(|b| b.twist.map_or(0.0, |t| t.share)).collect::<Vec<_>>()));
    for e in &m.expressions {
        add(&format!("{} points", e.name), "u", whole(&e.points));
        add(&format!("{} moves", e.name), "f", floats(e.moves.as_flattened()));
    }
    // Images are only a fingerprint of their contents (FNV-1a)
    let mark = |i: &body_gen::Image| i.png.iter().fold(0x811c_9dc5_u32, |h, b| (h ^ u32::from(*b)).wrapping_mul(0x0100_0193));
    let look = &m.look;
    let pictures = serde_json::json!({ "colour_inner": mark(&look.colours[0]), "colour_features": mark(&look.colours[2]), "normal_body": mark(&look.normal_maps[0]), "normal_head": mark(&look.normal_maps[1]) });
    let head = serde_json::json!({ "pictures": pictures, "border": look.skin.border, "blur": look.skin.blur, "tables": head, "bones": m.bones.iter().map(|b| &b.name).collect::<Vec<_>>(), "expressions": m.expressions.iter().map(|e| &e.name).collect::<Vec<_>>(), "parts": m.parts.iter().map(|p| (&p.name, p.triangles.len())).collect::<Vec<_>>() });
    let mut head = head.to_string().into_bytes();
    head.resize(head.len().next_multiple_of(4), b' ');
    [&(head.len() as u32).to_le_bytes()[..], &head, &body].concat()
}
