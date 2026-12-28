//! Converts a small made-up model and reads it back to check. No data file needed

use body_convert::{glb, matcap_files, vrm1, Commercial, Credit, Error, Meta, Modification, Options, Permission, Who};
use body_gen::capi::{body_gen_table, Built};
use body_gen::{Bone, Expression, Image, Look, Model, Params, Part, Picture, Skin, Twist};
use serde_json::{json, Value};

fn png(side: u32, colour: png::ColorType, pixel: &[u8]) -> Image {
    let mut out = Vec::new();
    let mut e = png::Encoder::new(&mut out, side, side);
    e.set_color(colour);
    e.write_header().unwrap().write_image_data(&pixel.repeat((side * side) as usize)).unwrap();
    Image { png: out.into(), width: side, height: side }
}

/// Helper bone that copies the twist of `leftHand`
const TWIST: &str = "leftLowerArmTwist1";
/// Bones that undo all and half of the twist of `rightUpperArm`
const SWINGS: [&str; 2] = ["rightUpperArmSwing1", "rightUpperArmSwing2"];
const BONES: [(&str, Option<usize>); 19] = [
    ("hips", None),
    ("spine", Some(0)),
    ("head", Some(1)),
    ("leftUpperLeg", Some(0)),
    ("leftLowerLeg", Some(3)),
    ("leftFoot", Some(4)),
    ("rightUpperLeg", Some(0)),
    ("rightLowerLeg", Some(6)),
    ("rightFoot", Some(7)),
    ("leftUpperArm", Some(1)),
    ("leftLowerArm", Some(9)),
    ("leftHand", Some(10)),
    ("rightUpperArm", Some(1)),
    ("rightLowerArm", Some(12)),
    ("rightHand", Some(13)),
    ("jaw", Some(2)),
    (TWIST, Some(10)),
    (SWINGS[0], Some(12)),
    (SWINGS[1], Some(12)),
];

/// One square each for body, head, white and iris
fn model() -> Model {
    let square = |x: f32, y: f32, z: f32, r: f32| [[x - r, y - r, z], [x + r, y - r, z], [x + r, y + r, z], [x - r, y + r, z]];
    // One head square on each side
    let points = [square(0.0, 1.0, 0.0, 0.3), square(0.05, 1.5, 0.0, 0.05), square(-0.05, 1.5, 0.0, 0.05), square(0.0, 1.5, 0.01, 0.04), square(0.0, 1.5, 0.0105, 0.01)].concat();
    let n = points.len();
    let part = |name: &str, picture, triangles| Part { name: name.into(), picture, triangles };
    let grey = |v| png(4, png::ColorType::Rgb, &[v; 3]);
    Model {
        normals: vec![[0.0, 0.0, 1.0]; n],
        shade: vec![[0.0, 0.0, 1.0, 0.0]; n],
        tangents: vec![[1.0, 0.0, 0.0, 1.0]; n],
        uv: (0..n).map(|i| [0.25, i as f32 / n as f32]).collect(),
        triangles: (0..n as u32 / 4).flat_map(|k| [[4 * k, 4 * k + 1, 4 * k + 2], [4 * k, 4 * k + 2, 4 * k + 3]]).collect(),
        parts: vec![part("body", Picture::Body, 0..2), part("head", Picture::Head, 2..6), part("white", Picture::Features, 6..8), part("iris", Picture::Features, 8..10)],
        bones: BONES.iter().enumerate().map(|(i, &(name, parent))| {
            // Bones undoing the upper arm twist sit where the upper arm is. The right arm is on the negative x side
            let (at, twist) = match name {
                TWIST => (i, Some(Twist { of: 11, share: 0.5 })),
                _ if name == SWINGS[0] => (12, Some(Twist { of: 12, share: -1.0 })),
                _ if name == SWINGS[1] => (12, Some(Twist { of: 12, share: -0.5 })),
                _ => (i, None),
            };
            Bone { name: name.into(), parent, place: [if at == 12 { -0.1 } else { 0.01 * at as f32 }, 1.0 + 0.1 * at as f32, 0.0], twist }
        }).collect(),
        bone_index: vec![[2, 5, 0, 0]; n],
        bone_weight: vec![[1.0, 0.0, 0.0, 0.0]; n],
        expressions: vec![
            Expression { name: "blink".into(), points: vec![5, 6, 8, 11], moves: vec![[0.0, 0.0, 0.05]; 4] },
            Expression { name: "smile".into(), points: vec![5], moves: vec![[0.0, 0.01, 0.0]] },
        ],
        look: Look {
            colours: [grey(255), grey(200), grey(100)],
            normal_maps: [grey(128), grey(128), grey(128)],
            light: png(4, png::ColorType::Grayscale, &[0]),
            light_colour: [1.0; 3],
            skin: Skin { shadow: [0.9; 3], border: 0.5, blur: 0.1, band: [1.0, 0.4, 0.0], band_range: 0.1, shadow2: [0.8; 3], border2: 0.15, blur2: 0.3, matcap: grey(240) },
        },
        params: Params::standard(),
        points,
    }
}

