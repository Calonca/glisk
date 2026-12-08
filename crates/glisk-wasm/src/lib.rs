//! WASM exports for `glisk-core`.
//!
//! The host writes a UTF-8 request into memory from `glisk_alloc`, calls `glisk_run(ptr, len)`,
//! and reads the answer at the returned pointer: 4 bytes of length (little endian), then the bytes.
//! The answer stays valid until the next call.

use std::cell::RefCell;

thread_local! {
    static OUT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

#[no_mangle]
pub extern "C" fn glisk_alloc(len: usize) -> *mut u8 {
    let mut v = Vec::<u8>::with_capacity(len.max(1));
    let p = v.as_mut_ptr();
    std::mem::forget(v);
    p
}

/// # Safety
/// `ptr` and `len` must come from one `glisk_alloc` call.
#[no_mangle]
pub unsafe extern "C" fn glisk_free(ptr: *mut u8, len: usize) {
    drop(Vec::from_raw_parts(ptr, 0, len.max(1)));
}

/// # Safety
/// `ptr` must point to `len` readable bytes.
#[no_mangle]
pub unsafe extern "C" fn glisk_run(ptr: *const u8, len: usize) -> *const u8 {
    let bytes = std::slice::from_raw_parts(ptr, len);
    let req = String::from_utf8_lossy(bytes);
    let answer = glisk_core::run(&req);
    OUT.with(|o| {
        let mut o = o.borrow_mut();
        o.clear();
        o.extend_from_slice(&(answer.len() as u32).to_le_bytes());
        o.extend_from_slice(answer.as_bytes());
        o.as_ptr()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The host's round trip: a request written into `glisk_alloc` memory, `glisk_run`, the
    /// answer read back (length, then bytes), the request freed.
    fn call(req: &str) -> String {
        unsafe {
            let p = glisk_alloc(req.len());
            std::ptr::copy_nonoverlapping(req.as_ptr(), p, req.len());
            let out = glisk_run(p, req.len());
            glisk_free(p, req.len());
            let len =
                u32::from_le_bytes(std::slice::from_raw_parts(out, 4).try_into().unwrap()) as usize;
            String::from_utf8(std::slice::from_raw_parts(out.add(4), len).to_vec()).unwrap()
        }
    }

    #[test]
    fn a_request_round_trips() {
        let answer = call(
            r#"{"op":"render","target":"text","widget":"text $name\n","data":{"name":"frost tonight"}}"#,
        );
        assert!(
            answer.contains("\"ok\":true") && answer.contains("frost tonight"),
            "{answer}"
        );
    }

    #[test]
    fn an_empty_request_is_answered() {
        let answer = call("");
        assert!(answer.contains("\"ok\":false"), "{answer}");
    }
}
