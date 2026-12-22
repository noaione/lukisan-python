//! The scan search must survive a system that refuses new threads.
#![cfg(unix)]

use std::ffi::{c_int, c_void};

use jpegli_bridge::JpegConfig;

/// Shadows libc's version for this test binary; libtest falls back to the main thread.
#[unsafe(no_mangle)]
extern "C" fn pthread_create(
    _thread: *mut c_void,
    _attributes: *const c_void,
    _start: *mut c_void,
    _argument: *mut c_void,
) -> c_int {
    const EAGAIN: c_int = if cfg!(target_vendor = "apple") {
        35
    } else {
        11
    };
    EAGAIN
}

#[test]
fn search_runs_without_worker_threads() {
    // Below 65536 pixels the search never starts a thread.
    let (width, height) = (288u32, 256u32);
    let pixels: Vec<u8> = (0..width * height * 3)
        .map(|i| (i / 7 % 251) as u8)
        .collect();
    let encode = |threads| {
        JpegConfig::new(width, height)
            .with_quality(85)
            .with_progressive_search(true)
            .with_threads(threads)
            .encode_u8(&pixels)
            .expect("encode")
            .data
    };
    assert_eq!(encode(4), encode(1));
}
