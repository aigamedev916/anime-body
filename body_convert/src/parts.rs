//! Splits the model into three groups by material (body, head and mouth interior, eyes and other parts) and writes them with the bones into the container.

use crate::container::{Glb, Use};
use crate::face::{self, Movement};
use crate::{paint, Error};
use body_gen::{Bone, Model, Picture, Twist};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

/// Skin material
#[derive(Clone, Copy)]
pub(crate) enum Skin {
    Body,
    Head,
}

impl Skin {
    pub fn name(self) -> &'static str {
        match self {
            Skin::Body => "skin_body",
            Skin::Head => "skin_head",
        }
    }
}

/// Indices inside the container
pub(crate) struct Places {
    /// Node that holds the face movements
    pub face: usize,
    /// Names of the face movements
    pub movements: Vec<String>,
}

/// What one material draws. Only the points it uses are extracted
struct Piece {
    points: Vec<u32>,
    triangles: Vec<[u32; 3]>,
    parts: Vec<Value>,
}

/// Mark for unused points
const NONE: u32 = u32::MAX;

fn piece(model: &Model, picture: Picture) -> Piece {
    let mut new = vec![NONE; model.points.len()];
    let mut p = Piece { points: Vec::new(), triangles: Vec::new(), parts: Vec::new() };
    for part in model.parts.iter().filter(|part| part.picture == picture) {
        p.parts.push(json!({ "name": part.name, "first": 3 * p.triangles.len(), "count": 3 * part.triangles.len() }));
        for t in &model.triangles[part.triangles.clone()] {
            p.triangles.push(t.map(|i| {
                let to = &mut new[i as usize];
                if *to == NONE {
                    *to = p.points.len() as u32;
                    p.points.push(i);
                }
                *to
            }));
        }
    }
    p
}

/// The twist helper bone that undoes all of the twist of bone `of`. It follows only the direction of `of`
fn swing(model: &Model, of: usize) -> Option<usize> {
    model.bones.iter().position(|b| b.twist == Some(Twist { of, share: -1.0 }))
}

/// For VRM, the parent of helper bone `bone` and how to drive it. `aim` is the side marker node of each bone.
///
/// A roll constraint weight cannot be negative, so a bone that undoes the twist of its parent (upper arm or forearm) moves outside that parent. One that undoes all of it attaches to the grandparent and aims at a marker that moves with the parent (aim constraint: the rotation of the parent without the twist).
/// One that undoes only part attaches under it and copies the rest of the twist
fn constraint(model: &Model, bone: &Bone, t: Twist, aim: &BTreeMap<usize, (usize, bool)>) -> (Option<usize>, Value) {
    let roll = |weight: f32| json!({ "roll": { "source": t.of, "rollAxis": "X", "weight": weight } });
    if t.share >= 0.0 {
        return (bone.parent, roll(t.share));
    }
    if t.share > -1.0 {
        return (swing(model, t.of), roll(1.0 + t.share));
    }
    let (target, left) = aim[&t.of];
    (model.bones[t.of].parent, json!({ "aim": { "source": target, "aimAxis": if left { "PositiveX" } else { "NegativeX" }, "weight": 1.0 } }))
}

