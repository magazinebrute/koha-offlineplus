// Lets the app open with no internet connection. Only the app's own files are cached here;
// library data lives in the page's IndexedDB, never in this cache.
// Network first, so a new version arrives as soon as the site can be reached.

const CACHE = 'offlineplus-app';

self.addEventListener('install', () => self.skipWaiting());
self.addEventListener('activate', (e) => e.waitUntil(self.clients.claim()));

self.addEventListener('fetch', (e) => {
  const req = e.request;
  if (req.method !== 'GET' || new URL(req.url).origin !== self.location.origin) return;
  e.respondWith(
    fetch(req)
      .then((res) => {
        if (res.ok && res.type === 'basic') {
          const copy = res.clone();
          caches.open(CACHE).then((c) => c.put(req, copy));
        }
        return res;
      })
      .catch(async () => {
        const c = await caches.open(CACHE);
        return (await c.match(req)) || (req.mode === 'navigate' ? c.match(new URL('./', self.registration.scope).href) : undefined) || Response.error();
      }),
  );
});
