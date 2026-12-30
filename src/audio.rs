//! Any common audio or video file -> 16 kHz mono, handed over in pieces so long files need little memory.
use crate::lang::{t, tf};
pub use crate::resample::RATE;
use crate::resample::Resampler;
use std::path::Path;
use symphonia::core::codecs::audio::well_known::CODEC_ID_OPUS;
use symphonia::core::errors::Error;
use symphonia::core::formats::{TrackType, probe::Hint};
use symphonia::core::io::MediaSourceStream;

struct Opus(*mut unsafe_libopus::OpusDecoder);

impl Opus {
    fn new() -> Result<Opus, String> {
        let mut err = 0;
        // SAFETY: a valid rate and channel count; err outlives the call.
        let d = unsafe { unsafe_libopus::opus_decoder_create(RATE as i32, 1, &mut err) };
        if d.is_null() { Err("cannot start the Opus decoder".into()) } else { Ok(Opus(d)) }
    }
    fn decode<'a>(&mut self, p: &[u8], out: &'a mut [f32; 1920]) -> &'a [f32] {
        // SAFETY: the decoder is alive; p and out are valid for the lengths given (120 ms, the longest packet).
        let n = unsafe { unsafe_libopus::opus_decode_float(self.0, p.as_ptr(), p.len() as i32, out.as_mut_ptr(), out.len() as i32, 0) };
        &out[..n.max(0) as usize]
    }
}

impl Drop for Opus {
    fn drop(&mut self) {
        // SAFETY: made by opus_decoder_create, freed once.
        unsafe { unsafe_libopus::opus_decoder_destroy(self.0) }
    }
}

/// Decodes the file, calling `sink(audio, share of the file done)` until it returns false. Ok(true): the file broke off
/// or is damaged, and only the part before that was read.
pub fn decode(path: &Path, sink: &mut dyn FnMut(&[f32], f32) -> bool) -> Result<bool, String> {
    let file = std::fs::File::open(path).map_err(|e| tf("Cannot open the file: {}", &e.to_string()))?;
    let mut hint = Hint::new();
    if let Some(x) = path.extension().and_then(|x| x.to_str()) {
        hint.with_extension(x);
    }
    let mss = MediaSourceStream::new(Box::new(file), Default::default());
    let mut format = symphonia::default::get_probe()
        .probe(&hint, mss, Default::default(), Default::default())
        .map_err(|_| t("This file is damaged or its type is not supported. Try MP3, M4A, WAV, OGG, FLAC, MP4 or MOV.").to_string())?;
    let track = format.default_track(TrackType::Audio).ok_or(t("There is no sound in this file."))?;
    let (id, start, total) = (track.id, track.start_ts.get() as f64, track.duration.map_or(0.0, |d| d.get() as f64));
    let unsupported = || t("The sound in this file uses a format that is not supported.").to_string();
    let params = track.codec_params.as_ref().and_then(|p| p.audio()).ok_or_else(unsupported)?;
    let mut opus = if params.codec == CODEC_ID_OPUS { Some(Opus::new()?) } else { None };
    let mut decoder = match opus {
        Some(_) => None,
        None => Some(symphonia::default::get_codecs().make_audio_decoder(params, &Default::default()).map_err(|_| unsupported())?),
    };

    let (mut rs, mut raw, mut mono, mut out) = (Resampler::new(RATE), Vec::<f32>::new(), Vec::<f32>::new(), Vec::<f32>::new());
    let (mut any, mut damaged, mut done) = (false, false, 0f32);
    loop {
        let packet = match format.next_packet() {
            Ok(Some(p)) => p,
            Ok(None) => break,
            Err(Error::IoError(e)) if e.kind() == std::io::ErrorKind::UnexpectedEof => break,
            Err(_) => {
                damaged = true;
                break;
            }
        };
        if packet.track_id != id {
            continue;
        }
        mono.clear();
        let mut rate = RATE;
        if let Some(o) = &mut opus {
            mono.extend_from_slice(o.decode(&packet.data, &mut [0.0; 1920]));
        } else if let Some(d) = &mut decoder {
            match d.decode(&packet) {
                Ok(b) => {
                    let ch = b.spec().channels().count().max(1);
                    rate = b.spec().rate();
                    raw.resize(b.samples_interleaved(), 0.0);
                    b.copy_to_slice_interleaved(&mut raw);
                    mono.extend(raw.chunks_exact(ch).map(|f| f.iter().sum::<f32>() / ch as f32));
                }
                Err(Error::DecodeError(_) | Error::IoError(_)) => continue,
                Err(_) => {
                    damaged = true;
                    break;
                }
            }
        }
        if mono.is_empty() {
            continue;
        }
        any = true;
        if rate != rs.rate {
            rs.run(&[], true, &mut out);
            rs = Resampler::new(rate);
        }
        rs.run(&mono, false, &mut out);
        if total > 0.0 {
            done = ((packet.pts.get() as f64 - start) / total).clamp(0.0, 1.0) as f32;
        }
        if out.len() >= 5 * RATE as usize {
            if !sink(&out, done) {
                return Ok(false);
            }
            out.clear();
        }
    }
    rs.run(&[], true, &mut out);
    if !any {
        return Err(t("No sound could be read from this file.").into());
    }
    sink(&out, 1.0);
    Ok(damaged)
}
