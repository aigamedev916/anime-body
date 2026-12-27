//! Twist helper bones. They keep the shoulder, the area above the elbow and the wrist from collapsing thin when arms and hands are twisted around the bone axis.
//!
//! Blending two bone movements by weight pulls the skin between them toward the axis as the twist angle difference grows (0.6 times the cross-section at 80 degrees, half the thickness at 120 degrees).
//! Raising a lowered arm forward is, seen from the arms stretched straight out, mostly a twist around the upper arm axis. At the shoulder, this was concentrated in one spot at the base.
//!
//! - On the base side of the upper arm, bones that move with it and undo all or part of the twist (`Swing`) are placed. The bone nearest the base follows only the arm direction and does not twist
//! - On the forearm, over its whole length from elbow to wrist, more of the forearm twist is undone closer to the elbow (`Swing`), and more of the hand twist is copied closer to the wrist (`Twist`). One point receives both, so `Twist` is attached below `Swing`.
//!   The point of the elbow does not rotate when the forearm is twisted. The wrist `Twist` twists as much as the hand, so no step forms at the wrist boundary
//!
//! Weights of the original bones are moved to these bones by location, to make the differences between neighbors small.
//! Only original bone weights are moved, so without twisting, or without driving the helper bones, the shape is the same as without them.

use crate::grid::V3;

/// Twist copied by a helper bone. Of the rotation of bone `of` (relative to its parent), only the part around the x axis (the direction of the arm stretched straight out) times `share` becomes this bone's rotation relative to its parent.
/// A positive `share` is the same as the roll constraint of VRM `VRMC_node_constraint` (`rollAxis` is X).
///
/// The angle from the rotation quaternion (x, y, z, w) is 2·atan2(x, w) (wrapped to −180 to 180 degrees)
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Twist {
    /// Index of the bone whose twist is read ([`Model::bones`](crate::Model::bones)). If `share` is negative, this bone's parent itself. If positive, it shares this bone's parent, or this bone is attached below a helper bone that undoes that parent's twist
    pub of: usize,
    /// Share copied (−1 to 1). Negative is the share of the parent's twist undone; at −1 it follows only the parent's direction and does not twist
    pub share: f32,
}

/// Bone that gets helper bones
struct Limb {
    name: &'static str,
    /// The bone this bone's length is measured toward. With `twists`, also the bone whose twist is copied
    next: &'static str,
    /// Number of steps from where all the twist is undone to where it returns to the original bone's twist
    steps: usize,
    /// Those two places, with the base of the bone as 0 and the end as 1
    range: [f64; 2],
    /// Whether the far bone's twist is also copied, from 0 to all, in the same steps
    twists: bool,
    /// Share by which steps are brought back, only for skin facing backward from the bone and near the far joint. Otherwise bending then twisting the wrist flips the skin beside the crease
    less: f64,
}
/// Where the above share starts to apply. Fully applied at the far joint
const NEAR: f64 = 0.6;

/// The upper arm finishes undoing early because forearm weights start mixing about 7cm before the elbow.
///
/// When the forearm twist was copied to the far end of the upper arm instead of undone at the elbow, twisting the forearm of a stretched arm swung the point of the elbow sideways into a step.
/// Undoing over half the forearm showed a diagonal groove past the point of the elbow. With 4 steps, the gaps between steps grew thin and the outline waved (0.5mm at 80 degrees)
const LIMBS: [Limb; 2] = [
    Limb { name: "UpperArm", next: "LowerArm", steps: 6, range: [-0.04, 0.65], twists: false, less: 0.0 },
    Limb { name: "LowerArm", next: "Hand", steps: 6, range: [0.05, 1.0], twists: true, less: 0.15 },
];
/// On the upper arm, the range before reaching 0 over which the change in undoing is eased (with the distance between the two places above as 1). Stopping abruptly shows a corner there when a thick arm is twisted a lot
const EASED: f64 = 0.5;

/// Weights small enough to merge. The second is for the shoulder and elbow side (at the shoulder, the two chest bones are merged into one; at most 0.024 at points near the armpit)
const MERGED: [f32; 2] = [0.005, 0.03];

/// From 0 to 1, speeding up gradually only during the first `EASED`
fn eased(t: f64) -> f64 {
    (if t < EASED { t * t / (2.0 * EASED) } else { t - EASED / 2.0 }) / (1.0 - EASED / 2.0)
}