fn meta() -> Meta {
    let permission = Permission {
        avatar: Who::Everyone,
        violent: false,
        sexual: false,
        commercial: Commercial::Corporation,
        political_or_religious: false,
        antisocial_or_hate: false,
        credit: Credit::Unnecessary,
        redistribution: true,
        modification: Modification::AllowRedistribution,
    };
    Meta::new("名前", ["作者"], permission)
}

struct Read {
    json: Value,
    bytes: Vec<u8>,
}

fn read(file: &[u8]) -> Read {
    let size = |at: usize| u32::from_le_bytes(file[at..at + 4].try_into().unwrap()) as usize;
    assert_eq!((&file[..4], size(8)), (&b"glTF"[..], file.len()));
    Read { json: serde_json::from_slice(&file[20..20 + size(12)]).unwrap(), bytes: file[28 + size(12)..].to_vec() }
}

impl Read {
    fn view(&self, k: &Value) -> &[u8] {
        let v = &self.json["bufferViews"][k.as_u64().unwrap() as usize];
        let at = v["byteOffset"].as_u64().unwrap() as usize;
        &self.bytes[at..at + v["byteLength"].as_u64().unwrap() as usize]
    }

    fn places(&self, accessor: &Value) -> Vec<[f32; 3]> {
        let a = &self.json["accessors"][accessor.as_u64().unwrap() as usize];
        let rows = |k: &Value| -> Vec<[f32; 3]> { self.view(k).chunks(12).map(|r| std::array::from_fn(|c| f32::from_le_bytes(r[4 * c..4 * c + 4].try_into().unwrap()))).collect() };
        let mut out = if a["bufferView"].is_null() { vec![[0.0; 3]; a["count"].as_u64().unwrap() as usize] } else { rows(&a["bufferView"]) };
        if let Some(s) = a.get("sparse") {
            let at = self.view(&s["indices"]["bufferView"]).chunks(2).map(|b| u16::from_le_bytes([b[0], b[1]]) as usize);
            at.zip(rows(&s["values"]["bufferView"])).for_each(|(i, v)| out[i] = v);
        }
        out
    }

    fn face(&self) -> &Value {
        &self.json["meshes"][1]
    }

    fn target(&self, name: &str) -> usize {
        self.face()["extras"]["targetNames"].as_array().unwrap().iter().position(|n| n == name).unwrap()
    }
}

#[test]
fn the_form_comes_back_unchanged() {
    let (m, r) = (model(), read(&glb(&model(), None, &Options::default()).unwrap()));
    let body = &r.json["meshes"][0]["primitives"][0];
    assert_eq!(r.places(&body["attributes"]["POSITION"]), m.points[..4]);
    let head = &r.face()["primitives"][0];
    assert_eq!(r.places(&head["attributes"]["POSITION"]), m.points[4..12]);
    // Zero-weight bone indices are 0
    let joints = &r.json["accessors"][head["attributes"]["JOINTS_0"].as_u64().unwrap() as usize]["bufferView"];
    assert_eq!(&r.view(joints)[..4], [2, 0, 0, 0]);
    // Image coordinates have 0 at the top
    let uv = &r.json["accessors"][body["attributes"]["TEXCOORD_0"].as_u64().unwrap() as usize]["bufferView"];
    assert_eq!(f32::from_le_bytes(r.view(uv)[4..8].try_into().unwrap()), 1.0);
    // Summing offsets from parents gives the original bone place
    let mut place = [0.0; 3];
    for i in [0, 1, 2, 15] {
        (0..3).for_each(|c| place[c] += r.json["nodes"][i]["translation"][c].as_f64().unwrap());
    }
    assert!((0..3).all(|c| (place[c] as f32 - m.bones[15].place[c]).abs() < 1e-6));
}

