//! Moves the whole space smoothly. There are three grids: for the body (2.5cm spacing), for the face, only at the head (6mm spacing), and for the breasts, only around the chest (9mm spacing). Cubic B-splines on evenly spaced grids, with the right half a mirror image of the left.
//!
//! The skin, face parts, bone positions and even the heights where girths are measured all go through this movement. So parts overlap each other the same way even on meshes with fewer points.

use crate::data::Table;
use crate::Error;

pub(crate) type V3 = [f64; 3];

pub(crate) struct Grid {
    step: f64,
    origin: V3,
    size: [usize; 3],
    /// Numbers of the nodes that have values (when laid out along the three directions of `size`)
    nodes: Vec<u32>,
}

/// The four nodes around a point on each axis (first index), with their weights and slopes
struct Taps {
    first: [usize; 3],
    weight: [[f64; 4]; 3],
    slope: [[f64; 4]; 3],
}

impl Grid {
    /// `name` is the prefix of the table names (`grid`, `face_grid` or `breast_grid`)
    pub fn read(data: &Table, name: &str) -> Result<Self, Error> {
        let one = |v: Vec<V3>| v.first().copied().ok_or_else(|| Error::Data("the grid origin is missing".into()));
        let origin = one(data.rows(&format!("{name}_origin"))?)?;
        let size = data.rows::<u32, 3>(&format!("{name}_size"))?.first().map(|s| s.map(|n| n as usize));
        let step = data.list::<f64>(&format!("{name}_step"))?.first().copied();
        let nodes: Vec<u32> = data.list(&format!("{name}_node"))?;
        match (size, step) {
            // The size limit keeps a wrong number from taking a lot of memory (currently about 26k, 32k and 30k)
            (Some(size), Some(step)) if step > 0.0 && size.iter().all(|&n| (4..1000).contains(&n)) && size.iter().product::<usize>() < 1 << 20 => {
                if nodes.iter().any(|&i| i as usize >= size.iter().product()) {
                    return Err(Error::Data("grid index is out of range".into()));
                }
                Ok(Grid { step, origin, size, nodes })
            }
            _ => Err(Error::Data("cannot read the grid size".into())),
        }
    }

    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    fn taps(&self, p: V3) -> Taps {
        let q = [p[0].abs(), p[1], p[2]];
        let mut taps = Taps { first: [0; 3], weight: [[0.0; 4]; 3], slope: [[0.0; 4]; 3] };
        for a in 0..3 {
            let u = (q[a] - self.origin[a]) / self.step;
            let t = u - u.floor();
            let r = 1.0 - t;
            // x has one extra mirrored layer, so its index is shifted by one
            taps.first[a] = (u.floor() as isize - if a == 0 { 0 } else { 1 }).max(0) as usize;
            taps.weight[a] = [
                r * r * r / 6.0,
                (3.0 * t * t * t - 6.0 * t * t + 4.0) / 6.0,
                (-3.0 * t * t * t + 3.0 * t * t + 3.0 * t + 1.0) / 6.0,
                t * t * t / 6.0,
            ];
            taps.slope[a] = [
                -r * r / 2.0,
                (3.0 * t * t - 4.0 * t) / 2.0,
                (-3.0 * t * t + 2.0 * t + 1.0) / 2.0,
                t * t / 2.0,
            ]
            .map(|v| v / self.step);
        }
        taps
    }

    /// Whether all the surrounding nodes are inside the grid
    pub fn holds(&self, p: V3) -> bool {
        (0..3).all(|a| {
            let q = if a == 0 { p[0].abs() } else { p[a] };
            let i = ((q - self.origin[a]) / self.step).floor();
            i >= if a == 0 { 0.0 } else { 1.0 } && i + 2.0 < self.size[a] as f64
        })
    }

    /// Makes a movement from the values at the nodes
    pub fn field(&self, value: impl Fn(usize) -> V3) -> Field<'_> {
        let [nx, ny, nz] = self.size;
        let mut all = vec![[0.0; 3]; (nx + 1) * ny * nz];
        for (k, &i) in self.nodes.iter().enumerate() {
            let v = value(k);
            all[i as usize + ny * nz] = v;
            if i as usize / (ny * nz) == 1 {
                all[i as usize - ny * nz] = [-v[0], v[1], v[2]];
            }
        }
        Field { grid: self, value: all }
    }
}

/// One movement: which point moves how much
pub(crate) struct Field<'a> {
    grid: &'a Grid,
    /// Movement per node. The first x layer mirrors the layer beyond the second (x=1)
    value: Vec<V3>,
}

