//! Lengths of a tape measure around the body. Only triangles chosen on the standard body are cut, so it does not catch other places such as the arms.

use crate::data::{below, ranges, Table};
use crate::grid::{Field, V3};
use crate::solve::Amounts;
use crate::{Error, AMOUNTS};

/// One tape measure
pub(crate) struct Tape {
    points: Vec<V3>,
    /// How far `points` move under each movement
    moves: Vec<[V3; AMOUNTS]>,
    triangles: Vec<[u32; 3]>,
    /// Heights to try, and how far movements raise or lower them. The heights move with the center of the place being measured
    levels: Vec<(f64, [f64; AMOUNTS])>,
    /// Whether to take the longest or the shortest place
    longest: bool,
}

pub(crate) const TAPES: [&str; 6] = ["bust", "waist", "hip", "thigh", "calf", "neck"];

impl Tape {
    pub fn read(data: &Table, points: &[[f32; 3]], level: &[V3], fields: &[Field]) -> Result<[Tape; TAPES.len()], Error> {
        if data.names("tape_name")? != TAPES {
            return Err(Error::Data("wrong tape measure order".into()));
        }
        let triangles: Vec<[u32; 3]> = data.rows("tape_triangle")?;
        below("tape measure triangle", &triangles, points.len())?;
        let part = ranges("tape measure triangle", &data.list("tape_triangle_start")?, TAPES.len(), triangles.len())?;
        let span = ranges("tape measure height", &data.list("tape_level_start")?, TAPES.len(), level.len())?;
        let longest: Vec<u8> = data.list("tape_longest")?;
        if longest.len() != TAPES.len() || span.iter().any(|s| s.is_empty()) {
            return Err(Error::Data("the tape measure heights are missing".into()));
        }
        Ok(std::array::from_fn(|k| {
            let corners = &triangles[part[k].clone()];
            let mut used: Vec<u32> = corners.iter().flatten().copied().collect();
            used.sort_unstable();
            used.dedup();
            let place = |i: u32| used.binary_search(&i).expect("only the points in use are collected") as u32;
            let all = |p: V3| std::array::from_fn(|m| fields[m].within(p));
            let at: Vec<V3> = used.iter().map(|&i| points[i as usize].map(f64::from)).collect();
            Tape {
                moves: at.iter().map(|&p| all(p)).collect(),
                points: at,
                triangles: corners.iter().map(|t| t.map(place)).collect(),
                levels: level[span[k].clone()].iter().map(|&p| (p[1], all(p).map(|u| u[1]))).collect(),
                longest: longest[k] != 0,
            }
        }))
    }

    /// Girth (m) of a body with the movement amounts `amounts`
    pub fn girth(&self, amounts: &Amounts) -> f64 {
        let points: Vec<V3> = std::iter::zip(&self.points, &self.moves)
            .map(|(p, u)| std::array::from_fn(|c| p[c] + (0..amounts.len()).map(|m| amounts[m] * u[m][c]).sum::<f64>()))
            .collect();
        let round = |(y, rise): &(f64, [f64; AMOUNTS])| {
            let y = y + (0..amounts.len()).map(|m| amounts[m] * rise[m]).sum::<f64>();
            tight(section(&points, &self.triangles, y))
        };
        let all = self.levels.iter().map(round);
        if self.longest { all.fold(f64::MIN, f64::max) } else { all.fold(f64::MAX, f64::min) }
    }
}

/// Where the horizontal plane at height `y` crosses triangle edges (x, z)
fn section(points: &[V3], triangles: &[[u32; 3]], y: f64) -> Vec<[f64; 2]> {
    let mut out = Vec::new();
    for t in triangles {
        let p = t.map(|i| points[i as usize]);
        let above = p.map(|q| q[1] > y);
        if above[0] == above[1] && above[1] == above[2] {
            continue;
        }
        for (a, b) in [(0, 1), (1, 2), (2, 0)] {
            if above[a] != above[b] {
                let s = (y - p[a][1]) / (p[b][1] - p[a][1]);
                out.push([p[a][0] + s * (p[b][0] - p[a][0]), p[a][2] + s * (p[b][2] - p[a][2])]);
            }
        }
    }
    out
}

/// Length of a tight loop around all points (convex hull)
fn tight(mut q: Vec<[f64; 2]>) -> f64 {
    q.sort_unstable_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
    let half = |points: &mut dyn Iterator<Item = [f64; 2]>| {
        let mut line: Vec<[f64; 2]> = Vec::new();
        for p in points {
            while let [.., a, b] = line[..] {
                if (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0]) > 0.0 {
                    break;
                }
                line.pop();
            }
            line.push(p);
        }
        line.windows(2).map(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1])).sum::<f64>()
    };
    half(&mut q.iter().copied()) + half(&mut q.iter().rev().copied())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tape_goes_straight_over_a_hollow() {
        let square = vec![[0.0, 0.0], [2.0, 0.0], [2.0, 1.0], [1.0, 0.5], [0.0, 1.0], [1.0, 0.0], [2.0, 0.0]];
        assert!((tight(square) - 6.0).abs() < 1e-12);
        assert_eq!(tight(Vec::new()), 0.0);
    }

    #[test]
    fn section_of_a_box() {
        let p = [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 0.0, 2.0], [0.0, 0.0, 2.0]];
        let points: Vec<V3> = p.iter().copied().chain(p.iter().map(|q| [q[0], 1.0, q[2]])).collect();
        let sides: Vec<[u32; 3]> = (0..4u32).flat_map(|i| [[i, (i + 1) % 4, i + 4], [i + 4, (i + 1) % 4, (i + 1) % 4 + 4]]).collect();
        assert!((tight(section(&points, &sides, 0.3)) - 6.0).abs() < 1e-12);
        assert!(section(&points, &sides, 1.5).is_empty());
    }
}