pub(crate) struct Helper {
    pub name: String,
    pub parent: usize,
    /// The original bone and the far bone. Where between their joints to place it (0 to 1)
    pub between: [usize; 2],
    pub at: f64,
    pub twist: Twist,
}

/// Adds helper bones after `bones` and splits the weights from standard body point positions. `None` when bone indices exceed 256
pub(crate) fn split(bones: &[(String, Option<usize>, V3)], points: &[[f32; 3]], index: &mut [[u8; 4]], weight: &mut [[f32; 4]]) -> Option<Vec<Helper>> {
    let find = |name: String| bones.iter().position(|b| b.0 == name);
    let mut helpers = Vec::new();
    for side in ["left", "right"] {
        for Limb { name: limb, next, steps, range: [start, end], twists, less } in LIMBS {
            let (Some(own), Some(of)) = (find(format!("{side}{limb}")), find(format!("{side}{next}"))) else { continue };
            // Index of the first helper bone. `Swing` then `Twist`, each ordered from the one nearest the base
            let first = bones.len() + helpers.len();
            u8::try_from(first + steps * if twists { 2 } else { 1 }).ok()?;
            // Step 0 is the bone that undoes all the twist. The last step is the bone that copies all the far twist, or the original bone
            let bone = |step: usize| match step {
                _ if twists && step > 0 => (first + steps + step - 1) as u8,
                _ if step < steps => (first + step) as u8,
                _ => own as u8,
            };
            let (from, to) = (bones[own].2, bones[of].2);
            let along: V3 = std::array::from_fn(|c| to[c] - from[c]);
            let length: f64 = along.iter().map(|v| v * v).sum();
            for ((p, index), weight) in points.iter().zip(&mut *index).zip(&mut *weight) {
                let Some(k) = (0..4).find(|&k| weight[k] > 0.0 && index[k] == own as u8) else { continue };
                let arm: V3 = std::array::from_fn(|c| f64::from(p[c]) - from[c]);
                let x = (0..3).map(|c| arm[c] * along[c]).sum::<f64>() / length;
                let off: V3 = std::array::from_fn(|c| arm[c] - x * along[c]);
                let back = off[2].min(0.0).powi(2) / off.iter().map(|v| v * v).sum::<f64>().max(1e-18);
                let left = ((end - x) / (end - start)).clamp(0.0, 1.0);
                let step = steps as f64 * (1.0 - if twists { left } else { eased(left) }) * (1.0 - less * back * ((x - NEAR) / (1.0 - NEAR)).clamp(0.0, 1.0));
                let (low, part) = (step as usize, step.fract() as f32 * weight[k]);
                match if part > 0.0 { free(bones, k, index, weight, MERGED[usize::from(left > if twists { 0.5 } else { 0.0 })]) } else { None } {
                    Some(free) => {
                        index[k] = bone(low);
                        (index[free], weight[free]) = (bone(low + 1), part);
                        weight[k] -= part;
                    }
                    // When not splitting, and at points where no slot among the 4 can be freed, use only the nearer one
                    _ => index[k] = bone(step.round() as usize),
                }
            }
            helpers.extend((0..steps).map(|k| Helper {
                name: format!("{side}{limb}Swing{}", k + 1),
                parent: own,
                between: [own, of],
                at: 0.0,
                twist: Twist { of: own, share: k as f32 / steps as f32 - 1.0 },
            }));
            helpers.extend((1..=steps).filter(|_| twists).map(|k| Helper {
                name: format!("{side}{limb}Twist{k}"),
                // Below the bone that undoes at the same step. The last step is not undone
                parent: if k < steps { first + k } else { own },
                between: [own, of],
                at: start + (end - start) * k as f64 / steps as f64,
                twist: Twist { of, share: k as f32 / steps as f32 },
            }));
        }
    }
    Some(helpers)
}

