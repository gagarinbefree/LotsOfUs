// Only exact application files from the build-time inventory may enter this cache.
const scope = self.registration.scope;
const prefix = 'lotsofus-shell:' + scope + ':';
const name = prefix + revision;
const urls = new Map(assets.map(([path, hash]) => [new URL(path, scope).href, hash]));

/** Return the lowercase SHA-256 digest of `response` without consuming the cached body. */
async function digest(response) {
  const bytes = await response.clone().arrayBuffer();
  const hash = new Uint8Array(await crypto.subtle.digest('SHA-256', bytes));
  return Array.from(hash, byte => byte.toString(16).padStart(2, '0')).join('');
}

/** Fill a new revision from same-origin files. Discard partial updates on any error. */
async function prepare() {
  const cache = await caches.open(name);
  try {
    for (const [url, expected] of urls) {
      const response = await fetch(url, {cache: 'reload', credentials: 'omit', redirect: 'error'});
      if (!response.ok || await digest(response) !== expected) {
        throw new Error('Incomplete application update');
      }
      await cache.put(url, response);
    }
  } catch (error) {
    await caches.delete(name);
    throw error;
  }
}

/** Remove only this project's superseded revisions after old tabs close. */
async function activate() {
  for (const key of await caches.keys()) {
    if (key.startsWith(prefix) && key !== name) await caches.delete(key);
  }
  await self.clients.claim();
}

/** Return a known shell file at `url` from this revision, fetching only if evicted. */
async function cached(url) {
  const cache = await caches.open(name);
  return await cache.match(url) || fetch(url);
}

/** Keep the install `event` alive until every local resource is verified. */
self.addEventListener('install', event => event.waitUntil(prepare()));
/** Wait for safe cleanup before completing the activation `event`. */
self.addEventListener('activate', event => event.waitUntil(activate()));
/** Handle only safe shell GETs from `event`. Ignore query strings and unrelated requests. */
self.addEventListener('fetch', event => {
  const request = event.request;
  if (request.method !== 'GET' || request.headers.has('range')) return;
  const url = request.url === scope ? new URL('index.html', scope).href : request.url;
  if (urls.has(url)) event.respondWith(cached(url));
});
