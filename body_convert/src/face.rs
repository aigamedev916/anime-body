//! Face movements. Adds normal changes to the model expressions, splits the blink into left and right, and makes the four gaze movements.

use body_gen::{Model, Picture};
use std::collections::HashMap;

type V3 = [f32; 3];

/// One face movement: point indices and the amounts added at strength 1
pub(crate) struct Movement {
    pub name: String,
    pub moves: Vec<(u32, V3)>,
    /// Amounts added to the normals
    pub turns: Vec<(u32, V3)>,
}

/// The four gaze names and iris shifts (mm; + is body left and up). Larger values push the iris past the inner corner or eyelid line
const GAZE: [(&str, [f32; 2]); 4] = [("lookLeft", [3.0, 0.0]), ("lookRight", [-3.0, 0.0]), ("lookUp", [0.0, 3.0]), ("lookDown", [0.0, -2.0])];
/// When looking up, up to this height above the iris bottom, lower points move less (m). The bottom is cut straight behind the lower lid, so lifting it would show the cut.
/// Lines inside the iris (more than about 13 mm above the bottom) move as they are
const HELD: f32 = 0.01;
/// Gap always kept between iris and white, and between glint and iris (m)
const CLEAR: f32 = 1e-4;
/// Changes shorter than this are not written
const SMALL: f32 = 1e-3;

/// `soft` says whether the normals were moved toward the shadow direction. There, normal changes are weakened by the same share
pub(crate) fn movements(model: &Model, soft: bool) -> Vec<Movement> {
    let skin = Surface::new(model);
    let mut out = Vec::new();
    for e in &model.expressions {
        let moves: Vec<(u32, V3)> = e.points.iter().copied().zip(e.moves.iter().copied()).collect();
        let turns = skin.turns(model, &moves, soft);
        if e.name == "blink" {
            for (name, left) in [("blinkLeft", true), ("blinkRight", false)] {
                let side = |rows: &[(u32, V3)]| rows.iter().copied().filter(|r| (model.points[r.0 as usize][0] > 0.0) == left).collect();
                out.push(Movement { name: name.to_owned(), moves: side(&moves), turns: side(&turns) });
            }
        } else {
            out.push(Movement { name: e.name.clone(), moves, turns });
        }
    }
    out.extend(gaze(model));
    out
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

/// A surface seen from the front (white or iris), with triangles sorted into grid cells
struct Front {
    triangles: Vec<[V3; 3]>,
    cells: HashMap<(i32, i32), Vec<usize>>,
}

const CELL: f32 = 0.002;

impl Front {
    fn new(triangles: impl Iterator<Item = [V3; 3]>) -> Self {
        // Only front-facing surfaces. Sideways rims are not used
        let triangles: Vec<_> = triangles.filter(|[a, b, c]| unit(cross(sub(*b, *a), sub(*c, *a)))[2] > 0.15).collect();
        let mut cells: HashMap<(i32, i32), Vec<usize>> = HashMap::new();
        for (k, t) in triangles.iter().enumerate() {
            let range = |c: usize| {
                let v = t.map(|p| (p[c] / CELL).floor() as i32);
                v[0].min(v[1]).min(v[2])..=v[0].max(v[1]).max(v[2])
            };
            for x in range(0) {
                for y in range(1) {
                    cells.entry((x, y)).or_default().push(k);
                }
            }
        }
        Front { triangles, cells }
    }

    /// Depth of the surface at (x, y). None outside it
    fn at(&self, x: f32, y: f32) -> Option<f32> {
        let inside = |&k: &usize| {
            let [a, b, c] = self.triangles[k];
            let d = (b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1]);
            let u = ((b[0] - x) * (c[1] - y) - (c[0] - x) * (b[1] - y)) / d;
            let v = ((c[0] - x) * (a[1] - y) - (a[0] - x) * (c[1] - y)) / d;
            let w = 1.0 - u - v;
            (u.min(v).min(w) >= -1e-5).then(|| u * a[2] + v * b[2] + w * c[2])
        };
        let here = self.cells.get(&((x / CELL).floor() as i32, (y / CELL).floor() as i32));
        here.into_iter().flatten().filter_map(inside).reduce(f32::max)
    }

    /// Depth of the surface at (x, y). Outside it, drops back from the nearest place
    fn depth(&self, x: f32, y: f32) -> f32 {
        if let Some(z) = self.at(x, y) {
            return z;
        }
        let away = |p: &V3| (p[0] - x).hypot(p[1] - y);
        let near = self.triangles.iter().flatten().min_by(|a, b| away(a).total_cmp(&away(b)));
        near.map_or(0.0, |p| p[2] - away(p))
    }
}

const UP: usize = 2;
/// Diagonal gaze pairs, horizontal then vertical. Indices follow [`GAZE`]
const SLANTS: [(usize, usize); 4] = [(0, 2), (0, 3), (1, 2), (1, 3)];

