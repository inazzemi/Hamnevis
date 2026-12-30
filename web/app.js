// The page: one language, one text, one big button. Sound goes from recorder.js to worker.js and nowhere else.
import { VAD, PARA, PACKS, LANGS, BASE } from './catalog.js';
const $ = id => document.getElementById(id), digits = s => String(s).replace(/\d/g, d => '۰۱۲۳۴۵۶۷۸۹'[d]);
const TAP = 350, TAIL = 200, LONGEST = 600_000; // ms; as in the Windows program (dictate.rs)
const ERRORS = {
  net: 'دانلود انجام نشد. اتصال اینترنت را بررسی و دوباره امتحان کنید.',
  damaged: 'فایل دانلودشده ناقص بود و کنار گذاشته شد. دوباره امتحان کنید.',
  crash: 'مشکلی پیش آمد؛ شاید حافظه‌ی دستگاه کافی نیست. صفحه را دوباره باز کنید.',
  denied: 'اجازه‌ی میکروفون داده نشد. از تنظیمات سایت در مرورگر، میکروفون را مجاز کنید.',
  nomic: 'میکروفونی پیدا نشد.',
  busy: 'میکروفون باز نشد. شاید برنامه‌ی دیگری از آن استفاده می‌کند.',
  silent: 'میکروفون فقط سکوت ضبط کرد. مطمئن شوید که قطع نیست.',
  nothing: 'صدایی شنیده نشد.',
  file: 'این فایل خراب است یا مرورگر شما نوعش را پشتیبانی نمی‌کند.',
};
const HINT = matchMedia('(hover: hover)').matches ? 'نگه دارید و حرف بزنید، یا یک بار بزنید. کلید Space هم کار می‌کند.' : 'نگه دارید و حرف بزنید، یا یک بار بزنید.';
let lang, worker, state = 'none', id = 0; // state: none, loading, ready, starting, listening, writing, reading (a file)

// ---- the language and its model
const files = l => [PACKS[l[2]], VAD, PARA];
const keep = { get: k => { try { return localStorage.getItem(k); } catch { return null; } }, set: (k, v) => { try { localStorage.setItem(k, v); } catch { /* a private window */ } } };
const byName = new Intl.Collator('fa');
for (const l of [...LANGS].sort((a, b) => (b[1] === 'fa') - (a[1] === 'fa') || byName.compare(a[4], b[4]))) $('language').add(new Option(l[4], l[1]));

async function choose(code) {
  lang = LANGS.find(l => l[1] === code) ?? LANGS.find(l => l[1] === 'fa');
  $('language').value = lang[1];
  keep.set('language', lang[1]);
  worker?.terminate();
  worker = null;
  const mine = lang, have = await Promise.all(files(lang).map(f => caches.open('hamnevis-models').then(c => c.match(BASE + f[0] + '.gz')).catch(() => null)));
  if (mine !== lang) return; // changed meanwhile
  if (have.every(Boolean)) return load(true);
  state = 'none';
  const size = files(lang).filter((_, i) => !have[i]).reduce((a, f) => a + f[1], 0);
  offer(`دریافت زبان ${lang[4]}`, 'فقط یک بار دانلود می‌شود و بعد از آن بدون اینترنت کار می‌کند.', `دانلود ${digits(Math.ceil(size / 1e6))} مگابایت`);
}
function offer(title, text, button) {
  $('write').hidden = true;
  $('get').hidden = false;
  $('get').classList.toggle('busy', !button);
  $('get-title').textContent = title;
  $('get-text').textContent = text;
  $('download').hidden = !button;
  if (button) $('download').textContent = button;
  $('progress').hidden = true;
}
function load(have) {
  state = 'loading';
  offer(have ? 'در حال آماده‌سازی' : `در حال دریافت زبان ${lang[4]}`, have ? '' : '۰٪', '');
  if (!have) [$('progress').hidden, $('progress').value] = [false, 0];
  worker = new Worker('./worker.js', { type: 'module' });
  worker.onmessage = e => heard(e.data);
  worker.onerror = () => heard({ type: 'error', error: 'crash' });
  worker.postMessage({ type: 'load', code: lang[1] });
}
function ready() {
  state = 'ready';
  $('get').hidden = true;
  $('write').hidden = false;
  $('text').dir = lang[3] ? 'rtl' : 'ltr';
  $('text').lang = lang[1].split(/[-_]/)[0];
  say(HINT);
  buttons();
}

