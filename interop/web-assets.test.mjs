// Check install metadata and the static-only cache on disposable build trees.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { mkdtemp, mkdir, writeFile, readFile, rm } from 'node:fs/promises';
import { join, resolve, dirname } from 'node:path';
import { tmpdir } from 'node:os';
import { packageShell, stageShell } from './package-web.mjs';

const web = new URL('../client/web/', import.meta.url);

/** Read UTF-8 web source at relative path `file` and return its text. */
const source = file => readFile(new URL(file, web), 'utf8');

/** Require an installable manifest and local assets under a project subdirectory. */
test('Manifest stays inside the Pages project and offers all icon sizes', async () => {
  const manifest = JSON.parse(await source('manifest.webmanifest'));
  const root = new URL('https://example.test/LotsOfUs/');
  assert.equal(manifest.display, 'standalone');
  assert.equal(manifest.name, 'LotsOfUs Messenger');
  for (const name of ['scope', 'id', 'start_url']) {
    assert.equal(new URL(manifest[name], root).href, root.href);
  }
  assert.deepEqual(manifest.icons.map(icon => [icon.sizes, icon.purpose]),
    [['192x192', 'any'], ['512x512', 'any'], ['512x512', 'maskable']]);
  for (const icon of manifest.icons) {
    assert.ok(new URL(icon.src, root).href.startsWith(root.href));
  }
  const html = await source('index.html');
  assert.ok(html.includes('<base href="$FLUTTER_BASE_HREF">'));
  assert.ok(html.includes('rel="manifest"'));
  assert.ok(html.includes("connect-src 'self'"));
  assert.ok(!html.includes('https://'));
});

/** Return a fresh disposable directory and register bounded cleanup with `t`. */
async function scratch(t) {
  const root = await mkdtemp(join(tmpdir(), 'lots-shell-'));
  t.after(async () => {
    if (dirname(resolve(root)) === resolve(tmpdir()) && /lots-shell-[a-zA-Z0-9]+$/.test(root)) {
      await rm(root, {recursive: true, force: true});
    }
  });
  return root;
}

/** Populate the temporary tree owned by `t` and return its path. */
async function fixture(t) {
  const root = await scratch(t);
  const required = ['index.html', 'manifest.webmanifest', 'boot.mjs', 'flutter_bootstrap.js',
    'main.dart.js', 'assets/fonts/fallback/Roboto-Regular.ttf', 'engine/lots.js',
    'engine/lots_bg.wasm', 'canvaskit/canvaskit.wasm', 'icons/app-192.png',
    'icons/app-512.png', 'icons/maskable-512.png', 'icons/touch.png'];
  for (const path of required) {
    await mkdir(dirname(join(root, path)), { recursive: true });
    await writeFile(join(root, path), path === 'index.html' ? '<base href="/LotsOfUs/">' : path);
  }
  return root;
}

/** Use two temporary directories owned by `t` to verify the upload boundary. */
test('Only public, required build outputs reach Pages', async t => {
  const root = await fixture(t);
  const target = join(await scratch(t), 'site');
  await writeFile(join(root, 'private.lot'), 'test');
  await writeFile(join(root, 'tool.metadata'), 'unused');
  await stageShell(root, target);
  await assert.rejects(readFile(join(target, 'private.lot')), {code:'ENOENT'});
  await assert.rejects(readFile(join(target, 'tool.metadata')), {code:'ENOENT'});
  await packageShell(target, '0.21.0', '1.8.0');
  await assert.rejects(stageShell(root, target), {code:'EEXIST'});
});

/** Use the isolated `t` directory to check updates, private file rejection and local fallback. */
test('Cache is reproducible and rejects missing resources or private data', async t => {
  const root = await fixture(t);
  const a = await packageShell(root, '0.21.0', '1.8.0');
  assert.equal(await packageShell(root, '0.21.0', '1.8.0'), a);
  const sw = await readFile(join(root, 'sw.js'), 'utf8');
  assert.ok(sw.includes('engine/lots_bg.wasm') && sw.includes('main.dart.js'));
  assert.ok(!sw.includes('sw.js"'));
  await writeFile(join(root, 'main.dart.js'), 'updated');
  assert.notEqual(await packageShell(root, '0.21.0', '1.8.0'), a);
  await writeFile(join(root, 'private.lot'), 'test');
  await assert.rejects(packageShell(root, '0.21.0', '1.8.0'), /Unexpected/);
  await rm(join(root, 'private.lot'));
  await rm(join(root, 'engine/lots_bg.wasm'));
  await assert.rejects(packageShell(root, '0.21.0', '1.8.0'), /Missing/);
});
