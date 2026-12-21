// Exercise the actual release tree in a disposable Chrome profile, including offline use.
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { createServer } from 'node:http';
import { extname, resolve, sep } from 'node:path';
import { fileURLToPath } from 'node:url';
import { chromium } from 'playwright-core';
import { account, open, send } from './reference.mjs';
import { parseSegment, segment } from './segment.mjs';

const root = fileURLToPath(new URL('../client/build/pages/', import.meta.url));
const types = {'.js':'text/javascript', '.mjs':'text/javascript', '.json':'application/json',
  '.html':'text/html', '.wasm':'application/wasm', '.webmanifest':'application/manifest+json',
  '.png':'image/png', '.svg':'image/svg+xml', '.ttf':'font/ttf'};

/** Serve only public files under the Pages prefix for a loopback request `req`.
 * Finish `res` with the file or an empty rejection without logging paths. */
async function serve(req, res) {
  const path = new URL(req.url, 'http://localhost').pathname;
  const file = resolve(root, path.slice('/LotsOfUs/'.length) || 'index.html');
  if (path.startsWith('/LotsOfUs/') && file.startsWith(resolve(root) + sep)) {
    try {
      const body = await readFile(file);
      res.setHeader('Content-Type', types[extname(file)] || 'application/octet-stream');
      res.end(body);
      return;
    } catch { /* Missing assets must fail the browser check. */ }
  }
  res.writeHead(404).end();
}

/** Require Flutter's first frame and a working WebAssembly module on `page`. */
async function ready(page) {
  await page.waitForFunction(() => document.documentElement.dataset.ready === 'true'
    && document.querySelector('flutter-view') !== null, null, {timeout: 60000});
  assert.match(await page.title(), /^LotsOfUs/);
}

/** Use the public reference account in `page` to read a JavaScript LOT, then
 * decrypt a browser reply independently. Return no plaintext to the log. */
async function exchange(page) {
  const a = await account(0), b = await account(255);
  const packet = await send(b, a, Buffer.from('synthetic'));
  const offset = 112 + packet[77];
  const card = Buffer.concat([packet.subarray(1, 33), packet.subarray(offset, offset + 129)]).toString('hex');
  const bytes = await page.evaluate(({card, file, peer}) => {
    const {api} = globalThis.lots;
    const user = api.BrowserSession.restore('abandon '.repeat(23) + 'art');
    try {
      const input = Uint8Array.from(file);
      if (user.import_lot(input) !== 1 || user.import_lot(input) !== 0) throw Error('Import failed');
      const [row] = JSON.parse(user.list(peer, undefined, 1));
      if (row.outgoing || row.text !== 'synthetic') throw Error('Read failed');
      const out = JSON.parse(user.send(card, 'receipt', 'Test', 1700000000));
      return Array.from(user.export_lot(out.journalId, out.number));
    } finally {
      user.free();
    }
  }, {card, file: [...segment([packet])], peer: b.id.toString('hex')});
  const [block] = parseSegment(Buffer.from(bytes));
  assert.ok((await open(b, block)).text.equals(Buffer.from('receipt')));
}

/** Verify installability, scope and a second offline launch at `url` in a fresh profile. */
async function check(url) {
  const browser = await chromium.launch({channel:'chrome', headless:true});
  try {
    const context = await browser.newContext({viewport:{width:390,height:844}});
    // Record every attempted registration, including failures hidden by the Flutter loader.
    await context.addInitScript(() => {
      const workers = navigator.serviceWorker;
      const register = workers.register.bind(workers);
      globalThis.workerAttempts = [];
      /** Record the resolved script URL for `script` and forward `options` unchanged.
       * Return the browser's original registration promise, including any rejection. */
      workers.register = (script, options) => {
        globalThis.workerAttempts.push(new URL(script, document.baseURI).href);
        return register(script, options);
      };
    });
    const page = await context.newPage();
    page.on('pageerror', error => console.error('Browser error', error.name));
    page.on('response', response => {
      if (response.status() >= 400) console.error('Asset failure', response.status(), new URL(response.url()).pathname);
    });
    await page.goto(url);
    await ready(page);
    await page.waitForFunction(() => !!navigator.serviceWorker.controller, null, {timeout:120000});
    assert.deepEqual(await page.evaluate(() => globalThis.workerAttempts), [url + 'sw.js']);
    const info = await page.evaluate(async () => {
      const worker = await navigator.serviceWorker.ready;
      const manifest = await (await fetch(document.querySelector('link[rel=manifest]').href)).json();
      for (const icon of manifest.icons) {
        const image = new Image();
        image.src = icon.src;
        await image.decode();
        if (image.width + 'x' + image.height !== icon.sizes) throw Error('Icon mismatch');
      }
      return {scope: worker.scope, start: new URL(manifest.start_url, document.baseURI).href,
        display: manifest.display, version: lots.api.version()};
    });
    assert.deepEqual(info, {scope:url, start:url, display:'standalone', version: process.argv[2]});
    await context.setOffline(true);
    await page.reload();
    await ready(page);
    assert.deepEqual(await page.evaluate(() => globalThis.workerAttempts), [url + 'sw.js']);
    await exchange(page);
    console.log('Flutter first frame, install assets, offline reload and two-way LOT exchange passed.');
  } finally {
    await browser.close();
  }
}

if (process.argv[3] === '--live') {
  await check('https://gagarinbefree.github.io/LotsOfUs/');
} else {
  const server = createServer(serve);
  await new Promise(resolve => server.listen(0, '127.0.0.1', resolve));
  try {
    await check('http://127.0.0.1:' + server.address().port + '/LotsOfUs/');
  } finally {
    server.close();
  }
}
