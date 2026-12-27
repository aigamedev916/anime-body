//! The C interface. See `include/body_convert.h` for declarations and usage.
//!
//! On failure a function returns a null pointer and [`body_convert_error`] returns an English description (UTF-8).

use crate::{Commercial, Credit, Error, File, Meta, Modification, Options, Permission, Who};
use body_gen::capi::Built;
use std::cell::RefCell;
use std::ffi::{c_char, c_int, CStr, CString};
use std::panic::{catch_unwind, AssertUnwindSafe};

thread_local! {
    static LAST: RefCell<CString> = RefCell::default();
}

/// Why the last call failed. Empty if it succeeded. Valid until the next call
#[no_mangle]
pub extern "C" fn body_convert_error() -> *const c_char {
    LAST.try_with(|e| e.borrow().as_ptr()).unwrap_or(c"".as_ptr())
}

/// Information written to the VRM. See `body_convert.h` for the numbers. 0 means "not set" and is an error
#[repr(C)]
pub struct CMeta {
    name: *const c_char,
    authors: *const c_char,
    avatar: c_int,
    violent: c_int,
    sexual: c_int,
    commercial: c_int,
    political_or_religious: c_int,
    antisocial_or_hate: c_int,
    credit: c_int,
    redistribution: c_int,
    modification: c_int,
    version: *const c_char,
    copyright: *const c_char,
    contact: *const c_char,
    references: *const c_char,
    third_party_licenses: *const c_char,
    other_license_url: *const c_char,
}

fn argument(why: &str) -> String {
    format!("Invalid argument: {why}")
}

/// # Safety
/// `at` is null or a 0-terminated string
unsafe fn text(at: *const c_char) -> Result<Option<String>, String> {
    if at.is_null() {
        return Ok(None);
    }
    let text = unsafe { CStr::from_ptr(at) };
    text.to_str().map(|t| Some(t.to_owned())).map_err(|_| argument("The string is not UTF-8"))
}

/// Turns numbers 1, 2, ... into the items of `all` in order
fn choice<T: Copy>(name: &str, number: c_int, all: &[T]) -> Result<T, String> {
    let at = usize::try_from(number).ok().and_then(|n| n.checked_sub(1));
    at.and_then(|i| all.get(i).copied()).ok_or_else(|| argument(&format!("Terms of use {name} is {number}. Use 1 to {}", all.len())))
}

/// # Safety
/// Every string is null or 0-terminated
unsafe fn meta(c: &CMeta) -> Result<Meta, String> {
    let lines = |t: Option<String>| t.map_or(Vec::new(), |t| t.lines().filter(|l| !l.trim().is_empty()).map(str::to_owned).collect::<Vec<_>>());
    let no_yes = [false, true];
    let permission = Permission {
        avatar: choice("avatar", c.avatar, &[Who::OnlyAuthor, Who::OnlySeparatelyLicensedPerson, Who::Everyone])?,
        violent: choice("violent", c.violent, &no_yes)?,
        sexual: choice("sexual", c.sexual, &no_yes)?,
        commercial: choice("commercial", c.commercial, &[Commercial::PersonalNonProfit, Commercial::PersonalProfit, Commercial::Corporation])?,
        political_or_religious: choice("political_or_religious", c.political_or_religious, &no_yes)?,
        antisocial_or_hate: choice("antisocial_or_hate", c.antisocial_or_hate, &no_yes)?,
        credit: choice("credit", c.credit, &[Credit::Required, Credit::Unnecessary])?,
        redistribution: choice("redistribution", c.redistribution, &no_yes)?,
        modification: choice("modification", c.modification, &[Modification::Prohibited, Modification::Allow, Modification::AllowRedistribution])?,
    };
    unsafe {
        Ok(Meta {
            name: text(c.name)?.unwrap_or_default(),
            authors: lines(text(c.authors)?),
            permission,
            version: text(c.version)?,
            copyright: text(c.copyright)?,
            contact: text(c.contact)?,
            references: lines(text(c.references)?),
            third_party_licenses: text(c.third_party_licenses)?,
            other_license_url: text(c.other_license_url)?,
        })
    }
}