#[test]
fn only_glb_has_tangents() {
    // three-vrm 3.7.0 cannot draw MToon skin with tangents
    let has = |bytes: Vec<u8>| read(&bytes).json["meshes"].as_array().unwrap().iter().map(|m| !m["primitives"][0]["attributes"]["TANGENT"].is_null()).collect::<Vec<_>>();
    assert_eq!(has(glb(&model(), None, &Options::default()).unwrap()), [true, true]);
    assert_eq!(has(vrm1(&model(), &meta(), &Options::default()).unwrap()), [false, false]);
}

#[test]
fn a_blink_is_divided_into_left_and_right() {
    let r = read(&glb(&model(), None, &Options::default()).unwrap());
    let moved = |name: &str| r.places(&r.face()["primitives"][0]["targets"][r.target(name)]["POSITION"]).iter().map(|d| d[2] > 0.0).collect::<Vec<_>>();
    assert_eq!(moved("blinkLeft"), [false, true, true, false, false, false, false, false]);
    assert_eq!(moved("blinkRight"), [false, false, false, false, true, false, false, true]);
    // If the surface tilts, so does the normal
    let turns = r.places(&r.face()["primitives"][0]["targets"][r.target("blinkLeft")]["NORMAL"]);
    assert!(turns[1][0] < -0.1 && turns[4] == [0.0; 3]);
}

#[test]
fn the_gaze_moves_only_the_iris_and_keeps_it_before_the_white() {
    let r = read(&glb(&model(), None, &Options::default()).unwrap());
    let moves = r.places(&r.face()["primitives"][1]["targets"][r.target("lookLeft")]["POSITION"]);
    assert_eq!(moves[..4], [[0.0; 3]; 4]);
    assert!(moves[4..].iter().all(|d| (d[0] - 0.003).abs() < 1e-7 && d[1] == 0.0 && d[2].abs() < 1e-6));
}

#[test]
fn looking_up_leaves_the_lower_edge_of_the_iris_under_the_lid() {
    // The iris bottom is cut straight, so lifting it shows the cut. Keep the bottom and move only the upper part
    let r = read(&glb(&model(), None, &Options::default()).unwrap());
    let up = |name: &str| r.places(&r.face()["primitives"][1]["targets"][r.target(name)]["POSITION"])[4..].iter().map(|d| d[1]).collect::<Vec<_>>();
    let near = |moved: Vec<f32>, to: [f32; 4]| moved.iter().zip(to).all(|(a, b)| (a - b).abs() < 1e-7);
    assert!(near(up("lookUp"), [0.0, 0.0, 0.003, 0.003]), "{:?}", up("lookUp"));
    // Looking down, the whole iris moves down
    assert!(near(up("lookDown"), [-0.002; 4]));
}

#[test]
fn without_the_inner_its_picture_is_left_out() {
    let names = |file: Vec<u8>| read(&file).json["images"].as_array().unwrap().iter().map(|i| i["name"].as_str().unwrap().to_owned()).collect::<Vec<_>>();
    for inner in [true, false] {
        let options = Options { inner };
        assert_eq!(names(glb(&model(), None, &options).unwrap()).contains(&"colour_inner".to_owned()), inner);
        assert_eq!(names(vrm1(&model(), &meta(), &options).unwrap()).contains(&"colour_inner".to_owned()), inner);
    }
    let vrm = read(&vrm1(&model(), &meta(), &Options { inner: false }).unwrap()).json;
    let body = &vrm["materials"][0];
    assert_eq!(body["name"], "skin_body");
    assert!(body["pbrMetallicRoughness"]["baseColorTexture"].is_null());
    assert!(["shadeMultiplyTexture", "rimMultiplyTexture"].iter().all(|k| body["extensions"]["VRMC_materials_mtoon"][k].is_null()));
}

