//! The VRM 1.0 part: name and terms of use, humanoid bones, expressions, gaze and anime-style materials (MToon).

use crate::paint::{self, linear, Colour, Rgb};
use crate::parts::{self, Skin};
use crate::{Error, Options};
use body_gen::{Model, EYES};
use serde_json::{json, Map, Value};

/// Who may use it as an avatar
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Who {
    OnlyAuthor,
    /// People licensed separately
    OnlySeparatelyLicensedPerson,
    Everyone,
}

/// Commercial use
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Commercial {
    /// Only personal, non-profit use
    PersonalNonProfit,
    /// Personal use may be for profit
    PersonalProfit,
    /// Corporations may too
    Corporation,
}

/// Credit to the author
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Credit {
    Required,
    Unnecessary,
}

/// Modification
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Modification {
    Prohibited,
    Allow,
    /// Modified versions may also be redistributed
    AllowRedistribution,
}

/// Terms of use: every VRM 1.0 item. There are no defaults, so the library decides nothing on its own
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Permission {
    pub avatar: Who,
    /// Excessively violent content
    pub violent: bool,
    /// Excessively sexual content
    pub sexual: bool,
    pub commercial: Commercial,
    /// Political or religious use
    pub political_or_religious: bool,
    /// Antisocial or hateful use
    pub antisocial_or_hate: bool,
    pub credit: Credit,
    /// Redistribution
    pub redistribution: bool,
    pub modification: Modification,
}

/// Model information written to the VRM
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Meta {
    pub name: String,
    /// One or more
    pub authors: Vec<String>,
    pub permission: Permission,
    /// The rest is optional
    pub version: Option<String>,
    /// Copyright notice. Also written to the common glTF field `asset.copyright`
    pub copyright: Option<String>,
    pub contact: Option<String>,
    pub references: Vec<String>,
    pub third_party_licenses: Option<String>,
    pub other_license_url: Option<String>,
}

impl Meta {
    pub fn new<A: Into<String>>(name: impl Into<String>, authors: impl IntoIterator<Item = A>, permission: Permission) -> Self {
        Meta {
            name: name.into(),
            authors: authors.into_iter().map(Into::into).collect(),
            permission,
            version: None,
            copyright: None,
            contact: None,
            references: Vec::new(),
            third_party_licenses: None,
            other_license_url: None,
        }
    }

    fn json(&self) -> Result<Value, Error> {
        if self.name.trim().is_empty() {
            return Err(Error::Meta("The model name is empty".into()));
        }
        if self.authors.is_empty() || self.authors.iter().any(|a| a.trim().is_empty()) {
            return Err(Error::Meta("Give at least one author, with non-empty names".into()));
        }
        let p = &self.permission;
        let mut meta = json!({
            "name": self.name, "authors": self.authors, "licenseUrl": "https://vrm.dev/licenses/1.0/",
            "avatarPermission": match p.avatar {
                Who::OnlyAuthor => "onlyAuthor",
                Who::OnlySeparatelyLicensedPerson => "onlySeparatelyLicensedPerson",
                Who::Everyone => "everyone",
            },
            "allowExcessivelyViolentUsage": p.violent, "allowExcessivelySexualUsage": p.sexual,
            "commercialUsage": match p.commercial {
                Commercial::PersonalNonProfit => "personalNonProfit",
                Commercial::PersonalProfit => "personalProfit",
                Commercial::Corporation => "corporation",
            },
            "allowPoliticalOrReligiousUsage": p.political_or_religious, "allowAntisocialOrHateUsage": p.antisocial_or_hate,
            "creditNotation": match p.credit { Credit::Required => "required", Credit::Unnecessary => "unnecessary" },
            "allowRedistribution": p.redistribution,
            "modification": match p.modification {
                Modification::Prohibited => "prohibited",
                Modification::Allow => "allowModification",
                Modification::AllowRedistribution => "allowModificationRedistribution",
            },
        });
        for (key, value) in [
            ("version", &self.version),
            ("copyrightInformation", &self.copyright),
            ("contactInformation", &self.contact),
            ("thirdPartyLicenses", &self.third_party_licenses),
            ("otherLicenseUrl", &self.other_license_url),
        ] {
            if let Some(value) = value {
                meta[key] = json!(value);
            }
        }
        if !self.references.is_empty() {
            meta["references"] = json!(self.references);
        }
        Ok(meta)
    }
}

