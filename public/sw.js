/* CampusRS service worker: caches the shell and queues offline writes.
   This is the only hand-written JavaScript in the product. */

const CACHE = "campusrs-shell-v1";
const SHELL = ["/"];

self.addEventListener("install", (event) => {
  event.waitUntil(
    caches
      .open(CACHE)
      .then((cache) => cache.addAll(SHELL))
      .then(() => self.skipWaiting())
      .catch(() => self.skipWaiting())
  );
});

self.addEventListener("activate", (event) => {
  event.waitUntil(
    caches
      .keys()
      .then((keys) => Promise.all(keys.filter((key) => key !== CACHE).map((key) => caches.delete(key))))
      .then(() => self.clients.claim())
  );
});

self.addEventListener("fetch", (event) => {
  const request = event.request;
  if (request.method !== "GET") {
    // Queue server-function writes when the network is unavailable.
    if (request.method === "POST" && new URL(request.url).pathname.startsWith("/api/")) {
      event.respondWith(
        fetch(request.clone()).catch(async () => {
          await queueWrite(request);
          return new Response(JSON.stringify({ queued: true }), {
            status: 202,
            headers: { "content-type": "application/json" },
          });
        })
      );
    }
    return;
  }

  if (request.mode === "navigate") {
    event.respondWith(
      fetch(request)
        .then((response) => {
          const copy = response.clone();
          caches.open(CACHE).then((cache) => cache.put("/", copy));
          return response;
        })
        .catch(() => caches.match("/"))
    );
    return;
  }

  event.respondWith(
    caches.match(request).then(
      (cached) =>
        cached ||
        fetch(request).then((response) => {
          if (response.ok && request.url.startsWith(self.location.origin)) {
            const copy = response.clone();
            caches.open(CACHE).then((cache) => cache.put(request, copy));
          }
          return response;
        })
    )
  );
});

// ---------------------------------------------------------------------------
// Outbox (IndexedDB) for offline writes
// ---------------------------------------------------------------------------

function openDb() {
  return new Promise((resolve, reject) => {
    const open = indexedDB.open("campusrs-outbox", 1);
    open.onupgradeneeded = () => {
      open.result.createObjectStore("writes", { keyPath: "id", autoIncrement: true });
    };
    open.onsuccess = () => resolve(open.result);
    open.onerror = () => reject(open.error);
  });
}

async function queueWrite(request) {
  const body = await request.clone().text();
  const headers = {};
  request.headers.forEach((value, key) => {
    if (key.toLowerCase() !== "content-length") headers[key] = value;
  });
  const db = await openDb();
  await new Promise((resolve, reject) => {
    const tx = db.transaction("writes", "readwrite");
    tx.objectStore("writes").add({ url: request.url, body, headers, queuedAt: Date.now() });
    tx.oncomplete = () => resolve();
    tx.onerror = () => reject(tx.error);
  });
  if (self.registration.sync) {
    try {
      await self.registration.sync.register("campusrs-outbox");
    } catch (_) {
      /* Background Sync unsupported: replay on next online fetch. */
    }
  }
}

async function flushOutbox() {
  const db = await openDb();
  const writes = await new Promise((resolve, reject) => {
    const tx = db.transaction("writes", "readonly");
    const request = tx.objectStore("writes").getAll();
    request.onsuccess = () => resolve(request.result);
    request.onerror = () => reject(request.error);
  });
  for (const write of writes) {
    try {
      const response = await fetch(write.url, {
        method: "POST",
        headers: write.headers,
        body: write.body,
        credentials: "same-origin",
      });
      if (response.ok || response.status === 422) {
        // 422 is a validation response: replaying will never succeed.
        await new Promise((resolve) => {
          const tx = db.transaction("writes", "readwrite");
          tx.objectStore("writes").delete(write.id);
          tx.oncomplete = () => resolve();
        });
      }
    } catch (_) {
      return; // still offline, keep the queue
    }
  }
}

self.addEventListener("sync", (event) => {
  if (event.tag === "campusrs-outbox") {
    event.waitUntil(flushOutbox());
  }
});

self.addEventListener("message", (event) => {
  if (event.data === "flush-outbox") {
    event.waitUntil(flushOutbox());
  }
});

// ---------------------------------------------------------------------------
// Push notifications
// ---------------------------------------------------------------------------

self.addEventListener("push", (event) => {
  let payload = { title: "CampusRS", body: "" };
  if (event.data) {
    try {
      payload = { ...payload, ...event.data.json() };
    } catch (_) {
      payload.body = event.data.text();
    }
  }
  event.waitUntil(
    self.registration.showNotification(payload.title || "CampusRS", {
      body: payload.body || "",
      data: { url: payload.url || "/" },
      tag: "campusrs",
    })
  );
});

self.addEventListener("notificationclick", (event) => {
  event.notification.close();
  const url = (event.notification.data && event.notification.data.url) || "/";
  event.waitUntil(
    clients.matchAll({ type: "window", includeUncontrolled: true }).then((list) => {
      for (const client of list) {
        if (client.url.startsWith(self.location.origin)) {
          client.navigate(url);
          return client.focus();
        }
      }
      return clients.openWindow(url);
    })
  );
});
