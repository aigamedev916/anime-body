//! Face movements. Adds normal changes to the movements of the model.

use body_gen::{Expression, Model, Picture, EYES};
use std::collections::HashMap;

type V3 = [f32; 3];

/// One face movement: point indices and the amounts added at strength 1
pub(crate) struct Movement {
    pub name: String,
    pub moves: Vec<(u32, V3)>,
    /// Amounts added to the normals
    pub turns: Vec<(u32, V3)>,
}

/// Changes shorter than this are not written
const SMALL: f32 = 1e-3;

/// `soft` says whether the normals were moved toward the shadow direction. There, normal changes are weakened by the same share
pub(crate) fn movements(model: &Model, soft: bool) -> Vec<Movement> {
    let skin = Surface::new(model);
    let rows = |e: &Expression| -> Vec<(u32, V3)> { e.points.iter().copied().zip(e.moves.iter().copied()).collect() };
    // The normals of an eye movement come from both eyes together, then go to the side of the point
    let whole: HashMap<&str, Vec<(u32, V3)>> = model.expressions.iter().map(|e| (e.name.as_str(), skin.turns(model, &rows(e), soft))).collect();
    model.movements().into_iter().map(|e| {
        let half = [("Left", true), ("Right", false)].into_iter().find_map(|(side, left)| Some((e.name.strip_suffix(side).filter(|name| EYES.contains(name))?, left)));
        let turns = match half {
            Some((name, left)) => whole.get(name).into_iter().flatten().copied().filter(|r| (model.points[r.0 as usize][0] > 0.0) == left).collect(),
            None => whole.get(e.name.as_str()).cloned().unwrap_or_default(),
        };
        Movement { moves: rows(&e), turns, name: e.name }
    }).collect()
}

fn sub(a: V3, b: V3) -> V3 {
    std::array::from_fn(|c| a[c] - b[c])
}

fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn unit(v: V3) -> V3 {
    let length = v.iter().map(|v| v * v).sum::<f32>().sqrt();
    if length > 0.0 { v.map(|v| v / length) } else { v }
}

/// Skin of the head and mouth interior. Points split at image seams count as one if at the same place
struct Surface {
    /// From model point index to merged point index
    one: HashMap<u32, u32>,
    triangles: Vec<[u32; 3]>,
    places: Vec<V3>,
    normals: Vec<V3>,
}

impl Surface {
    fn new(model: &Model) -> Self {
        let (mut one, mut same, mut places) = (HashMap::new(), HashMap::new(), Vec::new());
        let mut triangles = Vec::new();
        for part in model.parts.iter().filter(|p| p.picture == Picture::Head) {
            for t in &model.triangles[part.triangles.clone()] {
                triangles.push(t.map(|i| {
                    *one.entry(i).or_insert_with(|| {
                        let p = model.points[i as usize];
                        *same.entry(p.map(f32::to_bits)).or_insert_with(|| {
                            places.push(p);
                            places.len() as u32 - 1
                        })
                    })
                }));
            }
        }
        let normals = normals(&places, &triangles);
        Surface { one, triangles, places, normals }
    }

    /// Turns the difference between moved and original surface directions into amounts added to the model normals
    fn turns(&self, model: &Model, moves: &[(u32, V3)], soft: bool) -> Vec<(u32, V3)> {
        let mut places = self.places.clone();
        for (i, d) in moves {
            if let Some(&k) = self.one.get(i) {
                places[k as usize] = std::array::from_fn(|c| self.places[k as usize][c] + d[c]);
            }
        }
        let normals = normals(&places, &self.triangles);
        let mut out: Vec<(u32, V3)> = Vec::new();
        for (&i, &k) in &self.one {
            let (now, before, n) = (normals[k as usize], self.normals[k as usize], model.normals[i as usize]);
            let much = if soft { 1.0 - model.shade[i as usize][3] } else { 1.0 };
            let to = unit(std::array::from_fn(|c| n[c] + much * (now[c] - before[c])));
            let turn = sub(to, n);
            if turn.iter().any(|v| v.abs() > SMALL) {
                out.push((i, turn));
            }
        }
        out.sort_unstable_by_key(|r| r.0);
        out
    }
}

/// Point normals: area-weighted average of the surrounding triangle directions
fn normals(places: &[V3], triangles: &[[u32; 3]]) -> Vec<V3> {
    let mut sum = vec![[0f32; 3]; places.len()];
    for t in triangles {
        let [a, b, c] = t.map(|i| places[i as usize]);
        let n = cross(sub(b, a), sub(c, a));
        for i in t {
            for k in 0..3 {
                sum[*i as usize][k] += n[k];
            }
        }
    }
    sum.into_iter().map(unit).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normals_point_out_of_the_front() {
        let n = normals(&[[0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]], &[[0, 1, 2]]);
        assert_eq!(n, [[0.0, 0.0, 1.0]; 3]);
    }
}
