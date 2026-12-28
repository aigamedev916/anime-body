//! Builds a human body model in memory from numbers such as height, girth and face width.
//!
//! ```no_run
//! use body_gen::{Library, Params, Triangles};
//!
//! let data = std::fs::read("body_gen.bin")?;            // Read the data file only once, at the start
//! let lib = Library::load(&data)?;
//! let mut p = Params::standard();                       // Every item has the standard body value
//! p.set("height_cm", 165.0)?;                           // Write only the items to change. Out of range is an error
//! let model = lib.build(&p, Triangles::Light)?;
//! println!("{} points", model.points.len());
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! - The items and ranges are in [`ITEMS`]. Items not set keep the standard body value. Changing one does not move the others
//! - Random numbers are used only when you write a seed and items in [`Params::random`]
//! - It does not touch files or the network. The same input always gives the same result
//! - For use from C, see [`capi`] and `include/body_gen.h`

pub mod capi;
mod data;
mod error;
mod gaze;
mod grid;
mod iris;
mod lids;
mod model;
mod params;
mod solve;
mod tape;
mod twist;

pub use error::Error;
pub use gaze::EYES;
pub use model::{Bone, Expression, Image, Look, Model, Part, Picture, Skin, Triangles};
pub use params::{Item, Params, ITEMS};
pub use twist::Twist;

use data::{below, ranges, Table};
use grid::{Change, Grid, V3};
use std::ops::Range;

/// Movements that change the body. Scaling and summing them turns the standard body into another body shape
const MOVEMENTS: [&str; 21] = ["leg", "trunk", "foot", "arm", "hand", "shoulder", "calf", "thigh", "hip", "waist", "rib", "upper_arm", "neck", "spread", "fat", "short", "broad", "short_broad", "short_fat", "broad_fat", "thigh_fat"];
/// Number of columns of the `movement` table
const COLUMNS: usize = 3 * MOVEMENTS.len();
/// Movements that change the breast size, on a fine grid covering only the chest. In order: the part that shrinks, the part that enlarges up to medium, and the part beyond that
const BREAST_MOVEMENTS: [&str; 3] = ["smaller", "larger", "largest"];
const BREAST_COLUMNS: usize = 3 * BREAST_MOVEMENTS.len();
/// Number of amounts that determine the body shape. [`BREAST_MOVEMENTS`] follow [`MOVEMENTS`]
const AMOUNTS: usize = MOVEMENTS.len() + BREAST_MOVEMENTS.len();
/// Movements that change the face. The first 10 are per 1m of length of a face item. The two `tilt` ones are the sin and 1−cos of the eye tilt angle. `fat` is per fullness 100. The last five are the form of the eyes: width and opening per 100%, the rest per 1m
const FACE_MOVEMENTS: [&str; 18] = [
    "face_width", "jaw_width", "chin_length", "chin_forward", "nose_forward", "nose_length", "mouth_width", "mouth_height", "eye_spacing", "eye_height", "tilt", "tilt2", "fat",
    "eye_width", "eye_open", "eye_corner", "upper_lid", "lower_lid",
];
const FACE_COLUMNS: usize = 3 * FACE_MOVEMENTS.len();

/// What a face with other eyes needs besides the movement of its grid. The first five move iris and highlights before they go through the grid; the last is added to the expression `joy`
pub(crate) const FORMS: [&str; 6] = ["iris_tall", "iris_wide", "iris_slim", "iris_big", "iris_little", "joy_arc"];

/// Points (lowest index first) and how each moves
type Moves = (Vec<u32>, Vec<[f32; 3]>);

/// For one triangle count. Only the first `points` points are used
struct Version {
    points: usize,
    triangles: Vec<[u32; 3]>,
    parts: Vec<Range<usize>>,
    tangents: Vec<[f32; 4]>,
    look: Look,
}