/// Looks for an unused slot other than bone `k`. `index` also holds indices of arm helper bones split earlier (not in `bones`). At a point using 4, of two parent and child bones (shoulder and chest on the upper arm, hand and finger bases on the forearm; both weights small), the smaller weight is merged into the larger to free a slot. Not merged if the merged weight is larger than the split weight (some flank points have almost 0 arm weight).
/// The shape changes slightly only in poses that move the collarbone or fingers (about 500 points on the standard body; within 1.1mm in arm-raising poses on the standard body and two extreme people). Using only the nearer helper bone without merging makes the twist jump between neighboring points and flips faces
fn free(bones: &[(String, Option<usize>, V3)], k: usize, index: &[u8; 4], weight: &mut [f32; 4], merged: f32) -> Option<usize> {
    let used = |i: usize| i != k && weight[i] > 0.0;
    if let Some(i) = (0..4).find(|&i| weight[i] <= 0.0) {
        return Some(i);
    }
    let pairs = (0..4).flat_map(|i| (0..4).map(move |j| (i, j))).filter(|&(i, j)| used(i) && used(j) && bones.get(usize::from(index[i])).is_some_and(|b| b.1 == Some(usize::from(index[j]))));
    let (small, large) = pairs.map(|(i, j)| if weight[i] < weight[j] { (i, j) } else { (j, i) }).min_by(|a, b| weight[a.0].total_cmp(&weight[b.0])).filter(|p| weight[p.0] <= merged.min(weight[k]))?;
    weight[large] += weight[small];
    Some(small)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Chest, shoulder, upper arm, forearm, hand. Each has length 1, and the upper arm base is at 0
    const ARM: [(&str, Option<usize>, f64); 5] = [("upperChest", None, -2.0), ("leftShoulder", Some(0), -1.0), ("leftUpperArm", Some(1), 0.0), ("leftLowerArm", Some(2), 1.0), ("leftHand", Some(3), 2.0)];
    /// Indices of the upper arm `Swing1`, forearm `Swing1` and `Twist1`
    const FIRST: [u8; 3] = [5, 11, 17];

    fn arm() -> Vec<(String, Option<usize>, V3)> {
        ARM.iter().map(|&(n, p, x)| (n.to_owned(), p, [x, 0.0, 0.0])).collect()
    }

    /// Bones and weights after splitting for a point on downward-facing skin. Zero weights are removed; sorted by bone
    fn shared(x: f32, index: [u8; 4], weight: [f32; 4]) -> Vec<(u8, f32)> {
        let (mut i, mut w) = ([index], [weight]);
        split(&arm(), &[[x, -0.02, 0.0]], &mut i, &mut w).unwrap();
        let mut all: Vec<_> = i[0].into_iter().zip(w[0]).filter(|p| p.1 > 0.0).collect();
        all.sort_by_key(|p| p.0);
        all
    }

    fn near(a: &[(u8, f32)], b: &[(u8, f32)]) -> bool {
        a.len() == b.len() && a.iter().zip(b).all(|(a, b)| a.0 == b.0 && (a.1 - b.1).abs() < 1e-5)
    }

    #[test]
    fn helpers_are_named_in_the_order_they_stand_and_give_back_the_twist_at_the_root() {
        let helpers = split(&arm(), &[], &mut [], &mut []).unwrap();
        let named = |limb: &str, kind: &str| (1..=6).map(|k| format!("left{limb}{kind}{k}")).collect::<Vec<_>>();
        assert_eq!(helpers.iter().map(|h| h.name.clone()).collect::<Vec<_>>(), [named("UpperArm", "Swing"), named("LowerArm", "Swing"), named("LowerArm", "Twist")].concat());
        let at = |i: usize| (helpers[i].parent, helpers[i].at, helpers[i].twist);
        assert_eq!(at(0), (2, 0.0, Twist { of: 2, share: -1.0 }));
        assert_eq!(at(9), (3, 0.0, Twist { of: 3, share: -0.5 }));
        // Middle step of the forearm: under the bone that undoes half the forearm twist, copies half the hand twist. The last copies as much as the hand
        assert_eq!(at(14), (5 + 9, 0.05 + (1.0 - 0.05) * 3.0 / 6.0, Twist { of: 4, share: 0.5 }));
        assert_eq!(at(17), (3, 0.05 + (1.0 - 0.05) * 6.0 / 6.0, Twist { of: 4, share: 1.0 }));
    }

    #[test]
    fn the_weight_of_a_limb_goes_over_to_its_helpers_and_nothing_else_changes() {
        let ([upper, swing, twist], whole) = (FIRST, [1.0, 0.0, 0.0, 0.0]);
        // Upper arm: only the full-undo bone at the base, two neighbors in between, the original bone past where undoing ends
        assert!(near(&shared(-0.1, [2, 0, 0, 0], whole), &[(upper, 1.0)]));
        assert!(near(&shared(0.65 - 0.69 * 0.71875, [2, 0, 0, 0], whole), &[(upper + 2, 0.75), (upper + 3, 0.25)]));
        assert!(near(&shared(0.65 - 0.69 * 0.25, [2, 0, 0, 0], whole), &[(2, 0.5), (upper + 5, 0.5)]));
        assert!(near(&shared(0.9, [2, 0, 0, 0], whole), &[(2, 1.0)]));
        // Forearm: all twist undone at the elbow, most hand twist copied at the wrist. Other bone weights are unchanged
        assert!(near(&shared(1.0, [2, 3, 0, 0], [0.4, 0.6, 0.0, 0.0]), &[(2, 0.4), (swing, 0.6)]));
        assert!(near(&shared(1.05 + 0.95 * 0.25, [3, 0, 0, 0], whole), &[(twist, 0.5), (twist + 1, 0.5)]));
        assert!(near(&shared(1.05 + 0.95 / 12.0, [3, 0, 0, 0], whole), &[(swing, 0.5), (twist, 0.5)]));
        assert!(near(&shared(2.0, [3, 4, 0, 0], [0.9, 0.1, 0.0, 0.0]), &[(4, 0.1), (twist + 5, 0.9)]));
        // A point using 4 with no mergeable bones is not split but moved entirely to the nearer bone
        assert!(near(&shared(0.65 - 0.69 * 0.71875, [2, 3, 4, 0], [0.7, 0.1, 0.1, 0.1]), &[(0, 0.1), (4, 0.1), (upper + 2, 0.7), (swing, 0.1)]));
    }

    #[test]
    fn at_the_wrist_skin_at_the_back_goes_over_less() {
        let (mut index, mut weight) = ([[3, 0, 0, 0]; 2], [[1.0, 0.0, 0.0, 0.0]; 2]);
        split(&arm(), &[[2.0, 0.0, 0.02], [2.0, 0.0, -0.02]], &mut index, &mut weight).unwrap();
        // The back is 6 times 0.85 = 5.1: between the 5th and 6th
        let last = FIRST[2] + 5;
        assert_eq!((index[0][0], weight[0][0]), (last, 1.0));
        assert!((index[1][0], index[1][1]) == (last - 1, last) && (weight[1][1] - 0.1).abs() < 1e-5);
    }

    #[test]
    fn four_bones_at_a_point_are_made_three_where_two_of_them_are_small_neighbours() {
        let [upper, swing, twist] = FIRST;
        // Chest and shoulder are merged into the larger shoulder. On the base side, even larger weights are merged
        assert!(near(&shared(0.65 - 0.69 * 0.25, [3, 0, 2, 1], [0.1, 0.02, 0.84, 0.04]), &[(1, 0.06), (2, 0.42), (upper + 5, 0.42), (swing, 0.1)]));
        assert!(near(&shared(1.05 + 0.95 * 0.75, [0, 1, 3, 4], [0.002, 0.004, 0.794, 0.2]), &[(1, 0.006), (4, 0.2), (twist + 3, 0.397), (twist + 4, 0.397)]));
        // If the arm weight is slight, chest and shoulder stay as they are and the arm goes only to the nearer bone
        assert!(near(&shared(0.65 - 0.69 * 0.25, [3, 0, 2, 1], [0.1, 0.02, 0.01, 0.87]), &[(0, 0.02), (1, 0.87), (upper + 5, 0.01), (swing, 0.1)]));
        assert!(near(&shared(1.05 + 0.95 * 0.76, [0, 1, 3, 4], [0.02, 0.04, 0.74, 0.2]), &[(0, 0.02), (1, 0.04), (4, 0.2), (twist + 4, 0.74)]));
        // Arm helper bones split earlier are not merge partners
        let mut weight = [0.1, 0.2, 0.3, 0.4];
        assert_eq!(free(&arm(), 0, &[3, upper, 1, 4], &mut weight, 1.0), None);
    }

    #[test]
    fn bones_that_are_not_there_get_no_helpers() {
        let bones = [("hips".to_owned(), None, [0.0; 3])];
        assert!(split(&bones, &[[0.0; 3]], &mut [[0; 4]], &mut [[1.0, 0.0, 0.0, 0.0]]).unwrap().is_empty());
    }
}
