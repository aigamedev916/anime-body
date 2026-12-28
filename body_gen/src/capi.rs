//! Entry points for calls from C (`include/body_gen.h`).
//!
//! On failure, a function returns a nonzero number or a null pointer. [`body_gen_error_code`] gives the number and [`body_gen_error`] an English description (UTF-8).
//! Numbers: 1 data, 2 unknown item, 3 out of range, 4 cannot fit, 5 argument (null pointer, unreadable text), 6 bug inside the library.

use crate::{Error, Expression, Library, Model, Params, Triangles, ITEMS};
use std::cell::RefCell;
use std::ffi::{c_char, c_int, c_void, CStr, CString};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::OnceLock;

thread_local! {
    /// Number (0 on success) and description of the last call
    static LAST: RefCell<(c_int, CString)> = RefCell::default();
}

struct Failure(c_int, String);

impl From<Error> for Failure {
    fn from(e: Error) -> Self {
        Failure(e.code(), e.to_string())
    }
}

/// Turns a failure into a number and a description. A panic inside does not break the caller's program
fn guard<T>(empty: impl Fn(c_int) -> T, work: impl FnOnce() -> Result<T, Failure>) -> T {
    let result = catch_unwind(AssertUnwindSafe(work)).unwrap_or_else(|_| Err(Failure(6, "An error occurred inside the library".into())));
    let (value, code, text) = match result {
        Ok(value) => (value, 0, String::new()),
        Err(Failure(code, text)) => (empty(code), code, text),
    };
    // While the thread is being torn down, there is no longer a place to keep it
    let _ = LAST.try_with(|last| *last.borrow_mut() = (code, CString::new(text.replace('\0', " ")).unwrap_or_default()));
    value
}

/// Writes only what is wanted
///
/// # Safety
/// `to` is null or writable
unsafe fn put<T>(to: *mut T, value: T) {
    if !to.is_null() {
        unsafe { to.write(value) };
    }
}

/// # Safety
/// `p` is null or a pointer that this library returned and that is not yet freed
unsafe fn given<'a, T>(p: *const T) -> Result<&'a T, Failure> {
    unsafe { p.as_ref() }.ok_or_else(|| Failure(5, "A null pointer was passed".into()))
}

/// # Safety
/// `p` is null or a 0-terminated string
unsafe fn text<'a>(p: *const c_char) -> Result<&'a str, Failure> {
    let p = unsafe { given(p)? };
    unsafe { CStr::from_ptr(p) }.to_str().map_err(|_| Failure(5, "The string is not UTF-8".into()))
}

/// Failure number of the last call on this thread (except the free functions and these two). 0 on success
#[no_mangle]
pub extern "C" fn body_gen_error_code() -> c_int {
    LAST.try_with(|last| last.borrow().0).unwrap_or(0)
}

/// Its description. An empty string on success. Valid until the next call
#[no_mangle]
pub extern "C" fn body_gen_error() -> *const c_char {
    LAST.try_with(|last| last.borrow().1.as_ptr()).unwrap_or(c"".as_ptr())
}

/// Reads the contents of the data file. `bytes` may be discarded afterward
///
/// # Safety
/// `bytes` is `size` readable bytes
#[no_mangle]
pub unsafe extern "C" fn body_gen_load(bytes: *const u8, size: usize) -> *mut Library {
    guard(|_| std::ptr::null_mut(), || {
        unsafe { given(bytes)? };
        let data = unsafe { std::slice::from_raw_parts(bytes, size) };
        Ok(Box::into_raw(Box::new(Library::load(data)?)))
    })
}

/// # Safety
/// `library` is a pointer that [`body_gen_load`] returned and that is not yet freed, or null
#[no_mangle]
pub unsafe extern "C" fn body_gen_free(library: *mut Library) {
    if !library.is_null() {
        drop(unsafe { Box::from_raw(library) });
    }
}