/// The other movements of the eyes are divided too. In VRM each can be called for both eyes and for one, and the ones that move the lids stop the blink
#[test]
fn every_movement_of_the_eyes_can_be_used_on_one_side() {
    let mut m = model();
    m.expressions.extend(["half", "shrink"].map(|name| Expression { name: name.into(), points: vec![5, 6, 8, 11], moves: vec![[0.0, 0.0, 0.01]; 4] }));
    let r = read(&vrm1(&m, &meta(), &Options::default()).unwrap());
    let custom = r.json["extensions"]["VRMC_vrm"]["expressions"]["custom"].as_object().unwrap();
    assert_eq!(custom.keys().collect::<Vec<_>>(), ["half", "halfLeft", "halfRight", "shrink", "shrinkLeft", "shrinkRight", "smile"]);
    let binds = |name: &str| custom[name]["morphTargetBinds"].as_array().unwrap().iter().map(|b| b["index"].as_u64().unwrap() as usize).collect::<Vec<_>>();
    assert_eq!((binds("half"), binds("halfRight")), (vec![r.target("halfLeft"), r.target("halfRight")], vec![r.target("halfRight")]));
    assert!(custom.iter().all(|(name, e)| e.get("overrideBlink").is_some() == name.starts_with("half")));
}

#[test]
fn vrm_has_bones_expressions_and_conditions() {
    let r = read(&vrm1(&model(), &meta(), &Options::default()).unwrap());
    let vrm = &r.json["extensions"]["VRMC_vrm"];
    assert_eq!(vrm["humanoid"]["humanBones"]["rightHand"], json!({ "node": 14 }));
    assert_eq!((&vrm["meta"]["commercialUsage"], &vrm["meta"]["modification"]), (&json!("corporation"), &json!("allowModificationRedistribution")));
    let preset = &vrm["expressions"]["preset"];
    let binds = |name: &str| preset[name]["morphTargetBinds"].as_array().unwrap().iter().map(|b| b["index"].as_u64().unwrap() as usize).collect::<Vec<_>>();
    assert_eq!(binds("blink"), [r.target("blinkLeft"), r.target("blinkRight")]);
    assert_eq!(binds("lookUp"), [r.target("lookUp")]);
    // Expressions lacking movements are left out. Leftover movements become custom expressions
    assert!(preset["happy"].is_null() && preset["aa"].is_null());
    assert_eq!(vrm["expressions"]["custom"].as_object().unwrap().keys().collect::<Vec<_>>(), ["smile"]);
    // Helper bones are not humanoid bones; the copied twist is written
    let node = &r.json["nodes"][16];
    assert!(node["name"] == TWIST && vrm["humanoid"]["humanBones"].get(TWIST).is_none());
    let roll = json!({ "source": 11, "rollAxis": "X", "weight": 0.5 });
    assert_eq!(node["extensions"], json!({ "VRMC_node_constraint": { "specVersion": "1.0", "constraint": { "roll": roll } } }));
    assert!(r.json["extensionsUsed"].as_array().unwrap().contains(&json!("VRMC_node_constraint")));
    let plain = read(&glb(&model(), None, &Options::default()).unwrap()).json;
    assert_eq!((&plain["nodes"][16]["extras"], plain["nodes"][16].get("extensions")), (&json!({ "twist": roll }), None));
    // In VRM, a twist-undoing bone moves outside the upper arm and aims at a side marker on it. In GLB it stays on the upper arm
    let nodes = |json: &Value, i: usize| json["nodes"][i].clone();
    let (whole, half, aim) = (nodes(&r.json, 17), nodes(&r.json, 18), nodes(&r.json, 19));
    let children = |json: &Value, i: usize| json["nodes"][i]["children"].as_array().cloned().unwrap_or_default();
    assert_eq!((aim["name"].as_str().unwrap(), &aim["translation"][1]), ("rightUpperArmAim", &json!(0)));
    assert!(aim["translation"][0].as_f64().unwrap() < 0.0 && vrm["humanoid"]["humanBones"].get(SWINGS[0]).is_none());
    assert_eq!(whole["extensions"]["VRMC_node_constraint"]["constraint"], json!({ "aim": { "source": 19, "aimAxis": "NegativeX", "weight": 1.0 } }));
    assert_eq!(half["extensions"]["VRMC_node_constraint"]["constraint"], json!({ "roll": { "source": 12, "rollAxis": "X", "weight": 0.5 } }));
    assert_eq!((children(&r.json, 1), children(&r.json, 12), children(&r.json, 17)), (vec![json!(2), json!(9), json!(12), json!(17)], vec![json!(13), json!(19)], vec![json!(18)]));
    assert_eq!((half["translation"].clone(), children(&plain, 12)), (json!([0.0, 0.0, 0.0]), vec![json!(13), json!(17), json!(18)]));
    assert_eq!(plain["nodes"][17]["extras"]["twist"]["weight"], -1.0);
    let node = preset["blink"]["morphTargetBinds"][0]["node"].as_u64().unwrap() as usize;
    assert_eq!(r.json["nodes"][node]["name"], "face");
    let mut without = model();
    without.bones[14].name = "x".into();
    assert!(matches!(vrm1(&without, &meta(), &Options::default()), Err(Error::Model(why)) if why.contains("rightHand")));
}

