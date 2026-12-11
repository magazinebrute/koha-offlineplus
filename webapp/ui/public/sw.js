// Lets the app open and run with no internet connection, in a browser tab or installed as an app
// (Chromebooks, Chrome and Edge). Only the app's own files are cached here; library data lives in
// the page's IndexedDB, never in this cache.
//
// On install, every file of this version is copied into the cache at once, so the app works
// offline even after a single visit. The build fills in FILES and VERSION (see vite.config.js).
// The page itself is fetched from the network first, so a new version arrives as soon as the site
// can be reached, but only for a few seconds: on a network that is up but not working, the saved
// copy opens instead of a blank screen.

const FILES = self.__OFFLINEPLUS_FILES__ || [];
const VERSION = self.__OFFLINEPLUS_VERSION__ || 'dev';
const CACHE = `offlineplus-${VERSION}`;
const WAIT_MS = 4000;

const home = () => new URL('./', self.registration.scope).href;

self.addEventListener('install', (e) => {
  e.waitUntil(
    caches
      .open(CACHE)
      .then((c) => c.addAll(['./', ...FILES].map((f) => new Request(new URL(f, self.registration.scope), { cache: 'reload' }))))
      .then(() => self.skipWaiting()),
  );
});

self.addEventListener('activate', (e) => {
  e.waitUntil(
    caches
      .keys()
      .then((keys) => Promise.all(keys.filter((k) => k.startsWith('offlineplus') && k !== CACHE).map((k) => caches.delete(k))))
      .then(() => self.clients.claim()),
  );
});

function fromNetwork(req, ms) {
  return new Promise((resolve, reject) => {
    const timer = setTimeout(() => reject(new Error('slow network')), ms);
    fetch(req).then(
      (res) => { clearTimeout(timer); resolve(res); },
      (err) => { clearTimeout(timer); reject(err); },
    );
  });
}

self.addEventListener('fetch', (e) => {
  const req = e.request;
  const url = new URL(req.url);
  if (req.method !== 'GET' || url.origin !== self.location.origin) return;

  // The page: network first (briefly), then the saved copy.
  if (req.mode === 'navigate') {
    e.respondWith(
      fromNetwork(req, WAIT_MS)
        .then((res) => {
          if (res.ok && res.type === 'basic') {
            const copy = res.clone();
            caches.open(CACHE).then((c) => c.put(home(), copy));
          }
          return res;
        })
        .catch(async () => (await caches.match(home())) || Response.error()),
    );
    return;
  }

  // Everything else: the saved copy, else the network (and save what comes back).
  e.respondWith(
    caches.match(req).then(
      (hit) =>
        hit ||
        fetch(req).then((res) => {
          if (res.ok && res.type === 'basic') {
            const copy = res.clone();
            caches.open(CACHE).then((c) => c.put(req, copy));
          }
          return res;
        }),
    ),
  );
});
