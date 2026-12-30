// Hands the sound of the microphone over in pieces of about 50 ms, mixed to one channel.
registerProcessor('recorder', class extends AudioWorkletProcessor {
  constructor() {
    super();
    this.x = new Float32Array(Math.ceil(sampleRate / 20 / 128) * 128);
    this.n = 0;
  }
  process([input]) {
    if (!input.length) return true;
    for (let i = 0; i < input[0].length; i++) {
      let s = 0;
      for (const c of input) s += c[i];
      this.x[this.n++] = s / input.length;
    }
    if (this.n >= this.x.length) {
      this.port.postMessage(this.x.slice(0, this.n));
      this.n = 0;
    }
    return true;
  }
});