// ---- what the worker says
function heard(m) {
  if (m.type === 'progress') {
    $('progress').hidden = false;
    $('progress').value = m.share;
    $('get-text').textContent = `${digits(Math.floor(m.share * 100))}٪`;
  } else if (m.type === 'opening') {
    $('progress').hidden = true;
    offer('در حال آماده‌سازی', '', '');
  } else if (m.type === 'ready') {
    navigator.storage?.persist?.().catch(() => {}); // asks the browser not to throw the model away
    ready();
  } else if (m.type === 'text' && m.id === id) {
    insert(m.text);
    if (state === 'reading' && !m.done) say(`در حال تبدیل به متن  ${digits(Math.floor(m.share * 100))}٪`);
    if (m.done) {
      state = 'ready';
      say(any ? HINT : ERRORS.nothing, !any);
      buttons();
    }
  } else if (m.type === 'error' && (m.id === undefined || m.id === id)) {
    const text = ERRORS[m.error] ?? ERRORS.crash;
    worker?.terminate();
    worker = null;
    stopSound();
    state = 'none';
    offer('انجام نشد', text, 'دوباره امتحان کنید');
  }
}

// ---- the text
let any = false;
function insert(s) {
  s = s.replace(/^\s+/, any ? ' ' : '');
  if (!s.trim()) return;
  const t = $('text'), at = t.selectionStart, before = t.value.slice(0, at);
  if (before && !/\s$/.test(before) && !/^\s/.test(s)) s = ' ' + s;
  if (/^\s/.test(s) && (!before || /\s$/.test(before))) s = s.trimStart();
  t.setRangeText(s, at, t.selectionEnd, 'end');
  t.scrollTop = t.selectionEnd === t.value.length ? t.scrollHeight : t.scrollTop;
  any = true;
  changed();
}
let gone = '';
const changed = () => { gone = ''; $('new').textContent = 'جدید'; buttons(); };
function buttons() {
  const busy = !['ready', 'none', 'loading'].includes(state), empty = !$('text').value.trim();
  for (const b of ['copy', 'share', 'save']) $(b).disabled = empty;
  $('new').disabled = busy || (empty && !gone);
  $('language').disabled = busy;
  $('open').classList.toggle('off', busy);
  $('file').disabled = busy;
  $('mic').classList.toggle('on', state === 'starting' || state === 'listening');
  $('mic').classList.toggle('busy', state === 'writing' || state === 'reading');
  $('mic').setAttribute('aria-pressed', state === 'listening');
  $('cancel').classList.toggle('off', !(state === 'reading' || (state === 'listening' && free)));
}
const say = (s, bad = false) => { $('status').textContent = s; $('status').classList.toggle('bad', bad); };

// ---- the microphone
let sound, since, free = false, loud, limit;
async function start() {
  if (state !== 'ready') return;
  const my = ++id;
  [state, free, since, loud, any] = ['starting', false, performance.now(), 0, false];
  say('در حال روشن کردن میکروفون');
  buttons();
  const s = sound = {};
  try {
    // made at once, while the click still counts as permission to use sound
    s.ctx = new AudioContext();
    s.ctx.resume();
    if (!navigator.mediaDevices?.getUserMedia) throw new DOMException('', 'NotAllowedError');
    const [stream] = await Promise.all([navigator.mediaDevices.getUserMedia({ audio: { channelCount: 1, noiseSuppression: true, autoGainControl: true } }), s.ctx.audioWorklet.addModule('./recorder.js')]);
    s.stream = stream;
    if (my !== id || sound !== s) return close(s); // let go or cancelled meanwhile
    worker.postMessage({ type: 'begin', id: my, rate: s.ctx.sampleRate });
    s.node = new AudioWorkletNode(s.ctx, 'recorder', { numberOfOutputs: 0 });
    s.node.port.onmessage = ({ data: x }) => {
      if (sound !== s) return;
      let sum = 0;
      for (const v of x) sum += v * v;
      const rms = Math.sqrt(sum / x.length);
      loud = Math.max(loud, rms);
      $('mic').style.setProperty('--level', Math.min(1, Math.max(0, (20 * Math.log10(rms + 1e-6) + 55) / 40)).toFixed(2));
      worker.postMessage({ type: 'sound', id: my, x }, [x.buffer]);
      if (state === 'starting') {
        state = 'listening';
        listening();
      }
    };
    s.ctx.createMediaStreamSource(stream).connect(s.node);
    limit = setTimeout(finish, LONGEST); // so that a forgotten microphone does not stay open
  } catch (e) {
    close(s);
    if (my !== id) return;
    sound = null;
    state = 'ready';
    worker.postMessage({ type: 'drop' });
    say(ERRORS[{ NotAllowedError: 'denied', NotFoundError: 'nomic' }[e.name] ?? 'busy'], true);
    buttons();
  }
}
const listening = () => { say(free ? 'در حال شنیدن. برای پایان دوباره بزنید.' : 'در حال شنیدن'); buttons(); };
function close(s) {
  s?.stream?.getTracks().forEach(t => t.stop()); // the browser's recording mark goes out
  if (s?.ctx && s.ctx.state !== 'closed') s.ctx.close();
}
function stopSound() {
  clearTimeout(limit);
  close(sound);
  sound = null;
  $('mic').style.setProperty('--level', 0);
}
function finish() {
  if (state === 'starting') return cancel();
  if (state !== 'listening') return;
  const my = id;
  state = 'writing';
  say('در حال نوشتن');
  buttons();
  setTimeout(() => { // the last syllable
    stopSound();
    if (my !== id) return;
    if (!loud) {
      worker.postMessage({ type: 'drop' });
      state = 'ready';
      say(ERRORS.silent, true);
      return buttons();
    }
    worker.postMessage({ type: 'end', id: my });
  }, TAIL);
}
function cancel() {
  if (!['starting', 'listening', 'reading'].includes(state)) return;
  id++;
  stopSound();
  worker.postMessage({ type: 'drop' });
  state = 'ready';
  say(HINT);
  buttons();
}
const down = () => { if (state === 'listening' || state === 'starting') { if (free) finish(); } else start(); };
const up = () => {
  if (free || !['starting', 'listening'].includes(state)) return;
  if (performance.now() - since < TAP) { // a tap: goes on until the next one
    free = true;
    if (state === 'listening') listening();
  } else if (state === 'starting') { // the first time, the browser's question for permission takes the finger away
    free = true;
  } else finish();
};
let held = false;
$('mic').onpointerdown = e => { if (e.button) return; $('mic').setPointerCapture(e.pointerId); held = true; down(); };
$('mic').onpointerup = $('mic').onpointercancel = () => { if (held) { held = false; up(); } };
$('mic').oncontextmenu = e => e.preventDefault();
$('mic').onclick = e => { if (e.detail === 0 && !key) { down(); up(); } }; // screen readers
let key = false;
addEventListener('keydown', e => {
  if (e.key === 'Escape') cancel();
  if (e.code !== 'Space' || e.ctrlKey || e.metaKey || e.altKey || (e.target !== $('mic') && e.target.closest('textarea,select,button,a,input')) || $('write').hidden) return;
  e.preventDefault();
  if (!e.repeat && !key) { key = true; down(); }
});
addEventListener('keyup', e => { if (e.code === 'Space' && key) { e.preventDefault(); up(); setTimeout(() => key = false); } });
addEventListener('blur', () => { if (key) { key = false; up(); } });