/// One VRM expression: the movements and strengths it uses, and what it blocks while active
struct Preset {
    name: &'static str,
    of: &'static [(&'static str, f32)],
    stops: &'static [&'static str],
}

const fn preset(name: &'static str, of: &'static [(&'static str, f32)]) -> Preset {
    Preset { name, of, stops: &[] }
}

/// Expressions with names fixed by VRM. The emotions and surprise combine the eye, brow and mouth movements of this model
const PRESETS: [Preset; 17] = [
    // Smiles with eyes closed, so blink and gaze are blocked. The mouth smiles too, so mouth movement is weakened
    Preset { name: "happy", of: &[("joyLeft", 1.0), ("joyRight", 1.0), ("soft", 1.0), ("smile", 1.0)], stops: &["overrideBlink", "overrideLookAt", "overrideMouth"] },
    // Lids already lowered would close too far with a blink on top
    Preset { name: "angry", of: &[("glareLeft", 1.0), ("glareRight", 1.0), ("frown", 1.0)], stops: &["overrideBlink"] },
    Preset { name: "sad", of: &[("droopLeft", 1.0), ("droopRight", 1.0), ("worry", 1.0)], stops: &["overrideBlink"] },
    Preset { name: "relaxed", of: &[("soft", 1.0), ("smile", 0.5)], stops: &["overrideMouth"] },
    // Blinking while wide-eyed would not close the eyes fully
    Preset { name: "surprised", of: &[("wideLeft", 1.0), ("wideRight", 1.0), ("raise", 1.0)], stops: &["overrideBlink"] },
    preset("aa", &[("a", 1.0)]),
    preset("ih", &[("i", 1.0)]),
    preset("ou", &[("u", 1.0)]),
    preset("ee", &[("e", 1.0)]),
    preset("oh", &[("o", 1.0)]),
    preset("blink", &[("blinkLeft", 1.0), ("blinkRight", 1.0)]),
    preset("blinkLeft", &[("blinkLeft", 1.0)]),
    preset("blinkRight", &[("blinkRight", 1.0)]),
    preset("lookUp", &[("lookUp", 1.0)]),
    preset("lookDown", &[("lookDown", 1.0)]),
    preset("lookLeft", &[("lookLeft", 1.0)]),
    preset("lookRight", &[("lookRight", 1.0)]),
];
/// Angles (degrees) at which the gaze reaches its limit: horizontal and vertical
const TURN: [f32; 2] = [30.0, 20.0];

pub(crate) fn write(model: &Model, meta: &Meta, options: &Options) -> Result<Vec<u8>, Error> {
    let copyright = meta.copyright.as_deref();
    let meta = meta.json()?;
    // No tangents: three-vrm 3.7.0 cannot draw MToon with both tangents and a normal map. Without them, the reader builds them from the UVs
    parts::check(model)?;
    // MToon uses the same normal for shadow and MatCap. To keep shadows from breaking into patches, the normals are moved toward the shadow direction
    let model = &paint::softened(model)?;
    let (mut file, places) = parts::build(model, false)?;

    let bones: Map<String, Value> = model.bones.iter().enumerate().filter(|(_, b)| b.twist.is_none()).map(|(i, b)| (b.name.clone(), json!({ "node": i }))).collect();
    if let Some(needed) = REQUIRED.iter().find(|b| !bones.contains_key(**b)) {
        return Err(Error::Model(format!("Bone {needed}, required by VRM, is missing")));
    }

    let bind = |name: &str, weight: f32| {
        let index = places.movements.iter().position(|m| m == name)?;
        Some(json!({ "node": places.face, "index": index, "weight": weight }))
    };
    let mut preset = Map::new();
    for p in &PRESETS {
        let binds: Vec<Value> = p.of.iter().filter_map(|&(name, weight)| bind(name, weight)).collect();
        // An expression missing a source movement would be a different face, so it is left out
        if binds.len() < p.of.len() {
            continue;
        }
        let mut value = json!({ "morphTargetBinds": binds });
        for stop in p.stops {
            value[*stop] = json!("blend");
        }
        preset.insert(p.name.to_owned(), value);
    }
    // Movements that alone make up a fixed-name expression are already included
    let alone = |name: &str| PRESETS.iter().any(|p| matches!(p.of, [(only, _)] if *only == name));
    let one = |name: &str| Some(json!({ "morphTargetBinds": [bind(name, 1.0)?] }));
    let mut custom: Map<String, Value> = places.movements.iter().filter(|m| !alone(m)).filter_map(|m| Some((m.clone(), one(m)?))).collect();
    for eye in EYES.iter().filter(|e| **e != "blink") {
        let sides = ["Left", "Right"].map(|side| format!("{eye}{side}"));
        if let (Some(left), Some(right)) = (bind(&sides[0], 1.0), bind(&sides[1], 1.0)) {
            custom.insert((*eye).to_owned(), json!({ "morphTargetBinds": [left, right] }));
            // Blinking on top of another movement of the lids would close the eye too far or not fully. The iris alone does not matter
            if *eye != "shrink" {
                for name in [*eye, &sides[0], &sides[1]] {
                    custom[name]["overrideBlink"] = json!("blend");
                }
            }
        }
    }

    let mut vrm = json!({
        "specVersion": "1.0", "meta": meta, "humanoid": { "humanBones": bones },
        "expressions": { "preset": preset, "custom": custom },
    });
    if let Some(eyes) = eyes(model) {
        let range = |turn: f32| json!({ "inputMaxValue": turn, "outputScale": 1 });
        vrm["lookAt"] = json!({
            "type": "expression", "offsetFromHeadBone": eyes,
            "rangeMapHorizontalInner": range(TURN[0]), "rangeMapHorizontalOuter": range(TURN[0]),
            "rangeMapVerticalDown": range(TURN[1]), "rangeMapVerticalUp": range(TURN[1]),
        });
    }

    let colour = Colour::new(model)?;
    let s = &model.look.skin;
    // The part that varies with surface direction is added in shadow too. Subtract it from the base so the shadow color matches on surfaces of mean direction
    let shade: Rgb = std::array::from_fn(|k| (colour.least[k] - colour.mean[k] * (1.0 - linear(s.shadow[k]))).max(0.0));
    let rest = file.image("matcap_rest", colour.rest(s.shadow)?);
    let head_painted = file.image("colour_head_lit", colour.head(model, colour.least, colour.front)?);
    let head = file.image("colour_head", paint::head_picture(model)?);
    let normals = [0, 1].map(|k| file.image(["normal_body", "normal_head"][k], model.look.normal_maps[k].png.to_vec()));
    let inner = options.inner.then(|| file.image("colour_inner", model.look.colours[0].png.to_vec()));
    for (skin, normal) in [Skin::Body, Skin::Head].into_iter().zip(normals) {
        let mut mtoon = json!({
            "specVersion": "1.0", "shadeColorFactor": shade,
            // The original shadow switches at brightness (-1..1 mapped to 0..1) border, over a width of blur
            "shadingToonyFactor": 1.0 - s.blur, "shadingShiftFactor": 1.0 - 2.0 * s.border,
            "giEqualizationFactor": 0.9, "matcapFactor": [1, 1, 1], "matcapTexture": { "index": rest }, "rimLightingMixFactor": 1,
        });
        let (mut surface, texture) = match skin {
            Skin::Head => (json!({ "baseColorTexture": { "index": head_painted } }), Some(head)),
            Skin::Body => {
                let mut surface = json!({ "baseColorFactor": [colour.least[0], colour.least[1], colour.least[2], 1] });
                if let Some(inner) = inner {
                    surface["baseColorTexture"] = json!({ "index": inner });
                }
                (surface, inner)
            }
        };
        if let Some(texture) = texture {
            mtoon["shadeMultiplyTexture"] = json!({ "index": texture });
            mtoon["rimMultiplyTexture"] = json!({ "index": texture });
        }
        surface["metallicFactor"] = json!(0);
        surface["roughnessFactor"] = json!(1);
        file.material(json!({
            "name": skin.name(), "pbrMetallicRoughness": surface, "normalTexture": { "index": normal },
            "extensions": { "VRMC_materials_mtoon": mtoon }
        }));
    }
    let features = file.image("colour_features", model.look.colours[2].png.to_vec());
    // Same shadow color, so brightness depends only on light strength, not direction
    file.material(json!({
        "name": "features", "doubleSided": true,
        "pbrMetallicRoughness": { "baseColorTexture": { "index": features }, "metallicFactor": 0, "roughnessFactor": 1 },
        "extensions": { "VRMC_materials_mtoon": {
            "specVersion": "1.0", "shadeColorFactor": [1, 1, 1], "shadeMultiplyTexture": { "index": features }, "giEqualizationFactor": 1
        } }
    }));
    file.extension("VRMC_vrm", Some(vrm));
    file.extension("VRMC_materials_mtoon", None);
    if model.bones.iter().any(|b| b.twist.is_some()) {
        file.extension("VRMC_node_constraint", None);
    }
    Ok(file.finish(copyright))
}

/// Bones required by VRM 1.0
const REQUIRED: [&str; 15] = [
    "hips", "spine", "head", "leftUpperLeg", "leftLowerLeg", "leftFoot", "rightUpperLeg", "rightLowerLeg", "rightFoot", "leftUpperArm", "leftLowerArm", "leftHand",
    "rightUpperArm", "rightLowerArm", "rightHand",
];

/// Midpoint of the two irises, relative to the head bone
fn eyes(model: &Model) -> Option<[f32; 3]> {
    let head = model.bones.iter().find(|b| b.name == "head")?.place;
    let iris = model.parts.iter().find(|p| p.name == "iris")?;
    let points = model.triangles[iris.triangles.clone()].iter().flatten().map(|&i| model.points[i as usize]);
    let (min, max) = points.fold(([f32::MAX; 3], [f32::MIN; 3]), |(a, b), p| (std::array::from_fn(|c| a[c].min(p[c])), std::array::from_fn(|c| b[c].max(p[c]))));
    Some([0.0, (min[1] + max[1]) / 2.0 - head[1], (min[2] + max[2]) / 2.0 - head[2]])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn permission() -> Permission {
        Permission {
            avatar: Who::OnlyAuthor,
            violent: false,
            sexual: false,
            commercial: Commercial::PersonalNonProfit,
            political_or_religious: false,
            antisocial_or_hate: false,
            credit: Credit::Required,
            redistribution: false,
            modification: Modification::Prohibited,
        }
    }

    #[test]
    fn a_name_and_an_author_are_needed() {
        assert!(Meta::new("", ["a"], permission()).json().is_err());
        assert!(Meta::new("n", Vec::<String>::new(), permission()).json().is_err());
        assert!(Meta::new("n", ["a", " "], permission()).json().is_err());
        let meta = Meta::new("n", ["a"], permission()).json().unwrap();
        assert_eq!((&meta["name"], &meta["modification"]), (&json!("n"), &json!("prohibited")));
        assert!(meta.get("version").is_none());
    }
}
