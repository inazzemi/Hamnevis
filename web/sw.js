// Keeps the page itself, so that it opens without internet. The models are kept by worker.js.
const VERSION = 'b514f4a0ec1c';
const FILES = ['./', './style.css', './app.js', './worker.js', './recorder.js', './catalog.js', './engine.wasm', './icon.svg', './icon-192.png', './tabaghe.svg',
  './manifest.webmanifest', './fonts/Vazirmatn-Regular.woff2', './fonts/Vazirmatn-SemiBold.woff2'];
const NAME = 'hamnevis-page-' + VERSION;
oninstall = e => e.waitUntil(caches.open(NAME).then(c => c.addAll(FILES.map(f => new Request(f, { cache: 'reload' })))).then(() => skipWaiting()));
onactivate = e => e.waitUntil(caches.keys().then(k => Promise.all(k.filter(n => n.startsWith('hamnevis-page-') && n !== NAME).map(n => caches.delete(n)))).then(() => clients.claim()));
onfetch = e => {
  if (e.request.method === 'GET' && new URL(e.request.url).origin === location.origin)
    e.respondWith(caches.open(NAME).then(c => c.match(e.request, { ignoreSearch: true })).then(r => r ?? fetch(e.request)));
};
