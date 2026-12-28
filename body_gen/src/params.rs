//! Input items. The ranges of values, and of combinations of items, are also decided here.

use crate::error::inward;
use crate::solve::Ratios;
use crate::{Error, FACE_MOVEMENTS, FORMS};

/// One input item
#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    /// Name (such as `"height_cm"`). Ending in `_cm` is cm; face items ending in `_mm` and `_deg` are differences from the standard face (mm and degrees); of those ending in `_pct`, the two of fullness are 0 as standard and 100 for a fat face and body, and those of the eyes are % larger or smaller than the standard eye; `iris_left_` and `iris_right_` are the color of an iris (hue in degrees, saturation and brightness in %); others are ratios to the standard body
    pub name: &'static str,
    /// English label
    pub label: &'static str,
    /// Standard body value. Used when nothing is set
    pub standard: f64,
    /// Smallest value allowed
    pub min: f64,
    /// Largest value allowed
    pub max: f64,
}

const fn item(name: &'static str, label: &'static str, standard: f64, min: f64, max: f64) -> Item {
    Item { name, label, standard, min, max }
}

impl Item {
    /// Unit written in messages (" cm" and so on. Empty for ratio items)
    pub fn unit(&self) -> &'static str {
        match self.name {
            n if n.ends_with("_cm") => " cm",
            n if n.ends_with("_mm") => " mm",
            n if n.ends_with("_deg") => " degrees",
            n if n.ends_with("_pct") => " %",
            _ => "",
        }
    }

    /// Whether the item is a choice: only whole numbers are allowed
    pub fn whole(&self) -> bool {
        [IRIS_DETAIL, HIGHLIGHT].iter().any(|&i| self.name == ITEMS[i].name)
    }
}

/// All items. The first 10 are body shape, the next 12 the face, then body fullness, and the last 15 the form of the eyes, the colors and the drawing of the irises and the highlights on them. The ranges go as far as people combining the extremes have no flipped faces and no creases absent from the standard body over 12 degrees (14 at body fullness 50; 24 beside eyes of another form, 34 at the edge of their lids) (provisional)
pub const ITEMS: [Item; 38] = [
    item("height_cm", "Height", 156.09, 144.0, 180.0),
    item("bust_cm", "Bust", 65.90, 57.1, 79.6),
    item("waist_cm", "Waist", 49.91, 44.8, 59.9),
    item("hip_cm", "Hips", 77.58, 69.8, 89.3),
    item("thigh_cm", "Thigh", 45.18, 40.6, 52.0),
    item("calf_cm", "Calf", 29.38, 25.8, 33.8),
    item("neck_cm", "Neck", 23.52, 20.6, 27.1),
    item("shoulder_width", "Shoulder width", 1.0, 0.95, 1.12),
    item("leg_length", "Leg length (as a share of height)", 1.0, 0.95, 1.05),
    item("arm_length", "Arm length (as a share of height)", 1.0, 0.93, 1.08),
    item("face_width_mm", "Face width", 0.0, -6.0, 7.0),
    item("jaw_width_mm", "Jaw width", 0.0, -8.0, 6.0),
    item("chin_length_mm", "Chin length", 0.0, -5.0, 6.0),
    item("chin_forward_mm", "Chin projection", 0.0, -4.0, 4.0),
    item("nose_forward_mm", "Nose projection", 0.0, -4.0, 3.0),
    item("nose_length_mm", "Nose length", 0.0, -3.0, 4.0),
    item("mouth_width_mm", "Mouth width", 0.0, -8.0, 8.0),
    item("mouth_height_mm", "Mouth position", 0.0, -4.0, 4.0),
    item("eye_spacing_mm", "Eye spacing", 0.0, -4.0, 6.0),
    item("eye_height_mm", "Eye height", 0.0, -5.0, 5.0),
    item("eye_tilt_deg", "Eye tilt", 0.0, -8.0, 6.0),
    item("face_fat_pct", "Face fullness", 0.0, -20.0, 100.0),
    item("body_fat_pct", "Body fullness", 0.0, 0.0, 50.0),
    item("eye_size_pct", "Eye size", 0.0, -15.0, 13.0),
    item("eye_width_pct", "Eye width", 0.0, -12.0, 12.0),
    item("eye_open_pct", "Eye opening", 0.0, -28.0, 20.0),
    item("eye_corner_mm", "Outer eye corner height", 0.0, -5.0, 5.0),
    item("upper_lid_mm", "Upper lid peak, outward", 0.0, -2.0, 2.0),
    item("lower_lid_mm", "Lower lid height", 0.0, -2.0, 3.0),
    item("iris_size_pct", "Iris size", 0.0, -18.0, 14.0),
    item("iris_left_hue_deg", "Left iris hue", 86.0, 0.0, 360.0),
    item("iris_left_saturation_pct", "Left iris saturation", 37.0, 0.0, 100.0),
    item("iris_left_brightness_pct", "Left iris brightness", 74.0, 10.0, 100.0),
    item("iris_right_hue_deg", "Right iris hue", 86.0, 0.0, 360.0),
    item("iris_right_saturation_pct", "Right iris saturation", 37.0, 0.0, 100.0),
    item("iris_right_brightness_pct", "Right iris brightness", 74.0, 10.0, 100.0),
    item("iris_detail", "Iris drawing", 0.0, 0.0, 2.0),
    item("iris_highlight", "Iris highlights", 1.0, 0.0, 1.0),
];
const HEIGHT: usize = 0;
const BUST: usize = 1;
const WAIST: usize = 2;
const HIP: usize = 3;
const THIGH: usize = 4;
const SHOULDER: usize = 7;
const LEG: usize = 8;
const ARM: usize = 9;
/// Number of body shape items. Face items start at this number, in the same order as [`FACE_MOVEMENTS`]; the last two are eye tilt and fullness. The form of the eyes comes after the body fullness, so that the numbers of the others, which the random sequences are made from, stay
const BODY: usize = 10;
const TILT: usize = 20;
const FAT: usize = 21;
const BODY_FAT: usize = 22;
const SIZE: usize = 23;
const WIDTH: usize = 24;
const OPEN: usize = 25;
const CORNER: usize = 26;
const IRIS_SIZE: usize = 29;
/// The three numbers of the left iris, then those of the right one
pub(crate) const IRIS: usize = 30;
/// 0 plain, 1 with fibres, 2 detailed
const IRIS_DETAIL: usize = 36;
/// 0 without, 1 with
const HIGHLIGHT: usize = 37;
/// The six girth items
const GIRTHS: std::ops::RangeInclusive<usize> = 1..=6;