/// The loaded data. One is enough to build any number of people
pub struct Library {
    /// Standard body points, ordered as those used by the light mesh, those added for the standard one, then the rest
    points: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    shade: Vec<[f32; 4]>,
    uv: Vec<[f32; 2]>,
    bone_index: Vec<[u8; 4]>,
    bone_weight: Vec<[f32; 4]>,
    bones: Vec<(String, Option<usize>, V3)>,
    /// Twist helper bones, placed after `bones`
    helpers: Vec<twist::Helper>,
    parts: Vec<(String, Picture)>,
    versions: [Version; 3],
    /// Name, moving points (lowest index first), movement amounts
    expressions: Vec<(String, Vec<u32>, Vec<[f32; 3]>)>,
    /// In the order of [`FORMS`]
    forms: Vec<Moves>,
    iris: iris::Irises,
    lids: lids::Lids,
    /// Whether a point is of an iris or of its highlights
    in_iris: Vec<bool>,
    grid: Grid,
    /// Movement in x, y and z at each grid node
    movement: Vec<[f64; COLUMNS]>,
    breast_grid: Grid,
    breast_movement: Vec<[f64; BREAST_COLUMNS]>,
    solver: solve::Solver,
    face_grid: Grid,
    /// The movements in x, y and z at each node of the face grid
    face_movement: Vec<[f64; FACE_COLUMNS]>,
    /// Two numbers that turn the eye tilt seen from the front into an angle within the face surface ([`Params::face`])
    face_turn: [f64; 2],
}