/// Whether indices and counts match. Everything is checked first so a bad model does not stop halfway
pub(crate) fn check(model: &Model) -> Result<(), Error> {
    let n = model.points.len();
    let wrong = |what: &str| Err(Error::Model(what.to_owned()));
    if [model.normals.len(), model.shade.len(), model.tangents.len(), model.uv.len(), model.bone_index.len(), model.bone_weight.len()] != [n; 6] {
        return wrong("The per-point tables differ in length");
    }
    if model.triangles.iter().flatten().any(|&i| i as usize >= n) {
        return wrong("A triangle refers to a missing point");
    }
    if model.parts.iter().any(|p| p.triangles.start > p.triangles.end || p.triangles.end > model.triangles.len()) {
        return wrong("A part refers to missing triangles");
    }
    if [Picture::Body, Picture::Head, Picture::Features].iter().any(|&k| !model.parts.iter().any(|p| p.picture == k && !p.triangles.is_empty())) {
        return wrong("The body, head, or parts such as the eyes are missing");
    }
    if model.bone_index.iter().flatten().any(|&b| usize::from(b) >= model.bones.len()) || model.bones.iter().enumerate().any(|(i, b)| b.parent.is_some_and(|p| p >= i)) {
        return wrong("Wrong bone index");
    }
    // Twist is read from non-helper bones. A copying bone has the same parent or sits under a bone that undoes that parent's twist; a bone undoing the parent's twist comes after the one undoing all of it
    let fits = |i: usize, b: &Bone, t: Twist| {
        let Some(of) = model.bones.get(t.of).filter(|of| of.twist.is_none()) else { return false };
        match t.share {
            0.0..=1.0 => of.parent == b.parent || b.parent.is_some_and(|p| p < i && of.parent.is_some() && model.bones[p].twist.is_some_and(|up| up.share < 0.0 && Some(up.of) == of.parent)),
            -1.0..0.0 => b.parent == Some(t.of) && of.parent.is_some() && swing(model, t.of).is_some_and(|s| s <= i && model.bones[s].place == b.place),
            _ => false,
        }
    };
    if model.bones.iter().enumerate().any(|(i, b)| b.twist.is_some_and(|t| !fits(i, b, t))) {
        return wrong("A twist helper bone does not match the bone it reads");
    }
    if model.expressions.iter().any(|e| e.points.len() != e.moves.len() || e.points.iter().any(|&i| i as usize >= n) || e.points.windows(2).any(|w| w[0] >= w[1])) {
        return wrong("Wrong expression points");
    }
    let number = |v: &f32| v.is_finite();
    // Positions and movements are in m. Values of another order of magnitude mean a unit mix-up
    let near = |v: &f32| v.abs() <= 10.0;
    if !(model.points.as_flattened().iter().all(near) && model.bones.iter().all(|b| b.place.iter().all(near)) && model.expressions.iter().all(|e| e.moves.as_flattened().iter().all(near))) {
        return wrong("Points, bones or expression movements contain a non-finite value or one over 10 m");
    }
    if ![model.normals.as_flattened(), model.tangents.as_flattened(), model.uv.as_flattened(), model.bone_weight.as_flattened()].iter().all(|t| t.iter().all(number)) {
        return wrong("Normals, tangents, image coordinates or weights contain a non-finite value");
    }
    if !model.shade.iter().all(|s| s[..3].iter().all(number) && (0.0..=1.0).contains(&s[3])) {
        return wrong("A shadow direction is not finite, or its share is outside 0 to 1");
    }
    let (look, s) = (&model.look, &model.look.skin);
    if ![&look.light_colour[..], &s.shadow, &s.band, &s.shadow2, &[s.border, s.blur, s.band_range, s.border2, s.blur2]].iter().all(|t| t.iter().all(|v| (0.0..=1.0).contains(v))) {
        return wrong("Skin color and shadow values must be between 0 and 1");
    }
    let images = look.colours.iter().chain(&look.normal_maps).zip(["body color", "head color", "parts color", "body normal", "head normal", "parts normal"]);
    images.chain([(&look.light, "highlight"), (&s.matcap, "matcap")]).try_for_each(|(image, name)| paint::check(image, name))
}

