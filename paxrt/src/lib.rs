use std::ffi::{CStr, c_char};

#[unsafe(no_mangle)]
pub extern "C" fn __paxrt_println(s: *const c_char) {
    let s = unsafe { CStr::from_ptr(s) };
    if let Ok(str_slice) = s.to_str() {
        println!("{}", str_slice);
    } else {
        println!("<invalid utf-8 string>");
    }
}
