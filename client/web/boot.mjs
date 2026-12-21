// Bootstrap the public WebAssembly API before Flutter can open an account.

/** Resolve with one bounded, explicitly selected file or null on cancellation.
 * Reject oversized and unreadable files without exposing their local names. */
function pick() {
  return new Promise((resolve, reject) => {
    const input = document.createElement('input');
    input.type = 'file';
    input.accept = '.lot';
    input.oncancel = () => resolve(null);
    input.onchange = async () => {
      const file = input.files?.[0];
      if (!file) return resolve(null);
      if (file.size > 8 * 1024 * 1024) return reject(new Error('Invalid segment size'));
      try {
        resolve(new Uint8Array(await file.arrayBuffer()));
      } catch {
        reject(new Error('File read failed'));
      }
    };
    input.click();
  });
}

/** Offer signed LOT `bytes` as a local download under public `name`.
 * Release the temporary blob URL after the browser has started the download. */
function download(bytes, name) {
  const blob = new Blob([bytes], {type: 'application/octet-stream'});
  const link = document.createElement('a');
  link.href = URL.createObjectURL(blob);
  link.download = name;
  try {
    link.click();
  } finally {
    setTimeout(() => URL.revokeObjectURL(link.href), 30000);
  }
}

/** Show a fixed retry message on initial loading failure. Never log client data. */
function unavailable() {
  const splash = document.querySelector('#startup');
  if (!splash) return;
  splash.querySelector('progress')?.remove();
  splash.querySelector('#status').textContent =
    'The app could not start. Check your connection and WebAssembly support.';
  splash.querySelector('a').hidden = false;
}

/** Start the WASM module and Flutter, then let the scoped worker prepare offline use. */
async function start() {
  const api = await import('./engine/lots.js');
  await api.default();
  globalThis.lots = Object.freeze({api, pick, download});
  window.addEventListener('flutter-first-frame', () => {
    document.querySelector('#startup')?.remove();
    document.documentElement.dataset.ready = 'true';
  }, {once: true});
  if ('serviceWorker' in navigator) {
    navigator.serviceWorker.register('./sw.js', {scope: './', updateViaCache: 'none'})
      .catch(() => { document.documentElement.dataset.offline = 'unavailable'; });
  }
  const flutter = document.createElement('script');
  flutter.src = 'flutter_bootstrap.js';
  flutter.onerror = unavailable;
  document.body.append(flutter);
}

start().catch(unavailable);