/// Adds the forearm too: bones undoing all and half of the twist, and one below copying half the hand twist. Listed after the right upper arm bones
fn with_forearm() -> Model {
    let mut m = model();
    let place = m.bones[10].place;
    for (name, parent, of, share) in [("leftLowerArmSwing1", 10, 10, -1.0), ("leftLowerArmSwing2", 10, 10, -0.5), ("leftLowerArmTwist2", 20, 11, 0.5)] {
        m.bones.push(Bone { name: name.into(), parent: Some(parent), place, twist: Some(Twist { of, share }) });
    }
    m
}

#[test]
fn two_twists_at_one_place_are_a_chain_and_every_swing_looks_at_its_own_aim() {
    let vrm = read(&vrm1(&with_forearm(), &meta(), &Options::default()).unwrap()).json;
    let node = |i: usize| &vrm["nodes"][i];
    let constraint = |i: usize| &node(i)["extensions"]["VRMC_node_constraint"]["constraint"];
    for (swing, name, axis) in [(17, "rightUpperArmAim", "NegativeX"), (19, "leftLowerArmAim", "PositiveX")] {
        let aim = &constraint(swing)["aim"];
        assert_eq!((&node(aim["source"].as_u64().unwrap() as usize)["name"], &aim["aimAxis"]), (&json!(name), &json!(axis)));
    }
    assert_eq!((&node(19)["children"], &node(20)["children"]), (&json!([20]), &json!([21])));
    assert_eq!((&constraint(20)["roll"]["weight"], &constraint(21)["roll"]), (&json!(0.5), &json!({ "source": 11, "rollAxis": "X", "weight": 0.5 })));
    // Cannot attach under another arm's twist-undoing bone
    let mut wrong = with_forearm();
    wrong.bones[21].parent = Some(17);
    assert!(glb(&wrong, None, &Options::default()).is_err());
}

/// An image whose header alone says 1,000,000 x 1,000,000
fn huge() -> Image {
    let mut png = png(4, png::ColorType::Rgb, &[0; 3]).png.to_vec();
    png[16..24].copy_from_slice(&[0, 15, 66, 64, 0, 15, 66, 64]);
    let sum = png[12..29].iter().fold(u32::MAX, |c, b| (0..8).fold(c ^ u32::from(*b), |c, _| if c & 1 == 1 { 0xedb8_8320 ^ (c >> 1) } else { c >> 1 }));
    png[29..33].copy_from_slice(&(!sum).to_be_bytes());
    Image { png: png.into(), width: 4, height: 4 }
}

#[test]
fn a_broken_model_is_an_error() {
    let breaks: [fn(&mut Model); 20] = [
        |m| m.triangles[0][0] = 99,
        |m| m.bone_index[0][3] = 99,
        |m| m.bones[0].parent = Some(3),
        |m| m.expressions[0].points[0] = 99,
        |m| m.uv.truncate(1),
        |m| m.parts.truncate(1),
        |m| m.points[0][0] = 1000.0,
        |m| m.bones[1].place[2] = f32::NAN,
        |m| m.bones[16].twist = Some(Twist { of: 11, share: 1.5 }),
        |m| m.bones[16].twist = Some(Twist { of: 2, share: 0.5 }),
        |m| m.bones[18].twist = Some(Twist { of: 12, share: -1.5 }),
        |m| m.bones[18].twist = Some(Twist { of: 9, share: -0.5 }),
        |m| m.bones[17].twist = None,
        |m| m.bones.swap(17, 18),
        |m| m.normals[0][0] = f32::NAN,
        |m| m.shade[0][3] = 1.5,
        |m| m.look.skin.border = f32::NAN,
        |m| m.look.normal_maps[1].png = vec![1, 2, 3].into(),
        |m| m.look.colours[0] = huge(),
        |m| m.look.light = Image { png: vec![1, 2, 3].into(), width: 4, height: 4 },
    ];
    for (k, change) in breaks.iter().enumerate() {
        let mut m = model();
        change(&mut m);
        assert!(matches!(glb(&m, None, &Options::default()), Err(Error::Model(_))), "{k}");
        assert!(matches!(vrm1(&m, &meta(), &Options::default()), Err(Error::Model(_))), "{k}");
    }
}