/// Gaze. Slides the iris along the white and the glint along the iris. These eyes have a flat iris just in front of the white, so rotating them with bones would sink them into it
fn gaze(model: &Model) -> Vec<Movement> {
    let of = |name: &'static str| model.parts.iter().filter(move |p| p.name == name).flat_map(|p| &model.triangles[p.triangles.clone()]);
    let place = |i: u32| model.points[i as usize];
    let points = |name| {
        let mut list: Vec<u32> = of(name).flatten().copied().collect();
        list.sort_unstable();
        list.dedup();
        list
    };
    let still = Front::new(of("white").map(|t| t.map(place)));
    // Eyelid skin. An iris in front of it would show outside the eye
    let lid = Front::new(model.parts.iter().filter(|p| p.picture == Picture::Head).flat_map(|p| &model.triangles[p.triangles.clone()]).map(|t| t.map(place)));
    let (iris, glint) = (points("iris"), points("glint"));
    if still.triangles.is_empty() || iris.is_empty() {
        return Vec::new();
    }
    let mut moves = slide(model, &iris, &lid, &still, |_| &still);
    if !glint.is_empty() {
        let moved = |along: &[usize]| {
            let at: HashMap<u32, V3> = iris.iter().enumerate().map(|(k, &i)| {
                (i, along.iter().fold(place(i), |p, &g| std::array::from_fn(|c| p[c] + moves[g][k].1[c])))
            }).collect();
            Front::new(of("iris").map(|t| t.map(|i| at[&i])))
        };
        let under: HashMap<Vec<usize>, Front> =
            (0..4).map(|g| vec![g]).chain(SLANTS.map(|(h, v)| vec![h, v])).map(|along| (along.clone(), moved(&along))).collect();
        let above = slide(model, &glint, &lid, &moved(&[]), |along| &under[along]);
        for (rows, more) in moves.iter_mut().zip(above) {
            rows.extend(more);
            rows.sort_unstable_by_key(|r| r.0);
        }
    }
    hold(model, &iris, &mut moves[UP]);
    GAZE.iter().zip(moves).map(|(&(name, _), moves)| Movement { name: name.to_owned(), moves, turns: Vec::new() }).collect()
}

/// Scales the look-up movement of points near the iris bottom by their height above it. Sideways and downward movements and the glint are unchanged
fn hold(model: &Model, iris: &[u32], up: &mut [(u32, V3)]) {
    let place = |i: u32| model.points[i as usize];
    let left = |p: V3| p[0] > 0.0;
    // Height of the iris bottom, left and right
    let bottom = [true, false].map(|side| iris.iter().map(|&i| place(i)).filter(|&p| left(p) == side).fold(f32::MAX, |low, p| low.min(p[1])));
    for (i, d) in up {
        if iris.binary_search(i).is_ok() {
            let p = place(*i);
            let share = ((p[1] - bottom[usize::from(!left(p))]) / HELD).clamp(0.0, 1.0);
            *d = [d[0], d[1] * share, d[2] * share];
        }
    }
}

/// Slides points in four directions without leaving the surface below or passing in front of the eyelid skin. `still` is the surface below at rest, `under` the one when looking that way (two for diagonals)
fn slide<'a>(model: &Model, points: &[u32], lid: &Front, still: &Front, under: impl Fn(&[usize]) -> &'a Front) -> [Vec<(u32, V3)>; 4] {
    let mut moves: [Vec<(u32, V3)>; 4] = Default::default();
    for &i in points {
        let p = model.points[i as usize];
        let gap = (p[2] - still.depth(p[0], p[1])).max(CLEAR);
        let forward = |along: &[usize]| {
            let [x, y] = along.iter().fold([p[0], p[1]], |at, &g| [at[0] + GAZE[g].1[0] / 1e3, at[1] + GAZE[g].1[1] / 1e3]);
            let below = under(along).depth(x, y);
            let front = match lid.at(x, y) {
                Some(skin) if skin > below => (below + gap).min((below + skin) / 2.0),
                _ => below + gap,
            };
            front - p[2]
        };
        let mut one: [f32; 4] = std::array::from_fn(|g| forward(&[g]));
        // At rest, the rim behind the lower lid is buried in the surface below. Keep it from leaving the lid while still buried on the way up
        for share in [0.25, 0.5, 0.75] {
            let (x, y) = (p[0], p[1] + share * GAZE[UP].1[1] / 1e3);
            let below = still.depth(x, y);
            let front = lid.at(x, y).filter(|skin| *skin > below).map_or(below + CLEAR, |skin| (below + CLEAR).min((below + skin) / 2.0));
            one[UP] = one[UP].max((front - p[2]) / share);
        }
        // A diagonal is the sum of horizontal and vertical movements. Add half of any shortfall to each
        let mut more = [0f32; 4];
        for (h, v) in SLANTS {
            let short = (forward(&[h, v]) - one[h] - one[v]) / 2.0;
            more[h] = more[h].max(short);
            more[v] = more[v].max(short);
        }
        for g in 0..4 {
            moves[g].push((i, [GAZE[g].1[0] / 1e3, GAZE[g].1[1] / 1e3, one[g] + more[g]]));
        }
    }
    moves
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_depth_follows_the_surface_and_falls_back_beyond_its_rim() {
        let p = |x: f32, y: f32| [x, y, 0.05 - x];
        let front = Front::new([[p(0.0, 0.0), p(0.01, 0.0), p(0.01, 0.01)], [p(0.0, 0.0), p(0.01, 0.01), p(0.0, 0.01)]].into_iter());
        assert!((front.depth(0.003, 0.005) - 0.047).abs() < 1e-6);
        assert!(front.depth(0.012, 0.01) < 0.0385 && front.depth(0.012, 0.01) > 0.0375);
    }

    #[test]
    fn normals_point_out_of_the_front() {
        let n = normals(&[[0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]], &[[0, 1, 2]]);
        assert_eq!(n, [[0.0, 0.0, 1.0]; 3]);
    }
}
