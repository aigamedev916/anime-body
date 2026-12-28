//! Determines the movement amounts from the item values (ratios to standard).
//!
//! Lengths and places that move along (ribcage, upper arms, hip joint spacing) follow formulas. For the six girths, the amounts are adjusted until the tape measures on the built body match the input.

use crate::data::Table;
use crate::grid::{Field, V3};
use crate::tape::{Tape, TAPES};
use crate::{Error, AMOUNTS, MOVEMENTS};

pub(crate) type Amounts = [f64; AMOUNTS];
type Six = [f64; TAPES.len()];

const fn index(name: &str) -> usize {
    let mut i = 0;
    while i < MOVEMENTS.len() {
        let (a, b) = (MOVEMENTS[i].as_bytes(), name.as_bytes());
        let mut k = 0;
        while k < a.len() && k < b.len() && a[k] == b[k] {
            k += 1;
        }
        if k == a.len() && k == b.len() {
            return i;
        }
        i += 1;
    }
    panic!("unknown name")
}
const LEG: usize = index("leg");
const TRUNK: usize = index("trunk");
const FOOT: usize = index("foot");
const ARM: usize = index("arm");
const HAND: usize = index("hand");
const SHOULDER: usize = index("shoulder");
const RIB: usize = index("rib");
const UPPER_ARM: usize = index("upper_arm");
const SPREAD: usize = index("spread");
const FAT: usize = index("fat");
/// Amounts determined by other amounts. The more a shortened torso, thick waist and fullness pile up, the more angular simple addition makes the shape, so these round it
const ROUND: [usize; 6] = [index("short"), index("broad"), index("short_broad"), index("short_fat"), index("broad_fat"), index("thigh_fat")];
/// Amounts moved to match the tape measures, besides the breast swell (same order as `TAPES` from the second on)
const FREE: [usize; 5] = [index("waist"), index("hip"), index("thigh"), index("calf"), index("neck")];

/// Limits of the amount that changes only the breast swell. The excess is matched by ribcage thickness
const BREAST_LIMITS: (f64, f64) = (-1.0, 1.65);
/// The upper limit is lower on a narrower ribcage, by this times its girth: the breasts lie closer together there, and with narrow shoulders they went 1.4 mm into each other (0.7 mm with 0.3, 0.1 with 0.6)
const BREAST_BY_RIB: f64 = 1.0;
/// Up to this amount of breast swell, the second movement is used. Beyond it, the third is added
const LARGER: f64 = 1.23;
/// Amount added to the breast swell for a fat body (`fat` is 1). For people whose breasts are already at the limit, only `FAT_BREAST_LARGE` is added (more makes a deep crease under the breasts)
const FAT_BREAST: f64 = 1.2;
const FAT_BREAST_LARGE: f64 = 0.0;
/// For people whose torso shortens, the thickness of flesh is also reduced by this share of the shortening. At the same thickness, the belly sticks out like a shelf on a short torso and the waist becomes a crease
const FAT_SHORT: f64 = 0.7;

/// Torso shortening, waist thickness and thigh thickness that count as 1. The same values as when the movements in the data file were made; do not change only one side
const SHORT: f64 = 0.218;
const BROAD: f64 = 0.2;
const THICK: f64 = 0.15;

/// Girth of the upper arms and of the ribcage, per girth of the calves and of the waist. In the builds of that author the arms do not follow the thighs or the neck, and the breasts are a form of their own that leaves the ribs alone
const UPPER_ARM_BY_CALF: f64 = 1.07;
/// The upper arms of the slimmest and the largest of those builds. Beyond them nothing is known, so the arms stay there; thicker ones also fold more at a bent elbow
const UPPER_ARM_LIMITS: (f64, f64) = (-0.192, 0.041);
const RIB_BY_WAIST: f64 = 0.95;
/// How far the hip joints move apart (m each) per girth of the hips, less per girth of the thighs. The hips take the joint 0.021 along by themselves, which is already subtracted. In the builds of that author it is 0.161 and 0.077; with those, larger hips and thighs looked too wide for the upper body, so these were chosen by eye: the hips grow to the back instead
const SPREAD_BY_HIP: f64 = 0.10;
const SPREAD_BY_THIGH: f64 = 0.03;
/// How far they stay apart at least, per girth of the thighs, and at most (m). Both were chosen by the folds and creases at the ends of the ranges: of 0, 0.025, 0.05 and 0.075 the least creases at rest came with 0.05 (closer joints crease the skin between and beside the thighs), and from 10 to 18 mm the upper limit makes little difference; 10 keeps large hips from growing to the sides
const SPREAD_LEAST_BY_THIGH: f64 = 0.05;
const SPREAD_MOST: f64 = 0.010;

/// Sets the amounts determined by torso shortening, waist and thigh thickness and fullness
fn set_round(a: &mut Amounts) {
    let (short, broad, fat) = ((-a[TRUNK]).max(0.0) / SHORT, a[FREE[0]].max(0.0) / BROAD, a[FAT]);
    let thigh = a[FREE[2]].max(0.0) / THICK;
    for (m, v) in ROUND.into_iter().zip([short, broad, short * broad, short * fat, broad * fat, thigh * fat]) {
        a[m] = v;
    }
}