/// Input in which every item has the standard body value
#[no_mangle]
pub extern "C" fn body_gen_params_new() -> *mut Params {
    guard(|_| std::ptr::null_mut(), || Ok(Box::into_raw(Box::new(Params::standard()))))
}

/// Input that varies only the items in `names` (comma-separated), from the seed `seed`
///
/// # Safety
/// `names` is a 0-terminated string
#[no_mangle]
pub unsafe extern "C" fn body_gen_params_random(seed: u64, names: *const c_char) -> *mut Params {
    guard(|_| std::ptr::null_mut(), || {
        let names: Vec<&str> = unsafe { text(names)? }.split(',').map(str::trim).filter(|n| !n.is_empty()).collect();
        Ok(Box::into_raw(Box::new(Params::random(seed, &names)?)))
    })
}

/// # Safety
/// `params` is a pointer that this library returned and that is not yet freed, or null
#[no_mangle]
pub unsafe extern "C" fn body_gen_params_free(params: *mut Params) {
    if !params.is_null() {
        drop(unsafe { Box::from_raw(params) });
    }
}

/// Changes one item
///
/// # Safety
/// `params` is an input that is not freed, `name` is a 0-terminated string. No concurrent use
#[no_mangle]
pub unsafe extern "C" fn body_gen_set(params: *mut Params, name: *const c_char, value: f64) -> c_int {
    guard(|code| code, || {
        unsafe { given(params)? };
        let name = unsafe { text(name)? };
        unsafe { &mut *params }.set(name, value)?;
        Ok(0)
    })
}

/// Multiplies all six girth items by the same number
///
/// # Safety
/// `params` is an input that is not freed. No concurrent use
#[no_mangle]
pub unsafe extern "C" fn body_gen_scale_girths(params: *mut Params, factor: f64) -> c_int {
    guard(|code| code, || {
        unsafe { given(params)? };
        unsafe { &mut *params }.scale_girths(factor)?;
        Ok(0)
    })
}

/// When a combination of items is out of range, moves only the bust, hips, shoulder width, eye width, eye opening and iris size until it is in range. `moved` receives the number of items moved
///
/// # Safety
/// `params` is an input that is not freed, `moved` is writable or null. No concurrent use
#[no_mangle]
pub unsafe extern "C" fn body_gen_fit(params: *mut Params, moved: *mut usize) -> c_int {
    guard(|code| code, || {
        unsafe { given(params)? };
        let list = unsafe { &mut *params }.fit();
        unsafe { put(moved, list.len()) };
        Ok(0)
    })
}

/// Current value of an item, and the range allowed with the other items as they are. Pass null for what you do not need
///
/// # Safety
/// `params` is an input that is not freed, `name` is a 0-terminated string, the rest are writable or null
#[no_mangle]
pub unsafe extern "C" fn body_gen_get(params: *const Params, name: *const c_char, value: *mut f64, min: *mut f64, max: *mut f64) -> c_int {
    guard(|code| code, || {
        let (params, name) = unsafe { (given(params)?, text(name)?) };
        let (low, high) = params.range(name)?;
        for (to, v) in [(value, params.get(name)?), (min, low), (max, high)] {
            unsafe { put(to, v) };
        }
        Ok(0)
    })
}

/// Standard body value and widest range of an item. Pass null for what you do not need
///
/// # Safety
/// `name` is a 0-terminated string, the rest are writable or null
#[no_mangle]
pub unsafe extern "C" fn body_gen_item(name: *const c_char, standard: *mut f64, min: *mut f64, max: *mut f64) -> c_int {
    guard(|code| code, || {
        let name = unsafe { text(name)? };
        let item = ITEMS.iter().find(|i| i.name == name).ok_or_else(|| Error::UnknownItem(name.to_owned()))?;
        for (to, v) in [(standard, item.standard), (min, item.min), (max, item.max)] {
            unsafe { put(to, v) };
        }
        Ok(0)
    })
}

