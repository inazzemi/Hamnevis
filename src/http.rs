//! HTTPS downloads from huggingface.co through Windows itself (WinHTTP), so its proxy and certificate settings apply.
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::GetLastError;
use windows_sys::Win32::Networking::WinHttp::*;
use windows_sys::w;

struct Handle(*mut core::ffi::c_void);
impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: a handle WinHTTP gave us, closed once.
        unsafe { WinHttpCloseHandle(self.0) };
    }
}

fn check<T>(ok: bool, v: T) -> Result<T, String> {
    if ok {
        return Ok(v);
    }
    // SAFETY: no arguments.
    let e = unsafe { GetLastError() };
    Err(format!("The download failed. Check the internet connection and try again. (error {e})"))
}

/// Gets https://huggingface.co<path>, calling `sink` with each chunk. Ok(false): sink stopped it.
pub fn fetch(path: &str, sink: &mut dyn FnMut(&[u8]) -> bool) -> Result<bool, String> {
    let path: Vec<u16> = path.encode_utf16().chain([0]).collect();
    // SAFETY: strings are zero-terminated and buffers valid for the sizes given; handles are closed in reverse order.
    unsafe {
        let s = Handle(WinHttpOpen(w!("TinyASR-app/0.1"), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, null(), null(), 0));
        check(!s.0.is_null(), ())?;
        let c = Handle(WinHttpConnect(s.0, w!("huggingface.co"), 443, 0));
        check(!c.0.is_null(), ())?;
        let r = Handle(WinHttpOpenRequest(c.0, w!("GET"), path.as_ptr(), null(), null(), null(), WINHTTP_FLAG_SECURE));
        check(!r.0.is_null(), ())?;
        check(WinHttpSendRequest(r.0, null(), 0, null(), 0, 0, 0) != 0, ())?;
        check(WinHttpReceiveResponse(r.0, null_mut()) != 0, ())?;
        let (mut status, mut n) = (0u32, 4u32);
        let what = WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER;
        check(WinHttpQueryHeaders(r.0, what, null(), &mut status as *mut u32 as *mut _, &mut n, null_mut()) != 0, ())?;
        if status != 200 {
            return Err(format!("The download server answered with error {status}. Please try again later."));
        }
        let mut buf = vec![0u8; 64 * 1024];
        loop {
            let mut got = 0;
            check(WinHttpReadData(r.0, buf.as_mut_ptr() as *mut _, buf.len() as u32, &mut got) != 0, ())?;
            if got == 0 {
                return Ok(true);
            }
            if !sink(&buf[..got as usize]) {
                return Ok(false);
            }
        }
    }
}
