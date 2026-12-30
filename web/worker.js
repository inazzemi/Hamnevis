// Holds the model of one language and turns sound into text. Nothing it hears leaves this thread but the text.
import { BASE, VAD, PARA, PACKS, LANGS } from './catalog.js';
export {};
let wasm, run = 0;
const text = () => {
  const s = new TextDecoder().decode(new Uint8Array(wasm.memory.buffer, wasm.out(), wasm.out_len()));
  wasm.clear();
  return s;
};
const put = bytes => {
  const p = wasm.alloc(bytes.byteLength);
  new Uint8Array(wasm.memory.buffer, p, bytes.byteLength).set(new Uint8Array(bytes.buffer ?? bytes, bytes.byteOffset ?? 0, bytes.byteLength));
  return p;
};
const store = () => caches.open('hamnevis-models');

// a file as stored: from this browser, else downloaded and checked
async function get([name, size, sha], progress) {
  const url = BASE + name + '.gz', c = await store(), had = await c.match(url);
  if (had) return had;
  const r = await fetch(url).catch(() => { throw new Error('net'); });
  if (!r.ok) throw new Error('net');
  const all = new Uint8Array(size), reader = r.body.getReader();
  let n = 0;
  for (;;) {
    const { done, value } = await reader.read().catch(() => { throw new Error('net'); });
    if (done) break;
    if (n + value.length > size) throw new Error('damaged');
    all.set(value, n);
    progress(n += value.length);
  }
  const hash = [...new Uint8Array(await crypto.subtle.digest('SHA-256', all))].map(b => b.toString(16).padStart(2, '0')).join('');
  if (n !== size || hash !== sha) throw new Error('damaged');
  // a full disk or a private window: it still works, but is downloaded again next time
  await c.put(url, new Response(all, { headers: { 'content-length': size } })).catch(() => {});
  return new Response(all);
}

async function load(code) {
  const lang = LANGS.find(l => l[1] === code), files = [PACKS[lang[2]], VAD, PARA], total = files.reduce((a, f) => a + f[1], 0);
  let before = 0;
  const parts = [];
  for (const f of files) {
    parts.push(await get(f, n => postMessage({ type: 'progress', share: (before + n) / total })));
    before += f[1];
  }
  postMessage({ type: 'opening' });
  wasm = (await WebAssembly.instantiate(await (await fetch('./engine.wasm')).arrayBuffer(), {})).instance.exports;
  const at = [];
  for (const p of parts) {
    const b = new Uint8Array(await new Response(p.body.pipeThrough(new DecompressionStream('gzip'))).arrayBuffer());
    at.push([put(b), b.byteLength]);
  }
  const bad = wasm.load(...at.flat());
  at.forEach(([p, n]) => wasm.free(p, n));
  if (bad) throw new Error(text());
}

function begin(code, rate) {
  const c = new TextEncoder().encode(code), p = put(c), bad = wasm.begin(p, c.length, rate);
  wasm.free(p, c.length);
  if (bad) throw new Error(text());
}
function push(x) {
  const p = put(x);
  wasm.push(p, x.length);
  wasm.free(p, x.byteLength);
}
const report = (id, done, share) => postMessage({ type: 'text', id, text: text(), done, share });

let code;
onmessage = async ({ data: m }) => {
  try {
    if (m.type === 'load') {
      await load(code = m.code);
      postMessage({ type: 'ready' });
    } else if (m.type === 'begin') {
      begin(code, m.rate);
      run = m.id;
    } else if (m.type === 'sound' && m.id === run) {
      push(m.x);
      if (wasm.out_len()) report(m.id, false);
    } else if (m.type === 'end' && m.id === run) {
      wasm.end();
      report(m.id, true);
    } else if (m.type === 'drop') {
      run = 0;
    } else if (m.type === 'file') {
      run = m.id;
      begin(code, 16000);
      const step = 160000;
      for (let i = 0; i < m.x.length; i += step) {
        push(m.x.subarray(i, i + step));
        report(m.id, false, Math.min(1, (i + step) / m.x.length));
        await new Promise(r => setTimeout(r)); // lets "drop" in
        if (run !== m.id) return;
      }
      wasm.end();
      report(m.id, true);
    }
  } catch (e) {
    postMessage({ type: 'error', id: m.id, error: e instanceof WebAssembly.RuntimeError ? 'crash' : e.message });
  }
};