impl Field<'_> {
    /// Movement of point `p`. 0 outside the grid (for grids covering only part of the body)
    pub fn within(&self, p: V3) -> V3 {
        if self.grid.holds(p) { self.at(p) } else { [0.0; 3] }
    }

    /// Movement of point `p`
    pub fn at(&self, p: V3) -> V3 {
        let taps = self.grid.taps(p);
        let [_, ny, nz] = self.grid.size;
        let mut sum = [0.0; 3];
        for i in 0..4 {
            for j in 0..4 {
                let row = ((taps.first[0] + i) * ny + taps.first[1] + j) * nz + taps.first[2];
                let w = taps.weight[0][i] * taps.weight[1][j];
                for (v, wz) in self.value[row..row + 4].iter().zip(taps.weight[2]) {
                    for c in 0..3 {
                        sum[c] += w * wz * v[c];
                    }
                }
            }
        }
        if p[0] < 0.0 {
            sum[0] = -sum[0];
        }
        sum
    }

    /// Movement of point `p`. Same as the first result of [`Field::slope`], down to the order of additions (the values match to the last digit)
    fn place(&self, p: V3) -> V3 {
        let taps = self.grid.taps(p);
        let [_, ny, nz] = self.grid.size;
        let mut sum = [0.0; 3];
        for i in 0..4 {
            let mut plane = [0.0; 3];
            for j in 0..4 {
                let row = ((taps.first[0] + i) * ny + taps.first[1] + j) * nz + taps.first[2];
                let mut line = [0.0; 3];
                for (v, w) in self.value[row..row + 4].iter().zip(taps.weight[2]) {
                    for c in 0..3 {
                        line[c] += w * v[c];
                    }
                }
                for c in 0..3 {
                    plane[c] += taps.weight[1][j] * line[c];
                }
            }
            for c in 0..3 {
                sum[c] += taps.weight[0][i] * plane[c];
            }
        }
        if p[0] < 0.0 {
            sum[0] = -sum[0];
        }
        sum
    }

    /// Movement of point `p` and its slope (how the movement changes going in x, y and z)
    fn slope(&self, p: V3) -> (V3, [V3; 3]) {
        let taps = self.grid.taps(p);
        let [_, ny, nz] = self.grid.size;
        let mut sum = [0.0; 3];
        let mut slope = [[0.0; 3]; 3];
        for i in 0..4 {
            let mut plane = [[0.0; 3]; 3];
            for j in 0..4 {
                let row = ((taps.first[0] + i) * ny + taps.first[1] + j) * nz + taps.first[2];
                let mut line = [[0.0; 3]; 2];
                for (k, v) in self.value[row..row + 4].iter().enumerate() {
                    for c in 0..3 {
                        line[0][c] += taps.weight[2][k] * v[c];
                        line[1][c] += taps.slope[2][k] * v[c];
                    }
                }
                for c in 0..3 {
                    plane[0][c] += taps.weight[1][j] * line[0][c];
                    plane[1][c] += taps.slope[1][j] * line[0][c];
                    plane[2][c] += taps.weight[1][j] * line[1][c];
                }
            }
            for c in 0..3 {
                sum[c] += taps.weight[0][i] * plane[0][c];
                slope[0][c] += taps.slope[0][i] * plane[0][c];
                slope[1][c] += taps.weight[0][i] * plane[1][c];
                slope[2][c] += taps.weight[0][i] * plane[2][c];
            }
        }
        // The right half is a mirror image. Terms involving only one of the x movement and the x direction change sign
        if p[0] < 0.0 {
            sum[0] = -sum[0];
            for c in 1..3 {
                slope[0][c] = -slope[0][c];
                slope[c][0] = -slope[c][0];
            }
        }
        (sum, slope)
    }
}

/// Movement for one person: the body shape, plus the breasts and face only when changed
pub(crate) struct Change<'a> {
    pub body: Field<'a>,
    /// Movements of grids covering only part of the body. Points outside do not move. The face and breast grids have zero movement at the edges that standard body points (including where expressions take them) pass through. Only the front edge of the breast grid (z=12.6cm) is not 0, but it lies beyond the frontmost point (11.8cm)
    pub parts: Vec<Field<'a>>,
}

impl Change<'_> {
    /// The partial grids that move point `p`
    fn parts_at(&self, p: V3) -> impl Iterator<Item = &Field<'_>> {
        self.parts.iter().filter(move |f| f.grid.holds(p))
    }

    /// Movement of point `p`
    pub fn at(&self, p: V3) -> V3 {
        let mut sum = self.body.at(p);
        for f in self.parts_at(p) {
            let more = f.at(p);
            for c in 0..3 {
                sum[c] += more[c];
            }
        }
        sum
    }

    /// Movement of point `p`. Same as the first result of [`Change::turn`], to the last digit
    pub fn place(&self, p: V3) -> V3 {
        let mut sum = self.body.place(p);
        for f in self.parts_at(p) {
            let more = f.place(p);
            for c in 0..3 {
                sum[c] += more[c];
            }
        }
        sum
    }

    /// Movement of point `p` and how directions change there
    pub fn turn(&self, p: V3) -> (V3, Turn) {
        let (mut sum, mut slope) = self.body.slope(p);
        for f in self.parts_at(p) {
            let (more, steeper) = f.slope(p);
            for c in 0..3 {
                sum[c] += more[c];
                for a in 0..3 {
                    slope[a][c] += steeper[a][c];
                }
            }
        }
        for (a, s) in slope.iter_mut().enumerate() {
            s[a] += 1.0;
        }
        (sum, Turn(slope))
    }
}