/// All item names, separated by newlines, with a final 0. In the order of the table `item_value`
#[no_mangle]
pub extern "C" fn body_gen_item_names() -> *const c_char {
    static NAMES: OnceLock<CString> = OnceLock::new();
    NAMES.get_or_init(|| joined(ITEMS.iter().map(|i| i.name))).as_ptr()
}

/// English labels of all items. Same order as [`body_gen_item_names`]
#[no_mangle]
pub extern "C" fn body_gen_item_labels() -> *const c_char {
    static LABELS: OnceLock<CString> = OnceLock::new();
    LABELS.get_or_init(|| joined(ITEMS.iter().map(|i| i.label))).as_ptr()
}

/// Only for running in a browser (WebAssembly). Allocates room in this library's memory for data file contents or strings. Null if it cannot
#[cfg(target_family = "wasm")]
#[no_mangle]
pub extern "C" fn body_gen_alloc(size: usize) -> *mut u8 {
    let mut room = Vec::<u8>::new();
    match room.try_reserve_exact(size) {
        Ok(()) if size > 0 => std::mem::ManuallyDrop::new(room).as_mut_ptr(),
        _ => std::ptr::null_mut(),
    }
}

/// # Safety
/// `at` is a pointer that [`body_gen_alloc`] returned for the same `size` and that is not yet freed, or null
#[cfg(target_family = "wasm")]
#[no_mangle]
pub unsafe extern "C" fn body_gen_alloc_free(at: *mut u8, size: usize) {
    if !at.is_null() {
        drop(unsafe { Vec::from_raw_parts(at, 0, size) });
    }
}

/// A model with names and ranges also turned into arrays, to pass to C
pub struct Built {
    model: Model,
    item_value: Vec<f64>,
    skin_colour: [[f32; 3]; 4],
    skin_number: [f32; 5],
    part_names: CString,
    part_picture: Vec<u8>,
    part_start: Vec<u32>,
    bone_names: CString,
    bone_parent: Vec<i32>,
    bone_place: Vec<[f32; 3]>,
    bone_twist_of: Vec<i32>,
    bone_twist_share: Vec<f32>,
    expressions: Moves,
    /// [`Model::movements`]. Made when one of its tables is first asked for
    movements: OnceLock<Moves>,
}

/// Expressions as tables
struct Moves {
    names: CString,
    start: Vec<u32>,
    point: Vec<u32>,
    by: Vec<[f32; 3]>,
}

impl Moves {
    fn new(list: &[Expression]) -> Self {
        Moves {
            names: joined(list.iter().map(|e| e.name.as_str())),
            start: starts(&mut list.iter().map(|e| e.points.len())),
            point: list.iter().flat_map(|e| e.points.iter().copied()).collect(),
            by: list.iter().flat_map(|e| e.moves.iter().copied()).collect(),
        }
    }
}

impl Built {
    /// The model inside. Used by the C entry points of other Rust libraries, such as the conversion library
    pub fn model(&self) -> &Model {
        &self.model
    }
}

fn joined<'a>(names: impl Iterator<Item = &'a str>) -> CString {
    CString::new(names.collect::<Vec<_>>().join("\n")).unwrap_or_default()
}

fn starts(counts: &mut dyn Iterator<Item = usize>) -> Vec<u32> {
    let mut at = 0;
    std::iter::once(0).chain(counts.map(|c| { at += c as u32; at })).collect()
}

impl From<Model> for Built {
    fn from(model: Model) -> Self {
        let (look, skin) = (&model.look, &model.look.skin);
        Built {
            item_value: model.params.iter().map(|(_, v)| v).collect(),
            skin_colour: [skin.shadow, skin.band, skin.shadow2, look.light_colour],
            skin_number: [skin.border, skin.blur, skin.band_range, skin.border2, skin.blur2],
            part_names: joined(model.parts.iter().map(|p| p.name.as_str())),
            part_picture: model.parts.iter().map(|p| p.picture as u8).collect(),
            part_start: starts(&mut model.parts.iter().map(|p| p.triangles.len())),
            bone_names: joined(model.bones.iter().map(|b| b.name.as_str())),
            bone_parent: model.bones.iter().map(|b| b.parent.map_or(-1, |p| p as i32)).collect(),
            bone_place: model.bones.iter().map(|b| b.place).collect(),
            bone_twist_of: model.bones.iter().map(|b| b.twist.map_or(-1, |t| t.of as i32)).collect(),
            bone_twist_share: model.bones.iter().map(|b| b.twist.map_or(0.0, |t| t.share)).collect(),
            expressions: Moves::new(&model.expressions),
            movements: OnceLock::new(),
            model,
        }
    }
}