/// A range determined by another item. `item` lies between two straight lines determined by the value of `by` (as ratios to the standard body, or as they are where the standard value is 0)
struct Pair {
    item: usize,
    by: usize,
    /// Min and max: the value when `by` is 0, and the increase when `by` increases by 1
    low: (f64, f64),
    high: (f64, f64),
}

/// Combination ranges. An item decided in an earlier row becomes `by` in a later row
const PAIRS: [Pair; 7] = [
    // A thicker waist means a thicker ribcage (here 70% of the waist change). The bust starts at 0.92 times that; below what the breasts can lose, solve.rs makes the ribcage itself thinner
    // The upper limit is 1.178 times at the standard waist and 1.073 times at the narrowest (larger on a narrow torso makes the left and right skin pass through each other in the cleavage)
    Pair { item: BUST, by: WAIST, low: (0.92 * 0.3, 0.92 * 0.7), high: (0.148, 1.03) },
    // The hips surround both thighs, so there is no shape too narrow compared with the thighs
    Pair { item: HIP, by: THIGH, low: (0.0, 0.95), high: (0.0, 1.12) },
    // With a thick torso and narrow shoulders, the lowered arms go into the torso
    Pair { item: SHOULDER, by: BUST, low: (0.95 - 1.0 / 6.0, 1.0 / 6.0), high: (f64::MAX, 0.0) },
    Pair { item: SHOULDER, by: WAIST, low: (0.95 - 0.25, 0.25), high: (f64::MAX, 0.0) },
    // The size of the eye is width and opening at once: the sums stay within what the skin beside the eye can follow
    Pair { item: WIDTH, by: SIZE, low: (-15.0, -1.0), high: (13.0, -1.0) },
    Pair { item: OPEN, by: SIZE, low: (-28.0, -1.0), high: (20.0, -1.0) },
    // In a narrow eye a large iris would come out of the inner corner
    Pair { item: IRIS_SIZE, by: WIDTH, low: (-19.0, 0.0), high: (14.0, 1.0) },
];
/// Allowance for error when the end values are written as decimals
const ROUNDING: f64 = 1e-9;

/// Input for one person. Every item always has a value
#[derive(Debug, Clone, PartialEq)]
pub struct Params {
    values: [f64; ITEMS.len()],
}

impl Default for Params {
    fn default() -> Self {
        Self::standard()
    }
}