/// Directions of x, y and z after the movement (columns of the Jacobian)
pub(crate) struct Turn([V3; 3]);

impl Turn {
    /// Where the direction `t` along the skin points after the movement (length is not 1)
    pub fn along(&self, t: V3) -> V3 {
        let s = &self.0;
        std::array::from_fn(|c| t[0] * s[0][c] + t[1] * s[1][c] + t[2] * s[2][c])
    }

    /// Where the normal `n` points after the movement (length is not 1). Face directions turn by the cofactors of the Jacobian
    pub fn normal(&self, n: V3) -> V3 {
        let s = &self.0;
        let faces = [cross(s[1], s[2]), cross(s[2], s[0]), cross(s[0], s[1])];
        std::array::from_fn(|c| n[0] * faces[0][c] + n[1] * faces[1][c] + n[2] * faces[2][c])
    }
}

pub(crate) fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grid() -> Grid {
        let size = [6, 8, 8];
        Grid { step: 0.1, origin: [0.0, -0.1, -0.1], size, nodes: (0..size.iter().product::<usize>() as u32).collect() }
    }

    /// With values proportional to node positions, points in between move by the same formula
    fn linear(g: &Grid) -> Field<'_> {
        g.field(|k| {
            let i = g.nodes[k] as usize;
            let q = [i / 64, i / 8 % 8, i % 8].map(|v| v as f64 * g.step);
            let q = [q[0], q[1] + g.origin[1], q[2] + g.origin[2]];
            [0.5 * q[0], 0.2 * q[1] + 0.03, -0.1 * q[2] + 0.3 * q[1]]
        })
    }

    #[test]
    fn follows_a_linear_movement_on_both_sides() {
        let g = grid();
        let f = linear(&g);
        for p in [[0.23, 0.31, 0.17], [-0.23, 0.31, 0.17], [0.0, 0.2, 0.2], [-0.01, 0.2, 0.2]] {
            let want = [0.5 * p[0], 0.2 * p[1] + 0.03, -0.1 * p[2] + 0.3 * p[1]];
            assert!(f.at(p).iter().zip(want).all(|(v, w)| (v - w).abs() < 1e-12), "{p:?}");
        }
    }

    #[test]
    fn normals_stay_at_right_angles_to_the_surface() {
        let g = grid();
        // The second movement is on a grid of another size. The added movement tilts the surface
        let fine = Grid { step: 0.05, origin: [0.0, 0.1, 0.0], size: [8, 8, 8], nodes: (0..512).collect() };
        let f = Change { body: linear(&g), parts: vec![linear(&fine)] };
        let (u, v) = ([1.0, 0.4, 0.0], [0.0, 0.3, 1.0]);
        for side in [1.0, -1.0] {
            let p = [0.23 * side, 0.31, 0.17];
            let (moved, turn) = f.turn(p);
            assert_eq!(f.place(p), moved);
            let n = turn.normal(cross(u, v));
            assert!((0..3).all(|c| (moved[c] - f.at(p)[c]).abs() < 1e-12));
            for d in [u, v] {
                let e = 1e-4;
                let q: V3 = std::array::from_fn(|c| p[c] + e * d[c]);
                let along: V3 = std::array::from_fn(|c| q[c] + f.at(q)[c] - p[c] - moved[c]);
                assert!((0..3).map(|c| along[c] * n[c]).sum::<f64>().abs() < 1e-12);
                assert!((0..3).all(|c| (along[c] - e * turn.along(d)[c]).abs() < 1e-12));
            }
        }
    }

    #[test]
    fn beyond_the_grid_of_a_part_only_the_body_moves() {
        let g = grid();
        let fine = Grid { step: 0.05, origin: [0.0, 0.1, 0.0], size: [8, 8, 8], nodes: (0..512).collect() };
        let f = Change { body: linear(&g), parts: vec![linear(&fine)] };
        for (p, times) in [([0.23, 0.31, 0.17], 2.0), ([-0.23, 0.31, 0.17], 2.0), ([0.23, 0.12, 0.17], 1.0)] {
            assert!((0..3).all(|c| (f.at(p)[c] - times * f.body.at(p)[c]).abs() < 1e-12), "{p:?}");
        }
    }
}