fn version(triangles: u32) -> Result<Triangles, Failure> {
    match triangles {
        0 => Ok(Triangles::Original),
        1 => Ok(Triangles::Light),
        2 => Ok(Triangles::Standard),
        other => Err(Failure(5, format!("triangles must be 1 (light), 2 (standard) or 0 (original) (the value given is {other})"))),
    }
}

/// Builds the model of one person. `triangles` is 1 (light), 2 (standard) or 0 (original), as in the header
///
/// # Safety
/// `library` and `params` are pointers that are not freed
#[no_mangle]
pub unsafe extern "C" fn body_gen_build(library: *const Library, params: *const Params, triangles: u32) -> *mut Built {
    guard(|_| std::ptr::null_mut(), || {
        let (library, params) = unsafe { (given(library)?, given(params)?) };
        Ok(Box::into_raw(Box::new(library.build(params, version(triangles)?)?.into())))
    })
}

/// Builds only the point and bone positions ([`Library::build_shape`]). The other tables are empty
///
/// # Safety
/// `library` and `params` are pointers that are not freed
#[no_mangle]
pub unsafe extern "C" fn body_gen_build_shape(library: *const Library, params: *const Params, triangles: u32) -> *mut Built {
    guard(|_| std::ptr::null_mut(), || {
        let (library, params) = unsafe { (given(library)?, given(params)?) };
        Ok(Box::into_raw(Box::new(library.build_shape(params, version(triangles)?)?.into())))
    })
}

/// # Safety
/// `model` is a pointer that [`body_gen_build`] or [`body_gen_build_shape`] returned and that is not yet freed, or null
#[no_mangle]
pub unsafe extern "C" fn body_gen_model_free(model: *mut Built) {
    if !model.is_null() {
        drop(unsafe { Box::from_raw(model) });
    }
}

