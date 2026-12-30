//! Audio -> text with tinyasr.
use crate::lang::{name, tf};
use crate::{audio, catalog, store};
use std::path::PathBuf;

pub enum Input {
    File(PathBuf),
    Pcm(Vec<f32>),
    /// Pieces of a recording that is still going on; it is over when the sender is dropped.
    Live(std::sync::mpsc::Receiver<Vec<f32>>),
}

pub enum Outcome {
    Done { damaged: bool },
    Cancelled,
}

/// `report(share done, new text)`: called as the text grows; false cancels.
pub fn transcribe(lang: &catalog::Lang, input: Input, report: &mut dyn FnMut(f32, &str) -> bool) -> Result<Outcome, String> {
    let damaged_model = |_| tf("The {} model could not be loaded. Download it again.", name(lang));
    let mut models = tinyasr::Models::load_file(store::path(&catalog::PACKS[lang.pack]), store::path(&catalog::VAD)).map_err(damaged_model)?;
    models.set_para_file(Some(&store::path(&catalog::PARA))).map_err(damaged_model)?;
    models.set_threads(std::thread::available_parallelism().map_or(1, |n| (n.get() / 2).clamp(1, 4)));
    let mut t = tinyasr::Transcription::new(&models, lang.code, tinyasr::DEFAULT_BEAM)?;
    let mut last = None; // last character written
    let mut go = true;
    let mut drain = |t: &mut tinyasr::Transcription, done: f32| {
        go = go && report(done, "");
        while go && let Some(words) = t.next() {
            let mut s = String::new();
            for w in &words {
                if !w.join && last.is_some_and(|c| c != '\n') {
                    s.push(' ');
                }
                s.push_str(&w.text);
                last = w.text.chars().last().or(last);
            }
            go = report(done, &s);
        }
        go
    };
    let damaged = match input {
        Input::File(p) => audio::decode(&p, &mut |x, done| {
            t.push(x);
            drain(&mut t, done)
        })?,
        Input::Pcm(x) => {
            let n = x.len().max(1);
            for (i, c) in x.chunks(5 * audio::RATE as usize).enumerate() {
                t.push(c);
                if !drain(&mut t, (i * 5 * audio::RATE as usize) as f32 / n as f32) {
                    break;
                }
            }
            false
        }
        Input::Live(rx) => {
            // In long pieces: asked after every bit of sound, tinyasr takes the start of a word for silence and drops it
            // (first word right in 13 of 26 clips with 0.05 s pieces, 25 with 5 s or more).
            let mut x = Vec::new();
            for c in rx {
                x.extend(c);
                if x.len() >= 10 * audio::RATE as usize {
                    t.push(&x);
                    x.clear();
                    if !drain(&mut t, 0.0) {
                        break;
                    }
                }
            }
            t.push(&x);
            false
        }
    };
    t.finish();
    Ok(if drain(&mut t, 1.0) { Outcome::Done { damaged } } else { Outcome::Cancelled })
}
