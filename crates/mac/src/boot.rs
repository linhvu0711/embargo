//! Says which start of the Mac this is.

use std::ffi::{CStr, c_char, c_int, c_void};
use std::ptr;

unsafe extern "C" {
    fn sysctlbyname(
        name: *const c_char,
        old: *mut c_void,
        old_length: *mut usize,
        new: *mut c_void,
        new_length: usize,
    ) -> c_int;
}

/// Another one after each start of the Mac. Empty when macOS doesn't say, so
/// that each start then looks like the same one.
pub fn boot_id() -> String {
    let mut text = [0_u8; 64];
    let mut length = text.len();
    // SAFETY: the name ends in a zero, `length` is the room that `text` has,
    // and nothing new is set.
    let failed = unsafe {
        sysctlbyname(
            c"kern.bootsessionuuid".as_ptr(),
            text.as_mut_ptr().cast(),
            &mut length,
            ptr::null_mut(),
            0,
        )
    };
    if failed != 0 {
        return String::new();
    }
    CStr::from_bytes_until_nul(&text)
        .map(|id| id.to_string_lossy().into())
        .unwrap_or_default()
}