/// Splits the breast swell amount into the three amounts of the breast movements
fn set_breast(a: &mut Amounts, size: f64) {
    a[MOVEMENTS.len()..].copy_from_slice(&[size.min(0.0), size.clamp(0.0, LARGER), (size - LARGER).max(0.0)]);
}

/// Items written as ratios to standard
pub(crate) struct Ratios {
    pub height: f64,
    pub girths: Six,
    pub shoulder: f64,
    pub leg: f64,
    pub arm: f64,
    /// Body fullness (0 standard, 1 fat body). The girth items are the thickness before fullness is added
    pub fat: f64,
}

/// Height on the standard body of one point on the body (for shoulder and wrist, distance from the body center), and how far each movement moves it
struct Mark {
    at: f64,
    moves: Amounts,
}

impl Mark {
    fn of(p: V3, axis: usize, fields: &[Field]) -> Self {
        Mark { at: p[axis], moves: std::array::from_fn(|m| fields[m].within(p)[axis]) }
    }

    /// How far it moves when the movement amounts are `amounts`
    fn moved(&self, amounts: &Amounts) -> f64 {
        amounts.iter().zip(&self.moves).map(|(a, u)| a * u).sum()
    }
}

pub(crate) struct Solver {
    tapes: [Tape; TAPES.len()],
    /// Girths of the standard body (m)
    pub standard: Six,
    /// Markers that decide lengths
    top: Mark,
    crotch: Mark,
    shoulder: Mark,
    wrist: Mark,
    /// Slope of the log of the girths with respect to the movement amounts (on the standard body)
    slope: [Six; TAPES.len()],
    rib: Six,
    spread: Six,
}

impl Solver {
    /// `marks` are the markers that decide lengths, `levels` are where tape measures go. Check that both are inside the grid before passing them
    pub fn read(data: &Table, points: &[[f32; 3]], marks: &[V3], levels: &[V3], fields: &[Field]) -> Result<Self, Error> {
        let &[top, crotch, shoulder, wrist] = marks else {
            return Err(Error::Data("wrong number of markers".into()));
        };
        let mut solver = Solver {
            tapes: Tape::read(data, points, levels, fields)?,
            standard: [0.0; 6],
            top: Mark::of(top, 1, fields),
            crotch: Mark::of(crotch, 1, fields),
            shoulder: Mark::of(shoulder, 0, fields),
            wrist: Mark::of(wrist, 0, fields),
            slope: [[0.0; 6]; 6],
            rib: [0.0; 6],
            spread: [0.0; 6],
        };
        solver.standard = solver.girths(&[0.0; AMOUNTS]);
        let of = |m: usize| move |a: &mut Amounts, v: f64| a[m] = v;
        solver.slope = std::array::from_fn(|k| if k == 0 { solver.slope_of(set_breast, 0.8) } else { solver.slope_of(of(FREE[k - 1]), 0.04) });
        solver.rib = solver.slope_of(of(RIB), 0.04);
        solver.spread = solver.slope_of(of(SPREAD), 0.01);
        Ok(solver)
    }

    /// Height of the standard body (m)
    pub fn height(&self) -> f64 {
        self.top.at
    }

    fn girths(&self, amounts: &Amounts) -> Six {
        std::array::from_fn(|k| self.tapes[k].girth(amounts))
    }

    fn slope_of(&self, set: impl Fn(&mut Amounts, f64), step: f64) -> Six {
        let at = |v: f64| {
            let mut amounts = [0.0; AMOUNTS];
            set(&mut amounts, v);
            self.girths(&amounts)
        };
        let (more, less) = (at(step), at(-step));
        std::array::from_fn(|k| (more[k] / less[k]).ln() / (2.0 * step))
    }