/// Without light the GLB skin keeps a reddish shadow color, and full light brings it up to the front color, on head and body alike
#[test]
fn glb_skin_goes_from_the_shadow_colour_to_the_front_colour() {
    let mut m = model();
    m.look.skin.matcap = png(16, png::ColorType::Rgb, &[250, 244, 240]);
    m.look.skin.shadow = [0.945, 0.855, 0.85];
    let json = read(&glb(&m, None, &Options::default()).unwrap()).json;
    let linear = |v: f64| ((v + 0.055) / 1.055).powf(2.4);
    let front = [250.0, 244.0, 240.0].map(|v| linear(v / 255.0));
    let (body, head) = (&json["materials"][0], &json["materials"][1]);
    for k in 0..3 {
        let (kept, lit) = (body["emissiveFactor"][k].as_f64().unwrap(), body["pbrMetallicRoughness"]["baseColorFactor"][k].as_f64().unwrap());
        assert!((kept + lit - front[k]).abs() < 0.04 && lit > 0.1 && kept > 0.5 * front[k], "{k} {kept} {lit}");
    }
    let kept = |m: &Value| [0, 1, 2].map(|k| m["emissiveFactor"][k].as_f64().unwrap());
    assert!(kept(body)[0] > kept(body)[1] && kept(body) == kept(head));
    assert_eq!(body["extensions"]["KHR_materials_specular"]["specularFactor"], 0);
}

/// Points with shadow share 1 take that direction in VRM, unchanged by expressions, with a flat normal map. GLB keeps the original normals and holds shadow directions in a separate table
#[test]
fn the_shadow_is_evened_in_the_vrm_only() {
    let mut m = model();
    for i in 0..12 {
        m.normals[i] = [0.6, 0.0, 0.8];
        m.shade[i] = [0.0, 0.0, 1.0, 1.0];
    }
    // The body and first head square cover the lower three quarters of the left half of the image. The second head square has share 0 and covers just to the right
    let square = |left: f32, right: f32| [[left, 0.0], [right, 0.0], [right, 0.75], [left, 0.75]];
    for (at, uv) in [(0, square(0.0, 0.5)), (4, square(0.0, 0.5)), (8, square(0.5, 0.75))] {
        m.uv[at..at + 4].copy_from_slice(&uv);
    }
    m.shade[8..12].fill([0.0, 0.0, 1.0, 0.0]);
    m.look.normal_maps = std::array::from_fn(|_| png(16, png::ColorType::Rgb, &[200, 90, 220]));
    let (g, v) = (read(&glb(&m, None, &Options::default()).unwrap()), read(&vrm1(&m, &meta(), &Options::default()).unwrap()));
    let normals = |r: &Read| r.places(&r.face()["primitives"][0]["attributes"]["NORMAL"]);
    let turned = |r: &Read, name: &str| r.places(&r.face()["primitives"][0]["targets"][r.target(name)]["NORMAL"]).iter().any(|d| *d != [0.0; 3]);
    assert_eq!(normals(&g), [[0.6, 0.0, 0.8]; 8]);
    assert_eq!(normals(&v), [[[0.0, 0.0, 1.0]; 4], [[0.6, 0.0, 0.8]; 4]].concat());
    // The first is on the body left, the second on the right
    assert!(turned(&g, "blinkLeft") && !turned(&v, "blinkLeft") && turned(&g, "blinkRight") && turned(&v, "blinkRight"));
    assert!(g.face()["primitives"][0]["attributes"]["_SHADE"].is_u64() && v.face()["primitives"][0]["attributes"].get("_SHADE").is_none());
    let map = |r: &Read, name: &str| {
        let image = r.json["images"].as_array().unwrap().iter().find(|i| i["name"] == name).unwrap();
        let mut reader = png::Decoder::new(std::io::Cursor::new(r.view(&image["bufferView"]).to_vec())).read_info().unwrap();
        let mut data = vec![0; reader.output_buffer_size().unwrap()];
        reader.next_frame(&mut data).unwrap();
        data.chunks(3).map(|c| [c[0], c[1], c[2]]).collect::<Vec<_>>()
    };
    for name in ["normal_body", "normal_head"] {
        assert!(map(&g, name).iter().all(|c| *c == [200, 90, 220]));
        for (i, c) in map(&v, name).iter().enumerate() {
            // 2 pixels outside the square get the same value, but not inside the neighboring triangle (share 0)
            let (x, y) = (i % 16, i / 16);
            let flat = x < 10 && y >= 2 && !(name == "normal_head" && x >= 8 && y >= 4);
            assert_eq!(*c, if flat { [128, 128, 255] } else { [200, 90, 220] }, "{name} {x} {y}");
        }
    }
}

