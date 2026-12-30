//! Any sample rate -> 16 kHz. Also used by the web version (web/engine).
pub const RATE: u32 = 16_000;

/// Brings mono audio of any rate to 16 kHz, 10 s at a time. Whole seconds map to whole samples at both rates, so
/// blocks with a second of context on each side join without a seam.
pub struct Resampler {
    pub rate: u32,
    buf: Vec<f32>, // starts `ctx` samples before the next one to output
    ctx: usize,
}

impl Resampler {
    pub fn new(rate: u32) -> Self {
        Resampler { rate, buf: Vec::new(), ctx: 0 }
    }
    pub fn run(&mut self, x: &[f32], end: bool, out: &mut Vec<f32>) {
        self.buf.extend_from_slice(x);
        if self.rate == RATE {
            out.append(&mut self.buf);
            return;
        }
        let r = self.rate as usize;
        while self.buf.len() >= self.ctx + 11 * r || (end && self.buf.len() > self.ctx) {
            let last = self.buf.len() < self.ctx + 11 * r;
            let n = if last { self.buf.len() } else { self.ctx + 11 * r };
            let y = tinyasr::lid::resample(&self.buf[..n], self.rate, RATE);
            let from = (self.ctx / r * RATE as usize).min(y.len());
            let to = if last { y.len() } else { (from + 10 * RATE as usize).min(y.len()) };
            out.extend_from_slice(&y[from..to]);
            if last {
                self.buf.clear();
                return;
            }
            self.buf.drain(..self.ctx + 9 * r);
            self.ctx = r;
        }
    }
}