/// Writes the bones, shape, weights and face movements. Materials are added afterwards in the order body, head, parts. `plain` says whether to include the tables for ordinary materials (GLB): normal map directions (tangents) and shadow directions.
/// The twist copied by helper bones goes into `extras` in GLB and `VRMC_node_constraint` in VRM.
/// Without them (VRM), pass a model adjusted by [`crate::paint::softened`]
pub(crate) fn build(model: &Model, plain: bool) -> Result<(Glb, Places), Error> {
    check(model)?;
    let mut file = Glb::default();
    // Markers for reading the direction without twist: 10 cm to the side (+x or -x) of the bone, listed after the bones. Bones are slightly tilted, so the next joint cannot serve as a marker
    let mut aim = BTreeMap::new();
    if !plain {
        let swung: BTreeSet<usize> = model.bones.iter().filter_map(|b| b.twist).filter(|t| t.share == -1.0).map(|t| t.of).collect();
        aim.extend(swung.into_iter().enumerate().map(|(k, of)| (of, (model.bones.len() + k, model.bones[of].place[0] >= 0.0))));
    }
    let mut parent: Vec<Option<usize>> = model.bones.iter().map(|b| b.parent).collect();
    for (i, bone) in model.bones.iter().enumerate() {
        let mut node = json!({ "name": bone.name });
        if let Some(t) = bone.twist {
            if plain {
                node["extras"] = json!({ "twist": { "source": t.of, "rollAxis": "X", "weight": t.share } });
            } else {
                let (up, how) = constraint(model, bone, t, &aim);
                parent[i] = up;
                node["extensions"] = json!({ "VRMC_node_constraint": { "specVersion": "1.0", "constraint": how } });
            }
        }
        let from = parent[i].map_or([0.0; 3], |p| model.bones[p].place);
        node["translation"] = json!(std::array::from_fn::<f32, 3, _>(|c| bone.place[c] - from[c]));
        file.nodes.push(node);
    }
    for (&of, &(_, left)) in &aim {
        file.nodes.push(json!({ "name": format!("{}Aim", model.bones[of].name), "translation": [if left { 0.1 } else { -0.1 }, 0, 0] }));
    }
    for i in 0..model.bones.len() {
        let mut children: Vec<usize> = (0..model.bones.len()).filter(|&k| parent[k] == Some(i)).collect();
        children.extend(aim.get(&i).map(|&(target, _)| target));
        if !children.is_empty() {
            file.nodes[i]["children"] = json!(children);
        }
        if model.bones[i].parent.is_none() {
            file.roots.push(i);
        }
    }
    // Bones have no rotation, so the inverse bind pose only moves each joint back to the origin
    let mut place = vec![[0f32; 3]; model.bones.len()];
    for (i, bone) in model.bones.iter().enumerate() {
        let from = parent[i].map_or([0.0; 3], |p| place[p]);
        let step: [f32; 3] = parent[i].map_or(bone.place, |p| std::array::from_fn(|c| bone.place[c] - model.bones[p].place[c]));
        place[i] = std::array::from_fn(|c| from[c] + step[c]);
    }
    let back: Vec<[f32; 16]> = place.iter().map(|p| [1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0., -p[0], -p[1], -p[2], 1.]).collect();
    let back = file.floats(&back, None);
    file.skins.push(json!({ "joints": (0..model.bones.len()).collect::<Vec<_>>(), "inverseBindMatrices": back, "skeleton": file.roots[0] }));

    let movements = face::movements(model, !plain);
    let body = primitive(&mut file, model, Picture::Body, &[], plain);
    // Eyes and other parts are drawn unshaded, so they need no normal map or tangents
    let face = [primitive(&mut file, model, Picture::Head, &movements, plain), primitive(&mut file, model, Picture::Features, &movements, false)];
    let names: Vec<String> = movements.into_iter().map(|m| m.name).collect();
    file.meshes.push(json!({ "name": "body", "primitives": [body] }));
    file.meshes.push(json!({ "name": "face", "primitives": face, "weights": vec![0; names.len()], "extras": { "targetNames": names } }));
    let first = file.nodes.len();
    for (mesh, name) in ["body", "face"].into_iter().enumerate() {
        file.roots.push(file.nodes.len());
        file.nodes.push(json!({ "name": name, "mesh": mesh, "skin": 0 }));
    }
    Ok((file, Places { face: first + 1, movements: names }))
}

fn primitive(file: &mut Glb, model: &Model, picture: Picture, movements: &[Movement], plain: bool) -> Value {
    let p = piece(model, picture);
    let points = Some(Use::Points);
    let mut attributes = json!({
        "POSITION": file.places(&pick(&p, &model.points)),
        "NORMAL": file.floats(&pick(&p, &model.normals), points),
        "TEXCOORD_0": file.floats(&p.points.iter().map(|&i| { let [u, v] = model.uv[i as usize]; [u, 1.0 - v] }).collect::<Vec<_>>(), points),
        "JOINTS_0": file.bones(&p.points.iter().map(|&i| used(model, i)).collect::<Vec<_>>()),
        "WEIGHTS_0": file.floats(&pick(&p, &model.bone_weight), points),
    });
    if plain {
        attributes["_SHADE"] = json!(file.floats(&pick(&p, &model.shade), points));
        attributes["TANGENT"] = json!(file.floats(&pick(&p, &model.tangents), points));
    }
    let count = p.points.len();
    let mut new = vec![NONE; model.points.len()];
    for (k, &i) in p.points.iter().enumerate() {
        new[i as usize] = k as u32;
    }
    let targets: Vec<Value> = movements
        .iter()
        .map(|m| {
            let mut table = |rows: &[(u32, [f32; 3])]| {
                let mut rows: Vec<(u32, [f32; 3])> = rows.iter().map(|&(i, d)| (new[i as usize], d)).filter(|r| r.0 != NONE).collect();
                rows.sort_unstable_by_key(|r| r.0);
                let (at, rows): (Vec<u32>, Vec<[f32; 3]>) = rows.into_iter().unzip();
                file.sparse(&at, &rows, count)
            };
            json!({ "POSITION": table(&m.moves), "NORMAL": table(&m.turns) })
        })
        .collect();
    let mut value = json!({ "attributes": attributes, "indices": file.triangles(&p.triangles, count), "material": picture as usize, "extras": { "parts": p.parts } });
    if !targets.is_empty() {
        value["targets"] = json!(targets);
    }
    value
}

fn pick<T: Copy>(p: &Piece, rows: &[T]) -> Vec<T> {
    p.points.iter().map(|&i| rows[i as usize]).collect()
}

/// Indices of the bones that move a point. Zero-weight slots are 0, as the spec requires
fn used(model: &Model, i: u32) -> [u8; 4] {
    let i = i as usize;
    std::array::from_fn(|k| if model.bone_weight[i][k] > 0.0 { model.bone_index[i][k] } else { 0 })
}
