//! The default microphone, as 16 kHz mono (Windows converts).
use crate::audio::RATE;
use crate::lang::t;
use std::ptr::null_mut;
use windows_sys::Win32::Media::Audio::*;

const HDR: u32 = size_of::<WAVEHDR>() as u32;

/// Records until `go(everything so far)` returns false.
pub fn record(go: &mut dyn FnMut(&[f32]) -> bool) -> Result<Vec<f32>, String> {
    let fmt = WAVEFORMATEX {
        wFormatTag: WAVE_FORMAT_PCM as u16,
        nChannels: 1,
        nSamplesPerSec: RATE,
        nAvgBytesPerSec: RATE * 2,
        nBlockAlign: 2,
        wBitsPerSample: 16,
        cbSize: 0,
    };
    let mut h: HWAVEIN = null_mut();
    // SAFETY: fmt and h are valid; no callback.
    if unsafe { waveInOpen(&mut h, WAVE_MAPPER, &fmt, 0, 0, CALLBACK_NULL) } != 0 {
        return Err(t("No microphone could be opened. Check that one is connected, and that Settings > Privacy & security > Microphone lets desktop apps use it.").into());
    }
    let mut data = vec![[0i16; RATE as usize / 20]; 40]; // 2 s of slack
    let mut hdrs: Vec<WAVEHDR> = data
        .iter_mut()
        .map(|d| WAVEHDR { lpData: d.as_mut_ptr() as *mut u8, dwBufferLength: size_of_val(d) as u32, ..Default::default() })
        .collect();
    let mut pcm = Vec::new();
    // SAFETY: the buffers and headers stay in place until the device is reset and closed below.
    unsafe {
        let p = hdrs.as_mut_ptr();
        for i in 0..data.len() {
            waveInPrepareHeader(h, p.add(i), HDR);
            waveInAddBuffer(h, p.add(i), HDR);
        }
        let started = waveInStart(h) == 0;
        let take = |i: usize, pcm: &mut Vec<f32>| {
            let n = (*p.add(i)).dwBytesRecorded as usize / 2;
            let x = std::slice::from_raw_parts((*p.add(i)).lpData as *const i16, n);
            pcm.extend(x.iter().map(|&s| s as f32 / 32768.0));
        };
        let done = |i: usize| std::ptr::read_volatile(&raw const (*p.add(i)).dwFlags) & WHDR_DONE != 0;
        let mut next = 0;
        while started && go(&pcm) {
            std::thread::sleep(std::time::Duration::from_millis(25));
            while done(next) {
                take(next, &mut pcm);
                (*p.add(next)).dwBytesRecorded = 0; // so that a reset cannot hand this audio back twice
                waveInAddBuffer(h, p.add(next), HDR);
                next = (next + 1) % data.len();
            }
        }
        waveInReset(h); // hands back every buffer, the current one partly filled
        for k in 0..data.len() {
            let i = (next + k) % data.len();
            if done(i) {
                take(i, &mut pcm);
            }
            waveInUnprepareHeader(h, p.add(i), HDR);
        }
        waveInClose(h);
        if !started {
            return Err(t("The microphone could not be started. Another program may be using it.").into());
        }
    }
    if pcm.iter().all(|&x| x == 0.0) {
        return Err(t("The microphone recorded only silence. Check that it is not muted, and that Settings > Privacy & security > Microphone lets desktop apps use it.").into());
    }
    Ok(pcm)
}
