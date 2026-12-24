// Keeps the files that rarely change. GitHub Pages lets browsers keep everything for only ten minutes.
// To start afresh, raise the number: the old store is deleted.
const STORE = 'calciometro-2';
const base = new URL(self.registration.scope).pathname;
// The hash in the name changes with the content, so these never get old.
const HASHED = /^(.+)-[0-9a-f]{16}\.(js|wasm|css|json)$/;
const STEADY = /^(fonts\/|crests\/|favicon\.svg$)/;

const name = url => url.origin === location.origin && url.pathname.startsWith(base) && !url.search ? url.pathname.slice(base.length) : '';

/** Stores a good answer and drops older versions of the same file. */
async function keep(store, url, response) {
  if (!response.ok || response.type !== 'basic') return;
  await store.put(url, response);
  const own = HASHED.exec(name(new URL(url)));
  if (!own) return;
  for (const { url: other } of await store.keys()) {
    const old = HASHED.exec(name(new URL(other)));
    if (old && other !== url && old[1] === own[1] && old[2] === own[2]) await store.delete(other);
  }
}

async function answer(event, hashed) {
  const { url } = event.request;
  let store, known;
  try {
    store = await caches.open(STORE);
    known = await store.match(url, { ignoreVary: true });
  } catch { /* Without a store the network answers. */ }
  if (known && hashed) return known;
  const fresh = fetch(event.request);
  if (store) event.waitUntil(fresh.then(r => keep(store, url, r.clone())).catch(() => {}));
  return known ?? fresh;
}

self.addEventListener('install', () => self.skipWaiting());
self.addEventListener('activate', event => event.waitUntil((async () => {
  // The address is shared with other projects: only stores of this site are ours.
  for (const key of await caches.keys()) if (key.startsWith('calciometro-') && key !== STORE) await caches.delete(key);
  await self.clients.claim();
})()));

// Pages, films, parts of files and other addresses, such as the live score, are left to the browser.
self.addEventListener('fetch', event => {
  const { request } = event;
  if (request.method !== 'GET' || request.mode === 'navigate' || request.headers.has('range')) return;
  const file = name(new URL(request.url)), hashed = HASHED.test(file);
  if (hashed || STEADY.test(file)) event.respondWith(answer(event, hashed));
});

// The first visit loads its files before this worker runs. The page names them, and they come from the browser's own store.
self.addEventListener('message', event => event.waitUntil((async () => {
  const store = await caches.open(STORE);
  for (const url of event.data) {
    const file = name(new URL(url));
    if ((HASHED.test(file) || STEADY.test(file)) && !await store.match(url, { ignoreVary: true })) await keep(store, url, await fetch(url, { cache: 'force-cache' }));
  }
})().catch(() => {})));
