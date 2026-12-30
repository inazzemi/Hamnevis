//! tinyasr for the web page, as plain WebAssembly exports (see worker.js). One worker holds one language, so the models
//! are loaded once and never freed; to change the language, the page starts another worker.
#[path = "../../../src/resample.rs"]
mod resample;
use resample::{RATE, Resampler};
use std::cell::RefCell;
use tinyasr::{DEFAULT_BEAM, Files, Models, Transcription};

#[derive(Default)]
struct State {
    models: Option<&'static Models>,
    run: Option<(Transcription<'static>, Resampler, Vec<f32>, Option<char>)>, // .., waiting samples, last character written
    out: String,                                                               // text or error, for the page to take
}

thread_local!(static S: RefCell<State> = RefCell::default());

#[unsafe(no_mangle)]
pub extern "C" fn alloc(bytes: usize) -> *mut u8 {
    Box::leak(vec![0f64; bytes.div_ceil(8)].into_boxed_slice()).as_mut_ptr() as *mut u8
}
/// # Safety
/// `p` came from `alloc(bytes)` and is not used again.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn free(p: *mut u8, bytes: usize) {
    // SAFETY: as promised above.
    drop(unsafe { Box::from_raw(std::ptr::slice_from_raw_parts_mut(p as *mut f64, bytes.div_ceil(8))) });
}

fn result(r: Result<(), String>) -> i32 {
    match r {
        Ok(()) => 0,
        Err(e) => {
            S.with_borrow_mut(|s| s.out = e);
            1
        }
    }
}

/// 0: ready. 1: the error is in `out`.
/// # Safety
/// The three ranges are readable; they may be freed afterwards.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn load(asr: *const u8, asr_len: usize, vad: *const u8, vad_len: usize, para: *const u8, para_len: usize) -> i32 {
    // SAFETY: as promised above.
    let (asr, vad, para) = unsafe { (std::slice::from_raw_parts(asr, asr_len), std::slice::from_raw_parts(vad, vad_len), std::slice::from_raw_parts(para, para_len)) };
    let load = || {
        let mut m = Models::load(Files { asr, vad })?;
        m.set_para(Some(para))?;
        S.with_borrow_mut(|s| s.models = Some(Box::leak(Box::new(m))));
        Ok::<(), &str>(())
    };
    result(load().map_err(String::from))
}

/// Starts a recording of sound at `rate`; an unfinished one is dropped.
/// # Safety
/// `code` is `len` bytes of UTF-8.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn begin(code: *const u8, len: usize, rate: u32) -> i32 {
    // SAFETY: as promised above.
    let code = std::str::from_utf8(unsafe { std::slice::from_raw_parts(code, len) }).unwrap_or("");
    let models = S.with_borrow(|s| s.models);
    result(models.ok_or("no model".into()).and_then(|m| Transcription::new(m, code, DEFAULT_BEAM)).map(|t| {
        S.with_borrow_mut(|s| {
            s.out.clear();
            s.run = Some((t, Resampler::new(rate), Vec::new(), None));
        })
    }))
}

/// More sound. Text that is ready is added to `out`.
/// # Safety
/// `x` is `n` samples.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn push(x: *const f32, n: usize) {
    // SAFETY: as promised above.
    hear(unsafe { std::slice::from_raw_parts(x, n) }, false);
}

/// The recording is over: the rest of its text is added to `out`.
#[unsafe(no_mangle)]
pub extern "C" fn end() {
    hear(&[], true);
    S.with_borrow_mut(|s| s.run = None);
}

fn hear(x: &[f32], end: bool) {
    S.with_borrow_mut(|s| {
        let Some((t, rs, wait, last)) = &mut s.run else { return };
        rs.run(x, end, wait);
        // In long pieces, as in the Windows program (engine.rs): asked after every bit of sound, tinyasr drops the
        // beginnings of words.
        if !end && wait.len() < 10 * RATE as usize {
            return;
        }
        t.push(wait);
        wait.clear();
        if end {
            t.finish();
        }
        for words in t.by_ref() {
            for w in &words {
                if !w.join && last.is_some_and(|c| c != '\n') {
                    s.out.push(' ');
                }
                s.out.push_str(&w.text);
                *last = w.text.chars().last().or(*last);
            }
        }
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn out() -> *const u8 {
    S.with_borrow(|s| s.out.as_ptr())
}
#[unsafe(no_mangle)]
pub extern "C" fn out_len() -> usize {
    S.with_borrow(|s| s.out.len())
}
#[unsafe(no_mangle)]
pub extern "C" fn clear() {
    S.with_borrow_mut(|s| s.out.clear());
}
