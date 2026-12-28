//! Turns a `body_gen` [`Model`] into the contents (bytes) of a GLB or VRM 1.0 file.
//!
//! ```no_run
//! use body_convert::{glb, vrm1, Commercial, Credit, Meta, Modification, Options, Permission, Who};
//! # fn main() -> Result<(), Box<dyn std::error::Error>> {
//! # let lib = body_gen::Library::load(&[])?;
//! let model = lib.build(&body_gen::Params::standard(), body_gen::Triangles::Light)?;
//! let bytes = glb(&model, Some("Copyright notice"), &Options::default())?;
//!
//! let permission = Permission {                          // For VRM, you must decide the terms of use yourself
//!     avatar: Who::OnlyAuthor, violent: false, sexual: false, commercial: Commercial::PersonalNonProfit,
//!     political_or_religious: false, antisocial_or_hate: false, credit: Credit::Required, redistribution: false,
//!     modification: Modification::Prohibited,
//! };
//! let bytes = vrm1(&model, &Meta::new("Name", ["Author"], permission), &Options { inner: false })?;
//! # Ok(()) }
//! ```
//!
//! - Never touches files or the network. The same model always gives the same bytes
//! - To use it from C, see [`capi`] and `include/body_convert.h`

pub mod capi;
mod container;
mod face;
mod paint;
mod parts;
mod vrm;

pub use vrm::{Commercial, Credit, Meta, Modification, Permission, Who};

use body_gen::Model;
use paint::{linear, Colour, Rgb};
use parts::Skin;
use serde_json::json;
use std::fmt;

/// How to export
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Options {
    /// Whether to color the underwear. Without it, the body is bare skin
    pub inner: bool,
}

impl Default for Options {
    fn default() -> Self {
        Options { inner: true }
    }
}

/// Why it failed. `to_string()` gives an English description
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// Counts, indices or images in the model do not match
    Model(String),
    /// The VRM name or authors are missing
    Meta(String),
}

impl std::error::Error for Error {}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Error::Model(why) => write!(f, "Could not convert the model: {why}"),
            Error::Meta(why) => write!(f, "VRM information is missing: {why}"),
        }
    }
}

/// Share of the shadow color that skin keeps without light in a GLB. A little under 1, to stand in for the rims that the MatCap darkens
const KEPT: f32 = 0.92;
/// Red added to the part that light brings. That part lacks the red of the shadow color, so light stronger than usual would turn skin greenish
const WARM: f32 = 0.035;

/// Makes a GLB (glTF 2.0) with bones, weights, expressions and images.
///
/// `copyright` is the copyright or terms of use notice written to `asset.copyright`. `None` writes nothing.
///
/// glTF has no standard for a skin picture looked up by surface direction (MatCap) or for a shadow color. The shadow color of the skin is written as light that the skin gives off,
/// and only the rest up to the front color is left to the light of the program that loads it. Fully lit skin has the front color, and shadows turn to the skin's shadow color, not gray.
/// To draw the original skin, use [`matcap_files`], given separately, and the per-point value `_SHADE` ([`Model::shade`])
pub fn glb(model: &Model, copyright: Option<&str>, options: &Options) -> Result<Vec<u8>, Error> {
    let (mut file, _) = parts::build(model, true)?;
    let colour = Colour::new(model)?;
    let kept: Rgb = std::array::from_fn(|k| KEPT * linear(model.look.skin.shadow[k]) * colour.front[k]);
    let mut lit: Rgb = std::array::from_fn(|k| colour.front[k] - kept[k]);
    lit[0] = (lit[0] + WARM).min(1.0);
    let full: Rgb = std::array::from_fn(|k| kept[k] + lit[k]);
    // The nose highlight is only in the part that light brings, so it fades out in shadow
    let head_lit = file.image("colour_head_lit", colour.head(model, lit, full)?);
    let head = file.image("colour_head", paint::head_picture(model)?);
    let normals = [0, 1].map(|k| file.image(["normal_body", "normal_head"][k], model.look.normal_maps[k].png.to_vec()));
    let inner = options.inner.then(|| file.image("colour_inner", model.look.colours[0].png.to_vec()));
    for (skin, normal) in [Skin::Body, Skin::Head].into_iter().zip(normals) {
        let mut surface = json!({ "metallicFactor": 0, "roughnessFactor": 1 });
        let picture = match skin {
            Skin::Head => {
                surface["baseColorTexture"] = json!({ "index": head_lit });
                Some(head)
            }
            Skin::Body => {
                surface["baseColorFactor"] = json!([lit[0], lit[1], lit[2], 1]);
                if let Some(inner) = inner {
                    surface["baseColorTexture"] = json!({ "index": inner });
                }
                inner
            }
        };
        let mut material = json!({
            "name": skin.name(), "pbrMetallicRoughness": surface, "normalTexture": { "index": normal }, "emissiveFactor": kept,
            // No reflection. Otherwise light from all around lays a white haze over the skin
            "extensions": { "KHR_materials_specular": { "specularFactor": 0 } }
        });
        if let Some(picture) = picture {
            material["emissiveTexture"] = json!({ "index": picture });
        }
        file.material(material);
    }
    let features = file.image("colour_features", model.look.colours[2].png.to_vec());
    file.material(json!({
        "name": "features", "doubleSided": true, "extensions": { "KHR_materials_unlit": {} },
        "pbrMetallicRoughness": { "baseColorTexture": { "index": features }, "metallicFactor": 0, "roughnessFactor": 1 }
    }));
    file.extension("KHR_materials_unlit", None);
    file.extension("KHR_materials_specular", None);
    Ok(file.finish(copyright))
}

/// Makes a VRM 1.0. Gives bones and expressions their VRM names, and adds gaze and anime-style materials (MToon)
pub fn vrm1(model: &Model, meta: &Meta, options: &Options) -> Result<Vec<u8>, Error> {
    vrm::write(model, meta, options)
}

/// A name and its contents. What does not fit in the GLB, for those who draw the original skin themselves
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct File {
    pub name: &'static str,
    pub bytes: Vec<u8>,
}

/// Skin settings that do not fit in the GLB: the skin picture looked up by surface direction `matcap.png`, the nose highlight share `light_head.png`, and numbers such as shadow colors `skin.json` (colors are sRGB, 0 to 1)
pub fn matcap_files(model: &Model) -> Vec<File> {
    let (look, s) = (&model.look, &model.look.skin);
    let numbers = json!({
        "shadow": s.shadow, "border": s.border, "blur": s.blur, "band": s.band, "band_range": s.band_range,
        "shadow2": s.shadow2, "border2": s.border2, "blur2": s.blur2, "light_colour": look.light_colour,
    });
    vec![
        File { name: "matcap.png", bytes: s.matcap.png.to_vec() },
        File { name: "light_head.png", bytes: look.light.png.to_vec() },
        File { name: "skin.json", bytes: numbers.to_string().into_bytes() },
    ]
}