/// Gets one table from the model. `rows` receives the number of rows. Valid until the model is freed. Null for an unknown name
///
/// The names and the contents of a row are in `include/body_gen.h`
///
/// # Safety
/// `model` is a pointer that is not freed, `name` is a 0-terminated string, `rows` is writable or null
#[no_mangle]
pub unsafe extern "C" fn body_gen_table(model: *const Built, name: *const c_char, rows: *mut usize) -> *const c_void {
    fn all<T>(v: &[T]) -> (*const c_void, usize) {
        (v.as_ptr().cast(), v.len())
    }
    guard(|_| std::ptr::null(), || {
        let (b, name) = unsafe { (given(model)?, text(name)?) };
        let look = &b.model.look;
        let movements = || b.movements.get_or_init(|| Moves::new(&b.model.movements()));
        let (at, count) = match name {
            "points" => all(&b.model.points),
            "normals" => all(&b.model.normals),
            "shade" => all(&b.model.shade),
            "tangents" => all(&b.model.tangents),
            "uv" => all(&b.model.uv),
            "triangles" => all(&b.model.triangles),
            "bone_index" => all(&b.model.bone_index),
            "bone_weight" => all(&b.model.bone_weight),
            "part_name" => all(b.part_names.as_bytes_with_nul()),
            "part_picture" => all(&b.part_picture),
            "part_start" => all(&b.part_start),
            "bone_name" => all(b.bone_names.as_bytes_with_nul()),
            "bone_parent" => all(&b.bone_parent),
            "bone_place" => all(&b.bone_place),
            "bone_twist_of" => all(&b.bone_twist_of),
            "bone_twist_share" => all(&b.bone_twist_share),
            "expression_name" => all(b.expressions.names.as_bytes_with_nul()),
            "expression_start" => all(&b.expressions.start),
            "expression_point" => all(&b.expressions.point),
            "expression_move" => all(&b.expressions.by),
            "movement_name" => all(movements().names.as_bytes_with_nul()),
            "movement_start" => all(&movements().start),
            "movement_point" => all(&movements().point),
            "movement_move" => all(&movements().by),
            "colour_body" => all(&look.colours[0].png),
            "colour_head" => all(&look.colours[1].png),
            "colour_parts" => all(&look.colours[2].png),
            "normal_body" => all(&look.normal_maps[0].png),
            "normal_head" => all(&look.normal_maps[1].png),
            "normal_parts" => all(&look.normal_maps[2].png),
            "light" => all(&look.light.png),
            "matcap" => all(&look.skin.matcap.png),
            "skin_colour" => all(&b.skin_colour),
            "skin_number" => all(&b.skin_number),
            "item_value" => all(&b.item_value),
            other => return Err(Failure(5, format!("There is no table named \"{other}\""))),
        };
        unsafe { put(rows, count) };
        Ok(at)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said() -> String {
        unsafe { CStr::from_ptr(body_gen_error()) }.to_str().unwrap().to_owned()
    }

    #[test]
    fn failures_come_back_as_numbers_and_words() {
        let p = body_gen_params_new();
        assert_eq!((body_gen_error_code(), said().as_str()), (0, ""));
        unsafe {
            for (code, name, value) in [(0, c"height_cm", 165.0), (2, c"hight_cm", 165.0), (3, c"height_cm", 300.0), (3, c"height_cm", f64::NAN), (5, c"\xff", 1.0)] {
                assert_eq!(body_gen_set(p, name.as_ptr(), value), code);
                assert_eq!((body_gen_error_code(), said().is_empty()), (code, code == 0));
            }
            assert_eq!(body_gen_set(std::ptr::null_mut(), c"height_cm".as_ptr(), 165.0), 5);
            assert_eq!(body_gen_scale_girths(p, 2.0), 3);
            for list in [body_gen_item_names(), body_gen_item_labels()] {
                assert_eq!(CStr::from_ptr(list).to_str().unwrap().split('\n').count(), ITEMS.len());
            }
            let mut v = [0.0; 3];
            assert_eq!(body_gen_get(p, c"height_cm".as_ptr(), &mut v[0], std::ptr::null_mut(), &mut v[2]), 0);
            assert_eq!(v, [165.0, 0.0, 180.0]);
            // Failures of functions that return no number can also be told by number
            assert!(body_gen_load(b"x".as_ptr(), 1).is_null());
            assert_eq!(body_gen_error_code(), 1);
            assert!(body_gen_build(std::ptr::null(), p, 1).is_null());
            assert_eq!(body_gen_error_code(), 5);
            assert!(body_gen_params_random(1, c"height_cm,hip".as_ptr()).is_null());
            assert_eq!(body_gen_error_code(), 2);
            body_gen_params_free(p);
        }
    }

    #[test]
    fn nothing_that_stops_inside_reaches_the_caller() {
        assert_eq!(guard(|code| code, || panic!("test")), 6);
        assert!(!said().is_empty());
    }

    #[test]
    fn the_header_has_every_function_and_the_number_of_items() {
        let header = include_str!("../include/body_gen.h");
        assert!(header.contains(&format!("#define BODY_GEN_ITEMS {} ", ITEMS.len())));
        for line in include_str!("capi.rs").lines().filter(|l| l.contains("extern \"C\" fn body_gen_")) {
            let name = line.split("fn ").nth(1).unwrap().split('(').next().unwrap();
            assert!(header.contains(&format!("{name}(")), "{name}");
        }
    }
}
