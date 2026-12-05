// Offline support: cache the app shell, serve from cache, refresh in the background.
// Only same-origin GET requests are handled; GitHub API calls always go to the network.
const CACHE = 'shoonya-v2';

self.addEventListener('install', (e) => {
  e.waitUntil((async () => {
    const cache = await caches.open(CACHE);
    const res = await fetch('./', { cache: 'no-cache' });
    const html = await res.clone().text();
    await cache.put('./', res);
    // pick up the wasm/js/css files that index.html references
    const urls = new Set();
    for (const m of html.matchAll(/(?:href|src)="([^"]+)"|'([^']+\.(?:js|wasm|css))'/g)) {
      const u = m[1] || m[2];
      if (u && !u.startsWith('http') && !u.startsWith('data:')) urls.add(u);
    }
    await Promise.all([...urls].map((u) => cache.add(new Request(u, { cache: 'no-cache' })).catch(() => {})));
    self.skipWaiting();
  })());
});

self.addEventListener('activate', (e) => {
  e.waitUntil((async () => {
    for (const k of await caches.keys()) if (k.startsWith('shoonya-') && k !== CACHE) await caches.delete(k); // other apps share this storage
    await self.clients.claim();
  })());
});

self.addEventListener('fetch', (e) => {
  const req = e.request;
  const url = new URL(req.url);
  if (req.method !== 'GET' || url.origin !== location.origin) return;
  const key = req.mode === 'navigate' ? './' : req;
  e.respondWith((async () => {
    const cache = await caches.open(CACHE);
    const cached = await cache.match(key, { ignoreSearch: req.mode === 'navigate' });
    const network = fetch(req).then((res) => {
      if (res.ok) cache.put(key, res.clone());
      return res;
    }).catch(() => cached);
    if (cached) { e.waitUntil(network); return cached; }
    return network;
  })());
});