    /// Movement amounts
    pub fn solve(&self, want: &Ratios) -> Result<Amounts, Error> {
        let [_, waist, hip, thigh, calf, _] = want.girths.map(|r| r - 1.0);
        let mut a = [0.0; AMOUNTS];
        // The head size does not change. Hands and feet only change size, by the same ratio as height
        a[FOOT] = want.height - 1.0;
        a[HAND] = want.height - 1.0;
        // Leg and torso stretch that put the top of the head and the crotch at the specified heights
        let (top, crotch) = (&self.top, &self.crotch);
        let up = top.at * (want.height - 1.0) - top.moved(&a);
        let middle = crotch.at * (want.leg * want.height - 1.0) - crotch.moved(&a);
        let det = top.moves[LEG] * crotch.moves[TRUNK] - top.moves[TRUNK] * crotch.moves[LEG];
        a[LEG] = (up * crotch.moves[TRUNK] - top.moves[TRUNK] * middle) / det;
        a[TRUNK] = (top.moves[LEG] * middle - up * crotch.moves[LEG]) / det;
        // Places not specified follow the specified ones as in the slim, medium and large builds that the author of SiroinoSotai drew
        a[UPPER_ARM] = (UPPER_ARM_BY_CALF * calf).clamp(UPPER_ARM_LIMITS.0, UPPER_ARM_LIMITS.1);
        // Hip joint spacing (m): the joint stays in the middle of the thigh
        a[SPREAD] = (SPREAD_BY_HIP * hip - SPREAD_BY_THIGH * thigh).max(SPREAD_LEAST_BY_THIGH * thigh).min(SPREAD_MOST);
        let rib = RIB_BY_WAIST * waist;
        let spread = a[SPREAD];

        let largest = BREAST_LIMITS.1 * (1.0 + BREAST_BY_RIB * rib.min(0.0));
        let flesh = want.fat * (1.0 + FAT_SHORT * a[TRUNK].min(0.0));

        let mut put = |s: &Six, fat: f64| {
            a[FAT] = fat;
            for (&m, &v) in FREE.iter().zip(&s[1..]) {
                a[m] = v;
            }
            let breast = s[0].clamp(BREAST_LIMITS.0, largest);
            let large = (breast / largest).max(0.0);
            set_breast(&mut a, breast + (FAT_BREAST + (FAT_BREAST_LARGE - FAT_BREAST) * large) * fat);
            a[RIB] = rib + self.slope[0][0] / self.rib[0] * (s[0] - breast);
            set_round(&mut a);
            // Chest and arm thickness and fullness also move the shoulder and wrist a little, so subtract that to get the specified shoulder width and arm length
            (a[SHOULDER], a[ARM]) = (0.0, 0.0);
            let (shoulder, wrist) = (&self.shoulder, &self.wrist);
            let out = shoulder.at * (want.shoulder - 1.0) - shoulder.moved(&a);
            let along = (wrist.at - shoulder.at) * (want.arm * want.height - 1.0) - (wrist.moved(&a) - shoulder.moved(&a));
            let (s, w) = (&shoulder.moves, &wrist.moves);
            let (ds, da) = (w[SHOULDER] - s[SHOULDER], w[ARM] - s[ARM]);
            let det = s[SHOULDER] * da - s[ARM] * ds;
            a[SHOULDER] = (out * da - s[ARM] * along) / det;
            a[ARM] = (s[SHOULDER] * along - out * ds) / det;
            a
        };
        let off = |a: &Amounts| -> Six {
            let g = self.girths(a);
            std::array::from_fn(|k| (g[k] / self.standard[k] / want.girths[k]).ln())
        };
        // Start from the slopes on the standard body and approach while correcting them with measured values (Broyden's method)
        let mut slope: [Six; 6] = std::array::from_fn(|k| std::array::from_fn(|m| self.slope[m][k]));
        let start = std::array::from_fn(|k| want.girths[k].ln() - self.rib[k] * rib - self.spread[k] * spread);
        let mut s = linear(slope, start);
        let mut e = off(&put(&s, 0.0));
        for _ in 0..12 {
            if e.iter().all(|v| v.abs() < 1e-4) {
                return Ok(put(&s, flesh));
            }
            let step = linear(slope, e.map(|v| -v));
            for k in 0..6 {
                s[k] += step[k];
            }
            let next = off(&put(&s, 0.0));
            let size: f64 = step.iter().map(|v| v * v).sum();
            for k in 0..6 {
                let guess: f64 = (0..6).map(|m| slope[k][m] * step[m]).sum();
                for m in 0..6 {
                    slope[k][m] += (next[k] - e[k] - guess) * step[m] / size;
                }
            }
            e = next;
        }
        Err(Error::NotReached)
    }
}

/// System of 6 linear equations `m x = b` (elimination with row swapping)
fn linear(mut m: [Six; 6], mut b: Six) -> Six {
    for i in 0..6 {
        let largest = (i..6).max_by(|&p, &q| m[p][i].abs().total_cmp(&m[q][i].abs())).unwrap_or(i);
        m.swap(i, largest);
        b.swap(i, largest);
        for r in i + 1..6 {
            let f = m[r][i] / m[i][i];
            for c in i..6 {
                m[r][c] -= f * m[i][c];
            }
            b[r] -= f * b[i];
        }
    }
    for i in (0..6).rev() {
        let rest: f64 = (i + 1..6).map(|c| m[i][c] * b[c]).sum();
        b[i] = (b[i] - rest) / m[i][i];
    }
    b
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn linear_equations() {
        let m: [Six; 6] = std::array::from_fn(|i| std::array::from_fn(|j| ((i * 7 + j * j * 3) % 11) as f64 + if i + j == 5 { 9.0 } else { 0.0 }));
        let x = [1.0, -2.0, 0.5, 3.0, 0.0, 4.0];
        let b = std::array::from_fn(|i| (0..6).map(|j| m[i][j] * x[j]).sum());
        for (got, want) in linear(m, b).iter().zip(x) {
            assert!((got - want).abs() < 1e-10);
        }
    }
}