/// A panic inside does not stop the caller (in wasm, it stops the whole wasm). The bytes are handed over with their length written to `size`
///
/// # Safety
/// `size` is writable or null
unsafe fn bytes(size: *mut usize, make: impl FnOnce() -> Result<Vec<u8>, String>) -> *mut u8 {
    let done = if size.is_null() {
        Err(argument("size is null"))
    } else {
        unsafe { *size = 0 };
        catch_unwind(AssertUnwindSafe(make)).unwrap_or_else(|_| Err("Could not convert because of a bug in the library".to_owned()))
    };
    let why = done.as_ref().err().cloned().unwrap_or_default();
    // While the thread is being torn down, there is no place left to keep it
    let _ = LAST.try_with(|e| e.replace(CString::new(why.replace('\0', "")).unwrap_or_default()));
    match done {
        Ok(out) => {
            let out = out.into_boxed_slice();
            unsafe { *size = out.len() };
            Box::into_raw(out).cast()
        }
        Err(_) => std::ptr::null_mut(),
    }
}

unsafe fn given<'a>(model: *const Built) -> Result<&'a Built, String> {
    unsafe { model.as_ref() }.ok_or_else(|| argument("The model is null"))
}

fn why(e: Error) -> String {
    e.to_string()
}

/// # Safety
/// `model` comes from `body_gen_build`, `copyright` is null or a 0-terminated string, `size` is writable
#[no_mangle]
pub unsafe extern "C" fn body_convert_glb(model: *const Built, copyright: *const c_char, inner: c_int, size: *mut usize) -> *mut u8 {
    unsafe { bytes(size, || crate::glb(given(model)?.model(), text(copyright)?.as_deref(), &Options { inner: inner != 0 }).map_err(why)) }
}

/// # Safety
/// `model` comes from `body_gen_build`, the strings in `info` are 0-terminated, `size` is writable
#[no_mangle]
pub unsafe extern "C" fn body_convert_vrm1(model: *const Built, info: *const CMeta, inner: c_int, size: *mut usize) -> *mut u8 {
    unsafe {
        bytes(size, || {
            let info = meta(info.as_ref().ok_or_else(|| argument("The VRM information is null"))?)?;
            crate::vrm1(given(model)?.model(), &info, &Options { inner: inner != 0 }).map_err(why)
        })
    }
}

/// # Safety
/// `model` comes from `body_gen_build`, `name` is a 0-terminated string, `size` is writable
#[no_mangle]
pub unsafe extern "C" fn body_convert_matcap_file(model: *const Built, name: *const c_char, size: *mut usize) -> *mut u8 {
    unsafe {
        bytes(size, || {
            let name = text(name)?.unwrap_or_default();
            let found = crate::matcap_files(given(model)?.model()).into_iter().find(|f: &File| f.name == name);
            found.map(|f| f.bytes).ok_or_else(|| argument(&format!("There is no file named \"{name}\"")))
        })
    }
}

/// # Safety
/// `bytes` and `size` are a pair returned by the functions above, or null and 0. Do not pass them twice
#[no_mangle]
pub unsafe extern "C" fn body_convert_free(bytes: *mut u8, size: usize) {
    if !bytes.is_null() {
        drop(unsafe { Box::from_raw(std::ptr::slice_from_raw_parts_mut(bytes, size)) });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_not_written_is_an_error() {
        let mut c: CMeta = unsafe { std::mem::zeroed() };
        c.name = c"n".as_ptr();
        c.authors = c"a\r\nb\n".as_ptr();
        c.references = c"".as_ptr();
        assert!(unsafe { meta(&c) }.unwrap_err().contains("avatar"));
        for v in [&mut c.avatar, &mut c.violent, &mut c.sexual, &mut c.commercial, &mut c.political_or_religious, &mut c.antisocial_or_hate, &mut c.credit, &mut c.redistribution, &mut c.modification] {
            *v = 2;
        }
        let m = unsafe { meta(&c) }.unwrap();
        assert_eq!((&m.authors[..], m.references.len()), (&["a".to_owned(), "b".to_owned()][..], 0));
        assert_eq!((m.permission.modification, m.permission.violent), (Modification::Allow, true));
    }

    #[test]
    fn empty_arguments_do_not_crash() {
        let mut size = 9;
        unsafe {
            assert!(body_convert_glb(std::ptr::null(), std::ptr::null(), 1, &mut size).is_null());
            assert_eq!(size, 0);
            assert!(!CStr::from_ptr(body_convert_error()).is_empty());
            assert!(body_convert_vrm1(std::ptr::null(), std::ptr::null(), 1, std::ptr::null_mut()).is_null());
            body_convert_free(std::ptr::null_mut(), 0);
        }
    }
}