impl Params {
    /// Every item at the standard body value
    pub fn standard() -> Self {
        Params { values: std::array::from_fn(|i| ITEMS[i].standard) }
    }

    /// Changes one item. Other items do not move. A value out of range is an error, not rounded.
    ///
    /// Ranges determined by combinations, like bust and waist, are checked by [`Library::build`](crate::Library::build) (to know in advance, use [`Params::range`]).
    pub fn set(&mut self, name: &str, value: f64) -> Result<(), Error> {
        let i = index(name)?;
        let item = &ITEMS[i];
        if !within(value, (item.min, item.max)) || item.whole() && value.fract() != 0.0 {
            return Err(Error::OutOfRange { item, value, min: item.min, max: item.max, by: Vec::new() });
        }
        self.values[i] = value;
        Ok(())
    }

    /// Current value of an item
    pub fn get(&self, name: &str) -> Result<f64, Error> {
        Ok(self.values[index(name)?])
    }

    /// All items with their current values
    pub fn iter(&self) -> impl Iterator<Item = (&'static Item, f64)> + '_ {
        ITEMS.iter().zip(self.values)
    }

    /// Range (min, max) allowed for this item when the other items keep their current values.
    /// If the other items are already a combination out of range, the min may exceed the max
    pub fn range(&self, name: &str) -> Result<(f64, f64), Error> {
        Ok(self.limits(index(name)?))
    }

    fn limits(&self, i: usize) -> (f64, f64) {
        let (mut low, mut high) = (ITEMS[i].min, ITEMS[i].max);
        for pair in &PAIRS {
            if pair.item == i {
                let ends = self.between(pair);
                (low, high) = (low.max(ends.0), high.min(ends.1));
            } else if pair.by == i {
                // Where this stays between the two lines with the other item at its current value
                let place = |(at, rise): (f64, f64)| (self.ratio(pair.item) - at) / rise * one(i);
                let (mut from, mut to) = (if pair.high.1 == 0.0 { f64::MIN } else { place(pair.high) }, place(pair.low));
                if pair.low.1 < 0.0 {
                    (from, to) = (to, from);
                }
                (low, high) = (low.max(from), high.min(to));
            }
        }
        (low, high)
    }

    /// Multiplies all six girth items (bust, waist, hips, thigh, calf, neck) by the same number.
    /// If any one would leave its range, it is an error and nothing changes
    pub fn scale_girths(&mut self, factor: f64) -> Result<(), Error> {
        let low = GIRTHS.map(|i| ITEMS[i].min / self.values[i]).fold(0.0, f64::max);
        let high = GIRTHS.map(|i| ITEMS[i].max / self.values[i]).fold(f64::MAX, f64::min);
        if !within(factor, (low, high)) {
            let (min, max) = inward((low, high));
            return Err(Error::Factor { value: factor, min, max });
        }
        for i in GIRTHS {
            self.values[i] *= factor;
        }
        Ok(())
    }

    /// Varies only the items in `names`, within range. Other items keep the standard body value.
    /// The same `seed` and `names` always give the same values.
    ///
    /// Values are in units of 0.01 cm, 0.01 mm, 0.01 degrees or 0.01 % (0.001 for ratio items). Among those within the combination ranges, each is about equally likely. Not by how common body shapes are among people.
    pub fn random(seed: u64, names: &[&str]) -> Result<Self, Error> {
        let chosen = names.iter().map(|n| index(n)).collect::<Result<Vec<_>, _>>()?;
        let mut p = Self::standard();
        // Redraw until within the combination ranges. Each item has its own random sequence, so the order written does not matter
        // The form of the eyes is drawn by itself: a draw that does not fit there leaves the body as it is
        for form in [false, true] {
            p.draw(seed, chosen.iter().copied().filter(|&i| (i > BODY_FAT) == form).collect(), form);
        }
        p.check().map(|()| p)
    }

    fn draw(&mut self, seed: u64, chosen: Vec<usize>, form: bool) {
        for turn in 0..10_000u64 {
            for &i in &chosen {
                let (item, unit) = (&ITEMS[i], if ITEMS[i].unit().is_empty() { 1000.0 } else { 100.0 });
                // Face items use sequence numbers that do not overlap those of body items. Body items get the same values from the same seed even when items are added
                let column = if i < BODY { turn * BODY as u64 + i as u64 + 1 } else { (i as u64) << 32 | turn };
                let share = scramble(seed.wrapping_add(scramble(column)));
                let share = (share >> 11) as f64 / (1u64 << 53) as f64;
                let value = item.min + (item.max - item.min) * share;
                // Every choice comes as often as the others
                self.values[i] = if item.whole() { item.min + (share * (item.max - item.min + 1.0)).floor() } else { ((value * unit).round() / unit).clamp(item.min, item.max) };
            }
            if PAIRS.iter().filter(|pair| (pair.item > BODY_FAT) == form).all(|pair| within(self.values[pair.item], self.between(pair))) {
                return;
            }
        }
    }

    /// When a combination of items is out of range, moves it until in range. Returns the items moved and their values before the move (empty if nothing moved).
    ///
    /// Only bust, hips, shoulder width, eye width, eye opening and iris size, whose ranges depend on other items, move; waist, thigh, eye size and other items do not. They move just to the end of the range (inward in units of 0.001).
    /// [`Library::build`](crate::Library::build) does not move them by itself and returns an error. An item left at the standard value can go out of range because others changed, so call this before building if you want it handled.
    pub fn fit(&mut self) -> Vec<(&'static Item, f64)> {
        let before = self.values;
        for pair in &PAIRS {
            let ends = self.between(pair);
            if !within(self.values[pair.item], ends) {
                let (low, high) = inward(ends);
                self.values[pair.item] = self.values[pair.item].clamp(low, high);
            }
        }
        (0..ITEMS.len()).filter(|&i| self.values[i] != before[i]).map(|i| (&ITEMS[i], before[i])).collect()
    }

    /// Whether the item combinations are within range. If not, the error names an item that fits by changing it alone, and its range
    pub(crate) fn check(&self) -> Result<(), Error> {
        let broken: Vec<&Pair> = PAIRS.iter().filter(|pair| !within(self.values[pair.item], self.between(pair))).collect();
        let sides = broken.iter().flat_map(|pair| [pair.item, pair.by]);
        // Items whose fitting range is empty (two other conditions cannot both hold) are not named
        let usable = |&i: &usize| { let (min, max) = inward(self.limits(i)); min <= max };
        let Some(i) = sides.clone().find(usable).or(sides.clone().next()) else {
            return Ok(());
        };
        let (min, max) = inward(self.limits(i));
        let narrows = |pair: &&Pair| {
            let alone = |v: f64| Params { values: std::array::from_fn(|k| if k == i { v } else { self.values[k] }) };
            [ITEMS[i].min, ITEMS[i].max].iter().any(|&v| { let p = alone(v); !within(p.values[pair.item], p.between(pair)) })
        };
        let by = PAIRS.iter().filter(|pair| pair.item == i || pair.by == i).filter(narrows);
        let by = by.map(|pair| if pair.item == i { pair.by } else { pair.item }).map(|k| (&ITEMS[k], self.values[k])).collect();
        Err(Error::OutOfRange { item: &ITEMS[i], value: self.values[i], min, max, by })
    }

    /// Ratio to the standard body, or the value itself where that of the standard body is 0
    fn ratio(&self, i: usize) -> f64 {
        self.values[i] / one(i)
    }

    /// Amounts of the movements that change the face (lengths in m, fullness with 100 as 1). `turn` is a and b that turn the tilt t seen from the front into the angle atan2(a sin t, cos t + b sin t) within the face surface
    pub(crate) fn face(&self, turn: [f64; 2]) -> [f64; FACE_MOVEMENTS.len()] {
        let (sin, cos) = self.values[TILT].to_radians().sin_cos();
        let angle = (turn[0] * sin).atan2(cos + turn[1] * sin);
        // Only eye tilt has two movements
        std::array::from_fn(|m| match BODY + m {
            i if i < TILT => self.values[i] / 1000.0,
            TILT => angle.sin(),
            FAT => 1.0 - angle.cos(),
            i if i == FAT + 1 => self.values[FAT] / 100.0,
            // Width and opening, both with the size, then the lengths of the lids
            i => match i - FAT - 2 {
                0 => (self.values[SIZE] + self.values[WIDTH]) / 100.0,
                1 => (self.values[SIZE] + self.values[OPEN]) / 100.0,
                k => self.values[CORNER + k - 2] / 1000.0,
            },
        })
    }

    /// Shares of the [`FORMS`]. Where the lids come nearer, or the eye becomes wider or narrower, the iris goes back to its own proportions; where the eye opens it grows with it.
    /// `joy_arc` goes with the expression `joy`: without it the arc is lost in a narrow or slanting eye. No more than the narrowest eye takes: with more, the back of the skin shows beside the lashes. The divisors are what the forms were made for
    pub(crate) fn forms(&self) -> [f64; FORMS.len()] {
        let up = |v: f64| v.max(0.0);
        let [open, width, corner, iris] = [OPEN, WIDTH, CORNER, IRIS_SIZE].map(|i| self.values[i]);
        [up(-open) / 28.0, up(-width) / 12.0, up(width) / 12.0, up(iris) / 14.0, up(-iris) / 18.0, (0.022 * up(-open) + 0.09 * up(corner)).min(0.62)]
    }

    /// Hue (degrees), saturation and brightness (0 to 1) of the left and the right iris. `None` for the standard color
    pub(crate) fn irises(&self) -> [Option<[f64; 3]>; 2] {
        [IRIS, IRIS + 3].map(|at| {
            let own = at..at + 3;
            let changed = own.clone().any(|i| self.values[i] != ITEMS[i].standard);
            changed.then(|| [self.values[at], self.values[at + 1] / 100.0, self.values[at + 2] / 100.0])
        })
    }

    /// Which drawing of the iris
    pub(crate) fn iris_detail(&self) -> usize {
        self.values[IRIS_DETAIL] as usize
    }

    /// Whether the irises have their white highlights
    pub(crate) fn highlight(&self) -> bool {
        self.values[HIGHLIGHT] != 0.0
    }

    /// Range of `pair.item` determined by the current value of `pair.by`
    fn between(&self, pair: &Pair) -> (f64, f64) {
        let item = &ITEMS[pair.item];
        let end = |(at, rise): (f64, f64)| (at + rise * self.ratio(pair.by)) * one(pair.item);
        (end(pair.low).max(item.min), end(pair.high).min(item.max))
    }

    /// Turns into ratios to the standard body
    pub(crate) fn ratios(&self) -> Ratios {
        let r: [f64; BODY] = std::array::from_fn(|i| self.ratio(i));
        Ratios { height: r[HEIGHT], girths: std::array::from_fn(|k| r[GIRTHS.start() + k]), shoulder: r[SHOULDER], leg: r[LEG], arm: r[ARM], fat: self.values[BODY_FAT] / 100.0 }
    }
}

/// What a value is divided by to compare it with others
fn one(i: usize) -> f64 {
    if ITEMS[i].standard == 0.0 { 1.0 } else { ITEMS[i].standard }
}

fn index(name: &str) -> Result<usize, Error> {
    ITEMS.iter().position(|i| i.name == name).ok_or_else(|| Error::UnknownItem(name.to_owned()))
}

/// Not a number (NaN) is in no range
fn within(value: f64, (min, max): (f64, f64)) -> bool {
    value >= min - ROUNDING && value <= max + ROUNDING
}

/// Turns a 64-bit number into a scattered 64-bit number (the SplitMix64 finalizer)
fn scramble(seed: u64) -> u64 {
    let mut z = seed.wrapping_add(0x9e37_79b9_7f4a_7c15);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_item_that_is_set_changes() {
        for i in &ITEMS {
            let mut p = Params::standard();
            p.set(i.name, i.max).unwrap();
            for (other, value) in p.iter() {
                assert_eq!(value, if other.name == i.name { i.max } else { other.standard });
            }
        }
    }

    #[test]
    fn combinations_can_be_brought_into_the_range() {
        assert!(Params::standard().fit().is_empty());
        // With all girths at their maximum, the unchanged shoulder width is out of range
        let mut p = Params::standard();
        for i in GIRTHS {
            p.values[i] = ITEMS[i].max;
        }
        let text = p.check().unwrap_err().to_string();
        assert!(text.contains("shoulder_width") && text.contains("waist_cm"), "{text}");
        let moved = p.fit();
        assert_eq!(moved.iter().map(|(i, v)| (i.name, *v)).collect::<Vec<_>>(), [("shoulder_width", 1.0)]);
        assert_eq!(p.get("shoulder_width"), Ok(1.001));
        assert!(p.check().is_ok() && p.fit().is_empty());
        // From any combination of ends, it comes into range
        for ends in 0..32usize {
            let mut p = Params::standard();
            for (bit, i) in [BUST, WAIST, HIP, THIGH, SHOULDER].into_iter().enumerate() {
                p.values[i] = if ends >> bit & 1 == 1 { ITEMS[i].max } else { ITEMS[i].min };
            }
            let before = p.clone();
            p.fit();
            assert!(p.check().is_ok(), "{ends}");
            assert!([WAIST, THIGH].iter().all(|&i| p.values[i] == before.values[i]));
            assert!(p.iter().all(|(i, v)| within(v, (i.min, i.max))));
        }
    }

    #[test]
    fn values_beyond_the_range_are_errors_that_say_the_range() {
        let mut p = Params::standard();
        for (name, value) in [("nose_length_mm", 5.0), ("eye_tilt_deg", -9.0), ("height_cm", 200.0), ("height_cm", f64::NAN), ("arm_length", 0.5), ("neck_cm", f64::INFINITY)] {
            let text = p.set(name, value).unwrap_err().to_string();
            let i = ITEMS.iter().find(|i| i.name == name).unwrap();
            assert!(text.contains(name) && text.contains(i.label) && text.contains(&i.min.to_string()) && text.contains(&i.max.to_string()), "{text}");
        }
        assert_eq!(p, Params::standard());
        assert!(p.set("hight_cm", 150.0).unwrap_err().to_string().contains("hight_cm"));
    }

    #[test]
    fn combinations_are_checked_and_the_range_follows_the_other_items() {
        let mut p = Params::standard();
        assert!(p.check().is_ok());
        for i in &ITEMS {
            let (low, high) = p.range(i.name).unwrap();
            assert!(low >= i.min && low <= i.standard && i.standard <= high && low < high && high <= i.max, "{}", i.name);
        }
        p.set("waist_cm", 59.8).unwrap();
        let text = p.check().unwrap_err().to_string();
        assert!(text.contains("bust_cm") && text.contains("waist_cm"), "{text}");
        for (name, by) in [("bust_cm", "waist_cm"), ("hip_cm", "thigh_cm"), ("waist_cm", "bust_cm"), ("thigh_cm", "hip_cm"), ("shoulder_width", "bust_cm"), ("bust_cm", "shoulder_width"), ("shoulder_width", "waist_cm"), ("waist_cm", "shoulder_width"), ("eye_width_pct", "eye_size_pct"), ("eye_size_pct", "eye_width_pct"), ("eye_open_pct", "eye_size_pct"), ("eye_size_pct", "eye_open_pct")] {
            for end in [0.0, 1.0] {
                let mut p = Params::standard();
                let i = ITEMS.iter().find(|i| i.name == by).unwrap();
                p.set(by, i.min + (i.max - i.min) * end).unwrap();
                // Give the remaining items values that do not get in the way of the two being checked
                for other in ["waist_cm", "bust_cm", "shoulder_width"].into_iter().filter(|o| ![name, by].contains(o)) {
                    let (low, high) = p.range(other).unwrap();
                    p.set(other, (low + high) / 2.0).unwrap();
                }
                let (low, high) = p.range(name).unwrap();
                assert!(low < high);
                for (value, ok) in [(low, true), (high, true), (low - 0.01, false), (high + 0.01, false)] {
                    let fits = p.clone().set(name, value).and_then(|()| {
                        let mut q = p.clone();
                        q.set(name, value)?;
                        q.check()
                    });
                    assert_eq!(fits.is_ok(), ok, "{name} {value} by {by}");
                }
            }
        }
    }

    /// People with varied values for the items involved in combinations, within range
    fn combinations() -> impl Iterator<Item = Params> {
        const N: usize = 7;
        (0..N * N * N * N * N).map(|mut n| {
            let mut p = Params::standard();
            for i in [BUST, WAIST, HIP, THIGH, SHOULDER] {
                p.values[i] = ITEMS[i].min + (ITEMS[i].max - ITEMS[i].min) * (n % N) as f64 / (N - 1) as f64;
                n /= N;
            }
            p
        })
    }

    #[test]
    fn an_error_says_a_range_that_can_be_used_as_it_is_written() {
        let mut errors = 0;
        for mut p in combinations() {
            let mut told = Vec::new();
            while let Err(e) = p.check() {
                let text = e.to_string();
                let Error::OutOfRange { item, min, max, ref by, .. } = e else { panic!("{text}") };
                // An item fixed as written does not come up again
                assert!(!told.contains(&item.name), "{told:?} {text}");
                assert!(min <= max && !by.is_empty() && text.contains(&format!("between {min} and {max}")), "{text}");
                for value in [min, max] {
                    let mut q = p.clone();
                    q.set(item.name, value).unwrap();
                    let again = q.check().err().map(|e| e.to_string());
                    assert!(!again.as_ref().is_some_and(|t| t.starts_with(item.name)), "{text} → {again:?}");
                }
                p.set(item.name, if errors % 2 == 0 { min } else { max }).unwrap();
                told.push(item.name);
                errors += 1;
            }
        }
        assert!(errors > 1000);
    }

    #[test]
    fn an_error_names_what_narrows_the_range() {
        let mut p = Params::standard();
        for (name, value) in [("waist_cm", 57.47), ("bust_cm", 79.6), ("shoulder_width", 0.96)] {
            p.set(name, value).unwrap();
        }
        let text = p.check().unwrap_err().to_string();
        assert_eq!(text, "shoulder_width (Shoulder width) must be between 0.988 and 1.12 when bust_cm (Bust) is 79.6 cm and waist_cm (Waist) is 57.47 cm (it is now 0.96)");
    }

    #[test]
    fn the_readme_lists_the_items_as_they_are() {
        let readme = include_str!("../README.md");
        for i in &ITEMS {
            let row = format!("|`{}`|{}|{}|{}|{}|", i.name, i.label, i.standard, i.min, i.max);
            assert!(readme.contains(&row), "{row}");
        }
        let japanese = include_str!("../README.ja.md");
        for i in &ITEMS {
            let (start, numbers) = (format!("|`{}`|", i.name), format!("|{}|{}|{}|", i.standard, i.min, i.max));
            assert!(japanese.lines().any(|l| l.starts_with(&start) && l.contains(&numbers)), "{start}...{numbers}");
        }
        for pair in &PAIRS {
            let line = |(at, rise): (f64, f64)| {
                let r = |v: f64| (v * 1e4).round() / 1e4;
                if rise == 0.0 { "—".into() } else if rise < 0.0 { format!("{} − x", r(at)) } else if at == 0.0 { format!("{}x", r(rise)) } else if rise == 1.0 { format!("{} + x", r(at)) } else { format!("{} + {}x", r(at), r(rise)) }
            };
            let row = format!("|`{}`|`{}`|{}|{}|", ITEMS[pair.item].name, ITEMS[pair.by].name, line(pair.low), line(pair.high));
            assert!(readme.contains(&row), "{row}");
        }
    }

    #[test]
    fn items_of_the_face_are_amounts_of_its_movements() {
        for (i, name) in FACE_MOVEMENTS.iter().enumerate().take(TILT - BODY) {
            assert_eq!(ITEMS[BODY + i].name, format!("{name}_mm"));
        }
        assert_eq!((ITEMS[TILT].name, ITEMS[FAT].name), ("eye_tilt_deg", "face_fat_pct"));
        assert_eq!((FACE_MOVEMENTS[TILT - BODY + 1], FACE_MOVEMENTS[TILT - BODY + 2]), ("tilt2", "fat"));
        assert_eq!(Params::standard().face([1.2, 0.1]), [0.0; 18]);
        for (k, name) in FACE_MOVEMENTS[15..].iter().enumerate() {
            assert_eq!(ITEMS[CORNER + k].name, format!("{name}_mm"));
        }
        let mut p = Params::standard();
        p.set("jaw_width_mm", -5.0).unwrap();
        p.set("eye_tilt_deg", 6.0).unwrap();
        p.set("face_fat_pct", 40.0).unwrap();
        let (a, angle) = (p.face([1.2, 0.1]), (1.2 * 6f64.to_radians().tan() / (1.0 + 0.1 * 6f64.to_radians().tan())).atan());
        assert!([a[1] + 0.005, a[10] - angle.sin(), a[11] - 1.0 + angle.cos(), a[12] - 0.4].iter().all(|d| d.abs() < 1e-15));
        assert!(a.iter().enumerate().all(|(i, &v)| (v != 0.0) == [1, 10, 11, 12].contains(&i)));
    }

    #[test]
    fn items_of_the_eyes_are_amounts_too() {
        assert_eq!([SIZE, WIDTH, OPEN, CORNER, IRIS_SIZE, IRIS, IRIS + 3].map(|i| ITEMS[i].name), ["eye_size_pct", "eye_width_pct", "eye_open_pct", "eye_corner_mm", "iris_size_pct", "iris_left_hue_deg", "iris_right_hue_deg"]);
        let mut p = Params::standard();
        assert_eq!((p.forms(), p.irises()), ([0.0; 6], [None; 2]));
        for (name, value) in [("eye_size_pct", 5.0), ("eye_width_pct", -6.0), ("eye_open_pct", -14.0), ("eye_corner_mm", 2.0), ("lower_lid_mm", 3.0), ("iris_size_pct", 7.0), ("iris_right_hue_deg", 210.0)] {
            p.set(name, value).unwrap();
        }
        let near = |a: &[f64], b: &[f64]| a.len() == b.len() && std::iter::zip(a, b).all(|(a, b)| (a - b).abs() < 1e-12);
        assert!(near(&p.face([1.2, 0.1])[13..], &[-0.01, -0.09, 0.002, 0.0, 0.003]));
        assert!(near(&p.forms(), &[0.5, 0.5, 0.0, 0.5, 0.0, 0.488]));
        assert_eq!(p.irises(), [None, Some([210.0, 0.37, 0.74])]);
        assert!(p.set("iris_detail", 1.5).unwrap_err().to_string().contains("must be a whole number between 0 and 2"));
        assert_eq!((p.set("iris_detail", 2.0), p.iris_detail()), (Ok(()), 2));
        assert!(p.highlight() && p.set("iris_highlight", 0.5).is_err());
        assert_eq!((p.set("iris_highlight", 0.0), p.highlight()), (Ok(()), false));
        // A larger eye leaves less room for a wider one, and `fit` takes it back
        p.set("eye_size_pct", 13.0).unwrap();
        p.set("eye_width_pct", 12.0).unwrap();
        assert_eq!((p.range("eye_width_pct"), p.range("eye_size_pct")), (Ok((-7.0, 0.0)), Ok((-14.0, 1.0))));
        assert_eq!(p.fit().iter().map(|(i, v)| (i.name, *v)).collect::<Vec<_>>(), [("eye_width_pct", 12.0)]);
        assert_eq!(p.get("eye_width_pct"), Ok(0.0));
        // and a narrow one less for a large iris
        p.set("eye_width_pct", -12.0).unwrap();
        assert_eq!((p.range("iris_size_pct"), p.range("eye_width_pct")), (Ok((-18.0, 2.0)), Ok((-7.0, 0.0))));
    }

    #[test]
    fn girths_together() {
        let mut p = Params::standard();
        p.scale_girths(1.1).unwrap();
        for (i, value) in p.iter() {
            let factor = if i.unit() == " cm" && i.name != "height_cm" { 1.1 } else { 1.0 };
            assert_eq!(value, i.standard * factor);
        }
        let before = p.clone();
        for wrong in [1.5, 0.5, 0.0, -1.0, f64::NAN, f64::INFINITY] {
            assert!(p.scale_girths(wrong).is_err());
            assert_eq!(p, before);
        }
        // The end numbers written in the error can be used as they are
        for at in [0.92, 1.0, 1.1] {
            let mut p = Params::standard();
            p.scale_girths(at).unwrap();
            let Err(Error::Factor { min, max, .. }) = p.scale_girths(9.0) else { panic!() };
            for (value, ok) in [(min, true), (max, true), (min - 0.001, false), (max + 0.001, false)] {
                assert_eq!(p.clone().scale_girths(value).is_ok(), ok, "{value}");
            }
        }
    }

    #[test]
    fn chance_touches_only_what_is_named_and_can_be_repeated() {
        assert_eq!(Params::random(1, &[]).unwrap(), Params::standard());
        let p = Params::random(7, &["height_cm", "waist_cm"]).unwrap();
        assert_eq!(p, Params::random(7, &["waist_cm", "height_cm"]).unwrap());
        assert_ne!(p, Params::random(8, &["height_cm", "waist_cm"]).unwrap());
        for (i, value) in p.iter() {
            assert_eq!(value == i.standard, !["height_cm", "waist_cm"].contains(&i.name));
        }
        let all: Vec<&str> = ITEMS.iter().map(|i| i.name).collect();
        for seed in 0..500 {
            let p = Params::random(seed, &all).unwrap();
            p.check().unwrap();
            assert!(p.iter().all(|(i, v)| (i.min..=i.max).contains(&v)));
        }
        assert!(Params::random(1, &["jaw"]).is_err());
        // While each item's range stays the same, the same seed gives the same person across versions
        let values: Vec<f64> = Params::random(1, &all).unwrap().iter().map(|(_, v)| v).collect();
        assert_eq!(values[..BODY], [147.02, 79.1, 51.51, 85.97, 50.99, 30.41, 25.75, 1.024, 0.991, 0.972]);
        assert_eq!(values[BODY..SIZE], [-1.02, -5.24, 4.93, 2.34, 0.08, -1.04, 3.04, 0.9, 4.23, -0.52, 1.35, 88.42, 48.48]);
        // Adding face items leaves the body items the same
        let body = Params::random(1, &all[..BODY]).unwrap();
        assert!(body.iter().zip(&values).take(BODY).all(|((_, a), b)| a == *b) && body.iter().skip(BODY).all(|(i, v)| v == i.standard));
    }
}
