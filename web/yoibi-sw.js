// GitHub Pages cannot set the two headers required by shared Wasm memory.
// Isolate the game's navigation and workers. Leave media Range requests
// and other projects on the same origin alone.
const root = new URL(self.registration.scope);
const pages = new Set([root.pathname, root.pathname + 'index.html']);
const companion = new URL('companion.html',root);
const workers = new Set(['worker', 'sharedworker', 'audioworklet']);

self.addEventListener('install', event => event.waitUntil(self.skipWaiting()));
self.addEventListener('activate', event => event.waitUntil(self.clients.claim()));

self.addEventListener('fetch', event => {
  const request = event.request;
  if (request.method !== 'GET' || request.headers.has('Range')) return;
  const url = new URL(request.url);
  if (url.origin !== root.origin || !url.pathname.startsWith(root.pathname)) return;
  const page = request.mode === 'navigate' && pages.has(url.pathname);
  if (request.mode === 'navigate' && url.pathname === companion.pathname) {
    event.respondWith(revalidate(request, 'companion'));
  } else if (page || workers.has(request.destination)) {
    event.respondWith(revalidate(request, page ? 'page' : 'worker'));
  } else if (/\.(js|wasm|json|css|pak)$/.test(url.pathname)) {
    // Revalidate the Wasm and its bindings together when a release changes, and the extra sounds
    // that may come with it.
    event.respondWith(revalidate(request, 'asset'));
  }
});

async function revalidate(request, kind) {
  const response = await fetch(request, { cache:'no-cache' });
  if (!response.ok || response.redirected || response.status === 206) return response;
  const headers = new Headers(response.headers);
  // The network fetch alone cannot evict a fresh entry in the renderer's
  // memory cache. Ask it to revalidate these responses on the next load.
  headers.set('Cache-Control', 'no-cache');
  if (kind !== 'asset') {
    headers.set('Cross-Origin-Embedder-Policy', 'require-corp');
    headers.set('Cross-Origin-Resource-Policy', 'same-origin');
  }
  if (kind === 'page') {
    headers.append('Server-Timing', 'yoibi-escorts');
    headers.set('Cross-Origin-Opener-Policy', 'same-origin');
    headers.set('Referrer-Policy', 'no-referrer');
    headers.set('Content-Security-Policy',
      "default-src 'none'; script-src 'self' 'wasm-unsafe-eval' blob:; worker-src 'self' blob:; " +
      "connect-src 'self' wss:; style-src 'self'; font-src 'self'; img-src 'self' data:; " +
      "media-src 'self'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'; " +
      "frame-src " + companion.href);
  } else if (kind === 'companion') {
    headers.set('Referrer-Policy', 'no-referrer');
    headers.set('Content-Security-Policy',
      "default-src 'none'; script-src 'self' 'wasm-unsafe-eval'; connect-src 'self'; " +
      "frame-ancestors 'self'; base-uri 'none'; form-action 'none'");
  }
  return new Response(response.body, { status:response.status, statusText:response.statusText, headers });
}