#[test]
fn the_same_model_gives_the_same_bytes() {
    let m = model();
    assert_eq!(vrm1(&m, &meta(), &Options::default()), vrm1(&m, &meta(), &Options::default()));
    assert_eq!(matcap_files(&m).iter().map(|f| f.name).collect::<Vec<_>>(), ["matcap.png", "light_head.png", "skin.json"]);
}

#[test]
fn the_copyright_is_written_in_the_common_place() {
    let at = |file: Vec<u8>| read(&file).json["asset"].get("copyright").cloned();
    assert_eq!(at(glb(&model(), None, &Options::default()).unwrap()), None);
    assert_eq!(at(glb(&model(), Some("表示"), &Options::default()).unwrap()), Some(json!("表示")));
    assert_eq!(at(vrm1(&model(), &meta(), &Options::default()).unwrap()), None);
    let with = Meta { copyright: Some("表示".into()), ..meta() };
    assert_eq!(at(vrm1(&model(), &with, &Options::default()).unwrap()), Some(json!("表示")));
}

/// The library itself, its C tables and the GLB name and move the same things
#[test]
fn the_movements_of_the_library_are_those_of_the_glb() {
    let (m, r) = (model(), read(&glb(&model(), None, &Options::default()).unwrap()));
    let list = m.movements();
    let names: Vec<&str> = list.iter().map(|e| e.name.as_str()).collect();
    assert_eq!(r.face()["extras"]["targetNames"], json!(names));
    assert!(names.contains(&"blinkRight") && names.ends_with(&["lookLeft", "lookRight", "lookUp", "lookDown"]) && !names.contains(&"blink"));
    let (left, right) = (&list[r.target("blinkLeft")], &list[r.target("blinkRight")]);
    assert!(left.points.iter().all(|&i| m.points[i as usize][0] > 0.0) && right.points.iter().all(|&i| m.points[i as usize][0] <= 0.0));
    assert_eq!(left.points.len() + right.points.len(), m.expressions.iter().find(|e| e.name == "blink").unwrap().points.len());

    let built = Built::from(m);
    let table = |name: &std::ffi::CStr| {
        let mut rows = 0;
        let at = unsafe { body_gen_table(&built, name.as_ptr(), &mut rows) };
        assert!(!at.is_null(), "{name:?}");
        (at, rows)
    };
    let (at, _) = table(c"movement_name");
    assert_eq!(unsafe { std::ffi::CStr::from_ptr(at.cast()) }.to_str().unwrap(), names.join("\n"));
    let (at, rows) = table(c"movement_start");
    let start = unsafe { std::slice::from_raw_parts(at.cast::<u32>(), rows) };
    assert!(start.windows(2).map(|w| (w[1] - w[0]) as usize).eq(list.iter().map(|e| e.points.len())));
    let (at, rows) = table(c"movement_point");
    assert_eq!(unsafe { std::slice::from_raw_parts(at.cast::<u32>(), rows) }, list.iter().flat_map(|e| e.points.clone()).collect::<Vec<_>>());
    let (at, rows) = table(c"movement_move");
    assert_eq!(unsafe { std::slice::from_raw_parts(at.cast::<[f32; 3]>(), rows) }, list.iter().flat_map(|e| e.moves.clone()).collect::<Vec<_>>());
}