// ---- files
async function open(file) {
  if (!file || state !== 'ready') return;
  const my = ++id;
  [state, any] = ['reading', false];
  say('در حال خواندن فایل');
  buttons();
  try {
    const b = await new OfflineAudioContext(1, 1, 16000).decodeAudioData(await file.arrayBuffer());
    if (my !== id) return;
    const x = new Float32Array(b.length);
    for (let c = 0; c < b.numberOfChannels; c++) b.getChannelData(c).forEach((v, i) => x[i] += v / b.numberOfChannels);
    worker.postMessage({ type: 'file', id: my, x }, [x.buffer]);
  } catch {
    if (my !== id) return;
    state = 'ready';
    say(ERRORS.file, true);
    buttons();
  }
}
$('file').onchange = e => { open(e.target.files[0]); e.target.value = ''; };
addEventListener('dragover', e => { e.preventDefault(); document.body.classList.toggle('over', state === 'ready'); });
addEventListener('dragleave', e => { if (!e.relatedTarget) document.body.classList.remove('over'); });
addEventListener('drop', e => { e.preventDefault(); document.body.classList.remove('over'); open(e.dataTransfer.files[0]); });

// ---- the other buttons
$('download').onclick = () => load(false);
$('language').onchange = e => choose(e.target.value);
$('cancel').onclick = cancel;
$('text').oninput = changed;
$('copy').onclick = async () => {
  try { await navigator.clipboard.writeText($('text').value); } catch { $('text').select(); document.execCommand('copy'); }
  $('copy').textContent = 'کپی شد';
  setTimeout(() => $('copy').textContent = 'کپی', 1500);
};
$('share').hidden = !navigator.share;
$('share').onclick = () => navigator.share({ text: $('text').value }).catch(() => {});
$('save').onclick = () => {
  const a = document.createElement('a');
  a.href = URL.createObjectURL(new Blob(['\ufeff', $('text').value], { type: 'text/plain;charset=utf-8' }));
  a.download = 'متن.txt';
  a.click();
  setTimeout(() => URL.revokeObjectURL(a.href), 1000);
};
$('new').onclick = () => { // once more brings it back
  if (gone) { $('text').value = gone; return changed(); }
  const was = $('text').value;
  $('text').value = '';
  changed();
  gone = was;
  $('new').textContent = 'برگرداندن';
  buttons();
};
addEventListener('beforeunload', e => { if ($('text').value.trim()) e.preventDefault(); });

if (!window.isSecureContext || !window.AudioWorkletNode || !window.DecompressionStream || !window.caches)
  offer('این مرورگر پشتیبانی نمی‌شود', window.isSecureContext ? 'لطفاً مرورگرتان را به‌روز کنید: کروم، اج، سافاری یا فایرفاکس.' : 'این صفحه باید با https باز شود.', '');
else choose(keep.get('language') ?? 'fa');
// asks at every visit whether the page has changed; the change shows at the next one
navigator.serviceWorker?.register('./sw.js').then(r => r.update()).catch(() => {});
