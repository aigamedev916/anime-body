//! Movements ready for use: the expressions with those of the eyes split into left and right, and the four gaze movements.

use crate::{Expression, Model, Picture};
use std::collections::HashMap;

type V3 = [f32; 3];

/// Movements of the eyes. Each becomes one for the left and one for the right eye, `blinkLeft` and `blinkRight` for example
pub const EYES: [&str; 9] = ["blink", "joy", "wide", "narrow", "half", "glare", "droop", "squint", "shrink"];
/// The four gaze names and iris shifts (mm; + is body left and up). Larger values push the iris past the inner corner or eyelid line
const GAZE: [(&str, [f32; 2]); 4] = [("lookLeft", [3.0, 0.0]), ("lookRight", [-3.0, 0.0]), ("lookUp", [0.0, 3.0]), ("lookDown", [0.0, -2.0])];
/// When looking up, up to this height above the iris bottom, lower points move less (m). The bottom is cut straight behind the lower lid, so lifting it would show the cut.
/// Lines inside the iris (more than about 13 mm above the bottom) move as they are
const HELD: f32 = 0.01;
/// Gap always kept between iris and white, and between glint and iris (m)
const CLEAR: f32 = 1e-4;
/// An iris is no further in front of the white than this, and a glint no further in front of the iris (m). Beyond the rim of the white the gap tells nothing
const NEAR: [f32; 2] = [1e-3, 2.5e-3];
/// Where the skin lies no further in front of the white than this, at the rim of the lids, the iris may come up to it (m): held back there, its triangles sink into the white next to the rim
const RIM: f32 = 1.5e-3;

impl Expression {
    fn new(name: String, rows: impl IntoIterator<Item = (u32, V3)>) -> Self {
        let (points, moves) = rows.into_iter().unzip();
        Expression { name, points, moves }
    }
}

impl Model {
    /// [`Model::expressions`] with each one of [`EYES`] split into one for the left and one for the right eye (`blinkLeft`, `blinkRight`), followed by the four gaze movements `lookLeft`, `lookRight`, `lookUp` and `lookDown`.
    /// The same movements, with the same names, as in the GLB of the conversion library. Computed on every call. Empty for a model with positions only
    pub fn movements(&self) -> Vec<Expression> {
        let mut out = Vec::new();
        for e in &self.expressions {
            if EYES.contains(&e.name.as_str()) {
                for (side, left) in [("Left", true), ("Right", false)] {
                    let rows = e.points.iter().copied().zip(e.moves.iter().copied());
                    out.push(Expression::new(format!("{}{side}", e.name), rows.filter(|r| (self.points[r.0 as usize][0] > 0.0) == left)));
                }
            } else {
                out.push(e.clone());
            }
        }
        out.extend(gaze(self));
        out
    }
}

/// A surface seen from the front (white or iris), with triangles sorted into grid cells
struct Front {
    triangles: Vec<[V3; 3]>,
    cells: HashMap<(i32, i32), Vec<usize>>,
}

const CELL: f32 = 0.002;

/// How far a triangle faces forward (1 straight ahead)
fn facing(a: V3, b: V3, c: V3) -> f32 {
    let (b, c): (V3, V3) = (std::array::from_fn(|k| b[k] - a[k]), std::array::from_fn(|k| c[k] - a[k]));
    let n = [b[1] * c[2] - b[2] * c[1], b[2] * c[0] - b[0] * c[2], b[0] * c[1] - b[1] * c[0]];
    let length = n.iter().map(|v| v * v).sum::<f32>().sqrt();
    if length > 0.0 { n[2] / length } else { 0.0 }
}

impl Front {
    fn new(triangles: impl Iterator<Item = [V3; 3]>) -> Self {
        // Only front-facing surfaces. Sideways rims are not used
        let triangles: Vec<_> = triangles.filter(|[a, b, c]| facing(*a, *b, *c) > 0.15).collect();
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
fn gaze(model: &Model) -> Vec<Expression> {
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
    let mut moves = slide(model, &iris, &lid, &still, NEAR[0], |_| &still);
    if !glint.is_empty() {
        let moved = |along: &[usize]| {
            let at: HashMap<u32, V3> = iris.iter().enumerate().map(|(k, &i)| {
                (i, along.iter().fold(place(i), |p, &g| std::array::from_fn(|c| p[c] + moves[g][k].1[c])))
            }).collect();
            Front::new(of("iris").map(|t| t.map(|i| at[&i])))
        };
        let under: HashMap<Vec<usize>, Front> =
            (0..4).map(|g| vec![g]).chain(SLANTS.map(|(h, v)| vec![h, v])).map(|along| (along.clone(), moved(&along))).collect();
        let above = slide(model, &glint, &lid, &moved(&[]), NEAR[1], |along| &under[along]);
        for (rows, more) in moves.iter_mut().zip(above) {
            rows.extend(more);
            rows.sort_unstable_by_key(|r| r.0);
        }
    }
    hold(model, &iris, &mut moves[UP]);
    GAZE.iter().zip(moves).map(|(&(name, _), rows)| Expression::new(name.to_owned(), rows)).collect()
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
fn slide<'a>(model: &Model, points: &[u32], lid: &Front, still: &Front, near: f32, under: impl Fn(&[usize]) -> &'a Front) -> [Vec<(u32, V3)>; 4] {
    let mut moves: [Vec<(u32, V3)>; 4] = Default::default();
    for &i in points {
        let p = model.points[i as usize];
        let gap = (p[2] - still.depth(p[0], p[1])).clamp(CLEAR, near);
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
        // On the way there too: behind the skin where it covers the surface below, in front of that surface elsewhere. Eyes of other forms have a lid close by on every side
        let limits = |along: &[usize]| {
            let (mut least, mut most) = (f32::MIN, f32::MAX);
            for share in [0.25, 0.5, 0.75, 1.0] {
                let [x, y] = along.iter().fold([p[0], p[1]], |at, &g| [at[0] + share * GAZE[g].1[0] / 1e3, at[1] + share * GAZE[g].1[1] / 1e3]);
                let below = still.depth(x, y);
                match lid.at(x, y) {
                    Some(skin) if skin > below => most = most.min((skin + if skin - below < RIM { CLEAR } else { -CLEAR } - p[2]) / share),
                    _ => least = least.max((below + CLEAR - p[2]) / share),
                }
            }
            (least, most)
        };
        let most: [f32; 4] = std::array::from_fn(|g| {
            let (least, most) = limits(&[g]);
            one[g] = (one[g] + more[g]).min(most).max(least);
            most.max(one[g])
        });
        for (h, v) in SLANTS {
            let short = (limits(&[h, v]).0 - one[h] - one[v]).max(0.0);
            // From each half of it, or what the other cannot give
            let (a, b) = (most[h] - one[h], most[v] - one[v]);
            let from_h = (short / 2.0).max(short - b).min(a);
            one[h] += from_h;
            one[v] += (short - from_h).min(b);
        }
        for g in 0..4 {
            moves[g].push((i, [GAZE[g].1[0] / 1e3, GAZE[g].1[1] / 1e3, one[g]]));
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
}