impl Library {
    /// Reads the contents of the data file. Also checks here that everything is present and that indices and such are correct
    pub fn load(bytes: &[u8]) -> Result<Self, Error> {
        let wrong = |what: &str| Error::Data(what.to_owned());
        let data = Table::open(bytes)?;
        let points: Vec<[f32; 3]> = data.rows("points")?;
        let normals: Vec<[f32; 3]> = data.rows("normals")?;
        let shade: Vec<[f32; 4]> = data.rows("shade")?;
        let uv: Vec<[f32; 2]> = data.rows("uv")?;
        let mut bone_index: Vec<[u8; 4]> = data.rows("bone_index")?;
        let mut bone_weight: Vec<[f32; 4]> = data.rows("bone_weight")?;
        let n = points.len();
        if [normals.len(), shade.len(), uv.len(), bone_index.len(), bone_weight.len()] != [n; 5] {
            return Err(wrong("the per-point data counts do not match"));
        }

        let place: Vec<V3> = data.rows("bone_place")?;
        let parent: Vec<u32> = data.list("bone_parent")?;
        let names = data.names("bone_name")?;
        if place.len() != names.len() || parent.len() != names.len() || bone_index.iter().flatten().any(|&b| b as usize >= names.len()) {
            return Err(wrong("the bone counts do not match"));
        }
        // Parents always come first. The top bone lists itself as its parent
        if parent.iter().enumerate().any(|(i, &p)| p as usize > i) {
            return Err(wrong("the bone parent order is wrong"));
        }
        let bones: Vec<(String, Option<usize>, V3)> = names
            .into_iter()
            .zip(parent.iter().enumerate().map(|(i, &p)| (p as usize != i).then_some(p as usize)))
            .zip(place)
            .map(|((name, parent), place)| (name, parent, place))
            .collect();
        let helpers = twist::split(&bones, &points, &mut bone_index, &mut bone_weight).ok_or_else(|| wrong("too many bones"))?;

        let names = data.names("part_name")?;
        let pictures = data.list::<u8>("part_picture")?;
        if names.len() != pictures.len() {
            return Err(wrong("the part counts do not match"));
        }
        let parts = names
            .into_iter()
            .zip(pictures)
            .map(|(name, k)| match k {
                0 => Ok((name, Picture::Body)),
                1 => Ok((name, Picture::Head)),
                2 => Ok((name, Picture::Features)),
                _ => Err(wrong("wrong image number for a part")),
            })
            .collect::<Result<Vec<_>, _>>()?;
        let image = |name: &str| Image::read(name, data.list(name)?);
        let colours: [f32; 12] = flat(&data.rows::<f32, 3>("skin_colour")?).ok_or_else(|| wrong("the skin color counts do not match"))?;
        let [shadow, band, shadow2, light_colour] = std::array::from_fn(|k| std::array::from_fn(|c| colours[3 * k + c]));
        let numbers = data.list::<f32>("skin_number")?;
        let &[border, blur, band_range, border2, blur2] = numbers.as_slice() else {
            return Err(wrong("the skin shading counts do not match"));
        };
        let skin = Skin { shadow, border, blur, band, band_range, shadow2, border2, blur2, matcap: image("matcap")? };
        let colours = [image("colour_body")?, image("colour_head")?, image("colour_parts")?];
        let light = image("light")?;
        let version = |name: &str| -> Result<Version, Error> {
            let triangles: Vec<[u32; 3]> = data.rows(&format!("triangles_{name}"))?;
            let count = data.list::<u32>(&format!("points_{name}"))?.first().map_or(0, |&c| c as usize);
            if count > n {
                return Err(wrong("too many points in use"));
            }
            below("triangle", &triangles, count)?;
            let parts = ranges("part", &data.list(&format!("parts_{name}"))?, parts.len(), triangles.len())?;
            let tangents: Vec<[f32; 4]> = data.rows(&format!("tangents_{name}"))?;
            if tangents.len() != count {
                return Err(wrong("the tangent counts do not match"));
            }
            let normal_maps = [image(&format!("normal_body_{name}"))?, image(&format!("normal_head_{name}"))?, image(&format!("normal_parts_{name}"))?];
            let look = Look { colours: colours.clone(), normal_maps, light: light.clone(), light_colour, skin: skin.clone() };
            Ok(Version { points: count, triangles, parts, tangents, look })
        };
        // Names of the tables in the data file, in the order of Triangles
        let versions = [version("70k")?, version("140k")?, version("original")?];

        let grid = Grid::read(&data, "grid")?;
        let movement: Vec<[f64; COLUMNS]> = data.rows("movement")?;
        if movement.len() != grid.len() || data.names("movement_name")? != MOVEMENTS {
            return Err(wrong("the body movement data does not match"));
        }
        let breast_grid = Grid::read(&data, "breast_grid")?;
        let breast_movement: Vec<[f64; BREAST_COLUMNS]> = data.rows("breast_movement")?;
        if breast_movement.len() != breast_grid.len() || data.names("breast_movement_name")? != BREAST_MOVEMENTS {
            return Err(wrong("the breast movement data does not match"));
        }
        let face_grid = Grid::read(&data, "face_grid")?;
        let face_movement: Vec<[f64; FACE_COLUMNS]> = data.rows("face_movement")?;
        let face_turn = data.list::<f64>("face_turn")?;
        let &[a, b] = face_turn.as_slice() else {
            return Err(wrong("the face movement data does not match"));
        };
        if face_movement.len() != face_grid.len() || data.names("face_movement_name")? != FACE_MOVEMENTS {
            return Err(wrong("the face movement data does not match"));
        }

        // Named lists of points with their movements
        let moves = |kind: &str| -> Result<Vec<(String, Moves)>, Error> {
            let names = data.names(&format!("{kind}_name"))?;
            let at: Vec<[u32; 1]> = data.rows(&format!("{kind}_point"))?;
            let moves: Vec<[f32; 3]> = data.rows(&format!("{kind}_move"))?;
            below(&format!("{kind} point"), &at, n)?;
            let spans = ranges(kind, &data.list(&format!("{kind}_start"))?, names.len(), at.len())?;
            if moves.len() != at.len() || spans.iter().any(|s| at[s.clone()].windows(2).any(|w| w[0] >= w[1])) {
                return Err(wrong(&format!("the {kind} data does not match")));
            }
            Ok(names.into_iter().zip(spans).map(|(name, s)| (name, (at[s.clone()].iter().map(|p| p[0]).collect(), moves[s].to_vec()))).collect())
        };
        let expressions: Vec<_> = moves("expression")?.into_iter().map(|(name, (at, moves))| (name, at, moves)).collect();
        let (names, forms): (Vec<_>, Vec<_>) = moves("form")?.into_iter().unzip();
        let joy = expressions.iter().find(|e| e.0 == "joy");
        // The arc is added point by point to `joy`
        if names != FORMS || !joy.is_some_and(|e| e.1 == forms[FORMS.len() - 1].0) {
            return Err(wrong("the form data does not match"));
        }
        let iris = iris::Irises::read(&data, [colours[2].clone(), image("colour_parts_1")?, image("colour_parts_2")?])?;

        let lids = lids::Lids::read(&data)?;
        let mut in_iris = vec![false; n];
        for ((name, _), range) in parts.iter().zip(&versions[2].parts) {
            if name == "iris" || name == "glint" {
                for &i in versions[2].triangles[range.clone()].iter().flatten() {
                    in_iris[i as usize] = true;
                }
            }
        }

        // The points to move and the places for tape measures and such are all inside the grid
        let marks: Vec<V3> = data.rows("marks")?;
        let levels: Vec<V3> = data.rows("tape_level")?;
        let inside = points.iter().all(|p| grid.holds(p.map(f64::from)))
            && bones.iter().map(|b| &b.2).chain(&marks).chain(&levels).all(|&p| grid.holds(p))
            && expressions.iter().map(|e| (&e.1, &e.2)).chain(forms.iter().map(|f| (&f.0, &f.1))).all(|(at, moves)| {
                at.iter().zip(moves).all(|(&i, d)| grid.holds(add(points[i as usize].map(f64::from), d.map(f64::from))))
            });
        if !inside {
            return Err(wrong("some points are outside the grid"));
        }
        let fields: Vec<_> = (0..MOVEMENTS.len())
            .map(|m| grid.field(|k| std::array::from_fn(|c| movement[k][c * MOVEMENTS.len() + m])))
            .chain((0..BREAST_MOVEMENTS.len()).map(|m| breast_grid.field(|k| std::array::from_fn(|c| breast_movement[k][c * BREAST_MOVEMENTS.len() + m]))))
            .collect();
        let solver = solve::Solver::read(&data, &points, &marks, &levels, &fields)?;
        // Whether the size of the standard body matches the standard values in ITEMS
        for (item, m) in ITEMS.iter().zip(std::iter::once(solver.height()).chain(solver.standard)) {
            let near = (100.0 * m / item.standard - 1.0).abs() <= 5e-4;
            if !near {
                return Err(Error::Data(format!("{} of the standard body should be {} cm but is {:.2} cm", item.label, item.standard, 100.0 * m)));
            }
        }

        Ok(Library {
            points,
            normals,
            shade,
            uv,
            bone_index,
            bone_weight,
            bones,
            helpers,
            parts,
            versions,
            expressions,
            forms,
            iris,
            lids,
            in_iris,
            grid,
            movement,
            breast_grid,
            breast_movement,
            solver,
            face_grid,
            face_movement,
            face_turn: [a, b],
        })
    }

