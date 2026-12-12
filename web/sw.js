const CACHE = "smoke-glass-v7.2";
const FILES = ["/","/index.html","/style.css","/panel.js","/icons.js","/connection.js","/glass.js","/player.js","/sites.js","/manifest.webmanifest","/icon-180.png","/icon-192.png","/icon-512.png"];
self.addEventListener("install", event => event.waitUntil(
  caches.open(CACHE).then(cache => cache.addAll(FILES)).then(() => self.skipWaiting())
));
self.addEventListener("activate", event => event.waitUntil((async () => {
  for (const key of await caches.keys()) {
    if (key.startsWith("smoke-glass-") && key!==CACHE) await caches.delete(key);
  }
  await self.clients.claim();
})()));
self.addEventListener("fetch", event => {
  const req = event.request;
  const url = new URL(req.url);
  if (url.origin === self.location.origin && req.method==="GET" && FILES.includes(url.pathname) && !url.search) {
    event.respondWith((async () => {
      try {
        return await fetch(req, {cache:"no-store"});
      } catch (error) {
        const saved = await (await caches.open(CACHE)).match(req);
        if (!saved) throw error;
        return saved;
      }
    })());
  }
});
