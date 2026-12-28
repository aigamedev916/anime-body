//! Depth of the eyeball. The white, the iris and the highlights go behind the lids as one: each of them has its depth, seen from the front, from one smooth table over the eye, and every movement of the lids adds another one to it. The tables reach as far as any iris does, so an iris that is wider, taller or in another place takes its depth from there.

use crate::data::Table;
use crate::grid::V3;
use crate::Error;

pub(crate) struct Lids {
    /// The names of the movements. The first one is the eye at rest
    names: Vec<String>,
    /// Origin of the places (m)
    zero: V3,
    /// Places of the tables (mm): the first one, their distance, and how many there are across and up
    start: [f64; 2],
    step: f64,
    size: [usize; 2],
    /// How far out of the head (mm) the iris is at rest, and what each movement adds, one table after the other
    deep: Vec<f32>,
}

impl Lids {
    pub fn read(data: &Table) -> Result<Self, Error> {
        let wrong = || Error::Data("the data of the lids does not match".into());
        let size: Vec<u32> = data.list("lid_size")?;
        let o = Lids {
            names: data.names("lid_name")?,
            zero: data.list("lid_zero")?.try_into().map_err(|_| wrong())?,
            start: data.list("lid_start")?.try_into().map_err(|_| wrong())?,
            step: *data.list("lid_step")?.first().ok_or_else(wrong)?,
            size: <[u32; 2]>::try_from(size).map_err(|_| wrong())?.map(|n| n as usize),
            deep: data.list("lid_deep")?,
        };
        let whole = o.zero.iter().chain(&o.start).chain([&o.step]).all(|v| v.is_finite()) && o.deep.iter().all(|v| v.is_finite());
        if !whole || o.size.iter().any(|n| !(2..=10_000).contains(n)) || o.step <= 0.0 || o.names.is_empty() || o.deep.len() != o.names.len() * o.size[0] * o.size[1] {
            return Err(wrong());
        }
        Ok(o)
    }

    /// Number of the table for this movement, if there is one
    pub fn of(&self, name: &str) -> Option<usize> {
        self.names.iter().skip(1).position(|n| n == name).map(|i| i + 1)
    }

    /// Depth (m) at a place seen from the front: at rest, and with what the movement `eye` adds. Both eyes are alike
    pub fn deep(&self, p: V3, eye: Option<usize>) -> f64 {
        let place = |k: usize| {
            let v = 1000.0 * (if k == 0 { p[0].abs() } else { p[1] } - self.zero[k]);
            let a = ((v - self.start[k]) / self.step).clamp(0.0, self.size[k] as f64 - 1.001);
            (a as usize, a.fract())
        };
        let ((i, a), (j, b)) = (place(0), place(1));
        let look = |table: usize| {
            let at = |i: usize, j: usize| f64::from(self.deep[(table * self.size[0] + i) * self.size[1] + j]);
            (at(i, j) * (1.0 - b) + at(i, j + 1) * b) * (1.0 - a) + (at(i + 1, j) * (1.0 - b) + at(i + 1, j + 1) * b) * a
        };
        (look(0) + eye.map_or(0.0, look)) / 1000.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn depth_is_taken_from_the_tables() {
        // At rest as deep as it is far across, and a movement that adds twice its height
        let table = |f: fn(f32, f32) -> f32| (0..4).flat_map(move |i| (0..3).map(move |j| f(i as f32, j as f32)));
        let l = Lids { names: vec!["rest".into(), "low".into()], zero: [0.03, 1.5, 0.08], start: [0.0, 0.0], step: 1.0, size: [4, 3], deep: table(|x, _| x).chain(table(|_, y| 2.0 * y)).collect() };
        let near = |a: f64, b: f64| assert!((a - b).abs() < 1e-9, "{a} {b}");
        assert_eq!((l.of("low"), l.of("rest"), l.of("a")), (Some(1), None, None));
        for side in [1.0, -1.0] {
            let p = [side * 0.0315, 1.50125, 0.5];
            near(l.deep(p, None), 0.0015);
            near(l.deep(p, Some(1)), 0.004);
        }
        // Beyond its edge the table goes on as it is there
        near(l.deep([0.0, 1.0, 0.0], Some(1)), 0.0);
    }
}