    /// Determines the movement of the whole body from the input numbers
    fn change(&self, params: &Params) -> Result<Change<'_>, Error> {
        params.check()?;
        let amounts = self.solver.solve(&params.ratios())?;
        let body = self.grid.field(|k| {
            std::array::from_fn(|c| (0..MOVEMENTS.len()).map(|m| self.movement[k][c * MOVEMENTS.len() + m] * amounts[m]).sum())
        });
        let breast = &amounts[MOVEMENTS.len()..];
        let mut parts = Vec::new();
        if breast.iter().any(|&a| a != 0.0) {
            parts.push(self.breast_grid.field(|k| {
                std::array::from_fn(|c| (0..BREAST_MOVEMENTS.len()).map(|m| self.breast_movement[k][c * BREAST_MOVEMENTS.len() + m] * breast[m]).sum())
            }));
        }
        let amounts = params.face(self.face_turn);
        if amounts.iter().any(|&a| a != 0.0) {
            parts.push(self.face_grid.field(|k| {
                std::array::from_fn(|c| (0..FACE_MOVEMENTS.len()).map(|m| self.face_movement[k][c * FACE_MOVEMENTS.len() + m] * amounts[m]).sum())
            }));
        }
        Ok(Change { body, parts })
    }

    /// Movement of the points of the irises before they go through the grid, for all points up to the last of them. Empty for eyes of the standard form
    fn irises(&self, params: &Params) -> Vec<V3> {
        let mut o = Vec::new();
        for ((at, moves), share) in self.forms[..FORMS.len() - 1].iter().zip(params.forms()).filter(|f| f.1 != 0.0) {
            for (&i, d) in at.iter().zip(moves) {
                let i = i as usize;
                if o.len() <= i {
                    o.resize(i + 1, [0.0; 3]);
                }
                o[i] = add(o[i], d.map(|v| f64::from(v) * share));
            }
        }
        for (d, p) in o.iter_mut().zip(&self.points).filter(|(d, _)| **d != [0.0; 3]) {
            let p = p.map(f64::from);
            d[2] = self.lids.deep(add(p, *d), None) - self.lids.deep(p, None);
        }
        o
    }

    /// Bones, with the joint positions after moving
    fn moved_bones(&self, field: &Change) -> Vec<Bone> {
        let places: Vec<V3> = self.bones.iter().map(|&(_, _, p)| add(p, field.at(p))).collect();
        let bones = self.bones.iter().zip(&places).map(|((name, parent, _), p)| Bone { name: name.clone(), parent: *parent, place: p.map(|v| v as f32), twist: None });
        // Helper bones are placed between two joints after moving
        let helpers = self.helpers.iter().map(|h| {
            let (from, to) = (places[h.between[0]], places[h.between[1]]);
            Bone { name: h.name.clone(), parent: Some(h.parent), place: std::array::from_fn(|c| (from[c] + h.at * (to[c] - from[c])) as f32), twist: Some(h.twist) }
        });
        bones.chain(helpers).collect()
    }

    /// Builds only the point and bone positions. Same as `points` and `bones` of [`Library::build`], to the last digit.
    /// Normals, tangents, UV, triangles, parts, weights and expressions are left empty, and the irises have their standard color: they are the same for every body shape or not needed when only positions are used.
    /// Fast for rebuilding only the positions many times while changing the numbers of one shape
    pub fn build_shape(&self, params: &Params, triangles: Triangles) -> Result<Model, Error> {
        let field = self.change(params)?;
        let version = &self.versions[triangles as usize];
        let irises = self.irises(params);
        let own = |(i, p): (usize, &[f32; 3])| add(p.map(f64::from), irises.get(i).copied().unwrap_or_default());
        let points = self.points[..version.points].iter().enumerate().map(own);
        Ok(Model {
            points: points.map(|p| add(p, field.place(p)).map(|v| v as f32)).collect(),
            normals: Vec::new(),
            shade: Vec::new(),
            tangents: Vec::new(),
            uv: Vec::new(),
            triangles: Vec::new(),
            parts: Vec::new(),
            bones: self.moved_bones(&field),
            bone_index: Vec::new(),
            bone_weight: Vec::new(),
            expressions: Vec::new(),
            look: version.look.clone(),
            params: params.clone(),
        })
    }

    /// Builds the model of one person
    pub fn build(&self, params: &Params, triangles: Triangles) -> Result<Model, Error> {
        let field = self.change(params)?;
        let version = &self.versions[triangles as usize];
        let n = version.points;

        let mut points = Vec::with_capacity(n);
        let mut normals = Vec::with_capacity(n);
        let mut tangents = Vec::with_capacity(n);
        let irises = self.irises(params);
        for (i, ((p, v), &[x, y, z, hand])) in self.points[..n].iter().zip(&self.normals[..n]).zip(&version.tangents).enumerate() {
            let p = add(p.map(f64::from), irises.get(i).copied().unwrap_or_default());
            let (moved, turn) = field.turn(p);
            let normal = unit(turn.normal(v.map(f64::from)));
            let along = turn.along([x, y, z].map(f64::from));
            let off = (0..3).map(|c| along[c] * normal[c]).sum::<f64>();
            let [x, y, z] = unit(std::array::from_fn(|c| along[c] - off * normal[c])).map(|v| v as f32);
            points.push(add(p, moved).map(|v| v as f32));
            normals.push(normal.map(|v| v as f32));
            tangents.push([x, y, z, hand]);
        }
        // Put the destination through the same movement too, so closed eyelids and such do not break when the body shape changes
        let arc_share = params.forms()[FORMS.len() - 1];
        // Before they go through the grid
        let place = |i: u32| add(self.points[i as usize].map(f64::from), irises.get(i as usize).copied().unwrap_or_default());
        let expression = |(name, at, moves): &(String, Vec<u32>, Vec<[f32; 3]>)| -> Vec<V3> {
            let count = at.partition_point(|&i| (i as usize) < n);
            let arc = if arc_share != 0.0 && name == "joy" { Some(&self.forms[FORMS.len() - 1].1) } else { None };
            let eye = self.lids.of(name);
            let shift = |(k, (&i, d)): (usize, (&u32, &[f32; 3]))| {
                let more = arc.map_or([0.0; 3], |a| a[k].map(|v| arc_share * f64::from(v)));
                let mut d = add(d.map(f64::from), more);
                // An iris that is not in its own place has another depth there
                if self.in_iris[i as usize] && irises.get(i as usize).is_some_and(|&off| off != [0.0; 3]) {
                    let p = place(i);
                    d[2] = self.lids.deep(add(p, d), eye) - self.lids.deep(p, None);
                }
                d
            };
            at[..count].iter().zip(moves).enumerate().map(shift).collect()
        };
        let through = |((name, at, _), moves): (&(String, Vec<u32>, Vec<[f32; 3]>), Vec<V3>)| {
            let moved = |(&i, d): (&u32, V3)| {
                let p = place(i);
                let (from, to) = (field.at(p), field.at(add(p, d)));
                std::array::from_fn(|c| (d[c] + to[c] - from[c]) as f32)
            };
            let (points, moves) = at.iter().zip(moves).filter(|(_, d)| *d != [0.0; 3]).map(|(i, d)| (*i, moved((i, d)))).unzip();
            Expression { name: name.clone(), points, moves }
        };
        let expressions = self.expressions.iter().map(|e| through((e, expression(e)))).collect();
        let mut look = version.look.clone();
        look.colours[2] = self.iris.paint(params.iris_detail(), params.irises())?;
        // Without highlights their part stays, with no triangles
        let (mut triangles, mut parts) = (Vec::with_capacity(version.triangles.len()), Vec::new());
        for ((name, picture), range) in std::iter::zip(&self.parts, &version.parts) {
            let start = triangles.len();
            if name != "glint" || params.highlight() {
                triangles.extend_from_slice(&version.triangles[range.clone()]);
            }
            parts.push(Part { name: name.clone(), picture: *picture, triangles: start..triangles.len() });
        }
        Ok(Model {
            points,
            normals,
            // The shading direction does not change with the body shape. If it did, the shadow would again break into patches on the bulge of a fat cheek
            shade: self.shade[..n].to_vec(),
            tangents,
            uv: self.uv[..n].to_vec(),
            triangles,
            parts,
            bones: self.moved_bones(&field),
            bone_index: self.bone_index[..n].to_vec(),
            bone_weight: self.bone_weight[..n].to_vec(),
            expressions,
            look,
            params: params.clone(),
        })
    }
}

/// Makes the length 1
fn unit(v: V3) -> V3 {
    let length = v.iter().map(|v| v * v).sum::<f64>().sqrt();
    v.map(|v| v / length)
}

/// Turns rows into one array. `None` if the count is wrong
fn flat<const N: usize>(rows: &[[f32; 3]]) -> Option<[f32; N]> {
    rows.concat().try_into().ok()
}

fn add(a: V3, b: V3) -> V3 {
    std::array::from_fn(|c| a[c] + b[c])
}
